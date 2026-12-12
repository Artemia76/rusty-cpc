//! `rusty-cpc-pi` : Rusty CPC sur Raspberry Pi, lancé par `rusty-init` (CD-PI-001).
//! Code de fin : 0 éteint, 10 redémarre (CD-PI-011).

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("rusty-cpc-pi ne fonctionne que sous Linux");
    std::process::exit(1);
}

#[cfg(target_os = "linux")]
fn main() {
    match app::run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "linux")]
mod app {
    use host_common::fs::{HostFs, SdFs};
    use host_common::layout::{first_run, Layout, Origin, README_ROMS};
    use hypervisor::session::Session;
    use platform_api::{Input, Video};
    use rusty_cpc_pi::linux::audio::PiAudio;
    use rusty_cpc_pi::linux::input::EvdevInput;
    use rusty_cpc_pi::linux::video::DrmVideo;
    use rusty_cpc_pi::linux::{Pi, PiClock, PiVideo};
    use rusty_cpc_pi::run::{exit_code, run_loop, Pace};
    use rusty_cpc_pi::screen::error_screen;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const USAGE: &str = "\
rusty-cpc-pi [--media DIR] [--frames N] [--dump F.ppm]
  --media DIR   dossier des médias (par défaut /media/rusty-cpc, la partition RUSTYCPC)
  --frames N    s'arrête après N trames (essais)
  --dump F      enregistre la dernière image en PPM (essais)";

    struct Options {
        media: PathBuf,
        frames: Option<u64>,
        dump: Option<PathBuf>,
    }

    fn parse_args() -> Result<Options, String> {
        let mut o = Options { media: PathBuf::from("/media/rusty-cpc"), frames: None, dump: None };
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            let mut value = || args.next().ok_or(format!("{a} : valeur manquante\n\n{USAGE}"));
            match a.as_str() {
                "--media" => o.media = PathBuf::from(value()?),
                "--frames" => o.frames = Some(value()?.parse().map_err(|_| "--frames : nombre attendu".to_string())?),
                "--dump" => o.dump = Some(PathBuf::from(value()?)),
                "-h" | "--help" => return Err(USAGE.into()),
                _ => return Err(format!("option inconnue : {a}\n\n{USAGE}")),
            }
        }
        Ok(o)
    }

    /// CD-PIS-010 : temps depuis le démarrage du noyau, noté dans `bootlog` s'il existe.
    fn bootlog(media: &Path, step: &str) {
        let path = media.join("bootlog");
        if !path.is_file() {
            return;
        }
        let uptime = std::fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next().map(String::from)).unwrap_or_default();
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
            let _ = writeln!(f, "{uptime} rusty-cpc-pi : {step}");
        }
    }

    /// SP-PI-010 : erreur à l'écran jusqu'à une touche.
    fn show_error(p: &mut Pi, message: &str, readme: &str) {
        let size = p.video.size();
        let img = error_screen(message, readme, size);
        p.video.back_buffer().copy_from_slice(&img);
        // évite qu'une touche encore enfoncée au démarrage ferme l'écran tout de suite
        let start = Instant::now();
        loop {
            p.video.present();
            let key = std::iter::from_fn(|| p.input.poll()).any(|e| matches!(e, platform_api::InputEvent::KeyDown(_)));
            if key && start.elapsed() > Duration::from_millis(500) {
                return;
            }
            if matches!(p.video, PiVideo::Memory(_)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn write_ppm(path: &Path, fb: &[u32], (w, h): (usize, usize)) -> std::io::Result<()> {
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in fb {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        std::fs::write(path, out)
    }

    pub fn run() -> Result<i32, String> {
        let opt = parse_args()?;
        bootlog(&opt.media, "lancé");
        // CD-HCO-004 : racine unique, la partition RUSTYCPC
        let layout = Layout::single(opt.media.clone(), Origin::Argument);
        if let Err(e) = first_run(&layout) {
            eprintln!("{} : {e}", opt.media.display());
        }
        // CD-PI-002 : jusqu'à 5 s d'attente du pilote vc4, aucune pour un essai sans affichage
        let wait = if opt.frames.is_some() { Duration::ZERO } else { Duration::from_secs(5) };
        let (video, pace) = match DrmVideo::open(wait) {
            Ok(v) => {
                bootlog(&opt.media, "écran prêt");
                eprintln!("écran : {}, image {:?}", v.mode_name, v.image_rect());
                eprintln!("modes de l'écran : {}", v.modes);
                let pace = if v.vsync50 { Pace::Vsync } else { Pace::Clock };
                (PiVideo::Drm(Box::new(v)), pace)
            }
            Err(e) if opt.frames.is_some() => {
                eprintln!("écran indisponible ({e}) : essai sans affichage");
                (PiVideo::memory(), Pace::None)
            }
            Err(e) => return Err(format!("écran : {e}")),
        };
        let pace = if opt.frames.is_some() { Pace::None } else { pace };
        let (audio, audio_err) = PiAudio::open("default");
        if let Some(e) = audio_err {
            eprintln!("{e}");
        }
        eprintln!("{}", audio.setup());
        let origin = Instant::now();
        let input = EvdevInput::new(Path::new("/dev/input"), origin);
        let (kb, pads) = input.counts();
        eprintln!("claviers : {kb}, manettes : {pads}");
        let mut p = Pi {
            video,
            audio,
            input,
            clock: PiClock(origin),
            fss: vec![Box::new(SdFs { layout: layout.clone() }), Box::new(HostFs)],
        };
        let cfg = Session::load_config(&mut p);
        let mut s = match Session::new(&mut p, cfg) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{e}");
                let readme = std::fs::read_to_string(layout.roms().join("LISEZMOI.txt")).unwrap_or_else(|_| README_ROMS.into());
                show_error(&mut p, &e, &readme);
                return Ok(0);
            }
        };
        if pace == Pace::Clock {
            s.notify("ecran sans mode 50 Hz : cadence a l'horloge".into());
        }
        if let Some(m) = s.message() {
            eprintln!("{m}");
        }
        bootlog(&opt.media, "première trame");
        // CD-PIS-010 : avec bootlog, étapes du firmware avant le noyau (en ms.µs depuis la mise sous tension)
        if opt.media.join("bootlog").is_file() {
            match rusty_cpc_pi::linux::firmware_log() {
                Ok(msgs) => msgs.iter().for_each(|(t, m)| eprintln!("firmware {:5}.{:03} ms : {m}", t / 1000, t % 1000)),
                Err(e) => eprintln!("journal du firmware : {e}"),
            }
        }
        let action = run_loop(&mut s, &mut p, pace, opt.frames);
        eprintln!("{}", p.audio.report());
        if let Some(path) = &opt.dump {
            write_ppm(path, p.video.back_buffer(), (768, 560)).map_err(|e| format!("{} : {e}", path.display()))?;
            eprintln!("image enregistrée : {}", path.display());
        }
        if opt.frames.is_some() {
            s.shutdown(&mut p);
        }
        Ok(exit_code(action))
    }
}

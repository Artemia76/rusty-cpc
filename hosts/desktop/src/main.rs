//! Frontal PC de Rusty CPC (SDL2) : implémente `platform-api` et fait tourner la session commune de
//! l'hyperviseur. Conception : docs/cycle-en-v/04-conception/clavier-desktop.md (CD-DSK) et
//! hyperviseur.md (CD-DSK-011, CD-DSK-012).

// CD-DSK-020 : version installée sous Windows, sans fenêtre console
#![cfg_attr(all(windows, feature = "gui"), windows_subsystem = "windows")]

mod pads;
mod paths;

use host_common::pacer::Pacer;
use host_common::{art, fs, open};

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cpc_core::keys::{char_to_key, SHIFT};
use cpc_core::machine::{Model, FB_H, FB_W};
use hypervisor::config::model_name;
use hypervisor::menu::Command;
use hypervisor::session::{Action, Session};
use hypervisor::vfs::{Kind, Vfs};
use platform_api::{Audio, Clock, FileSystem, Input, InputEvent, Platform, Video};
use sdl2::audio::{AudioQueue, AudioSpecDesired};
use sdl2::event::Event;
use sdl2::pixels::PixelFormatEnum;

const SAMPLE_RATE: u32 = 44_100;
const OUT_W: usize = FB_W;
const OUT_H: usize = FB_H * 2;

struct Options {
    model: Option<Model>,
    media: Option<PathBuf>,
    frames: Option<u64>,
    dump: Option<PathBuf>,
    type_text: Option<String>,
    disks: [Option<PathBuf>; 2],
    tape: Option<PathBuf>,
    sna: Option<PathBuf>,
    save_sna: Option<PathBuf>,
    cart: Option<PathBuf>,
    rom: Option<PathBuf>,
    /// Média sans option (CD-DSK-017).
    file: Option<PathBuf>,
}

const USAGE: &str = "\
usage : rusty-cpc [MODÈLE] [OPTIONS] [FICHIER]

  MODÈLE              464, 664, 6128, 464+ ou 6128+
  FICHIER             média ouvert selon son extension : .dsk, .cdt, .tzx, .sna, .cpr, .zip

  --disk F, --disk-b F  disquette en A: ou B: (.dsk ou .zip)
  --tape F            cassette (.cdt, .tzx ou .zip)
  --sna F             snapshot restauré au démarrage
  --cart F            cartouche des Plus (.cpr)
  --rom F             ROM OS + BASIC de 32 Ko à la place de celle du modèle
  --media DIR         dossier unique pour la configuration, les ROMs et les médias
  --save-sna F        snapshot de l'état final, à la sortie
  --frames N          quitte après N trames (tests)
  --dump F.ppm        image finale en PPM (tests)
  --type TEXTE        tape le texte après le démarrage (\\n : Entrée)
  -h, --help          cette aide

Les options (sauf FICHIER) ne modifient pas la configuration enregistrée.
F12 : menu, F1 : aide des raccourcis.";

/// CD-DSK-001, CD-DSK-006, CD-DSK-007, CD-DSK-009, CD-DSK-010
fn parse_args() -> Result<Options, String> {
    let mut o = Options {
        model: None,
        media: None,
        frames: None,
        dump: None,
        type_text: None,
        disks: [None, None],
        tape: None,
        sna: None,
        save_sna: None,
        cart: None,
        rom: None,
        file: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "464" => o.model = Some(Model::Cpc464),
            "664" => o.model = Some(Model::Cpc664),
            "6128" => o.model = Some(Model::Cpc6128),
            "464+" => o.model = Some(Model::Cpc464Plus),
            "6128+" => o.model = Some(Model::Cpc6128Plus),
            "--cart" => o.cart = Some(it.next().ok_or("--cart F.cpr")?.into()),
            "--rom" => o.rom = Some(it.next().ok_or("--rom F.rom")?.into()),
            "--media" => o.media = Some(it.next().ok_or("--media DIR")?.into()),
            "--frames" => {
                o.frames = Some(it.next().and_then(|v| v.parse().ok()).ok_or("--frames N")?)
            }
            "--dump" => o.dump = Some(it.next().ok_or("--dump F.ppm")?.into()),
            "--type" => o.type_text = Some(it.next().ok_or("--type TEXTE")?.replace("\\n", "\n")),
            "--disk" | "--disk-a" => o.disks[0] = Some(it.next().ok_or("--disk F.dsk")?.into()),
            "--disk-b" => o.disks[1] = Some(it.next().ok_or("--disk-b F.dsk")?.into()),
            "--tape" => o.tape = Some(it.next().ok_or("--tape F.cdt")?.into()),
            "--sna" => o.sna = Some(it.next().ok_or("--sna F.sna")?.into()),
            "--save-sna" => o.save_sna = Some(it.next().ok_or("--save-sna F.sna")?.into()),
            f if !f.starts_with('-') && o.file.is_none() => o.file = Some(f.into()),
            "-h" | "--help" => {
                // CD-DSK-001 : aide (fenêtre d'information pour la version Windows sans console)
                println!("{USAGE}");
                if cfg!(all(windows, feature = "gui")) {
                    use sdl2::messagebox::{show_simple_message_box, MessageBoxFlag};
                    let _ = show_simple_message_box(MessageBoxFlag::INFORMATION, "Rusty CPC", USAGE, None);
                }
                std::process::exit(0);
            }
            _ => return Err(format!("argument inconnu : {a}\n\n{USAGE}")),
        }
    }
    Ok(o)
}

// ---------------------------------------------------------------- plate-forme (CD-DSK-011)

struct DesktopVideo {
    buf: Vec<u32>,
    /// Taille et plein écran demandés, appliqués à la fenêtre par la boucle principale.
    request: Option<(u8, bool)>,
}
impl Video for DesktopVideo {
    fn size(&self) -> (usize, usize) {
        (OUT_W, OUT_H)
    }
    fn back_buffer(&mut self) -> &mut [u32] {
        &mut self.buf
    }
    /// L'image est envoyée à SDL par la boucle principale.
    fn present(&mut self) {}
    /// CD-API-005
    fn set_display(&mut self, scale: u8, fullscreen: bool) {
        self.request = Some((scale, fullscreen));
    }
}

/// File audio SDL en i16 stéréo. CD-DSK-003.
struct DesktopAudio {
    queue: AudioQueue<i16>,
}
impl Audio for DesktopAudio {
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }
    fn push(&mut self, frames: &[[i16; 2]]) -> usize {
        let flat: Vec<i16> = frames.iter().flatten().copied().collect();
        match self.queue.queue_audio(&flat) {
            Ok(()) => frames.len(),
            Err(_) => 0,
        }
    }
    fn queued(&self) -> usize {
        self.queue.size() as usize / 4
    }
}

struct DesktopInput {
    /// événements et leur heure d'arrivée (CD-DSK-021)
    queue: VecDeque<(InputEvent, u64)>,
    layout: Option<&'static str>,
    num_lock: Option<bool>,
    /// manettes (CD-DSK-020) ; absentes si SDL n'a pas pu ouvrir leur sous-système
    pads: Option<pads::Pads>,
}
impl Input for DesktopInput {
    fn poll(&mut self) -> Option<InputEvent> {
        self.queue.pop_front().map(|(e, _)| e)
    }
    fn poll_timed(&mut self) -> Option<(InputEvent, Option<u64>)> {
        self.queue.pop_front().map(|(e, t)| (e, Some(t)))
    }
    fn host_layout(&self) -> Option<&'static str> {
        self.layout
    }
    fn num_lock(&self) -> Option<bool> {
        self.num_lock
    }
    fn pad_names(&self) -> [Option<String>; 2] {
        self.pads.as_ref().map_or([None, None], pads::Pads::names)
    }
}

/// Agencement du clavier du système, lu dans la table de SDL (vidéo initialisée). CD-API-003.
fn detect_layout() -> &'static str {
    use sdl2::keyboard::{Keycode, Scancode};
    let key = Keycode::from_scancode;
    if key(Scancode::Q) == Some(Keycode::A) {
        "fr"
    } else if key(Scancode::Y) == Some(Keycode::Z) {
        "de"
    } else if key(Scancode::NonUsHash) == Some(Keycode::HASH) {
        "uk"
    } else {
        "us"
    }
}

struct DesktopClock(Instant);
impl Clock for DesktopClock {
    fn micros(&self) -> u64 {
        self.0.elapsed().as_micros() as u64
    }
    fn sleep_until(&mut self, us: u64) {
        let now = self.micros();
        if us > now {
            std::thread::sleep(Duration::from_micros(us - now));
        }
    }
}

struct Desktop {
    video: DesktopVideo,
    audio: DesktopAudio,
    input: DesktopInput,
    clock: DesktopClock,
    fss: Vec<Box<dyn FileSystem>>,
}

impl Platform for Desktop {
    type V = DesktopVideo;
    type A = DesktopAudio;
    type I = DesktopInput;
    type C = DesktopClock;
    fn video(&mut self) -> &mut DesktopVideo {
        &mut self.video
    }
    fn audio(&mut self) -> &mut DesktopAudio {
        &mut self.audio
    }
    fn input(&mut self) -> &mut DesktopInput {
        &mut self.input
    }
    fn clock(&mut self) -> &mut DesktopClock {
        &mut self.clock
    }
    fn filesystems(&mut self) -> &mut Vec<Box<dyn FileSystem>> {
        &mut self.fss
    }
    fn reboot(&mut self) -> ! {
        std::process::exit(0)
    }
}

// ---------------------------------------------------------------- outils de test (CD-DSK-006)

/// Saisie automatique : une touche par séquence de 6 trames (3 appuyée, 3 relâchée).
struct Typist {
    chars: Vec<char>,
}

impl Typist {
    /// Appelé à chaque trame émulée, à partir de la 125e (2,5 s après le démarrage).
    fn tick(&mut self, keys: &mut [u8; 10], frame: u64) {
        const START: u64 = 125;
        *keys = [0; 10];
        if frame < START || self.chars.is_empty() {
            return;
        }
        let idx = ((frame - START) / 6) as usize;
        let Some(&c) = self.chars.get(idx) else {
            self.chars.clear();
            return;
        };
        if let Some((l, b, shift)) = char_to_key(c) {
            if (frame - START) % 6 < 3 {
                keys[l as usize] |= 1 << b;
                if shift {
                    keys[SHIFT.0 as usize] |= 1 << SHIFT.1;
                }
            }
        }
    }
}

fn write_ppm(path: &PathBuf, fb: &[u32]) -> std::io::Result<()> {
    let mut out = format!("P6\n{FB_W} {}\n255\n", FB_H * 2).into_bytes();
    for y in 0..FB_H * 2 {
        for &p in &fb[(y / 2) * FB_W..(y / 2 + 1) * FB_W] {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    std::fs::write(path, out)
}

/// CD-DSK-016 : une erreur de démarrage s'affiche aussi dans une fenêtre (application sans console).
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        if !std::env::args().any(|a| a == "--frames") {
            use sdl2::messagebox::{show_simple_message_box, MessageBoxFlag};
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, "Rusty CPC", &e, None);
        }
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let opt = parse_args()?;
    // CD-DSK-013 / CD-DSK-015 : emplacements et premier lancement
    let places = paths::detect(opt.media.clone())?;
    paths::first_run(&places).map_err(|e| format!("{} : {e}", places.data.display()))?;
    let sdl = sdl2::init()?;
    let audio = sdl.audio()?;
    // CD-DSK-003
    let queue = audio.open_queue::<i16, _>(
        None,
        &AudioSpecDesired { freq: Some(SAMPLE_RATE as i32), channels: Some(2), samples: Some(1024) },
    )?;
    queue.resume();
    let video = sdl.video()?;
    let layout = detect_layout();
    eprintln!("clavier du système : {layout}");
    let mut p = Desktop {
        video: DesktopVideo { buf: vec![0; OUT_W * OUT_H], request: None },
        audio: DesktopAudio { queue },
        input: DesktopInput {
            queue: VecDeque::new(),
            layout: Some(layout),
            num_lock: None,
            pads: sdl.game_controller().ok().map(pads::Pads::new),
        },
        clock: DesktopClock(Instant::now()),
        fss: vec![Box::new(fs::SdFs { layout: places.clone() }), Box::new(fs::HostFs)],
    };

    // CD-DSK-012 : la ligne de commande remplace la configuration enregistrée
    let mut cfg = Session::load_config(&mut p);
    if let Some(m) = opt.model {
        cfg.model = m;
    }
    // CD-VFS-005 : une archive ZIP donne sa première entrée du type
    let mut url = |f: &PathBuf, kind: Kind| -> Result<String, String> {
        let u = fs::file_url(f);
        (Vfs { fss: &mut p.fss }).resolve(&u, kind).map_err(|e| format!("{} : {e:?}", f.display()))
    };
    if let Some(r) = &opt.rom {
        cfg.rom = Some(url(r, Kind::Rom)?);
    }
    if let Some(c) = &opt.cart {
        cfg.cartridge = Some(url(c, Kind::Cartridge)?);
    }
    if let Some(d) = &opt.disks[0] {
        cfg.disk_a = Some(url(d, Kind::Disk)?);
    }
    if let Some(d) = &opt.disks[1] {
        cfg.disk_b = Some(url(d, Kind::Disk)?);
    }
    if let Some(t) = &opt.tape {
        cfg.tape = Some(url(t, Kind::Tape)?);
    }
    let mut sna = opt.sna.as_ref().map(|f| url(f, Kind::Snapshot)).transpose()?;
    // CD-DSK-017 : média sans option, reconnu par son extension
    if let Some(f) = &opt.file {
        let (kind, path) = open::media_kind(&mut Vfs { fss: &mut p.fss }, &fs::file_url(f))?;
        sna = open::into_config(&mut cfg, kind, path).or(sna);
    }
    // CD-DSK-016 : ROM ou cartouche manquante : où les déposer
    let mut s = Session::new(&mut p, cfg).map_err(|e| {
        format!(
            "{e}\n\nROMs : {}\nCartouches : {}\n\n{}",
            places.roms().display(),
            places.docs.join("cartridges").display(),
            paths::README_ROMS
        )
    })?;
    // CD-CFG-003 / CD-DSK-012 : options de ligne de commande = choix temporaires, non enregistrés
    let overrides = opt.model.is_some()
        || opt.rom.is_some()
        || opt.cart.is_some()
        || opt.disks.iter().any(Option::is_some)
        || opt.tape.is_some()
        || opt.sna.is_some()
        || opt.frames.is_some()
        || opt.type_text.is_some();
    if overrides {
        s.autosave = false;
        eprintln!("options de ligne de commande : configuration non enregistrée automatiquement");
    }
    if let Some(m) = s.message() {
        eprintln!("{m}");
    }
    if let Some(f) = sna {
        s.apply(&mut p, Command::LoadSnapshot(f));
        if let Some(m) = s.message() {
            return Err(m.into());
        }
    }

    // CD-DSK-002
    let title = format!("Rusty CPC — {}   [F1 : aide, F12 : menu]", model_name(s.machine.model));
    let mut window = video
        .window(&title, OUT_W as u32, OUT_H as u32)
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    // CD-DSK-019 : icône de la fenêtre
    if let Ok((w, h, mut rgba)) = art::decode(art::ICON) {
        if let Ok(icon) = sdl2::surface::Surface::from_data(&mut rgba, w as u32, h as u32, w as u32 * 4, PixelFormatEnum::ABGR8888) {
            window.set_icon(icon);
        }
    }
    let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
    canvas.set_logical_size(OUT_W as u32, OUT_H as u32).map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut tex = tc
        .create_texture_streaming(PixelFormatEnum::ARGB8888, OUT_W as u32, OUT_H as u32)
        .map_err(|e| e.to_string())?;

    let mut events = sdl.event_pump()?;
    let mut pixels = vec![0u8; OUT_W * OUT_H * 4];
    // CD-DSK-019 : écran d'accueil, 1,5 s ou jusqu'à une touche (pas en test)
    if opt.frames.is_none() {
        for (i, px) in art::splash_frame(OUT_W, OUT_H).iter().enumerate() {
            pixels[i * 4..i * 4 + 4].copy_from_slice(&px.to_le_bytes());
        }
        tex.update(None, &pixels, OUT_W * 4).map_err(|e| e.to_string())?;
        let until = Instant::now() + Duration::from_millis(1500);
        'splash: while Instant::now() < until {
            for e in events.poll_iter() {
                // manettes déjà branchées : annoncées par SDL dès le départ
                if let Some(pads) = p.input.pads.as_mut() {
                    pads.event(&e);
                }
                match e {
                    Event::Quit { .. } => return Ok(()),
                    Event::KeyDown { .. } | Event::MouseButtonDown { .. } | Event::ControllerButtonDown { .. } => break 'splash,
                    _ => {}
                }
            }
            canvas.clear();
            canvas.copy(&tex, None, None)?;
            canvas.present();
            std::thread::sleep(Duration::from_millis(16));
        }
    }
    let mut typist = Typist { chars: opt.type_text.clone().unwrap_or_default().chars().collect() };
    let headless = opt.frames.is_some();
    let mut frame: u64 = 0;
    let mut pacer = Pacer::new(Instant::now());
    // événements reçus pendant l'attente entre deux trames, avec leur heure (CD-DSK-021)
    let mut arrived: Vec<(Event, u64)> = Vec::new();

    loop {
        arrived.extend(events.poll_iter().map(|e| (e, p.clock.micros())));
        for (e, time) in arrived.drain(..) {
            // CD-DSK-020 : manettes
            if let Some(ev) = p.input.pads.as_mut().and_then(|pads| pads.event(&e)) {
                p.input.queue.push_back((ev, time));
                continue;
            }
            let ev = match e {
                Event::Quit { .. } => Some(InputEvent::Quit),
                Event::KeyDown { scancode: Some(sc), repeat: false, .. } if (sc as i32) < 256 => {
                    Some(InputEvent::KeyDown(sc as i32 as u8))
                }
                Event::KeyUp { scancode: Some(sc), .. } if (sc as i32) < 256 => Some(InputEvent::KeyUp(sc as i32 as u8)),
                // CD-DSK-018 : fichier déposé sur la fenêtre (ou ouvert depuis le Finder)
                Event::DropFile { filename, .. } => {
                    let url = fs::file_url(std::path::Path::new(&filename));
                    match open::media_kind(&mut Vfs { fss: &mut p.fss }, &url) {
                        Ok((kind, path)) => {
                            for cmd in open::commands(&s.config, kind, path) {
                                s.apply(&mut p, cmd);
                            }
                        }
                        Err(e) => s.notify(e),
                    }
                    None
                }
                _ => None,
            };
            p.input.queue.extend(ev.map(|ev| (ev, time)));
        }
        // CD-API-004 : état de Verr Num tel que le voit SDL
        p.input.num_lock = Some(sdl.keyboard().mod_state().contains(sdl2::keyboard::Mod::NUMMOD));
        typist.tick(&mut s.extra_keys, s.machine.hw.frames);
        if s.frame(&mut p) != Action::Continue {
            break;
        }
        frame += 1;
        // CD-API-005 : plein écran (proportions gardées par la taille logique) ou fenêtre ×1/×2
        if let Some((scale, full)) = p.video.request.take() {
            use sdl2::video::{FullscreenType, WindowPos};
            let w = canvas.window_mut();
            if full {
                w.set_fullscreen(FullscreenType::Desktop)?;
            } else {
                w.set_fullscreen(FullscreenType::Off)?;
                let k = scale.clamp(1, 2) as u32;
                w.set_size(OUT_W as u32 * k, OUT_H as u32 * k).map_err(|e| e.to_string())?;
                w.set_position(WindowPos::Centered, WindowPos::Centered);
            }
        }
        for (i, px) in p.video.buf.iter().enumerate() {
            pixels[i * 4..i * 4 + 4].copy_from_slice(&px.to_le_bytes());
        }
        tex.update(None, &pixels, OUT_W * 4).map_err(|e| e.to_string())?;
        canvas.clear();
        canvas.copy(&tex, None, None)?;
        canvas.present();

        if opt.frames.is_some_and(|n| frame >= n) {
            break;
        }
        // CD-DSK-004 : cadence de 50 Hz à l'horloge de l'hôte ; son en manque : rattrapage
        if !headless {
            let wait = pacer.next(Instant::now(), s.audio_low(&mut p));
            let end = Instant::now() + wait;
            // CD-DSK-021 : l'attente se fait sur la file de SDL, chaque événement est daté à son
            // arrivée ; la dernière milliseconde, trop courte pour SDL, est dormie
            loop {
                let left = end.saturating_duration_since(Instant::now());
                let ms = left.as_millis() as u32;
                if ms < 2 {
                    std::thread::sleep(left);
                    break;
                }
                if let Some(e) = events.wait_event_timeout(ms - 1) {
                    arrived.push((e, p.clock.micros()));
                }
            }
        }
    }

    if let Some(path) = &opt.dump {
        write_ppm(path, &s.machine.hw.fb).map_err(|e| format!("{} : {e}", path.display()))?;
        println!("image enregistrée : {}", path.display());
    }
    if let Some(path) = &opt.save_sna {
        std::fs::write(path, s.machine.snapshot().to_bytes()).map_err(|e| format!("{} : {e}", path.display()))?;
        println!("snapshot enregistré : {}", path.display());
    }
    // CD-DSK-008 / CD-SES-004 : disques modifiés réécrits
    s.shutdown(&mut p);
    if let Some(m) = s.message() {
        eprintln!("{m}");
    }
    Ok(())
}

//! Frontal PC de CPCRPI (SDL2). Conception : docs/cycle-en-v/04-conception/clavier-desktop.md.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use cpc_core::keys::{char_to_key, SHIFT};
use cpc_core::machine::{Machine, Model, Roms, FB_H, FB_W};
use hypervisor::keymap::{positional, HID_MENU_KEY};
use sdl2::audio::AudioSpecDesired;
use sdl2::event::Event;
use sdl2::pixels::PixelFormatEnum;

const SAMPLE_RATE: u32 = 44_100;
const FRAME: Duration = Duration::from_micros(19_968);
const HID_F11: u8 = 0x44;
const HID_F9: u8 = 0x42;
/// Au-delà de 150 ms d'audio en attente, la file est vidée. CD-DSK-003.
const MAX_QUEUED_BYTES: u32 = SAMPLE_RATE * 4 * 150 / 1000;

struct Options {
    model: Model,
    media: PathBuf,
    frames: Option<u64>,
    dump: Option<PathBuf>,
    type_text: Option<String>,
    disks: [Option<PathBuf>; 2],
    tape: Option<PathBuf>,
    sna: Option<PathBuf>,
    save_sna: Option<PathBuf>,
    cart: Option<PathBuf>,
    rom: Option<PathBuf>,
}

/// CD-DSK-001, CD-DSK-006
fn parse_args() -> Result<Options, String> {
    let mut o = Options {
        model: Model::Cpc6128,
        media: PathBuf::from("media"),
        frames: None,
        dump: None,
        type_text: None,
        disks: [None, None],
        tape: None,
        sna: None,
        save_sna: None,
        cart: None,
        rom: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "464" => o.model = Model::Cpc464,
            "664" => o.model = Model::Cpc664,
            "6128" => o.model = Model::Cpc6128,
            "464+" => o.model = Model::Cpc464Plus,
            "6128+" => o.model = Model::Cpc6128Plus,
            "--cart" => o.cart = Some(it.next().ok_or("--cart F.cpr")?.into()),
            "--rom" => o.rom = Some(it.next().ok_or("--rom F.rom")?.into()),
            "--media" => o.media = it.next().ok_or("--media DIR")?.into(),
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
            _ => {
                return Err(format!(
                    "argument inconnu : {a}\nusage : cpcrpi-desktop [464|664|6128|464+|6128+] [--cart F.cpr] [--rom F.rom] [--media DIR] \
                     [--frames N] [--dump F.ppm] [--type TEXTE] [--disk F.dsk] [--disk-b F.dsk] \
                     [--tape F.cdt] [--sna F.sna] [--save-sna F.sna]"
                ))
            }
        }
    }
    Ok(o)
}

fn rom_name(m: Model) -> &'static str {
    match m {
        Model::Cpc464 => "cpc464.rom",
        Model::Cpc664 => "cpc664.rom",
        Model::Cpc6128 => "cpc6128.rom",
        Model::Cpc464Plus | Model::Cpc6128Plus => "",
    }
}

/// Saisie automatique : une touche par séquence de 6 trames (3 appuyée, 3 relâchée).
struct Typist {
    chars: Vec<char>,
}

impl Typist {
    /// Appelé à chaque trame à partir de `start` (2,5 s après le démarrage).
    fn tick(&mut self, m: &mut Machine, frame: u64) {
        const START: u64 = 125;
        if frame < START || self.chars.is_empty() {
            return;
        }
        let idx = ((frame - START) / 6) as usize;
        let phase = (frame - START) % 6;
        let Some(&c) = self.chars.get(idx) else {
            self.chars.clear();
            return;
        };
        if let Some((l, b, shift)) = char_to_key(c) {
            let down = phase < 3;
            m.key(l, b, down);
            m.key(SHIFT.0, SHIFT.1, down && shift);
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

fn read(path: &PathBuf) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{} : {e}", path.display()))
}

/// Médias de la ligne de commande. CD-DSK-007.
fn insert_media(m: &mut Machine, opt: &Options) -> Result<(), String> {
    use cpc_formats::{dsk::Disk, sna::SnaState, tzx};
    for (drive, path) in opt.disks.iter().enumerate() {
        if let Some(p) = path {
            let d = Disk::parse(&read(p)?).map_err(|e| format!("{} : {e:?}", p.display()))?;
            m.insert_disk(drive, d);
        }
    }
    if let Some(p) = &opt.tape {
        let t = tzx::parse(&read(p)?).map_err(|e| format!("{} : {e:?}", p.display()))?;
        m.insert_tape(t);
    }
    if let Some(p) = &opt.sna {
        let s = SnaState::parse(&read(p)?).map_err(|e| format!("{} : {e:?}", p.display()))?;
        m.restore(&s);
    }
    Ok(())
}

/// Sortie : disques modifiés réécrits en EDSK, snapshot demandé. CD-DSK-008.
fn save_media(m: &mut Machine, opt: &Options) -> Result<(), String> {
    for (drive, path) in opt.disks.iter().enumerate() {
        if let (Some(p), Some(d)) = (path, m.eject_disk(drive)) {
            if d.modified {
                std::fs::write(p, d.to_edsk()).map_err(|e| format!("{} : {e}", p.display()))?;
                println!("disque enregistré : {}", p.display());
            }
        }
    }
    if let Some(p) = &opt.save_sna {
        std::fs::write(p, m.snapshot().to_bytes()).map_err(|e| format!("{} : {e}", p.display()))?;
        println!("snapshot enregistré : {}", p.display());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let opt = parse_args()?;
    let mut m = if opt.model.profile().plus {
        // CD-DSK-009 : cartouche donnée, sinon la cartouche système de media/cartridges/
        let path = opt.cart.clone().unwrap_or_else(|| opt.media.join("cartridges/AmstradPlus.f4.cpr"));
        let cart = cpc_formats::cpr::Cartridge::parse(&read(&path)?)
            .map_err(|e| format!("{} : {e:?}", path.display()))?;
        Machine::new(opt.model, &Roms { os_basic: &[], amsdos: None, cartridge: Some(&cart) }, SAMPLE_RATE)
    } else {
        // CD-DSK-010 : ROM OS + BASIC donnée (version française, espagnole…), sinon celle du modèle
        let rom = opt.rom.clone().unwrap_or_else(|| opt.media.join("roms").join(rom_name(opt.model)));
        let os = read(&rom)?;
        let ams = std::fs::read(opt.media.join("roms/amsdos.rom")).ok();
        Machine::new(opt.model, &Roms { os_basic: &os, amsdos: ams.as_deref(), cartridge: None }, SAMPLE_RATE)
    };
    insert_media(&mut m, &opt)?;

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let audio = sdl.audio()?;
    let title = |paused: bool| {
        format!(
            "CPCRPI — {:?}{}   [F9 rembobiner, F11 reset, F12 pause]",
            opt.model,
            if paused { " (pause)" } else { "" }
        )
    };
    // CD-DSK-002
    let window = video
        .window(&title(false), FB_W as u32, FB_H as u32 * 2)
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
    canvas
        .set_logical_size(FB_W as u32, FB_H as u32 * 2)
        .map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut tex = tc
        .create_texture_streaming(PixelFormatEnum::ARGB8888, FB_W as u32, FB_H as u32)
        .map_err(|e| e.to_string())?;
    // CD-DSK-003
    let queue = audio.open_queue::<i16, _>(
        None,
        &AudioSpecDesired { freq: Some(SAMPLE_RATE as i32), channels: Some(2), samples: Some(1024) },
    )?;
    queue.resume();

    let mut events = sdl.event_pump()?;
    let mut pixels = vec![0u8; FB_W * FB_H * 4];
    let mut paused = false;
    let mut frame: u64 = 0;
    let mut typist = Typist { chars: opt.type_text.clone().unwrap_or_default().chars().collect() };
    let headless = opt.frames.is_some();
    let mut next = Instant::now();

    'main: loop {
        for e in events.poll_iter() {
            match e {
                Event::Quit { .. } => break 'main,
                Event::KeyDown { scancode: Some(sc), repeat: false, .. } => {
                    let hid = sc as i32 as u8;
                    if hid == HID_MENU_KEY {
                        paused = !paused;
                        canvas.window_mut().set_title(&title(paused)).ok();
                    } else if hid == HID_F11 {
                        m.reset();
                    } else if hid == HID_F9 {
                        m.hw.tape.rewind(0);
                        m.hw.tape.play();
                    } else if let Some((l, b)) = positional(hid) {
                        m.key(l, b, true);
                    }
                }
                Event::KeyUp { scancode: Some(sc), .. } => {
                    if let Some((l, b)) = positional(sc as i32 as u8) {
                        m.key(l, b, false);
                    }
                }
                _ => {}
            }
        }

        if !paused {
            typist.tick(&mut m, frame);
            m.run_frame();
            frame += 1;
            let samples = m.take_samples();
            if queue.size() > MAX_QUEUED_BYTES {
                queue.clear();
            }
            let flat: Vec<i16> = samples.iter().flatten().copied().collect();
            queue.queue_audio(&flat)?;
            for (i, p) in m.hw.fb.iter().enumerate() {
                pixels[i * 4..i * 4 + 4].copy_from_slice(&p.to_le_bytes());
            }
            tex.update(None, &pixels, FB_W * 4).map_err(|e| e.to_string())?;
        }
        canvas.clear();
        canvas.copy(&tex, None, None)?;
        canvas.present();

        if let Some(n) = opt.frames {
            if frame >= n {
                break;
            }
        }
        // CD-DSK-004 : cadence de 50 Hz à l'horloge de l'hôte
        if !headless {
            next += FRAME;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else if now - next > Duration::from_millis(100) {
                next = now;
            }
        }
    }
    if let Some(p) = &opt.dump {
        write_ppm(p, &m.hw.fb).map_err(|e| format!("{} : {e}", p.display()))?;
        println!("image enregistrée : {}", p.display());
    }
    save_media(&mut m, &opt)
}

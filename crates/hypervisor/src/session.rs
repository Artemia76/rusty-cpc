//! Session : la machine émulée sous le contrôle de l'hyperviseur, une trame à la fois.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-SES).

use crate::config::{model_name, resolve_layout, Config, CONFIG_PATH};
use crate::keyboard::Keyboard;
use crate::keymap::HID_MENU_KEY;
use crate::menu::{Command, Menu, Nav, Status, TapeStatus};
use crate::config::KbMode;
use crate::ui::{dim, draw_banner, draw_menu, output, Font, MenuView};
use crate::vfs::{file_name, join, Kind, Vfs};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use cpc_core::machine::{Machine, Model, Roms};
use cpc_core::tape::Tape;
use cpc_formats::cpr::Cartridge;
use cpc_formats::dsk::Disk;
use cpc_formats::sna::SnaState;
use cpc_formats::tzx;
use platform_api::{Audio, Input, InputEvent, Platform, Video};

/// Résultat d'une trame. CD-SES-006.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    Quit,
}

/// Cartouche système par défaut des Plus.
pub const SYSTEM_CART: &str = "AmstradPlus.f4.cpr";

/// Chemin de la ROM OS + BASIC d'un modèle classique.
pub fn rom_path(m: Model) -> String {
    join(&Kind::Rom.home(), &format!("cpc{}.rom", model_name(m)))
}

/// Construction de la machine depuis la configuration. CD-SES-001.
pub fn build_machine(vfs: &mut Vfs, cfg: &Config, rate: u32) -> Result<Machine, String> {
    let read = |vfs: &mut Vfs, p: &str| vfs.read(p).map_err(|e| format!("{p} : {e:?}"));
    if cfg.model.profile().plus {
        let path = cfg.cartridge.clone().unwrap_or_else(|| join(&Kind::Cartridge.home(), SYSTEM_CART));
        let cart = Cartridge::parse(&read(vfs, &path)?).map_err(|e| format!("{path} : {e:?}"))?;
        Ok(Machine::new(cfg.model, &Roms { os_basic: &[], amsdos: None, cartridge: Some(&cart) }, rate))
    } else {
        let path = cfg.rom.clone().unwrap_or_else(|| rom_path(cfg.model));
        let os = read(vfs, &path)?;
        let ams = vfs.read(&join(&Kind::Rom.home(), "amsdos.rom")).ok();
        Ok(Machine::new(cfg.model, &Roms { os_basic: &os, amsdos: ams.as_deref(), cartridge: None }, rate))
    }
}

pub struct Session {
    pub machine: Machine,
    pub config: Config,
    keyboard: Keyboard,
    menu: Menu,
    paused: bool,
    message: Option<String>,
    frozen: Vec<u32>,
    rate: u32,
    pads: [u16; 2],
    /// Touches imposées par l'hôte (saisie automatique), ajoutées au clavier.
    pub extra_keys: [u8; 10],
    /// Enregistrement automatique de la configuration (CD-CFG-003) ; l'hôte peut le couper.
    pub autosave: bool,
    /// Dernière configuration enregistrée (ou lue).
    saved: Config,
    /// Bandeau affiché en marche et trames restantes. CD-UI-004.
    banner: Option<(String, u32)>,
}

/// Bascule du mode clavier. CD-KBD-009.
pub const HID_MODE_KEY: u8 = 0x44;
const BANNER_FRAMES: u32 = 100;

impl Session {
    /// Configuration enregistrée, ou celle par défaut. CD-CFG-002.
    pub fn load_config<P: Platform>(p: &mut P) -> Config {
        let mut vfs = Vfs { fss: p.filesystems() };
        vfs.read(CONFIG_PATH).ok().and_then(|d| String::from_utf8(d).ok()).map_or_else(Config::default, |t| Config::parse(&t))
    }

    /// CD-SES-001 : une ROM manquante est une erreur ; un média manquant ouvre le menu.
    pub fn new<P: Platform>(p: &mut P, config: Config) -> Result<Session, String> {
        let rate = p.audio().sample_rate();
        let machine = build_machine(&mut Vfs { fss: p.filesystems() }, &config, rate)?;
        let mut s = Session {
            machine,
            keyboard: Keyboard::new(resolve_layout(config.layout, p.input().host_layout()), config.kb_mode, config.joy_keys),
            config,
            menu: Menu::new(),
            paused: false,
            message: None,
            frozen: Vec::new(),
            rate,
            pads: [0; 2],
            extra_keys: [0; 10],
            autosave: true,
            saved: Config::default(),
            banner: None,
        };
        s.saved = s.config.clone();
        p.video().set_display(s.config.scale, s.config.fullscreen);
        s.keyboard.set_rom(s.machine.hw.mem.os_rom());
        s.machine.hw.tape_sound &= s.config.tape_sound;
        s.insert_config_media(p);
        Ok(s)
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Gel entre deux trames ; le menu s'ouvre sur sa page principale. CD-SES-002.
    pub fn pause(&mut self) {
        if !self.paused {
            self.paused = true;
            self.frozen = self.machine.hw.fb.clone();
            self.keyboard.release_all();
            self.menu.reset();
        }
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.message = None;
    }

    fn fail(&mut self, msg: String) {
        self.pause();
        self.message = Some(msg);
    }

    fn insert_config_media<P: Platform>(&mut self, p: &mut P) {
        let media = [(self.config.disk_a.clone(), 0), (self.config.disk_b.clone(), 1)];
        for (path, d) in media {
            if let Some(path) = path {
                self.insert_disk(p, d, path);
            }
        }
        if let Some(path) = self.config.tape.clone() {
            self.insert_tape(p, path);
        }
    }

    fn disk_slot(&mut self, d: usize) -> &mut Option<String> {
        if d == 0 {
            &mut self.config.disk_a
        } else {
            &mut self.config.disk_b
        }
    }

    /// Éjecte un disque et le réécrit en EDSK s'il a été modifié. CD-SES-004.
    fn save_disk<P: Platform>(&mut self, p: &mut P, d: usize) {
        let Some(disk) = self.machine.eject_disk(d) else { return };
        if let (true, Some(path)) = (disk.modified, self.disk_slot(d).clone()) {
            if let Err(e) = (Vfs { fss: p.filesystems() }).write(&path, &disk.to_edsk()) {
                self.fail(format!("{} : {e:?}", file_name(&path)));
            }
        }
    }

    fn insert_disk<P: Platform>(&mut self, p: &mut P, d: usize, path: String) {
        self.save_disk(p, d);
        *self.disk_slot(d) = None;
        let disk = (Vfs { fss: p.filesystems() }).read(&path).map_err(|e| format!("{e:?}")).and_then(|b| {
            Disk::parse(&b).map_err(|e| format!("{e:?}"))
        });
        match disk {
            Ok(disk) => {
                self.machine.insert_disk(d, disk);
                *self.disk_slot(d) = Some(path);
            }
            Err(e) => self.fail(format!("{} : {e}", file_name(&path))),
        }
    }

    fn insert_tape<P: Platform>(&mut self, p: &mut P, path: String) {
        let img = (Vfs { fss: p.filesystems() })
            .read(&path)
            .map_err(|e| format!("{e:?}"))
            .and_then(|b| tzx::parse(&b).map_err(|e| format!("{e:?}")));
        match img {
            Ok(img) => {
                self.machine.insert_tape(img);
                self.config.tape = Some(path);
            }
            Err(e) => {
                self.config.tape = None;
                self.fail(format!("{} : {e}", file_name(&path)));
            }
        }
    }

    /// Premier `snapNNN.sna` libre. CD-SES-005.
    fn save_snapshot<P: Platform>(&mut self, p: &mut P) {
        let mut vfs = Vfs { fss: p.filesystems() };
        let dir = Kind::Snapshot.home();
        let names: Vec<String> = vfs.list(&dir).unwrap_or_default().into_iter().map(|e| e.name).collect();
        let Some(name) = (0..1000).map(|i| format!("snap{i:03}.sna")).find(|n| !names.contains(n)) else {
            return self.fail("plus de numero de snapshot libre".into());
        };
        let path = join(&dir, &name);
        match vfs.write(&path, &self.machine.snapshot().to_bytes()) {
            Ok(()) => self.message = Some(format!("snapshot : {name}")),
            Err(e) => self.fail(format!("{name} : {e:?}")),
        }
    }

    /// Exécute une commande du menu (ou de l'hôte). CD-SES-001 à 006.
    pub fn apply<P: Platform>(&mut self, p: &mut P, cmd: Command) -> Action {
        match cmd {
            Command::Resume => self.resume(),
            Command::Config(c) => {
                self.keyboard.layout = resolve_layout(c.layout, p.input().host_layout());
                self.keyboard.mode = c.kb_mode;
                self.keyboard.joy_keys = c.joy_keys;
                // CD-TAP-005 : seulement si le modèle a le son de cassette
                self.machine.hw.tape_sound = self.machine.hw.profile.tape_sound && c.tape_sound;
                if (c.scale, c.fullscreen) != (self.config.scale, self.config.fullscreen) {
                    p.video().set_display(c.scale, c.fullscreen);
                }
                self.config = c;
            }
            Command::Reset => {
                self.machine.reset();
                self.resume();
            }
            Command::PowerOn => {
                self.save_disk(p, 0);
                self.save_disk(p, 1);
                match build_machine(&mut Vfs { fss: p.filesystems() }, &self.config, self.rate) {
                    Ok(m) => {
                        self.machine = m;
                        self.keyboard.set_rom(self.machine.hw.mem.os_rom());
                        self.machine.hw.tape_sound &= self.config.tape_sound;
                        self.resume();
                        self.insert_config_media(p);
                    }
                    Err(e) => self.fail(e),
                }
            }
            Command::InsertDisk(d, path) => self.insert_disk(p, d, path),
            Command::EjectDisk(d) => {
                self.save_disk(p, d);
                *self.disk_slot(d) = None;
            }
            Command::InsertTape(path) => self.insert_tape(p, path),
            Command::EjectTape => {
                self.machine.hw.tape = Tape::default();
                self.config.tape = None;
            }
            Command::TapePlay => self.machine.hw.tape.play(),
            Command::TapeStop => self.machine.hw.tape.stop(),
            Command::TapeRewind => self.machine.hw.tape.rewind(0),
            Command::LoadSnapshot(path) => {
                let s = (Vfs { fss: p.filesystems() })
                    .read(&path)
                    .map_err(|e| format!("{e:?}"))
                    .and_then(|b| SnaState::parse(&b).map_err(|e| format!("{e:?}")));
                match s {
                    Ok(s) => {
                        self.machine.restore(&s);
                        self.frozen = self.machine.hw.fb.clone();
                        self.resume();
                    }
                    Err(e) => self.fail(format!("{} : {e}", file_name(&path))),
                }
            }
            Command::SaveSnapshot => self.save_snapshot(p),
            Command::SaveConfig => {
                let r = (Vfs { fss: p.filesystems() }).write(CONFIG_PATH, self.config.to_ini().as_bytes());
                self.message = Some(match r {
                    Ok(()) => {
                        self.saved = self.config.clone();
                        "configuration sauvee".into()
                    }
                    Err(e) => format!("config.ini : {e:?}"),
                });
            }
            Command::Quit => {
                self.shutdown(p);
                return Action::Quit;
            }
        }
        Action::Continue
    }

    /// État de la platine cassette pour le menu.
    fn tape_status(&self) -> TapeStatus {
        let t = &self.machine.hw.tape;
        TapeStatus {
            play: t.is_playing(),
            motor: self.machine.hw.ppi.cassette_motor(),
            block: t.block(),
            blocks: t.block_count(),
            at_end: t.at_end(),
        }
    }

    /// Bandeau en cours, s'il y en a un.
    pub fn banner(&self) -> Option<&str> {
        self.banner.as_ref().map(|b| b.0.as_str())
    }

    /// Bascule positionnel ↔ symbolique. CD-KBD-009.
    pub fn toggle_kb_mode(&mut self) {
        let mode = match self.config.kb_mode {
            KbMode::Symbolic => KbMode::Positional,
            KbMode::Positional => KbMode::Symbolic,
        };
        self.config.kb_mode = mode;
        self.keyboard.mode = mode;
        self.keyboard.release_all();
        let name = if mode == KbMode::Symbolic { "symbolique" } else { "positionnel" };
        self.banner = Some((format!("Clavier : {name}  (F11)"), BANNER_FRAMES));
    }

    /// Enregistre la configuration si elle a changé. CD-CFG-003.
    fn autosave<P: Platform>(&mut self, p: &mut P) {
        if !self.autosave || self.config == self.saved {
            return;
        }
        match (Vfs { fss: p.filesystems() }).write(CONFIG_PATH, self.config.to_ini().as_bytes()) {
            Ok(()) => self.saved = self.config.clone(),
            Err(e) => {
                self.message = Some(format!("config.ini : {e:?}"));
                self.autosave = false; // une seule tentative : pas d'écriture à chaque trame
            }
        }
    }

    /// Fin de session : disques modifiés réécrits, configuration enregistrée. CD-SES-004.
    pub fn shutdown<P: Platform>(&mut self, p: &mut P) {
        self.autosave(p);
        for d in 0..2 {
            if let Some(path) = self.disk_slot(d).clone() {
                self.save_disk(p, d);
                // le disque reste inséré (la session peut continuer, ex. sur le Pi)
                if let Ok(b) = (Vfs { fss: p.filesystems() }).read(&path) {
                    if let Ok(disk) = Disk::parse(&b) {
                        self.machine.insert_disk(d, disk);
                    }
                }
            }
        }
    }

    fn nav(&mut self, ev: InputEvent) -> Option<Nav> {
        match ev {
            InputEvent::KeyDown(hid) => match hid {
                0x52 => Some(Nav::Up),
                0x51 => Some(Nav::Down),
                0x50 => Some(Nav::Left),
                0x4F => Some(Nav::Right),
                0x28 | 0x58 | 0x2C => Some(Nav::Enter),
                0x29 | 0x2A => Some(Nav::Back),
                _ => None,
            },
            InputEvent::Joystick { pad, state } => {
                let prev = self.pads.get_mut(pad as usize)?;
                let new = state & !*prev;
                *prev = state;
                [(1, Nav::Up), (2, Nav::Down), (4, Nav::Left), (8, Nav::Right), (0x10, Nav::Enter), (0x20, Nav::Back)]
                    .into_iter()
                    .find(|&(b, _)| new & b != 0)
                    .map(|(_, n)| n)
            }
            _ => None,
        }
    }

    /// Une trame : entrées, émulation ou menu, son et image. CD-SES-002.
    pub fn frame<P: Platform>(&mut self, p: &mut P) -> Action {
        while let Some(ev) = p.input().poll() {
            match ev {
                InputEvent::Quit => {
                    self.shutdown(p);
                    return Action::Quit;
                }
                InputEvent::KeyDown(HID_MODE_KEY) => self.toggle_kb_mode(),
                InputEvent::KeyUp(HID_MODE_KEY) => {}
                InputEvent::KeyDown(HID_MENU_KEY) => {
                    if self.paused {
                        self.resume();
                    } else {
                        self.pause();
                    }
                }
                _ if self.paused => {
                    let Some(nav) = self.nav(ev) else { continue };
                    let st = Status {
                        config: &self.config,
                        tape: self.tape_status(),
                        message: self.message.as_deref(),
                        layout: self.keyboard.layout,
                    };
                    let cmd = self.menu.handle(nav, &st, &mut Vfs { fss: p.filesystems() });
                    if let Some(cmd) = cmd {
                        if self.apply(p, cmd) == Action::Quit {
                            return Action::Quit;
                        }
                    }
                }
                _ => {
                    if let InputEvent::Joystick { pad, state } = ev {
                        if let Some(prev) = self.pads.get_mut(pad as usize) {
                            *prev = state;
                        }
                    }
                    // Verr Num de la plate-forme s'il est connu, sinon suivi par le clavier. CD-API-004.
                    let num_lock = p.input().num_lock();
                    if let Some(n) = num_lock {
                        self.keyboard.num_lock = n;
                    }
                    self.keyboard.event(ev);
                    if let Some(n) = num_lock {
                        self.keyboard.num_lock = n;
                    }
                }
            }
        }

        if self.paused {
            let mut img = self.frozen.clone();
            if img.len() != self.machine.hw.fb.len() {
                img = self.machine.hw.fb.clone();
            }
            dim(&mut img);
            let st = Status {
                config: &self.config,
                tape: self.tape_status(),
                message: self.message.as_deref(),
                layout: self.keyboard.layout,
            };
            let (title, items, selected, footer) = self.menu.view(&st);
            let font = Font::from_os_rom(self.machine.hw.mem.os_rom());
            draw_menu(&mut img, font, &MenuView { title: &title, items: &items, selected, footer: &footer });
            self.show(p, &img);
        } else {
            let m = self.keyboard.matrix();
            for (l, (&k, &x)) in m.iter().zip(self.extra_keys.iter()).enumerate() {
                for b in 0..8 {
                    self.machine.key(l as u8, b, (k | x) & (1 << b) != 0);
                }
            }
            self.machine.run_frame();
            self.push_audio(p);
            match self.banner.take() {
                Some((text, left)) => {
                    let mut img = self.machine.hw.fb.clone();
                    draw_banner(&mut img, Font::from_os_rom(self.machine.hw.mem.os_rom()), &text);
                    self.show(p, &img);
                    if left > 1 {
                        self.banner = Some((text, left - 1));
                    }
                }
                None => {
                    let fb = core::mem::take(&mut self.machine.hw.fb);
                    self.show(p, &fb);
                    self.machine.hw.fb = fb;
                }
            }
        }
        p.video().present();
        self.autosave(p);
        Action::Continue
    }

    fn show<P: Platform>(&self, p: &mut P, img: &[u32]) {
        let size = p.video().size();
        output(img, p.video().back_buffer(), size, self.config.monitor, self.config.scanlines);
    }

    /// Son de la trame : volume, mono ou stéréo ; rien si la sortie a déjà 150 ms d'avance.
    fn push_audio<P: Platform>(&mut self, p: &mut P) {
        let samples = self.machine.take_samples();
        let a = p.audio();
        if a.queued() > self.rate as usize * 150 / 1000 {
            return;
        }
        let vol = self.config.volume as i32;
        let out: Vec<[i16; 2]> = samples
            .iter()
            .map(|&[l, r]| {
                let (l, r) = (l as i32 * vol / 10, r as i32 * vol / 10);
                if self.config.stereo {
                    [l as i16, r as i16]
                } else {
                    let m = ((l + r) / 2) as i16;
                    [m, m]
                }
            })
            .collect();
        a.push(&out);
    }
}

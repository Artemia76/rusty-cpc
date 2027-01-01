//! Session : la machine émulée sous le contrôle de l'hyperviseur, une trame à la fois.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-SES).

use crate::config::{language_label, resolve_language, resolve_layout, resolve_ui, rom_slots, Config, Language, CONFIG_PATH};
use crate::i18n::{tr, trf, Explain, Ui};
use crate::keyboard::{host_char, Keyboard};
use crate::keymap::{is_hotkey, HID_MENU_KEY};
use crate::menu::{Command, DriveStatus, Menu, Nav, PageId, Status, TapeStatus};
use crate::config::KbMode;
use crate::png;
use crate::roms;
use crate::ui::{dim, draw_banner, draw_debug_icon, draw_menu, output, DebugIcon, Font};
use crate::vfs::{file_name, join, next_side, parent, Kind, Vfs, ROOT};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use cpc_core::debug::Debugger;
use cpc_core::machine::{Machine, Roms, FRAME_LIMIT};
use cpc_core::memory::rom16;
use cpc_core::tape::Tape;
use cpc_formats::cpr::Cartridge;
use cpc_formats::dsk::{BlankFormat, Disk};
use cpc_formats::rom::strip_amsdos_header;
use cpc_formats::sna::SnaState;
use cpc_formats::tzx;
use cpc_formats::zip::crc32;
use platform_api::{Audio, Clock, DebugServer, FsError, Input, InputEvent, Platform, Video, PAD_MENU};

/// Résultat d'une trame. CD-SES-006.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    Quit,
    /// Redémarrer l'appareil (Pi). CD-API-006.
    Reboot,
}

/// Machine construite et ce qu'en affiche le menu. CD-SES-001.
pub struct Built {
    pub machine: Machine,
    /// ROMs d'extension ou Multiface illisibles : message, menu ouvert.
    pub warnings: Vec<String>,
    /// ROM système chargée. CD-ROM-004.
    pub system: SystemRom,
    /// Langue indisponible ou ROM système au contenu inattendu : bandeau, sans arrêt. CD-ROM-004.
    pub notice: Option<String>,
}

/// ROM système chargée, montrée par le menu Machine dans la langue de l'interface. CD-ROM-004.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemRom {
    /// Description de la ROM reconnue (`roms::KNOWN`).
    Known(&'static str),
    /// Nom du fichier d'une ROM inconnue.
    Unknown(String),
}

impl SystemRom {
    pub fn label(&self, ui: Ui) -> String {
        match self {
            SystemRom::Known(l) => tr(ui, l).into(),
            SystemRom::Unknown(name) => trf(ui, "{} (inconnue)", &[name]),
        }
    }
}

/// Fichier système : celui de l'utilisateur dans `dir`, sinon celui inclus. CD-ROM-003.
fn system_file(vfs: &mut Vfs, dir: &str, name: &str) -> Option<Vec<u8>> {
    vfs.read(&join(dir, name)).ok().or_else(|| roms::embedded(name).map(<[u8]>::to_vec))
}

/// Construction de la machine depuis la configuration, ROMs système dans la langue effective
/// `lang` ; messages dans la langue de l'interface `ui`. CD-SES-001, CD-SES-007, CD-ROM-003, CD-ROM-004.
pub fn build_machine(vfs: &mut Vfs, cfg: &Config, lang: Language, ui: Ui, rate: u32) -> Result<Built, String> {
    let read = |vfs: &mut Vfs, p: &str| vfs.read(p).map_err(|e| format!("{p} : {}", e.explain(ui)));
    // CD-FMT-040 : ROMs sans leur éventuel en-tête AMSDOS
    let rom = |d: Vec<u8>| strip_amsdos_header(&d).to_vec();
    let plus = cfg.model.profile().plus;
    let mut notes: Vec<String> = Vec::new();
    // CD-ROM-003 : fichier choisi, sinon celui du modèle dans la langue, sinon en anglais ;
    // chacun dans les dossiers de l'utilisateur, sinon inclus
    let (name, data) = match if plus { &cfg.cartridge } else { &cfg.rom } {
        Some(path) => (String::from(file_name(path)), read(vfs, path)?),
        None => {
            let home = if plus { Kind::Cartridge.home() } else { Kind::Rom.home() };
            let names = roms::candidates(cfg.model, lang);
            let (i, data) = names
                .iter()
                .enumerate()
                .find_map(|(i, n)| system_file(vfs, &home, n).map(|d| (i, d)))
                .ok_or_else(|| format!("{} : {}", join(&home, &names[0]), FsError::NotFound.explain(ui)))?;
            if i > 0 && cfg.language != Language::Auto {
                notes.push(trf(ui, "Pas de ROM {} : ROM anglaise", &[tr(ui, language_label(lang))]));
            }
            (names[i].clone(), data)
        }
    };
    let data = if plus { data } else { rom(data) };
    // CD-ROM-004 : ROM reconnue ; un fichier au nom d'une ROM connue doit en avoir le contenu
    let system = match roms::identify(&data) {
        Some(k) => SystemRom::Known(k.label),
        None => {
            if roms::KNOWN.iter().any(|k| k.file == name) {
                notes.push(trf(ui, "{} non reconnue (CRC {})", &[&name, &format!("{:08X}", crc32(&data))]));
            }
            SystemRom::Unknown(name.clone())
        }
    };
    let mut m = if plus {
        let cart = Cartridge::parse(&data).map_err(|e| format!("{name} : {}", e.explain(ui)))?;
        Machine::new(cfg.model, &Roms { os_basic: &[], amsdos: None, cartridge: Some(&cart) }, rate)
    } else {
        let ams = system_file(vfs, &Kind::Rom.home(), "amsdos.rom").map(rom);
        Machine::new(cfg.model, &Roms { os_basic: &data, amsdos: ams.as_deref(), cartridge: None }, rate)
    };
    // ROMs d'extension ; sur un Plus, carte de ROMs sur le connecteur d'extension (CD-MEM-011)
    let mut warnings = Vec::new();
    for (n, slot) in cfg.ext_roms.iter().enumerate().take(rom_slots(cfg.model)) {
        let Some(p) = slot else { continue };
        match vfs.read(p) {
            Ok(d) => m.hw.mem.set_upper_rom(n, rom16(strip_amsdos_header(&d))),
            Err(e) => warnings.push(format!("slot {n} : {} : {}", file_name(p), e.explain(ui))),
        }
    }
    // CD-MF2-010 : Multiface II
    if let Some(p) = &cfg.multiface {
        if let Err(e) = plug_multiface(vfs, &mut m, p, ui) {
            warnings.push(e);
        }
    }
    let notice = (!notes.is_empty()).then(|| notes.join(" ; "));
    Ok(Built { machine: m, warnings, system, notice })
}

/// Branche le Multiface II dont la ROM est `path`. CD-MF2-010.
fn plug_multiface(vfs: &mut Vfs, m: &mut Machine, path: &str, ui: Ui) -> Result<(), String> {
    if m.hw.profile.plus {
        return Err(tr(ui, "Multiface II : 464, 664 et 6128 seulement").into());
    }
    match vfs.read(path) {
        Ok(d) if m.attach_multiface(&d) => Ok(()),
        Ok(_) => Err(trf(ui, "{} : pas une ROM de Multiface II", &[file_name(path)])),
        Err(e) => Err(format!("{} : {}", file_name(path), e.explain(ui))),
    }
}

/// Activité du client du débogueur. CD-DBG-015.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebugActivity {
    /// Il débogue (état de départ).
    #[default]
    On,
    /// Il observe seulement.
    Off,
    /// Le programme qu'il déboguait est terminé.
    End,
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
    /// Déplacement maintenu dans le menu. CD-MNU-002.
    held: Option<Held>,
    /// Touches imposées par l'hôte (saisie automatique), ajoutées au clavier.
    pub extra_keys: [u8; 10],
    /// Enregistrement automatique de la configuration (CD-CFG-003) ; l'hôte peut le couper.
    pub autosave: bool,
    /// Dernière configuration enregistrée (ou lue).
    saved: Config,
    /// Bandeau affiché en marche et trames restantes. CD-UI-004.
    banner: Option<(String, u32)>,
    /// Touches Maj de l'hôte enfoncées (bit 0 gauche, bit 1 droite). CD-HOT-001.
    shift: u8,
    /// AltGr de l'hôte enfoncée (saisie d'un nom dans le menu). CD-MNU-006.
    altgr: bool,
    /// Configuration de la dernière mise sous tension (modèle et ROMs).
    built: Config,
    /// Langue effective et ROM système de la dernière mise sous tension. CD-ROM-002, CD-ROM-004.
    built_language: Language,
    system_rom: SystemRom,
    /// Langue effective de l'interface. CD-I18N-001.
    ui: Ui,
    /// Nom du prochain snapshot, relu à l'ouverture de la page Snapshots.
    next_snap: Option<String>,
    /// F9 maintenue : accélération. CD-HOT-010.
    turbo: bool,
    /// Rééchantillonnage du son. CD-SES-009.
    resampler: Resampler,
    /// Présent tant qu'un client de débogage est connecté. CD-DBG-010.
    pub debugger: Option<Debugger>,
    /// Ce que fait le client du débogueur, annoncé par lui. CD-DBG-015.
    pub debug_activity: DebugActivity,
    /// Port du serveur GDB pour cette session : celui de la configuration, ou de la ligne de
    /// commande, qui n'est pas enregistré. CD-DBG-016.
    pub debug_port: u16,
    /// Images présentées, pour animer le pictogramme. CD-DBG-015.
    debug_tick: u32,
    /// Heure de l'hôte au début de la trame précédente. CD-SES-014.
    last_frame: u64,
}

/// Rééchantillonnage linéaire continu d'une trame à l'autre. CD-SES-009.
#[derive(Clone, Debug)]
pub struct Resampler {
    /// Position (16.16) relative au dernier échantillon de la trame précédente (-1.0 à 0).
    pos: i64,
    prev: [i16; 2],
}

impl Default for Resampler {
    fn default() -> Self {
        Resampler { pos: -0x1_0000, prev: [0; 2] }
    }
}

impl Resampler {
    /// Rééchantillonne au pas `step` (16.16 : échantillons d'entrée par échantillon produit).
    pub fn run(&mut self, input: &[[i16; 2]], step: i64) -> Vec<[i16; 2]> {
        let n = input.len() as i64;
        let prev = self.prev;
        let at = |i: i64| if i < 0 { prev } else { input[i as usize] };
        let mut out = Vec::with_capacity(input.len() + 8);
        let mut pos = self.pos;
        while pos < (n - 1) << 16 {
            let i = pos >> 16;
            let f = (pos & 0xFFFF) as i32;
            let (a, b) = (at(i), at(i + 1));
            let mix = |x: i16, y: i16| (x as i32 + (((y as i32 - x as i32) * f) >> 16)) as i16;
            out.push([mix(a[0], b[0]), mix(a[1], b[1])]);
            pos += step;
        }
        if let Some(&last) = input.last() {
            self.pos = pos - (n << 16);
            self.prev = last;
        }
        out
    }

    /// Trame jetée : la suivante repart de son dernier échantillon.
    pub fn skip(&mut self, input: &[[i16; 2]]) {
        if let Some(&last) = input.last() {
            self.prev = last;
        }
    }
}

/// Réserve de son visée dans la file de la plate-forme. CD-SES-009.
pub const AUDIO_TARGET_MS: usize = 60;
/// Écart de débit maximal du rééchantillonnage : 0,5 % (en 1/65536).
const RATE_SPAN: i64 = 328;

/// Bascule du mode clavier. CD-KBD-009.
pub const HID_MODE_KEY: u8 = 0x44;
const BANNER_FRAMES: u32 = 100;

/// Raccourcis (usages HID). CD-HOT-003 à 011.
pub const HID_F1: u8 = 0x3A;
pub const HID_F2: u8 = 0x3B;
pub const HID_F3: u8 = 0x3C;
pub const HID_F4: u8 = 0x3D;
pub const HID_F5: u8 = 0x3E;
pub const HID_F6: u8 = 0x3F;
pub const HID_F7: u8 = 0x40;
pub const HID_F8: u8 = 0x41;
pub const HID_F9: u8 = 0x42;
pub const HID_F10: u8 = 0x43;
const HID_LSHIFT: u8 = 0xE1;
const HID_RSHIFT: u8 = 0xE5;
const HID_RALT: u8 = 0xE6;
const HID_BACKSPACE: u8 = 0x2A;
/// Durée d'une trame du CPC (µs).
const FRAME_US: u64 = 19_968;
/// Trames émulées par appel de `frame()` pendant l'accélération. CD-HOT-010.
pub const TURBO_FRAMES: usize = 5;
/// Menu, touche maintenue : délai avant la répétition, puis période d'une ligne et d'une page (µs). CD-MNU-002.
const REPEAT_DELAY: u64 = 400_000;
const REPEAT_LINE: u64 = 40_000;
const REPEAT_PAGE: u64 = 120_000;

/// D'où vient un déplacement maintenu : touche de l'hôte, ou bit d'une manette.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Key(u8),
    Pad(u8, u16),
}

/// Déplacement maintenu dans le menu. CD-MNU-002.
struct Held {
    source: Source,
    nav: Nav,
    /// Instant de la prochaine répétition (µs).
    next: u64,
}

impl Held {
    /// Seuls les déplacements se répètent.
    fn new(source: Source, nav: Nav, now: u64) -> Option<Held> {
        matches!(nav, Nav::Up | Nav::Down | Nav::PageUp | Nav::PageDown).then_some(Held { source, nav, next: now + REPEAT_DELAY })
    }

    /// Déplacement à répéter maintenant : un au plus par trame, sans rattrapage après un ralentissement.
    fn due(&mut self, now: u64) -> Option<Nav> {
        if now < self.next {
            return None;
        }
        let period = if matches!(self.nav, Nav::PageUp | Nav::PageDown) { REPEAT_PAGE } else { REPEAT_LINE };
        self.next += period;
        if self.next <= now {
            self.next = now + period;
        }
        Some(self.nav)
    }
}

/// Snapshot rapide (F6, F7). CD-HOT-008.
pub fn quick_snapshot_path() -> String {
    join(&Kind::Snapshot.home(), "rapide.sna")
}
/// Dossier des captures d'écran (F3). CD-HOT-005.
pub fn screenshot_dir() -> String {
    join(ROOT, "screenshots")
}

impl Session {
    /// Configuration enregistrée, ou celle par défaut. CD-CFG-002.
    pub fn load_config<P: Platform>(p: &mut P) -> Config {
        let mut vfs = Vfs { fss: p.filesystems() };
        vfs.read(CONFIG_PATH).ok().and_then(|d| String::from_utf8(d).ok()).map_or_else(Config::default, |t| Config::parse(&t))
    }

    /// CD-SES-001 : une ROM manquante est une erreur ; un média manquant ouvre le menu.
    /// Langue des menus que donnerait `config` sur cette plate-forme, pour les messages de l'hôte
    /// (aide, erreurs au démarrage). CD-I18N-003.
    pub fn interface_language<P: Platform>(p: &mut P, config: &Config) -> Ui {
        let layout = resolve_layout(config.layout, p.input().host_layout());
        resolve_ui(config.ui_language, p.input().host_language(), layout)
    }

    /// Langue effective des menus.
    pub fn ui(&self) -> Ui {
        self.ui
    }

    pub fn new<P: Platform>(p: &mut P, config: Config) -> Result<Session, String> {
        let rate = p.audio().sample_rate();
        let layout = resolve_layout(config.layout, p.input().host_layout());
        let language = resolve_language(config.language, layout);
        let ui = resolve_ui(config.ui_language, p.input().host_language(), layout);
        let Built { machine, warnings, system, notice } =
            build_machine(&mut Vfs { fss: p.filesystems() }, &config, language, ui, rate)?;
        let mut s = Session {
            machine,
            keyboard: Keyboard::new(layout, config.kb_mode, config.joy_keys),
            built_language: language,
            system_rom: system,
            ui,
            config,
            menu: Menu::new(),
            paused: false,
            message: None,
            frozen: Vec::new(),
            rate,
            pads: [0; 2],
            held: None,
            extra_keys: [0; 10],
            autosave: true,
            saved: Config::default(),
            banner: None,
            shift: 0,
            altgr: false,
            built: Config::default(),
            next_snap: None,
            turbo: false,
            resampler: Resampler::default(),
            debugger: None,
            debug_activity: DebugActivity::On,
            debug_port: 0,
            debug_tick: 0,
            last_frame: 0,
        };
        s.debug_port = s.config.gdb_port;
        s.saved = s.config.clone();
        s.built = s.config.clone();
        p.video().set_display(s.config.scale, s.config.fullscreen);
        s.keyboard.set_rom(s.machine.hw.mem.os_rom());
        s.machine.hw.tape_sound = s.config.tape_sound;
        s.insert_config_media(p);
        s.banner = notice.map(|n| (n, BANNER_FRAMES));
        if !warnings.is_empty() {
            s.fail(warnings.join(" ; "));
        }
        Ok(s)
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Arrêtée par le débogueur. CD-DBG-010.
    fn debug_stopped(&self) -> bool {
        self.debugger.as_ref().is_some_and(|d| d.stopped().is_some())
    }

    /// Image de la machine, entière même arrêtée au milieu d'une trame. CD-DBG-007.
    pub fn picture(&self) -> Vec<u32> {
        if self.debug_stopped() {
            self.machine.hw.still_image()
        } else {
            self.machine.hw.fb.clone()
        }
    }

    /// Pictogramme à montrer. CD-DBG-015.
    fn debug_icon(&self) -> Option<DebugIcon> {
        let stopped = self.debugger.as_ref()?.stopped().is_some();
        match (stopped, self.debug_activity) {
            (true, DebugActivity::End) => Some(DebugIcon::End),
            (true, _) => Some(DebugIcon::Pause),
            (false, DebugActivity::On) => Some(DebugIcon::Play),
            (false, _) => None,
        }
    }

    /// Page du menu affichée (None pour le navigateur de fichiers).
    pub fn menu_page(&self) -> Option<PageId> {
        self.menu.page()
    }

    /// Gel entre deux trames ; le menu s'ouvre sur sa page principale. CD-SES-002.
    pub fn pause(&mut self) {
        if !self.paused {
            self.paused = true;
            self.held = None;
            self.turbo = false;
            self.frozen = self.picture();
            self.keyboard.release_all();
            self.menu.reset();
        }
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.held = None;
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
                self.fail(format!("{} : {}", file_name(&path), e.explain(self.ui)));
            }
        }
    }

    /// Remplace la disquette par l'autre face du même jeu. CD-SES-008.
    fn flip_disk<P: Platform>(&mut self, p: &mut P, d: usize) {
        let letter = if d == 0 { 'A' } else { 'B' };
        let Some(path) = self.disk_slot(d).clone() else {
            return self.notify(trf(self.ui, "Pas de disquette en {}", &[&format!("{letter}")]));
        };
        let dir = parent(&path);
        let names: Vec<String> = (Vfs { fss: p.filesystems() })
            .list(&dir)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| !e.is_dir && Kind::Disk.accepts(&e.name))
            .map(|e| e.name)
            .collect();
        let Some(next) = next_side(&names, file_name(&path)) else {
            return self.notify(trf(self.ui, "Pas d'autre face pour {}", &[file_name(&path)]));
        };
        let next = join(&dir, &next);
        self.insert_disk(p, d, next.clone());
        if self.disk_slot(d).as_ref() == Some(&next) {
            self.notify(trf(self.ui, "Disque {} : {}", &[&format!("{letter}"), file_name(&next)]));
        }
    }

    fn insert_disk<P: Platform>(&mut self, p: &mut P, d: usize, path: String) {
        self.save_disk(p, d);
        *self.disk_slot(d) = None;
        let ui = self.ui;
        let disk = (Vfs { fss: p.filesystems() })
            .read(&path)
            .map_err(|e| e.explain(ui))
            .and_then(|b| Disk::parse(&b).map_err(|e| e.explain(ui)));
        match disk {
            Ok(disk) => {
                self.machine.insert_disk(d, disk);
                *self.disk_slot(d) = Some(path);
            }
            Err(e) => self.fail(format!("{} : {e}", file_name(&path))),
        }
    }

    /// Réécrit la cassette en CDT si elle a été enregistrée. CD-SES-010.
    fn save_tape<P: Platform>(&mut self, p: &mut P) {
        let Some(path) = self.config.tape.clone() else { return };
        if !self.machine.hw.tape.is_modified() {
            return;
        }
        let data = tzx::write(self.machine.hw.tape.save_image());
        if let Err(e) = (Vfs { fss: p.filesystems() }).write(&path, &data) {
            self.fail(format!("{} : {}", file_name(&path), e.explain(self.ui)));
        }
    }

    /// Le fichier existe-t-il déjà (nom comparé sans la casse) ?
    fn exists<P: Platform>(p: &mut P, path: &str) -> bool {
        let name = file_name(path);
        (Vfs { fss: p.filesystems() })
            .list(&parent(path))
            .is_ok_and(|v| v.iter().any(|e| e.name.eq_ignore_ascii_case(name)))
    }

    /// Crée un média vierge ; `false` (avec un message) si le fichier existe ou ne peut être écrit. CD-MNU-006.
    fn create<P: Platform>(&mut self, p: &mut P, path: &str, data: &[u8]) -> bool {
        if Self::exists(p, path) {
            self.fail(trf(self.ui, "{} existe deja", &[file_name(path)]));
            return false;
        }
        match (Vfs { fss: p.filesystems() }).write(path, data) {
            Ok(()) => true,
            Err(e) => {
                self.fail(format!("{} : {}", file_name(path), e.explain(self.ui)));
                false
            }
        }
    }

    fn insert_tape<P: Platform>(&mut self, p: &mut P, path: String) {
        self.save_tape(p);
        let ui = self.ui;
        let img = (Vfs { fss: p.filesystems() })
            .read(&path)
            .map_err(|e| e.explain(ui))
            .and_then(|b| tzx::parse(&b).map_err(|e| e.explain(ui)));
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
    fn free_snapshot<P: Platform>(p: &mut P) -> Option<String> {
        let names: Vec<String> =
            (Vfs { fss: p.filesystems() }).list(&Kind::Snapshot.home()).unwrap_or_default().into_iter().map(|e| e.name).collect();
        (0..1000).map(|i| format!("snap{i:03}.sna")).find(|n| !names.contains(n))
    }

    fn save_snapshot<P: Platform>(&mut self, p: &mut P) {
        self.next_snap = None;
        let Some(name) = Self::free_snapshot(p) else {
            return self.fail(tr(self.ui, "plus de numero de snapshot libre").into());
        };
        let mut vfs = Vfs { fss: p.filesystems() };
        let path = join(&Kind::Snapshot.home(), &name);
        match vfs.write(&path, &self.machine.snapshot().to_bytes()) {
            Ok(()) => self.message = Some(trf(self.ui, "snapshot : {}", &[&name])),
            Err(e) => self.fail(format!("{name} : {}", e.explain(self.ui))),
        }
    }

    /// Exécute une commande du menu (ou de l'hôte). CD-SES-001 à 006.
    pub fn apply<P: Platform>(&mut self, p: &mut P, cmd: Command) -> Action {
        match cmd {
            Command::Resume => self.resume(),
            Command::Config(c) => {
                self.keyboard.layout = resolve_layout(c.layout, p.input().host_layout());
                self.ui = resolve_ui(c.ui_language, p.input().host_language(), self.keyboard.layout);
                self.keyboard.mode = c.kb_mode;
                self.keyboard.joy_keys = c.joy_keys;
                // CD-PAD-004 : joysticks échangés, rien ne reste appuyé
                if c.joy_swap != self.config.joy_swap {
                    self.keyboard.release_all();
                    self.pads = [0; 2];
                }
                // CD-TAP-005
                self.machine.hw.tape_sound = c.tape_sound;
                if (c.scale, c.fullscreen) != (self.config.scale, self.config.fullscreen) {
                    p.video().set_display(c.scale, c.fullscreen);
                }
                // CD-MF2-010 : branché ou retiré tout de suite
                let mf = (c.multiface != self.config.multiface).then(|| c.multiface.clone());
                self.config = *c;
                match mf {
                    Some(Some(path)) => match plug_multiface(&mut Vfs { fss: p.filesystems() }, &mut self.machine, &path, self.ui) {
                        Ok(()) => self.notify(tr(self.ui, "Multiface II branche  (Maj+F12 : STOP)").into()),
                        Err(e) => self.notify(e),
                    },
                    Some(None) if !self.machine.detach_multiface() => {
                        self.notify(tr(self.ui, "Multiface en cours d'usage : retire a la mise sous tension").into())
                    }
                    _ => {}
                }
            }
            Command::Reset => {
                self.machine.reset();
                self.resume();
            }
            Command::PowerOn => {
                self.save_disk(p, 0);
                self.save_disk(p, 1);
                self.save_tape(p);
                let language = self.language();
                match build_machine(&mut Vfs { fss: p.filesystems() }, &self.config, language, self.ui, self.rate) {
                    Ok(Built { machine, warnings, system, notice }) => {
                        self.machine = machine;
                        self.built = self.config.clone();
                        self.built_language = language;
                        self.system_rom = system;
                        if let Some(n) = notice {
                            self.banner = Some((n, BANNER_FRAMES));
                        }
                        self.keyboard.set_rom(self.machine.hw.mem.os_rom());
                        self.machine.hw.tape_sound = self.config.tape_sound;
                        self.resume();
                        self.insert_config_media(p);
                        if !warnings.is_empty() {
                            self.fail(warnings.join(" ; "));
                        }
                    }
                    Err(e) => self.fail(e),
                }
            }
            Command::InsertDisk(d, path) => self.insert_disk(p, d, path),
            Command::FlipDisk(d) => self.flip_disk(p, d),
            Command::EjectDisk(d) => {
                let modified = self.machine.hw.fdc.disk(d).is_some_and(|k| k.modified);
                let name = self.disk_slot(d).as_deref().map(|p| String::from(file_name(p)));
                self.save_disk(p, d);
                *self.disk_slot(d) = None;
                let l = if d == 0 { 'A' } else { 'B' };
                if let (Some(name), None) = (name, &self.message) {
                    let l = format!("{l}");
                    self.notify(if modified {
                        trf(self.ui, "{} sauvee, lecteur {} vide", &[&name, &l])
                    } else {
                        trf(self.ui, "Lecteur {} vide", &[&l])
                    });
                }
            }
            Command::ProtectDisk(d, on) => {
                if let Some(k) = self.machine.hw.fdc.disk_mut(d) {
                    k.write_protected = on;
                    let l = if d == 0 { 'A' } else { 'B' };
                    let l = format!("{l}");
                    self.notify(if on {
                        trf(self.ui, "Disque {} protege en ecriture", &[&l])
                    } else {
                        trf(self.ui, "Disque {} : ecriture permise", &[&l])
                    });
                }
            }
            Command::InsertTape(path) => self.insert_tape(p, path),
            Command::NewDisk(d, path, format) => {
                if self.create(p, &path, &Disk::blank(format).to_edsk()) {
                    self.insert_disk(p, d, path.clone());
                    let f = if format == BlankFormat::Data { "DATA" } else { "SYSTEM" };
                    self.notify(format!("{} ({f})", trf(self.ui, "Disque {} : {}", &[if d == 0 { "A" } else { "B" }, file_name(&path)])));
                }
            }
            Command::NewTape(path) => {
                if self.create(p, &path, &tzx::write(&Default::default())) {
                    self.insert_tape(p, path.clone());
                    self.notify(trf(self.ui, "Cassette vierge : {}", &[file_name(&path)]));
                }
            }
            Command::TapeRecord => {
                if self.config.tape.is_some() {
                    self.machine.hw.tape.record();
                }
            }
            Command::EjectTape => {
                let saved = self.machine.hw.tape.is_modified();
                let name = self.config.tape.as_deref().map(|p| String::from(file_name(p)));
                self.save_tape(p);
                self.machine.hw.tape = Tape::default();
                self.config.tape = None;
                if let (Some(name), None) = (name, &self.message) {
                    self.notify(if saved { trf(self.ui, "{} sauvee, platine vide", &[&name]) } else { tr(self.ui, "Platine vide").into() });
                }
            }
            Command::TapePlay => self.machine.hw.tape.play(),
            Command::TapeStop => self.machine.hw.tape.stop(),
            Command::TapeRewind => self.machine.hw.tape.rewind(0),
            Command::LoadSnapshot(path) => {
                let ui = self.ui;
                let s = (Vfs { fss: p.filesystems() })
                    .read(&path)
                    .map_err(|e| e.explain(ui))
                    .and_then(|b| SnaState::parse(&b).map_err(|e| e.explain(ui)));
                match s {
                    Ok(s) => {
                        self.machine.restore(&s);
                        self.frozen = self.picture();
                        self.resume();
                    }
                    Err(e) => self.fail(format!("{} : {e}", file_name(&path))),
                }
            }
            Command::SaveSnapshot => self.save_snapshot(p),
            Command::QuickSave => {
                let r = (Vfs { fss: p.filesystems() }).write(&quick_snapshot_path(), &self.machine.snapshot().to_bytes());
                self.notify(match r {
                    Ok(()) => tr(self.ui, "Snapshot rapide sauve  (F6)").into(),
                    Err(e) => format!("rapide.sna : {}", e.explain(self.ui)),
                });
            }
            Command::QuickLoad => match (Vfs { fss: p.filesystems() }).read(&quick_snapshot_path()) {
                Err(FsError::NotFound) => self.notify(tr(self.ui, "Pas de snapshot rapide (F6)").into()),
                _ => {
                    self.apply(p, Command::LoadSnapshot(quick_snapshot_path()));
                    if !self.paused {
                        self.notify(tr(self.ui, "Snapshot rapide charge  (F7)").into());
                    }
                }
            },
            Command::SaveConfig => {
                let r = (Vfs { fss: p.filesystems() }).write(CONFIG_PATH, self.config.to_ini().as_bytes());
                self.message = Some(match r {
                    Ok(()) => {
                        self.saved = self.config.clone();
                        tr(self.ui, "configuration sauvee").into()
                    }
                    Err(e) => format!("config.ini : {}", e.explain(self.ui)),
                });
            }
            // CD-MNU-007
            Command::OpenMediaFolder => {
                let ok = p.open_media_folder();
                self.message = Some(tr(self.ui, if ok { "dossier des medias ouvert" } else { "impossible d'ouvrir le dossier" }).into());
            }
            // CD-DBG-016
            Command::DebugServer(on) => {
                self.set_debug_server(p, on.then_some(self.debug_port));
            }
            Command::DebugPort(port) => {
                let open = matches!(p.debug_server(), DebugServer::On(_));
                if !open || self.set_debug_server(p, Some(port)) {
                    self.debug_port = port;
                    self.config.gdb_port = port;
                }
            }
            Command::Quit => {
                self.shutdown(p);
                return Action::Quit;
            }
            Command::Reboot => {
                self.shutdown(p);
                return Action::Reboot;
            }
        }
        Action::Continue
    }

    /// Ouvre, déplace ou arrête le serveur GDB ; son client éventuel est déconnecté et la machine
    /// libérée. Faux, avec un message, si le port est refusé : rien n'a changé. CD-DBG-016.
    fn set_debug_server<P: Platform>(&mut self, p: &mut P, port: Option<u16>) -> bool {
        let before = p.debug_server();
        let ok = p.set_debug_server(port);
        if !ok {
            self.message = Some(trf(self.ui, "port {} indisponible", &[&format!("{}", port.unwrap_or(0))]));
        } else if p.debug_server() != before {
            self.debugger = None;
        }
        ok
    }

    /// État de la platine cassette pour le menu.
    fn tape_status(&self) -> TapeStatus {
        let t = &self.machine.hw.tape;
        TapeStatus {
            play: t.is_playing(),
            recording: t.is_recording(),
            motor: self.machine.hw.ppi.cassette_motor(),
            block: t.block(),
            blocks: t.block_count(),
            at_end: t.at_end(),
        }
    }

    /// État des lecteurs de disquette pour le menu.
    fn drive_status(&self) -> [DriveStatus; 2] {
        [0, 1].map(|d| {
            self.machine.hw.fdc.disk(d).map_or(DriveStatus::default(), |k| DriveStatus {
                modified: k.modified,
                protected: k.write_protected,
            })
        })
    }

    /// ROM système chargée à la dernière mise sous tension, dans la langue de l'interface. CD-ROM-004.
    pub fn system_rom(&self) -> String {
        self.system_rom.label(self.ui)
    }

    /// Langue effective des ROMs système. CD-ROM-002.
    fn language(&self) -> Language {
        resolve_language(self.config.language, self.keyboard.layout)
    }

    /// Modèle ou ROMs changés depuis la dernière mise sous tension (dont la langue effective,
    /// quand les ROMs système sont celles du modèle). CD-ROM-002.
    fn power_pending(&self) -> bool {
        let (a, b) = (&self.built, &self.config);
        let by_language = if b.model.profile().plus { b.cartridge.is_none() } else { b.rom.is_none() };
        a.model != b.model
            || a.rom != b.rom
            || a.cartridge != b.cartridge
            || a.ext_roms != b.ext_roms
            || (by_language && self.language() != self.built_language)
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
        let name = tr(self.ui, if mode == KbMode::Symbolic { "symbolique" } else { "positionnel" });
        self.banner = Some((trf(self.ui, "Clavier : {}  (F11)", &[name]), BANNER_FRAMES));
    }

    /// Retour d'un raccourci : bandeau en marche, pied du menu en pause. CD-HOT-002 (aussi pour les fichiers déposés, CD-DSK-018).
    pub fn notify(&mut self, text: String) {
        if self.paused {
            self.message = Some(text);
        } else {
            self.banner = Some((text, BANNER_FRAMES));
        }
    }

    /// Capture de l'image affichée en PNG. CD-HOT-005.
    fn screenshot<P: Platform>(&mut self, p: &mut P) {
        let src = if self.paused && self.frozen.len() == self.machine.hw.fb.len() { self.frozen.clone() } else { self.picture() };
        let (w, h) = (cpc_core::machine::FB_W, 2 * cpc_core::machine::FB_H);
        let mut img = alloc::vec![0u32; w * h];
        output(&src, &mut img, (w, h), self.config.monitor, self.config.scanlines);
        let mut vfs = Vfs { fss: p.filesystems() };
        let dir = screenshot_dir();
        let names: Vec<String> = vfs.list(&dir).unwrap_or_default().into_iter().map(|e| e.name).collect();
        let Some(name) = (0..1000).map(|i| format!("ecran{i:03}.png")).find(|n| !names.contains(n)) else {
            return self.notify(tr(self.ui, "plus de numero de capture libre").into());
        };
        let text = match vfs.write(&join(&dir, &name), &png::encode(&img, w, h)) {
            Ok(()) => trf(self.ui, "Capture : {}", &[&name]),
            Err(e) => format!("{name} : {}", e.explain(self.ui)),
        };
        self.notify(text);
    }

    /// Maj+F12 : bouton STOP du Multiface II. CD-MF2-011.
    fn multiface_stop(&mut self) {
        self.resume();
        let text = match &self.machine.hw.mf2 {
            None => tr(self.ui, "Pas de Multiface (menu Machine)"),
            Some(m) if m.stop => tr(self.ui, "Multiface deja actif"),
            Some(_) => {
                self.machine.multiface_stop();
                self.keyboard.release_all();
                tr(self.ui, "STOP du Multiface  (Maj+F12)")
            }
        };
        self.notify(text.into());
    }

    /// Touches F1 à F10. CD-HOT-003 à 011.
    fn hotkey<P: Platform>(&mut self, p: &mut P, hid: u8) {
        self.held = None;
        let ui = self.ui;
        let on_off = |b: bool| tr(ui, if b { "oui" } else { "non" });
        match hid {
            HID_F1 => {
                self.pause();
                self.menu.open(PageId::Help);
            }
            // CD-API-007 : sans effet là où l'image est toujours en plein écran
            HID_F2 if p.fullscreen_only() => {}
            HID_F2 => {
                let c = Config { fullscreen: !self.config.fullscreen, ..self.config.clone() };
                self.apply(p, Command::Config(Box::new(c)));
                self.notify(trf(ui, "Plein ecran : {}  (F2)", &[on_off(self.config.fullscreen)]));
            }
            HID_F3 => self.screenshot(p),
            HID_F4 => {
                if self.config.tape.is_none() {
                    return self.notify(tr(ui, "Pas de cassette  (F4)").into());
                }
                let t = &self.machine.hw.tape;
                let cmd = if t.is_playing() || t.is_recording() { Command::TapeStop } else { Command::TapePlay };
                self.apply(p, cmd);
                let state = tr(ui, if self.machine.hw.tape.is_playing() { "enfoncee" } else { "relevee" });
                self.notify(trf(ui, "Touche PLAY : {}  (F4)", &[state]));
            }
            HID_F5 if self.shift != 0 => {
                self.apply(p, Command::Reset);
                self.notify(tr(ui, "Reset  (Maj+F5)").into());
            }
            HID_F5 => self.notify(tr(ui, "Reset : Maj+F5").into()),
            HID_F6 => {
                self.apply(p, Command::QuickSave);
            }
            HID_F7 => {
                self.apply(p, Command::QuickLoad);
            }
            HID_F8 => {
                let c = Config { joy_keys: !self.config.joy_keys, ..self.config.clone() };
                self.apply(p, Command::Config(Box::new(c)));
                self.keyboard.release_all();
                self.notify(trf(ui, "Joystick au clavier : {}  (F8)", &[on_off(self.config.joy_keys)]));
            }
            HID_F9 => self.turbo = !self.paused,
            HID_F10 if self.shift != 0 => {
                self.apply(p, Command::FlipDisk(0));
            }
            HID_F10 => {
                self.pause();
                self.menu.open(PageId::Media);
            }
            _ => {}
        }
    }

    /// Enregistre la configuration si elle a changé. CD-CFG-003.
    fn autosave<P: Platform>(&mut self, p: &mut P) {
        if !self.autosave || self.config == self.saved {
            return;
        }
        match (Vfs { fss: p.filesystems() }).write(CONFIG_PATH, self.config.to_ini().as_bytes()) {
            Ok(()) => self.saved = self.config.clone(),
            Err(e) => {
                self.message = Some(format!("config.ini : {}", e.explain(self.ui)));
                self.autosave = false; // une seule tentative : pas d'écriture à chaque trame
            }
        }
    }

    /// Fin de session : disques modifiés réécrits, configuration enregistrée. CD-SES-004.
    pub fn shutdown<P: Platform>(&mut self, p: &mut P) {
        self.autosave(p);
        // la cassette reste insérée (et l'enregistrement en cours continue)
        self.save_tape(p);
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

    /// Touche de l'hôte → navigation ; caractère quand le menu attend un nom. CD-MNU-002, CD-MNU-006.
    /// Un déplacement est retenu pour être répété tant que sa touche est maintenue.
    fn nav(&mut self, ev: InputEvent, now: u64) -> Option<Nav> {
        let released = match (ev, self.held.as_ref().map(|h| h.source)) {
            (InputEvent::KeyUp(h), Some(Source::Key(k))) => h == k,
            (InputEvent::Joystick { pad, state }, Some(Source::Pad(p, bit))) => pad == p && state & bit == 0,
            _ => false,
        };
        if released {
            self.held = None;
        }
        let (source, nav) = self.nav_press(ev)?;
        self.held = Held::new(source, nav, now);
        Some(nav)
    }

    /// Appui de l'hôte : sa source et la navigation demandée.
    fn nav_press(&mut self, ev: InputEvent) -> Option<(Source, Nav)> {
        let text = self.menu.wants_text();
        match ev {
            InputEvent::KeyDown(hid) => match hid {
                0x52 => Some(Nav::Up),
                0x51 => Some(Nav::Down),
                0x4B => Some(Nav::PageUp),
                0x4E => Some(Nav::PageDown),
                0x50 => Some(Nav::Left),
                0x4F => Some(Nav::Right),
                0x28 | 0x58 => Some(Nav::Enter),
                0x2C if !text => Some(Nav::Enter),
                0x29 => Some(Nav::Back),
                HID_BACKSPACE => Some(Nav::Erase),
                // pavé numérique : 1 à 9 puis 0. CD-MNU-002
                0x59..=0x62 if text => char::from_digit((hid as u32 - 0x58) % 10, 10).map(Nav::Char),
                _ if text => host_char(self.keyboard.layout, hid, self.shift != 0, self.altgr).map(Nav::Char),
                _ => None,
            }
            .map(|n| (Source::Key(hid), n)),
            InputEvent::Joystick { pad, state } => {
                let prev = self.pads.get_mut(pad as usize)?;
                let new = state & !*prev;
                *prev = state;
                [(1, Nav::Up), (2, Nav::Down), (4, Nav::Left), (8, Nav::Right), (0x10, Nav::Enter), (0x20, Nav::Back)]
                    .into_iter()
                    .find(|&(b, _)| new & b != 0)
                    .map(|(b, n)| (Source::Pad(pad, b), n))
            }
            _ => None,
        }
    }

    /// Une trame du CPC, coupée aux instants où la matrice du clavier change. CD-SES-014.
    /// Un arrêt du débogueur la termine aussitôt. CD-DBG-010.
    fn run_frame(&mut self) {
        let (t0, k0) = (self.machine.hw.us, self.keyboard.now);
        self.machine.start_frame();
        loop {
            let m = self.keyboard.matrix();
            for (l, (&k, &x)) in m.iter().zip(self.extra_keys.iter()).enumerate() {
                for b in 0..8 {
                    self.machine.key(l as u8, b, (k | x) & (1 << b) != 0);
                }
            }
            let next = self.keyboard.next_change().map_or(FRAME_LIMIT, |t| (t - k0).min(FRAME_LIMIT));
            let done = match self.debugger.as_mut() {
                Some(d) => self.machine.run_until_debug(t0 + next, d),
                None => self.machine.run_until(t0 + next),
            };
            let len = self.machine.hw.us - t0;
            self.keyboard.now = k0 + len;
            if done || len >= FRAME_LIMIT {
                return;
            }
        }
    }

    /// Une trame : entrées, émulation ou menu, son et image. CD-SES-002.
    pub fn frame<P: Platform>(&mut self, p: &mut P) -> Action {
        // CD-SES-014 : les événements datés depuis la trame précédente gardent leur place dans celle-ci
        let now = p.clock().micros();
        let span = now.saturating_sub(self.last_frame).min(FRAME_US);
        self.last_frame = now;
        let offset = |t: u64| {
            let after = (t + span).saturating_sub(now).min(span);
            (after * FRAME_US).checked_div(span).unwrap_or(0).min(FRAME_US - 1)
        };
        while let Some((ev, time)) = p.input().poll_timed() {
            // CD-PAD-004 : joysticks échangés, puis Start (front montant) = F12
            let ev = match ev {
                InputEvent::Joystick { pad, state } if pad < 2 && self.config.joy_swap => InputEvent::Joystick { pad: pad ^ 1, state },
                e => e,
            };
            let menu_edge = matches!(ev, InputEvent::Joystick { pad, state }
                if self.pads.get(pad as usize).is_some_and(|&prev| state & PAD_MENU != 0 && prev & PAD_MENU == 0));
            // CD-HOT-001 : état des touches Maj de l'hôte, en marche comme en pause
            if let InputEvent::KeyDown(h) | InputEvent::KeyUp(h) = ev {
                if h == HID_RALT {
                    self.altgr = matches!(ev, InputEvent::KeyDown(_));
                }
                if h == HID_LSHIFT || h == HID_RSHIFT {
                    let bit = if h == HID_LSHIFT { 1 } else { 2 };
                    if matches!(ev, InputEvent::KeyDown(_)) {
                        self.shift |= bit;
                    } else {
                        self.shift &= !bit;
                    }
                }
            }
            match ev {
                InputEvent::Quit => {
                    self.shutdown(p);
                    return Action::Quit;
                }
                InputEvent::KeyDown(HID_MODE_KEY) => self.toggle_kb_mode(),
                InputEvent::KeyUp(HID_MODE_KEY) => {}
                InputEvent::KeyDown(HID_MENU_KEY) if self.shift != 0 => self.multiface_stop(),
                InputEvent::KeyDown(HID_MENU_KEY) => {
                    if self.paused {
                        self.resume();
                    } else {
                        self.pause();
                    }
                }
                InputEvent::Joystick { pad, state } if menu_edge => {
                    self.pads[pad as usize] = state;
                    if self.paused {
                        self.resume();
                    } else {
                        self.pause();
                    }
                }
                InputEvent::KeyDown(h) if is_hotkey(h) => self.hotkey(p, h),
                InputEvent::KeyUp(h) if is_hotkey(h) => {
                    if h == HID_F9 {
                        self.turbo = false;
                    }
                }
                _ if self.paused => {
                    let Some(nav) = self.nav(ev, now) else { continue };
                    // un message reste affiché jusqu'à la touche suivante
                    self.message = None;
                    let (tape, drives, power_pending) = (self.tape_status(), self.drive_status(), self.power_pending());
                    let names = p.input().pad_names();
                    let rom = self.system_rom();
                    let (media_folder, places) = (p.media_folder(), p.places());
                    let st = Status {
                        config: &self.config,
                        tape,
                        drives,
                        power_pending,
                        next_snapshot: self.next_snap.as_deref(),
                        message: None,
                        layout: self.keyboard.layout,
                        language: self.language(),
                        rom: &rom,
                        ui: self.ui,
                        power_menu: p.power_menu(),
                        fullscreen_only: p.fullscreen_only(),
                        pads: [names[0].as_deref(), names[1].as_deref()],
                        media_folder: media_folder.as_deref(),
                        places: &places,
                        debug: p.debug_server(),
                        debug_port: self.debug_port,
                        debug_client: self.debugger.is_some(),
                    };
                    let cmd = self.menu.handle(nav, &st, &mut Vfs { fss: p.filesystems() });
                    if let Some(cmd) = cmd {
                        let action = self.apply(p, cmd);
                        if action != Action::Continue {
                            return action;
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
                    match ev {
                        // joysticks : sans attendre, la réactivité prime. CD-SES-014
                        InputEvent::Joystick { .. } => self.keyboard.event(ev),
                        InputEvent::KeyDown(h) | InputEvent::KeyUp(h) if self.keyboard.is_joy(h) => self.keyboard.event(ev),
                        _ => self.keyboard.schedule(ev, time.map_or(0, offset), num_lock),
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
            match self.menu.page() {
                Some(PageId::Snapshots) if self.next_snap.is_none() => self.next_snap = Self::free_snapshot(p),
                Some(PageId::Snapshots) => {}
                _ => self.next_snap = None,
            }
            let (tape, drives, power_pending) = (self.tape_status(), self.drive_status(), self.power_pending());
            let names = p.input().pad_names();
            let rom = self.system_rom();
            let (media_folder, places) = (p.media_folder(), p.places());
            let st = Status {
                config: &self.config,
                tape,
                drives,
                power_pending,
                next_snapshot: self.next_snap.as_deref(),
                message: self.message.as_deref(),
                layout: self.keyboard.layout,
                language: self.language(),
                rom: &rom,
                ui: self.ui,
                power_menu: p.power_menu(),
                fullscreen_only: p.fullscreen_only(),
                pads: [names[0].as_deref(), names[1].as_deref()],
                media_folder: media_folder.as_deref(),
                places: &places,
                debug: p.debug_server(),
                debug_port: self.debug_port,
                debug_client: self.debugger.is_some(),
            };
            if let Some(nav) = self.held.as_mut().and_then(|h| h.due(now)) {
                self.menu.repeat(nav, &st);
            }
            let view = self.menu.view(&st);
            let font = Font::from_os_rom(self.machine.hw.mem.os_rom());
            draw_menu(&mut img, font, &view);
            self.show(p, &img);
        } else if self.debug_stopped() {
            // CD-DBG-010 : rien n'est émulé
            let mut img = self.picture();
            if let Some(icon) = self.debug_icon() {
                draw_debug_icon(&mut img, icon, self.debug_tick);
            }
            self.show(p, &img);
        } else {
            // état au début de la trame : un arrêt passé aussitôt par le client ne se voit pas
            let icon = self.debug_icon();
            // CD-HOT-010 : plusieurs trames, son coupé, pendant l'accélération
            let n = if self.turbo { TURBO_FRAMES } else { 1 };
            for _ in 0..n {
                self.run_frame();
                if self.turbo {
                    self.machine.take_samples();
                } else {
                    self.push_audio(p);
                }
                if self.debug_stopped() {
                    break;
                }
            }
            if self.turbo {
                self.banner = Some((trf(self.ui, ">> Acceleration x{}  (F9)", &[&format!("{TURBO_FRAMES}")]), 1));
            }
            match (self.banner.take(), icon) {
                (None, Some(icon)) => {
                    let mut img = self.machine.hw.fb.clone();
                    draw_debug_icon(&mut img, icon, self.debug_tick);
                    self.show(p, &img);
                }
                (Some((text, left)), icon) => {
                    let mut img = self.machine.hw.fb.clone();
                    draw_banner(&mut img, Font::from_os_rom(self.machine.hw.mem.os_rom()), &text);
                    if let Some(icon) = icon {
                        draw_debug_icon(&mut img, icon, self.debug_tick);
                    }
                    self.show(p, &img);
                    if left > 1 {
                        self.banner = Some((text, left - 1));
                    }
                }
                (None, None) => {
                    let fb = core::mem::take(&mut self.machine.hw.fb);
                    self.show(p, &fb);
                    self.machine.hw.fb = fb;
                }
            }
        }
        p.video().present();
        self.debug_tick = self.debug_tick.wrapping_add(1);
        self.autosave(p);
        Action::Continue
    }

    fn show<P: Platform>(&self, p: &mut P, img: &[u32]) {
        let size = p.video().size();
        output(img, p.video().back_buffer(), size, self.config.monitor, self.config.scanlines);
    }

    /// Le son manque : l'hôte doit émuler la trame suivante sans attendre. CD-SES-009.
    pub fn audio_low<P: Platform>(&self, p: &mut P) -> bool {
        !self.paused && !self.turbo && !self.debug_stopped() && p.audio().queued() < self.rate as usize * AUDIO_TARGET_MS / 2000
    }

    /// Son de la trame : réserve de 60 ms tenue par un léger rééchantillonnage (±0,5 %),
    /// volume, mono ou stéréo ; jeté au-delà de 4 fois la réserve. CD-SES-009.
    fn push_audio<P: Platform>(&mut self, p: &mut P) {
        let samples = self.machine.take_samples();
        let target = (self.rate as usize * AUDIO_TARGET_MS / 1000) as i64;
        let queued = p.audio().queued() as i64;
        if queued > 4 * target {
            self.resampler.skip(&samples);
            return;
        }
        // file basse → pas plus court → plus d'échantillons
        let err = (target - queued).clamp(-target, target);
        let step = 0x1_0000 - RATE_SPAN * err / target;
        let samples = self.resampler.run(&samples, step);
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
        p.audio().push(&out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-SES-009
    #[test]
    fn audio_rate_control() {
        // pas unité : même son, retardé d'un échantillon, continu d'une trame à l'autre
        let ramp: Vec<[i16; 2]> = (0..882).map(|i| [i as i16, -(i as i16)]).collect();
        let mut r = Resampler::default();
        let a = r.run(&ramp, 0x1_0000);
        assert_eq!(a.len(), 882);
        assert_eq!((a[0], a[1], a[881]), ([0, 0], [0, 0], [880, -880]));
        let next: Vec<[i16; 2]> = (882..1764).map(|i| [i as i16, -(i as i16)]).collect();
        let b = r.run(&next, 0x1_0000);
        assert_eq!((b[0], b[881]), ([881, -881], [1762, -1762]), "pas de saut entre trames");

        // ±0,5 % : sur 100 trames, environ 440 échantillons de plus ou de moins, sans cassure de la rampe
        for step in [0x1_0000 - RATE_SPAN, 0x1_0000 + RATE_SPAN] {
            let expected = 88_200 * 0x1_0000 / step; // 88 644 ou 87 760 : ±0,5 %
            let mut r = Resampler::default();
            let mut total = 0usize;
            let mut last = None::<i32>;
            for f in 0..100 {
                let input: Vec<[i16; 2]> = (0..882).map(|i| [((f * 882 + i) / 4) as i16; 2]).collect();
                for s in r.run(&input, step) {
                    let v = s[0] as i32;
                    if let Some(l) = last {
                        assert!((0..=1).contains(&(v - l)), "rampe continue : {l} → {v}");
                    }
                    last = Some(v);
                    total += 1;
                }
            }
            assert!((total as i64 - expected).abs() <= 2, "pas {step:#X} : {total} échantillons");
        }

        // trame jetée : la suivante repart de son dernier échantillon
        let mut r = Resampler::default();
        r.skip(&[[5, 5], [7, 7]]);
        assert_eq!(r.run(&[[9, 9]], 0x1_0000)[0], [7, 7]);
    }
}

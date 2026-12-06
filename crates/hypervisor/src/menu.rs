//! Menus de l'hyperviseur : machine à états qui produit des commandes.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-MNU).

use crate::config::{layout_name, model_name, rom_slots, Config, KbMode, Layout, Monitor, LAYOUTS, MODELS};
use crate::vfs::{file_name, join, parent, Kind, Vfs};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use cpc_formats::dsk::BlankFormat;
use platform_api::DirEntry;

/// Touches de navigation. CD-MNU-002.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
}

/// Ce que le menu demande à la session. CD-MNU-004.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Resume,
    /// Nouvelle configuration (réglages, ROM, cartouche, modèle, slots).
    Config(Box<Config>),
    Reset,
    PowerOn,
    InsertDisk(usize, String),
    EjectDisk(usize),
    /// Autre face du jeu dans le même lecteur. CD-SES-008.
    FlipDisk(usize),
    InsertTape(String),
    /// Disquette vierge créée au chemin donné puis insérée ; refusée si le fichier existe. CD-MNU-006.
    NewDisk(usize, String, BlankFormat),
    /// Cassette vierge créée au chemin donné puis insérée ; refusée si le fichier existe. CD-MNU-006.
    NewTape(String),
    EjectTape,
    TapePlay,
    /// Touches REC et PLAY. CD-TAP-006.
    TapeRecord,
    TapeStop,
    TapeRewind,
    LoadSnapshot(String),
    SaveSnapshot,
    SaveConfig,
    Quit,
    /// Redémarrer l'appareil (Pi). CD-API-006.
    Reboot,
}

/// État de la platine cassette montré par le menu (CD-MNU-001).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TapeStatus {
    /// Touche PLAY enfoncée.
    pub play: bool,
    /// Touches REC et PLAY enfoncées. CD-TAP-006.
    pub recording: bool,
    /// Moteur en marche (piloté par le CPC).
    pub motor: bool,
    /// Bloc en cours (à partir de 0) et nombre de blocs ; fin de bande.
    pub block: usize,
    pub blocks: usize,
    pub at_end: bool,
}

/// État de la session montré par le menu.
pub struct Status<'a> {
    pub config: &'a Config,
    pub tape: TapeStatus,
    pub message: Option<&'a str>,
    /// Agencement effectif (celui de la plate-forme si le réglage est `auto`).
    pub layout: Layout,
    /// Éteindre et Redémarrer au lieu de Quitter (Pi). CD-API-006.
    pub power_menu: bool,
}

/// Destination d'un fichier choisi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Disk(usize),
    Tape,
    Snapshot,
    Rom,
    Cartridge,
    /// Slot de ROM d'extension (CD-MNU-005).
    Slot(usize),
    /// ROM du Multiface II (CD-MF2-010).
    Multiface,
}

impl Target {
    fn kind(self) -> Kind {
        match self {
            Target::Disk(_) => Kind::Disk,
            Target::Tape => Kind::Tape,
            Target::Snapshot => Kind::Snapshot,
            Target::Rom | Target::Slot(_) | Target::Multiface => Kind::Rom,
            Target::Cartridge => Kind::Cartridge,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Model,
    Layout,
    KbMode,
    JoyKeys,
    Monitor,
    Scanlines,
    Scale,
    Fullscreen,
    Volume,
    Stereo,
    TapeSound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageId {
    Main,
    Machine,
    Media,
    Keyboard,
    Video,
    Audio,
    System,
    /// Liste des raccourcis (CD-HOT-003).
    Help,
    /// ROMs d'extension (CD-MNU-005).
    Roms,
}

/// Raccourcis affichés par la page d'aide (CD-HOT-003).
pub const HELP: [&str; 14] = [
    "F1      Aide (cette page)",
    "F2      Plein ecran",
    "F3      Capture d'ecran",
    "F4      Touche PLAY de la cassette",
    "Maj+F5  Reset",
    "F6      Sauver le snapshot rapide",
    "F7      Charger le snapshot rapide",
    "F8      Joystick au clavier",
    "F9      Accelerer (maintenir)",
    "F10     Medias",
    "Maj+F10 Retourner la disquette A",
    "F11     Clavier symbolique/positionnel",
    "F12     Menu / reprendre",
    "Maj+F12 STOP du Multiface II",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Page {
    Fixed(PageId),
    Picker { target: Target, dir: String, entries: Vec<DirEntry> },
}

enum Act {
    Open(PageId),
    Cmd(Command),
    Choice(Field),
    Pick(Target),
    Back,
    /// Entrée du navigateur : `..` ou un nom.
    Up,
    /// Navigateur d'un slot ou du Multiface : le vider (CD-MNU-005, CD-MF2-010).
    Clear,
    Entry(DirEntry),
    /// Ligne d'état, sans action.
    Info,
}

struct Item {
    label: String,
    act: Act,
}

fn item(label: impl Into<String>, act: Act) -> Item {
    Item { label: label.into(), act }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "oui"
    } else {
        "non"
    }
}

fn media(p: &Option<String>) -> &str {
    p.as_deref().map_or("(vide)", file_name)
}

/// Valeur suivante (ou précédente) d'un réglage. CD-MNU-002.
fn cycle(cfg: &Config, f: Field, fwd: bool) -> Config {
    fn next<T: Copy + PartialEq>(all: &[T], v: T, fwd: bool) -> T {
        let i = all.iter().position(|&x| x == v).unwrap_or(0);
        let n = all.len();
        all[if fwd { (i + 1) % n } else { (i + n - 1) % n }]
    }
    let mut c = cfg.clone();
    match f {
        Field::Model => c.model = next(&MODELS, c.model, fwd),
        Field::Layout => c.layout = next(&LAYOUTS, c.layout, fwd),
        Field::KbMode => c.kb_mode = next(&[KbMode::Positional, KbMode::Symbolic], c.kb_mode, fwd),
        Field::JoyKeys => c.joy_keys = !c.joy_keys,
        Field::Monitor => c.monitor = next(&[Monitor::Colour, Monitor::Green], c.monitor, fwd),
        Field::Scanlines => c.scanlines = !c.scanlines,
        Field::Scale => c.scale = if c.scale == 2 { 1 } else { 2 },
        Field::Fullscreen => c.fullscreen = !c.fullscreen,
        Field::Volume => c.volume = if fwd { (c.volume + 1).min(10) } else { c.volume.saturating_sub(1) },
        Field::Stereo => c.stereo = !c.stereo,
        Field::TapeSound => c.tape_sound = !c.tape_sound,
    }
    c
}

/// Le menu : une pile de pages, chacune avec son entrée choisie.
pub struct Menu {
    stack: Vec<(Page, usize)>,
    note: Option<String>,
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu {
    pub fn new() -> Self {
        Menu { stack: vec![(Page::Fixed(PageId::Main), 0)], note: None }
    }

    /// Revient à la page principale (à chaque ouverture).
    pub fn reset(&mut self) {
        *self = Menu::new();
    }

    /// Ouvre directement une page, au-dessus de la page principale (F1, F10).
    pub fn open(&mut self, page: PageId) {
        self.reset();
        self.stack.push((Page::Fixed(page), 0));
    }

    pub fn page(&self) -> Option<PageId> {
        match &self.stack.last()?.0 {
            Page::Fixed(p) => Some(*p),
            Page::Picker { .. } => None,
        }
    }

    fn items(&self, st: &Status) -> (String, Vec<Item>) {
        let c = st.config;
        let (page, _) = self.stack.last().expect("pile non vide");
        let retour = || item("Retour", Act::Back);
        match page {
            Page::Fixed(PageId::Main) => (
                "Rusty CPC".into(),
                vec![
                    item("Reprendre", Act::Cmd(Command::Resume)),
                    item("Machine", Act::Open(PageId::Machine)),
                    item("Medias", Act::Open(PageId::Media)),
                    item("Clavier", Act::Open(PageId::Keyboard)),
                    item("Video", Act::Open(PageId::Video)),
                    item("Audio", Act::Open(PageId::Audio)),
                    item("Systeme", Act::Open(PageId::System)),
                ],
            ),
            Page::Fixed(PageId::Machine) => (
                "Machine".into(),
                vec![
                    item(format!("Modele : {}", model_name(c.model)), Act::Choice(Field::Model)),
                    item(format!("ROM : {}", c.rom.as_deref().map_or("(du modele)", file_name)), Act::Pick(Target::Rom)),
                    item("ROM du modele", Act::Cmd(Command::Config(Box::new(Config { rom: None, ..c.clone() })))),
                    item("ROMs d'extension", Act::Open(PageId::Roms)),
                    item(format!("Multiface II : {}", c.multiface.as_deref().map_or("(aucun)", file_name)), Act::Pick(Target::Multiface)),
                    item(
                        format!("Cartouche : {}", c.cartridge.as_deref().map_or("(systeme)", file_name)),
                        Act::Pick(Target::Cartridge),
                    ),
                    item("Cartouche systeme", Act::Cmd(Command::Config(Box::new(Config { cartridge: None, ..c.clone() })))),
                    item("Mise sous tension", Act::Cmd(Command::PowerOn)),
                    item("Reset", Act::Cmd(Command::Reset)),
                    retour(),
                ],
            ),
            Page::Fixed(PageId::Media) => (
                "Medias".into(),
                vec![
                    item(format!("Disque A : {}", media(&c.disk_a)), Act::Pick(Target::Disk(0))),
                    item("Ejecter A", Act::Cmd(Command::EjectDisk(0))),
                    item("Retourner A  (Maj+F10)", Act::Cmd(Command::FlipDisk(0))),
                    item(format!("Disque B : {}", media(&c.disk_b)), Act::Pick(Target::Disk(1))),
                    item("Ejecter B", Act::Cmd(Command::EjectDisk(1))),
                    item("Retourner B", Act::Cmd(Command::FlipDisk(1))),
                    item(format!("Cassette : {}", media(&c.tape)), Act::Pick(Target::Tape)),
                    if st.tape.play {
                        item("Touche PLAY : enfoncee", Act::Cmd(Command::TapeStop))
                    } else {
                        item("Touche PLAY : relevee", Act::Cmd(Command::TapePlay))
                    },
                    item(
                        match (c.tape.is_some(), st.tape.at_end) {
                            (false, _) => String::from("Moteur : -"),
                            (true, true) => format!(
                                "Moteur : {}, fin de bande",
                                if st.tape.motor { "en marche" } else { "arrete" }
                            ),
                            (true, false) => format!(
                                "Moteur : {}, bloc {}/{}",
                                if st.tape.motor { "en marche" } else { "arrete" },
                                st.tape.block + 1,
                                st.tape.blocks
                            ),
                        },
                        Act::Info,
                    ),
                    item("Rembobiner", Act::Cmd(Command::TapeRewind)),
                    item("Ejecter la cassette", Act::Cmd(Command::EjectTape)),
                    item("Charger un snapshot", Act::Pick(Target::Snapshot)),
                    item("Sauver un snapshot", Act::Cmd(Command::SaveSnapshot)),
                    retour(),
                ],
            ),
            Page::Fixed(PageId::Keyboard) => (
                "Clavier".into(),
                vec![
                    item(
                        if c.layout == Layout::Auto {
                            format!("Agencement : auto ({})", layout_name(st.layout))
                        } else {
                            format!("Agencement : {}", layout_name(c.layout))
                        },
                        Act::Choice(Field::Layout),
                    ),
                    item(
                        format!(
                            "Mode : {}",
                            if c.kb_mode == KbMode::Symbolic { "symbolique" } else { "positionnel" }
                        ),
                        Act::Choice(Field::KbMode),
                    ),
                    item(format!("Joystick au clavier : {}", on_off(c.joy_keys)), Act::Choice(Field::JoyKeys)),
                    retour(),
                ],
            ),
            Page::Fixed(PageId::Video) => (
                "Video".into(),
                vec![
                    item(
                        format!("Moniteur : {}", if c.monitor == Monitor::Green { "vert" } else { "couleur" }),
                        Act::Choice(Field::Monitor),
                    ),
                    item(format!("Scanlines : {}", on_off(c.scanlines)), Act::Choice(Field::Scanlines)),
                    item(format!("Taille de la fenetre : x{}", c.scale), Act::Choice(Field::Scale)),
                    item(format!("Plein ecran : {}", on_off(c.fullscreen)), Act::Choice(Field::Fullscreen)),
                    retour(),
                ],
            ),
            Page::Fixed(PageId::Audio) => (
                "Audio".into(),
                vec![
                    item(format!("Volume : {}", c.volume), Act::Choice(Field::Volume)),
                    item(format!("Stereo : {}", on_off(c.stereo)), Act::Choice(Field::Stereo)),
                    item(format!("Son de la cassette (464) : {}", on_off(c.tape_sound)), Act::Choice(Field::TapeSound)),
                    retour(),
                ],
            ),
            Page::Fixed(PageId::System) => (
                "Systeme".into(),
                {
                    let mut v = vec![item("Sauver la configuration", Act::Cmd(Command::SaveConfig))];
                    // CD-API-006
                    if st.power_menu {
                        v.push(item("Eteindre", Act::Cmd(Command::Quit)));
                        v.push(item("Redemarrer", Act::Cmd(Command::Reboot)));
                    } else {
                        v.push(item("Quitter", Act::Cmd(Command::Quit)));
                    }
                    v.push(item("Raccourcis (F1)", Act::Open(PageId::Help)));
                    v.push(retour());
                    v
                },
            ),
            Page::Fixed(PageId::Roms) => {
                let n = rom_slots(c.model);
                let mut v: Vec<Item> = (0..n)
                    .map(|i| {
                        let name = match (&c.ext_roms[i], i) {
                            (Some(p), _) => String::from(file_name(p)),
                            (None, 0) => "BASIC".into(),
                            (None, 7) if c.model.profile().fdc => "AMSDOS".into(),
                            (None, _) => "(vide)".into(),
                        };
                        item(format!("Slot {i:>2} : {name}"), Act::Pick(Target::Slot(i)))
                    })
                    .collect();
                if n == 0 {
                    v.push(item("Plus : ROMs de la cartouche", Act::Info));
                }
                v.push(item("Mise sous tension", Act::Cmd(Command::PowerOn)));
                v.push(retour());
                ("ROMs d'extension".into(), v)
            }
            Page::Fixed(PageId::Help) => {
                let mut v: Vec<Item> = HELP.iter().map(|&l| item(l, Act::Info)).collect();
                v.push(retour());
                ("Raccourcis".into(), v)
            }
            Page::Picker { target, dir, entries } => {
                let mut v = vec![item("..", Act::Up)];
                match target {
                    Target::Slot(_) => v.insert(0, item("(vider le slot)", Act::Clear)),
                    Target::Multiface => v.insert(0, item("(retirer le Multiface)", Act::Clear)),
                    _ => {}
                }
                v.extend(entries.iter().map(|e| {
                    let label = if e.is_dir { format!("[{}]", e.name) } else { e.name.clone() };
                    item(label, Act::Entry(e.clone()))
                }));
                (dir.clone(), v)
            }
        }
    }

    /// Titre, libellés, entrée choisie et pied de page pour l'affichage.
    pub fn view(&self, st: &Status) -> (String, Vec<String>, usize, String) {
        let (title, items) = self.items(st);
        let sel = self.stack.last().map_or(0, |s| s.1).min(items.len().saturating_sub(1));
        let footer = self.note.clone().or(st.message.map(String::from)).unwrap_or_else(|| "F12 : reprendre".into());
        (title, items.into_iter().map(|i| i.label).collect(), sel, footer)
    }

    fn open_dir(&mut self, vfs: &mut Vfs, target: Target, dir: String, replace: bool) {
        match vfs.browse(&dir, target.kind()) {
            Ok(entries) => {
                let page = (Page::Picker { target, dir, entries }, 0);
                if replace {
                    *self.stack.last_mut().expect("pile non vide") = page;
                } else {
                    self.stack.push(page);
                }
            }
            Err(e) => self.note = Some(format!("{dir} : {e:?}")),
        }
    }

    /// Traite une touche ; renvoie la commande produite. CD-MNU-002, CD-MNU-003.
    pub fn handle(&mut self, nav: Nav, st: &Status, vfs: &mut Vfs) -> Option<Command> {
        let (_, items) = self.items(st);
        let n = items.len();
        let top = self.stack.last_mut().expect("pile non vide");
        top.1 = top.1.min(n.saturating_sub(1));
        let sel = top.1;
        match nav {
            Nav::Up => {
                top.1 = (sel + n - 1) % n;
                return None;
            }
            Nav::Down => {
                top.1 = (sel + 1) % n;
                return None;
            }
            _ => {}
        }
        self.note = None;
        let act = &items[sel].act;
        if let Act::Choice(f) = act {
            if matches!(nav, Nav::Enter | Nav::Right | Nav::Left) {
                return Some(Command::Config(Box::new(cycle(st.config, *f, nav != Nav::Left))));
            }
        }
        if matches!(nav, Nav::Back | Nav::Left) {
            return self.back();
        }
        match act {
            Act::Open(p) => self.stack.push((Page::Fixed(*p), 0)),
            Act::Cmd(c) => return Some(c.clone()),
            Act::Back => return self.back(),
            Act::Pick(t) => self.open_dir(vfs, *t, t.kind().home(), false),
            Act::Clear => {
                if let Some((Page::Picker { target, .. }, _)) = self.stack.last() {
                    let t = *target;
                    self.stack.pop();
                    let mut c = st.config.clone();
                    match t {
                        Target::Slot(n) => c.ext_roms[n] = None,
                        Target::Multiface => c.multiface = None,
                        _ => {}
                    }
                    return Some(Command::Config(Box::new(c)));
                }
            }
            Act::Up => {
                if let Some((Page::Picker { target, dir, .. }, _)) = self.stack.last() {
                    let (t, up) = (*target, parent(dir));
                    self.open_dir(vfs, t, up, true);
                }
            }
            Act::Entry(e) => {
                let Some((Page::Picker { target, dir, .. }, _)) = self.stack.last() else { return None };
                let (t, path) = (*target, join(dir, &e.name));
                if e.is_dir {
                    self.open_dir(vfs, t, path, true);
                } else {
                    self.stack.pop();
                    return Some(match t {
                        Target::Disk(d) => Command::InsertDisk(d, path),
                        Target::Tape => Command::InsertTape(path),
                        Target::Snapshot => Command::LoadSnapshot(path),
                        Target::Rom => Command::Config(Box::new(Config { rom: Some(path), ..st.config.clone() })),
                        Target::Cartridge => Command::Config(Box::new(Config { cartridge: Some(path), ..st.config.clone() })),
                        Target::Slot(n) => {
                            let mut c = st.config.clone();
                            c.ext_roms[n] = Some(path);
                            Command::Config(Box::new(c))
                        }
                        Target::Multiface => Command::Config(Box::new(Config { multiface: Some(path), ..st.config.clone() })),
                    });
                }
            }
            Act::Choice(_) | Act::Info => {}
        }
        None
    }

    fn back(&mut self) -> Option<Command> {
        if self.stack.len() > 1 {
            self.stack.pop();
            None
        } else {
            Some(Command::Resume)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfs::MemFs;
    use cpc_core::machine::Model;
    use platform_api::FileSystem;

    fn fss() -> Vec<Box<dyn FileSystem>> {
        vec![Box::new(
            MemFs::new("sd")
                .with("/rusty-cpc/disks/b.dsk", &[0])
                .with("/rusty-cpc/disks/jeux/a.dsk", &[0])
                .with("/rusty-cpc/disks/lisez.txt", &[0])
                .with("/rusty-cpc/roms/cpc6128f.rom", &[0]),
        )]
    }

    fn press(m: &mut Menu, cfg: &Config, keys: &[Nav]) -> Option<Command> {
        let mut fs = fss();
        let mut out = None;
        for &k in keys {
            let st = Status { config: cfg, tape: TapeStatus::default(), message: None, layout: Layout::Us, power_menu: false };
            out = m.handle(k, &st, &mut Vfs { fss: &mut fs });
        }
        out
    }

    fn labels(m: &Menu, cfg: &Config) -> Vec<String> {
        m.view(&Status { config: cfg, tape: TapeStatus::default(), message: None, layout: Layout::Us, power_menu: false }).1
    }

    /// Vérifie : CD-MNU-001
    #[test]
    fn menu_tree() {
        let cfg = Config::default();
        let mut m = Menu::new();
        assert_eq!(labels(&m, &cfg), ["Reprendre", "Machine", "Medias", "Clavier", "Video", "Audio", "Systeme"]);
        for (i, page) in
            [PageId::Machine, PageId::Media, PageId::Keyboard, PageId::Video, PageId::Audio, PageId::System]
                .into_iter()
                .enumerate()
        {
            m.reset();
            let mut keys = vec![Nav::Down; i + 1];
            keys.push(Nav::Enter);
            press(&mut m, &cfg, &keys);
            assert_eq!(m.page(), Some(page));
            assert_eq!(labels(&m, &cfg).last().map(String::as_str), Some("Retour"));
        }
        m.reset();
        press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Enter]);
        assert!(labels(&m, &cfg)[0].starts_with("Disque A : (vide)"));
    }

    /// Vérifie : CD-MNU-002
    #[test]
    fn navigation() {
        let cfg = Config::default();
        let mut m = Menu::new();
        assert_eq!(press(&mut m, &cfg, &[Nav::Enter]), Some(Command::Resume));
        assert_eq!(press(&mut m, &cfg, &[Nav::Up, Nav::Enter]), None, "haut boucle sur Systeme");
        assert_eq!(m.page(), Some(PageId::System));
        assert_eq!(press(&mut m, &cfg, &[Nav::Down, Nav::Enter]), Some(Command::Quit));
        assert_eq!(press(&mut m, &cfg, &[Nav::Back]), None);
        assert_eq!(m.page(), Some(PageId::Main));
        assert_eq!(press(&mut m, &cfg, &[Nav::Back]), Some(Command::Resume), "Échap sur l'accueil : reprendre");
        // Choix : droite et Entrée avancent, gauche recule
        m.reset();
        let c = press(&mut m, &cfg, &[Nav::Down, Nav::Right, Nav::Right]);
        assert_eq!(m.page(), Some(PageId::Machine));
        assert_eq!(c, Some(Command::Config(Box::new(Config { model: Model::Cpc464Plus, ..cfg.clone() }))));
        let c = press(&mut m, &cfg, &[Nav::Left]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { model: Model::Cpc664, ..cfg.clone() }))));
        m.reset();
        let c = press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Down, Nav::Down, Nav::Down, Nav::Enter, Nav::Left]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { volume: 7, ..cfg.clone() }))));
    }

    /// Vérifie : CD-API-006
    #[test]
    fn power_menu() {
        let cfg = Config::default();
        let mut fs = fss();
        let mut m = Menu::new();
        m.open(PageId::System);
        let st = Status { config: &cfg, tape: TapeStatus::default(), message: None, layout: Layout::Us, power_menu: true };
        let names: Vec<String> = m.view(&st).1;
        assert!(names.iter().any(|n| n == "Eteindre") && names.iter().any(|n| n == "Redemarrer"), "{names:?}");
        assert!(!names.iter().any(|n| n == "Quitter"));
        assert_eq!(m.handle(Nav::Down, &st, &mut Vfs { fss: &mut fs }), None);
        assert_eq!(m.handle(Nav::Enter, &st, &mut Vfs { fss: &mut fs }), Some(Command::Quit));
        m.open(PageId::System);
        for k in [Nav::Down, Nav::Down] {
            m.handle(k, &st, &mut Vfs { fss: &mut fs });
        }
        assert_eq!(m.handle(Nav::Enter, &st, &mut Vfs { fss: &mut fs }), Some(Command::Reboot));
        // sur PC : Quitter seulement
        m.open(PageId::System);
        assert!(labels(&m, &cfg).iter().any(|n| n == "Quitter"));
        assert!(!labels(&m, &cfg).iter().any(|n| n == "Eteindre"));
    }

    /// Vérifie : CD-MNU-003
    #[test]
    fn file_picker() {
        let cfg = Config::default();
        let mut m = Menu::new();
        press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Enter, Nav::Enter]);
        assert_eq!(labels(&m, &cfg), ["..", "[jeux]", "b.dsk"], "dossiers d'abord, .txt filtré");
        assert_eq!(m.view(&Status { config: &cfg, tape: TapeStatus::default(), message: None, layout: Layout::Us, power_menu: false }).0, "sd:/rusty-cpc/disks");
        let c = press(&mut m, &cfg, &[Nav::Down, Nav::Enter, Nav::Down, Nav::Enter]);
        assert_eq!(c, Some(Command::InsertDisk(0, "sd:/rusty-cpc/disks/jeux/a.dsk".into())));
        assert_eq!(m.page(), Some(PageId::Media), "retour à la page Médias");
        // « .. » remonte, Échap referme le navigateur
        press(&mut m, &cfg, &[Nav::Enter, Nav::Enter]);
        assert_eq!(labels(&m, &cfg), ["..", "[disks]", "[roms]"]);
        press(&mut m, &cfg, &[Nav::Back]);
        assert_eq!(m.page(), Some(PageId::Media));
        // ROM : la commande porte la nouvelle configuration
        m.reset();
        let c = press(&mut m, &cfg, &[Nav::Down, Nav::Enter, Nav::Down, Nav::Enter, Nav::Down, Nav::Enter]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { rom: Some("sd:/rusty-cpc/roms/cpc6128f.rom".into()), ..cfg }))));
    }

    /// Vérifie : CD-MNU-005
    #[test]
    fn rom_slots_page() {
        let cfg = Config::default(); // 6128
        let mut m = Menu::new();
        press(&mut m, &cfg, &[Nav::Down, Nav::Enter, Nav::Down, Nav::Down, Nav::Down, Nav::Enter]);
        assert_eq!(m.page(), Some(PageId::Roms));
        let l = labels(&m, &cfg);
        assert_eq!(l.len(), 16 + 2);
        assert_eq!((l[0].as_str(), l[7].as_str(), l[5].as_str()), ("Slot  0 : BASIC", "Slot  7 : AMSDOS", "Slot  5 : (vide)"));
        assert_eq!(l[16], "Mise sous tension");
        // Slot 5 : navigateur des ROMs, « (vider le slot) » en tête
        press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Down, Nav::Down, Nav::Down, Nav::Enter]);
        assert_eq!(labels(&m, &cfg), ["(vider le slot)", "..", "cpc6128f.rom"]);
        let c = press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Enter]).unwrap();
        assert_eq!(m.page(), Some(PageId::Roms), "retour à la page des slots");
        let Command::Config(c) = c else { panic!("{c:?}") };
        assert_eq!(c.ext_roms[5].as_deref(), Some("sd:/rusty-cpc/roms/cpc6128f.rom"));
        assert_eq!(labels(&m, &c)[5], "Slot  5 : cpc6128f.rom");
        // Vider : défaut rendu
        let Some(Command::Config(c2)) = press(&mut m, &c, &[Nav::Enter, Nav::Enter]) else { panic!() };
        assert_eq!(c2.ext_roms[5], None);
        // 464 : 8 slots, slot 7 sans AMSDOS ; Plus : ROMs de la cartouche
        let c464 = Config { model: Model::Cpc464, ..Config::default() };
        let l = labels(&m, &c464);
        assert_eq!((l.len(), l[7].as_str()), (8 + 2, "Slot  7 : (vide)"));
        let plus = Config { model: Model::Cpc6128Plus, ..Config::default() };
        assert_eq!(labels(&m, &plus), ["Plus : ROMs de la cartouche", "Mise sous tension", "Retour"]);
    }

    /// Vérifie : CD-MF2-010
    #[test]
    fn multiface_menu() {
        let cfg = Config::default();
        let mut m = Menu::new();
        press(&mut m, &cfg, &[Nav::Down, Nav::Enter]);
        assert_eq!(m.page(), Some(PageId::Machine));
        assert_eq!(labels(&m, &cfg)[4], "Multiface II : (aucun)");
        press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Down, Nav::Down, Nav::Enter]);
        assert_eq!(labels(&m, &cfg), ["(retirer le Multiface)", "..", "cpc6128f.rom"]);
        let Some(Command::Config(c)) = press(&mut m, &cfg, &[Nav::Down, Nav::Down, Nav::Enter]) else { panic!() };
        assert_eq!(m.page(), Some(PageId::Machine), "retour à la page Machine");
        assert_eq!(c.multiface.as_deref(), Some("sd:/rusty-cpc/roms/cpc6128f.rom"));
        assert_eq!(labels(&m, &c)[4], "Multiface II : cpc6128f.rom");
        let Some(Command::Config(c2)) = press(&mut m, &c, &[Nav::Enter, Nav::Enter]) else { panic!() };
        assert_eq!(c2.multiface, None, "retiré");
    }

    /// Vérifie : CD-HOT-003
    #[test]
    fn help_page() {
        let cfg = Config::default();
        let mut m = Menu::new();
        m.open(PageId::Help);
        assert_eq!(m.page(), Some(PageId::Help));
        let l = labels(&m, &cfg);
        assert_eq!(l.len(), HELP.len() + 1);
        assert!(l[4].starts_with("Maj+F5"));
        assert_eq!(press(&mut m, &cfg, &[Nav::Enter]), None, "ligne d'information");
        assert_eq!(press(&mut m, &cfg, &[Nav::Back]), None);
        assert_eq!(m.page(), Some(PageId::Main), "retour à l'accueil");
        // depuis Système
        press(&mut m, &cfg, &[Nav::Up, Nav::Enter, Nav::Down, Nav::Down, Nav::Enter]);
        assert_eq!(m.page(), Some(PageId::Help));
        // largeur : tient dans la fenêtre du menu
        assert!(HELP.iter().all(|l| l.len() <= crate::ui::WIN_W - 2));
    }

    /// Vérifie : CD-MNU-004
    #[test]
    fn commands_only() {
        let cfg = Config::default();
        let mut m = Menu::new();
        // Dossier absent : une note, pas de navigateur
        let mut empty: Vec<Box<dyn FileSystem>> = vec![Box::new(MemFs::new("sd"))];
        let st = Status { config: &cfg, tape: TapeStatus { play: true, recording: false, motor: true, block: 1, blocks: 3, at_end: false }, message: Some("ROM absente"), layout: Layout::Fr, power_menu: false };
        for k in [Nav::Down, Nav::Down, Nav::Enter] {
            m.handle(k, &st, &mut Vfs { fss: &mut empty });
        }
        assert_eq!(m.view(&st).1[7], "Touche PLAY : enfoncee");
        assert_eq!(m.view(&st).1[8], "Moteur : -", "pas de cassette");
        let cfg_t = Config { tape: Some("sd:/rusty-cpc/tapes/a.cdt".into()), ..cfg.clone() };
        let st_t = Status { config: &cfg_t, ..st };
        assert_eq!(m.view(&st_t).1[8], "Moteur : en marche, bloc 2/3");
        let st = Status { config: &cfg, tape: st_t.tape, message: st_t.message, layout: st_t.layout, power_menu: false };
        let mut k = Menu::new();
        k.handle(Nav::Down, &st, &mut Vfs { fss: &mut empty });
        k.handle(Nav::Down, &st, &mut Vfs { fss: &mut empty });
        k.handle(Nav::Down, &st, &mut Vfs { fss: &mut empty });
        k.handle(Nav::Enter, &st, &mut Vfs { fss: &mut empty });
        assert_eq!(k.view(&st).1[0], "Agencement : auto (fr)");
        assert_eq!(m.view(&st).3, "ROM absente");
        m.handle(Nav::Enter, &st, &mut Vfs { fss: &mut empty });
        assert_eq!(m.page(), Some(PageId::Media));
        assert!(m.view(&st).3.contains("NotFound"));
        for _ in 0..7 {
            m.handle(Nav::Down, &st, &mut Vfs { fss: &mut empty });
        }
        assert_eq!(m.handle(Nav::Enter, &st, &mut Vfs { fss: &mut empty }), Some(Command::TapeStop));
    }
}

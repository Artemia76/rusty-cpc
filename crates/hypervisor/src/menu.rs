//! Menus de l'hyperviseur : machine à états qui produit des commandes.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-MNU).

use crate::config::{
    language_label, layout_name, model_name, rom_slots, Config, KbMode, Language, Layout, Monitor, UiLanguage, LANGUAGES, LAYOUTS,
    MODELS, UI_LANGUAGES,
};
use crate::i18n::{tr, trf, Explain, Ui};
use crate::ui::{fit_left, Line, Style, View, VISIBLE};
use crate::vfs::{file_name, join, parent, split, zip_split, Kind, Vfs, ROOT};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use cpc_formats::dsk::BlankFormat;
use platform_api::{DebugServer, DirEntry};

/// Touches de navigation. CD-MNU-002.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    /// Un écran plus haut, un écran plus bas.
    PageUp,
    PageDown,
    Left,
    Right,
    Enter,
    Back,
    /// Caractère tapé (saisie d'un nom). CD-MNU-006.
    Char(char),
    /// Retour arrière : efface dans une saisie, revient en arrière ailleurs.
    Erase,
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
    /// Protection en écriture de la disquette insérée. CD-SES-011.
    ProtectDisk(usize, bool),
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
    /// Snapshot rapide (F6, F7). CD-HOT-008.
    QuickSave,
    QuickLoad,
    SaveConfig,
    /// Ouvre ou arrête le serveur GDB. CD-DBG-016.
    DebugServer(bool),
    /// Port du serveur GDB, changé aussitôt s'il est ouvert. CD-DBG-016.
    DebugPort(u16),
    Quit,
    /// Redémarrer l'appareil (Pi). CD-API-006.
    Reboot,
    /// Ouvrir le dossier des médias dans le gestionnaire de fichiers de l'hôte. CD-MNU-007.
    OpenMediaFolder,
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

/// État d'un lecteur de disquette montré par le menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DriveStatus {
    /// Écrite par le CPC depuis l'insertion (réécrite à l'éjection).
    pub modified: bool,
    pub protected: bool,
}

/// État de la session montré par le menu.
pub struct Status<'a> {
    pub config: &'a Config,
    pub tape: TapeStatus,
    pub drives: [DriveStatus; 2],
    /// Modèle ou ROMs changés depuis la dernière mise sous tension.
    pub power_pending: bool,
    /// Nom sous lequel « Sauver » écrira le prochain snapshot.
    pub next_snapshot: Option<&'a str>,
    pub message: Option<&'a str>,
    /// Agencement effectif (celui de la plate-forme si le réglage est `auto`).
    pub layout: Layout,
    /// Langue effective des ROMs système (CD-ROM-002).
    pub language: Language,
    /// ROM système chargée à la dernière mise sous tension (CD-ROM-004).
    pub rom: &'a str,
    /// Langue effective de l'interface (CD-I18N-001).
    pub ui: Ui,
    /// Éteindre et Redémarrer au lieu de Quitter (Pi). CD-API-006.
    pub power_menu: bool,
    /// Toujours en plein écran (Pi) : réglages de fenêtre masqués. CD-API-007.
    pub fullscreen_only: bool,
    /// Nom de la manette de chaque joystick de la plate-forme (avant échange). CD-PAD-005.
    pub pads: [Option<&'a str>; 2],
    /// Dossier des médias vu de l'hôte ; `None` : lignes masquées (Pi). CD-MNU-007.
    pub media_folder: Option<&'a str>,
    /// Dossiers de l'hôte proposés par le navigateur (libellé français, chemin VFS). CD-MNU-008.
    pub places: &'a [(&'static str, String)],
    /// Serveur GDB ; page Débogage masquée s'il est indisponible (Pi). CD-MNU-009.
    pub debug: DebugServer,
    /// Port qu'il prend à l'ouverture.
    pub debug_port: u16,
    /// Un client y est connecté.
    pub debug_client: bool,
}

impl<'a> Status<'a> {
    /// État au repos : rien en marche, pas de message.
    pub fn new(config: &'a Config) -> Status<'a> {
        Status {
            config,
            tape: TapeStatus::default(),
            drives: [DriveStatus::default(); 2],
            power_pending: false,
            next_snapshot: None,
            message: None,
            layout: Layout::Us,
            language: Language::En,
            rom: "",
            ui: Ui::Fr,
            power_menu: false,
            fullscreen_only: false,
            pads: [None, None],
            media_folder: None,
            places: &[],
            debug: DebugServer::Unavailable,
            debug_port: config.gdb_port,
            debug_client: false,
        }
    }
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
    Language,
    UiLanguage,
    Layout,
    KbMode,
    JoyKeys,
    JoySwap,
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
    Media,
    /// Lecteur de disquette A (0) ou B (1).
    Drive(usize),
    /// Platine cassette.
    Tape,
    Snapshots,
    Machine,
    Keyboard,
    Video,
    Audio,
    System,
    /// Liste des raccourcis (CD-HOT-003).
    Help,
    /// ROMs d'extension (CD-MNU-005).
    Roms,
    /// Serveur GDB (CD-MNU-009).
    Debug,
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

/// Mention demandée par Amstrad pour la diffusion de ses ROMs, sous les raccourcis. CD-ROM-005.
pub const ROM_NOTICE: [&str; 4] = [
    "ROMs du CPC : (C) Amstrad plc,",
    "BASIC et AMSDOS : (C) Locomotive",
    "Software. Incluses avec l'autorisation",
    "d'Amstrad, qui en garde les droits.",
];

/// Longueur maximale d'un nom saisi. CD-MNU-006.
pub const NAME_MAX: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Page {
    Fixed(PageId),
    Picker { target: Target, dir: String, entries: Vec<DirEntry> },
    /// Dialogue « nouvelle disquette / cassette ». CD-MNU-006.
    NewMedia { target: Target, dir: String, name: String, format: BlankFormat },
    /// Saisie du port du serveur GDB. CD-MNU-009.
    Port(String),
}

enum Act {
    Open(PageId),
    Cmd(Command),
    Choice(Field),
    Pick(Target),
    Back,
    /// Entrée du navigateur : `..`, un dossier ou un fichier.
    Up,
    /// Navigateur d'une ROM, d'une cartouche, d'un slot ou du Multiface : revenir au défaut.
    Clear,
    Entry(DirEntry),
    /// Raccourci du navigateur : ouvre ce dossier. CD-MNU-008.
    Go(String),
    /// Ouvre le dialogue de création d'un média vierge. CD-MNU-006.
    NewMedia(Target),
    /// Choix de la platine : arrêt, lecture, enregistrement.
    Deck,
    /// Choix de la protection en écriture.
    Protect(usize),
    /// Saisie du nom, format et création (dialogue).
    Name,
    Format,
    Create,
    /// Ouvre la saisie du port, puis la saisie elle-même. CD-MNU-009.
    Port,
    Digits,
    /// Action impossible : la note est affichée au pied.
    Note(&'static str),
    /// Ligne d'état, sans action.
    Info,
}

struct Item {
    line: Line,
    act: Act,
    hint: &'static str,
}

const HINT_OPEN: &str = "Entree : ouvrir     Echap : retour";
const HINT_CHOICE: &str = "<- -> : changer     Echap : retour";
const HINT_PICK: &str = "Entree : parcourir     Echap : retour";

fn line(label: impl Into<String>, value: impl Into<String>, sub: bool, style: Style) -> Line {
    Line { label: label.into(), value: value.into(), sub, style }
}

/// Action, avec sa valeur à droite.
fn it(label: impl Into<String>, value: impl Into<String>, act: Act) -> Item {
    Item { line: line(label, value, false, Style::Item), act, hint: "Entree : valider     F12 : reprendre" }
}

fn sub(label: impl Into<String>, value: impl Into<String>, page: PageId) -> Item {
    Item { line: line(label, value, true, Style::Item), act: Act::Open(page), hint: HINT_OPEN }
}

/// Navigateur de fichiers (`...`).
fn pick(label: &str, value: impl Into<String>, t: Target) -> Item {
    Item { line: line(format!("{label}..."), value, false, Style::Item), act: Act::Pick(t), hint: HINT_PICK }
}

fn choice(label: impl Into<String>, value: &str, act: Act) -> Item {
    Item { line: line(label, format!("< {value} >"), false, Style::Choice), act, hint: HINT_CHOICE }
}

fn info(label: impl Into<String>, value: impl Into<String>) -> Item {
    Item { line: line(label, value, false, Style::Info), act: Act::Info, hint: "Echap : retour" }
}

fn head(label: &str) -> Item {
    Item { line: line(label, "", false, Style::Head), act: Act::Info, hint: "" }
}

fn blank() -> Item {
    Item { line: line("", "", false, Style::Blank), act: Act::Info, hint: "" }
}

fn retour(ui: Ui) -> Item {
    it(tr(ui, "Retour"), "", Act::Back).hint("Entree : revenir")
}

impl Item {
    fn hint(mut self, h: &'static str) -> Item {
        self.hint = h;
        self
    }

    fn selectable(&self) -> bool {
        self.line.style.selectable()
    }
}

/// Nom d'une langue de l'interface, écrit dans cette langue (lisible quelle que soit celle des menus).
fn native(ui: Ui) -> &'static str {
    match ui {
        Ui::Fr => "Francais",
        Ui::En => "English",
        Ui::Es => "Espanol",
    }
}

fn on_off(ui: Ui, b: bool) -> &'static str {
    tr(ui, if b { "oui" } else { "non" })
}

fn media(ui: Ui, p: &Option<String>) -> &str {
    p.as_deref().map_or(tr(ui, "(vide)"), file_name)
}

fn letter(d: usize) -> char {
    if d == 0 {
        'A'
    } else {
        'B'
    }
}

/// Dossier d'un média : celui de l'archive ZIP s'il en vient une.
fn media_dir(path: &str) -> String {
    parent(zip_split(path).map_or(path, |(archive, _)| archive))
}

/// Chemin montré à l'écran, relatif à la racine de Rusty CPC.
fn short(dir: &str) -> String {
    match dir.strip_prefix(ROOT) {
        Some("") => "/".into(),
        Some(rest) => rest.into(),
        None => dir.into(),
    }
}

/// Taille d'un fichier (`191K`) ; rien si elle est inconnue (0).
fn size(n: u64) -> String {
    match n {
        0 => String::new(),
        1..=1023 => format!("{n}"),
        1024..=10_485_759 => format!("{}K", n.div_ceil(1024)),
        _ => format!("{}M", n.div_ceil(1 << 20)),
    }
}

/// Premier nom libre `stemNNN` (sans l'extension `ext`) du dossier. CD-MNU-006.
fn free_name(vfs: &mut Vfs, dir: &str, stem: &str, ext: &str) -> String {
    let names: Vec<String> = vfs.list(dir).unwrap_or_default().into_iter().map(|e| e.name).collect();
    (1..1000)
        .map(|i| format!("{stem}{i:03}"))
        .find(|n| !names.iter().any(|x| x.eq_ignore_ascii_case(&format!("{n}{ext}"))))
        .unwrap_or_else(|| stem.into())
}

fn exists(vfs: &mut Vfs, dir: &str, name: &str) -> bool {
    vfs.list(dir).is_ok_and(|v| v.iter().any(|e| e.name.eq_ignore_ascii_case(name)))
}

/// Caractères acceptés dans un nom de fichier. CD-MNU-006.
fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || " _.-".contains(c)
}

/// Chiffre tapé ; sur un clavier français, la rangée du haut les donne aussi sans Maj. CD-MNU-009.
fn digit(c: char, layout: Layout) -> Option<char> {
    let top = || "à&é\"'(-è_ç".chars().position(|k| k == c).and_then(|i| char::from_digit(i as u32, 10));
    if c.is_ascii_digit() {
        Some(c)
    } else if layout == Layout::Fr {
        top()
    } else {
        None
    }
}

fn ext(t: Target) -> &'static str {
    if t == Target::Tape {
        ".cdt"
    } else {
        ".dsk"
    }
}

/// Position de la platine : arrêt, lecture ou enregistrement.
fn tape_state(st: &Status) -> String {
    let t = &st.tape;
    if st.config.tape.is_none() {
        "-".into()
    } else if t.blocks == 0 && !t.recording {
        tr(st.ui, "vierge").into()
    } else if t.at_end {
        tr(st.ui, "fin de bande").into()
    } else {
        trf(st.ui, "bloc {}/{}", &[&format!("{}", t.block + 1), &format!("{}", t.blocks)])
    }
}

fn deck_name(ui: Ui, t: &TapeStatus) -> &'static str {
    tr(
        ui,
        if t.recording {
            "enregistrement"
        } else if t.play {
            "lecture"
        } else {
            "arret"
        },
    )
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
        Field::Language => c.language = next(&LANGUAGES, c.language, fwd),
        Field::UiLanguage => c.ui_language = next(&UI_LANGUAGES, c.ui_language, fwd),
        Field::Layout => c.layout = next(&LAYOUTS, c.layout, fwd),
        Field::KbMode => c.kb_mode = next(&[KbMode::Positional, KbMode::Symbolic], c.kb_mode, fwd),
        Field::JoyKeys => c.joy_keys = !c.joy_keys,
        Field::JoySwap => c.joy_swap = !c.joy_swap,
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

/// Ligne choisie : la ligne demandée si la navigation peut s'y arrêter, sinon la première qui le peut.
fn fix(sel: usize, items: &[Item]) -> usize {
    if items.get(sel).is_some_and(Item::selectable) {
        sel
    } else {
        items.iter().position(Item::selectable).unwrap_or(0)
    }
}

/// Ligne choisie après un déplacement ; les en-têtes, informations et lignes vides sont sautés.
/// `wrap` : haut et bas bouclent en bout de liste. Une page garde une ligne de recouvrement et s'arrête
/// aux deux bouts. CD-MNU-002.
fn step(nav: Nav, sel: usize, items: &[Item], wrap: bool) -> usize {
    let n = items.len();
    let ok = |i: &usize| items[*i].selectable();
    let page = VISIBLE - 1;
    match nav {
        Nav::Up => (0..sel).rev().find(ok).or_else(|| (sel..n).rev().find(ok).filter(|_| wrap)),
        Nav::Down => (sel + 1..n).find(ok).or_else(|| (0..sel).find(ok).filter(|_| wrap)),
        Nav::PageUp => {
            let to = sel.saturating_sub(page);
            (to..sel).find(ok).or_else(|| (0..to).rev().find(ok))
        }
        Nav::PageDown => {
            let to = (sel + page + 1).min(n);
            (sel + 1..to).rev().find(ok).or_else(|| (to..n).find(ok))
        }
        _ => None,
    }
    .unwrap_or(sel)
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

    /// Page affichée (None pour le navigateur et le dialogue).
    pub fn page(&self) -> Option<PageId> {
        match &self.stack.last()?.0 {
            Page::Fixed(p) => Some(*p),
            _ => None,
        }
    }

    /// Une saisie a la main : les touches de l'hôte sont des caractères. CD-MNU-006.
    pub fn wants_text(&self) -> bool {
        matches!(self.stack.last(), Some((Page::NewMedia { .. } | Page::Port(_), 0)))
    }

    fn items(&self, st: &Status) -> (String, String, Vec<Item>) {
        let c = st.config;
        let ui = st.ui;
        let tx = |s: &'static str| tr(ui, s);
        let t = &st.tape;
        let (page, _) = self.stack.last().expect("pile non vide");
        let drive_name = |d: usize| {
            let p = if d == 0 { &c.disk_a } else { &c.disk_b };
            let star = if p.is_some() && st.drives[d].modified { " *" } else { "" };
            format!("{}{star}", media(ui, p))
        };
        match page {
            Page::Fixed(PageId::Main) => (
                "Rusty CPC".into(),
                format!("CPC {}", model_name(c.model)),
                vec![
                    it(tx("Reprendre"), "F12", Act::Cmd(Command::Resume)).hint("Entree : reprendre l'emulation"),
                    blank(),
                    sub(tx("Medias"), "", PageId::Media),
                    sub(tx("Machine"), if st.power_pending { tx("a rallumer") } else { "" }, PageId::Machine),
                    sub(tx("Clavier et manettes"), "", PageId::Keyboard),
                    sub(tx("Video"), "", PageId::Video),
                    sub("Audio", "", PageId::Audio),
                    sub(tx("Systeme"), "", PageId::System),
                    blank(),
                    head(tx("Dans les lecteurs")),
                    info("A", drive_name(0)),
                    info("B", drive_name(1)),
                    info(tx("Cassette"), media(ui, &c.tape)),
                    info(
                        "",
                        match (c.tape.is_some(), t.recording, t.play) {
                            (false, _, _) => String::new(),
                            (true, true, _) => format!("REC {}", tape_state(st)),
                            (true, _, true) => format!("PLAY {}", tape_state(st)),
                            _ => tape_state(st),
                        },
                    ),
                ],
            ),
            Page::Fixed(PageId::Media) => (
                tx("Medias").into(),
                String::new(),
                {
                    let mut v = vec![
                        head(tx("Disquettes")),
                        sub(tx("Lecteur A"), drive_name(0), PageId::Drive(0)),
                        sub(tx("Lecteur B"), drive_name(1), PageId::Drive(1)),
                        blank(),
                        head(tx("Cassette")),
                        sub(tx("Platine"), media(ui, &c.tape), PageId::Tape),
                        info(
                            "",
                            if c.tape.is_none() {
                                String::new()
                            } else if t.recording || t.play {
                                format!("{}, {}", deck_name(ui, t), tape_state(st))
                            } else {
                                tape_state(st)
                            },
                        ),
                        blank(),
                        head(tx("Instantanes")),
                        sub("Snapshots", "", PageId::Snapshots),
                        blank(),
                    ];
                    // CD-MNU-007 : où mettre ses fichiers, et y aller
                    if let Some(dir) = st.media_folder {
                        v.extend([
                            head(tx("Dossier des medias")),
                            it(tx("Ouvrir le dossier"), "", Act::Cmd(Command::OpenMediaFolder)).hint("Entree : ouvrir le dossier"),
                            info("", fit_left(dir, 40)),
                            blank(),
                        ]);
                    }
                    v.push(retour(ui));
                    v
                },
            ),
            Page::Fixed(PageId::Drive(d)) => {
                let d = *d;
                let (path, l) = (if d == 0 { &c.disk_a } else { &c.disk_b }, letter(d));
                let right = match (path, st.drives[d].modified) {
                    (None, _) => tx("vide"),
                    (Some(_), true) => tx("modifiee"),
                    _ => "",
                };
                (
                    trf(ui, "Lecteur {}", &[&format!("{l}")]),
                    right.into(),
                    vec![
                        info(tx("Disquette"), media(ui, path)),
                        info(tx("Dossier"), path.as_deref().map_or("-".into(), |p| fit_left(&short(&media_dir(p)), 26))),
                        blank(),
                        pick(tx("Inserer"), "", Target::Disk(d)),
                        it(tx("Nouvelle disquette..."), "", Act::NewMedia(Target::Disk(d)))
                            .hint("Entree : creer une disquette vierge"),
                        it(tx("Retourner (autre face)"), if d == 0 { "Maj+F10" } else { "" }, Act::Cmd(Command::FlipDisk(d)))
                            .hint("Entree : inserer l'autre face"),
                        it(
                            tx("Ejecter"),
                            "",
                            if path.is_some() {
                                Act::Cmd(Command::EjectDisk(d))
                            } else {
                                Act::Note(if d == 0 { tx("Lecteur A deja vide") } else { tx("Lecteur B deja vide") })
                            },
                        )
                        .hint("Entree : ejecter (sauvee si modifiee)"),
                        blank(),
                        choice(tx("Protegee en ecriture"), on_off(ui, st.drives[d].protected), Act::Protect(d)),
                        blank(),
                        retour(ui),
                    ],
                )
            }
            Page::Fixed(PageId::Tape) => {
                let right = match (c.tape.is_some(), t.recording && t.motor) {
                    (_, true) => "* REC *".into(),
                    (true, _) => tape_state(st),
                    _ => tx("vide").into(),
                };
                let no_tape = Act::Note(tx("Pas de cassette"));
                (
                    tx("Cassette").into(),
                    right,
                    vec![
                        info(tx("Bande"), media(ui, &c.tape)),
                        info(tx("Position"), tape_state(st)),
                        info(
                            tx("Moteur"),
                            match (c.tape.is_some(), t.motor) {
                                (false, _) => "-",
                                (_, true) => tx("en marche"),
                                _ => tx("arrete"),
                            },
                        ),
                        blank(),
                        head(tx("Touches de la platine")),
                        choice(tx("Platine (F4 : PLAY)"), deck_name(ui, t), Act::Deck)
                            .hint("<- -> : arret / lecture / enregistrement"),
                        it(tx("Rembobiner"), "", if c.tape.is_some() { Act::Cmd(Command::TapeRewind) } else { Act::Note(tx("Pas de cassette")) })
                            .hint("Entree : retour au debut de la bande"),
                        blank(),
                        head(tx("Bande")),
                        pick(tx("Inserer"), "", Target::Tape),
                        it(tx("Nouvelle cassette..."), "", Act::NewMedia(Target::Tape)).hint("Entree : creer une cassette vierge"),
                        it(tx("Ejecter"), "", if c.tape.is_some() { Act::Cmd(Command::EjectTape) } else { no_tape })
                            .hint("Entree : ejecter (sauvee si enregistree)"),
                        blank(),
                        retour(ui),
                    ],
                )
            }
            Page::Fixed(PageId::Snapshots) => (
                "Snapshots".into(),
                String::new(),
                vec![
                    pick(tx("Charger"), "", Target::Snapshot),
                    it(tx("Sauver"), st.next_snapshot.unwrap_or("snapNNN.sna"), Act::Cmd(Command::SaveSnapshot))
                        .hint("Entree : sauver sous le nom affiche"),
                    blank(),
                    head(tx("Snapshot rapide")),
                    it(tx("Sauver le rapide"), "F6", Act::Cmd(Command::QuickSave)),
                    it(tx("Charger le rapide"), "F7", Act::Cmd(Command::QuickLoad)),
                    blank(),
                    retour(ui),
                ],
            ),
            Page::Fixed(PageId::Machine) => {
                let plus = c.model.profile().plus;
                let added = c.ext_roms.iter().take(rom_slots(c.model)).filter(|r| r.is_some()).count();
                (
                    tx("Machine").into(),
                    if st.power_pending { tx("a rallumer") } else { "" }.into(),
                    vec![
                        head(tx("Modele et ROMs")),
                        choice(tx("Modele"), model_name(c.model), Act::Choice(Field::Model)),
                        // CD-ROM-002 : langue des ROMs système du modèle
                        choice(
                            tx("Langue"),
                            &if c.language == Language::Auto {
                                format!("auto ({})", tx(language_label(st.language)))
                            } else {
                                tx(language_label(c.language)).to_string()
                            },
                            Act::Choice(Field::Language),
                        ),
                        if plus {
                            pick(tx("Cartouche"), c.cartridge.as_deref().map_or(tx("(systeme)"), file_name), Target::Cartridge)
                        } else {
                            pick(tx("ROM systeme"), c.rom.as_deref().map_or(tx("(du modele)"), file_name), Target::Rom)
                        },
                        // CD-ROM-004 : ROM reconnue à la dernière mise sous tension
                        info(tx("Version"), st.rom),
                        sub(tx("ROMs d'extension"), trf(ui, "{} ajoutee(s)", &[&format!("{added}")]), PageId::Roms),
                        blank(),
                        head(tx("Peripheriques")),
                        pick("Multiface II", c.multiface.as_deref().map_or(tx("(aucun)"), file_name), Target::Multiface),
                        blank(),
                        head(tx("Alimentation")),
                        it(tx("Reset"), "Maj+F5", Act::Cmd(Command::Reset)),
                        it(tx("Mise sous tension"), if st.power_pending { tx("(requise)") } else { "" }, Act::Cmd(Command::PowerOn))
                            .hint("Entree : rallumer (modele et ROMs)"),
                        blank(),
                        retour(ui),
                    ],
                )
            }
            Page::Fixed(PageId::Keyboard) => (
                tx("Clavier et manettes").into(),
                String::new(),
                vec![
                    choice(
                        tx("Agencement"),
                        &if c.layout == Layout::Auto {
                            format!("auto ({})", layout_name(st.layout))
                        } else {
                            layout_name(c.layout).to_string()
                        },
                        Act::Choice(Field::Layout),
                    ),
                    choice(
                        tx("Mode (F11)"),
                        if c.kb_mode == KbMode::Symbolic { tx("symbolique") } else { tx("positionnel") },
                        Act::Choice(Field::KbMode),
                    ),
                    choice(tx("Joystick au clavier (F8)"), on_off(ui, c.joy_keys), Act::Choice(Field::JoyKeys)),
                    blank(),
                    head(tx("Manettes")),
                    // CD-PAD-005 : joystick du CPC n ← manette n, ou l'autre si échangés
                    info("Joystick 1", st.pads[usize::from(c.joy_swap)].unwrap_or(tx("(aucune)"))),
                    info("Joystick 2", st.pads[usize::from(!c.joy_swap)].unwrap_or(tx("(aucune)"))),
                    choice(tx("Echanger les joysticks"), on_off(ui, c.joy_swap), Act::Choice(Field::JoySwap)),
                    blank(),
                    retour(ui),
                ],
            ),
            Page::Fixed(PageId::Video) => (
                tx("Video").into(),
                String::new(),
                {
                    let mut v = vec![
                        choice(tx("Moniteur"), if c.monitor == Monitor::Green { tx("vert") } else { tx("couleur") }, Act::Choice(Field::Monitor)),
                        choice("Scanlines", on_off(ui, c.scanlines), Act::Choice(Field::Scanlines)),
                    ];
                    // CD-API-007 : sur le Pi, toujours en plein écran
                    if !st.fullscreen_only {
                        v.push(choice(tx("Taille de la fenetre"), &format!("x{}", c.scale), Act::Choice(Field::Scale)));
                        v.push(choice(tx("Plein ecran (F2)"), on_off(ui, c.fullscreen), Act::Choice(Field::Fullscreen)));
                    }
                    v.extend([blank(), retour(ui)]);
                    v
                },
            ),
            Page::Fixed(PageId::Audio) => {
                let v = c.volume.min(10) as usize;
                (
                    "Audio".into(),
                    String::new(),
                    vec![
                        choice(tx("Volume"), &format!("{}{} {v:>2}", "#".repeat(v), ".".repeat(10 - v)), Act::Choice(Field::Volume)),
                        choice(tx("Stereo"), on_off(ui, c.stereo), Act::Choice(Field::Stereo)),
                        choice(tx("Son de la cassette"), on_off(ui, c.tape_sound), Act::Choice(Field::TapeSound)),
                        blank(),
                        retour(ui),
                    ],
                )
            }
            Page::Fixed(PageId::System) => (
                tx("Systeme").into(),
                String::new(),
                {
                    // CD-I18N-003 : langue des menus, chaque langue écrite dans la sienne
                    let lang = match c.ui_language {
                        UiLanguage::Auto => format!("auto ({})", native(ui)),
                        UiLanguage::Fr => native(Ui::Fr).into(),
                        UiLanguage::En => native(Ui::En).into(),
                        UiLanguage::Es => native(Ui::Es).into(),
                    };
                    let mut v = vec![
                        choice(tx("Langue des menus"), &lang, Act::Choice(Field::UiLanguage)),
                        blank(),
                        it(tx("Sauver la configuration"), "", Act::Cmd(Command::SaveConfig)),
                        info("", tx("(sauvee aussi a chaque changement)")),
                        sub(tx("Raccourcis"), "F1", PageId::Help),
                    ];
                    if st.debug != DebugServer::Unavailable {
                        v.push(sub(tx("Debogage"), on_off(ui, st.debug != DebugServer::Off), PageId::Debug));
                    }
                    v.push(blank());
                    // CD-API-006
                    if st.power_menu {
                        v.push(it(tx("Eteindre"), "", Act::Cmd(Command::Quit)).hint("Entree : eteindre l'appareil"));
                        v.push(it(tx("Redemarrer"), "", Act::Cmd(Command::Reboot)).hint("Entree : redemarrer l'appareil"));
                    } else {
                        v.push(it(tx("Quitter"), "", Act::Cmd(Command::Quit)).hint("Entree : quitter Rusty CPC"));
                    }
                    v.extend([blank(), retour(ui)]);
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
                            (None, _) => tx("(vide)").into(),
                        };
                        pick(&format!("Slot {i:>2}"), name, Target::Slot(i))
                    })
                    .collect();
                v.push(blank());
                v.push(
                    it(tx("Mise sous tension"), if st.power_pending { tx("(requise)") } else { "" }, Act::Cmd(Command::PowerOn))
                        .hint("Entree : rallumer (modele et ROMs)"),
                );
                v.push(retour(ui));
                (tx("ROMs d'extension").into(), format!("CPC {}", model_name(c.model)), v)
            }
            // CD-MNU-009
            Page::Fixed(PageId::Debug) => {
                let (on, address) = match st.debug {
                    DebugServer::On(port) => (true, format!("127.0.0.1:{port}")),
                    _ => (false, tx("arrete").into()),
                };
                let v = vec![
                    choice(tx("Serveur GDB"), on_off(ui, on), Act::Cmd(Command::DebugServer(!on))),
                    info("", tx("(eteint a chaque demarrage)")),
                    it(format!("{}...", tx("Port")), format!("{}", st.debug_port), Act::Port).hint("Entree : changer le port"),
                    blank(),
                    info(tx("Adresse"), address),
                    info(tx("Client"), tx(if st.debug_client { "connecte" } else { "(aucun)" })),
                    blank(),
                    retour(ui),
                ];
                (tx("Debogage").into(), String::new(), v)
            }
            Page::Port(text) => {
                let input = Item {
                    line: line(tx("Port"), format!("[{text}]"), false, Style::Input),
                    act: Act::Digits,
                    hint: "Taper le numero     Entree : valider",
                };
                let v = vec![input, blank(), it(tx("Annuler"), "", Act::Back).hint("Entree : annuler")];
                (tx("Port du serveur GDB").into(), String::new(), v)
            }
            Page::Fixed(PageId::Help) => {
                let mut v: Vec<Item> = HELP.iter().filter(|l| !(st.fullscreen_only && l.starts_with("F2 "))).map(|&l| info(tx(l), "")).collect();
                v.push(blank());
                v.extend(ROM_NOTICE.iter().map(|&l| info(tx(l), "")));
                v.extend([blank(), retour(ui)]);
                (tx("Raccourcis").into(), String::new(), v)
            }
            Page::Picker { target, dir, entries } => self.picker(st, *target, dir, entries),
            Page::NewMedia { target, dir, name, format } => {
                let disk = *target != Target::Tape;
                let mut v = vec![Item {
                    line: line(tx("Nom"), format!("[{name}]{}", ext(*target)), false, Style::Input),
                    act: Act::Name,
                    hint: "Taper le nom     Retour arriere : effacer",
                }];
                if disk {
                    let f = if *format == BlankFormat::Data { "DATA 178K" } else { "SYSTEM 169K" };
                    v.push(choice(tx("Format"), f, Act::Format));
                }
                v.push(info(tx("Dossier"), fit_left(&short(dir), 28)));
                v.push(blank());
                let create = match target {
                    Target::Disk(d) => trf(ui, "Creer et inserer en {}", &[&format!("{}", letter(*d))]),
                    _ => tx("Creer et inserer").into(),
                };
                v.push(it(create, "", Act::Create).hint("Entree : creer le fichier"));
                v.push(it(tx("Annuler"), "", Act::Back).hint("Entree : annuler"));
                if !disk {
                    v.extend([blank(), info(tx("La bande vierge attend REC :"), ""), info(tx("Platine > enregistrement"), "")]);
                }
                let (title, right) = match target {
                    Target::Disk(d) => (tx("Nouvelle disquette"), trf(ui, "-> lecteur {}", &[&format!("{}", letter(*d))])),
                    _ => (tx("Nouvelle cassette"), tx("-> platine").into()),
                };
                (title.into(), right, v)
            }
        }
    }

    /// Navigateur de fichiers. CD-MNU-003.
    fn picker(&self, st: &Status, target: Target, dir: &str, entries: &[DirEntry]) -> (String, String, Vec<Item>) {
        let c = st.config;
        let ui = st.ui;
        let tx = |s: &'static str| tr(ui, s);
        let title = match target {
            Target::Disk(d) => trf(ui, "Inserer en {}", &[&format!("{}", letter(d))]),
            Target::Tape => tx("Inserer une cassette").into(),
            Target::Snapshot => tx("Charger un snapshot").into(),
            Target::Rom => tx("ROM systeme").into(),
            Target::Cartridge => tx("Cartouche").into(),
            Target::Slot(n) => trf(ui, "ROM du slot {}", &[&format!("{n}")]),
            Target::Multiface => tx("ROM du Multiface II").into(),
        };
        let mut v = vec![info("", fit_left(dir, 40))];
        let in_zip = zip_split(dir).is_some();
        match target {
            Target::Disk(_) if !in_zip => {
                v.push(it(tx("(nouvelle disquette ici...)"), "", Act::NewMedia(target)).hint("Entree : creer dans ce dossier"))
            }
            Target::Tape if !in_zip => {
                v.push(it(tx("(nouvelle cassette ici...)"), "", Act::NewMedia(target)).hint("Entree : creer dans ce dossier"))
            }
            Target::Rom => v.push(it(tx("(ROM du modele)"), "", Act::Clear)),
            Target::Cartridge => v.push(it(tx("(cartouche systeme)"), "", Act::Clear)),
            Target::Slot(_) => v.push(it(tx("(vider le slot)"), "", Act::Clear)),
            Target::Multiface => v.push(it(tx("(retirer le Multiface)"), "", Act::Clear)),
            _ => {}
        }
        if parent(dir) != dir {
            v.push(it("..", "", Act::Up).hint("Entree : dossier parent"));
        }
        // CD-MNU-008 : dossiers de l'hôte depuis celui des médias, et retour
        let home = target.kind().home();
        if dir == home {
            for (label, url) in st.places {
                v.push(it(format!("[{}]", tx(label)), "", Act::Go(url.clone())).hint("Entree : ouvrir le dossier"));
            }
        } else if !st.places.is_empty() && split(dir).0 != split(&home).0 {
            v.push(it(format!("[{}]", tx("Dossier des medias")), "", Act::Go(home)).hint("Entree : ouvrir le dossier"));
        }
        let inserted: Vec<(&Option<String>, &str)> = match target {
            Target::Disk(_) => vec![(&c.disk_a, "A"), (&c.disk_b, "B")],
            Target::Tape => vec![(&c.tape, "K7")],
            _ => vec![],
        };
        for e in entries {
            if e.is_dir {
                v.push(it(format!("[{}]", e.name), "", Act::Entry(e.clone())).hint("Entree : ouvrir le dossier"));
                continue;
            }
            let full = join(dir, &e.name);
            let marks: Vec<&str> = inserted.iter().filter(|(p, _)| p.as_deref() == Some(full.as_str())).map(|(_, m)| *m).collect();
            let value = if marks.is_empty() { size(e.size) } else { format!("<{}", marks.join(" ")) };
            let hint = if target == Target::Snapshot { "Entree : charger" } else { "Entree : inserer     Echap : annuler" };
            v.push(it(e.name.clone(), value, Act::Entry(e.clone())).hint(hint));
        }
        if entries.is_empty() {
            v.push(info(tx("(aucun fichier)"), ""));
        }
        (title, String::new(), v)
    }

    /// Titre, lignes, ligne choisie et pied de page pour l'affichage. CD-UI-002.
    pub fn view(&self, st: &Status) -> View {
        let (title, right, items) = self.items(st);
        let selected = fix(self.stack.last().map_or(0, |s| s.1), &items);
        let msg = self.note.clone().or(st.message.map(String::from));
        let footer = msg.clone().unwrap_or_else(|| items.get(selected).map_or("", |i| tr(st.ui, i.hint)).into());
        let mut lines: Vec<Line> = items.into_iter().map(|i| i.line).collect();
        if let Some(l) = lines.get_mut(selected).filter(|l| l.style == Style::Input) {
            if let Some(i) = l.value.rfind(']') {
                l.value.insert(i, '_'); // curseur
            }
        }
        View { title, right, lines, selected, footer, message: msg.is_some() }
    }

    fn open_dir(&mut self, vfs: &mut Vfs, ui: Ui, target: Target, dir: String, replace: bool) {
        match vfs.browse(&dir, target.kind()) {
            Ok(entries) => {
                let page = (Page::Picker { target, dir, entries }, 0);
                if replace {
                    *self.stack.last_mut().expect("pile non vide") = page;
                } else {
                    self.stack.push(page);
                }
            }
            Err(e) => self.note = Some(format!("{dir} : {}", e.explain(ui))),
        }
    }

    /// Dossier du média inséré pour cette cible, s'il y en a un.
    fn inserted_dir(st: &Status, t: Target) -> Option<String> {
        let c = st.config;
        let p = match t {
            Target::Disk(0) => &c.disk_a,
            Target::Disk(_) => &c.disk_b,
            Target::Tape => &c.tape,
            _ => return None,
        };
        p.as_deref().map(media_dir)
    }

    /// Choix de la platine : arrêt → lecture → enregistrement (lecture sautée sur une bande vierge ou finie).
    fn deck(&mut self, st: &Status, fwd: bool) -> Option<Command> {
        if st.config.tape.is_none() {
            self.note = Some(tr(st.ui, "Pas de cassette").into());
            return None;
        }
        let t = &st.tape;
        let cur = if t.recording { 2 } else { usize::from(t.play) };
        let step = if fwd { 1 } else { 2 };
        let mut next = (cur + step) % 3;
        if next == 1 && (t.blocks == 0 || t.at_end) {
            next = (next + step) % 3;
        }
        Some([Command::TapeStop, Command::TapePlay, Command::TapeRecord][next].clone())
    }

    /// Bouton « Créer » du dialogue : vérifie le nom puis revient au lecteur ou à la platine. CD-MNU-006.
    fn create(&mut self, vfs: &mut Vfs, ui: Ui) -> Option<Command> {
        let Some((Page::NewMedia { target, dir, name, format }, _)) = self.stack.last() else { return None };
        let (target, dir, format, x) = (*target, dir.clone(), *format, ext(*target));
        let mut stem = name.trim().to_string();
        if stem.to_ascii_lowercase().ends_with(x) {
            stem.truncate(stem.len() - x.len());
        }
        let file = format!("{stem}{x}");
        let err = if stem.is_empty() {
            Some(tr(ui, "Nom vide").into())
        } else if exists(vfs, &dir, &file) {
            Some(trf(ui, "{} existe deja", &[&file]))
        } else {
            None
        };
        if let Some(e) = err {
            self.note = Some(e);
            self.stack.last_mut().expect("pile non vide").1 = 0;
            return None;
        }
        while self.stack.len() > 1 && !matches!(self.page(), Some(PageId::Drive(_) | PageId::Tape)) {
            self.stack.pop();
        }
        let path = join(&dir, &file);
        Some(match target {
            Target::Disk(d) => Command::NewDisk(d, path, format),
            _ => Command::NewTape(path),
        })
    }

    /// Touche de déplacement maintenue : comme un appui, mais sans boucler en bout de liste. CD-MNU-002.
    pub fn repeat(&mut self, nav: Nav, st: &Status) {
        let (_, _, items) = self.items(st);
        let top = self.stack.last_mut().expect("pile non vide");
        top.1 = step(nav, fix(top.1, &items), &items, false);
    }

    /// Traite une touche ; renvoie la commande produite. CD-MNU-002, CD-MNU-003.
    pub fn handle(&mut self, nav: Nav, st: &Status, vfs: &mut Vfs) -> Option<Command> {
        let (_, _, items) = self.items(st);
        let top = self.stack.last_mut().expect("pile non vide");
        let sel = fix(top.1, &items);
        top.1 = sel;
        if matches!(nav, Nav::Up | Nav::Down | Nav::PageUp | Nav::PageDown) {
            top.1 = step(nav, sel, &items, true);
            self.note = None;
            return None;
        }
        let act = &items[sel].act;
        if let (Act::Name, Some((Page::NewMedia { name, .. }, _))) = (act, self.stack.last_mut()) {
            match nav {
                Nav::Char(c) if name_char(c) && name.chars().count() < NAME_MAX => name.push(c),
                Nav::Erase => {
                    name.pop();
                }
                Nav::Enter | Nav::Right => {
                    self.stack.last_mut().expect("pile non vide").1 =
                        items.iter().position(|i| matches!(i.act, Act::Create)).unwrap_or(sel);
                }
                Nav::Back | Nav::Left => return self.back(),
                _ => {}
            }
            return None;
        }
        if let (Act::Digits, Some((Page::Port(text), _))) = (act, self.stack.last_mut()) {
            match nav {
                Nav::Char(c) => {
                    if let Some(d) = digit(c, st.layout).filter(|_| text.len() < 5) {
                        text.push(d);
                    }
                }
                Nav::Erase => {
                    text.pop();
                }
                Nav::Enter | Nav::Right => match text.parse::<u16>() {
                    Ok(port) if port != 0 => {
                        self.stack.pop();
                        return Some(Command::DebugPort(port));
                    }
                    _ => {
                        self.note = Some(tr(st.ui, "Port : de 1 a 65535").into());
                        return None;
                    }
                },
                Nav::Back | Nav::Left => {
                    self.note = None;
                    return self.back();
                }
                _ => {}
            }
            self.note = None;
            return None;
        }
        if let Nav::Char(_) = nav {
            return None;
        }
        self.note = None;
        if matches!(nav, Nav::Enter | Nav::Right | Nav::Left) {
            let fwd = nav != Nav::Left;
            match act {
                Act::Choice(f) => return Some(Command::Config(Box::new(cycle(st.config, *f, fwd)))),
                Act::Deck => return self.deck(st, fwd),
                Act::Cmd(c @ Command::DebugServer(_)) => return Some(c.clone()),
                Act::Protect(d) => {
                    let inserted = if *d == 0 { &st.config.disk_a } else { &st.config.disk_b };
                    if inserted.is_none() {
                        self.note = Some(trf(st.ui, "Pas de disquette en {}", &[&format!("{}", letter(*d))]));
                        return None;
                    }
                    return Some(Command::ProtectDisk(*d, !st.drives[*d].protected));
                }
                Act::Format => {
                    if let Some((Page::NewMedia { format, .. }, _)) = self.stack.last_mut() {
                        *format = if *format == BlankFormat::Data { BlankFormat::System } else { BlankFormat::Data };
                    }
                    return None;
                }
                _ => {}
            }
        }
        if matches!(nav, Nav::Back | Nav::Left | Nav::Erase) {
            return self.back();
        }
        match act {
            Act::Open(p) => self.stack.push((Page::Fixed(*p), 0)),
            Act::Cmd(c) => return Some(c.clone()),
            Act::Back => return self.back(),
            Act::Note(t) => self.note = Some((*t).into()),
            Act::Pick(t) => {
                let home = t.kind().home();
                match Self::inserted_dir(st, *t) {
                    Some(d) if vfs.browse(&d, t.kind()).is_ok() => self.open_dir(vfs, st.ui, *t, d, false),
                    _ => self.open_dir(vfs, st.ui, *t, home, false),
                }
            }
            Act::NewMedia(t) => {
                let dir = match self.stack.last() {
                    Some((Page::Picker { dir, .. }, _)) => dir.clone(),
                    _ => Self::inserted_dir(st, *t).unwrap_or_else(|| t.kind().home()),
                };
                let stem = tr(st.ui, if *t == Target::Tape { "cassette" } else { "disque" });
                let name = free_name(vfs, &dir, stem, ext(*t));
                self.stack.push((Page::NewMedia { target: *t, dir, name, format: BlankFormat::Data }, 0));
            }
            Act::Create => return self.create(vfs, st.ui),
            Act::Port => self.stack.push((Page::Port(format!("{}", st.debug_port)), 0)),
            Act::Clear => {
                if let Some((Page::Picker { target, .. }, _)) = self.stack.last() {
                    let t = *target;
                    self.stack.pop();
                    let mut c = st.config.clone();
                    match t {
                        Target::Slot(n) => c.ext_roms[n] = None,
                        Target::Multiface => c.multiface = None,
                        Target::Rom => c.rom = None,
                        Target::Cartridge => c.cartridge = None,
                        _ => {}
                    }
                    return Some(Command::Config(Box::new(c)));
                }
            }
            Act::Go(d) => {
                if let Some((Page::Picker { target, .. }, _)) = self.stack.last() {
                    let t = *target;
                    self.open_dir(vfs, st.ui, t, d.clone(), true);
                }
            }
            Act::Up => {
                if let Some((Page::Picker { target, dir, .. }, _)) = self.stack.last() {
                    let (t, up) = (*target, parent(dir));
                    self.open_dir(vfs, st.ui, t, up, true);
                }
            }
            Act::Entry(e) => {
                let Some((Page::Picker { target, dir, .. }, _)) = self.stack.last() else { return None };
                let (t, path) = (*target, join(dir, &e.name));
                if e.is_dir {
                    self.open_dir(vfs, st.ui, t, path, true);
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
            Act::Choice(_) | Act::Deck | Act::Protect(_) | Act::Format | Act::Name | Act::Digits | Act::Info => {}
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
    use crate::i18n::{tr, Ui};
    use Nav::{Back, Down, Enter, Erase, Left, PageDown, PageUp, Right, Up};

    fn fss() -> Vec<Box<dyn FileSystem>> {
        vec![Box::new(
            MemFs::new("sd")
                .with("/rusty-cpc/disks/b.dsk", &[0; 2000])
                .with("/rusty-cpc/disks/jeux/a.dsk", &[0])
                .with("/rusty-cpc/disks/lisez.txt", &[0])
                .with("/rusty-cpc/roms/cpc6128f.rom", &[0]),
        )]
    }

    fn press_st(m: &mut Menu, st: &Status, fs: &mut Vec<Box<dyn FileSystem>>, keys: &[Nav]) -> Option<Command> {
        let mut out = None;
        for &k in keys {
            out = m.handle(k, st, &mut Vfs { fss: fs });
        }
        out
    }

    fn press(m: &mut Menu, cfg: &Config, keys: &[Nav]) -> Option<Command> {
        press_st(m, &Status::new(cfg), &mut fss(), keys)
    }

    fn view(m: &Menu, cfg: &Config) -> View {
        m.view(&Status::new(cfg))
    }

    fn labels(m: &Menu, cfg: &Config) -> Vec<String> {
        view(m, cfg).lines.into_iter().map(|l| l.label).collect()
    }

    /// Valeur de la ligne `label`.
    fn value(v: &View, label: &str) -> String {
        v.lines.iter().find(|l| l.label == label).map(|l| l.value.clone()).unwrap_or_else(|| panic!("{label} absent"))
    }

    fn selected(m: &Menu, cfg: &Config) -> String {
        let v = view(m, cfg);
        v.lines[v.selected].label.clone()
    }

    /// Vérifie : CD-MNU-001
    #[test]
    fn menu_tree() {
        let cfg = Config::default();
        let mut m = Menu::new();
        let v = view(&m, &cfg);
        assert_eq!((v.title.as_str(), v.right.as_str()), ("Rusty CPC", "CPC 6128"));
        let items: Vec<&str> = v.lines.iter().filter(|l| l.style.selectable()).map(|l| l.label.as_str()).collect();
        assert_eq!(items, ["Reprendre", "Medias", "Machine", "Clavier et manettes", "Video", "Audio", "Systeme"]);
        assert!(v.lines[2].sub, "sous-menu : >");
        assert_eq!(value(&v, "A"), "(vide)");
        for (i, page) in [PageId::Media, PageId::Machine, PageId::Keyboard, PageId::Video, PageId::Audio, PageId::System]
            .into_iter()
            .enumerate()
        {
            m.reset();
            let mut keys = vec![Down; i + 1];
            keys.push(Enter);
            press(&mut m, &cfg, &keys);
            assert_eq!(m.page(), Some(page));
            assert_eq!(labels(&m, &cfg).last().map(String::as_str), Some("Retour"));
        }
        // Médias : lecteurs, platine, snapshots
        m.open(PageId::Media);
        let v = view(&m, &cfg);
        assert_eq!(v.lines[0].style, Style::Head);
        assert_eq!((value(&v, "Lecteur A"), value(&v, "Platine")), ("(vide)".into(), "(vide)".into()));
        for (keys, page) in [
            (&[Enter][..], PageId::Drive(0)),
            (&[Down, Enter], PageId::Drive(1)),
            (&[Down, Down, Enter], PageId::Tape),
            (&[Down, Down, Down, Enter], PageId::Snapshots),
        ] {
            m.open(PageId::Media);
            press(&mut m, &cfg, keys);
            assert_eq!(m.page(), Some(page));
        }
    }

    /// Vérifie : CD-MNU-002
    #[test]
    fn navigation() {
        let cfg = Config::default();
        let mut m = Menu::new();
        assert_eq!(press(&mut m, &cfg, &[Enter]), Some(Command::Resume));
        assert_eq!(press(&mut m, &cfg, &[Up, Enter]), None, "haut boucle sur Systeme");
        assert_eq!(m.page(), Some(PageId::System));
        assert_eq!(press(&mut m, &cfg, &[Down, Down, Down, Enter]), Some(Command::Quit));
        assert_eq!(press(&mut m, &cfg, &[Back]), None);
        assert_eq!(m.page(), Some(PageId::Main));
        assert_eq!(press(&mut m, &cfg, &[Erase]), Some(Command::Resume), "retour arrière sur l'accueil : reprendre");
        // en-têtes et lignes vides sautés, dans les deux sens
        m.open(PageId::Media);
        assert_eq!(selected(&m, &cfg), "Lecteur A", "l'en-tête n'est pas choisi");
        let mut seen = vec![];
        for _ in 0..5 {
            press(&mut m, &cfg, &[Down]);
            seen.push(selected(&m, &cfg));
        }
        assert_eq!(seen, ["Lecteur B", "Platine", "Snapshots", "Retour", "Lecteur A"]);
        press(&mut m, &cfg, &[Up]);
        assert_eq!(selected(&m, &cfg), "Retour");
        // Choix : droite et Entrée avancent, gauche recule
        m.reset();
        let c = press(&mut m, &cfg, &[Down, Down, Enter, Right]);
        assert_eq!(m.page(), Some(PageId::Machine));
        assert_eq!(c, Some(Command::Config(Box::new(Config { model: Model::Cpc464Plus, ..cfg.clone() }))));
        let c = press(&mut m, &cfg, &[Left]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { model: Model::Cpc664, ..cfg.clone() }))));
        m.reset();
        let c = press(&mut m, &cfg, &[Down, Down, Down, Down, Down, Enter, Left]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { volume: 7, ..cfg.clone() }))));
        assert_eq!(value(&view(&m, &cfg), "Volume"), "< ########..  8 >");
        // pied : aide de la ligne choisie
        let v = view(&m, &cfg);
        assert_eq!((v.footer.as_str(), v.message), ("<- -> : changer     Echap : retour", false));
    }

    /// Vérifie : CD-API-006
    #[test]
    fn power_menu() {
        let cfg = Config::default();
        let mut fs = fss();
        let mut m = Menu::new();
        m.open(PageId::System);
        let st = Status { power_menu: true, ..Status::new(&cfg) };
        let names: Vec<String> = m.view(&st).lines.into_iter().map(|l| l.label).collect();
        assert!(names.iter().any(|n| n == "Eteindre") && names.iter().any(|n| n == "Redemarrer"), "{names:?}");
        assert!(!names.iter().any(|n| n == "Quitter"));
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Enter]), Some(Command::Quit));
        m.open(PageId::System);
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Down, Enter]), Some(Command::Reboot));
        // sur PC : Quitter seulement
        m.open(PageId::System);
        assert!(labels(&m, &cfg).iter().any(|n| n == "Quitter"));
        assert!(!labels(&m, &cfg).iter().any(|n| n == "Eteindre"));
    }

    /// Vérifie : CD-MNU-009
    #[test]
    fn debug_page() {
        let cfg = Config::default();
        let mut fs = fss();
        let mut m = Menu::new();
        // sans serveur possible (Pi) : rien dans le menu Système
        m.open(PageId::System);
        assert!(!labels(&m, &cfg).iter().any(|n| n == "Debogage"));
        let off = Status { debug: DebugServer::Off, ..Status::new(&cfg) };
        assert_eq!(press_st(&mut m, &off, &mut fs, &[Down, Down, Down, Enter]), None);
        assert_eq!(m.page(), Some(PageId::Debug));
        let v = m.view(&off);
        assert_eq!((value(&v, "Serveur GDB"), value(&v, "Port...")), ("< non >".into(), "6128".into()));
        assert_eq!((value(&v, "Adresse"), value(&v, "Client")), ("arrete".into(), "(aucun)".into()));
        // Entrée, gauche et droite ouvrent ou arrêtent
        for k in [Enter, Left, Right] {
            assert_eq!(press_st(&mut m, &off, &mut fs, &[k]), Some(Command::DebugServer(true)));
        }
        let on = Status { debug: DebugServer::On(7000), debug_client: true, ..Status::new(&cfg) };
        let v = m.view(&on);
        assert_eq!((value(&v, "Adresse"), value(&v, "Client")), ("127.0.0.1:7000".into(), "connecte".into()));
        assert_eq!(press_st(&mut m, &on, &mut fs, &[Left]), Some(Command::DebugServer(false)));

        // port : chiffres seulement, cinq au plus, de 1 à 65535
        press_st(&mut m, &off, &mut fs, &[Down, Enter]);
        assert!(m.wants_text());
        assert_eq!(value(&m.view(&off), "Port"), "[6128_]");
        press_st(&mut m, &off, &mut fs, &[Erase; 5]);
        assert_eq!(press_st(&mut m, &off, &mut fs, &[Enter]), None);
        assert!(m.view(&off).message, "vide : refusé");
        press_st(&mut m, &off, &mut fs, &[Nav::Char('x'), Nav::Char('&'), Nav::Char('7')]);
        press_st(&mut m, &off, &mut fs, &[Nav::Char('0'); 5]);
        assert_eq!(value(&m.view(&off), "Port"), "[70000_]");
        assert_eq!(press_st(&mut m, &off, &mut fs, &[Enter]), None);
        assert!(m.view(&off).message, "trop grand : refusé");
        assert_eq!(press_st(&mut m, &off, &mut fs, &[Erase, Enter]), Some(Command::DebugPort(7000)));
        assert_eq!(m.page(), Some(PageId::Debug));
        // clavier français : rangée du haut sans Maj
        let fr = Status { layout: Layout::Fr, debug: DebugServer::Off, ..Status::new(&cfg) };
        press_st(&mut m, &fr, &mut fs, &[Enter, Erase, Erase, Erase, Erase, Nav::Char('&'), Nav::Char('é')]);
        assert_eq!(press_st(&mut m, &fr, &mut fs, &[Nav::Char('à'), Enter]), Some(Command::DebugPort(120)));
        // abandon
        assert_eq!(press_st(&mut m, &off, &mut fs, &[Enter, Back]), None);
        assert_eq!(m.page(), Some(PageId::Debug));
    }

    /// Vérifie : CD-PAD-005
    #[test]
    fn keyboard_page_pads() {
        let mut cfg = Config::default();
        let mut m = Menu::new();
        m.open(PageId::Keyboard);
        let st = Status { pads: [Some("Manette A"), None], ..Status::new(&cfg) };
        let v = m.view(&st);
        assert_eq!(value(&v, "Joystick 1"), "Manette A");
        assert_eq!(value(&v, "Joystick 2"), "(aucune)");
        assert!(value(&v, "Echanger les joysticks").contains("non"));
        // la croix va de « Joystick au clavier » à « Echanger », sans s'arrêter sur les noms
        let c = press_st(&mut m, &st, &mut fss(), &[Nav::Down, Nav::Down, Nav::Down, Nav::Enter]);
        let Some(Command::Config(c)) = c else { panic!("{c:?}") };
        assert!(c.joy_swap);
        cfg.joy_swap = true;
        let st = Status { pads: [Some("Manette A"), None], ..Status::new(&cfg) };
        let v = m.view(&st);
        assert_eq!((value(&v, "Joystick 1").as_str(), value(&v, "Joystick 2").as_str()), ("(aucune)", "Manette A"), "échangés");
    }

    /// Vérifie : CD-API-007
    #[test]
    fn fullscreen_only_hides_window_settings() {
        let cfg = Config::default();
        let mut m = Menu::new();
        m.open(PageId::Video);
        let st = Status { fullscreen_only: true, ..Status::new(&cfg) };
        let pi: Vec<String> = m.view(&st).lines.into_iter().map(|l| l.label).collect();
        assert!(pi.iter().any(|n| n == "Scanlines"), "{pi:?}");
        assert!(!pi.iter().any(|n| n.starts_with("Taille") || n.starts_with("Plein")), "{pi:?}");
        // sur PC : les deux réglages restent
        assert!(labels(&m, &cfg).iter().any(|n| n.starts_with("Plein ecran")));
        // aide sans F2 sur le Pi
        m.open(PageId::Help);
        let help: Vec<String> = m.view(&st).lines.into_iter().map(|l| l.label).collect();
        assert!(!help.iter().any(|n| n.starts_with("F2 ")), "{help:?}");
        assert!(labels(&m, &cfg).iter().any(|n| n.starts_with("F2 ")));
    }

    /// Vérifie : CD-MNU-007
    #[test]
    fn media_folder_lines() {
        let cfg = Config::default();
        let mut fs = fss();
        let mut m = Menu::new();
        m.open(PageId::Media);
        assert!(!labels(&m, &cfg).iter().any(|n| n == "Ouvrir le dossier"), "masqué sans dossier (Pi)");
        let st = Status { media_folder: Some("~/Documents/Rusty CPC"), ..Status::new(&cfg) };
        let v = m.view(&st);
        let i = v.lines.iter().position(|l| l.label == "Ouvrir le dossier").expect("ligne");
        assert_eq!(v.lines[i - 1].label, "Dossier des medias", "sous son titre");
        assert_eq!(v.lines[i + 1].value, "~/Documents/Rusty CPC", "chemin sous l'action");
        // Lecteur A, Lecteur B, Platine, Snapshots, puis l'action
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Down, Enter]), Some(Command::OpenMediaFolder));
        let st = Status { ui: Ui::Es, ..st };
        assert!(m.view(&st).lines.iter().any(|l| l.label == "Abrir la carpeta"));
    }

    /// Vérifie : CD-MNU-008
    #[test]
    fn picker_places() {
        let cfg = Config::default();
        let mut fs = fss();
        fs.push(Box::new(MemFs::new("file").with("/home/u/Downloads/jeu.dsk", &[0])));
        let places = [("Dossier personnel", "file:/home/u".to_string()), ("Telechargements", "file:/home/u/Downloads".to_string())];
        let st = Status { places: &places, ..Status::new(&cfg) };
        let names = |m: &Menu, st: &Status| -> Vec<String> { m.view(st).lines.into_iter().skip(1).map(|l| l.label).collect() };
        let mut m = Menu::new();
        // Médias -> Lecteur A -> Insérer... : raccourcis dans le dossier des médias
        press_st(&mut m, &st, &mut fs, &[Down, Enter, Enter, Enter]);
        assert_eq!(names(&m, &st), ["(nouvelle disquette ici...)", "..", "[Dossier personnel]", "[Telechargements]", "[jeux]", "b.dsk"]);
        // Téléchargements, puis retour possible au dossier des médias
        press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Enter]);
        assert_eq!(m.view(&st).lines[0].value, "file:/home/u/Downloads");
        assert_eq!(names(&m, &st), ["(nouvelle disquette ici...)", "..", "[Dossier des medias]", "jeu.dsk"]);
        let c = press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Enter]);
        assert_eq!(c, Some(Command::InsertDisk(0, "file:/home/u/Downloads/jeu.dsk".into())));
        let cfg_a = Config { disk_a: Some("file:/home/u/Downloads/jeu.dsk".into()), ..cfg.clone() };
        let st = Status { places: &places, ..Status::new(&cfg_a) };
        press_st(&mut m, &st, &mut fs, &[Enter, Down, Down, Enter]);
        assert_eq!(m.view(&st).lines[0].value, "sd:/rusty-cpc/disks");
        // ailleurs dans le dossier des médias, ni raccourcis ni retour ; en espagnol, traduits
        press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Down, Enter]);
        assert_eq!(names(&m, &st), ["(nouvelle disquette ici...)", "..", "a.dsk"]);
        press_st(&mut m, &st, &mut fs, &[Down, Enter]);
        let st = Status { ui: Ui::Es, ..st };
        assert!(names(&m, &st).iter().any(|n| n == "[Descargas]"));
    }

    /// Vérifie : CD-MNU-003
    #[test]
    fn file_picker() {
        let cfg = Config::default();
        let mut m = Menu::new();
        // Médias -> Lecteur A -> Insérer...
        press(&mut m, &cfg, &[Down, Enter, Enter, Enter]);
        let v = view(&m, &cfg);
        assert_eq!(v.title, "Inserer en A");
        assert_eq!(v.lines[0].value, "sd:/rusty-cpc/disks", "chemin en tête");
        assert_eq!(labels(&m, &cfg)[1..], ["(nouvelle disquette ici...)", "..", "[jeux]", "b.dsk"], "dossiers d'abord, .txt filtré");
        assert_eq!(value(&v, "b.dsk"), "2K", "taille");
        let c = press(&mut m, &cfg, &[Down, Down, Enter, Down, Down, Enter]);
        assert_eq!(c, Some(Command::InsertDisk(0, "sd:/rusty-cpc/disks/jeux/a.dsk".into())));
        assert_eq!(m.page(), Some(PageId::Drive(0)), "retour à la page du lecteur");
        // inséré : le navigateur s'ouvre dans son dossier et le marque
        let cfg_a = Config { disk_a: Some("sd:/rusty-cpc/disks/jeux/a.dsk".into()), ..cfg.clone() };
        press(&mut m, &cfg_a, &[Enter]);
        assert_eq!(view(&m, &cfg_a).lines[0].value, "sd:/rusty-cpc/disks/jeux");
        assert_eq!(value(&view(&m, &cfg_a), "a.dsk"), "<A");
        // « .. » remonte, Échap referme le navigateur
        press(&mut m, &cfg, &[Down, Enter, Down, Enter]);
        assert_eq!(labels(&m, &cfg)[1..], ["(nouvelle disquette ici...)", "..", "[disks]", "[roms]"]);
        press(&mut m, &cfg, &[Back]);
        assert_eq!(m.page(), Some(PageId::Drive(0)));
        // ROM système : la commande porte la nouvelle configuration ; « (ROM du modele) » la retire
        m.reset();
        let c = press(&mut m, &cfg, &[Down, Down, Enter, Down, Down, Enter]);
        assert_eq!(labels(&m, &cfg)[1..], ["(ROM du modele)", "..", "cpc6128f.rom"]);
        assert_eq!(c, None);
        let c = press(&mut m, &cfg, &[Down, Down, Enter]);
        let rom = Config { rom: Some("sd:/rusty-cpc/roms/cpc6128f.rom".into()), ..cfg.clone() };
        assert_eq!(c, Some(Command::Config(Box::new(rom.clone()))));
        assert_eq!(value(&view(&m, &rom), "ROM systeme..."), "cpc6128f.rom");
        let c = press(&mut m, &rom, &[Enter, Enter]);
        assert_eq!(c, Some(Command::Config(Box::new(cfg))));
    }

    /// Vérifie : CD-MNU-002 (pages et touche maintenue)
    #[test]
    fn page_keys() {
        let cfg = Config::default();
        let st = Status::new(&cfg);
        let disks = (0..100).fold(MemFs::new("sd"), |f, i| f.with(&format!("/rusty-cpc/disks/d{i:02}.dsk"), &[0]));
        let mut fs: Vec<Box<dyn FileSystem>> = vec![Box::new(disks)];
        let mut m = Menu::new();
        // lignes : 0 chemin, 1 nouvelle disquette, 2 « .. », 3 à 102 les fichiers
        press_st(&mut m, &st, &mut fs, &[Down, Enter, Enter, Enter]);
        let first = "(nouvelle disquette ici...)";
        assert_eq!((view(&m, &cfg).lines.len(), selected(&m, &cfg).as_str()), (103, first));
        press_st(&mut m, &st, &mut fs, &[PageDown]);
        assert_eq!(selected(&m, &cfg), "d18.dsk", "20 lignes plus bas");
        press_st(&mut m, &st, &mut fs, &[PageDown, PageUp]);
        assert_eq!(selected(&m, &cfg), "d18.dsk", "aller et retour");
        // début : la ligne du chemin est sautée, pas de boucle
        press_st(&mut m, &st, &mut fs, &[PageUp, PageUp]);
        assert_eq!(selected(&m, &cfg), first);
        m.repeat(Up, &st);
        assert_eq!(selected(&m, &cfg), first, "maintenue : arrêt au début");
        press_st(&mut m, &st, &mut fs, &[Up]);
        assert_eq!(selected(&m, &cfg), "d99.dsk", "appui : boucle");
        // fin
        m.repeat(Down, &st);
        m.repeat(PageDown, &st);
        press_st(&mut m, &st, &mut fs, &[PageDown]);
        assert_eq!(selected(&m, &cfg), "d99.dsk", "arrêt à la fin");
        m.repeat(Up, &st);
        assert_eq!(selected(&m, &cfg), "d98.dsk");
        press_st(&mut m, &st, &mut fs, &[Down, Down]);
        assert_eq!(selected(&m, &cfg), first, "appui : boucle");
        // page courte : d'un bout à l'autre, en-têtes sautés
        m.reset();
        let top = selected(&m, &cfg);
        press_st(&mut m, &st, &mut fs, &[Up]);
        let last = selected(&m, &cfg);
        press_st(&mut m, &st, &mut fs, &[PageUp]);
        assert_eq!(selected(&m, &cfg), top);
        press_st(&mut m, &st, &mut fs, &[PageDown]);
        assert_eq!(selected(&m, &cfg), last);
        // une seule ligne sélectionnable (aide) : rien ne bouge
        m.open(PageId::Help);
        press_st(&mut m, &st, &mut fs, &[Down, Up, PageDown, PageUp]);
        assert_eq!(selected(&m, &cfg), "Retour");
    }

    /// Vérifie : CD-MNU-005
    #[test]
    fn rom_slots_page() {
        let cfg = Config::default(); // 6128
        let mut m = Menu::new();
        press(&mut m, &cfg, &[Down, Down, Enter, Down, Down, Down, Enter]);
        assert_eq!(m.page(), Some(PageId::Roms));
        let v = view(&m, &cfg);
        assert_eq!(v.lines.len(), 16 + 3);
        assert_eq!((v.lines[0].value.as_str(), v.lines[7].value.as_str(), v.lines[5].value.as_str()), ("BASIC", "AMSDOS", "(vide)"));
        assert_eq!(v.lines[5].label, "Slot  5...");
        assert_eq!(v.lines[17].label, "Mise sous tension");
        // Slot 5 : navigateur des ROMs, « (vider le slot) » en tête
        press(&mut m, &cfg, &[Down, Down, Down, Down, Down, Enter]);
        assert_eq!(labels(&m, &cfg)[1..], ["(vider le slot)", "..", "cpc6128f.rom"]);
        let c = press(&mut m, &cfg, &[Down, Down, Enter]).unwrap();
        assert_eq!(m.page(), Some(PageId::Roms), "retour à la page des slots");
        let Command::Config(c) = c else { panic!("{c:?}") };
        assert_eq!(c.ext_roms[5].as_deref(), Some("sd:/rusty-cpc/roms/cpc6128f.rom"));
        assert_eq!(view(&m, &c).lines[5].value, "cpc6128f.rom");
        m.open(PageId::Machine);
        assert_eq!(value(&view(&m, &c), "ROMs d'extension"), "1 ajoutee(s)");
        // Vider : défaut rendu
        m.open(PageId::Roms);
        let Some(Command::Config(c2)) = press(&mut m, &c, &[Down, Down, Down, Down, Down, Enter, Enter]) else { panic!() };
        assert_eq!(c2.ext_roms[5], None);
        // 464 : 8 slots, slot 7 sans AMSDOS ; Plus : 16 slots (carte de ROMs, CD-MEM-011)
        let c464 = Config { model: Model::Cpc464, ..Config::default() };
        let v = view(&m, &c464);
        assert_eq!((v.lines.len(), v.lines[7].value.as_str()), (8 + 3, "(vide)"));
        let plus = Config { model: Model::Cpc6128Plus, ..Config::default() };
        let v = view(&m, &plus);
        assert_eq!((v.lines.len(), v.lines[7].value.as_str()), (16 + 3, "AMSDOS"));
        let p464 = Config { model: Model::Cpc464Plus, ..Config::default() };
        assert_eq!(view(&m, &p464).lines.len(), 16 + 3);
        m.open(PageId::Machine);
        let v = view(&m, &plus);
        assert_eq!((value(&v, "Cartouche..."), value(&v, "ROMs d'extension")), ("(systeme)".into(), "0 ajoutee(s)".into()));
        // mise sous tension requise
        let st = Status { power_pending: true, ..Status::new(&cfg) };
        assert_eq!(m.view(&st).right, "a rallumer");
        assert_eq!(value(&m.view(&st), "Mise sous tension"), "(requise)");
    }

    /// Vérifie : CD-ROM-002, CD-ROM-004
    #[test]
    fn language_and_version() {
        let cfg = Config::default();
        let mut m = Menu::new();
        m.open(PageId::Machine);
        let st = Status { language: Language::Fr, rom: "6128 francais (f3)", ..Status::new(&cfg) };
        let v = m.view(&st);
        assert_eq!(value(&v, "Langue"), "< auto (francais) >");
        assert_eq!(value(&v, "Version"), "6128 francais (f3)");
        // Langue : auto -> en -> fr -> es -> sv -> auto
        let c = press(&mut m, &cfg, &[Down, Right]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { language: Language::En, ..cfg.clone() }))));
        let es = Config { language: Language::Es, ..cfg.clone() };
        assert_eq!(value(&view(&m, &es), "Langue"), "< espagnol >");
        let c = press(&mut m, &cfg, &[Left]);
        assert_eq!(c, Some(Command::Config(Box::new(Config { language: Language::Sv, ..cfg.clone() }))));
    }

    /// Vérifie : CD-MF2-010
    #[test]
    fn multiface_menu() {
        let cfg = Config::default();
        let mut m = Menu::new();
        press(&mut m, &cfg, &[Down, Down, Enter]);
        assert_eq!(m.page(), Some(PageId::Machine));
        assert_eq!(value(&view(&m, &cfg), "Multiface II..."), "(aucun)");
        press(&mut m, &cfg, &[Down, Down, Down, Down, Enter]);
        assert_eq!(labels(&m, &cfg)[1..], ["(retirer le Multiface)", "..", "cpc6128f.rom"]);
        let Some(Command::Config(c)) = press(&mut m, &cfg, &[Down, Down, Enter]) else { panic!() };
        assert_eq!(m.page(), Some(PageId::Machine), "retour à la page Machine");
        assert_eq!(c.multiface.as_deref(), Some("sd:/rusty-cpc/roms/cpc6128f.rom"));
        assert_eq!(value(&view(&m, &c), "Multiface II..."), "cpc6128f.rom");
        let Some(Command::Config(c2)) = press(&mut m, &c, &[Enter, Enter]) else { panic!() };
        assert_eq!(c2.multiface, None, "retiré");
    }

    /// Vérifie : CD-I18N-002 : chaque page, chaque ligne et chaque aide existent en anglais et en espagnol
    #[test]
    fn every_page_translated() {
        let cfg = Config::default();
        let pages = [
            PageId::Main,
            PageId::Media,
            PageId::Drive(0),
            PageId::Drive(1),
            PageId::Tape,
            PageId::Snapshots,
            PageId::Machine,
            PageId::Keyboard,
            PageId::Video,
            PageId::Audio,
            PageId::System,
            PageId::Help,
            PageId::Roms,
            PageId::Debug,
        ];
        for ui in [Ui::Fr, Ui::En, Ui::Es] {
            for power_menu in [false, true] {
                let debug = if power_menu { DebugServer::Unavailable } else { DebugServer::On(6128) };
                let st = Status { ui, power_menu, debug, ..Status::new(&cfg) };
                for page in pages {
                    let mut m = Menu::new();
                    m.open(page);
                    let first = m.view(&st);
                    let n = first.lines.len();
                    for _ in 0..n {
                        let v = m.view(&st);
                        assert!(v.lines.iter().all(|l| l.label.is_ascii() && l.value.is_ascii()), "{ui:?} {page:?}");
                        assert!(v.footer.is_ascii());
                        let mut fs = fss();
                        press_st(&mut m, &st, &mut fs, &[Down]);
                    }
                }
            }
        }
        let st = Status { ui: Ui::En, ..Status::new(&cfg) };
        let m = Menu::new();
        let items: Vec<String> = m.view(&st).lines.into_iter().filter(|l| l.style.selectable()).map(|l| l.label).collect();
        assert_eq!(items, ["Resume", "Media", "Machine", "Keyboard and gamepads", "Video", "Audio", "System"]);
        let st = Status { ui: Ui::Es, ..Status::new(&cfg) };
        let items: Vec<String> = m.view(&st).lines.into_iter().filter(|l| l.style.selectable()).map(|l| l.label).collect();
        assert_eq!(items[0], "Continuar");
    }

    /// Vérifie : CD-HOT-003
    #[test]
    fn help_page() {
        let cfg = Config::default();
        let mut m = Menu::new();
        m.open(PageId::Help);
        assert_eq!(m.page(), Some(PageId::Help));
        let l = labels(&m, &cfg);
        assert_eq!(l.len(), HELP.len() + ROM_NOTICE.len() + 3);
        assert_eq!(l[HELP.len() + 1], ROM_NOTICE[0], "CD-ROM-005 : mention d'Amstrad");
        assert!(l[4].starts_with("Maj+F5"));
        assert_eq!(selected(&m, &cfg), "Retour", "les raccourcis sont des informations");
        assert_eq!(press(&mut m, &cfg, &[Enter]), None);
        assert_eq!(m.page(), Some(PageId::Main), "retour à l'accueil");
        // depuis Système
        press(&mut m, &cfg, &[Up, Enter, Down, Down, Enter]);
        assert_eq!(m.page(), Some(PageId::Help));
        // largeur : tient dans la fenêtre du menu
        assert!(HELP.iter().chain(&ROM_NOTICE).all(|l| l.len() <= crate::ui::INNER));
        for ui in [Ui::En, Ui::Es] {
            assert!(HELP.iter().chain(&ROM_NOTICE).all(|l| tr(ui, l).len() <= crate::ui::INNER), "{ui:?}");
        }
    }

    /// Vérifie : CD-MNU-004, CD-MNU-001 (platine)
    #[test]
    fn commands_only() {
        let cfg = Config::default();
        let mut m = Menu::new();
        // Dossier absent : une note, pas de navigateur
        let mut empty: Vec<Box<dyn FileSystem>> = vec![Box::new(MemFs::new("sd"))];
        let playing = TapeStatus { play: true, recording: false, motor: true, block: 1, blocks: 3, at_end: false };
        let st = Status { tape: playing, message: Some("ROM absente"), layout: Layout::Fr, ..Status::new(&cfg) };
        assert_eq!(m.view(&st).footer, "ROM absente");
        assert!(m.view(&st).message);
        press_st(&mut m, &st, &mut empty, &[Down, Enter, Enter, Enter]);
        assert_eq!(m.page(), Some(PageId::Drive(0)));
        assert!(m.view(&st).footer.contains("fichier absent"), "{}", m.view(&st).footer);
        // Platine sans cassette
        m.open(PageId::Tape);
        assert_eq!(value(&m.view(&st), "Position"), "-");
        assert_eq!(m.view(&st).right, "vide");
        assert_eq!(selected_st(&m, &st), "Platine (F4 : PLAY)");
        assert_eq!(press_st(&mut m, &st, &mut empty, &[Right]), None);
        assert_eq!(m.view(&st).footer, "Pas de cassette");
        assert_eq!(press_st(&mut m, &st, &mut empty, &[Down, Enter]), None, "rembobiner : rien");
        // Cassette en lecture : position, choix de la platine
        let cfg_t = Config { tape: Some("sd:/rusty-cpc/tapes/a.cdt".into()), ..cfg.clone() };
        let st = Status { config: &cfg_t, ..st };
        m.open(PageId::Tape);
        let v = m.view(&st);
        assert_eq!((value(&v, "Position"), value(&v, "Moteur"), value(&v, "Platine (F4 : PLAY)")),
            ("bloc 2/3".into(), "en marche".into(), "< lecture >".into()));
        assert_eq!(press_st(&mut m, &st, &mut empty, &[Right]), Some(Command::TapeRecord));
        assert_eq!(press_st(&mut m, &st, &mut empty, &[Left]), Some(Command::TapeStop));
        assert_eq!(press_st(&mut m, &st, &mut empty, &[Down, Enter]), Some(Command::TapeRewind));
        // bande vierge : la lecture est sautée ; enregistrement en cours : * REC *
        let blank_tape = Status { tape: TapeStatus::default(), ..Status::new(&cfg_t) };
        m.open(PageId::Tape);
        assert_eq!(value(&m.view(&blank_tape), "Position"), "vierge");
        assert_eq!(press_st(&mut m, &blank_tape, &mut empty, &[Right]), Some(Command::TapeRecord));
        let rec = Status { tape: TapeStatus { recording: true, motor: true, ..TapeStatus::default() }, ..Status::new(&cfg_t) };
        assert_eq!(m.view(&rec).right, "* REC *");
        assert_eq!(press_st(&mut m, &rec, &mut empty, &[Right]), Some(Command::TapeStop));
        m.open(PageId::Media);
        let v = m.view(&rec);
        assert_eq!((value(&v, "Platine"), v.lines[6].value.as_str()), ("a.cdt".into(), "enregistrement, bloc 1/0"));
        // agencement automatique
        let mut k = Menu::new();
        press_st(&mut k, &st, &mut empty, &[Down, Down, Down, Enter]);
        assert_eq!(k.view(&st).lines[0].value, "< auto (fr) >");
    }

    fn selected_st(m: &Menu, st: &Status) -> String {
        let v = m.view(st);
        v.lines[v.selected].label.clone()
    }

    /// Vérifie : CD-MNU-006
    #[test]
    fn new_media_dialog() {
        let cfg = Config::default();
        let mut fs: Vec<Box<dyn FileSystem>> =
            vec![Box::new(MemFs::new("sd").with("/rusty-cpc/disks/disque001.dsk", &[0]).with("/rusty-cpc/disks/jeux/x.dsk", &[0]))];
        let st = Status::new(&cfg);
        let mut m = Menu::new();
        m.open(PageId::Drive(0));
        press_st(&mut m, &st, &mut fs, &[Down, Enter]);
        assert!(m.wants_text(), "saisie du nom");
        let v = m.view(&st);
        assert_eq!((v.title.as_str(), v.right.as_str()), ("Nouvelle disquette", "-> lecteur A"));
        assert_eq!(v.lines[0].value, "[disque002_].dsk", "premier nom libre, curseur");
        assert_eq!(value(&v, "Format"), "< DATA 178K >");
        assert_eq!(value(&v, "Dossier"), "/disks");
        // saisie : effacer, taper, caractère refusé, longueur bornée
        press_st(&mut m, &st, &mut fs, &[Erase, Erase, Erase, Nav::Char('X'), Nav::Char('!'), Nav::Char('é')]);
        assert_eq!(m.view(&st).lines[0].value, "[disqueX_].dsk");
        press_st(&mut m, &st, &mut fs, &[Nav::Char('9'); 40]);
        assert_eq!(m.view(&st).lines[0].value.len(), NAME_MAX + 7);
        for _ in 0..NAME_MAX - 7 {
            press_st(&mut m, &st, &mut fs, &[Erase]);
        }
        // Entrée : vers « Créer » ; le format se choisit au passage
        press_st(&mut m, &st, &mut fs, &[Enter]);
        assert!(!m.wants_text());
        assert_eq!(selected_st(&m, &st), "Creer et inserer en A");
        press_st(&mut m, &st, &mut fs, &[Up, Right]);
        assert_eq!(value(&m.view(&st), "Format"), "< SYSTEM 169K >");
        let c = press_st(&mut m, &st, &mut fs, &[Down, Enter]);
        assert_eq!(c, Some(Command::NewDisk(0, "sd:/rusty-cpc/disks/disqueX.dsk".into(), BlankFormat::System)));
        assert_eq!(m.page(), Some(PageId::Drive(0)), "retour au lecteur");
        // nom pris (casse ignorée), nom vide, extension tapée
        press_st(&mut m, &st, &mut fs, &[Enter]); // sur « Nouvelle disquette... »
        press_st(&mut m, &st, &mut fs, &[Erase; 9]);
        let typed = |m: &mut Menu, fs: &mut Vec<Box<dyn FileSystem>>, s: &str| {
            for c in s.chars() {
                m.handle(Nav::Char(c), &st, &mut Vfs { fss: fs });
            }
        };
        typed(&mut m, &mut fs, "DISQUE001");
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Enter, Enter]), None);
        assert_eq!(m.view(&st).footer, "DISQUE001.dsk existe deja");
        assert!(m.wants_text(), "retour à la saisie");
        press_st(&mut m, &st, &mut fs, &[Erase; 9]);
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Enter, Enter]), None);
        assert_eq!(m.view(&st).footer, "Nom vide");
        typed(&mut m, &mut fs, "jeu.DSK");
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Enter, Enter]), Some(Command::NewDisk(0, "sd:/rusty-cpc/disks/jeu.dsk".into(), BlankFormat::Data)));
        // Échap : annule
        press_st(&mut m, &st, &mut fs, &[Enter, Back]);
        assert_eq!(m.page(), Some(PageId::Drive(0)));
        // depuis le navigateur : dans le dossier affiché
        press_st(&mut m, &st, &mut fs, &[Up, Enter, Down, Down, Enter, Enter]);
        assert_eq!(m.view(&st).lines[0].value, "[disque001_].dsk");
        assert_eq!(value(&m.view(&st), "Dossier"), "/disks/jeux");
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Enter, Enter]), Some(Command::NewDisk(0, "sd:/rusty-cpc/disks/jeux/disque001.dsk".into(), BlankFormat::Data)));
        // cassette : pas de format
        m.open(PageId::Tape);
        press_st(&mut m, &st, &mut fs, &[Down, Down, Down, Enter]);
        let v = m.view(&st);
        assert_eq!((v.title.as_str(), v.lines[0].value.as_str()), ("Nouvelle cassette", "[cassette001_].cdt"));
        assert!(!v.lines.iter().any(|l| l.label == "Format"));
        assert_eq!(press_st(&mut m, &st, &mut fs, &[Enter, Enter]), Some(Command::NewTape("sd:/rusty-cpc/tapes/cassette001.cdt".into())));
        assert_eq!(m.page(), Some(PageId::Tape));
    }

    /// Vérifie : CD-MNU-001 (lecteur), CD-SES-011
    #[test]
    fn drive_page() {
        let cfg = Config::default();
        let mut m = Menu::new();
        m.open(PageId::Drive(1));
        let v = view(&m, &cfg);
        assert_eq!((v.title.as_str(), v.right.as_str(), value(&v, "Disquette")), ("Lecteur B", "vide", "(vide)".into()));
        assert_eq!(press(&mut m, &cfg, &[Down, Down, Down, Enter]), None, "éjecter un lecteur vide");
        assert_eq!(view(&m, &cfg).footer, "Lecteur B deja vide");
        assert_eq!(press(&mut m, &cfg, &[Down, Right]), None);
        assert_eq!(view(&m, &cfg).footer, "Pas de disquette en B");
        let cfg_b = Config { disk_b: Some("sd:/rusty-cpc/disks/Jeu.zip/Jeu (Face A).dsk".into()), ..cfg.clone() };
        let st = Status { drives: [DriveStatus::default(), DriveStatus { modified: true, protected: false }], ..Status::new(&cfg_b) };
        let v = m.view(&st);
        assert_eq!((v.right.as_str(), value(&v, "Dossier"), value(&v, "Protegee en ecriture")),
            ("modifiee", "/disks".into(), "< non >".into()), "dossier de l'archive");
        assert_eq!(press_st(&mut m, &st, &mut fss(), &[Right]), Some(Command::ProtectDisk(1, true)));
        assert_eq!(press_st(&mut m, &st, &mut fss(), &[Up, Enter]), Some(Command::EjectDisk(1)));
        m.reset();
        assert_eq!(value(&m.view(&st), "B"), "Jeu (Face A).dsk *");
    }
}

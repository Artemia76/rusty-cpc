//! Configuration persistante (`sd:/rusty-cpc/config.ini`).
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-CFG).

use crate::i18n::Ui;
use alloc::format;
use alloc::string::{String, ToString};
use cpc_core::machine::Model;

pub const CONFIG_PATH: &str = "sd:/rusty-cpc/config.ini";

/// Agencement du clavier de l'hôte. CD-KBD-003.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Agencement annoncé par la plate-forme (CD-API-003), sinon `Us`.
    Auto,
    Us,
    Uk,
    Fr,
    De,
}

/// Langue des ROMs système. CD-ROM-002.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// Celle du clavier effectif : français pour un clavier français, anglais sinon.
    Auto,
    En,
    Fr,
    Es,
    /// Suédois-finlandais (6128 seulement ; ROM non incluse).
    Sv,
}

/// Langue de l'interface (menus, bandeaux). CD-I18N-001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiLanguage {
    /// Celle du système, sinon celle du clavier (français pour un clavier français, anglais sinon).
    Auto,
    Fr,
    En,
    Es,
}

/// Correspondance clavier. CD-KBD-004, CD-KBD-005.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KbMode {
    Positional,
    Symbolic,
}

/// Moniteur émulé. CD-UI-003.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Monitor {
    Colour,
    Green,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub model: Model,
    /// Langue des ROMs système du modèle (sans effet si `rom` ou `cartridge` est donné). CD-ROM-002.
    pub language: Language,
    /// ROM OS + BASIC à la place de celle du modèle (chemin VFS).
    pub rom: Option<String>,
    /// Cartouche des Plus à la place de la cartouche système (chemin VFS).
    pub cartridge: Option<String>,
    /// ROM du Multiface II branché (CD-MF2-010).
    pub multiface: Option<String>,
    /// ROMs d'extension par slot (0 à 15), à la place du défaut (0 : BASIC, 7 : AMSDOS). CD-SES-007.
    pub ext_roms: [Option<String>; 16],
    pub disk_a: Option<String>,
    pub disk_b: Option<String>,
    pub tape: Option<String>,
    pub layout: Layout,
    /// Langue des menus. CD-I18N-001.
    pub ui_language: UiLanguage,
    pub kb_mode: KbMode,
    pub joy_keys: bool,
    /// Joysticks 1 et 2 échangés (manettes). CD-PAD-005.
    pub joy_swap: bool,
    pub monitor: Monitor,
    pub scanlines: bool,
    /// Taille de la fenêtre : 1 ou 2.
    pub scale: u8,
    pub fullscreen: bool,
    /// 0 à 10.
    pub volume: u8,
    pub stereo: bool,
    /// Son de la cassette du 464 (SP-AUD-002).
    pub tape_sound: bool,
    /// Port du serveur GDB ; son activation n'est jamais enregistrée. CD-DBG-016.
    pub gdb_port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            model: Model::Cpc6128,
            language: Language::Auto,
            rom: None,
            cartridge: None,
            ext_roms: Default::default(),
            multiface: None,
            disk_a: None,
            disk_b: None,
            tape: None,
            layout: Layout::Auto,
            ui_language: UiLanguage::Auto,
            kb_mode: KbMode::Symbolic,
            joy_keys: false,
            joy_swap: false,
            monitor: Monitor::Colour,
            scanlines: false,
            scale: 1,
            fullscreen: false,
            volume: 8,
            stereo: true,
            tape_sound: true,
            gdb_port: 6128,
        }
    }
}

pub const MODELS: [Model; 5] = [Model::Cpc464, Model::Cpc664, Model::Cpc6128, Model::Cpc464Plus, Model::Cpc6128Plus];
pub const LANGUAGES: [Language; 5] = [Language::Auto, Language::En, Language::Fr, Language::Es, Language::Sv];
pub const UI_LANGUAGES: [UiLanguage; 4] = [UiLanguage::Auto, UiLanguage::Fr, UiLanguage::En, UiLanguage::Es];
pub const LAYOUTS: [Layout; 5] = [Layout::Auto, Layout::Us, Layout::Uk, Layout::Fr, Layout::De];

pub fn model_name(m: Model) -> &'static str {
    match m {
        Model::Cpc464 => "464",
        Model::Cpc664 => "664",
        Model::Cpc6128 => "6128",
        Model::Cpc464Plus => "464+",
        Model::Cpc6128Plus => "6128+",
    }
}

/// Slots de ROM d'extension vus par le firmware du modèle : 0-7 sur le 464, 0-15 sur le 664,
/// le 6128 et les Plus (carte de ROMs sur le connecteur d'extension, CD-MEM-011). CD-SES-007.
pub fn rom_slots(m: Model) -> usize {
    match m {
        Model::Cpc464 => 8,
        Model::Cpc664 | Model::Cpc6128 | Model::Cpc464Plus | Model::Cpc6128Plus => 16,
    }
}

/// Agencement effectif : `Auto` est remplacé par celui de la plate-forme. CD-KBD-003.
pub fn resolve_layout(l: Layout, host: Option<&str>) -> Layout {
    match l {
        Layout::Auto => host
            .and_then(|h| LAYOUTS.iter().copied().find(|&x| x != Layout::Auto && layout_name(x) == h))
            .unwrap_or(Layout::Us),
        l => l,
    }
}

/// Nom de la langue dans `config.ini`.
pub fn language_name(l: Language) -> &'static str {
    match l {
        Language::Auto => "auto",
        Language::En => "en",
        Language::Fr => "fr",
        Language::Es => "es",
        Language::Sv => "sv",
    }
}

/// Nom de la langue dans les menus et les messages.
pub fn language_label(l: Language) -> &'static str {
    match l {
        Language::Auto => "auto",
        Language::En => "anglais",
        Language::Fr => "francais",
        Language::Es => "espagnol",
        Language::Sv => "suedois",
    }
}

pub fn ui_language_name(l: UiLanguage) -> &'static str {
    match l {
        UiLanguage::Auto => "auto",
        UiLanguage::Fr => "fr",
        UiLanguage::En => "en",
        UiLanguage::Es => "es",
    }
}

/// Langue effective de l'interface : `Auto` prend la langue du système (`fr…` : français, `es…` :
/// espagnol, autre : anglais), sinon le clavier effectif (AZERTY FR : français, autre : anglais).
/// CD-I18N-001.
pub fn resolve_ui(l: UiLanguage, host: Option<&str>, kb: Layout) -> Ui {
    match (l, host) {
        (UiLanguage::Fr, _) => Ui::Fr,
        (UiLanguage::En, _) => Ui::En,
        (UiLanguage::Es, _) => Ui::Es,
        (UiLanguage::Auto, Some(h)) if h.starts_with("fr") => Ui::Fr,
        (UiLanguage::Auto, Some(h)) if h.starts_with("es") => Ui::Es,
        (UiLanguage::Auto, Some(_)) => Ui::En,
        (UiLanguage::Auto, None) if kb == Layout::Fr => Ui::Fr,
        (UiLanguage::Auto, None) => Ui::En,
    }
}

/// Langue effective : `Auto` suit l'agencement effectif du clavier (déjà résolu). CD-ROM-002.
pub fn resolve_language(l: Language, kb: Layout) -> Language {
    match (l, kb) {
        (Language::Auto, Layout::Fr) => Language::Fr,
        (Language::Auto, _) => Language::En,
        (l, _) => l,
    }
}

pub fn layout_name(l: Layout) -> &'static str {
    match l {
        Layout::Auto => "auto",
        Layout::Us => "us",
        Layout::Uk => "uk",
        Layout::Fr => "fr",
        Layout::De => "de",
    }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "on" | "yes" | "true" | "1" => Some(true),
        "off" | "no" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn path(v: &str) -> Option<String> {
    (!v.is_empty()).then(|| v.to_string())
}

impl Config {
    /// Lecture tolérante : clés inconnues ignorées, valeurs invalides → valeur par défaut. CD-CFG-001.
    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        let d = Config::default();
        let mut section = String::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = s.trim().to_ascii_lowercase();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            let lv = v.to_ascii_lowercase();
            match (section.as_str(), k.as_str()) {
                ("machine", "model") => {
                    c.model = MODELS.iter().copied().find(|&m| model_name(m) == lv).unwrap_or(d.model)
                }
                ("machine", "language") => {
                    c.language = LANGUAGES.iter().copied().find(|&l| language_name(l) == lv).unwrap_or(d.language)
                }
                ("machine", "rom") => c.rom = path(v),
                ("machine", "cartridge") => c.cartridge = path(v),
                ("machine", "multiface") => c.multiface = path(v),
                ("roms", k) => {
                    if let Some(n) = k.strip_prefix("slot").and_then(|n| n.parse::<usize>().ok()).filter(|&n| n < 16) {
                        c.ext_roms[n] = path(v);
                    }
                }
                ("media", "disk_a") => c.disk_a = path(v),
                ("media", "disk_b") => c.disk_b = path(v),
                ("media", "tape") => c.tape = path(v),
                ("keyboard", "layout") => {
                    c.layout = LAYOUTS.iter().copied().find(|&l| layout_name(l) == lv).unwrap_or(d.layout)
                }
                ("interface", "language") => {
                    c.ui_language = UI_LANGUAGES.iter().copied().find(|&l| ui_language_name(l) == lv).unwrap_or(d.ui_language)
                }
                ("keyboard", "mode") => {
                    c.kb_mode = match lv.as_str() {
                        "symbolic" => KbMode::Symbolic,
                        "positional" => KbMode::Positional,
                        _ => d.kb_mode,
                    }
                }
                ("keyboard", "joystick_keys") => c.joy_keys = parse_bool(&lv).unwrap_or(d.joy_keys),
                ("keyboard", "joystick_swap") => c.joy_swap = parse_bool(&lv).unwrap_or(d.joy_swap),
                ("video", "monitor") => {
                    c.monitor = match lv.as_str() {
                        "green" => Monitor::Green,
                        "colour" | "color" => Monitor::Colour,
                        _ => d.monitor,
                    }
                }
                ("video", "scanlines") => c.scanlines = parse_bool(&lv).unwrap_or(d.scanlines),
                ("video", "scale") => c.scale = lv.parse().ok().filter(|v| (1..=2).contains(v)).unwrap_or(d.scale),
                ("video", "fullscreen") => c.fullscreen = parse_bool(&lv).unwrap_or(d.fullscreen),
                ("audio", "volume") => c.volume = lv.parse().ok().filter(|&v| v <= 10).unwrap_or(d.volume),
                ("audio", "stereo") => c.stereo = parse_bool(&lv).unwrap_or(d.stereo),
                ("audio", "tape_sound") => c.tape_sound = parse_bool(&lv).unwrap_or(d.tape_sound),
                ("debug", "gdb_port") => c.gdb_port = lv.parse().ok().filter(|&v| v != 0).unwrap_or(d.gdb_port),
                _ => {}
            }
        }
        c
    }

    /// Texte INI. CD-CFG-001.
    pub fn to_ini(&self) -> String {
        let o = |p: &Option<String>| p.clone().unwrap_or_default();
        let mut roms = String::new();
        for (n, r) in self.ext_roms.iter().enumerate() {
            if let Some(r) = r {
                roms += &format!("slot{n} = {r}\n");
            }
        }
        format!(
            "; Rusty CPC — configuration\n\
             [machine]\nmodel = {}\nlanguage = {}\nrom = {}\ncartridge = {}\nmultiface = {}\n\n\
             [roms]\n{}\n\
             [media]\ndisk_a = {}\ndisk_b = {}\ntape = {}\n\n\
             [keyboard]\nlayout = {}\nmode = {}\njoystick_keys = {}\njoystick_swap = {}\n\n\
             [video]\nmonitor = {}\nscanlines = {}\nscale = {}\nfullscreen = {}\n\n\
             [audio]\nvolume = {}\nstereo = {}\ntape_sound = {}\n\n\
             [interface]\nlanguage = {}\n\n\
             [debug]\ngdb_port = {}\n",
            model_name(self.model),
            language_name(self.language),
            o(&self.rom),
            o(&self.cartridge),
            o(&self.multiface),
            roms,
            o(&self.disk_a),
            o(&self.disk_b),
            o(&self.tape),
            layout_name(self.layout),
            match self.kb_mode {
                KbMode::Positional => "positional",
                KbMode::Symbolic => "symbolic",
            },
            on_off(self.joy_keys),
            on_off(self.joy_swap),
            match self.monitor {
                Monitor::Colour => "colour",
                Monitor::Green => "green",
            },
            on_off(self.scanlines),
            self.scale,
            on_off(self.fullscreen),
            self.volume,
            on_off(self.stereo),
            on_off(self.tape_sound),
            ui_language_name(self.ui_language),
            self.gdb_port,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-CFG-001
    #[test]
    fn ini_round_trip() {
        let c = Config {
            model: Model::Cpc464Plus,
            language: Language::Es,
            rom: Some("sd:/rusty-cpc/roms/cpc6128f.rom".into()),
            cartridge: Some("sd:/rusty-cpc/cartridges/AmstradPlus.s4.cpr".into()),
            ext_roms: core::array::from_fn(|n| [3, 7, 15].contains(&n).then(|| format!("sd:/rusty-cpc/roms/r{n}.rom"))),
            multiface: Some("sd:/rusty-cpc/roms/multface.rom".into()),
            disk_a: Some("sd:/rusty-cpc/disks/Sorcery.dsk".into()),
            disk_b: None,
            tape: Some("file:/tmp/a b.cdt".into()),
            layout: Layout::Fr,
            ui_language: UiLanguage::En,
            kb_mode: KbMode::Symbolic,
            joy_keys: true,
            joy_swap: true,
            monitor: Monitor::Green,
            scanlines: true,
            scale: 2,
            fullscreen: true,
            volume: 3,
            stereo: false,
            tape_sound: false,
            gdb_port: 1234,
        };
        assert_eq!(Config::parse(&c.to_ini()), c);
        assert_eq!(Config::parse(&Config::default().to_ini()), Config::default());
    }

    /// Vérifie : CD-CFG-001
    #[test]
    fn ini_tolerant() {
        let c = Config::parse(
            "# commentaire\n[MACHINE]\n  Model =  664 \n inconnu = 3\n[audio]\nvolume = 42\nstereo=off\n\
             [keyboard]\nlayout = xx\nmode = symbolic\n[video]\nmonitor = color\nligne sans égal\n",
        );
        assert_eq!(c.model, Model::Cpc664);
        assert_eq!(c.volume, 8, "valeur invalide -> défaut");
        assert!(!c.stereo);
        assert_eq!(c.layout, Layout::Auto);
        assert_eq!(c.kb_mode, KbMode::Symbolic);
        assert_eq!(c.monitor, Monitor::Colour);
        assert_eq!(Config::parse("[video]\nscale = 3\n").scale, 1, "facteur hors 1-2 -> défaut");
        assert_eq!(Config::parse("[debug]\ngdb_port = 0\n").gdb_port, 6128, "port nul -> défaut");
        assert_eq!(Config::parse("[debug]\ngdb_port = 70000\n").gdb_port, 6128);
        let r = Config::parse("[roms]\nslot5 = sd:/rusty-cpc/roms/maxam.rom\nslot16 = x.rom\nslotx = y.rom\nslot2 =\n");
        assert_eq!(r.ext_roms[5].as_deref(), Some("sd:/rusty-cpc/roms/maxam.rom"));
        assert_eq!(r.ext_roms.iter().flatten().count(), 1, "slots hors 0-15 ou vides ignorés");
        assert_eq!(Config::parse(""), Config::default());
    }

    /// Vérifie : CD-ROM-002
    #[test]
    fn language_auto() {
        assert_eq!(resolve_language(Language::Auto, Layout::Fr), Language::Fr);
        for kb in [Layout::Us, Layout::Uk, Layout::De] {
            assert_eq!(resolve_language(Language::Auto, kb), Language::En);
        }
        assert_eq!(resolve_language(Language::Es, Layout::Fr), Language::Es, "choix explicite prioritaire");
        assert_eq!(Config::parse("[machine]\nlanguage = FR\n").language, Language::Fr);
        assert_eq!(Config::parse("[machine]\nlanguage = xx\n").language, Language::Auto);
        for l in LANGUAGES {
            assert_eq!(Config::parse(&Config { language: l, ..Config::default() }.to_ini()).language, l);
        }
    }

    /// Vérifie : CD-I18N-001
    #[test]
    fn ui_language_auto() {
        let auto = UiLanguage::Auto;
        assert_eq!(resolve_ui(auto, Some("fr"), Layout::Us), Ui::Fr, "langue du système d'abord");
        assert_eq!(resolve_ui(auto, Some("en"), Layout::Fr), Ui::En);
        assert_eq!(resolve_ui(auto, Some("es"), Layout::Us), Ui::Es);
        assert_eq!(resolve_ui(auto, Some("de"), Layout::De), Ui::En, "autre langue : anglais");
        assert_eq!(resolve_ui(auto, None, Layout::Fr), Ui::Fr, "sinon le clavier");
        assert_eq!(resolve_ui(auto, None, Layout::Uk), Ui::En);
        assert_eq!(resolve_ui(UiLanguage::Fr, Some("en"), Layout::Us), Ui::Fr, "choix explicite");
        assert_eq!(Config::parse("[interface]\nlanguage = en\n").ui_language, UiLanguage::En);
        for l in UI_LANGUAGES {
            assert_eq!(Config::parse(&Config { ui_language: l, ..Config::default() }.to_ini()).ui_language, l);
        }
    }

    /// Vérifie : CD-KBD-003
    #[test]
    fn layout_auto() {
        assert_eq!(resolve_layout(Layout::Auto, Some("fr")), Layout::Fr);
        assert_eq!(resolve_layout(Layout::Auto, None), Layout::Us);
        assert_eq!(resolve_layout(Layout::Auto, Some("xx")), Layout::Us);
        assert_eq!(resolve_layout(Layout::De, Some("fr")), Layout::De, "choix explicite prioritaire");
        assert_eq!(Config::parse("[keyboard]\nlayout = auto\n").layout, Layout::Auto);
    }
}

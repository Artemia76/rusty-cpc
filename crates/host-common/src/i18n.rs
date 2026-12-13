//! Textes des hôtes PC et Pi dans la langue des menus : erreurs au démarrage, messages de la
//! ligne de commande, notice des ROMs. Conception : docs/cycle-en-v/04-conception/hyperviseur.md
//! (CD-I18N-005).
//!
//! Même principe que l'hyperviseur (CD-I18N-001) : le texte français sert de clé. Les textes qui
//! peuvent aussi s'afficher dans un bandeau ou sur l'écran d'erreur du Pi (police du CPC ou de
//! repli) sont en ASCII ; les autres (terminal, fenêtres de message) gardent leurs accents.

use hypervisor::config::{resolve_layout, resolve_ui, Config};
use hypervisor::i18n::{fill, tr_in};

pub use hypervisor::i18n::Ui;

/// Texte `fr` dans la langue `ui`.
pub fn tr(ui: Ui, fr: &'static str) -> &'static str {
    tr_in(HOST_TEXTS, ui, fr)
}

/// Gabarit `fr` traduit, ses `{}` remplacés par `args` dans l'ordre.
pub fn trf(ui: Ui, fr: &'static str, args: &[&str]) -> String {
    fill(tr(ui, fr), args)
}

/// Langue des messages avant la création de la session : le réglage `[interface]` de
/// `config.ini` s'il est lisible, sinon la langue du système, sinon l'agencement réglé. CD-I18N-005.
pub fn early_ui(config: Option<&str>, host_language: Option<&str>) -> Ui {
    let cfg = config.map(Config::parse).unwrap_or_default();
    resolve_ui(cfg.ui_language, host_language, resolve_layout(cfg.layout, None))
}

/// Valeur de l'option `--media` dans les arguments, lue avant leur analyse.
pub fn media_arg(args: &[String]) -> Option<&str> {
    args.windows(2).find(|w| w[0] == "--media").map(|w| w[1].as_str())
}

/// Traductions : (français, anglais, espagnol).
pub const HOST_TEXTS: &[(&str, &str, &str)] = &[
    // bandeaux (ASCII)
    ("{} : aucun media reconnu dans l'archive", "{}: no known media in the archive", "{}: ningun medio reconocido en el archivo"),
    (
        "{} : type de fichier inconnu (.dsk, .cdt, .tzx, .sna, .cpr ou .zip)",
        "{}: unknown file type (.dsk, .cdt, .tzx, .sna, .cpr or .zip)",
        "{}: tipo de archivo desconocido (.dsk, .cdt, .tzx, .sna, .cpr o .zip)",
    ),
    ("ecran sans mode 50 Hz : cadence a l'horloge", "no 50 Hz screen mode: timed by the clock", "pantalla sin modo 50 Hz: ritmo del reloj"),
    ("Une touche : eteindre.", "Press a key to power off.", "Pulse una tecla para apagar."),
    // ligne de commande et fenêtres de message
    ("argument inconnu : {}", "unknown argument: {}", "argumento desconocido: {}"),
    ("{} : valeur manquante", "{}: missing value", "{}: falta el valor"),
    ("{} : nombre attendu", "{}: number expected", "{}: se espera un numero"),
    ("dossier de données de l'utilisateur introuvable", "user data folder not found", "carpeta de datos del usuario no encontrada"),
    ("ROMs : {}", "ROMs: {}", "ROMs: {}"),
    ("Cartouches : {}", "Cartridges: {}", "Cartuchos: {}"),
    ("clavier du système : {}", "system keyboard: {}", "teclado del sistema: {}"),
    (
        "options de ligne de commande : configuration non enregistrée automatiquement",
        "command-line options: settings not saved automatically",
        "opciones de linea de comandos: configuracion no guardada automaticamente",
    ),
    ("F1 : aide, F12 : menu", "F1: help, F12: menu", "F1: ayuda, F12: menu"),
    ("image enregistrée : {}", "image saved: {}", "imagen guardada: {}"),
    ("snapshot enregistré : {}", "snapshot saved: {}", "snapshot guardado: {}"),
];

/// Notice des ROMs système (`roms/LISEZMOI.txt` en français), affichée avec une erreur de ROM.
pub fn readme_roms(ui: Ui) -> &'static str {
    match ui {
        Ui::Fr => crate::layout::README_ROMS,
        Ui::En => README_ROMS_EN,
        Ui::Es => README_ROMS_ES,
    }
}

const README_ROMS_EN: &str = "\
Rusty CPC - system ROMs

The CPC system ROMs are included in Rusty CPC, with the permission of
Amstrad: 464, 664 and 6128 in English, 6128 in French and Spanish,
464+ and 6128+ cartridge in English and French. The language follows
the keyboard; it can be changed in the Machine menu (F12).

A ROM placed here under one of these names replaces the included one:

  CPC464     cpc464.rom    (OS 1.0 + BASIC 1.0, 32 KB)
  CPC664     cpc664.rom    (OS + BASIC 1.1, 32 KB)
  CPC6128    cpc6128.rom   (OS + BASIC 1.1, 32 KB)
  664, 6128  amsdos.rom    (16 KB)

Other languages: suffix f (French), sp (Spanish) or s (Swedish),
for example cpc6128f.rom, cpc464sp.rom, cpc6128s.rom.

Plus system cartridge, in the cartridges/ folder of the documents:
AmstradPlus.v4.cpr (English), AmstradPlus.f4.cpr (French),
AmstradPlus.s4.cpr (Spanish).

CPC ROMs: (C) Amstrad plc; BASIC and AMSDOS: (C) Locomotive Software.
";

const README_ROMS_ES: &str = "\
Rusty CPC - ROMs del sistema

Las ROMs del sistema del CPC vienen incluidas en Rusty CPC, con el
permiso de Amstrad: 464, 664 y 6128 en ingles, 6128 en frances y en
espanol, cartucho de los 464+ y 6128+ en ingles y en frances. El idioma
sigue al teclado; se cambia en el menu Maquina (F12).

Una ROM colocada aqui con uno de estos nombres sustituye a la incluida:

  CPC464     cpc464.rom    (OS 1.0 + BASIC 1.0, 32 KB)
  CPC664     cpc664.rom    (OS + BASIC 1.1, 32 KB)
  CPC6128    cpc6128.rom   (OS + BASIC 1.1, 32 KB)
  664, 6128  amsdos.rom    (16 KB)

Otros idiomas: sufijo f (frances), sp (espanol) o s (sueco),
por ejemplo cpc6128f.rom, cpc464sp.rom, cpc6128s.rom.

Cartucho del sistema de los Plus, en la carpeta cartridges/ de los
documentos: AmstradPlus.v4.cpr (ingles), AmstradPlus.f4.cpr (frances),
AmstradPlus.s4.cpr (espanol).

ROMs del CPC: (C) Amstrad plc; BASIC y AMSDOS: (C) Locomotive Software.
";

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-I18N-005
    #[test]
    fn host_table_is_consistent() {
        for (i, (fr, en, es)) in HOST_TEXTS.iter().enumerate() {
            assert!(!HOST_TEXTS[..i].iter().any(|(k, _, _)| k == fr), "clé en double : {fr:?}");
            for t in [en, es] {
                assert_eq!(fr.matches("{}").count(), t.matches("{}").count(), "{fr:?} -> {t:?}");
                // les traductions passent aussi par la police du Pi
                assert!(t.is_ascii(), "{t:?}");
            }
        }
        assert_eq!(trf(Ui::Es, "argument inconnu : {}", &["-x"]), "argumento desconocido: -x");
    }

    /// Vérifie : CD-I18N-005 : notice en ASCII (police de repli du Pi), même forme dans chaque langue
    #[test]
    fn readme_in_each_language() {
        for ui in [Ui::Fr, Ui::En, Ui::Es] {
            let t = readme_roms(ui);
            assert!(t.is_ascii() && t.lines().all(|l| l.len() <= 76), "{ui:?}");
            assert_eq!(t.lines().count(), crate::layout::README_ROMS.lines().count(), "{ui:?}");
            assert!(t.contains("cpc6128sp.rom") || t.contains("cpc464sp.rom"));
        }
    }

    /// Vérifie : CD-I18N-005
    #[test]
    fn early_language() {
        assert_eq!(early_ui(None, Some("es")), Ui::Es);
        assert_eq!(early_ui(None, None), Ui::En);
        assert_eq!(early_ui(Some("[interface]\nlanguage = fr\n"), Some("es")), Ui::Fr);
        assert_eq!(early_ui(Some("[keyboard]\nlayout = fr\n"), None), Ui::Fr, "Pi : clavier réglé");
        let args: Vec<String> = ["--frames", "3", "--media", "x"].iter().map(|s| s.to_string()).collect();
        assert_eq!(media_arg(&args), Some("x"));
    }
}

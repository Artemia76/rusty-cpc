//! Outils partagés des tests système : ROMs et médias réels de `media/` (ROMs système : celles
//! incluses dans `assets/roms/` à défaut), ignorés s'ils sont absents.
#![allow(dead_code)]

use cpc_core::keys::{char_to_key, SHIFT};
use cpc_core::machine::{Machine, Model, Roms};
use std::path::PathBuf;

/// Fichier de `media/<dir>/<name>` (ROM système : à défaut celle de `assets/roms/`), ou `None`
/// (test ignoré) s'il est absent.
pub fn media_file(dir: &str, name: &str) -> Option<Vec<u8>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let p = root.join("media").join(dir).join(name);
    let d = std::fs::read(&p).ok().or_else(|| {
        (dir == "roms" || dir == "cartridges").then(|| std::fs::read(root.join("assets/roms").join(name)).ok()).flatten()
    });
    if d.is_none() {
        eprintln!("absent : {} (test ignoré)", p.display());
    }
    d
}

pub fn rom_file(model: Model) -> &'static str {
    match model {
        Model::Cpc464 => "cpc464.rom",
        Model::Cpc664 => "cpc664.rom",
        Model::Cpc6128 => "cpc6128.rom",
        Model::Cpc464Plus | Model::Cpc6128Plus => "",
    }
}

/// Cartouche système des Plus.
pub const SYSTEM_CART: &str = "AmstradPlus.f4.cpr";

/// Machine neuve avec les ROMs réelles (sans démarrage).
pub fn new_machine(model: Model) -> Option<Machine> {
    if model.profile().plus {
        return new_plus(model, SYSTEM_CART);
    }
    let os = media_file("roms", rom_file(model))?;
    let ams = media_file("roms", "amsdos.rom");
    let roms = Roms { os_basic: &os, amsdos: ams.as_deref(), cartridge: None };
    Some(Machine::new(model, &roms, 44_100))
}

/// Démarrage jusqu'à « Ready » (SP-MAC-003 : moins de 2 s émulées).
pub fn boot(model: Model) -> Option<Machine> {
    let mut m = new_machine(model)?;
    // EXPÉRIENCE : décalage des interruptions du Gate Array (µs)
    m.hw.int_shift = std::env::var("INT_SHIFT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for _ in 0..100 {
        m.run_frame();
        if m.screen_text().iter().any(|l| l == "Ready") {
            // laisse le firmware finir son initialisation avant de taper
            for _ in 0..25 {
                m.run_frame();
            }
            return Some(m);
        }
    }
    panic!("{model:?} : pas de Ready après 2 s. Écran :\n{}", m.screen_text().join("\n"));
}

/// Tape un texte au clavier (3 trames appuyé, 3 trames relâché par touche).
pub fn type_text(m: &mut Machine, s: &str) {
    for c in s.chars() {
        let (line, bit, shift) = char_to_key(c).unwrap_or_else(|| panic!("touche {c:?}"));
        if shift {
            m.key(SHIFT.0, SHIFT.1, true);
        }
        m.key(line, bit, true);
        for _ in 0..3 {
            m.run_frame();
        }
        m.key(line, bit, false);
        m.key(SHIFT.0, SHIFT.1, false);
        for _ in 0..3 {
            m.run_frame();
        }
    }
}

/// Dernière ligne non vide de l'écran, hors ligne du curseur (bloc inversé lu « ? »).
pub fn last_line(m: &Machine) -> String {
    m.screen_text().into_iter().rev().find(|l| !l.is_empty() && l != "?").unwrap_or_default()
}

/// Saisit une ligne de programme BASIC (pas de « Ready » en retour).
pub fn enter_line(m: &mut Machine, line: &str) {
    type_text(m, line);
    type_text(m, "\n");
}

/// Tape une commande puis attend « Ready » (au plus `max` trames).
pub fn command(m: &mut Machine, cmd: &str, max: usize) {
    type_text(m, cmd);
    type_text(m, "\n");
    for _ in 0..max {
        if last_line(m) == "Ready" {
            return;
        }
        m.run_frame();
    }
    panic!("{cmd:?} : pas de Ready après {max} trames. Écran :\n{}", m.screen_text().join("\n"));
}

pub fn screen_has(m: &Machine, pred: impl Fn(&str) -> bool) -> bool {
    m.screen_text().iter().any(|l| pred(l))
}

/// Saisie pour un firmware français (AZERTY) : chiffres avec SHIFT, A/Q et Z/W échangés.
/// Seuls les lettres, chiffres, espace et retour sont pris en charge.
pub fn type_text_azerty(m: &mut Machine, s: &str) {
    for c in s.chars() {
        let qwerty = match c {
            'a' => 'q',
            'q' => 'a',
            'z' => 'w',
            'w' => 'z',
            'm' | ',' | ';' | ':' => panic!("touche {c:?} non prise en charge en AZERTY"),
            c if c.is_ascii_alphanumeric() || c == ' ' || c == '\n' => c,
            _ => panic!("touche {c:?} non prise en charge en AZERTY"),
        };
        let (line, bit, _) = char_to_key(qwerty).unwrap();
        let shift = c.is_ascii_digit();
        m.key(SHIFT.0, SHIFT.1, shift);
        m.key(line, bit, true);
        for _ in 0..3 {
            m.run_frame();
        }
        m.key(line, bit, false);
        m.key(SHIFT.0, SHIFT.1, false);
        for _ in 0..3 {
            m.run_frame();
        }
    }
}

/// Plus avec la cartouche `media/cartridges/<cart>`.
pub fn new_plus(model: Model, cart: &str) -> Option<Machine> {
    let cart = cpc_formats::cpr::Cartridge::parse(&media_file("cartridges", cart)?).unwrap();
    let roms = Roms { os_basic: &[], amsdos: None, cartridge: Some(&cart) };
    Some(Machine::new(model, &roms, 44_100))
}

/// 6128 avec une ROM OS + BASIC donnée (`media/roms/<rom>`) et AMSDOS.
pub fn new_6128_with_rom(rom: &str) -> Option<Machine> {
    let os = media_file("roms", rom)?;
    let ams = media_file("roms", "amsdos.rom");
    let roms = Roms { os_basic: &os, amsdos: ams.as_deref(), cartridge: None };
    Some(Machine::new(Model::Cpc6128, &roms, 44_100))
}

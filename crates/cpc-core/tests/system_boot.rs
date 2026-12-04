//! Tests système (niveau SP du cycle en V) avec les ROMs réelles de `media/roms/`.
//! Ignorés proprement si les ROMs sont absentes (elles ne sont pas versionnées).
//! Vérifie : SP-MAC-001, SP-MAC-002, SP-MAC-003 (SYS-MAC-001 à 003), SP-INP-001.

use cpc_core::keys::{char_to_key, SHIFT};
use cpc_core::machine::{Machine, Model, Roms};
use std::path::PathBuf;

fn media(name: &str) -> Option<Vec<u8>> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../media/roms").join(name);
    let d = std::fs::read(&p).ok();
    if d.is_none() {
        eprintln!("absent : {} (test ignoré)", p.display());
    }
    d
}

fn boot(model: Model, os_file: &str) -> Option<Machine> {
    let os = media(os_file)?;
    let ams = media("amsdos.rom");
    let roms = Roms { os_basic: &os, amsdos: ams.as_deref() };
    let mut m = Machine::new(model, &roms, 44_100);
    // SP-MAC-003 : Ready en moins de 2 s émulées (100 trames)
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
fn type_text(m: &mut Machine, s: &str) {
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

fn check_model(model: Model, os_file: &str, banner: &str) {
    let Some(mut m) = boot(model, os_file) else { return };
    let screen = m.screen_text();
    assert!(
        screen.iter().any(|l| l.contains(banner)),
        "{model:?} : bannière {banner:?} absente :\n{}",
        screen.join("\n")
    );
    type_text(&mut m, "print 2+2\n");
    for _ in 0..10 {
        m.run_frame();
    }
    let screen = m.screen_text();
    assert!(
        screen.iter().any(|l| l.trim() == "4"),
        "{model:?} : PRINT 2+2 n'affiche pas 4 :\n{}",
        screen.join("\n")
    );
}

/// SYS-MAC-003 — CPC464
#[test]
fn sys_boot_464() {
    check_model(Model::Cpc464, "cpc464.rom", "Amstrad 64K Microcomputer  (v1)");
}

/// SYS-MAC-003 — CPC664 (avec AMSDOS en slot 7 : SP-MAC-002)
#[test]
fn sys_boot_664() {
    check_model(Model::Cpc664, "cpc664.rom", "Amstrad 64K Microcomputer  (v2)");
}

/// SYS-MAC-003 — CPC6128
#[test]
fn sys_boot_6128() {
    check_model(Model::Cpc6128, "cpc6128.rom", "Amstrad 128K Microcomputer  (v3)");
}

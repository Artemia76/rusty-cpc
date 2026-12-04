//! Tests système (niveau SP du cycle en V) avec les ROMs réelles de `media/roms/`.
//! Ignorés proprement si les ROMs sont absentes (elles ne sont pas versionnées).
//! Vérifie : SP-MAC-001, SP-MAC-002, SP-MAC-003 (SYS-MAC-001 à 003), SP-INP-001.

mod common;

use common::{boot, type_text};
use cpc_core::machine::Model;

fn check_model(model: Model, banner: &str) {
    let Some(mut m) = boot(model) else { return };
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
    check_model(Model::Cpc464, "Amstrad 64K Microcomputer  (v1)");
}

/// SYS-MAC-003 — CPC664 (avec AMSDOS en slot 7 : SP-MAC-002)
#[test]
fn sys_boot_664() {
    check_model(Model::Cpc664, "Amstrad 64K Microcomputer  (v2)");
}

/// SYS-MAC-003 — CPC6128
#[test]
fn sys_boot_6128() {
    check_model(Model::Cpc6128, "Amstrad 128K Microcomputer  (v3)");
}

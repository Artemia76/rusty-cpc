//! Tests système (niveau SP du cycle en V) avec les ROMs réelles de `media/roms/`, ou à défaut
//! celles incluses (`assets/roms/`) ; une ROM absente des deux (6128 suédois) est ignorée.
//! Vérifie : SP-MAC-001, SP-MAC-002, SP-MAC-003 (SYS-MAC-001 à 003), SP-INP-001, SP-PLS-001 (SYS-PLS-001, 002).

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

/// Démarrage d'un Plus : menu de la cartouche système, f1, puis BASIC. SP-PLS-001.
fn check_plus(model: Model, cart: &str, french: bool) {
    use cpc_core::keys::F1;
    let Some(mut m) = common::new_plus(model, cart) else { return };
    let mut menu = false;
    for _ in 0..150 {
        m.run_frame();
        if common::screen_has(&m, |l| l.contains("f1 Amstrad BASIC")) {
            menu = true;
            break;
        }
    }
    assert!(menu, "{model:?} : pas de menu de cartouche :\n{}", m.screen_text().join("\n"));
    // le menu ne lit le clavier qu'une fois affiché et initialisé
    for _ in 0..50 {
        m.run_frame();
    }
    m.key(F1.0, F1.1, true);
    for _ in 0..10 {
        m.run_frame();
    }
    m.key(F1.0, F1.1, false);
    let mut ready = false;
    for _ in 0..150 {
        m.run_frame();
        if common::screen_has(&m, |l| l == "Ready") {
            ready = true;
            break;
        }
    }
    assert!(ready, "{model:?} : pas de Ready après f1 :\n{}", m.screen_text().join("\n"));
    for _ in 0..25 {
        m.run_frame();
    }
    if french {
        // cartouche française : clavier AZERTY, calcul sans symbole
        common::type_text_azerty(&mut m, "print 7 xor 5\n");
    } else {
        type_text(&mut m, "print 9 xor 11\n");
    }
    for _ in 0..10 {
        m.run_frame();
    }
    assert!(
        common::screen_has(&m, |l| l.trim() == "2"),
        "{model:?} ({cart}) : le calcul n'affiche pas 2 :\n{}",
        m.screen_text().join("\n")
    );
}

/// SYS-PLS-001 — 6128+ et cartouche système
#[test]
fn sys_pls_001_boot_6128_plus() {
    check_plus(Model::Cpc6128Plus, common::SYSTEM_CART, true);
}

/// SYS-PLS-002 — 464+ et cartouche système
#[test]
fn sys_pls_002_boot_464_plus() {
    check_plus(Model::Cpc464Plus, common::SYSTEM_CART, true);
}

/// SYS-PLS-003 — 6128+ et cartouche système anglaise (clavier QWERTY)
#[test]
fn sys_pls_003_boot_6128_plus_english() {
    check_plus(Model::Cpc6128Plus, "AmstradPlus.v4.cpr", false);
}

/// SYS-MAC-006 — ROMs nationales du 6128 : française (f3), espagnole (s3) et suédoise (v3 Sv)
#[test]
fn sys_mac_006_national_roms() {
    for (rom, banner) in [("cpc6128f.rom", "(f3)"), ("cpc6128sp.rom", "(s3)"), ("cpc6128s.rom", "Mikrodator")] {
        let Some(mut m) = common::new_6128_with_rom(rom) else { continue };
        for _ in 0..100 {
            m.run_frame();
        }
        let screen = m.screen_text();
        assert!(screen.iter().any(|l| l.contains(banner)), "{rom} : bannière {banner:?} absente :\n{}", screen.join("\n"));
        assert!(screen.iter().any(|l| l == "Ready"), "{rom} : pas de Ready");
    }
}

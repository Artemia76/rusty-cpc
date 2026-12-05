//! Test système du Multiface II (SYS-MF2-001) avec les ROMs réelles de `media/`, ignoré si elles sont absentes.
//! Vérifie : SP-EXT-001.

mod common;

use common::{boot, media_file, type_text};
use cpc_core::keys::ESC;
use cpc_core::machine::Model;

/// Plus grand nombre affiché à l'écran (compteur du programme BASIC).
fn counter(m: &cpc_core::machine::Machine) -> u32 {
    m.screen_text().iter().flat_map(|l| l.split_whitespace().filter_map(|w| w.parse().ok()).collect::<Vec<u32>>()).max().unwrap_or(0)
}

/// SYS-MF2-001 — STOP, menu du boîtier, retour : le programme continue et le boîtier est invisible.
#[test]
fn sys_mf2_001_stop_and_return() {
    let Some(rom) = media_file("roms", "Multiface 2 (19xx)(Romantic Robot)(MULTFACE.ROM).rom") else { return };
    let Some(mut m) = boot(Model::Cpc6128) else { return };
    assert!(m.attach_multiface(&rom));
    type_text(&mut m, "10 n=n+1:print n;:goto 10\nrun\n");
    for _ in 0..30 {
        m.run_frame();
    }
    // STOP : le Z80 exécute la ROM du boîtier, qui affiche son menu
    assert!(m.multiface_stop());
    for _ in 0..100 {
        m.run_frame();
    }
    let mf = m.hw.mf2.as_ref().unwrap();
    assert!(mf.paged && mf.stop, "boîtier actif");
    assert!(m.cpu.pc < 0x4000, "dans le boîtier : PC {:04X}", m.cpu.pc);
    let frozen = counter(&m);
    for _ in 0..50 {
        m.run_frame();
    }
    assert_eq!(counter(&m), frozen, "programme figé");
    // « r » (return) : retour au programme
    type_text(&mut m, "r");
    let mut n = 0;
    while m.hw.mf2.as_ref().unwrap().paged && n < 1000 {
        m.run_frame();
        n += 1;
    }
    assert!(n < 1000, "retour au programme (PC {:04X})", m.cpu.pc);
    let mf = m.hw.mf2.as_ref().unwrap();
    assert!(!mf.paged && !mf.visible && !mf.stop, "désactivé, invisible, bouton réarmé : {} {} {}, PC {:04X}", mf.paged, mf.visible, mf.stop, m.cpu.pc);
    for _ in 0..50 {
        m.run_frame();
    }
    assert!(counter(&m) > frozen + 5, "le programme continue ({frozen} → {})", counter(&m));
    // le programme ne peut plus l'activer
    for _ in 0..2 {
        m.key(ESC.0, ESC.1, true);
        for _ in 0..3 {
            m.run_frame();
        }
        m.key(ESC.0, ESC.1, false);
        for _ in 0..3 {
            m.run_frame();
        }
    }
    type_text(&mut m, "out &fee8,0\n");
    for _ in 0..10 {
        m.run_frame();
    }
    assert!(!m.hw.mf2.as_ref().unwrap().paged, "invisible : &FEE8 sans effet");
    // un second STOP fonctionne
    assert!(m.multiface_stop());
}

//! Tests système des médias (SYS-MED-001 à 005) avec les ROMs réelles de `media/`.
//! Vérifie : SP-MED-001 (disquette, SYS-MED-001 et 004), SP-MED-002 (cassette, SYS-MED-002, 005 et 006),
//! SP-MED-003 (snapshots).

mod common;

use common::{boot, command, enter_line, media_file, new_machine, screen_has, type_text};
use cpc_core::machine::Model;
use cpc_formats::dsk::{BlankFormat, Disk};
use cpc_formats::sna::SnaState;

/// SYS-MED-001 — SAVE, CAT, LOAD et LIST sur disque DATA vierge, puis relecture EDSK.
#[test]
fn sys_med_001_disk_save_cat_load() {
    let Some(mut m) = boot(Model::Cpc6128) else { return };
    m.insert_disk(0, Disk::blank(BlankFormat::Data));
    enter_line(&mut m, "10 print \"hello\"");
    command(&mut m, "save \"test\"", 500);
    command(&mut m, "cat", 500);
    assert!(
        screen_has(&m, |l| l.contains("TEST    .BAS")),
        "CAT ne liste pas TEST.BAS :\n{}",
        m.screen_text().join("\n")
    );
    command(&mut m, "new", 50);
    command(&mut m, "load \"test\"", 500);
    command(&mut m, "list", 50);
    assert!(
        screen_has(&m, |l| l == "10 PRINT \"hello\""),
        "programme non relu :\n{}",
        m.screen_text().join("\n")
    );
    let disk = m.eject_disk(0).expect("disque");
    assert!(disk.modified);
    let reread = Disk::parse(&disk.to_edsk()).unwrap();
    // répertoire AMSDOS : piste 0, secteur C1, entrée 0 = utilisateur 0 + nom 8.3
    let dir = &reread.track(0, 0).unwrap().sectors.iter().find(|s| s.r == 0xC1).unwrap().data;
    assert_eq!(&dir[..12], b"\x00TEST    BAS");
}

/// SYS-MED-003 — Un programme BASIC survit à un snapshot restauré dans une machine neuve.
#[test]
fn sys_med_003_snapshot_restore() {
    let Some(mut m) = boot(Model::Cpc6128) else { return };
    enter_line(&mut m, "10 print \"snap\"");
    let bytes = m.snapshot().to_bytes();
    let mut n = new_machine(Model::Cpc6128).unwrap();
    n.restore(&SnaState::parse(&bytes).unwrap());
    for _ in 0..5 {
        n.run_frame();
    }
    command(&mut n, "list", 50);
    assert!(
        screen_has(&n, |l| l == "10 PRINT \"snap\""),
        "programme absent après restauration :\n{}",
        n.screen_text().join("\n")
    );
}

/// SYS-MED-002 — Chargement d'une cassette du commerce sur 464 jusqu'au démarrage du jeu.
#[test]
fn sys_med_002_tape_load() {
    let Some(cdt) = media_file("tapes", "Sapiens (F) (1986) [Original] [TAPE].cdt") else { return };
    let Some(mut m) = boot(Model::Cpc464) else { return };
    m.insert_tape(cpc_formats::tzx::parse(&cdt).unwrap());
    type_text(&mut m, "run\"\n");
    for _ in 0..50 {
        m.run_frame();
    }
    assert!(
        screen_has(&m, |l| l.starts_with("Press PLAY then any key")),
        "pas d'invite cassette :\n{}",
        m.screen_text().join("\n")
    );
    type_text(&mut m, " ");
    // fin du chargement : moteur coupé pendant 5 s émulées, en moins de 10 minutes émulées
    let (mut frames, mut off) = (0, 0);
    while off < 250 && frames < 30_000 {
        m.run_frame();
        frames += 1;
        off = if m.hw.ppi.cassette_motor() { 0 } else { off + 1 };
    }
    let screen = m.screen_text();
    eprintln!(
        "cassette : {frames} trames, bloc {}/{}, fin {}, mode {}, PC {:04X}",
        m.hw.tape.block(),
        m.hw.tape.block_count(),
        m.hw.tape.at_end(),
        m.hw.ga.mode(),
        m.cpu.pc
    );
    assert!(off >= 250, "le moteur tourne encore après {frames} trames");
    assert!(
        !screen
            .iter()
            .any(|l| ["Ready", "Read error", "Loading", "Press PLAY"].iter().any(|p| l.contains(p))),
        "le jeu n'a pas démarré (bloc {}, {} trames) :\n{}",
        m.hw.tape.block(),
        frames,
        screen.join("\n")
    );
}

/// SYS-MED-004 — Jeux du commerce sur disquette : le chargement quitte le BASIC sans erreur disque.
#[test]
fn sys_med_004_commercial_disks() {
    for (file, cmd) in [
        ("Sorcery.dsk", "run\"sorcery"),
        ("Chip's Challenge (1990)(US Gold)(Disk 1 of 2).dsk", "run\"chips"),
    ] {
        let Some(d) = media_file("disks", file) else { continue };
        let Some(mut m) = boot(Model::Cpc6128) else { return };
        m.insert_disk(0, Disk::parse(&d).unwrap());
        type_text(&mut m, cmd);
        type_text(&mut m, "\n");
        for _ in 0..1200 {
            m.run_frame();
        }
        let screen = m.screen_text();
        assert!(
            !screen.iter().any(|l| l == "Ready" || l.contains("Retry, Ignore or Cancel") || l.contains("not found")),
            "{file} : le jeu n'a pas démarré :\n{}",
            screen.join("\n")
        );
        let colours: std::collections::HashSet<u32> = m.hw.fb.iter().copied().collect();
        assert!(colours.len() >= 2, "{file} : écran uniforme");
    }
}

/// SYS-MED-005 — Cassette protégée Speedlock 2 sur 464 : le chargeur rapide lit tous ses blocs.
#[test]
fn sys_med_005_speedlock_tape() {
    let Some(cdt) = media_file("tapes", "Never Ending Story (E) - Side 1A.cdt") else { return };
    let Some(mut m) = boot(Model::Cpc464) else { return };
    m.insert_tape(cpc_formats::tzx::parse(&cdt).unwrap());
    let last = m.hw.tape.block_count() - 1;
    type_text(&mut m, "run\"\n");
    for _ in 0..50 {
        m.run_frame();
    }
    type_text(&mut m, " ");
    // le moteur tourne jusqu'au dernier bloc ; un bloc mal lu coupe le moteur avant
    let (mut frames, mut off) = (0, 0);
    while off < 250 && frames < 20_000 {
        m.run_frame();
        frames += 1;
        off = if m.hw.ppi.cassette_motor() { 0 } else { off + 1 };
    }
    let screen = m.screen_text();
    assert_eq!(
        m.hw.tape.block(),
        last,
        "chargement arrêté au bloc {} ({frames} trames, PC {:04X}) :\n{}",
        m.hw.tape.block(),
        m.cpu.pc,
        screen.join("\n")
    );
    assert!(!screen.iter().any(|l| l.contains("Ready")), "retour au BASIC :\n{}", screen.join("\n"));
}

/// Fait tourner la machine jusqu'à ce que l'écran montre `text` (au plus `max` trames).
fn wait_for(m: &mut cpc_core::machine::Machine, text: &str, max: usize) {
    for _ in 0..max {
        if screen_has(m, |l| l.contains(text)) {
            return;
        }
        m.run_frame();
    }
    panic!("{text:?} absent après {max} trames :\n{}", m.screen_text().join("\n"));
}

/// SYS-MED-006 — SAVE sur une cassette vierge (REC + PLAY) sur 464, écriture en CDT, relecture
/// du fichier, puis LOAD du programme. CD-TAP-006, CD-FMT-017.
#[test]
fn sys_med_006_tape_record() {
    let Some(mut m) = boot(Model::Cpc464) else { return };
    m.insert_tape(cpc_formats::tzx::TapeImage::default());
    assert!(!m.hw.tape.is_playing(), "bande vierge : PLAY sans effet");
    enter_line(&mut m, "10 print \"enregistre\"");
    type_text(&mut m, "save\"t\"\n");
    wait_for(&mut m, "Press REC and PLAY", 100);
    for _ in 0..25 {
        m.run_frame();
    }
    m.hw.tape.record();
    type_text(&mut m, " ");
    wait_ready(&mut m, 3000);
    assert!(m.hw.tape.is_modified());
    m.hw.tape.stop();
    let cdt = cpc_formats::tzx::write(m.hw.tape.save_image());
    assert!(m.hw.tape.block_count() >= 2, "en-tête et données : {} blocs", m.hw.tape.block_count());

    command(&mut m, "new", 50);
    m.insert_tape(cpc_formats::tzx::parse(&cdt).unwrap());
    type_text(&mut m, "load\"t\"\n");
    wait_for(&mut m, "Press PLAY", 100);
    for _ in 0..25 {
        m.run_frame();
    }
    type_text(&mut m, " ");
    wait_ready(&mut m, 3000);
    command(&mut m, "list", 50);
    assert!(
        screen_has(&m, |l| l == "10 PRINT \"enregistre\""),
        "programme non relu depuis la cassette :\n{}",
        m.screen_text().join("\n")
    );
}

/// Attend que le moteur de la cassette tourne puis s'arrête, et « Ready » en dernière ligne.
fn wait_ready(m: &mut cpc_core::machine::Machine, max: usize) {
    let mut started = false;
    for _ in 0..max {
        started |= m.hw.ppi.cassette_motor();
        if started && !m.hw.ppi.cassette_motor() && common::last_line(m) == "Ready" {
            return;
        }
        m.run_frame();
    }
    panic!("pas de Ready après la cassette ({max} trames) :\n{}", m.screen_text().join("\n"));
}

/// Cassette de démonstration incluse (assets/demos/).
fn demo_tape(side: &str) -> cpc_formats::tzx::TapeImage {
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/demos")
        .join(format!("Welcome to Amsoft (1984) (Side {side}).cdt"));
    cpc_formats::tzx::parse(&std::fs::read(p).unwrap()).unwrap()
}

/// Charge la cassette insérée (`run"`) jusqu'à 5 s émulées sans moteur ; nombre de trames.
fn load_tape(m: &mut cpc_core::machine::Machine, max: usize) -> usize {
    type_text(m, "run\"\n");
    for _ in 0..50 {
        m.run_frame();
    }
    type_text(m, " ");
    let (mut frames, mut off) = (0, 0);
    while off < 250 && frames < max {
        m.run_frame();
        frames += 1;
        off = if m.hw.ppi.cassette_motor() { 0 } else { off + 1 };
    }
    assert!(off >= 250, "le moteur tourne encore après {frames} trames (bloc {})", m.hw.tape.block());
    frames
}

/// SYS-MED-007 — Cassette de démonstration incluse « Welcome to Amsoft » (1984) sur 464 : la face A
/// se charge en entier et lance la démo graphique, la face B lance l'initiation au clavier.
#[test]
fn sys_med_007_welcome_tape() {
    let Some(mut m) = boot(Model::Cpc464) else { return };
    m.insert_tape(demo_tape("A"));
    load_tape(&mut m, 30_000);
    assert!(m.hw.tape.block() + 1 >= m.hw.tape.block_count(), "face A lue en entier : bloc {}", m.hw.tape.block());
    for _ in 0..1500 {
        m.run_frame();
    }
    let screen = m.screen_text();
    assert!(
        !screen.iter().any(|l| ["Ready", "Read error", "Loading", "Press PLAY"].iter().any(|p| l.contains(p))),
        "la démo n'a pas démarré :\n{}",
        screen.join("\n")
    );
    let colours: std::collections::HashSet<u32> = m.hw.fb.iter().copied().collect();
    assert!(colours.len() >= 3, "démo graphique : {} couleurs", colours.len());

    let Some(mut m) = boot(Model::Cpc464) else { return };
    m.insert_tape(demo_tape("B"));
    load_tape(&mut m, 10_000);
    for _ in 0..100 {
        m.run_frame();
    }
    assert!(
        screen_has(&m, |l| l.contains("KEYBOARD FAMILIARISATION")),
        "initiation au clavier absente :\n{}",
        m.screen_text().join("\n")
    );
}

//! Tests système de l'hyperviseur (SYS-HYP-001, SYS-HYP-002) avec les ROMs réelles de `media/`,
//! ignorés si elles sont absentes.

mod common;

use common::*;
use cpc_core::machine::{Machine, Model, Roms};
use hypervisor::config::{Config, KbMode, Language, Layout};
use hypervisor::session::Session;

fn media(rel: &str) -> Option<Vec<u8>> {
    let d = repo_file(rel);
    if d.is_none() {
        eprintln!("absent : media/{rel} (test ignoré)");
    }
    d
}

fn session(cfg: Config) -> (Session, FakePlatform) {
    let mut p = FakePlatform::new(Box::new(MediaFs::repo()));
    let s = Session::new(&mut p, cfg).expect("session");
    (s, p)
}

/// Vérifie : SYS-HYP-001 (CD-SES-003)
#[test]
fn sys_hyp_001_pause_is_transparent() {
    let (Some(os), Some(ams)) = (media("roms/cpc6128.rom"), media("roms/amsdos.rom")) else { return };
    let mut reference =
        Machine::new(Model::Cpc6128, &Roms { os_basic: &os, amsdos: Some(&ams), cartridge: None }, 44_100);
    for _ in 0..300 {
        reference.run_frame();
    }
    let (mut s, mut p) = session(Config::default());
    frames(&mut s, &mut p, 150);
    p.keys(&[F12, DOWN, ENTER, DOWN, UP]); // pause et promenade dans les menus
    frames(&mut s, &mut p, 20);
    assert!(s.is_paused());
    p.keys(&[F12]);
    frames(&mut s, &mut p, 150);
    assert_eq!(s.machine.hw.frames, 300);
    assert_eq!(s.machine.snapshot().to_bytes(), reference.snapshot().to_bytes(), "même état qu'à l'identique");
    assert!(s.machine.screen_text().iter().any(|l| l == "Ready"));
}

fn boot(s: &mut Session, p: &mut FakePlatform) {
    for _ in 0..150 {
        frames(s, p, 1);
        if s.machine.screen_text().iter().any(|l| l == "Ready") {
            frames(s, p, 25);
            return;
        }
    }
    panic!("pas de Ready :\n{}", s.machine.screen_text().join("\n"));
}

/// Tape « print 2+2 » + Entrée avec les touches de l'hôte, et attend « 4 ».
fn print_2_plus_2(s: &mut Session, p: &mut FakePlatform, keys: &[(u8, bool)]) {
    boot(s, p);
    for &(hid, shift) in keys {
        host_key(s, p, hid, shift);
    }
    frames(s, p, 25);
    let screen = s.machine.screen_text();
    assert!(screen.iter().any(|l| l.trim() == "4"), "écran :\n{}", screen.join("\n"));
}

const PRINT: [(u8, bool); 6] = [(0x13, false), (0x15, false), (0x0C, false), (0x11, false), (0x17, false), (0x2C, false)];

/// Vérifie : SYS-HYP-002 (CD-KBD-001 à 004)
#[test]
fn sys_hyp_002_symbolic_keyboard() {
    if media("roms/cpc6128.rom").is_none() {
        return;
    }
    // Hôte AZERTY, ROM anglaise : « 2 » = Maj + touche « é », « + » = Maj + touche « = »
    let cfg = Config { layout: Layout::Fr, kb_mode: KbMode::Symbolic, ..Config::default() };
    let (mut s, mut p) = session(cfg);
    let mut keys = PRINT.to_vec();
    keys.extend([(0x1F, true), (0x2E, true), (0x1F, true), (0x28, false)]);
    print_2_plus_2(&mut s, &mut p, &keys);

    // Hôte QWERTY US, ROM française : « 2 » sans Maj, « + » = Maj + « = »
    if media("roms/cpc6128f.rom").is_none() {
        return;
    }
    let cfg = Config {
        rom: Some("sd:/rusty-cpc/roms/cpc6128f.rom".into()),
        layout: Layout::Us,
        kb_mode: KbMode::Symbolic,
        ..Config::default()
    };
    let (mut s, mut p) = session(cfg);
    let mut keys = PRINT.to_vec();
    keys.extend([(0x1F, false), (0x2E, true), (0x1F, false), (0x28, false)]);
    print_2_plus_2(&mut s, &mut p, &keys);
}

/// Vérifie : INT-011 (CD-API-003, CD-KBD-003) — agencement annoncé par la plate-forme
#[test]
fn int_011_auto_layout_azerty_punctuation() {
    if media("roms/cpc6128.rom").is_none() {
        return;
    }
    let cfg = Config { kb_mode: KbMode::Symbolic, ..Config::default() };
    assert_eq!(cfg.layout, Layout::Auto);
    let mut p = FakePlatform::new(Box::new(MediaFs::repo()));
    p.input.1 = Some("fr");
    let mut s = Session::new(&mut p, cfg).expect("session");
    boot(&mut s, &mut p);
    // print ";.:!?," avec les touches AZERTY : « " » 3, « ; » et « . » (Maj), « : », « ! », « ? » (Maj) et « , »
    let mut keys = PRINT.to_vec();
    keys.extend([
        (0x20, false),
        (0x36, false),
        (0x36, true),
        (0x37, false),
        (0x38, false),
        (0x10, true),
        (0x10, false),
        (0x20, false),
        (0x28, false),
    ]);
    for &(hid, shift) in &keys {
        host_key(&mut s, &mut p, hid, shift);
    }
    frames(&mut s, &mut p, 25);
    let screen = s.machine.screen_text();
    assert!(screen.iter().any(|l| l == ";.:!?,"), "écran :\n{}", screen.join("\n"));
    // Le menu montre l'agencement retenu
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(s.is_paused());
}

/// Vérifie : SYS-HYP-002 (CD-KBD-004) — Maj enfoncée avant la touche, comme au clavier réel :
/// Maj + « ; », Maj + « : » et Maj + « , » d'un AZERTY donnent « . », « / » et « ? »
#[test]
fn sys_hyp_002_shift_held_before_key() {
    if media("roms/cpc6128.rom").is_none() {
        return;
    }
    use platform_api::InputEvent::{KeyDown, KeyUp};
    let cfg = Config { kb_mode: KbMode::Symbolic, layout: Layout::Fr, ..Config::default() };
    let (mut s, mut p) = session(cfg);
    boot(&mut s, &mut p);
    for hid in [0x36u8, 0x37, 0x10] {
        p.input.0.push_back(KeyDown(0xE1));
        frames(&mut s, &mut p, 10);
        p.input.0.push_back(KeyDown(hid));
        frames(&mut s, &mut p, 4);
        p.input.0.push_back(KeyUp(hid));
        frames(&mut s, &mut p, 4);
        p.input.0.push_back(KeyUp(0xE1));
        frames(&mut s, &mut p, 6);
    }
    frames(&mut s, &mut p, 10);
    let screen = s.machine.screen_text();
    // la ligne saisie, suivie du curseur (lu « ? »)
    assert!(screen.iter().any(|l| l.starts_with("./?")), "écran :\n{}", screen.join("\n"));
}

/// Vérifie : SYS-HYP-002 (CD-KBD-003, CD-KBD-004) — toute la ponctuation d'un AZERTY, ROMs anglaise
/// et française. Les caractères absents du CPC anglais (é, è, ç, à, ù, °, ¨, µ, §) ne produisent rien.
#[test]
fn sys_hyp_002_azerty_all_punctuation() {
    if media("roms/cpc6128.rom").is_none() {
        return;
    }
    // (langue, saisie lue à l'écran) : sur la ROM française, é è ç à ù ° § sont les lettres
    // nationales du CPC, aux codes de { } \ @ | [ ] (CD-KBD-002, CD-ROM-002)
    for (language, expected) in [
        (Language::En, "&\"'(-_)=^*,;:!<1234567890+%?./>"),
        (Language::Fr, "&{\"'(-}_\\@)=^*|,;:!<1234567890[+%?./]>"),
    ] {
        let cfg = Config { kb_mode: KbMode::Symbolic, layout: Layout::Fr, language, ..Config::default() };
        let (mut s, mut p) = session(cfg);
        boot(&mut s, &mut p);
        let keys = [0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2D, 0x2E, 0x2F, 0x32, 0x34, 0x10, 0x36, 0x37, 0x38, 0x64];
        for shift in [false, true] {
            for &k in &keys {
                host_key(&mut s, &mut p, k, shift);
            }
        }
        frames(&mut s, &mut p, 10);
        let typed: String = s.machine.screen_text().iter().skip_while(|l| *l != "Ready").skip(1).cloned().collect();
        assert_eq!(typed.trim_end_matches('?'), expected, "{language:?} : saisie {typed}");
    }
}

/// Vérifie : SYS-HYP-002 (CD-KBD-008) — opérateurs du pavé en mode positionnel : « print 6*7-2+8/4 » = 42
#[test]
fn sys_hyp_002_keypad_operators() {
    if media("roms/cpc6128.rom").is_none() {
        return;
    }
    let (mut s, mut p) = session(Config::default());
    boot(&mut s, &mut p);
    let mut keys = PRINT.to_vec();
    keys.extend(
        [0x23u8, 0x55, 0x24, 0x56, 0x1F, 0x57, 0x25, 0x54, 0x21, 0x28].map(|k| (k, false)),
    );
    for &(hid, shift) in &keys {
        host_key(&mut s, &mut p, hid, shift);
    }
    frames(&mut s, &mut p, 25);
    let screen = s.machine.screen_text();
    assert!(screen.iter().any(|l| l == "print 6*7-2+8/4"), "écran :\n{}", screen.join("\n"));
    assert!(screen.iter().any(|l| l.trim() == "42"), "écran :\n{}", screen.join("\n"));
}

/// ROM d'arrière-plan de test : son initialisation écrit « ROM TEST OK » par TXT OUTPUT (&BB5A).
fn test_rom() -> Vec<u8> {
    let mut r = vec![0u8; 0x4000];
    r[..9].copy_from_slice(&[0x01, 1, 0, 0, 0x10, 0xC0, 0xC3, 0x20, 0xC0]); // type, version, noms, JP init
    r[0x10..0x18].copy_from_slice(b"TESTRO\xCD\x00"); // « TESTROM », fin de table
    #[rustfmt::skip]
    let init = [
        0xE5,             // PUSH HL
        0x21, 0x40, 0xC0, // LD HL,message
        0x7E,             // boucle : LD A,(HL)
        0xB7,             // OR A
        0x28, 0x06,       // JR Z,fin
        0xCD, 0x5A, 0xBB, // CALL TXT OUTPUT
        0x23,             // INC HL
        0x18, 0xF6,       // JR boucle
        0xE1,             // fin : POP HL
        0x37,             // SCF
        0xC9,             // RET
    ];
    r[0x20..0x20 + init.len()].copy_from_slice(&init);
    r[0x40..0x40 + 14].copy_from_slice(b" ROM TEST OK\r\n");
    r
}

/// Vérifie : SYS-HYP-003 (CD-SES-007)
#[test]
fn sys_hyp_003_extension_rom_initialised() {
    if media("roms/cpc6128.rom").is_none() || media("roms/cpc464.rom").is_none() {
        return;
    }
    let boot_with = |model: Model, slot: usize| {
        let mut p = FakePlatform::new(Box::new(MediaFs::repo()));
        p.fss.push(Box::new(hypervisor::vfs::MemFs::new("mem").with("/test.rom", &test_rom())));
        let mut ext_roms: [Option<String>; 16] = Default::default();
        ext_roms[slot] = Some("mem:/test.rom".into());
        let mut s = Session::new(&mut p, Config { model, ext_roms, ..Config::default() }).expect("session");
        assert!(!s.is_paused(), "{:?}", s.message());
        boot(&mut s, &mut p);
        s.machine.screen_text()
    };
    let has = |t: &[String]| t.iter().any(|l| l.trim() == "ROM TEST OK");
    let t = boot_with(Model::Cpc6128, 5);
    assert!(has(&t), "6128, slot 5 :\n{}", t.join("\n"));
    let t = boot_with(Model::Cpc464, 5);
    assert!(has(&t), "464, slot 5 :\n{}", t.join("\n"));
    let t = boot_with(Model::Cpc464, 9);
    assert!(!has(&t), "464, slot 9 : ignoré\n{}", t.join("\n"));
}

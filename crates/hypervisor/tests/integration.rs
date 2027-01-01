//! Tests d'intégration de l'hyperviseur (INT-009, INT-010) : session, menus, machine et plate-forme
//! factice, avec une ROM synthétique (aucun fichier de media/ n'est nécessaire).

mod common;

use common::*;
use cpc_core::machine::Model;
use cpc_formats::dsk::{BlankFormat, Disk};
use cpc_formats::sna::SnaState;
use hypervisor::config::{Config, KbMode, Language, Layout, Monitor, UiLanguage, CONFIG_PATH};
use hypervisor::session::{Action, Session};
use hypervisor::vfs::MemFs;
use platform_api::{Clock, InputEvent, PAD_DOWN, PAD_FIRE1, PAD_MENU, PAD_SELECT, PAD_UP};

/// ROM OS + BASIC de 32 Ko qui boucle sur place (`JR $`).
fn rom() -> Vec<u8> {
    let mut r = vec![0u8; 0x8000];
    r[..2].copy_from_slice(&[0x18, 0xFE]);
    r
}

fn platform() -> (FakePlatform, Vec<u8>) {
    let disk = Disk::blank(BlankFormat::Data).to_edsk();
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom()).with("/rusty-cpc/disks/test.dsk", &disk);
    (FakePlatform::new(Box::new(fs)), disk)
}

/// Vérifie : INT-009 (CD-SES-001 à 006, CD-MNU-003, CD-API-001)
#[test]
fn int_009_session_menus_media() {
    let (mut p, original) = platform();
    let mut s = Session::new(&mut p, Config::default()).expect("session");
    frames(&mut s, &mut p, 2);
    assert_eq!(s.machine.hw.frames, 2);
    assert_eq!(p.video.presented, 2);
    assert!(p.audio.pushed > 0, "son poussé en marche");

    // F12 : machine gelée, menu dessiné
    p.keys(&[F12]);
    frames(&mut s, &mut p, 3);
    assert!(s.is_paused());
    assert_eq!(s.machine.hw.frames, 2, "rien n'est émulé en pause");
    let pushed = p.audio.pushed;

    // Médias -> Lecteur A -> Insérer... -> test.dsk
    p.keys(&[DOWN, ENTER, ENTER, ENTER, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.fdc.disk(0).is_some(), "disque inséré");
    assert_eq!(s.config.disk_a.as_deref(), Some("sd:/rusty-cpc/disks/test.dsk"));

    // F12 relance
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());
    assert_eq!(s.machine.hw.frames, 3);
    assert!(p.audio.pushed > pushed);

    // Disque modifié par le CPC (simulé), puis éjecté depuis le menu : réécrit
    let mut d = s.machine.eject_disk(0).unwrap();
    d.tracks[0][0].sectors[0].data[0] ^= 0xFF;
    d.modified = true;
    s.machine.insert_disk(0, d);
    p.keys(&[F12, DOWN, ENTER, ENTER, DOWN, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.fdc.disk(0).is_none());
    assert_eq!(s.message(), Some("test.dsk sauvee, lecteur A vide"));
    assert_eq!(s.config.disk_a, None);
    let written = p.read("/rusty-cpc/disks/test.dsk").unwrap();
    assert_ne!(written, original, "disque réécrit");
    assert_eq!(Disk::parse(&written).unwrap().tracks[0][0].sectors[0].data[0], 0xE5 ^ 0xFF);

    // Médias -> Snapshots -> Sauver
    p.keys(&[ESC, DOWN, DOWN, DOWN, ENTER, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    let sna = p.read("/rusty-cpc/snapshots/snap000.sna").expect("snapshot écrit");
    assert_eq!(SnaState::parse(&sna).unwrap().cpc_type, 2);
    assert_eq!(s.message(), Some("snapshot : snap000.sna"));
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(p.read("/rusty-cpc/snapshots/snap001.sna").is_some(), "premier numéro libre");

    // Média manquant (machine en marche) : message et menu ouvert sur l'accueil
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());
    s.apply(&mut p, hypervisor::menu::Command::InsertTape("sd:/rusty-cpc/tapes/absent.cdt".into()));
    assert!(s.is_paused());
    assert!(s.message().unwrap().contains("absent.cdt"));

    // Système -> Quitter
    p.keys(&[UP, ENTER, DOWN, DOWN, DOWN]);
    p.input.0.push_back(InputEvent::KeyDown(ENTER));
    assert_eq!(s.frame(&mut p), Action::Quit);

    // Fermeture de la fenêtre
    p.input.0.push_back(InputEvent::Quit);
    assert_eq!(s.frame(&mut p), Action::Quit);

    // ROM choisie absente : erreur rendue à l'hôte
    let mut empty = FakePlatform::new(Box::new(MemFs::new("sd")));
    let cfg = Config { rom: Some("sd:/rusty-cpc/roms/absente.rom".into()), ..Config::default() };
    let e = Session::new(&mut empty, cfg).err().unwrap();
    assert!(e.contains("absente.rom"), "{e}");
}

/// Vérifie : INT-025 (CD-ROM-002 à 004) — ROMs système incluses, langue, priorité à l'utilisateur
#[test]
fn int_025_included_roms_and_language() {
    // Dossiers vides : ROMs incluses, anglaises par défaut, françaises sur un clavier français
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd")));
    let s = Session::new(&mut p, Config::default()).expect("ROM incluse");
    assert_eq!((s.system_rom().as_str(), s.banner()), ("6128 anglais (v3)", None));
    p.input.1 = Some("fr");
    let s = Session::new(&mut p, Config::default()).unwrap();
    assert_eq!(s.system_rom(), "6128 francais (f3)");
    let plus = Config { model: Model::Cpc6128Plus, ..Config::default() };
    assert_eq!(Session::new(&mut p, plus.clone()).unwrap().system_rom(), "Plus francaise (f4)");
    let es = Config { language: Language::Es, ..plus };
    assert_eq!(Session::new(&mut p, es).unwrap().system_rom(), "Plus anglaise (v4)", "pas de Plus espagnol inclus");
    // Langue choisie absente pour le modèle : ROM anglaise, bandeau, sans menu
    let cfg = Config { model: Model::Cpc464, language: Language::Es, ..Config::default() };
    let s = Session::new(&mut p, cfg).unwrap();
    assert_eq!(s.system_rom(), "464 anglais (v1)");
    assert_eq!(s.banner(), Some("Pas de ROM espagnol : ROM anglaise"));
    assert!(!s.is_paused());
    // ROM de l'utilisateur : prioritaire, signalée si son contenu n'est pas celui attendu
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom())));
    let s = Session::new(&mut p, Config::default()).unwrap();
    assert_eq!(s.system_rom(), "cpc6128.rom (inconnue)");
    assert!(s.banner().unwrap().starts_with("cpc6128.rom non reconnue (CRC "), "{:?}", s.banner());
    assert!(!s.is_paused());
    // Changer la langue demande une mise sous tension
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd")));
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    let fr = Config { language: Language::Fr, ..Config::default() };
    s.apply(&mut p, hypervisor::menu::Command::Config(Box::new(fr)));
    s.apply(&mut p, hypervisor::menu::Command::PowerOn);
    assert_eq!(s.system_rom(), "6128 francais (f3)");
}

/// Vérifie : INT-010 (CD-CFG-002)
#[test]
fn int_010_config_saved_and_reloaded() {
    let (mut p, _) = platform();
    assert_eq!(Session::load_config(&mut p), Config::default(), "absente : valeurs par défaut");
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    // Clavier -> Agencement : auto -> us -> uk -> fr ; Machine -> Modèle : 6128 -> 464+
    p.keys(&[F12, DOWN, DOWN, DOWN, ENTER, ENTER, ENTER, ENTER, ESC, UP, ENTER, ENTER, ESC]);
    // Système -> Sauver la configuration
    p.keys(&[UP, UP, UP, ENTER, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.message(), Some("configuration sauvee"));
    assert_eq!(s.machine.model, Model::Cpc6128, "le modèle change à la mise sous tension");
    let saved = String::from_utf8(p.read("/rusty-cpc/config.ini").unwrap()).unwrap();
    assert!(saved.contains("layout = fr") && saved.contains("model = 464+"), "{saved}");
    let c = Session::load_config(&mut p);
    assert_eq!((c.layout, c.model), (Layout::Fr, Model::Cpc464Plus));
    assert_eq!(CONFIG_PATH, "sd:/rusty-cpc/config.ini");
}

/// Vérifie : INT-012 (CD-KBD-009, CD-CFG-003, CD-UI-004)
#[test]
fn int_012_f11_toggle_and_autosave() {
    const F11: u8 = 0x44;
    let (mut p, _) = platform();
    assert_eq!(Config::default().kb_mode, KbMode::Symbolic, "symbolique par défaut");
    let cfg = Session::load_config(&mut p);
    let mut s = Session::new(&mut p, cfg).unwrap();
    frames(&mut s, &mut p, 2);
    assert!(p.read("/rusty-cpc/config.ini").is_none(), "rien à enregistrer tant que rien ne change");
    let plain = p.video.buf.clone();

    // F11 : positionnel, bandeau affiché, configuration enregistrée sans passer par le menu
    p.keys(&[F11]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.kb_mode, KbMode::Positional);
    assert!(s.banner().unwrap().contains("positionnel"));
    assert!(p.video.buf[W * 16..W * 32] != plain[W * 16..W * 32], "bandeau en haut de l'image");
    let ini = String::from_utf8(p.read("/rusty-cpc/config.ini").unwrap()).unwrap();
    assert!(ini.contains("mode = positional"), "{ini}");
    frames(&mut s, &mut p, 100);
    assert_eq!(s.banner(), None, "bandeau effacé après 2 s");

    // Réglage du menu (moniteur vert) : enregistré aussitôt ; relu par une nouvelle session
    p.keys(&[F12, DOWN, DOWN, DOWN, DOWN, ENTER, ENTER, F12]);
    frames(&mut s, &mut p, 1);
    let c = Session::load_config(&mut p);
    assert_eq!((c.kb_mode, c.monitor), (KbMode::Positional, Monitor::Green));
    let s2 = Session::new(&mut p, c).unwrap();
    assert_eq!(s2.config.kb_mode, KbMode::Positional, "rémanence au démarrage");

    // F11 en pause aussi ; enregistrement coupé : rien n'est écrit
    s.autosave = false;
    p.keys(&[F12, F11]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.kb_mode, KbMode::Symbolic);
    assert_eq!(Session::load_config(&mut p).kb_mode, KbMode::Positional);
}

/// Vérifie : INT-013 (CD-API-005)
#[test]
fn int_013_window_scale_and_fullscreen() {
    let (mut p, _) = platform();
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    assert_eq!(p.video.display, [(1, false)], "réglage appliqué au démarrage");
    // Vidéo : 3e entrée (taille), puis 4e (plein écran)
    p.keys(&[F12, DOWN, DOWN, DOWN, DOWN, ENTER, DOWN, DOWN, ENTER, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(p.video.display, [(1, false), (2, false), (2, true)]);
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(p.video.display.last(), Some(&(2, false)));
    // Relu au démarrage suivant (enregistrement automatique)
    let c = Session::load_config(&mut p);
    assert_eq!((c.scale, c.fullscreen), (2, false));
    let mut p2 = FakePlatform::new(Box::new(MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom())));
    Session::new(&mut p2, c).unwrap();
    assert_eq!(p2.video.display, [(2, false)]);
}

/// Vérifie : INT-014 (SP-AUD-002, CD-TAP-005)
#[test]
fn int_014_tape_sound() {
    use cpc_formats::tzx::{Pulse, TapeImage};
    let pulses: Vec<Pulse> = (0..4000).map(|i| Pulse { t: 1750, level: i % 2 == 0, stop: false }).collect();
    let tape = TapeImage { pulses, blocks: vec![0] };
    let peak = |model: Model, tape_sound: bool| {
        let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc464.rom", &rom()).with("/rusty-cpc/roms/cpc6128.rom", &rom());
        let mut p = FakePlatform::new(Box::new(fs));
        let mut s = Session::new(&mut p, Config { model, tape_sound, ..Config::default() }).unwrap();
        s.machine.insert_tape(tape.clone());
        s.machine.hw.ppi.c |= 0x10; // moteur
        frames(&mut s, &mut p, 20);
        p.audio.peak
    };
    assert!(peak(Model::Cpc464, true) > 500, "464 : la bande s'entend");
    assert!(peak(Model::Cpc464, false) < 50, "option coupée");
    assert!(peak(Model::Cpc6128, true) > 500, "6128 : lecteur externe, il s'entend aussi");
    // le menu Audio coupe le son en cours de route
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc464.rom", &rom());
    let mut p = FakePlatform::new(Box::new(fs));
    let mut s = Session::new(&mut p, Config { model: Model::Cpc464, ..Config::default() }).unwrap();
    assert!(s.machine.hw.tape_sound);
    p.keys(&[F12, DOWN, DOWN, DOWN, DOWN, DOWN, ENTER, DOWN, DOWN, ENTER, F12]);
    frames(&mut s, &mut p, 1);
    assert!(!s.config.tape_sound && !s.machine.hw.tape_sound);
}

/// Vérifie : INT-015 (CD-HOT-001 à 011)
#[test]
fn int_015_function_key_shortcuts() {
    use hypervisor::menu::PageId;
    use hypervisor::session::*;
    use platform_api::InputEvent::{KeyDown, KeyUp};
    const LSHIFT: u8 = 0xE1;
    let mut cdt = b"ZXTape!\x1A\x01\x14".to_vec();
    cdt.extend_from_slice(&[0x12, 0xE8, 0x03, 0x10, 0x00]); // son pur : 16 impulsions de 1000 T
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom()).with("/rusty-cpc/tapes/t.cdt", &cdt);
    let mut p = FakePlatform::new(Box::new(fs));
    let cfg = Config { tape: Some("sd:/rusty-cpc/tapes/t.cdt".into()), ..Config::default() };
    let mut s = Session::new(&mut p, cfg).unwrap();
    frames(&mut s, &mut p, 2);
    let released = |s: &Session| s.machine.hw.kb.0 == [0xFF; 10];

    // F1 : page Raccourcis, en pause ; F12 reprend
    p.keys(&[HID_F1]);
    frames(&mut s, &mut p, 1);
    assert!(s.is_paused());
    assert_eq!(s.menu_page(), Some(PageId::Help));
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused() && released(&s));

    // F2 : plein écran, bandeau
    p.keys(&[HID_F2]);
    frames(&mut s, &mut p, 1);
    assert!(s.config.fullscreen);
    assert_eq!(p.video.display.last(), Some(&(1, true)));
    assert!(s.banner().unwrap().contains("Plein ecran : oui"));

    // F3 : capture PNG 768 × 560, numéros successifs
    p.keys(&[HID_F3, HID_F3]);
    frames(&mut s, &mut p, 1);
    let png = p.read("/rusty-cpc/screenshots/ecran000.png").expect("capture écrite");
    assert_eq!(&png[1..4], b"PNG");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 768);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 560);
    assert!(p.read("/rusty-cpc/screenshots/ecran001.png").is_some());
    assert_eq!(s.banner(), Some("Capture : ecran001.png"));

    // F4 : touche PLAY relevée puis enfoncée
    assert!(s.machine.hw.tape.is_playing(), "enfoncée à l'insertion");
    p.keys(&[HID_F4]);
    frames(&mut s, &mut p, 1);
    assert!(!s.machine.hw.tape.is_playing());
    assert!(s.banner().unwrap().contains("relevee"));
    p.keys(&[HID_F4]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.tape.is_playing());

    // F5 seule : rien ; Maj+F5 : reset (la ROM boucle en 0000)
    s.machine.cpu.pc = 0x4000; // NOP en RAM : le PC avance
    p.keys(&[HID_F5]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.banner(), Some("Reset : Maj+F5"));
    assert!(s.machine.cpu.pc > 0x4000, "pas de reset sans Maj");
    p.input.0.extend([KeyDown(LSHIFT), KeyDown(HID_F5), KeyUp(HID_F5), KeyUp(LSHIFT)]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.cpu.pc < 2, "reset : PC = {:04X}", s.machine.cpu.pc);

    // F6 puis F7 : la RAM est restaurée ; sans fichier, un bandeau
    p.keys(&[HID_F7]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.banner(), Some("Pas de snapshot rapide (F6)"));
    s.machine.hw.mem.ram_mut()[0x8000] = 0x42;
    p.keys(&[HID_F6]);
    frames(&mut s, &mut p, 1);
    assert!(p.read("/rusty-cpc/snapshots/rapide.sna").is_some());
    s.machine.hw.mem.ram_mut()[0x8000] = 0;
    p.keys(&[HID_F7]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.machine.hw.mem.ram()[0x8000], 0x42);
    assert!(!s.is_paused());

    // F8 : joystick au clavier, enregistré
    p.keys(&[HID_F8]);
    frames(&mut s, &mut p, 1);
    assert!(s.config.joy_keys);
    assert!(Session::load_config(&mut p).joy_keys);

    // F9 maintenue : 5 trames par appel, sans son ; relâchée : 1
    let (f0, pushed) = (s.machine.hw.frames, p.audio.pushed);
    p.input.0.push_back(KeyDown(HID_F9));
    frames(&mut s, &mut p, 2);
    assert_eq!(s.machine.hw.frames, f0 + 2 * TURBO_FRAMES as u64);
    assert_eq!(p.audio.pushed, pushed, "son coupé");
    p.input.0.push_back(KeyUp(HID_F9));
    frames(&mut s, &mut p, 1);
    assert_eq!(s.machine.hw.frames, f0 + 2 * TURBO_FRAMES as u64 + 1);

    // F10 : page Médias ; F2 en pause : message au pied du menu
    p.keys(&[HID_F10, HID_F2]);
    frames(&mut s, &mut p, 1);
    assert!(s.is_paused());
    assert_eq!(s.menu_page(), Some(PageId::Media));
    assert_eq!(s.message(), Some("Plein ecran : non  (F2)"));
    assert!(released(&s), "aucune touche F n'atteint le CPC");
}

/// Vérifie : INT-016 (CD-SES-007, CD-MNU-005)
#[test]
fn int_016_extension_rom_slots() {
    let mut ext = vec![0u8; 0x4000];
    ext[..4].copy_from_slice(&[0x01, 0xAB, 0xCD, 0xEF]); // en-tête d'une ROM d'arrière-plan
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom()).with("/rusty-cpc/roms/ext.rom", &ext);
    let mut p = FakePlatform::new(Box::new(fs));
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    let slot = |s: &mut Session, n: u8| {
        s.machine.hw.mem.select_upper(n);
        s.machine.hw.mem.upper_enabled = true;
        (0..4).map(|i| s.machine.hw.mem.read(0xC000 + i)).collect::<Vec<u8>>()
    };
    assert_eq!(slot(&mut s, 5), [0; 4], "slot vide : ROM du BASIC");

    // Machine -> ROMs d'extension -> Slot 5 -> ext.rom, puis « Mise sous tension »
    p.keys(&[F12, DOWN, DOWN, ENTER, DOWN, DOWN, DOWN, ENTER]);
    p.keys(&[DOWN; 5]);
    p.keys(&[ENTER, DOWN, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.ext_roms[5].as_deref(), Some("sd:/rusty-cpc/roms/ext.rom"));
    assert_eq!(slot(&mut s, 5), [0; 4], "effet à la mise sous tension seulement");
    p.keys(&[DOWN; 11]);
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused(), "mise sous tension : reprise");
    assert_eq!(slot(&mut s, 5), [0x01, 0xAB, 0xCD, 0xEF]);
    assert!(Session::load_config(&mut p).ext_roms[5].is_some(), "enregistré");

    // Vider le slot : défaut rendu à la mise sous tension suivante
    p.keys(&[F12, DOWN, DOWN, ENTER, DOWN, DOWN, DOWN, ENTER]);
    p.keys(&[DOWN; 5]);
    p.keys(&[ENTER, ENTER]);
    p.keys(&[DOWN; 11]);
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.ext_roms[5], None);
    assert_eq!(slot(&mut s, 5), [0; 4]);

    // 6128 Plus : carte de ROMs sur le connecteur d'extension, la ROM remplace la cartouche (CD-MEM-011)
    let fs = MemFs::new("sd").with("/rusty-cpc/cartridges/AmstradPlus.v4.cpr", &[0x55u8; 0x8000]).with("/rusty-cpc/roms/ext.rom", &ext);
    let mut pp = FakePlatform::new(Box::new(fs));
    let plus = Config { model: Model::Cpc6128Plus, ..Config::default() };
    let mut sp = Session::new(&mut pp, plus).unwrap();
    // Machine -> ROMs d'extension -> Slot 5 -> ext.rom, puis « Mise sous tension »
    pp.keys(&[F12, DOWN, DOWN, ENTER, DOWN, DOWN, DOWN, ENTER]);
    pp.keys(&[DOWN; 5]);
    pp.keys(&[ENTER, DOWN, DOWN, ENTER]);
    pp.keys(&[DOWN; 11]);
    pp.keys(&[ENTER]);
    frames(&mut sp, &mut pp, 1);
    assert_eq!(sp.config.ext_roms[5].as_deref(), Some("sd:/rusty-cpc/roms/ext.rom"));
    assert!(!sp.is_paused(), "mise sous tension : reprise");
    assert_eq!(slot(&mut sp, 5), [0x01, 0xAB, 0xCD, 0xEF], "6128 Plus : ROM du slot 5");
    assert_eq!(slot(&mut sp, 4), [0x55; 4], "slot libre : cartouche");

    // Fichier absent : la machine démarre, le menu affiche le message
    let cfg = Config { ext_roms: core::array::from_fn(|n| (n == 3).then(|| "sd:/rusty-cpc/roms/absente.rom".into())), ..Config::default() };
    let s = Session::new(&mut p, cfg).unwrap();
    assert!(s.is_paused());
    assert!(s.message().unwrap().starts_with("slot 3 : absente.rom"), "{:?}", s.message());
}

/// Vérifie : INT-016 (CD-FMT-040) — une ROM précédée d'un en-tête AMSDOS est chargée sans lui
#[test]
fn int_016_rom_with_amsdos_header() {
    let mut ext = vec![0u8; 128 + 0x4000];
    ext[1..12].copy_from_slice(b"MAXAM   ROM");
    let sum: u16 = ext[..67].iter().map(|&b| b as u16).sum();
    ext[67..69].copy_from_slice(&sum.to_le_bytes());
    ext[128..132].copy_from_slice(&[0x01, 0xAB, 0xCD, 0xEF]);
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom()).with("/rusty-cpc/roms/maxam.rom", &ext);
    let mut p = FakePlatform::new(Box::new(fs));
    let cfg = Config { ext_roms: core::array::from_fn(|n| (n == 6).then(|| "sd:/rusty-cpc/roms/maxam.rom".into())), ..Config::default() };
    let mut s = Session::new(&mut p, cfg).unwrap();
    s.machine.hw.mem.select_upper(6);
    s.machine.hw.mem.upper_enabled = true;
    let head: Vec<u8> = (0..4).map(|i| s.machine.hw.mem.read(0xC000 + i)).collect();
    assert_eq!(head, [0x01, 0xAB, 0xCD, 0xEF], "en-tête retiré");
}

/// Vérifie : INT-017 (CD-MF2-010, CD-MF2-011)
#[test]
fn int_017_multiface_stop() {
    use platform_api::InputEvent::{KeyDown, KeyUp};
    const LSHIFT: u8 = 0xE1;
    let mut mf = vec![0u8; 0x2000];
    mf[0x0D32..0x0D3D].copy_from_slice(b"MULTIFACE 2");
    mf[0x66..0x68].copy_from_slice(&[0x18, 0xFE]); // NMI : JR $
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom()).with("/rusty-cpc/roms/mf2.rom", &mf);
    let mut p = FakePlatform::new(Box::new(fs));
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    let stop = |p: &mut FakePlatform| p.input.0.extend([KeyDown(LSHIFT), KeyDown(F12), KeyUp(F12), KeyUp(LSHIFT)]);

    // Sans boîtier : bandeau, pas de menu
    stop(&mut p);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());
    assert_eq!(s.banner(), Some("Pas de Multiface (menu Machine)"));

    // Machine -> Multiface II -> mf2.rom : branché aussitôt, sans mise sous tension
    s.machine.cpu.pc = 0x4000; // programme en cours (NOP en RAM)
    p.keys(&[F12, DOWN, DOWN, ENTER]);
    p.keys(&[DOWN; 4]);
    p.keys(&[ENTER, DOWN, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.multiface.as_deref(), Some("sd:/rusty-cpc/roms/mf2.rom"));
    assert!(s.machine.hw.mf2.is_some(), "branché à chaud");
    assert_eq!(s.message(), Some("Multiface II branche  (Maj+F12 : STOP)"));
    assert!(s.machine.cpu.pc >= 0x4000, "pas de mise sous tension : le programme continue");
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());
    assert!(Session::load_config(&mut p).multiface.is_some(), "enregistré");

    // Maj+F12 : NMI, le Z80 tourne dans la ROM du boîtier
    stop(&mut p);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused(), "Maj+F12 n'ouvre pas le menu");
    assert_eq!(s.machine.cpu.pc, 0x0066, "PC {:04X}", s.machine.cpu.pc);
    assert!(s.machine.hw.mf2.as_ref().unwrap().paged);
    stop(&mut p);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.banner(), Some("Multiface deja actif"));

    // Retirer pendant l'usage : reste branché jusqu'à la mise sous tension
    p.keys(&[F12, DOWN, DOWN, ENTER]);
    p.keys(&[DOWN; 4]);
    p.keys(&[ENTER, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.multiface, None);
    assert!(s.machine.hw.mf2.is_some());
    assert_eq!(s.message(), Some("Multiface en cours d'usage : retire a la mise sous tension"));
    s.machine.hw.mf2.as_mut().unwrap().stop = false; // retour au programme (simulé)
    // Le remettre puis le retirer : débranché aussitôt
    p.keys(&[ENTER, DOWN, DOWN, DOWN, ENTER]);
    p.keys(&[ENTER, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.mf2.is_none(), "retiré aussitôt");

    // Plus : refusé avec un message
    let plus = Config { model: Model::Cpc6128Plus, ..Config::default() };
    let fs = MemFs::new("sd").with("/rusty-cpc/cartridges/AmstradPlus.v4.cpr", &rom()[..0x4000]).with("/rusty-cpc/roms/mf2.rom", &mf);
    let mut pp = FakePlatform::new(Box::new(fs));
    let mut sp = Session::new(&mut pp, plus.clone()).unwrap();
    sp.apply(&mut pp, hypervisor::menu::Command::Config(Box::new(Config { multiface: Some("sd:/rusty-cpc/roms/mf2.rom".into()), ..plus })));
    assert!(sp.machine.hw.mf2.is_none());
    assert_eq!(sp.banner(), Some("Multiface II : 464, 664 et 6128 seulement"));

    // ROM sans signature : la machine démarre sans boîtier, message
    let cfg = Config { multiface: Some("sd:/rusty-cpc/roms/cpc6128.rom".into()), ..Config::default() };
    let s = Session::new(&mut p, cfg).unwrap();
    assert!(s.machine.hw.mf2.is_none());
    assert_eq!(s.message(), Some("cpc6128.rom : pas une ROM de Multiface II"));
}

/// Vérifie : INT-018 (CD-VFS-004, CD-FMT-050 à 052)
#[test]
fn int_018_media_in_zip_archives() {
    use cpc_formats::zip::{self, Zip};
    let disk = Disk::blank(BlankFormat::Data).to_edsk();
    let mut cdt = b"ZXTape!\x1A\x01\x14".to_vec();
    cdt.extend_from_slice(&[0x12, 0xE8, 0x03, 0x10, 0x00]);
    let game = zip::create(&[("Jeu.dsk", &disk), ("lisez-moi.txt", b"bonjour")]);
    let fs = MemFs::new("sd")
        .with("/rusty-cpc/roms/cpc6128.rom", &rom())
        .with("/rusty-cpc/disks/Jeu.zip", &game)
        .with("/rusty-cpc/tapes/K7.ZIP", &zip::create(&[("face A.cdt", &cdt)]));
    let mut p = FakePlatform::new(Box::new(fs));
    let mut s = Session::new(&mut p, Config::default()).unwrap();

    // Médias -> Lecteur A -> Insérer... -> [Jeu.zip] -> Jeu.dsk
    p.keys(&[F12, DOWN, ENTER, ENTER, ENTER, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.menu_page(), None, "dans l'archive : navigateur");
    p.keys(&[DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.disk_a.as_deref(), Some("sd:/rusty-cpc/disks/Jeu.zip/Jeu.dsk"));
    assert!(s.machine.hw.fdc.disk(0).is_some(), "disque inséré depuis l'archive");

    // Médias -> Platine -> Insérer... -> [K7.ZIP] -> face A.cdt
    p.keys(&[ESC, DOWN, DOWN, ENTER, DOWN, DOWN, ENTER, DOWN, DOWN, ENTER, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.config.tape.as_deref(), Some("sd:/rusty-cpc/tapes/K7.ZIP/face A.cdt"));
    assert!(s.machine.hw.tape.block_count() > 0 && s.machine.hw.tape.is_playing(), "cassette insérée depuis l'archive");

    // Disque modifié puis éjecté : réécrit dans l'archive, l'autre entrée intacte
    let mut d = s.machine.eject_disk(0).unwrap();
    d.tracks[0][0].sectors[0].data[0] ^= 0xFF;
    d.modified = true;
    s.machine.insert_disk(0, d);
    p.keys(&[ESC, UP, UP, ENTER, DOWN, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.fdc.disk(0).is_none());
    let archive = p.read("/rusty-cpc/disks/Jeu.zip").unwrap();
    let z = Zip::parse(&archive).unwrap();
    let written = z.extract(z.find("Jeu.dsk").unwrap()).unwrap();
    assert_eq!(Disk::parse(&written).unwrap().tracks[0][0].sectors[0].data[0], 0xE5 ^ 0xFF);
    assert_eq!(z.extract(z.find("lisez-moi.txt").unwrap()).unwrap(), b"bonjour");
}

/// Vérifie : INT-019 (CD-SES-008, CD-HOT-013, CD-VFS-006)
#[test]
fn int_019_flip_disk() {
    use cpc_formats::zip::{self, Zip};
    use hypervisor::session::HID_F10;
    use platform_api::InputEvent::{KeyDown, KeyUp};
    const LSHIFT: u8 = 0xE1;
    let face = |mark: u8| {
        let mut d = Disk::blank(BlankFormat::Data);
        d.tracks[0][0].sectors[0].data[0] = mark;
        d.to_edsk()
    };
    let game = zip::create(&[("Jeu (Face A).dsk", &face(0xAA)), ("Jeu (Face B).dsk", &face(0xBB))]);
    let fs = MemFs::new("sd")
        .with("/rusty-cpc/roms/cpc6128.rom", &rom())
        .with("/rusty-cpc/disks/Jeu.zip", &game)
        .with("/rusty-cpc/disks/Solo.dsk", &face(0x55));
    let mut p = FakePlatform::new(Box::new(fs));
    let cfg = Config { disk_a: Some("sd:/rusty-cpc/disks/Jeu.zip/Jeu (Face A).dsk".into()), ..Config::default() };
    let mut s = Session::new(&mut p, cfg).unwrap();
    let flip = |p: &mut FakePlatform| p.input.0.extend([KeyDown(LSHIFT), KeyDown(HID_F10), KeyUp(HID_F10), KeyUp(LSHIFT)]);
    let mark = |s: &Session| s.machine.hw.fdc.disk(0).map(|d| d.tracks[0][0].sectors[0].data[0]);
    assert_eq!(mark(&s), Some(0xAA));

    // Maj+F10 : face B, sans menu
    flip(&mut p);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());
    assert_eq!(s.config.disk_a.as_deref(), Some("sd:/rusty-cpc/disks/Jeu.zip/Jeu (Face B).dsk"));
    assert_eq!(mark(&s), Some(0xBB));
    assert_eq!(s.banner(), Some("Disque A : Jeu (Face B).dsk"));

    // Face B modifiée, retour à la face A : B réécrite dans l'archive
    let mut d = s.machine.eject_disk(0).unwrap();
    d.tracks[0][0].sectors[0].data[0] = 0xCC;
    d.modified = true;
    s.machine.insert_disk(0, d);
    flip(&mut p);
    frames(&mut s, &mut p, 1);
    assert_eq!(mark(&s), Some(0xAA), "retour à la face A");
    let archive = p.read("/rusty-cpc/disks/Jeu.zip").unwrap();
    let z = Zip::parse(&archive).unwrap();
    let b = Disk::parse(&z.extract(z.find("Jeu (Face B).dsk").unwrap()).unwrap()).unwrap();
    assert_eq!(b.tracks[0][0].sectors[0].data[0], 0xCC, "face B sauvée");

    // Menu Médias -> « Retourner B » sur un lecteur vide
    p.keys(&[F12, DOWN, ENTER, DOWN, ENTER, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.message(), Some("Pas de disquette en B"));

    // Disquette sans autre face
    let cfg = Config { disk_a: Some("sd:/rusty-cpc/disks/Solo.dsk".into()), ..Config::default() };
    let mut s = Session::new(&mut p, cfg).unwrap();
    flip(&mut p);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.banner(), Some("Pas d'autre face pour Solo.dsk"));
    assert_eq!(mark(&s), Some(0x55));
}

/// Vérifie : INT-020 (CD-SES-009)
#[test]
fn int_020_audio_reserve() {
    let (mut p, _) = platform();
    p.audio.queue = Some(0);
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    let ms = |q: usize| q as f64 * 1000.0 / 44_100.0;
    assert!(s.audio_low(&mut p), "file vide : rattrapage demandé");

    // 1 minute : à chaque période de l'hôte (19,968 ms), une trame, plus les trames de rattrapage
    // (5 au plus) ; la carte son consomme 0,3 % moins vite que l'horloge de l'hôte.
    let per_period = 44_100.0 * 0.019_968 * 0.997;
    let (mut consumed, mut debt) = (0usize, 0.0f64);
    let (mut lo, mut hi) = (f64::MAX, 0.0f64);
    for period in 0..3000 {
        frames(&mut s, &mut p, 1);
        let mut k = 0;
        while s.audio_low(&mut p) && k < 5 {
            frames(&mut s, &mut p, 1);
            k += 1;
        }
        debt += per_period;
        let take = (debt as usize).min(p.audio.queue.unwrap());
        debt -= take as f64;
        consumed += take;
        *p.audio.queue.as_mut().unwrap() -= take;
        if period > 500 {
            // régime établi (après 10 s : la réserve est remontée de 30 à 60 ms)
            let q = ms(p.audio.queue.unwrap());
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    assert!(lo > 30.0 && hi < 120.0, "file entre {lo:.1} et {hi:.1} ms");
    assert_eq!(p.audio.pushed, consumed + p.audio.queue.unwrap(), "aucun son jeté");

    // En pause : pas de rattrapage, même file vide
    p.audio.queue = Some(0);
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(s.is_paused() && !s.audio_low(&mut p));
}

/// Vérifie : INT-022 (CD-MNU-006, CD-SES-010, CD-TAP-006)
#[test]
fn int_022_new_media_and_tape_recording() {
    use hypervisor::menu::Command;
    let (mut p, _) = platform();
    let mut s = Session::new(&mut p, Config::default()).unwrap();

    // Disquette vierge SYSTEM : créée, insérée, enregistrée dans la configuration
    let path = "sd:/rusty-cpc/disks/neuve.dsk".to_string();
    s.apply(&mut p, Command::NewDisk(1, path.clone(), BlankFormat::System));
    assert_eq!(s.config.disk_b.as_deref(), Some(path.as_str()));
    let d = Disk::parse(&p.read("/rusty-cpc/disks/neuve.dsk").expect("fichier créé")).unwrap();
    assert_eq!(d.tracks[0][0].sectors[0].r & 0xF0, 0x40, "format SYSTEM");
    assert!(s.machine.hw.fdc.disk(1).is_some());
    // nom existant (casse ignorée) : refusé, rien n'est écrasé
    s.apply(&mut p, Command::NewDisk(0, "sd:/rusty-cpc/disks/TEST.DSK".into(), BlankFormat::Data));
    assert_eq!(s.message(), Some("TEST.DSK existe deja"));
    assert_eq!(s.config.disk_a, None);
    s.resume();

    // Cassette vierge : insérée, PLAY sans effet
    let tape = "sd:/rusty-cpc/tapes/k7.cdt".to_string();
    s.apply(&mut p, Command::NewTape(tape.clone()));
    assert_eq!(s.config.tape.as_deref(), Some(tape.as_str()));
    assert!(cpc_formats::tzx::parse(&p.read("/rusty-cpc/tapes/k7.cdt").unwrap()).unwrap().pulses.is_empty());
    assert!(!s.machine.hw.tape.is_playing());

    // REC : le CPC (simulé) écrit un niveau haut puis bas, moteur en marche
    s.apply(&mut p, Command::TapeRecord);
    assert!(s.machine.hw.tape.is_recording());
    s.machine.hw.ppi.c = 0x30; // moteur + niveau haut
    s.machine.run_frame();
    s.machine.hw.ppi.c = 0x10; // moteur, niveau bas
    s.machine.run_frame();
    s.machine.hw.ppi.c = 0x00; // moteur arrêté
    s.machine.run_frame();

    // F4 relâche REC ; l'éjection réécrit la cassette
    p.keys(&[hypervisor::session::HID_F4]);
    frames(&mut s, &mut p, 1);
    assert!(!s.machine.hw.tape.is_recording());
    s.apply(&mut p, Command::EjectTape);
    let img = cpc_formats::tzx::parse(&p.read("/rusty-cpc/tapes/k7.cdt").unwrap()).unwrap();
    assert_eq!(img.blocks.len(), 1, "un bloc par marche du moteur");
    assert_eq!(img.pulses.len(), 2);
    assert!(img.pulses[0].level && !img.pulses[1].level);
    assert!(img.pulses[0].t > 50_000, "une trame de niveau haut : {} T", img.pulses[0].t);

    // Réinsérée (rembobinée), réenregistrée depuis le début, puis fin de session : sauvée sans éjection
    s.apply(&mut p, Command::InsertTape(tape.clone()));
    s.apply(&mut p, Command::TapeRecord);
    s.machine.hw.ppi.c = 0x10; // niveau bas seulement
    s.machine.run_frame();
    s.shutdown(&mut p);
    let img = cpc_formats::tzx::parse(&p.read("/rusty-cpc/tapes/k7.cdt").unwrap()).unwrap();
    assert_eq!((img.blocks.len(), img.pulses.len()), (1, 1), "bande remplacée depuis le début");
    assert!(!img.pulses[0].level);
    assert!(s.machine.hw.tape.is_recording(), "l'enregistrement continue après la sauvegarde");
}

/// Vérifie : INT-023 (CD-MNU-001, CD-MNU-006, CD-SES-011) — médias vierges depuis le menu F12, nom tapé au
/// clavier de l'hôte (Maj, espace, retour arrière), protection en écriture, platine en enregistrement
#[test]
fn int_023_new_media_from_menu() {
    use hypervisor::menu::PageId;
    use platform_api::InputEvent::{KeyDown, KeyUp};
    const LSHIFT: u8 = 0xE1;
    const BACKSPACE: u8 = 0x2A;
    const RIGHT: u8 = 0x4F;
    let (mut p, _) = platform();
    let mut s = Session::new(&mut p, Config::default()).unwrap();

    // Médias -> Lecteur A -> Nouvelle disquette... : « disque001 » proposé, remplacé par « Jeu 2 »
    p.keys(&[F12, DOWN, ENTER, ENTER, DOWN, ENTER]);
    p.keys(&[BACKSPACE; 9]);
    p.input.0.extend([KeyDown(LSHIFT), KeyDown(0x0D), KeyUp(0x0D), KeyUp(LSHIFT)]); // J
    p.keys(&[0x08, 0x18, 0x2C, 0x1F]); // e u espace 2
    frames(&mut s, &mut p, 1);
    assert_eq!(s.menu_page(), None, "dialogue ouvert");
    p.keys(&[ENTER, ENTER]); // vers « Créer », puis créer
    frames(&mut s, &mut p, 1);
    let d = Disk::parse(&p.read("/rusty-cpc/disks/Jeu 2.dsk").expect("disquette créée")).unwrap();
    assert_eq!(d.tracks[0][0].sectors[0].r & 0xF0, 0xC0, "format DATA par défaut");
    assert_eq!(s.config.disk_a.as_deref(), Some("sd:/rusty-cpc/disks/Jeu 2.dsk"));
    assert_eq!(s.menu_page(), Some(PageId::Drive(0)), "retour au lecteur");
    assert_eq!(s.message(), Some("Disque A : Jeu 2.dsk (DATA)"));

    // Protégée en écriture : oui
    p.keys(&[DOWN, DOWN, DOWN, RIGHT]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.fdc.disk(0).unwrap().write_protected);
    assert_eq!(s.message(), Some("Disque A protege en ecriture"));

    // Médias -> Platine -> Nouvelle cassette... (nom proposé), puis Platine : enregistrement
    p.keys(&[ESC, DOWN, DOWN, ENTER, DOWN, DOWN, DOWN, ENTER, ENTER, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(p.read("/rusty-cpc/tapes/cassette001.cdt").is_some(), "cassette créée");
    assert_eq!(s.config.tape.as_deref(), Some("sd:/rusty-cpc/tapes/cassette001.cdt"));
    assert_eq!(s.menu_page(), Some(PageId::Tape));
    p.keys(&[UP, UP, UP, RIGHT]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.tape.is_recording(), "bande vierge : arrêt -> enregistrement");
    p.keys(&[RIGHT]);
    frames(&mut s, &mut p, 1);
    assert!(!s.machine.hw.tape.is_recording() && !s.machine.hw.tape.is_playing(), "-> arrêt");
}

/// Vérifie : INT-024 (CD-PAD-004, CD-PAD-005, CD-KBD-006)
#[test]
fn int_024_gamepad_menu_and_swap() {
    let (mut p, _) = platform();
    p.input.2 = [Some("Manette USB".into()), None];
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    frames(&mut s, &mut p, 2);
    // un bouton : appuyé puis relâché
    let press = |p: &mut FakePlatform, bit: u16| {
        p.input.0.push_back(InputEvent::Joystick { pad: 0, state: bit });
        p.input.0.push_back(InputEvent::Joystick { pad: 0, state: 0 });
    };

    // Start ouvre le menu
    press(&mut p, PAD_MENU);
    frames(&mut s, &mut p, 1);
    assert!(s.is_paused(), "Start = F12");
    // Clavier (3e entrée), puis « Echanger les joysticks » (3 lignes plus bas), validé par A
    for _ in 0..3 {
        press(&mut p, PAD_DOWN);
    }
    press(&mut p, PAD_FIRE1);
    for _ in 0..3 {
        press(&mut p, PAD_DOWN);
    }
    press(&mut p, PAD_FIRE1);
    frames(&mut s, &mut p, 1);
    assert!(s.config.joy_swap, "échange choisi à la manette");
    let ini = String::from_utf8(p.read("/rusty-cpc/config.ini").unwrap()).unwrap();
    assert!(ini.contains("joystick_swap = on"), "{ini}");
    // Start ferme le menu
    press(&mut p, PAD_MENU);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());

    // manette 0 échangée : joystick 2 du CPC (ligne 6), matrice active à 0
    p.input.0.push_back(InputEvent::Joystick { pad: 0, state: PAD_UP });
    frames(&mut s, &mut p, 1);
    let kb = s.machine.hw.kb.0;
    assert_eq!((kb[6] & 1, kb[9] & 1), (0, 1), "haut sur la ligne 6 seulement");
    // Select : Espace (ligne 5, bit 7)
    p.input.0.push_back(InputEvent::Joystick { pad: 0, state: PAD_SELECT });
    frames(&mut s, &mut p, 1);
    assert_eq!(s.machine.hw.kb.0[5] & 0x80, 0, "Espace appuyée");
    p.input.0.push_back(InputEvent::Joystick { pad: 0, state: 0 });
    frames(&mut s, &mut p, 1);
    let kb = s.machine.hw.kb.0;
    assert_eq!((kb[5] & 0x80, kb[6] & 1), (0x80, 1), "tout relâché");
}

/// Vérifie : INT-026 (CD-I18N-003) — langue des menus : celle de l'hôte, sinon le choix de l'utilisateur
#[test]
fn int_026_interface_language() {
    use platform_api::InputEvent::{KeyDown, KeyUp};
    const LSHIFT: u8 = 0xE1;
    let banner = |p: &mut FakePlatform, cfg: Config| {
        let mut s = Session::new(p, cfg).unwrap();
        p.input.0.extend([KeyDown(LSHIFT), KeyDown(F12), KeyUp(F12), KeyUp(LSHIFT)]);
        frames(&mut s, p, 1);
        (s.banner().map(String::from), s.system_rom())
    };
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd")));
    p.input.3 = Some("es");
    let (b, rom) = banner(&mut p, Config::default());
    assert_eq!(b.as_deref(), Some("Sin Multiface (menu Maquina)"));
    assert_eq!(rom, "6128 ingles (v3)", "menus en espagnol, ROM selon le clavier");
    p.input.3 = Some("en-GB");
    assert_eq!(banner(&mut p, Config::default()).0.as_deref(), Some("No Multiface (Machine menu)"));
    // Hôte muet : clavier AZERTY -> français, sinon anglais
    p.input.3 = None;
    assert_eq!(banner(&mut p, Config::default()).0.as_deref(), Some("No Multiface (Machine menu)"));
    p.input.1 = Some("fr");
    assert_eq!(banner(&mut p, Config::default()).0.as_deref(), Some("Pas de Multiface (menu Machine)"));
    // Choix explicite : prioritaire
    let es = Config { ui_language: UiLanguage::Es, ..Config::default() };
    assert_eq!(banner(&mut p, es).0.as_deref(), Some("Sin Multiface (menu Maquina)"));
}

/// Vérifie : INT-027 (CD-MNU-007, CD-API-010) — ouvrir le dossier des médias depuis le menu Médias
#[test]
fn int_027_open_media_folder() {
    let (mut p, _) = platform();
    p.media = Some(("~/Documents/Rusty CPC".into(), true));
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    // Médias -> Ouvrir le dossier (après Lecteur A, Lecteur B, Platine, Snapshots)
    p.keys(&[F12, DOWN, ENTER, DOWN, DOWN, DOWN, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!((p.opened, s.message()), (1, Some("dossier des medias ouvert")));
    assert!(s.is_paused(), "le menu reste ouvert");
    // échec du gestionnaire de fichiers : message, rien d'autre
    p.media = Some(("~/Documents/Rusty CPC".into(), false));
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!((p.opened, s.message()), (2, Some("impossible d'ouvrir le dossier")));
}

/// Vérifie : INT-028 (CD-SES-014, CD-API-012) — une touche arrive au CPC à l'instant où elle a été pressée dans la trame ; le joystick
/// et les événements sans date, dès le début.
#[test]
fn int_025_dated_keys() {
    dated_keys(false);
}

/// Vérifie : CD-DBG-010 — de même avec un client de débogage connecté.
#[test]
fn dated_keys_with_debugger() {
    dated_keys(true);
}

fn dated_keys(debugger: bool) {
    use platform_api::{Clock, InputEvent::{KeyDown, KeyUp}};
    const FRAME: u64 = 19_968;
    let (mut p, _) = platform();
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    s.debugger = debugger.then(Default::default);
    let mut t = 1_000_000;
    let mut frame = |s: &mut Session, p: &mut FakePlatform| {
        t += FRAME;
        p.clock.sleep_until(t);
        frames(s, p, 1);
        t
    };
    for _ in 0..60 {
        frame(&mut s, &mut p);
    }
    // programme : chronomètre, en tours de boucle, l'arrivée d'Espace (ligne 5) après la VSYNC
    #[rustfmt::skip]
    let prog = [
        0xF3, 0x01, 0x0E, 0xF4, 0xED, 0x49,             // di ; port A = 14 (registre du clavier)
        0x01, 0xC0, 0xF6, 0xED, 0x49,                   // sélection du registre
        0x01, 0x00, 0xF6, 0xED, 0x49,
        0x01, 0x92, 0xF7, 0xED, 0x49,                   // port A en entrée
        0x01, 0x45, 0xF6, 0xED, 0x49,                   // lecture, ligne 5
        0x06, 0xF5, 0xED, 0x78, 0x1F, 0x38, 0xFB,       // VSYNC basse
        0x06, 0xF5, 0xED, 0x78, 0x1F, 0x30, 0xFB,       // front montant
        0x21, 0x00, 0x00,                               // ld hl,0
        0x06, 0xF4, 0xED, 0x78, 0xE6, 0x80, 0x28, 0x06, // Espace ? -> fin
        0x23, 0x7C, 0xFE, 0x30, 0x38, 0xF2,             // inc hl, boucle tant que h < &30
        0x22, 0x00, 0x90, 0x18, 0xFE,                   // ld (&9000),hl ; jr $
    ];
    let mut measure = |ev: InputEvent, after: Option<u64>| {
        s.machine.hw.mem.ram_mut()[0x8000..0x8000 + prog.len()].copy_from_slice(&prog);
        s.machine.hw.mem.ram_mut()[0x9001] = 0xFF;
        s.machine.cpu.pc = 0x8000;
        s.machine.cpu.halted = false;
        let t = frame(&mut s, &mut p);
        match after {
            Some(a) => p.input.4.push_back((ev, t + a)),
            None => p.input.0.push_back(ev),
        }
        for _ in 0..30 {
            frame(&mut s, &mut p);
        }
        let ram = s.machine.hw.mem.ram_mut();
        let n = u16::from_le_bytes([ram[0x9000], ram[0x9001]]);
        if let KeyDown(h) = ev {
            p.input.0.push_back(KeyUp(h));
        }
        frame(&mut s, &mut p);
        frame(&mut s, &mut p);
        n
    };
    let space = KeyDown(0x2C);
    let now = measure(space, None);
    let (early, mid, late) = (measure(space, Some(2_000)), measure(space, Some(9_000)), measure(space, Some(16_000)));
    assert!(now < early && early < mid && mid < late, "{now} {early} {mid} {late}");
    let (d1, d2) = ((mid - early) as i32, (late - mid) as i32);
    assert!(d1 > 100 && (d1 - d2).abs() <= 3, "7 ms d'écart à chaque fois : {d1} et {d2} tours");
}

/// Vérifie : INT-036 (CD-MNU-002) — défilement du navigateur par maintien d'une touche ou de la croix
#[test]
fn int_036_held_keys_scroll_browser() {
    use hypervisor::menu::PageId;
    use platform_api::InputEvent::{Joystick, KeyDown, KeyUp};
    let blank = Disk::blank(BlankFormat::Data).to_edsk();
    let start = || {
        let fs = (0..100).fold(MemFs::new("sd"), |f, i| f.with(&format!("/rusty-cpc/disks/d{i:02}.dsk"), &blank));
        let mut p = FakePlatform::new(Box::new(fs));
        let mut s = Session::new(&mut p, Config::default()).unwrap();
        // Médias -> Lecteur A -> Insérer..., puis le premier fichier (après la nouvelle disquette et « .. »)
        p.keys(&[F12, DOWN, ENTER, ENTER, ENTER, DOWN, DOWN]);
        run(&mut s, &mut p, 1);
        (s, p)
    };
    /// Trames de 20 ms.
    fn run(s: &mut Session, p: &mut FakePlatform, n: usize) {
        for _ in 0..n {
            let t = p.clock.micros() + 20_000;
            p.clock.sleep_until(t);
            frames(s, p, 1);
        }
    }
    // maintient `down` pendant `n` trames après celle de l'appui, relâche, attend 1 s ; numéro du fichier choisi
    let hold = |before: &[u8], down: InputEvent, up: InputEvent, n: usize| {
        let (mut s, mut p) = start();
        p.keys(before);
        p.input.0.push_back(down);
        run(&mut s, &mut p, 1 + n);
        p.input.0.push_back(up);
        run(&mut s, &mut p, 50);
        p.keys(&[ENTER]);
        run(&mut s, &mut p, 1);
        let path = s.config.disk_a.clone().expect("disquette insérée");
        path.strip_prefix("sd:/rusty-cpc/disks/d").and_then(|f| f.strip_suffix(".dsk")).unwrap().parse::<u32>().unwrap()
    };
    let (down, up) = (KeyDown(DOWN), KeyUp(DOWN));
    assert_eq!(hold(&[], down, up, 19), 1, "moins de 400 ms : un seul pas");
    assert_eq!(hold(&[], down, up, 20), 2, "400 ms : première répétition");
    assert_eq!(hold(&[], down, up, 20 + 50), 27, "puis 25 lignes par seconde");
    assert_eq!(hold(&[], down, up, 500), 99, "arrêt à la fin, sans boucler");
    assert_eq!(hold(&[PAGE_DOWN], KeyDown(UP), KeyUp(UP), 20 + 8), 14, "vers le haut");
    assert_eq!(hold(&[], KeyDown(PAGE_DOWN), KeyUp(PAGE_DOWN), 0), 20, "une page");
    assert_eq!(hold(&[], KeyDown(PAGE_DOWN), KeyUp(PAGE_DOWN), 20 + 6), 60, "une page toutes les 120 ms");
    let pad = |state| Joystick { pad: 0, state };
    assert_eq!(hold(&[], pad(PAD_DOWN), pad(0), 20 + 50), 27, "croix de la manette");

    // Un ralentissement ne se rattrape pas : un seul pas pour 2 s sans trame
    let (mut s, mut p) = start();
    p.input.0.push_back(down);
    run(&mut s, &mut p, 1);
    let t = p.clock.micros() + 2_000_000;
    p.clock.sleep_until(t);
    frames(&mut s, &mut p, 1);
    p.input.0.push_back(up);
    p.keys(&[ENTER]);
    run(&mut s, &mut p, 1);
    assert_eq!(s.config.disk_a.as_deref(), Some("sd:/rusty-cpc/disks/d02.dsk"));

    // Entrée maintenue : une seule action (le menu principal s'ouvre sur Médias, sans aller plus loin)
    let (mut s, mut p) = start();
    p.keys(&[F12, F12, DOWN]);
    p.input.0.push_back(KeyDown(ENTER));
    run(&mut s, &mut p, 100);
    assert_eq!(s.menu_page(), Some(PageId::Media));

    // F12 pendant un maintien : rien ne défile à la réouverture (Entrée reprend, 1re ligne)
    let (mut s, mut p) = start();
    p.input.0.push_back(down);
    run(&mut s, &mut p, 1);
    p.keys(&[F12, F12]);
    run(&mut s, &mut p, 100);
    assert!(s.is_paused());
    p.keys(&[ENTER]);
    run(&mut s, &mut p, 1);
    assert!(!s.is_paused(), "toujours sur Reprendre");
}

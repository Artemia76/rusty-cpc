//! Tests d'intégration de l'hyperviseur (INT-009, INT-010) : session, menus, machine et plate-forme
//! factice, avec une ROM synthétique (aucun fichier de media/ n'est nécessaire).

mod common;

use common::*;
use cpc_core::machine::Model;
use cpc_formats::dsk::{BlankFormat, Disk};
use cpc_formats::sna::SnaState;
use hypervisor::config::{Config, Layout, CONFIG_PATH};
use hypervisor::session::{Action, Session};
use hypervisor::vfs::MemFs;
use platform_api::InputEvent;

/// ROM OS + BASIC de 32 Ko qui boucle sur place (`JR $`).
fn rom() -> Vec<u8> {
    let mut r = vec![0u8; 0x8000];
    r[..2].copy_from_slice(&[0x18, 0xFE]);
    r
}

fn platform() -> (FakePlatform, Vec<u8>) {
    let disk = Disk::blank(BlankFormat::Data).to_edsk();
    let fs = MemFs::new("sd").with("/cpcrpi/roms/cpc6128.rom", &rom()).with("/cpcrpi/disks/test.dsk", &disk);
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

    // Médias -> Disque A -> test.dsk
    p.keys(&[DOWN, DOWN, ENTER, ENTER, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.fdc.disk(0).is_some(), "disque inséré");
    assert_eq!(s.config.disk_a.as_deref(), Some("sd:/cpcrpi/disks/test.dsk"));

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
    p.keys(&[F12, DOWN, DOWN, ENTER, DOWN, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(s.machine.hw.fdc.disk(0).is_none());
    assert_eq!(s.config.disk_a, None);
    let written = p.read("/cpcrpi/disks/test.dsk").unwrap();
    assert_ne!(written, original, "disque réécrit");
    assert_eq!(Disk::parse(&written).unwrap().tracks[0][0].sectors[0].data[0], 0xE5 ^ 0xFF);

    // Sauver un snapshot (Médias, entrée 9)
    p.keys(&[DOWN; 8]);
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    let sna = p.read("/cpcrpi/snapshots/snap000.sna").expect("snapshot écrit");
    assert_eq!(SnaState::parse(&sna).unwrap().cpc_type, 2);
    assert_eq!(s.message(), Some("snapshot : snap000.sna"));
    p.keys(&[ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(p.read("/cpcrpi/snapshots/snap001.sna").is_some(), "premier numéro libre");

    // Média manquant (machine en marche) : message et menu ouvert sur l'accueil
    p.keys(&[F12]);
    frames(&mut s, &mut p, 1);
    assert!(!s.is_paused());
    s.apply(&mut p, hypervisor::menu::Command::InsertTape("sd:/cpcrpi/tapes/absent.cdt".into()));
    assert!(s.is_paused());
    assert!(s.message().unwrap().contains("absent.cdt"));

    // Système -> Quitter
    p.keys(&[UP, ENTER, DOWN]);
    p.input.0.push_back(InputEvent::KeyDown(ENTER));
    assert_eq!(s.frame(&mut p), Action::Quit);

    // Fermeture de la fenêtre
    p.input.0.push_back(InputEvent::Quit);
    assert_eq!(s.frame(&mut p), Action::Quit);

    // ROM absente : erreur rendue à l'hôte
    let mut empty = FakePlatform::new(Box::new(MemFs::new("sd")));
    let e = Session::new(&mut empty, Config::default()).err().unwrap();
    assert!(e.contains("cpc6128.rom"), "{e}");
}

/// Vérifie : INT-010 (CD-CFG-002)
#[test]
fn int_010_config_saved_and_reloaded() {
    let (mut p, _) = platform();
    assert_eq!(Session::load_config(&mut p), Config::default(), "absente : valeurs par défaut");
    let mut s = Session::new(&mut p, Config::default()).unwrap();
    // Clavier -> Agencement : auto -> us -> uk -> fr ; Machine -> Modèle : 6128 -> 464+
    p.keys(&[F12, DOWN, DOWN, DOWN, ENTER, ENTER, ENTER, ENTER, ESC, UP, UP, ENTER, ENTER, ESC]);
    // Système -> Sauver la configuration
    p.keys(&[UP, UP, ENTER, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!(s.message(), Some("configuration sauvee"));
    assert_eq!(s.machine.model, Model::Cpc6128, "le modèle change à la mise sous tension");
    let saved = String::from_utf8(p.read("/cpcrpi/config.ini").unwrap()).unwrap();
    assert!(saved.contains("layout = fr") && saved.contains("model = 464+"), "{saved}");
    let c = Session::load_config(&mut p);
    assert_eq!((c.layout, c.model), (Layout::Fr, Model::Cpc464Plus));
    assert_eq!(CONFIG_PATH, "sd:/cpcrpi/config.ini");
}

//! Test système du rendu vidéo (SYS-VID-001) avec la démo Batman Forever de `media/`, ignoré si elle
//! est absente. Long : `cargo test --release -p cpc-core --test system_video -- --ignored`.
//! Vérifie : SP-TIM-005.

mod common;

use common::{media_file, new_machine};
use cpc_core::keys::{char_to_key, SHIFT};
use cpc_core::machine::{Machine, Model, FB_H, FB_W};
use cpc_formats::dsk::Disk;
use cpc_formats::zip::Zip;

fn press(m: &mut Machine, c: char) {
    let (l, b, sh) = char_to_key(c).unwrap();
    if sh {
        m.key(SHIFT.0, SHIFT.1, true);
    }
    m.key(l, b, true);
    for _ in 0..3 {
        m.run_frame();
    }
    m.key(l, b, false);
    m.key(SHIFT.0, SHIFT.1, false);
    for _ in 0..3 {
        m.run_frame();
    }
}

/// Décalage horizontal (pixels) qui aligne le mieux les lignes impaires sur les lignes paires.
fn even_odd_shift(fb: &[u32]) -> i32 {
    let luma = |c: u32| ((c >> 16 & 0xFF) + (c >> 8 & 0xFF) + (c & 0xFF)) as i64;
    (-20..=20)
        .min_by_key(|&s: &i32| {
            let mut t = 0i64;
            for y in (20..FB_H - 21).step_by(2) {
                for x in (64..FB_W - 64).step_by(3) {
                    let a = fb[y * FB_W + x];
                    let b = fb[(y + 1) * FB_W + (x as i32 + s) as usize];
                    t += (luma(a) - luma(b)).abs();
                }
            }
            t
        })
        .unwrap()
}

/// SYS-VID-001 — Mode R (« H Interlaced Screen ») : lignes voisines décalées d'une fraction de
/// caractère, en sens inverse d'une trame à l'autre.
#[test]
#[ignore = "long (~1 min en release)"]
fn sys_vid_001_batman_forever_mode_r() {
    let Some(zip) = media_file("disks", "Batman Forever (2011-03)(Batman Group)[one disk version].zip") else { return };
    let Some(mut m) = new_machine(Model::Cpc6128) else { return };
    let z = Zip::parse(&zip).unwrap();
    m.insert_disk(0, Disk::parse(&z.extract(&z.entries[0]).unwrap()).unwrap());
    for _ in 0..150 {
        m.run_frame();
    }
    for c in "run\"disc\n".chars() {
        press(&mut m, c);
    }
    for _ in 0..600 {
        m.run_frame();
    }
    press(&mut m, ' '); // écran de démarrage : « press any key »
    // le passage en Mode R : R2 à &31/&32 et écran alterné (R12 &0C / &2C) d'une trame à l'autre
    let mut prev_r12 = 0;
    let mut found = None;
    for f in 0..32_000 {
        m.run_frame();
        let r = m.hw.crtc.regs;
        if f > 27_800 && (r[2] == 0x31 || r[2] == 0x32) && r[12] ^ prev_r12 == 0x20 && r[12] & 0xDF == 0x0C {
            found = Some(f);
            break;
        }
        prev_r12 = r[12];
    }
    let f = found.expect("passage en Mode R trouvé");
    for _ in 0..50 {
        m.run_frame(); // milieu du passage
    }
    let a = even_odd_shift(&m.hw.fb);
    m.run_frame();
    let b = even_odd_shift(&m.hw.fb);
    assert!(a.abs() <= 2 && b.abs() <= 2, "lignes voisines alignées à 2 pixels près (trame {f}) : {a}, {b}");
    assert!(a != 0 && a == -b, "entrelacement horizontal : décalages opposés d'une trame à l'autre : {a}, {b}");
}

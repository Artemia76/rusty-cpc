//! Tests système du rendu vidéo avec des démos de `media/` (SYS-VID-001 : Batman Forever,
//! SYS-VID-003 et 004 : Amiga Demo 4), ignorés si elles sont absentes. Long : `cargo test --release -p cpc-core --test system_video -- --ignored`.
//! Vérifie : SP-TIM-005.

mod common;

use common::{boot, media_file, new_machine, type_text};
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

/// Amiga Demo 4 sur 6128, lancée en couleur ; renvoie la machine juste après l'appui sur Espace.
fn start_amiga_demo_4() -> Option<Machine> {
    let dsk = media_file("disks", "Amiga Demo 4 (UK) (1990) [DEMO].dsk")?;
    let mut m = boot(Model::Cpc6128)?;
    m.insert_disk(0, Disk::parse(&dsk).unwrap());
    type_text(&mut m, "run\"amigadem\n");
    wait(&mut m, 16);
    type_text(&mut m, " "); // écran de présentation
    wait(&mut m, 32);
    type_text(&mut m, "c"); // moniteur couleur
    wait(&mut m, 12);
    // décalage d'une demi-trame : la démo teste le niveau de la VSYNC et démarre de travers,
    // même sur une vraie machine, si ce test tombe pendant la VSYNC
    let half = m.hw.us + 9_984;
    while m.hw.us < half {
        m.step();
    }
    m.key(5, 7, true); // Espace
    for _ in 0..200_000 {
        m.step();
    }
    m.key(5, 7, false);
    Some(m)
}

fn wait(m: &mut Machine, s: u32) {
    (0..s * 50).for_each(|_| m.run_frame());
}

/// SYS-VID-003 — Amiga Demo 4 : R6 est relevé pendant la VSYNC, en pleine trame CRTC ; l'affichage
/// reste coupé jusqu'à la trame suivante, la barre de raster du haut occupe toute la largeur.
#[test]
#[ignore = "disque de démo non versionné"]
fn sys_vid_003_amiga_demo_4_display_end() {
    let Some(mut m) = start_amiga_demo_4() else { return };
    wait(&mut m, 24);
    assert_eq!(m.hw.crtc.regs[6], 0x0A, "démo lancée, R6 = &0A à la VSYNC");
    for y in 3..12 {
        let row = &m.hw.fb[y * FB_W..(y + 1) * FB_W];
        // une couleur par ligne, au plus un changement (écriture de l'encre en cours de ligne)
        let changes = row.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(changes <= 1, "ligne {y} : {changes} changements de couleur, bordure attendue");
    }
}

/// SYS-VID-004 — Amiga Demo 4 : sous l'image, le damier dessiné en mémoire vidéo (mode 0, puis
/// mode 2 décalé d'un pixel par l'auteur) et celui fait en changeant l'encre 0 toutes les 4 µs
/// se raccordent : sur chaque ligne, les carrés commencent au même endroit (CD-GA-005, 011, 012).
#[test]
#[ignore = "disque de démo non versionné"]
fn sys_vid_004_amiga_demo_4_checkerboard() {
    let Some(mut m) = start_amiga_demo_4() else { return };
    wait(&mut m, 1); // avant l'arrivée du texte défilant
    // lignes 178-183 : mémoire vidéo (2 en mode 0, 4 en mode 2) ; 184-189 : encre 0
    for y in 178..190 {
        let row = &m.hw.fb[y * FB_W..(y + 1) * FB_W];
        let edges: Vec<usize> = (17..700).filter(|&x| row[x] != row[x - 1]).collect();
        assert!(!edges.is_empty(), "ligne {y} : pas de damier");
        assert!(edges.iter().all(|x| (x - 72) % 64 == 0), "ligne {y} : carrés décalés {edges:?}");
    }
}

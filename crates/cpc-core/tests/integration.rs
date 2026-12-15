//! Tests d'intégration (niveau AR du cycle en V) : INT-001 à INT-008.
//! Programmes Z80 écrits à la main, sans ROM Amstrad.

use cpc_core::machine::{Machine, Model, Roms, FB_W};
use cpc_core::z80::Bus;

const BLOCK: usize = 0x4000;

/// ROM de 32 Ko : `low` au début de la ROM basse, ROM haute remplie de 0xB0.
fn roms_with(low: &[(usize, &[u8])]) -> Vec<u8> {
    let mut r = vec![0u8; 2 * BLOCK];
    for (at, code) in low {
        r[*at..*at + code.len()].copy_from_slice(code);
    }
    r[BLOCK..].fill(0xB0);
    r
}

fn machine(model: Model, os: &[u8]) -> Machine {
    Machine::new(model, &Roms { os_basic: os, amsdos: None, cartridge: None }, 44_100)
}

fn run_until_halt(m: &mut Machine, max: usize) {
    for _ in 0..max {
        if m.cpu.halted {
            return;
        }
        m.step();
    }
    panic!("pas de HALT");
}

/// INT-001 — Vérifie : AR-MAC + AR-Z80 + AR-MEM (CD-MAC-002, CD-MEM-003)
#[test]
fn int001_rom_ram_banking_through_cpu() {
    let os = roms_with(&[(0, &[0xC3, 0x00, 0x40])]); // JP &4000
    let mut m = machine(Model::Cpc464, &os);
    let prog: &[u8] = &[
        0x3E, 0x55, // LD A,&55
        0x32, 0x00, 0x00, // LD (&0000),A   -> RAM sous la ROM
        0x01, 0x84, 0x7F, // LD BC,&7F84    -> ROM basse désactivée
        0xED, 0x49, // OUT (C),C
        0x3A, 0x00, 0x00, // LD A,(&0000)   -> lu en RAM
        0x32, 0x00, 0x80, // LD (&8000),A
        0x3A, 0x00, 0xC0, // LD A,(&C000)   -> ROM haute (BASIC)
        0x32, 0x01, 0x80, // LD (&8001),A
        0x76, // HALT
    ];
    for (i, b) in prog.iter().enumerate() {
        m.hw.mem.write(0x4000 + i as u16, *b);
    }
    run_until_halt(&mut m, 100);
    assert_eq!(m.hw.mem.read(0x8000), 0x55);
    assert_eq!(m.hw.mem.read(0x8001), 0xB0);
    assert!(!m.hw.ga.lower_rom);
}

/// INT-002 — Vérifie : AR-MAC + AR-GA + AR-CRTC (CD-MAC-003, 006, 007 ; SP-TIM-001, SP-TIM-003)
#[test]
fn int002_frame_length_and_six_interrupts() {
    let os = roms_with(&[
        // 0000 : LD HL,&8000 ; IM 1 ; EI ; boucle : HALT ; JR boucle
        (0x00, &[0x21, 0x00, 0x80, 0xED, 0x56, 0xFB, 0x76, 0x18, 0xFD]),
        // 0038 : INC (HL) ; EI ; RET
        (0x38, &[0x34, 0xFB, 0xC9]),
    ]);
    let mut m = machine(Model::Cpc6128, &os);
    m.run_frame();
    m.run_frame();
    let (us0, n0) = (m.hw.us, m.hw.mem.read(0x8000));
    m.run_frame();
    let (us1, n1) = (m.hw.us, m.hw.mem.read(0x8000));
    let frame = us1 - us0;
    assert!((19_966..=19_970).contains(&frame), "trame de {frame} µs");
    assert_eq!(n1.wrapping_sub(n0), 6, "6 interruptions par trame");
}

/// INT-003 — Vérifie : AR-MAC + AR-PPI + AR-PSG (CD-MAC-009, CD-PSG-002 ; SP-INP-001)
#[test]
fn int003_keyboard_read_through_ppi_and_psg() {
    let os = roms_with(&[(
        0,
        &[
            0x01, 0x82, 0xF7, 0xED, 0x49, // PPI : A sortie
            0x01, 0x0E, 0xF4, 0xED, 0x49, // port A = 14
            0x01, 0xC0, 0xF6, 0xED, 0x49, // sélection de registre
            0x01, 0x00, 0xF6, 0xED, 0x49, // inactif
            0x01, 0x92, 0xF7, 0xED, 0x49, // PPI : A entrée
            0x01, 0x48, 0xF6, 0xED, 0x49, // lecture PSG, ligne 8
            0x06, 0xF4, 0xED, 0x78, // IN A,(C)
            0x32, 0x00, 0x80, // LD (&8000),A
            0x76, // HALT
        ],
    )]);
    let mut m = machine(Model::Cpc464, &os);
    m.key(8, 2, true); // Esc
    run_until_halt(&mut m, 100);
    assert_eq!(m.hw.mem.read(0x8000), 0xFB);
}

/// INT-004 — Vérifie : AR-MAC + AR-GA, datation des E/S (CD-MAC-003, CD-Z80-011, CD-GA-011 ;
/// SP-TIM-004) : la couleur change au milieu du caractère du changement. CPC et Plus.
#[test]
fn int004_palette_change_mid_line_is_char_accurate() {
    let os = roms_with(&[(0, &[0x18, 0xFE])]);
    for plus in [false, true] {
        int004_on(if plus { plus_machine() } else { machine(Model::Cpc464, &os) });
    }
}

fn int004_on(mut m: Machine) {
    m.hw.ga.ink[16] = 20; // bordure noire
    m.run_frame();
    m.run_frame();
    // Ligne visible 10 (bordure haute), 20e caractère visible.
    let (y, x_char) = (10u32, 20u32);
    m.hw.io_write(0x7F10, 0x10, m.hw.us * 4); // sélection de la bordure
    while m.hw.beam() != (14 + x_char, 32 + y) {
        m.hw.catch_up((m.hw.us + 1) * 4);
    }
    let t = m.hw.us * 4;
    m.hw.io_write(0x7F00, 0x40 | 11, t); // blanc brillant, daté à t
    m.hw.catch_up(t + 64 * 4 * 2);
    let row = &m.hw.fb[y as usize * FB_W..(y as usize + 1) * FB_W];
    let first_white = row.iter().position(|&p| p == 0xFFFFFF).expect("pas de blanc");
    assert_eq!(first_white, x_char as usize * 16 + 8, "changement au demi-caractère près");
}

/// INT-029 — Vérifie : AR-MAC + AR-GA, instant des interruptions (CD-GA-005) : le Gate Array compte
/// la HSYNC 2 µs avant sa fin, d'où l'interruption.
#[test]
fn int029_ga_interrupt_two_us_before_hsync_end() {
    let os = roms_with(&[(0, &[0x18, 0xFE])]); // interruptions masquées : la demande reste posée
    let mut m = machine(Model::Cpc6128, &os);
    let width = (m.hw.crtc.regs[3] & 0x0F) as u32;
    let mut since: Option<u32> = None;
    for _ in 0..30_000 {
        let (was, pending) = (m.hw.crtc.output().hsync, m.hw.ga.int_pending());
        m.hw.catch_up((m.hw.us + 1) * 4);
        if m.hw.crtc.output().hsync && !was {
            since = Some(0);
        } else if let Some(s) = since.as_mut() {
            *s += 1;
        }
        if !pending && m.hw.ga.int_pending() {
            assert_eq!(since, Some(width - 2), "interruption {width} - 2 µs après le début de HSYNC");
            return;
        }
    }
    panic!("pas d'interruption");
}

/// INT-030 — Vérifie : AR-MAC + AR-GA, sortie des pixels (CD-GA-012) : en mode 2, les pixels sortent
/// un pixel plus tôt qu'en mode 0 ; le bord gauche de la zone affichée ne bouge pas. CPC et Plus.
#[test]
fn int030_mode2_pixels_one_pixel_early() {
    let os = roms_with(&[(0, &[0x18, 0xFE])]);
    // octets 0-1 pleins, octet 4 : seul son bit 7 ; renvoie (début du blanc, sa fin, blanc suivant)
    let render = |plus: bool, mode: u8| {
        let mut m = if plus { plus_machine() } else { machine(Model::Cpc6128, &os) };
        for a in 0xC000..=0xFFFFu16 {
            m.hw.mem.write(a, 0);
        }
        for a in [0xC000u16, 0xC001] {
            m.hw.mem.write(a, 0xFF);
        }
        m.hw.mem.write(0xC004, 0x80);
        let t = m.hw.us * 4;
        for (pen, colour) in [(0u8, 20u8), (1, 11), (15, 11), (16, 4)] {
            m.hw.io_write(0x7F00, pen, t);
            m.hw.io_write(0x7F00, 0x40 | colour, t);
        }
        m.hw.io_write(0x7F00, 0x8C | mode, t);
        m.run_frame();
        m.run_frame();
        let white = 0xFFFFFFu32;
        let y = (0..280).find(|&y| m.hw.fb[y * FB_W..(y + 1) * FB_W].contains(&white)).expect("pas de blanc");
        let row = &m.hw.fb[y * FB_W..(y + 1) * FB_W];
        let start = row.iter().position(|&p| p == white).unwrap();
        let end = start + row[start..].iter().position(|&p| p != white).unwrap();
        let next = end + row[end..].iter().position(|&p| p == white).unwrap();
        (start, end, next)
    };
    for plus in [false, true] {
        let (s0, e0, n0) = render(plus, 0);
        let (s2, e2, n2) = render(plus, 2);
        assert_eq!(s2, s0, "bord gauche identique (Plus : {plus})");
        assert_eq!((e0 - s0, n0 - s0), (16, 32), "mode 0 : octets 0-1 sur 16 pixels, octet 4 au pixel 32 (Plus : {plus})");
        assert_eq!((e2 - s2, n2 - s2), (15, 31), "mode 2 : un pixel plus tôt, le premier caché (Plus : {plus})");
    }
}

fn load(m: &mut Machine, at: u16, code: &[u8]) {
    for (i, b) in code.iter().enumerate() {
        m.hw.mem.write(at + i as u16, *b);
    }
}

/// INT-005 — Vérifie : AR-MAC + AR-PPI + cassette (CD-TAP-001, CD-TAP-003)
#[test]
fn int005_tape_pulse_seen_on_ppi_port_b() {
    use cpc_formats::tzx::{Pulse, TapeImage, MS};
    let os = roms_with(&[(0, &[0xC3, 0x00, 0x40])]);
    let mut m = machine(Model::Cpc464, &os);
    m.insert_tape(TapeImage {
        pulses: vec![
            Pulse { t: MS, level: false, stop: false },
            Pulse { t: MS, level: true, stop: false },
        ],
        blocks: vec![0],
    });
    load(&mut m, 0x4000, &[
        0x01, 0x82, 0xF7, 0xED, 0x49, // PPI : A sortie, B entrée, C sortie
        0x01, 0x10, 0xF6, 0xED, 0x49, // port C bit 4 : moteur
        0x06, 0xF5, // LD B,&F5
        0xED, 0x78, 0xF2, 0x0C, 0x40, // boucle : IN A,(C) / JP P,boucle
        0x32, 0x00, 0x80, 0x76, // LD (&8000),A / HALT
    ]);
    run_until_halt(&mut m, 10_000);
    assert_eq!(m.hw.mem.read(0x8000) & 0x80, 0x80);
    // front montant 1 ms après la mise en marche du moteur (vers 8 µs)
    assert!((1000..1030).contains(&m.hw.us), "front vu à {} µs", m.hw.us);
}

/// INT-006 — Vérifie : AR-MAC + AR-FDC, ports &FA7E/&FB7E/&FB7F (CD-MAC-012, CD-FDC-001, CD-FDC-004)
#[test]
fn int006_read_data_through_fdc_ports() {
    use cpc_formats::dsk::{BlankFormat, Disk};
    let os = roms_with(&[(0, &[0xC3, 0x00, 0x40])]);
    let mut m = machine(Model::Cpc664, &os);
    let mut disk = Disk::blank(BlankFormat::Data);
    for s in disk.tracks[0][0].sectors.iter_mut() {
        let r = s.r;
        s.data.iter_mut().enumerate().for_each(|(i, b)| *b = r ^ i as u8);
    }
    m.insert_disk(0, disk);
    load(&mut m, 0x4100, &[0x46, 0x00, 0, 0, 0xC1, 2, 0xC2, 0x2A, 0xFF]);
    load(&mut m, 0x4000, &[
        0x01, 0x7E, 0xFA, 0x3E, 0x01, 0xED, 0x79, // moteur en marche
        0x21, 0x00, 0x41, 0x16, 0x09, // HL = commande, D = 9 octets
        0x01, 0x7E, 0xFB, // 400C envoi : LD BC,&FB7E
        0xED, 0x78, 0xF2, 0x0F, 0x40, // attente RQM
        0x0C, 0x7E, 0xED, 0x79, 0x23, 0x15, 0xC2, 0x0C, 0x40, // OUT (&FB7F) ; suivant
        0x21, 0x00, 0x80, // 401D HL = &8000
        0x01, 0x7E, 0xFB, // 4020
        0xED, 0x78, 0xF2, 0x23, 0x40, // attente RQM
        0xE6, 0x20, 0xCA, 0x35, 0x40, // fin d'exécution -> résultat
        0x0C, 0xED, 0x78, 0x77, 0x23, 0xC3, 0x20, 0x40, // octet de données
        0x21, 0x00, 0x90, // 4035 HL = &9000
        0x01, 0x7E, 0xFB, // 4038
        0xED, 0x78, 0xF2, 0x3B, 0x40, // attente RQM
        0xE6, 0x10, 0xCA, 0x4D, 0x40, // CB = 0 -> fin
        0x0C, 0xED, 0x78, 0x77, 0x23, 0xC3, 0x38, 0x40, // octet de résultat
        0x76, // 404D HALT
    ]);
    run_until_halt(&mut m, 100_000);
    assert!(m.hw.fdc.motor);
    for i in 0..512u16 {
        assert_eq!(m.hw.mem.read(0x8000 + i), 0xC1 ^ i as u8);
        assert_eq!(m.hw.mem.read(0x8200 + i), 0xC2 ^ i as u8);
    }
    let res: Vec<u8> = (0..8).map(|i| m.hw.mem.read(0x9000 + i)).collect();
    assert_eq!(res, vec![0x40, 0x80, 0, 1, 0, 1, 2, 0], "7 octets de résultat");
}

const UNLOCK: [u8; 17] =
    [0xFF, 0x00, 0xFF, 0x77, 0xB3, 0x51, 0xA8, 0xD4, 0x62, 0x39, 0x9C, 0x46, 0x2B, 0x15, 0x8A, 0xCD, 0xEE];

/// 464+ dont la cartouche saute en &8000 (programme en RAM).
fn plus_machine() -> Machine {
    use cpc_formats::cpr::Cartridge;
    let mut page0 = vec![0u8; BLOCK];
    page0[..3].copy_from_slice(&[0xC3, 0x00, 0x80]); // JP &8000
    let cart = Cartridge { pages: vec![page0, vec![0xC9; BLOCK]] };
    let mut m = Machine::new(Model::Cpc464Plus, &Roms { os_basic: &[], amsdos: None, cartridge: Some(&cart) }, 44_100);
    load(&mut m, 0x8000, &[0x18, 0xFE]); // JR $
    m
}

/// INT-007 — Vérifie : AR-MAC + AR-ASIC + AR-Z80 (CD-ASIC-001, 002, 006, 007, CD-PLS-002 ; SP-PLS-002, 004)
#[test]
fn int007_programmable_raster_interrupt_im2() {
    let mut m = plus_machine();
    load(&mut m, 0x8100, &UNLOCK);
    load(&mut m, 0x8000, &[
        0xF3, // DI
        0x31, 0x00, 0xC0, // LD SP,&C000
        0x21, 0x00, 0x81, 0x01, 0x00, 0xBC, 0x16, 0x11, // HL = séquence, BC = &BC00, D = 17
        0x7E, 0xED, 0x79, 0x23, 0x15, 0x20, 0xF9, // boucle : OUT (C),(HL)
        0x01, 0xB8, 0x7F, 0xED, 0x49, // RMR2 = &B8 : registres ASIC en &4000
        0x3E, 100, 0x32, 0x00, 0x68, // PRI = 100
        0x3E, 0x50, 0x32, 0x05, 0x68, // IVR = &50
        0x21, 0x40, 0x80, 0x22, 0x56, 0x90, // table IM2 : (&9056) = &8040
        0x3E, 0x90, 0xED, 0x47, 0xED, 0x5E, 0xFB, // I = &90, IM 2, EI
        0x18, 0xFE, // JR $
    ]);
    load(&mut m, 0x8040, &[
        0xF5, 0x3A, 0x00, 0xA0, 0x3C, 0x32, 0x00, 0xA0, 0xF1, // compteur en &A000
        0xFB, 0xED, 0x4D, // EI, RETI
    ]);
    let count = |m: &Machine| m.hw.mem.read(0xA000);
    for _ in 0..3 {
        m.run_frame();
    }
    assert!(m.hw.asic.unlocked, "ASIC déverrouillé par le programme");
    let c0 = count(&m);
    m.run_frame();
    m.run_frame();
    assert_eq!(count(&m).wrapping_sub(c0), 2, "une interruption raster par trame");
    // position du faisceau à l'interruption : ligne 100 de l'affichage (72 lignes après la VSYNC)
    let before = count(&m);
    let mut line = None;
    for _ in 0..30_000 {
        m.step();
        if count(&m) != before {
            line = Some(m.hw.beam().1);
            break;
        }
    }
    let line = line.expect("pas d'interruption");
    assert!((172..=174).contains(&line), "interruption à la ligne {line} après la VSYNC");
    // PRI = 0 : retour aux 6 interruptions du Gate Array
    m.hw.asic.write(0x2800, 0);
    m.run_frame();
    let c1 = count(&m);
    m.run_frame();
    m.run_frame();
    assert_eq!(count(&m).wrapping_sub(c1), 12);
}

/// INT-008 — Vérifie : AR-MAC + AR-ASIC + AR-CRTC (CD-ASIC-005, 009, 010, CD-PLS-003 ; SP-PLS-003)
#[test]
fn int008_plus_rendering_sprite_split_scroll() {
    let mut m = plus_machine();
    for v in UNLOCK {
        m.hw.io_write(0xBC00, v, 0);
    }
    m.hw.io_write(0x7F00, 0xB8, 0);
    let w = |m: &mut Machine, a: u16, v: u8| m.hw.mem_write(a, v);
    // palette : pen 0 noir, pen 3 rouge, bordure bleue, couleur de sprite 1 blanche
    for (a, v) in [(0x6400, 0x00), (0x6401, 0), (0x6406, 0xF0), (0x6407, 0), (0x6420, 0x0F), (0x6421, 0),
        (0x6422, 0xFF), (0x6423, 0x0F)] {
        w(&mut m, a, v);
    }
    // sprite 0 : 16 × 16 pixels de couleur 1, zoom ×2, en (32, 8)
    for i in 0..256u16 {
        w(&mut m, 0x4000 + i, 1);
    }
    for (i, v) in [32u8, 0, 8, 0, 0b1010].iter().enumerate() {
        w(&mut m, 0x6000 + i as u16, *v);
    }
    // écran en &C000 à 0 (pen 0) ; bloc &4000 à &FF (pen 3), écrit en RAM directement
    for a in 0..0x4000u16 {
        m.hw.mem.write(0xC000 + a, 0);
        m.hw.mem.write(0x4000 + a, 0xFF);
    }
    // partage d'écran à la ligne 50 vers MA &1000 (adresse &4000)
    w(&mut m, 0x6801, 50);
    w(&mut m, 0x6802, 0x10);
    w(&mut m, 0x6803, 0x00);
    m.run_frame();
    m.run_frame();
    let (blue, black, red, white) = (0x0000FF, 0x000000, 0xFF0000, 0xFFFFFF);
    let px = |m: &Machine, x: usize, y: usize| m.hw.fb[y * FB_W + x];
    let (ox, oy) = (0..FB_W * 280)
        .find(|&i| m.hw.fb[i] == black)
        .map(|i| (i % FB_W, i / FB_W))
        .expect("zone affichée");
    assert_eq!(px(&m, ox, oy + 7), black);
    assert_eq!(px(&m, ox + 32, oy + 8), white, "coin du sprite");
    assert_eq!(px(&m, ox + 31, oy + 8), black);
    assert_eq!(px(&m, ox + 63, oy + 39), white, "zoom ×2 : 32 × 32 pixels");
    assert_eq!((px(&m, ox + 64, oy + 8), px(&m, ox + 32, oy + 40)), (black, black));
    assert_eq!(px(&m, ox + 200, oy + 50), black, "ligne 50 : avant le partage");
    assert_eq!(px(&m, ox + 200, oy + 51), red, "ligne 51 : zone partagée");
    assert_eq!(px(&m, ox - 1, oy + 100), blue, "bordure intacte");
    // défilement fin : 4 pixels de retard
    w(&mut m, 0x6804, 4);
    m.run_frame();
    m.run_frame();
    assert_eq!(&m.hw.fb[(oy + 60) * FB_W + ox..(oy + 60) * FB_W + ox + 5], &[blue, blue, blue, blue, red]);
    assert_eq!(px(&m, ox + 32, oy + 8), white, "les sprites ne défilent pas");
    // bit 7 : le premier caractère devient bordure
    w(&mut m, 0x6804, 0x84);
    m.run_frame();
    assert_eq!(px(&m, ox + 15, oy + 60), blue);
    assert_eq!(px(&m, ox + 16, oy + 60), red);
}

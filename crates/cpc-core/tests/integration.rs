//! Tests d'intégration (niveau AR du cycle en V) : INT-001 à INT-006.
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

/// INT-004 — Vérifie : AR-MAC + AR-GA, datation des E/S (CD-MAC-003, CD-Z80-011 ; SP-TIM-004)
#[test]
fn int004_palette_change_mid_line_is_char_accurate() {
    let os = roms_with(&[(0, &[0x18, 0xFE])]);
    let mut m = machine(Model::Cpc464, &os);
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
    assert_eq!(first_white, x_char as usize * 16, "changement au caractère près");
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

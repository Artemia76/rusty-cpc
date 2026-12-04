//! Tests d'intégration (niveau AR du cycle en V) : INT-001 à INT-004.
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
    Machine::new(model, &Roms { os_basic: os, amsdos: None }, 44_100)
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

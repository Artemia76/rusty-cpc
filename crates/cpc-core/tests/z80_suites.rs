//! Suites de validation du Z80 : zexdoc/zexall (CP/M) et z80test de Patrik Rak (ZX Spectrum).
//! Niveau système du cycle en V. Vérifie : CD-Z80-001 à 005, recette REC-EMU-003 (EX-EMU-003).
//! Les binaires ne sont pas versionnés : les placer dans `tests/roms/` à la racine du dépôt.
//! Lancement : `cargo test --release -p cpc-core --test z80_suites -- --ignored --nocapture`

use cpc_core::z80::{Bus, Z80};
use std::path::PathBuf;

fn rom(name: &str) -> Option<Vec<u8>> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/roms").join(name);
    match std::fs::read(&p) {
        Ok(d) => Some(d),
        Err(_) => {
            eprintln!("absent : {} (test ignoré)", p.display());
            None
        }
    }
}

struct Ram {
    m: Vec<u8>,
    in_fe: u8,
}
impl Bus for Ram {
    fn mem_read(&mut self, a: u16) -> u8 {
        self.m[a as usize]
    }
    fn mem_write(&mut self, a: u16, v: u8) {
        self.m[a as usize] = v;
    }
    fn io_read(&mut self, _p: u16, _t: u64) -> u8 {
        self.in_fe
    }
    fn io_write(&mut self, _p: u16, _v: u8, _t: u64) {}
}

/// Exécute un .COM CP/M avec un BDOS minimal (fonctions 2 et 9).
fn run_cpm(prog: &[u8]) -> String {
    let mut bus = Ram { m: vec![0; 0x10000], in_fe: 0xFF };
    bus.m[0x100..0x100 + prog.len()].copy_from_slice(prog);
    bus.m[0x0005] = 0xC9; // RET
    let mut cpu = Z80::new();
    cpu.pc = 0x100;
    cpu.sp = 0xF000;
    let mut out = String::new();
    loop {
        match cpu.pc {
            0x0000 => break,
            0x0005 => match cpu.c {
                2 => {
                    out.push(cpu.e as char);
                    print!("{}", cpu.e as char);
                }
                9 => {
                    let mut a = cpu.de();
                    while bus.m[a as usize] != b'$' {
                        out.push(bus.m[a as usize] as char);
                        print!("{}", bus.m[a as usize] as char);
                        a = a.wrapping_add(1);
                    }
                }
                _ => {}
            },
            _ => {}
        }
        cpu.step(&mut bus);
    }
    out
}

fn zex(name: &str) {
    let Some(p) = rom(name) else { return };
    let out = run_cpm(&p);
    assert!(!out.contains("ERROR"), "{name} : échecs détectés");
    assert!(out.contains("Tests complete"));
}

#[test]
#[ignore = "long (~1 min en release)"]
fn zexdoc() {
    zex("zexdoc.com");
}

#[test]
#[ignore = "long (~1 min en release)"]
fn zexall() {
    zex("zexall.com");
}

/// Extrait le bloc de code (adresse, données) d'un fichier TAP de z80test.
fn tap_code(tap: &[u8]) -> (u16, Vec<u8>) {
    let mut i = 0;
    let mut addr = 0u16;
    while i + 2 <= tap.len() {
        let len = u16::from_le_bytes([tap[i], tap[i + 1]]) as usize;
        let blk = &tap[i + 2..i + 2 + len];
        if blk[0] == 0x00 && blk[1] == 3 {
            addr = u16::from_le_bytes([blk[14], blk[15]]);
        } else if blk[0] == 0xFF && addr != 0 {
            return (addr, blk[1..len - 1].to_vec());
        }
        i += 2 + len;
    }
    panic!("pas de bloc de code");
}

/// Exécute un test z80test avec des pièges sur les routines ROM du Spectrum.
fn run_z80test(name: &str) {
    let Some(tap) = rom(name) else { return };
    let (addr, code) = tap_code(&tap);
    let mut bus = Ram { m: vec![0; 0x10000], in_fe: 0xBF };
    bus.m[addr as usize..addr as usize + code.len()].copy_from_slice(&code);
    bus.m[0x0010] = 0xC9;
    bus.m[0x1601] = 0xC9;
    let mut cpu = Z80::new();
    cpu.pc = addr;
    cpu.sp = 0x7FF0;
    bus.m[0x7FF0] = 0;
    bus.m[0x7FF1] = 0; // retour vers 0x0000 = fin
    let mut out = String::new();
    let mut skip = 0;
    while cpu.pc != 0 {
        if cpu.pc == 0x0010 {
            let ch = cpu.a;
            if skip > 0 {
                skip -= 1;
            } else if ch == 23 {
                skip = 2;
                out.push(' ');
            } else if ch == 13 {
                out.push('\n');
                print!("{}", out.lines().last().unwrap_or(""));
                println!();
                out.push_str("");
            } else if ch >= 32 {
                out.push(ch as char);
            }
        }
        cpu.step(&mut bus);
    }
    println!("{out}");
    assert!(out.contains("all tests passed"), "{name} : échecs");
}

#[test]
#[ignore = "long"]
fn z80test_doc() {
    run_z80test("z80doc.tap");
}

#[test]
#[ignore = "long"]
fn z80test_full() {
    run_z80test("z80full.tap");
}

#[test]
#[ignore = "long"]
fn z80test_memptr() {
    run_z80test("z80memptr.tap");
}

#[test]
#[ignore = "long"]
fn z80test_ccf() {
    run_z80test("z80ccf.tap");
}

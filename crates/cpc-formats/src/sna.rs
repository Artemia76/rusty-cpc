//! Snapshots SNA v1-v3 (conception : docs/cycle-en-v/04-conception/formats.md, CD-FMT-020 à 022).

use crate::FormatError;
use alloc::vec;
use alloc::vec::Vec;

const MAGIC: &[u8; 8] = b"MV - SNA";

/// État d'une machine, sous forme neutre (octets bruts des puces).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnaState {
    pub version: u8,
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub af_: u16,
    pub bc_: u16,
    pub de_: u16,
    pub hl_: u16,
    pub ix: u16,
    pub iy: u16,
    pub sp: u16,
    pub pc: u16,
    pub i: u8,
    pub r: u8,
    pub iff1: bool,
    pub iff2: bool,
    pub im: u8,
    pub ga_pen: u8,
    /// Couleurs matérielles des pens 0-15 et de la bordure (16).
    pub ga_inks: [u8; 17],
    /// Dernière valeur écrite dans le registre de mode/ROMs (bits 7-6 = 10).
    pub ga_rmr: u8,
    /// Dernière configuration RAM (bits 7-6 = 11).
    pub ram_config: u8,
    pub crtc_sel: u8,
    pub crtc_regs: [u8; 18],
    pub rom_sel: u8,
    /// Ports A, B, C et contrôle du PPI.
    pub ppi: [u8; 4],
    pub psg_sel: u8,
    pub psg_regs: [u8; 16],
    /// 0 = 464, 1 = 664, 2 = 6128 (v2+).
    pub cpc_type: u8,
    /// RAM : 64 ou 128 Ko.
    pub memory: Vec<u8>,
}

fn w16(h: &mut [u8], at: usize, v: u16) {
    h[at] = v as u8;
    h[at + 1] = (v >> 8) as u8;
}

fn r16(h: &[u8], at: usize) -> u16 {
    h[at] as u16 | (h[at + 1] as u16) << 8
}

/// Paires dans l'ordre du fichier : (octet bas, octet haut).
fn pair(lo: u8, hi: u8) -> u16 {
    (hi as u16) << 8 | lo as u16
}

/// Décompression RLE d'un bloc MEMx de la version 3. CD-FMT-021.
fn unrle(src: &[u8], out: &mut Vec<u8>) -> Result<(), FormatError> {
    let mut i = 0;
    while i < src.len() {
        if src[i] == 0xE5 {
            let n = *src.get(i + 1).ok_or(FormatError::Truncated)?;
            if n == 0 {
                out.push(0xE5);
                i += 2;
            } else {
                let v = *src.get(i + 2).ok_or(FormatError::Truncated)?;
                out.extend(core::iter::repeat_n(v, n as usize));
                i += 3;
            }
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    Ok(())
}

impl SnaState {
    /// Lecture v1, v2 et v3. CD-FMT-020, CD-FMT-021.
    pub fn parse(d: &[u8]) -> Result<SnaState, FormatError> {
        let h = d.get(..0x100).ok_or(FormatError::Truncated)?;
        if &h[..8] != MAGIC {
            return Err(FormatError::BadMagic);
        }
        let version = h[0x10];
        if !(1..=3).contains(&version) {
            return Err(FormatError::Unsupported(version));
        }
        let dump_kb = r16(h, 0x6B) as usize;
        let mut memory = d
            .get(0x100..0x100 + dump_kb * 1024)
            .ok_or(FormatError::Truncated)?
            .to_vec();
        if version == 3 {
            let mut p = 0x100 + dump_kb * 1024;
            while p + 8 <= d.len() {
                let id = &d[p..p + 4];
                let len = u32::from_le_bytes([d[p + 4], d[p + 5], d[p + 6], d[p + 7]]) as usize;
                let body = d.get(p + 8..p + 8 + len).ok_or(FormatError::Truncated)?;
                if id.starts_with(b"MEM") && (b'0'..=b'8').contains(&id[3]) {
                    let bank = (id[3] - b'0') as usize;
                    let mut block = Vec::with_capacity(0x10000);
                    if len == 0x10000 {
                        block.extend_from_slice(body);
                    } else {
                        unrle(body, &mut block)?;
                    }
                    block.resize(0x10000, 0);
                    let at = bank * 0x10000;
                    if memory.len() < at + 0x10000 {
                        memory.resize(at + 0x10000, 0);
                    }
                    memory[at..at + 0x10000].copy_from_slice(&block);
                }
                p += 8 + len;
            }
        }
        if memory.len() < 0x10000 {
            return Err(FormatError::Corrupt("mémoire de moins de 64 Ko"));
        }
        let mut ga_inks = [0u8; 17];
        for (i, v) in ga_inks.iter_mut().enumerate() {
            *v = h[0x2F + i] & 0x1F;
        }
        let mut crtc_regs = [0u8; 18];
        crtc_regs.copy_from_slice(&h[0x43..0x55]);
        let mut psg_regs = [0u8; 16];
        psg_regs.copy_from_slice(&h[0x5B..0x6B]);
        Ok(SnaState {
            version,
            af: pair(h[0x11], h[0x12]),
            bc: pair(h[0x13], h[0x14]),
            de: pair(h[0x15], h[0x16]),
            hl: pair(h[0x17], h[0x18]),
            r: h[0x19],
            i: h[0x1A],
            iff1: h[0x1B] & 1 != 0,
            iff2: h[0x1C] & 1 != 0,
            ix: r16(h, 0x1D),
            iy: r16(h, 0x1F),
            sp: r16(h, 0x21),
            pc: r16(h, 0x23),
            im: h[0x25],
            af_: pair(h[0x26], h[0x27]),
            bc_: pair(h[0x28], h[0x29]),
            de_: pair(h[0x2A], h[0x2B]),
            hl_: pair(h[0x2C], h[0x2D]),
            ga_pen: h[0x2E],
            ga_inks,
            ga_rmr: h[0x40],
            ram_config: h[0x41],
            crtc_sel: h[0x42],
            crtc_regs,
            rom_sel: h[0x55],
            ppi: [h[0x56], h[0x57], h[0x58], h[0x59]],
            psg_sel: h[0x5A],
            psg_regs,
            cpc_type: if version >= 2 { h[0x6D] } else { 2 },
            memory,
        })
    }

    /// Écriture en version 2. CD-FMT-022.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut h = vec![0u8; 0x100];
        h[..8].copy_from_slice(MAGIC);
        h[0x10] = 2;
        let lohi = |v: u16| [v as u8, (v >> 8) as u8];
        for (at, v) in [
            (0x11, self.af),
            (0x13, self.bc),
            (0x15, self.de),
            (0x17, self.hl),
            (0x26, self.af_),
            (0x28, self.bc_),
            (0x2A, self.de_),
            (0x2C, self.hl_),
        ] {
            h[at..at + 2].copy_from_slice(&lohi(v));
        }
        h[0x19] = self.r;
        h[0x1A] = self.i;
        h[0x1B] = self.iff1 as u8;
        h[0x1C] = self.iff2 as u8;
        w16(&mut h, 0x1D, self.ix);
        w16(&mut h, 0x1F, self.iy);
        w16(&mut h, 0x21, self.sp);
        w16(&mut h, 0x23, self.pc);
        h[0x25] = self.im;
        h[0x2E] = self.ga_pen;
        h[0x2F..0x40].copy_from_slice(&self.ga_inks);
        h[0x40] = self.ga_rmr;
        h[0x41] = self.ram_config;
        h[0x42] = self.crtc_sel;
        h[0x43..0x55].copy_from_slice(&self.crtc_regs);
        h[0x55] = self.rom_sel;
        h[0x56..0x5A].copy_from_slice(&self.ppi);
        h[0x5A] = self.psg_sel;
        h[0x5B..0x6B].copy_from_slice(&self.psg_regs);
        let kb = if self.memory.len() > 0x10000 { 128 } else { 64 };
        w16(&mut h, 0x6B, kb);
        h[0x6D] = self.cpc_type;
        let mut out = h;
        let mut mem = self.memory.clone();
        mem.resize(kb as usize * 1024, 0);
        out.extend_from_slice(&mem);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SnaState {
        let mut memory = vec![0u8; 0x20000];
        memory[0x4000] = 0x12;
        memory[0x1FFFF] = 0x34;
        SnaState {
            version: 2,
            af: 0x1234,
            bc: 0x5678,
            de: 0x9ABC,
            hl: 0xDEF0,
            af_: 0x1111,
            bc_: 0x2222,
            de_: 0x3333,
            hl_: 0x4444,
            ix: 0x5555,
            iy: 0x6666,
            sp: 0xBFF0,
            pc: 0x0123,
            i: 0x77,
            r: 0x05,
            iff1: true,
            iff2: false,
            im: 1,
            ga_pen: 16,
            ga_inks: [4; 17],
            ga_rmr: 0x89,
            ram_config: 0xC2,
            crtc_sel: 12,
            crtc_regs: [63, 40, 46, 0x8E, 38, 0, 25, 30, 0, 7, 0, 0, 0x30, 0, 0, 0, 0, 0],
            rom_sel: 7,
            ppi: [0x0E, 0x7E, 0x48, 0x82],
            psg_sel: 7,
            psg_regs: [1, 2, 3, 4, 5, 6, 7, 0x3F, 9, 10, 11, 12, 13, 14, 15, 0xFF],
            cpc_type: 2,
            memory,
        }
    }

    /// Vérifie : CD-FMT-022
    #[test]
    fn sna_round_trip() {
        let s = sample();
        let bytes = s.to_bytes();
        assert_eq!(bytes.len(), 0x100 + 0x20000);
        assert_eq!(SnaState::parse(&bytes).unwrap(), s);
    }

    /// Vérifie : CD-FMT-020
    #[test]
    fn parse_v1_v2() {
        let mut b = sample().to_bytes();
        // ordre des octets du fichier : F puis A
        assert_eq!((b[0x11], b[0x12]), (0x34, 0x12));
        assert_eq!((b[0x23], b[0x24]), (0x23, 0x01));
        b[0x10] = 1; // v1 : pas de type de machine
        b[0x6D] = 0;
        let s = SnaState::parse(&b).unwrap();
        assert_eq!(s.cpc_type, 2);
        assert_eq!(s.pc, 0x0123);
        assert_eq!(SnaState::parse(&b[..0x80]), Err(FormatError::Truncated));
        assert_eq!(SnaState::parse(&b[..0x5000]), Err(FormatError::Truncated));
        b[0] = b'X';
        assert_eq!(SnaState::parse(&b), Err(FormatError::BadMagic));
    }

    /// Vérifie : CD-FMT-021
    #[test]
    fn parse_v3_mem_chunks() {
        let mut b = sample().to_bytes();
        b.truncate(0x100);
        b[0x10] = 3;
        b[0x6B] = 0;
        b[0x6C] = 0;
        // MEM0 : 0x4000 x &00, &E5 littéral, 3 x &AA, puis le reste à 0
        let body = [0xE5, 0xFF, 0x00, 0xE5, 0xFF, 0x00, 0xE5, 0xFF, 0x00, 0xE5, 0xFF, 0x00,
            0xE5, 0x04, 0x00, 0xE5, 0x00, 0xE5, 0x03, 0xAA];
        b.extend_from_slice(b"MEM0");
        b.extend_from_slice(&(body.len() as u32).to_le_bytes());
        b.extend_from_slice(&body);
        b.extend_from_slice(b"XYZW\x00\x00\x00\x00"); // bloc inconnu ignoré
        let s = SnaState::parse(&b).unwrap();
        assert_eq!(s.memory.len(), 0x10000);
        assert_eq!(s.memory[0x3FF], 0);
        assert_eq!(s.memory[0x400], 0xE5);
        assert_eq!(&s.memory[0x401..0x404], &[0xAA; 3]);
        assert_eq!(s.memory[0x404], 0);
    }
}

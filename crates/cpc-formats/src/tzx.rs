//! Cassettes TZX / CDT compilées en impulsions
//! (conception : docs/cycle-en-v/04-conception/formats.md, CD-FMT-010 à 016).

use crate::FormatError;
use alloc::vec::Vec;

/// Durée d'une milliseconde en T-states Spectrum (3,5 MHz).
pub const MS: u32 = 3_500;

/// Un segment de signal : `level` maintenu pendant `t` T-states Spectrum.
/// `stop` : la bande s'arrête ici (bloc 0x20 de durée nulle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pulse {
    pub t: u32,
    pub level: bool,
    pub stop: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TapeImage {
    pub pulses: Vec<Pulse>,
    /// Index de la première impulsion de chaque bloc de données.
    pub blocks: Vec<usize>,
}

struct Gen {
    img: TapeImage,
    level: bool,
    /// Le signal est dans une pause (aucune impulsion à terminer).
    paused: bool,
    /// Dans un groupe (0x21) : `Some(déjà compté)`. Un groupe compte pour un seul bloc. CD-FMT-017.
    group: Option<bool>,
}

impl Gen {
    /// Front puis maintien pendant `t`.
    fn edge(&mut self, t: u32) {
        self.paused = false;
        self.level = !self.level;
        self.img.pulses.push(Pulse { t, level: self.level, stop: false });
    }

    fn hold(&mut self, t: u32, level: bool) {
        self.level = level;
        match self.img.pulses.last_mut() {
            Some(p) if p.level == level && !p.stop => p.t += t,
            _ => self.img.pulses.push(Pulse { t, level, stop: false }),
        }
    }

    /// Pause de `ms` ms. CD-FMT-014 : après des impulsions, un front termine la dernière
    /// (1 ms au niveau opposé), puis niveau bas.
    fn pause(&mut self, ms: u32) {
        if ms == 0 {
            self.img.pulses.push(Pulse { t: 0, level: self.level, stop: true });
            return;
        }
        let low = if self.paused {
            ms
        } else {
            self.edge(MS);
            ms - 1
        };
        if low > 0 {
            self.hold(low * MS, false);
        }
        self.paused = true;
    }

    fn data(&mut self, zero: u32, one: u32, used_bits: u8, bytes: &[u8]) {
        let n = bytes.len();
        for (i, &b) in bytes.iter().enumerate() {
            let bits = if i + 1 == n { used_bits.clamp(1, 8) } else { 8 };
            for k in 0..bits {
                let t = if b & (0x80 >> k) != 0 { one } else { zero };
                self.edge(t);
                self.edge(t);
            }
        }
    }

    /// Pause en fin de bloc de données : 0 = aucune pause (le bloc suivant enchaîne). CD-FMT-014.
    fn pause_after(&mut self, ms: u32) {
        if ms > 0 {
            self.pause(ms);
        }
    }

    fn block_start(&mut self) {
        match self.group {
            Some(true) => return,
            Some(false) => self.group = Some(true),
            None => {}
        }
        self.img.blocks.push(self.img.pulses.len());
    }
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        let s = self.d.get(self.p..self.p + n).ok_or(FormatError::Truncated)?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, FormatError> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u32, FormatError> {
        let b = self.bytes(2)?;
        Ok(b[0] as u32 | (b[1] as u32) << 8)
    }
    fn u24(&mut self) -> Result<usize, FormatError> {
        let b = self.bytes(3)?;
        Ok(b[0] as usize | (b[1] as usize) << 8 | (b[2] as usize) << 16)
    }
    fn u32(&mut self) -> Result<usize, FormatError> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
}

/// Compile un fichier TZX/CDT. CD-FMT-010 à 016.
pub fn parse(d: &[u8]) -> Result<TapeImage, FormatError> {
    let mut r = Reader { d, p: 0 };
    if r.bytes(8)? != b"ZXTape!\x1A" {
        return Err(FormatError::BadMagic);
    }
    let major = r.u8()?;
    let _minor = r.u8()?;
    if major != 1 {
        return Err(FormatError::Unsupported(major));
    }
    let mut g = Gen { img: TapeImage::default(), level: false, paused: true, group: None };
    let mut loop_stack: Vec<(usize, u32)> = Vec::new();
    while r.p < d.len() {
        let id = r.u8()?;
        match id {
            0x10 => {
                let pause = r.u16()?;
                let len = r.u16()? as usize;
                let data = r.bytes(len)?;
                g.block_start();
                let pilots = if data.first().is_some_and(|&f| f < 128) { 8063 } else { 3223 };
                for _ in 0..pilots {
                    g.edge(2168);
                }
                g.edge(667);
                g.edge(735);
                g.data(855, 1710, 8, data);
                g.pause_after(pause);
            }
            0x11 => {
                let pilot = r.u16()?;
                let sync1 = r.u16()?;
                let sync2 = r.u16()?;
                let zero = r.u16()?;
                let one = r.u16()?;
                let pilots = r.u16()?;
                let used = r.u8()?;
                let pause = r.u16()?;
                let len = r.u24()?;
                let data = r.bytes(len)?;
                g.block_start();
                for _ in 0..pilots {
                    g.edge(pilot);
                }
                g.edge(sync1);
                g.edge(sync2);
                g.data(zero, one, used, data);
                g.pause_after(pause);
            }
            0x12 => {
                let len = r.u16()?;
                let count = r.u16()?;
                g.block_start();
                for _ in 0..count {
                    g.edge(len);
                }
            }
            0x13 => {
                let n = r.u8()?;
                g.block_start();
                for _ in 0..n {
                    let t = r.u16()?;
                    g.edge(t);
                }
            }
            0x14 => {
                let zero = r.u16()?;
                let one = r.u16()?;
                let used = r.u8()?;
                let pause = r.u16()?;
                let len = r.u24()?;
                let data = r.bytes(len)?;
                g.block_start();
                g.data(zero, one, used, data);
                g.pause_after(pause);
            }
            0x15 => {
                let tps = r.u16()?;
                let pause = r.u16()?;
                let used = r.u8()?;
                let len = r.u24()?;
                let data = r.bytes(len)?;
                g.block_start();
                for (i, &b) in data.iter().enumerate() {
                    let bits = if i + 1 == data.len() { used.clamp(1, 8) } else { 8 };
                    for k in 0..bits {
                        g.hold(tps, b & (0x80 >> k) != 0);
                    }
                }
                g.paused = false;
                g.pause_after(pause);
            }
            0x20 => {
                let ms = r.u16()?;
                g.pause(ms);
            }
            0x24 => {
                let count = r.u16()?;
                loop_stack.push((g.img.pulses.len(), count));
            }
            0x25 => {
                let (start, count) = loop_stack.pop().ok_or(FormatError::Corrupt("fin de boucle"))?;
                let body: Vec<Pulse> = g.img.pulses[start..].to_vec();
                for _ in 1..count {
                    g.img.pulses.extend_from_slice(&body);
                }
            }
            0x2B => {
                let _len = r.u32()?;
                let level = r.u8()? != 0;
                g.level = level;
            }
            0x21 => {
                let n = r.u8()? as usize;
                r.bytes(n)?;
                g.group = Some(false);
            }
            0x22 => g.group = None,
            0x30 => {
                let n = r.u8()? as usize;
                r.bytes(n)?;
            }
            0x27 => {}
            0x23 => {
                r.bytes(2)?;
            }
            0x26 => {
                let n = r.u16()? as usize;
                r.bytes(2 * n)?;
            }
            0x28 | 0x32 => {
                let n = r.u16()? as usize;
                r.bytes(n)?;
            }
            0x31 => {
                r.u8()?;
                let n = r.u8()? as usize;
                r.bytes(n)?;
            }
            0x33 => {
                let n = r.u8()? as usize;
                r.bytes(3 * n)?;
            }
            0x35 => {
                r.bytes(16)?;
                let n = r.u32()?;
                r.bytes(n)?;
            }
            0x5A => {
                r.bytes(9)?;
            }
            0x18 | 0x19 | 0x2A => {
                let n = r.u32()?;
                r.bytes(n)?;
            }
            other => return Err(FormatError::Unsupported(other)),
        }
    }
    Ok(g.img)
}

/// Suites d'impulsions en cours d'écriture (blocs 0x13).
struct Writer {
    out: Vec<u8>,
    seq: Vec<u16>,
    /// Niveau de la première et de la dernière impulsion de la suite.
    first: bool,
    last: bool,
}

impl Writer {
    fn flush(&mut self) {
        if self.seq.is_empty() {
            return;
        }
        // 0x2B : niveau d'avant la suite, le premier front donne celui de la première impulsion
        self.out.extend_from_slice(&[0x2B, 1, 0, 0, 0, !self.first as u8, 0x13, self.seq.len() as u8]);
        for t in self.seq.drain(..) {
            self.out.extend_from_slice(&t.to_le_bytes());
        }
    }

    fn pulse(&mut self, t: u32, level: bool) {
        if t == 0 {
            return;
        }
        if t > u16::MAX as u32 {
            // niveau maintenu longtemps : enregistrement direct (0x15) de n échantillons égaux
            self.flush();
            let n = t.div_ceil(u16::MAX as u32);
            let tps = (t + n / 2) / n;
            let bytes = n.div_ceil(8) as usize;
            let used = ((n - 1) % 8 + 1) as u8;
            let fill = if level { 0xFF } else { 0x00 };
            self.out.extend_from_slice(&[0x15, tps as u8, (tps >> 8) as u8, 0, 0, used]);
            self.out.extend_from_slice(&[bytes as u8, (bytes >> 8) as u8, (bytes >> 16) as u8]);
            self.out.extend(core::iter::repeat_n(fill, bytes));
            return;
        }
        if !self.seq.is_empty() && level == self.last {
            self.flush();
        }
        if self.seq.is_empty() {
            self.first = level;
        }
        self.seq.push(t as u16);
        self.last = level;
        if self.seq.len() == 255 {
            self.flush();
        }
    }
}

/// Écrit une cassette en TZX 1.20 : chaque bloc de l'image est un groupe (0x21 à 0x22) de suites
/// d'impulsions (0x13, niveau fixé par 0x2B), un niveau tenu plus de 65 535 T en enregistrement
/// direct (0x15), un arrêt de la bande en pause nulle (0x20). `parse` relit le même signal. CD-FMT-017.
pub fn write(img: &TapeImage) -> Vec<u8> {
    let mut w = Writer { out: b"ZXTape!\x1A\x01\x14".to_vec(), seq: Vec::new(), first: false, last: false };
    let mut blocks = img.blocks.iter().copied().peekable();
    let mut n = 0usize;
    for (i, p) in img.pulses.iter().enumerate() {
        let mut start = false;
        while blocks.peek().is_some_and(|&b| b <= i) {
            blocks.next();
            start = true;
        }
        if start {
            w.flush();
            if n > 0 {
                w.out.push(0x22);
            }
            n += 1;
            let name = alloc::format!("Bloc {n}");
            w.out.extend_from_slice(&[0x21, name.len() as u8]);
            w.out.extend_from_slice(name.as_bytes());
        }
        if p.stop {
            w.flush();
            w.out.extend_from_slice(&[0x20, 0, 0]);
        } else {
            w.pulse(p.t, p.level);
        }
    }
    w.flush();
    if n > 0 {
        w.out.push(0x22);
    }
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn tzx(blocks: &[u8]) -> Vec<u8> {
        let mut v = b"ZXTape!\x1A\x01\x14".to_vec();
        v.extend_from_slice(blocks);
        v
    }

    /// Vérifie : CD-FMT-010
    #[test]
    fn header() {
        assert!(parse(&tzx(&[])).unwrap().pulses.is_empty());
        assert_eq!(parse(b"ZXTape!\x1A\x02\x00"), Err(FormatError::Unsupported(2)));
        assert_eq!(parse(b"NotATape!!"), Err(FormatError::BadMagic));
    }

    /// Vérifie : CD-FMT-011
    #[test]
    fn standard_block_pulses() {
        // bloc 0x10 : pause 0 (aucune pause, la bande continue), 1 octet (drapeau 0x00 : en-tête)
        let img = parse(&tzx(&[0x10, 0, 0, 1, 0, 0x00])).unwrap();
        let p = &img.pulses;
        assert_eq!(img.blocks, vec![0]);
        assert_eq!(p.len(), 8063 + 2 + 16);
        assert!(p[..8063].iter().all(|x| x.t == 2168));
        assert_eq!((p[8063].t, p[8064].t), (667, 735));
        assert!(p[8065..8081].iter().all(|x| x.t == 855));
        assert!(p.iter().all(|x| !x.stop), "une pause nulle de bloc de données n'arrête pas la bande");
        // les niveaux alternent
        assert!(p.windows(2).all(|w| w[0].level != w[1].level));
        // seul le bloc 0x20 de durée nulle arrête la bande
        let p = parse(&tzx(&[0x20, 0, 0])).unwrap().pulses;
        assert!(p[0].stop);
        // drapeau >= 128 : pilote court
        let img = parse(&tzx(&[0x10, 0, 0, 1, 0, 0xFF])).unwrap();
        assert_eq!(img.pulses.iter().filter(|x| x.t == 2168).count(), 3223);
    }

    /// Vérifie : CD-FMT-012
    #[test]
    fn turbo_block_pulses() {
        #[rustfmt::skip]
        let b = [0x11, 0xE8, 0x03, 100, 0, 200, 0, 50, 0, 150, 0, 10, 0, 4, 0, 0, 2, 0, 0, 0xFF, 0xA0];
        let p = parse(&tzx(&b)).unwrap().pulses;
        // 10 pilotes de 1000, 2 synchros, 8 bits de 0xFF puis 4 bits de 0xA0 (1010), pas de pause
        assert_eq!(p.len(), 10 + 2 + 2 * (8 + 4));
        assert_eq!(p[0].t, 1000);
        let data: Vec<u32> = p[12..36].iter().step_by(2).map(|x| x.t).collect();
        assert_eq!(data, [150, 150, 150, 150, 150, 150, 150, 150, 150, 50, 150, 50]);
    }

    /// Vérifie : CD-FMT-013
    #[test]
    fn pure_tone_and_pulses() {
        let p = parse(&tzx(&[0x12, 100, 0, 5, 0, 0x13, 2, 10, 0, 20, 0])).unwrap();
        assert_eq!(p.blocks, vec![0, 5]);
        let t: Vec<u32> = p.pulses.iter().map(|x| x.t).collect();
        assert_eq!(t, [100, 100, 100, 100, 100, 10, 20]);
        // bloc 0x14 : données pures sans pilote
        let p = parse(&tzx(&[0x14, 10, 0, 20, 0, 2, 0, 0, 1, 0, 0, 0x80])).unwrap();
        let t: Vec<u32> = p.pulses.iter().take(4).map(|x| x.t).collect();
        assert_eq!(t, [20, 20, 10, 10]);
    }

    /// Vérifie : CD-FMT-013
    #[test]
    fn direct_recording() {
        // 79 T par échantillon, 8 bits : 1100 1110
        let p = parse(&tzx(&[0x15, 79, 0, 0, 0, 8, 1, 0, 0, 0xCE])).unwrap().pulses;
        let seg: Vec<(u32, bool)> = p.iter().map(|x| (x.t, x.level)).collect();
        assert_eq!(seg[..4], [(158, true), (158, false), (237, true), (79, false)]);
    }

    /// Vérifie : CD-FMT-014
    #[test]
    fn pause_and_loop() {
        // boucle x3 autour d'un son pur de 2 impulsions, puis pause de 10 ms
        let b = [0x24, 3, 0, 0x12, 50, 0, 2, 0, 0x25, 0x20, 10, 0];
        let p = parse(&tzx(&b)).unwrap().pulses;
        // 6 impulsions (bas après la dernière), puis un front : 1 ms haute, puis 9 ms basses
        let seg: Vec<(u32, bool)> = p.iter().map(|x| (x.t, x.level)).collect();
        assert_eq!(seg.len(), 8);
        assert_eq!(seg[5], (50, false));
        assert_eq!(seg[6..], [(MS, true), (9 * MS, false)], "front qui termine la dernière impulsion");
        // dernière impulsion haute : le front de la pause passe au niveau bas pour les 10 ms
        let p = parse(&tzx(&[0x12, 50, 0, 1, 0, 0x20, 10, 0])).unwrap().pulses;
        let seg: Vec<(u32, bool)> = p.iter().map(|x| (x.t, x.level)).collect();
        assert_eq!(seg, [(50, true), (10 * MS, false)]);
        // une pause après une pause (ou en début de bande) reste basse, sans front
        let p = parse(&tzx(&[0x20, 5, 0, 0x12, 50, 0, 1, 0, 0x20, 2, 0, 0x20, 3, 0])).unwrap().pulses;
        let seg: Vec<(u32, bool)> = p.iter().map(|x| (x.t, x.level)).collect();
        assert_eq!(seg, [(5 * MS, false), (50, true), (5 * MS, false)]);
        // niveau imposé par 0x2B
        let p = parse(&tzx(&[0x2B, 1, 0, 0, 0, 1, 0x12, 10, 0, 1, 0])).unwrap().pulses;
        assert!(!p[0].level, "front depuis le niveau haut imposé");
    }

    /// Vérifie : CD-FMT-015
    #[test]
    fn info_blocks_skipped() {
        let b = [
            0x30, 3, b'a', b'b', b'c', 0x21, 1, b'g', 0x22, 0x32, 2, 0, 9, 9, 0x33, 1, 0, 0, 0,
            0x5A, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x12, 7, 0, 1, 0,
        ];
        let p = parse(&tzx(&b)).unwrap();
        assert_eq!(p.pulses.len(), 1);
        assert_eq!(p.pulses[0].t, 7);
        assert_eq!(parse(&tzx(&[0x99])), Err(FormatError::Unsupported(0x99)));
    }

    /// Signal comparable : impulsions de même niveau fusionnées.
    fn signal(img: &TapeImage) -> Vec<(u32, bool, bool)> {
        let mut v: Vec<(u32, bool, bool)> = Vec::new();
        for p in &img.pulses {
            match v.last_mut() {
                Some(l) if !p.stop && !l.2 && l.1 == p.level => l.0 += p.t,
                _ => v.push((p.t, p.level, p.stop)),
            }
        }
        v
    }

    /// Vérifie : CD-FMT-017
    #[test]
    fn write_roundtrip() {
        let p = |t: u32, level: bool| Pulse { t, level, stop: false };
        // bloc 1 : niveau bas tenu 1 s puis 600 fronts ; bloc 2 : niveau haut, arrêt, deux impulsions hautes de suite
        let mut pulses = vec![p(3_500_000, false)];
        pulses.extend((0..600).map(|i| p(1000 + i, i % 2 == 0)));
        let b2 = pulses.len();
        pulses.extend([p(70_000, true), Pulse { t: 0, level: true, stop: true }, p(500, true), p(800, true), p(300, false)]);
        let img = TapeImage { pulses, blocks: vec![0, b2] };
        let back = parse(&write(&img)).unwrap();
        assert_eq!(back.blocks.len(), 2, "un groupe par bloc");
        let (a, b) = (signal(&img), signal(&back));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!((x.1, x.2), (y.1, y.2));
            assert!(x.0.abs_diff(y.0) <= 30, "{x:?} / {y:?}");
        }
        assert_eq!(b[1..601], a[1..601], "impulsions courtes exactes");
        assert!(parse(&write(&TapeImage::default())).unwrap().pulses.is_empty(), "bande vierge : en-tête seul");
    }

    /// Vérifie : CD-FMT-016
    #[test]
    fn corrupted_input() {
        let full = tzx(&[0x10, 0, 0, 5, 0, 1, 2, 3, 4, 5]);
        // à 10 octets il ne reste que l'en-tête : cassette vide mais valide
        for cut in 11..full.len() {
            assert_eq!(parse(&full[..cut]), Err(FormatError::Truncated), "coupé à {cut}");
        }
        assert!(parse(&tzx(&[0x25])).is_err());
    }
}

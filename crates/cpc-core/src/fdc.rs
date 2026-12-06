//! Contrôleur de disquettes µPD765A (conception : docs/cycle-en-v/04-conception/fdc-cassette-sna.md,
//! CD-FDC-001 à 010).
//!
//! Simplification (CD-FDC-010) : chaque commande est résolue d'un coup ; les octets
//! de la phase d'exécution sont ensuite servis sans délai.

use alloc::vec;
use alloc::vec::Vec;
use cpc_formats::dsk::{sector_size, Disk, Sector, Track};

const RQM: u8 = 0x80;
const DIO: u8 = 0x40;
const EXM: u8 = 0x20;
const CB: u8 = 0x10;

// ST0
const ST0_ABNORMAL: u8 = 0x40;
const ST0_INVALID: u8 = 0x80;
const ST0_SEEK_END: u8 = 0x20;
const ST0_NOT_READY: u8 = 0x08;
// ST1
const ST1_EN: u8 = 0x80;
const ST1_ND: u8 = 0x04;
const ST1_NW: u8 = 0x02;
const ST1_MA: u8 = 0x01;
// ST2 : erreur de données dans le champ de données
const ST2_DD: u8 = 0x20;
const ST2_CM: u8 = 0x40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Command,
    ExecRead,
    ExecWrite,
    Result,
}

/// Écriture différée : appliquée quand tous les octets sont reçus.
#[derive(Clone, Debug)]
enum PendingWrite {
    Sectors { drive: usize, side: u8, ids: Vec<u8>, size: usize, deleted: bool },
    Format { drive: usize, side: u8, n: u8, filler: u8, gap3: u8 },
}

#[derive(Clone, Debug, Default)]
struct Drive {
    disk: Option<Disk>,
    /// Piste physique sous la tête.
    track: u8,
    /// Index du prochain secteur sous la tête (Read ID).
    rot: usize,
}

#[derive(Clone, Debug)]
pub struct Fdc {
    drives: [Drive; 2],
    phase: Phase,
    cmd: Vec<u8>,
    data: Vec<u8>,
    pos: usize,
    result: Vec<u8>,
    write: Option<PendingWrite>,
    /// ST0 d'une fin de seek en attente, par lecteur.
    seek_int: [Option<u8>; 2],
    /// Compteur des lectures de secteurs faibles. CD-FDC-005.
    weak: usize,
    pub motor: bool,
}

impl Default for Fdc {
    fn default() -> Self {
        Self::new()
    }
}

/// Longueur d'une commande. CD-FDC-002.
fn command_length(code: u8) -> Option<usize> {
    Some(match code & 0x1F {
        0x02 | 0x05 | 0x06 | 0x09 | 0x0C => 9,
        0x0D => 6,
        0x0A | 0x07 | 0x04 => 2,
        0x0F | 0x03 => 3,
        0x08 => 1,
        _ => return None,
    })
}

impl Fdc {
    pub fn new() -> Self {
        Fdc {
            drives: Default::default(),
            phase: Phase::Command,
            cmd: Vec::new(),
            data: Vec::new(),
            pos: 0,
            result: Vec::new(),
            write: None,
            seek_int: [None; 2],
            weak: 0,
            motor: false,
        }
    }

    pub fn insert(&mut self, drive: usize, disk: Disk) {
        let d = &mut self.drives[drive & 1];
        d.disk = Some(disk);
        d.rot = 0;
    }

    pub fn eject(&mut self, drive: usize) -> Option<Disk> {
        self.drives[drive & 1].disk.take()
    }

    pub fn disk(&self, drive: usize) -> Option<&Disk> {
        self.drives[drive & 1].disk.as_ref()
    }

    pub fn disk_mut(&mut self, drive: usize) -> Option<&mut Disk> {
        self.drives[drive & 1].disk.as_mut()
    }

    /// Registre d'état principal. CD-FDC-001.
    pub fn msr(&self) -> u8 {
        match self.phase {
            Phase::Command if self.cmd.is_empty() => RQM,
            Phase::Command => RQM | CB,
            Phase::ExecRead => RQM | DIO | EXM | CB,
            Phase::ExecWrite => RQM | EXM | CB,
            Phase::Result => RQM | DIO | CB,
        }
    }

    pub fn read_data(&mut self) -> u8 {
        match self.phase {
            Phase::ExecRead => {
                let v = self.data[self.pos];
                self.pos += 1;
                if self.pos >= self.data.len() {
                    self.enter_result();
                }
                v
            }
            Phase::Result => {
                let v = self.result[self.pos];
                self.pos += 1;
                if self.pos >= self.result.len() {
                    self.phase = Phase::Command;
                    self.result.clear();
                }
                v
            }
            _ => 0xFF,
        }
    }

    pub fn write_data(&mut self, v: u8) {
        match self.phase {
            Phase::Command => {
                self.cmd.push(v);
                match command_length(self.cmd[0]) {
                    None => self.finish(vec![ST0_INVALID]),
                    Some(n) if self.cmd.len() == n => self.execute(),
                    _ => {}
                }
            }
            Phase::ExecWrite => {
                self.data[self.pos] = v;
                self.pos += 1;
                if self.pos >= self.data.len() {
                    self.apply_write();
                    self.enter_result();
                }
            }
            _ => {}
        }
    }

    fn enter_result(&mut self) {
        self.pos = 0;
        self.phase = if self.result.is_empty() { Phase::Command } else { Phase::Result };
    }

    /// Fin de commande sans phase d'exécution.
    fn finish(&mut self, result: Vec<u8>) {
        self.cmd.clear();
        self.result = result;
        self.enter_result();
    }

    fn execute(&mut self) {
        let c = core::mem::take(&mut self.cmd);
        let us = (c.get(1).copied().unwrap_or(0) & 1) as usize;
        let hd = (c.get(1).copied().unwrap_or(0) >> 2) & 1;
        let hu = (hd << 2) | us as u8;
        match c[0] & 0x1F {
            0x03 => self.finish(Vec::new()),
            0x04 => {
                let d = &self.drives[us];
                let mut st3 = hu;
                if let Some(disk) = &d.disk {
                    st3 |= 0x20;
                    st3 |= if disk.write_protected { 0x40 } else { 0 };
                    st3 |= if disk.sides > 1 { 0x08 } else { 0 };
                }
                if d.track == 0 {
                    st3 |= 0x10;
                }
                self.finish(vec![st3]);
            }
            0x07 | 0x0F => {
                let target = if c[0] & 0x1F == 0x07 { 0 } else { c[2].min(79) };
                self.drives[us].track = target;
                let ready = self.drives[us].disk.is_some();
                self.seek_int[us] =
                    Some(ST0_SEEK_END | us as u8 | if ready { 0 } else { ST0_NOT_READY });
                self.finish(Vec::new());
            }
            0x08 => {
                let r = match (0..2).find(|&i| self.seek_int[i].is_some()) {
                    Some(i) => {
                        let st0 = self.seek_int[i].take().unwrap();
                        vec![st0, self.drives[i].track]
                    }
                    None => vec![ST0_INVALID],
                };
                self.finish(r);
            }
            0x0A => self.read_id(us, hd, hu),
            0x02 | 0x06 | 0x0C => self.read_sectors(&c, us, hd, hu),
            0x05 | 0x09 => self.write_sectors(&c, us, hd, hu),
            0x0D => self.format(&c, us, hd, hu),
            _ => self.finish(vec![ST0_INVALID]),
        }
    }

    fn not_ready(&mut self, hu: u8, c: &[u8]) {
        let chrn = if c.len() >= 6 { [c[2], c[3], c[4], c[5]] } else { [0; 4] };
        self.finish(vec![ST0_ABNORMAL | ST0_NOT_READY | hu, 0, 0, chrn[0], chrn[1], chrn[2], chrn[3]]);
    }

    fn current_track(&self, us: usize, hd: u8) -> Option<&Track> {
        let d = &self.drives[us];
        d.disk.as_ref()?.track(d.track, hd)
    }

    /// Read ID. CD-FDC-007.
    fn read_id(&mut self, us: usize, hd: u8, hu: u8) {
        if self.drives[us].disk.is_none() {
            return self.not_ready(hu, &[]);
        }
        let rot = self.drives[us].rot;
        let id = self
            .current_track(us, hd)
            .filter(|t| t.formatted())
            .map(|t| {
                let s = &t.sectors[rot % t.sectors.len()];
                [s.c, s.h, s.r, s.n]
            });
        match id {
            Some([c, h, r, n]) => {
                self.drives[us].rot = rot + 1;
                self.finish(vec![hu, 0, 0, c, h, r, n]);
            }
            None => {
                let t = self.drives[us].track;
                self.finish(vec![ST0_ABNORMAL | hu, ST1_MA, 0, t, hd, 1, 2]);
            }
        }
    }

    /// Index d'un secteur d'ID (C, H, R, N) sur la piste courante.
    fn find(&self, us: usize, hd: u8, chrn: [u8; 4]) -> Option<usize> {
        let t = self.current_track(us, hd)?;
        t.sectors.iter().position(|s: &Sector| [s.c, s.h, s.r, s.n] == chrn)
    }

    /// Read Data, Read Deleted, Read Track. CD-FDC-004, CD-FDC-005.
    fn read_sectors(&mut self, c: &[u8], us: usize, hd: u8, hu: u8) {
        if self.drives[us].disk.is_none() {
            return self.not_ready(hu, c);
        }
        let (cc, h, mut r, n, eot, dtl) = (c[2], c[3], c[4], c[5], c[6], c[8]);
        let track_mode = c[0] & 0x1F == 0x02;
        let size = if n == 0 { dtl as usize } else { sector_size(n) };
        let formatted = self.current_track(us, hd).is_some_and(|t| t.formatted());
        let mut data = Vec::new();
        let (mut st0, mut st1, mut st2) = (hu, 0u8, 0u8);
        let mut index = 0usize;
        loop {
            let found = if track_mode {
                let t = self.current_track(us, hd);
                t.filter(|t| index < t.sectors.len()).map(|_| index)
            } else {
                self.find(us, hd, [cc, h, r, n])
            };
            let Some(i) = found else {
                st0 |= ST0_ABNORMAL;
                st1 |= if formatted { ST1_ND } else { ST1_MA };
                break;
            };
            let weak = self.weak;
            let sec = &self.current_track(us, hd).unwrap().sectors[i];
            let is_weak = sec.copies() > 1;
            let (s1, s2) = (sec.st1, sec.st2);
            let mut bytes: Vec<u8> = sec.copy(weak).iter().copied().take(size).collect();
            if is_weak {
                self.weak += 1;
            }
            bytes.resize(size, 0);
            data.extend_from_slice(&bytes);
            self.drives[us].rot = i + 1;
            st1 |= s1 & (0x20 | ST1_ND | ST1_MA);
            st2 |= s2 & (ST2_DD | ST2_CM | 0x01);
            if st1 != 0 || st2 & ST2_DD != 0 {
                st0 |= ST0_ABNORMAL;
                break;
            }
            if r == eot {
                // TC non câblé : fin de cylindre
                st0 |= ST0_ABNORMAL;
                st1 |= ST1_EN;
                r = 1;
                return self.start_read(data, vec![st0, st1, st2, cc.wrapping_add(1), h, r, n]);
            }
            r = r.wrapping_add(1);
            index += 1;
        }
        self.start_read(data, vec![st0, st1, st2, cc, h, r, n]);
    }

    fn start_read(&mut self, data: Vec<u8>, result: Vec<u8>) {
        self.result = result;
        if data.is_empty() {
            self.enter_result();
        } else {
            self.data = data;
            self.pos = 0;
            self.phase = Phase::ExecRead;
        }
    }

    fn start_write(&mut self, len: usize, w: PendingWrite, result: Vec<u8>) {
        self.result = result;
        self.data = vec![0; len];
        self.pos = 0;
        self.write = Some(w);
        self.phase = Phase::ExecWrite;
    }

    /// Write Data, Write Deleted. CD-FDC-006.
    fn write_sectors(&mut self, c: &[u8], us: usize, hd: u8, hu: u8) {
        let Some(disk) = &self.drives[us].disk else {
            return self.not_ready(hu, c);
        };
        let (cc, h, r0, n, eot, dtl) = (c[2], c[3], c[4], c[5], c[6], c[8]);
        if disk.write_protected {
            return self.finish(vec![ST0_ABNORMAL | hu, ST1_NW, 0, cc, h, r0, n]);
        }
        let size = if n == 0 { dtl as usize } else { sector_size(n) };
        let mut ids = Vec::new();
        let mut r = r0;
        let result = loop {
            if self.find(us, hd, [cc, h, r, n]).is_none() {
                break vec![ST0_ABNORMAL | hu, ST1_ND, 0, cc, h, r, n];
            }
            ids.push(r);
            if r == eot {
                break vec![ST0_ABNORMAL | hu, ST1_EN, 0, cc.wrapping_add(1), h, 1, n];
            }
            r = r.wrapping_add(1);
        };
        if ids.is_empty() {
            return self.finish(result);
        }
        let w = PendingWrite::Sectors { drive: us, side: hd, ids, size, deleted: c[0] & 0x1F == 0x09 };
        let len = match &w {
            PendingWrite::Sectors { ids, .. } => ids.len() * size,
            _ => 0,
        };
        self.start_write(len, w, result);
    }

    /// Format Track. CD-FDC-008.
    fn format(&mut self, c: &[u8], us: usize, hd: u8, hu: u8) {
        let Some(disk) = &self.drives[us].disk else {
            return self.not_ready(hu, c);
        };
        let (n, sc, gap3, filler) = (c[2], c[3], c[4], c[5]);
        let t = self.drives[us].track;
        if disk.write_protected {
            return self.finish(vec![ST0_ABNORMAL | hu, ST1_NW, 0, t, hd, 1, n]);
        }
        let w = PendingWrite::Format { drive: us, side: hd, n, filler, gap3 };
        self.start_write(sc as usize * 4, w, vec![hu, 0, 0, t, hd, 1, n]);
        if sc == 0 {
            self.apply_write();
            self.enter_result();
        }
    }

    fn apply_write(&mut self) {
        let data = core::mem::take(&mut self.data);
        match self.write.take() {
            Some(PendingWrite::Sectors { drive, side, ids, size, deleted }) => {
                let d = &mut self.drives[drive];
                let t = d.track;
                let disk = d.disk.as_mut().unwrap();
                let track = disk.track_mut(t, side).unwrap();
                for (k, r) in ids.iter().enumerate() {
                    if let Some(s) = track.sectors.iter_mut().find(|s| s.r == *r) {
                        s.data = data[k * size..(k + 1) * size].to_vec();
                        s.st2 = if deleted { ST2_CM } else { 0 };
                        s.st1 = 0;
                    }
                }
                disk.modified = true;
            }
            Some(PendingWrite::Format { drive, side, n, filler, gap3 }) => {
                let d = &mut self.drives[drive];
                let t = d.track;
                d.rot = 0;
                let disk = d.disk.as_mut().unwrap();
                while disk.tracks.len() <= t as usize {
                    disk.tracks.push(vec![Track::default(); disk.sides as usize]);
                }
                if side >= disk.sides {
                    disk.sides = side + 1;
                    for cyl in disk.tracks.iter_mut() {
                        cyl.resize(disk.sides as usize, Track::default());
                    }
                }
                let sectors = data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|id| Sector {
                        c: id[0],
                        h: id[1],
                        r: id[2],
                        n: id[3],
                        st1: 0,
                        st2: 0,
                        data: vec![filler; sector_size(n)],
                    })
                    .collect::<Vec<_>>();
                if let Some(last) = sectors.last() {
                    // résultat : ID du dernier secteur formaté
                    let k = self.result.len();
                    self.result[k - 4..].copy_from_slice(&[last.c, last.h, last.r, last.n]);
                }
                *disk.track_mut(t, side).unwrap() = Track { sectors, n, gap3, filler };
                disk.modified = true;
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpc_formats::dsk::BlankFormat;

    fn send(f: &mut Fdc, bytes: &[u8]) {
        for &b in bytes {
            f.write_data(b);
        }
    }

    fn results(f: &mut Fdc) -> Vec<u8> {
        let mut r = Vec::new();
        while f.msr() & (DIO | CB) == DIO | CB && f.msr() & EXM == 0 {
            r.push(f.read_data());
        }
        r
    }

    fn exec_bytes(f: &mut Fdc) -> Vec<u8> {
        let mut r = Vec::new();
        while f.msr() & EXM != 0 {
            r.push(f.read_data());
        }
        r
    }

    fn data_disk() -> Disk {
        let mut d = Disk::blank(BlankFormat::Data);
        for (i, s) in d.tracks[0][0].sectors.iter_mut().enumerate() {
            s.data.fill(i as u8);
        }
        d
    }

    /// Vérifie : CD-FDC-001
    #[test]
    fn msr_phases() {
        let mut f = Fdc::new();
        f.insert(0, data_disk());
        assert_eq!(f.msr(), 0x80);
        send(&mut f, &[0x46, 0x00, 0, 0, 0xC1, 2]);
        assert_eq!(f.msr(), 0x90, "commande en cours");
        send(&mut f, &[0xC1, 0x2A, 0xFF]);
        assert_eq!(f.msr(), 0xF0, "exécution, vers le CPU");
        assert_eq!(exec_bytes(&mut f).len(), 512);
        assert_eq!(f.msr(), 0xD0, "résultat");
        assert_eq!(results(&mut f).len(), 7);
        assert_eq!(f.msr(), 0x80);
    }

    /// Vérifie : CD-FDC-002
    #[test]
    fn command_lengths_and_invalid() {
        for (code, len) in [(6, 9), (5, 9), (0x0C, 9), (9, 9), (2, 9), (0x0A, 2), (0x0D, 6),
            (7, 2), (0x0F, 3), (8, 1), (4, 2), (3, 3)] {
            assert_eq!(command_length(code), Some(len));
            assert_eq!(command_length(code | 0xE0), Some(len), "bits MT/MF/SK ignorés");
        }
        let mut f = Fdc::new();
        send(&mut f, &[0x1F]);
        assert_eq!(results(&mut f), vec![0x80]);
        send(&mut f, &[0x03, 0xA1, 0x03]);
        assert_eq!(f.msr(), 0x80, "Specify : pas de résultat");
    }

    /// Vérifie : CD-FDC-003
    #[test]
    fn seek_and_sense_interrupt() {
        let mut f = Fdc::new();
        send(&mut f, &[0x08]);
        assert_eq!(results(&mut f), vec![0x80], "rien en attente");
        send(&mut f, &[0x0F, 0x00, 12]);
        assert_eq!(f.msr(), 0x80);
        send(&mut f, &[0x08]);
        assert_eq!(results(&mut f), vec![0x28, 12], "sans disque : non prêt");
        f.insert(0, data_disk());
        send(&mut f, &[0x07, 0x00, 0x08]);
        assert_eq!(results(&mut f), vec![0x20, 0]);
        send(&mut f, &[0x0F, 0x00, 200, 0x08]);
        assert_eq!(results(&mut f), vec![0x20, 79], "tête limitée à 79");
    }

    /// Vérifie : CD-FDC-004
    #[test]
    fn read_data_until_eot() {
        let mut f = Fdc::new();
        f.insert(0, data_disk());
        send(&mut f, &[0x46, 0x00, 0, 0, 0xC1, 2, 0xC3, 0x2A, 0xFF]);
        let d = exec_bytes(&mut f);
        assert_eq!(d.len(), 3 * 512);
        // entrelacement : C1 est le secteur physique 0, C2 le 2, C3 le 4
        assert_eq!((d[0], d[512], d[1024]), (0, 2, 4));
        assert_eq!(results(&mut f), vec![0x40, 0x80, 0, 1, 0, 1, 2]);
    }

    /// Vérifie : CD-FDC-004
    #[test]
    fn read_sector_not_found() {
        let mut f = Fdc::new();
        f.insert(0, data_disk());
        send(&mut f, &[0x46, 0x00, 0, 0, 0x41, 2, 0x41, 0x2A, 0xFF]);
        assert_eq!(f.msr(), 0xD0, "pas de phase d'exécution");
        assert_eq!(results(&mut f), vec![0x40, 0x04, 0, 0, 0, 0x41, 2]);
        let mut d = data_disk();
        d.tracks[0][0].sectors[0].st2 = ST2_DD | 0x20;
        f.insert(0, d);
        send(&mut f, &[0x46, 0x00, 0, 0, 0xC1, 2, 0xC9, 0x2A, 0xFF]);
        assert_eq!(exec_bytes(&mut f).len(), 512, "arrêt après le secteur en erreur");
        assert_eq!(results(&mut f)[..3], [0x40, 0, 0x20]);
    }

    /// Vérifie : CD-FDC-005
    #[test]
    fn weak_sector_rotation() {
        let mut d = data_disk();
        let s = &mut d.tracks[0][0].sectors[0];
        s.data = [vec![0xAA; 512], vec![0xBB; 512]].concat();
        let mut f = Fdc::new();
        f.insert(0, d);
        let mut seen = Vec::new();
        for _ in 0..3 {
            send(&mut f, &[0x46, 0x00, 0, 0, 0xC1, 2, 0xC1, 0x2A, 0xFF]);
            seen.push(exec_bytes(&mut f)[0]);
            results(&mut f);
        }
        assert_eq!(seen, vec![0xAA, 0xBB, 0xAA]);
    }

    /// Vérifie : CD-FDC-006
    #[test]
    fn write_data_and_protect() {
        let mut f = Fdc::new();
        f.insert(0, data_disk());
        send(&mut f, &[0x45, 0x00, 0, 0, 0xC5, 2, 0xC5, 0x2A, 0xFF]);
        assert_eq!(f.msr(), 0xB0, "exécution, vers le FDC");
        send(&mut f, &[0x5A; 512]);
        assert_eq!(results(&mut f), vec![0x40, 0x80, 0, 1, 0, 1, 2]);
        let disk = f.disk(0).unwrap();
        assert!(disk.modified);
        let s = disk.tracks[0][0].sectors.iter().find(|s| s.r == 0xC5).unwrap();
        assert!(s.data.iter().all(|&b| b == 0x5A));
        let mut d = data_disk();
        d.write_protected = true;
        f.insert(0, d);
        send(&mut f, &[0x45, 0x00, 0, 0, 0xC5, 2, 0xC5, 0x2A, 0xFF]);
        assert_eq!(results(&mut f), vec![0x40, 0x02, 0, 0, 0, 0xC5, 2]);
    }

    /// Vérifie : CD-FDC-007
    #[test]
    fn read_id_rotation() {
        let mut f = Fdc::new();
        f.insert(0, data_disk());
        let mut ids = Vec::new();
        for _ in 0..10 {
            send(&mut f, &[0x4A, 0x00]);
            ids.push(results(&mut f)[5]);
        }
        assert_eq!(ids, vec![0xC1, 0xC6, 0xC2, 0xC7, 0xC3, 0xC8, 0xC4, 0xC9, 0xC5, 0xC1]);
        send(&mut f, &[0x0F, 0x00, 45, 0x08]);
        results(&mut f);
        send(&mut f, &[0x4A, 0x00]);
        assert_eq!(results(&mut f)[..3], [0x40, 0x01, 0], "piste non formatée");
    }

    /// Vérifie : CD-FDC-008
    #[test]
    fn format_track() {
        let mut f = Fdc::new();
        f.insert(0, data_disk());
        send(&mut f, &[0x0F, 0x00, 41, 0x08]);
        results(&mut f);
        send(&mut f, &[0x4D, 0x00, 2, 2, 0x52, 0xE5]);
        assert_eq!(f.msr(), 0xB0);
        send(&mut f, &[41, 0, 0x01, 2, 41, 0, 0x02, 2]);
        assert_eq!(results(&mut f), vec![0, 0, 0, 41, 0, 0x02, 2]);
        let t = f.disk(0).unwrap().track(41, 0).unwrap();
        assert_eq!(t.sectors.len(), 2);
        assert_eq!(t.sectors[1].r, 2);
        assert!(t.sectors[1].data.iter().all(|&b| b == 0xE5));
        send(&mut f, &[0x46, 0x00, 41, 0, 2, 2, 2, 0x2A, 0xFF]);
        assert_eq!(exec_bytes(&mut f).len(), 512);
    }

    /// Vérifie : CD-FDC-009
    #[test]
    fn sense_drive_status() {
        let mut f = Fdc::new();
        send(&mut f, &[0x04, 0x00]);
        assert_eq!(results(&mut f), vec![0x10], "sans disque, piste 0");
        let mut d = data_disk();
        d.write_protected = true;
        f.insert(1, d);
        send(&mut f, &[0x04, 0x05]);
        assert_eq!(results(&mut f), vec![0x40 | 0x20 | 0x10 | 0x05]);
    }
}

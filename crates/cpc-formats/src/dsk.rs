//! Images disquette DSK et EDSK (conception : docs/cycle-en-v/04-conception/formats.md, CD-FMT-001 à 006).

use crate::FormatError;
use alloc::vec;
use alloc::vec::Vec;

const STD_MAGIC: &[u8] = b"MV - CPC";
const EXT_MAGIC: &[u8] = b"EXTENDED";
const EXT_HEADER: &[u8; 34] = b"EXTENDED CPC DSK File\r\nDisk-Info\r\n";
const TRACK_MAGIC: &[u8; 12] = b"Track-Info\r\n";

/// Taille nominale d'un secteur de code N.
pub fn sector_size(n: u8) -> usize {
    if n >= 6 {
        0x1800
    } else {
        128 << n
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sector {
    pub c: u8,
    pub h: u8,
    pub r: u8,
    pub n: u8,
    pub st1: u8,
    pub st2: u8,
    /// Données ; plusieurs copies consécutives pour un secteur faible.
    pub data: Vec<u8>,
}

impl Sector {
    /// Nombre de copies (secteur faible si > 1). CD-FMT-002.
    pub fn copies(&self) -> usize {
        let nominal = sector_size(self.n);
        if self.data.len() > nominal && self.data.len().is_multiple_of(nominal) {
            self.data.len() / nominal
        } else {
            1
        }
    }

    /// Données de la copie `i` (modulo le nombre de copies).
    pub fn copy(&self, i: usize) -> &[u8] {
        let n = self.copies();
        if n == 1 {
            &self.data
        } else {
            let sz = sector_size(self.n);
            let k = i % n;
            &self.data[k * sz..(k + 1) * sz]
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Track {
    pub sectors: Vec<Sector>,
    pub n: u8,
    pub gap3: u8,
    pub filler: u8,
}

impl Track {
    pub fn formatted(&self) -> bool {
        !self.sectors.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    /// `tracks[cylindre][face]`
    pub tracks: Vec<Vec<Track>>,
    pub sides: u8,
    pub write_protected: bool,
    pub modified: bool,
}

/// Formats de disques vierges. CD-FMT-005.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlankFormat {
    Data,
    System,
}

fn le16(d: &[u8], at: usize) -> usize {
    d[at] as usize | (d[at + 1] as usize) << 8
}

fn get(d: &[u8], from: usize, len: usize) -> Result<&[u8], FormatError> {
    d.get(from..from + len).ok_or(FormatError::Truncated)
}

impl Disk {
    pub fn track(&self, c: u8, side: u8) -> Option<&Track> {
        self.tracks.get(c as usize)?.get(side as usize)
    }

    pub fn track_mut(&mut self, c: u8, side: u8) -> Option<&mut Track> {
        self.tracks.get_mut(c as usize)?.get_mut(side as usize)
    }

    /// Disque vierge formaté AMSDOS (entrelacement 1,6,2,7,3,8,4,9,5). CD-FMT-005.
    pub fn blank(format: BlankFormat) -> Disk {
        let base = match format {
            BlankFormat::Data => 0xC1,
            BlankFormat::System => 0x41,
        };
        let order = [0u8, 5, 1, 6, 2, 7, 3, 8, 4];
        let tracks = (0..40u8)
            .map(|c| {
                vec![Track {
                    sectors: order
                        .iter()
                        .map(|&i| Sector {
                            c,
                            h: 0,
                            r: base + i,
                            n: 2,
                            st1: 0,
                            st2: 0,
                            data: vec![0xE5; 512],
                        })
                        .collect(),
                    n: 2,
                    gap3: 0x4E,
                    filler: 0xE5,
                }]
            })
            .collect();
        Disk { tracks, sides: 1, write_protected: false, modified: false }
    }

    /// Lecture DSK ou EDSK. CD-FMT-001 à 003, 006.
    pub fn parse(d: &[u8]) -> Result<Disk, FormatError> {
        let head = get(d, 0, 0x100)?;
        let ext = if head.starts_with(EXT_MAGIC) {
            true
        } else if head.starts_with(STD_MAGIC) {
            false
        } else {
            return Err(FormatError::BadMagic);
        };
        let ntracks = head[0x30] as usize;
        let sides = head[0x31].clamp(1, 2) as usize;
        let mut tracks = Vec::with_capacity(ntracks);
        let mut off = 0x100;
        for t in 0..ntracks {
            let mut cyl = Vec::with_capacity(sides);
            for s in 0..sides {
                let size = if ext {
                    *head.get(0x34 + t * sides + s).ok_or(FormatError::Truncated)? as usize * 256
                } else {
                    le16(head, 0x32)
                };
                if size == 0 {
                    cyl.push(Track::default());
                    continue;
                }
                cyl.push(Self::parse_track(d, off, size, ext)?);
                off += size;
            }
            tracks.push(cyl);
        }
        Ok(Disk { tracks, sides: sides as u8, write_protected: false, modified: false })
    }

    fn parse_track(d: &[u8], off: usize, size: usize, ext: bool) -> Result<Track, FormatError> {
        let tb = get(d, off, 0x100)?;
        if &tb[..10] != b"Track-Info" {
            return Err(FormatError::Corrupt("bloc Track-Info absent"));
        }
        let n = tb[0x14];
        let count = (tb[0x15] as usize).min(29);
        let mut sectors = Vec::with_capacity(count);
        let mut data_off = off + 0x100;
        for i in 0..count {
            let info = &tb[0x18 + i * 8..0x20 + i * 8];
            let len = if ext {
                match le16(info, 6) {
                    0 => sector_size(info[3]),
                    l => l,
                }
            } else {
                sector_size(n)
            };
            let data = get(d, data_off, len)?.to_vec();
            data_off += len;
            if data_off > off + size {
                return Err(FormatError::Corrupt("secteurs plus grands que la piste"));
            }
            sectors.push(Sector {
                c: info[0],
                h: info[1],
                r: info[2],
                n: info[3],
                st1: info[4],
                st2: info[5],
                data,
            });
        }
        Ok(Track { sectors, n, gap3: tb[0x16], filler: tb[0x17] })
    }

    /// Écriture en EDSK. CD-FMT-004.
    pub fn to_edsk(&self) -> Vec<u8> {
        let sides = self.sides.clamp(1, 2) as usize;
        let mut out = vec![0u8; 0x100];
        out[..34].copy_from_slice(EXT_HEADER);
        out[0x22..0x30].copy_from_slice(b"RUSTY-CPC     ");
        out[0x30] = self.tracks.len() as u8;
        out[0x31] = sides as u8;
        for (t, cyl) in self.tracks.iter().enumerate() {
            for s in 0..sides {
                let track = match cyl.get(s) {
                    Some(tr) if tr.formatted() => tr,
                    _ => continue,
                };
                let mut tb = vec![0u8; 0x100];
                tb[..12].copy_from_slice(TRACK_MAGIC);
                tb[0x10] = t as u8;
                tb[0x11] = s as u8;
                tb[0x14] = track.n;
                tb[0x15] = track.sectors.len().min(29) as u8;
                tb[0x16] = track.gap3;
                tb[0x17] = track.filler;
                let mut data = Vec::new();
                for (i, sec) in track.sectors.iter().take(29).enumerate() {
                    let info = &mut tb[0x18 + i * 8..0x20 + i * 8];
                    info[..6].copy_from_slice(&[sec.c, sec.h, sec.r, sec.n, sec.st1, sec.st2]);
                    info[6] = sec.data.len() as u8;
                    info[7] = (sec.data.len() >> 8) as u8;
                    data.extend_from_slice(&sec.data);
                }
                tb.extend_from_slice(&data);
                tb.resize(tb.len().div_ceil(256) * 256, 0);
                out[0x34 + t * sides + s] = (tb.len() / 256) as u8;
                out.extend_from_slice(&tb);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DSK standard : 1 piste, 1 face, 2 secteurs de 512 octets.
    fn standard_image() -> Vec<u8> {
        let mut d = vec![0u8; 0x100];
        d[..8].copy_from_slice(STD_MAGIC);
        d[0x30] = 1;
        d[0x31] = 1;
        d[0x32] = 0x00;
        d[0x33] = 0x05; // 0x500 = 256 + 2*512
        let mut tb = vec![0u8; 0x100];
        tb[..12].copy_from_slice(TRACK_MAGIC);
        tb[0x14] = 2;
        tb[0x15] = 2;
        tb[0x16] = 0x4E;
        tb[0x17] = 0xE5;
        tb[0x18..0x1E].copy_from_slice(&[0, 0, 0xC1, 2, 0, 0]);
        tb[0x20..0x26].copy_from_slice(&[0, 0, 0xC2, 2, 0, 0]);
        d.extend_from_slice(&tb);
        d.extend(core::iter::repeat_n(0x11, 512));
        d.extend(core::iter::repeat_n(0x22, 512));
        d
    }

    /// Vérifie : CD-FMT-001, CD-FMT-003
    #[test]
    fn parse_standard() {
        let disk = Disk::parse(&standard_image()).unwrap();
        assert_eq!(disk.tracks.len(), 1);
        let t = disk.track(0, 0).unwrap();
        assert_eq!((t.n, t.gap3, t.filler), (2, 0x4E, 0xE5));
        assert_eq!(t.sectors[1].r, 0xC2);
        assert_eq!(t.sectors[0].data, vec![0x11; 512]);
        assert_eq!(t.sectors[1].data, vec![0x22; 512]);
    }

    /// Vérifie : CD-FMT-002, CD-FMT-003, CD-FMT-004
    #[test]
    fn parse_extended_weak() {
        let mut disk = Disk::blank(BlankFormat::Data);
        // secteur faible : 3 copies, piste 1 non formatée, statuts de protection
        let s = &mut disk.tracks[0][0].sectors[0];
        s.data = [vec![1u8; 512], vec![2u8; 512], vec![3u8; 512]].concat();
        s.st1 = 0x20;
        s.st2 = 0x20;
        disk.tracks[1][0] = Track::default();
        let back = Disk::parse(&disk.to_edsk()).unwrap();
        let s = &back.tracks[0][0].sectors[0];
        assert_eq!(s.copies(), 3);
        assert_eq!(s.copy(1), &[2u8; 512][..]);
        assert_eq!(s.copy(4), &[2u8; 512][..]);
        assert_eq!((s.st1, s.st2), (0x20, 0x20));
        assert!(!back.tracks[1][0].formatted());
    }

    /// Vérifie : CD-FMT-004
    #[test]
    fn edsk_round_trip() {
        let mut disk = Disk::blank(BlankFormat::System);
        disk.tracks[5][0].sectors[3].data[10] = 0x42;
        let back = Disk::parse(&disk.to_edsk()).unwrap();
        assert_eq!(back, disk);
        let std = Disk::parse(&standard_image()).unwrap();
        assert_eq!(Disk::parse(&std.to_edsk()).unwrap(), std);
    }

    /// Vérifie : CD-FMT-005
    #[test]
    fn blank_formats() {
        let d = Disk::blank(BlankFormat::Data);
        assert_eq!(d.tracks.len(), 40);
        let t = d.track(39, 0).unwrap();
        let mut ids: Vec<u8> = t.sectors.iter().map(|s| s.r).collect();
        assert_eq!(ids[..3], [0xC1, 0xC6, 0xC2]);
        ids.sort();
        assert_eq!(ids, (0xC1..=0xC9).collect::<Vec<_>>());
        assert!(t.sectors.iter().all(|s| s.c == 39 && s.data == vec![0xE5; 512]));
        assert_eq!(Disk::blank(BlankFormat::System).track(0, 0).unwrap().sectors[0].r, 0x41);
    }

    /// Vérifie : CD-FMT-006
    #[test]
    fn corrupted_input() {
        let img = standard_image();
        assert_eq!(Disk::parse(&img[..0x80]), Err(FormatError::Truncated));
        assert_eq!(Disk::parse(&img[..0x300]), Err(FormatError::Truncated));
        assert_eq!(Disk::parse(&[0u8; 0x200]), Err(FormatError::BadMagic));
        let mut bad = img.clone();
        bad[0x100] = b'X';
        assert!(matches!(Disk::parse(&bad), Err(FormatError::Corrupt(_))));
        let edsk = Disk::blank(BlankFormat::Data).to_edsk();
        for cut in [0x150, 0x1000, edsk.len() - 1] {
            assert!(Disk::parse(&edsk[..cut]).is_err());
        }
    }
}

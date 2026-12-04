//! Cartouches CPR du 464+, 6128+ et GX4000 (conception : docs/cycle-en-v/04-conception/plus-asic.md,
//! CD-FMT-030 et 031).

use crate::FormatError;
use alloc::vec;
use alloc::vec::Vec;

pub const PAGE: usize = 0x4000;
const MAX_PAGES: usize = 32;

/// Pages de 16 Ko d'une cartouche.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cartridge {
    pub pages: Vec<Vec<u8>>,
}

impl Cartridge {
    /// RIFF « AMS! » ou binaire brut. CD-FMT-030, CD-FMT-031.
    pub fn parse(d: &[u8]) -> Result<Cartridge, FormatError> {
        if d.len() >= 4 && &d[..4] == b"RIFF" {
            return Self::parse_riff(d);
        }
        if !d.is_empty() && d.len().is_multiple_of(PAGE) && d.len() / PAGE <= MAX_PAGES {
            return Ok(Cartridge { pages: d.chunks(PAGE).map(|c| c.to_vec()).collect() });
        }
        Err(FormatError::BadMagic)
    }

    fn parse_riff(d: &[u8]) -> Result<Cartridge, FormatError> {
        if d.len() < 12 {
            return Err(FormatError::Truncated);
        }
        if &d[8..12] != b"AMS!" {
            return Err(FormatError::BadMagic);
        }
        let mut slots: Vec<Option<Vec<u8>>> = vec![None; MAX_PAGES];
        let mut p = 12;
        while p + 8 <= d.len() {
            let id = &d[p..p + 4];
            let len = u32::from_le_bytes([d[p + 4], d[p + 5], d[p + 6], d[p + 7]]) as usize;
            let body = d.get(p + 8..p + 8 + len).ok_or(FormatError::Truncated)?;
            if id[0] == b'c' && id[1] == b'b' && id[2].is_ascii_digit() && id[3].is_ascii_digit() {
                let n = ((id[2] - b'0') * 10 + (id[3] - b'0')) as usize;
                if n >= MAX_PAGES {
                    return Err(FormatError::Corrupt("page de cartouche au-delà de 31"));
                }
                let mut page = body[..len.min(PAGE)].to_vec();
                page.resize(PAGE, 0xFF);
                slots[n] = Some(page);
            }
            p += 8 + len + (len & 1);
        }
        let count = slots.iter().rposition(|s| s.is_some()).map_or(0, |i| i + 1);
        if count == 0 {
            return Err(FormatError::Corrupt("cartouche sans page"));
        }
        let pages = slots.into_iter().take(count).map(|s| s.unwrap_or_else(|| vec![0xFF; PAGE])).collect();
        Ok(Cartridge { pages })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        v.extend_from_slice(&(body.len() as u32).to_le_bytes());
        v.extend_from_slice(body);
        if body.len() & 1 == 1 {
            v.push(0);
        }
        v
    }

    fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = chunks.concat();
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        v.extend_from_slice(b"AMS!");
        v.extend_from_slice(&body);
        v
    }

    /// Vérifie : CD-FMT-030
    #[test]
    fn parse_riff_pages() {
        let d = riff(&[
            chunk(b"fmt ", &[]),
            chunk(b"cb00", &vec![0x11; PAGE]),
            chunk(b"cb02", &[0x22; 3]), // page courte, taille impaire
            chunk(b"cb01", &vec![0x33; PAGE]),
        ]);
        let c = Cartridge::parse(&d).unwrap();
        assert_eq!(c.pages.len(), 3);
        assert!(c.pages.iter().all(|p| p.len() == PAGE));
        assert_eq!((c.pages[0][0], c.pages[1][0]), (0x11, 0x33));
        assert_eq!(&c.pages[2][..4], &[0x22, 0x22, 0x22, 0xFF]);
        let d = riff(&[chunk(b"cb03", &[1])]);
        let c = Cartridge::parse(&d).unwrap();
        assert_eq!(c.pages.len(), 4, "pages absentes remplies de &FF");
        assert_eq!(c.pages[1][0], 0xFF);
    }

    /// Vérifie : CD-FMT-031
    #[test]
    fn parse_raw_and_errors() {
        let c = Cartridge::parse(&vec![0x44; 2 * PAGE]).unwrap();
        assert_eq!(c.pages.len(), 2);
        assert_eq!(Cartridge::parse(&[0; 100]), Err(FormatError::BadMagic));
        assert_eq!(Cartridge::parse(b"RIFF\0\0\0\0WAVE"), Err(FormatError::BadMagic));
        let mut d = riff(&[chunk(b"cb00", &vec![0; PAGE])]);
        d.truncate(d.len() - 10);
        assert_eq!(Cartridge::parse(&d), Err(FormatError::Truncated));
        assert!(matches!(Cartridge::parse(&riff(&[chunk(b"fmt ", &[])])), Err(FormatError::Corrupt(_))));
    }
}

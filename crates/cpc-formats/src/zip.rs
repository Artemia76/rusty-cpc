//! Archives ZIP : lecture, extraction et réécriture d'une entrée.
//! Conception : docs/cycle-en-v/04-conception/formats.md (CD-FMT-050 à 053).

use crate::FormatError;
use alloc::string::String;
use alloc::vec::Vec;

const LOCAL: u32 = 0x0403_4B50;
const CENTRAL: u32 = 0x0201_4B50;
const END: u32 = 0x0605_4B50;
const STORED: u16 = 0;
const DEFLATE: u16 = 8;
/// Code de `FormatError::Unsupported` pour une entrée chiffrée.
pub const ENCRYPTED: u8 = 0xFF;

/// CRC-32 (polynôme 0xEDB88320).
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

fn u16_at(d: &[u8], at: usize) -> Result<u16, FormatError> {
    d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(FormatError::Truncated)
}

fn u32_at(d: &[u8], at: usize) -> Result<u32, FormatError> {
    d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(FormatError::Truncated)
}

/// Une entrée du répertoire central. CD-FMT-050.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Chemin complet dans l'archive (séparateur `/`).
    pub name: String,
    /// Nom tel qu'il est écrit dans l'archive (recopié à la réécriture).
    raw_name: Vec<u8>,
    flags: u16,
    method: u16,
    time: u16,
    date: u16,
    crc: u32,
    csize: u32,
    /// Taille décompressée.
    pub size: u32,
    local: u32,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }
}

/// Archive lue en mémoire.
pub struct Zip<'a> {
    data: &'a [u8],
    pub entries: Vec<Entry>,
}

impl<'a> Zip<'a> {
    /// Signature d'une archive. CD-FMT-053.
    pub fn is_zip(data: &[u8]) -> bool {
        data.starts_with(b"PK\x03\x04") || data.starts_with(b"PK\x05\x06")
    }

    /// Lecture du répertoire central. CD-FMT-050.
    pub fn parse(data: &'a [u8]) -> Result<Zip<'a>, FormatError> {
        if data.len() < 22 {
            return Err(FormatError::BadMagic);
        }
        let last = data.len() - 22;
        let end = (last.saturating_sub(0xFFFF)..=last)
            .rev()
            .find(|&i| u32_at(data, i) == Ok(END))
            .ok_or(FormatError::BadMagic)?;
        let count = u16_at(data, end + 10)? as usize;
        let cd_offset = u32_at(data, end + 16)?;
        if cd_offset == u32::MAX || count == 0xFFFF {
            return Err(FormatError::Unsupported(64));
        }
        let mut entries = Vec::with_capacity(count);
        let mut at = cd_offset as usize;
        for _ in 0..count {
            if u32_at(data, at)? != CENTRAL {
                return Err(FormatError::Corrupt("répertoire central ZIP"));
            }
            let n = u16_at(data, at + 28)? as usize;
            let extra = u16_at(data, at + 30)? as usize + u16_at(data, at + 32)? as usize;
            let raw_name = data.get(at + 46..at + 46 + n).ok_or(FormatError::Truncated)?.to_vec();
            let e = Entry {
                name: String::from_utf8_lossy(&raw_name).replace('\\', "/"),
                raw_name,
                flags: u16_at(data, at + 8)?,
                method: u16_at(data, at + 10)?,
                time: u16_at(data, at + 12)?,
                date: u16_at(data, at + 14)?,
                crc: u32_at(data, at + 16)?,
                csize: u32_at(data, at + 20)?,
                size: u32_at(data, at + 24)?,
                local: u32_at(data, at + 42)?,
            };
            if [e.csize, e.size, e.local].contains(&u32::MAX) {
                return Err(FormatError::Unsupported(64));
            }
            entries.push(e);
            at += 46 + n + extra;
        }
        Ok(Zip { data, entries })
    }

    /// Entrée de ce nom exact.
    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Données compressées d'une entrée (derrière son en-tête local).
    fn raw(&self, e: &Entry) -> Result<&'a [u8], FormatError> {
        let at = e.local as usize;
        if u32_at(self.data, at)? != LOCAL {
            return Err(FormatError::Corrupt("en-tête local ZIP"));
        }
        let start = at + 30 + u16_at(self.data, at + 26)? as usize + u16_at(self.data, at + 28)? as usize;
        self.data.get(start..start + e.csize as usize).ok_or(FormatError::Truncated)
    }

    /// Contenu décompressé d'une entrée, CRC vérifié. CD-FMT-051.
    pub fn extract(&self, e: &Entry) -> Result<Vec<u8>, FormatError> {
        if e.flags & 1 != 0 {
            return Err(FormatError::Unsupported(ENCRYPTED));
        }
        let raw = self.raw(e)?;
        let out = match e.method {
            STORED => raw.to_vec(),
            DEFLATE => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, e.size as usize)
                .map_err(|_| FormatError::Corrupt("données deflate"))?,
            m => return Err(FormatError::Unsupported(m as u8)),
        };
        if out.len() != e.size as usize || crc32(&out) != e.crc {
            return Err(FormatError::Corrupt("CRC ZIP"));
        }
        Ok(out)
    }

    /// Nouvelle archive où l'entrée `name` (ajoutée si absente) contient `data`. CD-FMT-052.
    pub fn replace(&self, name: &str, data: &[u8]) -> Result<Vec<u8>, FormatError> {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let (method, body) = if packed.len() < data.len() { (DEFLATE, &packed[..]) } else { (STORED, data) };
        let new = Entry {
            name: name.into(),
            raw_name: name.as_bytes().to_vec(),
            flags: 0,
            method,
            time: 0,
            date: (2026 - 1980) << 9 | 1 << 5 | 1,
            crc: crc32(data),
            csize: body.len() as u32,
            size: data.len() as u32,
            local: 0,
        };
        let mut items: Vec<(Entry, &[u8])> = Vec::with_capacity(self.entries.len() + 1);
        let mut placed = false;
        for e in &self.entries {
            if e.name == name {
                items.push((new.clone(), body));
                placed = true;
            } else {
                items.push((e.clone(), self.raw(e)?));
            }
        }
        if !placed {
            items.push((new, body));
        }
        Ok(write(&mut items))
    }
}

/// Archive contenant ces fichiers (deflate).
pub fn create(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = empty();
    for (name, data) in files {
        zip = Zip::parse(&zip).and_then(|z| z.replace(name, data)).expect("archive produite par create");
    }
    zip
}

fn empty() -> Vec<u8> {
    let mut out = Vec::from(END.to_le_bytes());
    out.extend_from_slice(&[0; 18]);
    out
}

/// En-têtes locaux, données, répertoire central et fin.
fn write(items: &mut [(Entry, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let header = |out: &mut Vec<u8>, e: &Entry| {
        out.extend_from_slice(&20u16.to_le_bytes()); // version nécessaire : 2.0
        out.extend_from_slice(&(e.flags & !8).to_le_bytes()); // tailles dans l'en-tête, pas de descripteur
        for v in [e.method, e.time, e.date] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in [e.crc, e.csize, e.size] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(e.raw_name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // pas de champ extra
    };
    for (e, body) in items.iter_mut() {
        e.local = out.len() as u32;
        out.extend_from_slice(&LOCAL.to_le_bytes());
        header(&mut out, e);
        out.extend_from_slice(&e.raw_name);
        out.extend_from_slice(body);
    }
    let cd = out.len();
    for (e, _) in items.iter() {
        out.extend_from_slice(&CENTRAL.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // créé par : MS-DOS, 2.0
        header(&mut out, e);
        out.extend_from_slice(&[0; 8]); // commentaire, disque, attributs internes et externes (à 0)
        out.extend_from_slice(&[0; 2]);
        out.extend_from_slice(&e.local.to_le_bytes());
        out.extend_from_slice(&e.raw_name);
    }
    let cd_size = out.len() - cd;
    out.extend_from_slice(&END.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(items.len() as u16).to_le_bytes());
    out.extend_from_slice(&(items.len() as u16).to_le_bytes());
    out.extend_from_slice(&(cd_size as u32).to_le_bytes());
    out.extend_from_slice(&(cd as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Archive écrite à la main : une entrée stockée, un dossier, un commentaire d'archive.
    fn stored_zip() -> Vec<u8> {
        let data = b"hello";
        let name = b"jeux/a.txt";
        let mut z = Vec::new();
        z.extend_from_slice(&LOCAL.to_le_bytes());
        z.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        z.extend_from_slice(&crc32(data).to_le_bytes());
        z.extend_from_slice(&5u32.to_le_bytes());
        z.extend_from_slice(&5u32.to_le_bytes());
        z.extend_from_slice(&(name.len() as u16).to_le_bytes());
        z.extend_from_slice(&3u16.to_le_bytes()); // champ extra de 3 octets
        z.extend_from_slice(name);
        z.extend_from_slice(&[1, 2, 3]);
        z.extend_from_slice(data);
        let cd = z.len();
        for (n, off, size) in [(&name[..], 0u32, 5u32), (&b"jeux/"[..], 0, 0)] {
            z.extend_from_slice(&CENTRAL.to_le_bytes());
            z.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            z.extend_from_slice(&(if size > 0 { crc32(data) } else { 0 }).to_le_bytes());
            z.extend_from_slice(&size.to_le_bytes());
            z.extend_from_slice(&size.to_le_bytes());
            z.extend_from_slice(&(n.len() as u16).to_le_bytes());
            z.extend_from_slice(&[0; 12]);
            z.extend_from_slice(&off.to_le_bytes());
            z.extend_from_slice(n);
        }
        let size = z.len() - cd;
        z.extend_from_slice(&END.to_le_bytes());
        z.extend_from_slice(&[0, 0, 0, 0, 2, 0, 2, 0]);
        z.extend_from_slice(&(size as u32).to_le_bytes());
        z.extend_from_slice(&(cd as u32).to_le_bytes());
        z.extend_from_slice(&4u16.to_le_bytes());
        z.extend_from_slice(b"note");
        z
    }

    /// Vérifie : CD-FMT-050, CD-FMT-053
    #[test]
    fn zip_parse() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926, "CRC-32 de référence");
        let data = stored_zip();
        assert!(Zip::is_zip(&data) && Zip::is_zip(&empty()) && !Zip::is_zip(b"MV - CPC"));
        let z = Zip::parse(&data).unwrap();
        let names: Vec<_> = z.entries.iter().map(|e| (e.name.as_str(), e.is_dir(), e.size)).collect();
        assert_eq!(names, vec![("jeux/a.txt", false, 5), ("jeux/", true, 0)]);
        assert!(Zip::parse(&empty()).unwrap().entries.is_empty());
        assert_eq!(Zip::parse(b"PK\x03\x04 pas une archive").err(), Some(FormatError::BadMagic));
        assert!(Zip::parse(&data[..data.len() - 30]).is_err(), "fin tronquée");
        let mut z64 = empty();
        z64[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Zip::parse(&z64).err(), Some(FormatError::Unsupported(64)));
    }

    /// Vérifie : CD-FMT-051
    #[test]
    fn zip_extract() {
        let data = stored_zip();
        let z = Zip::parse(&data).unwrap();
        assert_eq!(z.extract(z.find("jeux/a.txt").unwrap()).unwrap(), b"hello", "stockée, champ extra local sauté");
        let big: Vec<u8> = (0..50_000u32).map(|i| (i % 7) as u8).collect();
        let packed = create(&[("disque.dsk", &big)]);
        assert!(packed.len() < 2_000, "deflate");
        let z = Zip::parse(&packed).unwrap();
        assert_eq!(z.entries[0].method, DEFLATE);
        assert_eq!(z.extract(&z.entries[0]).unwrap(), big);
        // CRC faux, chiffrement, méthode inconnue
        let mut bad = data.clone();
        bad[30 + 10 + 3] ^= 1;
        let z = Zip::parse(&bad).unwrap();
        assert_eq!(z.extract(&z.entries[0]), Err(FormatError::Corrupt("CRC ZIP")));
        let z = Zip::parse(&data).unwrap();
        let mut e = z.entries[0].clone();
        e.flags = 1;
        assert_eq!(z.extract(&e), Err(FormatError::Unsupported(ENCRYPTED)));
        e.flags = 0;
        e.method = 12; // bzip2
        assert_eq!(z.extract(&e), Err(FormatError::Unsupported(12)));
    }

    /// Vérifie : CD-FMT-052
    #[test]
    fn zip_replace() {
        let data = stored_zip();
        let z = Zip::parse(&data).unwrap();
        let disk = vec![0xE5u8; 10_000];
        let out = z.replace("jeux/a.txt", &disk).unwrap();
        let z2 = Zip::parse(&out).unwrap();
        assert_eq!(z2.entries.len(), 2, "remplacée, pas ajoutée");
        assert_eq!(z2.extract(z2.find("jeux/a.txt").unwrap()).unwrap(), disk);
        assert!(z2.find("jeux/").unwrap().is_dir(), "autre entrée recopiée");
        // ajout ; l'entrée existante garde ses données compressées
        let out2 = z2.replace("b.cdt", b"ZXTape!").unwrap();
        let z3 = Zip::parse(&out2).unwrap();
        assert_eq!(z3.entries.len(), 3);
        assert_eq!(z3.raw(&z3.entries[0]).unwrap(), z2.raw(&z2.entries[0]).unwrap());
        assert_eq!(z3.extract(z3.find("b.cdt").unwrap()).unwrap(), b"ZXTape!", "petite : stockée");
        assert_eq!(z3.find("b.cdt").unwrap().method, STORED);
    }
}

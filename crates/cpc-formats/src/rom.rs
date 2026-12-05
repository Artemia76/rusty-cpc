//! Fichiers ROM (conception : docs/cycle-en-v/04-conception/formats.md, CD-FMT-040).

/// Taille de l'en-tête AMSDOS.
pub const AMSDOS_HEADER: usize = 128;

/// Vrai si `d` commence par un en-tête AMSDOS valide (somme des octets 0 à 66 en 67-68, non nulle :
/// un début de fichier tout à zéro n'est pas un en-tête).
pub fn has_amsdos_header(d: &[u8]) -> bool {
    if d.len() < AMSDOS_HEADER {
        return false;
    }
    let sum = d[..67].iter().map(|&b| b as u16).fold(0u16, u16::wrapping_add);
    sum != 0 && sum == u16::from_le_bytes([d[67], d[68]])
}

/// Contenu de la ROM, sans l'en-tête AMSDOS s'il y en a un. CD-FMT-040.
pub fn strip_amsdos_header(d: &[u8]) -> &[u8] {
    if has_amsdos_header(d) {
        &d[AMSDOS_HEADER..]
    } else {
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;

    fn header(len: usize) -> Vec<u8> {
        let mut h = vec![0u8; AMSDOS_HEADER];
        h[1..12].copy_from_slice(b"MAXAM   ROM");
        h[18] = 2;
        h[64..67].copy_from_slice(&[(len & 0xFF) as u8, (len >> 8) as u8, 0]);
        let sum: u16 = h[..67].iter().map(|&b| b as u16).sum();
        h[67..69].copy_from_slice(&sum.to_le_bytes());
        h
    }

    /// Vérifie : CD-FMT-040
    #[test]
    fn amsdos_header() {
        let mut rom = vec![0u8; 0x4000];
        rom[0] = 1; // ROM d'arrière-plan
        rom[1] = 0xAA;
        let mut file = header(rom.len());
        file.extend_from_slice(&rom);
        assert!(has_amsdos_header(&file));
        assert_eq!(strip_amsdos_header(&file), &rom[..]);
        // sans en-tête : inchangé (une ROM commence par son type, pas par une somme juste)
        assert!(!has_amsdos_header(&vec![0u8; 0x4000]), "zéros : pas d'en-tête");
        let mut plain = rom.clone();
        plain[67] = 0x55;
        assert_eq!(strip_amsdos_header(&plain), &plain[..]);
        assert_eq!(strip_amsdos_header(&[1, 2, 3]), &[1, 2, 3]);
        // somme fausse : pris tel quel
        file[67] ^= 1;
        assert_eq!(strip_amsdos_header(&file).len(), 0x4000 + AMSDOS_HEADER);
    }
}

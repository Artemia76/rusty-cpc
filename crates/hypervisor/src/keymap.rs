//! Correspondance clavier hôte (usages HID) → matrice CPC.
//! Conception : docs/cycle-en-v/04-conception/clavier-desktop.md (CD-KMP).

/// Touche F12 de l'hôte : réservée à l'hyperviseur. CD-KMP-004.
pub const HID_MENU_KEY: u8 = 0x45;

/// Touches F1 à F12 de l'hôte (usages 0x3A à 0x45) : raccourcis de l'hyperviseur. CD-HOT-001.
pub fn is_hotkey(hid: u8) -> bool {
    (0x3A..=0x45).contains(&hid)
}

/// Position (ligne, bit) dans la matrice CPC pour un usage HID, en mode positionnel.
/// CD-KMP-001 à 003.
pub fn positional(hid: u8) -> Option<(u8, u8)> {
    Some(match hid {
        // Lettres (A = 0x04 … Z = 0x1D)
        0x04 => (8, 5), // A
        0x05 => (6, 6), // B
        0x06 => (7, 6), // C
        0x07 => (7, 5), // D
        0x08 => (7, 2), // E
        0x09 => (6, 5), // F
        0x0A => (6, 4), // G
        0x0B => (5, 4), // H
        0x0C => (4, 3), // I
        0x0D => (5, 5), // J
        0x0E => (4, 5), // K
        0x0F => (4, 4), // L
        0x10 => (4, 6), // M
        0x11 => (5, 6), // N
        0x12 => (4, 2), // O
        0x13 => (3, 3), // P
        0x14 => (8, 3), // Q
        0x15 => (6, 2), // R
        0x16 => (7, 4), // S
        0x17 => (6, 3), // T
        0x18 => (5, 2), // U
        0x19 => (6, 7), // V
        0x1A => (7, 3), // W
        0x1B => (7, 7), // X
        0x1C => (5, 3), // Y
        0x1D => (8, 7), // Z
        // Chiffres 1-9, 0
        0x1E => (8, 0),
        0x1F => (8, 1),
        0x20 => (7, 1),
        0x21 => (7, 0),
        0x22 => (6, 1),
        0x23 => (6, 0),
        0x24 => (5, 1),
        0x25 => (5, 0),
        0x26 => (4, 1),
        0x27 => (4, 0),
        // Ponctuation et touches d'édition. CD-KMP-002
        0x28 => (2, 2), // Entrée -> RETURN
        0x29 => (8, 2), // Échap -> ESC
        0x2A => (9, 7), // Retour arrière -> DEL
        0x2B => (8, 4), // Tab
        0x2C => (5, 7), // Espace
        0x2D => (3, 1), // - -> -
        0x2E => (3, 0), // = -> ^
        0x2F => (3, 2), // [ -> @
        0x30 => (2, 1), // ] -> [
        0x31 => (2, 3), // \ (US) -> ]
        0x32 => (2, 3), // # (ISO) -> ]
        0x33 => (3, 5), // ; -> :
        0x34 => (3, 4), // ' -> ;
        0x36 => (4, 7), // ,
        0x37 => (3, 7), // .
        0x38 => (3, 6), // /
        0x39 => (8, 6), // Verr. Maj -> CAPS LOCK
        0x64 => (2, 6), // \ (ISO) -> \
        // Édition et curseurs
        0x4C => (2, 0), // Suppr -> CLR
        0x4D => (1, 1), // Fin -> COPY
        0x4F => (0, 1), // Droite
        0x50 => (1, 0), // Gauche
        0x51 => (0, 2), // Bas
        0x52 => (0, 0), // Haut
        // Pavé numérique : f0-f9, f., ENTER
        0x58 => (0, 6), // Entrée du pavé -> ENTER
        0x59 => (1, 5),
        0x5A => (1, 6),
        0x5B => (0, 5),
        0x5C => (2, 4),
        0x5D => (1, 4),
        0x5E => (0, 4),
        0x5F => (1, 2),
        0x60 => (1, 3),
        0x61 => (0, 3),
        0x62 => (1, 7), // pavé 0 -> f0
        0x63 => (0, 7), // pavé . -> f.
        // Modificateurs
        0xE0 | 0xE4 => (2, 7), // Ctrl -> CONTROL
        0xE1 | 0xE5 => (2, 5), // Shift
        0xE2 => (1, 1),        // Alt gauche -> COPY
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpc_core::keys::{char_to_key, CLR, CONTROL, COPY, DEL, ENTER, ESC, RETURN, SHIFT};

    fn same_as_char(hid: u8, c: char) {
        let (l, b, _) = char_to_key(c).unwrap();
        assert_eq!(positional(hid), Some((l, b)), "HID {hid:#04X} -> {c:?}");
    }

    /// Vérifie : CD-KMP-001
    #[test]
    fn positional_letters_and_digits() {
        for (i, c) in ('a'..='z').enumerate() {
            same_as_char(0x04 + i as u8, c);
        }
        for (i, c) in "1234567890".chars().enumerate() {
            same_as_char(0x1E + i as u8, c);
        }
    }

    /// Vérifie : CD-KMP-002
    #[test]
    fn positional_punctuation() {
        same_as_char(0x2D, '-');
        same_as_char(0x2E, '^');
        same_as_char(0x2F, '@');
        same_as_char(0x30, '[');
        same_as_char(0x32, ']');
        same_as_char(0x33, ':');
        same_as_char(0x34, ';');
        same_as_char(0x36, ',');
        same_as_char(0x37, '.');
        same_as_char(0x38, '/');
        same_as_char(0x64, '\\');
        same_as_char(0x2C, ' ');
    }

    /// Vérifie : CD-KMP-003, CD-KMP-004
    #[test]
    fn special_keys() {
        assert_eq!(positional(0x28), Some(RETURN));
        assert_eq!(positional(0x58), Some(ENTER));
        assert_eq!(positional(0x29), Some(ESC));
        assert_eq!(positional(0x2A), Some(DEL));
        assert_eq!(positional(0x4C), Some(CLR));
        assert_eq!(positional(0xE0), Some(CONTROL));
        assert_eq!(positional(0xE1), Some(SHIFT));
        assert_eq!(positional(0xE2), Some(COPY));
        assert_eq!(positional(HID_MENU_KEY), None, "F12 réservée");
        for hid in 0x3A..=0x45 {
            assert!(is_hotkey(hid));
            assert_eq!(positional(hid), None, "F1 à F12 réservées");
        }
        assert!(!is_hotkey(0x39) && !is_hotkey(0x46));
    }
}

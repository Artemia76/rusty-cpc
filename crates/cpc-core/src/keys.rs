//! Positions des touches dans la matrice du clavier CPC (UK). CD-MAC-010.

/// Touches spéciales : (ligne, bit).
pub const SHIFT: (u8, u8) = (2, 5);
pub const CONTROL: (u8, u8) = (2, 7);
pub const RETURN: (u8, u8) = (2, 2);
pub const ENTER: (u8, u8) = (0, 6);
pub const ESC: (u8, u8) = (8, 2);
pub const DEL: (u8, u8) = (9, 7);
pub const COPY: (u8, u8) = (1, 1);
pub const CLR: (u8, u8) = (2, 0);
pub const TAB: (u8, u8) = (8, 4);
pub const CAPS_LOCK: (u8, u8) = (8, 6);
pub const SPACE: (u8, u8) = (5, 7);
/// Touches f1 et f2 du pavé numérique (menu de la cartouche des Plus).
pub const F1: (u8, u8) = (1, 5);
pub const F2: (u8, u8) = (1, 6);
pub const CUR_UP: (u8, u8) = (0, 0);
pub const CUR_RIGHT: (u8, u8) = (0, 1);
pub const CUR_DOWN: (u8, u8) = (0, 2);
pub const CUR_LEFT: (u8, u8) = (1, 0);

/// Caractère non décalé de chaque position (ligne, bit), \0 si non imprimable.
/// Grille caractère par caractère, alignée sur la matrice du clavier.
#[allow(clippy::byte_char_slices)]
const UNSHIFTED: [[u8; 8]; 10] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, b'[', b'\r', b']', 0, 0, b'\\', 0],
    [b'^', b'-', b'@', b'p', b';', b':', b'/', b'.'],
    [b'0', b'9', b'o', b'i', b'l', b'k', b'm', b','],
    [b'8', b'7', b'u', b'y', b'h', b'j', b'n', b' '],
    [b'6', b'5', b'r', b't', b'g', b'f', b'b', b'v'],
    [b'4', b'3', b'e', b'w', b's', b'd', b'c', b'x'],
    [b'1', b'2', 0, b'q', b'\t', b'a', 0, b'z'],
    [0, 0, 0, 0, 0, 0, 0, 0],
];

/// Caractère obtenu avec Shift.
#[allow(clippy::byte_char_slices)]
const SHIFTED: [[u8; 8]; 10] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, b'{', 0, b'}', 0, 0, b'`', 0],
    [b'\xA3', b'=', b'|', b'P', b'+', b'*', b'?', b'>'],
    [b'_', b')', b'O', b'I', b'L', b'K', b'M', b'<'],
    [b'(', b'\'', b'U', b'Y', b'H', b'J', b'N', 0],
    [b'&', b'%', b'R', b'T', b'G', b'F', b'B', b'V'],
    [b'$', b'#', b'E', b'W', b'S', b'D', b'C', b'X'],
    [b'!', b'"', 0, b'Q', 0, b'A', 0, b'Z'],
    [0, 0, 0, 0, 0, 0, 0, 0],
];

/// Touche correspondant à un caractère : (ligne, bit, shift).
pub fn char_to_key(c: char) -> Option<(u8, u8, bool)> {
    if c == '\n' {
        return Some((RETURN.0, RETURN.1, false));
    }
    let b = u8::try_from(c as u32).ok()?;
    if b == 0 {
        return None;
    }
    for line in 0..10u8 {
        for bit in 0..8u8 {
            if UNSHIFTED[line as usize][bit as usize] == b {
                return Some((line, bit, false));
            }
            if SHIFTED[line as usize][bit as usize] == b {
                return Some((line, bit, true));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-MAC-010
    #[test]
    fn char_to_key_table() {
        assert_eq!(char_to_key('a'), Some((8, 5, false)));
        assert_eq!(char_to_key('A'), Some((8, 5, true)));
        assert_eq!(char_to_key('+'), Some((3, 4, true)));
        assert_eq!(char_to_key('2'), Some((8, 1, false)));
        assert_eq!(char_to_key(' '), Some(SPACE).map(|(l, b)| (l, b, false)));
        assert_eq!(char_to_key('\n'), Some((2, 2, false)));
        assert_eq!(char_to_key('"'), Some((8, 1, true)));
        assert_eq!(char_to_key('é'), None);
        // tous les caractères ASCII imprimables usuels ont une touche
        for c in "abcdefghijklmnopqrstuvwxyz0123456789 ,.;:+-*/=()\"'<>?!".chars() {
            assert!(char_to_key(c).is_some(), "{c}");
        }
    }
}

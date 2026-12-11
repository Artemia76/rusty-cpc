//! Codes des touches et manettes evdev (CD-PI-009, CD-PI-010).

use host_common::pad::Role;

/// Usage HID (page 7) → code Linux `KEY_*`, de 0x00 à 0x65 : table `hid_keyboard` du noyau
/// (`drivers/hid/hid-input.c`). 0 : sans touche.
const HID_TO_KEY: [u8; 0x66] = [
    0, 0, 0, 0, 30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, // 0x00 : a b c … l
    50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44, 2, 3, // 0x10 : m … z 1 2
    4, 5, 6, 7, 8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, // 0x20 : 3 … 0 Entrée Échap ← Tab Espace - = [
    27, 43, 43, 39, 40, 41, 51, 52, 53, 58, 59, 60, 61, 62, 63, 64, // 0x30 : ] \ # ; ' ` , . / Verr.Maj F1…F6
    65, 66, 67, 68, 87, 88, 99, 70, 119, 110, 102, 104, 111, 107, 109, 106, // 0x40 : F7…F12 Impr Défil Pause Ins Début PgPréc Suppr Fin PgSuiv →
    105, 108, 103, 69, 98, 55, 74, 78, 96, 79, 80, 81, 75, 76, 77, 71, // 0x50 : ← ↓ ↑ VerrNum pavé / * - + Entrée 1 2 3 4 5 6 7
    72, 73, 82, 83, 86, 127, // 0x60 : pavé 8 9 0 . ; touche 102 (< >) ; Menu
];

/// Modificateurs : usages HID 0xE0 à 0xE7 (Ctrl, Maj, Alt, Méta gauches puis droits).
const MOD_KEYS: [u8; 8] = [29, 42, 56, 125, 97, 54, 100, 126];

/// Code Linux → usage HID, l'inverse des tables ci-dessus. Pour `KEY_BACKSLASH`, que le noyau
/// donne pour deux usages, c'est 0x31 (comme SDL sur PC). CD-PI-009.
const KEY_TO_HID: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut hid = HID_TO_KEY.len();
    while hid > 4 {
        hid -= 1;
        let k = HID_TO_KEY[hid];
        if k != 0 {
            t[k as usize] = hid as u8;
        }
    }
    let mut i = 0;
    while i < MOD_KEYS.len() {
        t[MOD_KEYS[i] as usize] = 0xE0 + i as u8;
        i += 1;
    }
    t
};

/// Usage HID d'un code `KEY_*`, s'il en a un. CD-PI-009.
pub fn evdev_to_hid(code: u16) -> Option<u8> {
    KEY_TO_HID.get(code as usize).copied().filter(|&h| h != 0)
}

/// Codes Linux utiles aux manettes.
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const ABS_HAT0X: u16 = 0x10;
pub const ABS_HAT0Y: u16 = 0x11;
pub const BTN_SOUTH: u16 = 0x130;
pub const BTN_EAST: u16 = 0x131;
pub const BTN_NORTH: u16 = 0x133;
pub const BTN_WEST: u16 = 0x134;
pub const BTN_SELECT: u16 = 0x13A;
pub const BTN_START: u16 = 0x13B;
pub const BTN_MODE: u16 = 0x13C;
/// Premier bouton d'un joystick (`BTN_TRIGGER`) et son voisin (`BTN_THUMB`).
pub const BTN_TRIGGER: u16 = 0x120;
pub const BTN_THUMB: u16 = 0x121;
pub const BTN_DPAD_UP: u16 = 0x220;
pub const BTN_DPAD_DOWN: u16 = 0x221;
pub const BTN_DPAD_LEFT: u16 = 0x222;
pub const BTN_DPAD_RIGHT: u16 = 0x223;

/// Rôle d'un bouton de manette evdev, par position (comme SDL). CD-PI-010, CD-PAD-001.
pub fn evdev_role(code: u16) -> Option<Role> {
    Some(match code {
        BTN_SOUTH | BTN_WEST | BTN_TRIGGER => Role::Fire1,
        BTN_EAST | BTN_NORTH | BTN_THUMB => Role::Fire2,
        BTN_START | BTN_MODE => Role::Menu,
        BTN_SELECT => Role::Select,
        BTN_DPAD_UP => Role::Up,
        BTN_DPAD_DOWN => Role::Down,
        BTN_DPAD_LEFT => Role::Left,
        BTN_DPAD_RIGHT => Role::Right,
        _ => return None,
    })
}

/// Axe d'une manette evdev : `Some(vertical)` pour le stick gauche et la croix (hat). CD-PI-010.
pub fn evdev_axis(code: u16) -> Option<bool> {
    match code {
        ABS_X | ABS_HAT0X => Some(false),
        ABS_Y | ABS_HAT0Y => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PI-009
    #[test]
    fn evdev_to_hid_table() {
        // KEY_A, KEY_Z, KEY_1, KEY_0, KEY_ENTER, KEY_ESC, KEY_SPACE
        for (key, hid) in [(30, 0x04), (44, 0x1D), (2, 0x1E), (11, 0x27), (28, 0x28), (1, 0x29), (57, 0x2C)] {
            assert_eq!(evdev_to_hid(key), Some(hid), "KEY {key}");
        }
        // F1, F10, F11, F12
        assert_eq!(evdev_to_hid(59), Some(0x3A));
        assert_eq!(evdev_to_hid(68), Some(0x43));
        assert_eq!(evdev_to_hid(87), Some(0x44));
        assert_eq!(evdev_to_hid(88), Some(0x45));
        // pavé numérique : Verr Num, 7, 0, ., Entrée
        assert_eq!(evdev_to_hid(69), Some(0x53));
        assert_eq!(evdev_to_hid(71), Some(0x5F));
        assert_eq!(evdev_to_hid(82), Some(0x62));
        assert_eq!(evdev_to_hid(83), Some(0x63));
        assert_eq!(evdev_to_hid(96), Some(0x58));
        // flèches, touche 102 (< > des claviers AZERTY), barre oblique inverse
        assert_eq!(evdev_to_hid(103), Some(0x52));
        assert_eq!(evdev_to_hid(105), Some(0x50));
        assert_eq!(evdev_to_hid(86), Some(0x64));
        assert_eq!(evdev_to_hid(43), Some(0x31));
        // modificateurs : Ctrl gauche, Maj gauche, Maj droite, AltGr
        assert_eq!(evdev_to_hid(29), Some(0xE0));
        assert_eq!(evdev_to_hid(42), Some(0xE1));
        assert_eq!(evdev_to_hid(54), Some(0xE5));
        assert_eq!(evdev_to_hid(100), Some(0xE6));
        // inconnus : KEY_RESERVED, KEY_POWER, au-delà de la table
        assert_eq!(evdev_to_hid(0), None);
        assert_eq!(evdev_to_hid(116), None);
        assert_eq!(evdev_to_hid(0x2FF), None);
        // chaque usage de 0x04 à 0x65 revient sur lui-même, sauf 0x32 (même touche Linux que 0x31)
        for (hid, &key) in HID_TO_KEY.iter().enumerate().skip(4) {
            if hid != 0x32 {
                assert_eq!(evdev_to_hid(key as u16), Some(hid as u8), "usage {hid:#x}");
            }
        }
    }

    /// Vérifie : CD-PI-010
    #[test]
    fn evdev_roles() {
        for (code, role) in [
            (BTN_SOUTH, Role::Fire1),
            (BTN_WEST, Role::Fire1),
            (BTN_TRIGGER, Role::Fire1),
            (BTN_EAST, Role::Fire2),
            (BTN_NORTH, Role::Fire2),
            (BTN_THUMB, Role::Fire2),
            (BTN_START, Role::Menu),
            (BTN_MODE, Role::Menu),
            (BTN_SELECT, Role::Select),
            (BTN_DPAD_UP, Role::Up),
            (BTN_DPAD_RIGHT, Role::Right),
        ] {
            assert_eq!(evdev_role(code), Some(role), "{code:#x}");
        }
        assert_eq!(evdev_role(0x13D), None, "BTN_THUMBL sans rôle");
        assert_eq!(evdev_axis(ABS_X), Some(false));
        assert_eq!(evdev_axis(ABS_HAT0Y), Some(true));
        assert_eq!(evdev_axis(0x03), None, "stick droit ignoré");
    }
}

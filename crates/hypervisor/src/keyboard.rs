//! Clavier : modes positionnel et symbolique, agencements de l'hôte, joystick.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-KBD).

use crate::config::{KbMode, Layout};
use crate::keymap::positional;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use cpc_core::keys::{char_to_key, CLR, COPY, CUR_DOWN, CUR_LEFT, CUR_RIGHT, CUR_UP, SHIFT};
use platform_api::{InputEvent, PAD_SELECT};

/// Début de la table « normale » du firmware, identique dans toutes les langues. CD-KBD-001.
const TABLE_PREFIX: [u8; 17] =
    [0xF0, 0xF3, 0xF1, 0x89, 0x86, 0x83, 0x8B, 0x8A, 0xF2, 0xE0, 0x87, 0x88, 0x85, 0x81, 0x82, 0x80, 0x10];
const KEYS: usize = 80;
/// Les touches 72 à 79 sont celles du joystick : jamais choisies pour un caractère.
const TYPING_KEYS: usize = 72;

const HID_LSHIFT: u8 = 0xE1;
const HID_RSHIFT: u8 = 0xE5;
const HID_RCTRL: u8 = 0xE4;
const HID_ALTGR: u8 = 0xE6;
const HID_NUM_LOCK: u8 = 0x53;

/// Jeu de caractères national de la ROM. CD-KBD-002.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charset {
    English,
    French,
    Swedish,
    /// ñ et Ñ (codes &AB et &A1) sur la touche 29. CD-KBD-002.
    Spanish,
}

/// Tables de traduction du firmware (80 touches, normale et SHIFT). CD-KBD-001.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RomTables {
    pub normal: [u8; KEYS],
    pub shift: [u8; KEYS],
}

impl RomTables {
    pub fn find(os_rom: &[u8]) -> Option<RomTables> {
        let at = os_rom.windows(TABLE_PREFIX.len()).position(|w| w == TABLE_PREFIX)?;
        let t = os_rom.get(at..at + 2 * KEYS)?;
        Some(RomTables { normal: t[..KEYS].try_into().ok()?, shift: t[KEYS..].try_into().ok()? })
    }

    pub fn charset(&self) -> Charset {
        if self.normal[64] == b'&' && self.normal[65] == b'{' {
            Charset::French
        } else if self.normal[17] == b'~' {
            Charset::Swedish
        } else if self.normal[29] == 0xAB {
            Charset::Spanish
        } else {
            Charset::English
        }
    }

    /// Touche CPC (numéro, SHIFT) qui produit l'octet `b`. CD-KBD-004.
    pub fn key_for(&self, b: u8) -> Option<(usize, bool)> {
        if let Some(k) = self.normal[..TYPING_KEYS].iter().position(|&x| x == b) {
            return Some((k, false));
        }
        self.shift[..TYPING_KEYS].iter().position(|&x| x == b).map(|k| (k, true))
    }
}

/// Caractère de l'hôte → octet du CPC selon le jeu national. CD-KBD-002.
pub fn cpc_byte(c: char, cs: Charset) -> Option<u8> {
    const FR: [(char, u8); 7] =
        [('à', b'@'), ('ç', b'\\'), ('é', b'{'), ('ù', b'|'), ('è', b'}'), ('°', b'['), ('§', b']')];
    const SV: [(char, u8); 10] = [
        ('Ä', b'['),
        ('Ö', b'\\'),
        ('Å', b']'),
        ('ä', b'{'),
        ('ö', b'|'),
        ('å', b'}'),
        ('é', b'`'),
        ('ü', b'~'),
        ('É', b'@'),
        ('Ü', b'^'),
    ];
    const ES: [(char, u8); 2] = [('ñ', 0xAB), ('Ñ', 0xA1)];
    let table: &[(char, u8)] = match cs {
        Charset::English => &[('£', 0xA3)],
        Charset::French => &FR,
        Charset::Swedish => &SV,
        Charset::Spanish => &ES,
    };
    if let Some(&(_, b)) = table.iter().find(|(x, _)| *x == c) {
        return Some(b);
    }
    // Les codes ASCII remplacés par une lettre nationale ne sont plus disponibles.
    if c.is_ascii() && !c.is_ascii_control() && !table.iter().any(|&(_, b)| b == c as u8) {
        return Some(c as u8);
    }
    None
}

fn letter(hid: u8) -> Option<char> {
    (0x04..=0x1D).contains(&hid).then(|| (b'a' + hid - 0x04) as char)
}

/// Caractère produit par une touche de l'hôte. CD-KBD-003.
pub fn host_char(layout: Layout, hid: u8, shift: bool, altgr: bool) -> Option<char> {
    if hid == 0x2C {
        return Some(' ');
    }
    // (usage, normal, shift, AltGr) ; '\0' = rien
    type Row = (u8, char, char, char);
    const US: [Row; 22] = [
        (0x1E, '1', '!', '\0'),
        (0x1F, '2', '@', '\0'),
        (0x20, '3', '#', '\0'),
        (0x21, '4', '$', '\0'),
        (0x22, '5', '%', '\0'),
        (0x23, '6', '^', '\0'),
        (0x24, '7', '&', '\0'),
        (0x25, '8', '*', '\0'),
        (0x26, '9', '(', '\0'),
        (0x27, '0', ')', '\0'),
        (0x2D, '-', '_', '\0'),
        (0x2E, '=', '+', '\0'),
        (0x2F, '[', '{', '\0'),
        (0x30, ']', '}', '\0'),
        (0x31, '\\', '|', '\0'),
        (0x32, '\\', '|', '\0'),
        (0x33, ';', ':', '\0'),
        (0x34, '\'', '"', '\0'),
        (0x35, '`', '~', '\0'),
        (0x36, ',', '<', '\0'),
        (0x37, '.', '>', '\0'),
        (0x38, '/', '?', '\0'),
    ];
    const UK: [Row; 22] = [
        (0x1E, '1', '!', '\0'),
        (0x1F, '2', '"', '\0'),
        (0x20, '3', '£', '\0'),
        (0x21, '4', '$', '€'),
        (0x22, '5', '%', '\0'),
        (0x23, '6', '^', '\0'),
        (0x24, '7', '&', '\0'),
        (0x25, '8', '*', '\0'),
        (0x26, '9', '(', '\0'),
        (0x27, '0', ')', '\0'),
        (0x2D, '-', '_', '\0'),
        (0x2E, '=', '+', '\0'),
        (0x2F, '[', '{', '\0'),
        (0x30, ']', '}', '\0'),
        (0x32, '#', '~', '\0'),
        (0x33, ';', ':', '\0'),
        (0x34, '\'', '@', '\0'),
        (0x35, '`', '¬', '\0'),
        (0x36, ',', '<', '\0'),
        (0x37, '.', '>', '\0'),
        (0x38, '/', '?', '\0'),
        (0x64, '\\', '|', '\0'),
    ];
    const FR: [Row; 23] = [
        (0x1E, '&', '1', '\0'),
        (0x1F, 'é', '2', '~'),
        (0x20, '"', '3', '#'),
        (0x21, '\'', '4', '{'),
        (0x22, '(', '5', '['),
        (0x23, '-', '6', '|'),
        (0x24, 'è', '7', '`'),
        (0x25, '_', '8', '\\'),
        (0x26, 'ç', '9', '^'),
        (0x27, 'à', '0', '@'),
        (0x2D, ')', '°', ']'),
        (0x2E, '=', '+', '}'),
        (0x2F, '^', '¨', '\0'),
        (0x30, '$', '£', '¤'),
        (0x31, '*', 'µ', '\0'),
        (0x32, '*', 'µ', '\0'),
        (0x33, 'm', 'M', '\0'),
        (0x34, 'ù', '%', '\0'),
        (0x10, ',', '?', '\0'),
        (0x36, ';', '.', '\0'),
        (0x37, ':', '/', '\0'),
        (0x38, '!', '§', '\0'),
        (0x64, '<', '>', '\0'),
    ];
    const DE: [Row; 24] = [
        (0x1E, '1', '!', '\0'),
        (0x1F, '2', '"', '²'),
        (0x20, '3', '§', '³'),
        (0x21, '4', '$', '\0'),
        (0x22, '5', '%', '\0'),
        (0x23, '6', '&', '\0'),
        (0x24, '7', '/', '{'),
        (0x25, '8', '(', '['),
        (0x26, '9', ')', ']'),
        (0x27, '0', '=', '}'),
        (0x2D, 'ß', '?', '\\'),
        (0x2E, '´', '`', '\0'),
        (0x2F, 'ü', 'Ü', '\0'),
        (0x30, '+', '*', '~'),
        (0x32, '#', '\'', '\0'),
        (0x33, 'ö', 'Ö', '\0'),
        (0x34, 'ä', 'Ä', '\0'),
        (0x35, '^', '°', '\0'),
        (0x36, ',', ';', '\0'),
        (0x37, '.', ':', '\0'),
        (0x38, '-', '_', '\0'),
        (0x64, '<', '>', '|'),
        (0x14, 'q', 'Q', '@'),
        (0x08, 'e', 'E', '€'),
    ];
    let rows: &[Row] = match layout {
        Layout::Us | Layout::Auto => &US,
        Layout::Uk => &UK,
        Layout::Fr => &FR,
        Layout::De => &DE,
    };
    if let Some(&(_, n, s, a)) = rows.iter().find(|r| r.0 == hid) {
        let c = if altgr {
            a
        } else if shift {
            s
        } else {
            n
        };
        return (c != '\0').then_some(c);
    }
    if altgr {
        return None;
    }
    // Lettres, avec les permutations de l'AZERTY et du QWERTZ.
    let l = letter(hid)?;
    let l = match (layout, l) {
        (Layout::Fr, 'a') => 'q',
        (Layout::Fr, 'q') => 'a',
        (Layout::Fr, 'w') => 'z',
        (Layout::Fr, 'z') => 'w',
        (Layout::De, 'y') => 'z',
        (Layout::De, 'z') => 'y',
        (_, l) => l,
    };
    Some(if shift { l.to_ascii_uppercase() } else { l })
}

/// Touche CPC (ligne, bit) et SHIFT imposé (mode symbolique, opérateurs du pavé).
type Mapping = ((u8, u8), Option<bool>);

/// Durée minimale (µs) d'un appui, et avance du SHIFT imposé sur sa touche : un peu plus d'une
/// trame, pour que le firmware (une lecture par trame) les voie toujours. CD-KBD-004, CD-KBD-007.
pub const HOLD_US: u64 = 20_968;

/// Événement à appliquer à un instant de l'horloge du clavier. CD-KBD-011.
#[derive(Clone, Copy, Debug)]
struct Pending {
    at: u64,
    ev: InputEvent,
    num_lock: Option<bool>,
}

/// Touche CPC tenue pour une touche de l'hôte.
#[derive(Clone, Copy, Debug)]
struct Held {
    hid: u8,
    key: (u8, u8),
    /// SHIFT du CPC imposé tant que la touche est tenue (mode symbolique).
    shift: Option<bool>,
    /// Début de l'appui ; retardé de `HOLD_US` si SHIFT change, le temps que le firmware le voie. CD-KBD-004.
    from: u64,
    /// Fin de l'appui, une fois la touche relâchée. CD-KBD-007.
    until: Option<u64>,
}

/// État du clavier et des joysticks du CPC vu depuis l'hôte.
pub struct Keyboard {
    pub layout: Layout,
    pub mode: KbMode,
    pub joy_keys: bool,
    tables: Option<RomTables>,
    held: Vec<Held>,
    /// Horloge du clavier : µs émulées depuis le début de la session.
    pub now: u64,
    /// Événements datés pas encore arrivés, dans l'ordre. CD-KBD-011.
    pending: VecDeque<Pending>,
    /// Dernier état de SHIFT appliqué au CPC.
    last_shift: bool,
    host_shift: u8,
    altgr: bool,
    /// Lignes 9 (manette 0) et 6 (manette 1).
    pads: [u8; 2],
    /// Select de chaque manette : touche Espace (CD-KBD-006).
    pad_space: [bool; 2],
    joy_from_keys: u8,
    /// Verr Num de l'hôte (CD-API-004, CD-KBD-008).
    pub num_lock: bool,
}

impl Keyboard {
    pub fn new(layout: Layout, mode: KbMode, joy_keys: bool) -> Self {
        Keyboard {
            layout,
            mode,
            joy_keys,
            tables: None,
            held: Vec::new(),
            now: 0,
            pending: VecDeque::new(),
            last_shift: false,
            host_shift: 0,
            altgr: false,
            pads: [0; 2],
            pad_space: [false; 2],
            joy_from_keys: 0,
            num_lock: true,
        }
    }

    /// Lit les tables de la ROM de l'OS de la machine courante.
    pub fn set_rom(&mut self, os_rom: &[u8]) {
        self.tables = RomTables::find(os_rom);
    }

    pub fn charset(&self) -> Option<Charset> {
        self.tables.as_ref().map(RomTables::charset)
    }

    /// Tout relâcher (pause, changement de machine).
    pub fn release_all(&mut self) {
        self.held.clear();
        self.pending.clear();
        self.host_shift = 0;
        self.altgr = false;
        self.pads = [0; 2];
        self.pad_space = [false; 2];
        self.joy_from_keys = 0;
    }

    /// La touche commande le joystick (appliquée sans attendre, comme les manettes).
    pub fn is_joy(&self, hid: u8) -> bool {
        self.joy_bit(hid).is_some()
    }

    /// Événement à appliquer `offset` µs après `now`, avec l'état de Verr Num de l'hôte s'il est
    /// connu. CD-KBD-011.
    pub fn schedule(&mut self, ev: InputEvent, offset: u64, num_lock: Option<bool>) {
        let last = self.pending.back().map_or(0, |p| p.at);
        self.pending.push_back(Pending { at: (self.now + offset).max(last), ev, num_lock });
    }

    /// Prochain instant, après `now`, où la matrice peut changer.
    pub fn next_change(&self) -> Option<u64> {
        let keys = self.held.iter().flat_map(|h| [Some(h.from), h.until]).flatten();
        keys.chain(self.pending.front().map(|p| p.at)).filter(|&t| t > self.now).min()
    }

    fn joy_bit(&self, hid: u8) -> Option<u8> {
        if !self.joy_keys {
            return None;
        }
        Some(match hid {
            0x52 => 0x01,
            0x51 => 0x02,
            0x50 => 0x04,
            0x4F => 0x08,
            HID_RCTRL => 0x10,
            HID_RSHIFT => 0x20,
            _ => return None,
        })
    }

    /// Touche CPC (et SHIFT imposé) qui produit un caractère : tables de la ROM, sinon clavier anglais.
    fn char_key(&self, c: char) -> Option<Mapping> {
        match &self.tables {
            Some(t) => {
                let (k, s) = t.key_for(cpc_byte(c, t.charset())?)?;
                Some((((k / 8) as u8, (k % 8) as u8), Some(s)))
            }
            None => char_to_key(c).map(|(l, b, s)| ((l, b), Some(s))),
        }
    }

    /// Correspondance symbolique d'une touche de l'hôte. CD-KBD-004.
    fn symbolic(&self, hid: u8) -> Option<Mapping> {
        let shift = self.host_shift != 0;
        if let Some(c) = host_char(self.layout, hid, shift, self.altgr) {
            return self.char_key(c);
        }
        positional(hid).map(|k| (k, None))
    }

    /// Pavé numérique, quel que soit le mode : `None` si la touche n'est pas du pavé ou suit
    /// la table positionnelle (chiffres avec Verr Num). CD-KBD-008.
    fn keypad(&self, hid: u8) -> Option<Option<Mapping>> {
        let op = match hid {
            0x54 => Some('/'),
            0x55 => Some('*'),
            0x56 => Some('-'),
            0x57 => Some('+'),
            _ => None,
        };
        if let Some(c) = op {
            return Some(self.char_key(c));
        }
        if self.num_lock || !(0x59..=0x63).contains(&hid) {
            return None;
        }
        Some(match hid {
            0x60 => Some(CUR_UP),
            0x5A => Some(CUR_DOWN),
            0x5C => Some(CUR_LEFT),
            0x5E => Some(CUR_RIGHT),
            0x5D => Some(COPY),
            0x63 => Some(CLR),
            _ => None,
        }
        .map(|k| (k, None)))
    }

    /// Applique un événement à l'instant `now`.
    pub fn event(&mut self, ev: InputEvent) {
        match ev {
            InputEvent::KeyDown(hid) => {
                if let Some(b) = self.joy_bit(hid) {
                    self.joy_from_keys |= b;
                    return;
                }
                if self.held.iter().any(|h| h.hid == hid && h.until.is_none()) {
                    return;
                }
                if hid == HID_NUM_LOCK {
                    self.num_lock = !self.num_lock;
                    return;
                }
                let mapped = if let Some(k) = self.keypad(hid) {
                    k
                } else {
                    match self.mode {
                    KbMode::Positional => positional(hid).map(|k| (k, None)),
                    KbMode::Symbolic => match hid {
                        HID_LSHIFT | HID_RSHIFT => {
                            self.host_shift |= 1 << (hid & 7);
                            return;
                        }
                        HID_ALTGR => {
                            self.altgr = true;
                            return;
                        }
                        _ => self.symbolic(hid),
                    },
                    }
                };
                if let Some((key, shift)) = mapped {
                    let wait = if shift.is_some_and(|s| s != self.last_shift) { HOLD_US } else { 0 };
                    self.held.push(Held { hid, key, shift, from: self.now + wait, until: None });
                }
            }
            InputEvent::KeyUp(hid) => {
                if let Some(b) = self.joy_bit(hid) {
                    self.joy_from_keys &= !b;
                    return;
                }
                match hid {
                    HID_LSHIFT | HID_RSHIFT => self.host_shift &= !(1 << (hid & 7)),
                    HID_ALTGR => self.altgr = false,
                    _ => {}
                }
                let now = self.now;
                if let Some(h) = self.held.iter_mut().find(|h| h.hid == hid && h.until.is_none()) {
                    h.until = Some(now.max(h.from + HOLD_US));
                }
            }
            InputEvent::Joystick { pad, state } => {
                if let Some(p) = self.pads.get_mut(pad as usize) {
                    *p = (state & 0x3F) as u8;
                    self.pad_space[pad as usize] = state & PAD_SELECT != 0;
                }
            }
            InputEvent::Quit => {}
        }
    }

    /// Applique les événements arrivés, puis donne la matrice à l'instant `now` (bit à 1 = touche
    /// appuyée). CD-KBD-004, 006, 007, 011.
    pub fn matrix(&mut self) -> [u8; 10] {
        while let Some(p) = self.pending.pop_front_if(|p| p.at <= self.now) {
            if let Some(n) = p.num_lock {
                self.num_lock = n;
            }
            self.event(p.ev);
            if let Some(n) = p.num_lock {
                self.num_lock = n;
            }
        }
        let now = self.now;
        self.held.retain(|h| h.until.is_none_or(|u| u > now));
        let mut m = [0u8; 10];
        for h in self.held.iter().filter(|h| h.from <= now) {
            m[h.key.0 as usize] |= 1 << h.key.1;
        }
        // SHIFT imposé par la dernière touche qui en demande un (les deux modes, CD-KBD-008),
        // sinon SHIFT de l'hôte en mode symbolique.
        let forced = self.held.iter().rev().find_map(|h| h.shift);
        let shift = match (forced, self.mode) {
            (Some(s), _) => Some(s),
            (None, KbMode::Symbolic) => Some(self.host_shift != 0),
            (None, KbMode::Positional) => None,
        };
        let bit = 1 << SHIFT.1;
        match shift {
            Some(true) => m[SHIFT.0 as usize] |= bit,
            Some(false) => m[SHIFT.0 as usize] &= !bit,
            None => {}
        }
        m[9] |= self.pads[0] | self.joy_from_keys;
        m[6] |= self.pads[1];
        // Select d'une manette : Espace (touche 47, ligne 5 bit 7)
        if self.pad_space.contains(&true) {
            m[5] |= 0x80;
        }
        self.last_shift = m[SHIFT.0 as usize] & (1 << SHIFT.1) != 0;
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use cpc_core::keys::{char_to_key, CONTROL, RETURN};

    /// ROM factice : tables anglaises (6128) recopiées depuis le firmware à l'adresse &1EEF.
    pub(crate) fn english_rom() -> Vec<u8> {
        let mut normal = [0xFFu8; KEYS];
        let mut shift = [0xFFu8; KEYS];
        normal[..17].copy_from_slice(&TABLE_PREFIX);
        shift[..17].copy_from_slice(&TABLE_PREFIX);
        for c in (0x20u8..0x7F).map(|b| b as char) {
            if let Some((l, b, s)) = char_to_key(c) {
                let k = l as usize * 8 + b as usize;
                if k < TYPING_KEYS {
                    if s {
                        shift[k] = c as u8;
                    } else {
                        normal[k] = c as u8;
                    }
                }
            }
        }
        shift[24] = 0xA3; // £
        let mut rom = vec![0u8; 0x4000];
        rom[0x1EEF..0x1EEF + KEYS].copy_from_slice(&normal);
        rom[0x1EEF + KEYS..0x1EEF + 2 * KEYS].copy_from_slice(&shift);
        rom
    }

    fn french_tables() -> RomTables {
        // Tables du 6128 français (relevées dans cpc6128f.rom), touches 17 à 71.
        let n = b"*\r#\x84\xff$\xff-)^p|m=:@\\oilk,;!}uyhjn ](rtgfbv'\"ezsdcx&{\xfca\tq\xfdw";
        let s = b"<\r>\x84\xff@\xff_[|P%M+/09OILK?.87UYHJN 65RTGFBV43EZSDCX12\xfcA\tQ\xfdW";
        let mut t = RomTables { normal: [0xFF; KEYS], shift: [0xFF; KEYS] };
        t.normal[..17].copy_from_slice(&TABLE_PREFIX);
        t.normal[17..72].copy_from_slice(n);
        t.shift[17..72].copy_from_slice(s);
        t
    }

    /// Vérifie : CD-KBD-001
    #[test]
    fn rom_tables_found() {
        let t = RomTables::find(&english_rom()).expect("tables");
        assert_eq!(t.normal[27], b'p');
        assert_eq!(t.shift[27], b'P');
        assert_eq!(t.key_for(b'2'), Some((65, false)));
        assert_eq!(t.key_for(b'+'), Some((28, true)));
        assert_eq!(RomTables::find(&[0u8; 0x4000]), None);
    }

    /// Vérifie : CD-KBD-002, sur les ROMs incluses (CD-ROM-001)
    #[test]
    fn charsets_of_included_roms() {
        for (file, cs) in [
            ("cpc464.rom", Charset::English),
            ("cpc664.rom", Charset::English),
            ("cpc6128.rom", Charset::English),
            ("cpc6128f.rom", Charset::French),
            ("cpc6128sp.rom", Charset::Spanish),
            // cartouches des Plus : le firmware est dans le bloc 0, d'un seul tenant
            ("AmstradPlus.v4.cpr", Charset::English),
            ("AmstradPlus.f4.cpr", Charset::French),
        ] {
            let t = RomTables::find(crate::roms::embedded(file).unwrap()).unwrap_or_else(|| panic!("{file}"));
            assert_eq!(t.charset(), cs, "{file}");
        }
        let sp = RomTables::find(crate::roms::embedded("cpc6128sp.rom").unwrap()).unwrap();
        assert_eq!((sp.key_for(0xAB), sp.key_for(0xA1)), (Some((29, false)), Some((29, true))), "ñ, Ñ");
    }

    /// Vérifie : CD-KBD-002
    #[test]
    fn national_charsets() {
        assert_eq!(RomTables::find(&english_rom()).unwrap().charset(), Charset::English);
        let fr = french_tables();
        assert_eq!(fr.charset(), Charset::French);
        let mut sv = RomTables::find(&english_rom()).unwrap();
        sv.normal[17] = b'~';
        assert_eq!(sv.charset(), Charset::Swedish);
        assert_eq!(cpc_byte('é', Charset::French), Some(b'{'));
        assert_eq!(cpc_byte('{', Charset::French), None, "code occupé par é");
        assert_eq!(cpc_byte('é', Charset::English), None);
        assert_eq!(cpc_byte('å', Charset::Swedish), Some(b'}'));
        assert_eq!(cpc_byte('£', Charset::English), Some(0xA3));
        assert_eq!(cpc_byte('a', Charset::Swedish), Some(b'a'));
        assert_eq!(cpc_byte('ñ', Charset::Spanish), Some(0xAB));
        assert_eq!(cpc_byte('Ñ', Charset::Spanish), Some(0xA1));
        assert_eq!(cpc_byte(';', Charset::Spanish), Some(b';'));
        // é sur le 6128 français : touche 65 (le « 2 » du clavier AZERTY), sans SHIFT
        assert_eq!(fr.key_for(b'{'), Some((65, false)));
        assert_eq!(fr.key_for(b'2'), Some((65, true)));
    }

    /// Vérifie : CD-KBD-003
    #[test]
    fn host_layouts() {
        assert_eq!(host_char(Layout::Us, 0x1F, true, false), Some('@'));
        assert_eq!(host_char(Layout::Uk, 0x1F, true, false), Some('"'));
        assert_eq!(host_char(Layout::Uk, 0x34, true, false), Some('@'));
        assert_eq!(host_char(Layout::Fr, 0x14, false, false), Some('a'), "touche A de l'AZERTY");
        assert_eq!(host_char(Layout::Fr, 0x04, true, false), Some('Q'));
        assert_eq!(host_char(Layout::Fr, 0x33, false, false), Some('m'));
        assert_eq!(host_char(Layout::Fr, 0x10, false, false), Some(','));
        assert_eq!(host_char(Layout::Fr, 0x1F, false, false), Some('é'));
        assert_eq!(host_char(Layout::Fr, 0x1F, true, false), Some('2'));
        assert_eq!(host_char(Layout::Fr, 0x27, false, true), Some('@'));
        assert_eq!(host_char(Layout::De, 0x1C, false, false), Some('z'));
        assert_eq!(host_char(Layout::De, 0x14, false, true), Some('@'));
        assert_eq!(host_char(Layout::De, 0x30, true, false), Some('*'));
        assert_eq!(host_char(Layout::Us, 0x2C, false, false), Some(' '));
        assert_eq!(host_char(Layout::Us, 0x28, false, false), None, "Entrée n'est pas un caractère");
    }

    impl Keyboard {
        /// Matrice vue par une lecture du firmware, puis avance d'une trame (un peu plus que `HOLD_US`).
        fn frame(&mut self) -> [u8; 10] {
            let m = self.matrix();
            self.now += 21_000;
            m
        }
    }

    /// Vérifie : CD-KBD-011, CD-KBD-007
    #[test]
    fn dated_events() {
        const A: (u8, u8) = (8, 5);
        let mut kb = Keyboard::new(Layout::Us, KbMode::Positional, false);
        kb.now = 1_000_000;
        // appui à +7 ms, relâché à +15 ms : tenu au moins HOLD_US
        kb.schedule(InputEvent::KeyDown(0x04), 7_000, None);
        kb.schedule(InputEvent::KeyUp(0x04), 15_000, None);
        assert!(!pressed(&kb.matrix(), A));
        assert_eq!(kb.next_change(), Some(1_007_000));
        kb.now = 1_006_999;
        assert!(!pressed(&kb.matrix(), A), "pas avant son instant");
        kb.now = 1_007_000;
        assert!(pressed(&kb.matrix(), A));
        assert_eq!(kb.next_change(), Some(1_015_000));
        kb.now = 1_015_000;
        assert!(pressed(&kb.matrix(), A));
        assert_eq!(kb.next_change(), Some(1_007_000 + HOLD_US));
        kb.now = 1_007_000 + HOLD_US;
        assert!(!pressed(&kb.matrix(), A));
        assert_eq!(kb.next_change(), None);
        // appui long : relâché à l'instant même
        kb.schedule(InputEvent::KeyDown(0x04), 0, None);
        kb.matrix();
        kb.now += 100_000;
        kb.schedule(InputEvent::KeyUp(0x04), 500, None);
        assert!(pressed(&kb.matrix(), A));
        kb.now += 500;
        assert!(!pressed(&kb.matrix(), A));
        // tout relâcher oublie aussi les événements en attente
        kb.schedule(InputEvent::KeyDown(0x04), 500, None);
        kb.release_all();
        kb.now += 1_000;
        assert_eq!((kb.matrix(), kb.next_change()), ([0; 10], None));
    }

    fn pressed(m: &[u8; 10], k: (u8, u8)) -> bool {
        m[k.0 as usize] & (1 << k.1) != 0
    }

    /// Vérifie : CD-KBD-004
    #[test]
    fn symbolic_typing() {
        let mut kb = Keyboard::new(Layout::Fr, KbMode::Symbolic, false);
        kb.set_rom(&english_rom());
        // AZERTY : Maj + touche « = » donne « + », SHIFT du CPC appuyé avec la touche ; du CPC
        kb.event(InputEvent::KeyDown(HID_LSHIFT));
        kb.event(InputEvent::KeyDown(0x2E));
        kb.frame(); // SHIFT d'abord (CD-KBD-004)
        let m = kb.frame();
        let (l, b, s) = char_to_key('+').unwrap();
        assert!(pressed(&m, (l, b)) && s && pressed(&m, SHIFT));
        kb.event(InputEvent::KeyUp(0x2E));
        kb.event(InputEvent::KeyUp(HID_LSHIFT));
        kb.frame();
        // AZERTY : Maj + « & » donne « 1 » : la touche 1 du CPC sans SHIFT
        kb.event(InputEvent::KeyDown(HID_LSHIFT));
        kb.event(InputEvent::KeyDown(0x1E));
        kb.frame();
        let m = kb.frame();
        assert!(pressed(&m, (8, 0)) && !pressed(&m, SHIFT), "SHIFT de l'hôte masqué");
        kb.event(InputEvent::KeyUp(0x1E));
        kb.frame();
        assert!(pressed(&kb.frame(), SHIFT), "état réel rétabli");
        kb.event(InputEvent::KeyUp(HID_LSHIFT));
        // Touches sans caractère : positionnelles ; caractère absent : rien
        kb.event(InputEvent::KeyDown(0x28));
        kb.event(InputEvent::KeyDown(0xE0));
        kb.event(InputEvent::KeyDown(0x1F)); // é : absent de la ROM anglaise
        let m = kb.frame();
        assert!(pressed(&m, RETURN) && pressed(&m, CONTROL));
        assert_eq!(m.iter().map(|x| x.count_ones()).sum::<u32>(), 2);
    }

    /// Vérifie : CD-KBD-004 — le firmware lit SHIFT avec une trame de retard
    #[test]
    fn forced_shift_precedes_key() {
        let mut kb = Keyboard::new(Layout::Fr, KbMode::Symbolic, false);
        kb.set_rom(&english_rom());
        kb.event(InputEvent::KeyDown(HID_LSHIFT));
        assert!(pressed(&kb.frame(), SHIFT));
        // Maj + « ; » de l'AZERTY = « . » : SHIFT relâché d'abord, la touche ensuite
        kb.event(InputEvent::KeyDown(0x36));
        let m = kb.frame();
        assert!(!pressed(&m, SHIFT) && !pressed(&m, (3, 7)), "trame 1 : SHIFT seul relâché");
        let m = kb.frame();
        assert!(!pressed(&m, SHIFT) && pressed(&m, (3, 7)), "trame 2 : « . »");
        // Appui bref (relâché avant la trame) : la touche est quand même vue
        kb.event(InputEvent::KeyUp(0x36));
        kb.frame();
        assert!(pressed(&kb.frame(), SHIFT));
        kb.event(InputEvent::KeyDown(0x37));
        kb.event(InputEvent::KeyUp(0x37));
        let m = kb.frame();
        assert!(!pressed(&m, SHIFT) && !pressed(&m, (3, 6)));
        let m = kb.frame();
        assert!(!pressed(&m, SHIFT) && pressed(&m, (3, 6)), "« / » appuyé une trame");
        assert!(!pressed(&kb.frame(), (3, 6)));
        // Même état de SHIFT : pas d'attente
        kb.event(InputEvent::KeyDown(0x10)); // Maj + « , » = « ? », SHIFT déjà appuyé
        assert!(pressed(&kb.frame(), (3, 6)));
    }

    /// Vérifie : CD-KBD-008, CD-API-004
    #[test]
    fn keypad_num_lock() {
        for mode in [KbMode::Positional, KbMode::Symbolic] {
            let mut kb = Keyboard::new(Layout::Fr, mode, false);
            kb.set_rom(&english_rom());
            assert!(kb.num_lock, "allumé au départ");
            kb.event(InputEvent::KeyDown(0x60)); // pavé 8
            assert!(pressed(&kb.frame(), (1, 3)), "Verr Num allumé : f8");
            kb.event(InputEvent::KeyUp(0x60));
            kb.frame();
            kb.event(InputEvent::KeyDown(HID_NUM_LOCK));
            kb.event(InputEvent::KeyUp(HID_NUM_LOCK));
            assert!(!kb.num_lock);
            for (hid, key) in [(0x60, CUR_UP), (0x5A, CUR_DOWN), (0x5C, CUR_LEFT), (0x5E, CUR_RIGHT), (0x5D, COPY), (0x63, CLR)] {
                kb.event(InputEvent::KeyDown(hid));
                let m = kb.frame();
                assert!(pressed(&m, key), "{mode:?} {hid:#x}");
                assert_eq!(m.iter().map(|x| x.count_ones()).sum::<u32>(), 1);
                kb.event(InputEvent::KeyUp(hid));
                kb.frame();
            }
            kb.event(InputEvent::KeyDown(0x5F)); // 7 = Origine : rien
            assert_eq!(kb.frame(), [0; 10]);
            kb.event(InputEvent::KeyUp(0x5F));
            kb.num_lock = true; // imposé par la plate-forme
            kb.event(InputEvent::KeyDown(0x62));
            assert!(pressed(&kb.frame(), (1, 7)), "f0");
        }
    }

    /// Vérifie : CD-KBD-008
    #[test]
    fn keypad_operators() {
        for mode in [KbMode::Positional, KbMode::Symbolic] {
            let mut kb = Keyboard::new(Layout::Us, mode, false);
            kb.set_rom(&english_rom());
            for c in ['+', '-', '*', '/'] {
                let hid = match c {
                    '/' => 0x54,
                    '*' => 0x55,
                    '-' => 0x56,
                    _ => 0x57,
                };
                let (l, b, s) = char_to_key(c).unwrap();
                kb.event(InputEvent::KeyDown(hid));
                let mut m = kb.frame();
                if !pressed(&m, (l, b)) {
                    m = kb.frame(); // SHIFT changé d'abord (CD-KBD-004)
                }
                assert!(pressed(&m, (l, b)), "{mode:?} {c}");
                assert_eq!(pressed(&m, SHIFT), s, "{mode:?} {c} SHIFT");
                kb.event(InputEvent::KeyUp(hid));
                kb.frame();
                kb.frame();
            }
        }
    }

    /// Vérifie : CD-KBD-005
    #[test]
    fn positional_mode() {
        let mut kb = Keyboard::new(Layout::Fr, KbMode::Positional, false);
        kb.set_rom(&english_rom());
        kb.event(InputEvent::KeyDown(HID_LSHIFT));
        kb.event(InputEvent::KeyDown(0x14)); // touche A de l'AZERTY = Q du CPC
        let m = kb.frame();
        assert!(pressed(&m, (8, 3)) && pressed(&m, SHIFT));
    }

    /// Vérifie : CD-KBD-006
    #[test]
    fn joystick_mapping() {
        let mut kb = Keyboard::new(Layout::Us, KbMode::Positional, false);
        kb.event(InputEvent::Joystick { pad: 0, state: 0x11 });
        kb.event(InputEvent::Joystick { pad: 1, state: 0x08 });
        let m = kb.frame();
        assert_eq!((m[9], m[6]), (0x11, 0x08));
        kb.event(InputEvent::KeyDown(0x52));
        assert!(pressed(&kb.frame(), (0, 0)), "sans l'option : curseur haut");
        kb.release_all();
        kb.joy_keys = true;
        kb.event(InputEvent::KeyDown(0x52));
        kb.event(InputEvent::KeyDown(HID_RCTRL));
        let m = kb.frame();
        assert_eq!(m[9], 0x11);
        assert_eq!(m[0] | m[2], 0, "ni curseur ni CONTROL");
        kb.event(InputEvent::KeyUp(0x52));
        assert_eq!(kb.frame()[9], 0x10);
        // Select (bit 7) : Espace ; le bit du menu (6) ne va pas au joystick
        kb.event(InputEvent::Joystick { pad: 1, state: 0x80 | 0x40 | 0x01 });
        let m = kb.frame();
        assert_eq!(m[5] & 0x80, 0x80, "Espace");
        assert_eq!(m[6], 0x01);
        kb.event(InputEvent::Joystick { pad: 1, state: 0 });
        assert_eq!(kb.frame()[5] & 0x80, 0);
    }

    /// Vérifie : CD-KBD-007
    #[test]
    fn short_press_latched() {
        let mut kb = Keyboard::new(Layout::Us, KbMode::Positional, false);
        kb.event(InputEvent::KeyDown(0x04));
        kb.event(InputEvent::KeyUp(0x04));
        assert!(pressed(&kb.frame(), (8, 5)), "vue une trame");
        assert!(!pressed(&kb.frame(), (8, 5)), "puis relâchée");
    }
}

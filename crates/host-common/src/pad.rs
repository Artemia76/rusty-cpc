//! Manettes, partie commune aux frontaux (CD-PAD-001 à 003) : rôles des boutons, état du
//! joystick et attribution des joysticks 0 et 1.

use platform_api::{PAD_DOWN, PAD_FIRE1, PAD_FIRE2, PAD_LEFT, PAD_MENU, PAD_RIGHT, PAD_SELECT, PAD_UP};

/// Rôle d'un bouton de manette. CD-PAD-001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Up,
    Down,
    Left,
    Right,
    Fire1,
    Fire2,
    Menu,
    Select,
}

impl Role {
    fn bit(self) -> u16 {
        match self {
            Role::Up => PAD_UP,
            Role::Down => PAD_DOWN,
            Role::Left => PAD_LEFT,
            Role::Right => PAD_RIGHT,
            Role::Fire1 => PAD_FIRE1,
            Role::Fire2 => PAD_FIRE2,
            Role::Menu => PAD_MENU,
            Role::Select => PAD_SELECT,
        }
    }
}

/// Un changement lu sur une manette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadInput {
    /// Axe (stick ou croix « hat ») horizontal ou vertical, avec sa course (`min`, `max`).
    Axis { vertical: bool, value: i32, min: i32, max: i32 },
    Button { role: Role, pressed: bool },
}

/// Nouvel état de la manette. CD-PAD-002.
pub fn pad_state(state: u16, input: PadInput) -> u16 {
    match input {
        PadInput::Axis { vertical, value, min, max } => {
            // au-delà du quart de la course depuis le centre ; une croix (hat) va de -1 à 1
            let centre = (min + max) / 2;
            let dead = ((max - min) / 4).max(0);
            let (neg, pos) = if vertical { (PAD_UP, PAD_DOWN) } else { (PAD_LEFT, PAD_RIGHT) };
            let dir = if value > centre + dead {
                pos
            } else if value < centre - dead {
                neg
            } else {
                0
            };
            state & !(neg | pos) | dir
        }
        PadInput::Button { role, pressed } => {
            if pressed {
                state | role.bit()
            } else {
                state & !role.bit()
            }
        }
    }
}

/// Attribution des joysticks 0 et 1 aux manettes, identifiées par une clé du frontal
/// (numéro SDL, chemin evdev…). CD-PAD-003.
#[derive(Debug)]
pub struct Slots<K> {
    slots: [Option<K>; 2],
}

impl<K: PartialEq> Default for Slots<K> {
    fn default() -> Self {
        Slots { slots: [None, None] }
    }
}

impl<K: PartialEq> Slots<K> {
    /// Manette branchée : premier joystick libre, ou `None` s'il n'y en a plus.
    pub fn attach(&mut self, key: K) -> Option<u8> {
        if let Some(n) = self.find(&key) {
            return Some(n);
        }
        let n = self.slots.iter().position(Option::is_none)?;
        self.slots[n] = Some(key);
        Some(n as u8)
    }

    /// Manette débranchée : son joystick, désormais libre (il faut alors envoyer un état 0).
    pub fn detach(&mut self, key: &K) -> Option<u8> {
        let n = self.find(key)?;
        self.slots[n as usize] = None;
        Some(n)
    }

    /// Joystick d'une manette.
    pub fn find(&self, key: &K) -> Option<u8> {
        self.slots.iter().position(|s| s.as_ref() == Some(key)).map(|n| n as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PAD-002
    #[test]
    fn pad_state_roles() {
        let axis = |vertical, value| PadInput::Axis { vertical, value, min: 0, max: 255 };
        let mut s = pad_state(0, axis(false, 0));
        assert_eq!(s, PAD_LEFT);
        s = pad_state(s, axis(true, 255));
        assert_eq!(s, PAD_LEFT | PAD_DOWN);
        s = pad_state(s, axis(false, 140));
        assert_eq!(s, PAD_DOWN, "zone morte autour du centre");
        // stick signé (SDL, evdev) et croix (hat) de -1 à 1
        assert_eq!(pad_state(0, PadInput::Axis { vertical: false, value: 30000, min: -32768, max: 32767 }), PAD_RIGHT);
        assert_eq!(pad_state(0, PadInput::Axis { vertical: true, value: -1, min: -1, max: 1 }), PAD_UP);
        // boutons
        let b = |role, pressed| PadInput::Button { role, pressed };
        let mut s = 0;
        for r in [Role::Fire1, Role::Fire2, Role::Menu, Role::Select, Role::Up] {
            s = pad_state(s, b(r, true));
        }
        assert_eq!(s, PAD_FIRE1 | PAD_FIRE2 | PAD_MENU | PAD_SELECT | PAD_UP);
        s = pad_state(s, b(Role::Fire1, false));
        s = pad_state(s, b(Role::Up, false));
        assert_eq!(s, PAD_FIRE2 | PAD_MENU | PAD_SELECT);
    }

    /// Vérifie : CD-PAD-003
    #[test]
    fn slots_assign_and_free() {
        let mut s = Slots::default();
        assert_eq!(s.attach("a"), Some(0));
        assert_eq!(s.attach("b"), Some(1));
        assert_eq!(s.attach("c"), None, "troisième manette ignorée");
        assert_eq!(s.attach("a"), Some(0), "déjà attribuée");
        assert_eq!(s.detach(&"a"), Some(0));
        assert_eq!(s.find(&"a"), None);
        assert_eq!(s.detach(&"a"), None);
        assert_eq!(s.attach("c"), Some(0), "joystick libéré repris");
        assert_eq!(s.find(&"b"), Some(1));
    }
}

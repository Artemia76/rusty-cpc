//! Manettes sur PC, par le GameController de SDL (correspondances des boutons intégrées à SDL).
//! CD-DSK-020 révisé, CD-PAD-001 à 003.

use host_common::pad::{pad_state, PadInput, Role, Slots};
use platform_api::InputEvent;
use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use sdl2::GameControllerSubsystem;

/// Rôle d'un bouton SDL, d'après sa position (A en bas, B à droite…). CD-PAD-001.
pub fn sdl_role(button: Button) -> Option<Role> {
    Some(match button {
        Button::A | Button::X => Role::Fire1,
        Button::B | Button::Y => Role::Fire2,
        Button::Start | Button::Guide => Role::Menu,
        Button::Back => Role::Select,
        Button::DPadUp => Role::Up,
        Button::DPadDown => Role::Down,
        Button::DPadLeft => Role::Left,
        Button::DPadRight => Role::Right,
        _ => return None,
    })
}

/// Axe du stick gauche : `Some(vertical)`, les autres axes sont ignorés.
pub fn sdl_axis(axis: Axis) -> Option<bool> {
    match axis {
        Axis::LeftX => Some(false),
        Axis::LeftY => Some(true),
        _ => None,
    }
}

struct Pad {
    id: u32,
    ctrl: GameController,
    state: u16,
}

/// Manettes ouvertes et joysticks attribués.
pub struct Pads {
    sub: GameControllerSubsystem,
    open: Vec<Pad>,
    slots: Slots<u32>,
}

impl Pads {
    pub fn new(sub: GameControllerSubsystem) -> Self {
        Pads { sub, open: Vec::new(), slots: Slots::default() }
    }

    /// Nom de la manette de chaque joystick.
    pub fn names(&self) -> [Option<String>; 2] {
        let name = |n: u8| self.open.iter().find(|p| self.slots.find(&p.id) == Some(n)).map(|p| p.ctrl.name());
        [name(0), name(1)]
    }

    /// Traduit un événement SDL de manette ; les autres événements sont ignorés.
    pub fn event(&mut self, e: &Event) -> Option<InputEvent> {
        match *e {
            Event::ControllerDeviceAdded { which, .. } => {
                let ctrl = self.sub.open(which).ok()?;
                let id = ctrl.instance_id();
                if self.open.iter().all(|p| p.id != id) && self.slots.attach(id).is_some() {
                    eprintln!("manette : {}", ctrl.name());
                    self.open.push(Pad { id, ctrl, state: 0 });
                }
                None
            }
            Event::ControllerDeviceRemoved { which, .. } => {
                self.open.retain(|p| p.id != which);
                let pad = self.slots.detach(&which)?;
                Some(InputEvent::Joystick { pad, state: 0 })
            }
            Event::ControllerButtonDown { which, button, .. } => self.change(which, PadInput::Button { role: sdl_role(button)?, pressed: true }),
            Event::ControllerButtonUp { which, button, .. } => self.change(which, PadInput::Button { role: sdl_role(button)?, pressed: false }),
            Event::ControllerAxisMotion { which, axis, value, .. } => self.change(
                which,
                PadInput::Axis { vertical: sdl_axis(axis)?, value: value.into(), min: i16::MIN.into(), max: i16::MAX.into() },
            ),
            _ => None,
        }
    }

    /// Nouvel état d'une manette, envoyé seulement s'il change (le stick bouge sans cesse).
    fn change(&mut self, id: u32, input: PadInput) -> Option<InputEvent> {
        let pad = self.slots.find(&id)?;
        let p = self.open.iter_mut().find(|p| p.id == id)?;
        let state = pad_state(p.state, input);
        if state == p.state {
            return None;
        }
        p.state = state;
        Some(InputEvent::Joystick { pad, state })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PAD-001 (SDL)
    #[test]
    fn sdl_roles() {
        assert_eq!(sdl_role(Button::A), Some(Role::Fire1));
        assert_eq!(sdl_role(Button::X), Some(Role::Fire1));
        assert_eq!(sdl_role(Button::B), Some(Role::Fire2));
        assert_eq!(sdl_role(Button::Y), Some(Role::Fire2));
        assert_eq!(sdl_role(Button::Start), Some(Role::Menu));
        assert_eq!(sdl_role(Button::Guide), Some(Role::Menu));
        assert_eq!(sdl_role(Button::Back), Some(Role::Select));
        assert_eq!(sdl_role(Button::DPadUp), Some(Role::Up));
        assert_eq!(sdl_role(Button::DPadRight), Some(Role::Right));
        assert_eq!(sdl_role(Button::LeftShoulder), None);
        assert_eq!(sdl_axis(Axis::LeftX), Some(false));
        assert_eq!(sdl_axis(Axis::LeftY), Some(true));
        assert_eq!(sdl_axis(Axis::RightX), None);
        assert_eq!(sdl_axis(Axis::TriggerLeft), None);
    }
}

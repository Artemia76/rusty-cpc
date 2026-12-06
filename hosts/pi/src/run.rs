//! Boucle de session et codes de fin du frontal Pi (CD-PI-007, CD-PI-011).

use host_common::pacer::Pacer;
use hypervisor::session::{Action, Session};
use platform_api::Platform;
use std::time::Instant;

/// Code de fin pour `rusty-init` : 0 éteint, 10 redémarre. CD-PI-011.
pub fn exit_code(a: Action) -> i32 {
    match a {
        Action::Reboot => 10,
        Action::Quit | Action::Continue => 0,
    }
}

/// Cadence de la boucle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// La présentation attend le balayage de l'écran à 50 Hz.
    Vsync,
    /// Écran sans mode à 50 Hz : cadence à l'horloge (CD-HCO-003).
    Clock,
    /// Essais : aussi vite que possible.
    None,
}

/// Fait tourner la session jusqu'à « Eteindre » ou « Redemarrer » (ou `frames` trames). Chaque trame
/// est présentée par `Session::frame` : en mode Vsync, la présentation attend le balayage et cadence
/// la boucle ; en mode Clock, `Pacer` règle l'attente. CD-PI-007.
pub fn run_loop<P: Platform>(s: &mut Session, p: &mut P, pace: Pace, frames: Option<u64>) -> Action {
    let mut pacer = Pacer::new(Instant::now());
    let mut n = 0u64;
    loop {
        let action = s.frame(p);
        if action != Action::Continue {
            return action;
        }
        n += 1;
        if frames.is_some_and(|f| n >= f) {
            return Action::Continue;
        }
        if pace == Pace::Clock {
            let low = s.audio_low(p);
            std::thread::sleep(pacer.next(Instant::now(), low));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PI-011
    #[test]
    fn exit_codes() {
        assert_eq!(exit_code(Action::Quit), 0);
        assert_eq!(exit_code(Action::Reboot), 10);
    }
}

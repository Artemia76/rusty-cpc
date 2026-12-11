//! Boucle de session et codes de fin du frontal Pi (CD-PI-007, CD-PI-011).

use host_common::pacer::Pacer;
use hypervisor::session::{Action, Session};
use platform_api::{Audio, Platform};
use std::time::{Duration, Instant};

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
    let mut timing = Timing::default();
    loop {
        let start = Instant::now();
        let action = s.frame(p);
        keep_audio_alive(s.is_paused(), p);
        timing.add(start.elapsed());
        if action != Action::Continue {
            eprintln!("{}", timing.report(n + 1));
            return action;
        }
        n += 1;
        if frames.is_some_and(|f| n >= f) {
            eprintln!("{}", timing.report(n));
            return Action::Continue;
        }
        if pace == Pace::Clock {
            let low = s.audio_low(p);
            std::thread::sleep(pacer.next(Instant::now(), low));
        }
    }
}

/// Trames de silence à ajouter pour que le flux son ne s'interrompe jamais : en pause (menu),
/// la file est tenue à 40 ms ; sinon, seulement si elle tombe sous 10 ms (émulation en retard).
/// Un écran HDMI qui perd le flux coupe souvent son son, puis le rétablit progressivement. CD-PI-006.
pub fn silence_needed(queued: usize, rate: u32, paused: bool) -> usize {
    let floor = rate as usize / 100;
    let paused_target = rate as usize / 25;
    if paused { paused_target.saturating_sub(queued) } else { floor.saturating_sub(queued) }
}

fn keep_audio_alive<P: Platform>(paused: bool, p: &mut P) {
    let a = p.audio();
    let n = silence_needed(a.queued(), a.sample_rate(), paused);
    if n > 0 {
        a.push(&vec![[0i16; 2]; n]);
    }
}

/// Durée des trames (émulation et présentation) : diagnostic des à-coups. CD-PI-007.
#[derive(Default, Debug)]
pub struct Timing {
    /// Trames de plus de 30 ms (une trame dure 20 ms à 50 Hz) et la plus longue.
    pub slow: u64,
    pub max: Duration,
    /// Numéros des premières trames lentes, pour en voir le rythme.
    pub first_slow: Vec<u64>,
    count: u64,
}

impl Timing {
    pub fn add(&mut self, d: Duration) {
        self.count += 1;
        self.max = self.max.max(d);
        if d > Duration::from_millis(30) {
            self.slow += 1;
            if self.first_slow.len() < 20 {
                self.first_slow.push(self.count);
            }
        }
    }

    pub fn report(&self, frames: u64) -> String {
        format!("trames : {frames}, lentes (> 30 ms) : {}, la plus longue : {} ms, premières lentes : {:?}", self.slow, self.max.as_millis(), self.first_slow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PI-006
    #[test]
    fn silence_keeps_the_stream() {
        // en marche : rien tant que la file dépasse 10 ms (480 trames à 48 kHz)
        assert_eq!(silence_needed(2880, 48_000, false), 0);
        assert_eq!(silence_needed(480, 48_000, false), 0);
        assert_eq!(silence_needed(100, 48_000, false), 380);
        // en pause : file tenue à 40 ms (1920 trames)
        assert_eq!(silence_needed(0, 48_000, true), 1920);
        assert_eq!(silence_needed(1500, 48_000, true), 420);
        assert_eq!(silence_needed(5000, 48_000, true), 0);
    }

    /// Vérifie : CD-PI-007
    #[test]
    fn timing_counts_slow_frames() {
        let mut t = Timing::default();
        for ms in [20, 20, 45, 20, 31, 20] {
            t.add(Duration::from_millis(ms));
        }
        assert_eq!(t.slow, 2);
        assert_eq!(t.max, Duration::from_millis(45));
        assert_eq!(t.first_slow, vec![3, 5]);
    }

    /// Vérifie : CD-PI-011
    #[test]
    fn exit_codes() {
        assert_eq!(exit_code(Action::Quit), 0);
        assert_eq!(exit_code(Action::Reboot), 10);
    }
}

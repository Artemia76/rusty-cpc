//! Cadence des trames à l'horloge de l'hôte (CD-DSK-004, CD-HCO-003).

use std::time::{Duration, Instant};

/// Durée d'une trame du CPC (312 lignes de 64 µs).
pub const FRAME: Duration = Duration::from_micros(19_968);
/// Trames émulées sans attendre, au plus, quand le son manque.
const MAX_CATCH_UP: u32 = 5;
/// Au-delà de ce retard, l'échéance est recalée sur l'heure courante.
const RESYNC: Duration = Duration::from_millis(100);

/// Échéance de la trame suivante.
pub struct Pacer {
    next: Instant,
    catch_up: u32,
}

impl Pacer {
    pub fn new(now: Instant) -> Pacer {
        Pacer { next: now, catch_up: 0 }
    }

    /// Après une trame : attente avant la suivante. `audio_low` : le son est en manque (CD-SES-009).
    pub fn next(&mut self, now: Instant, audio_low: bool) -> Duration {
        self.next += FRAME;
        if self.catch_up < MAX_CATCH_UP && audio_low {
            self.catch_up += 1;
            self.next = now;
            return Duration::ZERO;
        }
        self.catch_up = 0;
        if self.next > now {
            self.next - now
        } else {
            if now - self.next > RESYNC {
                self.next = now;
            }
            Duration::ZERO
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-HCO-003
    #[test]
    fn pacer_rules() {
        let t0 = Instant::now();
        let mut p = Pacer::new(t0);
        // cadence nominale : une trame toutes les 19,968 ms
        assert_eq!(p.next(t0 + Duration::from_millis(5), false), FRAME - Duration::from_millis(5));
        let t1 = t0 + FRAME;
        assert_eq!(p.next(t1, false), FRAME);
        // son en manque : 5 trames sans attendre, puis attente normale
        for _ in 0..5 {
            assert_eq!(p.next(t1, true), Duration::ZERO);
        }
        assert_eq!(p.next(t1, true), FRAME);
        // retard de plus de 100 ms : échéance recalée, pas de rafale ensuite
        let late = t1 + Duration::from_millis(500);
        assert_eq!(p.next(late, false), Duration::ZERO);
        assert_eq!(p.next(late, false), FRAME);
        // petit retard : rattrapé sans recalage
        let mut q = Pacer::new(t0);
        assert_eq!(q.next(t0 + FRAME + Duration::from_millis(10), false), Duration::ZERO);
        assert_eq!(q.next(t0 + FRAME + Duration::from_millis(10), false), FRAME - Duration::from_millis(10));
    }
}

//! Lecteur de cassette (conception : docs/cycle-en-v/04-conception/fdc-cassette-sna.md,
//! CD-TAP-001 à 004).

use cpc_formats::tzx::TapeImage;

/// Demi-T-states Spectrum par µs CPC (3,5 MHz × 2). CD-TAP-002.
const HALF_T_PER_US: u64 = 7;

#[derive(Clone, Debug, Default)]
pub struct Tape {
    img: TapeImage,
    /// Impulsion en cours.
    pos: usize,
    /// Temps écoulé dans l'impulsion en cours, en demi-T-states.
    into: u64,
    level: bool,
    playing: bool,
}

impl Tape {
    pub fn new(img: TapeImage) -> Self {
        Tape { img, ..Default::default() }
    }

    /// Une µs de bande ; n'avance que moteur en marche et lecture active. CD-TAP-001.
    #[inline]
    pub fn tick_us(&mut self, motor: bool) {
        if !self.playing || !motor {
            return;
        }
        self.into += HALF_T_PER_US;
        loop {
            let Some(p) = self.img.pulses.get(self.pos) else {
                self.playing = false;
                self.level = false;
                return;
            };
            if p.stop {
                self.pos += 1;
                self.into = 0;
                self.playing = false;
                return;
            }
            self.level = p.level;
            let need = 2 * p.t as u64;
            if self.into < need {
                return;
            }
            self.into -= need;
            self.pos += 1;
        }
    }

    /// Niveau lu sur le port B bit 7. CD-TAP-003.
    pub fn level(&self) -> bool {
        self.level
    }

    pub fn play(&mut self) {
        if self.pos < self.img.pulses.len() {
            self.playing = true;
        }
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.img.pulses.len()
    }

    /// Rembobinage au début du bloc `block` (0 = début de bande). CD-TAP-004.
    pub fn rewind(&mut self, block: usize) {
        self.pos = self.img.blocks.get(block).copied().unwrap_or(0);
        self.into = 0;
        self.level = false;
    }

    /// Index du bloc en cours.
    pub fn block(&self) -> usize {
        self.img.blocks.iter().rposition(|&b| b <= self.pos).unwrap_or(0)
    }

    pub fn block_count(&self) -> usize {
        self.img.blocks.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use cpc_formats::tzx::Pulse;

    fn p(t: u32, level: bool) -> Pulse {
        Pulse { t, level, stop: false }
    }

    /// Vérifie : CD-TAP-001
    #[test]
    fn advances_only_with_motor() {
        let mut tape = Tape::new(TapeImage { pulses: vec![p(35, true), p(35, false)], blocks: vec![0] });
        tape.tick_us(true);
        assert!(!tape.level(), "pas en lecture");
        tape.play();
        for _ in 0..20 {
            tape.tick_us(false);
        }
        assert_eq!(tape.pos, 0, "moteur arrêté");
        tape.tick_us(true);
        assert!(tape.level());
    }

    /// Vérifie : CD-TAP-002
    #[test]
    fn pulse_timing_exact() {
        // 35 T = 70 demi-T = 10 µs exactement
        let mut tape = Tape::new(TapeImage { pulses: vec![p(35, true), p(35, false), p(35, true)], blocks: vec![0] });
        tape.play();
        for _ in 0..9 {
            tape.tick_us(true);
        }
        assert!(tape.level());
        tape.tick_us(true);
        assert!(!tape.level(), "front après 10 µs");
        // 3500 impulsions d'1 T = 1000 µs, sans dérive
        let mut tape = Tape::new(TapeImage {
            pulses: (0..3500).map(|i| p(1, i % 2 == 0)).chain([p(100, true)]).collect(),
            blocks: vec![0],
        });
        tape.play();
        for _ in 0..999 {
            tape.tick_us(true);
        }
        assert!(tape.pos < 3500);
        tape.tick_us(true);
        assert_eq!(tape.pos, 3500);
        assert_eq!(tape.into, 0);
    }

    /// Vérifie : CD-TAP-004
    #[test]
    fn rewind_to_block() {
        let pulses = vec![p(10, true), p(10, false), Pulse { t: 0, level: false, stop: true }, p(10, true)];
        let mut tape = Tape::new(TapeImage { pulses, blocks: vec![0, 3] });
        assert_eq!(tape.block_count(), 2);
        tape.play();
        for _ in 0..20 {
            tape.tick_us(true);
        }
        assert!(!tape.is_playing(), "arrêt sur le bloc stop");
        assert_eq!(tape.block(), 1, "prête au début du bloc suivant");
        tape.play();
        for _ in 0..10 {
            tape.tick_us(true);
        }
        assert!(tape.at_end());
        assert_eq!(tape.block(), 1);
        tape.rewind(1);
        assert_eq!(tape.pos, 3);
        tape.rewind(0);
        assert_eq!(tape.block(), 0);
        assert!(!tape.at_end());
    }
}

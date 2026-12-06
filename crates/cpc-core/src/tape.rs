//! Lecteur de cassette (conception : docs/cycle-en-v/04-conception/fdc-cassette-sna.md,
//! CD-TAP-001 à 004).

use cpc_formats::tzx::{Pulse, TapeImage};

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
    /// Touches REC et PLAY enfoncées. CD-TAP-006.
    recording: bool,
    /// Enregistrement en cours d'un bloc (moteur en marche) : niveau écrit et sa durée en demi-T.
    rec_block: bool,
    rec_level: bool,
    rec_half: u64,
    /// La bande a été enregistrée depuis son insertion ou sa dernière sauvegarde.
    modified: bool,
}

impl Tape {
    pub fn new(img: TapeImage) -> Self {
        Tape { img, ..Default::default() }
    }

    /// Une µs de bande ; n'avance que moteur en marche et lecture active. CD-TAP-001.
    /// En enregistrement, `write` est le niveau écrit par le CPC (port C bit 5). CD-TAP-006.
    #[inline]
    pub fn tick_us(&mut self, motor: bool, write: bool) {
        if self.recording {
            return self.record_us(motor, write);
        }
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

    /// Enregistrement d'une µs : un bloc par marche du moteur, une impulsion par niveau tenu. CD-TAP-006.
    fn record_us(&mut self, motor: bool, write: bool) {
        if !motor {
            if self.rec_block {
                self.flush();
                self.rec_block = false;
            }
            return;
        }
        if !self.rec_block {
            self.rec_block = true;
            self.img.blocks.push(self.img.pulses.len());
            self.rec_level = write;
            self.modified = true;
        } else if write != self.rec_level {
            self.flush();
            self.rec_level = write;
        }
        self.rec_half += HALF_T_PER_US;
    }

    /// Termine l'impulsion en cours d'enregistrement (la demi-T restante passe à la suivante).
    fn flush(&mut self) {
        let t = (self.rec_half / 2) as u32;
        if t > 0 {
            self.img.pulses.push(Pulse { t, level: self.rec_level, stop: false });
            self.rec_half &= 1;
        }
        self.pos = self.img.pulses.len();
    }

    /// Touches REC et PLAY : la bande est enregistrée à partir de la position courante, la suite
    /// est effacée (simplification : pas de réenregistrement partiel). CD-TAP-006.
    pub fn record(&mut self) {
        if self.recording {
            return;
        }
        self.playing = false;
        self.level = false;
        self.img.pulses.truncate(self.pos);
        let pos = self.pos;
        self.img.blocks.retain(|&b| b < pos);
        self.into = 0;
        self.recording = true;
        self.rec_block = false;
        self.rec_half = 0;
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    /// Fin de l'enregistrement (STOP, PLAY seule, rembobinage).
    fn end_recording(&mut self) {
        if self.recording {
            if self.rec_block {
                self.flush();
            }
            self.recording = false;
            self.rec_block = false;
            self.rec_half = 0;
        }
    }

    /// Bande enregistrée depuis l'insertion ou la dernière sauvegarde. CD-SES-010.
    pub fn is_modified(&self) -> bool {
        self.modified
    }

    /// Image à sauvegarder, impulsion en cours comprise ; la bande est ensuite considérée sauvée.
    /// L'enregistrement continue (la suite forme une nouvelle impulsion). CD-SES-010.
    pub fn save_image(&mut self) -> &TapeImage {
        if self.recording && self.rec_block {
            self.flush();
        }
        self.modified = false;
        &self.img
    }

    /// Niveau lu sur le port B bit 7. CD-TAP-003.
    pub fn level(&self) -> bool {
        self.level
    }

    pub fn play(&mut self) {
        self.end_recording();
        if self.pos < self.img.pulses.len() {
            self.playing = true;
        }
    }

    pub fn stop(&mut self) {
        self.end_recording();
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
        self.end_recording();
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
    use alloc::vec::Vec;

    /// Vérifie : CD-TAP-006
    #[test]
    fn records_written_levels() {
        // bande vierge : PLAY refusée, REC acceptée
        let mut tape = Tape::default();
        tape.play();
        assert!(!tape.is_playing());
        tape.record();
        assert!(tape.is_recording() && !tape.is_modified());
        for _ in 0..5 {
            tape.tick_us(false, true); // moteur arrêté : rien
        }
        // bloc 1 : 10 µs haut, 3 µs bas ; moteur arrêté ; bloc 2 : 4 µs bas
        for us in 0..13 {
            tape.tick_us(true, us < 10);
        }
        tape.tick_us(false, false);
        for _ in 0..4 {
            tape.tick_us(true, false);
        }
        let img = tape.save_image().clone();
        assert!(!tape.is_modified() && tape.is_recording());
        let seg: Vec<(u32, bool)> = img.pulses.iter().map(|x| (x.t, x.level)).collect();
        // 10 µs = 35 T ; 3 µs = 10,5 T → 10 (la demi-T passe à la suivante) ; 4 µs = 14 T + 0,5
        assert_eq!(seg, [(35, true), (10, false), (14, false)]);
        assert_eq!(img.blocks, [0, 2]);
        tape.stop();
        assert!(!tape.is_recording());
        assert_eq!(tape.block_count(), 2);

        // relecture après rembobinage : mêmes niveaux
        tape.rewind(0);
        tape.play();
        let mut levels = Vec::new();
        for _ in 0..13 {
            tape.tick_us(true, false);
            levels.push(tape.level());
        }
        // front lu pendant la 10e µs, comme en lecture d'une image (pulse_timing_exact)
        assert_eq!(levels.iter().filter(|&&l| l).count(), 9);
        assert!(!levels[12]);

        // REC au milieu : la suite est effacée
        let mut tape = Tape::new(img);
        tape.rewind(1);
        tape.record();
        tape.stop();
        assert_eq!((tape.block_count(), tape.img.pulses.len()), (1, 2));
    }

    fn p(t: u32, level: bool) -> Pulse {
        Pulse { t, level, stop: false }
    }

    /// Vérifie : CD-TAP-001
    #[test]
    fn advances_only_with_motor() {
        let mut tape = Tape::new(TapeImage { pulses: vec![p(35, true), p(35, false)], blocks: vec![0] });
        tape.tick_us(true, false);
        assert!(!tape.level(), "pas en lecture");
        tape.play();
        for _ in 0..20 {
            tape.tick_us(false, false);
        }
        assert_eq!(tape.pos, 0, "moteur arrêté");
        tape.tick_us(true, false);
        assert!(tape.level());
    }

    /// Vérifie : CD-TAP-002
    #[test]
    fn pulse_timing_exact() {
        // 35 T = 70 demi-T = 10 µs exactement
        let mut tape = Tape::new(TapeImage { pulses: vec![p(35, true), p(35, false), p(35, true)], blocks: vec![0] });
        tape.play();
        for _ in 0..9 {
            tape.tick_us(true, false);
        }
        assert!(tape.level());
        tape.tick_us(true, false);
        assert!(!tape.level(), "front après 10 µs");
        // 3500 impulsions d'1 T = 1000 µs, sans dérive
        let mut tape = Tape::new(TapeImage {
            pulses: (0..3500).map(|i| p(1, i % 2 == 0)).chain([p(100, true)]).collect(),
            blocks: vec![0],
        });
        tape.play();
        for _ in 0..999 {
            tape.tick_us(true, false);
        }
        assert!(tape.pos < 3500);
        tape.tick_us(true, false);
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
            tape.tick_us(true, false);
        }
        assert!(!tape.is_playing(), "arrêt sur le bloc stop");
        assert_eq!(tape.block(), 1, "prête au début du bloc suivant");
        tape.play();
        for _ in 0..10 {
            tape.tick_us(true, false);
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

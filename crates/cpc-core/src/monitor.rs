//! Volant horizontal du moniteur : l'oscillateur de ligne ne suit la HSYNC qu'avec inertie.
//! Conception : docs/cycle-en-v/04-conception/memoire-machine.md (CD-MAC-012).

/// Sous-unités d'un pixel mode 2 (1/16 µs).
const SUB: i64 = 256;
/// Période de ligne du moniteur : 64 µs.
const LINE: i64 = 64 * 16 * SUB;
/// Fraction de l'écart corrigée à chaque HSYNC : k = 2/9.
const K_NUM: i64 = 2;
const K_DEN: i64 = 9;

#[derive(Clone, Debug, Default)]
pub struct Flywheel {
    /// Début de la ligne courante du moniteur, en 1/256 de pixel.
    sync: Option<i64>,
}

impl Flywheel {
    /// HSYNC reçue au pixel `t_px` (µs × 16) ; renvoie le décalage du début de ligne du moniteur
    /// par rapport à la HSYNC, en pixels mode 2 (positif : le moniteur commence la ligne plus tard).
    pub fn hsync(&mut self, t_px: u64) -> i32 {
        let h = t_px as i64 * SUB;
        let Some(prev) = self.sync else {
            self.sync = Some(h);
            return 0;
        };
        // ligne attendue : la plus proche dans le temps (au moins une après la précédente)
        let lines = ((h - prev) + LINE / 2).div_euclid(LINE).max(1);
        let expected = prev + lines * LINE;
        let e = h - expected;
        let corr = if e.abs() < SUB / 16 { e } else { e * K_NUM / K_DEN };
        let sync = expected + corr;
        self.sync = Some(sync);
        (sync - h + SUB / 2).div_euclid(SUB) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// Vérifie : CD-MAC-012
    #[test]
    fn monitor_flywheel() {
        // HSYNC régulière toutes les 64 µs : aucun décalage
        let mut f = Flywheel::default();
        let shifts: Vec<i32> = (0..10).map(|n| f.hsync(1000 + n * 1024)).collect();
        assert!(shifts.iter().all(|&s| s == 0), "{shifts:?}");

        // R2 avancé d'un caractère pour de bon : l'image suit en quelques lignes, sans saut
        let mut f = Flywheel::default();
        f.hsync(0);
        let shifts: Vec<i32> = (1..40).map(|n| f.hsync(n * 1024 - 16)).collect();
        assert_eq!(shifts[0], 12, "première ligne : 2/9 du chemin seulement");
        assert!(shifts.windows(2).all(|w| w[1] <= w[0]), "rapprochement régulier {shifts:?}");
        assert_eq!(*shifts.last().unwrap(), 0, "calé au bout de quelques dizaines de lignes");

        // HSYNC alternée d'un caractère à chaque ligne (Mode R) : écart crête à crête de 2 pixels
        let mut f = Flywheel::default();
        let pos: Vec<i64> = (0..200u64)
            .map(|n| {
                let h = n * 1024 + if n % 2 == 1 { 16 } else { 0 };
                h as i64 + f.hsync(h) as i64 - n as i64 * 1024
            })
            .collect();
        let (even, odd) = (pos[198], pos[199]);
        assert_eq!((odd - even).abs(), 2, "lignes paires {even}, impaires {odd}");
        assert_eq!(pos[196], even, "régime établi");

        // Retour après une longue absence de HSYNC : pas de dérive
        let mut f = Flywheel::default();
        f.hsync(0);
        assert_eq!(f.hsync(10 * 1024), 0);
    }
}

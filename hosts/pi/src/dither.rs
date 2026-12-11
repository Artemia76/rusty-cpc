//! Bruit de ±1 ajouté au son (CD-PI-006) : environ −90 dB, inaudible, pour que le flux HDMI ne
//! soit jamais un silence numérique parfait. Beaucoup d'écrans et d'amplificateurs coupent leurs
//! haut-parleurs sur un silence parfait et ne les rallument que progressivement (son qui arrive
//! crescendo).

/// Générateur xorshift32 du bruit.
pub struct Dither(u32);

impl Default for Dither {
    fn default() -> Self {
        Dither(0x2545_F491)
    }
}

impl Dither {
    fn next(&mut self) -> i16 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        // deux bits : -1, 0, 0 ou +1 (bruit triangulaire grossier, de moyenne nulle)
        match x & 3 {
            0 => -1,
            3 => 1,
            _ => 0,
        }
    }

    /// Échantillons entrelacés (gauche, droite), bruit ajouté.
    pub fn apply(&mut self, frames: &[[i16; 2]]) -> Vec<i16> {
        let mut out = Vec::with_capacity(frames.len() * 2);
        for f in frames {
            for &s in f {
                out.push(s.saturating_add(self.next()));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PI-006
    #[test]
    fn dither_is_tiny_and_never_silent() {
        let mut d = Dither::default();
        let silence = vec![[0i16; 2]; 960];
        let out = d.apply(&silence);
        assert_eq!(out.len(), 1920);
        assert!(out.iter().all(|s| s.abs() <= 1));
        assert!(out.iter().any(|&s| s != 0), "jamais un silence parfait");
        let sum: i32 = out.iter().map(|&s| s as i32).sum();
        assert!(sum.abs() < 200, "moyenne proche de zéro : {sum}");
        // extrêmes sans débordement, écart d'au plus 1
        let loud = vec![[i16::MAX, i16::MIN]; 100];
        for (o, i) in d.apply(&loud).iter().zip(loud.iter().flatten()) {
            assert!((*o as i32 - *i as i32).abs() <= 1);
        }
    }
}

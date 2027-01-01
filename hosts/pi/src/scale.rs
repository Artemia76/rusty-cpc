//! Choix du mode HDMI et mise à l'échelle de l'image (CD-PI-003, CD-PI-005).


/// Description d'un mode d'affichage, indépendante de DRM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeDesc {
    pub w: u32,
    pub h: u32,
    pub refresh: u32,
    pub interlaced: bool,
    pub preferred: bool,
}

/// Modes à 50 Hz par ordre de préférence. CD-PI-003.
const PREFERRED_50HZ: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (720, 576)];

/// Mode choisi : (indice dans la liste, cadence à 50 Hz). Écran qui n'est pas en 16:9 (21:9,
/// 16:10…) : sa définition native à 50 Hz d'abord, sinon il ajouterait lui-même des bandes autour
/// d'un mode 16:9 ; sans mode préféré, le plus grand mode à 50 Hz tient lieu de définition native.
/// Puis 720p50, 1080p50, 576p50. Sans mode à 50 Hz, le mode préféré de l'écran
/// (ou le premier), et la cadence suit l'horloge. CD-PI-003.
pub fn pick_mode(modes: &[ModeDesc]) -> Option<(usize, bool)> {
    // définition native : le mode préféré ; si aucun ne l'est (le préféré dépasse ce que la sortie
    // HDMI accepte et a été écarté, ex. 3440x1440@60), le plus grand mode à 50 Hz
    let native = match modes.iter().find(|m| m.preferred && !m.interlaced) {
        Some(m) => Some(m),
        None if !modes.iter().any(|m| m.preferred) => {
            modes.iter().filter(|m| m.refresh == 50 && !m.interlaced).max_by_key(|m| m.w * m.h)
        }
        None => None,
    };
    if let Some(native) = native {
        if native.w * 9 != native.h * 16 {
            if let Some(i) = modes.iter().position(|m| m.w == native.w && m.h == native.h && m.refresh == 50 && !m.interlaced) {
                return Some((i, true));
            }
        }
    }
    for (w, h) in PREFERRED_50HZ {
        if let Some(i) = modes.iter().position(|m| m.w == w && m.h == h && m.refresh == 50 && !m.interlaced) {
            return Some((i, true));
        }
    }
    let i = modes.iter().position(|m| m.preferred && !m.interlaced).or(if modes.is_empty() { None } else { Some(0) })?;
    Some((i, false))
}

/// Modes de l'écran pour le journal : « 1920x1080@60*, 1280x720@50, 1920x1080@50i »
/// (`*` : mode préféré, `i` : entrelacé). CD-PIS-010.
pub fn mode_list(modes: &[ModeDesc]) -> String {
    let one = |m: &ModeDesc| format!("{}x{}@{}{}{}", m.w, m.h, m.refresh, if m.interlaced { "i" } else { "" }, if m.preferred { "*" } else { "" });
    modes.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// Rectangle de l'image dans l'écran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// Image 768 × 560 placée dans un écran `w` × `h` : toute la hauteur, largeur au rapport
/// 768:560 (celui du moniteur CTM), bandes noires sur les côtés ; si l'écran est trop étroit,
/// toute la largeur et bandes en haut et en bas. CD-PI-005.
pub fn fit(w: usize, h: usize, src_w: usize, src_h: usize) -> Rect {
    let (dw, dh) = if h * src_w / src_h <= w { (h * src_w / src_h, h) } else { (w, w * src_h / src_w) };
    Rect { x: (w - dw) / 2, y: (h - dh) / 2, w: dw, h: dh }
}

/// Copie au plus proche voisin, avec la table des colonnes source calculée une fois. CD-PI-005.
pub struct Scaler {
    pub rect: Rect,
    src_w: usize,
    src_h: usize,
    cols: Vec<u32>,
}

impl Scaler {
    pub fn new(screen_w: usize, screen_h: usize, src_w: usize, src_h: usize) -> Scaler {
        let rect = fit(screen_w, screen_h, src_w, src_h);
        let cols = (0..rect.w).map(|x| (x * src_w / rect.w) as u32).collect();
        Scaler { rect, src_w, src_h, cols }
    }

    /// Dessine `src` (src_w × src_h) dans `dst` (lignes de `pitch` pixels), dans `rect` seulement.
    pub fn blit(&self, src: &[u32], dst: &mut [u32], pitch: usize) {
        let r = self.rect;
        for y in 0..r.h {
            let sy = y * self.src_h / r.h;
            let line = &src[sy * self.src_w..][..self.src_w];
            let out = &mut dst[(r.y + y) * pitch + r.x..][..r.w];
            for (o, &c) in out.iter_mut().zip(&self.cols) {
                *o = line[c as usize];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(w: u32, h: u32, refresh: u32) -> ModeDesc {
        ModeDesc { w, h, refresh, interlaced: false, preferred: false }
    }

    /// Vérifie : CD-PI-003
    #[test]
    fn pick_mode_prefers_50hz() {
        let mut tv = vec![m(1920, 1080, 60), m(1920, 1080, 50), m(1280, 720, 60), m(1280, 720, 50), m(720, 576, 50)];
        tv[0].preferred = true;
        assert_eq!(pick_mode(&tv), Some((3, true)), "720p50 d'abord");
        tv.remove(3);
        assert_eq!(pick_mode(&tv), Some((1, true)), "puis 1080p50");
        let mut interlaced = m(1920, 1080, 50);
        interlaced.interlaced = true;
        let mut monitor = vec![interlaced, m(1280, 1024, 60), m(1680, 1050, 60)];
        monitor[2].preferred = true;
        assert_eq!(pick_mode(&monitor), Some((2, false)), "1080i exclu ; mode préféré, cadence à l'horloge");
        assert_eq!(pick_mode(&[m(800, 600, 60)]), Some((0, false)));
        assert_eq!(pick_mode(&[]), None);
    }

    /// Vérifie : CD-PI-003 (écran 21:9 ou 16:10)
    #[test]
    fn pick_mode_native_on_wide_screens() {
        let mut lg = vec![m(3440, 1440, 60), m(3440, 1440, 50), m(1920, 1080, 50), m(1280, 720, 50)];
        lg[0].preferred = true;
        assert_eq!(pick_mode(&lg), Some((1, true)), "21:9 : définition native à 50 Hz");
        lg.remove(1);
        assert_eq!(pick_mode(&lg), Some((2, true)), "sans 3440x1440@50 : 720p50 comme avant");
        let mut tv = vec![m(1920, 1080, 60), m(1920, 1080, 50), m(1280, 720, 50)];
        tv[0].preferred = true;
        assert_eq!(pick_mode(&tv), Some((2, true)), "16:9 : inchangé, 720p50");
        let mut wuxga = vec![m(1920, 1200, 60), m(1920, 1200, 50), m(1280, 720, 50)];
        wuxga[0].preferred = true;
        assert_eq!(pick_mode(&wuxga), Some((1, true)), "16:10 : 1920x1200@50");
    }

    /// Vérifie : CD-PI-003 (aucun mode préféré : LG 34\" 21:9 derrière la sortie HDMI du Pi 4)
    #[test]
    fn pick_mode_native_without_preferred() {
        let lg = vec![
            m(3840, 2160, 30),
            m(3440, 1440, 50),
            m(2560, 1080, 60),
            m(2560, 1080, 50),
            m(1920, 1080, 60),
            m(1920, 1080, 50),
            m(720, 576, 50),
        ];
        assert_eq!(pick_mode(&lg), Some((1, true)), "plus grand mode à 50 Hz, en 21:9 : 3440x1440@50");
        let tv = vec![m(3840, 2160, 50), m(1920, 1080, 50), m(1280, 720, 50)];
        assert_eq!(pick_mode(&tv), Some((2, true)), "16:9 sans mode préféré : inchangé, 720p50");
        let hd = vec![m(1920, 1080, 60), m(1920, 1080, 50)];
        assert_eq!(pick_mode(&hd), Some((1, true)), "Full HD sans mode préféré : 1080p50");
    }

    /// Vérifie : CD-PIS-010
    #[test]
    fn mode_list_for_the_log() {
        let mut modes = [m(1920, 1080, 60), m(1280, 720, 50), m(1920, 1080, 50)];
        modes[0].preferred = true;
        modes[2].interlaced = true;
        assert_eq!(mode_list(&modes), "1920x1080@60*, 1280x720@50, 1920x1080@50i");
        assert_eq!(mode_list(&[]), "");
    }

    /// Vérifie : CD-PI-005
    #[test]
    fn fit_rectangles() {
        // toute la hauteur, bandes noires sur les côtés
        assert_eq!(fit(1280, 720, 768, 560), Rect { x: 146, y: 0, w: 987, h: 720 });
        assert_eq!(fit(1920, 1080, 768, 560), Rect { x: 219, y: 0, w: 1481, h: 1080 });
        assert_eq!(fit(1366, 768, 768, 560), Rect { x: 156, y: 0, w: 1053, h: 768 });
        // 576p, plus étroit que le rapport du CPC : toute la largeur, bandes en haut et en bas
        assert_eq!(fit(720, 576, 768, 560), Rect { x: 0, y: 25, w: 720, h: 525 });
        // petit écran : sans dépasser
        let r = fit(320, 200, 768, 560);
        assert!(r.w <= 320 && r.h <= 200, "{r:?}");
    }

    /// Vérifie : CD-PI-005
    #[test]
    fn blit_nearest() {
        let (sw, sh) = (768, 560);
        let mut src = vec![0u32; sw * sh];
        src[0] = 1; // coin haut gauche
        src[(sh - 1) * sw + sw - 1] = 2; // coin bas droite
        src[100 * sw + 384] = 3;
        let s = Scaler::new(1920, 1080, sw, sh);
        let pitch = 1920;
        let mut dst = vec![9u32; pitch * 1080];
        s.blit(&src, &mut dst, pitch);
        let r = s.rect;
        assert_eq!(dst[r.y * pitch + r.x], 1);
        assert_eq!(dst[(r.y + r.h - 1) * pitch + r.x + r.w - 1], 2);
        // ligne 100 de 560 → ligne 193 de 1080 ; colonne 384 de 768 → 741 de 1481
        assert_eq!(dst[(r.y + 193) * pitch + r.x + 741], 3);
        assert_eq!(dst[0], 9, "bandes noires non touchées");
        assert_eq!(dst[(r.y + 10) * pitch + r.x - 1], 9, "bande de gauche");
    }
}

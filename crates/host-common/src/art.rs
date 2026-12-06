//! Écran d'accueil et icône de la fenêtre (CD-DSK-019), images de `assets/` embarquées.

/// Logo de l'écran d'accueil.
pub const SPLASH: &[u8] = include_bytes!("../../../assets/logo/splash.png");
/// Icône de la fenêtre.
pub const ICON: &[u8] = include_bytes!("../../../assets/icons/rusty-cpc-64.png");
/// Fond du logo (0xRRGGBB).
pub const BACKGROUND: u32 = 0x1E_14_10;

/// Image PNG décodée en RGBA 8 bits : (largeur, hauteur, pixels).
pub fn decode(png_data: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(png_data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf[..w * h].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("PNG indexé non développé".into()),
    };
    Ok((w, h, rgba))
}

/// Image de sortie (0xRRGGBB) : le logo centré sur son fond.
pub fn splash_frame(out_w: usize, out_h: usize) -> Vec<u32> {
    let mut out = vec![BACKGROUND; out_w * out_h];
    let Ok((w, h, rgba)) = decode(SPLASH) else { return out };
    let (x0, y0) = (out_w.saturating_sub(w) / 2, out_h.saturating_sub(h) / 2);
    for y in 0..h.min(out_h) {
        for x in 0..w.min(out_w) {
            let p = &rgba[(y * w + x) * 4..][..4];
            let a = p[3] as u32;
            let bg = |s: u32| (BACKGROUND >> s) & 0xFF;
            let mix = |c: u8, s: u32| (c as u32 * a + bg(s) * (255 - a)) / 255;
            out[(y0 + y) * out_w + x0 + x] = mix(p[0], 16) << 16 | mix(p[1], 8) << 8 | mix(p[2], 0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-DSK-019
    #[test]
    fn splash_and_icon() {
        let (w, h, px) = decode(ICON).unwrap();
        assert_eq!((w, h, px.len()), (64, 64, 64 * 64 * 4));
        assert_eq!(px[3], 0, "coin de l'icône transparent");
        let (w, h, _) = decode(SPLASH).unwrap();
        let f = splash_frame(768, 560);
        assert_eq!(f[0], BACKGROUND, "fond du logo autour");
        let centre = f[280 * 768 + 384];
        assert_ne!(centre, BACKGROUND, "logo au centre ({w} × {h})");
    }
}

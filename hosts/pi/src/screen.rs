//! Écran d'erreur au démarrage (CD-PI-011, SP-PI-010) : sans ROM, pas de police du CPC ; la police
//! 8 × 8 libre de la crate `font8x8` la remplace.

use cpc_core::machine::{FB_H, FB_W};
use hypervisor::config::Monitor;
use hypervisor::ui::{draw_text, output, Font, BLUE, COLS, ROWS, WHITE, YELLOW};

/// Image d'une ROM d'OS de 16 Ko dont la police (&3800) est celle de `font8x8`, bits remis dans
/// l'ordre du CPC (bit 7 à gauche).
pub fn fallback_font_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 0x4000];
    for (c, glyph) in font8x8::legacy::BASIC_LEGACY.iter().enumerate() {
        for (y, &row) in glyph.iter().enumerate() {
            rom[0x3800 + c * 8 + y] = row.reverse_bits();
        }
    }
    rom
}

/// Découpe un texte en lignes d'au plus `width` caractères.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut cur = String::new();
        for word in line.split(' ') {
            if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > width {
                out.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
        out.push(cur);
    }
    out
}

/// Image 768 × 560 : le message en jaune, puis `detail` (LISEZMOI des ROMs) en blanc, enfin
/// `footer` (« une touche : éteindre ») en jaune. CD-PI-011.
pub fn error_screen(message: &str, detail: &str, footer: &str, out: (usize, usize)) -> Vec<u32> {
    let rom = fallback_font_rom();
    let font = Font::from_os_rom(&rom);
    let mut fb = vec![BLUE; FB_W * FB_H];
    let width = COLS - 2;
    let mut row = 1;
    for (text, colour) in [(message, YELLOW), ("", WHITE), (detail, WHITE), ("", WHITE), (footer, YELLOW)] {
        for l in wrap(text, width) {
            if row < ROWS {
                draw_text(&mut fb, font, 1, row, &l, colour, BLUE);
                row += 1;
            }
        }
    }
    let mut img = vec![0; out.0 * out.1];
    output(&fb, &mut img, out, Monitor::Colour, false);
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PI-011
    #[test]
    fn error_screen_draws_text() {
        let rom = fallback_font_rom();
        // « A » : ligne du haut de font8x8 = 0x0C (bits 2-3 à gauche) → 0x30 dans l'ordre du CPC
        assert_eq!(rom[0x3800 + 65 * 8], 0x30);
        let img = error_screen("roms/cpc6128.rom : fichier absent", "Deposez ici les ROMs", "Une touche : eteindre.", (768, 560));
        assert_eq!(img.len(), 768 * 560);
        assert!(img.contains(&YELLOW) && img.contains(&WHITE) && img.contains(&BLUE));
        assert_eq!(wrap("un deux trois", 7), ["un deux", "trois"]);
    }
}

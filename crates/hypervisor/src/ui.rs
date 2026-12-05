//! Rendu de l'hyperviseur : texte avec la police de la ROM, fenêtre de menu, filtres de sortie.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-UI).

use crate::config::Monitor;
use cpc_core::machine::{FB_H, FB_W};

pub const COLS: usize = FB_W / 16;
pub const ROWS: usize = FB_H / 8;

pub const BLUE: u32 = 0x00_00_00_80;
pub const YELLOW: u32 = 0x00_FF_FF_00;
pub const WHITE: u32 = 0x00_FF_FF_FF;

/// Police 8 × 8 de la ROM de l'OS, en &3800. CD-UI-001.
#[derive(Clone, Copy)]
pub struct Font<'a>(&'a [u8]);

impl<'a> Font<'a> {
    pub fn from_os_rom(os: &'a [u8]) -> Font<'a> {
        Font(os.get(0x3800..0x4000).unwrap_or(&[]))
    }

    fn row(&self, ch: u8, y: usize) -> u8 {
        self.0.get(ch as usize * 8 + y).copied().unwrap_or(0)
    }
}

/// Caractère de l'hôte → code de la police (accents réduits à la lettre de base).
pub fn glyph(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        'à' | 'â' | 'ä' => b'a',
        'é' | 'è' | 'ê' | 'ë' => b'e',
        'î' | 'ï' => b'i',
        'ô' | 'ö' => b'o',
        'ù' | 'û' | 'ü' => b'u',
        'ç' => b'c',
        'É' | 'È' => b'E',
        'À' => b'A',
        _ => b'?',
    }
}

/// Dessine un caractère dans la grille 48 × 35 (cases de 16 × 8 pixels). CD-UI-001.
pub fn draw_char(fb: &mut [u32], font: Font, col: usize, row: usize, ch: u8, fg: u32, bg: u32) {
    if col >= COLS || row >= ROWS {
        return;
    }
    for y in 0..8 {
        let bits = font.row(ch, y);
        let line = &mut fb[(row * 8 + y) * FB_W + col * 16..][..16];
        for x in 0..8 {
            let p = if bits & (0x80 >> x) != 0 { fg } else { bg };
            line[2 * x] = p;
            line[2 * x + 1] = p;
        }
    }
}

pub fn draw_text(fb: &mut [u32], font: Font, col: usize, row: usize, s: &str, fg: u32, bg: u32) {
    for (i, c) in s.chars().enumerate() {
        draw_char(fb, font, col + i, row, glyph(c), fg, bg);
    }
}

/// Assombrit l'image de moitié (fond du menu). CD-UI-002.
pub fn dim(fb: &mut [u32]) {
    for p in fb.iter_mut() {
        *p = (*p >> 1) & 0x7F_7F_7F;
    }
}

/// Contenu d'une fenêtre de menu.
pub struct MenuView<'a> {
    pub title: &'a str,
    pub items: &'a [alloc::string::String],
    pub selected: usize,
    pub footer: &'a str,
}

/// Fenêtre : colonnes 4 à 43, lignes 3 à 31. CD-UI-002.
pub const WIN_COL: usize = 4;
pub const WIN_W: usize = 40;
pub const WIN_ROW: usize = 3;
pub const WIN_H: usize = 29;
/// Lignes d'entrées visibles (titre, séparateur et pied exclus).
pub const VISIBLE: usize = WIN_H - 4;

/// Dessine le menu par-dessus l'image (déjà assombrie). CD-UI-002.
pub fn draw_menu(fb: &mut [u32], font: Font, v: &MenuView) {
    for r in WIN_ROW..WIN_ROW + WIN_H {
        for c in WIN_COL..WIN_COL + WIN_W {
            draw_char(fb, font, c, r, b' ', YELLOW, BLUE);
        }
    }
    let fit = |s: &str| -> alloc::string::String { s.chars().take(WIN_W - 2).collect() };
    draw_text(fb, font, WIN_COL + 1, WIN_ROW, &fit(v.title), WHITE, BLUE);
    let first = v.selected.saturating_sub(VISIBLE - 1);
    for (i, item) in v.items.iter().enumerate().skip(first).take(VISIBLE) {
        let row = WIN_ROW + 2 + i - first;
        let text = fit(item);
        if i == v.selected {
            for c in WIN_COL..WIN_COL + WIN_W {
                draw_char(fb, font, c, row, b' ', BLUE, YELLOW);
            }
            draw_text(fb, font, WIN_COL + 1, row, &text, BLUE, YELLOW);
        } else {
            draw_text(fb, font, WIN_COL + 1, row, &text, YELLOW, BLUE);
        }
    }
    draw_text(fb, font, WIN_COL + 1, WIN_ROW + WIN_H - 1, &fit(v.footer), WHITE, BLUE);
}

/// Bandeau bref en haut de l'image (ligne 1). CD-UI-004.
pub fn draw_banner(fb: &mut [u32], font: Font, text: &str) {
    let n = text.chars().count().min(COLS - 2);
    draw_char(fb, font, 1, 1, b' ', YELLOW, BLUE);
    draw_text(fb, font, 2, 1, &text.chars().take(n).collect::<alloc::string::String>(), YELLOW, BLUE);
    draw_char(fb, font, 2 + n, 1, b' ', YELLOW, BLUE);
}

fn green(p: u32) -> u32 {
    let (r, g, b) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
    let l = (r * 30 + g * 59 + b * 11) / 100;
    (l / 4) << 16 | l << 8 | (l / 4)
}

/// Image 768 × 280 → sortie (768 × 560 attendu, sinon plus proche voisin). CD-UI-003, CD-API-002.
pub fn output(src: &[u32], dst: &mut [u32], (w, h): (usize, usize), monitor: Monitor, scanlines: bool) {
    if w == 0 || h == 0 || dst.len() < w * h {
        return;
    }
    for y in 0..h {
        let sy2 = y * FB_H * 2 / h; // ligne dans l'image doublée
        let line = &src[(sy2 / 2) * FB_W..][..FB_W];
        let dark = scanlines && sy2 & 1 == 1;
        let out = &mut dst[y * w..][..w];
        for (x, o) in out.iter_mut().enumerate() {
            let mut p = if w == FB_W { line[x] } else { line[x * FB_W / w] };
            if monitor == Monitor::Green {
                p = green(p);
            }
            if dark {
                p = (p >> 1) & 0x7F_7F_7F;
            }
            *o = p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use alloc::vec;
    use alloc::vec::Vec;

    fn font_rom() -> Vec<u8> {
        let mut rom = vec![0u8; 0x4000];
        // « A » : une barre en haut, colonne de gauche
        rom[0x3800 + 0x41 * 8] = 0xFF;
        for y in 0..8 {
            rom[0x3800 + 0x41 * 8 + y] |= 0x80;
        }
        rom
    }

    /// Vérifie : CD-UI-001
    #[test]
    fn text_rendering() {
        let rom = font_rom();
        let font = Font::from_os_rom(&rom);
        let mut fb = vec![0u32; FB_W * FB_H];
        draw_text(&mut fb, font, 2, 3, "A", WHITE, BLUE);
        let at = |x: usize, y: usize| fb[(3 * 8 + y) * FB_W + 2 * 16 + x];
        assert_eq!((0..16).map(|x| at(x, 0)).filter(|&p| p == WHITE).count(), 16, "barre doublée en largeur");
        assert_eq!((at(0, 5), at(1, 5), at(2, 5)), (WHITE, WHITE, BLUE));
        assert_eq!(fb[0], 0, "hors du caractère : intact");
        assert_eq!((COLS, ROWS), (48, 35));
        assert_eq!(glyph('é'), b'e');
        draw_char(&mut fb, font, 48, 0, b'A', WHITE, BLUE); // hors grille : ignoré
        Font::from_os_rom(&[]); // ROM absente : police vide, pas de panique
    }

    /// Vérifie : CD-UI-004
    #[test]
    fn banner() {
        let rom = font_rom();
        let mut fb = vec![7u32; FB_W * FB_H];
        draw_banner(&mut fb, Font::from_os_rom(&rom), "AA");
        let cell = |c: usize| fb[8 * FB_W + c * 16 + 8 + 2 * FB_W];
        assert_eq!((cell(0), cell(1), cell(4), cell(5)), (7, BLUE, BLUE, 7), "marge, texte, marge");
        assert_eq!(fb[8 * FB_W + 2 * 16], YELLOW, "barre du A");
    }

    /// Vérifie : CD-UI-002
    #[test]
    fn menu_overlay() {
        let rom = font_rom();
        let mut fb = vec![0x00_80_40_20u32; FB_W * FB_H];
        dim(&mut fb);
        assert_eq!(fb[0], 0x00_40_20_10);
        let items: Vec<String> = (0..40).map(|i| alloc::format!("entree {i}")).collect();
        draw_menu(&mut fb, Font::from_os_rom(&rom), &MenuView { title: "T", items: &items, selected: 30, footer: "" });
        let cell = |c: usize, r: usize| fb[r * 8 * FB_W + c * 16 + 8];
        assert_eq!(cell(WIN_COL + 20, WIN_ROW + 1), BLUE, "fond de la fenêtre");
        assert_eq!(cell(WIN_COL + 20, WIN_ROW + 2 + VISIBLE - 1), YELLOW, "entrée choisie visible, en inverse");
        assert_eq!(cell(0, 0), 0x00_40_20_10, "image assombrie autour");
    }

    /// Vérifie : CD-UI-003, CD-API-002
    #[test]
    fn output_filters() {
        let mut src = vec![0u32; FB_W * FB_H];
        src[0] = 0x00_FF_00_00;
        src[FB_W] = 0x00_FF_FF_FF;
        let mut dst = vec![1u32; FB_W * FB_H * 2];
        output(&src, &mut dst, (FB_W, FB_H * 2), Monitor::Colour, false);
        assert_eq!((dst[0], dst[FB_W], dst[2 * FB_W]), (0xFF_00_00, 0xFF_00_00, 0xFF_FF_FF));
        output(&src, &mut dst, (FB_W, FB_H * 2), Monitor::Colour, true);
        assert_eq!((dst[0], dst[FB_W]), (0xFF_00_00, 0x7F_00_00), "seconde ligne à 50 %");
        output(&src, &mut dst, (FB_W, FB_H * 2), Monitor::Green, false);
        assert_eq!(dst[2 * FB_W], 0x00_3F_FF_3F, "blanc -> vert");
        assert_eq!(dst[0] >> 8 & 0xFF, 76, "rouge : 30 % de luminance");
        let mut small = vec![0u32; 384 * 280];
        output(&src, &mut small, (384, 280), Monitor::Colour, false);
        assert_eq!((small[0], small[384]), (0xFF_00_00, 0xFF_FF_FF), "réduction au plus proche voisin");
    }
}

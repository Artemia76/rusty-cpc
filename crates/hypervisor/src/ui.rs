//! Rendu de l'hyperviseur : texte avec la police de la ROM, fenêtre de menu, filtres de sortie.
//! Conception : docs/cycle-en-v/04-conception/hyperviseur.md (CD-UI).

use crate::config::Monitor;
use crate::keyboard::{cpc_byte, Charset, RomTables};
use crate::roms::embedded;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use cpc_core::machine::{FB_H, FB_W};

pub const COLS: usize = FB_W / 16;
pub const ROWS: usize = FB_H / 8;

pub const BLUE: u32 = 0x00_00_00_80;
pub const YELLOW: u32 = 0x00_FF_FF_00;
pub const WHITE: u32 = 0x00_FF_FF_FF;

/// Police 8 × 8 de la ROM de l'OS, en &3800. Les codes ASCII qu'une ROM nationale a remplacés
/// par ses lettres (`\` → `ç` en français…) sont pris à la ROM anglaise incluse : le menu écrit
/// de l'ASCII (chemins, crochets). CD-UI-001.
#[derive(Clone, Copy)]
pub struct Font<'a> {
    rom: &'a [u8],
    charset: Charset,
}

impl<'a> Font<'a> {
    pub fn from_os_rom(os: &'a [u8]) -> Font<'a> {
        let charset = RomTables::find(os).map_or(Charset::English, |t| t.charset());
        Font { rom: os.get(0x3800..0x4000).unwrap_or(&[]), charset }
    }

    fn row(&self, ch: u8, y: usize) -> u8 {
        let replaced = ch.is_ascii_graphic() && cpc_byte(ch as char, self.charset).is_none();
        let rom = if replaced { embedded("cpc6128.rom").map_or(self.rom, |en| &en[0x3800..0x4000]) } else { self.rom };
        rom.get(ch as usize * 8 + y).copied().unwrap_or(0)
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

/// Nature d'une ligne du menu : couleur, et si la navigation s'y arrête. CD-UI-002.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Action, sous-menu, navigateur ou dialogue.
    Item,
    /// Réglage qui défile (`< valeur >`).
    Choice,
    /// Saisie d'un nom.
    Input,
    /// Information, non sélectionnable.
    Info,
    /// En-tête de section, non sélectionnable.
    Head,
    Blank,
}

impl Style {
    pub fn selectable(self) -> bool {
        matches!(self, Style::Item | Style::Choice | Style::Input)
    }
}

/// Une ligne : libellé à gauche, valeur alignée à droite, `>` pour un sous-menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub value: String,
    pub sub: bool,
    pub style: Style,
}

/// Contenu d'une fenêtre de menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub title: String,
    /// État affiché à droite du titre.
    pub right: String,
    pub lines: Vec<Line>,
    pub selected: usize,
    /// Aide de la ligne choisie, ou message.
    pub footer: String,
    /// Le pied est un message (blanc) et non l'aide (cyan pâle).
    pub message: bool,
}

pub const CYAN: u32 = 0x00_00_FF_FF;
pub const PALE: u32 = 0x00_80_FF_FF;

/// Fenêtre : l'écran texte du CPC, 40 × 25 (colonnes 4 à 43, lignes 5 à 29), pour que la bordure
/// de l'image reste visible tout autour, comme sur le CPC. CD-UI-002.
pub const WIN_COL: usize = 4;
pub const WIN_W: usize = 40;
pub const WIN_ROW: usize = 5;
pub const WIN_H: usize = 25;
/// Largeur utile (une colonne de marge de chaque côté).
pub const INNER: usize = WIN_W - 2;
/// Lignes visibles (titre, filets et pied exclus).
pub const VISIBLE: usize = WIN_H - 4;

/// Raccourcit au milieu avec `~` (`Batman~ce A).dsk`). CD-UI-002.
pub fn fit(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n {
        return s.into();
    }
    if n <= 3 {
        return c[..n].iter().collect();
    }
    let b = (n - 1).div_ceil(2);
    let a = n - 1 - b;
    c[..a].iter().chain(core::iter::once(&'~')).chain(&c[c.len() - b..]).collect()
}

/// Raccourcit par la gauche avec `...` (chemins).
pub fn fit_left(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n {
        return s.into();
    }
    let keep = n.saturating_sub(3);
    "...".chars().chain(c[c.len() - keep..].iter().copied()).take(n).collect()
}

/// Libellé (complété d'espaces) et valeur d'une ligne, sur `INNER + 1` et 1 + valeur colonnes. CD-UI-002.
pub fn layout(l: &Line) -> (String, String) {
    if l.style == Style::Head {
        return (format!(" {:<w$}", l.label, w = INNER), " ".into());
    }
    let arrow = if l.sub { " >" } else { "" };
    let mut v = format!("{}{arrow}", l.value);
    let max_v = INNER.saturating_sub(l.label.chars().count().min(14) + 2);
    if v.chars().count() > max_v {
        v = format!("{}{arrow}", fit(&l.value, max_v.saturating_sub(arrow.len())));
    }
    let vl = v.chars().count();
    let lab = fit(&l.label, INNER - if vl > 0 { vl + 1 } else { 0 });
    let pad = INNER - lab.chars().count() - vl;
    (format!(" {lab}{}", " ".repeat(pad)), format!("{v} "))
}

/// Filet horizontal au milieu d'une ligne de la grille.
fn rule(fb: &mut [u32], row: usize, colour: u32) {
    let y = row * 8 + 3;
    fb[y * FB_W + (WIN_COL + 1) * 16..y * FB_W + (WIN_COL + WIN_W - 1) * 16].fill(colour);
}

/// Dessine le menu par-dessus l'image (déjà assombrie). CD-UI-002.
pub fn draw_menu(fb: &mut [u32], font: Font, v: &View) {
    for r in WIN_ROW..WIN_ROW + WIN_H {
        for c in WIN_COL..WIN_COL + WIN_W {
            draw_char(fb, font, c, r, b' ', YELLOW, BLUE);
        }
    }
    // titre, état à droite
    let right = fit(&v.right, INNER / 2);
    let rn = right.chars().count();
    let title = fit(&v.title, INNER - if rn > 0 { rn + 1 } else { 0 });
    draw_text(fb, font, WIN_COL + 1, WIN_ROW, &title, WHITE, BLUE);
    draw_text(fb, font, WIN_COL + WIN_W - 1 - rn, WIN_ROW, &right, CYAN, BLUE);
    rule(fb, WIN_ROW + 1, CYAN);
    rule(fb, WIN_ROW + WIN_H - 2, CYAN);
    let n = v.lines.len();
    let first = v.selected.saturating_sub(VISIBLE - 1).min(n.saturating_sub(VISIBLE));
    for (i, l) in v.lines.iter().enumerate().skip(first).take(VISIBLE) {
        let row = WIN_ROW + 2 + i - first;
        let on = i == v.selected;
        let bg = if on { YELLOW } else { BLUE };
        let fg = match (on, l.style) {
            (true, _) => BLUE,
            (_, Style::Head) => CYAN,
            (_, Style::Info) => PALE,
            _ => YELLOW,
        };
        let vfg = match (on, l.style) {
            (true, _) => BLUE,
            (_, Style::Head) => CYAN,
            _ => WHITE,
        };
        let (pre, val) = layout(l);
        draw_text(fb, font, WIN_COL, row, &pre, fg, bg);
        draw_text(fb, font, WIN_COL + pre.chars().count(), row, &val, vfg, bg);
    }
    // plus haut, plus bas
    if first > 0 {
        draw_char(fb, font, WIN_COL + WIN_W - 3, WIN_ROW + 1, b'^', CYAN, BLUE);
    }
    if first + VISIBLE < n {
        draw_char(fb, font, WIN_COL + WIN_W - 3, WIN_ROW + WIN_H - 2, b'v', CYAN, BLUE);
    }
    let fg = if v.message { WHITE } else { PALE };
    draw_text(fb, font, WIN_COL + 1, WIN_ROW + WIN_H - 1, &fit(&v.footer, INNER), fg, BLUE);
}

/// Bandeau bref en haut de l'image (ligne 1). CD-UI-004.
pub fn draw_banner(fb: &mut [u32], font: Font, text: &str) {
    let n = text.chars().count().min(COLS - 2);
    draw_char(fb, font, 1, 1, b' ', YELLOW, BLUE);
    draw_text(fb, font, 2, 1, &text.chars().take(n).collect::<String>(), YELLOW, BLUE);
    draw_char(fb, font, 2 + n, 1, b' ', YELLOW, BLUE);
}

/// Pictogramme de l'état du débogage. CD-DBG-015.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugIcon {
    Play,
    Pause,
    End,
}

/// Côté de la pastille, en points de l'écran (un point de l'image fait 2 lignes de haut).
const ICON: usize = 48;
/// Coin haut gauche de la pastille dans l'image.
const ICON_X: usize = FB_W - ICON - 16;
const ICON_Y: usize = 8;

/// Dessine le pictogramme ; `tick` compte les images présentées et fait avancer l'animation.
pub fn draw_debug_icon(fb: &mut [u32], icon: DebugIcon, tick: u32) {
    // éclat de 0 à 100 : clignotement franc pour la pause, pulsation douce pour les autres
    let wave = |period: u32, low: u32| {
        let half = period / 2;
        let t = tick % period;
        low + (100 - low) * half.abs_diff(t) / half
    };
    let (color, light) = match icon {
        DebugIcon::Play => (0x30_E0_50, wave(50, 45)),
        DebugIcon::Pause => (0xFF_B0_20, if tick % 50 < 35 { 100 } else { 30 }),
        DebugIcon::End => (0xFF_20_20, wave(100, 60)),
    };
    let scale = |c: u32, pct: u32| {
        let ch = |s: u32| (((c >> s) & 0xFF) * pct / 100) << s;
        ch(16) | ch(8) | ch(0)
    };
    for y in 0..ICON / 2 {
        for x in 0..ICON {
            let (px, py) = (x as i32, 2 * y as i32);
            let last = ICON as i32 - 1;
            // coins arrondis (rayon 8)
            let (cx, cy) = ((8 - px).max(px - (last - 8)).max(0), (8 - py).max(py - (last - 8)).max(0));
            if cx * cx + cy * cy > 64 {
                continue;
            }
            let inside = match icon {
                DebugIcon::Play => (15..=37).contains(&px) && (py - 23).abs() * 22 <= (37 - px) * 13,
                DebugIcon::Pause => (11..=36).contains(&py) && ((13..=20).contains(&px) || (27..=34).contains(&px)),
                DebugIcon::End => (12..=35).contains(&px) && (11..=36).contains(&py),
            };
            let p = &mut fb[(ICON_Y + y) * FB_W + ICON_X + x];
            *p = if inside { scale(color, light) } else { scale(*p, 30) };
        }
    }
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

    /// Vérifie : CD-UI-001 — ROM française : `\` et les crochets restent ceux de l'ASCII
    #[test]
    fn national_rom_keeps_ascii() {
        let (fr, en) = (embedded("cpc6128f.rom").unwrap(), embedded("cpc6128.rom").unwrap());
        let (f, e) = (Font::from_os_rom(fr), Font::from_os_rom(en));
        let rows = |font: Font, c: u8| (0..8).map(|y| font.row(c, y)).collect::<Vec<_>>();
        assert_ne!(fr[0x3800 + 8 * 0x5C..][..8], en[0x3800 + 8 * 0x5C..][..8], "ç dans la ROM française");
        for c in *b"\\[]@{|}A/" {
            assert_eq!(rows(f, c), rows(e, c), "{}", c as char);
        }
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
        let line = |i: usize| Line { label: format!("entree {i}"), value: String::new(), sub: false, style: Style::Item };
        let v = View {
            title: "T".into(),
            right: "A".into(),
            lines: (0..40).map(line).collect(),
            selected: 30,
            footer: String::new(),
            message: false,
        };
        draw_menu(&mut fb, Font::from_os_rom(&rom), &v);
        let cell = |c: usize, r: usize| fb[r * 8 * FB_W + c * 16 + 8];
        assert_eq!(cell(WIN_COL + 20, WIN_ROW + 2), BLUE, "fond de la fenêtre");
        assert_eq!(cell(WIN_COL + 20, WIN_ROW + 2 + VISIBLE - 1), YELLOW, "entrée choisie visible, en inverse");
        assert_eq!(fb[(WIN_ROW + 1) * 8 * FB_W + 3 * FB_W + (WIN_COL + 5) * 16], CYAN, "filet sous le titre");
        assert_eq!(fb[WIN_ROW * 8 * FB_W + (WIN_COL + WIN_W - 2) * 16], CYAN, "état à droite du titre (barre du A)");
        assert_eq!(cell(0, 0), 0x00_40_20_10, "image assombrie autour");
    }

    /// Vérifie : CD-UI-002
    #[test]
    fn line_layout() {
        let l = |label: &str, value: &str, sub: bool| Line { label: label.into(), value: value.into(), sub, style: Style::Item };
        let (pre, val) = layout(&l("Lecteur A", "jeu.dsk", true));
        assert_eq!((pre.len() + val.len(), val.as_str()), (WIN_W, "jeu.dsk > "), "valeur alignée à droite");
        assert!(pre.starts_with(" Lecteur A "));
        let (pre, val) = layout(&l("Lecteur A", &"x".repeat(60), true));
        assert_eq!(pre.len() + val.len(), WIN_W);
        assert!(val.contains('~') && val.ends_with(" > "), "nom raccourci au milieu : {val}");
        assert_eq!(fit("abcdefghij", 5), "ab~ij");
        assert_eq!(fit_left("sd:/rusty-cpc/disks", 10), "...c/disks");
        let (pre, _) = layout(&Line { label: "Bande".into(), value: String::new(), sub: false, style: Style::Head });
        assert_eq!(pre.len(), INNER + 1);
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

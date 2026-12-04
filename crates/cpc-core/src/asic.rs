//! ASIC des CPC Plus (conception : docs/cycle-en-v/04-conception/plus-asic.md, CD-ASIC-001 à 010).
//!
//! Module autonome (AR-R2) : la machine lui transmet les écritures sur &BCxx, les écritures
//! RMR2, les accès à la page des registres, et applique elle-même les écritures DMA au PSG.

use alloc::boxed::Box;

use crate::gate_array::HW_PALETTE;

/// Séquence attendue après la synchronisation (valeur non nulle puis &00). CD-ASIC-001.
const UNLOCK_SEQ: [u8; 14] =
    [0xFF, 0x77, 0xB3, 0x51, 0xA8, 0xD4, 0x62, 0x39, 0x9C, 0x46, 0x2B, 0x15, 0x8A, 0xCD];

// Décalages dans la page des registres (&4000-&7FFF).
const SPRITE_ATTR: usize = 0x2000;
const PALETTE: usize = 0x2400;
const PRI: usize = 0x2800;
const SPLT: usize = 0x2801;
const SSA_HI: usize = 0x2802;
const SSCR: usize = 0x2804;
const IVR: usize = 0x2805;
const DMA: usize = 0x2C00;
const DCSR: usize = 0x2C0F;

/// Entrée de palette de la bordure ; les couleurs de sprites suivent (17-31).
pub const BORDER: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
struct DmaChannel {
    addr: u16,
    /// Lignes restant à attendre (PAUSE).
    wait: u32,
    loop_addr: u16,
    loops: u16,
}

#[derive(Clone, Debug)]
pub struct Asic {
    pub unlocked: bool,
    /// Octets de la séquence déjà reconnus (`None` : pas synchronisé).
    seq: Option<usize>,
    prev: u8,
    /// Dernier RMR2 écrit (bits 7-5 = 101).
    pub rmr2: u8,
    regs: Box<[u8; 0x4000]>,
    rgb: [u32; 32],
    raster_int: bool,
    /// Interruptions DMA, au format de DCSR (bit 6 − canal).
    dma_int: u8,
    dma_enable: u8,
    last_raster: bool,
    dma: [DmaChannel; 3],
}

impl Default for Asic {
    fn default() -> Self {
        Self::new()
    }
}

/// Niveau 12 bits d'une composante du Gate Array (0, 50 %, 100 %). CD-ASIC-004.
fn level4(c: u32) -> u8 {
    match c {
        0 => 0,
        0xFF => 0xF,
        _ => 6,
    }
}

impl Asic {
    pub fn new() -> Self {
        Asic {
            unlocked: false,
            seq: None,
            prev: 0,
            rmr2: 0,
            regs: Box::new([0; 0x4000]),
            rgb: [0; 32],
            raster_int: false,
            dma_int: 0,
            dma_enable: 0,
            last_raster: false,
            dma: [DmaChannel::default(); 3],
        }
    }

    /// Écriture sur le port de sélection du CRTC (&BCxx). CD-ASIC-001.
    pub fn crtc_select_write(&mut self, v: u8) {
        if v == 0 && self.prev != 0 {
            self.seq = Some(0);
        } else if let Some(i) = self.seq {
            if i == UNLOCK_SEQ.len() {
                self.unlocked = v == 0xEE;
                self.seq = None;
            } else if v == UNLOCK_SEQ[i] {
                self.seq = Some(i + 1);
            } else {
                self.seq = None;
            }
        }
        self.prev = v;
    }

    /// Page de cartouche et position (0 : &0000, 1 : &4000, 2 : &8000) de la ROM basse. CD-ASIC-002.
    pub fn lower_rom(&self) -> (usize, usize) {
        if !self.unlocked {
            return (0, 0);
        }
        let at = match (self.rmr2 >> 3) & 3 {
            1 => 1,
            2 => 2,
            _ => 0,
        };
        ((self.rmr2 & 7) as usize, at)
    }

    /// Page des registres visible en &4000-&7FFF. CD-ASIC-002.
    pub fn registers_mapped(&self) -> bool {
        self.unlocked && self.rmr2 & 0x18 == 0x18
    }

    /// Écriture dans la page des registres (`off` = adresse − &4000). CD-ASIC-003.
    pub fn write(&mut self, off: u16, v: u8) {
        let off = off as usize & 0x3FFF;
        match off {
            0..=0x1FFF => self.regs[off] = v & 0x0F,
            0x2400..=0x243F => {
                self.regs[off] = if off & 1 == 1 { v & 0x0F } else { v };
                self.update_rgb((off - PALETTE) / 2);
            }
            DCSR => {
                self.dma_enable = v & 7;
                self.dma_int &= !(v & 0x70);
            }
            0x2C00..=0x2C0B => {
                self.regs[off] = v;
                let c = (off - DMA) / 4;
                if off & 3 < 2 {
                    let base = DMA + 4 * c;
                    self.dma[c].addr = u16::from_le_bytes([self.regs[base], self.regs[base + 1]]);
                    self.dma[c].wait = 0;
                }
            }
            _ => self.regs[off] = v,
        }
    }

    /// Lecture dans la page des registres. CD-ASIC-003, CD-ASIC-007.
    pub fn read(&self, off: u16) -> u8 {
        let off = off as usize & 0x3FFF;
        match off {
            0x2808..=0x280B | 0x280C | 0x280E => 0x3F,
            0x280D | 0x280F => 0,
            DCSR => self.dma_enable | self.dma_int | (self.last_raster as u8) << 7,
            _ => self.regs[off],
        }
    }

    fn update_rgb(&mut self, i: usize) {
        let lo = self.regs[PALETTE + 2 * i] as u32;
        let hi = self.regs[PALETTE + 2 * i + 1] as u32;
        let (r, g, b) = (lo >> 4, hi & 0x0F, lo & 0x0F);
        self.rgb[i] = (r * 17) << 16 | (g * 17) << 8 | b * 17;
    }

    /// Encre écrite via le Gate Array (pen 0-15 ou bordure 16). CD-ASIC-004.
    pub fn ga_ink(&mut self, entry: usize, hw_colour: u8) {
        let c = HW_PALETTE[hw_colour as usize & 0x1F];
        let (r, g, b) = (level4(c >> 16), level4((c >> 8) & 0xFF), level4(c & 0xFF));
        self.regs[PALETTE + 2 * entry] = r << 4 | b;
        self.regs[PALETTE + 2 * entry + 1] = g;
        self.update_rgb(entry);
    }

    /// Couleur XRGB d'une entrée de palette (0-15 pens, 16 bordure, 17-31 sprites).
    #[inline]
    pub fn rgb(&self, entry: usize) -> u32 {
        self.rgb[entry & 31]
    }

    pub fn pri(&self) -> u8 {
        self.regs[PRI]
    }

    pub fn splt(&self) -> u8 {
        self.regs[SPLT]
    }

    /// Adresse de l'écran partagé (format MA du CRTC, comme R12/R13).
    pub fn ssa(&self) -> u16 {
        u16::from_be_bytes([self.regs[SSA_HI], self.regs[SSA_HI + 1]]) & 0x3FFF
    }

    pub fn sscr(&self) -> u8 {
        self.regs[SSCR]
    }

    /// Superpose les sprites sur 16 pixels de la zone affichée commençant en (x0, y). CD-ASIC-005.
    pub fn overlay_sprites(&self, x0: i32, y: i32, px: &mut [u32; 16]) {
        for n in (0..16).rev() {
            let a = SPRITE_ATTR + 8 * n;
            let zoom = self.regs[a + 4];
            let (zx, zy) = ((zoom >> 2) & 3, zoom & 3);
            if zx == 0 || zy == 0 {
                continue;
            }
            let (mx, my) = (1i32 << (zx - 1), 1i32 << (zy - 1));
            let sx = i16::from_le_bytes([self.regs[a], self.regs[a + 1]]) as i32;
            let sy = i16::from_le_bytes([self.regs[a + 2], self.regs[a + 3]]) as i32;
            if y < sy || y >= sy + 16 * my || x0 + 16 <= sx || x0 >= sx + 16 * mx {
                continue;
            }
            let row = ((y - sy) / my) as usize;
            for (i, p) in px.iter_mut().enumerate() {
                let x = x0 + i as i32;
                if x < sx || x >= sx + 16 * mx {
                    continue;
                }
                let c = self.regs[n * 256 + row * 16 + ((x - sx) / mx) as usize] as usize;
                if c != 0 {
                    *p = self.rgb[BORDER + c];
                }
            }
        }
    }

    /// Interruption raster (CD-ASIC-006), levée par la machine.
    pub fn raise_raster(&mut self) {
        self.raster_int = true;
    }

    pub fn int_pending(&self) -> bool {
        self.raster_int || self.dma_int != 0
    }

    /// Acquittement : renvoie le vecteur IM2. `ga_int` : le Gate Array demandait aussi. CD-ASIC-007.
    pub fn ack(&mut self, ga_int: bool) -> u8 {
        let ivr = self.regs[IVR];
        let cause = if self.raster_int || (ga_int && self.dma_int == 0) {
            self.raster_int = false;
            self.last_raster = true;
            6
        } else if let Some(c) = (0..3).find(|c| self.dma_int & (0x40 >> c) != 0) {
            if ivr & 1 == 0 {
                self.dma_int &= !(0x40 >> c);
            }
            self.last_raster = false;
            2 * c as u8
        } else {
            self.last_raster = true;
            6
        };
        (ivr & 0xF8) | cause
    }

    /// Une fin de HSYNC pour les 3 canaux DMA ; renvoie les écritures PSG (registre, valeur). CD-ASIC-008.
    pub fn dma_line(&mut self, ram: &[u8]) -> [Option<(u8, u8)>; 3] {
        let mut out = [None; 3];
        for (c, slot) in out.iter_mut().enumerate() {
            if self.dma_enable & (1 << c) == 0 {
                continue;
            }
            let prescaler = self.regs[DMA + 4 * c + 2] as u32;
            let ch = &mut self.dma[c];
            if ch.wait > 0 {
                ch.wait -= 1;
                continue;
            }
            let a = (ch.addr.wrapping_add(1) & !1) as usize;
            let w = u16::from_le_bytes([ram[a % ram.len()], ram[(a + 1) % ram.len()]]);
            let mut next = (a as u16).wrapping_add(2);
            match w >> 12 {
                0 => *slot = Some(((w >> 8) as u8 & 0x0F, w as u8)),
                1 => ch.wait = ((w & 0xFFF) as u32 * (prescaler + 1)).saturating_sub(1),
                2 => {
                    ch.loop_addr = next;
                    ch.loops = w & 0xFFF;
                }
                4 => {
                    if w & 0x01 != 0 && ch.loops > 0 {
                        ch.loops -= 1;
                        next = ch.loop_addr;
                    }
                    if w & 0x10 != 0 {
                        self.dma_int |= 0x40 >> c;
                    }
                    if w & 0x20 != 0 {
                        self.dma_enable &= !(1 << c);
                    }
                }
                _ => {}
            }
            self.dma[c].addr = next;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    const FULL: [u8; 17] =
        [0xFF, 0x00, 0xFF, 0x77, 0xB3, 0x51, 0xA8, 0xD4, 0x62, 0x39, 0x9C, 0x46, 0x2B, 0x15, 0x8A, 0xCD, 0xEE];

    fn unlocked() -> Asic {
        let mut a = Asic::new();
        FULL.iter().for_each(|&b| a.crtc_select_write(b));
        a.rmr2 = 0xB8;
        a
    }

    /// Vérifie : CD-ASIC-001
    #[test]
    fn unlock_and_lock_sequence() {
        let mut a = Asic::new();
        FULL.iter().for_each(|&b| a.crtc_select_write(b));
        assert!(a.unlocked);
        FULL[..16].iter().for_each(|&b| a.crtc_select_write(b));
        a.crtc_select_write(0xA5);
        assert!(!a.unlocked, "dernier octet différent de &EE : verrouillé");
        // octet faux au milieu : la séquence échoue
        let mut bad = FULL;
        bad[8] = 0x00;
        bad.iter().for_each(|&b| a.crtc_select_write(b));
        assert!(!a.unlocked);
        // sans synchronisation (pas de &00 après une valeur non nulle) : rien
        let mut a = Asic::new();
        FULL[2..].iter().for_each(|&b| a.crtc_select_write(b));
        assert!(!a.unlocked);
    }

    /// Vérifie : CD-ASIC-002
    #[test]
    fn rmr2_decoding() {
        let mut a = Asic::new();
        a.rmr2 = 0xAB; // page 3 en &4000
        assert_eq!(a.lower_rom(), (0, 0), "verrouillé : page 0 en &0000");
        assert!(!a.registers_mapped());
        a = unlocked();
        a.rmr2 = 0xAB;
        assert_eq!(a.lower_rom(), (3, 1));
        a.rmr2 = 0xB5;
        assert_eq!(a.lower_rom(), (5, 2));
        a.rmr2 = 0xBA;
        assert_eq!(a.lower_rom(), (2, 0));
        assert!(a.registers_mapped());
    }

    /// Vérifie : CD-ASIC-003
    #[test]
    fn register_page_masks() {
        let mut a = unlocked();
        a.write(0x0123, 0xAB);
        assert_eq!(a.read(0x0123), 0x0B, "pixels de sprite sur 4 bits");
        a.write(0x2401, 0xFF);
        assert_eq!(a.read(0x2401), 0x0F, "vert sur 4 bits");
        a.write(0x2400, 0xFF);
        assert_eq!(a.read(0x2400), 0xFF);
        a.write(0x2802, 0x31);
        a.write(0x2803, 0x40);
        assert_eq!(a.ssa(), 0x3140);
        assert_eq!((a.read(0x2808), a.read(0x280D)), (0x3F, 0));
        a.write(0x2C0F, 0x05);
        assert_eq!(a.read(0x2C0F), 0x05);
        a.write(0x2810, 0x5A);
        assert_eq!(a.read(0x2810), 0x5A);
    }

    /// Vérifie : CD-ASIC-004
    #[test]
    fn palette_and_ga_ink() {
        let mut a = unlocked();
        a.write(0x2402, 0xF3); // pen 1 : R = F, B = 3
        a.write(0x2403, 0x08); // G = 8
        assert_eq!(a.rgb(1), 0xFF_88_33);
        a.ga_ink(16, 28); // bordure : rouge 50 %
        assert_eq!((a.read(0x2420), a.read(0x2421)), (0x60, 0x00));
        assert_eq!(a.rgb(BORDER), 0x66_00_00);
        a.ga_ink(0, 11); // blanc brillant
        assert_eq!(a.rgb(0), 0xFF_FF_FF);
    }

    /// Vérifie : CD-ASIC-005
    #[test]
    fn sprite_overlay() {
        let mut a = unlocked();
        a.write(0x2422 + 2 * 0, 0xF0); // couleur de sprite 1 : rouge
        a.write(0x2422 + 2 * 1, 0x0F); // couleur 2 : bleu
        // sprite 1 : x1, en (4, 10), pixel (0,0) couleur 1, pixel (1,0) couleur 0
        a.write(0x0100, 1);
        a.write(0x0102, 1);
        for (i, v) in [4u8, 0, 10, 0, 0b0101].iter().enumerate() {
            a.write(0x2008 + i as u16, *v);
        }
        let mut px = [0u32; 16];
        a.overlay_sprites(0, 10, &mut px);
        assert_eq!(&px[3..7], &[0, 0xFF0000, 0, 0xFF0000], "transparence");
        let mut px = [0u32; 16];
        a.overlay_sprites(0, 9, &mut px);
        assert_eq!(px, [0; 16], "hors du sprite");
        // sprite 0 par-dessus, zoom X ×2, Y ×4, en (-2, 7)
        // (x = -2 et -1 : pixel 0 ; x = 0 et 1 : pixel 1 ; x = 2 et 3 : pixel 2)
        a.write(0x0001, 2);
        for (i, v) in [0xFEu8, 0xFF, 7, 0, 0b1011].iter().enumerate() {
            a.write(0x2000 + i as u16, *v);
        }
        let mut px = [0u32; 16];
        a.overlay_sprites(0, 10, &mut px);
        assert_eq!(&px[..2], &[0x0000FF; 2], "pixel 1 du sprite 0, doublé");
        assert_eq!(px[2], 0, "pixel 2 transparent");
        assert_eq!(px[4], 0xFF0000, "sprite 1 visible là où le sprite 0 est transparent");
        let mut px = [0u32; 16];
        a.overlay_sprites(16, 10, &mut px);
        assert_eq!(px, [0; 16]);
    }

    /// Vérifie : CD-ASIC-007
    #[test]
    fn interrupt_vectors_and_dcsr() {
        let mut a = unlocked();
        a.write(0x2805, 0x50);
        a.raise_raster();
        a.dma_int = 0x20; // canal 1
        assert!(a.int_pending());
        assert_eq!(a.ack(false), 0x56, "raster d'abord");
        assert_eq!(a.read(0x2C0F) & 0x80, 0x80);
        assert_eq!(a.ack(false), 0x52, "puis DMA 1");
        assert!(!a.int_pending(), "effacée à l'acquittement (IVR bit 0 = 0)");
        assert_eq!(a.read(0x2C0F) & 0x80, 0);
        a.write(0x2805, 0x51);
        a.dma_int = 0x10;
        assert_eq!(a.ack(true), 0x54, "DMA 2 avant le Gate Array");
        assert!(a.int_pending(), "IVR bit 0 = 1 : reste en attente");
        a.write(0x2C0F, 0x10);
        assert!(!a.int_pending(), "effacée par DCSR");
        assert_eq!(a.ack(true), 0x56, "interruption du Gate Array");
    }

    /// Vérifie : CD-ASIC-008
    #[test]
    fn dma_program() {
        let mut a = unlocked();
        let mut ram = vec![0u8; 0x10000];
        let prog: [u16; 7] = [
            0x0807, // LOAD R8, 7
            0x2002, // REPEAT 2
            0x0901, // LOAD R9, 1
            0x4001, // LOOP
            0x1003, // PAUSE 3 (prescaler 1 : 6 lignes)
            0x4030, // INT + STOP
            0x0A0A,
        ];
        for (i, w) in prog.iter().enumerate() {
            ram[0x100 + 2 * i..0x102 + 2 * i].copy_from_slice(&w.to_le_bytes());
        }
        a.write(0x2C00, 0x00);
        a.write(0x2C01, 0x01);
        a.write(0x2C02, 1);
        a.write(0x2C0F, 0x01);
        let mut log = vec![];
        for line in 0..20 {
            if let Some(w) = a.dma_line(&ram)[0] {
                log.push((line, w));
            }
            if a.int_pending() {
                log.push((line, (0xFF, 0xFF)));
                break;
            }
        }
        assert_eq!(
            log,
            vec![
                (0, (8, 7)),
                (2, (9, 1)),
                (4, (9, 1)),
                (6, (9, 1)),
                (14, (0xFF, 0xFF)), // PAUSE en ligne 8, reprise 6 lignes plus tard
            ]
        );
        assert_eq!(a.read(0x2C0F) & 7, 0, "canal arrêté");
        assert_eq!(a.read(0x2C0F) & 0x40, 0x40);
    }
}

//! Gate Array 40007/40010 du CPC (conception : docs/cycle-en-v/04-conception/gate-array.md).

const L0: u32 = 0x00;
const L1: u32 = 0x80;
const L2: u32 = 0xFF;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}

/// Les 32 couleurs matérielles (XRGB). CD-GA-002.
pub const HW_PALETTE: [u32; 32] = [
    rgb(L1, L1, L1), // 0  blanc
    rgb(L1, L1, L1), // 1  blanc
    rgb(L0, L2, L1), // 2  vert marin
    rgb(L2, L2, L1), // 3  jaune pastel
    rgb(L0, L0, L1), // 4  bleu
    rgb(L2, L0, L1), // 5  pourpre
    rgb(L0, L1, L1), // 6  cyan
    rgb(L2, L1, L1), // 7  rose
    rgb(L2, L0, L1), // 8  pourpre
    rgb(L2, L2, L1), // 9  jaune pastel
    rgb(L2, L2, L0), // 10 jaune vif
    rgb(L2, L2, L2), // 11 blanc brillant
    rgb(L2, L0, L0), // 12 rouge vif
    rgb(L2, L0, L2), // 13 magenta vif
    rgb(L2, L1, L0), // 14 orange
    rgb(L2, L1, L2), // 15 magenta pastel
    rgb(L0, L0, L1), // 16 bleu
    rgb(L0, L2, L1), // 17 vert marin
    rgb(L0, L2, L0), // 18 vert vif
    rgb(L0, L2, L2), // 19 cyan vif
    rgb(L0, L0, L0), // 20 noir
    rgb(L0, L0, L2), // 21 bleu vif
    rgb(L0, L1, L0), // 22 vert
    rgb(L0, L1, L2), // 23 bleu ciel
    rgb(L1, L0, L1), // 24 magenta
    rgb(L1, L2, L1), // 25 vert pastel
    rgb(L1, L2, L0), // 26 citron vert
    rgb(L1, L2, L2), // 27 cyan pastel
    rgb(L1, L0, L0), // 28 rouge
    rgb(L1, L0, L2), // 29 mauve
    rgb(L1, L1, L0), // 30 jaune
    rgb(L1, L1, L2), // 31 bleu pastel
];

#[derive(Clone, Debug)]
pub struct GateArray {
    pen_sel: u8,
    border_sel: bool,
    /// Couleur matérielle de chaque pen (0-15) et de la bordure (16).
    pub ink: [u8; 17],
    mode: u8,
    pending_mode: u8,
    pub lower_rom: bool,
    pub upper_rom: bool,
    r52: u8,
    int: bool,
    vsync_delay: u8,
    /// Plus : PRI actif, les interruptions des 52 lignes sont supprimées (CD-ASIC-006).
    pub suppress_int: bool,
}

impl Default for GateArray {
    fn default() -> Self {
        Self::new()
    }
}

impl GateArray {
    /// État après reset. CD-GA-010.
    pub fn new() -> Self {
        GateArray {
            pen_sel: 0,
            border_sel: false,
            ink: [20; 17],
            mode: 1,
            pending_mode: 1,
            lower_rom: true,
            upper_rom: true,
            r52: 0,
            int: false,
            vsync_delay: 0,
            suppress_int: false,
        }
    }

    /// Écriture sur le port &7Fxx. CD-GA-001 à 003, 008.
    pub fn write(&mut self, v: u8) {
        match v >> 6 {
            0 => {
                self.border_sel = v & 0x10 != 0;
                self.pen_sel = v & 0x0F;
            }
            1 => {
                let idx = if self.border_sel { 16 } else { self.pen_sel as usize };
                self.ink[idx] = v & 0x1F;
            }
            2 => {
                self.pending_mode = v & 3;
                self.lower_rom = v & 0x04 == 0;
                self.upper_rom = v & 0x08 == 0;
                if v & 0x10 != 0 {
                    self.r52 = 0;
                    self.int = false;
                }
            }
            _ => {} // configuration RAM : traitée par la machine
        }
    }

    pub fn mode(&self) -> u8 {
        self.mode
    }

    /// Sélection courante (format de l'écriture : bit 4 = bordure). CD-SNA-001.
    pub fn pen_select(&self) -> u8 {
        if self.border_sel {
            0x10
        } else {
            self.pen_sel
        }
    }

    /// Valeur du registre mode/ROMs (bits 7-6 = 10). CD-SNA-001.
    pub fn rmr(&self) -> u8 {
        0x80 | self.pending_mode | (!self.lower_rom as u8) << 2 | (!self.upper_rom as u8) << 3
    }

    /// Restauration : le mode est appliqué sans attendre la HSYNC. CD-SNA-001.
    pub fn restore(&mut self, pen_select: u8, ink: &[u8; 17], rmr: u8) {
        *self = GateArray::new();
        self.ink = ink.map(|c| c & 0x1F);
        self.write(rmr & 0x8F);
        self.mode = self.pending_mode;
        self.write(pen_select & 0x1F);
    }

    #[inline]
    pub fn pen_rgb(&self, pen: u8) -> u32 {
        HW_PALETTE[self.ink[pen as usize & 15] as usize]
    }

    #[inline]
    pub fn border_rgb(&self) -> u32 {
        HW_PALETTE[self.ink[16] as usize]
    }

    /// Front de HSYNC : le mode est appliqué au début (CD-GA-004),
    /// le compteur avance à la fin (CD-GA-005, CD-GA-007).
    pub fn hsync_edge(&mut self, start: bool) {
        if start {
            self.mode = self.pending_mode;
            return;
        }
        self.r52 += 1;
        if self.r52 == 52 {
            self.r52 = 0;
            self.int |= !self.suppress_int;
        }
        if self.vsync_delay > 0 {
            self.vsync_delay -= 1;
            if self.vsync_delay == 0 {
                if self.r52 >= 32 {
                    self.int |= !self.suppress_int;
                }
                self.r52 = 0;
            }
        }
    }

    pub fn vsync_edge(&mut self, start: bool) {
        if start {
            self.vsync_delay = 2;
        }
    }

    /// Plus : une interruption raster remet à 0 le bit 5 du compteur R52 (CD-ASIC-006).
    pub fn pri_reset(&mut self) {
        self.r52 &= !0x20;
    }

    pub fn int_pending(&self) -> bool {
        self.int
    }

    /// Acquittement d'interruption. CD-GA-006.
    pub fn ack(&mut self) {
        self.int = false;
        self.r52 &= 0x1F;
    }

    /// Convertit un octet vidéo en 8 pens (résolution mode 2). CD-GA-009.
    pub fn decode(&self, b: u8, out: &mut [u8; 8]) {
        decode_byte(self.mode, b, out)
    }
}

pub fn decode_byte(mode: u8, b: u8, out: &mut [u8; 8]) {
    let bit = |n: u8| (b >> n) & 1;
    match mode {
        0 => {
            let p0 = bit(7) | (bit(3) << 1) | (bit(5) << 2) | (bit(1) << 3);
            let p1 = bit(6) | (bit(2) << 1) | (bit(4) << 2) | (bit(0) << 3);
            out[..4].fill(p0);
            out[4..].fill(p1);
        }
        1 => {
            for i in 0..4u8 {
                let p = bit(7 - i) | (bit(3 - i) << 1);
                out[i as usize * 2] = p;
                out[i as usize * 2 + 1] = p;
            }
        }
        2 => {
            for (i, o) in out.iter_mut().enumerate() {
                *o = bit(7 - i as u8);
            }
        }
        _ => {
            let p0 = bit(7) | (bit(3) << 1);
            let p1 = bit(6) | (bit(2) << 1);
            out[..4].fill(p0);
            out[4..].fill(p1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hsync(ga: &mut GateArray) {
        ga.hsync_edge(true);
        ga.hsync_edge(false);
    }

    /// Vérifie : CD-GA-010
    #[test]
    fn reset_state() {
        let ga = GateArray::new();
        assert_eq!(ga.mode(), 1);
        assert!(ga.lower_rom && ga.upper_rom);
        assert!(!ga.int_pending());
    }

    /// Vérifie : CD-GA-001, CD-GA-002
    #[test]
    fn select_and_set_colour() {
        let mut ga = GateArray::new();
        ga.write(0x03); // pen 3
        ga.write(0x40 | 12); // rouge vif
        assert_eq!(ga.ink[3], 12);
        assert_eq!(ga.pen_rgb(3), 0xFF0000);
        ga.write(0x10); // bordure
        ga.write(0x40 | 0x15); // bleu vif
        assert_eq!(ga.border_rgb(), 0x0000FF);
        assert_eq!(ga.ink[3], 12, "la bordure n'écrase pas le pen 3");
    }

    /// Vérifie : CD-GA-002
    #[test]
    fn hardware_palette_levels() {
        assert_eq!(HW_PALETTE[20], 0x000000);
        assert_eq!(HW_PALETTE[11], 0xFFFFFF);
        assert_eq!(HW_PALETTE[0], 0x808080);
        // 27 couleurs distinctes
        let mut v: alloc::vec::Vec<u32> = HW_PALETTE.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), 27);
    }

    /// Vérifie : CD-GA-003, CD-GA-004
    #[test]
    fn rmr_rom_flags_and_mode_latch() {
        let mut ga = GateArray::new();
        ga.write(0x80 | 0x0C | 2); // mode 2, ROM basse et haute désactivées
        assert!(!ga.lower_rom && !ga.upper_rom);
        assert_eq!(ga.mode(), 1, "le mode attend le HSYNC");
        ga.hsync_edge(true);
        assert_eq!(ga.mode(), 2);
        ga.write(0x80);
        assert!(ga.lower_rom && ga.upper_rom);
    }

    /// Vérifie : CD-GA-005
    #[test]
    fn interrupt_every_52_lines() {
        let mut ga = GateArray::new();
        for _ in 0..51 {
            hsync(&mut ga);
        }
        assert!(!ga.int_pending());
        hsync(&mut ga);
        assert!(ga.int_pending());
    }

    /// Vérifie : CD-GA-006
    #[test]
    fn ack_clears_bit5() {
        let mut ga = GateArray::new();
        for _ in 0..52 {
            hsync(&mut ga);
        }
        // l'interruption n'est pas servie tout de suite : 40 lignes passent
        for _ in 0..40 {
            hsync(&mut ga);
        }
        ga.ack();
        assert!(!ga.int_pending());
        assert_eq!(ga.r52, 40 & 0x1F);
    }

    /// Vérifie : CD-GA-007
    #[test]
    fn vsync_resync() {
        let mut ga = GateArray::new();
        for _ in 0..40 {
            hsync(&mut ga);
        }
        ga.vsync_edge(true);
        hsync(&mut ga);
        assert!(!ga.int_pending());
        hsync(&mut ga);
        assert!(ga.int_pending(), "R52 >= 32 à la resynchro : interruption");
        assert_eq!(ga.r52, 0);

        let mut ga = GateArray::new();
        for _ in 0..10 {
            hsync(&mut ga);
        }
        ga.vsync_edge(true);
        hsync(&mut ga);
        hsync(&mut ga);
        assert!(!ga.int_pending(), "R52 < 32 : pas d'interruption");
        assert_eq!(ga.r52, 0);
    }

    /// Vérifie : CD-GA-008
    #[test]
    fn ram_config_ignored() {
        let mut ga = GateArray::new();
        let before = ga.clone();
        ga.write(0xC1);
        assert_eq!(ga.ink, before.ink);
        assert_eq!(ga.pending_mode, before.pending_mode);
    }

    /// Vérifie : CD-GA-009
    #[test]
    fn pixel_decoding() {
        let mut o = [0u8; 8];
        decode_byte(2, 0b1010_0001, &mut o);
        assert_eq!(o, [1, 0, 1, 0, 0, 0, 0, 1]);
        // Mode 1 : pixel 0 = bits 7 (b0) et 3 (b1)
        decode_byte(1, 0b1000_1000, &mut o);
        assert_eq!(o, [3, 3, 0, 0, 0, 0, 0, 0]);
        decode_byte(1, 0b0000_0001, &mut o);
        assert_eq!(o, [0, 0, 0, 0, 0, 0, 2, 2]);
        // Mode 0 : pixel 0 = bits 7,3,5,1 -> b0..b3
        decode_byte(0, 0b0000_0010, &mut o);
        assert_eq!(o, [8, 8, 8, 8, 0, 0, 0, 0]);
        decode_byte(0, 0b0101_0101, &mut o);
        assert_eq!(o, [0, 0, 0, 0, 15, 15, 15, 15]);
        // Mode 3 : 2 bits seulement
        decode_byte(3, 0b1000_1010, &mut o);
        assert_eq!(o, [3, 3, 3, 3, 0, 0, 0, 0]);
    }
}

//! CRTC 6845 (conception : docs/cycle-en-v/04-conception/crtc.md).

/// Masques d'écriture des registres R0-R17. CD-CRTC-001.
const MASKS: [u8; 18] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0x7F, 0x1F, 0x7F, 0x7F, 0xFF, 0x1F, 0x7F, 0x1F, 0x3F, 0xFF, 0x3F, 0xFF,
    0x3F, 0xFF,
];

/// Valeurs programmées par le firmware du CPC.
pub const CPC_DEFAULTS: [u8; 16] = [63, 40, 46, 0x8E, 38, 0, 25, 30, 0, 7, 0, 0, 0x30, 0, 0, 0];

/// Sorties du CRTC pour le caractère courant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CrtcOut {
    pub ma: u16,
    pub ra: u8,
    pub disp: bool,
    pub hsync: bool,
    pub vsync: bool,
}

#[derive(Clone, Debug)]
pub struct Crtc {
    pub ctype: u8,
    pub regs: [u8; 18],
    sel: u8,
    hcc: u8,
    vlc: u8,
    vcc: u8,
    in_adjust: bool,
    adjust_count: u8,
    ma_row: u16,
    hsync: bool,
    hsync_count: u8,
    vsync: bool,
    vsync_count: u8,
    /// Fin d'affichage verticale atteinte (VCC = R6), jusqu'à la trame suivante. CD-CRTC-006.
    v_off: bool,
}

impl Crtc {
    pub fn new(ctype: u8) -> Self {
        let mut c = Crtc {
            ctype,
            regs: [0; 18],
            sel: 0,
            hcc: 0,
            vlc: 0,
            vcc: 0,
            in_adjust: false,
            adjust_count: 0,
            ma_row: 0,
            hsync: false,
            hsync_count: 0,
            vsync: false,
            vsync_count: 0,
            v_off: false,
        };
        c.regs[..16].copy_from_slice(&CPC_DEFAULTS);
        c.new_frame();
        c
    }

    pub fn select(&mut self, r: u8) {
        self.sel = r & 0x1F;
    }

    /// Registre sélectionné (snapshots).
    pub fn selected(&self) -> u8 {
        self.sel
    }

    pub fn write(&mut self, v: u8) {
        if let Some(m) = MASKS.get(self.sel as usize) {
            self.regs[self.sel as usize] = v & m;
        }
    }

    /// Lecture du registre sélectionné (&BFxx). CD-CRTC-008.
    pub fn read_reg(&self) -> u8 {
        let r = self.sel as usize;
        let readable = match self.ctype {
            1 => (14..=17).contains(&r),
            _ => (12..=17).contains(&r),
        };
        if readable {
            self.regs[r]
        } else {
            0
        }
    }

    /// Port d'état (&BExx). CD-CRTC-008.
    pub fn read_status(&self) -> u8 {
        match self.ctype {
            1 => {
                if self.v_off {
                    0x20
                } else {
                    0
                }
            }
            3 | 4 => self.read_reg(),
            _ => 0xFF,
        }
    }

    fn hsync_width(&self) -> u8 {
        self.regs[3] & 0x0F
    }

    /// CD-CRTC-005
    fn vsync_width(&self) -> u8 {
        match self.ctype {
            1 | 2 => 16,
            _ => match self.regs[3] >> 4 {
                0 => 16,
                w => w,
            },
        }
    }

    fn new_frame(&mut self) {
        self.vcc = 0;
        self.vlc = 0;
        self.in_adjust = false;
        self.v_off = false;
        self.ma_row = (((self.regs[12] as u16) << 8) | self.regs[13] as u16) & 0x3FFF;
        self.check_vsync_start();
    }

    fn check_vsync_start(&mut self) {
        if self.vcc == self.regs[7] && !self.vsync {
            self.vsync = true;
            self.vsync_count = 0;
        }
    }

    /// Sortie pour la position courante (sans avancer).
    pub fn output(&self) -> CrtcOut {
        CrtcOut {
            ma: self.ma_row.wrapping_add(self.hcc as u16) & 0x3FFF,
            ra: self.vlc,
            disp: self.hcc < self.regs[1] && !self.v_off && !self.in_adjust,
            hsync: self.hsync,
            vsync: self.vsync,
        }
    }

    /// Avance d'un caractère (1 µs) et renvoie les sorties à la nouvelle position.
    /// CD-CRTC-002 à 007.
    pub fn tick(&mut self) -> CrtcOut {
        if self.hsync {
            self.hsync_count += 1;
            if self.hsync_count >= self.hsync_width() {
                self.hsync = false;
            }
        }
        if self.hcc == self.regs[0] {
            self.hcc = 0;
            self.end_of_line();
        } else {
            self.hcc = self.hcc.wrapping_add(1);
        }
        if self.hcc == self.regs[2] && self.hsync_width() != 0 && !self.hsync {
            self.hsync = true;
            self.hsync_count = 0;
        }
        // égalité et non comparaison : relever R6 après coup ne rallume pas l'affichage
        if self.vcc == self.regs[6] {
            self.v_off = true;
        }
        self.output()
    }

    fn end_of_line(&mut self) {
        if self.vsync {
            self.vsync_count += 1;
            if self.vsync_count >= self.vsync_width() {
                self.vsync = false;
            }
        }
        if self.in_adjust {
            self.vlc = self.vlc.wrapping_add(1) & 0x1F;
            self.adjust_count += 1;
            if self.adjust_count >= self.regs[5] {
                self.new_frame();
            }
        } else if self.vlc == self.regs[9] {
            self.vlc = 0;
            self.ma_row = self.ma_row.wrapping_add(self.regs[1] as u16) & 0x3FFF;
            if self.vcc == self.regs[4] {
                if self.regs[5] > 0 {
                    self.in_adjust = true;
                    self.adjust_count = 0;
                    self.vcc = self.vcc.wrapping_add(1) & 0x7F;
                } else {
                    self.new_frame();
                }
            } else {
                self.vcc = self.vcc.wrapping_add(1) & 0x7F;
                self.check_vsync_start();
            }
        } else {
            self.vlc = self.vlc.wrapping_add(1) & 0x1F;
        }
    }
}

/// Adresse mémoire vidéo du premier octet d'un caractère. CD-CRTC-009.
#[inline]
pub fn video_address(ma: u16, ra: u8) -> u16 {
    ((ma & 0x3000) << 2) | (((ra & 7) as u16) << 11) | ((ma & 0x3FF) << 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Avance jusqu'au prochain front montant de VSYNC ; renvoie le nombre de µs.
    fn until_vsync(c: &mut Crtc) -> u32 {
        let mut n = 0;
        let mut prev = c.output().vsync;
        loop {
            let o = c.tick();
            n += 1;
            if o.vsync && !prev {
                return n;
            }
            prev = o.vsync;
            assert!(n < 100_000, "pas de VSYNC");
        }
    }

    /// Vérifie : CD-CRTC-001
    #[test]
    fn register_masks() {
        let mut c = Crtc::new(0);
        c.select(4);
        c.write(0xFF);
        assert_eq!(c.regs[4], 0x7F);
        c.select(9);
        c.write(0xFF);
        assert_eq!(c.regs[9], 0x1F);
        c.select(12);
        c.write(0xFF);
        assert_eq!(c.regs[12], 0x3F);
        c.select(20);
        c.write(0x55); // registre inexistant : ignoré
    }

    /// Vérifie : CD-CRTC-002, CD-CRTC-004 (SP-TIM-001)
    #[test]
    fn default_timing_frame() {
        let mut c = Crtc::new(1);
        until_vsync(&mut c);
        assert_eq!(until_vsync(&mut c), 19_968);
        // ligne de 64 µs
        let mut hs = 0;
        for _ in 0..64 * 10 {
            let prev = c.output().hsync;
            if c.tick().hsync && !prev {
                hs += 1;
            }
        }
        assert_eq!(hs, 10);
    }

    /// Vérifie : CD-CRTC-003
    #[test]
    fn hsync_position_width() {
        let mut c = Crtc::new(0);
        let mut active = alloc::vec::Vec::new();
        // ligne complète à partir de hcc = 0
        for i in 0..64u8 {
            if c.output().hsync {
                active.push(i);
            }
            c.tick();
        }
        assert_eq!(active.first(), Some(&46));
        assert_eq!(active.len(), 14);
        assert_eq!(active.last(), Some(&59));
    }

    /// Vérifie : CD-CRTC-005
    #[test]
    fn vsync_width_by_type() {
        fn width(ctype: u8, r3: u8) -> u32 {
            let mut c = Crtc::new(ctype);
            c.regs[3] = r3;
            until_vsync(&mut c);
            let mut n = 0;
            while c.output().vsync {
                c.tick();
                n += 1;
            }
            n / 64
        }
        assert_eq!(width(1, 0x8E), 16);
        assert_eq!(width(0, 0x8E), 8);
        assert_eq!(width(0, 0x0E), 16);
    }

    /// Vérifie : CD-CRTC-006
    #[test]
    fn display_enable() {
        let mut c = Crtc::new(0);
        until_vsync(&mut c);
        let mut n = 0;
        for _ in 0..19_968 {
            if c.tick().disp {
                n += 1;
            }
        }
        assert_eq!(n, 40 * 200);
    }

    /// Vérifie : CD-CRTC-006, CD-CRTC-008
    #[test]
    fn display_end_latch() {
        /// Avance de `rows` rangées standard (8 lignes de 64 µs).
        fn rows(c: &mut Crtc, rows: u32) {
            for _ in 0..rows * 8 * 64 {
                c.tick();
            }
        }
        // R6 relevé après la coupure (Amiga Demo 4) : rien avant la trame suivante
        let mut c = Crtc::new(1);
        c.regs[6] = 10;
        rows(&mut c, 9);
        assert!(c.output().disp);
        assert_eq!(c.read_status(), 0);
        rows(&mut c, 3);
        assert!(!c.output().disp);
        assert_eq!(c.read_status(), 0x20);
        c.regs[6] = 21;
        rows(&mut c, 1);
        assert!(!c.output().disp, "R6 relevé en cours de trame : affichage toujours coupé");
        assert_eq!(c.read_status(), 0x20);
        rows(&mut c, 26); // rangée 0 de la trame suivante
        assert!(c.output().disp);
        assert_eq!(c.read_status(), 0);

        // R6 abaissé sous la rangée courante : l'égalité n'arrive plus, pas de coupure
        rows(&mut c, 12);
        c.regs[6] = 5;
        rows(&mut c, 15);
        assert!(c.output().disp);

        // R6 = rangée courante : coupure immédiate
        c.regs[6] = 27;
        assert!(!c.tick().disp);

        // R6 = 0 : rien d'affiché
        let mut c = Crtc::new(0);
        c.regs[6] = 0;
        assert!((0..19_968).all(|_| !c.tick().disp));
    }

    /// Vérifie : CD-CRTC-007
    #[test]
    fn memory_address_progression() {
        let c = Crtc::new(0);
        assert_eq!(c.output().ma, 0x3000);
        let mut c = c;
        // 8 lignes de 64 µs = une rangée
        for _ in 0..64 * 8 {
            c.tick();
        }
        let o = c.output();
        assert_eq!((o.ma, o.ra), (0x3000 + 40, 0));
        c.tick();
        assert_eq!(c.output().ma, 0x3000 + 41);
    }

    /// Vérifie : CD-CRTC-008
    #[test]
    fn register_read_by_type() {
        for (t, r12) in [(0u8, 0x30u8), (1, 0)] {
            let mut c = Crtc::new(t);
            c.select(12);
            assert_eq!(c.read_reg(), r12, "type {t}");
            c.select(14);
            c.write(0x12);
            assert_eq!(c.read_reg(), 0x12);
            c.select(1);
            assert_eq!(c.read_reg(), 0);
        }
        assert_eq!(Crtc::new(0).read_status(), 0xFF);
    }

    /// Vérifie : CD-CRTC-009
    #[test]
    fn video_address() {
        assert_eq!(super::video_address(0x3000, 0), 0xC000);
        assert_eq!(super::video_address(0x3000, 1), 0xC800);
        assert_eq!(super::video_address(0x3000 + 40, 0), 0xC050);
        assert_eq!(super::video_address(0x0000, 7), 0x3800);
    }
}

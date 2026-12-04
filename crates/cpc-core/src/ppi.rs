//! PPI 8255 du CPC (conception : docs/cycle-en-v/04-conception/ppi-psg.md).

/// Fonction demandée au PSG par les bits 7-6 du port C. CD-PPI-005.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsgFunction {
    Inactive,
    Read,
    Write,
    Select,
}

#[derive(Clone, Debug)]
pub struct Ppi {
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub control: u8,
    /// Liaisons LK1-LK3 : fabricant (7 = Amstrad).
    pub manufacturer: u8,
    /// Liaison LK4 : true = 50 Hz.
    pub hz50: bool,
}

impl Default for Ppi {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppi {
    pub fn new() -> Self {
        Ppi {
            a: 0,
            b: 0,
            c: 0,
            control: 0x9B, // tout en entrée après reset
            manufacturer: 7,
            hz50: true,
        }
    }

    pub fn port_a_input(&self) -> bool {
        self.control & 0x10 != 0
    }

    /// Écriture de contrôle (&F7xx). CD-PPI-002, CD-PPI-003.
    pub fn write_control(&mut self, v: u8) {
        if v & 0x80 != 0 {
            self.control = v;
            self.a = 0;
            self.b = 0;
            self.c = 0;
        } else {
            let bit = (v >> 1) & 7;
            if v & 1 != 0 {
                self.c |= 1 << bit;
            } else {
                self.c &= !(1 << bit);
            }
        }
    }

    pub fn write_a(&mut self, v: u8) {
        self.a = v;
    }

    pub fn write_c(&mut self, v: u8) {
        self.c = v;
    }

    /// Port B en lecture. CD-PPI-004.
    pub fn read_b(&self, vsync: bool, cassette_in: bool) -> u8 {
        (vsync as u8)
            | ((self.manufacturer & 7) << 1)
            | ((self.hz50 as u8) << 4)
            | 0x20
            | 0x40
            | ((cassette_in as u8) << 7)
    }

    pub fn read_c(&self) -> u8 {
        self.c
    }

    /// Ligne clavier sélectionnée (bits 0-3 du port C). CD-PPI-005.
    pub fn keyboard_line(&self) -> u8 {
        self.c & 0x0F
    }

    pub fn cassette_motor(&self) -> bool {
        self.c & 0x10 != 0
    }

    pub fn psg_function(&self) -> PsgFunction {
        match self.c >> 6 {
            0 => PsgFunction::Inactive,
            1 => PsgFunction::Read,
            2 => PsgFunction::Write,
            _ => PsgFunction::Select,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie : CD-PPI-002
    #[test]
    fn mode_set_resets_outputs() {
        let mut p = Ppi::new();
        p.write_control(0x82); // A sortie, B entrée, C sortie
        assert!(!p.port_a_input());
        p.write_c(0xFF);
        p.write_a(0x12);
        p.write_control(0x92); // A entrée
        assert!(p.port_a_input());
        assert_eq!((p.a, p.c), (0, 0));
    }

    /// Vérifie : CD-PPI-003
    #[test]
    fn port_c_bit_set_reset() {
        let mut p = Ppi::new();
        p.write_control(0x82);
        p.write_control(0x09); // bit 4 à 1 (moteur)
        assert!(p.cassette_motor());
        assert_eq!(p.c, 0x10);
        p.write_control(0x0F); // bit 7 à 1
        assert_eq!(p.c, 0x90);
        p.write_control(0x08); // bit 4 à 0
        assert_eq!(p.c, 0x80);
    }

    /// Vérifie : CD-PPI-004
    #[test]
    fn port_b_composition() {
        let p = Ppi::new();
        assert_eq!(p.read_b(false, false), 0x7E); // Amstrad, 50 Hz
        assert_eq!(p.read_b(true, true), 0xFF);
        let mut p = Ppi::new();
        p.manufacturer = 4; // Schneider
        p.hz50 = false;
        assert_eq!(p.read_b(false, false), 0x68);
    }

    /// Vérifie : CD-PPI-005, CD-PPI-006
    #[test]
    fn psg_function_lines() {
        let mut p = Ppi::new();
        p.write_control(0x82);
        p.write_c(0xC5);
        assert_eq!(p.psg_function(), PsgFunction::Select);
        assert_eq!(p.keyboard_line(), 5);
        p.write_c(0x80);
        assert_eq!(p.psg_function(), PsgFunction::Write);
        p.write_c(0x40);
        assert_eq!(p.psg_function(), PsgFunction::Read);
        p.write_c(0x00);
        assert_eq!(p.psg_function(), PsgFunction::Inactive);
    }
}

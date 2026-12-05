//! Multiface II de Romantic Robot (conception : docs/cycle-en-v/04-conception/multiface.md, CD-MF2).

use alloc::boxed::Box;

pub const MF_ROM_SIZE: usize = 0x2000;
pub const MF_RAM_SIZE: usize = 0x2000;
/// Signature de la ROM du boîtier.
const SIGNATURE: (usize, &[u8]) = (0x0D32, b"MULTIFACE 2");

#[derive(Clone)]
pub struct Multiface {
    rom: Box<[u8; MF_ROM_SIZE]>,
    ram: Box<[u8; MF_RAM_SIZE]>,
    /// ROM et RAM du boîtier visibles en &0000-&3FFF.
    pub paged: bool,
    /// Les ports &FEE8/&FEEA répondent.
    pub visible: bool,
    /// Bouton STOP enfoncé, en attente du retour au programme.
    pub stop: bool,
    /// Appels de &0065 depuis la NMI. CD-MF2-006.
    calls_0065: u8,
}

impl Multiface {
    /// Boîtier avec sa ROM ; `None` si la signature manque. CD-MF2-007.
    pub fn new(rom: &[u8]) -> Option<Multiface> {
        let (at, sig) = SIGNATURE;
        if rom.len() < MF_ROM_SIZE || rom.get(at..at + sig.len()) != Some(sig) {
            return None;
        }
        let mut r = Box::new([0u8; MF_ROM_SIZE]);
        r.copy_from_slice(&rom[..MF_ROM_SIZE]);
        Some(Multiface { rom: r, ram: Box::new([0; MF_RAM_SIZE]), paged: false, visible: true, stop: false, calls_0065: 0 })
    }

    /// Reset du CPC : boîtier désactivé et visible, RAM conservée. CD-MF2-001.
    pub fn reset(&mut self) {
        self.paged = false;
        self.stop = false;
        self.visible = true;
        self.calls_0065 = 0;
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram[..]
    }

    /// Lecture en &0000-&3FFF si le boîtier est activé. CD-MF2-002.
    #[inline]
    pub fn read(&self, addr: u16) -> Option<u8> {
        if !self.paged || addr >= 0x4000 {
            return None;
        }
        let a = addr as usize;
        Some(if a < 0x2000 { self.rom[a] } else { self.ram[a - 0x2000] })
    }

    /// Écriture : vrai si elle va à la RAM du boîtier. CD-MF2-002.
    #[inline]
    pub fn write(&mut self, addr: u16, v: u8) -> bool {
        if self.paged && (0x2000..0x4000).contains(&addr) {
            self.ram[addr as usize - 0x2000] = v;
            true
        } else {
            false
        }
    }

    /// Lecture d'opcode : le second appel de &0065 rend le boîtier invisible. CD-MF2-006.
    #[inline]
    pub fn m1(&mut self, addr: u16) {
        if addr == 0x0065 && self.paged && self.stop {
            self.calls_0065 += 1;
            if self.calls_0065 >= 2 {
                self.visible = false;
                self.stop = false;
                self.calls_0065 = 0;
            }
        }
    }

    fn put(&mut self, addr: u16, v: u8) {
        self.ram[addr as usize - 0x2000] = v;
    }

    /// Écriture de port : ports du boîtier et espionnage. CD-MF2-003, CD-MF2-004.
    pub fn io_write(&mut self, port: u16, v: u8) {
        match port {
            0xFEE8 if self.visible => self.paged = true,
            0xFEEA => self.paged = false,
            _ => {}
        }
        match port >> 8 {
            0x7F => match v >> 6 {
                0 => self.put(0x3FCF, v),
                1 => {
                    let pen = self.ram[0x3FCF - 0x2000] as u16;
                    self.put(0x3F90 | ((pen & 0x10) << 2) | (pen & 0x0F), v);
                }
                2 => self.put(0x3FEF, v),
                _ => self.put(0x3FFF, v),
            },
            0xBC => self.put(0x3CFF, v),
            0xBD => {
                let reg = self.ram[0x3CFF - 0x2000] as u16 & 0x0F;
                self.put(0x3DB0 + reg, v);
            }
            0xF7 => self.put(0x37FF, v),
            0xDF => self.put(0x3AAC, v),
            _ => {}
        }
    }

    /// Bouton STOP : vrai s'il faut envoyer une NMI. CD-MF2-005.
    pub fn press_stop(&mut self) -> bool {
        if self.stop {
            return false;
        }
        self.stop = true;
        self.paged = true;
        self.visible = true;
        self.calls_0065 = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;

    fn rom() -> Vec<u8> {
        let mut r = vec![0u8; MF_ROM_SIZE];
        r[0x0D32..0x0D3D].copy_from_slice(b"MULTIFACE 2");
        r[0x0065] = 0xC9;
        r[0x0066] = 0xAA;
        r
    }

    /// Vérifie : CD-MF2-001, CD-MF2-007
    #[test]
    fn multiface_state() {
        assert!(Multiface::new(&vec![0u8; MF_ROM_SIZE]).is_none(), "signature absente");
        assert!(Multiface::new(&rom()[..0x1000]).is_none(), "trop courte");
        let mut m = Multiface::new(&rom()).unwrap();
        assert!(!m.paged && m.visible && !m.stop);
        m.press_stop();
        m.write(0x2100, 7);
        m.reset();
        assert!(!m.paged && m.visible && !m.stop);
        assert_eq!(m.ram()[0x100], 7, "RAM conservée au reset");
    }

    /// Vérifie : CD-MF2-002
    #[test]
    fn multiface_paging() {
        let mut m = Multiface::new(&rom()).unwrap();
        assert_eq!(m.read(0x0066), None, "désactivé : rien");
        assert!(!m.write(0x2000, 1));
        m.paged = true;
        assert_eq!(m.read(0x0066), Some(0xAA));
        assert!(m.write(0x3EFE, 0x42), "RAM du boîtier");
        assert_eq!(m.read(0x3EFE), Some(0x42));
        assert!(!m.write(0x0100, 1), "zone ROM : RAM du CPC");
        assert_eq!(m.read(0x4000), None);
        assert!(!m.write(0x4000, 1));
    }

    /// Vérifie : CD-MF2-003
    #[test]
    fn multiface_ports() {
        let mut m = Multiface::new(&rom()).unwrap();
        m.io_write(0xFEE8, 0);
        assert!(m.paged);
        m.io_write(0xFEEA, 0);
        assert!(!m.paged);
        m.io_write(0xFEE9, 0);
        assert!(!m.paged, "adresse complète");
        m.visible = false;
        m.io_write(0xFEE8, 0);
        assert!(!m.paged, "invisible : &FEE8 ne l'active plus");
        m.paged = true;
        m.io_write(0xFEEA, 0);
        assert!(!m.paged, "&FEEA désactive toujours");
    }

    /// Vérifie : CD-MF2-004
    #[test]
    fn multiface_snoop() {
        let mut m = Multiface::new(&rom()).unwrap();
        let ram = |m: &Multiface, a: usize| m.ram()[a - 0x2000];
        m.io_write(0x7F00, 0x03); // encre 3
        m.io_write(0x7F00, 0x54); // couleur &14
        m.io_write(0x7F00, 0x10); // bordure
        m.io_write(0x7F00, 0x4B);
        m.io_write(0x7F00, 0x8D); // mode 1, ROM basse coupée
        m.io_write(0x7F00, 0xC4); // RAM C4
        assert_eq!((ram(&m, 0x3FCF), ram(&m, 0x3F93), ram(&m, 0x3FD0)), (0x10, 0x54, 0x4B));
        assert_eq!((ram(&m, 0x3FEF), ram(&m, 0x3FFF)), (0x8D, 0xC4));
        m.io_write(0xBC00, 12);
        m.io_write(0xBD00, 0x30);
        assert_eq!((ram(&m, 0x3CFF), ram(&m, 0x3DBC)), (12, 0x30));
        m.io_write(0xF782, 0x82);
        m.io_write(0xDF00, 7);
        assert_eq!((ram(&m, 0x37FF), ram(&m, 0x3AAC)), (0x82, 7));
        m.visible = false;
        m.io_write(0xDF00, 5);
        assert_eq!(ram(&m, 0x3AAC), 5, "espionnage même invisible");
    }

    /// Vérifie : CD-MF2-005, CD-MF2-006
    #[test]
    fn multiface_stop_and_invisible() {
        let mut m = Multiface::new(&rom()).unwrap();
        m.m1(0x0065);
        assert!(m.visible, "hors NMI : sans effet");
        assert!(m.press_stop());
        assert!(m.paged && m.stop);
        assert!(!m.press_stop(), "déjà enfoncé : pas de seconde NMI");
        m.m1(0x0065); // entrée (&0164)
        assert!(m.visible && m.stop);
        m.io_write(0xFEEA, 0); // le boîtier se désactive puis se réactive pour lire la RAM du CPC
        m.m1(0x0065);
        assert!(m.visible, "boîtier désactivé : appel non compté");
        m.io_write(0xFEE8, 0);
        m.m1(0x0065); // sortie (&0C9B)
        assert!(!m.visible && !m.stop, "invisible et bouton réarmé");
        m.io_write(0xFEEA, 0); // retour au programme (tremplin)
        assert!(!m.paged);
        m.io_write(0xFEE8, 0);
        assert!(!m.paged, "le programme ne peut plus l'activer");
        assert!(m.press_stop(), "STOP de nouveau possible");
        assert!(m.visible);
    }
}

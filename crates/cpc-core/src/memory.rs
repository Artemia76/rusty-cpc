//! Mémoire du CPC : RAM, banking, ROMs (conception : docs/cycle-en-v/04-conception/memoire-machine.md).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

pub const BLOCK: usize = 0x4000;

/// Blocs utilisés par les pages 0-3 pour chaque configuration C0-C7. CD-MEM-002.
const CONFIGS: [[usize; 4]; 8] = [
    [0, 1, 2, 3],
    [0, 1, 2, 7],
    [4, 5, 6, 7],
    [0, 3, 2, 7],
    [0, 4, 2, 3],
    [0, 5, 2, 3],
    [0, 6, 2, 3],
    [0, 7, 2, 3],
];

pub type Rom = Box<[u8; BLOCK]>;

/// Convertit un tableau d'octets en ROM de 16 Ko (complétée par 0xFF ou tronquée).
pub fn rom16(data: &[u8]) -> Rom {
    let mut r = Box::new([0xFFu8; BLOCK]);
    let n = data.len().min(BLOCK);
    r[..n].copy_from_slice(&data[..n]);
    r
}

#[derive(Clone)]
pub struct Memory {
    ram: Vec<u8>,
    ext_banks: usize,
    /// Offset en RAM de chaque page de 16 Ko vue par le CPU.
    map: [usize; 4],
    lower_rom: Rom,
    upper_roms: Vec<Option<Rom>>,
    upper_sel: usize,
    /// Cartouche des Plus (vide sur les autres modèles). CD-MEM-010.
    cart: Vec<Rom>,
    /// Page de cartouche de la ROM basse et page CPU (0-2) où elle apparaît.
    lower_page: usize,
    lower_at: usize,
    /// Page de cartouche de la ROM haute.
    upper_cart: usize,
    upper_raw: u8,
    /// Slots occupés par une ROM d'extension (`set_upper_rom`).
    ext_slots: u16,
    /// Plus : une ROM d'extension (connecteur d'extension, ROMDIS) remplace la cartouche. CD-MEM-011.
    upper_ext: bool,
    config: u8,
    pub lower_enabled: bool,
    pub upper_enabled: bool,
}

impl Memory {
    /// `ram_kb` : 64, 128, 320 ou 576. CD-MEM-001.
    pub fn new(ram_kb: usize, lower_rom: Rom) -> Self {
        let ext_banks = ram_kb.saturating_sub(64) / 64;
        let mut upper_roms = vec![None; 16];
        upper_roms[0] = Some(rom16(&[]));
        Memory {
            ram: vec![0; (4 + ext_banks * 4) * BLOCK],
            ext_banks,
            map: [0, BLOCK, 2 * BLOCK, 3 * BLOCK],
            lower_rom,
            upper_roms,
            upper_sel: 0,
            cart: Vec::new(),
            lower_page: 0,
            lower_at: 0,
            upper_cart: 1,
            upper_raw: 0,
            ext_slots: 0,
            upper_ext: false,
            config: 0xC0,
            lower_enabled: true,
            upper_enabled: true,
        }
    }

    pub fn ram_kb(&self) -> usize {
        self.ram.len() / 1024
    }

    pub fn set_upper_rom(&mut self, slot: usize, rom: Rom) {
        if slot < 16 {
            self.upper_roms[slot] = Some(rom);
            self.ext_slots |= 1 << slot;
            self.select_upper(self.upper_raw);
        }
    }

    /// Insère la cartouche d'un Plus : ROM basse page 0 en &0000, ROM haute page 1. CD-MEM-010.
    pub fn set_cartridge(&mut self, pages: Vec<Rom>) {
        self.cart = pages;
        self.lower_page = 0;
        self.lower_at = 0;
        self.select_upper(self.upper_raw);
    }

    pub fn is_plus(&self) -> bool {
        !self.cart.is_empty()
    }

    /// ROM basse des Plus (RMR2) : page de cartouche et page CPU (0, 1 ou 2). CD-MEM-010.
    pub fn set_lower(&mut self, cart_page: usize, at: usize) {
        self.lower_page = cart_page;
        self.lower_at = at.min(2);
    }

    /// ROM de l'OS (police comprise) : ROM basse, ou page 0 de la cartouche.
    pub fn os_rom(&self) -> &[u8] {
        match self.cart.first() {
            Some(r) => &r[..],
            None => &self.lower_rom[..],
        }
    }

    /// Port &DFxx. CD-MEM-004, CD-MEM-010.
    pub fn select_upper(&mut self, n: u8) {
        self.upper_raw = n;
        if self.is_plus() {
            let page = match n {
                0x80..=0x9F => (n - 0x80) as usize,
                7 => 3,
                _ => 1,
            };
            self.upper_cart = page % self.cart.len();
            // CD-MEM-011 : une carte de ROMs reconnaît son numéro (octet entier) et coupe la cartouche
            self.upper_ext = n < 16 && self.ext_slots & (1 << n) != 0;
            self.upper_sel = if self.upper_ext { n as usize } else { 0 };
            return;
        }
        let n = n as usize;
        self.upper_sel = if n < 16 && self.upper_roms[n].is_some() {
            n
        } else {
            0
        };
    }

    /// Configuration RAM (données &7Fxx avec bits 7-6 = 11). CD-MEM-002.
    pub fn set_config(&mut self, v: u8) {
        self.config = v;
        let c = (v & 7) as usize;
        let blocks = if self.ext_banks == 0 {
            CONFIGS[0]
        } else {
            CONFIGS[c]
        };
        let bank = ((v >> 3) & 7) as usize % self.ext_banks.max(1);
        for (page, &blk) in blocks.iter().enumerate() {
            let phys = if blk < 4 { blk } else { 4 + bank * 4 + (blk - 4) };
            self.map[page] = phys * BLOCK;
        }
    }

    /// Lecture CPU. CD-MEM-003.
    #[inline]
    pub fn read(&self, addr: u16) -> u8 {
        let a = addr as usize;
        let page = a >> 14;
        let off = a & (BLOCK - 1);
        if page == self.lower_at && self.lower_enabled {
            match self.cart.get(self.lower_page) {
                Some(r) => r[off],
                None if self.is_plus() => 0xFF,
                None => self.lower_rom[off],
            }
        } else if page == 3 && self.upper_enabled {
            if self.is_plus() && !self.upper_ext {
                return self.cart[self.upper_cart][off];
            }
            match &self.upper_roms[self.upper_sel] {
                Some(r) => r[off],
                None => 0xFF,
            }
        } else {
            self.ram[self.map[page] + off]
        }
    }

    /// Écriture CPU : toujours en RAM. CD-MEM-003.
    #[inline]
    pub fn write(&mut self, addr: u16, v: u8) {
        let a = addr as usize;
        self.ram[self.map[a >> 14] + (a & (BLOCK - 1))] = v;
    }

    /// Lecture vidéo : RAM de base (blocs 0-3). CD-MEM-005.
    #[inline]
    pub fn video_read(&self, addr: u16) -> u8 {
        self.ram[addr as usize]
    }

    /// Accès direct à la RAM de base (tests, snapshots).
    pub fn base_ram(&self) -> &[u8] {
        &self.ram[..4 * BLOCK]
    }

    /// Toute la RAM, extensions comprises (snapshots).
    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn ram_mut(&mut self) -> &mut [u8] {
        &mut self.ram
    }

    /// Dernière configuration RAM écrite.
    pub fn config(&self) -> u8 {
        self.config
    }

    /// Dernière valeur écrite sur &DFxx (même sans ROM dans ce slot). CD-MF2-008.
    pub fn upper_written(&self) -> u8 {
        self.upper_raw
    }

    /// ROM haute sélectionnée (valeur écrite sur &DFxx pour un Plus).
    pub fn upper_select(&self) -> u8 {
        if self.is_plus() {
            self.upper_raw
        } else {
            self.upper_sel as u8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem(kb: usize) -> Memory {
        let mut m = Memory::new(kb, rom16(&[0xAA; BLOCK]));
        m.set_upper_rom(0, rom16(&[0xB0; BLOCK]));
        m.set_upper_rom(7, rom16(&[0xB7; BLOCK]));
        m
    }

    /// Vérifie : CD-MEM-001
    #[test]
    fn ram_sizes() {
        assert_eq!(mem(64).ram_kb(), 64);
        assert_eq!(mem(128).ram_kb(), 128);
        assert_eq!(mem(576).ram_kb(), 576);
    }

    /// Vérifie : CD-MEM-002
    #[test]
    fn banking_configs() {
        let mut m = mem(128);
        m.lower_enabled = false;
        m.upper_enabled = false;
        // Marque chaque bloc physique par son numéro (écriture en C2 et C0).
        m.set_config(0xC2);
        for p in 0..4u16 {
            m.write(p * 0x4000, 4 + p as u8);
        }
        m.set_config(0xC0);
        for p in 0..4u16 {
            m.write(p * 0x4000, p as u8);
        }
        let pages = |m: &Memory| [0u16, 1, 2, 3].map(|p| m.read(p * 0x4000) as usize);
        for (c, want) in CONFIGS.iter().enumerate() {
            m.set_config(0xC0 | c as u8);
            assert_eq!(&pages(&m), want, "C{c}");
        }
        // 6128 : les bits de banque sont ignorés
        m.set_config(0xC0 | (3 << 3) | 2);
        assert_eq!(pages(&m), [4, 5, 6, 7]);
        // 64 Ko : toujours C0
        let mut m = mem(64);
        m.write(0xC000, 3);
        m.set_config(0xC2);
        m.upper_enabled = false;
        assert_eq!(m.read(0xC000), 3);
    }

    /// Vérifie : CD-MEM-003
    #[test]
    fn rom_overlay_and_write_through() {
        let mut m = mem(64);
        m.write(0x0010, 0x11);
        m.write(0xC010, 0x22);
        assert_eq!(m.read(0x0010), 0xAA);
        assert_eq!(m.read(0xC010), 0xB0);
        m.lower_enabled = false;
        m.upper_enabled = false;
        assert_eq!(m.read(0x0010), 0x11);
        assert_eq!(m.read(0xC010), 0x22);
    }

    /// Vérifie : CD-MEM-004
    #[test]
    fn upper_rom_select_fallback() {
        let mut m = mem(64);
        m.select_upper(7);
        assert_eq!(m.read(0xC000), 0xB7);
        m.select_upper(5); // slot vide : ROM 0
        assert_eq!(m.read(0xC000), 0xB0);
        m.select_upper(0xFF);
        assert_eq!(m.read(0xC000), 0xB0);
    }

    /// Vérifie : CD-MEM-010
    #[test]
    fn plus_rom_mapping() {
        // comme Machine::new pour un Plus : pas de ROM haute hors cartouche
        let mut m = Memory::new(128, rom16(&[0xAA; BLOCK]));
        m.set_cartridge((0..8u8).map(|p| rom16(&[0xC0 | p; BLOCK])).collect());
        assert_eq!(m.read(0x0000), 0xC0, "ROM basse : page 0");
        assert_eq!(m.read(0xC000), 0xC1, "ROM haute 0 : page 1 (BASIC)");
        m.select_upper(7);
        assert_eq!(m.read(0xC000), 0xC3, "ROM 7 : page 3 (AMSDOS)");
        m.select_upper(5);
        assert_eq!(m.read(0xC000), 0xC1);
        m.select_upper(0x86);
        assert_eq!(m.read(0xC000), 0xC6);
        m.select_upper(0x9A); // 26 modulo 8 pages
        assert_eq!(m.read(0xC000), 0xC2);
        assert_eq!(m.upper_select(), 0x9A);
        // CD-MEM-011 : ROM d'extension (ROMDIS) dans le slot 5, et même dans le slot 7
        m.set_upper_rom(5, rom16(&[0xE5; BLOCK]));
        m.select_upper(5);
        assert_eq!(m.read(0xC000), 0xE5, "slot 5 : la carte de ROMs remplace la cartouche");
        m.select_upper(4);
        assert_eq!(m.read(0xC000), 0xC1, "slot libre : BASIC de la cartouche");
        m.select_upper(0x85);
        assert_eq!(m.read(0xC000), 0xC5, "&85 : page de cartouche, pas le slot 5");
        m.set_upper_rom(7, rom16(&[0xE7; BLOCK]));
        m.select_upper(7);
        assert_eq!(m.read(0xC000), 0xE7);
        m.select_upper(0);
        assert_eq!(m.read(0xC000), 0xC1, "slot 0 : BASIC de la cartouche (le BASIC par défaut des classiques n'est pas une extension)");
        m.write(0x4000, 0x44);
        m.set_lower(5, 1);
        assert_eq!(m.read(0x4000), 0xC5, "ROM basse page 5 en &4000");
        m.write(0x0000, 0x11);
        assert_eq!(m.read(0x0000), 0x11, "RAM en &0000");
        m.lower_enabled = false;
        assert_eq!(m.read(0x4000), 0x44);
        assert_eq!(m.os_rom()[0], 0xC0);
    }

    /// Vérifie : CD-MEM-005
    #[test]
    fn video_reads_base_ram() {
        let mut m = mem(128);
        m.write(0xC000, 0x33); // bloc 3
        m.set_config(0xC1); // page 3 -> bloc 7
        m.write(0xC000, 0x77);
        assert_eq!(m.video_read(0xC000), 0x33);
    }
}

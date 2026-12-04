//! Machine CPC complète (conception : docs/cycle-en-v/04-conception/memoire-machine.md).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::crtc::{video_address, Crtc, CrtcOut};
use crate::gate_array::{decode_byte, GateArray};
use crate::memory::{rom16, Memory, BLOCK};
use crate::ppi::{Ppi, PsgFunction};
use crate::psg::{KeyboardMatrix, Psg};
use crate::z80::{Bus, Z80};

/// Dimensions du framebuffer émulé (résolution mode 2). CD-MAC-005.
pub const FB_W: usize = 768;
pub const FB_H: usize = 280;
const H_OFFSET: u32 = 14;
const V_OFFSET: u32 = 32;
const MAX_LINES: u32 = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Cpc464,
    Cpc664,
    Cpc6128,
}

/// Profil matériel d'un modèle. CD-MAC-001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub ram_kb: usize,
    pub crtc_type: u8,
    pub fdc: bool,
}

impl Model {
    pub fn profile(self) -> Profile {
        match self {
            Model::Cpc464 => Profile { ram_kb: 64, crtc_type: 0, fdc: false },
            Model::Cpc664 => Profile { ram_kb: 64, crtc_type: 0, fdc: true },
            Model::Cpc6128 => Profile { ram_kb: 128, crtc_type: 1, fdc: true },
        }
    }
}

/// ROMs fournies par l'appelant (AR-R4).
pub struct Roms<'a> {
    /// ROM de 32 Ko : OS (ROM basse) puis BASIC (ROM haute 0).
    pub os_basic: &'a [u8],
    /// AMSDOS, placée en slot 7 sur les modèles à disquette.
    pub amsdos: Option<&'a [u8]>,
}

/// Tout le matériel sauf le CPU : implémente le bus du Z80.
pub struct Hardware {
    pub mem: Memory,
    pub ga: GateArray,
    pub crtc: Crtc,
    pub ppi: Ppi,
    pub psg: Psg,
    pub kb: KeyboardMatrix,
    pub profile: Profile,
    /// Temps (µs) jusqu'auquel les puces ont été avancées.
    pub us: u64,
    prev: CrtcOut,
    hpos: u32,
    vpos: u32,
    pub fb: Vec<u32>,
    pub frame_done: bool,
    pub frames: u64,
}

impl Hardware {
    /// Rattrapage des puces jusqu'au T-state `t`. CD-MAC-003.
    #[inline]
    pub fn catch_up(&mut self, t: u64) {
        let target = t / 4;
        while self.us < target {
            self.tick_us();
        }
    }

    /// Une µs de matériel. CD-MAC-004.
    fn tick_us(&mut self) {
        let out = self.crtc.tick();
        if out.hsync != self.prev.hsync {
            self.ga.hsync_edge(out.hsync);
            if out.hsync {
                self.hpos = 0;
                self.vpos += 1;
                if self.vpos >= MAX_LINES {
                    self.vpos = 0;
                    self.end_frame();
                }
            }
        }
        if out.vsync != self.prev.vsync {
            self.ga.vsync_edge(out.vsync);
            if out.vsync {
                self.vpos = 0;
                self.end_frame();
            }
        }
        self.render(out);
        self.hpos += 1;
        self.psg.tick_us();
        self.prev = out;
        self.us += 1;
    }

    /// Position du faisceau (hpos en µs depuis HSYNC, vpos en lignes depuis VSYNC)
    /// du prochain caractère rendu.
    pub fn beam(&self) -> (u32, u32) {
        (self.hpos, self.vpos)
    }

    fn end_frame(&mut self) {
        self.frame_done = true;
        self.frames += 1;
    }

    /// 16 pixels à la position du faisceau. CD-MAC-005.
    fn render(&mut self, out: CrtcOut) {
        if self.hpos < H_OFFSET || self.vpos < V_OFFSET {
            return;
        }
        let x = (self.hpos - H_OFFSET) as usize;
        let y = (self.vpos - V_OFFSET) as usize;
        if x >= FB_W / 16 || y >= FB_H {
            return;
        }
        let px = &mut self.fb[y * FB_W + x * 16..y * FB_W + x * 16 + 16];
        if out.hsync || out.vsync {
            px.fill(0);
        } else if out.disp {
            let addr = video_address(out.ma, out.ra);
            let mut pens = [0u8; 8];
            for (i, a) in [addr, addr | 1].into_iter().enumerate() {
                decode_byte(self.ga.mode(), self.mem.video_read(a), &mut pens);
                for (j, p) in pens.iter().enumerate() {
                    px[i * 8 + j] = self.ga.pen_rgb(*p);
                }
            }
        } else {
            px.fill(self.ga.border_rgb());
        }
    }

    fn psg_bus(&mut self) {
        match self.ppi.psg_function() {
            PsgFunction::Write => self.psg.write(self.ppi.a),
            PsgFunction::Select => self.psg.select(self.ppi.a),
            _ => {}
        }
    }

    fn sync_rom_flags(&mut self) {
        self.mem.lower_enabled = self.ga.lower_rom;
        self.mem.upper_enabled = self.ga.upper_rom;
    }
}

impl Bus for Hardware {
    #[inline]
    fn mem_read(&mut self, addr: u16) -> u8 {
        self.mem.read(addr)
    }

    #[inline]
    fn mem_write(&mut self, addr: u16, val: u8) {
        self.mem.write(addr, val)
    }

    /// Décodage des lectures. CD-MAC-002, CD-MAC-008.
    fn io_read(&mut self, port: u16, t: u64) -> u8 {
        self.catch_up(t);
        let mut v = 0xFF;
        let fsel = (port >> 8) & 3;
        if port & 0x4000 == 0 {
            match fsel {
                2 => v &= self.crtc.read_status(),
                3 => v &= self.crtc.read_reg(),
                _ => {}
            }
        }
        if port & 0x0800 == 0 {
            v &= match fsel {
                0 => {
                    if !self.ppi.port_a_input() {
                        self.ppi.a
                    } else if self.ppi.psg_function() == PsgFunction::Read {
                        self.psg.read(self.kb.line(self.ppi.keyboard_line()))
                    } else {
                        0xFF
                    }
                }
                1 => self.ppi.read_b(self.prev.vsync, false),
                2 => self.ppi.read_c(),
                _ => 0xFF,
            };
        }
        if self.profile.fdc && port & 0x0480 == 0 && port & 0x0100 != 0 && port & 1 == 0 {
            v &= 0x80; // FDC provisoire : prêt
        }
        v
    }

    /// Décodage des écritures. CD-MAC-002.
    fn io_write(&mut self, port: u16, val: u8, t: u64) {
        self.catch_up(t);
        if port & 0x8000 == 0 && val >> 6 == 3 && self.profile.ram_kb > 64 {
            self.mem.set_config(val);
        }
        if port & 0xC000 == 0x4000 && val >> 6 != 3 {
            self.ga.write(val);
            self.sync_rom_flags();
        }
        if port & 0x4000 == 0 {
            match (port >> 8) & 3 {
                0 => self.crtc.select(val),
                1 => self.crtc.write(val),
                _ => {}
            }
        }
        if port & 0x2000 == 0 {
            self.mem.select_upper(val);
        }
        if port & 0x0800 == 0 {
            match (port >> 8) & 3 {
                0 => self.ppi.write_a(val),
                2 => self.ppi.write_c(val),
                3 => self.ppi.write_control(val),
                _ => {}
            }
            self.psg_bus();
        }
    }

    /// Acquittement : rattrapage puis acquittement du GA. CD-MAC-007.
    fn int_ack(&mut self, t: u64) -> u8 {
        self.catch_up(t);
        self.ga.ack();
        0xFF
    }
}

pub struct Machine {
    pub model: Model,
    pub cpu: Z80,
    pub hw: Hardware,
}

impl Machine {
    pub fn new(model: Model, roms: &Roms, sample_rate: u32) -> Self {
        let profile = model.profile();
        let os = roms.os_basic;
        let mut mem = Memory::new(profile.ram_kb, rom16(&os[..os.len().min(BLOCK)]));
        if os.len() > BLOCK {
            mem.set_upper_rom(0, rom16(&os[BLOCK..]));
        }
        if let (true, Some(a)) = (profile.fdc, roms.amsdos) {
            mem.set_upper_rom(7, rom16(a));
        }
        let crtc = Crtc::new(profile.crtc_type);
        let prev = crtc.output();
        let mut m = Machine {
            model,
            cpu: Z80::new(),
            hw: Hardware {
                mem,
                ga: GateArray::new(),
                crtc,
                ppi: Ppi::new(),
                psg: Psg::new(sample_rate),
                kb: KeyboardMatrix::default(),
                profile,
                us: 0,
                prev,
                hpos: 0,
                vpos: 0,
                fb: vec![0; FB_W * FB_H],
                frame_done: false,
                frames: 0,
            },
        };
        m.cpu.cpc_waits = true;
        m.reset();
        m
    }

    /// Reset (bouton ou mise sous tension) : la RAM est conservée.
    pub fn reset(&mut self) {
        self.cpu.reset();
        self.cpu.t = self.hw.us * 4;
        self.hw.ga = GateArray::new();
        self.hw.ppi = Ppi::new();
        self.hw.mem.set_config(0xC0);
        self.hw.mem.select_upper(0);
        self.hw.sync_rom_flags();
    }

    /// Exécute une instruction. CD-MAC-003, CD-MAC-007.
    #[inline]
    pub fn step(&mut self) {
        self.cpu.step(&mut self.hw);
        self.hw.catch_up(self.cpu.t);
        self.cpu.int_line = self.hw.ga.int_pending();
    }

    /// Exécute jusqu'à la fin de la trame. CD-MAC-006.
    pub fn run_frame(&mut self) {
        self.hw.frame_done = false;
        let limit = self.hw.us + 40_000;
        while !self.hw.frame_done && self.hw.us < limit {
            self.step();
        }
    }

    /// API clavier. CD-MAC-009.
    pub fn key(&mut self, line: u8, bit: u8, pressed: bool) {
        self.hw.kb.set(line, bit, pressed);
    }

    /// Texte affiché (modes 1 et 2), une chaîne par rangée. CD-MAC-011.
    pub fn screen_text(&self) -> Vec<String> {
        let regs = &self.hw.crtc.regs;
        let cols_bytes = regs[1] as u16 * 2;
        let rows = regs[6] as u16;
        let start = ((regs[12] as u16) << 8 | regs[13] as u16) & 0x3FFF;
        let mode = self.hw.ga.mode();
        let font_base = 0x3800usize;
        // la police est lue directement dans la ROM basse
        let lower: Vec<u8> = {
            let mut m = self.hw.mem.clone();
            m.lower_enabled = true;
            (0..BLOCK as u16).map(|a| m.read(a)).collect()
        };
        let (bytes_per_char, mode_ok) = match mode {
            1 => (2u16, true),
            2 => (1u16, true),
            _ => (2, false),
        };
        let mut lines = Vec::new();
        if !mode_ok {
            return lines;
        }
        for r in 0..rows {
            let mut s = String::new();
            let mut col = 0;
            while col < cols_bytes {
                let mut glyph = [0u8; 8];
                for (l, g) in glyph.iter_mut().enumerate() {
                    let mut bits = 0u8;
                    for k in 0..bytes_per_char {
                        let byte_index = col + k;
                        let ma = start + r * regs[1] as u16 + byte_index / 2;
                        let addr = video_address(ma, l as u8) | (byte_index & 1);
                        let mut pens = [0u8; 8];
                        decode_byte(mode, self.hw.mem.video_read(addr), &mut pens);
                        let per = 8 / bytes_per_char as usize;
                        for j in 0..per {
                            let p = pens[j * (8 / per)];
                            bits = (bits << 1) | (p != 0) as u8;
                        }
                    }
                    *g = bits;
                }
                let ch = (32..128usize)
                    .find(|&c| lower[font_base + c * 8..font_base + c * 8 + 8] == glyph)
                    .map(|c| c as u8 as char)
                    .unwrap_or(if glyph == [0; 8] { ' ' } else { '?' });
                s.push(ch);
                col += bytes_per_char;
            }
            lines.push(String::from(s.trim_end()));
        }
        lines
    }

    /// Échantillons audio produits depuis le dernier appel.
    pub fn take_samples(&mut self) -> Vec<[i16; 2]> {
        core::mem::take(&mut self.hw.psg.samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_rom() -> Vec<u8> {
        // JR $ en boucle
        let mut r = vec![0u8; 2 * BLOCK];
        r[0] = 0x18;
        r[1] = 0xFE;
        r
    }

    /// Vérifie : CD-MAC-001, CD-MAC-008
    #[test]
    fn model_profiles() {
        assert_eq!(Model::Cpc464.profile(), Profile { ram_kb: 64, crtc_type: 0, fdc: false });
        assert_eq!(Model::Cpc6128.profile().ram_kb, 128);
        let os = dummy_rom();
        let ams = vec![0x77u8; BLOCK];
        let roms = Roms { os_basic: &os, amsdos: Some(&ams) };
        let mut m = Machine::new(Model::Cpc6128, &roms, 44_100);
        m.hw.mem.select_upper(7);
        assert_eq!(m.hw.mem.read(0xC000), 0x77);
        assert_eq!(m.hw.io_read(0xFB7E, 0), 0x80, "FDC provisoire prêt");
        let mut m = Machine::new(Model::Cpc464, &roms, 44_100);
        m.hw.mem.select_upper(7);
        assert_eq!(m.hw.mem.read(0xC000), 0, "pas d'AMSDOS sur 464");
        assert_eq!(m.hw.io_read(0xFB7E, 0), 0xFF);
    }

    /// Vérifie : CD-MAC-005
    #[test]
    fn frame_geometry() {
        let os = dummy_rom();
        let roms = Roms { os_basic: &os, amsdos: None };
        let mut m = Machine::new(Model::Cpc464, &roms, 44_100);
        m.hw.ga.ink[16] = 11; // bordure blanche
        m.hw.ga.ink[0] = 20; // papier noir
        m.run_frame();
        m.run_frame();
        let px = |x: usize, y: usize| m.hw.fb[y * FB_W + x];
        // bordure gauche : 4 caractères, haute : 40 lignes
        assert_eq!(px(0, 100), 0xFFFFFF);
        assert_eq!(px(63, 100), 0xFFFFFF);
        assert_eq!(px(64, 100), 0x000000, "début de la zone affichée");
        assert_eq!(px(400, 39), 0xFFFFFF);
        assert_eq!(px(400, 40), 0x000000);
        assert_eq!(px(400, 239), 0x000000);
        assert_eq!(px(400, 240), 0xFFFFFF);
        assert_eq!(px(704, 100), 0xFFFFFF, "bordure droite");
    }
}

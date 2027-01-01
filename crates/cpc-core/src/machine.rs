//! Machine CPC complète (conception : docs/cycle-en-v/04-conception/memoire-machine.md).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use cpc_formats::cpr::Cartridge;
use cpc_formats::dsk::Disk;
use cpc_formats::sna::SnaState;
use cpc_formats::tzx::TapeImage;

use crate::asic::{Asic, BORDER};
use crate::crtc::{video_address, Crtc, CrtcOut};
use crate::fdc::Fdc;
use crate::gate_array::{decode_byte, GateArray};
use crate::monitor::Flywheel;
use crate::multiface::Multiface;
use crate::memory::{rom16, Memory, BLOCK};
use crate::ppi::{Ppi, PsgFunction};
use crate::psg::{KeyboardMatrix, Psg};
use crate::tape::Tape;
use crate::z80::{Bus, Z80};

/// Dimensions du framebuffer émulé (résolution mode 2). CD-MAC-005.
pub const FB_W: usize = 768;
pub const FB_H: usize = 280;
const H_OFFSET: u32 = 14;
const V_OFFSET: u32 = 32;
const MAX_LINES: u32 = 320;
/// Durée maximale d'une trame sans VSYNC (µs). CD-MAC-006.
pub const FRAME_LIMIT: u64 = 40_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Cpc464,
    Cpc664,
    Cpc6128,
    Cpc464Plus,
    Cpc6128Plus,
}

/// Profil matériel d'un modèle. CD-MAC-001.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub ram_kb: usize,
    pub crtc_type: u8,
    pub fdc: bool,
    /// ASIC et cartouche (CD-PLS-001).
    pub plus: bool,
}

impl Model {
    pub fn profile(self) -> Profile {
        match self {
            Model::Cpc464 => Profile { ram_kb: 64, crtc_type: 0, fdc: false, plus: false },
            Model::Cpc664 => Profile { ram_kb: 64, crtc_type: 0, fdc: true, plus: false },
            Model::Cpc6128 => Profile { ram_kb: 128, crtc_type: 1, fdc: true, plus: false },
            Model::Cpc464Plus => Profile { ram_kb: 64, crtc_type: 3, fdc: false, plus: true },
            Model::Cpc6128Plus => Profile { ram_kb: 128, crtc_type: 3, fdc: true, plus: true },
        }
    }
}

/// ROMs fournies par l'appelant (AR-R4).
pub struct Roms<'a> {
    /// ROM de 32 Ko : OS (ROM basse) puis BASIC (ROM haute 0).
    pub os_basic: &'a [u8],
    /// AMSDOS, placée en slot 7 sur les modèles à disquette.
    pub amsdos: Option<&'a [u8]>,
    /// Cartouche des Plus : toutes leurs ROMs (CD-PLS-001).
    pub cartridge: Option<&'a Cartridge>,
}

/// État vidéo propre aux Plus : compteur de lignes de l'ASIC, partage d'écran, défilement.
#[derive(Clone, Debug, Default)]
struct PlusVideo {
    /// Lignes depuis la première ligne affichée de la trame (CD-ASIC-005, 006).
    vpos: i32,
    de_seen: bool,
    h_start: u32,
    split_started: u16,
    split_base: u16,
    /// Pens de la cellule précédente, pour le défilement fin ; `NO_PEN` : bordure.
    carry: [u8; 16],
    first_cell: bool,
    /// Couleurs des pens et de la bordure au caractère précédent (CD-GA-011).
    shown_pal: [u32; 17],
}

/// Pixel de bordure dans `PlusVideo::carry`.
const NO_PEN: u8 = 0xFF;

/// Le Gate Array compte une HSYNC (compteur R52, interruptions) 2 µs avant la fin de la HSYNC
/// du CRTC. CD-GA-005.
pub const GA_COUNT_ADVANCE_US: u64 = 2;

/// Tout le matériel sauf le CPU : implémente le bus du Z80.
#[derive(Clone)]
pub struct Hardware {
    pub mem: Memory,
    pub ga: GateArray,
    pub crtc: Crtc,
    pub ppi: Ppi,
    pub psg: Psg,
    pub kb: KeyboardMatrix,
    pub fdc: Fdc,
    pub tape: Tape,
    /// Son de la cassette (tous les modèles, réglable par l'hyperviseur). CD-TAP-005.
    pub tape_sound: bool,
    pub asic: Asic,
    /// Multiface II branché (CD-MF2-007).
    pub mf2: Option<Multiface>,
    plus: PlusVideo,
    pub profile: Profile,
    /// Temps (µs) jusqu'auquel les puces ont été avancées.
    pub us: u64,
    prev: CrtcOut,
    hpos: u32,
    vpos: u32,
    /// Volant horizontal du moniteur et décalage de la ligne courante (pixels). CD-MAC-012.
    monitor: Flywheel,
    hshift: i32,
    /// Instant (µs) où le Gate Array compte la HSYNC en cours. CD-GA-005.
    ga_count_at: Option<u64>,
    /// Encres du caractère précédent, gardées pour sa première moitié. CD-GA-011.
    shown_ink: [u8; 17],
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
            if self.profile.plus {
                self.ga.suppress_int = self.asic.unlocked && self.asic.pri() != 0;
            }
            if out.hsync {
                self.ga.hsync_edge(true);
                // CD-GA-005 : comptage 2 µs avant la fin de la HSYNC (au plus tôt 1 µs après son début)
                let width = (self.crtc.regs[3] & 0x0F) as u64;
                self.ga_count_at = Some(self.us + width.saturating_sub(GA_COUNT_ADVANCE_US).max(1));
            } else if self.ga_count_at.take().is_some() {
                // HSYNC finie avant l'instant prévu (R3 réécrit) : comptée à sa fin
                self.ga.hsync_edge(false);
            }
            if self.profile.plus && !out.hsync {
                self.plus_hsync_end();
            }
            if out.hsync {
                self.hpos = 0;
                self.hshift = self.monitor.hsync(self.us * 16);
                self.vpos += 1;
                if self.vpos >= MAX_LINES {
                    self.vpos = 0;
                    self.end_frame();
                }
            }
        }
        if self.ga_count_at == Some(self.us) {
            self.ga_count_at = None;
            self.ga.hsync_edge(false);
        }
        if out.vsync != self.prev.vsync {
            self.ga.vsync_edge(out.vsync);
            if out.vsync {
                self.vpos = 0;
                self.plus.de_seen = false;
                self.end_frame();
            }
        }
        if self.profile.plus {
            self.render_plus(out);
        } else {
            self.render(out);
        }
        self.hpos += 1;
        self.psg.tick_us();
        let motor = self.ppi.cassette_motor();
        self.tape.tick_us(motor, self.ppi.c & 0x20 != 0);
        // CD-TAP-005 : lecture (port B bit 7) ou écriture (port C bit 5), moteur en marche
        let heard = self.tape_sound
            && motor
            && if self.tape.is_playing() { self.tape.level() } else { self.ppi.c & 0x20 != 0 };
        self.psg.crosstalk(heard);
        self.prev = out;
        self.us += 1;
    }

    /// Position du faisceau (hpos en µs depuis HSYNC, vpos en lignes depuis VSYNC)
    /// du prochain caractère rendu.
    pub fn beam(&self) -> (u32, u32) {
        (self.hpos, self.vpos)
    }

    /// Image entière de la machine arrêtée au milieu d'un balayage, sans la faire avancer. CD-DBG-007.
    pub fn still_image(&self) -> Vec<u32> {
        let mut hw = self.clone();
        // fin de la trame en cours, puis une trame complète ; sans synchro du tout, on s'arrête quand même
        let (end, limit) = (hw.frames + 2, hw.us + 3 * 20_480);
        while hw.frames < end && hw.us < limit {
            hw.tick_us();
        }
        hw.fb
    }

    fn end_frame(&mut self) {
        self.frame_done = true;
        self.frames += 1;
    }

    /// 16 pixels posés à la position du faisceau, décalée par le volant du moniteur.
    /// CD-MAC-005, CD-MAC-012.
    /// Décalés de `dx` pixels ; avec `dx` = -1 (mode 2, CD-GA-012), le dernier pixel est aussi
    /// répété à sa place, pour ne pas laisser de trou avant le caractère suivant ; `skip_first`
    /// n'écrit pas le premier pixel.
    fn put_at(&mut self, px: &[u32; 16], dx: i32, skip_first: bool) {
        if self.vpos < V_OFFSET {
            return;
        }
        let y = (self.vpos - V_OFFSET) as usize;
        let x0 = (self.hpos as i32 - H_OFFSET as i32) * 16 - self.hshift + dx;
        if y >= FB_H || x0 <= -16 || x0 >= FB_W as i32 {
            return;
        }
        let row = &mut self.fb[y * FB_W..(y + 1) * FB_W];
        for (i, &c) in px.iter().enumerate().skip(skip_first as usize) {
            if let Ok(x) = usize::try_from(x0 + i as i32) {
                if let Some(d) = row.get_mut(x) {
                    *d = c;
                }
            }
        }
        if dx < 0 {
            if let Some(d) = usize::try_from(x0 + 16).ok().and_then(|x| row.get_mut(x)) {
                *d = px[15];
            }
        }
    }

    /// 16 pixels à la position du faisceau. CD-MAC-005.
    fn render(&mut self, out: CrtcOut) {
        if self.vpos < V_OFFSET {
            return;
        }
        // CD-GA-012 : en mode 2, les pixels sortent un pixel plus tôt que dans les modes 0 et 1 ;
        // le premier pixel d'une ligne affichée reste caché par la bordure
        let early = self.ga.mode() == 2 && out.disp && !out.hsync && !out.vsync;
        let mut px = self.char_pixels(out);
        // CD-GA-011 : un changement d'encre ne prend effet qu'à la moitié du caractère
        if self.ga.ink != self.shown_ink {
            let now = self.ga.ink;
            self.ga.ink = self.shown_ink;
            let old = self.char_pixels(out);
            self.ga.ink = now;
            // en mode 2, l'instant du changement reste le même : un pixel de plus avant le décalage
            let half = if early { 9 } else { 8 };
            px[..half].copy_from_slice(&old[..half]);
        }
        self.shown_ink = self.ga.ink;
        if early {
            self.put_at(&px, -1, !self.prev.disp);
        } else {
            self.put_at(&px, 0, false);
        }
    }

    /// Les 16 pixels d'un caractère avec les encres courantes.
    fn char_pixels(&self, out: CrtcOut) -> [u32; 16] {
        let mut px = [0u32; 16]; // noir pendant les synchros
        if out.hsync || out.vsync {
            // rien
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
        px
    }

    /// Fin de HSYNC d'un Plus : interruption raster, DMA, ligne suivante. CD-ASIC-006, 008.
    fn plus_hsync_end(&mut self) {
        let pri = self.asic.pri();
        if self.asic.unlocked && pri != 0 && pri as i32 == self.plus.vpos {
            self.asic.raise_raster();
            self.ga.pri_reset();
        }
        for (r, v) in self.asic.dma_line(self.mem.base_ram()).into_iter().flatten() {
            let sel = self.psg.selected();
            self.psg.select(r);
            self.psg.write(v);
            self.psg.select(sel);
        }
        self.plus.vpos += 1;
    }

    /// Rendu d'un caractère sur Plus. CD-PLS-003, CD-ASIC-005, 009, 010.
    fn render_plus(&mut self, out: CrtcOut) {
        let pal: [u32; 17] = core::array::from_fn(|i| self.asic.rgb(i));
        // CD-GA-012 : en mode 2, les pixels sortent un pixel plus tôt (voir `render`)
        let early = self.ga.mode() == 2 && out.disp && !out.hsync && !out.vsync;
        let mut pens = [NO_PEN; 16];
        let mut sprites = None;
        if out.disp {
            let p = &mut self.plus;
            if !self.prev.disp {
                // début de la zone affichée de la ligne
                if !p.de_seen {
                    p.de_seen = true;
                    p.vpos = 0;
                    p.split_started = 0;
                    p.split_base = 0;
                } else if self.asic.unlocked
                    && self.asic.splt() != 0
                    && self.asic.splt() as i32 == p.vpos - 1
                {
                    p.split_started = out.ma;
                    p.split_base = self.asic.ssa();
                }
                p.h_start = self.hpos;
                p.carry = [NO_PEN; 16];
                p.first_cell = true;
            }
            let sscr = if self.asic.unlocked { self.asic.sscr() } else { 0 };
            let mut ma = out.ma.wrapping_sub(p.split_started).wrapping_add(p.split_base);
            let ra = out.ra + ((sscr >> 4) & 7);
            if ra > 7 {
                ma = ma.wrapping_add(self.crtc.regs[1] as u16);
            }
            let addr = video_address(ma & 0x3FFF, ra & 7);
            let mut cur = [0u8; 16];
            let mut byte = [0u8; 8];
            for (i, a) in [addr, addr | 1].into_iter().enumerate() {
                decode_byte(self.ga.mode(), self.mem.video_read(a), &mut byte);
                cur[i * 8..i * 8 + 8].copy_from_slice(&byte);
            }
            let n = (sscr & 0x0F) as usize;
            for (i, o) in pens.iter_mut().enumerate() {
                *o = if i < n { p.carry[16 - n + i] } else { cur[i - n] };
            }
            p.carry = cur;
            if sscr & 0x80 != 0 && p.first_cell {
                pens = [NO_PEN; 16];
            }
            p.first_cell = false;
            // décalé d'un pixel en mode 2, pour que les sprites gardent leur place à l'écran
            sprites = Some((self.hpos - p.h_start) as i32 * 16 - early as i32);
        }
        let colour = |pal: &[u32; 17], pen: u8| pal[if pen == NO_PEN { BORDER } else { pen as usize & 15 }];
        let mut px = pens.map(|pen| colour(&pal, pen));
        // CD-GA-011 : un changement d'encre ne prend effet qu'à la moitié du caractère
        let old = self.plus.shown_pal;
        if pal != old {
            let half = if early { 9 } else { 8 };
            for (o, &pen) in px.iter_mut().zip(pens.iter()).take(half) {
                *o = colour(&old, pen);
            }
        }
        self.plus.shown_pal = pal;
        if let Some(x0) = sprites {
            self.asic.overlay_sprites(x0, self.plus.vpos, &mut px);
        }
        if out.hsync || out.vsync {
            px = [0; 16];
        }
        if early {
            self.put_at(&px, -1, !self.prev.disp);
        } else {
            self.put_at(&px, 0, false);
        }
    }

    /// ROM basse des Plus selon l'ASIC (CD-ASIC-002).
    fn sync_plus_lower(&mut self) {
        let (page, at) = self.asic.lower_rom();
        self.mem.set_lower(page, at);
    }

    #[inline]
    fn asic_page(&self, addr: u16) -> bool {
        self.profile.plus && addr & 0xC000 == 0x4000 && self.asic.registers_mapped()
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
        if let Some(v) = self.mf2.as_ref().and_then(|m| m.read(addr)) {
            return v;
        }
        if self.asic_page(addr) {
            return self.asic.read(addr - 0x4000);
        }
        self.mem.read(addr)
    }

    #[inline]
    fn mem_write(&mut self, addr: u16, val: u8) {
        if self.mf2.as_mut().is_some_and(|m| m.write(addr, val)) {
            return;
        }
        if self.asic_page(addr) {
            return self.asic.write(addr - 0x4000, val);
        }
        self.mem.write(addr, val)
    }

    /// Lecture d'opcode : le Multiface surveille &0065 (CD-MF2-006).
    #[inline]
    fn m1_read(&mut self, addr: u16) -> u8 {
        if let Some(m) = self.mf2.as_mut() {
            m.m1(addr);
        }
        self.mem_read(addr)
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
                1 => self.ppi.read_b(self.prev.vsync, self.tape.level()),
                2 => self.ppi.read_c(),
                _ => 0xFF,
            };
        }
        if self.profile.fdc && port & 0x0480 == 0 && port & 0x0100 != 0 {
            v &= if port & 1 == 0 { self.fdc.msr() } else { self.fdc.read_data() };
        }
        v
    }

    /// Décodage des écritures. CD-MAC-002.
    fn io_write(&mut self, port: u16, val: u8, t: u64) {
        self.catch_up(t);
        if let Some(m) = self.mf2.as_mut() {
            m.io_write(port, val);
        }
        if port & 0x8000 == 0 && val >> 6 == 3 && self.profile.ram_kb > 64 {
            self.mem.set_config(val);
        }
        if port & 0xC000 == 0x4000 && val >> 6 != 3 {
            if self.profile.plus && val >> 5 == 0b101 && self.asic.unlocked {
                // RMR2 (CD-ASIC-002)
                self.asic.rmr2 = val;
                self.sync_plus_lower();
            } else {
                let entry = match self.ga.pen_select() {
                    0x10 => BORDER,
                    p => p as usize & 0x0F,
                };
                self.ga.write(val);
                if self.profile.plus && val >> 6 == 1 {
                    self.asic.ga_ink(entry, val & 0x1F);
                }
            }
            self.sync_rom_flags();
        }
        if port & 0x4000 == 0 {
            match (port >> 8) & 3 {
                0 => {
                    self.crtc.select(val);
                    if self.profile.plus {
                        self.asic.crtc_select_write(val);
                        self.sync_plus_lower();
                    }
                }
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
        if self.profile.fdc && port & 0x0480 == 0 {
            match (port >> 8 & 1, port & 1) {
                (0, _) => self.fdc.motor = val & 1 != 0,
                (1, 1) => self.fdc.write_data(val),
                _ => {}
            }
        }
    }

    /// Acquittement : rattrapage puis acquittement du GA. CD-MAC-007.
    fn int_ack(&mut self, t: u64) -> u8 {
        self.catch_up(t);
        let ga_int = self.ga.int_pending();
        self.ga.ack();
        if self.profile.plus {
            return self.asic.ack(ga_int);
        }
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
        let mut mem;
        if profile.plus {
            let pages: Vec<_> = roms.cartridge.map_or(Vec::new(), |c| c.pages.iter().map(|p| rom16(p)).collect());
            let pages = if pages.is_empty() { vec![rom16(&[])] } else { pages };
            mem = Memory::new(profile.ram_kb, rom16(&pages[0][..]));
            mem.set_cartridge(pages);
        } else {
            mem = Memory::new(profile.ram_kb, rom16(&os[..os.len().min(BLOCK)]));
            if os.len() > BLOCK {
                mem.set_upper_rom(0, rom16(&os[BLOCK..]));
            }
            if let (true, Some(a)) = (profile.fdc, roms.amsdos) {
                mem.set_upper_rom(7, rom16(a));
            }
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
                fdc: Fdc::new(),
                tape: Tape::default(),
                tape_sound: true,
                asic: Asic::new(),
                mf2: None,
                plus: PlusVideo::default(),
                profile,
                us: 0,
                prev,
                hpos: 0,
                vpos: 0,
                monitor: Flywheel::default(),
                hshift: 0,
                ga_count_at: None,
                shown_ink: [0; 17],
                fb: vec![0; FB_W * FB_H],
                frame_done: false,
                frames: 0,
            },
        };
        m.cpu.cpc_waits = true;
        m.reset();
        m
    }

    /// Branche un Multiface II (modèles classiques) ; faux si la ROM n'en est pas une. CD-MF2-007.
    pub fn attach_multiface(&mut self, rom: &[u8]) -> bool {
        if self.hw.profile.plus {
            return false;
        }
        self.hw.mf2 = Multiface::new(rom);
        self.seed_multiface();
        self.hw.mf2.is_some()
    }

    /// Remplit l'espionnage du boîtier depuis l'état des puces. CD-MF2-008.
    fn seed_multiface(&mut self) {
        let hw = &mut self.hw;
        let Some(mf) = hw.mf2.as_mut() else { return };
        for (pen, &c) in hw.ga.ink.iter().enumerate() {
            mf.io_write(0x7F00, pen as u8);
            mf.io_write(0x7F00, 0x40 | c);
        }
        mf.io_write(0x7F00, hw.ga.pen_select());
        mf.io_write(0x7F00, hw.ga.rmr());
        mf.io_write(0x7F00, 0xC0 | hw.mem.config());
        for (r, &v) in hw.crtc.regs.iter().enumerate().take(16) {
            mf.io_write(0xBC00, r as u8);
            mf.io_write(0xBD00, v);
        }
        mf.io_write(0xBC00, hw.crtc.selected());
        mf.io_write(0xF700, hw.ppi.control);
        mf.io_write(0xDF00, hw.mem.upper_written());
    }

    /// Débranche le Multiface ; faux s'il est en cours d'usage (bouton STOP enfoncé). CD-MF2-007.
    pub fn detach_multiface(&mut self) -> bool {
        if self.hw.mf2.as_ref().is_some_and(|m| m.stop) {
            return false;
        }
        self.hw.mf2 = None;
        true
    }

    /// Bouton STOP du Multiface : NMI. Faux sans boîtier ou s'il est déjà enfoncé. CD-MF2-005.
    pub fn multiface_stop(&mut self) -> bool {
        let pressed = self.hw.mf2.as_mut().is_some_and(|m| m.press_stop());
        if pressed {
            self.cpu.nmi();
        }
        pressed
    }

    /// Reset (bouton ou mise sous tension) : la RAM est conservée.
    pub fn reset(&mut self) {
        if let Some(m) = self.hw.mf2.as_mut() {
            m.reset();
        }
        self.cpu.reset();
        self.cpu.t = self.hw.us * 4;
        self.hw.ga = GateArray::new();
        self.hw.ppi = Ppi::new();
        self.hw.mem.set_config(0xC0);
        self.hw.mem.select_upper(0);
        self.hw.asic = Asic::new();
        if self.hw.profile.plus {
            self.hw.sync_plus_lower();
        }
        self.hw.sync_rom_flags();
    }

    /// Exécute une instruction. CD-MAC-003, CD-MAC-007.
    #[inline]
    pub fn step(&mut self) {
        self.cpu.step(&mut self.hw);
        self.hw.catch_up(self.cpu.t);
        self.cpu.int_line = self.hw.ga.int_pending() || self.hw.asic.int_pending();
    }

    /// Exécute jusqu'à la fin de la trame. CD-MAC-006.
    pub fn run_frame(&mut self) {
        self.start_frame();
        self.run_until(self.hw.us + FRAME_LIMIT);
    }

    /// Nouvelle trame, à exécuter par morceaux avec `run_until`. CD-MAC-006.
    pub fn start_frame(&mut self) {
        self.hw.frame_done = false;
    }

    /// Exécute jusqu'à l'instant `us` (horloge `hw.us`) ou la fin de la trame ; vrai si elle est finie.
    pub fn run_until(&mut self, us: u64) -> bool {
        while !self.hw.frame_done && self.hw.us < us {
            self.step();
        }
        self.hw.frame_done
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
        // la police est lue directement dans la ROM de l'OS
        let lower = self.hw.mem.os_rom();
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

    /// Lecteurs de disquette A: (0) et B: (1). CD-MAC-012.
    pub fn insert_disk(&mut self, drive: usize, disk: Disk) {
        self.hw.fdc.insert(drive, disk);
    }

    /// Éjection : le disque rendu porte `modified` s'il faut le sauvegarder.
    pub fn eject_disk(&mut self, drive: usize) -> Option<Disk> {
        self.hw.fdc.eject(drive)
    }

    /// Cassette insérée, rembobinée et en lecture (le moteur reste piloté par le CPC).
    pub fn insert_tape(&mut self, img: TapeImage) {
        self.hw.tape = Tape::new(img);
        self.hw.tape.play();
    }

    /// État complet au format SNA v2. CD-SNA-001.
    pub fn snapshot(&self) -> SnaState {
        let c = &self.cpu;
        let hw = &self.hw;
        let pair = |h: u8, l: u8| (h as u16) << 8 | l as u16;
        let mut psg_regs = hw.psg.regs;
        psg_regs[14] = 0xFF;
        SnaState {
            version: 2,
            af: pair(c.a, c.f),
            bc: pair(c.b, c.c),
            de: pair(c.d, c.e),
            hl: pair(c.h, c.l),
            af_: c.af_,
            bc_: c.bc_,
            de_: c.de_,
            hl_: c.hl_,
            ix: c.ix,
            iy: c.iy,
            sp: c.sp,
            pc: c.pc,
            i: c.i,
            r: c.r,
            iff1: c.iff1,
            iff2: c.iff2,
            im: c.im,
            ga_pen: hw.ga.pen_select(),
            ga_inks: hw.ga.ink,
            ga_rmr: hw.ga.rmr(),
            ram_config: if hw.profile.ram_kb > 64 { hw.mem.config() } else { 0xC0 },
            crtc_sel: hw.crtc.selected(),
            crtc_regs: hw.crtc.regs,
            rom_sel: hw.mem.upper_written(),
            ppi: [hw.ppi.a, hw.ppi.b, hw.ppi.c, hw.ppi.control],
            psg_sel: hw.psg.selected(),
            psg_regs,
            cpc_type: match self.model {
                Model::Cpc464 => 0,
                Model::Cpc664 => 1,
                Model::Cpc6128 => 2,
                Model::Cpc6128Plus => 4,
                Model::Cpc464Plus => 5,
            },
            memory: hw.mem.ram()[..hw.profile.ram_kb.min(128) * 1024].to_vec(),
        }
    }

    /// Restauration d'un snapshot (le type de machine n'est pas changé). CD-SNA-001.
    pub fn restore(&mut self, s: &SnaState) {
        let c = &mut self.cpu;
        [c.a, c.f] = s.af.to_be_bytes();
        [c.b, c.c] = s.bc.to_be_bytes();
        [c.d, c.e] = s.de.to_be_bytes();
        [c.h, c.l] = s.hl.to_be_bytes();
        c.af_ = s.af_;
        c.bc_ = s.bc_;
        c.de_ = s.de_;
        c.hl_ = s.hl_;
        c.ix = s.ix;
        c.iy = s.iy;
        c.sp = s.sp;
        c.pc = s.pc;
        c.i = s.i;
        c.r = s.r;
        c.iff1 = s.iff1;
        c.iff2 = s.iff2;
        c.im = s.im & 3;
        c.halted = false;
        let hw = &mut self.hw;
        hw.ga.restore(s.ga_pen, &s.ga_inks, s.ga_rmr);
        hw.sync_rom_flags();
        hw.mem.set_config(if hw.profile.ram_kb > 64 { s.ram_config | 0xC0 } else { 0xC0 });
        hw.mem.select_upper(s.rom_sel);
        let ram = hw.mem.ram_mut();
        let n = ram.len().min(s.memory.len());
        ram[..n].copy_from_slice(&s.memory[..n]);
        hw.crtc = Crtc::new(hw.profile.crtc_type);
        for (r, &v) in s.crtc_regs.iter().enumerate() {
            hw.crtc.select(r as u8);
            hw.crtc.write(v);
        }
        hw.crtc.select(s.crtc_sel);
        hw.prev = hw.crtc.output();
        hw.ppi.control = s.ppi[3];
        hw.ppi.a = s.ppi[0];
        hw.ppi.c = s.ppi[2];
        for (r, &v) in s.psg_regs.iter().enumerate() {
            hw.psg.select(r as u8);
            hw.psg.write(v);
        }
        hw.psg.select(s.psg_sel);
        self.seed_multiface();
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

    /// ROM de Multiface de test : signature ; en &0066, pile dans sa RAM, écrit &42 dans sa RAM,
    /// `CALL &0065` deux fois, puis `OUT (&FEEA)` : la suite (&0076) est lue dans la RAM du CPC.
    pub(crate) fn mf_rom() -> Vec<u8> {
        let mut r = vec![0u8; 0x2000];
        r[0x0D32..0x0D3D].copy_from_slice(b"MULTIFACE 2");
        r[0x0065] = 0xC9;
        #[rustfmt::skip]
        let nmi = [
            0x31, 0xFE, 0x3E,             // LD SP,&3EFE
            0x3E, 0x42, 0x32, 0x00, 0x20, // LD A,&42 ; LD (&2000),A
            0xCD, 0x65, 0x00,             // CALL &0065 (entrée)
            0xCD, 0x65, 0x00,             // CALL &0065 (sortie)
            0x01, 0xEA, 0xFE, 0xED, 0x49, // LD BC,&FEEA ; OUT (C),C
        ];
        r[0x66..0x66 + nmi.len()].copy_from_slice(&nmi);
        r
    }

    /// Vérifie : CD-MF2-002, CD-MF2-005 à 007
    #[test]
    fn multiface_attach() {
        let os = dummy_rom();
        let mut m = Machine::new(Model::Cpc6128, &Roms { os_basic: &os, amsdos: None, cartridge: None }, 44_100);
        assert!(!m.multiface_stop(), "sans boîtier");
        assert!(!m.attach_multiface(&os[..0x2000]), "signature absente");
        assert!(m.attach_multiface(&mf_rom()));
        // après l'OUT (&0079) : JR $ dans la RAM du CPC, ROM basse coupée par le programme
        m.hw.mem.ram_mut()[0x79..0x7B].copy_from_slice(&[0x18, 0xFE]);
        m.hw.mem.lower_enabled = false;
        m.run_frame();
        assert!(m.multiface_stop());
        assert!(!m.multiface_stop(), "déjà enfoncé");
        m.run_frame();
        let mf = m.hw.mf2.as_ref().unwrap();
        assert_eq!(mf.ram()[0], 0x42, "code du boîtier exécuté après la NMI");
        assert!(!mf.paged && !mf.visible && !mf.stop, "retour : désactivé, invisible, bouton réarmé ({} {} {}, PC {:04X})", mf.paged, mf.visible, mf.stop, m.cpu.pc);
        assert_eq!(m.cpu.pc, 0x0079, "PC = {:04X}", m.cpu.pc);
        // Plus : refusé
        let mut p = Machine::new(Model::Cpc6128Plus, &Roms { os_basic: &[], amsdos: None, cartridge: None }, 44_100);
        assert!(!p.attach_multiface(&mf_rom()));
        // débranchement : refusé pendant l'usage, accepté ensuite
        assert!(m.multiface_stop());
        assert!(!m.detach_multiface(), "STOP enfoncé : reste branché");
        m.hw.mf2.as_mut().unwrap().stop = false;
        assert!(m.detach_multiface() && m.hw.mf2.is_none());
    }

    /// Vérifie : CD-MF2-008
    #[test]
    fn multiface_seed() {
        let os = dummy_rom();
        let mut m = Machine::new(Model::Cpc6128, &Roms { os_basic: &os, amsdos: None, cartridge: None }, 44_100);
        for (port, v) in [(0x7F00, 0x03), (0x7F00, 0x54), (0x7F00, 0x10), (0x7F00, 0x4B), (0x7F00, 0x8D), (0x7F00, 0xC4)] {
            m.hw.io_write(port, v, 0);
        }
        for (r, v) in [(0, 0x3F), (12, 0x30), (13, 0x00)] {
            m.hw.io_write(0xBC00, r, 0);
            m.hw.io_write(0xBD00, v, 0);
        }
        m.hw.io_write(0xBC00, 12, 0);
        m.hw.io_write(0xF782, 0x82, 0);
        m.hw.io_write(0xDF00, 7, 0);
        let check = |m: &Machine| {
            let mf = m.hw.mf2.as_ref().unwrap();
            let ram = |a: usize| mf.ram()[a - 0x2000];
            assert_eq!((ram(0x3F93), ram(0x3FD0), ram(0x3FCF)), (0x54, 0x4B, 0x10), "encres, bordure, sélection");
            assert_eq!((ram(0x3FEF), ram(0x3FFF)), (0x8D, 0xC4), "mode/ROMs, RAM");
            assert_eq!((ram(0x3DB0), ram(0x3DBC), ram(0x3CFF)), (0x3F, 0x30, 12), "CRTC");
            assert_eq!((ram(0x37FF), ram(0x3AAC)), (0x82, 7), "PPI, ROM haute");
        };
        assert!(m.attach_multiface(&mf_rom()));
        check(&m);
        // snapshot restauré avec le boîtier présent : l'espionnage suit l'état restauré
        let sna = m.snapshot();
        m.hw.mf2.as_mut().unwrap().io_write(0xDF00, 0);
        m.restore(&sna);
        check(&m);
    }

    /// Vérifie : CD-TAP-005
    #[test]
    fn tape_crosstalk() {
        use cpc_formats::tzx::{Pulse, TapeImage};
        // bande : carré de 1 kHz (1750 T-states Spectrum par demi-période) pendant 2 s
        let pulses = (0..4000).map(|i| Pulse { t: 1750, level: i % 2 == 0, stop: false }).collect();
        let tape = TapeImage { pulses, blocks: vec![0] };
        let peak = |model: Model, sound: bool, motor: bool| {
            let os = dummy_rom();
            let mut m = Machine::new(model, &Roms { os_basic: &os, amsdos: None, cartridge: None }, 44_100);
            m.hw.tape_sound &= sound;
            m.insert_tape(tape.clone());
            if motor {
                m.hw.ppi.c |= 0x10;
            }
            for _ in 0..20 {
                m.run_frame();
            }
            m.take_samples().iter().map(|s| (s[0] as i32).abs()).max().unwrap_or(0)
        };
        assert!(peak(Model::Cpc464, true, true) > 1_000, "464 : la bande s'entend");
        assert!(peak(Model::Cpc464, false, true) < 50, "option coupée");
        assert!(peak(Model::Cpc464, true, false) < 50, "moteur arrêté");
        assert!(peak(Model::Cpc6128, true, true) > 1_000, "6128 : lecteur externe, il s'entend aussi");
        assert!(peak(Model::Cpc6128Plus, true, true) > 1_000, "Plus aussi");
    }

    /// Vérifie : CD-MAC-001, CD-MAC-008
    #[test]
    fn model_profiles() {
        assert_eq!(Model::Cpc464.profile(), Profile { ram_kb: 64, crtc_type: 0, fdc: false, plus: false });
        assert_eq!(Model::Cpc6128Plus.profile(), Profile { ram_kb: 128, crtc_type: 3, fdc: true, plus: true });
        assert!(!Model::Cpc464Plus.profile().fdc);
        assert_eq!(Model::Cpc6128.profile().ram_kb, 128);
        let os = dummy_rom();
        let ams = vec![0x77u8; BLOCK];
        let roms = Roms { os_basic: &os, amsdos: Some(&ams), cartridge: None };
        let mut m = Machine::new(Model::Cpc6128, &roms, 44_100);
        m.hw.mem.select_upper(7);
        assert_eq!(m.hw.mem.read(0xC000), 0x77);
        assert_eq!(m.hw.io_read(0xFB7E, 0), 0x80, "FDC prêt");
        let mut m = Machine::new(Model::Cpc464, &roms, 44_100);
        m.hw.mem.select_upper(7);
        assert_eq!(m.hw.mem.read(0xC000), 0, "pas d'AMSDOS sur 464");
        assert_eq!(m.hw.io_read(0xFB7E, 0), 0xFF);
    }

    /// Vérifie : CD-SNA-001
    #[test]
    fn snapshot_round_trip() {
        let os = dummy_rom();
        let roms = Roms { os_basic: &os, amsdos: None, cartridge: None };
        let mut m = Machine::new(Model::Cpc6128, &roms, 44_100);
        m.run_frame();
        m.cpu.a = 0x12;
        m.cpu.f = 0x34;
        m.cpu.ix = 0xBEEF;
        m.cpu.im = 2;
        m.hw.ga.write(0x10); // bordure
        m.hw.ga.write(0x4B);
        m.hw.ga.write(0x80 | 0x08 | 2); // mode 2, ROM haute coupée
        m.hw.mem.set_config(0xC2);
        m.hw.mem.write(0x4000, 0x99); // C2 : pages 4,5,6,7, donc page 1 = bloc 5
        m.hw.crtc.select(12);
        m.hw.crtc.write(0x20);
        m.hw.psg.select(8);
        m.hw.psg.write(15);
        let s = m.snapshot();
        assert_eq!(s.memory.len(), 128 * 1024);
        assert_eq!(s.memory[0x14000], 0x99);
        assert_eq!(s.ga_inks[16], 0x0B);
        assert_eq!(s.ga_rmr, 0x8A);
        let mut n = Machine::new(Model::Cpc6128, &roms, 44_100);
        n.restore(&cpc_formats::sna::SnaState::parse(&s.to_bytes()).unwrap());
        assert_eq!((n.cpu.a, n.cpu.f, n.cpu.ix, n.cpu.im), (0x12, 0x34, 0xBEEF, 2));
        assert_eq!(n.hw.ga.mode(), 2);
        assert!(!n.hw.mem.upper_enabled);
        assert_eq!(n.hw.mem.read(0x4000), 0x99);
        assert_eq!(n.hw.crtc.regs[12], 0x20);
        assert_eq!(n.hw.psg.regs[8], 15);
        assert_eq!(n.snapshot(), s);
    }

    /// Vérifie : CD-MAC-005
    #[test]
    fn frame_geometry() {
        let os = dummy_rom();
        let roms = Roms { os_basic: &os, amsdos: None, cartridge: None };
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

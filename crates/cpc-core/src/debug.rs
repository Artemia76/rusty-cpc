//! Débogage de la machine : points d'arrêt, surveillance de la mémoire, pas à pas, accès à la
//! mémoire (conception : docs/cycle-en-v/04-conception/debogage.md).

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::machine::{Hardware, Machine, FRAME_LIMIT};
use crate::z80::Bus;

/// Première adresse de la RAM physique à plat. CD-DBG-006.
pub const RAM_BASE: u32 = 0x1_0000;

/// Accès surveillés par une zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Any,
}

/// Zone surveillée : `len` octets à partir de `addr` (adresses vues du CPU).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    pub addr: u16,
    pub len: u16,
    pub access: Access,
}

impl Watch {
    fn matches(&self, addr: u16, write: bool) -> bool {
        addr.wrapping_sub(self.addr) < self.len && self.access != if write { Access::Read } else { Access::Write }
    }
}

/// Raison de l'arrêt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Arrêt demandé.
    Pause,
    /// Pas terminé.
    Step,
    /// Point d'arrêt atteint (instruction pas encore exécutée).
    Breakpoint,
    /// De même, pour un point d'arrêt posé comme « matériel ». CD-DBG-008.
    HwBreakpoint,
    /// Accès à l'adresse `addr` d'une zone surveillée pour `access`.
    Watch { addr: u16, access: Access },
}

/// État du débogueur, indépendant de la machine. CD-DBG-001.
#[derive(Clone, Debug, Default)]
pub struct Debugger {
    breakpoints: BTreeSet<u16>,
    /// Même effet, mais posés et enlevés à part. CD-DBG-008.
    hw_breakpoints: BTreeSet<u16>,
    watches: Vec<Watch>,
    stopped: Option<Stop>,
    /// Point d'arrêt sans effet jusqu'à l'exécution de son instruction (reprise). CD-DBG-003.
    skip: Option<u16>,
}

impl Debugger {
    /// Faux si le point d'arrêt existait déjà.
    pub fn add_breakpoint(&mut self, addr: u16) -> bool {
        self.breakpoints.insert(addr)
    }

    /// Faux s'il n'existait pas.
    pub fn remove_breakpoint(&mut self, addr: u16) -> bool {
        self.breakpoints.remove(&addr)
    }

    /// Point d'arrêt « matériel » ; faux s'il existait déjà. CD-DBG-008.
    pub fn add_hw_breakpoint(&mut self, addr: u16) -> bool {
        self.hw_breakpoints.insert(addr)
    }

    /// Faux s'il n'existait pas.
    pub fn remove_hw_breakpoint(&mut self, addr: u16) -> bool {
        self.hw_breakpoints.remove(&addr)
    }

    /// Arrêt prévu avant l'instruction en `pc`.
    fn breakpoint_at(&self, pc: u16) -> Option<Stop> {
        if self.breakpoints.contains(&pc) {
            Some(Stop::Breakpoint)
        } else {
            self.hw_breakpoints.contains(&pc).then_some(Stop::HwBreakpoint)
        }
    }

    /// Sans effet si cette zone est déjà surveillée. CD-DBG-008.
    pub fn add_watch(&mut self, w: Watch) {
        if !self.watches.contains(&w) {
            self.watches.push(w);
        }
    }

    /// Faux si cette zone n'était pas surveillée.
    pub fn remove_watch(&mut self, w: Watch) -> bool {
        let i = self.watches.iter().position(|x| *x == w);
        if let Some(i) = i {
            self.watches.remove(i);
        }
        i.is_some()
    }

    /// Raison de l'arrêt ; `None` en marche.
    pub fn stopped(&self) -> Option<Stop> {
        self.stopped
    }

    /// Arrête la machine ; un arrêt déjà en place garde sa raison.
    pub fn pause(&mut self) {
        self.stopped.get_or_insert(Stop::Pause);
    }

    /// Reprise depuis l'adresse `pc`. CD-DBG-003.
    pub fn resume(&mut self, pc: u16) {
        self.stopped = None;
        self.skip = Some(pc);
    }
}

/// Bus du Z80 qui note le premier accès à une zone surveillée. CD-DBG-004.
struct WatchBus<'a> {
    hw: &'a mut Hardware,
    watches: &'a [Watch],
    hit: Option<Stop>,
}

impl WatchBus<'_> {
    fn check(&mut self, addr: u16, write: bool) {
        if self.hit.is_none() {
            self.hit = self.watches.iter().find(|w| w.matches(addr, write)).map(|w| Stop::Watch { addr, access: w.access });
        }
    }
}

impl Bus for WatchBus<'_> {
    fn mem_read(&mut self, addr: u16) -> u8 {
        self.check(addr, false);
        self.hw.mem_read(addr)
    }
    fn mem_write(&mut self, addr: u16, val: u8) {
        self.check(addr, true);
        self.hw.mem_write(addr, val)
    }
    fn m1_read(&mut self, addr: u16) -> u8 {
        self.hw.m1_read(addr)
    }
    fn io_read(&mut self, port: u16, t: u64) -> u8 {
        self.hw.io_read(port, t)
    }
    fn io_write(&mut self, port: u16, val: u8, t: u64) {
        self.hw.io_write(port, val, t)
    }
    fn int_ack(&mut self, t: u64) -> u8 {
        self.hw.int_ack(t)
    }
}

impl Machine {
    /// Comme `step`, avec les zones surveillées ; rend l'accès constaté. CD-DBG-004.
    fn step_watched(&mut self, watches: &[Watch]) -> Option<Stop> {
        if watches.is_empty() {
            self.step();
            return None;
        }
        let mut bus = WatchBus { hw: &mut self.hw, watches, hit: None };
        self.cpu.step(&mut bus);
        let hit = bus.hit;
        self.hw.catch_up(self.cpu.t);
        self.cpu.int_line = self.hw.ga.int_pending() || self.hw.asic.int_pending();
        hit
    }

    /// Comme `run_frame`, ou jusqu'à un arrêt ; ne fait rien si le débogueur est arrêté. CD-DBG-001.
    pub fn run_frame_debug(&mut self, dbg: &mut Debugger) {
        if dbg.stopped.is_none() {
            self.start_frame();
            self.run_until_debug(self.hw.us + FRAME_LIMIT, dbg);
        }
    }

    /// Comme `run_until` ; vrai aussi si le débogueur est arrêté. CD-DBG-001, CD-DBG-002, CD-DBG-003.
    pub fn run_until_debug(&mut self, us: u64, dbg: &mut Debugger) -> bool {
        if dbg.stopped.is_some() {
            return true;
        }
        while !self.hw.frame_done && self.hw.us < us {
            if self.cpu.halted {
                // l'instruction en PC suit le HALT : elle n'a pas encore été atteinte
                dbg.skip = None;
            }
            // le prochain pas exécute-t-il l'instruction en PC ?
            if !self.cpu.halted && !self.cpu.accepts_interrupt() {
                let pc = self.cpu.pc;
                if dbg.skip == Some(pc) {
                    dbg.skip = None;
                } else if let Some(stop) = dbg.breakpoint_at(pc) {
                    dbg.stopped = Some(stop);
                    return true;
                }
            }
            if let Some(hit) = self.step_watched(&dbg.watches) {
                dbg.stopped = Some(hit);
                return true;
            }
        }
        self.hw.frame_done
    }

    /// Un pas, puis arrêt. CD-DBG-005.
    pub fn step_debug(&mut self, dbg: &mut Debugger) {
        let limit = self.hw.us + FRAME_LIMIT;
        let mut hit = self.step_watched(&dbg.watches);
        while hit.is_none() && self.cpu.halted && self.hw.us < limit {
            hit = self.step_watched(&dbg.watches);
        }
        dbg.skip = None;
        dbg.stopped = Some(hit.unwrap_or(Stop::Step));
    }

    /// Lecture d'un octet par le débogueur, sans effet sur la machine ; `None` hors de la mémoire.
    /// CD-DBG-006.
    pub fn peek(&mut self, addr: u32) -> Option<u8> {
        match u16::try_from(addr) {
            Ok(a) => Some(self.hw.mem_read(a)),
            Err(_) => self.hw.mem.ram().get((addr - RAM_BASE) as usize).copied(),
        }
    }

    /// Écriture d'un octet par le débogueur ; faux hors de la mémoire. CD-DBG-006.
    pub fn poke(&mut self, addr: u32, val: u8) -> bool {
        match u16::try_from(addr) {
            Ok(a) => self.hw.mem_write(a, val),
            Err(_) => match self.hw.mem.ram_mut().get_mut((addr - RAM_BASE) as usize) {
                Some(b) => *b = val,
                None => return false,
            },
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{Model, Roms};
    use alloc::vec;

    /// Machine dont la ROM basse commence par `code` ; routine d'interruption en &0038 : `isr`.
    fn machine(code: &[u8], isr: &[u8]) -> Machine {
        let mut os = vec![0u8; 0x8000];
        os[..code.len()].copy_from_slice(code);
        os[0x38..0x38 + isr.len()].copy_from_slice(isr);
        let mut m = Machine::new(Model::Cpc6128, &Roms { os_basic: &os, amsdos: None, cartridge: None }, 44_100);
        m.cpu.sp = 0xC000; // pile hors de la ROM haute
        m
    }

    fn run(m: &mut Machine, d: &mut Debugger) -> Option<Stop> {
        let pc = m.cpu.pc;
        d.resume(pc);
        for _ in 0..3 {
            m.run_frame_debug(d);
        }
        d.stopped()
    }

    /// Vérifie : CD-DBG-001
    #[test]
    fn debug_frame_is_identical() {
        // IM 1 ; EI ; boucle INC A ; LD (&4000),A ; JR ; interruption : INC B ; EI ; RET
        let code = [0xED, 0x56, 0xFB, 0x3C, 0x32, 0x00, 0x40, 0x18, 0xFA];
        let isr = [0x04, 0xFB, 0xC9];
        let mut a = machine(&code, &isr);
        let mut b = machine(&code, &isr);
        let mut d = Debugger::default();
        d.add_watch(Watch { addr: 0x8000, len: 1, access: Access::Any }); // jamais touchée
        for _ in 0..5 {
            a.run_frame();
            // par morceaux, comme la session (CD-SES-014)
            b.start_frame();
            while !b.run_until_debug(b.hw.us + 700, &mut d) {}
        }
        assert!(a.cpu.b > 0, "interruptions servies");
        assert_eq!((a.cpu.t, a.hw.us, a.hw.frames), (b.cpu.t, b.hw.us, b.hw.frames));
        assert!(a.snapshot() == b.snapshot());
        assert!(a.hw.fb == b.hw.fb);
    }

    /// Vérifie : CD-DBG-007
    #[test]
    fn still_image_is_complete() {
        // boucle sans rien écrire : la machine avance, l'écran ne dépend que de la RAM
        let mut m = machine(&[0x18, 0xFE], &[]);
        for (r, v) in [63u8, 40, 46, 0x8E, 38, 0, 25, 30, 0, 7, 0, 0, 0x30, 0].into_iter().enumerate() {
            m.hw.io_write(0xBC00, r as u8, 0);
            m.hw.io_write(0xBD00, v, 0);
        }
        m.hw.io_write(0x7F00, 0x01, 0); // encre 1 : blanc, les autres noires
        m.hw.io_write(0x7F00, 0x4B, 0);
        for _ in 0..3 {
            m.run_frame();
        }
        // au milieu d'une trame, tout l'écran devient blanc d'un coup
        while m.hw.beam().1 < 150 {
            m.step();
        }
        m.hw.mem.ram_mut()[0xC000..0x10000].fill(0xFF);
        m.hw.io_write(0x7F00, 0x8D, 0); // mode 1
        m.hw.io_write(0x7F00, 0x03, 0); // encre 3, celle de &FF
        m.hw.io_write(0x7F00, 0x4B, 0);
        let (before, t, us, frames) = (m.hw.fb.clone(), m.cpu.t, m.hw.us, m.hw.frames);
        let still = m.hw.still_image();
        assert!(m.hw.fb == before && (m.cpu.t, m.hw.us, m.hw.frames) == (t, us, frames), "la machine n'a pas bougé");
        // la même image qu'après deux vraies trames
        m.run_frame();
        m.run_frame();
        assert!(before != still);
        assert!(still == m.hw.fb);
    }

    /// Vérifie : CD-DBG-002, CD-DBG-003
    #[test]
    fn breakpoint_in_ram_and_rom() {
        // &0000 : LD HL,&183C ; LD (&4000),HL ; LD A,&FD ; LD (&4002),A ; JP &4000
        // &4000 : INC A ; JR &4000
        let mut m = machine(&[0x21, 0x3C, 0x18, 0x22, 0x00, 0x40, 0x3E, 0xFD, 0x32, 0x02, 0x40, 0xC3, 0x00, 0x40], &[]);
        let mut d = Debugger::default();
        assert!(d.add_breakpoint(0x0006));
        assert!(!d.add_breakpoint(0x0006));
        d.add_breakpoint(0x4000);
        assert_eq!(run(&mut m, &mut d), Some(Stop::Breakpoint));
        assert_eq!((m.cpu.pc, m.cpu.a), (6, 0xFF), "ROM, avant l'instruction");
        // arrêtée, elle n'avance plus
        let t = m.cpu.t;
        m.run_frame_debug(&mut d);
        assert_eq!(m.cpu.t, t);
        // un tour de boucle à chaque reprise
        for a in [0xFD, 0xFE, 0xFF] {
            assert_eq!(run(&mut m, &mut d), Some(Stop::Breakpoint));
            assert_eq!((m.cpu.pc, m.cpu.a), (0x4000, a));
        }
        assert!(d.remove_breakpoint(0x4000));
        assert_eq!(run(&mut m, &mut d), None);
    }

    /// Vérifie : CD-DBG-002, CD-DBG-003
    #[test]
    fn breakpoint_waits_for_interrupt() {
        // IM 1 ; EI ; &0003 : INC A ; JR &0003 ; interruption : INC B ; EI ; RET
        let mut m = machine(&[0xED, 0x56, 0xFB, 0x3C, 0x18, 0xFD], &[0x04, 0xFB, 0xC9]);
        m.cpu.a = 0;
        m.cpu.b = 0;
        let mut d = Debugger::default();
        d.add_breakpoint(0x0003);
        // chaque arrêt correspond à exactement un INC A de plus, interruptions comprises
        for n in 0..20_000u32 {
            let pc = m.cpu.pc;
            d.resume(pc);
            while d.stopped().is_none() {
                m.run_frame_debug(&mut d);
            }
            assert_eq!((m.cpu.pc, m.cpu.a), (3, n as u8));
            assert!(!m.cpu.accepts_interrupt());
        }
        assert!(m.cpu.b > 10, "interruptions passées : {}", m.cpu.b);
    }

    /// Vérifie : CD-DBG-002
    #[test]
    fn breakpoint_after_halt() {
        // IM 1 ; EI ; HALT ; &0004 : INC A ; JR $
        let mut m = machine(&[0xED, 0x56, 0xFB, 0x76, 0x3C, 0x18, 0xFE], &[0x04, 0xFB, 0xC9]);
        m.cpu.b = 0;
        let mut d = Debugger::default();
        d.add_breakpoint(0x0004);
        assert_eq!(run(&mut m, &mut d), Some(Stop::Breakpoint));
        assert_eq!((m.cpu.pc, m.cpu.b, m.cpu.halted), (4, 1, false), "après l'interruption, pas pendant le HALT");
    }

    /// Vérifie : CD-DBG-003
    #[test]
    fn resume_inside_halt_keeps_breakpoint() {
        // IM 1 ; EI ; HALT ; &0004 : INC A ; JR $
        let mut m = machine(&[0xED, 0x56, 0xFB, 0x76, 0x3C, 0x18, 0xFE], &[0x04, 0xFB, 0xC9]);
        while !m.cpu.halted {
            m.step();
        }
        // arrêtée pendant le HALT, PC est déjà sur l'instruction suivante, pas encore exécutée
        assert_eq!(m.cpu.pc, 4);
        let mut d = Debugger::default();
        d.add_breakpoint(0x0004);
        let a = m.cpu.a;
        assert_eq!(run(&mut m, &mut d), Some(Stop::Breakpoint));
        assert_eq!((m.cpu.pc, m.cpu.a), (4, a));
    }

    /// Vérifie : CD-DBG-004
    #[test]
    fn watchpoints() {
        // LD HL,&8000 ; LD A,(HL) ; LD (&8001),A ; JR $
        let code = [0x21, 0x00, 0x80, 0x7E, 0x32, 0x01, 0x80, 0x18, 0xFE];
        let stop = |addr, len, access| {
            let mut m = machine(&code, &[]);
            let mut d = Debugger::default();
            d.add_watch(Watch { addr, len, access });
            (run(&mut m, &mut d), m.cpu.pc)
        };
        let hit = |addr, access| Some(Stop::Watch { addr, access });
        assert_eq!(stop(0x7FFF, 4, Access::Read), (hit(0x8000, Access::Read), 4));
        assert_eq!(stop(0x7FFF, 4, Access::Write), (hit(0x8001, Access::Write), 7));
        assert_eq!(stop(0x8001, 1, Access::Any), (hit(0x8001, Access::Any), 7));
        assert_eq!(stop(0x8001, 1, Access::Read).0, None);
        assert_eq!(stop(0x0003, 1, Access::Any).0, None, "un opcode lu n'est pas un accès");
        let w = Watch { addr: 1, len: 1, access: Access::Any };
        let mut d = Debugger::default();
        d.add_watch(w);
        assert!(d.remove_watch(w) && !d.remove_watch(w));
    }

    /// Vérifie : CD-DBG-005
    #[test]
    fn single_step() {
        let mut m = machine(&[0xED, 0x56, 0xFB, 0x76, 0x3C], &[0x04, 0xFB, 0xC9]);
        let mut d = Debugger::default();
        d.add_breakpoint(0x0002); // sans effet sur le pas à pas
        // le HALT mène à l'interruption
        for pc in [2, 3, 0x38, 0x39, 0x3A, 4, 5] {
            m.step_debug(&mut d);
            assert_eq!((m.cpu.pc, d.stopped()), (pc, Some(Stop::Step)));
        }
        // DI ; HALT : le pas finit quand même
        let mut m = machine(&[0xF3, 0x76], &[]);
        for _ in 0..3 {
            m.step_debug(&mut d);
        }
        assert!(m.cpu.halted);
    }

    /// Vérifie : CD-DBG-006
    #[test]
    fn debug_memory_views() {
        let mut m = machine(&[0xAA], &[]);
        assert_eq!((m.peek(0), m.peek(RAM_BASE)), (Some(0xAA), Some(0)));
        assert!(m.poke(0, 0x11));
        assert_eq!((m.peek(0), m.peek(RAM_BASE)), (Some(0xAA), Some(0x11)), "sous la ROM");
        assert!(m.poke(0x1_C000, 0x22));
        assert_eq!(m.hw.mem.video_read(0xC000), 0x22);
        // banque 4 en &4000
        m.hw.mem.set_config(0xC4);
        assert!(m.poke(0x4000, 0x33));
        assert_eq!((m.peek(0x1_4000), m.peek(0x2_0000)), (Some(0), Some(0x33)));
        assert_eq!(m.peek(0x2_FFFF), Some(0));
        assert_eq!(m.peek(0x3_0000), None);
        assert!(!m.poke(0x3_0000, 0));
    }
}

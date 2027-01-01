//! Débogage de la session par le protocole GDB, sans réseau : l'hôte fournit les octets reçus et
//! une [`Connection`] pour les réponses. Conception : docs/cycle-en-v/04-conception/debogage.md.

use crate::session::{DebugActivity, Session};
use cpc_core::debug::{Access, Debugger, Stop, Watch};
use cpc_core::z80::Z80;
use core::num::NonZeroUsize;
use gdbstub::arch::{Arch, RegId, Registers};
use gdbstub::common::Signal;
pub use gdbstub::conn::Connection;
use gdbstub::outputln;
use gdbstub::stub::state_machine::GdbStubStateMachine;
use gdbstub::stub::{DisconnectReason, GdbStubBuilder, GdbStubError, SingleThreadStopReason};
use gdbstub::target::ext::base::single_register_access::{SingleRegisterAccess, SingleRegisterAccessOps};
use gdbstub::target::ext::base::singlethread::{
    SingleThreadBase, SingleThreadResume, SingleThreadResumeOps, SingleThreadSingleStep, SingleThreadSingleStepOps,
};
use gdbstub::target::ext::base::BaseOps;
use gdbstub::target::ext::breakpoints::{
    Breakpoints, BreakpointsOps, HwBreakpoint, HwBreakpointOps, HwWatchpoint, HwWatchpointOps, SwBreakpoint, SwBreakpointOps,
    WatchKind,
};
use gdbstub::target::ext::monitor_cmd::{ConsoleOutput, MonitorCmd, MonitorCmdOps};
use gdbstub::target::{Target, TargetError, TargetResult};

/// Nombre de registres et rang de PC, le seul sur 32 bits. Dans la description, son type est un
/// entier : GDB donne 2 octets à tout pointeur du Z80, quelle que soit `bitsize`, et refuserait
/// le paquet des registres. CD-DBG-011.
const REGS: usize = 13;
const PC: usize = 5;
const PACKET: usize = REGS * 2 + 2;

const TARGET_XML: &str = r#"<?xml version="1.0"?>
<!DOCTYPE target SYSTEM "gdb-target.dtd">
<target version="1.0">
<architecture>z80</architecture>
<feature name="org.gnu.gdb.z80.cpu">
<flags id="af_flags" size="2">
<field name="C" start="0" end="0"/>
<field name="N" start="1" end="1"/>
<field name="P/V" start="2" end="2"/>
<field name="F3" start="3" end="3"/>
<field name="H" start="4" end="4"/>
<field name="F5" start="5" end="5"/>
<field name="Z" start="6" end="6"/>
<field name="S" start="7" end="7"/>
</flags>
<reg name="af" bitsize="16" type="af_flags"/>
<reg name="bc" bitsize="16" type="uint16"/>
<reg name="de" bitsize="16" type="data_ptr"/>
<reg name="hl" bitsize="16" type="data_ptr"/>
<reg name="sp" bitsize="16" type="data_ptr"/>
<reg name="pc" bitsize="32" type="uint32"/>
<reg name="ix" bitsize="16" type="data_ptr"/>
<reg name="iy" bitsize="16" type="data_ptr"/>
<reg name="af'" bitsize="16" type="af_flags"/>
<reg name="bc'" bitsize="16" type="uint16"/>
<reg name="de'" bitsize="16" type="data_ptr"/>
<reg name="hl'" bitsize="16" type="data_ptr"/>
<reg name="ir" bitsize="16" type="uint16"/>
</feature>
</target>
"#;

/// Registres dans l'ordre de GDB : AF BC DE HL SP PC IX IY AF' BC' DE' HL' IR. CD-DBG-011.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Z80Regs([u16; REGS]);

impl Z80Regs {
    fn of(c: &Z80) -> Self {
        let ir = u16::from_be_bytes([c.i, c.r]);
        Z80Regs([c.af(), c.bc(), c.de(), c.hl(), c.sp, c.pc, c.ix, c.iy, c.af_, c.bc_, c.de_, c.hl_, ir])
    }

    fn store(&self, c: &mut Z80) {
        let [af, bc, de, hl, sp, pc, ix, iy, af_, bc_, de_, hl_, ir] = self.0;
        c.set_af(af);
        c.set_bc(bc);
        c.set_de(de);
        c.set_hl(hl);
        if pc != c.pc {
            c.halted = false;
        }
        (c.sp, c.pc, c.ix, c.iy) = (sp, pc, ix, iy);
        (c.af_, c.bc_, c.de_, c.hl_) = (af_, bc_, de_, hl_);
        [c.i, c.r] = ir.to_be_bytes();
    }
}

impl Registers for Z80Regs {
    type ProgramCounter = u32;

    fn pc(&self) -> u32 {
        self.0[PC] as u32
    }

    fn gdb_serialize(&self, mut write_byte: impl FnMut(Option<u8>)) {
        for (i, r) in self.0.iter().enumerate() {
            let [lo, hi] = r.to_le_bytes();
            write_byte(Some(lo));
            write_byte(Some(hi));
            if i == PC {
                write_byte(Some(0));
                write_byte(Some(0));
            }
        }
    }

    fn gdb_deserialize(&mut self, bytes: &[u8]) -> Result<(), ()> {
        if bytes.len() != PACKET {
            return Err(());
        }
        for (i, r) in self.0.iter_mut().enumerate() {
            let at = i * 2 + if i > PC { 2 } else { 0 };
            *r = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        }
        Ok(())
    }
}

/// Numéro d'un registre (0 à 12).
#[derive(Clone, Copy, Debug)]
pub struct Z80Reg(usize);

impl RegId for Z80Reg {
    fn from_raw_id(id: usize) -> Option<(Self, Option<NonZeroUsize>)> {
        (id < REGS).then(|| (Z80Reg(id), NonZeroUsize::new(if id == PC { 4 } else { 2 })))
    }
}

/// Z80 vu par GDB ; adresses de 32 bits pour atteindre la RAM physique (CD-DBG-006).
pub enum Z80Arch {}

impl Arch for Z80Arch {
    type Usize = u32;
    type Registers = Z80Regs;
    type BreakpointKind = usize;
    type RegId = Z80Reg;

    fn target_description_xml() -> Option<&'static str> {
        Some(TARGET_XML)
    }
}

/// Adresse vue du CPU, pour un point d'arrêt ou une surveillance.
fn cpu_addr<E>(a: u32) -> Result<u16, TargetError<E>> {
    u16::try_from(a).map_err(|_| TargetError::NonFatal)
}

impl Session {
    /// Le débogueur (présent tant que le client est connecté).
    fn dbg(&mut self) -> &mut Debugger {
        self.debugger.get_or_insert_with(Debugger::default)
    }
}

impl Target for Session {
    type Arch = Z80Arch;
    type Error = &'static str;

    fn base_ops(&mut self) -> BaseOps<'_, Z80Arch, Self::Error> {
        BaseOps::SingleThread(self)
    }
    fn support_breakpoints(&mut self) -> Option<BreakpointsOps<'_, Self>> {
        Some(self)
    }
    fn support_monitor_cmd(&mut self) -> Option<MonitorCmdOps<'_, Self>> {
        Some(self)
    }
}

impl SingleThreadBase for Session {
    fn read_registers(&mut self, regs: &mut Z80Regs) -> TargetResult<(), Self> {
        *regs = Z80Regs::of(&self.machine.cpu);
        Ok(())
    }
    fn write_registers(&mut self, regs: &Z80Regs) -> TargetResult<(), Self> {
        regs.store(&mut self.machine.cpu);
        Ok(())
    }
    fn support_single_register_access(&mut self) -> Option<SingleRegisterAccessOps<'_, (), Self>> {
        Some(self)
    }
    fn read_addrs(&mut self, start: u32, data: &mut [u8]) -> TargetResult<usize, Self> {
        let mut n = 0;
        for (a, d) in (start..=u32::MAX).zip(data.iter_mut()) {
            let Some(v) = self.machine.peek(a) else { break };
            *d = v;
            n += 1;
        }
        if n == 0 && !data.is_empty() {
            return Err(TargetError::NonFatal);
        }
        Ok(n)
    }
    /// Tout ou rien : la dernière adresse est vérifiée avant d'écrire.
    fn write_addrs(&mut self, start: u32, data: &[u8]) -> TargetResult<(), Self> {
        let Some(last) = data.len().checked_sub(1) else { return Ok(()) };
        if start.checked_add(last as u32).and_then(|a| self.machine.peek(a)).is_none() {
            return Err(TargetError::NonFatal);
        }
        for (a, &v) in (start..).zip(data) {
            self.machine.poke(a, v);
        }
        Ok(())
    }
    fn support_resume(&mut self) -> Option<SingleThreadResumeOps<'_, Self>> {
        Some(self)
    }
}

impl SingleRegisterAccess<()> for Session {
    fn read_register(&mut self, _: (), reg: Z80Reg, buf: &mut [u8]) -> TargetResult<usize, Self> {
        let v = u32::from(Z80Regs::of(&self.machine.cpu).0[reg.0]).to_le_bytes();
        let n = if reg.0 == PC { 4 } else { 2 };
        buf.get_mut(..n).ok_or(TargetError::NonFatal)?.copy_from_slice(&v[..n]);
        Ok(n)
    }
    fn write_register(&mut self, _: (), reg: Z80Reg, val: &[u8]) -> TargetResult<(), Self> {
        let &[lo, hi, ..] = val else { return Err(TargetError::NonFatal) };
        let mut regs = Z80Regs::of(&self.machine.cpu);
        regs.0[reg.0] = u16::from_le_bytes([lo, hi]);
        regs.store(&mut self.machine.cpu);
        Ok(())
    }
}

impl SingleThreadResume for Session {
    fn resume(&mut self, _: Option<Signal>) -> Result<(), Self::Error> {
        let pc = self.machine.cpu.pc;
        self.dbg().resume(pc);
        Ok(())
    }
    fn support_single_step(&mut self) -> Option<SingleThreadSingleStepOps<'_, Self>> {
        Some(self)
    }
}

impl SingleThreadSingleStep for Session {
    fn step(&mut self, _: Option<Signal>) -> Result<(), Self::Error> {
        let mut dbg = core::mem::take(self.dbg());
        self.machine.step_debug(&mut dbg);
        self.debugger = Some(dbg);
        Ok(())
    }
}

impl Breakpoints for Session {
    fn support_sw_breakpoint(&mut self) -> Option<SwBreakpointOps<'_, Self>> {
        Some(self)
    }
    fn support_hw_breakpoint(&mut self) -> Option<HwBreakpointOps<'_, Self>> {
        Some(self)
    }
    fn support_hw_watchpoint(&mut self) -> Option<HwWatchpointOps<'_, Self>> {
        Some(self)
    }
}

// Rien n'est écrit en mémoire : points d'arrêt « logiciels » et « matériels » ont le même effet,
// mais le client les pose et les enlève à part. CD-DBG-008.
impl SwBreakpoint for Session {
    fn add_sw_breakpoint(&mut self, addr: u32, _: usize) -> TargetResult<bool, Self> {
        let a = cpu_addr(addr)?;
        self.dbg().add_breakpoint(a);
        Ok(true)
    }
    fn remove_sw_breakpoint(&mut self, addr: u32, _: usize) -> TargetResult<bool, Self> {
        let a = cpu_addr(addr)?;
        Ok(self.dbg().remove_breakpoint(a))
    }
}

impl HwBreakpoint for Session {
    fn add_hw_breakpoint(&mut self, addr: u32, _: usize) -> TargetResult<bool, Self> {
        let a = cpu_addr(addr)?;
        self.dbg().add_hw_breakpoint(a);
        Ok(true)
    }
    fn remove_hw_breakpoint(&mut self, addr: u32, _: usize) -> TargetResult<bool, Self> {
        let a = cpu_addr(addr)?;
        Ok(self.dbg().remove_hw_breakpoint(a))
    }
}

fn watch<E>(addr: u32, len: u32, kind: WatchKind) -> Result<Watch, TargetError<E>> {
    let access = match kind {
        WatchKind::Write => Access::Write,
        WatchKind::Read => Access::Read,
        WatchKind::ReadWrite => Access::Any,
    };
    Ok(Watch { addr: cpu_addr(addr)?, len: cpu_addr(len)?, access })
}

impl HwWatchpoint for Session {
    fn add_hw_watchpoint(&mut self, addr: u32, len: u32, kind: WatchKind) -> TargetResult<bool, Self> {
        let w = watch(addr, len, kind)?;
        self.dbg().add_watch(w);
        Ok(true)
    }
    fn remove_hw_watchpoint(&mut self, addr: u32, len: u32, kind: WatchKind) -> TargetResult<bool, Self> {
        let w = watch(addr, len, kind)?;
        Ok(self.dbg().remove_watch(w))
    }
}

/// CD-DBG-014.
impl MonitorCmd for Session {
    fn handle_monitor_cmd(&mut self, cmd: &[u8], mut out: ConsoleOutput<'_>) -> Result<(), Self::Error> {
        match cmd {
            b"reset" => {
                self.machine.reset();
                outputln!(out, "reset");
            }
            b"state" => {
                let hw = &self.machine.hw;
                let on = |b| if b { "on" } else { "off" };
                outputln!(out, "lower_rom={}", on(hw.mem.lower_enabled));
                outputln!(out, "upper_rom={} select={}", on(hw.mem.upper_enabled), hw.mem.upper_select());
                outputln!(out, "ram_kb={} ram_config={:02X}", hw.mem.ram_kb(), hw.mem.config());
                outputln!(out, "mode={}", hw.ga.mode());
                outputln!(out, "crtc={:02X?}", hw.crtc.regs);
            }
            b"debug on" => self.debug_activity = DebugActivity::On,
            b"debug off" => self.debug_activity = DebugActivity::Off,
            b"debug end" => self.debug_activity = DebugActivity::End,
            _ => outputln!(out, "reset, state, debug on|off|end"),
        }
        Ok(())
    }
}

type Machine<C> = GdbStubStateMachine<'static, Session, C>;

/// Un client GDB connecté à la session. CD-DBG-012.
pub struct GdbLink<C: Connection + 'static> {
    /// `None` : liaison terminée.
    stub: Option<Machine<C>>,
}

impl<C: Connection + 'static> GdbLink<C> {
    /// Nouveau client : la machine s'arrête.
    pub fn new(s: &mut Session, conn: C) -> Self {
        let mut dbg = Debugger::default();
        dbg.pause();
        s.debugger = Some(dbg);
        s.debug_activity = DebugActivity::On;
        let stub = GdbStubBuilder::new(conn).build().ok().and_then(|g| g.run_state_machine(s).ok());
        let mut link = GdbLink { stub };
        link.settle(s);
        link
    }

    pub fn is_open(&self) -> bool {
        self.stub.is_some()
    }

    /// Traite un octet reçu ; faux si la liaison est terminée.
    pub fn feed(&mut self, s: &mut Session, byte: u8) -> bool {
        // un arrêt survenu depuis le dernier octet est annoncé d'abord
        if self.poll(s) {
            self.advance(s, |m, s| match m {
                GdbStubStateMachine::Idle(m) => m.incoming_data(s, byte),
                GdbStubStateMachine::Running(m) => m.incoming_data(s, byte),
                m => Ok(m),
            });
            self.poll(s);
        }
        self.is_open()
    }

    /// Annonce au client un arrêt ou une interruption ; faux si la liaison est terminée.
    pub fn poll(&mut self, s: &mut Session) -> bool {
        self.advance(s, |m, s| match m {
            GdbStubStateMachine::CtrlCInterrupt(m) => {
                // déjà arrêtée : rien à annoncer (CD-DBG-013)
                let reason = match s.dbg().stopped() {
                    Some(_) => None,
                    None => Some(SingleThreadStopReason::Signal(Signal::SIGINT)),
                };
                s.dbg().pause();
                m.interrupt_handled(s, reason)
            }
            GdbStubStateMachine::Running(m) => match s.dbg().stopped() {
                Some(stop) => m.report_stop(s, stop_reason(stop)),
                None => Ok(m.into()),
            },
            m => Ok(m),
        });
        self.is_open()
    }

    /// Fin de la liaison : la machine repart sans point d'arrêt.
    pub fn close(mut self, s: &mut Session) {
        self.stub = None;
        self.settle(s);
    }

    fn advance(
        &mut self,
        s: &mut Session,
        f: impl FnOnce(Machine<C>, &mut Session) -> Result<Machine<C>, GdbStubError<&'static str, C::Error>>,
    ) {
        self.stub = match self.stub.take().map(|m| f(m, s)) {
            Some(Ok(GdbStubStateMachine::Disconnected(mut m))) => {
                // gdbstub ferme sans répondre, GDB attend « OK » après vKill. CD-DBG-012.
                if m.get_reason() == DisconnectReason::Kill {
                    let conn = m.borrow_conn();
                    let _ = conn.write_all(b"$OK#9a").and_then(|()| conn.flush());
                }
                None
            }
            Some(Err(_)) | None => None,
            Some(Ok(m)) => Some(m),
        };
        self.settle(s);
    }

    fn settle(&mut self, s: &mut Session) {
        if self.stub.is_none() {
            s.debugger = None;
        }
    }
}

fn stop_reason(stop: Stop) -> SingleThreadStopReason<u32> {
    match stop {
        Stop::Pause => SingleThreadStopReason::Signal(Signal::SIGINT),
        Stop::Step => SingleThreadStopReason::DoneStep,
        Stop::Breakpoint => SingleThreadStopReason::SwBreak(()),
        Stop::HwBreakpoint => SingleThreadStopReason::HwBreak(()),
        Stop::Watch { addr, access } => SingleThreadStopReason::Watch {
            tid: (),
            kind: match access {
                Access::Write => WatchKind::Write,
                Access::Read => WatchKind::Read,
                Access::Any => WatchKind::ReadWrite,
            },
            addr: addr.into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// Vérifie : CD-DBG-011
    #[test]
    fn register_packet() {
        let mut c = Z80::new();
        let regs = Z80Regs([0x0102, 0x0304, 0x0506, 0x0708, 0x090A, 0x0B0C, 0x0D0E, 0x0F10, 0x1112, 0x1314, 0x1516, 0x1718, 0x191A]);
        c.halted = true;
        regs.store(&mut c);
        assert_eq!((c.a, c.f, c.sp, c.pc, c.hl_, c.i, c.r), (1, 2, 0x090A, 0x0B0C, 0x1718, 0x19, 0x1A));
        assert!(!c.halted, "PC changé : plus de HALT");
        assert_eq!(Z80Regs::of(&c), regs);
        let mut bytes = Vec::new();
        regs.gdb_serialize(|b| bytes.push(b.unwrap()));
        assert_eq!(bytes.len(), 28);
        assert_eq!(bytes[..2], [0x02, 0x01]);
        assert_eq!(bytes[10..16], [0x0C, 0x0B, 0, 0, 0x0E, 0x0D], "PC sur 32 bits");
        assert_eq!(bytes[26..], [0x1A, 0x19], "R puis I");
        let mut back = Z80Regs::default();
        back.gdb_deserialize(&bytes).unwrap();
        assert_eq!(back, regs);
        assert!(back.gdb_deserialize(&bytes[..26]).is_err());
        // même HALT, PC inchangé : il dure
        c.halted = true;
        regs.store(&mut c);
        assert!(c.halted);
    }
}

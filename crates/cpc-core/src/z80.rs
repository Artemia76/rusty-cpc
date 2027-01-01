//! Émulation du Zilog Z80 (NMOS), y compris le comportement non documenté.
//!
//! Le CPU est exécuté instruction par instruction, mais chaque cycle machine
//! (M-cycle) est daté au T-state près. En mode `cpc_waits`, le signal /WAIT
//! du Gate Array est reproduit : le T-state où le Z80 échantillonne /WAIT
//! doit tomber sur la phase 1 d'une fenêtre de 4 T-states. Ce modèle donne
//! les durées d'instructions du CPC (en « NOP » de 1 µs) et l'instant exact
//! des accès E/S à l'intérieur d'une instruction.

/// Accès bus vus par le Z80.
pub trait Bus {
    fn mem_read(&mut self, addr: u16) -> u8;
    fn mem_write(&mut self, addr: u16, val: u8);
    /// Lecture d'opcode (cycle M1). Par défaut identique à une lecture mémoire.
    fn m1_read(&mut self, addr: u16) -> u8 {
        self.mem_read(addr)
    }
    /// Lecture de port ; `t` = T-state absolu de l'accès.
    fn io_read(&mut self, port: u16, t: u64) -> u8;
    /// Écriture de port ; `t` = T-state absolu de l'accès.
    fn io_write(&mut self, port: u16, val: u8, t: u64);
    /// Acquittement d'interruption ; renvoie l'octet présent sur le bus de données.
    fn int_ack(&mut self, _t: u64) -> u8 {
        0xFF
    }
}

pub const CF: u8 = 0x01;
pub const NF: u8 = 0x02;
pub const PF: u8 = 0x04;
pub const XF: u8 = 0x08;
pub const HF: u8 = 0x10;
pub const YF: u8 = 0x20;
pub const ZF: u8 = 0x40;
pub const SF: u8 = 0x80;

const fn make_szp() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let v = i as u8;
        let mut f = v & (SF | XF | YF);
        if v == 0 {
            f |= ZF;
        }
        if v.count_ones().is_multiple_of(2) {
            f |= PF;
        }
        t[i] = f;
        i += 1;
    }
    t
}
/// Drapeaux S, Z, 5, 3 et parité pour chaque valeur.
static SZP: [u8; 256] = make_szp();

#[inline]
fn parity(v: u8) -> bool {
    v.count_ones().is_multiple_of(2)
}

#[derive(Clone, Debug)]
pub struct Z80 {
    pub a: u8,
    pub f: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub af_: u16,
    pub bc_: u16,
    pub de_: u16,
    pub hl_: u16,
    pub ix: u16,
    pub iy: u16,
    pub sp: u16,
    pub pc: u16,
    pub i: u8,
    pub r: u8,
    pub iff1: bool,
    pub iff2: bool,
    pub im: u8,
    pub halted: bool,
    /// Registre interne MEMPTR.
    pub wz: u16,
    /// Registre interne Q (drapeaux de la dernière instruction qui les a modifiés).
    pub q: u8,
    qmod: bool,
    /// Compteur absolu de T-states.
    pub t: u64,
    /// Ligne /INT (niveau).
    pub int_line: bool,
    nmi_pending: bool,
    ei_delay: bool,
    /// Insère les wait states du Gate Array du CPC.
    pub cpc_waits: bool,
    /// Préfixe courant : 0 = HL, 1 = IX, 2 = IY.
    idx: u8,
}

impl Default for Z80 {
    fn default() -> Self {
        Self::new()
    }
}

impl Z80 {
    pub fn new() -> Self {
        Z80 {
            a: 0xFF,
            f: 0xFF,
            b: 0,
            c: 0,
            d: 0,
            e: 0,
            h: 0,
            l: 0,
            af_: 0xFFFF,
            bc_: 0,
            de_: 0,
            hl_: 0,
            ix: 0xFFFF,
            iy: 0xFFFF,
            sp: 0xFFFF,
            pc: 0,
            i: 0,
            r: 0,
            iff1: false,
            iff2: false,
            im: 0,
            halted: false,
            wz: 0,
            q: 0,
            qmod: false,
            t: 0,
            int_line: false,
            nmi_pending: false,
            ei_delay: false,
            cpc_waits: false,
            idx: 0,
        }
    }

    /// Reset matériel (/RESET).
    pub fn reset(&mut self) {
        self.pc = 0;
        self.i = 0;
        self.r = 0;
        self.iff1 = false;
        self.iff2 = false;
        self.im = 0;
        self.halted = false;
        self.ei_delay = false;
        self.nmi_pending = false;
        self.wz = 0;
        self.q = 0;
    }

    /// Déclenche une NMI (front).
    pub fn nmi(&mut self) {
        self.nmi_pending = true;
    }

    /// Le prochain `step` acceptera une NMI ou une interruption au lieu d'exécuter l'instruction
    /// en PC. CD-DBG-002.
    #[inline]
    pub fn accepts_interrupt(&self) -> bool {
        self.nmi_pending || (self.int_line && self.iff1 && !self.ei_delay)
    }

    // ---- paires de registres ----
    #[inline]
    pub fn bc(&self) -> u16 {
        u16::from_be_bytes([self.b, self.c])
    }
    #[inline]
    pub fn de(&self) -> u16 {
        u16::from_be_bytes([self.d, self.e])
    }
    #[inline]
    pub fn hl(&self) -> u16 {
        u16::from_be_bytes([self.h, self.l])
    }
    #[inline]
    pub fn af(&self) -> u16 {
        u16::from_be_bytes([self.a, self.f])
    }
    #[inline]
    pub fn set_bc(&mut self, v: u16) {
        [self.b, self.c] = v.to_be_bytes();
    }
    #[inline]
    pub fn set_de(&mut self, v: u16) {
        [self.d, self.e] = v.to_be_bytes();
    }
    #[inline]
    pub fn set_hl(&mut self, v: u16) {
        [self.h, self.l] = v.to_be_bytes();
    }
    #[inline]
    pub fn set_af(&mut self, v: u16) {
        [self.a, self.f] = v.to_be_bytes();
    }

    /// HL, IX ou IY selon le préfixe courant.
    #[inline]
    fn xhl(&self) -> u16 {
        match self.idx {
            0 => self.hl(),
            1 => self.ix,
            _ => self.iy,
        }
    }
    #[inline]
    fn set_xhl(&mut self, v: u16) {
        match self.idx {
            0 => self.set_hl(v),
            1 => self.ix = v,
            _ => self.iy = v,
        }
    }

    #[inline]
    fn fset(&mut self, f: u8) {
        self.f = f;
        self.qmod = true;
    }

    // ---- cycles machine ----

    /// Aligne le T-state d'échantillonnage de /WAIT (à `off` T-states du début
    /// du cycle) sur la phase 1 du Gate Array.
    #[inline]
    fn align(&mut self, off: u64) {
        if self.cpc_waits {
            let s = (self.t + off) & 3;
            self.t += (5 - s) & 3;
        }
    }

    #[inline]
    fn inc_r(&mut self) {
        self.r = (self.r & 0x80) | (self.r.wrapping_add(1) & 0x7F);
    }

    #[inline]
    fn fetch_op<B: Bus>(&mut self, bus: &mut B) -> u8 {
        self.align(1);
        let op = bus.m1_read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        self.t += 4;
        self.inc_r();
        op
    }

    #[inline]
    fn rd<B: Bus>(&mut self, bus: &mut B, addr: u16) -> u8 {
        self.align(1);
        let v = bus.mem_read(addr);
        self.t += 3;
        v
    }

    #[inline]
    fn wr<B: Bus>(&mut self, bus: &mut B, addr: u16, v: u8) {
        self.align(1);
        bus.mem_write(addr, v);
        self.t += 3;
    }

    #[inline]
    fn ior<B: Bus>(&mut self, bus: &mut B, port: u16) -> u8 {
        self.align(2);
        let v = bus.io_read(port, self.t + 2);
        self.t += 4;
        v
    }

    #[inline]
    fn iow<B: Bus>(&mut self, bus: &mut B, port: u16, v: u8) {
        self.align(2);
        bus.io_write(port, v, self.t + 2);
        self.t += 4;
    }

    #[inline]
    fn imm8<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let v = self.rd(bus, self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    #[inline]
    fn imm16<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.imm8(bus);
        let hi = self.imm8(bus);
        u16::from_le_bytes([lo, hi])
    }

    #[inline]
    fn rd16<B: Bus>(&mut self, bus: &mut B, addr: u16) -> u16 {
        let lo = self.rd(bus, addr);
        let hi = self.rd(bus, addr.wrapping_add(1));
        u16::from_le_bytes([lo, hi])
    }

    #[inline]
    fn wr16<B: Bus>(&mut self, bus: &mut B, addr: u16, v: u16) {
        let [lo, hi] = v.to_le_bytes();
        self.wr(bus, addr, lo);
        self.wr(bus, addr.wrapping_add(1), hi);
    }

    #[inline]
    fn push<B: Bus>(&mut self, bus: &mut B, v: u16) {
        let [lo, hi] = v.to_le_bytes();
        self.sp = self.sp.wrapping_sub(1);
        self.wr(bus, self.sp, hi);
        self.sp = self.sp.wrapping_sub(1);
        self.wr(bus, self.sp, lo);
    }

    #[inline]
    fn pop<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = self.rd(bus, self.sp);
        self.sp = self.sp.wrapping_add(1);
        let hi = self.rd(bus, self.sp);
        self.sp = self.sp.wrapping_add(1);
        u16::from_le_bytes([lo, hi])
    }

    // ---- exécution ----

    /// Exécute une instruction (ou accepte une interruption).
    /// Renvoie le nombre de T-states écoulés.
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u32 {
        let t0 = self.t;
        if self.nmi_pending {
            self.nmi_pending = false;
            self.halted = false;
            self.iff1 = false;
            // M1 de 5 T-states dont l'opcode est ignoré.
            self.align(1);
            let _ = bus.m1_read(self.pc);
            self.inc_r();
            self.t += 5;
            self.push(bus, self.pc);
            self.pc = 0x0066;
            self.wz = self.pc;
            self.q = 0;
        } else if self.int_line && self.iff1 && !self.ei_delay {
            self.interrupt(bus);
            self.q = 0;
        } else {
            self.ei_delay = false;
            self.qmod = false;
            if self.halted {
                // HALT : exécute des NOP sans avancer PC.
                self.align(1);
                let _ = bus.m1_read(self.pc);
                self.t += 4;
                self.inc_r();
            } else {
                self.idx = 0;
                let mut op = self.fetch_op(bus);
                loop {
                    match op {
                        0xDD => self.idx = 1,
                        0xFD => self.idx = 2,
                        _ => break,
                    }
                    op = self.fetch_op(bus);
                }
                match op {
                    0xCB => {
                        if self.idx == 0 {
                            self.exec_cb(bus)
                        } else {
                            self.exec_xycb(bus)
                        }
                    }
                    0xED => {
                        self.idx = 0;
                        self.exec_ed(bus)
                    }
                    _ => self.exec_main(bus, op),
                }
            }
            self.q = if self.qmod { self.f } else { 0 };
        }
        (self.t - t0) as u32
    }

    fn interrupt<B: Bus>(&mut self, bus: &mut B) {
        self.halted = false;
        self.iff1 = false;
        self.iff2 = false;
        self.inc_r();
        // Cycle INTA : M1 avec 2 wait states automatiques ; /WAIT échantillonné à T1+3.
        self.align(3);
        let data = bus.int_ack(self.t + 3);
        self.t += 6;
        match self.im {
            2 => {
                self.t += 1;
                self.push(bus, self.pc);
                let v = u16::from_be_bytes([self.i, data]);
                self.pc = self.rd16(bus, v);
            }
            0 => {
                // On ne gère que RST n sur le bus (cas du CPC : 0xFF = RST 38h).
                self.t += 1;
                self.push(bus, self.pc);
                self.pc = (data & 0x38) as u16;
            }
            _ => {
                self.t += 1;
                self.push(bus, self.pc);
                self.pc = 0x0038;
            }
        }
        self.wz = self.pc;
    }

    // ---- registres 8 bits indexés par code r[z] ----

    /// r[n] pour n != 6, H/L remplacés par IXH/IXL si `use_idx`.
    #[inline]
    fn get_r(&self, n: u8, use_idx: bool) -> u8 {
        match n {
            0 => self.b,
            1 => self.c,
            2 => self.d,
            3 => self.e,
            4 => match (use_idx, self.idx) {
                (true, 1) => (self.ix >> 8) as u8,
                (true, 2) => (self.iy >> 8) as u8,
                _ => self.h,
            },
            5 => match (use_idx, self.idx) {
                (true, 1) => self.ix as u8,
                (true, 2) => self.iy as u8,
                _ => self.l,
            },
            _ => self.a,
        }
    }

    #[inline]
    fn set_r(&mut self, n: u8, v: u8, use_idx: bool) {
        match n {
            0 => self.b = v,
            1 => self.c = v,
            2 => self.d = v,
            3 => self.e = v,
            4 => match (use_idx, self.idx) {
                (true, 1) => self.ix = (self.ix & 0x00FF) | ((v as u16) << 8),
                (true, 2) => self.iy = (self.iy & 0x00FF) | ((v as u16) << 8),
                _ => self.h = v,
            },
            5 => match (use_idx, self.idx) {
                (true, 1) => self.ix = (self.ix & 0xFF00) | v as u16,
                (true, 2) => self.iy = (self.iy & 0xFF00) | v as u16,
                _ => self.l = v,
            },
            _ => self.a = v,
        }
    }

    /// Adresse de l'opérande (HL) ou (IX+d) / (IY+d).
    /// `internal` = cycles internes après la lecture du déplacement (5 en général).
    #[inline]
    fn mem_addr<B: Bus>(&mut self, bus: &mut B, internal: u64) -> u16 {
        if self.idx == 0 {
            self.hl()
        } else {
            let d = self.imm8(bus) as i8;
            self.t += internal;
            let a = self.xhl().wrapping_add(d as i16 as u16);
            self.wz = a;
            a
        }
    }

    /// rp[p] : BC, DE, HL/IX/IY, SP.
    #[inline]
    fn get_rp(&self, p: u8) -> u16 {
        match p {
            0 => self.bc(),
            1 => self.de(),
            2 => self.xhl(),
            _ => self.sp,
        }
    }
    #[inline]
    fn set_rp(&mut self, p: u8, v: u16) {
        match p {
            0 => self.set_bc(v),
            1 => self.set_de(v),
            2 => self.set_xhl(v),
            _ => self.sp = v,
        }
    }

    #[inline]
    fn cond(&self, y: u8) -> bool {
        match y {
            0 => self.f & ZF == 0,
            1 => self.f & ZF != 0,
            2 => self.f & CF == 0,
            3 => self.f & CF != 0,
            4 => self.f & PF == 0,
            5 => self.f & PF != 0,
            6 => self.f & SF == 0,
            _ => self.f & SF != 0,
        }
    }

    // ---- ALU ----

    fn add8(&mut self, v: u8, carry: u8) {
        let a = self.a;
        let r16 = a as u16 + v as u16 + carry as u16;
        let r = r16 as u8;
        let mut f = SZP[r as usize] & !PF;
        f |= (a ^ v ^ r) & HF;
        if ((a ^ !v) & (a ^ r)) & 0x80 != 0 {
            f |= PF;
        }
        if r16 > 0xFF {
            f |= CF;
        }
        self.a = r;
        self.fset(f);
    }

    /// Soustraction ; renvoie le résultat et calcule les drapeaux (XY depuis le résultat).
    fn sub8_flags(&mut self, v: u8, carry: u8) -> u8 {
        let a = self.a;
        let r16 = (a as u16).wrapping_sub(v as u16).wrapping_sub(carry as u16);
        let r = r16 as u8;
        let mut f = (SZP[r as usize] & !PF) | NF;
        f |= (a ^ v ^ r) & HF;
        if ((a ^ v) & (a ^ r)) & 0x80 != 0 {
            f |= PF;
        }
        if r16 > 0xFF {
            f |= CF;
        }
        self.fset(f);
        r
    }

    fn alu(&mut self, op: u8, v: u8) {
        match op {
            0 => self.add8(v, 0),
            1 => {
                let c = self.f & CF;
                self.add8(v, c)
            }
            2 => self.a = self.sub8_flags(v, 0),
            3 => {
                let c = self.f & CF;
                self.a = self.sub8_flags(v, c)
            }
            4 => {
                self.a &= v;
                let f = SZP[self.a as usize] | HF;
                self.fset(f);
            }
            5 => {
                self.a ^= v;
                let f = SZP[self.a as usize];
                self.fset(f);
            }
            6 => {
                self.a |= v;
                let f = SZP[self.a as usize];
                self.fset(f);
            }
            _ => {
                // CP : XY proviennent de l'opérande.
                self.sub8_flags(v, 0);
                let f = (self.f & !(XF | YF)) | (v & (XF | YF));
                self.fset(f);
            }
        }
    }

    fn inc8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_add(1);
        let mut f = (self.f & CF) | (SZP[r as usize] & !PF);
        if r & 0x0F == 0 {
            f |= HF;
        }
        if r == 0x80 {
            f |= PF;
        }
        self.fset(f);
        r
    }

    fn dec8(&mut self, v: u8) -> u8 {
        let r = v.wrapping_sub(1);
        let mut f = (self.f & CF) | (SZP[r as usize] & !PF) | NF;
        if r & 0x0F == 0x0F {
            f |= HF;
        }
        if r == 0x7F {
            f |= PF;
        }
        self.fset(f);
        r
    }

    fn add16(&mut self, a: u16, b: u16) -> u16 {
        let r = a as u32 + b as u32;
        let mut f = self.f & (SF | ZF | PF);
        f |= ((r >> 8) as u8) & (XF | YF);
        if (a ^ b ^ r as u16) & 0x1000 != 0 {
            f |= HF;
        }
        if r > 0xFFFF {
            f |= CF;
        }
        self.wz = a.wrapping_add(1);
        self.fset(f);
        r as u16
    }

    fn adc16(&mut self, v: u16) {
        let a = self.hl();
        let c = (self.f & CF) as u32;
        let r = a as u32 + v as u32 + c;
        let r16 = r as u16;
        let mut f = ((r16 >> 8) as u8) & (SF | XF | YF);
        if r16 == 0 {
            f |= ZF;
        }
        if (a ^ v ^ r16) & 0x1000 != 0 {
            f |= HF;
        }
        if ((a ^ !v) & (a ^ r16)) & 0x8000 != 0 {
            f |= PF;
        }
        if r > 0xFFFF {
            f |= CF;
        }
        self.wz = a.wrapping_add(1);
        self.set_hl(r16);
        self.fset(f);
    }

    fn sbc16(&mut self, v: u16) {
        let a = self.hl();
        let c = (self.f & CF) as u32;
        let r = (a as u32).wrapping_sub(v as u32).wrapping_sub(c);
        let r16 = r as u16;
        let mut f = (((r16 >> 8) as u8) & (SF | XF | YF)) | NF;
        if r16 == 0 {
            f |= ZF;
        }
        if (a ^ v ^ r16) & 0x1000 != 0 {
            f |= HF;
        }
        if ((a ^ v) & (a ^ r16)) & 0x8000 != 0 {
            f |= PF;
        }
        if r > 0xFFFF {
            f |= CF;
        }
        self.wz = a.wrapping_add(1);
        self.set_hl(r16);
        self.fset(f);
    }

    /// Rotations/décalages CB : 0 RLC, 1 RRC, 2 RL, 3 RR, 4 SLA, 5 SRA, 6 SLL, 7 SRL.
    fn rot(&mut self, op: u8, v: u8) -> u8 {
        let c = self.f & CF;
        let (r, nc) = match op {
            0 => (v.rotate_left(1), v >> 7),
            1 => (v.rotate_right(1), v & 1),
            2 => ((v << 1) | c, v >> 7),
            3 => ((v >> 1) | (c << 7), v & 1),
            4 => (v << 1, v >> 7),
            5 => ((v >> 1) | (v & 0x80), v & 1),
            6 => ((v << 1) | 1, v >> 7),
            _ => (v >> 1, v & 1),
        };
        self.fset(SZP[r as usize] | nc);
        r
    }

    fn bit(&mut self, n: u8, v: u8, xy_src: u8) {
        let r = v & (1 << n);
        let mut f = (self.f & CF) | HF | (xy_src & (XF | YF));
        if r == 0 {
            f |= ZF | PF;
        }
        if n == 7 && r != 0 {
            f |= SF;
        }
        self.fset(f);
    }

    fn daa(&mut self) {
        let a = self.a;
        let mut corr = 0u8;
        let mut carry = self.f & CF;
        if self.f & HF != 0 || a & 0x0F > 9 {
            corr |= 0x06;
        }
        if carry != 0 || a > 0x99 {
            corr |= 0x60;
            carry = CF;
        }
        let r = if self.f & NF != 0 {
            a.wrapping_sub(corr)
        } else {
            a.wrapping_add(corr)
        };
        let f = (SZP[r as usize]) | (self.f & NF) | carry | ((a ^ r) & HF);
        self.a = r;
        self.fset(f);
    }

    // ---- table principale ----

    fn exec_main<B: Bus>(&mut self, bus: &mut B, op: u8) {
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;
        let p = y >> 1;
        let q = y & 1;
        match x {
            0 => match z {
                0 => match y {
                    0 => {}
                    1 => {
                        let af = self.af();
                        self.set_af(self.af_);
                        self.af_ = af;
                    }
                    2 => {
                        // DJNZ
                        self.t += 1;
                        let d = self.imm8(bus) as i8;
                        self.b = self.b.wrapping_sub(1);
                        if self.b != 0 {
                            self.t += 5;
                            self.pc = self.pc.wrapping_add(d as i16 as u16);
                            self.wz = self.pc;
                        }
                    }
                    3 => {
                        let d = self.imm8(bus) as i8;
                        self.t += 5;
                        self.pc = self.pc.wrapping_add(d as i16 as u16);
                        self.wz = self.pc;
                    }
                    _ => {
                        let d = self.imm8(bus) as i8;
                        if self.cond(y - 4) {
                            self.t += 5;
                            self.pc = self.pc.wrapping_add(d as i16 as u16);
                            self.wz = self.pc;
                        }
                    }
                },
                1 => {
                    if q == 0 {
                        let v = self.imm16(bus);
                        self.set_rp(p, v);
                    } else {
                        self.t += 7;
                        let a = self.xhl();
                        let b = self.get_rp(p);
                        let r = self.add16(a, b);
                        self.set_xhl(r);
                    }
                }
                2 => match (q, p) {
                    (0, 0) => {
                        let a = self.bc();
                        self.wr(bus, a, self.a);
                        self.wz = ((self.a as u16) << 8) | (a.wrapping_add(1) & 0xFF);
                    }
                    (0, 1) => {
                        let a = self.de();
                        self.wr(bus, a, self.a);
                        self.wz = ((self.a as u16) << 8) | (a.wrapping_add(1) & 0xFF);
                    }
                    (0, 2) => {
                        let a = self.imm16(bus);
                        let v = self.xhl();
                        self.wr16(bus, a, v);
                        self.wz = a.wrapping_add(1);
                    }
                    (0, _) => {
                        let a = self.imm16(bus);
                        self.wr(bus, a, self.a);
                        self.wz = ((self.a as u16) << 8) | (a.wrapping_add(1) & 0xFF);
                    }
                    (_, 0) => {
                        let a = self.bc();
                        self.a = self.rd(bus, a);
                        self.wz = a.wrapping_add(1);
                    }
                    (_, 1) => {
                        let a = self.de();
                        self.a = self.rd(bus, a);
                        self.wz = a.wrapping_add(1);
                    }
                    (_, 2) => {
                        let a = self.imm16(bus);
                        let v = self.rd16(bus, a);
                        self.set_xhl(v);
                        self.wz = a.wrapping_add(1);
                    }
                    _ => {
                        let a = self.imm16(bus);
                        self.a = self.rd(bus, a);
                        self.wz = a.wrapping_add(1);
                    }
                },
                3 => {
                    self.t += 2;
                    let v = self.get_rp(p);
                    let v = if q == 0 {
                        v.wrapping_add(1)
                    } else {
                        v.wrapping_sub(1)
                    };
                    self.set_rp(p, v);
                }
                4 | 5 => {
                    if y == 6 {
                        let a = self.mem_addr(bus, 5);
                        let v = self.rd(bus, a);
                        self.t += 1;
                        let r = if z == 4 { self.inc8(v) } else { self.dec8(v) };
                        self.wr(bus, a, r);
                    } else {
                        let v = self.get_r(y, true);
                        let r = if z == 4 { self.inc8(v) } else { self.dec8(v) };
                        self.set_r(y, r, true);
                    }
                }
                6 => {
                    if y == 6 {
                        // LD (HL),n / LD (IX+d),n : n lu avant les cycles internes.
                        let a = if self.idx == 0 {
                            self.hl()
                        } else {
                            let d = self.imm8(bus) as i8;
                            let a = self.xhl().wrapping_add(d as i16 as u16);
                            self.wz = a;
                            a
                        };
                        let n = self.imm8(bus);
                        if self.idx != 0 {
                            self.t += 2;
                        }
                        self.wr(bus, a, n);
                    } else {
                        let n = self.imm8(bus);
                        self.set_r(y, n, true);
                    }
                }
                _ => match y {
                    0 => {
                        self.a = self.a.rotate_left(1);
                        let f = (self.f & (SF | ZF | PF)) | (self.a & (XF | YF | CF));
                        self.fset(f);
                    }
                    1 => {
                        let c = self.a & 1;
                        self.a = self.a.rotate_right(1);
                        let f = (self.f & (SF | ZF | PF)) | (self.a & (XF | YF)) | c;
                        self.fset(f);
                    }
                    2 => {
                        let c = self.a >> 7;
                        self.a = (self.a << 1) | (self.f & CF);
                        let f = (self.f & (SF | ZF | PF)) | (self.a & (XF | YF)) | c;
                        self.fset(f);
                    }
                    3 => {
                        let c = self.a & 1;
                        self.a = (self.a >> 1) | ((self.f & CF) << 7);
                        let f = (self.f & (SF | ZF | PF)) | (self.a & (XF | YF)) | c;
                        self.fset(f);
                    }
                    4 => self.daa(),
                    5 => {
                        self.a = !self.a;
                        let f = (self.f & (SF | ZF | PF | CF)) | HF | NF | (self.a & (XF | YF));
                        self.fset(f);
                    }
                    6 => {
                        // SCF : XY = ((Q ^ F) | A)
                        let xy = ((self.q ^ self.f) | self.a) & (XF | YF);
                        let f = (self.f & (SF | ZF | PF)) | CF | xy;
                        self.fset(f);
                    }
                    _ => {
                        // CCF
                        let xy = ((self.q ^ self.f) | self.a) & (XF | YF);
                        let c = self.f & CF;
                        let f = ((self.f & (SF | ZF | PF)) | xy | (c << 4)) | (c ^ CF);
                        self.fset(f);
                    }
                },
            },
            1 => {
                if y == 6 && z == 6 {
                    self.halted = true;
                } else if y == 6 {
                    let a = self.mem_addr(bus, 5);
                    let v = self.get_r(z, false);
                    self.wr(bus, a, v);
                } else if z == 6 {
                    let a = self.mem_addr(bus, 5);
                    let v = self.rd(bus, a);
                    self.set_r(y, v, false);
                } else {
                    let v = self.get_r(z, true);
                    self.set_r(y, v, true);
                }
            }
            2 => {
                let v = if z == 6 {
                    let a = self.mem_addr(bus, 5);
                    self.rd(bus, a)
                } else {
                    self.get_r(z, true)
                };
                self.alu(y, v);
            }
            _ => match z {
                0 => {
                    self.t += 1;
                    if self.cond(y) {
                        self.pc = self.pop(bus);
                        self.wz = self.pc;
                    }
                }
                1 => {
                    if q == 0 {
                        let v = self.pop(bus);
                        match p {
                            0 => self.set_bc(v),
                            1 => self.set_de(v),
                            2 => self.set_xhl(v),
                            _ => self.set_af(v),
                        }
                    } else {
                        match p {
                            0 => {
                                self.pc = self.pop(bus);
                                self.wz = self.pc;
                            }
                            1 => {
                                let (bc, de, hl) = (self.bc(), self.de(), self.hl());
                                self.set_bc(self.bc_);
                                self.set_de(self.de_);
                                self.set_hl(self.hl_);
                                self.bc_ = bc;
                                self.de_ = de;
                                self.hl_ = hl;
                            }
                            2 => self.pc = self.xhl(),
                            _ => {
                                self.t += 2;
                                self.sp = self.xhl();
                            }
                        }
                    }
                }
                2 => {
                    let a = self.imm16(bus);
                    self.wz = a;
                    if self.cond(y) {
                        self.pc = a;
                    }
                }
                3 => match y {
                    0 => {
                        let a = self.imm16(bus);
                        self.pc = a;
                        self.wz = a;
                    }
                    1 => unreachable!(),
                    2 => {
                        let n = self.imm8(bus);
                        let port = ((self.a as u16) << 8) | n as u16;
                        self.iow(bus, port, self.a);
                        self.wz = ((self.a as u16) << 8) | (n.wrapping_add(1) as u16);
                    }
                    3 => {
                        let n = self.imm8(bus);
                        let port = ((self.a as u16) << 8) | n as u16;
                        self.a = self.ior(bus, port);
                        self.wz = port.wrapping_add(1);
                    }
                    4 => {
                        // EX (SP),HL : 4,3,4,3,5
                        let lo = self.rd(bus, self.sp);
                        let hi = self.rd(bus, self.sp.wrapping_add(1));
                        self.t += 1;
                        let v = self.xhl();
                        let [vl, vh] = v.to_le_bytes();
                        self.wr(bus, self.sp.wrapping_add(1), vh);
                        self.wr(bus, self.sp, vl);
                        self.t += 2;
                        let n = u16::from_le_bytes([lo, hi]);
                        self.set_xhl(n);
                        self.wz = n;
                    }
                    5 => {
                        let de = self.de();
                        self.set_de(self.hl());
                        self.set_hl(de);
                    }
                    6 => {
                        self.iff1 = false;
                        self.iff2 = false;
                    }
                    _ => {
                        self.iff1 = true;
                        self.iff2 = true;
                        self.ei_delay = true;
                    }
                },
                4 => {
                    let a = self.imm16(bus);
                    self.wz = a;
                    if self.cond(y) {
                        self.t += 1;
                        self.push(bus, self.pc);
                        self.pc = a;
                    }
                }
                5 => {
                    if q == 0 {
                        self.t += 1;
                        let v = match p {
                            0 => self.bc(),
                            1 => self.de(),
                            2 => self.xhl(),
                            _ => self.af(),
                        };
                        self.push(bus, v);
                    } else {
                        // p == 0 : CALL nn (les préfixes sont traités dans step)
                        let a = self.imm16(bus);
                        self.wz = a;
                        self.t += 1;
                        self.push(bus, self.pc);
                        self.pc = a;
                    }
                }
                6 => {
                    let n = self.imm8(bus);
                    self.alu(y, n);
                }
                _ => {
                    self.t += 1;
                    self.push(bus, self.pc);
                    self.pc = (y as u16) * 8;
                    self.wz = self.pc;
                }
            },
        }
    }

    // ---- préfixe CB ----

    fn exec_cb<B: Bus>(&mut self, bus: &mut B) {
        let op = self.fetch_op(bus);
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;
        if z == 6 {
            let a = self.hl();
            let v = self.rd(bus, a);
            self.t += 1;
            match x {
                0 => {
                    let r = self.rot(y, v);
                    self.wr(bus, a, r);
                }
                1 => {
                    let wz = (self.wz >> 8) as u8;
                    self.bit(y, v, wz);
                }
                2 => self.wr(bus, a, v & !(1 << y)),
                _ => self.wr(bus, a, v | (1 << y)),
            }
        } else {
            let v = self.get_r(z, false);
            match x {
                0 => {
                    let r = self.rot(y, v);
                    self.set_r(z, r, false);
                }
                1 => self.bit(y, v, v),
                2 => self.set_r(z, v & !(1 << y), false),
                _ => self.set_r(z, v | (1 << y), false),
            }
        }
    }

    /// DDCB / FDCB : d puis opcode (lu comme une donnée, sans incrément de R).
    fn exec_xycb<B: Bus>(&mut self, bus: &mut B) {
        let d = self.imm8(bus) as i8;
        let op = self.imm8(bus);
        self.t += 2;
        let a = self.xhl().wrapping_add(d as i16 as u16);
        self.wz = a;
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;
        let v = self.rd(bus, a);
        self.t += 1;
        let r = match x {
            0 => self.rot(y, v),
            1 => {
                self.bit(y, v, (a >> 8) as u8);
                return;
            }
            2 => v & !(1 << y),
            _ => v | (1 << y),
        };
        self.wr(bus, a, r);
        if z != 6 {
            self.set_r(z, r, false);
        }
    }

    // ---- préfixe ED ----

    fn exec_ed<B: Bus>(&mut self, bus: &mut B) {
        let op = self.fetch_op(bus);
        let x = op >> 6;
        let y = (op >> 3) & 7;
        let z = op & 7;
        let p = y >> 1;
        let q = y & 1;
        match x {
            1 => match z {
                0 => {
                    let port = self.bc();
                    let v = self.ior(bus, port);
                    self.wz = port.wrapping_add(1);
                    let f = SZP[v as usize] | (self.f & CF);
                    self.fset(f);
                    if y != 6 {
                        self.set_r(y, v, false);
                    }
                }
                1 => {
                    let port = self.bc();
                    let v = if y == 6 { 0 } else { self.get_r(y, false) };
                    self.iow(bus, port, v);
                    self.wz = port.wrapping_add(1);
                }
                2 => {
                    self.t += 7;
                    let v = self.get_rp(p);
                    if q == 0 {
                        self.sbc16(v)
                    } else {
                        self.adc16(v)
                    }
                }
                3 => {
                    let a = self.imm16(bus);
                    if q == 0 {
                        let v = self.get_rp(p);
                        self.wr16(bus, a, v);
                    } else {
                        let v = self.rd16(bus, a);
                        self.set_rp(p, v);
                    }
                    self.wz = a.wrapping_add(1);
                }
                4 => {
                    let v = self.a;
                    self.a = 0;
                    self.a = self.sub8_flags(v, 0);
                }
                5 => {
                    // RETN / RETI
                    self.iff1 = self.iff2;
                    self.pc = self.pop(bus);
                    self.wz = self.pc;
                }
                6 => self.im = [0, 0, 1, 2, 0, 0, 1, 2][y as usize],
                _ => match y {
                    0 => {
                        self.t += 1;
                        self.i = self.a;
                    }
                    1 => {
                        self.t += 1;
                        self.r = self.a;
                    }
                    2 | 3 => {
                        self.t += 1;
                        self.a = if y == 2 { self.i } else { self.r };
                        let mut f = (self.f & CF) | (SZP[self.a as usize] & !PF);
                        if self.iff2 {
                            f |= PF;
                        }
                        self.fset(f);
                    }
                    4 => {
                        // RRD
                        let a = self.hl();
                        let m = self.rd(bus, a);
                        self.t += 4;
                        let nm = (self.a << 4) | (m >> 4);
                        self.a = (self.a & 0xF0) | (m & 0x0F);
                        self.wr(bus, a, nm);
                        self.wz = a.wrapping_add(1);
                        let f = SZP[self.a as usize] | (self.f & CF);
                        self.fset(f);
                    }
                    5 => {
                        // RLD
                        let a = self.hl();
                        let m = self.rd(bus, a);
                        self.t += 4;
                        let nm = (m << 4) | (self.a & 0x0F);
                        self.a = (self.a & 0xF0) | (m >> 4);
                        self.wr(bus, a, nm);
                        self.wz = a.wrapping_add(1);
                        let f = SZP[self.a as usize] | (self.f & CF);
                        self.fset(f);
                    }
                    _ => {}
                },
            },
            2 if y >= 4 && z <= 3 => self.block(bus, y, z),
            _ => {} // NOP de 8 T-states
        }
    }

    fn block<B: Bus>(&mut self, bus: &mut B, y: u8, z: u8) {
        let dec = y & 1 != 0;
        let repeat = y >= 6;
        let step = |v: u16| if dec { v.wrapping_sub(1) } else { v.wrapping_add(1) };
        match z {
            0 => {
                // LDI/LDD/LDIR/LDDR : 4,4,3,5
                let v = self.rd(bus, self.hl());
                self.wr(bus, self.de(), v);
                self.t += 2;
                self.set_hl(step(self.hl()));
                self.set_de(step(self.de()));
                let bc = self.bc().wrapping_sub(1);
                self.set_bc(bc);
                let n = v.wrapping_add(self.a);
                let mut f = (self.f & (SF | ZF | CF)) | (n & XF) | ((n << 4) & YF);
                if bc != 0 {
                    f |= PF;
                }
                if repeat && bc != 0 {
                    self.t += 5;
                    self.pc = self.pc.wrapping_sub(2);
                    self.wz = self.pc.wrapping_add(1);
                    f = (f & !(XF | YF)) | (((self.pc >> 8) as u8) & (XF | YF));
                }
                self.fset(f);
            }
            1 => {
                // CPI/CPD/CPIR/CPDR : 4,4,3,5
                let v = self.rd(bus, self.hl());
                self.t += 5;
                let r = self.a.wrapping_sub(v);
                let h = (self.a ^ v ^ r) & HF;
                let n = r.wrapping_sub(if h != 0 { 1 } else { 0 });
                let mut f = (self.f & CF) | (SZP[r as usize] & (SF | ZF)) | h | NF;
                f |= (n & XF) | ((n << 4) & YF);
                self.set_hl(step(self.hl()));
                let bc = self.bc().wrapping_sub(1);
                self.set_bc(bc);
                if bc != 0 {
                    f |= PF;
                }
                self.wz = step(self.wz);
                if repeat && bc != 0 && r != 0 {
                    self.t += 5;
                    self.pc = self.pc.wrapping_sub(2);
                    self.wz = self.pc.wrapping_add(1);
                    f = (f & !(XF | YF)) | (((self.pc >> 8) as u8) & (XF | YF));
                }
                self.fset(f);
            }
            2 => {
                // INI/IND/INIR/INDR : 4,5,4,3
                self.t += 1;
                let port = self.bc();
                let v = self.ior(bus, port);
                self.wz = step(port);
                self.b = self.b.wrapping_sub(1);
                self.wr(bus, self.hl(), v);
                self.set_hl(step(self.hl()));
                let c2 = if dec {
                    self.c.wrapping_sub(1)
                } else {
                    self.c.wrapping_add(1)
                };
                let k = v as u16 + c2 as u16;
                self.io_block_flags(v, k, repeat);
            }
            _ => {
                // OUTI/OUTD/OTIR/OTDR : 4,5,3,4
                self.t += 1;
                let v = self.rd(bus, self.hl());
                self.b = self.b.wrapping_sub(1);
                let port = self.bc();
                self.iow(bus, port, v);
                self.wz = step(port);
                self.set_hl(step(self.hl()));
                let k = v as u16 + self.l as u16;
                self.io_block_flags(v, k, repeat);
            }
        }
    }

    fn io_block_flags(&mut self, v: u8, k: u16, repeat: bool) {
        let b = self.b;
        let mut f = SZP[b as usize] & !PF;
        if v & 0x80 != 0 {
            f |= NF;
        }
        if k > 0xFF {
            f |= HF | CF;
        }
        let mut p = parity((k as u8 & 7) ^ b);
        if repeat && b != 0 {
            self.t += 5;
            self.pc = self.pc.wrapping_sub(2);
            self.wz = self.pc.wrapping_add(1);
            f = (f & !(XF | YF | HF)) | (((self.pc >> 8) as u8) & (XF | YF));
            if k > 0xFF {
                if v & 0x80 != 0 {
                    p ^= !parity(b.wrapping_sub(1) & 7);
                    if b & 0x0F == 0 {
                        f |= HF;
                    }
                } else {
                    p ^= !parity(b.wrapping_add(1) & 7);
                    if b & 0x0F == 0x0F {
                        f |= HF;
                    }
                }
            } else {
                p ^= !parity(b & 7);
            }
        }
        if p {
            f |= PF;
        }
        self.fset(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;

    struct Ram(Vec<u8>);
    impl Bus for Ram {
        fn mem_read(&mut self, a: u16) -> u8 {
            self.0[a as usize]
        }
        fn mem_write(&mut self, a: u16, v: u8) {
            self.0[a as usize] = v;
        }
        fn io_read(&mut self, _p: u16, _t: u64) -> u8 {
            0xFF
        }
        fn io_write(&mut self, _p: u16, _v: u8, _t: u64) {}
    }

    /// Durée en NOP CPC (µs) d'une instruction, avec les wait states du Gate Array.
    fn nops(code: &[u8], setup: impl Fn(&mut Z80)) -> u64 {
        let mut bus = Ram(vec![0; 0x10000]);
        bus.0[0x100..0x100 + code.len()].copy_from_slice(code);
        let mut cpu = Z80::new();
        cpu.cpc_waits = true;
        cpu.pc = 0x100;
        cpu.sp = 0x8000;
        cpu.set_hl(0x4000);
        cpu.ix = 0x4000;
        cpu.set_bc(0x0002);
        setup(&mut cpu);
        cpu.step(&mut bus);
        cpu.t.div_ceil(4)
    }

    /// Vérifie : CD-Z80-009, CD-Z80-010 (SP-TIM-002)
    #[test]
    fn cpc_instruction_timings() {
        let none = |_: &mut Z80| {};
        let zf = |c: &mut Z80| c.f = ZF;
        let nz = |c: &mut Z80| c.f = 0;
        // (code, NOP attendus) — tables de timing CPC
        let table: &[(&[u8], u64)] = &[
            (&[0x00], 1),                   // NOP
            (&[0x78], 1),                   // LD A,B
            (&[0x3E, 0], 2),                // LD A,n
            (&[0x7E], 2),                   // LD A,(HL)
            (&[0x36, 0], 3),                // LD (HL),n
            (&[0x3A, 0, 0], 4),             // LD A,(nn)
            (&[0x32, 0, 0], 4),             // LD (nn),A
            (&[0x2A, 0, 0], 5),             // LD HL,(nn)
            (&[0x22, 0, 0], 5),             // LD (nn),HL
            (&[0x01, 0, 0], 3),             // LD BC,nn
            (&[0xF9], 2),                   // LD SP,HL
            (&[0xC5], 4),                   // PUSH BC
            (&[0xC1], 3),                   // POP BC
            (&[0xE3], 6),                   // EX (SP),HL
            (&[0xDD, 0xE3], 7),             // EX (SP),IX
            (&[0x03], 2),                   // INC BC
            (&[0x09], 3),                   // ADD HL,BC
            (&[0xED, 0x4A], 4),             // ADC HL,BC
            (&[0xC3, 0, 0], 3),             // JP nn
            (&[0x18, 0], 3),                // JR e
            (&[0xC9], 3),                   // RET
            (&[0xCD, 0, 0], 5),             // CALL nn
            (&[0xFF], 4),                   // RST 38
            (&[0xD3, 0], 3),                // OUT (n),A
            (&[0xDB, 0], 3),                // IN A,(n)
            (&[0xED, 0x79], 4),             // OUT (C),A
            (&[0xED, 0x78], 4),             // IN A,(C)
            (&[0xED, 0xA0], 5),             // LDI
            (&[0xED, 0xA3], 5),             // OUTI
            (&[0xED, 0xA2], 5),             // INI
            (&[0xED, 0xB0], 6),             // LDIR (répétition)
            (&[0xDD, 0x7E, 0], 5),          // LD A,(IX+d)
            (&[0xDD, 0x36, 0, 0], 6),       // LD (IX+d),n
            (&[0x34], 3),                   // INC (HL)
            (&[0xDD, 0x34, 0], 6),          // INC (IX+d)
            (&[0xCB, 0x46], 3),             // BIT 0,(HL)
            (&[0xCB, 0xC6], 4),             // SET 0,(HL)
            (&[0xDD, 0xCB, 0, 0xC6], 7),    // SET 0,(IX+d)
            (&[0xDD, 0xCB, 0, 0x46], 6),    // BIT 0,(IX+d)
            (&[0xEB], 1),                   // EX DE,HL
            (&[0xED, 0x44], 2),             // NEG
            (&[0xED, 0x56], 2),             // IM 1
            (&[0xED, 0x6F], 5),             // RLD
            (&[0xED, 0x57], 3),             // LD A,I
            (&[0xED, 0x4D], 4),             // RETI
        ];
        for (code, want) in table {
            assert_eq!(nops(code, none), *want, "opcode {:02X?}", code);
        }
        // Instructions conditionnelles
        assert_eq!(nops(&[0x20, 0], zf), 2, "JR NZ non pris");
        assert_eq!(nops(&[0x20, 0], nz), 3, "JR NZ pris");
        assert_eq!(nops(&[0x10, 0], none), 4, "DJNZ pris");
        assert_eq!(nops(&[0x10, 0], |c| c.b = 1), 3, "DJNZ non pris");
        assert_eq!(nops(&[0xC0], zf), 2, "RET NZ non pris");
        assert_eq!(nops(&[0xC0], nz), 4, "RET NZ pris");
        assert_eq!(nops(&[0xC4, 0, 0], zf), 3, "CALL NZ non pris");
        assert_eq!(nops(&[0xC4, 0, 0], nz), 5, "CALL NZ pris");
    }

    /// Vérifie : CD-Z80-006, CD-Z80-008, CD-Z80-010 (INTA)
    #[test]
    fn interrupt_im1_and_ei_delay() {
        let mut bus = Ram(vec![0; 0x10000]);
        // EI ; NOP ; NOP
        bus.0[0..3].copy_from_slice(&[0xFB, 0x00, 0x00]);
        let mut cpu = Z80::new();
        cpu.cpc_waits = true;
        cpu.im = 1;
        cpu.sp = 0x8000;
        cpu.int_line = true;
        cpu.step(&mut bus); // EI
        cpu.step(&mut bus); // NOP : interruption retardée d'une instruction
        assert_eq!(cpu.pc, 2);
        let t0 = cpu.t;
        cpu.step(&mut bus); // interruption acceptée
        assert_eq!(cpu.pc, 0x38);
        assert_eq!(cpu.sp, 0x7FFE);
        assert!(!cpu.iff1);
        assert_eq!((cpu.t - t0).div_ceil(4), 5, "IM1 = 5 NOP sur CPC");
    }

    /// Vérifie : CD-Z80-007
    #[test]
    fn halt_waits_for_interrupt() {
        let mut bus = Ram(vec![0; 0x10000]);
        bus.0[0] = 0x76;
        let mut cpu = Z80::new();
        cpu.im = 1;
        cpu.iff1 = true;
        cpu.sp = 0x8000;
        cpu.step(&mut bus);
        assert!(cpu.halted);
        cpu.step(&mut bus);
        assert_eq!(cpu.pc, 1);
        cpu.int_line = true;
        cpu.step(&mut bus);
        assert!(!cpu.halted);
        assert_eq!(cpu.pc, 0x38);
        assert_eq!(bus.0[0x7FFE], 1); // adresse de retour après HALT
    }
}

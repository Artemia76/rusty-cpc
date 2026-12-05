//! PSG AY-3-8912 et matrice clavier (conception : docs/cycle-en-v/04-conception/ppi-psg.md).

use alloc::vec::Vec;

/// Masques des registres R0-R15. CD-PSG-001.
const MASKS: [u8; 16] = [
    0xFF, 0x0F, 0xFF, 0x0F, 0xFF, 0x0F, 0x1F, 0xFF, 0x1F, 0x1F, 0x1F, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF,
];

/// Volumes logarithmiques de l'AY (16 niveaux). CD-PSG-006.
const VOLUMES: [f32; 16] = [
    0.0, 0.0137, 0.0205, 0.0291, 0.0423, 0.0618, 0.0847, 0.1369, 0.1691, 0.2647, 0.3527, 0.4499,
    0.5704, 0.6873, 0.8482, 1.0,
];

/// Fréquence des tics internes (horloge 1 MHz / 8).
pub const TICK_HZ: u32 = 125_000;

/// Matrice clavier 10 × 8, active à 0. CD-PSG-008.
#[derive(Clone, Debug)]
pub struct KeyboardMatrix(pub [u8; 10]);

impl Default for KeyboardMatrix {
    fn default() -> Self {
        KeyboardMatrix([0xFF; 10])
    }
}

impl KeyboardMatrix {
    pub fn set(&mut self, line: u8, bit: u8, pressed: bool) {
        if let Some(l) = self.0.get_mut(line as usize) {
            if pressed {
                *l &= !(1 << bit);
            } else {
                *l |= 1 << bit;
            }
        }
    }

    pub fn line(&self, line: u8) -> u8 {
        self.0.get(line as usize).copied().unwrap_or(0xFF)
    }
}

#[derive(Clone, Debug)]
pub struct Psg {
    pub regs: [u8; 16],
    sel: u8,
    prescaler: u8,
    tone_cnt: [u16; 3],
    tone_out: [bool; 3],
    noise_half: bool,
    noise_cnt: u8,
    lfsr: u32,
    noise_out: bool,
    env_cnt: u32,
    env_pos: u8,
    env_attack: bool,
    env_holding: bool,
    env_vol: u8,
    // rééchantillonnage
    sample_rate: u32,
    frac: u32,
    acc: [f32; 2],
    acc_n: u32,
    pub samples: Vec<[i16; 2]>,
    // entrée de diaphonie (son de la cassette du 464), CD-PSG-009
    xt_in: f32,
    xt_prev: f32,
    xt_out: f32,
}

/// Passe-haut ≈ 20 Hz à 125 kHz (liaison C311 avant le volume). CD-PSG-009.
const XT_HP: f32 = 0.999;
/// Niveau de la diaphonie par rapport à une voie à plein volume. CD-PSG-009.
const XT_GAIN: f32 = 0.12;

impl Psg {
    pub fn new(sample_rate: u32) -> Self {
        Psg {
            regs: [0; 16],
            sel: 0,
            prescaler: 0,
            tone_cnt: [0; 3],
            tone_out: [false; 3],
            noise_half: false,
            noise_cnt: 0,
            lfsr: 1,
            noise_out: false,
            env_cnt: 0,
            env_pos: 0,
            env_attack: false,
            env_holding: true,
            env_vol: 0,
            sample_rate,
            frac: 0,
            acc: [0.0; 2],
            acc_n: 0,
            samples: Vec::new(),
            xt_in: 0.0,
            xt_prev: 0.0,
            xt_out: 0.0,
        }
    }

    pub fn select(&mut self, r: u8) {
        self.sel = r;
    }

    /// Registre sélectionné (snapshots).
    pub fn selected(&self) -> u8 {
        self.sel
    }

    /// Écriture du registre sélectionné. CD-PSG-001, CD-PSG-005.
    pub fn write(&mut self, v: u8) {
        let r = self.sel as usize;
        if r >= 16 {
            return;
        }
        self.regs[r] = v & MASKS[r];
        if r == 13 {
            self.env_pos = 0;
            self.env_cnt = 0;
            self.env_attack = v & 4 != 0;
            self.env_holding = false;
            self.env_vol = if self.env_attack { 0 } else { 15 };
        }
    }

    /// Lecture du registre sélectionné ; R14 = ligne clavier. CD-PSG-002.
    pub fn read(&self, keyboard_line: u8) -> u8 {
        match self.sel {
            14 => {
                if self.regs[7] & 0x40 == 0 {
                    keyboard_line
                } else {
                    self.regs[14] & keyboard_line
                }
            }
            r if r < 16 => self.regs[r as usize],
            _ => 0xFF,
        }
    }

    pub fn envelope_volume(&self) -> u8 {
        self.env_vol
    }

    /// Avance de 1 µs (horloge 1 MHz).
    pub fn tick_us(&mut self) {
        self.prescaler += 1;
        if self.prescaler == 8 {
            self.prescaler = 0;
            self.tick();
        }
    }

    /// Un tic à 125 kHz. CD-PSG-003 à 007.
    pub fn tick(&mut self) {
        for ch in 0..3 {
            let period = (((self.regs[ch * 2 + 1] as u16) << 8) | self.regs[ch * 2] as u16).max(1);
            self.tone_cnt[ch] += 1;
            if self.tone_cnt[ch] >= period {
                self.tone_cnt[ch] = 0;
                self.tone_out[ch] = !self.tone_out[ch];
            }
        }
        self.noise_half = !self.noise_half;
        if self.noise_half {
            self.noise_cnt += 1;
            if self.noise_cnt >= (self.regs[6] & 0x1F).max(1) {
                self.noise_cnt = 0;
                let bit = (self.lfsr ^ (self.lfsr >> 3)) & 1;
                self.lfsr = (self.lfsr >> 1) | (bit << 16);
                self.noise_out = self.lfsr & 1 != 0;
            }
        }
        if !self.env_holding {
            self.env_cnt += 1;
            let ep = (((self.regs[12] as u32) << 8) | self.regs[11] as u32).max(1);
            if self.env_cnt >= ep * 2 {
                self.env_cnt = 0;
                self.env_step();
            }
        }
        self.mix();
    }

    fn env_step(&mut self) {
        let shape = self.regs[13];
        self.env_pos += 1;
        if self.env_pos < 16 {
            self.env_vol = if self.env_attack {
                self.env_pos
            } else {
                15 - self.env_pos
            };
            return;
        }
        let cont = shape & 8 != 0;
        let alt = shape & 2 != 0;
        let hold = shape & 1 != 0;
        if !cont {
            self.env_holding = true;
            self.env_vol = 0;
        } else if hold {
            self.env_holding = true;
            let end_high = self.env_attack != alt;
            self.env_vol = if end_high { 15 } else { 0 };
        } else {
            if alt {
                self.env_attack = !self.env_attack;
            }
            self.env_pos = 0;
            self.env_vol = if self.env_attack { 0 } else { 15 };
        }
    }

    /// Niveau (0..1) de la voie `ch`. CD-PSG-006.
    pub fn channel_level(&self, ch: usize) -> f32 {
        let mixer = self.regs[7];
        let tone_off = mixer & (1 << ch) != 0;
        let noise_off = mixer & (8 << ch) != 0;
        let on = (self.tone_out[ch] || tone_off) && (self.noise_out || noise_off);
        if !on {
            return 0.0;
        }
        let amp = self.regs[8 + ch];
        let v = if amp & 0x10 != 0 { self.env_vol } else { amp & 0x0F };
        VOLUMES[v as usize]
    }

    /// Entrée de diaphonie : niveau 0/1 du signal cassette. CD-PSG-009.
    pub fn crosstalk(&mut self, level: bool) {
        self.xt_in = level as u8 as f32;
    }

    /// Mixage stéréo ABC, diaphonie, et rééchantillonnage. CD-PSG-007, CD-PSG-009.
    fn mix(&mut self) {
        let a = self.channel_level(0);
        let b = self.channel_level(1);
        let c = self.channel_level(2);
        self.xt_out = XT_HP * (self.xt_out + self.xt_in - self.xt_prev);
        self.xt_prev = self.xt_in;
        let xt = self.xt_out * XT_GAIN;
        self.acc[0] += a + b * 0.5 + xt;
        self.acc[1] += c + b * 0.5 + xt;
        self.acc_n += 1;
        self.frac += self.sample_rate;
        if self.frac >= TICK_HZ {
            self.frac -= TICK_HZ;
            let n = self.acc_n.max(1) as f32;
            let scale = 32767.0 / 1.5 * 0.8;
            let l = (self.acc[0] / n * scale) as i16;
            let r = (self.acc[1] / n * scale) as i16;
            self.samples.push([l, r]);
            self.acc = [0.0; 2];
            self.acc_n = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(p: &mut Psg, r: u8, v: u8) {
        p.select(r);
        p.write(v);
    }

    /// Vérifie : CD-PSG-001
    #[test]
    fn register_masks() {
        let mut p = Psg::new(44_100);
        for r in 0..16u8 {
            set(&mut p, r, 0xFF);
        }
        assert_eq!(p.regs[1], 0x0F);
        assert_eq!(p.regs[6], 0x1F);
        assert_eq!(p.regs[8], 0x1F);
        assert_eq!(p.regs[13], 0x0F);
        assert_eq!(p.regs[7], 0xFF);
    }

    /// Vérifie : CD-PSG-002, CD-PSG-008
    #[test]
    fn keyboard_read_via_port_a() {
        let mut kb = KeyboardMatrix::default();
        kb.set(8, 2, true); // Esc
        let mut p = Psg::new(44_100);
        p.select(14);
        assert_eq!(p.read(kb.line(8)), 0xFB);
        assert_eq!(p.read(kb.line(0)), 0xFF);
        kb.set(8, 2, false);
        assert_eq!(p.read(kb.line(8)), 0xFF);
        assert_eq!(kb.line(12), 0xFF, "ligne inexistante");
    }

    /// Vérifie : CD-PSG-003
    #[test]
    fn tone_period() {
        let mut p = Psg::new(44_100);
        set(&mut p, 0, 10);
        let mut toggles = 0;
        let mut prev = p.tone_out[0];
        for _ in 0..1000 {
            p.tick();
            if p.tone_out[0] != prev {
                toggles += 1;
                prev = p.tone_out[0];
            }
        }
        assert_eq!(toggles, 100);
        // tick_us : 8 µs par tic
        let mut p = Psg::new(44_100);
        set(&mut p, 0, 1);
        for _ in 0..8 {
            p.tick_us();
        }
        assert!(p.tone_out[0]);
    }

    /// Vérifie : CD-PSG-004
    #[test]
    fn noise_lfsr_runs() {
        let mut p = Psg::new(44_100);
        let mut ones = 0;
        for _ in 0..10_000 {
            p.tick();
            if p.noise_out {
                ones += 1;
            }
        }
        assert!(ones > 2_000 && ones < 8_000, "bruit déséquilibré : {ones}");
    }

    fn env_trace(shape: u8, steps: usize) -> alloc::vec::Vec<u8> {
        let mut p = Psg::new(44_100);
        set(&mut p, 11, 1);
        set(&mut p, 13, shape);
        let mut v = alloc::vec![p.envelope_volume()];
        for _ in 0..steps {
            p.tick();
            p.tick(); // EP = 1 : un pas tous les 2 tics
            v.push(p.envelope_volume());
        }
        v
    }

    /// Vérifie : CD-PSG-005
    #[test]
    fn envelope_shapes() {
        let t = env_trace(0, 20); // \___
        assert_eq!(&t[..3], &[15, 14, 13]);
        assert_eq!(t[15], 0);
        assert_eq!(t[20], 0);
        let t = env_trace(4, 20); // /___
        assert_eq!(t[15], 15);
        assert_eq!(t[16], 0);
        let t = env_trace(8, 20); // \\\\ (dents de scie)
        assert_eq!((t[15], t[16], t[17]), (0, 15, 14));
        let t = env_trace(10, 20); // \/\/ (triangle)
        assert_eq!((t[15], t[16], t[17]), (0, 0, 1));
        let t = env_trace(11, 20); // \¯¯¯
        assert_eq!((t[15], t[16], t[20]), (0, 15, 15));
        let t = env_trace(13, 20); // /¯¯¯
        assert_eq!((t[15], t[16], t[20]), (15, 15, 15));
        let t = env_trace(14, 20); // /\/\
        assert_eq!((t[15], t[16], t[17]), (15, 15, 14));
    }

    /// Vérifie : CD-PSG-006
    #[test]
    fn mixer_and_volume() {
        let mut p = Psg::new(44_100);
        set(&mut p, 7, 0x3F); // tout coupé : la voie est un niveau continu
        set(&mut p, 8, 15);
        assert_eq!(p.channel_level(0), 1.0);
        set(&mut p, 8, 0);
        assert_eq!(p.channel_level(0), 0.0);
        set(&mut p, 8, 0x10); // volume de l'enveloppe
        set(&mut p, 13, 0); // décroissance : démarre à 15
        assert_eq!(p.channel_level(0), 1.0);
        set(&mut p, 7, 0x3E); // son A actif, sortie à 0 au départ
        set(&mut p, 8, 15);
        assert_eq!(p.channel_level(0), 0.0);
    }

    /// Vérifie : CD-PSG-007
    #[test]
    fn sample_output_rate() {
        let mut p = Psg::new(44_100);
        set(&mut p, 7, 0x3F);
        set(&mut p, 8, 15);
        for _ in 0..1_000_000 {
            p.tick_us();
        }
        let n = p.samples.len() as i32;
        assert!((n - 44_100).abs() <= 1, "{n} échantillons pour 1 s");
        let [l, r] = p.samples[100];
        assert!(l > 15_000 && r == 0, "A à gauche seulement : {l} {r}");
    }

    fn peak(p: &mut Psg) -> i32 {
        core::mem::take(&mut p.samples).iter().map(|s| (s[0] as i32).abs().max((s[1] as i32).abs())).max().unwrap_or(0)
    }

    /// Vérifie : CD-PSG-009
    #[test]
    fn crosstalk_input() {
        let mut p = Psg::new(44_100);
        p.regs[7] = 0x3F; // voies muettes
        // 1 kHz carré : entendu, faiblement
        for us in 0..100_000u32 {
            p.crosstalk((us / 500) % 2 == 1);
            p.tick_us();
        }
        let loud = peak(&mut p);
        assert!(loud > 1_000 && loud < 6_000, "niveau {loud}");
        // entrée constante : le passe-haut ramène au silence
        for _ in 0..500_000 {
            p.crosstalk(true);
            p.tick_us();
        }
        peak(&mut p); // transitoire du dernier front
        for _ in 0..100_000 {
            p.crosstalk(true);
            p.tick_us();
        }
        assert!(peak(&mut p) < 50);
    }
}

//! INT-021 : boucle de session du Pi sur une plate-forme factice (AR-HCO + AR-PI).

use hypervisor::session::{Action, Session};
use hypervisor::vfs::MemFs;
use platform_api::{Audio, Clock, FileSystem, Input, InputEvent, Platform, Video};
use rusty_cpc_pi::run::{run_loop, Pace};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

struct V {
    buf: Vec<u32>,
    presented: u64,
}
impl Video for V {
    fn size(&self) -> (usize, usize) {
        (768, 560)
    }
    fn back_buffer(&mut self) -> &mut [u32] {
        &mut self.buf
    }
    fn present(&mut self) {
        self.presented += 1;
    }
}

/// Son toujours à la réserve visée : jamais en manque.
struct A;
impl Audio for A {
    fn sample_rate(&self) -> u32 {
        48_000
    }
    fn push(&mut self, f: &[[i16; 2]]) -> usize {
        f.len()
    }
    fn queued(&self) -> usize {
        48_000 * 60 / 1000
    }
}

struct I(VecDeque<InputEvent>);
impl Input for I {
    fn poll(&mut self) -> Option<InputEvent> {
        self.0.pop_front()
    }
}

struct C;
impl Clock for C {
    fn micros(&self) -> u64 {
        0
    }
    fn sleep_until(&mut self, _: u64) {}
}

struct P {
    v: V,
    a: A,
    i: I,
    c: C,
    fss: Vec<Box<dyn FileSystem>>,
}
impl Platform for P {
    type V = V;
    type A = A;
    type I = I;
    type C = C;
    fn video(&mut self) -> &mut V {
        &mut self.v
    }
    fn audio(&mut self) -> &mut A {
        &mut self.a
    }
    fn input(&mut self) -> &mut I {
        &mut self.i
    }
    fn clock(&mut self) -> &mut C {
        &mut self.c
    }
    fn filesystems(&mut self) -> &mut Vec<Box<dyn FileSystem>> {
        &mut self.fss
    }
    fn reboot(&mut self) -> ! {
        panic!("redémarrage direct inattendu")
    }
    fn power_menu(&self) -> bool {
        true
    }
}

fn platform() -> P {
    // ROM OS + BASIC de 32 Ko qui boucle sur place (`JR $`)
    let mut rom = vec![0u8; 0x8000];
    rom[..2].copy_from_slice(&[0x18, 0xFE]);
    let fs = MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom).with("/rusty-cpc/roms/amsdos.rom", &[0; 0x4000]);
    P { v: V { buf: vec![0; 768 * 560], presented: 0 }, a: A, i: I(VecDeque::new()), c: C, fss: vec![Box::new(fs)] }
}

const F12: u8 = 0x45;
const UP: u8 = 0x52;
const DOWN: u8 = 0x51;
const ENTER: u8 = 0x28;

/// Vérifie : INT-021 (CD-PI-007, CD-PI-011, CD-API-006)
#[test]
fn int_021_pi_loop_and_power_menu() {
    let mut p = platform();
    let cfg = Session::load_config(&mut p);
    let mut s = Session::new(&mut p, cfg).expect("session");

    // chaque trame est présentée
    assert_eq!(run_loop(&mut s, &mut p, Pace::None, Some(10)), Action::Continue);
    assert_eq!(p.v.presented, 10);

    // cadence à l'horloge : 10 trames durent au moins 9 × 19,968 ms
    let t = Instant::now();
    run_loop(&mut s, &mut p, Pace::Clock, Some(10));
    assert!(t.elapsed() >= Duration::from_micros(9 * 19_968), "{:?}", t.elapsed());

    // F12, Systeme (haut depuis l'accueil), puis Redemarrer : Langue des menus, Sauver, Raccourcis, Eteindre, Redemarrer
    for k in [F12, UP, ENTER, DOWN, DOWN, DOWN, DOWN, ENTER] {
        p.i.0.push_back(InputEvent::KeyDown(k));
        p.i.0.push_back(InputEvent::KeyUp(k));
    }
    assert_eq!(run_loop(&mut s, &mut p, Pace::None, Some(50)), Action::Reboot);

    // le menu est resté ouvert sur Redemarrer : l'entrée du dessus éteint
    for k in [UP, ENTER] {
        p.i.0.push_back(InputEvent::KeyDown(k));
        p.i.0.push_back(InputEvent::KeyUp(k));
    }
    assert_eq!(run_loop(&mut s, &mut p, Pace::None, Some(50)), Action::Quit);
}

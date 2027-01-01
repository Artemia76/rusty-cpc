//! Couche ÉMULATEUR : Amstrad CPC 464/664/6128/464+/6128+.
#![no_std]
extern crate alloc;

pub mod asic;
pub mod crtc;
pub mod debug;
pub mod fdc;
pub mod gate_array;
pub mod keys;
pub mod machine;
pub mod memory;
pub mod monitor;
pub mod multiface;
pub mod ppi;
pub mod psg;
pub mod tape;
pub mod z80;

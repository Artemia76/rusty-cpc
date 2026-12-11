//! Frontal Raspberry Pi de Rusty CPC (AR-PI) : Linux sans bureau, DRM/KMS, ALSA, evdev.
//! Conception : docs/cycle-en-v/04-conception/pi-linux.md (CD-PI).
//!
//! Les modules `scale`, `keys` et `run` sont purs et testés partout ; les pilotes (`linux`) ne se
//! compilent que sous Linux.

pub mod dither;
pub mod fwlog;
pub mod keys;
pub mod run;
pub mod scale;
pub mod screen;

#[cfg(target_os = "linux")]
pub mod linux;

//! Plate-forme Linux du Pi : DRM/KMS, ALSA, evdev (AR-PI).

pub mod audio;
pub mod input;
pub mod video;

use audio::PiAudio;
use input::EvdevInput;
use platform_api::{Clock, FileSystem, Pixel, Platform, Video};
use std::time::{Duration, Instant};
use video::{DrmVideo, SRC_H, SRC_W};

/// Vidéo DRM, ou en mémoire pour les essais sans écran (`--frames`).
pub enum PiVideo {
    Drm(Box<DrmVideo>),
    Memory(Vec<Pixel>),
}

impl PiVideo {
    pub fn memory() -> PiVideo {
        PiVideo::Memory(vec![0; SRC_W * SRC_H])
    }
}

impl Video for PiVideo {
    fn size(&self) -> (usize, usize) {
        (SRC_W, SRC_H)
    }
    fn back_buffer(&mut self) -> &mut [Pixel] {
        match self {
            PiVideo::Drm(v) => v.back_buffer(),
            PiVideo::Memory(b) => b,
        }
    }
    fn present(&mut self) {
        if let PiVideo::Drm(v) = self {
            v.present();
        }
    }
}

/// Horloge monotone (`CLOCK_MONOTONIC`).
pub struct PiClock(pub Instant);
impl Clock for PiClock {
    fn micros(&self) -> u64 {
        self.0.elapsed().as_micros() as u64
    }
    fn sleep_until(&mut self, micros: u64) {
        let now = self.micros();
        if micros > now {
            std::thread::sleep(Duration::from_micros(micros - now));
        }
    }
}

pub struct Pi {
    pub video: PiVideo,
    pub audio: PiAudio,
    pub input: EvdevInput,
    pub clock: PiClock,
    pub fss: Vec<Box<dyn FileSystem>>,
}

impl Platform for Pi {
    type V = PiVideo;
    type A = PiAudio;
    type I = EvdevInput;
    type C = PiClock;
    fn video(&mut self) -> &mut PiVideo {
        &mut self.video
    }
    fn audio(&mut self) -> &mut PiAudio {
        &mut self.audio
    }
    fn input(&mut self) -> &mut EvdevInput {
        &mut self.input
    }
    fn clock(&mut self) -> &mut PiClock {
        &mut self.clock
    }
    fn filesystems(&mut self) -> &mut Vec<Box<dyn FileSystem>> {
        &mut self.fss
    }
    fn reboot(&mut self) -> ! {
        std::process::exit(crate::run::exit_code(hypervisor::session::Action::Reboot))
    }
    /// CD-API-006 : Éteindre et Redémarrer.
    fn power_menu(&self) -> bool {
        true
    }
    /// CD-API-007 : toujours en plein écran.
    fn fullscreen_only(&self) -> bool {
        true
    }
}

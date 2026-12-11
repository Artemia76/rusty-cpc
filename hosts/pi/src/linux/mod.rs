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

/// CD-PIS-010 : journal du firmware (`/proc/device-tree/chosen/log` : adresse et taille, en
/// grand-boutiste), lu dans la mémoire du VideoCore par `/dev/mem`.
pub fn firmware_log() -> Result<Vec<(u32, String)>, String> {
    use std::os::fd::AsRawFd;
    let dt = std::fs::read("/proc/device-tree/chosen/log").map_err(|e| format!("arbre : {e}"))?;
    let be = |i: usize| dt.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let (start, size) = (be(0).ok_or("arbre court")? & 0x3fff_ffff, be(4).ok_or("arbre court")?);
    let mem = std::fs::File::open("/dev/mem").map_err(|e| format!("/dev/mem : {e}"))?;
    let base = start & !0xfff;
    let len = (start - base + size) as usize;
    // SAFETY : projection en lecture seule d'une zone réservée au VideoCore, libérée plus bas
    let p = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_SHARED, mem.as_raw_fd(), base as libc::off_t) };
    if p == libc::MAP_FAILED {
        return Err(format!("mmap : {}", std::io::Error::last_os_error()));
    }
    // lecture par mots alignés : la mémoire du VideoCore n'accepte pas les accès quelconques
    let read = |addr: u32, n: usize| -> Option<Vec<u8>> {
        let off = (addr & 0x3fff_ffff).checked_sub(base)? as usize;
        if off + n > len {
            return None;
        }
        let first = off & !3;
        let words = (off + n - first).div_ceil(4);
        let mut bytes = Vec::with_capacity(words * 4);
        for k in 0..words {
            // SAFETY : dans la projection (first + 4k + 4 <= len, len multiple de 4 au pire arrondi par la page)
            let w = unsafe { std::ptr::read_volatile((p as *const u8).add(first + 4 * k) as *const u32) };
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        Some(bytes[off - first..off - first + n].to_vec())
    };
    let out = crate::fwlog::messages(&read, start);
    // SAFETY : projection faite ci-dessus, plus utilisée
    unsafe { libc::munmap(p, len) };
    out
}

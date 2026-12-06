//! Son ALSA (CD-PI-006).

use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};
use platform_api::Audio;

/// Fréquence demandée : celle de l'HDMI.
const RATE: u32 = 48_000;
/// Tampon de la carte, en trames (≈ 170 ms à 48 kHz) ; la session y garde 60 ms (CD-SES-009).
const BUFFER: i64 = 8192;
const PERIOD: i64 = 1024;
const EAGAIN: i32 = 11;

/// Sortie ALSA, ou sortie muette si aucune carte son ne s'ouvre.
pub enum PiAudio {
    Alsa { pcm: PCM, rate: u32 },
    /// Sans carte son : file constante à la réserve visée, pour que la session n'émule pas en rafale.
    Silent,
}

fn open_alsa(device: &str) -> alsa::Result<(PCM, u32)> {
    let pcm = PCM::new(device, Direction::Playback, true)?;
    let rate;
    {
        let hw = HwParams::any(&pcm)?;
        hw.set_channels(2)?;
        hw.set_rate(RATE, ValueOr::Nearest).or_else(|_| hw.set_rate_near(RATE, ValueOr::Nearest).map(|_| ()))?;
        hw.set_format(Format::s16())?;
        hw.set_access(Access::RWInterleaved)?;
        hw.set_buffer_size_near(BUFFER)?;
        hw.set_period_size_near(PERIOD, ValueOr::Nearest)?;
        pcm.hw_params(&hw)?;
        rate = pcm.hw_params_current()?.get_rate()?;
    }
    {
        // démarrage dès la première période écrite
        let sw = pcm.sw_params_current()?;
        sw.set_start_threshold(PERIOD)?;
        pcm.sw_params(&sw)?;
    }
    Ok((pcm, rate))
}

impl PiAudio {
    pub fn open(device: &str) -> (PiAudio, Option<String>) {
        match open_alsa(device) {
            Ok((pcm, rate)) => (PiAudio::Alsa { pcm, rate }, None),
            Err(e) => (PiAudio::Silent, Some(format!("son indisponible ({device} : {e})"))),
        }
    }
}

impl Audio for PiAudio {
    fn sample_rate(&self) -> u32 {
        match self {
            PiAudio::Alsa { rate, .. } => *rate,
            PiAudio::Silent => RATE,
        }
    }

    fn push(&mut self, frames: &[[i16; 2]]) -> usize {
        let PiAudio::Alsa { pcm, .. } = self else { return frames.len() };
        // SAFETY : [[i16; 2]] et [i16] ont la même représentation
        let flat = unsafe { std::slice::from_raw_parts(frames.as_ptr() as *const i16, frames.len() * 2) };
        let Ok(io) = pcm.io_i16() else { return 0 };
        for _ in 0..2 {
            match io.writei(flat) {
                Ok(n) => return n,
                Err(e) if e.errno() == EAGAIN => return 0,
                // sous-régime (EPIPE) ou suspension : relance puis nouvel essai
                Err(_) => {
                    let _ = pcm.prepare();
                }
            }
        }
        0
    }

    fn queued(&self) -> usize {
        match self {
            PiAudio::Alsa { pcm, .. } => pcm.delay().map_or(0, |d| d.max(0) as usize),
            PiAudio::Silent => (RATE as usize) * 60 / 1000,
        }
    }
}

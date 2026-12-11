//! Son ALSA (CD-PI-006).

use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};
use crate::dither::Dither;
use platform_api::Audio;

/// Fréquence demandée : celle de l'HDMI.
const RATE: u32 = 48_000;
/// Tampon de la carte, en trames (≈ 170 ms à 48 kHz) ; la session y garde 60 ms (CD-SES-009).
const BUFFER: i64 = 8192;
const PERIOD: i64 = 1024;
const EAGAIN: i32 = 11;

/// Sortie ALSA, ou sortie muette si aucune carte son ne s'ouvre.
pub enum PiAudio {
    Alsa { pcm: PCM, rate: u32, stats: Stats, dither: Dither },
    /// Sans carte son : file constante à la réserve visée, pour que la session n'émule pas en rafale.
    Silent,
}

/// Compteurs du son, écrits dans le journal à la fin (diagnostic sur le Pi).
#[derive(Default)]
pub struct Stats {
    /// Appels de `push` et trames proposées.
    calls: u64,
    offered: u64,
    /// Plus grande file lue par `queued` (trames).
    max_queued: std::cell::Cell<usize>,
    /// Trames acceptées par la carte.
    written: u64,
    /// Écritures refusées (file pleine).
    full: u64,
    /// Erreurs d'écriture et dernière erreur.
    errors: u64,
    last_error: Option<String>,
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
            Ok((pcm, rate)) => (PiAudio::Alsa { pcm, rate, stats: Stats::default(), dither: Dither::default() }, None),
            Err(e) => (PiAudio::Silent, Some(format!("son indisponible ({device} : {e})"))),
        }
    }
}

impl PiAudio {
    /// Chaîne ALSA ouverte (plug, iec958, hw…) et réglages obtenus.
    pub fn setup(&self) -> String {
        let PiAudio::Alsa { pcm, .. } = self else { return "son : muet".into() };
        let mut out = match alsa::Output::buffer_open() {
            Ok(o) => o,
            Err(e) => return format!("son : {e}"),
        };
        match pcm.dump(&mut out) {
            Ok(()) => format!("son :\n{out}"),
            Err(e) => format!("son : {e}"),
        }
    }

    /// Bilan : trames écrites, file pleine, erreurs, état de la carte.
    pub fn report(&self) -> String {
        let PiAudio::Alsa { pcm, stats, .. } = self else { return "son : muet".into() };
        format!(
            "son : {} appels, {} trames proposées, {} écrites, file maximale {}, {} fois file pleine, {} erreurs{}, état {:?}",
            stats.calls,
            stats.offered,
            stats.written,
            stats.max_queued.get(),
            stats.full,
            stats.errors,
            stats.last_error.as_ref().map_or(String::new(), |e| format!(" (dernière : {e})")),
            pcm.state()
        )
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
        let PiAudio::Alsa { pcm, stats, dither, .. } = self else { return frames.len() };
        stats.calls += 1;
        stats.offered += frames.len() as u64;
        // CD-PI-006 : jamais de silence numérique parfait
        let noisy = dither.apply(frames);
        let flat = noisy.as_slice();
        let io = match pcm.io_i16() {
            Ok(io) => io,
            Err(e) => {
                stats.errors += 1;
                stats.last_error = Some(e.to_string());
                return 0;
            }
        };
        for _ in 0..2 {
            match io.writei(flat) {
                Ok(n) => {
                    stats.written += n as u64;
                    return n;
                }
                Err(e) if e.errno() == EAGAIN => {
                    stats.full += 1;
                    return 0;
                }
                // sous-régime (EPIPE) ou suspension : relance puis nouvel essai
                Err(e) => {
                    stats.errors += 1;
                    stats.last_error = Some(e.to_string());
                    let _ = pcm.prepare();
                }
            }
        }
        0
    }

    fn queued(&self) -> usize {
        match self {
            PiAudio::Alsa { pcm, stats, .. } => {
                let q = pcm.delay().map_or(0, |d| d.max(0) as usize);
                stats.max_queued.set(stats.max_queued.get().max(q));
                q
            }
            PiAudio::Silent => (RATE as usize) * 60 / 1000,
        }
    }
}

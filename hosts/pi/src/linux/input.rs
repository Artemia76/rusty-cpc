//! Claviers et manettes evdev (CD-PI-008 à CD-PI-010).

use crate::keys::{evdev_to_hid, pad_state, PadInput, BTN_SOUTH, BTN_TRIGGER};
use evdev::{Device, EventSummary, KeyCode};
use platform_api::{Input, InputEvent};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Contrôle de `/dev/input` toutes les N lectures (une par trame) : branchement à chaud. Le
/// dossier n'est relu que si son contenu a changé (date de modification).
const RESCAN: u32 = 50;
const ENODEV: i32 = 19;

struct Dev {
    path: PathBuf,
    dev: Device,
    /// Manette : numéro et état.
    pad: Option<(u8, u16)>,
    /// Course des axes (min, max), par code d'axe.
    abs: Vec<(i32, i32)>,
}

pub struct EvdevInput {
    dir: PathBuf,
    devs: Vec<Dev>,
    queue: VecDeque<InputEvent>,
    /// Lecture des périphériques à faire au prochain `poll` (une fois par trame).
    refill: bool,
    reads: u32,
    /// Périphériques ni clavier ni manette (CEC, prises HDMI…), pas rouverts à chaque contrôle.
    ignored: Vec<PathBuf>,
    /// Date de modification de `/dev/input` au dernier balayage.
    stamp: Option<std::time::SystemTime>,
}

impl EvdevInput {
    pub fn new(dir: &Path) -> EvdevInput {
        let mut i = EvdevInput { dir: dir.to_path_buf(), devs: Vec::new(), queue: VecDeque::new(), refill: true, reads: 0, ignored: Vec::new(), stamp: None };
        i.scan();
        i
    }

    /// Nombre de claviers et de manettes ouverts.
    pub fn counts(&self) -> (usize, usize) {
        let pads = self.devs.iter().filter(|d| d.pad.is_some()).count();
        (self.devs.len() - pads, pads)
    }

    /// Ouvre les nouveaux claviers et manettes. CD-PI-008.
    fn scan(&mut self) {
        let stamp = std::fs::metadata(&self.dir).and_then(|m| m.modified()).ok();
        if stamp.is_some() && stamp == self.stamp {
            return;
        }
        // contenu changé : un nœud peut avoir été réutilisé par un autre périphérique
        self.stamp = stamp;
        self.ignored.clear();
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return };
        let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event"))).collect();
        paths.sort();
        for path in paths {
            if self.devs.iter().any(|d| d.path == path) || self.ignored.contains(&path) {
                continue;
            }
            let Ok(mut dev) = Device::open(&path) else { continue };
            let keys = dev.supported_keys();
            let keyboard = keys.is_some_and(|k| k.contains(KeyCode::KEY_A));
            let pad = keys.is_some_and(|k| k.contains(KeyCode(BTN_SOUTH)) || k.contains(KeyCode(BTN_TRIGGER)));
            if !keyboard && !pad {
                self.ignored.push(path);
                continue;
            }
            if dev.set_nonblocking(true).is_err() {
                continue;
            }
            // exclusivité : la console ne reçoit plus les frappes
            let _ = dev.grab();
            let pad = (pad && !keyboard).then(|| {
                let n = self.devs.iter().filter(|d| d.pad.is_some()).count().min(1) as u8;
                (n, 0u16)
            });
            let abs = dev.get_abs_state().map(|a| a.iter().map(|i| (i.minimum, i.maximum)).collect()).unwrap_or_default();
            self.devs.push(Dev { path, dev, pad, abs });
        }
    }

    /// Lit tous les événements en attente.
    fn fill(&mut self) {
        self.reads += 1;
        if self.reads.is_multiple_of(RESCAN) {
            self.scan();
        }
        let queue = &mut self.queue;
        self.devs.retain_mut(|d| {
            let events = match d.dev.fetch_events() {
                Ok(ev) => ev.collect::<Vec<_>>(),
                Err(e) if e.raw_os_error() == Some(ENODEV) => return false,
                Err(_) => return true,
            };
            for ev in events {
                match (ev.destructure(), d.pad.as_mut()) {
                    (EventSummary::Key(_, code, value), Some((n, state))) => {
                        if value != 2 {
                            let s = pad_state(*state, PadInput::Button { code: code.0, pressed: value != 0 });
                            if s != *state {
                                *state = s;
                                queue.push_back(InputEvent::Joystick { pad: *n, state: s });
                            }
                        }
                    }
                    (EventSummary::Key(_, code, value), None) => {
                        // 2 : répétition automatique, ignorée
                        if let (Some(h), 0 | 1) = (evdev_to_hid(code.0), value) {
                            queue.push_back(if value == 1 { InputEvent::KeyDown(h) } else { InputEvent::KeyUp(h) });
                        }
                    }
                    (EventSummary::AbsoluteAxis(_, code, value), Some((n, state))) => {
                        let (min, max) = d.abs.get(code.0 as usize).copied().unwrap_or((-1, 1));
                        let s = pad_state(*state, PadInput::Axis { code: code.0, value, min, max });
                        if s != *state {
                            *state = s;
                            queue.push_back(InputEvent::Joystick { pad: *n, state: s });
                        }
                    }
                    _ => {}
                }
            }
            true
        });
    }
}

impl Input for EvdevInput {
    fn poll(&mut self) -> Option<InputEvent> {
        if self.refill {
            self.refill = false;
            self.fill();
        }
        let ev = self.queue.pop_front();
        if ev.is_none() {
            self.refill = true;
        }
        ev
    }
}

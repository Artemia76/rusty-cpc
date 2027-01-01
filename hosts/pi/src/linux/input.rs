//! Claviers et manettes evdev (CD-PI-008 à CD-PI-010).

use crate::keys::{evdev_axis, evdev_role, evdev_to_hid, BTN_SOUTH, BTN_TRIGGER};
use host_common::pad::{pad_state, PadInput, Slots};
use evdev::{Device, EventSummary, KeyCode};
use platform_api::{Input, InputEvent};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Instant, SystemTime};

/// Contrôle de `/dev/input` toutes les 200 ms, dans un fil à part : ouvrir un périphérique peut
/// prendre des centaines de millisecondes (constaté : 230 à 330 ms au branchement du clavier),
/// ce qui viderait la file du son et ferait sauter l'image. Le dossier n'est relu que si son
/// contenu a changé (date de modification).
const RESCAN: std::time::Duration = std::time::Duration::from_millis(200);
const ENODEV: i32 = 19;

/// Manette : joystick attribué (aucun au-delà de deux manettes), état et nom.
struct Pad {
    slot: Option<u8>,
    state: u16,
    name: String,
}

struct Dev {
    path: PathBuf,
    dev: Device,
    pad: Option<Pad>,
    /// Course des axes (min, max), par code d'axe.
    abs: Vec<(i32, i32)>,
}

/// Périphérique ouvert par le fil de balayage, prêt à être lu.
struct Opened {
    path: PathBuf,
    dev: Device,
    pad: bool,
    name: String,
    abs: Vec<(i32, i32)>,
}

pub struct EvdevInput {
    devs: Vec<Dev>,
    /// Événements et leur instant à l'horloge de la plate-forme (CD-PI-012).
    queue: VecDeque<(InputEvent, u64)>,
    /// Origine de `PiClock`.
    origin: Instant,
    /// Lecture des périphériques à faire au prochain `poll` (une fois par trame).
    refill: bool,
    /// Périphériques ouverts par le fil de balayage.
    opened: Receiver<Opened>,
    /// Périphériques refermés (débranchés), à rouvrir s'ils reviennent.
    closed: Sender<PathBuf>,
    /// Joysticks 0 et 1 du CPC. CD-PAD-003.
    slots: Slots<PathBuf>,
}

/// Fil de balayage : ouvre les nouveaux claviers et manettes. CD-PI-008.
fn watch(dir: PathBuf, opened: Sender<Opened>, closed: Receiver<PathBuf>) {
    let mut known: Vec<PathBuf> = Vec::new();
    // ni clavier ni manette (CEC, prises HDMI…) : pas rouverts entre deux changements
    let mut ignored: Vec<PathBuf> = Vec::new();
    let mut stamp = None;
    loop {
        for p in closed.try_iter() {
            known.retain(|k| *k != p);
            stamp = None;
        }
        let now = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        if now.is_none() || now != stamp {
            // contenu changé : un nœud peut avoir été réutilisé par un autre périphérique
            stamp = now;
            ignored.clear();
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event"))).collect();
                paths.sort();
                for path in paths {
                    if known.contains(&path) || ignored.contains(&path) {
                        continue;
                    }
                    let Ok(mut dev) = Device::open(&path) else { continue };
                    let keys = dev.supported_keys();
                    let keyboard = keys.is_some_and(|k| k.contains(KeyCode::KEY_A));
                    let pad = keys.is_some_and(|k| k.contains(KeyCode(BTN_SOUTH)) || k.contains(KeyCode(BTN_TRIGGER)));
                    if !keyboard && !pad {
                        ignored.push(path);
                        continue;
                    }
                    if dev.set_nonblocking(true).is_err() {
                        continue;
                    }
                    // exclusivité : la console ne reçoit plus les frappes
                    let _ = dev.grab();
                    let abs = dev.get_abs_state().map(|a| a.iter().map(|i| (i.minimum, i.maximum)).collect()).unwrap_or_default();
                    let name = dev.name().unwrap_or("manette").to_string();
                    known.push(path.clone());
                    if opened.send(Opened { path, dev, pad: pad && !keyboard, name, abs }).is_err() {
                        return;
                    }
                }
            }
        }
        std::thread::sleep(RESCAN);
    }
}

/// Date d'un événement du noyau (heure civile) à l'horloge de la plate-forme, où il est `now_us`
/// quand il est `now`. Seul son âge compte : une remise à l'heure du Pi (sans pile, il la prend sur
/// le réseau) ne fausse que les événements de cet instant, ramenés au début de la trame ou à
/// maintenant. CD-PI-012.
fn event_micros(now_us: u64, now: SystemTime, at: SystemTime) -> u64 {
    let age = now.duration_since(at).map_or(0, |d| d.as_micros() as u64);
    now_us.saturating_sub(age)
}

impl EvdevInput {
    pub fn new(dir: &Path, origin: Instant) -> EvdevInput {
        let (tx_open, opened) = channel();
        let (closed, rx_closed) = channel();
        let dir = dir.to_path_buf();
        std::thread::Builder::new().name("entrees".into()).spawn(move || watch(dir, tx_open, rx_closed)).expect("fil des entrées");
        EvdevInput { devs: Vec::new(), queue: VecDeque::new(), origin, refill: true, opened, closed, slots: Slots::default() }
    }

    /// Nombre de claviers et de manettes ouverts.
    pub fn counts(&self) -> (usize, usize) {
        let pads = self.devs.iter().filter(|d| d.pad.is_some()).count();
        (self.devs.len() - pads, pads)
    }

    /// Reçoit les périphériques ouverts par le fil de balayage ; une manette sans joystick (la
    /// troisième) en reprend un dès qu'il se libère. CD-PAD-003.
    fn adopt(&mut self) {
        while let Ok(o) = self.opened.try_recv() {
            let pad = o.pad.then_some(Pad { slot: None, state: 0, name: o.name });
            self.devs.push(Dev { path: o.path, dev: o.dev, pad, abs: o.abs });
        }
        for d in &mut self.devs {
            if let Some(p) = d.pad.as_mut().filter(|p| p.slot.is_none()) {
                p.slot = self.slots.attach(d.path.clone());
            }
        }
    }

    /// Lit tous les événements en attente.
    fn fill(&mut self) {
        self.adopt();
        let origin = self.origin;
        let queue = &mut self.queue;
        let closed = &self.closed;
        let slots = &mut self.slots;
        self.devs.retain_mut(|d| {
            let events = match d.dev.fetch_events() {
                Ok(ev) => ev.collect::<Vec<_>>(),
                Err(e) if e.raw_os_error() == Some(ENODEV) => {
                    let _ = closed.send(d.path.clone());
                    // manette débranchée : joystick libéré, rien ne reste appuyé
                    if let Some(n) = slots.detach(&d.path) {
                        queue.push_back((InputEvent::Joystick { pad: n, state: 0 }, origin.elapsed().as_micros() as u64));
                    }
                    return false;
                }
                Err(_) => return true,
            };
            let (now_us, now) = (origin.elapsed().as_micros() as u64, SystemTime::now());
            for ev in events {
                let at = event_micros(now_us, now, ev.timestamp());
                match (ev.destructure(), d.pad.as_mut()) {
                    (EventSummary::Key(_, code, value), Some(p)) => {
                        // 2 : répétition automatique, ignorée
                        if let (Some(role), Some(n), 0 | 1) = (evdev_role(code.0), p.slot, value) {
                            let s = pad_state(p.state, PadInput::Button { role, pressed: value == 1 });
                            if s != p.state {
                                p.state = s;
                                queue.push_back((InputEvent::Joystick { pad: n, state: s }, at));
                            }
                        }
                    }
                    (EventSummary::Key(_, code, value), None) => {
                        // 2 : répétition automatique, ignorée
                        if let (Some(h), 0 | 1) = (evdev_to_hid(code.0), value) {
                            queue.push_back((if value == 1 { InputEvent::KeyDown(h) } else { InputEvent::KeyUp(h) }, at));
                        }
                    }
                    (EventSummary::AbsoluteAxis(_, code, value), Some(p)) => {
                        if let (Some(vertical), Some(n)) = (evdev_axis(code.0), p.slot) {
                            let (min, max) = d.abs.get(code.0 as usize).copied().unwrap_or((-1, 1));
                            let s = pad_state(p.state, PadInput::Axis { vertical, value, min, max });
                            if s != p.state {
                                p.state = s;
                                queue.push_back((InputEvent::Joystick { pad: n, state: s }, at));
                            }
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
        self.poll_timed().map(|(e, _)| e)
    }

    /// CD-PI-012 : événement daté par le noyau.
    fn poll_timed(&mut self) -> Option<(InputEvent, Option<u64>)> {
        if self.refill {
            self.refill = false;
            self.fill();
        }
        let ev = self.queue.pop_front();
        if ev.is_none() {
            self.refill = true;
        }
        ev.map(|(e, t)| (e, Some(t)))
    }

    /// CD-API-008 : nom de la manette de chaque joystick.
    fn pad_names(&self) -> [Option<String>; 2] {
        let mut names = [None, None];
        for p in self.devs.iter().filter_map(|d| d.pad.as_ref()) {
            if let Some(n) = p.slot {
                names[n as usize] = Some(p.name.clone());
            }
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Vérifie : CD-PI-012
    #[test]
    fn event_dates() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
        assert_eq!(event_micros(5_000_000, now, now - Duration::from_micros(7_250)), 4_992_750);
        assert_eq!(event_micros(5_000_000, now, now), 5_000_000);
        // horloge remise à l'heure entre l'événement et sa lecture
        assert_eq!(event_micros(5_000_000, now, now + Duration::from_secs(60)), 5_000_000);
        assert_eq!(event_micros(5_000_000, now, SystemTime::UNIX_EPOCH), 0);
    }
}

//! Plate-forme factice pour les tests de l'hyperviseur : entrées scriptées, fichiers en mémoire
//! ou dossier `media/` réel.
#![allow(dead_code)]

use hypervisor::session::{Action, Session};
use platform_api::{Audio, Clock, DebugServer, DirEntry, FileSystem, FsError, Input, InputEvent, Platform, Video};
use std::collections::VecDeque;
use std::path::PathBuf;

pub const W: usize = 768;
pub const H: usize = 560;
pub const F12: u8 = 0x45;
pub const UP: u8 = 0x52;
pub const DOWN: u8 = 0x51;
pub const PAGE_UP: u8 = 0x4B;
pub const PAGE_DOWN: u8 = 0x4E;
pub const ENTER: u8 = 0x28;
pub const ESC: u8 = 0x29;

pub struct FakeVideo {
    pub buf: Vec<u32>,
    pub presented: u64,
    /// Demandes `set_display` reçues.
    pub display: Vec<(u8, bool)>,
}
impl Video for FakeVideo {
    fn size(&self) -> (usize, usize) {
        (W, H)
    }
    fn back_buffer(&mut self) -> &mut [u32] {
        &mut self.buf
    }
    fn present(&mut self) {
        self.presented += 1;
    }
    fn set_display(&mut self, scale: u8, fullscreen: bool) {
        self.display.push((scale, fullscreen));
    }
}

#[derive(Default)]
pub struct FakeAudio {
    pub pushed: usize,
    /// Amplitude maximale reçue (gauche).
    pub peak: i32,
    /// File simulée (échantillons en attente) ; `None` : file toujours vide.
    pub queue: Option<usize>,
}
impl Audio for FakeAudio {
    fn sample_rate(&self) -> u32 {
        44_100
    }
    fn push(&mut self, frames: &[[i16; 2]]) -> usize {
        self.pushed += frames.len();
        if let Some(q) = self.queue.as_mut() {
            *q += frames.len();
        }
        self.peak = frames.iter().map(|f| (f[0] as i32).abs()).fold(self.peak, i32::max);
        frames.len()
    }
    fn queued(&self) -> usize {
        self.queue.unwrap_or(0)
    }
}

#[derive(Default)]
/// File d'événements, disposition et langue de l'hôte, noms des manettes, événements datés (CD-API-012).
pub struct FakeInput(
    pub VecDeque<InputEvent>,
    pub Option<&'static str>,
    pub [Option<String>; 2],
    pub Option<&'static str>,
    pub VecDeque<(InputEvent, u64)>,
);
impl Input for FakeInput {
    fn poll(&mut self) -> Option<InputEvent> {
        self.0.pop_front()
    }
    /// Événements datés (5e champ), puis les autres.
    fn poll_timed(&mut self) -> Option<(InputEvent, Option<u64>)> {
        self.4.pop_front().map(|(e, t)| (e, Some(t))).or_else(|| self.poll().map(|e| (e, None)))
    }
    fn host_layout(&self) -> Option<&'static str> {
        self.1
    }
    fn pad_names(&self) -> [Option<String>; 2] {
        self.2.clone()
    }
    fn host_language(&self) -> Option<&'static str> {
        self.3
    }
}

#[derive(Default)]
pub struct FakeClock(u64);
impl Clock for FakeClock {
    fn micros(&self) -> u64 {
        self.0
    }
    fn sleep_until(&mut self, us: u64) {
        self.0 = us;
    }
}

/// Fichier `rel` de `media/`, ou pour `roms/` et `cartridges/`, la ROM système incluse du même
/// nom (`assets/roms/`).
pub fn repo_file(rel: &str) -> Option<Vec<u8>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read(root.join("media").join(rel)).ok().or_else(|| {
        let name = rel.strip_prefix("roms/").or_else(|| rel.strip_prefix("cartridges/"))?;
        std::fs::read(root.join("assets/roms").join(name)).ok()
    })
}

/// Le dossier `media/` du dépôt monté comme `sd:/rusty-cpc/` (comme le frontal PC), complété
/// des ROMs système incluses.
pub struct MediaFs(pub PathBuf);
impl MediaFs {
    pub fn repo() -> Self {
        MediaFs(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../media"))
    }
    fn host(&self, path: &str) -> Result<PathBuf, FsError> {
        let rest = path.strip_prefix("/rusty-cpc").ok_or(FsError::NotFound)?;
        Ok(self.0.join(rest.trim_start_matches('/')))
    }
}
impl FileSystem for MediaFs {
    fn scheme(&self) -> &str {
        "sd"
    }
    fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError> {
        let rd = std::fs::read_dir(self.host(path)?).map_err(|_| FsError::NotFound)?;
        Ok(rd
            .flatten()
            .map(|e| DirEntry {
                name: e.file_name().to_string_lossy().into(),
                is_dir: e.path().is_dir(),
                size: e.metadata().map(|m| m.len()).unwrap_or(0),
            })
            .collect())
    }
    fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError> {
        let rel = path.strip_prefix("/rusty-cpc/").ok_or(FsError::NotFound)?;
        repo_file(rel).ok_or(FsError::NotFound)
    }
    fn write(&mut self, _path: &str, _data: &[u8]) -> Result<(), FsError> {
        Err(FsError::Unsupported) // les tests ne modifient jamais media/
    }
}

pub struct FakePlatform {
    pub video: FakeVideo,
    pub audio: FakeAudio,
    pub input: FakeInput,
    pub clock: FakeClock,
    pub fss: Vec<Box<dyn FileSystem>>,
    /// Dossier des médias montré, et réussite de son ouverture (`None` : comme le Pi).
    pub media: Option<(String, bool)>,
    /// Ouvertures du dossier des médias demandées.
    pub opened: u32,
    /// Serveur GDB (sans réseau), et port déjà pris.
    pub debug: DebugServer,
    pub busy_port: u16,
}

impl FakePlatform {
    pub fn new(fs: Box<dyn FileSystem>) -> Self {
        FakePlatform {
            video: FakeVideo { buf: vec![0; W * H], presented: 0, display: Vec::new() },
            audio: FakeAudio::default(),
            // menus en français par défaut, comme les messages attendus
            input: FakeInput(VecDeque::new(), None, Default::default(), Some("fr"), VecDeque::new()),
            clock: FakeClock::default(),
            fss: vec![fs],
            media: None,
            opened: 0,
            debug: DebugServer::Unavailable,
            busy_port: 0,
        }
    }

    pub fn keys(&mut self, hids: &[u8]) {
        for &k in hids {
            self.input.0.push_back(InputEvent::KeyDown(k));
            self.input.0.push_back(InputEvent::KeyUp(k));
        }
    }

    pub fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        self.fss[0].read(path).ok()
    }
}

impl Platform for FakePlatform {
    type V = FakeVideo;
    type A = FakeAudio;
    type I = FakeInput;
    type C = FakeClock;
    fn video(&mut self) -> &mut FakeVideo {
        &mut self.video
    }
    fn audio(&mut self) -> &mut FakeAudio {
        &mut self.audio
    }
    fn input(&mut self) -> &mut FakeInput {
        &mut self.input
    }
    fn clock(&mut self) -> &mut FakeClock {
        &mut self.clock
    }
    fn filesystems(&mut self) -> &mut Vec<Box<dyn FileSystem>> {
        &mut self.fss
    }
    fn reboot(&mut self) -> ! {
        panic!("redémarrage demandé")
    }
    fn media_folder(&self) -> Option<String> {
        self.media.as_ref().map(|m| m.0.clone())
    }
    fn open_media_folder(&mut self) -> bool {
        self.opened += 1;
        self.media.as_ref().is_some_and(|m| m.1)
    }
    fn debug_server(&self) -> DebugServer {
        self.debug
    }
    fn set_debug_server(&mut self, port: Option<u16>) -> bool {
        if port == Some(self.busy_port) {
            return false;
        }
        self.debug = port.map_or(DebugServer::Off, DebugServer::On);
        true
    }
}

/// `n` trames ; panique si la session demande à quitter.
pub fn frames(s: &mut Session, p: &mut FakePlatform, n: usize) {
    for _ in 0..n {
        assert_eq!(s.frame(p), Action::Continue);
    }
}

/// Une touche de l'hôte : 3 trames appuyée, 3 relâchée (avec SHIFT de l'hôte si demandé).
pub fn host_key(s: &mut Session, p: &mut FakePlatform, hid: u8, shift: bool) {
    const LSHIFT: u8 = 0xE1;
    if shift {
        p.input.0.push_back(InputEvent::KeyDown(LSHIFT));
    }
    p.input.0.push_back(InputEvent::KeyDown(hid));
    frames(s, p, 3);
    p.input.0.push_back(InputEvent::KeyUp(hid));
    if shift {
        p.input.0.push_back(InputEvent::KeyUp(LSHIFT));
    }
    frames(s, p, 3);
}

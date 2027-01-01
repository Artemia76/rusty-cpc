//! Contrat entre les couches de Rusty CPC.
//!
//! - Les frontaux PC (`hosts/desktop`) et Pi (`hosts/pi`) implémentent [`Platform`].
//! - L'hyperviseur et l'émulateur ne dépendent que de ces traits : ils sont
//!   donc testables sur PC sans matériel.
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

/// Format de pixel du framebuffer de sortie (32 bits, 0x00RRGGBB).
pub type Pixel = u32;

/// Surface vidéo fournie par la plate-forme.
pub trait Video {
    /// Dimensions (largeur, hauteur) en pixels de la surface de rendu.
    fn size(&self) -> (usize, usize);
    /// Tampon arrière dans lequel dessiner (stride = largeur).
    fn back_buffer(&mut self) -> &mut [Pixel];
    /// Présente le tampon arrière ; attend la synchro verticale si possible.
    fn present(&mut self);
    /// Taille de la fenêtre (facteur 1 ou 2) et plein écran. CD-API-005.
    fn set_display(&mut self, _scale: u8, _fullscreen: bool) {}
}

/// Sortie audio stéréo, échantillons i16 entrelacés (G, D).
pub trait Audio {
    /// Fréquence d'échantillonnage de la sortie (Hz).
    fn sample_rate(&self) -> u32;
    /// Pousse des échantillons ; renvoie le nombre de paires acceptées.
    fn push(&mut self, frames: &[[i16; 2]]) -> usize;
    /// Nombre de paires en attente dans le tampon matériel.
    fn queued(&self) -> usize;
}

/// Code de touche positionnel (usage HID page 0x07).
pub type HidKey = u8;

/// Événements d'entrée normalisés.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    KeyDown(HidKey),
    KeyUp(HidKey),
    /// Manette `pad` (0 ou 1) : bits `PAD_*`. CD-API-008.
    Joystick { pad: u8, state: u16 },
    /// L'utilisateur ferme l'application (fenêtre du PC). CD-API-001.
    Quit,
}

/// Bits de l'état d'une manette (`InputEvent::Joystick`). CD-API-008.
pub const PAD_UP: u16 = 0x01;
pub const PAD_DOWN: u16 = 0x02;
pub const PAD_LEFT: u16 = 0x04;
pub const PAD_RIGHT: u16 = 0x08;
pub const PAD_FIRE1: u16 = 0x10;
pub const PAD_FIRE2: u16 = 0x20;
/// Start ou Home : ouvre et ferme le menu (CD-PAD-004).
pub const PAD_MENU: u16 = 0x40;
/// Select : touche Espace du CPC (CD-KBD-006).
pub const PAD_SELECT: u16 = 0x80;

pub trait Input {
    /// Récupère l'événement suivant, s'il y en a un.
    fn poll(&mut self) -> Option<InputEvent>;
    /// Événement suivant et son instant d'arrivée (`Clock::micros`) si la plate-forme le connaît ;
    /// sans date, l'événement vaut dès le début de la trame. CD-API-012.
    fn poll_timed(&mut self) -> Option<(InputEvent, Option<u64>)> {
        self.poll().map(|e| (e, None))
    }
    /// Agencement du clavier de l'hôte (`us`, `uk`, `fr`, `de`) s'il est connu. CD-API-003.
    fn host_layout(&self) -> Option<&'static str> {
        None
    }
    /// Langue du système de l'hôte (code ISO 639-1 : `fr`, `en`…) si elle est connue. CD-API-009.
    fn host_language(&self) -> Option<&'static str> {
        None
    }
    /// État de Verr Num de l'hôte s'il est connu. CD-API-004.
    fn num_lock(&self) -> Option<bool> {
        None
    }
    /// Nom de la manette de chaque joystick (0 et 1), s'il y en a une. CD-API-008.
    fn pad_names(&self) -> [Option<String>; 2] {
        [None, None]
    }
}

/// Horloge monotone.
pub trait Clock {
    fn micros(&self) -> u64;
    fn sleep_until(&mut self, micros: u64);
}

/// Erreurs d'accès aux fichiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FsError {
    NotFound,
    Io(String),
    Unsupported,
    Network(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Un système de fichiers monté (SD, HTTP, TFTP, SMB, NFS...).
pub trait FileSystem {
    /// Schéma géré, ex. `"sd"`, `"http"`.
    fn scheme(&self) -> &str;
    fn list(&mut self, path: &str) -> Result<Vec<DirEntry>, FsError>;
    fn read(&mut self, path: &str) -> Result<Vec<u8>, FsError>;
    fn write(&mut self, _path: &str, _data: &[u8]) -> Result<(), FsError> {
        Err(FsError::Unsupported)
    }
}

/// État réseau exposé à l'hyperviseur.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetStatus {
    pub link_up: bool,
    pub ipv4: Option<[u8; 4]>,
    pub interface: String,
}

pub trait Net {
    fn status(&self) -> NetStatus;
    /// Applique une configuration (None = DHCP).
    fn configure(&mut self, static_ip: Option<([u8; 4], [u8; 4], [u8; 4])>);
    /// À appeler régulièrement pour faire tourner la pile réseau.
    fn poll(&mut self) {}
}

/// Serveur de débogage de la plate-forme. CD-API-013.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebugServer {
    /// La plate-forme n'en propose pas (Pi).
    #[default]
    Unavailable,
    Off,
    /// À l'écoute sur ce port, sur l'hôte seulement.
    On(u16),
}

/// Ensemble des services fournis par une plate-forme.
pub trait Platform {
    type V: Video;
    type A: Audio;
    type I: Input;
    type C: Clock;
    fn video(&mut self) -> &mut Self::V;
    fn audio(&mut self) -> &mut Self::A;
    fn input(&mut self) -> &mut Self::I;
    fn clock(&mut self) -> &mut Self::C;
    /// Systèmes de fichiers montés (le premier est la source par défaut).
    fn filesystems(&mut self) -> &mut Vec<alloc::boxed::Box<dyn FileSystem>>;
    fn net(&mut self) -> Option<&mut dyn Net> {
        None
    }
    /// Redémarre la machine hôte.
    fn reboot(&mut self) -> ! ;
    /// La plate-forme est un appareil (Pi) : le menu propose Éteindre et Redémarrer au lieu de
    /// Quitter. CD-API-006.
    fn power_menu(&self) -> bool {
        false
    }
    /// L'image est toujours en plein écran (Pi) : ni taille de fenêtre, ni bascule F2. CD-API-007.
    fn fullscreen_only(&self) -> bool {
        false
    }
    /// Dossier des médias tel que l'utilisateur le voit sur l'hôte (`~/Documents/Rusty CPC`),
    /// montré dans le menu Système ; `None` s'il n'est pas accessible depuis l'hôte (Pi). CD-API-010.
    fn media_folder(&self) -> Option<String> {
        None
    }
    /// Ouvre le dossier des médias dans le gestionnaire de fichiers de l'hôte ; faux en cas
    /// d'échec. CD-API-010.
    fn open_media_folder(&mut self) -> bool {
        false
    }
    /// Dossiers de l'hôte proposés par le navigateur de fichiers : (libellé français, chemin VFS
    /// `file:`). Le libellé est traduit par le menu. CD-API-011.
    fn places(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }
    /// État du serveur de débogage. CD-API-013.
    fn debug_server(&self) -> DebugServer {
        DebugServer::Unavailable
    }
    /// Ouvre le serveur sur ce port (en remplaçant celui qui écoute ailleurs) ou l'arrête (`None`).
    /// Faux si le port n'a pas pu être ouvert : rien n'a changé. CD-API-013.
    fn set_debug_server(&mut self, _port: Option<u16>) -> bool {
        false
    }
}

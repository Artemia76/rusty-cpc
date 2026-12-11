//! Vidéo DRM/KMS : deux tampons « dumb » présentés par page flip (CD-PI-002 à CD-PI-005).

use crate::scale::{mode_list, pick_mode, ModeDesc, Scaler};
use drm::buffer::{Buffer as _, DrmFourcc};
use drm::control::{connector, crtc, dumbbuffer::DumbBuffer, framebuffer, Device as ControlDevice, Mode, ModeFlags, ModeTypeFlags, PageFlipFlags};
use platform_api::{Pixel, Video};
use std::fs::File;
use std::os::fd::{AsFd, BorrowedFd};

/// Surface de l'hyperviseur (CD-API-002).
pub const SRC_W: usize = 768;
pub const SRC_H: usize = 560;

/// Carte graphique ouverte.
pub struct Card(File);
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl ControlDevice for Card {}

struct Buffer {
    fb: framebuffer::Handle,
    pixels: &'static mut [u32],
}

/// Sortie HDMI (ou écran du PC en console texte).
pub struct DrmVideo {
    card: Card,
    crtc: crtc::Handle,
    conn: connector::Handle,
    mode: Mode,
    bufs: [Buffer; 2],
    /// Tampon affiché.
    front: usize,
    flip_pending: bool,
    pitch: usize,
    scaler: Scaler,
    src: Vec<Pixel>,
    /// Mode à 50 Hz : la présentation cadence l'émulation.
    pub vsync50: bool,
    /// Mode choisi, pour le journal (ex. « 1280x720@50 »).
    pub mode_name: String,
    /// Modes proposés par l'écran, pour le journal.
    pub modes: String,
    saved: Option<crtc::Info>,
}

fn desc(m: &Mode) -> ModeDesc {
    let (w, h) = m.size();
    ModeDesc {
        w: w as u32,
        h: h as u32,
        refresh: m.vrefresh(),
        interlaced: m.flags().contains(ModeFlags::INTERLACE),
        preferred: m.mode_type().contains(ModeTypeFlags::PREFERRED),
    }
}

/// Tampon « dumb » XRGB8888 noir, son framebuffer, et sa projection en mémoire (gardée jusqu'à la
/// fin du programme).
fn buffer(card: &Card, w: u32, h: u32) -> std::io::Result<(Buffer, usize)> {
    let db = card.create_dumb_buffer((w, h), DrmFourcc::Xrgb8888, 32)?;
    let fb = card.add_framebuffer(&db, 24, 32)?;
    let pitch = db.pitch() as usize / 4;
    let db: &'static mut DumbBuffer = Box::leak(Box::new(db));
    let map = card.map_dumb_buffer(db)?;
    let bytes: &'static mut [u8] = Box::leak(Box::new(map)).as_mut();
    // SAFETY : projection alignée sur une page, longueur multiple de 4 (32 bits par pixel)
    let pixels = unsafe { std::slice::from_raw_parts_mut(bytes.as_mut_ptr() as *mut u32, bytes.len() / 4) };
    pixels.fill(0);
    Ok((Buffer { fb, pixels }, pitch))
}

impl DrmVideo {
    /// Première carte qui a un écran branché. Le pilote vc4 peut finir de s'initialiser après le
    /// lancement de l'émulateur : nouvel essai toutes les 100 ms pendant `wait`. CD-PI-002.
    pub fn open(wait: std::time::Duration) -> Result<DrmVideo, String> {
        let deadline = std::time::Instant::now() + wait;
        loop {
            match DrmVideo::try_open() {
                Ok(v) => return Ok(v),
                Err(e) if std::time::Instant::now() >= deadline => return Err(e),
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
            }
        }
    }

    fn try_open() -> Result<DrmVideo, String> {
        let mut errors = Vec::new();
        for n in 0..8 {
            let path = format!("/dev/dri/card{n}");
            let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&path) else { continue };
            match DrmVideo::on(Card(f)) {
                Ok(v) => return Ok(v),
                Err(e) => errors.push(format!("{path} : {e}")),
            }
        }
        Err(if errors.is_empty() { "aucune carte graphique (/dev/dri)".into() } else { errors.join(" ; ") })
    }

    fn on(card: Card) -> Result<DrmVideo, String> {
        use drm::Device;
        card.acquire_master_lock().map_err(|e| format!("contrôle de l'écran refusé ({e})"))?;
        let res = card.resource_handles().map_err(|e| e.to_string())?;
        let con = res
            .connectors()
            .iter()
            .filter_map(|&c| card.get_connector(c, true).ok())
            .find(|i| i.state() == connector::State::Connected && !i.modes().is_empty())
            .ok_or("aucun écran branché")?;
        let modes = con.modes();
        let descs: Vec<_> = modes.iter().map(desc).collect();
        let (i, vsync50) = pick_mode(&descs).ok_or("aucun mode")?;
        let mode = modes[i];
        // CRTC : celui de l'encodeur en place, sinon le premier possible
        let crtc = con
            .current_encoder()
            .and_then(|e| card.get_encoder(e).ok())
            .and_then(|e| e.crtc())
            .or_else(|| {
                con.encoders().iter().filter_map(|&e| card.get_encoder(e).ok()).find_map(|e| res.filter_crtcs(e.possible_crtcs()).first().copied())
            })
            .ok_or("aucun CRTC")?;
        let saved = card.get_crtc(crtc).ok();
        let (w, h) = mode.size();
        let (b0, pitch) = buffer(&card, w as u32, h as u32).map_err(|e| e.to_string())?;
        let (b1, _) = buffer(&card, w as u32, h as u32).map_err(|e| e.to_string())?;
        card.set_crtc(crtc, Some(b0.fb), (0, 0), &[con.handle()], Some(mode)).map_err(|e| format!("mode {w}x{h} : {e}"))?;
        Ok(DrmVideo {
            scaler: Scaler::new(w as usize, h as usize, SRC_W, SRC_H),
            card,
            crtc,
            conn: con.handle(),
            mode,
            bufs: [b0, b1],
            front: 0,
            flip_pending: false,
            pitch,
            src: vec![0; SRC_W * SRC_H],
            vsync50,
            mode_name: format!("{w}x{h}@{}", mode.vrefresh()),
            modes: mode_list(&descs),
            saved,
        })
    }

    /// Place de l'image du CPC dans l'écran, pour le journal.
    pub fn image_rect(&self) -> crate::scale::Rect {
        self.scaler.rect
    }

    /// Attend la fin du flip en cours (événement DRM).
    fn wait_flip(&mut self) {
        while self.flip_pending {
            match self.card.receive_events() {
                Ok(events) => {
                    for e in events {
                        if let drm::control::Event::PageFlip(_) = e {
                            self.flip_pending = false;
                        }
                    }
                }
                Err(_) => self.flip_pending = false,
            }
        }
    }
}

impl Video for DrmVideo {
    fn size(&self) -> (usize, usize) {
        (SRC_W, SRC_H)
    }
    fn back_buffer(&mut self) -> &mut [Pixel] {
        &mut self.src
    }
    /// CD-PI-004 : dessine dans le tampon caché, puis le présente au prochain balayage.
    fn present(&mut self) {
        self.wait_flip();
        let back = 1 - self.front;
        self.scaler.blit(&self.src, self.bufs[back].pixels, self.pitch);
        let fb = self.bufs[back].fb;
        if self.card.page_flip(self.crtc, fb, PageFlipFlags::EVENT, None).is_ok() {
            self.flip_pending = true;
        } else {
            // flip refusé : affichage direct
            let _ = self.card.set_crtc(self.crtc, Some(fb), (0, 0), &[self.conn], Some(self.mode));
        }
        self.front = back;
    }
}

impl Drop for DrmVideo {
    /// Rend l'écran tel qu'il était (console du PC).
    fn drop(&mut self) {
        self.wait_flip();
        if let Some(s) = &self.saved {
            let _ = self.card.set_crtc(self.crtc, s.framebuffer(), s.position(), &[self.conn], s.mode());
        }
    }
}

//! Serveur GDB sur TCP : un fil lit le client, la machine reste sur le fil de la boucle
//! principale. Conception : docs/cycle-en-v/04-conception/debogage.md (CD-DBG-020 à 023).

use hypervisor::gdb::{Connection, GdbLink};
use hypervisor::session::Session;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Un client qui ne lit plus ses réponses ne bloque pas l'émulateur plus longtemps. CD-DBG-021.
const WRITE_TIMEOUT: Duration = Duration::from_secs(1);
/// Temps laissé au client pour finir une courte lecture avant la trame suivante. CD-DBG-023.
const SHORT_PAUSE: Duration = Duration::from_millis(15);

enum Event {
    Connected(TcpStream),
    Data(Vec<u8>),
    Closed,
}

/// Réponses envoyées paquet par paquet.
struct Reply {
    stream: TcpStream,
    buf: Vec<u8>,
}

impl Connection for Reply {
    type Error = io::Error;
    fn write(&mut self, byte: u8) -> io::Result<()> {
        self.buf.push(byte);
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        let r = self.stream.write_all(&self.buf);
        self.buf.clear();
        r
    }
}

impl Drop for Reply {
    /// Fin de la liaison : le client le voit, et le fil de lecture s'arrête.
    fn drop(&mut self) {
        let _ = self.flush();
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

pub struct GdbServer {
    addr: SocketAddr,
    events: Receiver<Event>,
    link: Option<GdbLink<Reply>>,
    /// Machine arrêtée à la fin du dernier appel de `serve`.
    was_stopped: bool,
    /// Demande de fin au fil qui accepte les clients. CD-DBG-024.
    stop: Arc<AtomicBool>,
    acceptor: Option<JoinHandle<()>>,
}

impl Drop for GdbServer {
    /// Rend le port et déconnecte le client ; la session est libérée par l'appelant. CD-DBG-024.
    fn drop(&mut self) {
        self.link = None;
        self.stop.store(true, Ordering::Release);
        // le fil attend une connexion : en voici une
        if TcpStream::connect_timeout(&self.addr, WRITE_TIMEOUT).is_ok() {
            if let Some(t) = self.acceptor.take() {
                let _ = t.join();
            }
        }
        // client arrivé depuis le dernier appel de `serve`
        while let Ok(e) = self.events.try_recv() {
            if let Event::Connected(s) = e {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

impl GdbServer {
    /// Écoute sur 127.0.0.1 seulement (`port` 0 : port libre choisi par le système). CD-DBG-020.
    pub fn bind(port: u16) -> io::Result<GdbServer> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let addr = listener.local_addr()?;
        let (tx, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let acceptor = Some(std::thread::spawn(move || accept(listener, tx, &stopped)));
        Ok(GdbServer { addr, events, link: None, was_stopped: false, stop, acceptor })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Répond au client jusqu'à `until` (au moins aux demandes déjà arrivées) ; à appeler entre
    /// deux trames, à la place de l'attente. CD-DBG-022. Un nouvel arrêt le
    /// prolonge de `SHORT_PAUSE` au plus. CD-DBG-023.
    pub fn serve(&mut self, s: &mut Session, until: Instant) {
        if let Some(l) = self.link.as_mut() {
            l.poll(s);
        }
        let deadline = until;
        let mut until = until;
        // arrêt pendant la trame (point d'arrêt) : le client peut le passer aussitôt
        let mut pause_end = (!self.was_stopped && stopped(s)).then(|| Instant::now() + SHORT_PAUSE);
        loop {
            match pause_end {
                Some(end) if stopped(s) => until = until.max(end),
                // reprise : plus rien à attendre au-delà de maintenant
                Some(_) => until = until.min(deadline.max(Instant::now())),
                None => {}
            }
            let wait = until.saturating_duration_since(Instant::now());
            let event = if wait.is_zero() { self.events.try_recv().ok() } else { self.events.recv_timeout(wait).ok() };
            match event {
                Some(Event::Connected(stream)) => self.link = Some(GdbLink::new(s, Reply { stream, buf: Vec::new() })),
                Some(Event::Data(data)) => {
                    let was_stopped = stopped(s);
                    if let Some(l) = self.link.as_mut() {
                        for b in data {
                            if !l.feed(s, b) {
                                break;
                            }
                        }
                    }
                    if !was_stopped && stopped(s) {
                        pause_end = Some(Instant::now() + SHORT_PAUSE);
                    }
                }
                Some(Event::Closed) => {
                    if let Some(l) = self.link.take() {
                        l.close(s);
                    }
                }
                None if Instant::now() >= until => {
                    self.was_stopped = stopped(s);
                    return;
                }
                None => {}
            }
        }
    }
}

fn stopped(s: &Session) -> bool {
    s.debugger.as_ref().is_some_and(|d| d.stopped().is_some())
}

/// Accepte les clients, un à la fois. CD-DBG-021.
fn accept(listener: TcpListener, tx: Sender<Event>, stop: &AtomicBool) {
    let busy = Arc::new(AtomicBool::new(false));
    for stream in listener.incoming() {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let Ok(stream) = stream else { continue };
        if busy.swap(true, Ordering::AcqRel) {
            continue; // refermée aussitôt
        }
        let _ = stream.set_nodelay(true);
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
        let writer = match stream.try_clone() {
            Ok(w) => w,
            Err(_) => {
                busy.store(false, Ordering::Release);
                continue;
            }
        };
        if tx.send(Event::Connected(writer)).is_err() {
            return;
        }
        let (tx, busy) = (tx.clone(), busy.clone());
        std::thread::spawn(move || {
            read(stream, &tx);
            // dans cet ordre : la fin de ce client précède l'arrivée du suivant
            let _ = tx.send(Event::Closed);
            busy.store(false, Ordering::Release);
        });
    }
}

fn read(mut stream: TcpStream, tx: &Sender<Event>) {
    let mut buf = [0u8; 4096];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => {
                if tx.send(Event::Data(buf[..n].to_vec())).is_err() {
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

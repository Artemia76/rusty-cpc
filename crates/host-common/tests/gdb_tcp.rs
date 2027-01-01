//! Serveur GDB avec un vrai client TCP (INT-032, CD-DBG-012, CD-DBG-020 à 022).

#[path = "../../hypervisor/tests/common/mod.rs"]
mod common;

use common::{frames, FakePlatform};
use host_common::gdb::GdbServer;
use hypervisor::config::Config;
use hypervisor::session::Session;
use hypervisor::vfs::MemFs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Envoie un paquet et lit la réponse jusqu'à sa somme de contrôle.
fn ask(c: &mut TcpStream, body: &str) -> String {
    let sum = body.bytes().fold(0u8, u8::wrapping_add);
    write!(c, "${body}#{sum:02x}").unwrap();
    let mut all = Vec::new();
    let mut b = [0u8];
    loop {
        c.read_exact(&mut b).unwrap();
        all.push(b[0]);
        if all.len() > 3 && all[all.len() - 3] == b'#' {
            let s = String::from_utf8(all).unwrap();
            return s[s.find('$').unwrap() + 1..s.len() - 3].into();
        }
    }
}

fn connect(addr: SocketAddr) -> TcpStream {
    let c = TcpStream::connect(addr).unwrap();
    // comme GDB : sans cela, Linux retient jusqu'à 40 ms un paquet envoyé en plusieurs morceaux
    c.set_nodelay(true).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    c
}

/// Sert le client jusqu'à ce que `done` soit vrai.
fn serve_until(g: &mut GdbServer, s: &mut Session, mut done: impl FnMut(&Session) -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !done(s) {
        assert!(Instant::now() < end, "délai dépassé");
        g.serve(s, Instant::now() + Duration::from_millis(5));
    }
}

/// Vérifie : INT-032
#[test]
fn int_032_tcp_client() {
    let mut rom = vec![0u8; 0x8000];
    rom[..2].copy_from_slice(&[0x18, 0xFE]);
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom)));
    let mut s = Session::new(&mut p, Config::default()).expect("session");
    let mut g = GdbServer::bind(0).unwrap();
    let addr = g.addr();
    assert!(addr.ip().is_loopback());
    assert!(GdbServer::bind(addr.port()).is_err(), "port occupé");

    // sans client, l'appel dure jusqu'à l'échéance et la machine tourne
    let t = Instant::now();
    g.serve(&mut s, t + Duration::from_millis(20));
    assert!(t.elapsed() >= Duration::from_millis(20));
    frames(&mut s, &mut p, 2);
    assert_eq!(s.machine.hw.frames, 2);

    // un client : réponses sans attendre l'échéance
    let client = std::thread::spawn(move || {
        let mut c = connect(addr);
        let t = Instant::now();
        for _ in 0..50 {
            assert_eq!(ask(&mut c, "m0,2"), "18fe");
        }
        let spent = t.elapsed();
        assert_eq!(ask(&mut c, "Z0,0,1"), "OK");
        // un second client est refermé aussitôt
        let refused = connect(addr).read(&mut [0u8]);
        assert!(!matches!(refused, Ok(n) if n > 0), "{refused:?}");
        (c, spent)
    });
    let end = Instant::now() + Duration::from_secs(10);
    while !client.is_finished() && Instant::now() < end {
        // échéance lointaine : chaque réponse doit partir avant
        g.serve(&mut s, Instant::now() + Duration::from_millis(300));
    }
    let (c, spent) = client.join().unwrap();
    assert!(spent < Duration::from_secs(5), "50 demandes en {spent:?}");
    assert!(s.debugger.as_ref().is_some_and(|d| d.stopped().is_some()));

    // fermeture brutale : la machine repart, sans point d'arrêt
    drop(c);
    serve_until(&mut g, &mut s, |s| s.debugger.is_none());
    let f = s.machine.hw.frames;
    frames(&mut s, &mut p, 2);
    assert_eq!(s.machine.hw.frames, f + 2);

    // nouveau client accepté, puis détachement demandé par lui
    let client = std::thread::spawn(move || {
        // le fil de lecture du client précédent se termine : quelques essais
        for _ in 0..100 {
            let mut c = connect(addr);
            if write!(c, "$m0,1#fa").is_ok() && matches!(c.read(&mut [0u8]), Ok(1)) {
                drop(c);
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    });
    serve_until(&mut g, &mut s, |_| client.is_finished());
    assert!(client.join().unwrap());
    serve_until(&mut g, &mut s, |s| s.debugger.is_none());
}

/// Vérifie : CD-DBG-023
#[test]
fn short_pause_loses_no_frame() {
    const ROUNDS: usize = 40;
    let mut rom = vec![0u8; 0x8000];
    rom[..2].copy_from_slice(&[0x18, 0xFE]);
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom)));
    let mut s = Session::new(&mut p, Config::default()).expect("session");
    let mut g = GdbServer::bind(0).unwrap();
    let addr = g.addr();
    let (tx, rx) = std::sync::mpsc::channel();
    let client = std::thread::spawn(move || {
        let mut c = connect(addr);
        assert_eq!(ask(&mut c, "m0,2"), "18fe");
        write!(c, "$c#63").unwrap();
        rx.recv().unwrap(); // la machine tourne
        for _ in 0..ROUNDS {
            c.write_all(&[3]).unwrap();
            let mut b = [0u8];
            while b[0] != b'#' {
                c.read_exact(&mut b).unwrap();
            }
            c.read_exact(&mut [0u8; 2]).unwrap();
            for _ in 0..5 {
                assert_eq!(ask(&mut c, "m0,2"), "18fe");
            }
            write!(c, "$c#63").unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
        c
    });
    let stopped = |s: &Session| s.debugger.as_ref().is_some_and(|d| d.stopped().is_some());
    serve_until(&mut g, &mut s, |s| s.debugger.is_some() && !stopped(s));
    tx.send(()).unwrap();

    // attente nulle : la pause arrive toujours « trop tard »
    let (mut lost, end) = (0, Instant::now() + Duration::from_secs(10));
    while !client.is_finished() && Instant::now() < end {
        g.serve(&mut s, Instant::now());
        lost += stopped(&s) as usize;
    }
    let mut c = client.join().unwrap();
    // un ordinateur chargé peut dépasser les 15 ms de temps en temps
    assert!(lost < ROUNDS / 4, "{lost} trames perdues");

    // une vraie pause ne bloque pas la boucle
    c.write_all(&[3]).unwrap();
    serve_until(&mut g, &mut s, stopped);
    let t = Instant::now();
    g.serve(&mut s, t);
    assert!(t.elapsed() < Duration::from_millis(10));
}

/// Vérifie : INT-035 (CD-DBG-024) : arrêté, le serveur rend son port et déconnecte ses clients
#[test]
fn stopped_server_frees_port() {
    let mut rom = vec![0u8; 0x8000];
    rom[..2].copy_from_slice(&[0x18, 0xFE]);
    let mut p = FakePlatform::new(Box::new(MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom)));
    let mut s = Session::new(&mut p, Config::default()).expect("session");
    let closed = |mut c: TcpStream| {
        let r = c.read(&mut [0u8]);
        assert!(!matches!(&r, Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)), "{r:?}");
        assert!(!matches!(r, Ok(n) if n > 0));
    };
    let mut g = GdbServer::bind(0).unwrap();
    let addr = g.addr();
    for served in [true, false, true] {
        let c = connect(addr);
        if served {
            serve_until(&mut g, &mut s, |s| s.debugger.is_some());
        } else {
            std::thread::sleep(Duration::from_millis(50)); // accepté, pas encore servi
        }
        let t = Instant::now();
        drop(g);
        assert!(t.elapsed() < Duration::from_secs(1));
        s.debugger = None;
        closed(c);
        g = GdbServer::bind(addr.port()).expect("port rendu");
    }
}

//! Débogage de la session par le protocole GDB, sans réseau (INT-031), avec une ROM synthétique.

mod common;

use common::*;
use cpc_core::debug::Stop;
use cpc_core::z80::Bus;
use gdbstub::conn::Connection;
use hypervisor::config::Config;
use hypervisor::gdb::GdbLink;
use hypervisor::menu::Command;
use hypervisor::session::Session;
use hypervisor::ui::output;
use hypervisor::vfs::MemFs;
use std::cell::RefCell;
use std::rc::Rc;

/// Réponses gardées en mémoire.
#[derive(Clone, Default)]
struct Wire(Rc<RefCell<Vec<u8>>>);
impl Connection for Wire {
    type Error = ();
    fn write(&mut self, b: u8) -> Result<(), ()> {
        self.0.borrow_mut().push(b);
        Ok(())
    }
    fn flush(&mut self) -> Result<(), ()> {
        Ok(())
    }
}

struct Client {
    p: FakePlatform,
    s: Session,
    link: GdbLink<Wire>,
    wire: Wire,
}

impl Client {
    /// &0000 : LD HL,&8000 ; &0003 : INC (HL) ; &0004 : JR &0003
    fn new() -> Client {
        let mut rom = vec![0u8; 0x8000];
        rom[..6].copy_from_slice(&[0x21, 0x00, 0x80, 0x34, 0x18, 0xFD]);
        let mut p = FakePlatform::new(Box::new(MemFs::new("sd").with("/rusty-cpc/roms/cpc6128.rom", &rom)));
        let mut s = Session::new(&mut p, Config::default()).expect("session");
        let wire = Wire::default();
        let link = GdbLink::new(&mut s, wire.clone());
        Client { p, s, link, wire }
    }

    /// Ce que la liaison a envoyé : contenu du dernier paquet, répétitions développées.
    fn take(&mut self) -> String {
        let all = String::from_utf8(std::mem::take(&mut *self.wire.0.borrow_mut())).unwrap();
        let Some(start) = all.rfind('$') else { return String::new() };
        let body = all[start + 1..].split('#').next().unwrap();
        let mut out = String::new();
        let mut it = body.chars();
        while let Some(c) = it.next() {
            if c == '*' {
                let n = it.next().unwrap() as usize - 29;
                let last = out.chars().last().unwrap();
                out.extend(std::iter::repeat_n(last, n));
            } else {
                out.push(c);
            }
        }
        out
    }

    fn send(&mut self, body: &str) -> String {
        self.feed(body);
        self.take()
    }

    fn feed(&mut self, body: &str) {
        let sum = body.bytes().fold(0u8, u8::wrapping_add);
        for b in format!("${body}#{sum:02x}").bytes() {
            self.link.feed(&mut self.s, b);
        }
    }

    fn frames(&mut self, n: usize) -> String {
        frames(&mut self.s, &mut self.p, n);
        self.link.poll(&mut self.s);
        self.take()
    }
}

/// Vérifie : INT-031 (CD-DBG-010 à 014)
#[test]
fn int_031_gdb_session() {
    let mut c = Client::new();
    // connexion : arrêt, plus rien n'est émulé ni demandé au son
    assert!(c.send("?").contains("05"));
    c.frames(3);
    assert_eq!(c.s.machine.hw.frames, 0);
    assert_eq!(c.p.audio.pushed, 0);
    assert!(!c.s.audio_low(&mut c.p));
    assert_eq!(c.p.video.presented, 3, "l'image est toujours présentée");
    assert!(c.send("qSupported:swbreak+;xmlRegisters=i386").contains("qXfer:features:read+"));
    assert!(c.send("qXfer:features:read:target.xml:0,fff").contains("org.gnu.gdb.z80.cpu"));
    // un type pointeur ne fait que 2 octets pour GDB, qui refuserait alors le paquet « g »
    assert!(c.send("qXfer:features:read:target.xml:0,fff").contains(r#"name="pc" bitsize="32" type="uint32""#));

    // registres : tous, puis un seul
    let g = c.send("g");
    assert_eq!(g.len(), 56);
    assert_eq!(&g[20..28], "00000000", "PC");
    assert_eq!(c.send(&format!("G{}{}", "3412", &g[4..])), "OK");
    assert_eq!(c.s.machine.cpu.af(), 0x1234);
    assert_eq!(c.send("P4=00c0"), "OK");
    assert_eq!((c.s.machine.cpu.sp, c.send("p4").as_str()), (0xC000, "00c0"));
    assert_eq!(c.send("p5"), "00000000");

    // mémoire : vue du CPU, RAM physique, hors mémoire
    assert_eq!(c.send("m0,4"), "21008034");
    assert_eq!(c.send("M1c000,2:abcd"), "OK");
    assert_eq!(c.s.machine.hw.mem.base_ram()[0xC000..0xC002], [0xAB, 0xCD]);
    assert_eq!(c.send("m1c000,2"), "abcd");
    assert!(c.send("m30000,1").starts_with('E'));
    assert!(c.send("M2ffff,2:0102").starts_with('E'));
    assert_eq!(c.send("m2ffff,1"), "00", "rien n'est écrit si tout ne tient pas");

    // pas à pas
    assert!(c.send("vCont?").contains('s'));
    assert_eq!(c.send("vCont;s:1"), "S05");
    assert_eq!((c.s.machine.cpu.pc, c.s.machine.cpu.hl()), (3, 0x8000));

    // point d'arrêt en ROM : un tour de boucle par reprise
    assert_eq!(c.send("Z0,3,1"), "OK");
    for n in 1..4 {
        assert_eq!(c.send("vCont;c:1"), "");
        let stop = c.frames(1);
        assert!(stop.starts_with("T05") && stop.contains("swbreak"), "{stop}");
        assert_eq!(c.s.machine.hw.mem.base_ram()[0x8000], n);
    }
    assert_eq!(c.send("z0,3,1"), "OK");
    assert!(c.send("Z0,10000,1").starts_with('E'), "adresse hors du CPU");

    // surveillance en écriture
    assert_eq!(c.send("Z2,8000,1"), "OK");
    c.send("vCont;c:1");
    let stop = c.frames(1);
    assert!(stop.contains("watch:") && stop.contains("8000"), "{stop}");
    assert_eq!(c.send("z2,8000,1"), "OK");

    // en marche, puis interruption
    c.send("vCont;c:1");
    let f = c.s.machine.hw.frames;
    assert_eq!(c.frames(3), "");
    assert_eq!(c.s.machine.hw.frames, f + 3);
    c.link.feed(&mut c.s, 3);
    assert_eq!(c.take(), "S02");
    assert_eq!(c.s.debugger.as_ref().unwrap().stopped(), Some(Stop::Pause));
    // seconde interruption, déjà arrêtée : la reprise suivante marche quand même
    c.link.feed(&mut c.s, 3);
    c.send("vCont;c:1");
    let f = c.s.machine.hw.frames;
    c.frames(1);
    assert_eq!(c.s.machine.hw.frames, f + 1);
    c.link.feed(&mut c.s, 3);

    // monitor
    c.send("qRcmd,7265736574"); // reset
    assert_eq!(c.s.machine.cpu.pc, 0);
    assert!(c.s.debugger.as_ref().unwrap().stopped().is_some());
    c.wire.0.borrow_mut().clear();
    c.feed("qRcmd,7374617465"); // state
    let out = String::from_utf8(c.wire.0.borrow().clone()).unwrap();
    assert!(out.contains("$O") && out.ends_with("$OK#9a"), "{out}");

    // mise sous tension : machine neuve, point d'arrêt conservé
    c.send("Z0,4,1");
    c.s.apply(&mut c.p, Command::PowerOn);
    c.send("vCont;c:1");
    assert!(c.frames(1).contains("swbreak"));
    assert_eq!(c.s.machine.cpu.pc, 4);

    // détachement : la machine repart sans point d'arrêt
    c.wire.0.borrow_mut().clear();
    c.send("D");
    assert!(!c.link.is_open() && c.s.debugger.is_none());
    let f = c.s.machine.hw.frames;
    frames(&mut c.s, &mut c.p, 2);
    assert_eq!(c.s.machine.hw.frames, f + 2);
}

/// Vérifie : INT-031 (CD-DBG-012) : octets sans queue ni tête, puis liaison refermée
#[test]
fn int_031_bad_packet_releases_machine() {
    let mut c = Client::new();
    c.send("Z0,3,1");
    for b in b"$g#00" {
        c.link.feed(&mut c.s, *b); // somme de contrôle fausse
    }
    if c.link.is_open() {
        c.link.close(&mut c.s);
    }
    assert!(c.s.debugger.is_none());
    frames(&mut c.s, &mut c.p, 2);
    assert_eq!(c.s.machine.hw.frames, 2);
}

/// Vérifie : INT-031 (CD-DBG-008) : poser deux fois, ou des deux sortes, ne trompe pas le client
#[test]
fn int_031_breakpoints_are_idempotent() {
    let mut c = Client::new();
    // logiciel et matériel à la même adresse : chacun s'enlève seul
    for p in ["Z0,3,1", "Z0,3,1", "Z1,3,1", "z0,3,1"] {
        assert_eq!(c.send(p), "OK", "{p}");
    }
    c.send("vCont;c:1");
    let stop = c.frames(1);
    assert!(stop.contains("hwbreak"), "{stop}");
    assert_eq!(c.send("Z0,3,1"), "OK");
    assert_eq!(c.send("z1,3,1"), "OK");
    c.send("vCont;c:1");
    let stop = c.frames(1);
    assert!(stop.contains("swbreak"), "{stop}");
    assert_eq!(c.send("z0,3,1"), "OK");
    // surveillance posée deux fois, enlevée une fois
    for p in ["Z2,8000,1", "Z2,8000,1", "z2,8000,1"] {
        assert_eq!(c.send(p), "OK", "{p}");
    }
    c.send("vCont;c:1");
    assert_eq!(c.frames(2), "", "plus rien n'arrête la machine");
}

/// Vérifie : INT-031 (CD-DBG-012) : GDB attend une réponse à vKill avant la fermeture
#[test]
fn int_031_kill_is_acknowledged() {
    let mut c = Client::new();
    assert_eq!(c.send("vKill;1"), "OK");
    assert!(!c.link.is_open() && c.s.debugger.is_none());
}

/// Vérifie : INT-034 (CD-DBG-007, CD-DBG-010)
#[test]
fn int_034_stopped_picture_follows_memory() {
    let mut c = Client::new();
    // écran habituel, encre 3 blanche (la ROM factice ne règle rien)
    for (r, v) in [63u8, 40, 46, 0x8E, 38, 0, 25, 30, 0, 7, 0, 0, 0x30, 0].into_iter().enumerate() {
        c.s.machine.hw.io_write(0xBC00, r as u8, 0);
        c.s.machine.hw.io_write(0xBD00, v, 0);
    }
    for v in [0x8D, 0x03, 0x4B] {
        c.s.machine.hw.io_write(0x7F00, v, 0);
    }
    c.feed("vCont;c:1");
    c.frames(300); // bandeau du démarrage passé
    c.link.feed(&mut c.s, 3);
    c.take();
    c.frames(1);
    let (before, frames) = (c.p.video.buf.clone(), c.s.machine.hw.frames);
    // le client écrit &FF (encre 3) dans la mémoire écran : visible machine arrêtée
    c.s.machine.hw.mem.ram_mut()[0xC000..0x10000].fill(0xFF);
    c.frames(1);
    assert_eq!(c.s.machine.hw.frames, frames, "rien n'est émulé");
    let middle = 300 * 768 + 384; // loin du pictogramme
    assert_ne!(c.p.video.buf[middle], before[middle]);
}

/// Vérifie : INT-033 (CD-DBG-015)
#[test]
fn int_033_debug_icons() {
    /// Présente `n` images ; rend la pastille (vide si rien n'est dessiné). Le reste de l'image doit
    /// être celle de la machine.
    fn icon(c: &mut Client, n: usize) -> Vec<u32> {
        frames(&mut c.s, &mut c.p, n);
        let size = (768, c.p.video.buf.len() / 768);
        let mut plain = vec![0; c.p.video.buf.len()];
        output(&c.s.machine.hw.fb, &mut plain, size, c.s.config.monitor, c.s.config.scanlines);
        let mut inside = Vec::new();
        let mut drawn = false;
        for (i, (p, q)) in c.p.video.buf.iter().zip(&plain).enumerate() {
            if (16..64).contains(&(i / 768)) && (704..752).contains(&(i % 768)) {
                inside.push(*p);
                drawn |= p != q;
            } else {
                assert_eq!(p, q, "le reste de l'image est intact");
            }
        }
        if drawn { inside } else { Vec::new() }
    }
    /// Couleur dominante (rouge, vert) d'un point de la pastille.
    fn at(img: &[u32], x: usize, y: usize) -> (u32, u32) {
        let p = img[y * 48 + x];
        ((p >> 16) & 0xFF, (p >> 8) & 0xFF)
    }
    fn monitor(c: &mut Client, cmd: &str) {
        let hex: String = cmd.bytes().map(|b| format!("{b:02x}")).collect();
        assert_eq!(c.send(&format!("qRcmd,{hex}")), "OK", "{cmd}");
    }
    let mut c = Client::new();

    // le bandeau du démarrage disparaît d'abord
    c.feed("vCont;c:1");
    c.frames(300);
    c.link.feed(&mut c.s, 3);
    c.take();

    // arrêtée (« debug on » au départ), deux barres ambre séparées par un vide
    let pause = icon(&mut c, 1);
    let ((r, g), (gap, _)) = (at(&pause, 16, 24), at(&pause, 24, 24));
    assert!(r > 200 && g > 100 && g < r && gap < 80, "pause {r} {g} {gap}");
    // l'animation avance machine arrêtée
    let t = c.s.machine.hw.frames;
    assert!((0..60).any(|_| icon(&mut c, 1) != pause));
    assert_eq!(c.s.machine.hw.frames, t);

    // en marche : triangle vert, pointe à droite
    c.feed("vCont;c:1");
    let play = icon(&mut c, 2);
    let ((r, g), (_, corner)) = (at(&play, 18, 24), at(&play, 35, 14));
    assert!(g > 90 && r < g / 2 && corner < 80, "lecture {r} {g} {corner}");

    // programme terminé : carré rouge
    c.link.feed(&mut c.s, 3);
    c.take();
    monitor(&mut c, "debug end");
    let end = icon(&mut c, 1);
    for (x, y) in [(14, 14), (24, 24), (34, 34)] {
        let (r, g) = at(&end, x, y);
        assert!(r > 140 && g < 60, "fin {r} {g}");
    }
    // il repart : plus rien
    c.feed("vCont;c:1");
    assert!(icon(&mut c, 2).is_empty());

    // simple observation : rien en marche, pause à l'arrêt
    c.link.feed(&mut c.s, 3);
    c.take();
    monitor(&mut c, "debug off");
    assert!(!icon(&mut c, 1).is_empty());
    c.feed("vCont;c:1");
    assert!(icon(&mut c, 2).is_empty());

    // détachement : rien
    c.link.feed(&mut c.s, 3);
    c.take();
    monitor(&mut c, "debug on");
    c.feed("vCont;c:1");
    assert!(!icon(&mut c, 2).is_empty());
    c.link.feed(&mut c.s, 3);
    c.send("D");
    assert!(icon(&mut c, 2).is_empty());
}

/// Vérifie : INT-035 (CD-DBG-016, CD-MNU-009) : serveur ouvert, déplacé et arrêté depuis le menu F12
#[test]
fn int_035_menu_controls_server() {
    use platform_api::DebugServer::{Off, On};
    const CONFIG: &str = "/rusty-cpc/config.ini";
    let mut c = Client::new();
    c.link.close(&mut c.s);
    let (mut p, mut s) = (c.p, c.s);
    p.debug = Off;
    p.busy_port = 7000;
    s.apply(&mut p, Command::DebugServer(true));
    assert_eq!((p.debug, s.message()), (On(6128), None));

    // port pris : message, le serveur et son client restent, rien n'est enregistré
    let _link = GdbLink::new(&mut s, Wire::default());
    s.apply(&mut p, Command::DebugPort(7000));
    assert_eq!((p.debug, s.message()), (On(6128), Some("port 7000 indisponible")));
    assert!(s.debugger.is_some());
    assert_eq!(s.config.gdb_port, 6128);

    // même port : le client reste ; autre port : déconnecté, la machine est libérée
    s.apply(&mut p, Command::DebugPort(6128));
    assert!(s.debugger.is_some());
    s.apply(&mut p, Command::DebugPort(1234));
    assert!(p.debug == On(1234) && s.debugger.is_none());

    // arrêt avec un client : machine libérée ; le port est enregistré, pas l'activation
    let _link = GdbLink::new(&mut s, Wire::default());
    s.apply(&mut p, Command::DebugServer(false));
    assert!(p.debug == Off && s.debugger.is_none());
    let f = s.machine.hw.frames;
    frames(&mut s, &mut p, 2);
    assert_eq!(s.machine.hw.frames, f + 2);
    let ini = String::from_utf8(p.read(CONFIG).expect("config.ini")).unwrap();
    assert!(ini.contains("gdb_port = 1234"), "{ini}");

    // arrêté, le port se change sans rien ouvrir
    s.apply(&mut p, Command::DebugPort(4321));
    assert_eq!((p.debug, s.debug_port), (Off, 4321));

    // au clavier : F12, Système (dernière ligne), Débogage, Port, effacer, 2 et 0 du pavé, Entrée
    const UP: u8 = 0x52;
    const DOWN: u8 = 0x51;
    const ENTER: u8 = 0x28;
    const ERASE: u8 = 0x2A;
    p.keys(&[0x45, UP, ENTER, DOWN, DOWN, DOWN, ENTER, DOWN, ENTER, ERASE, ERASE, ERASE, ERASE, 0x5A, 0x62, ENTER]);
    frames(&mut s, &mut p, 1);
    assert_eq!((p.debug, s.config.gdb_port), (Off, 20));
    // puis « Serveur GDB » ; le menu reste ouvert
    p.keys(&[UP, ENTER]);
    frames(&mut s, &mut p, 1);
    assert!(p.debug == On(20) && s.is_paused());
    s.apply(&mut p, Command::DebugServer(false));
    s.apply(&mut p, Command::DebugPort(4321));

    // port de la ligne de commande : pour la session seulement
    s.debug_port = 9000;
    s.apply(&mut p, Command::DebugServer(true));
    assert_eq!((p.debug, s.config.gdb_port), (On(9000), 4321));
}

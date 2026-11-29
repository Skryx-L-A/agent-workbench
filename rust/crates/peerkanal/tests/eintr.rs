//! A read with a time limit that `EINTR` interrupts (29.11.2026). Under Linux a stop and go on of the process
//! (`frist::testhilfe::anhalten_und_fortsetzen`) ends every read with a time limit with `EINTR`, in every thread; so does
//! the end of a child of another thread (`frist::testhilfe::Kinderquelle`). The hello must still arrive, and a read of a
//! connection keeps the kind `Interrupted` instead of turning it into `pk.io`.
//!
//! An own test program: the stop and go on reaches every thread of the process, and no other test runs here meanwhile.
//! Only under Linux: there the signal interrupts the read, and the Mac runs no loop of children (29.11.2026).

#![cfg(target_os = "linux")]

use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use frist::testhilfe::{Kinderquelle, anhalten_und_fortsetzen, sperre};
use peerkanal::{
    Annahme, ClientVorgabe, Erlaubnis, Erwartet, HALLO, Kennung, Server, ServerVorgabe,
    SocketModus, UnixOrt, verbinden,
};

/// A folder 0700 of the test, short enough for `sun_path`; removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let p = PathBuf::from(format!("/tmp/pke{}{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir(&p).expect("dir");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("chmod");
        Self(p)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn kanal() -> Kennung {
    Kennung::neu("k-beispiel").expect("form")
}

fn server(o: &Ordner) -> Server {
    let mut v = ServerVorgabe::neu(
        kanal(),
        vec![Erlaubnis::Unix {
            uid: uid(),
            gid: None,
        }],
        4,
    );
    v.unix = Some(UnixOrt {
        ordner: o.0.clone(),
        modus: SocketModus::M0600,
    });
    v.hallo_frist = Duration::from_secs(3);
    Server::anlegen(v).expect("server")
}

fn client(o: &Ordner) -> ClientVorgabe {
    ClientVorgabe {
        name: kanal(),
        erwartet: Erwartet::Unix { uid: uid() },
        frist: Duration::from_secs(3),
        unix_ordner: Some(o.0.clone()),
    }
}

/// A client that sends the hello 300 ms after its connect.
fn spaetes_hallo(o: &Ordner) -> thread::JoinHandle<UnixStream> {
    let pfad = o.0.join("k-beispiel.sock");
    thread::spawn(move || {
        let mut roh = UnixStream::connect(&pfad).expect("connect");
        thread::sleep(Duration::from_millis(300));
        roh.write_all(&HALLO).expect("write");
        roh
    })
}

#[test]
fn das_hallo_kommt_an_auch_wenn_der_prozess_angehalten_und_fortgesetzt_wird() {
    let gesperrt = sperre();
    let ordner = Ordner::neu("a");
    let srv = server(&ordner);
    let cl = spaetes_hallo(&ordner);
    let annahme = thread::scope(|bereich| {
        bereich.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        });
        srv.annehmen().expect("accept")
    });
    drop(cl.join().expect("client"));
    assert!(
        matches!(annahme, Annahme::Vorlaeufig(_)),
        "the hello was lost to an interrupted read"
    );
}

#[test]
fn das_hallo_kommt_an_neben_kindern_anderer_faeden() {
    let ordner = Ordner::neu("k");
    let srv = server(&ordner);
    let quelle = Kinderquelle::starten(4, 100_000);
    let mut fehlt = 0;
    for _ in 0..40 {
        let cl = spaetes_hallo(&ordner);
        if !matches!(srv.annehmen().expect("accept"), Annahme::Vorlaeufig(_)) {
            fehlt += 1;
        }
        drop(cl.join().expect("client"));
    }
    drop(quelle);
    assert_eq!(fehlt, 0, "hellos lost to an interrupted read");
}

#[test]
fn ein_unterbrochenes_lesen_der_verbindung_behaelt_die_art() {
    let gesperrt = sperre();
    let ordner = Ordner::neu("v");
    let srv = server(&ordner);
    let cl = thread::spawn({
        let vorgabe = client(&ordner);
        move || {
            let mut verbindung = verbinden(&vorgabe).expect("connect");
            thread::sleep(Duration::from_millis(300));
            verbindung.write_all(b"x").expect("write");
            verbindung
        }
    });
    let Annahme::Vorlaeufig(vl) = srv.annehmen().expect("accept") else {
        panic!("refused");
    };
    let mut gelesen = vl.bestaetigen().expect("hello");
    gelesen.lesefrist(Some(Duration::from_secs(3)));
    let mut arten = Vec::new();
    thread::scope(|bereich| {
        bereich.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        });
        let mut puffer = [0u8; 1];
        loop {
            match gelesen.read(&mut puffer) {
                Ok(n) => {
                    assert_eq!((n, puffer), (1, *b"x"));
                    break;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => arten.push(e.kind()),
                Err(e) => panic!("the read ended with {:?}: {e}", e.kind()),
            }
        }
    });
    drop(cl.join().expect("client"));
    assert!(
        !arten.is_empty(),
        "the stop and go on interrupted no read: the test shows nothing"
    );
}

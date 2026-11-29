//! Reproductions of `EINTR` (Linux, test build `pruefbau`): the process is stopped and goes on three times while the service waits
//! in a read with a time limit. Under Linux each stop ends such a read with `EINTR` (signal(7)), in every thread of the process,
//! also without a handler; the answer that comes after the stops is still the answer.
//!
//! A stop reaches every thread of the process, so these tests live in a test program of their own: no other test of the crate
//! reads meanwhile. They hold the lock of the test help of `frist`, so they run one after the other. Each waits for the read of
//! the service at most its time limit plus a margin: a read that never ends is red, never a hang.
#![cfg(all(target_os = "linux", feature = "pruefbau"))]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use dienst::pruefmittel::{KANAL_MENSCH, helfer_fragen, pumpen, stelle_fragen};
use peerkanal::{Annahme, Erlaubnis, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};
use serde_json::{Map, Value, json};

/// The margin on top of a time limit before a test calls the read endless.
const RAND: Duration = Duration::from_secs(5);

/// A folder with mode 0700 below `/tmp` (short, so that the path fits into `sun_path`); removed when dropped.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let p = PathBuf::from(format!("/tmp/wbf-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir(&p).expect("folder");
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).expect("mode");
        Self(p)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ich() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// Runs `f` in a thread of its own; the result comes through the channel.
fn im_faden<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (aus, ein) = mpsc::channel();
    thread::spawn(move || {
        let _ = aus.send(f());
    });
    ein
}

/// The result of `ein` within `grenze`; otherwise the test is red (`was` did not end in time).
fn binnen<T>(ein: &mpsc::Receiver<T>, grenze: Duration, was: &str) -> T {
    ein.recv_timeout(grenze)
        .unwrap_or_else(|e| panic!("{was} did not end within {grenze:?}: {e}"))
}

/// Three stops of the process, each after 100 ms in which the service waits in its read.
fn drei_stopps(gesperrt: &std::sync::MutexGuard<'static, ()>) {
    for _ in 0..3 {
        thread::sleep(Duration::from_millis(100));
        frist::testhilfe::anhalten_und_fortsetzen(gesperrt).expect("stop and go on");
    }
}

/// The answer of the helper that comes after the stops is the answer, never `Unklar` (DI-E1, `src/ebenen.rs`).
#[test]
fn ein_signal_beim_warten_auf_den_helfer_endet_die_frist_nicht() {
    const FRIST: Duration = Duration::from_secs(10);
    let gesperrt = frist::testhilfe::sperre();
    let ordner = Ordner::neu("helfer");
    let pfad = ordner.0.join("h.sock");
    let hoerer = UnixListener::bind(&pfad).expect("bind");
    let (da, angekommen) = mpsc::channel();
    let (los, warten) = mpsc::channel::<()>();
    let helfer = thread::spawn(move || {
        let (mut s, _) = hoerer.accept().expect("accept");
        let mut roh = Vec::new();
        s.read_to_end(&mut roh)
            .expect("the request ends with shutdown");
        da.send(()).expect("request");
        warten.recv_timeout(Duration::from_secs(10)).expect("go on");
        // the service may have gone already (the red case): the write is no result of the test
        let _ = s.write_all(b"{\"code\": \"firmenvorgabe.veraltet\", \"sha256\": null}\n");
    });
    let ziel = pfad.to_str().expect("utf8").to_owned();
    let fragen = im_faden(move || helfer_fragen(&ziel, b"{}", FRIST));
    angekommen
        .recv_timeout(Duration::from_secs(10))
        .expect("the request reached the helper");
    drei_stopps(&gesperrt);
    los.send(()).expect("go on");
    let antwort = binnen(&fragen, FRIST + RAND, "the question to the helper");
    helfer.join().expect("helper");
    assert_eq!(
        antwort,
        Ok(json!({"code": "firmenvorgabe.veraltet", "sha256": null}))
    );
}

/// The answer of the point that comes after the stops is the answer, never `stelle_nicht_erreichbar` (`src/stelle.rs`).
#[test]
fn ein_signal_beim_warten_auf_die_antwort_endet_die_frist_nicht() {
    // `ANTWORT_FRIST` of `src/stelle.rs`
    const FRIST: Duration = Duration::from_secs(5);
    let gesperrt = frist::testhilfe::sperre();
    let o = Ordner::neu("stelle");
    let mut v = ServerVorgabe::neu(
        Kennung::neu(KANAL_MENSCH).expect("name"),
        vec![Erlaubnis::Unix {
            uid: ich(),
            gid: None,
        }],
        4,
    );
    v.unix = Some(UnixOrt {
        ordner: o.0.clone(),
        modus: SocketModus::M0600,
    });
    let server = Server::anlegen(v).expect("server");
    let (da, angekommen) = mpsc::channel();
    let (los, warten) = mpsc::channel::<()>();
    let faden = thread::spawn(move || {
        let Ok(Annahme::Vorlaeufig(vl)) = server.annehmen() else {
            panic!("no connection");
        };
        let mut leser = BufReader::new(vl.bestaetigen().expect("confirm"));
        let mut zeile = Vec::new();
        leser.read_until(b'\n', &mut zeile).expect("frame");
        da.send(()).expect("frame");
        warten.recv_timeout(Duration::from_secs(10)).expect("go on");
        // the service may have gone already (the red case): the write is no result of the test
        let _ = leser.get_mut().write_all(b"{\"ok\": true}\n");
    });
    let ordner = o.0.clone();
    let uid = ich();
    let frage = im_faden(move || stelle_fragen(ordner, uid, "v", &json!({})));
    angekommen
        .recv_timeout(Duration::from_secs(10))
        .expect("the frame reached the point");
    drei_stopps(&gesperrt);
    los.send(()).expect("go on");
    let antwort = binnen(&frage, FRIST + RAND, "the question to the point");
    faden.join().expect("stand-in");
    let mut ok = Map::new();
    ok.insert("ok".to_owned(), Value::Bool(true));
    assert_eq!(antwort, Ok(ok));
}

/// The pump of the local way goes on after the stops, the bytes the client sends after them reach the end of the loop, and the
/// pump ends when the client goes (DI-L11, `src/lokal.rs`).
#[test]
fn ein_signal_beendet_die_pumpe_nicht() {
    // the read of the test at the end of the loop
    const FRIST: Duration = Duration::from_secs(5);
    let gesperrt = frist::testhilfe::sperre();
    let o = Ordner::neu("pumpe");
    let name = Kennung::neu("pumpe-signal").expect("name");
    let mut v = ServerVorgabe::neu(
        name.clone(),
        vec![Erlaubnis::Unix {
            uid: ich(),
            gid: None,
        }],
        4,
    );
    v.unix = Some(UnixOrt {
        ordner: o.0.clone(),
        modus: SocketModus::M0600,
    });
    let server = Server::anlegen(v).expect("server");
    let annahme = thread::spawn(move || {
        let Ok(Annahme::Vorlaeufig(vl)) = server.annehmen() else {
            panic!("no connection");
        };
        vl.bestaetigen().expect("confirm")
    });
    let mut client = peerkanal::verbinden(&peerkanal::ClientVorgabe {
        name,
        erwartet: peerkanal::Erwartet::Unix { uid: ich() },
        frist: Duration::from_secs(5),
        unix_ordner: Some(o.0.clone()),
    })
    .expect("connect");
    let verbindung = annahme.join().expect("accept");
    let (schleife, pumpe) = UnixStream::pair().expect("pair");
    pumpe.set_nonblocking(true).expect("non-blocking");
    let faden = im_faden(move || pumpen(verbindung, &pumpe));
    // the pump waits for the client meanwhile, in reads of `PUMPE_TAKT`
    drei_stopps(&gesperrt);
    client.write_all(b"nach dem signal").expect("write");
    let mut an_der_schleife = [0_u8; 15];
    let mut leser = frist::Strom::mit_frist(&schleife, FRIST);
    let angekommen = leser.read_exact(&mut an_der_schleife);
    drop(client);
    binnen(&faden, FRIST + RAND, "the pump");
    angekommen.expect("the pump still carries the bytes of the client");
    assert_eq!(&an_der_schleife, b"nach dem signal");
}

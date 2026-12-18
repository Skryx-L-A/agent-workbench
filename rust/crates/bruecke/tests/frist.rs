//! Reproductions of `EINTR` (Linux): the process is stopped and goes on three times while the bridge waits in a read with a time
//! limit. Under Linux each stop ends such a read with `EINTR` (signal(7)), in every thread of the process, also without a handler;
//! the bytes that come after the stops still count.
//!
//! A stop reaches every thread of the process, so these tests live in a test program of their own: no other test of the crate
//! reads meanwhile. The bridge runs in a thread of this program through its public interface (`bruecke::starten`). The tests
//! hold the lock of the test help of `frist`, so they run one after the other. Each reads the answer of the bridge at most the
//! time limit of the bridge plus a margin: a read of the bridge that never ends is red, never a hang.
#![cfg(target_os = "linux")]

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use bruecke::{Bruecke, Config, Halt, Protokoll};
use serde_json::{Value, json};

/// The margin on top of a time limit before a test calls a read of the bridge endless.
const RAND: Duration = Duration::from_secs(5);
/// The time of the bridge to read head and body here.
const LESE_FRIST: Duration = Duration::from_secs(3);
/// The time of the bridge to wait for the service (`DIENST_FRIST` of `src/dienst.rs`).
const DIENST_FRIST: Duration = Duration::from_secs(10);

/// A folder with mode 0700 below `/tmp` (short, so that the path fits into `sun_path`); removed when dropped.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let p = PathBuf::from(format!("/tmp/wbbf-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir(&p).expect("folder");
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).expect("mode");
        Self(p)
    }

    fn text(&self, name: &str) -> String {
        self.0.join(name).to_str().expect("utf8").to_owned()
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A bridge in a thread of this program; the service is `<ordner>/d.sock`. Dropping it stops the bridge.
struct Stand {
    port: u16,
    token: String,
    halt: Arc<Halt>,
}

impl Stand {
    fn neu(o: &Ordner) -> Self {
        let cfg = Config {
            dienst: o.text("d.sock"),
            port: 0,
            token_datei: o.text("t"),
            port_datei: None,
            deflate: false,
            lese_frist: LESE_FRIST,
            verbindungen_max: 64,
            start_kennungen_max: 256,
            browser_erlaubt: true,
        };
        let stumm: Protokoll = Arc::new(|_: &str| {});
        let b: Bruecke = bruecke::starten(cfg, stumm).expect("the bridge starts");
        let port = b.port();
        let token = fs::read_to_string(o.text("t"))
            .expect("token file")
            .trim_end()
            .to_owned();
        let halt = Arc::new(Halt::neu());
        let h = Arc::clone(&halt);
        thread::spawn(move || b.laufen(&h));
        Self { port, token, halt }
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        self.halt.anhalten();
    }
}

/// Three stops of the process, each after 100 ms in which the bridge waits in its read.
fn drei_stopps(gesperrt: &std::sync::MutexGuard<'static, ()>) {
    for _ in 0..3 {
        thread::sleep(Duration::from_millis(100));
        frist::testhilfe::anhalten_und_fortsetzen(gesperrt).expect("stop and go on");
    }
}

/// Reads the answer of the bridge until it closes, at most `grenze`; then status and body. `None`: no answer at all.
fn antwort(s: &TcpStream, grenze: Duration) -> Option<(u16, Vec<u8>)> {
    let mut alles = Vec::new();
    let mut leser = frist::Strom::mit_frist(s, grenze);
    let mut stueck = [0_u8; 4096];
    loop {
        match leser.read(&mut stueck) {
            Ok(0) => break,
            Ok(n) => alles.extend_from_slice(&stueck[..n]),
            Err(e) => panic!("the answer of the bridge did not end within {grenze:?}: {e}"),
        }
    }
    let p = alles.windows(4).position(|w| w == b"\r\n\r\n")?;
    let kopf = String::from_utf8_lossy(&alles[..p]).into_owned();
    let status = kopf.split(' ').nth(1)?.parse().ok()?;
    Some((status, alles[p + 4..].to_vec()))
}

/// A frame to the bridge: the length, the kind and the payload (`src/dienst.rs`).
fn rahmen(art: u8, nutzlast: &[u8]) -> Vec<u8> {
    let n = u32::try_from(nutzlast.len() + 1).expect("length");
    let mut aus = n.to_be_bytes().to_vec();
    aus.push(art);
    aus.extend_from_slice(nutzlast);
    aus
}

/// `POST /starten` with its start identifier: the answer of the service that comes after the stops is still the answer, never 502
/// (`src/dienst.rs`).
#[test]
fn a_signal_while_the_start_waits_for_the_service_does_not_end_its_time() {
    let gesperrt = frist::testhilfe::sperre();
    let o = Ordner::neu("start");
    let l = UnixListener::bind(o.0.join("d.sock")).expect("bind");
    let (da, angekommen) = mpsc::channel();
    let (los, warten) = mpsc::channel::<()>();
    let dienst = thread::spawn(move || {
        let (mut s, _) = l.accept().expect("accept");
        let mut buf = [0u8; 4096];
        let _ = s.read(&mut buf);
        da.send(()).expect("event");
        warten.recv_timeout(Duration::from_secs(10)).expect("go on");
        // the bridge may have gone already (the red case): the write is no result of the test
        let _ = s.write_all(&rahmen(6, br#"{"art":"Gestartet","sitzung":"s-2"}"#));
    });
    let st = Stand::neu(&o);
    let mut browser = TcpStream::connect(("127.0.0.1", st.port)).expect("connect");
    let koerper = br#"{"a": 1}"#;
    let kopf = format!(
        "POST /starten HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\nOrigin: http://127.0.0.1:{p}\r\nAuthorization: Bearer {t}\r\nContent-Type: application/json\r\nX-Start-Kennung: {k}\r\nContent-Length: {n}\r\n\r\n",
        p = st.port,
        t = st.token,
        k = "0123456789abcdef0123456789abcdef",
        n = koerper.len()
    );
    browser.write_all(kopf.as_bytes()).expect("head");
    browser.write_all(koerper).expect("body");
    angekommen
        .recv_timeout(Duration::from_secs(10))
        .expect("the event reached the service");
    drei_stopps(&gesperrt);
    los.send(()).expect("go on");
    let (status, roh) = antwort(&browser, DIENST_FRIST + RAND).expect("an answer");
    dienst.join().expect("service");
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&roh));
    let v: Value = serde_json::from_slice(&roh).expect("json");
    assert_eq!(v, json!({"sitzung": "s-2"}));
}

/// The head that comes after the stops is still read, never cut off (`src/verbindung.rs`, `lesen_bis`).
#[test]
fn a_signal_while_the_head_is_read_does_not_end_its_time() {
    let gesperrt = frist::testhilfe::sperre();
    let o = Ordner::neu("kopf");
    let st = Stand::neu(&o);
    let mut browser = TcpStream::connect(("127.0.0.1", st.port)).expect("connect");
    browser
        .write_all(b"GET / HTTP/1.1\r\n")
        .expect("first line");
    drei_stopps(&gesperrt);
    browser
        .write_all(format!("Host: 127.0.0.1:{}\r\n\r\n", st.port).as_bytes())
        .expect("rest of the head");
    let (status, _) = antwort(&browser, LESE_FRIST + RAND).expect("the head after the stops");
    assert_eq!(status, 200);
}

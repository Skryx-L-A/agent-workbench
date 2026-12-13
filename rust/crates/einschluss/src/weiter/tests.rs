use std::fs;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::*;

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A short throw-away folder for a socket (the path of a Unix socket is limited to about 104 bytes).
struct Ordner(PathBuf);

impl Ordner {
    fn neu() -> Ordner {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let basis = std::env::var_os("EINSCHLUSS_TESTORT")
            .map_or_else(|| PathBuf::from("/var/tmp"), PathBuf::from);
        let pfad = basis.join(format!("ei-w-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&pfad);
        fs::create_dir_all(&pfad).expect("folder");
        Ordner(pfad)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn a(teile: &[&str]) -> Vec<String> {
    teile.iter().map(|t| (*t).to_owned()).collect()
}

/// How long the stand-in relay waits in one read before it looks at the socket again (macOS only, see [`relay_lesen`]).
#[cfg(target_os = "macos")]
const WECKFRIST: Duration = Duration::from_millis(100);

/// Prepares the relay side of a connection for [`relay_lesen`]. macOS loses the wake-up of a reader that blocks on a
/// Unix stream when the other side closes its writing half: the end is set, but the read sleeps on. Measured on the
/// Mac with a plain Unix socket, without the forwarder (a writer thread writes 3 MB and half closes through a clone):
/// 19 of 2564 and 29 of 581 runs; with nobody reading that socket during the half close 28 of 631; through the
/// forwarder 12 of 3475. In every case the end came at once with the first read after a wake-up limit. The stand-in
/// relay therefore reads with a short wake-up limit and reads again; the progress check and the total limit of the
/// test stay as they are, and a forwarder that never passes the end on still leaves the relay without an end.
fn relay_vorbereiten(v: &UnixStream) {
    #[cfg(target_os = "macos")]
    v.set_read_timeout(Some(WECKFRIST)).expect("wake-up limit");
    #[cfg(not(target_os = "macos"))]
    let _ = v;
}

/// One read of the stand-in relay: a run-out wake-up limit is not an answer, the read starts again.
fn relay_lesen(v: &mut UnixStream, puffer: &mut [u8]) -> io::Result<usize> {
    loop {
        match v.read(puffer) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            r => return r,
        }
    }
}

/// Reads the request of the stand-in relay to its end.
fn relay_frage(v: &mut UnixStream) -> Vec<u8> {
    relay_vorbereiten(v);
    let mut frage = Vec::new();
    let mut puffer = vec![0u8; 64 * 1024];
    loop {
        match relay_lesen(v, &mut puffer).expect("request") {
            0 => return frage,
            n => frage.extend_from_slice(&puffer[..n]),
        }
    }
}

/// A stand-in relay: reads until the end of the request, answers with the request in upper case and the text `|ende`.
fn relay(socket: &Path) {
    let hoerer = UnixListener::bind(socket).expect("relay socket");
    thread::spawn(move || {
        for v in hoerer.incoming() {
            let Ok(mut v) = v else { continue };
            thread::spawn(move || {
                let frage = relay_frage(&mut v);
                let mut antwort = frage.to_ascii_uppercase();
                antwort.extend_from_slice(b"|ende");
                v.write_all(&antwort).expect("answer");
            });
        }
    });
}

fn mit_forwarder(socket: &Path) -> u16 {
    let hoerer = hoeren_frei();
    let port = hoerer.local_addr().expect("addr").port();
    let socket = socket.to_path_buf();
    thread::spawn(move || leiten(&hoerer, &socket));
    port
}

fn hoeren_frei() -> TcpListener {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("free port")
}

fn frage(port: u16, daten: &[u8]) -> Vec<u8> {
    let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
    c.set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    c.write_all(daten).expect("write");
    halb_schliessen(&c);
    let mut antwort = Vec::new();
    let _ = c.read_to_end(&mut antwort);
    antwort
}

/// The half close of the client. A forwarder that closed at once (no socket) may have reset the connection before it:
/// macOS then answers ENOTCONN (measured: 40 of 40 with a pause between write and half close, 0 of 40 without). The
/// answer decides, not that call; every other error of the half close stays an abort.
fn halb_schliessen(c: &TcpStream) {
    match c.shutdown(Shutdown::Write) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotConnected => {}
        Err(e) => panic!("half close: {e:?}"),
    }
}

#[test]
fn a_request_goes_to_the_socket_and_the_answer_comes_back_after_a_half_close() {
    let o = Ordner::neu();
    let socket = o.0.join("r.sock");
    relay(&socket);
    let port = mit_forwarder(&socket);
    assert_eq!(frage(port, b"hallo"), b"HALLO|ende");
}

/// How long no byte may move in either direction before the transfer counts as stuck.
const STILLE: Duration = Duration::from_secs(20);
/// The upper limit for the whole transfer, far above the time it takes on a loaded machine.
const GESAMT: Duration = Duration::from_secs(300);

/// The byte counts of a large transfer, one per stage: what the client wrote, what the relay read, what the relay
/// wrote. The bytes the client read are counted by the reader itself.
#[derive(Default)]
struct Zaehler {
    geschrieben: AtomicUsize,
    relay_gelesen: AtomicUsize,
    relay_geschrieben: AtomicUsize,
}

impl Zaehler {
    fn summe(&self) -> usize {
        self.geschrieben.load(Ordering::SeqCst)
            + self.relay_gelesen.load(Ordering::SeqCst)
            + self.relay_geschrieben.load(Ordering::SeqCst)
    }
}

/// A stand-in relay that counts every byte it reads and writes. `strom` false: it reads to the end of the request and
/// then answers (the request in upper case and `|ende`); it converts each piece while reading, so no long quiet step
/// lies between the end of the request and the first byte of the answer. `strom` true: it answers each piece at once,
/// while the request still comes in, so both directions of the forwarder are full at the same time; `|ende` follows
/// the end of the request.
fn relay_mit_zaehler(socket: &Path, z: Arc<Zaehler>, strom: bool) {
    let hoerer = UnixListener::bind(socket).expect("relay socket");
    thread::spawn(move || {
        let Ok((mut v, _)) = hoerer.accept() else {
            return;
        };
        relay_vorbereiten(&v);
        let mut puffer = vec![0u8; 64 * 1024];
        let mut antwort = Vec::new();
        loop {
            let n = relay_lesen(&mut v, &mut puffer).expect("relay read");
            if n == 0 {
                break;
            }
            z.relay_gelesen.fetch_add(n, Ordering::SeqCst);
            let stueck = puffer[..n].to_ascii_uppercase();
            if strom {
                v.write_all(&stueck).expect("relay write");
                z.relay_geschrieben.fetch_add(n, Ordering::SeqCst);
            } else {
                antwort.extend_from_slice(&stueck);
            }
        }
        antwort.extend_from_slice(b"|ende");
        for stueck in antwort.chunks(64 * 1024) {
            v.write_all(stueck).expect("relay answer");
            z.relay_geschrieben
                .fetch_add(stueck.len(), Ordering::SeqCst);
        }
    });
}

/// Reads to the end of the answer and judges the progress, not the total time: a loaded machine may take longer than
/// `STILLE` for the whole round trip (measured 28.11.2026 on the Mac: the read ended after 20.06 s with `WouldBlock`),
/// but a forwarder that hangs moves no byte. A byte counts at every stage the forwarder sits between: when the client
/// wrote it, when the relay read it, when the relay wrote it and when the client read it. The bytes the client wrote
/// alone do not show the forwarder at work, because the kernel buffers of the TCP side can take the whole request; the
/// counts of the relay also tell in the message at which stage a transfer stopped. The read timeout of the socket is
/// short; macOS reports it as `WouldBlock`, Linux as `TimedOut`.
fn lesen_mit_fortschritt(c: &mut TcpStream, z: &Zaehler) -> Vec<u8> {
    let anfang = Instant::now();
    let mut zuletzt = Instant::now();
    let mut stand = 0usize;
    let mut antwort = Vec::new();
    let mut puffer = vec![0u8; 64 * 1024];
    let lage = |antwort: &Vec<u8>| {
        format!(
            "written {}, relay read {}, relay wrote {}, read {}",
            z.geschrieben.load(Ordering::SeqCst),
            z.relay_gelesen.load(Ordering::SeqCst),
            z.relay_geschrieben.load(Ordering::SeqCst),
            antwort.len()
        )
    };
    loop {
        match c.read(&mut puffer) {
            Ok(0) => return antwort,
            Ok(n) => antwort.extend_from_slice(&puffer[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => panic!("read: {e:?}"),
        }
        let jetzt = z.summe() + antwort.len();
        if jetzt != stand {
            stand = jetzt;
            zuletzt = Instant::now();
        }
        assert!(
            zuletzt.elapsed() < STILLE,
            "no byte moved for {STILLE:?}: {}",
            lage(&antwort)
        );
        assert!(
            anfang.elapsed() < GESAMT,
            "the transfer took longer than {GESAMT:?}: {}",
            lage(&antwort)
        );
    }
}

/// Sends 3 MB through the forwarder to a counting relay and checks the answer; the request is written from a thread.
fn grosse_uebertragung(strom: bool) {
    let o = Ordner::neu();
    let socket = o.0.join("r.sock");
    let z = Arc::new(Zaehler::default());
    relay_mit_zaehler(&socket, Arc::clone(&z), strom);
    let port = mit_forwarder(&socket);
    let daten: Vec<u8> = (0..3_000_000u32).map(|i| b'a' + (i % 23) as u8).collect();
    let mut soll = daten.to_ascii_uppercase();
    soll.extend_from_slice(b"|ende");
    let antwort = {
        let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
        c.set_read_timeout(Some(Duration::from_secs(1)))
            .expect("timeout");
        let mut schreiber = c.try_clone().expect("clone");
        let senden = daten.clone();
        let zaehler = Arc::clone(&z);
        let faden = thread::spawn(move || {
            for stueck in senden.chunks(64 * 1024) {
                schreiber.write_all(stueck).expect("write");
                zaehler
                    .geschrieben
                    .fetch_add(stueck.len(), Ordering::SeqCst);
            }
            schreiber.shutdown(Shutdown::Write).expect("half close");
        });
        let antwort = lesen_mit_fortschritt(&mut c, &z);
        faden.join().expect("writer");
        antwort
    };
    assert_eq!(antwort.len(), soll.len());
    assert!(
        antwort == soll,
        "the answer differs from the request in upper case"
    );
}

#[test]
fn a_large_request_passes_in_both_directions_unchanged() {
    // the relay answers after the end of the request: the answer cannot start before the request ends
    grosse_uebertragung(false);
}

#[test]
fn a_large_request_passes_unchanged_while_the_answer_already_flows_back() {
    // the relay answers each piece at once: both directions are full at the same time and must not block each other
    grosse_uebertragung(true);
}

#[test]
fn two_connections_at_once_do_not_mix() {
    let o = Ordner::neu();
    let socket = o.0.join("r.sock");
    relay(&socket);
    let port = mit_forwarder(&socket);
    let erste = thread::spawn(move || frage(port, b"eins"));
    let zweite = thread::spawn(move || frage(port, b"zwei"));
    assert_eq!(erste.join().expect("first"), b"EINS|ende");
    assert_eq!(zweite.join().expect("second"), b"ZWEI|ende");
}

#[test]
fn a_missing_socket_closes_the_connection_without_an_answer() {
    let o = Ordner::neu();
    let port = mit_forwarder(&o.0.join("fehlt.sock"));
    assert_eq!(frage(port, b"hallo"), b"");
}

/// The order that a loaded machine makes by chance, made on purpose: the request is written, the forwarder (no socket)
/// closes and resets the connection, and only then comes the half close. It must not abort the request, and there is
/// still no answer.
#[test]
fn a_half_close_after_the_forwarder_closed_does_not_abort() {
    let o = Ordner::neu();
    let port = mit_forwarder(&o.0.join("fehlt.sock"));
    let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
    c.set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    c.write_all(b"hallo").expect("write");
    // the end of the connection from the side of the forwarder: an end of file or a reset, never data
    let mut antwort = Vec::new();
    let _ = c.read_to_end(&mut antwort);
    assert_eq!(antwort, b"");
    halb_schliessen(&c);
}

/// How long a test of the end of a connection waits for one step, as long as the client of [`frage`] waits.
const SCHRITT: Duration = Duration::from_secs(10);

/// One read of a stand-in relay that ends at `bis`: the read wakes up every 100 ms (the lost wake-up of macOS, see
/// [`relay_vorbereiten`]) and reads again. `None` when nothing came by `bis`.
fn relay_lesen_bis(
    v: &mut UnixStream,
    puffer: &mut [u8],
    bis: Instant,
) -> Option<io::Result<usize>> {
    v.set_read_timeout(Some(Duration::from_millis(100)))
        .expect("wake-up limit");
    while Instant::now() < bis {
        match v.read(puffer) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            r => return Some(r),
        }
    }
    None
}

/// A reset of the client is an error of the direction to the relay: it must not reach the relay as the end of the
/// request, after which the relay would answer a cut request. The relay sends a greeting, the client closes with the
/// greeting unread (a close with unread data is a reset), and the relay looks at what comes after the start of the
/// request: no end that leaves the way back open. A Unix stream has no reset, so the abort shows to the relay as the end
/// of both directions at once: its answer cannot be written.
#[test]
fn a_reset_of_the_client_does_not_reach_the_relay_as_the_end_of_the_request() {
    let o = Ordner::neu();
    let socket = o.0.join("r.sock");
    let hoerer = UnixListener::bind(&socket).expect("relay socket");
    let relay = thread::spawn(move || {
        let bis = Instant::now() + SCHRITT;
        let (mut v, _) = hoerer.accept().expect("accept");
        let mut anfang = Vec::new();
        let mut puffer = [0u8; 64];
        while anfang.len() < 6 {
            match relay_lesen_bis(&mut v, &mut puffer, bis) {
                Some(Ok(n)) if n > 0 => anfang.extend_from_slice(&puffer[..n]),
                anders => panic!("start of the request: {anders:?}"),
            }
        }
        v.write_all(b"hallo").expect("greeting");
        let danach = relay_lesen_bis(&mut v, &mut puffer, bis).map(|r| r.map_err(|e| e.kind()));
        let antwort = v.write_all(b"antwort").map_err(|e| e.kind());
        (anfang, danach, antwort)
    });
    let port = mit_forwarder(&socket);
    let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
    c.set_read_timeout(Some(SCHRITT)).expect("timeout");
    c.write_all(b"anfang").expect("write");
    let mut blick = [0u8; 5];
    let bis = Instant::now() + SCHRITT;
    while c.peek(&mut blick).expect("greeting") < blick.len() {
        assert!(Instant::now() < bis, "no greeting within {SCHRITT:?}");
        thread::sleep(Duration::from_millis(5));
    }
    drop(c);
    let (anfang, danach, antwort) = relay.join().expect("relay");
    assert_eq!(anfang, b"anfang");
    assert!(danach.is_some(), "the relay saw nothing within {SCHRITT:?}");
    assert!(
        antwort.is_err(),
        "after the reset of the client the relay saw {danach:?} and could still answer"
    );
}

/// The end of the answer ends the connection: when the relay has closed its writing half, the forwarder stops reading
/// the client, so a client that stays silent holds no thread and no socket. The relay sees it as the end of the
/// request, while the client is still open.
#[test]
fn the_end_of_the_answer_frees_the_connection_while_the_client_stays_silent() {
    let o = Ordner::neu();
    let socket = o.0.join("r.sock");
    let hoerer = UnixListener::bind(&socket).expect("relay socket");
    let relay = thread::spawn(move || {
        let bis = Instant::now() + SCHRITT;
        let (mut v, _) = hoerer.accept().expect("accept");
        v.write_all(b"fertig").expect("answer");
        v.shutdown(Shutdown::Write).expect("end of the answer");
        let mut puffer = [0u8; 64];
        relay_lesen_bis(&mut v, &mut puffer, bis).map(|r| r.map_err(|e| e.kind()))
    });
    let port = mit_forwarder(&socket);
    let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
    c.set_read_timeout(Some(SCHRITT)).expect("timeout");
    let mut antwort = Vec::new();
    c.read_to_end(&mut antwort).expect("answer");
    assert_eq!(antwort, b"fertig");
    // the client stays open and silent until the relay has seen the end
    let danach = relay.join().expect("relay");
    drop(c);
    assert_eq!(
        danach,
        Some(Ok(0)),
        "the relay saw no end within {SCHRITT:?} while the client stayed silent"
    );
}

#[test]
fn the_forwarder_listens_on_the_loopback_only() {
    let hoerer = hoeren(0).expect("bind");
    assert!(hoerer.local_addr().expect("addr").ip().is_loopback());
    assert_eq!(hoerer.local_addr().expect("addr").ip(), Ipv4Addr::LOCALHOST);
}

#[test]
fn the_call_is_read_in_full_or_refused() {
    let gut = lesen(&a(&[
        "8402",
        "/run/brain/modell.sock",
        "--",
        "/bin/sh",
        "-c",
        "x",
    ]));
    assert_eq!(
        gut,
        Ok(Aufruf {
            port: 8402,
            socket: PathBuf::from("/run/brain/modell.sock"),
            programm: a(&["/bin/sh", "-c", "x"]),
        })
    );
    for schlecht in [
        a(&[]),
        a(&["8402", "/s"]),
        a(&["8402", "/s", "--"]),
        a(&["8402", "/s", "x", "prog"]),
        a(&["abc", "/s", "--", "p"]),
        a(&["70000", "/s", "--", "p"]),
        a(&["0", "/s", "--", "p"]),
        a(&["8402", "relativ.sock", "--", "p"]),
    ] {
        assert!(lesen(&schlecht).is_err(), "{schlecht:?}");
    }
}

#[test]
fn the_start_gives_the_exit_code_of_the_program() {
    // the real function, with real programs: the code is compared as text of the ExitCode
    let o = Ordner::neu();
    let socket = o.0.join("s.sock").to_string_lossy().into_owned();
    let lauf = |programm: &[&str]| {
        // a new port for each run: the forwarder of an earlier run keeps its port until the test process ends
        // (another test thread may take the port between the pick and the bind: ask again, a taken port is code 1)
        let mut ergebnis = String::new();
        for _ in 0..20 {
            let frei = hoeren_frei().local_addr().expect("addr").port().to_string();
            let mut args = a(&[&frei, &socket, "--"]);
            args.extend(a(programm));
            ergebnis = format!("{:?}", starten(&args));
            if ergebnis != format!("{:?}", ExitCode::from(PORT_FEHLER)) {
                break;
            }
        }
        ergebnis
    };
    assert_eq!(
        lauf(&["/bin/sh", "-c", "exit 0"]),
        format!("{:?}", ExitCode::from(0))
    );
    assert_eq!(
        lauf(&["/bin/sh", "-c", "exit 3"]),
        format!("{:?}", ExitCode::from(3))
    );
    assert_eq!(
        lauf(&["/bin/sh", "-c", "kill -9 $$"]),
        format!("{:?}", ExitCode::from(137))
    );
    assert_eq!(
        lauf(&["/nicht/da/programm"]),
        format!("{:?}", ExitCode::from(START_FEHLER))
    );
}

#[test]
fn the_start_refuses_a_wrong_call_and_a_taken_port() {
    assert_eq!(
        format!("{:?}", starten(&a(&["1"]))),
        format!("{:?}", ExitCode::from(AUFRUFFEHLER))
    );
    let belegt = hoeren_frei();
    let port = belegt.local_addr().expect("addr").port().to_string();
    assert_eq!(
        format!("{:?}", starten(&a(&[&port, "/s", "--", "/bin/true"]))),
        format!("{:?}", ExitCode::from(PORT_FEHLER))
    );
}

#[test]
fn the_program_runs_while_the_forwarder_already_listens() {
    // a thread asks through the forwarder after the start; a port that another test thread took in between is code 1:
    // then the whole run is made again with a new port
    let o = Ordner::neu();
    let socket = o.0.join("r.sock");
    relay(&socket);
    let socket_text = socket.to_string_lossy().into_owned();
    for _ in 0..20 {
        let frei = hoeren_frei();
        let port = frei.local_addr().expect("addr").port();
        drop(frei);
        let fragesteller = thread::spawn(move || {
            for _ in 0..200 {
                if TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok() {
                    return frage(port, b"abc");
                }
                thread::sleep(Duration::from_millis(25));
            }
            Vec::new()
        });
        let ende = starten(&a(&[
            &port.to_string(),
            &socket_text,
            "--",
            "/bin/sleep",
            "1",
        ]));
        if format!("{ende:?}") == format!("{:?}", ExitCode::from(PORT_FEHLER)) {
            continue;
        }
        assert_eq!(format!("{ende:?}"), format!("{:?}", ExitCode::from(0)));
        assert_eq!(fragesteller.join().expect("asker"), b"ABC|ende");
        return;
    }
    panic!("no free port after 20 tries");
}

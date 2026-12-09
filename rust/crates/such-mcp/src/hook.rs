//! `such-mcp hook recall --format wb [--socket <path>]` (contract `rust/spec/brain-hooks`, sections 3 and 4): the recall for a
//! harness. It reads one event on stdin, asks the socket of the session once and writes one line `{"kontext":…}`.
//!
//! The recall never blocks the harness (section 4.5): every fault ends with exit code 0, `{"kontext":null}` and one line
//! `such-mcp: <code>` on stderr; only a wrong call ends with 64. The deadline of 2000 ms from the start of the program covers
//! the read of stdin as well: the work runs in its own thread, and the main thread answers `brain.frist` when it is not done in
//! time. The process ends with `main`, so a thread that still waits for stdin or for the socket does not hold it.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::aufruf;
use crate::mac::Plattform;
use crate::recall::{self, Code};
use crate::suche::{Befrager, MAX_ANTWORT, UnixSocket};

/// The first argument of a call of a hook.
pub const AUFRUF: &str = "hook";

/// The deadline of a recall from the start of the program (section 4.5).
pub const FRIST: Duration = Duration::from_millis(2000);

/// The own limit of the socket, only so that the worker thread ends: twice the deadline, so that a silent socket always ends
/// with `brain.frist` and never races it with `brain.socket` (the socket counts from the connect, after the start).
const SOCKET_GRENZE: Duration = Duration::from_millis(4000);

/// The exit code of a wrong call (`EX_USAGE`).
pub const EXIT_USAGE: u8 = 64;

/// The socket of a valid call of `hook recall --format wb`, for the platform; `None` is a wrong call. The options stand in any
/// order: `--format` exactly once with `wb`, `--socket` at most once (under macOS and Windows required, as for the MCP server).
#[must_use]
pub fn aufruf(plattform: Plattform, args: &[OsString]) -> Option<PathBuf> {
    let [hook, art, rest @ ..] = args else {
        return None;
    };
    if hook.to_str()? != AUFRUF || art.to_str()? != "recall" {
        return None;
    }
    let (mut format, mut socket) = (None, None);
    for paar in rest.chunks(2) {
        let [name, wert] = paar else {
            return None;
        };
        let platz = match name.to_str()? {
            "--format" => &mut format,
            "--socket" => &mut socket,
            _ => return None,
        };
        if platz.replace(wert).is_some() {
            return None;
        }
    }
    if format?.to_str()? != "wb" {
        return None;
    }
    let mehr: Vec<OsString> = socket
        .map(|s| vec![OsString::from("--socket"), s.clone()])
        .unwrap_or_default();
    aufruf::socket_pfad_fuer(plattform, &mehr)
}

/// The result of the work: the text for the model and the code of a fault.
type Ergebnis = (Option<String>, Option<Code>);

/// The work without the deadline: read stdin up to its limit, check it, ask once, choose the hits.
fn arbeit(eingabe: &mut impl Read, socket: &impl Befrager) -> Ergebnis {
    let mut bytes = Vec::new();
    let grenze = u64::try_from(recall::MAX_EINGABE + 1).unwrap_or(u64::MAX);
    if eingabe.take(grenze).read_to_end(&mut bytes).is_err() {
        return (None, Some(Code::Eingabe));
    }
    let text = match recall::eingabe(&bytes) {
        Ok(t) => t,
        Err(c) => return (None, Some(c)),
    };
    let frage = recall::frage(&text);
    if frage.is_empty() {
        return (None, None);
    }
    let Ok(antwort) = socket.frage(&recall::anfrage(frage)) else {
        return (None, Some(Code::Socket));
    };
    match recall::kontext(&antwort) {
        Ok(k) => (k, None),
        Err(c) => (None, Some(c)),
    }
}

/// The work under the deadline `ende`: `brain.frist` when it is not done by then.
fn mit_frist<E, B>(eingabe: E, socket: B, ende: Instant) -> Ergebnis
where
    E: Read + Send + 'static,
    B: Befrager + Send + 'static,
{
    let (sender, empfaenger) = mpsc::channel();
    thread::spawn(move || {
        let mut eingabe = eingabe;
        let _ = sender.send(arbeit(&mut eingabe, &socket));
    });
    empfaenger
        .recv_timeout(ende.saturating_duration_since(Instant::now()))
        .unwrap_or((None, Some(Code::Frist)))
}

/// Stdout and stderr of a result.
fn ausgabe(ergebnis: &Ergebnis) -> (String, String) {
    let (kontext, code) = ergebnis;
    let fehler = code.map_or_else(String::new, |c| format!("such-mcp: {}\n", c.name()));
    (recall::zeile(kontext.as_deref()), fehler)
}

/// Runs `hook` with the arguments after the program name, `start` being the start of the program; returns the exit code. A
/// failing write changes nothing (the hook never blocks).
#[must_use]
pub fn ausfuehren(args: &[OsString], start: Instant) -> u8 {
    let Some(pfad) = aufruf(Plattform::AKTUELL, args) else {
        let _ = io::stderr()
            .lock()
            .write_all(format!("such-mcp: {}\n", Code::Aufruf.name()).as_bytes());
        return EXIT_USAGE;
    };
    let ende = start + FRIST;
    let socket = UnixSocket::mit_grenzen(pfad, SOCKET_GRENZE, MAX_ANTWORT);
    let ergebnis = mit_frist(io::stdin(), socket, ende);
    let (aus, fehler) = ausgabe(&ergebnis);
    let _ = io::stdout().lock().write_all(aus.as_bytes());
    let _ = io::stderr().lock().write_all(fehler.as_bytes());
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suche::Unerreichbar;
    use std::sync::{Arc, Mutex};

    fn a(p: Plattform, teile: &[&str]) -> Option<PathBuf> {
        let v: Vec<OsString> = teile.iter().map(OsString::from).collect();
        aufruf(p, &v)
    }

    #[test]
    fn aufrufe() {
        let fest = Some(PathBuf::from("/run/brain/such.sock"));
        assert_eq!(
            a(Plattform::Linux, &["hook", "recall", "--format", "wb"]),
            fest
        );
        assert_eq!(
            a(
                Plattform::Linux,
                &["hook", "recall", "--socket", "/s", "--format", "wb"]
            ),
            Some(PathBuf::from("/s"))
        );
        assert_eq!(
            a(Plattform::MacOs, &["hook", "recall", "--format", "wb"]),
            None
        );
        assert_eq!(
            a(
                Plattform::MacOs,
                &["hook", "recall", "--format", "wb", "--socket", "/tmp/s"]
            ),
            Some(PathBuf::from("/tmp/s"))
        );
        for falsch in [
            &["hook"][..],
            &["hook", "recall"],
            &["hook", "fallen", "--format", "wb"],
            &["Hook", "recall", "--format", "wb"],
            &["hook", "recall", "--format", "copilot"],
            &["hook", "recall", "--format"],
            &["hook", "recall", "--format", "wb", "x"],
            &["hook", "recall", "--format", "wb", "--format", "wb"],
            &[
                "hook", "recall", "--format", "wb", "--socket", "/a", "--socket", "/b",
            ],
            &["hook", "recall", "--format", "wb", "--socket", ""],
            &["hook", "recall", "--socket", "/s"],
            &["hook", "recall", "--format", "wb", "--k", "3"],
        ] {
            assert_eq!(a(Plattform::Linux, falsch), None, "{falsch:?}");
        }
    }

    /// A socket that records the request and gives a fixed answer, or none, or waits.
    #[derive(Clone)]
    struct Attrappe {
        antwort: Option<String>,
        warten: Duration,
        zeilen: Arc<Mutex<Vec<String>>>,
    }

    impl Attrappe {
        fn mit(antwort: Option<&str>, warten: Duration) -> Self {
            Self {
                antwort: antwort.map(str::to_owned),
                warten,
                zeilen: Arc::default(),
            }
        }
    }

    impl Befrager for Attrappe {
        fn frage(&self, zeile: &str) -> Result<String, Unerreichbar> {
            self.zeilen.lock().expect("lock").push(zeile.to_owned());
            thread::sleep(self.warten);
            self.antwort.clone().ok_or(Unerreichbar)
        }
    }

    const GUELTIG: &str =
        "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\" presse \"}";
    const TREFFER: &str =
        "{\"hits\":[{\"title\":\"T\",\"snippet\":\"S\",\"cosine\":0.7}],\"gesperrt\":1}";

    fn lauf(eingabe: &str, s: &Attrappe, frist: Duration) -> (String, String) {
        let ende = Instant::now() + frist;
        ausgabe(&mit_frist(
            io::Cursor::new(eingabe.as_bytes().to_vec()),
            s.clone(),
            ende,
        ))
    }

    #[test]
    fn ablauf() {
        let lang = Duration::from_secs(5);
        let s = Attrappe::mit(Some(TREFFER), Duration::ZERO);
        assert_eq!(
            lauf(GUELTIG, &s, lang),
            ("{\"kontext\":\"- T: S\"}\n".to_owned(), String::new())
        );
        assert_eq!(
            s.zeilen.lock().expect("lock").as_slice(),
            ["{\"op\":\"search\",\"query\":\"presse\",\"k\":4}"]
        );
        let nichts = "{\"kontext\":null}\n".to_owned();
        let s = Attrappe::mit(None, Duration::ZERO);
        assert_eq!(
            lauf(GUELTIG, &s, lang),
            (nichts.clone(), "such-mcp: brain.socket\n".to_owned())
        );
        let s = Attrappe::mit(Some("{\"error\":\"unreadable\"}"), Duration::ZERO);
        assert_eq!(
            lauf(GUELTIG, &s, lang),
            (nichts.clone(), "such-mcp: brain.antwort\n".to_owned())
        );
        let s = Attrappe::mit(Some(TREFFER), Duration::ZERO);
        assert_eq!(
            lauf("{", &s, lang),
            (nichts.clone(), "such-mcp: brain.eingabe\n".to_owned())
        );
        assert!(s.zeilen.lock().expect("lock").is_empty());
        let leer = "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\"  \"}";
        assert_eq!(lauf(leer, &s, lang), (nichts.clone(), String::new()));
        assert!(s.zeilen.lock().expect("lock").is_empty());
        let s = Attrappe::mit(Some("{\"hits\":[]}"), Duration::ZERO);
        assert_eq!(lauf(GUELTIG, &s, lang), (nichts, String::new()));
    }

    #[test]
    fn frist_gilt() {
        let s = Attrappe::mit(Some(TREFFER), Duration::from_secs(3));
        let start = Instant::now();
        let (aus, fehler) = lauf(GUELTIG, &s, Duration::from_millis(300));
        assert!(
            start.elapsed() < Duration::from_millis(1500),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(
            (aus.as_str(), fehler.as_str()),
            ("{\"kontext\":null}\n", "such-mcp: brain.frist\n")
        );
        let s = Attrappe::mit(Some(TREFFER), Duration::from_millis(50));
        assert_eq!(lauf(GUELTIG, &s, Duration::from_secs(3)).1, "");
    }

    /// A reader that never ends, as a stdin held open.
    struct Offen;

    impl Read for Offen {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            thread::sleep(Duration::from_secs(10));
            Ok(0)
        }
    }

    /// A reader that fails.
    struct Kaputt;

    impl Read for Kaputt {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("kaputt"))
        }
    }

    #[test]
    fn stdin_offen_und_kaputt() {
        let s = Attrappe::mit(Some(TREFFER), Duration::ZERO);
        let start = Instant::now();
        let e = mit_frist(
            Offen,
            s.clone(),
            Instant::now() + Duration::from_millis(200),
        );
        assert!(start.elapsed() < Duration::from_millis(1500));
        assert_eq!(e, (None, Some(Code::Frist)));
        let e = mit_frist(Kaputt, s, Instant::now() + Duration::from_secs(3));
        assert_eq!(e, (None, Some(Code::Eingabe)));
    }

    #[test]
    fn grenze_der_eingabe() {
        let s = Attrappe::mit(Some(TREFFER), Duration::ZERO);
        let gross = vec![b' '; recall::MAX_EINGABE + 1];
        let e = mit_frist(
            io::Cursor::new(gross),
            s.clone(),
            Instant::now() + Duration::from_secs(3),
        );
        assert_eq!(e, (None, Some(Code::EingabeGross)));
        let mut genau = GUELTIG.as_bytes().to_vec();
        genau.resize(recall::MAX_EINGABE, b' ');
        let e = mit_frist(
            io::Cursor::new(genau),
            s,
            Instant::now() + Duration::from_secs(3),
        );
        assert_eq!(e, (Some("- T: S".to_owned()), None));
    }
}

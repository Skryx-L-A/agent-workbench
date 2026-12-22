//! Helpers of the integration tests: throw-away folders, the visible cases, a scripted target, a target on the loopback
//! (the stand-in of section 12), and the program as a process. No test talks to a real target or uses a real key.
//!
//! The parts of Unix (the stand-in of the holder, the socket pair, the socket of the program, signals, modes) stand under
//! `cfg(unix)`; the rest is built for both systems (contract 8, OPEN 41). Under Windows a throw-away folder, its key file and
//! its protocol folder are own entries with the protected list of `winsys` (section 17a.7), and the pair of the harness is a
//! connection on the loopback, as the entrance there is TCP.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use modellweg::betrieb::Server;
use modellweg::betriebsart::openai_lokal::Optionen;
use modellweg::dienst::{Dienst, Lage};
use modellweg::schluessel;
use modellweg::ziel::{Verbinder, Verbindung, Ziel, Zielfehler};
use serde_json::Value;

/// A stand-in of the holder: a Unix socket in a folder 0700, the socket 0600 of the own uid, so the check of the
/// counterparty of the model path runs against it as against the real one. It takes one request per connection, answers
/// it with scripted lines (each with the `id` of the request) and keeps every line it received.
///
/// It is the analogue of [`Attrappe`] for the holder path; the whole holder itself is driven in `halterweg.rs`.
#[cfg(unix)]
pub struct Halterattrappe {
    pfad: PathBuf,
    antwort: Vec<String>,
    empfangen: Arc<Mutex<Vec<String>>>,
    schluss: Arc<Mutex<Option<Vec<String>>>>,
}

#[cfg(unix)]
impl Halterattrappe {
    /// A stand-in in the folder `halter` of `w`. `antwort` are the lines it sends per request, with `<ID>` where the
    /// `id` of the request goes.
    pub fn neu(w: &Wegwerf, antwort: Vec<String>) -> Self {
        Self::neu_in(&w.pfad("halter"), antwort)
    }

    /// A stand-in in the folder `ordner` (made 0700 if it is missing), as `halter.sock`.
    pub fn neu_in(ordner: &Path, antwort: Vec<String>) -> Self {
        let ordner = ordner.to_path_buf();
        fs::create_dir_all(&ordner).expect("holder folder");
        fs::set_permissions(&ordner, fs::Permissions::from_mode(0o700)).expect("chmod");
        let pfad = ordner.join("halter.sock");
        let _ = fs::remove_file(&pfad);
        let horcher = std::os::unix::net::UnixListener::bind(&pfad).expect("bind");
        fs::set_permissions(&pfad, fs::Permissions::from_mode(0o600)).expect("chmod");
        let empfangen = Arc::new(Mutex::new(Vec::new()));
        let e = Arc::clone(&empfangen);
        let a = antwort.clone();
        let schluss: Arc<Mutex<Option<Vec<String>>>> = Arc::new(Mutex::new(None));
        let s = Arc::clone(&schluss);
        std::thread::spawn(move || {
            for strom in horcher.incoming() {
                let Ok(mut strom) = strom else { break };
                let e = Arc::clone(&e);
                let a = a.clone();
                let s = Arc::clone(&s);
                std::thread::spawn(move || {
                    let _ = strom.set_read_timeout(Some(FRIST));
                    let mut leser = BufReader::new(strom.try_clone().expect("clone"));
                    // The lines go out from a thread of their own, in order, so that the stand-in reads the next line
                    // of the bridge (such as `strom.ende`) while many lines `teil` still wait to go out, as the holder
                    // does.
                    let (raus, schreiber) = mpsc::channel::<String>();
                    std::thread::spawn(move || {
                        for z in schreiber {
                            if strom.write_all(z.as_bytes()).is_err()
                                || strom.write_all(b"\n").is_err()
                            {
                                return;
                            }
                        }
                    });
                    let mut erste = true;
                    loop {
                        let mut zeile = String::new();
                        match leser.read_line(&mut zeile) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {}
                        }
                        let zeile = zeile.trim_end_matches('\n').to_owned();
                        if zeile.is_empty() {
                            break;
                        }
                        let id = serde_json::from_str::<Value>(&zeile)
                            .ok()
                            .and_then(|v| v.get("id").map(ToString::to_string))
                            .unwrap_or_else(|| "1".to_owned());
                        let ende = zeile.contains("\"op\":\"strom.ende\"");
                        e.lock().expect("lock").push(zeile);
                        if erste {
                            erste = false;
                            for z in &a {
                                // A writer that is gone means the bridge closed; the lines it
                                // still sent before its end are read and kept all the same.
                                let _ = raus.send(z.replace("<ID>", &id));
                            }
                        } else if ende {
                            // The holder answers `strom.ende` of the bridge with his own `ende` (holder contract,
                            // section 4): after it the connection takes requests again. A test may set the lines
                            // he sends instead (`schluss_setzen`), such as the last parts of the target before `ende`.
                            let schluss = s.lock().expect("lock").clone().unwrap_or_else(|| {
                                vec![r#"{"art":"ende","fassung":1,"id":<ID>,"ok":true}"#.to_owned()]
                            });
                            for z in &schluss {
                                // A writer that is gone means the bridge closed; the lines it
                                // still sent before its end are read and kept all the same.
                                let _ = raus.send(z.replace("<ID>", &id));
                            }
                        }
                    }
                });
            }
        });
        Self {
            pfad,
            antwort,
            empfangen,
            schluss,
        }
    }

    /// The lines the stand-in sends after `strom.ende`, in place of the single `ende` (with `<ID>` for the `id`).
    pub fn schluss_setzen(&self, zeilen: Vec<String>) {
        *self.schluss.lock().expect("lock") = Some(zeilen);
    }

    /// A stand-in that answers nothing at all (a holder that keeps the connection and stays silent).
    pub fn stumm(w: &Wegwerf) -> Self {
        Self::neu(w, Vec::new())
    }

    pub fn pfad(&self) -> PathBuf {
        self.pfad.clone()
    }

    /// Every line the stand-in received, in order.
    pub fn empfangen(&self) -> Vec<String> {
        self.empfangen.lock().expect("lock").clone()
    }

    /// The lines it answers with.
    pub fn antwort(&self) -> &[String] {
        &self.antwort
    }
}

/// The invented test key of the cases.
pub const SCHLUESSEL: &str = "mw-testschluessel-7f3a9c0e5b2d4618";
/// The model of the cases.
pub const MODELL: &str = "lokal-beispiel/modell-a";
/// The time of every line written through the library (2026-11-20T15:00:00.000Z).
pub const ZEIT: i64 = 1_795_186_800_000;
/// Deadline of every wait in a test, so that a wrong program fails the test instead of hanging it.
pub const FRIST: Duration = Duration::from_secs(10);

/// The certificate of the run in the tests (an invented value of the form `^wbs_[A-Za-z0-9_-]{43}$`, contract 8, section 17a.3).
pub const SCHEIN: &str = "wbs_scheinscheinscheinscheinscheinscheinscheins";

/// [`SCHEIN`] as the value the service checks.
pub fn schein() -> modellweg::schein::Schein {
    modellweg::schein::Schein::aus(std::ffi::OsStr::new(SCHEIN))
        .expect("the form of the certificate")
}

/// The request `roh` with the head `authorization: Bearer <SCHEIN>` after its first line, unless it carries a head
/// `authorization` or `x-api-key` already (then it stays as it is). For a service with a certificate, which under Windows every
/// started program has; a request without a first line stays as it is.
pub fn angemeldet(roh: &[u8]) -> Vec<u8> {
    let Some(ende) = roh.windows(2).position(|w| w == b"\r\n") else {
        return roh.to_vec();
    };
    let kopf_ende = roh
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(roh.len());
    let kopf = String::from_utf8_lossy(&roh[..kopf_ende]).to_ascii_lowercase();
    if kopf.contains("\r\nauthorization:") || kopf.contains("\r\nx-api-key:") {
        return roh.to_vec();
    }
    let mut v = roh[..ende + 2].to_vec();
    v.extend_from_slice(format!("authorization: Bearer {SCHEIN}\r\n").as_bytes());
    v.extend_from_slice(&roh[ende + 2..]);
    v
}

/// Held while a test makes a socket pair or starts a child. macOS has no `SOCK_CLOEXEC`: std makes the pair and marks
/// both ends close-on-exec in a second step, and so it does with the pipes of a child. A child that another test of the
/// same program starts in between inherits the descriptor and keeps it open until it ends. After the harness shut its
/// writing half down, `shutdown` of the service does not end the read of the harness on macOS; only the close of every
/// copy does. So the harness of a torn-down request waited for the end of a foreign child (measured: the service done
/// after 7 ms, the end at the harness only when the copy closed after 2517 ms). Under Linux both steps are one.
///
/// Since the program ends its start with exit 78 under macOS when it inherits a Unix socket from descriptor 3 on, such a
/// copy is no longer a delay but a red test. So in a test program that starts the program, every Unix socket made in the
/// process (`paar`, `verbinden`, a bind or accept of the library) and every start (`starte`) goes through this lock. A
/// program that makes such sockets but starts no child needs no lock.
static ERBSPERRE: Mutex<()> = Mutex::new(());

/// Runs `f` while no descriptor of a test is half made and no child is being started.
pub fn ohne_erben<T>(f: impl FnOnce() -> T) -> T {
    let _sperre = ERBSPERRE.lock().unwrap_or_else(PoisonError::into_inner);
    f()
}

/// A socket pair whose ends no child of another test inherits.
#[cfg(unix)]
pub fn paar() -> (UnixStream, UnixStream) {
    ohne_erben(|| UnixStream::pair().expect("pair"))
}

/// The pair of the harness under Windows: a connection on the loopback (the entrance there is TCP, `betrieb::Harness`),
/// the first end for the harness, the second for the service.
#[cfg(windows)]
pub fn paar() -> (TcpStream, TcpStream) {
    ohne_erben(|| {
        let horcher = TcpListener::bind("127.0.0.1:0").expect("bind the pair");
        let harness =
            TcpStream::connect(horcher.local_addr().expect("address")).expect("connect the pair");
        let (dienst, _) = horcher.accept().expect("accept the pair");
        (harness, dienst)
    })
}

/// Starts `cmd` while no descriptor of another test is half made.
///
/// # Errors
/// The error of `spawn`.
pub fn starte(cmd: &mut Command) -> io::Result<Child> {
    ohne_erben(|| cmd.spawn())
}

/// A folder below the resolved `/tmp` (short, so a socket path fits into 107 bytes), removed when dropped. The base is
/// resolved (`canonicalize`), because step 7 of the contract refuses a socket path with a link in any of its parts and
/// `/tmp` is a link on macOS. Under Windows the base is the long path of the folder of temporary files ([`basis`]).
pub struct Wegwerf(PathBuf);

/// The base of the throw-away folders.
#[cfg(unix)]
fn basis() -> PathBuf {
    fs::canonicalize("/tmp").expect("the base of the tests")
}

/// The base of the throw-away folders under Windows: the long path of the folder of temporary files, without the prefix
/// `\\?\`, because a key file must not be reached over a short name (section 17a.7) and a path of the call has the form of a
/// drive letter (section 17a.3).
#[cfg(windows)]
fn basis() -> PathBuf {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_FLAG_BACKUP_SEMANTICS: open a folder
    let griff = fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x0200_0000)
        .open(std::env::temp_dir())
        .expect("temp folder");
    let lang = winsys::kanonisch(&griff).expect("canonical temp folder");
    PathBuf::from(lang.strip_prefix(r"\\?\").expect("prefix"))
}

/// A folder of the own user only: mode 0700.
#[cfg(unix)]
fn eigener_ordner(pfad: &Path) {
    fs::create_dir_all(pfad).expect("create the folder");
    fs::set_permissions(pfad, fs::Permissions::from_mode(0o700)).expect("chmod");
}

/// A folder of the own user only under Windows: made with the protected list of `winsys`, unless it is there.
#[cfg(windows)]
fn eigener_ordner(pfad: &Path) {
    if !pfad.is_dir() {
        drop(winsys::eigen_anlegen(pfad, winsys::Art::Ordner).expect("own folder"));
    }
}

impl Wegwerf {
    pub fn neu(name: &str) -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let pfad = basis().join(format!("mw-{}-{nummer}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&pfad);
        eigener_ordner(&pfad);
        Self(pfad)
    }

    pub fn pfad(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn ordner(&self) -> &Path {
        &self.0
    }

    /// A key file with mode 0600.
    #[cfg(unix)]
    pub fn schluessel(&self, inhalt: &[u8]) -> PathBuf {
        let p = self.pfad("schluessel");
        fs::write(&p, inhalt).expect("write the key file");
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).expect("chmod");
        p
    }

    /// A key file of the own user under Windows: made new with the protected list of `winsys` (section 17a.7).
    #[cfg(windows)]
    pub fn schluessel(&self, inhalt: &[u8]) -> PathBuf {
        let p = self.pfad("schluessel");
        let _ = fs::remove_file(&p);
        let mut datei = winsys::eigen_anlegen(&p, winsys::Art::Datei).expect("own key file");
        datei.write_all(inhalt).expect("write the key file");
        p
    }

    /// The protocol folder `protokoll` (made on first use).
    pub fn protokoll(&self) -> PathBuf {
        let p = self.pfad("protokoll");
        // Rights of its own, whatever the umask of the process is (until 27.11.2026 a bind set it to 0177 for a moment).
        eigener_ordner(&p);
        p
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A file of the visible cases.
pub fn fall_datei(name: &str) -> Value {
    let pfad = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/modellweg/faelle")
        .join(name);
    serde_json::from_slice(&fs::read(&pfad).expect("read the case file"))
        .expect("case file is JSON")
}

/// The bytes of a text of the cases (latin1: each character is one byte).
pub fn latin1(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| u8::try_from(u32::from(c)).expect("latin1"))
        .collect()
}

pub fn text(v: &Value) -> &str {
    v.as_str().expect("text")
}

/// The bytes one connection got.
pub type Puffer = Arc<Mutex<Vec<u8>>>;

/// A target that answers from a script: each connection records what it got and hands out the prepared parts, one per read.
#[derive(Clone, Default)]
pub struct Skript {
    pub antwort: Vec<Vec<u8>>,
    pub gesehen: Arc<Mutex<Vec<Puffer>>>,
    pub verbunden: Arc<AtomicUsize>,
    /// While closed, every connection waits (to hold requests in work).
    pub tor: Option<Arc<(Mutex<bool>, Condvar)>>,
    /// The first read fails with this kind.
    pub lesefehler: Option<io::ErrorKind>,
    /// No connection at all (`mw.ziel_nicht_erreichbar`).
    pub unerreichbar: bool,
    /// After the prepared parts the stream breaks instead of ending.
    pub abbruch_am_ende: bool,
    /// After the first part each connection waits until it is torn down (or `alle_freigeben`), then breaks.
    pub haengen: bool,
    pub haenger: Arc<Mutex<Vec<Tor>>>,
    /// After the prepared parts each read times out until this gate opens, then the stream ends (a switched
    /// connection that stays open; shared by every clone, so it can be set after the start).
    pub am_ende: Arc<Mutex<Option<Tor>>>,
}

impl Skript {
    pub fn antwortet(teile: Vec<Vec<u8>>) -> Self {
        Self {
            antwort: teile,
            ..Self::default()
        }
    }

    pub fn ok() -> Self {
        Self::antwortet(vec![
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{}".to_vec(),
        ])
    }

    pub fn gesehen(&self) -> Vec<Vec<u8>> {
        self.gesehen
            .lock()
            .expect("lock")
            .iter()
            .map(|b| b.lock().expect("lock").clone())
            .collect()
    }

    /// Opens the gate of every hanging connection.
    pub fn alle_freigeben(&self) {
        for t in self.haenger.lock().expect("lock").iter() {
            oeffne(t);
        }
    }

    pub fn oeffnen(&self) {
        if let Some(tor) = &self.tor {
            *tor.0.lock().expect("lock") = true;
            tor.1.notify_all();
        }
    }
}

/// A gate one thread waits at.
pub type Tor = Arc<(Mutex<bool>, Condvar)>;

fn oeffne(tor: &Tor) {
    *tor.0.lock().expect("lock") = true;
    tor.1.notify_all();
}

struct MemStrom {
    lesen: VecDeque<io::Result<Vec<u8>>>,
    geschrieben: Arc<Mutex<Vec<u8>>>,
    haenger: Option<Tor>,
    gelesen: usize,
    am_ende: Option<Tor>,
}

impl Read for MemStrom {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.gelesen += 1;
        if let Some(tor) = &self.haenger
            && self.gelesen > 1
        {
            let mut offen = tor.0.lock().expect("lock");
            while !*offen {
                offen = tor.1.wait(offen).expect("wait");
            }
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        match self.lesen.pop_front() {
            None => match &self.am_ende {
                Some(tor) if !*tor.0.lock().expect("lock") => {
                    std::thread::sleep(Duration::from_millis(2));
                    Err(io::ErrorKind::TimedOut.into())
                }
                _ => Ok(0),
            },
            Some(Err(e)) => Err(e),
            Some(Ok(mut t)) => {
                let n = t.len().min(buf.len());
                buf[..n].copy_from_slice(&t[..n]);
                if n < t.len() {
                    self.lesen.push_front(Ok(t.split_off(n)));
                }
                Ok(n)
            }
        }
    }
}

impl Write for MemStrom {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.geschrieben
            .lock()
            .expect("lock")
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Verbinder for Skript {
    fn verbinde(&self) -> Result<Verbindung, Zielfehler> {
        self.verbunden.fetch_add(1, Ordering::SeqCst);
        if let Some(tor) = &self.tor {
            let mut offen = tor.0.lock().expect("lock");
            while !*offen {
                offen = tor.1.wait(offen).expect("wait");
            }
        }
        if self.unerreichbar {
            return Err(Zielfehler::NichtErreichbar);
        }
        let geschrieben = Arc::new(Mutex::new(Vec::new()));
        self.gesehen
            .lock()
            .expect("lock")
            .push(Arc::clone(&geschrieben));
        let mut lesen: VecDeque<io::Result<Vec<u8>>> =
            self.antwort.iter().cloned().map(Ok).collect();
        if let Some(kind) = self.lesefehler {
            lesen.push_front(Err(kind.into()));
        }
        if self.abbruch_am_ende {
            lesen.push_back(Err(io::ErrorKind::ConnectionReset.into()));
        }
        let haenger: Option<Tor> = self
            .haengen
            .then(|| Arc::new((Mutex::new(false), Condvar::new())));
        if let Some(t) = &haenger {
            self.haenger.lock().expect("lock").push(Arc::clone(t));
        }
        let fuer_abriss = haenger.clone();
        Ok(Verbindung {
            strom: Box::new(MemStrom {
                lesen,
                geschrieben,
                haenger,
                gelesen: 0,
                am_ende: self.am_ende.lock().expect("lock").clone(),
            }),
            abreissen: Box::new(move || {
                if let Some(t) = &fuer_abriss {
                    oeffne(t);
                }
            }),
            lesefrist: Box::new(|_| {}),
        })
    }
}

/// A service for the cases: the given target and model, the key file with `schluessel`, the protocol folder of `w`.
pub fn dienst(
    w: &Wegwerf,
    ziel: &str,
    modell: &str,
    schluessel: &str,
    verbinder: Box<dyn Verbinder>,
) -> Arc<Dienst> {
    dienst_mit(w, ziel, modell, schluessel, verbinder, None)
}

/// As [`dienst`], with the admin switch `--protokoll-pfad-voll` on (the whole path in the field `pfad`).
pub fn dienst_pfad_voll(
    w: &Wegwerf,
    ziel: &str,
    modell: &str,
    schluessel: &str,
    verbinder: Box<dyn Verbinder>,
) -> Arc<Dienst> {
    dienst_voll(w, ziel, modell, schluessel, verbinder, None, true, None)
}

/// As [`dienst`], with the certificate [`SCHEIN`] that every request must carry (contract 8, section 17a.3).
pub fn dienst_mit_schein(
    w: &Wegwerf,
    ziel: &str,
    modell: &str,
    schluessel: &str,
    verbinder: Box<dyn Verbinder>,
) -> Arc<Dienst> {
    dienst_voll(
        w,
        ziel,
        modell,
        schluessel,
        verbinder,
        None,
        false,
        Some(schein()),
    )
}

/// As [`dienst`], with the marker count of a trial run.
pub fn dienst_mit(
    w: &Wegwerf,
    ziel: &str,
    modell: &str,
    schluessel: &str,
    verbinder: Box<dyn Verbinder>,
    probelauf: Option<modellweg::probelauf::Zaehlung>,
) -> Arc<Dienst> {
    dienst_voll(
        w, ziel, modell, schluessel, verbinder, probelauf, false, None,
    )
}

/// As [`dienst_mit`], with the switch for the whole path and the certificate.
#[allow(
    clippy::too_many_arguments,
    reason = "the helper of the helpers above; each argument is one field of the situation"
)]
fn dienst_voll(
    w: &Wegwerf,
    ziel: &str,
    modell: &str,
    schluessel: &str,
    verbinder: Box<dyn Verbinder>,
    probelauf: Option<modellweg::probelauf::Zaehlung>,
    pfad_voll: bool,
    schein: Option<modellweg::schein::Schein>,
) -> Arc<Dienst> {
    let datei = w.schluessel(format!("{schluessel}\n").as_bytes());
    #[cfg(unix)]
    let schluessel =
        schluessel::lies(&datei, rustix::process::getuid().as_raw()).expect("key file");
    #[cfg(windows)]
    let schluessel = schluessel::lies(&datei).expect("key file");
    let lage = Lage {
        art: Optionen {
            ziel: Ziel::lies(ziel).expect("target"),
            modell: modell.to_owned(),
            schluessel_datei: Some(datei),
            halter_ziel: None,
        },
        sitzung: "s-2".to_owned(),
        route: "lokal-beispiel".to_owned(),
        protokoll: w.protokoll(),
        schluessel: Some(schluessel),
        halter: None,
        probelauf,
        pfad_voll,
        schein,
    };
    Arc::new(Dienst::neu(lage, verbinder, Box::new(|| ZEIT)))
}

/// Sends one request through `bediene` and returns all bytes of the answer up to the end of the connection.
pub fn anfrage<D, T>(d: &D, roh: &[u8]) -> Vec<u8>
where
    D: std::ops::Deref<Target = T>,
    T: Server + ?Sized,
{
    let (mut harness, modellweg) = paar();
    harness.set_read_timeout(Some(FRIST)).expect("timeout");
    let roh = roh.to_vec();
    let schreiber = std::thread::spawn(move || {
        let _ = harness.write_all(&roh);
        let _ = harness.shutdown(std::net::Shutdown::Write);
        let mut antwort = Vec::new();
        let _ = harness.read_to_end(&mut antwort);
        antwort
    });
    d.bediene(modellweg);
    schreiber.join().expect("harness thread")
}

/// An answer to the harness, taken apart: status, fields (lower-case names) and body. A `chunked` body stands here
/// without its framing; `abgeschlossen` says whether it ended with the last chunk (always `true` for another framing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antwort {
    pub status: u16,
    pub kopf: Vec<(String, String)>,
    pub koerper: Vec<u8>,
    pub abgeschlossen: bool,
}

/// The data of a `chunked` body and whether the last chunk came. A broken chunk ends the data where it breaks.
pub fn entstuecken(mut roh: &[u8]) -> (Vec<u8>, bool) {
    let mut daten = Vec::new();
    loop {
        let Some(zeile) = roh.windows(2).position(|w| w == b"\r\n") else {
            return (daten, false);
        };
        let groesse = std::str::from_utf8(&roh[..zeile])
            .ok()
            .and_then(|t| usize::from_str_radix(t.split(';').next().unwrap_or(t).trim(), 16).ok())
            .unwrap_or_else(|| {
                panic!(
                    "chunk size line {:?}",
                    String::from_utf8_lossy(&roh[..zeile])
                )
            });
        roh = &roh[zeile + 2..];
        if groesse == 0 {
            return (daten, roh.starts_with(b"\r\n"));
        }
        if roh.len() < groesse + 2 {
            daten.extend_from_slice(&roh[..groesse.min(roh.len())]);
            return (daten, false);
        }
        assert_eq!(&roh[groesse..groesse + 2], b"\r\n", "end of a chunk");
        daten.extend_from_slice(&roh[..groesse]);
        roh = &roh[groesse + 2..];
    }
}

impl Antwort {
    pub fn lies(bytes: &[u8]) -> Self {
        let ende = bytes
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .unwrap_or_else(|| panic!("no head in {:?}", String::from_utf8_lossy(bytes)));
        let kopf = String::from_utf8(bytes[..ende].to_vec()).expect("ascii head");
        let mut zeilen = kopf.split("\r\n");
        let start = zeilen.next().expect("status line");
        assert!(start.starts_with("HTTP/1.1 "), "{start}");
        let status = start[9..12].parse().expect("status");
        let kopf = zeilen
            .map(|z| {
                let (n, w) = z.split_once(':').expect("field");
                (n.to_ascii_lowercase(), w.trim().to_owned())
            })
            .collect::<Vec<(String, String)>>();
        let roh = &bytes[ende + 4..];
        let stueckweise = kopf
            .iter()
            .any(|(n, w)| n == "transfer-encoding" && w.eq_ignore_ascii_case("chunked"));
        let (koerper, abgeschlossen) = if stueckweise {
            entstuecken(roh)
        } else {
            (roh.to_vec(), true)
        };
        Self {
            status,
            kopf,
            koerper,
            abgeschlossen,
        }
    }

    /// The fields without the own framing (`connection`, `content-length`, `transfer-encoding`).
    pub fn ohne_rahmung(&self) -> Vec<(String, String)> {
        self.kopf
            .iter()
            .filter(|(n, _)| n != "connection" && n != "content-length" && n != "transfer-encoding")
            .cloned()
            .collect()
    }
}

/// All lines of the chain `gateway` in a protocol folder, in file and line order.
pub fn zeilen(protokoll: &Path) -> Vec<Value> {
    let Ok(eintraege) = fs::read_dir(protokoll) else {
        return Vec::new();
    };
    let mut dateien: Vec<PathBuf> = eintraege
        .map(|e| e.expect("entry").path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            n.starts_with("gateway-") && p.extension().is_some_and(|e| e == "jsonl")
        })
        .collect();
    dateien.sort();
    dateien
        .iter()
        .flat_map(|d| {
            fs::read_to_string(d)
                .expect("read the chain")
                .lines()
                .map(|z| serde_json::from_str(z).expect("line is JSON"))
                .collect::<Vec<Value>>()
        })
        .collect()
}

/// A valid request with this body.
pub fn post(koerper: &str, extra: &str) -> Vec<u8> {
    format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{koerper}",
        koerper.len()
    )
    .into_bytes()
}

pub fn koerper(inhalt: &str) -> String {
    format!(r#"{{"model":"{MODELL}","messages":[{{"role":"user","content":"{inhalt}"}}]}}"#)
}

/// A request the stand-in got: head and body.
#[derive(Debug, Clone)]
pub struct Erhalten {
    pub kopf: String,
    pub koerper: Vec<u8>,
}

impl Erhalten {
    pub fn alles(&self) -> String {
        format!(
            "{}\r\n\r\n{}",
            self.kopf,
            String::from_utf8_lossy(&self.koerper)
        )
    }
}

/// What the stand-in sends back: parts written one after another with a short pause, so they arrive apart.
/// An empty part stands for a long silence (30 s) of the target.
pub type Antworter = dyn Fn(&Erhalten) -> Vec<Vec<u8>> + Send + Sync;

/// The stand-in of the target on the loopback (port 0): it counts connections, records requests and answers.
pub struct Attrappe {
    pub adresse: SocketAddr,
    pub verbunden: Arc<AtomicUsize>,
    pub erhalten: Arc<Mutex<Vec<Erhalten>>>,
}

impl Attrappe {
    pub fn neu(antworter: Box<Antworter>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the stand-in");
        let adresse = listener.local_addr().expect("address");
        let verbunden = Arc::new(AtomicUsize::new(0));
        let erhalten = Arc::new(Mutex::new(Vec::new()));
        let (v, e) = (Arc::clone(&verbunden), Arc::clone(&erhalten));
        let antworter: Arc<Antworter> = Arc::from(antworter);
        std::thread::spawn(move || {
            for strom in listener.incoming() {
                let Ok(strom) = strom else { continue };
                v.fetch_add(1, Ordering::SeqCst);
                let (e, a) = (Arc::clone(&e), Arc::clone(&antworter));
                std::thread::spawn(move || attrappe_bedienen(strom, &e, &*a));
            }
        });
        Self {
            adresse,
            verbunden,
            erhalten,
        }
    }

    /// The base address `http://127.0.0.1:<port>/v1`.
    pub fn ziel(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.adresse.port())
    }

    pub fn erhalten(&self) -> Vec<Erhalten> {
        self.erhalten.lock().expect("lock").clone()
    }
}

fn attrappe_bedienen(mut strom: TcpStream, erhalten: &Mutex<Vec<Erhalten>>, antworter: &Antworter) {
    let _ = strom.set_read_timeout(Some(FRIST));
    let Some(anfrage) = lies_anfrage(&mut strom) else {
        return;
    };
    erhalten.lock().expect("lock").push(anfrage.clone());
    for (i, teil) in antworter(&anfrage).iter().enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(30));
        }
        if teil.is_empty() {
            std::thread::sleep(Duration::from_secs(30));
            continue;
        }
        if strom.write_all(teil).and_then(|()| strom.flush()).is_err() {
            return;
        }
    }
}

/// Reads one request with `Content-Length` from a stream.
pub fn lies_anfrage<R: Read>(r: &mut R) -> Option<Erhalten> {
    let mut puf = Vec::new();
    let mut block = [0u8; 4096];
    let ende = loop {
        if let Some(e) = puf.windows(4).position(|w| w == b"\r\n\r\n") {
            break e;
        }
        let n = r.read(&mut block).ok()?;
        if n == 0 {
            return None;
        }
        puf.extend_from_slice(&block[..n]);
    };
    let kopf = String::from_utf8_lossy(&puf[..ende]).into_owned();
    let laenge: usize = kopf
        .lines()
        .find_map(|z| z.strip_prefix("Content-Length: "))
        .and_then(|w| w.trim().parse().ok())
        .unwrap_or(0);
    let mut koerper = puf[ende + 4..].to_vec();
    while koerper.len() < laenge {
        let n = r.read(&mut block).ok()?;
        if n == 0 {
            return None;
        }
        koerper.extend_from_slice(&block[..n]);
    }
    Some(Erhalten { kopf, koerper })
}

/// A chunked body of these parts.
pub fn stueckweise(teile: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for t in teile {
        v.extend_from_slice(format!("{:x}\r\n", t.len()).as_bytes());
        v.extend_from_slice(t);
        v.extend_from_slice(b"\r\n");
    }
    v.extend_from_slice(b"0\r\n\r\n");
    v
}

/// The program as a process with an empty environment (plus `env`), stdin `/dev/null`.
pub struct Prozess {
    pub kind: Child,
    pub stdout: mpsc::Receiver<String>,
}

pub fn programm() -> &'static str {
    env!("CARGO_BIN_EXE_modellweg")
}

/// Runs the program to its end and returns exit code, stdout and stderr (for failures before readiness).
pub fn lauf_bis_ende(args: &[OsString]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut kind = starte(
        Command::new(programm())
            .args(args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .expect("start the program");
    let ende = Instant::now() + FRIST;
    loop {
        if let Some(status) = kind.try_wait().expect("wait") {
            let mut out = Vec::new();
            let mut err = Vec::new();
            kind.stdout
                .take()
                .expect("stdout")
                .read_to_end(&mut out)
                .expect("stdout");
            kind.stderr
                .take()
                .expect("stderr")
                .read_to_end(&mut err)
                .expect("stderr");
            return (status.code().expect("exit code"), out, err);
        }
        if Instant::now() > ende {
            let _ = kind.kill();
            let _ = kind.wait();
            panic!("the program did not end");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

impl Prozess {
    /// Starts the program and waits for its first line on stdout.
    pub fn start(args: &[OsString], env: &[(&str, &OsString)]) -> (Self, String) {
        let mut cmd = Command::new(programm());
        cmd.args(args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut kind = starte(&mut cmd).expect("start the program");
        let stdout = kind.stdout.take().expect("stdout");
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for zeile in BufReader::new(stdout).lines() {
                let Ok(zeile) = zeile else { break };
                if tx.send(zeile).is_err() {
                    break;
                }
            }
        });
        let erste = rx.recv_timeout(FRIST).unwrap_or_default();
        (Self { kind, stdout: rx }, erste)
    }

    pub fn pid(&self) -> i32 {
        i32::try_from(self.kind.id()).expect("pid")
    }

    #[cfg(unix)]
    pub fn signal(&self, signal: rustix::process::Signal) {
        let pid = rustix::process::Pid::from_raw(self.pid()).expect("pid");
        rustix::process::kill_process(pid, signal).expect("signal");
    }

    /// Waits at most `frist` for the end; the exit code, or `None` if it still runs.
    pub fn warte(&mut self, frist: Duration) -> Option<i32> {
        let ende = Instant::now() + frist;
        loop {
            if let Some(status) = self.kind.try_wait().expect("wait") {
                return status.code();
            }
            if Instant::now() > ende {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// SIGTERM and the exit code.
    #[cfg(unix)]
    pub fn beende(&mut self) -> Option<i32> {
        if self.kind.try_wait().expect("wait").is_none() {
            self.signal(rustix::process::Signal::TERM);
        }
        self.warte(FRIST)
    }
}

impl Drop for Prozess {
    fn drop(&mut self) {
        if self.kind.try_wait().ok().flatten().is_none() {
            let _ = self.kind.kill();
            let _ = self.kind.wait();
        }
    }
}

/// The arguments of a valid call; `socket`, `ziel`, `schluessel` and `protokoll` from the caller.
#[cfg(unix)]
pub fn argv(socket: &Path, ziel: &str, schluessel: &Path, protokoll: &Path) -> Vec<OsString> {
    let mut v: Vec<OsString> = [
        "--socket",
        socket.to_str().expect("utf8"),
        "--socket-rechte",
        "0600",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    v.extend(argv_ohne_socket(ziel, schluessel, protokoll));
    v
}

/// The arguments of a valid call without `--socket` and `--socket-rechte`: the whole call under Windows, where the process
/// binds its own session port (section 17a.3, addendum E1).
pub fn argv_ohne_socket(ziel: &str, schluessel: &Path, protokoll: &Path) -> Vec<OsString> {
    [
        "--ziel",
        ziel,
        "--modell",
        MODELL,
        "--schluessel-datei",
        schluessel.to_str().expect("utf8"),
        "--sitzung",
        "s-2",
        "--route",
        "lokal-beispiel",
        "--protokoll",
        protokoll.to_str().expect("utf8"),
    ]
    .iter()
    .map(OsString::from)
    .collect()
}

/// A connection to the Unix socket `socket` that no child of another test inherits: std makes the socket and marks it
/// close-on-exec in two steps under macOS, so the connect goes through [`ohne_erben`].
///
/// # Errors
/// The error of `connect`.
#[cfg(unix)]
pub fn verbinden(socket: &Path) -> io::Result<UnixStream> {
    ohne_erben(|| UnixStream::connect(socket))
}

/// One request over the socket of a running program; all bytes of the answer.
#[cfg(unix)]
pub fn ueber_socket(socket: &Path, roh: &[u8]) -> Vec<u8> {
    let mut s = verbinden(socket).expect("connect to the socket");
    s.set_read_timeout(Some(FRIST)).expect("timeout");
    s.write_all(roh).expect("send");
    let mut antwort = Vec::new();
    let _ = s.read_to_end(&mut antwort);
    antwort
}

/// Whether `heu` holds `nadel`.
pub fn enthaelt(heu: &[u8], nadel: &[u8]) -> bool {
    heu.windows(nadel.len()).any(|w| w == nadel)
}

/// A stand-in of the platform service under Windows (contract 8, section 17a.3, addendum E1): the answer to every question
/// `peer`, after a wait. It counts the questions. It stands only here, in the tests; the program asks the real service over
/// its control pipe (`eingang::SteuerPipe`).
#[cfg(windows)]
pub struct Plattformattrappe {
    antwort: Option<Vec<u8>>,
    warte: Duration,
    pub gefragt: AtomicUsize,
}

/// The app container SID of the answers of the stand-in (a form, no real container).
#[cfg(windows)]
pub const PEER_SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

#[cfg(windows)]
impl Plattformattrappe {
    /// The service names the peer as a process of the session `sitzung`.
    pub fn sitzung(sitzung: &str) -> Arc<Self> {
        Self::sitzung_nach(sitzung, Duration::ZERO)
    }

    /// As [`Plattformattrappe::sitzung`], after `warte`.
    pub fn sitzung_nach(sitzung: &str, warte: Duration) -> Arc<Self> {
        Self::antwortet(
            Some(
                format!(
                    "{{\"ok\":true,\"pid\":4242,\"start\":133000000000000000,\"sid\":\"{PEER_SID}\",\"sitzung\":\"{sitzung}\"}}"
                )
                .into_bytes(),
            ),
            warte,
        )
    }

    /// The service gives `antwort` after `warte`; `None` is a failed question (no service, a foreign owner of the pipe).
    pub fn antwortet(antwort: Option<Vec<u8>>, warte: Duration) -> Arc<Self> {
        Arc::new(Self {
            antwort,
            warte,
            gefragt: AtomicUsize::new(0),
        })
    }
}

#[cfg(windows)]
impl modellweg::eingang::Plattform for Plattformattrappe {
    fn frage(&self, _anfrage: &[u8]) -> Option<Vec<u8>> {
        self.gefragt.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.warte);
        self.antwort.clone()
    }
}

/// The program under Windows in the library, over its real session port (contract 8, section 17a.3): `start::starten` with the
/// certificate [`SCHEIN`] up to the ready line, the port read from that line, and one thread per listener that accepts and hands each connection to
/// `eingang::verbindung` with the check of the peer against `plattform`, as the program does after readiness. The end
/// needs no signal: [`Eingangslauf::beende`] (or the drop) stops the threads and tears the running requests down.
///
/// Not covered here (decision of the orchestrator, 03.12.2026, OPEN 41): the accepting loop of the program itself and the
/// process with its step 1 and the real platform service. Those are a case of the VM block.
#[cfg(windows)]
pub struct Eingangslauf {
    pub port: u16,
    pub dienst: Arc<dyn modellweg::start::Eingangsdienst>,
    ende: Arc<std::sync::atomic::AtomicBool>,
    faeden: Vec<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl Eingangslauf {
    /// Starts with the call `args` and the check against `plattform`; panics unless the start is ready with exactly the
    /// ready line of its port and nothing on stderr.
    pub fn start(args: &[OsString], plattform: Arc<dyn modellweg::eingang::Plattform>) -> Self {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let bereit = ohne_erben(|| {
            modellweg::start::starten(
                args,
                schein(),
                &(Arc::new(modellweg::ziel::system_aufloeser) as Arc<modellweg::ziel::Aufloeser>),
                modellweg::ziel::FRISTEN,
                Box::new(modellweg::start::jetzt_ms),
                &mut out,
                &mut err,
            )
        })
        .unwrap_or_else(|exit| panic!("start: exit {exit}, {}", String::from_utf8_lossy(&err)));
        let zeile = String::from_utf8(out).expect("ready line");
        let port: u16 = zeile
            .strip_prefix("{\"bereit\":true,\"port\":")
            .and_then(|r| r.strip_suffix("}\n"))
            .and_then(|p| p.parse().ok())
            .unwrap_or_else(|| panic!("ready line {zeile:?}"));
        assert_eq!(zeile, modellweg::eingang::bereit_zeile(port));
        assert_eq!(bereit.paar.port, port);
        assert!(err.is_empty(), "{}", String::from_utf8_lossy(&err));
        let pruefer = Arc::new(modellweg::eingang::Pruefer::neu(plattform, bereit.sitzung));
        let ende = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let modellweg::eingang::Paar { v4, v6, .. } = bereit.paar;
        let faeden = [v4, v6]
            .into_iter()
            .map(|horcher| {
                let (d, p, e) = (
                    Arc::clone(&bereit.dienst),
                    Arc::clone(&pruefer),
                    Arc::clone(&ende),
                );
                std::thread::spawn(move || annehmen(&horcher, &d, &p, &e))
            })
            .collect();
        Self {
            port,
            dienst: bereit.dienst,
            ende,
            faeden,
        }
    }

    /// One request over the session port on `127.0.0.1`, with the certificate of the run ([`angemeldet`]); all bytes of the
    /// answer up to the end of the connection.
    pub fn sende(&self, roh: &[u8]) -> Vec<u8> {
        self.sende_roh(&angemeldet(roh))
    }

    /// As [`Eingangslauf::sende`], with exactly the bytes `roh` (no certificate is added).
    pub fn sende_roh(&self, roh: &[u8]) -> Vec<u8> {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).expect("connect to the port");
        s.set_read_timeout(Some(FRIST)).expect("timeout");
        s.write_all(roh).expect("send");
        let mut antwort = Vec::new();
        let _ = s.read_to_end(&mut antwort);
        antwort
    }

    /// The end without a signal: no further connection is accepted, running requests are torn down, and the end waits for
    /// them (at most [`FRIST`]). Returns whether every request was done in time.
    pub fn beende(&mut self) -> bool {
        self.ende.store(true, Ordering::SeqCst);
        for f in self.faeden.drain(..) {
            let _ = f.join();
        }
        self.dienst.betrieb().abreissen_alle();
        self.dienst.betrieb().warte_leer(FRIST)
    }
}

#[cfg(windows)]
impl Drop for Eingangslauf {
    fn drop(&mut self) {
        let _ = self.beende();
    }
}

/// The accepting loop after readiness, rebuilt in the test after `rust/crates/modellweg/src/sys/start_windows.rs`: `dienen`
/// (line 156 on 03.12.2026; one thread per listener, the check against the platform service) and `annehmen` (line 173 on
/// 03.12.2026). Both are private; a change there does not reach this copy, so a change there must be made here too. Each
/// connection takes a place among the threads (`Dienst::faden`) before its thread starts, and the thread runs
/// `eingang::verbindung` (the check of the peer, then the service, or the line of the refusal). Unlike the program the
/// listener does not block, so that the test can end the loop without a signal; an accepted connection blocks again.
#[cfg(windows)]
fn annehmen(
    horcher: &TcpListener,
    dienst: &Arc<dyn modellweg::start::Eingangsdienst>,
    pruefer: &Arc<modellweg::eingang::Pruefer>,
    ende: &std::sync::atomic::AtomicBool,
) {
    horcher.set_nonblocking(true).expect("nonblocking");
    while !ende.load(Ordering::SeqCst) {
        let Ok((strom, _)) = horcher.accept() else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        strom.set_nonblocking(false).expect("blocking");
        let faden = modellweg::betrieb::Faden::nimm(Arc::clone(dienst) as Arc<dyn Server>);
        let (d, p) = (Arc::clone(dienst), Arc::clone(pruefer));
        std::thread::spawn(move || {
            modellweg::eingang::verbindung(
                strom,
                &p,
                |s| faden.bediene(s),
                |code| d.eingang_abweisen(code),
            );
        });
    }
}

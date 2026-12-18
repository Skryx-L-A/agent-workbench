//! Part c: the start of one `rangkern sitzung` process per stage and its socket (contract `braind`, section 9).
//!
//! The service starts a process like the starter of contract 1 starts the search process of a session: with an empty
//! environment, without stdin, and it waits for the line `{"bereit":true}` before it asks. The line protocol is the one of
//! contract 4: one request line, one answer line. The answer carries `klasse`, `kunde` and `space` per hit and per successor
//! (addendum "Anfrage des Dienstes", contract section 14, need 2); a hit without `space` or `rel` makes the whole answer
//! invalid, and a successor that is only a text carries no class, so it counts as blocked.

use std::ffi::OsString;
#[cfg(unix)]
use std::io::Write;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

use datentor::{Art, Vorgabe};
use serde_json::Value;

use super::{Rohantwort, Rohtreffer, Suchprozess};
use crate::typen::Feldwert;
use crate::typen::grenzen::K_MAX;
use crate::{Einheit, Fehlercode, Lage};

/// Seconds until a process has to send its readiness line.
const BEREIT_S: u64 = 10;
/// Seconds one search may take, from the connect to the end of the answer line.
#[cfg(unix)]
const SUCHE_S: u64 = 30;
/// Bytes of an answer line at most.
#[cfg(unix)]
const ANTWORT_MAX: u64 = 16 * 1024 * 1024;
/// The readiness line of the process, without the line feed.
const BEREIT_ZEILE: &str = "{\"bereit\":true}";
/// Bytes read at most while it waits for the readiness line: the line, its line feed and one byte more.
const BEREIT_MAX: u64 = 17;

/// Everything the start of one process needs. The service fills it from its configuration; the folders of the socket and of
/// the corpus lie outside of every enclosure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startplan {
    /// The program `rangkern`.
    pub programm: PathBuf,
    /// The corpus of the stage: only units up to this class.
    pub korpus: PathBuf,
    /// The socket of the process, in a folder of mode 0700.
    pub socket: PathBuf,
    /// The route that carries the class of the stage in the settings.
    pub route: String,
    /// The key of the session of the process.
    pub sitzung: String,
    /// The settings file of contract 2.
    pub einstellungen: PathBuf,
    /// The folder of the protocol.
    pub protokoll: PathBuf,
    /// The customer of the stage of a customer (`--kunde`), or `None` for a stage of a class.
    pub kunde: Option<String>,
}

impl Startplan {
    /// The arguments after the program, in the order of the contract: `sitzung <korpus> --socket … --route … --sitzung …
    /// --einstellungen … --protokoll … --dienst braind`, and `--kunde <kunde>` for the stage of a customer. Every option
    /// stands once, in full form. Without `--dienst braind` the process leaves out the fields `klasse`, `kunde` and `space`.
    #[must_use]
    pub fn argumente(&self) -> Vec<OsString> {
        let mut a: Vec<OsString> = vec!["sitzung".into(), self.korpus.clone().into_os_string()];
        for (name, wert) in [
            ("--socket", self.socket.clone().into_os_string()),
            ("--route", OsString::from(&self.route)),
            ("--sitzung", OsString::from(&self.sitzung)),
            (
                "--einstellungen",
                self.einstellungen.clone().into_os_string(),
            ),
            ("--protokoll", self.protokoll.clone().into_os_string()),
            ("--dienst", OsString::from("braind")),
        ] {
            a.push(name.into());
            a.push(wert);
        }
        if let Some(kunde) = &self.kunde {
            a.push("--kunde".into());
            a.push(OsString::from(kunde));
        }
        a
    }

    /// The plan of the process of one stage, from the settings and the configuration. `nr` is the position of the stage in
    /// [`stufennamen`]; it names the socket and the session, which keeps both short. `None` when the stage cannot run: its
    /// folder is no path below `stufen_ordner`, or no route can carry it ([`klassenroute`], [`kundenroute`]).
    #[must_use]
    pub fn fuer_stufe(lage: &Lage, stufe: &str, nr: usize) -> Option<Self> {
        let (klasse, kunde) = match stufe.split_once(':') {
            Some((k, c)) => (k, Some(c)),
            None => (stufe, None),
        };
        let route = match kunde {
            Some(c) => kundenroute(&lage.vorgabe, c)?,
            None => klassenroute(&lage.vorgabe, klasse)?,
        };
        Some(Self {
            programm: lage.konfig.rangkern.clone(),
            korpus: korpus_ordner(&lage.konfig.stufen_ordner, stufe)?,
            socket: lage.konfig.socket_ordner.join(format!("s{nr}.sock")),
            route,
            sitzung: format!("braind-s{nr}"),
            einstellungen: lage.konfig.einstellungen.clone(),
            protokoll: lage.konfig.protokoll_ordner.clone(),
            kunde: kunde.map(str::to_owned),
        })
    }
}

/// The names of all stages: one per class, lowest first, and one `<highest class>:<customer>` per customer of the settings.
#[must_use]
pub fn stufennamen(vorgabe: &Vorgabe) -> Vec<String> {
    let klassen = vorgabe.klassen();
    let mut aus: Vec<String> = klassen.to_vec();
    if let Some(hoechste) = klassen.last() {
        for k in vorgabe.kunden() {
            aus.push(format!("{hoechste}:{}", k.schluessel));
        }
    }
    aus
}

/// The route that carries the class of a stage: a local route of that class, else a route of that class.
#[must_use]
pub fn klassenroute(vorgabe: &Vorgabe, klasse: &str) -> Option<String> {
    let von_klasse = |r: &&datentor::Route| r.klasse.as_deref() == Some(klasse);
    let alle = vorgabe.routen();
    alle.iter()
        .filter(von_klasse)
        .find(|r| r.art == Art::Lokal)
        .or_else(|| alle.iter().find(von_klasse))
        .map(|r| r.schluessel.clone())
}

/// The route of the stage of a customer: a LOCAL route that the customer lists in `erlaubt` and not in `verboten`; one of
/// the highest class first, else the first. `None` when there is none: no process runs for the stage then and the room of
/// the customer gives no hit (fail closed).
#[must_use]
pub fn kundenroute(vorgabe: &Vorgabe, kunde: &str) -> Option<String> {
    let k = vorgabe.kunde(kunde)?;
    let hoechste = vorgabe.klassen().last()?;
    let lokal: Vec<&datentor::Route> = k
        .erlaubt
        .iter()
        .filter(|r| !k.verboten.contains(r))
        .filter_map(|r| vorgabe.route(r))
        .filter(|r| r.art == Art::Lokal)
        .collect();
    lokal
        .iter()
        .find(|r| r.klasse.as_deref() == Some(hoechste.as_str()))
        .or_else(|| lokal.first())
        .map(|r| r.schluessel.clone())
}

/// Whether `s` has the form of a key: one to 64 characters of `a-z`, `0-9`, `.`, `_`, `-`, the first a letter or digit.
#[must_use]
pub fn ist_schluessel(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// The folder of the corpus of a stage below `stufen_ordner`: `<class>` or `<class>/<customer>`. `None` when a part of the
/// stage is no key (a path never leaves the folder).
#[must_use]
pub fn korpus_ordner(stufen_ordner: &Path, stufe: &str) -> Option<PathBuf> {
    let mut pfad = stufen_ordner.to_path_buf();
    let mut teile = 0;
    for teil in stufe.split(':') {
        if !ist_schluessel(teil) {
            return None;
        }
        pfad.push(teil);
        teile += 1;
    }
    (teile <= 2).then_some(pfad)
}

/// The request line for one search, with the line feed. A single room goes as `space`; with several rooms the process
/// answers for all of them and the service cuts the rest.
#[must_use]
pub fn anfrage_schreiben(q: &str, k: u32, raeume: &[String]) -> String {
    let mut o = serde_json::Map::new();
    o.insert("op".into(), Value::from("search"));
    o.insert("query".into(), Value::from(q));
    o.insert("k".into(), Value::from(k.clamp(1, K_MAX)));
    if let [raum] = raeume {
        o.insert("space".into(), Value::from(raum.as_str()));
    }
    let mut zeile = Value::Object(o).to_string();
    zeile.push('\n');
    zeile
}

/// A field of the front matter as the process reports it: missing or `null` is missing, a text is a text, anything else
/// is no text.
fn feld(w: Option<&Value>) -> Feldwert {
    match w {
        None | Some(Value::Null) => Feldwert::Fehlt,
        Some(Value::String(t)) => Feldwert::Text(t.clone()),
        Some(_) => Feldwert::KeinText,
    }
}

/// A successor of a hit: an object with `space`, `rel`, `klasse` and `kunde`. A text, or an object without room or path,
/// carries no class: the unit counts as blocked (fail closed).
fn nachfolger(w: &Value) -> Einheit {
    let o = w.as_object();
    let text = |k: &str| {
        o.and_then(|o| o.get(k))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let (Some(raum), Some(pfad)) = (text("space"), text("rel")) else {
        return Einheit {
            raum: String::new(),
            pfad: w.as_str().unwrap_or_default().to_owned(),
            klasse: Feldwert::KeinText,
            kunde: Feldwert::KeinText,
        };
    };
    Einheit {
        raum,
        pfad,
        klasse: feld(o.and_then(|o| o.get("klasse"))),
        kunde: feld(o.and_then(|o| o.get("kunde"))),
    }
}

/// One hit of the answer; `None` when room or path is missing.
fn treffer_lesen(w: &Value) -> Option<Rohtreffer> {
    let o = w.as_object()?;
    let text = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    Some(Rohtreffer {
        raum: text("space")?,
        pfad: text("rel")?,
        titel: text("title").unwrap_or_default(),
        auszug: text("snippet").unwrap_or_default(),
        klasse: feld(o.get("klasse")),
        kunde: feld(o.get("kunde")),
        status: text("status").unwrap_or_else(|| "aktiv".to_owned()),
        abgeloest_durch: o
            .get("abgeloest_durch")
            .and_then(Value::as_array)
            .map(|l| l.iter().map(nachfolger).collect())
            .unwrap_or_default(),
    })
}

/// Reads the answer line of a search.
///
/// # Errors
///
/// [`Fehlercode::SucheStumm`] for an error answer (`bad_request`, `unreadable`, `protokoll`), for a line that is no JSON
/// object, for a missing or mistyped `hits` or `fallback`, and for any hit without room or path. Nothing of an invalid
/// answer goes on.
pub fn antwort_lesen(zeile: &str) -> Result<Rohantwort, Fehlercode> {
    let v: Value = serde_json::from_str(zeile).map_err(|_| Fehlercode::SucheStumm)?;
    let o = v.as_object().ok_or(Fehlercode::SucheStumm)?;
    if o.contains_key("error") {
        return Err(Fehlercode::SucheStumm);
    }
    let rueckfall = match o.get("fallback") {
        None => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(Fehlercode::SucheStumm),
    };
    let hits = o
        .get("hits")
        .and_then(Value::as_array)
        .ok_or(Fehlercode::SucheStumm)?;
    let treffer = hits
        .iter()
        .map(treffer_lesen)
        .collect::<Option<Vec<_>>>()
        .ok_or(Fehlercode::SucheStumm)?;
    Ok(Rohantwort { treffer, rueckfall })
}

/// Reads the readiness line of a process within `frist`.
pub(crate) fn bereit(stdout: impl Read + Send + 'static, frist: Duration) -> bool {
    let (sender, empfaenger) = mpsc::channel();
    let faden = std::thread::Builder::new().spawn(move || {
        let mut zeile = String::new();
        let mut leser = BufReader::new(stdout.take(BEREIT_MAX));
        let ok =
            leser.read_line(&mut zeile).is_ok() && zeile.trim_end_matches('\n') == BEREIT_ZEILE;
        let _ = sender.send(ok && zeile.ends_with('\n'));
    });
    faden.is_ok() && empfaenger.recv_timeout(frist).unwrap_or(false)
}

/// Ends a child: `SIGTERM` first so it removes its socket, then, after three seconds, the kill.
pub(crate) fn kind_beenden(kind: &mut Child) {
    #[cfg(unix)]
    {
        let sanft = Command::new("kill")
            .arg("-TERM")
            .arg(kind.id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if sanft {
            let ende = Instant::now() + Duration::from_secs(3);
            while Instant::now() < ende {
                if matches!(kind.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    let _ = kind.kill();
    let _ = kind.wait();
}

/// A search process of one stage, reached through its socket. It holds the child when the service started it.
pub struct SocketProzess {
    stufe: String,
    #[cfg_attr(
        not(unix),
        allow(
            dead_code,
            reason = "only the Unix call reaches the search process through this socket"
        )
    )]
    socket: PathBuf,
    kind: Mutex<Option<Child>>,
    erreichbar: AtomicBool,
    rueckfall: AtomicU64,
}

impl SocketProzess {
    /// Starts the process of `plan` for `stufe` and waits for its readiness line (at most ten seconds).
    ///
    /// # Errors
    ///
    /// [`Fehlercode::SucheStumm`] when the program does not start or does not report readiness in time; the child is ended
    /// then.
    pub fn starten(plan: &Startplan, stufe: &str) -> Result<Self, Fehlercode> {
        Self::starten_mit_frist(plan, stufe, Duration::from_secs(BEREIT_S))
    }

    /// [`SocketProzess::starten`] with a time limit of its own.
    ///
    /// # Errors
    ///
    /// As [`SocketProzess::starten`].
    pub fn starten_mit_frist(
        plan: &Startplan,
        stufe: &str,
        frist: Duration,
    ) -> Result<Self, Fehlercode> {
        let mut kind = Command::new(&plan.programm)
            .args(plan.argumente())
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Fehlercode::SucheStumm)?;
        let Some(stdout) = kind.stdout.take() else {
            kind_beenden(&mut kind);
            return Err(Fehlercode::SucheStumm);
        };
        if !bereit(stdout, frist) {
            kind_beenden(&mut kind);
            return Err(Fehlercode::SucheStumm);
        }
        Ok(Self {
            stufe: stufe.to_owned(),
            socket: plan.socket.clone(),
            kind: Mutex::new(Some(kind)),
            erreichbar: AtomicBool::new(true),
            rueckfall: AtomicU64::new(0),
        })
    }

    /// A process that runs already and that the service does not own; `beenden` then ends nothing.
    #[must_use]
    pub fn verbunden(stufe: &str, socket: PathBuf) -> Self {
        Self {
            stufe: stufe.to_owned(),
            socket,
            kind: Mutex::new(None),
            erreichbar: AtomicBool::new(true),
            rueckfall: AtomicU64::new(0),
        }
    }

    /// Sends one line and reads one line back, both within [`SUCHE_S`] seconds.
    #[cfg(unix)]
    fn rufen(&self, zeile: &str) -> Result<String, Fehlercode> {
        use std::os::unix::net::UnixStream;
        let stumm = |_| Fehlercode::SucheStumm;
        let s = UnixStream::connect(&self.socket).map_err(stumm)?;
        let mut strom = frist::Strom::mit_frist(s, Duration::from_secs(SUCHE_S));
        strom.write_all(zeile.as_bytes()).map_err(stumm)?;
        strom.flush().map_err(stumm)?;
        let mut leser = BufReader::new((&mut strom).take(ANTWORT_MAX));
        let mut aus = String::new();
        leser.read_line(&mut aus).map_err(stumm)?;
        if aus.ends_with('\n') {
            Ok(aus)
        } else {
            Err(Fehlercode::SucheStumm)
        }
    }

    /// There is no socket of this kind outside of Unix; the search stays silent (fail closed).
    #[cfg(not(unix))]
    #[allow(
        clippy::unused_self,
        reason = "same signature as the Unix call, which uses the socket"
    )]
    fn rufen(&self, _zeile: &str) -> Result<String, Fehlercode> {
        Err(Fehlercode::SucheStumm)
    }
}

impl Suchprozess for SocketProzess {
    fn stufe(&self) -> &str {
        &self.stufe
    }

    fn suchen(&self, q: &str, k: u32, raeume: &[String]) -> Result<Rohantwort, Fehlercode> {
        let ergebnis = self
            .rufen(&anfrage_schreiben(q, k, raeume))
            .and_then(|zeile| antwort_lesen(&zeile));
        self.erreichbar.store(ergebnis.is_ok(), Ordering::SeqCst);
        if ergebnis.as_ref().is_ok_and(|a| a.rueckfall) {
            self.rueckfall.fetch_add(1, Ordering::SeqCst);
        }
        ergebnis
    }

    fn erreichbar(&self) -> bool {
        self.erreichbar.load(Ordering::SeqCst)
    }

    fn rueckfaelle(&self) -> u64 {
        self.rueckfall.load(Ordering::SeqCst)
    }

    fn beenden(&self) {
        let kind = self.kind.lock().ok().and_then(|mut k| k.take());
        if let Some(mut kind) = kind {
            kind_beenden(&mut kind);
        }
    }
}

impl Drop for SocketProzess {
    fn drop(&mut self) {
        self.beenden();
    }
}

#[cfg(all(test, unix))]
mod tests;

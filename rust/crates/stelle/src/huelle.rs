//! The shell around the core (contract 6, sections 13, 14 and 16): the strict frame, the clock, the chain of the source `stelle`
//! (first the lines, then state and answer) and the loop over one state. This part holds no call of a system; the Unix side
//! (installation configuration, sockets, the store of contract 9 behind `person.pseudonym`) stands in `unix`.
//!
//! SECURITY: the kind of a caller is the kind of the channel on which `peerkanal` accepted it after checking its identity
//! against `erlaubt` of that kind; never a field of a frame. A channel that cannot be set up stops the whole point.

#[cfg(unix)]
pub mod personen;
pub mod speicher;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub mod vorgabe;
pub mod windows;

#[cfg(unix)]
pub use unix::{
    Konfig, annehmen_schleife, aufbewahrung_laden, einsicht_laden, kanaele_anlegen,
    konfig_einlesen, konfig_lesen, konto_name, laden_aus, laufen, modellklassen_laden,
    schluessel_lesen,
};

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use formate::kette::{
    Abgewiesen, Gekuerzt, anhaengen_zeilen, kanonisch, kuerzen, letzte_zeile_der_art, text_zeit,
    zeile_abgewiesen,
};
use serde_json::{Value, json};

use crate::{Antwort, Aufrufer, Code, Ereignis, Vorgang, Zustand, entscheide_mit_als, form};

// The Unix tests of the shell (`tests.rs`) take these names of the Unix part from this module.
#[cfg(all(test, unix))]
use {
    peerkanal::{Erlaubnis, Kennung},
    std::sync::Arc,
    unix::eigene_datei,
};

/// The largest frame and answer in bytes (section 13.3).
pub const RAHMEN_MAX: usize = 2_097_152;
/// The time a connection may take for one frame (section 14.1, point 5).
pub const RAHMEN_FRIST: Duration = Duration::from_secs(30);
/// The first line of the chain of a new source.
const NULL64: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The kinds with a channel, and their channel names (section 14.1, point 1).
pub const KANAELE: [(Aufrufer, &str); 3] = [
    (Aufrufer::Kern, "stelle-kern"),
    (Aufrufer::Hub, "stelle-hub"),
    (Aufrufer::Mensch, "stelle-mensch"),
];

/// The channel of `brain_mensch` (section 14.1, point 1a): it exists only when the configuration names the key `brain_mensch`
/// in `erlaubt`; without it no request of this kind reaches the point (fail closed).
pub const KANAL_BRAIN_MENSCH: (Aufrufer, &str) = (Aufrufer::BrainMensch, "stelle-brain-mensch");

/// The channel of `konsole` (version 2, section 4.6, addendum 18.12.2026): it exists only when the configuration names the key
/// `konsole` in `erlaubt`; `wb protokoll` is its client.
pub const KANAL_KONSOLE: (Aufrufer, &str) = (Aufrufer::Konsole, "stelle-konsole");

/// The operation of a frame `{"vorgang": <name>, "eingabe": <value>}`, read strictly (section 13.3), or `None`.
#[must_use]
pub fn rahmen_lesen(bytes: &[u8]) -> Option<Vorgang> {
    if bytes.len() > RAHMEN_MAX {
        return None;
    }
    let mut o = form::objekt_lesen(bytes)?;
    if o.len() != 2 {
        return None;
    }
    let eingabe = o.remove("eingabe")?;
    let name = o.remove("vorgang")?;
    Vorgang::aus_name(name.as_str()?, eingabe)
}

/// The answer line of a refused frame (section 13.3): `stelle.eingabe_ungueltig`, no line in the chain.
#[must_use]
pub fn rahmenfehler() -> Vec<u8> {
    antwort_zeile(&Antwort::Nein(Code::EingabeUngueltig))
}

fn antwort_zeile(a: &Antwort) -> Vec<u8> {
    let mut z = kanonisch(&a.json()).unwrap_or_default().into_bytes();
    z.push(b'\n');
    z
}

/// The lines of the month file `<quelle>-<monat>.jsonl` in the folder of the chain (contract 5), each as its raw text without
/// LF. `Some` with no line when the file does not exist; `None` when it cannot be read or is no UTF-8.
fn monatszeilen(ordner: &Path, quelle: &str, monat: &str) -> Option<Vec<String>> {
    let pfad = ordner.join(format!("{quelle}-{monat}.jsonl"));
    let bytes = match std::fs::read(pfad) {
        Ok(b) => b,
        Err(f) if f.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let text = String::from_utf8(bytes).ok()?;
    // every line of the chain ends with LF (contract 5); the text after the last LF is no line
    let mut zeilen: Vec<String> = text.split('\n').map(str::to_owned).collect();
    zeilen.pop();
    Some(zeilen)
}

/// The answer `einsicht_erlaubt` with the field `zeilen` (version 2, section 13), or `stelle.protokoll_fehler` when the month
/// cannot be read or the answer would exceed [`RAHMEN_MAX`].
fn einsicht_antwort(a: &Antwort, ordner: &Path, quelle: &str, monat: &str) -> Vec<u8> {
    let fehler = || antwort_zeile(&Antwort::Nein(Code::ProtokollFehler));
    let Some(zeilen) = monatszeilen(ordner, quelle, monat) else {
        return fehler();
    };
    let mut wert = a.json();
    wert["zeilen"] = json!(zeilen);
    let Ok(text) = kanonisch(&wert) else {
        return fehler();
    };
    let mut z = text.into_bytes();
    z.push(b'\n');
    if z.len() > RAHMEN_MAX {
        return fehler();
    }
    z
}

/// The point: the state of the core and the last line of its chain.
pub struct Stelle {
    zustand: Zustand,
    protokoll: PathBuf,
    letzte: String,
    /// The retention of the chain in days (contract 5, section 5.8); 0 deletes nothing.
    aufbewahrung: i64,
    /// The day (days since 1970) of the last pruning.
    gepflegt: Option<i64>,
}

impl Stelle {
    /// A point over a loaded state and the folder of its chain. The chain must be whole; its last line is the start
    /// (64 zeros for an empty one), and its time is the floor of the proofs `mcp.handeln` (version 2, section 5, addendum
    /// 17.12.2026).
    ///
    /// # Errors
    /// `protokoll_gebrochen` when the chain has a break, cannot be read, or its last line has no readable time.
    pub fn neu(zustand: Zustand, protokoll: &Path) -> Result<Self, &'static str> {
        let gebrochen = "protokoll_gebrochen";
        let letzte =
            letzte_zeile_der_art(protokoll, "stelle", NULL64, &[]).map_err(|_| gebrochen)?;
        let (letzte, kette_ms) = match letzte {
            None => (NULL64.to_owned(), 0),
            Some(g) => {
                let zeit = g
                    .zeile
                    .get("zeit")
                    .and_then(|z| z.as_str())
                    .and_then(text_zeit);
                (g.sha256, zeit.ok_or(gebrochen)?)
            }
        };
        Ok(Self {
            zustand: zustand.mit_kette_ms(kette_ms),
            protokoll: protokoll.to_path_buf(),
            letzte,
            aufbewahrung: 0,
            gepflegt: None,
        })
    }

    /// The point with a retention of `tage` days (contract 5, section 5.8): from now on the clock prunes the chain once a day
    /// ([`Stelle::pflegen`]). `heute` is the day of a pruning already made at the start, so the same day is not pruned twice.
    #[must_use]
    pub fn mit_aufbewahrung(mut self, tage: i64, heute: Option<i64>) -> Self {
        self.aufbewahrung = tage;
        self.gepflegt = heute;
        self
    }

    /// The pruning of the own chain (contract 5, section 5.8) at most once per day of `jetzt_ms`: the month files whose end plus
    /// the retention is over go after one line `kette.gekuerzt`, which becomes the last line the point expects. `None` when nothing
    /// went, the retention is 0, the day was pruned already, or the pruning failed (then the reason goes to the operating log and
    /// nothing changes; the next day tries again).
    pub fn pflegen(&mut self, jetzt_ms: i64) -> Option<Gekuerzt> {
        let tag = tag_von(jetzt_ms);
        if self.aufbewahrung <= 0 || self.gepflegt == Some(tag) {
            return None;
        }
        self.gepflegt = Some(tag);
        match kuerzen(
            &self.protokoll,
            "stelle",
            NULL64,
            jetzt_ms,
            self.aufbewahrung,
        ) {
            Ok(Some(g)) => {
                self.letzte.clone_from(&g.letzte);
                Some(g)
            }
            Ok(None) => None,
            Err(f) => {
                pflege_melden(&f.code());
                None
            }
        }
    }

    /// One event (section 13.1): decide, write the lines in one append under the lock, and only then answer. A failed write
    /// takes the way back to the old state and answers `stelle.protokoll_fehler`: there is no release then.
    pub fn ereignis(&mut self, aufrufer: Aufrufer, vorgang: Vorgang, jetzt_ms: i64) -> Vec<u8> {
        self.ereignis_als(aufrufer, vorgang, None, jetzt_ms)
    }

    /// [`Stelle::ereignis`] with the account name measured for the kind `konsole` (version 2, section 4.6). On the answer
    /// `einsicht_erlaubt` the shell adds the lines of `<quelle>-<monat>.jsonl` of the folder of the chain as the field `zeilen`
    /// (the raw text of each line), and only after the line `protokoll.einsicht` is written (E2). A file that does not exist
    /// gives no lines; a file that cannot be read, or an answer above [`RAHMEN_MAX`], answers `stelle.protokoll_fehler` (the
    /// line of the look stays, the look is used up).
    pub fn ereignis_als(
        &mut self,
        aufrufer: Aufrufer,
        vorgang: Vorgang,
        konto: Option<&str>,
        jetzt_ms: i64,
    ) -> Vec<u8> {
        let e = Ereignis { aufrufer, vorgang };
        // in place, with the way back (addendum 17.12.2026, M3): the lines first; if they fail, the old state comes back
        let r = entscheide_mit_als(&mut self.zustand, &e, konto, jetzt_ms);
        if !r.zeilen.is_empty() {
            let geschrieben = r.zeilen_texte(&self.letzte).ok().and_then(|texte| {
                anhaengen_zeilen(&self.protokoll, "stelle", &self.letzte, &texte).ok()
            });
            let Some(neu) = geschrieben else {
                r.rueckweg.zuruecknehmen(&mut self.zustand);
                return antwort_zeile(&Antwort::Nein(Code::ProtokollFehler));
            };
            self.letzte = neu;
        }
        match &r.antwort {
            Antwort::EinsichtErlaubt { monat, quelle, .. } => {
                einsicht_antwort(&r.antwort, &self.protokoll, quelle, monat)
            }
            andere => antwort_zeile(andere),
        }
    }

    /// A refusal of `peerkanal` as an event of the loop (contract 6, section 16.3, point 8): one line `kanal.abgewiesen` with
    /// `kanal` `stelle`, the reason of `peerkanal` and neither route nor session, appended like every line under the lock with
    /// the check of the last line (section 13.1). `false` when nothing was written; then only the event of the system remains.
    pub fn abweisung(&mut self, grund: &str, jetzt_ms: i64) -> bool {
        let a = Abgewiesen {
            zeit_ms: jetzt_ms,
            grund: grund.to_owned(),
            kanal: "stelle".to_owned(),
            route: None,
            sitzung: None,
        };
        let geschrieben = zeile_abgewiesen(&a, &self.letzte).ok().and_then(|zeile| {
            anhaengen_zeilen(&self.protokoll, "stelle", &self.letzte, &[zeile]).ok()
        });
        match geschrieben {
            Some(neu) => {
                self.letzte = neu;
                true
            }
            None => false,
        }
    }

    /// One step of the loop: a request is decided and answered, a refusal goes into the chain, and `None` is the clock
    /// (`ablauf.pruefen` as the kind `takt`, without a channel).
    pub fn schritt(&mut self, nachricht: Option<Nachricht>) {
        match nachricht {
            Some(Nachricht::Anfrage(a)) => {
                let zeile =
                    self.ereignis_als(a.aufrufer, a.vorgang, a.konto.as_deref(), jetzt_ms());
                let _ = a.antwort.send(zeile);
            }
            Some(Nachricht::Abweisung(grund)) => {
                let _ = self.abweisung(&grund, jetzt_ms());
            }
            None => {
                let _ = self.pflegen(jetzt_ms());
                let _ = self.ereignis(
                    Aufrufer::Takt,
                    Vorgang::AblaufPruefen(json!({})),
                    jetzt_ms(),
                );
            }
        }
    }
}

/// Milliseconds of one day.
const TAG_MS: i64 = 86_400_000;

/// The day (days since 1970) of `jetzt_ms`.
#[must_use]
pub fn tag_von(jetzt_ms: i64) -> i64 {
    jetzt_ms.div_euclid(TAG_MS)
}

/// A failed pruning in the operating log of the point (section 13.3): only the fixed code.
fn pflege_melden(code: &str) {
    #[allow(
        clippy::print_stderr,
        reason = "the operating log of the point is stderr (section 13.3)"
    )]
    {
        eprintln!("werkbank-stelle: pflege gescheitert: {code}");
    }
}

/// The pruning of the chain at the start, before its check (contract 5, section 5.8): the day of the pruning when it ran (also
/// when nothing was due), `None` with a retention of 0 or when it failed (then the check of the chain decides the start).
#[must_use]
pub fn pflegen_beim_start(protokoll: &Path, tage: i64, jetzt_ms: i64) -> Option<i64> {
    if tage <= 0 {
        return None;
    }
    match kuerzen(protokoll, "stelle", NULL64, jetzt_ms, tage) {
        Ok(_) => Some(tag_von(jetzt_ms)),
        Err(f) => {
            pflege_melden(&f.code());
            None
        }
    }
}

/// The retention in days from the value of `protokoll.aufbewahrung_tage` of the level `firma` (contract `regelebenen` 15.1.3):
/// without a value the default 365; a value outside 0 to 36500 is 0 (nothing is deleted on a value the catalogue refuses).
#[must_use]
pub fn aufbewahrung_wert(wert: Option<&Value>) -> i64 {
    use regelebenen::katalog::{AUFBEWAHRUNG_MAX, AUFBEWAHRUNG_VORGABE};
    match wert {
        None => AUFBEWAHRUNG_VORGABE,
        Some(w) => w
            .as_i64()
            .filter(|t| (0..=AUFBEWAHRUNG_MAX).contains(t))
            .unwrap_or(0),
    }
}

/// The time now in milliseconds since 1970, 0 when the clock lies before.
#[must_use]
pub fn jetzt_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// One request of a connection to the loop of the point.
pub struct Anfrage {
    /// The measured kind of the channel.
    pub aufrufer: Aufrufer,
    /// The account name of the measured uid for the kind `konsole`, else `None` (version 2, section 4.6).
    pub konto: Option<String>,
    /// The operation of the frame.
    pub vorgang: Vorgang,
    /// The answer line goes back here.
    pub antwort: mpsc::Sender<Vec<u8>>,
}

/// One message to the loop of the point.
pub enum Nachricht {
    /// A request of a connection.
    Anfrage(Anfrage),
    /// A refusal of `peerkanal` with its reason, for the line `kanal.abgewiesen` (under Windows, section 16.3, point 8).
    Abweisung(String),
}

/// Reads one frame up to LF, at most [`RAHMEN_MAX`] bytes; `None` at the end, on any error, on a frame too large.
fn zeile_lesen(leser: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut zeile = Vec::new();
    let grenze = u64::try_from(RAHMEN_MAX).ok()? + 1;
    let n = leser
        .by_ref()
        .take(grenze)
        .read_until(b'\n', &mut zeile)
        .ok()?;
    if n == 0 || zeile.pop() != Some(b'\n') {
        return None;
    }
    Some(zeile)
}

/// The line of the operating log for a refused frame (section 13.3): kind and count, never content.
pub const RAHMEN_ABGEWIESEN: &str = "werkbank-stelle: rahmen abgewiesen";

/// The line of the operating log for a refusal of `peerkanal` (section 14.1, point 4): the pipe or socket, code and reason,
/// never an identity, a name or a pid.
#[must_use]
pub fn abweisung_zeile(kanal: &str, code: &str, grund: &str) -> String {
    format!("werkbank-stelle: {kanal} abgewiesen: {code} {grund}")
}

/// Serves one connection: frames in turn, each answered before the next is read. A frame error answers
/// `stelle.eingabe_ungueltig`, writes one line without content to stderr and closes; the end, an error or a frame
/// without LF in time close without an answer.
pub fn verbindung_bedienen<V: Read + Write>(
    verbindung: V,
    aufrufer: Aufrufer,
    schleife: &mpsc::Sender<Nachricht>,
) {
    verbindung_bedienen_als(verbindung, aufrufer, None, schleife);
}

/// [`verbindung_bedienen`] with the account name measured for the kind `konsole`; every request of the connection carries it.
pub fn verbindung_bedienen_als<V: Read + Write>(
    verbindung: V,
    aufrufer: Aufrufer,
    konto: Option<&str>,
    schleife: &mpsc::Sender<Nachricht>,
) {
    verbindung_bedienen_konto(verbindung, aufrufer, konto, schleife, &|zeile| {
        #[allow(
            clippy::print_stderr,
            reason = "the operating log of the point is stderr (section 13.3)"
        )]
        {
            eprintln!("{zeile}");
        }
    });
}

/// [`verbindung_bedienen`] with the operating log `melden` for the line of a refused frame (under Windows also the event log,
/// section 16.8).
pub fn verbindung_bedienen_mit<V: Read + Write>(
    verbindung: V,
    aufrufer: Aufrufer,
    schleife: &mpsc::Sender<Nachricht>,
    melden: &dyn Fn(&str),
) {
    verbindung_bedienen_konto(verbindung, aufrufer, None, schleife, melden);
}

fn verbindung_bedienen_konto<V: Read + Write>(
    verbindung: V,
    aufrufer: Aufrufer,
    konto: Option<&str>,
    schleife: &mpsc::Sender<Nachricht>,
    melden: &dyn Fn(&str),
) {
    let mut leser = BufReader::new(verbindung);
    while let Some(zeile) = zeile_lesen(&mut leser) {
        let Some(vorgang) = rahmen_lesen(&zeile) else {
            let _ = leser.get_mut().write_all(&rahmenfehler());
            melden(RAHMEN_ABGEWIESEN);
            break;
        };
        let (tx, rx) = mpsc::channel();
        if schleife
            .send(Nachricht::Anfrage(Anfrage {
                aufrufer,
                konto: konto.map(str::to_owned),
                vorgang,
                antwort: tx,
            }))
            .is_err()
        {
            break;
        }
        let Ok(antwort) = rx.recv() else { break };
        if leser.get_mut().write_all(&antwort).is_err() {
            break;
        }
    }
}

/// The clock of the point: `ablauf.pruefen` once a second.
const TAKT: Duration = Duration::from_secs(1);

/// The loop of the point: every message of every channel and the clock (`ablauf.pruefen` once a second), strictly in turn
/// over one state, until every sender is gone.
pub fn schleife(mut stelle: Stelle, rx: &mpsc::Receiver<Nachricht>) {
    schleife_ueber(rx, |n| {
        stelle.schritt(n);
        true
    });
}

/// The loop of the point under a stop (section 16.8, "Stopp und Herunterfahren"): each step takes the state under its lock and
/// runs only while `halt` is not set. Whoever sets `halt` and then takes the lock waits for the running event to end after
/// section 13.1, and no later event begins.
pub fn schleife_bis(stelle: &Mutex<Stelle>, halt: &AtomicBool, rx: &mpsc::Receiver<Nachricht>) {
    schleife_ueber(rx, |n| {
        let Ok(mut s) = stelle.lock() else {
            return false;
        };
        if halt.load(Ordering::SeqCst) {
            return false;
        }
        s.schritt(n);
        true
    });
}

/// The course of a loop: a message as soon as it comes, `None` once a second for the clock; it ends when `schritt` says
/// `false` or every sender is gone.
fn schleife_ueber(
    rx: &mpsc::Receiver<Nachricht>,
    mut schritt: impl FnMut(Option<Nachricht>) -> bool,
) {
    let mut naechster_takt = std::time::Instant::now();
    loop {
        let warten = naechster_takt.saturating_duration_since(std::time::Instant::now());
        let weiter = match rx.recv_timeout(warten) {
            Ok(n) => schritt(Some(n)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let weiter = schritt(None);
                let jetzt = std::time::Instant::now();
                naechster_takt = jetzt.checked_add(TAKT).unwrap_or(jetzt);
                weiter
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        if !weiter {
            return;
        }
    }
}

// Two attributes, not `all(test, unix)`, as for `tests` below.
#[cfg(test)]
mod einsicht_tests;
#[cfg(test)]
#[cfg(unix)]
mod pseudonym_tests;
#[cfg(test)]
mod schleife_tests;
#[cfg(test)]
mod testordner;
#[cfg(test)]
mod vorgaenge_tests;
// Two attributes, not `all(test, unix)`: cargo-mutants leaves a module out only on a plain `cfg(test)`, and these are tests.
#[cfg(test)]
#[cfg(unix)]
mod tests;

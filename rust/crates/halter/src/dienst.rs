//! The server: one thread per connection, one request after the other on a connection (section 3), the order of checks of
//! [`crate::pruefung`] and the execution of stages 28 to 31 with the leak lock (section 8). The tickets redeemed are held for
//! all connections under one lock. The stream of a connection is a [`Strom`]: under Linux the socket after the peer check of
//! section 2.3 ([`Dienst::verbindung`], [`annehmen`]); under Windows a connection of the pipe after the role from the SID of
//! section 2.2 ([`crate::pipe`]). What lies on the disk is a [`Speicher`].

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(target_os = "linux")]
use std::sync::{Arc, atomic::AtomicUsize};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
use rustix::event::{PollFd, PollFlags, poll};
use serde_json::{Map, Value, json};

#[cfg(unix)]
use crate::ablage::Ablage;
use crate::antwort;
use crate::antwortform::{self, Sammler};
use crate::b64;
use crate::code::Code;
use crate::eigenabfrage;
use crate::form::Op;
use crate::geheim::Geheim;
use crate::kette;
use crate::konfig::{Konfig, Ziel};
use crate::leck::{self, Sperre};
use crate::mcp;
use crate::modellwahl;
#[cfg(target_os = "linux")]
use crate::peer;
use crate::pruefung::{self, Aufrufer, Eintrag, Geprueft, Rolle, Sicht, ZEILE_MAX};
use crate::rahmen::Rahmenleser;
use crate::speicher::{Gehalten, Speicher};
use crate::strom::{Strom, Warten};
#[cfg(unix)]
use crate::suche;
use crate::ziel::{self, FRIST_KOPF, Koerper, Leitung};

/// Deadline for the first line after the connection.
pub const FRIST_ERSTE: Duration = Duration::from_secs(10);
/// Deadline for every further line after the last answer.
pub const FRIST_WEITERE: Duration = Duration::from_secs(300);
/// Most payload bytes of one line `teil`.
pub const TEIL_MAX: usize = 65_536;
/// Most bytes of the body of the own query at the gateway of the company (addendum "Gateway-Schlüssel im Halter"): a
/// longer answer is `antwort_ungueltig`, never cut.
pub const GATEWAY_KOERPER_MAX: usize = 4_194_304;

/// The journal of the delivered build under Linux: each line (with its LF) on stderr, which the unit hands to the journal. Under
/// Windows the program sets [`Dienst::journal`] to a function that also writes the event log (section 2.2a, "Ereignisprotokoll").
pub fn journal_stderr(zeile: &[u8]) {
    let _ = io::stderr().write_all(zeile);
}

/// The clock in ms since 1970.
#[must_use]
pub fn jetzt_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// The state of the holder shared by all connections.
pub struct Dienst {
    /// `halter.json`.
    pub konfig: Konfig,
    /// The disk: the store, the files of the chain and the model list.
    speicher: Box<dyn Speicher>,
    /// The own uid (Unix; 0 under Windows, where the account of a caller is its SID).
    pub konto: u32,
    /// End of step 4.
    pub start_ms: i64,
    /// The role groups: effective gid of a peer to its role (section 2.3a; empty under Windows).
    pub rollen: BTreeMap<u32, Rolle>,
    /// Folder of the chain; the start checked it (`start::kette_pruefen`), the holder never runs without it.
    pub kette: PathBuf,
    /// The clock (ms since 1970); [`jetzt_ms`] in the delivered build.
    pub uhr: fn() -> i64,
    /// Where each journal line goes, one call per line with its LF: [`journal_stderr`] after [`Dienst::mit_speicher`]; under
    /// Windows the program adds the event log (section 2.2a, "Ereignisprotokoll").
    pub journal: fn(&[u8]),
    benutzt: Mutex<BTreeMap<String, i64>>,
    leck_treffer: AtomicU64,
    /// How many lines `halter.kette_fehler` were written in this run (one per failed append).
    kette_fehler_zahl: AtomicU64,
    /// The last of them.
    kette_fehler_letzte: Mutex<Option<String>>,
    /// How many journal lines of the answer form of the first start were written in this run.
    antwortform_zahl: AtomicU64,
    /// The last of them.
    antwortform_letzte: Mutex<Option<String>>,
    /// Per account of the list ([`Dienst::listenkonto`]) and target: the model list of the last measured answer of
    /// `GET /models` in this run (answer form, section 4).
    modelllisten: Mutex<BTreeMap<(String, String), Vec<String>>>,
    /// How many lines `halter.modellwahl_fehler` were written in this run (one per failed write).
    modellwahl_fehler_zahl: AtomicU64,
    /// The last of them.
    modellwahl_fehler_letzte: Mutex<Option<String>>,
    /// The plans of the own query of `GET /models` (section 4, "Eigene Abfrage"), one per account of the list and target.
    eigen_plan: Mutex<BTreeMap<(String, String), eigenabfrage::Plan>>,
    /// How many own queries ran in this run (one journal line each).
    eigen_zahl: AtomicU64,
    /// The journal line of the last of them.
    eigen_letzte: Mutex<Option<String>>,
}

enum Zeile {
    Da(Vec<u8>),
    ZuGross,
    Ende,
}

/// The reader of lines of one connection.
struct Leser {
    vorrat: Vec<u8>,
    /// So many bytes of `vorrat` are known to hold no LF (the search never starts at the front again).
    ohne_lf: usize,
}

impl Leser {
    /// The next complete line in `vorrat` without its LF, if one is there.
    fn aus_vorrat(&mut self) -> Option<Vec<u8>> {
        let start = self.ohne_lf.min(self.vorrat.len());
        let Some(p) = self.vorrat[start..].iter().position(|b| *b == b'\n') else {
            self.ohne_lf = self.vorrat.len();
            return None;
        };
        let rest = self.vorrat.split_off(start + p + 1);
        let mut z = std::mem::replace(&mut self.vorrat, rest);
        z.pop();
        self.ohne_lf = 0;
        Some(z)
    }
}

impl Leser {
    /// The next complete line of `vorrat` (or `ZuGross` if it or the bytes without LF are over [`ZEILE_MAX`]), `None`
    /// if more bytes are needed. The reader of requests and the open stream share it, so one test holds both borders.
    fn fertige(&mut self) -> Option<Zeile> {
        if let Some(z) = self.aus_vorrat() {
            if z.len() > ZEILE_MAX {
                return Some(Zeile::ZuGross);
            }
            return Some(Zeile::Da(z));
        }
        (self.vorrat.len() > ZEILE_MAX).then_some(Zeile::ZuGross)
    }

    /// The next line from `strom` within `frist`; `setzen` sets the deadline of one read on `strom` ([`Strom::lesefrist`],
    /// which refuses a zero deadline as `UnixStream::set_read_timeout` does).
    fn naechste<Q: Read>(
        &mut self,
        strom: &mut Q,
        frist: Duration,
        setzen: impl Fn(&mut Q, Option<Duration>) -> io::Result<()>,
    ) -> Zeile {
        let ende = Instant::now() + frist;
        let mut buf = vec![0u8; 65_536];
        loop {
            if let Some(z) = self.fertige() {
                return z;
            }
            let rest = ende.saturating_duration_since(Instant::now());
            if rest.is_zero() || setzen(strom, Some(rest)).is_err() {
                return Zeile::Ende;
            }
            match strom.read(&mut buf) {
                Ok(0) => return Zeile::Ende,
                Ok(n) => self.vorrat.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Zeile::Ende,
            }
        }
    }
}

pub(crate) fn senden<S: Write>(strom: &mut S, wert: &Value) -> io::Result<()> {
    strom.write_all(&antwort::zeile(wert))
}

fn teile_senden<S: Write>(strom: &mut S, id: &Value, daten: &[u8]) -> io::Result<()> {
    for t in daten.chunks(TEIL_MAX) {
        senden(strom, &antwort::teil(id, t))?;
    }
    Ok(())
}

/// The answer of `git.aufruf` as lines of the holder: `beginn` with status and heads, `teil` per at most 65536 bytes, `ende`;
/// a break after the head is `ende` with `halter.leck_gesperrt` or `halter.ziel_fehler`.
struct GitZeilen<'a, S: Write> {
    strom: &'a mut S,
    id: &'a Value,
    /// `false` once a line could not be written: the connection ends.
    offen: bool,
}

impl<S: Write> GitZeilen<'_, S> {
    fn schicken(&mut self, wert: &Value) -> io::Result<()> {
        let r = senden(self.strom, wert);
        if r.is_err() {
            self.offen = false;
        }
        r
    }
}

impl<S: Write> crate::git::Ausgang for GitZeilen<'_, S> {
    fn kopf(&mut self, status: u16, zeilen: &[(String, String)]) -> io::Result<()> {
        let mut m = Map::new();
        for (n, w) in zeilen {
            let neu = match m.get(n).and_then(Value::as_str) {
                Some(alt) => format!("{alt}, {w}"),
                None => w.clone(),
            };
            m.insert(n.clone(), Value::String(neu));
        }
        let id = self.id;
        self.schicken(&antwort::beginn(id, status, m))
    }

    fn teil(&mut self, daten: &[u8]) -> io::Result<()> {
        let id = self.id;
        for t in daten.chunks(TEIL_MAX) {
            self.schicken(&antwort::teil(id, t))?;
        }
        Ok(())
    }

    fn ende(&mut self) -> io::Result<()> {
        let id = self.id;
        self.schicken(&antwort::ende(id))
    }

    fn abbruch(&mut self, code: crate::git::Code) {
        let c = if code == crate::git::Code::LeckGesperrt {
            Code::LeckGesperrt
        } else {
            Code::ZielFehler
        };
        let id = self.id;
        let _ = self.schicken(&antwort::ende_fehler(id, c));
    }
}

/// A head of `beginn` holds a secret (name or value).
fn kopf_leck(werte: &[Geheim], kopf: &Map<String, Value>) -> bool {
    kopf.iter().any(|(n, w)| {
        leck::trifft(werte, n.as_bytes())
            || w.as_str()
                .is_some_and(|w| leck::trifft(werte, w.as_bytes()))
    })
}

fn s<'a>(o: &'a Map<String, Value>, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or("")
}

impl Dienst {
    /// The state after step 4 under Unix: the store `ablage` of the uid `konto` and the model list next to the chain.
    #[cfg(unix)]
    #[must_use]
    pub fn neu(
        konfig: Konfig,
        ablage: Ablage,
        konto: u32,
        start_ms: i64,
        rollen: BTreeMap<u32, Rolle>,
        kette: PathBuf,
        uhr: fn() -> i64,
    ) -> Self {
        let speicher = Box::new(crate::speicher::Unix::neu(ablage, &kette, konto));
        let mut d = Self::mit_speicher(konfig, speicher, start_ms, kette, uhr);
        d.konto = konto;
        d.rollen = rollen;
        d
    }

    /// The state after step 4 on the disk `speicher` (under Windows [`crate::ablage_windows::Windows`]); the role of a caller
    /// comes from outside ([`crate::pipe`]).
    #[must_use]
    pub fn mit_speicher(
        konfig: Konfig,
        speicher: Box<dyn Speicher>,
        start_ms: i64,
        kette: PathBuf,
        uhr: fn() -> i64,
    ) -> Self {
        Dienst {
            konfig,
            speicher,
            konto: 0,
            start_ms,
            rollen: BTreeMap::new(),
            kette,
            uhr,
            journal: journal_stderr,
            benutzt: Mutex::new(BTreeMap::new()),
            leck_treffer: AtomicU64::new(0),
            kette_fehler_zahl: AtomicU64::new(0),
            kette_fehler_letzte: Mutex::new(None),
            antwortform_zahl: AtomicU64::new(0),
            antwortform_letzte: Mutex::new(None),
            modelllisten: Mutex::new(BTreeMap::new()),
            modellwahl_fehler_zahl: AtomicU64::new(0),
            modellwahl_fehler_letzte: Mutex::new(None),
            eigen_plan: Mutex::new(BTreeMap::new()),
            eigen_zahl: AtomicU64::new(0),
            eigen_letzte: Mutex::new(None),
        }
    }

    /// A hit of the leak lock for the request `g`: the fixed journal line on stderr and the line `halter.leck_gesperrt`
    /// in the chain (section 9), counted. The chain line names only the op and the target (`ziel` or `server` from
    /// `halter.json`), never a value or a part of the hit.
    fn leck(&self, g: &Geprueft) {
        let o = &g.anfrage;
        let ziel = o
            .get("ziel")
            .or_else(|| o.get("server"))
            .and_then(Value::as_str)
            .unwrap_or("");
        self.leck_bei(s(o, "op"), ziel);
    }

    /// A hit of the leak lock at `op` and `ziel`: the journal line, the chain line, counted.
    fn leck_bei(&self, op: &str, ziel: &str) {
        self.leck_treffer.fetch_add(1, Ordering::Relaxed);
        (self.journal)(kette::leck_journalzeile().as_bytes());
        let zeit = self.kette_zeit();
        if let Err(k) = kette::leck_zeile(&self.kette, zeit, op, ziel) {
            self.kette_fehler("halter.leck_gesperrt", k);
        }
    }

    /// How many hits of the leak lock wrote their journal line since the start.
    #[must_use]
    pub fn leck_treffer(&self) -> u64 {
        self.leck_treffer.load(Ordering::Relaxed)
    }

    #[cfg(target_os = "linux")]
    fn eigenes_konto(&self) -> String {
        self.konto.to_string()
    }

    /// The clock for a line of the chain, after the files the writer may make are prepared ([`Speicher::kette_vorbereiten`]).
    fn kette_zeit(&self) -> i64 {
        let zeit = (self.uhr)();
        self.speicher.kette_vorbereiten(&self.kette, zeit);
        zeit
    }

    /// The secrets with their values, read anew, and the entries of the view: each with its account and, for `mcp.*` and
    /// `mail.*`, the pseudonym of that account in `konten`.
    fn geheimnisse(&self) -> (Vec<Eintrag>, Vec<Gehalten>) {
        let alle = self.speicher.alle();
        let eintraege = alle
            .iter()
            .map(|g| Eintrag {
                name: g.name.clone(),
                konto: g.konto.clone(),
                person: if g.name.starts_with("mcp.") || g.name.starts_with("mail.") {
                    g.konto
                        .as_ref()
                        .and_then(|k| self.konfig.konten.get(k).cloned().flatten())
                } else {
                    None
                },
            })
            .collect();
        (eintraege, alle)
    }

    /// The account of the model list: the account a deputy named or the caller where the disk keeps a list per account
    /// ([`Speicher::je_konto`], Windows), else none (one list per target, Unix).
    fn listenkonto(&self, konto: &str) -> Option<String> {
        self.speicher.je_konto().then(|| konto.to_owned())
    }

    fn sicht(&self, aufrufer: &Aufrufer, eintraege: Vec<Eintrag>, strom: Option<&Value>) -> Sicht {
        let benutzt: BTreeSet<String> = self
            .benutzt
            .lock()
            .map(|b| b.keys().cloned().collect())
            .unwrap_or_default();
        Sicht {
            aufrufer: aufrufer.clone(),
            jetzt_ms: (self.uhr)(),
            start_ms: self.start_ms,
            kids: self.konfig.kids.clone(),
            benutzt,
            // the form of the human proof is open (OPEN 1): no proof is valid, so setzen and loeschen never pass
            nachweis_gueltig: false,
            ziele: self
                .konfig
                .ziele
                .iter()
                .map(|(n, z)| (n.clone(), z.regel.clone()))
                .collect(),
            server: self
                .konfig
                .server
                .iter()
                .map(|(n, z)| (n.clone(), z.regel.clone()))
                .collect(),
            geheimnisse: eintraege,
            strom: strom.cloned(),
            konten: self.konfig.konten.keys().cloned().collect(),
        }
    }

    /// Redeems `einmal` under the one lock; `false` if it was redeemed already.
    fn einloesen(&self, einmal: &str, ablauf: i64) -> bool {
        let Ok(mut b) = self.benutzt.lock() else {
            return false;
        };
        let jetzt = (self.uhr)();
        b.retain(|_, a| *a > jetzt);
        if b.contains_key(einmal) {
            return false;
        }
        b.insert(einmal.to_owned(), ablauf);
        true
    }

    /// How many journal lines of the answer form (section 4, "Antwortform im Erststart") were written in this run;
    /// 0 without the switch `erststart_antwortform`.
    #[must_use]
    pub fn antwortform_zahl(&self) -> u64 {
        self.antwortform_zahl.load(Ordering::Relaxed)
    }

    /// The last journal line of the answer form of this run, `None` before the first.
    #[must_use]
    pub fn antwortform_letzte(&self) -> Option<String> {
        self.antwortform_letzte.lock().ok().and_then(|z| z.clone())
    }

    /// The model list of the last measured answer of `GET /models` of `ziel` (for the account of the list `konto`) in this
    /// run, empty before the first.
    fn modellliste(&self, konto: Option<&str>, ziel: &str) -> Vec<String> {
        self.modelllisten
            .lock()
            .ok()
            .and_then(|m| m.get(&schluessel(konto, ziel)).cloned())
            .unwrap_or_default()
    }

    /// Keeps `ids` as the model list of `ziel` for the account of the list `konto`.
    fn modellliste_setzen(&self, konto: Option<&str>, ziel: &str, ids: Vec<String>) {
        if let Ok(mut m) = self.modelllisten.lock() {
            m.insert(schluessel(konto, ziel), ids);
        }
    }

    /// Writes the journal line of the answer form to the journal, counts it and keeps it as the last one.
    fn antwortform_schreiben(&self, zeile: String) {
        (self.journal)(zeile.as_bytes());
        self.antwortform_zahl.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut z) = self.antwortform_letzte.lock() {
            *z = Some(zeile);
        }
    }

    /// The folder of the model list (`modellwahl` next to the folder of the chain), `None` if the chain has no parent.
    #[must_use]
    pub fn modellwahl_ordner(&self) -> Option<PathBuf> {
        self.speicher.liste_ordner()
    }

    /// How many lines `halter.modellwahl_fehler` were written in this run.
    #[must_use]
    pub fn modellwahl_fehler_zahl(&self) -> u64 {
        self.modellwahl_fehler_zahl.load(Ordering::Relaxed)
    }

    /// The last line `halter.modellwahl_fehler` of this run, `None` before the first.
    #[must_use]
    pub fn modellwahl_fehler_letzte(&self) -> Option<String> {
        self.modellwahl_fehler_letzte
            .lock()
            .ok()
            .and_then(|z| z.clone())
    }

    /// The file of `datei` (`liste` or `zuletzt` of `copilot`, `gateway` for the list of the gateway of the company) of the
    /// target `ziel`; `None` if the name breaks [`modellwahl::ziel_gilt`] or holds a value of `werte` (the leak lock), so
    /// that no secret ever stands in a file name.
    fn modellwahl_datei(datei: &str, ziel: &str, werte: &[Geheim]) -> Option<String> {
        if leck::trifft(werte, ziel.as_bytes()) {
            return None;
        }
        match datei {
            "zuletzt" => modellwahl::zuletzt_datei(ziel),
            "gateway" => modellwahl::gateway_liste_datei(ziel),
            _ => modellwahl::liste_datei(ziel),
        }
    }

    /// Lays `wert` down as the file `datei` (`liste` or `zuletzt`) of the target `ziel` (decision of the orchestrator,
    /// 29.11.2026: one list per target; under Windows per target and account `konto`, decision of the orchestrator, 01.12.2026,
    /// to OPEN 30). A failed write removes the old file, so that the readers see `nicht_geprueft`,
    /// and gives one journal line `halter.modellwahl_fehler` with the class; a name without a file
    /// ([`Dienst::modellwahl_datei`]) gives the class [`modellwahl::NAME_UNGUELTIG`] and writes nothing. The holder goes on
    /// and the request stays unchanged (fail closed). `true` if the file was written.
    fn modellwahl_ablegen(
        &self,
        konto: Option<&str>,
        datei: &str,
        ziel: &str,
        werte: &[Geheim],
        wert: &Value,
    ) -> bool {
        let klasse = match Self::modellwahl_datei(datei, ziel, werte) {
            None => modellwahl::NAME_UNGUELTIG,
            Some(name) => {
                let Err(klasse) =
                    self.speicher
                        .liste_schreiben(konto, &name, &modellwahl::inhalt(wert))
                else {
                    return true;
                };
                let _ = self.speicher.liste_entfernen(konto, &name);
                klasse
            }
        };
        // the journal names the kind of file of section 4 (`liste` or `zuletzt`); the list of the gateway is a list
        let zeile =
            modellwahl::fehler_zeile(if datei == "gateway" { "liste" } else { datei }, klasse);
        (self.journal)(zeile.as_bytes());
        self.modellwahl_fehler_zahl.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut z) = self.modellwahl_fehler_letzte.lock() {
            *z = Some(zeile);
        }
        false
    }

    /// How many own queries ran in this run (section 4, "Eigene Abfrage").
    #[must_use]
    pub fn eigenabfrage_zahl(&self) -> u64 {
        self.eigen_zahl.load(Ordering::Relaxed)
    }

    /// The journal line of the last own query of this run, `None` before the first.
    #[must_use]
    pub fn eigenabfrage_letzte(&self) -> Option<String> {
        self.eigen_letzte.lock().ok().and_then(|z| z.clone())
    }

    /// The kind of the own query of the target `z`: `liste` and the path `GET /models` for a target with
    /// [`modellwahl::SCHLUESSEL`], `gateway` and `GET /v1/models` for one with [`modellwahl::GATEWAY_SCHLUESSEL`]
    /// (addendum "Gateway-Schlüssel im Halter", 18.12.2026); `None` for every other target.
    fn eigene_art(z: &Ziel) -> Option<(&'static str, &'static str)> {
        match z.regel.schluessel.as_str() {
            modellwahl::SCHLUESSEL => Some(("liste", eigenabfrage::PFAD)),
            modellwahl::GATEWAY_SCHLUESSEL => Some(("gateway", modellwahl::GATEWAY_PFAD)),
            _ => None,
        }
    }

    /// The targets of the own query, in the order of their names: every target of `halter.json` that holds
    /// [`modellwahl::SCHLUESSEL`] or [`modellwahl::GATEWAY_SCHLUESSEL`], has a rule for the path of its kind
    /// ([`Dienst::eigene_art`], as stage 15) and whose name gives a file of the list ([`Dienst::modellwahl_datei`];
    /// decision of the orchestrator, 29.11.2026: each target is asked itself).
    fn eigene_ziele(&self, werte: &[Geheim]) -> Vec<(&str, &Ziel)> {
        self.konfig
            .ziele
            .iter()
            .filter(|(name, z)| {
                Self::eigene_art(z).is_some_and(|(datei, pfad)| {
                    z.regel
                        .pfade
                        .iter()
                        .any(|r| pruefung::regel_passt(r, eigenabfrage::METHODE, pfad))
                        && Self::modellwahl_datei(datei, name, werte).is_some()
                })
            })
            .map(|(name, z)| (name.as_str(), z))
            .collect()
    }

    /// One look of the own query (section 4, "Eigene Abfrage") at every target of [`Dienst::eigene_ziele`], one after the
    /// other: with the token read anew from the store and the list of the target read by the rule of the readers, the plan
    /// of the target decides; when due, the holder sends exactly `GET /models` to it, lays its list down through the same
    /// writer as for a measurement of the CLI and writes one journal line `halter.eigenabfrage` for it. Returns these
    /// lines in the order of the targets, empty if nothing was due.
    ///
    /// Where the disk keeps a list per account (Windows), the look runs for each account of `konten` with the token of that
    /// account, and the plan, the list and the line belong to the target and the account (decision of the orchestrator,
    /// 01.12.2026, to OPEN 35: an own query per account, else none).
    pub fn eigenabfrage(&self) -> Vec<String> {
        let alle = self.speicher.alle();
        let werte: Vec<Geheim> = alle
            .iter()
            .map(|g| Geheim::neu(g.wert.bytes().to_vec()))
            .collect();
        let mut zeilen = Vec::new();
        for konto in self.eigene_konten() {
            for (name, z) in self.eigene_ziele(&werte) {
                // the secret the target names: `anmeldung.copilot` or `anmeldung.gateway`
                let token = alle
                    .iter()
                    .find(|g| g.name == z.regel.schluessel && (konto.is_none() || g.konto == konto))
                    .map(|g| &g.wert);
                let abdruck = token.map(|t| crate::sha512::sha512(&[t.bytes()]));
                if let Some(zeile) =
                    self.eigenabfrage_bei(konto.as_deref(), name, z, abdruck, token, &werte)
                {
                    zeilen.push(zeile);
                }
            }
        }
        zeilen
    }

    /// The accounts of the own query: each account of `konten` where the disk keeps a list per account, else the one
    /// account of the store (`None`).
    fn eigene_konten(&self) -> Vec<Option<String>> {
        if self.speicher.je_konto() {
            self.konfig.konten.keys().cloned().map(Some).collect()
        } else {
            vec![None]
        }
    }

    /// The look of [`Dienst::eigenabfrage`] at the target `z` named `name` for the account of the list `konto` with the held
    /// `token` (`None` without one) and its fingerprint `abdruck`: the plan of the target, the query, the list of the target,
    /// the journal line. `None` if nothing was due.
    fn eigenabfrage_bei(
        &self,
        konto: Option<&str>,
        name: &str,
        z: &Ziel,
        abdruck: Option<[u8; 64]>,
        token: Option<&Geheim>,
        werte: &[Geheim],
    ) -> Option<String> {
        let (art, _) = Self::eigene_art(z)?;
        let datei = Self::modellwahl_datei(art, name, werte)?;
        let jetzt = (self.uhr)();
        let gilt = self
            .speicher
            .liste_lesen(konto, &datei)
            .is_some_and(|b| eigenabfrage::liste_gilt(&b, jetzt));
        let anlass = self
            .eigen_plan
            .lock()
            .ok()?
            .entry(schluessel(konto, name))
            .or_default()
            .anlass(abdruck, gilt, jetzt)?;
        let token = token?;
        let (liste, ergebnis, status) = self.eigen_messen(konto, name, z, token, werte);
        let geschrieben = self.modellwahl_ablegen(konto, art, name, werte, &liste);
        if let Ok(mut p) = self.eigen_plan.lock() {
            p.entry(schluessel(konto, name))
                .or_default()
                .ergebnis(eigenabfrage::Ende::aus(geschrieben, ergebnis));
        }
        let zeile = eigenabfrage::zeile(anlass, name, ergebnis, status);
        (self.journal)(zeile.as_bytes());
        self.eigen_zahl.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut z) = self.eigen_letzte.lock() {
            *z = Some(zeile.clone());
        }
        Some(zeile)
    }

    /// `GET /models` at `z` (named `name` in `halter.json`) with `token`, the way of every call: the request of
    /// [`ziel::anfrage`] without own heads, query or body, the deadlines to the target, the leak lock on every head and
    /// every piece of the body (a hit gives the journal line and the chain line with `op` `modell.aufruf`), the copy read
    /// as in the measurement of the CLI. Returns the list, the result for the journal line and the status of the target.
    fn eigen_messen(
        &self,
        konto: Option<&str>,
        name: &str,
        z: &Ziel,
        token: &Geheim,
        werte: &[Geheim],
    ) -> (Value, &'static str, Option<u16>) {
        let gateway = z.regel.schluessel == modellwahl::GATEWAY_SCHLUESSEL;
        let ohne = |grund: &'static str, status: Option<u16>| {
            let jetzt = Some((self.uhr)());
            let liste = if gateway {
                modellwahl::gateway_ohne_messung(grund, jetzt)
            } else {
                modellwahl::ohne_messung(grund, jetzt)
            };
            (liste, grund, status)
        };
        let pfad = if gateway {
            modellwahl::GATEWAY_PFAD
        } else {
            eigenabfrage::PFAD
        };
        let anfrage = Geheim::neu(ziel::anfrage(
            eigenabfrage::METHODE,
            &format!("{}{}", z.praefix, pfad),
            &z.adresse,
            &Map::new(),
            token.bytes(),
            None,
            false,
        ));
        let Ok(mut l) = ziel::verbinden(&z.adresse) else {
            return ohne(modellwahl::NICHT_ERREICHBAR, None);
        };
        let gesendet = l
            .sockel()
            .schreibfrist(Some(FRIST_KOPF))
            .and_then(|()| l.write_all(anfrage.bytes()));
        drop(anfrage);
        if gesendet.is_err() {
            return ohne(modellwahl::NICHT_ERREICHBAR, None);
        }
        let Ok((k, vorrat)) = ziel::kopf_lesen(l.as_mut(), FRIST_KOPF) else {
            return ohne(modellwahl::NICHT_ERREICHBAR, None);
        };
        let status = Some(k.status);
        if k.zeilen
            .iter()
            .any(|(n, w)| leck::trifft(werte, n.as_bytes()) || leck::trifft(werte, w.as_bytes()))
        {
            self.leck_bei("modell.aufruf", name);
            let (liste, _, st) = ohne(modellwahl::UNGUELTIG, status);
            return (liste, eigenabfrage::LECK, st);
        }
        if k.komprimiert() {
            return ohne(modellwahl::UNGUELTIG, status);
        }
        let Ok(mut koerper) = Koerper::neu(l.as_mut(), &k, vorrat, eigenabfrage::METHODE) else {
            return ohne(modellwahl::UNGUELTIG, status);
        };
        let mut kopie = Sammler::neu();
        let mut roh: Vec<u8> = Vec::new();
        let mut sperre = Sperre::neu(werte);
        loop {
            match koerper.naechstes() {
                Ok(Some(b)) => {
                    if gateway {
                        // the body of the gateway is read whole, at most as much as one list may come from
                        if roh.len() + b.len() > GATEWAY_KOERPER_MAX {
                            return ohne(modellwahl::UNGUELTIG, status);
                        }
                        roh.extend_from_slice(&b);
                    } else {
                        kopie.schieben(&b);
                    }
                    if sperre.schieben(&b).is_err() {
                        self.leck_bei("modell.aufruf", name);
                        let (liste, _, st) = ohne(modellwahl::UNGUELTIG, status);
                        return (liste, eigenabfrage::LECK, st);
                    }
                }
                Ok(None) => break,
                Err(_) => return ohne(modellwahl::UNGUELTIG, status),
            }
        }
        let liste = if gateway {
            modellwahl::gateway_liste(k.status, &roh, (self.uhr)())
        } else {
            let gelesen = kopie.lesen(werte, true, k.status);
            self.modellliste_setzen(konto, name, gelesen.werte.ids.clone());
            modellwahl::liste_aus(&gelesen, k.status, (self.uhr)())
        };
        let ergebnis = if liste["stand"] == eigenabfrage::GEMESSEN {
            eigenabfrage::GEMESSEN
        } else {
            modellwahl::grund_ohne_liste(k.status)
        };
        (liste, ergebnis, status)
    }

    /// How many lines `halter.kette_fehler` were written in this run.
    #[must_use]
    pub fn kette_fehler_zahl(&self) -> u64 {
        self.kette_fehler_zahl.load(Ordering::Relaxed)
    }

    /// The last line `halter.kette_fehler` of this run, `None` before the first.
    #[must_use]
    pub fn kette_fehler_letzte(&self) -> Option<String> {
        self.kette_fehler_letzte.lock().ok().and_then(|z| z.clone())
    }

    /// A line of the kind `art` could not be appended (class `klasse`): one journal line `halter.kette_fehler` for each
    /// failed append, never a quiet return (decision of the orchestrator, 28.11.2026). No path, no content.
    fn kette_fehler(&self, art: &str, klasse: &str) {
        let zeile = kette::fehler_zeile(art, klasse);
        (self.journal)(zeile.as_bytes());
        self.kette_fehler_zahl.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut z) = self.kette_fehler_letzte.lock() {
            *z = Some(zeile);
        }
    }

    /// Writes the line of a refused ticket to the chain; a failed append gives `halter.kette_fehler`.
    fn kette_schreiben(&self, code: Code, sch: &pruefung::ScheinAbgelehnt) {
        if let Err(k) = kette::schein_abgelehnt(&self.kette, self.kette_zeit(), code, sch) {
            self.kette_fehler("mcp.schein_abgelehnt", k);
        }
    }

    /// Writes the line `halter.pfad_verboten` of a refused path to the chain (section 9); a failed append gives
    /// `halter.kette_fehler`.
    fn pfad_schreiben(&self, p: &pruefung::PfadAbgelehnt) {
        if let Err(k) = kette::pfad_zeile(&self.kette, self.kette_zeit(), p) {
            self.kette_fehler("halter.pfad_verboten", k);
        }
    }

    /// The role of the peer of `strom` (stage 2).
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn aufrufer(&self, strom: &UnixStream) -> Aufrufer {
        let konto = self.eigenes_konto();
        let rolle = peer::messen(strom).ok().and_then(|p| {
            if !self.konfig.konten.contains_key(&p.uid.to_string()) {
                return None;
            }
            peer::rolle(&p, self.konto, &self.rollen)
        });
        Aufrufer {
            rolle,
            konto,
            vertreter: false,
        }
    }

    /// Serves one connection of the socket until it ends (the role from the peer, section 2.3).
    #[cfg(target_os = "linux")]
    pub fn verbindung(&self, strom: UnixStream) {
        let aufrufer = self.aufrufer(&strom);
        self.bedienen(strom, &aufrufer);
    }

    /// Serves the connection `strom` of the measured `aufrufer` until it ends: line after line, the first within
    /// [`FRIST_ERSTE`], every further one within [`FRIST_WEITERE`] after the last answer (section 3).
    pub fn bedienen<S: Strom>(&self, mut strom: S, aufrufer: &Aufrufer) {
        let mut leser = Leser {
            vorrat: Vec::new(),
            ohne_lf: 0,
        };
        let mut frist = FRIST_ERSTE;
        loop {
            let zeile = match leser.naechste(&mut strom, frist, S::lesefrist) {
                Zeile::Da(z) => z,
                Zeile::ZuGross => {
                    let _ = senden(&mut strom, &antwort::fehler(None, Code::ZuGross));
                    return;
                }
                Zeile::Ende => return,
            };
            if !self.anfrage(&mut strom, &mut leser, aufrufer, &zeile) {
                return;
            }
            frist = FRIST_WEITERE;
        }
    }

    /// One request; `false` ends the connection.
    fn anfrage<S: Strom>(
        &self,
        strom: &mut S,
        leser: &mut Leser,
        aufrufer: &Aufrufer,
        zeile: &[u8],
    ) -> bool {
        let (eintraege, alle) = self.geheimnisse();
        let sicht = self.sicht(aufrufer, eintraege, None);
        let g = match pruefung::pruefen(zeile, &sicht) {
            Ok(g) => g,
            Err(a) => {
                if let Some(sch) = &a.schein {
                    self.kette_schreiben(a.code, sch);
                }
                if let Some(p) = &a.pfad {
                    self.pfad_schreiben(p);
                }
                let weiter = a.code != Code::Peer;
                return senden(strom, &antwort::fehler(a.id.as_ref(), a.code)).is_ok() && weiter;
            }
        };
        let werte: Vec<Geheim> = alle
            .iter()
            .map(|h| Geheim::neu(h.wert.bytes().to_vec()))
            .collect();
        // the account of the caller in stages 16 and 17: the account a deputy of the role `bruecke` named, else its own
        let konto = g.konto.as_deref().unwrap_or(aufrufer.konto.as_str());
        let wert_von = |name: &str, konto: Option<&str>| {
            alle.iter()
                .find(|h| h.name == name && h.konto.as_deref() == konto)
                .map(|h| &h.wert)
        };
        // a model secret: `modell.*` in the area `maschine` (no account), `anmeldung.*` of the account
        let modell_wert =
            |name: &str| wert_von(name, (!name.starts_with("modell.")).then_some(konto));
        // an MCP secret: by name and pseudonym (stage 16), of the account that holds it
        let mcp_wert = |name: &str, person: &str| {
            sicht
                .geheimnisse
                .iter()
                .rev()
                .find(|e| e.name == name && e.person.as_deref() == Some(person))
                .and_then(|e| wert_von(name, e.konto.as_deref()))
        };
        let o = &g.anfrage;
        match g.op {
            Op::Vorhanden => {
                // by `ziel` the holder takes the name of the secret from `halter.json` (stage 14 knows the target)
                let name = match o.get("ziel").and_then(Value::as_str) {
                    Some(z) => self
                        .konfig
                        .ziele
                        .get(z)
                        .map_or("", |z| z.regel.schluessel.as_str()),
                    None => s(o, "name"),
                };
                let da = if name.starts_with("modell.") {
                    sicht
                        .geheimnisse
                        .iter()
                        .any(|e| e.name == name && e.konto.is_none())
                } else if let Some(k) = g.konto.as_deref() {
                    // the deputy of the role `bruecke` asks for the account it named (section 2.1, rule 3)
                    sicht
                        .geheimnisse
                        .iter()
                        .any(|e| e.name == name && e.konto.as_deref() == Some(k))
                } else {
                    !aufrufer.vertreter
                        && sicht.geheimnisse.iter().any(|e| {
                            e.name == name && e.konto.as_deref() == Some(aufrufer.konto.as_str())
                        })
                };
                senden(strom, &antwort::ok(&g.id, Some(("vorhanden", json!(da))))).is_ok()
            }
            Op::ModellSuche => {
                let Some(z) = self.konfig.ziele.get(s(o, "ziel")) else {
                    return senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok();
                };
                let Some(wert) = modell_wert(&z.regel.schluessel) else {
                    return senden(strom, &antwort::fehler(Some(&g.id), Code::KeinSchluessel))
                        .is_ok();
                };
                suche_senden(strom, &g, wert)
            }
            Op::McpAufruf => self.mcp(strom, &g, &werte, &mcp_wert),
            Op::McpListe => self.mcp_liste(strom, &g, &werte, &mcp_wert),
            Op::ModellAufruf | Op::ModellStrom => {
                let Some(z) = self.konfig.ziele.get(s(o, "ziel")) else {
                    return senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok();
                };
                let Some(wert) = modell_wert(&z.regel.schluessel) else {
                    return senden(strom, &antwort::fehler(Some(&g.id), Code::KeinSchluessel))
                        .is_ok();
                };
                self.modell(strom, leser, aufrufer, &g, z, wert, &werte)
            }
            Op::AnmeldungUebergeben => self.uebergeben(strom, &g, aufrufer),
            Op::GitAufruf => {
                // the secrets of the caller for the git targets: `anmeldung.*` of its account (contract git-adapter, section 1)
                let mut eigene = BTreeMap::new();
                for z in self.konfig.git.ziele.values() {
                    if let Some(w) = wert_von(&z.schluessel, Some(konto)) {
                        eigene.insert(z.schluessel.clone(), Geheim::neu(w.bytes().to_vec()));
                    }
                }
                self.git(strom, &g, &eigene, &werte)
            }
            // setzen and loeschen never pass stage 27 (no valid proof, OPEN 1); strom.teil and strom.ende never pass
            // stage 7a without an open stream
            Op::Setzen | Op::Loeschen | Op::StromTeil | Op::StromEnde => {
                senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok()
            }
        }
    }

    /// `git.aufruf` (contract `rust/spec/git-adapter/README.md`): the request of the model path as [`crate::git::Anfrage`],
    /// stages G1 to G7 and the call through [`crate::git::bearbeiten`]; the answer goes out as `beginn`, `teil` and `ende`,
    /// a refusal of the stages as an answer of the target with `x-werkbank-code`. The approvals come signed in the request
    /// and are redeemed under the one lock of the tickets. One journal line per request, never a head, a body or a value.
    fn git<S: Write>(
        &self,
        strom: &mut S,
        g: &Geprueft,
        eigene: &BTreeMap<String, Geheim>,
        werte: &[Geheim],
    ) -> bool {
        let o = &g.anfrage;
        let Some(koerper) = b64::dekodieren(s(o, "koerper_b64")) else {
            return senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok();
        };
        let mut pfad = s(o, "pfad").to_owned();
        if let Some(a) = o.get("abfrage").and_then(Value::as_str) {
            pfad.push('?');
            pfad.push_str(a);
        }
        let mut kopf: Vec<(String, String)> = o
            .get("kopf")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(n, w)| w.as_str().map(|w| (n.clone(), w.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(a) = o.get("anmeldung").and_then(Value::as_str) {
            kopf.push(("authorization".to_owned(), a.to_owned()));
        }
        let anfrage = crate::git::Anfrage {
            methode: s(o, "methode").to_owned(),
            pfad,
            host: s(o, "host").to_owned(),
            kopf,
            koerper,
        };
        let leer = Vec::new();
        let einloesen = |e: &[(String, i64)]| self.alle_einloesen(e);
        let freigaben = crate::git::Signiert {
            liste: o
                .get("freigaben")
                .and_then(Value::as_array)
                .unwrap_or(&leer),
            kids: &self.konfig.kids,
            jetzt_ms: (self.uhr)(),
            start_ms: self.start_ms,
            einloesen: &einloesen,
        };
        let teil = crate::git::Halterteil {
            konfig: &self.konfig.git,
            werte: eigene,
            sperre: Some(werte),
            freigaben: &freigaben,
        };
        let mut aus = GitZeilen {
            strom,
            id: &g.id,
            offen: true,
        };
        let b = crate::git::bearbeiten(&teil, &anfrage, &mut aus);
        if b.code == Some(crate::git::Code::LeckGesperrt) {
            self.leck_treffer.fetch_add(1, Ordering::Relaxed);
        }
        (self.journal)(format!("{}\n", b.zeile(Some(&anfrage))).as_bytes());
        aus.offen
    }

    /// Redeems every `einmal` of `e` under the one lock, all or none; `false` if one was redeemed already or stands twice.
    fn alle_einloesen(&self, e: &[(String, i64)]) -> bool {
        let Ok(mut b) = self.benutzt.lock() else {
            return false;
        };
        let jetzt = (self.uhr)();
        b.retain(|_, a| *a > jetzt);
        let neu: BTreeSet<&str> = e.iter().map(|(k, _)| k.as_str()).collect();
        if neu.len() != e.len() || e.iter().any(|(k, _)| b.contains_key(k)) {
            return false;
        }
        for (k, a) in e {
            b.insert(k.clone(), *a);
        }
        true
    }

    /// `anmeldung.uebergeben` (section 4; Windows): the line `halter.anmeldung_uebergeben` in the chain before the effect, then
    /// the value laid down under the measured account of the caller, never another. A line that cannot be appended lays nothing
    /// down and answers `halter.intern` after the journal line `halter.kette_fehler`; a store that takes no handing over (Unix,
    /// where `werkbank-anmelden` writes the file itself) answers `halter.intern` without a line.
    fn uebergeben<S: Write>(&self, strom: &mut S, g: &Geprueft, aufrufer: &Aufrufer) -> bool {
        let intern =
            |strom: &mut S| senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok();
        let o = &g.anfrage;
        let name = s(o, "name");
        let Some(wert) = b64::dekodieren(s(o, "wert_b64")).map(Geheim::neu) else {
            return intern(strom);
        };
        if !self.speicher.nimmt_uebergabe() {
            return intern(strom);
        }
        let zeit = self.kette_zeit();
        if let Err(k) = kette::uebergeben_zeile(&self.kette, zeit, &aufrufer.konto, name) {
            self.kette_fehler("halter.anmeldung_uebergeben", k);
            return intern(strom);
        }
        if self
            .speicher
            .uebergeben(&aufrufer.konto, name, wert.bytes())
            .is_err()
        {
            return intern(strom);
        }
        senden(strom, &antwort::ok(&g.id, None)).is_ok()
    }
}

/// The key of a model list and of a plan of the own query: the account of the list (empty for none) and the target.
fn schluessel(konto: Option<&str>, ziel: &str) -> (String, String) {
    (konto.unwrap_or("").to_owned(), ziel.to_owned())
}

/// `modell.suche` with the value `wert` (section 4): the search of the paths of the request, the counts in the answer.
#[cfg(unix)]
fn suche_senden<S: Write>(strom: &mut S, g: &Geprueft, wert: &Geheim) -> bool {
    let pfade: Vec<PathBuf> = g
        .anfrage
        .get("pfade")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
    let wurzeln: Vec<&std::path::Path> = pfade.iter().map(PathBuf::as_path).collect();
    let e = suche::durchsuchen(wert.bytes(), &wurzeln, suche::PUFFER);
    let feld = json!({"dateien": e.dateien, "nicht_lesbar": e.nicht_lesbar,
        "treffer": e.treffer, "uebersprungen": e.uebersprungen});
    senden(strom, &antwort::ok(&g.id, Some(("suche", feld)))).is_ok()
}

// `modell.suche` under Windows (`halter.intern` until OPEN 27 is decided) stands in `sys/windows.rs`. A target that is neither
// Unix nor Windows has no `suche_senden` and does not build (fail closed).
#[cfg(windows)]
use crate::sys::windows::suche_senden;

impl Dienst {
    fn mcp<'a, S: Write>(
        &self,
        strom: &mut S,
        g: &Geprueft,
        werte: &[Geheim],
        wert_von: &dyn Fn(&str, &str) -> Option<&'a Geheim>,
    ) -> bool {
        let o = &g.anfrage;
        let Some(server) = self.konfig.server.get(s(o, "server")) else {
            return senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok();
        };
        let Some(token) = wert_von(&server.regel.schluessel, s(o, "person")) else {
            return senden(strom, &antwort::fehler(Some(&g.id), Code::KeinSchluessel)).is_ok();
        };
        if let Some((einmal, ablauf)) = &g.einloesen
            && !self.einloesen(einmal, *ablauf)
        {
            if let Some(d) = &g.digest {
                let sch = pruefung::ScheinAbgelehnt {
                    digest: d.clone(),
                    lauf: s(o, "lauf").to_owned(),
                    server: s(o, "server").to_owned(),
                    werkzeug: s(o, "werkzeug").to_owned(),
                };
                self.kette_schreiben(Code::ScheinBenutzt, &sch);
            }
            return senden(strom, &antwort::fehler(Some(&g.id), Code::ScheinBenutzt)).is_ok();
        }
        let argumente = o.get("argumente").cloned().unwrap_or(Value::Null);
        let zeile = match mcp::aufrufen(server, s(o, "werkzeug"), &argumente, token, werte) {
            Ok(mcp::Ausgang::Ergebnis(e)) => {
                antwort::ok(&g.id, Some(("ergebnis", Value::Object(e))))
            }
            Ok(mcp::Ausgang::Fehler(n)) => antwort::mcp_fehler(&g.id, n),
            Err(c) => {
                if c == Code::LeckGesperrt {
                    self.leck(g);
                }
                antwort::fehler(Some(&g.id), c)
            }
        };
        senden(strom, &zeile).is_ok()
    }

    /// `mcp.liste` (section 15.4): the tools of the server with the token of the person; no ticket, no line on success
    /// (like a reading `mcp.aufruf`), a hit of the leak lock writes its lines with the op `mcp.liste`.
    fn mcp_liste<'a, S: Write>(
        &self,
        strom: &mut S,
        g: &Geprueft,
        werte: &[Geheim],
        wert_von: &dyn Fn(&str, &str) -> Option<&'a Geheim>,
    ) -> bool {
        let o = &g.anfrage;
        let Some(server) = self.konfig.server.get(s(o, "server")) else {
            return senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok();
        };
        let Some(token) = wert_von(&server.regel.schluessel, s(o, "person")) else {
            return senden(strom, &antwort::fehler(Some(&g.id), Code::KeinSchluessel)).is_ok();
        };
        let zeile = match mcp::liste(server, token, werte) {
            Ok(mcp::Liste::Werkzeuge(w)) => {
                antwort::ok(&g.id, Some(("werkzeuge", Value::Array(w))))
            }
            Ok(mcp::Liste::Fehler(n)) => antwort::mcp_fehler(&g.id, n),
            Err(c) => {
                if c == Code::LeckGesperrt {
                    self.leck(g);
                }
                antwort::fehler(Some(&g.id), c)
            }
        };
        senden(strom, &zeile).is_ok()
    }

    /// `modell.aufruf` and `modell.strom`. Exactly `GET /models` of `modell.aufruf` at a target that holds
    /// [`modellwahl::SCHLUESSEL`] is a measurement of the model list (section 4, "Modellliste ablegen"), with or without
    /// the switch: every such request lays the list of that target down (its own file), a measured one after the complete
    /// body, else one `nicht_geprueft` ([`modellwahl::NICHT_ERREICHBAR`] before the head of the target,
    /// [`modellwahl::UNGUELTIG`] after it; a complete body with 401 or 403 [`modellwahl::NICHT_BERECHTIGT`]).
    #[allow(
        clippy::too_many_arguments,
        reason = "one call carries the connection, its reader and the checked request"
    )]
    fn modell<S: Strom>(
        &self,
        strom: &mut S,
        leser: &mut Leser,
        aufrufer: &Aufrufer,
        g: &Geprueft,
        z: &Ziel,
        wert: &Geheim,
        werte: &[Geheim],
    ) -> bool {
        let o = &g.anfrage;
        let misst = g.op == Op::ModellAufruf
            && s(o, "methode") == "GET"
            && s(o, "pfad") == "/models"
            && z.regel.schluessel == modellwahl::SCHLUESSEL;
        let mut offen = misst.then_some(modellwahl::NICHT_ERREICHBAR);
        let weiter = self.modell_weg(strom, leser, aufrufer, g, z, wert, werte, &mut offen);
        if let Some(grund) = offen {
            let liste = modellwahl::ohne_messung(grund, Some((self.uhr)()));
            let lk = self.listenkonto(g.konto.as_deref().unwrap_or(&aufrufer.konto));
            self.modellwahl_ablegen(lk.as_deref(), "liste", s(o, "ziel"), werte, &liste);
        }
        weiter
    }

    /// The way of [`Dienst::modell`]; `offen` is `Some` while a measurement of the model list has not been laid down.
    #[allow(
        clippy::too_many_arguments,
        clippy::many_single_char_names,
        clippy::similar_names,
        reason = "one call carries the connection, its reader and the checked request"
    )]
    fn modell_weg<S: Strom>(
        &self,
        strom: &mut S,
        leser: &mut Leser,
        aufrufer: &Aufrufer,
        g: &Geprueft,
        z: &Ziel,
        wert: &Geheim,
        werte: &[Geheim],
        offen: &mut Option<&'static str>,
    ) -> bool {
        let o = &g.anfrage;
        let ist_strom = g.op == Op::ModellStrom;
        let methode = if ist_strom { "GET" } else { s(o, "methode") };
        let mut ziel_text = format!("{}{}", z.praefix, s(o, "pfad"));
        if let Some(a) = o.get("abfrage").and_then(Value::as_str) {
            ziel_text.push('?');
            ziel_text.push_str(a);
        }
        let koerper = if ist_strom {
            None
        } else {
            match b64::dekodieren(s(o, "koerper_b64")) {
                Some(k) => Some(k),
                None => return senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok(),
            }
        };
        // the switch of the first start names exactly this rule: the reasoning effort of the request is read now, before
        // the body is dropped; the copy of the answer follows below (section 4)
        let regel = format!("{methode} {}", s(o, "pfad"));
        let schalter = z.antwortform.contains(&regel);
        let copilot = z.regel.schluessel == modellwahl::SCHLUESSEL;
        let lk = self.listenkonto(g.konto.as_deref().unwrap_or(&aufrufer.konto));
        let lk = lk.as_deref();
        let gelesen = (schalter || copilot).then(|| {
            let liste = self.modellliste(lk, s(o, "ziel"));
            koerper
                .as_deref()
                .map(|k| antwortform::anfrage_mit(k, &liste, werte))
                .unwrap_or_default()
        });
        // "zuletzt angefragt" (section 4): only the entry of the measured list or `anderer`, never the text of the request
        if copilot && let Some(m) = gelesen.as_ref().and_then(|a| a.modell.as_deref()) {
            let ziel = s(o, "ziel");
            let datei = modellwahl::zuletzt(ziel, m, (self.uhr)());
            self.modellwahl_ablegen(lk, "zuletzt", ziel, werte, &datei);
        }
        let form = (schalter || offen.is_some())
            .then(|| (Sammler::mit_anfrage(gelesen.unwrap_or_default()), schalter));
        let leer = Map::new();
        let kopf = o.get("kopf").and_then(Value::as_object).unwrap_or(&leer);
        let anfrage = Geheim::neu(ziel::anfrage(
            methode,
            &ziel_text,
            &z.adresse,
            kopf,
            wert.bytes(),
            koerper.as_deref(),
            ist_strom,
        ));
        drop(koerper);
        let mut l = match ziel::verbinden(&z.adresse) {
            Ok(l) => l,
            Err(c) => return senden(strom, &antwort::fehler(Some(&g.id), c)).is_ok(),
        };
        // one result for both steps (a failed write would also fail the head that follows, so `||` against `&&` could
        // never be seen)
        let gesendet = l
            .sockel()
            .schreibfrist(Some(FRIST_KOPF))
            .and_then(|()| l.write_all(anfrage.bytes()));
        if gesendet.is_err() {
            return senden(strom, &antwort::fehler(Some(&g.id), Code::ZielFehler)).is_ok();
        }
        drop(anfrage);
        let (k, vorrat) = match ziel::kopf_lesen(l.as_mut(), FRIST_KOPF) {
            Ok(x) => x,
            Err(c) => return senden(strom, &antwort::fehler(Some(&g.id), c)).is_ok(),
        };
        if offen.is_some() {
            *offen = Some(modellwahl::UNGUELTIG);
        }
        let geschlossen =
            |strom: &mut S, c: Code| senden(strom, &antwort::fehler(Some(&g.id), c)).is_ok();
        if k.komprimiert() {
            return geschlossen(strom, Code::ZielKomprimiert);
        }
        if k.status == 101 && !ist_strom {
            return geschlossen(strom, Code::ZielFehler);
        }
        if k.status == 101 && k.hat("sec-websocket-extensions") {
            return geschlossen(strom, Code::ZielKomprimiert);
        }
        let weiter = match k.weiter() {
            Ok(w) => w,
            Err(c) => return geschlossen(strom, c),
        };
        if kopf_leck(werte, &weiter) {
            self.leck(g);
            return geschlossen(strom, Code::LeckGesperrt);
        }
        if senden(strom, &antwort::beginn(&g.id, k.status, weiter)).is_err() {
            return false;
        }
        if k.status == 101 {
            return self.strom_offen(strom, leser, aufrufer, g, l, &vorrat, werte);
        }
        let mut koerper = match Koerper::neu(l.as_mut(), &k, vorrat, methode) {
            Ok(k) => k,
            Err(c) => return senden(strom, &antwort::ende_fehler(&g.id, c)).is_ok(),
        };
        // with the switch a copy of the body for the answer form (section 4); the answer itself goes on through the
        // leak lock
        self.koerper_senden(strom, g, lk, &mut koerper, werte, form, k.status, offen)
    }

    /// The body of an answer after `beginn`: every piece through the leak lock to the bridge, then `ende`. With `form`
    /// a copy of the body is read after the last piece: the journal line of the answer form only if its flag (the switch
    /// of the first start) is set, the model list of the run for `GET /models`, and the file of the model list while
    /// `offen` is `Some`.
    #[allow(
        clippy::too_many_arguments,
        reason = "the body needs the connection, the request, the copy and the open measurement"
    )]
    fn koerper_senden<S: Write>(
        &self,
        strom: &mut S,
        g: &Geprueft,
        lk: Option<&str>,
        koerper: &mut Koerper<'_>,
        werte: &[Geheim],
        mut form: Option<(Sammler, bool)>,
        status: u16,
        offen: &mut Option<&'static str>,
    ) -> bool {
        let o = &g.anfrage;
        let mut sperre = Sperre::neu(werte);
        loop {
            match koerper.naechstes() {
                Ok(Some(b)) => {
                    if let Some((f, _)) = &mut form {
                        f.schieben(&b);
                    }
                    let Ok(frei) = sperre.schieben(&b) else {
                        self.leck(g);
                        return senden(strom, &antwort::ende_fehler(&g.id, Code::LeckGesperrt))
                            .is_ok();
                    };
                    if teile_senden(strom, &g.id, &frei).is_err() {
                        return false;
                    }
                }
                Ok(None) => {
                    if let Some((f, zeile)) = &form {
                        // only `modell.aufruf` reaches a body (a 101 opens the stream before)
                        let (ziel, methode, pfad) = (s(o, "ziel"), s(o, "methode"), s(o, "pfad"));
                        let modelle = methode == "GET" && pfad == "/models";
                        let gelesen = f.lesen(werte, modelle, status);
                        if *zeile {
                            self.antwortform_schreiben(
                                f.zeile_aus(&gelesen, ziel, methode, pfad, status),
                            );
                        }
                        if modelle {
                            self.modellliste_setzen(lk, ziel, gelesen.werte.ids.clone());
                        }
                        if offen.take().is_some() {
                            let liste = modellwahl::liste_aus(&gelesen, status, (self.uhr)());
                            self.modellwahl_ablegen(lk, "liste", ziel, werte, &liste);
                        }
                    }
                    let rest = sperre.ende();
                    return teile_senden(strom, &g.id, &rest).is_ok()
                        && senden(strom, &antwort::ende(&g.id)).is_ok();
                }
                Err(c) => return senden(strom, &antwort::ende_fehler(&g.id, c)).is_ok(),
            }
        }
    }

    /// The open stream after the 101 (section 4, `modell.strom`). `true` if the connection serves requests again.
    #[allow(
        clippy::too_many_arguments,
        reason = "the stream needs the connection, its reader, the caller and the target"
    )]
    fn strom_offen<S: Strom>(
        &self,
        strom: &mut S,
        leser: &mut Leser,
        aufrufer: &Aufrufer,
        g: &Geprueft,
        mut l: Box<dyn Leitung>,
        vorrat: &[u8],
        werte: &[Geheim],
    ) -> bool {
        let id = &g.id;
        let mut rahmen = Rahmenleser::neu(werte);
        let abriss = |strom: &mut S, c: Code| {
            if c == Code::LeckGesperrt {
                self.leck(g);
            }
            senden(strom, &antwort::ende_fehler(id, c)).is_ok()
        };
        match rahmen.schieben(vorrat) {
            Ok(frei) => {
                if teile_senden(strom, id, &frei).is_err() {
                    return false;
                }
            }
            Err(a) => return abriss(strom, a.code()),
        }
        if S::WARTEN
            .ziel_offen(l.as_ref(), true)
            .and_then(|()| strom.offen(true))
            .is_err()
        {
            return abriss(strom, Code::Intern);
        }
        let ergebnis = self.strom_schleife(strom, leser, aufrufer, id, l.as_mut(), &mut rahmen);
        let _ = strom.offen(false);
        let _ = l.tcp().shutdown(std::net::Shutdown::Both);
        match ergebnis {
            Schluss::Ende => match rahmen.ende() {
                Ok(frei) => {
                    teile_senden(strom, id, &frei).is_ok()
                        && senden(strom, &antwort::ende(id)).is_ok()
                }
                Err(a) => abriss(strom, a.code()),
            },
            Schluss::Abriss(c) => abriss(strom, c),
            Schluss::Weg => false,
        }
    }

    fn strom_schleife<S: Strom>(
        &self,
        strom: &mut S,
        leser: &mut Leser,
        aufrufer: &Aufrufer,
        id: &Value,
        l: &mut dyn Leitung,
        rahmen: &mut Rahmenleser<'_>,
    ) -> Schluss {
        let mut buf = vec![0u8; 65_536];
        loop {
            // the target first: TLS may hold bytes the socket no longer shows
            loop {
                match l.read(&mut buf) {
                    Ok(0) => return Schluss::Ende,
                    Ok(n) => match rahmen.schieben(&buf[..n]) {
                        Ok(frei) => {
                            if blockierend(strom, |s| teile_senden(s, id, &frei)).is_err() {
                                return Schluss::Weg;
                            }
                        }
                        Err(a) => return Schluss::Abriss(a.code()),
                    },
                    Err(e) => {
                        if S::WARTEN.nur_warten(e.kind()) {
                            break;
                        }
                        return Schluss::Abriss(Code::ZielFehler);
                    }
                }
            }
            // then the lines of the bridge
            loop {
                match leser.fertige() {
                    Some(Zeile::Da(z)) => match self.strom_zeile(strom, aufrufer, id, l, &z) {
                        Some(s) => return s,
                        None => continue,
                    },
                    Some(Zeile::ZuGross | Zeile::Ende) => {
                        let _ = blockierend(strom, |s| {
                            senden(s, &antwort::fehler(None, Code::ZuGross))
                        });
                        return Schluss::Weg;
                    }
                    None => {}
                }
                match strom.read(&mut buf) {
                    Ok(0) => return Schluss::Weg,
                    Ok(n) => leser.vorrat.extend_from_slice(&buf[..n]),
                    Err(e) => {
                        if S::WARTEN.nur_warten(e.kind()) {
                            break;
                        }
                        return Schluss::Weg;
                    }
                }
            }
            strom.warten(l.tcp());
        }
    }

    /// One line of the bridge while the stream is open: `strom.teil`, `strom.ende` or a refused request.
    fn strom_zeile<S: Strom>(
        &self,
        strom: &mut S,
        aufrufer: &Aufrufer,
        id: &Value,
        l: &mut dyn Leitung,
        z: &[u8],
    ) -> Option<Schluss> {
        let sicht = self.sicht(aufrufer, Vec::new(), Some(id));
        match pruefung::pruefen(z, &sicht) {
            Ok(g) if g.op == Op::StromTeil => {
                let daten = b64::dekodieren(s(&g.anfrage, "daten_b64"))?;
                if S::WARTEN.ziel_offen(l, false).is_err() || l.write_all(&daten).is_err() {
                    return Some(Schluss::Abriss(Code::ZielFehler));
                }
                if S::WARTEN.ziel_offen(l, true).is_err() {
                    return Some(Schluss::Abriss(Code::Intern));
                }
                None
            }
            Ok(_) => Some(Schluss::Ende),
            Err(a) => {
                if blockierend(strom, |s| {
                    senden(s, &antwort::fehler(a.id.as_ref(), a.code))
                })
                .is_err()
                {
                    return Some(Schluss::Weg);
                }
                None
            }
        }
    }
}

enum Schluss {
    /// The target closed or the bridge sent `strom.ende`.
    Ende,
    /// A break of the stream with its code.
    Abriss(Code),
    /// The bridge is gone.
    Weg,
}

/// Most connections at once (at least 32 of the role `bruecke`, section 3, besides hub and surface).
pub const VERBINDUNGEN_MAX: usize = 128;

/// What the accept loop does after an `accept` without a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// Nothing waits (`WouldBlock`): wait in `poll` until a connection comes, at most 200 ms (then the stop flag is
    /// looked at again).
    Bereitschaft,
    /// Another error (such as too many open files): rest 50 ms, so that the loop does not spin.
    Ruhe,
}

/// The pause after an `accept` that failed with `art`.
#[must_use]
pub fn pause_nach(art: io::ErrorKind) -> Pause {
    match art {
        io::ErrorKind::WouldBlock => Pause::Bereitschaft,
        _ => Pause::Ruhe,
    }
}

/// One open connection of [`annehmen`]: it counts from before its thread starts until it is dropped, also when a panic
/// unwinds through the thread or the thread does not start (the closure that owns it is then dropped).
#[cfg(target_os = "linux")]
struct Offen(Arc<AtomicUsize>);

#[cfg(target_os = "linux")]
impl Offen {
    fn neu(n: &Arc<AtomicUsize>) -> Self {
        n.fetch_add(1, Ordering::SeqCst);
        Offen(Arc::clone(n))
    }
}

#[cfg(target_os = "linux")]
impl Drop for Offen {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The accept loop of the holder on the non-blocking `hoerer`: one thread per connection, at most `max` at once (a
/// connection above that is closed unanswered), until `halt` is set.
///
/// A panic in a thread of a connection ([`Dienst::verbindung`]) is caught there (Entscheid des Orchestrators, 03.12.2026): the
/// connection no longer counts as open (also while the panic unwinds), the line [`crate::ereignis::PANIK_ZEILE`] goes to
/// stderr, and `ende` is called once with its event. In the program `ende` is the same [`crate::pipe::Haltende`] as the one of
/// the thread of the own query ([`crate::start::dienen`]): it sets `halt`, so this loop returns, the socket is removed and
/// the run ends with 70.
#[cfg(target_os = "linux")]
pub fn annehmen(
    d: &Arc<Dienst>,
    hoerer: &UnixListener,
    halt: &AtomicBool,
    max: usize,
    ende: &Arc<dyn crate::pipe::Panikende>,
) {
    let offen = Arc::new(AtomicUsize::new(0));
    while !halt.load(Ordering::Relaxed) {
        match hoerer.accept() {
            Ok((strom, _)) => {
                if strom.set_nonblocking(false).is_err() || offen.load(Ordering::SeqCst) >= max {
                    continue; // closed unanswered
                }
                let platz = Offen::neu(&offen);
                let (d, ende) = (Arc::clone(d), Arc::clone(ende));
                // a thread that does not start drops the closure and with it `platz`
                let _ = std::thread::Builder::new().spawn(move || {
                    let gelaufen =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                            let _platz = platz;
                            d.verbindung(strom);
                        }));
                    if gelaufen.is_err() {
                        crate::pipe::nach_panik(crate::ereignis::PANIK_ZEILE, &*ende);
                    }
                });
            }
            Err(e) => match pause_nach(e.kind()) {
                Pause::Bereitschaft => {
                    let mut fds = [PollFd::new(hoerer, PollFlags::IN)];
                    let t = rustix::time::Timespec {
                        tv_sec: 0,
                        tv_nsec: 200_000_000,
                    };
                    let _ = poll(&mut fds, Some(&t));
                }
                Pause::Ruhe => std::thread::sleep(Duration::from_millis(50)),
            },
        }
    }
}

/// One look of the own query (section 4, "Eigene Abfrage"); the seam of [`eigenabfrage_schleife`]. The delivered build passes
/// the service; a test passes a query of its own (one that panics, for `pipe::eigenabfrage_faden`).
pub trait Abfrage: Sync {
    /// One look: [`Dienst::eigenabfrage`] for the service.
    fn abfragen(&self);
}

impl Abfrage for Dienst {
    fn abfragen(&self) {
        let _ = self.eigenabfrage();
    }
}

/// The loop of the own query (section 4, "Eigene Abfrage"): one look at once, then one after each `takt`, until `halt` is
/// set. The holder runs it in a thread of its own, so that a slow target never holds the accept loop.
pub fn eigenabfrage_schleife(d: &dyn Abfrage, halt: &AtomicBool, takt: Duration) {
    while !halt.load(Ordering::Relaxed) {
        d.abfragen();
        std::thread::sleep(takt);
    }
}

/// `true` for a read on a non-blocking socket that only has nothing yet (`WouldBlock`) or was interrupted: the open
/// stream waits in `poll`; every other error ends it. A pure function, so that a test can give every kind of error (the rule
/// of [`Warten::Poll`]).
#[must_use]
pub fn nur_warten(art: io::ErrorKind) -> bool {
    Warten::Poll.nur_warten(art)
}

fn blockierend<S: Strom>(
    strom: &mut S,
    f: impl FnOnce(&mut S) -> io::Result<()>,
) -> io::Result<()> {
    strom.offen(false)?;
    let r = f(strom);
    strom.offen(true)?;
    r
}

#[cfg(test)]
mod tests {
    /// A source of bytes for the reader: the parts in order, then the end (0 bytes).
    struct Quelle(std::collections::VecDeque<std::io::Result<Vec<u8>>>);

    impl std::io::Read for Quelle {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            match self.0.pop_front() {
                None => Ok(0),
                Some(Err(e)) => Err(e),
                Some(Ok(t)) if t.len() > buf.len() && !buf.is_empty() => {
                    // a part larger than the buffer is cut into pieces of the buffer once, so every byte is copied once:
                    // cutting off the rest at each read copied a part of ZEILE_MAX bytes about 500 times, which took
                    // longer than the deadline of the test in a slow run
                    for stueck in t.chunks(buf.len()).rev() {
                        self.0.push_front(Ok(stueck.to_vec()));
                    }
                    self.read(buf)
                }
                Some(Ok(t)) => {
                    let n = t.len().min(buf.len());
                    buf[..n].copy_from_slice(&t[..n]);
                    if n < t.len() {
                        self.0.push_front(Ok(t));
                    }
                    Ok(n)
                }
            }
        }
    }

    fn leser() -> super::Leser {
        super::Leser {
            vorrat: Vec::new(),
            ohne_lf: 0,
        }
    }

    fn lesen(teile: Vec<std::io::Result<Vec<u8>>>, frist: Duration) -> Vec<String> {
        let mut q = Quelle(teile.into());
        let mut l = leser();
        let mut aus = Vec::new();
        loop {
            assert!(aus.len() < 1000, "the reader gives lines without end");
            match l.naechste(&mut q, frist, |_, _| Ok(())) {
                super::Zeile::Da(z) => aus.push(String::from_utf8(z).expect("utf-8")),
                super::Zeile::ZuGross => {
                    aus.push("<zu gross>".to_owned());
                    return aus;
                }
                super::Zeile::Ende => return aus,
            }
        }
    }

    use std::io::{Error, ErrorKind};
    use std::time::Duration;

    const S: Duration = Duration::from_secs(10);

    #[test]
    fn der_vorrat_gibt_zeilen_ohne_lf_und_behaelt_den_rest() {
        let mut l = leser();
        assert_eq!(l.aus_vorrat(), None);
        l.vorrat.extend_from_slice(b"ab\ncd\nef");
        assert_eq!(l.aus_vorrat().as_deref(), Some(&b"ab"[..]));
        assert_eq!(l.aus_vorrat().as_deref(), Some(&b"cd"[..]));
        assert_eq!(l.aus_vorrat(), None);
        assert_eq!(l.ohne_lf, 2);
        l.vorrat.extend_from_slice(b"g\n\n");
        assert_eq!(l.aus_vorrat().as_deref(), Some(&b"efg"[..]));
        assert_eq!(l.aus_vorrat().as_deref(), Some(&b""[..]));
        assert_eq!(l.aus_vorrat(), None);
        assert_eq!(l.vorrat, Vec::<u8>::new());
    }

    #[test]
    fn zeilen_ueber_teilgrenzen_und_das_ende() {
        let teile = vec![Ok(b"a".to_vec()), Ok(b"b\nc".to_vec()), Ok(b"\n".to_vec())];
        assert_eq!(lesen(teile, S), ["ab", "c"]);
    }

    #[test]
    fn eine_unterbrechung_liest_weiter_ein_anderer_fehler_endet() {
        let teile = vec![
            Ok(b"a".to_vec()),
            Err(Error::from(ErrorKind::Interrupted)),
            Ok(b"\n".to_vec()),
        ];
        assert_eq!(lesen(teile, S), ["a"]);
        let teile = vec![
            Ok(b"a\n".to_vec()),
            Err(Error::from(ErrorKind::ConnectionReset)),
            Ok(b"b\n".to_vec()),
        ];
        assert_eq!(lesen(teile, S), ["a"]);
    }

    #[test]
    fn eine_verstrichene_frist_liest_nicht_mehr() {
        assert_eq!(
            lesen(vec![Ok(b"a\n".to_vec())], Duration::ZERO),
            Vec::<String>::new()
        );
        // the deadline that cannot be set ends the connection too
        let mut q = Quelle(vec![Ok(b"a\n".to_vec())].into());
        let r = leser().naechste(&mut q, S, |_, _| Err(Error::from(ErrorKind::InvalidInput)));
        assert!(matches!(r, super::Zeile::Ende));
    }

    #[test]
    fn genau_zeile_max_ohne_lf_wartet_auf_das_lf() {
        let max = crate::pruefung::ZEILE_MAX;
        // exactly ZEILE_MAX bytes without LF, then the LF: a line of ZEILE_MAX bytes
        let mut l = leser();
        let mut q = Quelle(vec![Ok(vec![b'x'; max]), Ok(b"\n".to_vec())].into());
        match l.naechste(&mut q, S, |_, _| Ok(())) {
            super::Zeile::Da(z) => assert_eq!(z.len(), max),
            _ => panic!("no line of exactly ZEILE_MAX bytes"),
        }
        // one byte more without LF is too big, before the LF comes
        let mut l = leser();
        let mut q = Quelle(vec![Ok(vec![b'x'; max + 1]), Ok(b"\n".to_vec())].into());
        assert!(matches!(
            l.naechste(&mut q, S, |_, _| Ok(())),
            super::Zeile::ZuGross
        ));
        // a line with LF but one byte too long is too big
        let mut l = leser();
        let mut z = vec![b'x'; max + 1];
        z.push(b'\n');
        let mut q = Quelle(vec![Ok(z)].into());
        assert!(matches!(
            l.naechste(&mut q, S, |_, _| Ok(())),
            super::Zeile::ZuGross
        ));
    }

    #[test]
    fn der_strom_wartet_nur_ohne_daten_oder_nach_einer_unterbrechung() {
        assert!(super::nur_warten(ErrorKind::WouldBlock));
        assert!(super::nur_warten(ErrorKind::Interrupted));
        for art in [
            ErrorKind::ConnectionReset,
            ErrorKind::BrokenPipe,
            ErrorKind::TimedOut,
            ErrorKind::UnexpectedEof,
            ErrorKind::Other,
        ] {
            assert!(!super::nur_warten(art), "{art:?}");
        }
    }

    static UHR: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

    fn uhr() -> i64 {
        UHR.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn dienst_ohne_ziele() -> super::Dienst {
        let k = crate::konfig::lesen(
            br#"{"fassung":1,"konten":{"1000":{"person":null}},"rollen":{},"ziele":{},"server":{},"kids":{}}"#,
        )
        .expect("konfig");
        #[cfg(unix)]
        let d = super::Dienst::neu(
            k,
            crate::ablage::Ablage::neu(std::path::Path::new("/srv/beispiel/heim"), 1000),
            1000,
            0,
            std::collections::BTreeMap::new(),
            std::path::PathBuf::from("/srv/beispiel/heim/kette-fehlt"),
            uhr,
        );
        // without the store of Unix: the disk of Windows over paths `winsys` refuses (no file is ever read)
        #[cfg(not(unix))]
        let d = super::Dienst::mit_speicher(
            k,
            Box::new(crate::ablage_windows::Windows::neu(
                crate::start_windows::Echt,
                std::path::PathBuf::from("/srv/beispiel/heim/geheim"),
                std::path::PathBuf::from("/srv/beispiel/heim/modellwahl"),
                std::collections::BTreeSet::new(),
            )),
            0,
            std::path::PathBuf::from("/srv/beispiel/heim/kette-fehlt"),
            uhr,
        );
        d
    }

    /// A redeemed `einmal` is kept while its `ablauf` lies after now: at `ablauf` itself it is gone.
    #[test]
    fn eingeloestes_gilt_bis_vor_dem_ablauf() {
        let d = dienst_ohne_ziele();
        UHR.store(1_000, std::sync::atomic::Ordering::Relaxed);
        assert!(d.einloesen("e-1", 2_000));
        assert!(!d.einloesen("e-1", 2_000));
        UHR.store(1_999, std::sync::atomic::Ordering::Relaxed);
        assert!(!d.einloesen("e-1", 3_000));
        UHR.store(2_000, std::sync::atomic::Ordering::Relaxed);
        assert!(d.einloesen("e-1", 3_000));
    }

    /// Every failed append gives one line `halter.kette_fehler`, not only the first of the run.
    #[test]
    fn die_kette_meldet_jeden_fehler() {
        let d = dienst_ohne_ziele();
        assert_eq!(d.kette_fehler_zahl(), 0);
        assert_eq!(d.kette_fehler_letzte(), None);
        let p = crate::pruefung::PfadAbgelehnt {
            op: "modell.aufruf".to_owned(),
            ziel: "copilot".to_owned(),
            methode: "POST".to_owned(),
            pfad: "/auto".to_owned(),
        };
        for n in 1..=3 {
            d.pfad_schreiben(&p);
            assert_eq!(d.kette_fehler_zahl(), n);
        }
        assert_eq!(
            d.kette_fehler_letzte().as_deref(),
            Some(
                "halter.kette_fehler: {\"art\":\"halter.pfad_verboten\",\"klasse\":\"ein_ausgabe\"}\n"
            )
        );
    }

    static JOURNAL: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

    fn journal_merken(zeile: &[u8]) {
        JOURNAL.lock().expect("journal").push(zeile.to_vec());
    }

    /// The journal of the delivered build writes the line as it is to stderr. The test runs itself once more with a variable set;
    /// that child writes one line through `journal_stderr`, and the parent reads it from the stderr of the child.
    #[test]
    fn journal_stderr_schreibt_die_zeile() {
        const ZEILE: &str = "halter.journal_probe: eine Zeile\n";
        if std::env::var_os("HALTER_TEST_JOURNAL").is_some() {
            super::journal_stderr(ZEILE.as_bytes());
            return;
        }
        let aus = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "dienst::tests::journal_stderr_schreibt_die_zeile",
                "--test-threads=1",
                "--nocapture",
            ])
            .env("HALTER_TEST_JOURNAL", "1")
            .output()
            .expect("child");
        let text = String::from_utf8_lossy(&aus.stdout);
        assert!(aus.status.success(), "{text}");
        assert!(text.contains("1 passed"), "{text}");
        let fehler = String::from_utf8_lossy(&aus.stderr);
        assert_eq!(fehler.matches(ZEILE).count(), 1, "{fehler}");
    }

    /// Every journal line goes through `Dienst::journal`, one call per line with its LF (under Windows the program adds the
    /// event log there, section 2.2a, "Ereignisprotokoll").
    #[test]
    fn jede_journalzeile_geht_ueber_das_journal() {
        let mut d = dienst_ohne_ziele();
        d.journal = journal_merken;
        let p = crate::pruefung::PfadAbgelehnt {
            op: "modell.aufruf".to_owned(),
            ziel: "copilot".to_owned(),
            methode: "POST".to_owned(),
            pfad: "/auto".to_owned(),
        };
        d.pfad_schreiben(&p);
        d.leck_bei("modell.aufruf", "copilot");
        let zeilen = JOURNAL.lock().expect("journal").clone();
        assert_eq!(
            zeilen,
            vec![
                b"halter.kette_fehler: {\"art\":\"halter.pfad_verboten\",\"klasse\":\"ein_ausgabe\"}\n".to_vec(),
                crate::kette::leck_journalzeile().into_bytes(),
                b"halter.kette_fehler: {\"art\":\"halter.leck_gesperrt\",\"klasse\":\"ein_ausgabe\"}\n".to_vec(),
            ]
        );
    }

    #[test]
    fn nur_ein_leerer_hoerer_wartet_in_poll() {
        use super::{Pause, pause_nach};
        use std::io::ErrorKind;
        assert_eq!(pause_nach(ErrorKind::WouldBlock), Pause::Bereitschaft);
        for art in [
            ErrorKind::Interrupted,
            ErrorKind::ConnectionAborted,
            ErrorKind::OutOfMemory,
            ErrorKind::Other,
        ] {
            assert_eq!(pause_nach(art), Pause::Ruhe, "{art:?}");
        }
    }

    #[test]
    fn uhr_ist_die_echte() {
        let ms = super::jetzt_ms();
        // after 2026-01-01 and before 2100-01-01
        assert!(ms > 1_767_225_600_000 && ms < 4_102_444_800_000, "{ms}");
    }
}

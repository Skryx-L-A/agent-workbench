//! The service: one child in a PTY, the state core, one extract per viewer, a Unix socket (contract sections 1, 5 and 7).
//!
//! It only translates. Every rule of the core stays in `zustandskern`, every rule of the extract in `rasterauszug`, every rule
//! of the screen in `traeger`; the service gives events to the core, carries out its effects and makes frames of its messages.
//!
//! Threads: one thread (the loop) does all the work and owns every state, so that the steps of the core come in one order. It
//! waits for the listener, every connection and a wake socket in one place (`bereit.rs`: `epoll` on Linux, `poll` elsewhere) and
//! reads the connections that are ready in the order the wait names them (on Linux the order of arrival, so that frames of two
//! viewers are handled in the order they were sent, also when the loop wakes late; a reading thread per connection made the order
//! depend on which thread wakes first). The only other threads are the reading thread inside `traeger::Kind` (it keeps the PTY
//! drained) and, in `laufen`, one that waits for SIGTERM and SIGINT; they call [`Anhalter::anhalten`], which sets a flag and
//! writes one byte to the wake socket. All sockets are non-blocking. The loop wakes for every readable connection and at least
//! every 2 ms (1 ms while a viewer has a backlog) to accept connections, take the output of the child, write the queues and run
//! the timers of the core.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{ErrorKind, Read, Write};
#[cfg(unix)]
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use einstellungen::Einstellungen;
use serde_json::{Map, Value, json};
use start::Startform;
use traeger::Ereignis;
use zustandskern::Wirkungen;

use crate::anfordern::{Wartestart, Ziel};
use crate::arbeitsordner;
use crate::bereit::Bereitschaft;
use crate::betrachter::{Betrachter, json_rahmen};
use crate::fehler::StartFehler;
use crate::json::{ereignis_lesen, unhex};
use crate::lokal::{Lokal, Neu, Wer};
use crate::meldung::{Meldeweg, SOCKET_NAME};
use crate::rahmen::{
    A_ABLEHNUNG, A_EINGANG, A_EREIGNIS, A_FEHLER, A_KERNFEHLER, A_NACHRICHT, A_RASTER, A_STUMM,
    A_UHR, A_ZUSTAND, rahmen,
};
use crate::rechte::{ordner_oeffnen, socket_binden};
use crate::sitzung::{
    KindStart, Sitzung, Traegerstand, anfang_fuer, anfang_raum, eintrag_fuer, kind_starten,
    kinder_beenden,
};
use crate::startdatei::{KLEINSTE_SPALTEN, Startdatei};
use crate::starten::{
    Abgelehnt, SITZUNGEN_MAX, arbeitsordner_von, einstellungen_laden, meta_von, nummer_vergebbar,
    ordner_anlegen, rahmennummer, start_form, starten_form, startwahl_von,
};
use crate::startkennung::{Annahme as StartAnnahme, Ausgang};
use crate::sys::{Ordner, UnixListener, UnixStream};
use crate::verwaltung::worker_form;
use crate::waisen::{Waisen, kinder_verwerfen, start_verwerfen};
use crate::weck::{Botschaft, Post, Wecker};
use crate::weiche::{self, Urteil, Verbindungsart, Weg};

/// The draft marking (A78), a child module so that it reaches the state of the service (Nachtrag 08.12.2026).
pub(crate) mod entwurf;

/// How long the loop waits when nothing happens.
const TAKT: Duration = Duration::from_millis(2);
/// How long the loop waits while a viewer has a backlog (the socket may take bytes again at any moment).
const TAKT_STAU: Duration = Duration::from_millis(1);
/// How often the loop builds `Startwahl` again with `lauf.modellwahl` (`Dienst::startwahl_pruefen`): a new list of the holder reaches
/// the page within this time.
const STARTWAHL_TAKT: Duration = Duration::from_secs(2);
/// How many times per turn the output of a child is taken.
const KIND_LESEN_MAX: usize = 256;
/// Nachtrag 21g: the one line of the start without a good `SystemRoot` in `kind.env` (exit code 4, before the child).
const SYSTEMROOT_ZEILE: &str = "dienst.systemroot: SystemRoot fehlt oder weicht ab";
/// How many calls of `accept` one turn makes at most (connections and interrupted calls alike). What is left waits for the next
/// turn, whose wait sees the listener readable again, so no connection is lost; a call that always comes back interrupted never
/// holds the loop in one turn.
pub(crate) const ANNAHMEN_JE_RUNDE: usize = 64;
/// The key of the wake socket in the set of sockets the loop waits for. The key of a viewer is its number (counting from 1); the
/// two keys here are no number of a viewer, so a wait that names one of them finds no viewer and the loop goes on.
const SCHLUESSEL_WECK: u64 = 0;
/// The key of the listener (see [`SCHLUESSEL_WECK`]).
const SCHLUESSEL_HOERER: u64 = u64::MAX;
/// How many bytes the loop reads from one connection in one turn.
const LESE_GROESSE: usize = 65536;
/// The fields an event never has (DI3 and DI-L11 point 7): `t` and `betrachter` belong to the service, an account comes only
/// from the measured peer of the local way, never from the view, and `nachweis` is built only by the service on the local way
/// (G4), never sent by the view. Each is the error `feld_verboten`, on both ways, before the refusals of the switch.
const VERBOTEN: [&str; 8] = [
    "t",
    "betrachter",
    "nachweis",
    "konto",
    "wer",
    "person",
    "uid",
    "sid",
];

/// An event that waits for its step: the event, who gave it (for a rejection) and the index of the core.
type Arbeit = (Value, Option<u64>, usize);

/// Stops a running [`Dienst`] from another thread (the signal thread does the same on SIGTERM and SIGINT).
#[derive(Clone)]
pub struct Anhalter {
    halt: Arc<AtomicBool>,
    /// The write end of the wake socket (non-blocking).
    weck: Arc<UnixStream>,
    runden: Arc<AtomicU64>,
}

impl Anhalter {
    /// Asks the loop to end: it removes the socket, ends the child and returns 0.
    pub fn anhalten(&self) {
        self.halt.store(true, Ordering::SeqCst);
        // a full wake socket already holds a byte that wakes the loop: the error can be ignored
        let _ = (&*self.weck).write(&[1]);
    }

    /// How many turns the loop has made so far. A loop that waits has few; a loop that does not wait (a timer that is always due)
    /// has many. A test uses it to see that an idle service sleeps.
    #[must_use]
    pub fn runden(&self) -> u64 {
        self.runden.load(Ordering::Relaxed)
    }
}

/// What the result of one read means for the loop.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Gelesen {
    /// This many bytes came.
    Daten(usize),
    /// The connection ended or cannot be read any more.
    Ende,
    /// The read was interrupted or would block: nothing now (the wait says when there is more).
    Nochmal,
}

pub(crate) fn gelesen(ergebnis: std::io::Result<usize>) -> Gelesen {
    match ergebnis {
        Ok(0) => Gelesen::Ende,
        Ok(n) => Gelesen::Daten(n),
        Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {
            Gelesen::Nochmal
        }
        Err(_) => Gelesen::Ende,
    }
}

/// What the result of `accept` means for the loop.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Annahme<T> {
    /// A connection.
    Neu(T),
    /// Interrupted: ask again.
    Nochmal,
    /// Nothing more to accept now (or the listener is broken).
    Keine,
}

pub(crate) fn annahme<T>(ergebnis: std::io::Result<T>) -> Annahme<T> {
    match ergebnis {
        Ok(strom) => Annahme::Neu(strom),
        Err(e) if e.kind() == ErrorKind::Interrupted => Annahme::Nochmal,
        Err(_) => Annahme::Keine,
    }
}

/// Milliseconds from `jetzt` to the timer `frist`; negative when it is due already.
pub(crate) fn rest_ms(frist: i64, jetzt: i64) -> i64 {
    frist - jetzt
}

/// `true` if a viewer may get frames: it exists and is not ending after a protocol error.
pub(crate) fn sendbar(betrachter: Option<&Betrachter>) -> bool {
    betrachter.is_some_and(|b| !b.schliessen)
}

/// `true` if a queue got shorter by a write: only then the report `Socket` follows (DI5).
pub(crate) fn kuerzer(vorher: usize, nachher: usize) -> bool {
    nachher < vorher
}

/// `true` if a viewer has frames that the socket does not take at the moment (a muted viewer has none that count).
pub(crate) fn hat_rueckstand(betrachter: &BTreeMap<u64, Betrachter>) -> bool {
    betrachter
        .values()
        .any(|b| !b.schlange.is_empty() && !b.stumm)
}

/// Remembers the size of the last accepted `Abo` and `Groesse` of a viewer for one session (for the rebuild of the core, DI6):
/// a `Abo` with `an` true or without `an` sets it, with `an` false it is forgotten, a `Groesse` changes the size of an existing one.
pub(crate) fn abo_nachfuehren(
    abos: &mut BTreeMap<String, (i64, i64)>,
    sid: &str,
    art: &str,
    e: &Value,
) {
    let groesse = ganz(e.get("spalten")).zip(ganz(e.get("zeilen")));
    let an = e.get("an");
    if art == "Abo" && matches!(an, None | Some(Value::Bool(true))) {
        if let Some(g) = groesse {
            abos.insert(sid.to_owned(), g);
        }
    } else if art == "Abo" && an == Some(&Value::Bool(false)) {
        abos.remove(sid);
    } else if art == "Groesse"
        && abos.contains_key(sid)
        && let Some(g) = groesse
    {
        abos.insert(sid.to_owned(), g);
    }
}

/// How long the loop waits for the next turn: the beat, shorter when a timer of the core is due sooner.
pub(crate) fn warte_dauer(rueckstand: bool, bis_frist_ms: Option<i64>) -> Duration {
    let takt = if rueckstand { TAKT_STAU } else { TAKT };
    match bis_frist_ms {
        Some(ms) => takt.min(Duration::from_millis(u64::try_from(ms).unwrap_or(0))),
        None => takt,
    }
}

/// Whether the loop builds `Startwahl` again (`Dienst::startwahl_pruefen`): the first time, and when [`STARTWAHL_TAKT`] has passed
/// since the last time (`zuletzt`), the bound included.
pub(crate) fn startwahl_faellig(zuletzt: Option<Instant>, jetzt: Instant) -> bool {
    zuletzt.is_none_or(|t| jetzt.duration_since(t) >= STARTWAHL_TAKT)
}

/// `ganz` of the reference: a whole number that is no truth value.
fn ganz(wert: Option<&Value>) -> Option<i64> {
    wert.and_then(Value::as_i64)
}

/// The viewer of the next core joins the one of the cores before (DI12, `Zustand`): the `abos` are added in the order of the cores,
/// `verfallen` is the sum, `rueckstand` holds the entries of both; `ausstehend` stays that of the first core (the room core).
pub(crate) fn betrachter_zusammenfuehren(da: &mut Map<String, Value>, neu: &Value) {
    if let (Some(Value::Array(a)), Some(Value::Array(n))) = (da.get_mut("abos"), neu.get("abos")) {
        a.extend(n.iter().cloned());
    }
    let summe = da.get("verfallen").and_then(Value::as_u64).unwrap_or(0)
        + neu.get("verfallen").and_then(Value::as_u64).unwrap_or(0);
    da.insert("verfallen".to_owned(), json!(summe));
    if let (Some(Value::Object(r)), Some(Value::Object(n))) =
        (da.get_mut("rueckstand"), neu.get("rueckstand"))
    {
        r.extend(n.clone());
    }
}

/// The keys of `wert` named in `namen`, as an object.
fn waehle(wert: &Value, namen: &[&str]) -> Value {
    let mut aus = Map::new();
    if let Some(karte) = wert.as_object() {
        for n in namen {
            if let Some(w) = karte.get(*n) {
                aus.insert((*n).to_owned(), w.clone());
            }
        }
    }
    Value::Object(aus)
}

/// A call `holen --buendel` of an agent that runs in its thread, and who waits for its end (OPEN 62, Nachtrag 15.12.2026, point 6).
#[derive(Debug, Default)]
pub(crate) struct HolenJob {
    /// The session whose "Lauf starten" ended hard: a failed call sets its reason `lauf.git_buendel`.
    pub(crate) ende: Option<String>,
    /// The `Loeschen` that wait for the call: the viewer and the event; they are handled again when the call ended with 0.
    pub(crate) loeschen: Vec<(u64, Map<String, Value>)>,
}

/// The service.
pub struct Dienst {
    pub(crate) cfg: Startdatei,
    hoerer: Option<UnixListener>,
    /// What the loop waits for: the wake socket, the listener and every connection.
    bereit: Bereitschaft,
    /// The write end, for the handles of [`Anhalter`].
    weck_schreib: Arc<UnixStream>,
    /// The messages of the threads behind the wake socket (`weck.rs`).
    post: Post,
    /// The sending side of the wake socket, for the threads of the measurements (`messung.rs`).
    pub(crate) wecker: Wecker,
    /// The local way (DI-L11), if the start file has `lokal`.
    lokal: Option<Lokal>,
    /// The channel to the decision point (addendum "Kanal zur Stelle (L6, Nr. 98)"), only with `lauf.stelle`.
    pub(crate) stelle: Option<crate::stelle::Faden>,
    /// The starts that wait for the answer of the authority to `sitzung.starten`, by identifier (stage 2, `anfordern.rs`).
    pub(crate) wartend: BTreeMap<String, Wartestart>,
    /// The calls `holen --buendel` that run in a thread, by the folder of the agent (OPEN 62, Nachtrag 15.12.2026, point 6; `verwaltung.rs`).
    pub(crate) holen: BTreeMap<String, HolenJob>,
    /// The agents whose call ended with 0 while the `Loeschen` that waited for it is handled again (only during that turn).
    pub(crate) holen_erledigt: BTreeSet<String>,
    /// The pids of the running calls `holen --buendel`: own children of the service, which the hunt of the subreaper must not collect.
    pub(crate) holen_kinder: Arc<Mutex<Vec<u32>>>,
    /// The starts that wait for the measurement of a local server in its thread, by the number of the measurement (`messung.rs`).
    pub(crate) messend: BTreeMap<u64, crate::messung::Messstart>,
    /// The requests for a worker by stage that wait for a measurement of a local server, by the number of the measurement
    /// (`stufenwahl.rs`; the numbers come from the same counter as `messend`).
    pub(crate) stufen_messend: BTreeMap<u64, crate::stufenwahl::Wartend>,
    /// The numbers of the measurements handed out so far.
    pub(crate) messung_folge: u64,
    /// The measurements of the open local routes for `Startwahl` (`namen.rs`).
    pub(crate) namen: crate::namen::Namen,
    /// What the service knows of the requests of the point.
    stelle_stand: crate::stelle::Stand,
    /// The draft marking of the sessions (`entwurf.rs`).
    entwurf: entwurf::Entwuerfe,
    halt: Arc<AtomicBool>,
    runden: Arc<AtomicU64>,
    /// The cores in the order of their start: the room core first (only with `lauf`), then the session of `kind` (number 0), then
    /// the sessions of the Bestand (DI-L5 point 4), then the sessions of `Starten` (DI12). An index stays valid while a step
    /// waits: a session leaves only at the end of a turn (P26) or by `Loeschen`, between two events (DI-L3 point 5).
    pub(crate) sitzungen: Vec<Sitzung>,
    pub(crate) betrachter: BTreeMap<u64, Betrachter>,
    folge: u64,
    start: Instant,
    t_zuletzt: i64,
    t_ein: i64,
    arbeit: VecDeque<Arbeit>,
    neubau_tiefe: u32,
    fatal: bool,
    socket_da: bool,
    kern_grenze: usize,
    huelle: Option<PathBuf>,
    /// The socket folder, opened once after the check of its rights; every removal below it goes through this descriptor (`loeschen.rs`).
    pub(crate) wurzel: Arc<Ordner>,
    /// The markers of a trial run, read once from `lauf.marker_datei` at the start; they go into every `start.json` and nowhere else.
    pub(crate) marker: Option<start::Marker>,
    /// The identifiers `Starten` handed out so far (`s-<n>`, never used again, DI12 point 4); not the raster number.
    pub(crate) naechste: usize,
    /// The raster numbers handed out in this run, by number (DI12 point 4, P25): a number never handed out is taken first.
    vergeben: [bool; 256],
    /// The ends of sessions so far (the order of `Sitzung::beendet_als`).
    enden: u64,
    /// P26: the sessions out of the `Sitzungsliste` (more than `lauf.beendet_max` ended), by identifier; they are dropped at the end
    /// of the turn of the loop ([`Self::entfernte_wegnehmen`]).
    pub(crate) entfernt: BTreeSet<String>,
    /// The content of the last `Startwahl` that went out (without `t`).
    startwahl_letzt: Option<Value>,
    /// The routes of `lauf.routenlage` that the settings do not have, as reported last on stderr.
    routen_fremd: Vec<String>,
    /// When the loop last read the lists of `Startwahl` again (with `lauf.modellwahl` only, [`STARTWAHL_TAKT`]).
    startwahl_geprueft: Option<Instant>,
    /// The list of the workers that went to everyone last (DI-L1 point 4).
    pub(crate) agenten_letzt: Vec<Value>,
    /// The raster numbers of deleted sessions with the place of their end (DI-L3 point 5): free, like the number of an ended session.
    pub(crate) frei_geloescht: Vec<(u64, u8)>,
    /// The adopted children and the hunts for the orphans of ended sessions (Linux, `waisen.rs`).
    pub(crate) waisen: Waisen,
    /// The settings by levels and the Firmenvorgabe of this run (L4, L10, DI-E1, DI-E2), read once at the start.
    pub(crate) ebenen: crate::ebenen::Ebenen,
    /// The thread of the writing way (DI-E1), only with `lauf`.
    pub(crate) vorgabe_faden: Option<crate::ebenen::Faden>,
    /// The changes of the writing way that wait, in the order they came (one after the other, like the helper).
    pub(crate) ebenen_warten: VecDeque<(u64, Map<String, Value>)>,
    /// The viewer whose change of the writing way is under way.
    pub(crate) ebenen_im_flug: Option<u64>,
    /// The state of protection that the service measured itself (Nachtrag "Seite Aufsicht", `schutz.rs`).
    pub(crate) schutz: crate::schutz::Schutz,
    /// The start identifiers of `Starten` (Nachtrag 29.11.2026, `startkennung.rs`).
    pub(crate) starts: crate::startkennung::Starts,
    /// The code of the working copy of the start (Nachtrag "Arbeitskopie nach E4", `arbeitskopie.rs`); `None` without an error.
    pub(crate) einstellungsdatei: Option<&'static str>,
    /// The cost watch in operation (Nachtrag "Kostenwache", `kostenwache.rs`): the last content of `Budgetwarnungen`.
    pub(crate) kosten: crate::kostenwache::Kostenstand,
}

/// DI-E2 points 1 and 2: the Firmenvorgabe of `lauf.firmenvorgabe`, checked once at the start. The delivered build expects the helper
/// user as the owner and checks the parents; the test mode expects the effective user and leaves the parents out (Nachtrag 27.11.2026 in
/// DI-E2). The classes come from the settings file (contract 2). The accounts map to pseudonyms over the system and the decision point,
/// only with `lauf.stelle`. A failed check gives one line on stderr, without path and content; the service runs on without a gate.
/// Each notice of a loaded file (`regelebenen` OPEN 11) gives one line with its fixed code, without account, path and content.
fn ebenen_laden(cfg: &Startdatei) -> crate::ebenen::Ebenen {
    let Some(lauf) = cfg.lauf.as_ref() else {
        return crate::ebenen::Ebenen::default();
    };
    let eigner = if cfg.pruefmodus {
        crate::firmenvorgabe::Eigner::pruefmodus(crate::sys::euid())
    } else {
        crate::firmenvorgabe::Eigner::helfer()
    };
    let geprueft = lauf
        .firmenvorgabe
        .as_deref()
        .map(|pfad| crate::firmenvorgabe::pruefen(pfad, eigner));
    // read once: the classes and the notices of the duty file come from the same bytes
    let roh = crate::starten::einstellungen_roh(&lauf.einstellungen);
    let klassen = roh
        .as_deref()
        .and_then(|r| einstellungen::lesen(r).ok())
        .map(|e| e.klassen().to_vec())
        .unwrap_or_default();
    // contract 5, section 6.10: `neu` of a file refused after H4 (by the mapping or a value of `werte`) is the checksum of its content
    let inhalt = geprueft
        .as_ref()
        .and_then(|g| g.as_ref().ok())
        .map(|fv| fv.inhalt.clone());
    let ort = lauf.stelle.as_ref();
    let mut eb = crate::ebenen::Ebenen::laden(
        geprueft,
        klassen.clone(),
        Vec::new(),
        ort.is_some(),
        |konto| pseudonym_von(ort, konto),
    );
    // `regelebenen` 15.23: the file of the identity service next to the Firmenvorgabe, read only when its field `identitaet` asks for it
    let ident_code = match lauf.firmenvorgabe.as_deref() {
        Some(pfad)
            if eb
                .vorgabe
                .as_ref()
                .is_some_and(|v| v.geladen.identitaet.is_some()) =>
        {
            let bytes = vorgabe_leser::identitaet_lesen(pfad, eigner);
            eb.identitaet_laden(
                bytes.as_deref(),
                crate::stelle::wanduhr_ms(),
                |konto, id| pseudonym_mit_id(ort, konto, id),
            )
        }
        _ => None,
    };
    // Nachtrag 04.12.2026, DI-P3: the line of the chain stands before the effect; without it the Firmenvorgabe does not count
    if lauf.firmenvorgabe.is_some() {
        let laden = match (eb.startcode(), &inhalt) {
            (None, Some(i)) => crate::vorgabezeile::pruefsumme(i)
                .map(|neu| crate::vorgabezeile::Laden::Geladen { neu }),
            (Some(code), i) => Some(crate::vorgabezeile::Laden::Abgelehnt {
                code,
                neu: i.as_ref().and_then(crate::vorgabezeile::pruefsumme),
            }),
            (None, None) => None,
        };
        let geschrieben = laden.ok_or_else(String::new).and_then(|l| {
            crate::vorgabezeile::schreiben(
                lauf.protokoll.as_deref(),
                &l,
                crate::stelle::wanduhr_ms(),
            )
        });
        if geschrieben.is_err() {
            eb = crate::ebenen::Ebenen::protokoll_fehlt(klassen);
        }
    }
    // the notices of the duty file go to the admins with `Einstellungen` (contract, Nachtrag 04.12.2026: Hinweise der Pflichtendatei)
    eb.einstellungsdatei = roh;
    // `regelebenen` 15.23.4 rule 7: the lines `admin.notfall` go into the chain of `lauf.protokoll` (contract 5, section 6.16)
    eb.notfall_ordner.clone_from(&lauf.protokoll);
    if let Some(code) = eb.startcode() {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "wb-dienst: firmenvorgabe nicht geladen: {code}"
        );
    }
    // `regelebenen` 15.23.5: the code of the file of the identity service, never its content
    if let Some(code) = ident_code {
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), "wb-dienst: identitaet: {code}");
    }
    // OPEN 11 of `regelebenen`: a notice of a loaded file, the fixed code unchanged, without account, path and content
    for code in eb.hinweise() {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "wb-dienst: firmenvorgabe hinweis: {code}"
        );
    }
    eb
}

/// Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 3.8: the pair `--mcp-hub` for a session with a hub (Unix only).
fn hub_anhaengen(ks: KindStart, hub: Option<&Path>) -> KindStart {
    #[cfg(unix)]
    if let Some(socket) = hub {
        return ks.mit_hub(socket);
    }
    #[cfg(not(unix))]
    let _ = hub;
    ks
}

/// The way of the service from an account to the pseudonym of its person (contract, Nachtrag 26.11.2026, DI-L11 point 4): the
/// identifier from the system (`kennung_von`), then the decision point. `None` without a decision point, for an account the system
/// does not know, and when the decision point gives none.
fn pseudonym_von(ort: Option<&crate::stelle::Ort>, konto: &str) -> Option<String> {
    let kennung = crate::firmenvorgabe::kennung_von(konto)?;
    crate::stelle::pseudonym(ort?, &kennung)
}

/// As [`pseudonym_von`] for an account of the file of the identity service (`regelebenen` 15.23.2): only when the system knows the
/// account under the platform id `konto_id` of the file (`uid-<uid>`, `sid-<SID>`). Another id is a colliding account: no pseudonym, no
/// right.
fn pseudonym_mit_id(
    ort: Option<&crate::stelle::Ort>,
    konto: &str,
    konto_id: &str,
) -> Option<String> {
    let kennung = crate::firmenvorgabe::kennung_von(konto)?;
    if kennung != konto_id {
        return None;
    }
    crate::stelle::pseudonym(ort?, &kennung)
}

/// The parts of a start that the check of the route state reads.
fn lauf_von(anfrage: &start::Startanfrage) -> crate::routenlage::Lauf<'_> {
    crate::routenlage::Lauf {
        route: anfrage.route(),
        projekt: anfrage.projekt(),
        kunde: anfrage.kunde(),
        arbeitsordner: arbeitsordner_von(anfrage),
    }
}

impl Dienst {
    /// `regelebenen` 15.23.4, rule 1: before a check of a right the service reads the file of the identity service again when it is
    /// due ([`crate::ebenen::Ebenen::identitaet_faellig`]). A changed code and each changed role give one line on stderr, with the
    /// pseudonym and the roles only, never an account, an identifier or a group name.
    pub(crate) fn identitaet_auffrischen(&mut self) {
        let jetzt = crate::stelle::wanduhr_ms();
        if !self.ebenen.identitaet_faellig(jetzt) {
            return;
        }
        let Some(lauf) = self.cfg.lauf.as_ref() else {
            return;
        };
        let Some(pfad) = lauf.firmenvorgabe.as_deref() else {
            return;
        };
        let eigner = if self.cfg.pruefmodus {
            crate::firmenvorgabe::Eigner::pruefmodus(crate::sys::euid())
        } else {
            crate::firmenvorgabe::Eigner::helfer()
        };
        let bytes = vorgabe_leser::identitaet_lesen(pfad, eigner);
        let ort = lauf.stelle.as_ref();
        let (code, zeilen) =
            self.ebenen
                .identitaet_auffrischen(bytes.as_deref(), jetzt, |konto, id| {
                    pseudonym_mit_id(ort, konto, id)
                });
        if let Some(code) = code {
            let _ = writeln!(std::io::stderr(), "wb-dienst: identitaet: {code}");
        }
        for z in zeilen {
            let _ = writeln!(std::io::stderr(), "wb-dienst: identitaet: {z}");
        }
    }
}

/// Nachtrag "Arbeitskopie nach E4" points 1 to 3 and 5: the loader of `regelebenen` on the file `lauf.einstellungen`, once, right after
/// the levels with the checked Firmenvorgabe, with the person of the service's own account (`arbeitskopie::eigene_person`, the same way
/// as for the accounts of the Firmenvorgabe). Without `lauf` there is no target and no error; without values of the company the loader
/// narrows. The code of an error, never "no settings".
fn arbeitskopie_schreiben(
    cfg: &Startdatei,
    ebenen: &crate::ebenen::Ebenen,
) -> Option<&'static str> {
    let lauf = cfg.lauf.as_ref()?;
    let konto = crate::arbeitskopie::eigenes_konto();
    let wer = crate::arbeitskopie::eigene_person(ebenen, konto.as_deref(), |k| {
        pseudonym_von(lauf.stelle.as_ref(), k)
    });
    crate::arbeitskopie::anwenden(&lauf.einstellungen, &ebenen.stand, wer.as_deref()).err()
}

/// DI12 point 14: the marker file is read exactly once, at the start of the service (after the start file and the rights, before the socket).
/// No file or no key gives no markers.
fn marker_lesen(cfg: &Startdatei) -> Result<Option<start::Marker>, StartFehler> {
    let Some(lauf) = cfg.lauf.as_ref() else {
        return Ok(None);
    };
    match lauf.marker_datei.as_deref() {
        Some(pfad) => crate::markerdatei::lesen(pfad, lauf.marker_ordner.as_deref()),
        None => Ok(None),
    }
}

/// What a test may set. The program `wb-dienst` sets nothing: it always runs with [`Optionen::default`].
#[derive(Debug, Clone, Default)]
pub struct Optionen {
    /// The program the child is started through (`wb-dienst`, see `huelle.rs`); the running program if `None`. A test that runs
    /// the service in its own process names the built `wb-dienst` here.
    pub huelle: Option<PathBuf>,
    /// The most bytes the messages of one step of the core may hold (DI6); [`zustandskern::NACHRICHTEN_MAX`] if `None`. A test
    /// lowers it to reach the error of the core with a small output.
    pub kern_grenze: Option<usize>,
}

impl Dienst {
    /// Starts the child, builds the core and binds the socket, in this order (DI8): so there is never a socket while a start
    /// error of the child is still possible. The rights are checked before ([`crate::rechte_pruefen`]).
    ///
    /// # Errors
    /// Exit code 4: the child cannot be started. Exit code 1: the socket cannot be bound (the child is ended again).
    pub fn neu(cfg: Startdatei) -> Result<Self, StartFehler> {
        Self::neu_mit(cfg, &Optionen::default())
    }

    /// Like [`Dienst::neu`] with the options of a test.
    ///
    /// # Errors
    /// See [`Dienst::neu`].
    #[allow(clippy::too_many_lines)] // the order of the start (DI8, DI-L5 point 4) reads in one place
    pub fn neu_mit(cfg: Startdatei, optionen: &Optionen) -> Result<Self, StartFehler> {
        let kern_grenze = optionen
            .kern_grenze
            .unwrap_or(zustandskern::NACHRICHTEN_MAX);
        // section 17, point 1: a subreaper that cannot list its children would end every hunt silently (fail closed)
        if !crate::waisen::kinder_lesbar() {
            return Err(StartFehler::neu(1, crate::waisen::KINDER_FEHLT));
        }
        let wurzel = Arc::new(ordner_oeffnen(Path::new(&cfg.ordner), crate::sys::euid())?);
        // macOS (contract `macos-einschluss`, M16): the runs a service that died hard left behind end before any session
        #[cfg(target_os = "macos")]
        crate::waechter::beim_start(wurzel.as_fd())?;
        let marker = marker_lesen(&cfg)?;
        // OPEN 33 (Nachtrag "Gespräche unter Windows"): the folder of the conversations is the one of `lauf.json` and of F1
        #[cfg(windows)]
        crate::sys::gespraeche_ort_pruefen(&cfg)?;
        // DI-L5 point 4: the Bestand is read once, after the rights and before any child starts
        let belegt: Vec<&str> = if cfg.mit_kind {
            vec![cfg.sid.as_str()]
        } else {
            Vec::new()
        };
        let bestand = crate::bestand::lesen(&cfg, &belegt)?;
        // DI-E2 point 1: once, after the Bestand and before the first viewer
        let ebenen = ebenen_laden(&cfg);
        let einstellungsdatei = arbeitskopie_schreiben(&cfg, &ebenen);
        // section 22 point 12: under Windows with `lauf.gate_kanal` one line per start of the service, never per session
        if let Some(zeile) =
            crate::gatekanal::start_zeile(crate::gatekanal::SYSTEM_WINDOWS, cfg.gate_kanal)
        {
            use std::io::Write as _;
            let _ = writeln!(std::io::stderr(), "{zeile}");
        }
        let mut sitzungen = Vec::new();
        if cfg.lauf.is_some() {
            let kern = zustandskern::Sitzungskern::neu_mit(&anfang_raum(&cfg.anfang), kern_grenze)
                .map_err(|e| StartFehler::neu(2, &format!("anfang: {e}")))?;
            sitzungen.push(Sitzung::raum(kern));
        }
        if cfg.mit_kind {
            // Nachtrag 21g: under Windows `kind.env` names the `SystemRoot` of the system, else no child starts (exit code 4)
            if !crate::sys::systemroot_gut(&cfg.env) {
                return Err(StartFehler::neu(4, SYSTEMROOT_ZEILE));
            }
            let kind = kind_starten(&KindStart::von_start(&cfg), optionen.huelle.as_deref())?;
            let anfang = anfang_fuer(&cfg.anfang, None, &Traegerstand::anfang(cfg.groesse));
            let kern = match zustandskern::Sitzungskern::neu_mit(&anfang, kern_grenze) {
                Ok(k) => k,
                Err(e) => {
                    start_verwerfen(vec![kind]);
                    return Err(StartFehler::neu(2, &format!("anfang: {e}")));
                }
            };
            let mut sitzung = Sitzung::neu(cfg.sid.clone(), kern, kind);
            sitzung.arbeitsordner = Some(PathBuf::from(&cfg.cwd));
            // Windows (section 21a point 9): the job of the session knows that its agent runs in the enclosure
            #[cfg(windows)]
            crate::sys::einschluss_merken(&mut sitzung.job, &cfg.einschluss);
            sitzungen.push(mit_job(sitzung)?);
        }
        let aus_bestand = sitzungen.len();
        let gestartet = match Self::bestand_aufnehmen(&cfg, bestand, kern_grenze, &mut sitzungen) {
            Ok(n) => n,
            Err(f) => {
                start_verwerfen(Self::kinder_nehmen(&mut sitzungen));
                return Err(f);
            }
        };
        let Anschluss {
            hoerer,
            bereit,
            post,
            weck_schreib,
            wecker,
            lokal,
        } = match anschliessen(&cfg, &wurzel) {
            Ok(a) => a,
            Err(f) => {
                start_verwerfen(Self::kinder_nehmen(&mut sitzungen));
                return Err(f);
            }
        };
        let stelle =
            crate::stelle::Faden::aus_lauf(cfg.lauf.as_ref().and_then(|l| l.stelle.clone()));
        let cfg_lauf_kennungen = cfg
            .lauf
            .as_ref()
            .map_or(crate::startkennung::MAX, |l| l.start_kennungen_max);
        let cfg_lauf_kennungen_frist = cfg.lauf.as_ref().map_or(crate::startkennung::FRIST, |l| {
            Duration::from_millis(l.start_kennungen_frist_ms)
        });
        // A78: the open sessions of the folder of `lauf.entwurf`, before any session starts
        let entwurf =
            entwurf::Entwuerfe::laden(cfg.lauf.as_ref().and_then(|l| l.entwurf.as_deref()));
        // the ends of the sessions of the Bestand come first in the order of the ends
        let enden = sitzungen
            .iter()
            .filter_map(|s| s.beendet_als)
            .max()
            .unwrap_or_default();
        let mut dienst = Self {
            cfg,
            hoerer: Some(hoerer),
            bereit,
            weck_schreib,
            post,
            wecker,
            lokal,
            stelle,
            wartend: BTreeMap::new(),
            holen: BTreeMap::new(),
            holen_erledigt: BTreeSet::new(),
            holen_kinder: Arc::new(Mutex::new(Vec::new())),
            messend: BTreeMap::new(),
            stufen_messend: BTreeMap::new(),
            messung_folge: 0,
            namen: crate::namen::Namen::default(),
            stelle_stand: crate::stelle::Stand::default(),
            entwurf,
            halt: Arc::new(AtomicBool::new(false)),
            runden: Arc::new(AtomicU64::new(0)),
            sitzungen,
            betrachter: BTreeMap::new(),
            folge: 0,
            start: Instant::now(),
            t_zuletzt: 0,
            t_ein: 0,
            arbeit: VecDeque::new(),
            entfernt: BTreeSet::new(),
            neubau_tiefe: 0,
            fatal: false,
            socket_da: true,
            kern_grenze,
            huelle: optionen.huelle.clone(),
            wurzel,
            marker,
            naechste: gestartet,
            vergeben: [false; 256],
            enden,
            startwahl_letzt: None,
            routen_fremd: Vec::new(),
            startwahl_geprueft: None,
            agenten_letzt: Vec::new(),
            frei_geloescht: Vec::new(),
            waisen: Waisen::default(),
            vorgabe_faden: None,
            ebenen,
            ebenen_warten: VecDeque::new(),
            ebenen_im_flug: None,
            schutz: crate::schutz::Schutz::default(),
            starts: crate::startkennung::Starts::neu(cfg_lauf_kennungen)
                .mit_frist(cfg_lauf_kennungen_frist),
            einstellungsdatei,
            kosten: crate::kostenwache::Kostenstand::default(),
        };
        dienst.vorgabe_faden = dienst
            .cfg
            .lauf
            .as_ref()
            .map(|l| crate::ebenen::Faden::starten(l.stelle.clone(), l.vorgabe_helfer.clone()));
        dienst.kostenwache_starten();
        dienst.bestand_beenden(aus_bestand);
        Ok(dienst)
    }

    /// The sessions of the Bestand join the list after the session of `kind` (DI-L5 point 4); returns `gestartet`.
    fn bestand_aufnehmen(
        cfg: &Startdatei,
        bestand: Option<crate::bestand::Bestand>,
        kern_grenze: usize,
        sitzungen: &mut Vec<Sitzung>,
    ) -> Result<usize, StartFehler> {
        let (Some(b), Some(lauf)) = (bestand, cfg.lauf.as_ref()) else {
            return Ok(0);
        };
        for (ende, x) in (1_u64..).zip(&b.eintraege) {
            sitzungen.push(Self::sitzung_aus_bestand(cfg, lauf, x, ende, kern_grenze)?);
        }
        Ok(b.gestartet)
    }

    /// DI-L5 point 4: the core of a session of the Bestand (from index `ab` on) has ended and refuses every input with
    /// `sitzung_beendet`; the list of the workers counts as sent.
    fn bestand_beenden(&mut self, ab: usize) {
        for k in ab..self.sitzungen.len() {
            let s = &self.sitzungen[k];
            let e = json!({"t": 0, "art": "Kindende", "sitzung": s.sid, "code": s.kind_ende.unwrap_or(0)});
            self.ereignis(k, e, None);
        }
        self.agenten_letzt = self.agenten_liste();
    }

    /// One entry of the Bestand as an ended session without a raster number (DI-L5 point 4): the core is built from its entry like a
    /// session of `Starten`; an entry that still ran is `beendet` with `abgestuerzt` and the reason `dienst.neustart`, without a code.
    fn sitzung_aus_bestand(
        cfg: &Startdatei,
        lauf: &crate::startdatei::Lauf,
        x: &Map<String, Value>,
        ende: u64,
        kern_grenze: usize,
    ) -> Result<Sitzung, StartFehler> {
        let text = |k: &str| {
            x.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let wahl = |k: &str| x.get(k).and_then(Value::as_str).map(str::to_owned);
        let sid = text("id");
        let meta = [
            text("harness"),
            text("modell"),
            text("route"),
            text("kunde"),
        ];
        let eintrag = eintrag_fuer(&sid, &meta[2], &cfg.raum, &cfg.person, lauf.groesse);
        let anfang = anfang_fuer(
            &cfg.anfang,
            Some(&eintrag),
            &Traegerstand::anfang(lauf.groesse),
        );
        let kern = zustandskern::Sitzungskern::neu_mit(&anfang, kern_grenze)
            .map_err(|_| StartFehler::neu(2, "lauf.bestand ungueltig"))?;
        let mut s = Sitzung::aus_bestand(sid, kern, eintrag, meta);
        let a = &mut s.angaben;
        a.name = text("name");
        a.ordner = text("ordner");
        a.start = x.get("start").cloned();
        a.orchestrator = wahl("orchestrator");
        a.rolle = wahl("rolle");
        a.fortsetzung_von = wahl("fortsetzung_von");
        a.fortgesetzt_als = wahl("fortgesetzt_als");
        let code = x
            .get("code")
            .and_then(Value::as_u64)
            .and_then(|c| u32::try_from(c).ok());
        if x.get("zustand").and_then(Value::as_str) == Some("laeuft") {
            a.ende = Some(crate::verwaltung::EndeArt::Neustart);
            s.grund = Some("dienst.neustart".to_owned());
            s.kind_ende = Some(0);
            s.angaben.ohne_code = true;
        } else {
            a.ende = Some(if x.get("abgestuerzt") == Some(&Value::Bool(true)) {
                crate::verwaltung::EndeArt::Selbst
            } else {
                crate::verwaltung::EndeArt::Beenden
            });
            s.grund = wahl("grund");
            s.kind_ende = Some(code.unwrap_or(0));
            s.angaben.ohne_code = code.is_none();
        }
        // Nachtrag 08.12.2026, DI-R8 point 2: a resting entry stays resting
        crate::ruhe::aus_bestand(&mut s.angaben, x);
        s.arbeitsordner = Some(PathBuf::from(&s.angaben.ordner));
        s.beendet_als = Some(ende);
        Ok(s)
    }

    /// Takes the children out of the sessions.
    pub(crate) fn kinder_nehmen(sitzungen: &mut [Sitzung]) -> Vec<traeger::Kind> {
        sitzungen.iter_mut().filter_map(|s| s.kind.take()).collect()
    }

    /// A handle that ends [`Dienst::schleife`] from another thread.
    #[must_use]
    pub fn anhalter(&self) -> Anhalter {
        Anhalter {
            halt: Arc::clone(&self.halt),
            weck: Arc::clone(&self.weck_schreib),
            runden: Arc::clone(&self.runden),
        }
    }

    /// The loop until SIGTERM or SIGINT; then viewers, socket and child are closed and the exit code 0 is returned.
    ///
    /// The signals are caught before, with [`signale_anmelden`] and before anything becomes visible to the outside; a signal
    /// that came during the start ends the loop at once and cleanly.
    #[cfg(unix)]
    pub fn laufen(&mut self, mut signale: signal_hook::iterator::Signals) -> i32 {
        let handle = signale.handle();
        let anhalter = self.anhalter();
        let faden = std::thread::spawn(move || {
            if signale.forever().next().is_some() {
                anhalter.anhalten();
            }
        });
        let code = self.schleife();
        handle.close();
        let _ = faden.join();
        code
    }

    /// Windows (Nachtrag 25.11.2026, contract section 21): the loop until one of the console events `CTRL_C_EVENT` or
    /// `CTRL_BREAK_EVENT` comes; then the same end as under Unix (`sys::laufen`).
    #[cfg(windows)]
    pub fn laufen(&mut self, signale: Signale) -> i32 {
        crate::sys::laufen(self, signale)
    }

    /// The loop until [`Anhalter::anhalten`] is called; then the same end as [`Dienst::laufen`]. It installs no signal handler.
    pub fn schleife(&mut self) -> i32 {
        let mut puffer = vec![0_u8; LESE_GROESSE];
        while !self.halt.load(Ordering::SeqCst) {
            self.runde(&mut puffer);
            if self.fatal {
                self.aufraeumen();
                return 1;
            }
        }
        self.aufraeumen();
        0
    }

    /// One turn of the loop: wait for what is ready (at most the beat or the next timer), read it, then every step of the turn in its
    /// fixed order. A test that drives the service itself calls it in its own loop.
    pub(crate) fn runde(&mut self, puffer: &mut [u8]) {
        self.runden.fetch_add(1, Ordering::Relaxed);
        let bis = self.bis_frist();
        let frist = warte_dauer(hat_rueckstand(&self.betrachter), bis);
        // the keys that are ready in the order of their readiness (a viewer number, or the key of the wake socket or the
        // listener, which no viewer has: `lesen_von` ignores it, the listener is accepted from below)
        for nr in self.bereit.warten(frist) {
            if nr == SCHLUESSEL_WECK {
                self.post_abholen();
            } else {
                self.lesen_von(nr, puffer);
            }
        }
        self.annehmen();
        self.meldungen_abfragen();
        self.gate_abfragen();
        self.stelle_runde();
        self.ebenen_runde();
        self.kinder_lesen();
        self.flush_alle();
        self.takt_pruefen();
        self.startwahl_pruefen();
        self.kill_pruefen();
        self.startfristen_pruefen();
        self.waisen_pruefen();
        // Nachtrag 08.12.2026 (`ruhe.rs`): wakings and folds change the indexes, so only when no step waits
        if self.arbeit.is_empty() {
            self.ruhe_runde();
        }
        self.entfernte_wegnehmen();
    }

    /// The messages of the threads (`weck.rs`), each handed on by its kind.
    fn post_abholen(&mut self) {
        for botschaft in self.post.abholen() {
            match botschaft {
                Botschaft::Lokal(neu) => self.lokal_aufnehmen(neu),
                Botschaft::Holen(agent, gut) => self.holen_da(&agent, gut),
                Botschaft::Messung(nr, gemessen) => self.messung_da(nr, *gemessen),
                Botschaft::Namen(paar, ziel, gemessen) => self.namen_da(paar, *ziel, *gemessen),
                Botschaft::Kosten(inhalt) => self.kosten_da(inhalt.map(|m| *m)),
            }
        }
    }

    /// Reads once from the connection `nr` and handles what came; the end of the connection ends the viewer. What comes on a
    /// connection that ends after a protocol error is read and dropped (so that its end is seen).
    fn lesen_von(&mut self, nr: u64, puffer: &mut [u8]) {
        let Some(b) = self.betrachter.get(&nr) else {
            return;
        };
        match gelesen((&b.strom).read(puffer)) {
            Gelesen::Daten(n) => {
                if let Some(b) = self.betrachter.get_mut(&nr).filter(|b| !b.schliessen) {
                    b.eingang.anhaengen(&puffer[..n]);
                    self.eingang_verarbeiten(nr);
                    self.flush_alle();
                }
            }
            Gelesen::Nochmal => {}
            Gelesen::Ende => self.getrennt(nr),
        }
    }

    // ---------------------------------------------------------------------------------------------- time (DI7)

    /// The clock: in test mode what the frames `Uhr` set, else the milliseconds since the start, never falling.
    pub(crate) fn jetzt(&mut self) -> i64 {
        if self.cfg.pruefmodus {
            return self.t_ein;
        }
        let t = i64::try_from(self.start.elapsed().as_millis()).unwrap_or(i64::MAX);
        self.t_zuletzt = self.t_zuletzt.max(t);
        self.t_zuletzt
    }

    /// Milliseconds until the next timer of a core, `None` in test mode (the clock stands still there) or without a timer.
    fn bis_frist(&mut self) -> Option<i64> {
        if self.cfg.pruefmodus {
            return None;
        }
        let jetzt = self.jetzt();
        self.sitzungen
            .iter()
            .filter_map(|s| s.kern.naechste_frist())
            .min()
            .map(|f| rest_ms(f, jetzt))
    }

    /// Gives `Takt` to the cores whose timer is due (DI7, operation only).
    fn takt_pruefen(&mut self) {
        if self.bis_frist().is_some_and(|ms| ms <= 0) {
            let t = self.jetzt();
            self.an_alle_kerne(&json!({"t": t, "art": "Takt"}));
            self.flush_alle();
        }
    }

    /// SIGKILL for a child that `Beenden` asked to end and that ignored SIGHUP for a second (DI12 point 6).
    fn kill_pruefen(&mut self) {
        let jetzt = Instant::now();
        for s in &mut self.sitzungen {
            s.kill_pruefen(jetzt);
        }
    }

    /// The orphans (contract, section 17): a session whose child has ended starts the hunt for its orphans, and one look collects
    /// the ended adopted children and signals the orphans of the hunted sessions. The own children of the sessions are left out.
    fn waisen_pruefen(&mut self) {
        let jetzt = Instant::now();
        if !self.waisen.faellig(jetzt) {
            return;
        }
        for s in &mut self.sitzungen {
            if let Some(sid) = s.waisen_ab() {
                self.waisen.jagen(sid, jetzt);
            }
        }
        let mut eigene = self.eigene_kinder();
        if let Ok(g) = self.holen_kinder.lock() {
            eigene.extend(g.iter().copied());
        }
        let laufende: Vec<u32> = self
            .sitzungen
            .iter()
            .filter(|s| !s.gejagt)
            .filter_map(Sitzung::eigenes_kind)
            .collect();
        self.waisen.runde(&eigene, &laufende, jetzt);
    }

    /// The pids of the own children of the sessions that the carriers have not collected yet: no orphans (`waisen.rs`), and never
    /// signalled by the end of another session (`aufraeumen.rs`).
    fn eigene_kinder(&self) -> Vec<u32> {
        kinder_der(&self.sitzungen)
    }

    /// `Verbinden`, `Trennen`, `Takt`, `Socket` go to every core: the room core first, then the sessions in the order of their
    /// start (DI12 point 2).
    fn an_alle_kerne(&mut self, e: &Value) {
        for k in 0..self.sitzungen.len() {
            self.ereignis(k, e.clone(), None);
        }
    }

    // ---------------------------------------------------------------------------------------------- core steps

    /// One step of the core `k`. The time of the event never falls below that of the step before (the events that wait in
    /// `arbeit` were made a little earlier than the ones that came in between). `Err`: the core is spent (DI6).
    fn schritt(&mut self, k: usize, mut e: Value) -> Result<Wirkungen, ()> {
        let s = self.sitzungen.get_mut(k).ok_or(())?;
        let t = e
            .get("t")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(s.zuletzt);
        e["t"] = json!(t);
        s.zuletzt = t;
        s.kern.schritt(&e).map_err(|_| ())
    }

    /// A step and the carrying out of its effects; a spent core is built again.
    fn schritt_und_wirkungen(&mut self, k: usize, e: Value, quelle: Option<u64>) {
        match self.schritt(k, e) {
            Ok(w) => self.wirkungen(k, w, quelle),
            Err(()) => self.kern_neu(k),
        }
    }

    /// An event for the core, then every event that waits (the reports `Socket`, breadth first, DI5).
    fn ereignis(&mut self, k: usize, e: Value, quelle: Option<u64>) {
        self.schritt_und_wirkungen(k, e, quelle);
        self.arbeit_abarbeiten();
    }

    fn arbeit_abarbeiten(&mut self) {
        while let Some((e, quelle, k)) = self.arbeit.pop_front() {
            self.schritt_und_wirkungen(k, e, quelle);
        }
    }

    /// The effects of a step in the order of DI4: sizes, then bytes to the PTY (DI8), then the messages per viewer by number,
    /// then the rejection to the sender, then the events of the carrier for a new size (they make the next step). `protokoll`, `an_stelle` and `abfragen` are not passed on (V).
    ///
    /// With `lauf` (DI12 point 2) the messages `Einstellungen`, `Routen`, `Anfragen`, `Agenten` and `Leeren` come from the room
    /// core only, and the `Sitzungsliste` of a core is never passed on: the room core's place in the order is kept and the
    /// service's own list takes it.
    fn wirkungen(&mut self, k: usize, w: Wirkungen, quelle: Option<u64>) {
        // The events the carrier gives for a new size (rows cut or reflowed) go to the core only after the messages of this step are
        // out: the step holds the full picture (`Abzug`) for the new size, and a change against it, sent first, would meet a model
        // picture of an older stand and end the connection (`raster_luecke`).
        let mut nach_der_groesse: Vec<Ereignis> = Vec::new();
        for g in &w.groessen {
            nach_der_groesse.extend(self.groesse_setzen(k, g));
        }
        for p in &w.pty {
            let bytes = unhex(p.get("hex").and_then(Value::as_str).unwrap_or(""));
            if let Some(kind) = self.sitzungen.get_mut(k).and_then(|s| s.kind.as_mut()) {
                // the record of the test build (contract section 21c)
                #[cfg(all(windows, feature = "pruefbau"))]
                crate::sys::mitschrift_eingabe(k, &bytes);
                let _ = kind.schreibe(&bytes);
            }
        }
        let mut je_nr: Vec<(u64, Vec<Value>)> = w
            .nachrichten
            .into_iter()
            .filter_map(|(name, liste)| Some((name.strip_prefix('b')?.parse().ok()?, liste)))
            .collect();
        je_nr.sort_by_key(|(nr, _)| *nr);
        let raum = self.sitzungen.get(k).is_some_and(Sitzung::ist_raum);
        for (nr, liste) in &je_nr {
            for nachricht in liste {
                if !sendbar(self.betrachter.get(nr)) {
                    break;
                }
                let art = nachricht.get("art").and_then(Value::as_str);
                if self.cfg.lauf.is_some() {
                    match art {
                        Some("Sitzungsliste") if raum => {
                            let liste = self.liste_nachricht();
                            self.nachricht_an(*nr, &liste, None);
                            continue;
                        }
                        Some("Sitzungsliste") => continue,
                        // "L4 und L10 im Dienst" point 2: version 2 of the service per viewer at the place of the room core's message
                        Some("Einstellungen") if raum => {
                            let m = self.einstellungen_nachricht(*nr);
                            self.nachricht_an(*nr, &m, None);
                            continue;
                        }
                        // DI-L1 point 3: the room core has no workers; the service's own list takes the place of its message
                        Some("Agenten") if raum => {
                            let agenten = self.agenten_nachricht();
                            self.nachricht_an(*nr, &agenten, None);
                            continue;
                        }
                        Some("Einstellungen" | "Routen" | "Anfragen" | "Agenten" | "Leeren")
                            if !raum =>
                        {
                            continue;
                        }
                        _ => {}
                    }
                }
                self.nachricht_an(*nr, nachricht, Some(k));
            }
        }
        if let Some(nr) = quelle {
            for ablehnung in &w.ablehnungen {
                if sendbar(self.betrachter.get(&nr)) {
                    let grund = ablehnung.get("grund").cloned().unwrap_or(Value::Null);
                    self.ablehnen(nr, &json!({"grund": grund}));
                }
            }
        }
        for x in &nach_der_groesse {
            self.traeger_ereignis(k, x);
        }
    }

    /// The frame `Ablehnung` to one viewer.
    pub(crate) fn ablehnen(&mut self, nr: u64, nutzlast: &Value) {
        self.senden(nr, json_rahmen(A_ABLEHNUNG, nutzlast));
    }

    /// The effect `groessen`: the PTY and the screen get the size; the caller passes the events of the carrier on to the core (DI8).
    fn groesse_setzen(&mut self, k: usize, g: &Value) -> Vec<Ereignis> {
        let zahl = |n: &str| {
            g.get(n)
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
        };
        let (Some(spalten), Some(zeilen)) = (zahl("spalten"), zahl("zeilen")) else {
            return Vec::new();
        };
        // the record of the test build (contract section 21c)
        #[cfg(all(windows, feature = "pruefbau"))]
        crate::sys::mitschrift_groesse(k, spalten, zeilen);
        let ereignisse = self
            .sitzungen
            .get_mut(k)
            .and_then(|s| s.kind.as_mut())
            .and_then(|kind| kind.groesse(spalten, zeilen).ok())
            .unwrap_or_default();
        #[cfg(all(windows, feature = "pruefbau"))]
        crate::sys::mitschrift_ereignisse(k, &ereignisse);
        ereignisse
    }

    /// An event of the carrier goes to the core with the session and the time (DI8). The end of the child makes the session
    /// `beendet` and the new list goes to every viewer (DI12 point 5).
    fn traeger_ereignis(&mut self, k: usize, x: &Ereignis) {
        // the own children of the sessions, for the end of this one (read before the session is borrowed)
        let (eigene, t_ende) = if let Ereignis::Kindende { .. } = x {
            (self.eigene_kinder(), self.jetzt())
        } else {
            (Vec::new(), 0)
        };
        let Some(s) = self.sitzungen.get_mut(k) else {
            return;
        };
        // section 18: the code of the end is the one of the report when `lauf` gave one; the core gets the same code
        let mut gemeldet = None;
        // DI-L3 point 2 (Nachtrag 27.11.2026): the old session of a continued one that `lauf` ended before its child
        let mut frei_von = None;
        // `lauf` of the session sent the line `laeuft` (the service may have read it only at the end of the child)
        let mut laeuft_am_ende = false;
        // Nachtrag "Modellwahl beim Start", point 2: the answer to the orchestrator of a worker that ends before it was given
        let mut antwort = None;
        match x {
            Ereignis::Invers { an, .. } => s.invers = *an,
            Ereignis::KlammerPaste { an } => s.bracketed_paste = *an,
            Ereignis::Kindende { code } => {
                let (code, laeuft) = s.ende_auswerten(*code);
                // Windows (section 21a point 9): a run in the enclosure whose starter ended with 125 ends as `beendet_einschluss`
                #[cfg(windows)]
                let code = crate::sys::einschluss_ende(&s.job, &mut s.grund, x, code);
                laeuft_am_ende = laeuft;
                antwort = crate::anfordern::antwort_am_ende(s, laeuft);
                gemeldet = Some(Ereignis::Kindende { code });
                if s.lauf_endete_vor_dem_kind() {
                    frei_von.clone_from(&s.angaben.fortsetzung_von);
                }
                s.kind_ende = Some(code);
                s.angaben.ende = Some(if s.angaben.beendet_von_uns {
                    crate::verwaltung::EndeArt::Beenden
                } else {
                    crate::verwaltung::EndeArt::Selbst
                });
                s.kill_ab = None;
                self.enden += 1;
                s.beendet_als = Some(self.enden);
                // section 22 point 10: the counters are read last and stay; the socket goes with the folder below
                s.gate_ende(t_ende);
                // Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 5: the hub ends with the session
                #[cfg(unix)]
                {
                    s.hub = None;
                }
                self.entwurf
                    .ende(s.sid.as_deref(), s.arbeitsordner.as_deref());
                // SECURITY: every end of a session cleans up, before the list shows `beendet`
                s.ende_aufraeumen(&eigene);
                // OPEN 62 (Nachtrag 15.12.2026, point 9): "Lauf starten" ended hard (a signal: 128 plus its number). The bundle that it left
                // between the bundle and the fetch is fetched by `holen --buendel` in a thread of its own (the loop goes on); a failure goes
                // into the list as the code of "Lauf starten" when the thread ends (`holen_da`).
                if code > 128 && s.grund.is_none() {
                    let fassung = s
                        .angaben
                        .start
                        .as_ref()
                        .map_or(0, crate::git_feld::fassung_von);
                    match crate::git_feld::nachholen_vorbereiten(
                        &self.cfg,
                        fassung,
                        &s.angaben.ordner,
                        false,
                    ) {
                        Ok(None) => {}
                        Err(()) => s.grund = Some(crate::git_feld::BUENDEL.to_owned()),
                        Ok(Some(h)) => {
                            let agent = h.agent().to_owned();
                            if !self.holen.contains_key(&agent)
                                && !crate::verwaltung::holen_faden(
                                    &self.wecker,
                                    &self.holen_kinder,
                                    h,
                                )
                            {
                                s.grund = Some(crate::git_feld::BUENDEL.to_owned());
                            } else {
                                self.holen.entry(agent).or_default().ende.clone_from(&s.sid);
                            }
                        }
                    }
                }
                // P26: the PTY and the threads of the carrier go back now; the entry, the core and the last picture stay
                if let Some(kind) = s.kind.as_mut() {
                    kind.freigeben();
                }
            }
            _ => {}
        }
        let x = gemeldet.as_ref().unwrap_or(x);
        let sid = s.sid.clone();
        self.fortsetzung_freigeben(frei_von.as_deref(), sid.as_deref());
        if let Some((orchestrator, zeile)) = antwort {
            self.meldung_antworten(&orchestrator, &zeile);
        }
        let mut e = x.zu_json();
        e["t"] = json!(self.jetzt());
        e["sitzung"] = json!(sid);
        self.ereignis(k, e, None);
        if matches!(x, Ereignis::Kindende { .. }) && self.cfg.lauf.is_some() {
            self.beendete_begrenzen(k);
            self.liste_und_agenten();
            self.schutz_ende(k, laeuft_am_ende);
        }
    }

    /// DI-L3 point 2 (Nachtrag 27.11.2026): the session `neu` continued `alt` and ended with a reason of `lauf` before any child ran,
    /// so the conversation is still that of `alt`. `alt` loses `fortgesetzt_als` (in the list and, with the next list, in the Bestand)
    /// and can be continued again; `fortsetzung_von` of `neu` stays. Only when `alt` names exactly `neu`.
    fn fortsetzung_freigeben(&mut self, alt: Option<&str>, neu: Option<&str>) {
        let (Some(alt), Some(neu)) = (alt, neu) else {
            return;
        };
        if let Some(v) = self.finde(alt) {
            let a = &mut self.sitzungen[v].angaben;
            if a.fortgesetzt_als.as_deref() == Some(neu) {
                a.fortgesetzt_als = None;
            }
        }
    }

    /// DI12 point 5 (P26, Projektentscheid, 23.11.2026): the list holds at most `lauf.beendet_max` ended sessions of `Starten`. The end of the
    /// session `k` itself takes nothing out of the list for it; while more than the limit have ended, the one that ended longest ago
    /// and that no viewer subscribes goes into `entfernt` (it leaves the list at once, the session goes at the end of the turn,
    /// [`Self::entfernte_wegnehmen`]). With every old entry subscribed, the list holds more until a later end.
    pub(crate) fn beendete_begrenzen(&mut self, k: usize) {
        let Some(max) = self.cfg.lauf.as_ref().map(|l| l.beendet_max) else {
            return;
        };
        loop {
            let entfernt = &self.entfernt;
            // a resting session is never counted and never taken out (Nachtrag 08.12.2026, DI-R8 point 3)
            let beendet = |s: &Sitzung| {
                s.eintrag.is_some()
                    && s.beendet_als.is_some()
                    && !s.ruht()
                    && !s.sid.as_ref().is_some_and(|sid| entfernt.contains(sid))
            };
            if self.sitzungen.iter().filter(|s| beendet(s)).count() <= max {
                return;
            }
            let aeltester = self
                .sitzungen
                .iter()
                .enumerate()
                .filter(|(i, s)| *i != k && beendet(s))
                .filter(|(_, s)| {
                    let sid = s.sid.as_deref().unwrap_or_default();
                    !self.betrachter.values().any(|b| b.abos.contains_key(sid))
                })
                .min_by_key(|(_, s)| s.beendet_als)
                .map(|(i, _)| i);
            match aeltester.and_then(|i| self.sitzungen.get(i)?.sid.clone()) {
                Some(sid) => {
                    self.entfernt.insert(sid);
                }
                None => return,
            }
        }
    }

    /// Drops the sessions marked `entfernt` (P26), at the end of a turn of the loop, when no step waits (the indexes of the sessions
    /// change). The raster number of a dropped session counts as never handed out again, and every connection forgets it (RA R13).
    fn entfernte_wegnehmen(&mut self) {
        if !self.arbeit.is_empty() || self.entfernt.is_empty() {
            return;
        }
        let weg = std::mem::take(&mut self.entfernt);
        let ist_weg = |s: &Sitzung| s.sid.as_ref().is_some_and(|sid| weg.contains(sid));
        let nummern: Vec<u8> = self
            .sitzungen
            .iter()
            .filter(|s| ist_weg(s))
            .filter_map(|s| s.nr)
            .collect();
        for nummer in nummern {
            for b in self.betrachter.values_mut() {
                b.raster.vergessen(nummer);
            }
            self.vergeben[usize::from(nummer)] = false;
        }
        // `Kind::drop`: the child has ended and was collected; the carrier was given back at `Kindende`
        self.sitzungen.retain(|s| !ist_weg(s));
    }

    /// DI6: the core gave an error and is spent. Builds it again from the state of the carrier (lines, `stand`, modes and
    /// cursor from the same moment) and every viewer gets a full picture, as if it had subscribed anew. The effects of the
    /// failed step are lost. Only this core is built again (DI12); the room core has no carrier and gets the start without
    /// sessions.
    fn kern_neu(&mut self, idx: usize) {
        if self.neubau_tiefe >= 4 {
            self.fatal = true;
            return;
        }
        let Some(sitz) = self.sitzungen.get(idx) else {
            return;
        };
        let anfang = if sitz.ist_raum() {
            anfang_raum(&self.cfg.anfang)
        } else {
            let Some(stand) = sitz.traegerstand() else {
                return;
            };
            anfang_fuer(&self.cfg.anfang, sitz.eintrag.as_ref(), &stand)
        };
        let Ok(kern) = zustandskern::Sitzungskern::neu_mit(&anfang, self.kern_grenze) else {
            self.fatal = true;
            return;
        };
        let (sid, kind_ende) = {
            let Some(sitz) = self.sitzungen.get_mut(idx) else {
                return;
            };
            sitz.kern = kern;
            sitz.kernbau += 1;
            (sitz.sid.clone(), sitz.kind_ende)
        };
        self.neubau_tiefe += 1;
        let t = self.jetzt();
        if let (Some(code), Some(sid)) = (kind_ende, &sid) {
            let ev = json!({"t": t, "art": "Kindende", "sitzung": sid, "code": code});
            self.ereignis(idx, ev, None);
        }
        let nummern: Vec<u64> = self.betrachter.keys().copied().collect();
        for nr in nummern {
            let Some(b) = self.betrachter.get(&nr) else {
                continue;
            };
            if b.schliessen {
                continue;
            }
            let abo = sid.as_ref().and_then(|sid| b.abos.get(sid).copied());
            let ev = self.verbinden_ereignis(t, nr);
            self.ereignis(idx, ev, None);
            if let (Some((spalten, zeilen)), Some(sid)) = (abo, &sid) {
                let name = format!("b{nr}");
                let ev = json!({"t": t, "art": "Abo", "betrachter": name, "sitzung": sid, "an": true,
                               "spalten": spalten, "zeilen": zeilen});
                self.ereignis(idx, ev, None);
            }
        }
        self.flush_alle();
        self.neubau_tiefe -= 1;
    }

    /// The event `Verbinden` of the viewer `nr`: the person and room of the start file are the only identity (DI4). The view is the
    /// one of the start file, for a connection of the local way `fenster` (DI-L11 point 2).
    fn verbinden_ereignis(&self, t: i64, nr: u64) -> Value {
        let lokal = self.betrachter.get(&nr).is_some_and(|b| b.wer.is_some());
        let ansicht = if lokal {
            "fenster"
        } else {
            self.cfg.ansicht.as_str()
        };
        json!({"t": t, "art": "Verbinden", "betrachter": format!("b{nr}"), "person": self.cfg.person,
               "raum": self.cfg.raum, "ansicht": ansicht})
    }

    // ---------------------------------------------------------------------------------------------- viewers (DI4)

    fn annehmen(&mut self) {
        for _ in 0..ANNAHMEN_JE_RUNDE {
            let Some(hoerer) = &self.hoerer else {
                return;
            };
            let strom = match annahme(hoerer.accept().map(|(strom, _)| strom)) {
                Annahme::Neu(strom) => strom,
                Annahme::Nochmal => continue,
                Annahme::Keine => return,
            };
            // on some systems an accepted socket does not take the mode of the listener: the loop wants it not to block
            if strom.set_nonblocking(true).is_err() {
                continue;
            }
            self.betrachter_aufnehmen(strom, None);
        }
    }

    /// A connection of the local way (DI-L11): its peer is measured and checked, `wer` is fixed. From here on it is a viewer like a
    /// connection of `dienst.sock`, with the next number of the same count.
    fn lokal_aufnehmen(&mut self, neu: Neu) {
        if self.lokal.is_none() {
            return;
        }
        self.betrachter_aufnehmen(neu.strom, Some(neu.wer));
    }

    /// A new viewer `b<n>` on the non-blocking stream `strom`; `wer` only for the local way. The cores get `Verbinden`, the viewer
    /// the messages of the connect set.
    fn betrachter_aufnehmen(&mut self, strom: UnixStream, wer: Option<Wer>) {
        self.folge += 1;
        let nr = self.folge;
        if self.bereit.hinzu(&strom, nr).is_err() {
            return;
        }
        let mut b = Betrachter::neu(nr, strom, self.cfg.deflate);
        let weg = if wer.is_some() {
            Weg::Lokal
        } else {
            Weg::Bruecke
        };
        b.wer = wer;
        let art = Verbindungsart {
            lauf: self.cfg.lauf.is_some(),
            weg,
            stelle: self.cfg.lauf.as_ref().is_some_and(|l| l.stelle.is_some()),
        };
        b.art = art;
        self.betrachter.insert(b.nr, b);
        // "Kanal zur Stelle" point 9: once per connection of the local way, the pseudonym of the measured account
        let kennung = self
            .betrachter
            .get(&nr)
            .and_then(|b| b.wer.as_ref())
            .and_then(|w| crate::stelle::konto_aus(&w.json()));
        if let (Some(kennung), Some(f)) = (kennung, &self.stelle) {
            let _ = f.auftrag(crate::stelle::Auftrag::Pseudonym { nr, kennung });
        }
        // DI-E5 point 2: the list of the events of this connection is its first frame, before the cores get `Verbinden`; it is no
        // message of a core, so no report `Socket` (no core knows the viewer yet)
        self.senden(nr, json_rahmen(A_NACHRICHT, &weiche::ereignisliste(art)));
        let t = self.jetzt();
        let e = self.verbinden_ereignis(t, nr);
        self.an_alle_kerne(&e);
        // Nachtrag "Seite Aufsicht": the state of protection and the deadlines, before the last message of the connect set
        self.schutzstand_senden(Some(nr));
        self.fristen_senden(Some(nr));
        // Nachtrag "Kostenwache": the budget warnings, only to an admin
        self.budget_senden(Some(nr));
        // the last message of the connect set (DI12 point 10)
        self.startwahl_senden(Some(nr), false);
    }

    /// The sockets of the reports of `lauf` (section 18): accepts the one connection and reads what came, without blocking.
    fn meldungen_abfragen(&mut self) {
        let mut gestartet = false;
        for s in &mut self.sitzungen {
            if let Some(m) = s.meldung.as_mut() {
                m.abfragen();
                gestartet |= m.laeuft() && self.schutz.noch_nicht_gestartet(s.sid.as_deref());
            }
        }
        if gestartet {
            self.schutz_gestartet();
        }
        // Nachtrag "Modellwahl beim Start", point 2: `frei <sitzung>` to the orchestrator once its worker sent `laeuft`
        self.startantworten_laeuft();
        self.anforderungen_abholen();
    }

    /// The report channels of the gate (section 22): per session the connections that wait, without blocking, counted with the clock of
    /// the service (DI7). Nothing here touches a core, a viewer, the list or the decision point.
    fn gate_abfragen(&mut self) {
        if !self.sitzungen.iter().any(|s| s.gate.is_some()) {
            return;
        }
        let t = self.jetzt();
        for s in &mut self.sitzungen {
            if let Some(g) = s.gate.as_mut() {
                g.abfragen(t);
            }
        }
    }

    /// Takes the output of every child: what is there now, in several pieces if need be, at most [`KIND_LESEN_MAX`] per child and
    /// turn. The turn of a child ends when a read brought neither data nor an event ([`lesen_endet`]); a piece of data without an
    /// event goes on (the rest comes with the next turn).
    fn kinder_lesen(&mut self) {
        // Windows (section 21a point 5): once the starter of a session has ended, its clean-up job ends what is left at its console
        #[cfg(windows)]
        crate::sys::jobs_nach_starterende(&mut self.sitzungen);
        for k in 0..self.sitzungen.len() {
            for _ in 0..KIND_LESEN_MAX {
                let Some(kind) = self.sitzungen.get_mut(k).and_then(|s| s.kind.as_mut()) else {
                    break;
                };
                let ereignisse = kind.lies(Duration::ZERO);
                // the record of the test build (contract section 21c)
                #[cfg(all(windows, feature = "pruefbau"))]
                crate::sys::mitschrift_ereignisse(k, &ereignisse);
                // a piece of output without an event (the bytes of an unfinished sequence, such as a long clipboard write) is no reason
                // to stop: the next pieces are there already, and a stop would cost the beat of the loop for every piece
                if lesen_endet(ereignisse.is_empty(), kind.daten_gelesen()) {
                    break;
                }
                for x in &ereignisse {
                    self.traeger_ereignis(k, x);
                }
                self.flush_alle();
            }
        }
    }

    fn eingang_verarbeiten(&mut self, nr: u64) {
        loop {
            let Some(b) = self.betrachter.get_mut(&nr) else {
                return;
            };
            if b.schliessen {
                return;
            }
            match b.eingang.naechster() {
                Ok(Some((art, nutzlast))) => self.rahmen_verarbeiten(nr, art, &nutzlast),
                Ok(None) => return,
                Err(f) => {
                    self.fehler(nr, f.code());
                    return;
                }
            }
        }
    }

    /// The end of a connection: the core gets `Trennen` (at most once, DI4); the auszug ends with the connection.
    fn getrennt(&mut self, nr: u64) {
        let Some(b) = self.betrachter.remove(&nr) else {
            return;
        };
        self.bereit.weg(nr);
        let (name, gemeldet) = (b.name.clone(), b.trennen_gemeldet);
        b.schliessen_strom();
        drop(b);
        if !gemeldet {
            self.trennen_melden(&name);
        }
    }

    /// DI12 point 4 (P25, Projektentscheid, 23.11.2026): the raster number of a new session `s-<n>`. A number is free when its session has ended and
    /// no viewer subscribes it; it is taken only when a new session needs one: first a number never handed out in this run, then the
    /// free one whose session ended longest ago. The session that gave it shows `nr: null` from then on, and every connection forgets
    /// the number (RA R13), so the first frame of the new session is a full picture. A subscribed number is never taken.
    pub(crate) fn rahmen_waehlen(&self, n: usize, max: usize) -> Option<u8> {
        let mut frei: Vec<(u64, u8)> = self
            .sitzungen
            .iter()
            .filter(|s| s.eintrag.is_some())
            .filter_map(|s| {
                let (sid, nr, ende) = (s.sid.as_ref()?, s.nr?, s.beendet_als?);
                let abonniert = self.betrachter.values().any(|b| b.abos.contains_key(sid));
                (!abonniert).then_some((ende, nr))
            })
            .collect();
        // DI-L3 point 5: the number of a deleted session is free in the same way
        frei.extend_from_slice(&self.frei_geloescht);
        rahmennummer(n, max, &self.vergeben, &frei)
    }

    /// Takes the number chosen by [`Self::rahmen_waehlen`]: the session that held it loses it, every connection forgets it.
    fn rahmen_nehmen(&mut self, nummer: u8) {
        for s in &mut self.sitzungen {
            if s.eintrag.is_some() && s.nr == Some(nummer) {
                s.nr = None;
            }
        }
        for b in self.betrachter.values_mut() {
            b.raster.vergessen(nummer);
        }
        self.vergeben[usize::from(nummer)] = true;
        self.frei_geloescht.retain(|&(_, n)| n != nummer);
    }

    fn trennen_melden(&mut self, name: &str) {
        let t = self.jetzt();
        self.an_alle_kerne(&json!({"t": t, "art": "Trennen", "betrachter": name}));
    }

    /// A protocol error (DI3): the viewer is gone for the core at once; one frame `Fehler` goes behind the frames that wait, then
    /// the connection ends. Nothing more is read from it. Other viewers and the core stay as they are.
    pub(crate) fn fehler(&mut self, nr: u64, code: &str) {
        let Some(b) = self.betrachter.get_mut(&nr) else {
            return;
        };
        if b.schliessen {
            return;
        }
        b.eingang.leeren();
        b.stumm = false;
        b.schliessen = true;
        let melden = !b.trennen_gemeldet;
        b.trennen_gemeldet = true;
        let name = b.name.clone();
        if melden {
            self.trennen_melden(&name);
        }
        self.senden(nr, json_rahmen(A_FEHLER, &json!({"fehler": code})));
    }

    // ---------------------------------------------------------------------------------------------- queue (DI5)

    /// A message of the core `k` for a viewer: a raster frame (with the number of the session) or a JSON frame; then the report
    /// `Socket`. Messages that belong to no core (`k` is `None`) are JSON frames.
    pub(crate) fn nachricht_an(&mut self, nr: u64, nachricht: &Value, k: Option<usize>) {
        let art = nachricht.get("art").and_then(Value::as_str);
        if let (Some(k), Some("Abzug" | "Rasteraenderung")) = (k, art) {
            // a session without a raster number sends no frame (DI12 point 4, P25): its number belongs to another session now
            let Some(sitzungsnr) = self.sitzungen.get(k).map_or(Some(0), |s| s.nr) else {
                return;
            };
            let Some(b) = self.betrachter.get_mut(&nr) else {
                return;
            };
            match b.raster.nimm(sitzungsnr, nachricht) {
                Ok(Some(bytes)) => self.senden(nr, rahmen(A_RASTER, &bytes)),
                Ok(None) => {}
                Err(f) => {
                    self.fehler(nr, &format!("raster_{}", f.code()));
                    return;
                }
            }
        } else {
            self.senden(nr, json_rahmen(A_NACHRICHT, nachricht));
        }
        self.melden(nr);
    }

    /// Puts a frame in the queue, tries to write, and ends the connection if the queue passed the bound (DI5).
    fn senden(&mut self, nr: u64, daten: Vec<u8>) {
        let Some(b) = self.betrachter.get_mut(&nr) else {
            return;
        };
        b.einreihen(daten);
        self.schreiben(nr);
        if self
            .betrachter
            .get(&nr)
            .is_some_and(|b| b.laenge > self.cfg.warteschlange_max)
        {
            self.abtrennen(nr);
        }
    }

    /// Writes what the socket takes; the rest stays at the front of the queue in order (DI5). The service never blocks here.
    fn schreiben(&mut self, nr: u64) {
        let Some(b) = self.betrachter.get_mut(&nr) else {
            return;
        };
        if !b.schreiben() || (b.schliessen && b.schlange.is_empty()) {
            self.getrennt(nr);
        }
    }

    /// The hard bound (DI5): the queue is dropped, the core gets `Trennen`, the socket is closed (no frame `Fehler`: the queue
    /// is full and is not written any more) and one line goes to the log (stderr). The line holds the name of the viewer, the
    /// reason and two numbers; no byte of a line, title, clipboard, input or of the start file.
    fn abtrennen(&mut self, nr: u64) {
        let Some(b) = self.betrachter.get_mut(&nr) else {
            return;
        };
        let _ = writeln!(
            std::io::stderr(),
            "wb-dienst: betrachter {} getrennt: rueckstau_gerissen (ausstehend {} Byte, Grenze {} Byte)",
            b.name,
            b.laenge,
            self.cfg.warteschlange_max
        );
        b.verwerfen();
        self.getrennt(nr);
    }

    /// The report `Socket` (DI5): it waits in `arbeit` until the step is done, so that the order of the core stays. The queue
    /// belongs to the viewer, so every core gets the same number (DI12 point 2).
    fn melden(&mut self, nr: u64) {
        let t = self.jetzt();
        let Some(b) = self.betrachter.get(&nr) else {
            return;
        };
        if b.schliessen {
            return;
        }
        let e = json!({"t": t, "art": "Socket", "betrachter": b.name, "ausstehend": b.laenge});
        for k in 0..self.sitzungen.len() {
            self.arbeit.push_back((e.clone(), None, k));
        }
    }

    /// Writes the queues; a queue that got shorter is reported. Then the reports are carried out.
    fn flush_alle(&mut self) {
        let nummern: Vec<u64> = self.betrachter.keys().copied().collect();
        for nr in nummern {
            let Some(vorher) = self.betrachter.get(&nr).map(|b| b.laenge) else {
                continue;
            };
            self.schreiben(nr);
            if self
                .betrachter
                .get(&nr)
                .is_some_and(|b| kuerzer(vorher, b.laenge))
            {
                self.melden(nr);
            }
        }
        self.arbeit_abarbeiten();
    }

    // ---------------------------------------------------------------------------------------------- frames (DI3, DI9)

    /// The index of the session with this identifier; the room core has none.
    pub(crate) fn finde(&self, sid: &str) -> Option<usize> {
        self.sitzungen
            .iter()
            .position(|s| s.sid.as_deref() == Some(sid))
    }

    fn rahmen_verarbeiten(&mut self, nr: u64, art: u8, nutzlast: &[u8]) {
        match art {
            A_EREIGNIS => self.ereignis_rahmen(nr, nutzlast),
            A_UHR | A_STUMM | A_ZUSTAND | A_KERNFEHLER => {
                if self.cfg.pruefmodus {
                    self.pruef_rahmen(nr, art, nutzlast);
                } else {
                    self.fehler(nr, weiche::NICHT_ERLAUBT);
                }
            }
            // Nachtrag 08.12.2026, DI-R7 point 2: the inbox, in the test mode with `lauf` only
            A_EINGANG => {
                if !self.cfg.pruefmodus || self.cfg.lauf.is_none() {
                    return self.fehler(nr, weiche::NICHT_ERLAUBT);
                }
                if let Some(wert) = self.json_nutzlast(nr, nutzlast) {
                    self.eingang_rahmen(nr, &wert);
                    self.flush_alle();
                }
            }
            _ => self.fehler(nr, "art_unbekannt"),
        }
    }

    /// The payload of a frame as a JSON value; `None` after the error `json_ungueltig`.
    fn json_nutzlast(&mut self, nr: u64, nutzlast: &[u8]) -> Option<Value> {
        let wert = std::str::from_utf8(nutzlast)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(t).ok());
        if wert.is_none() {
            self.fehler(nr, "json_ungueltig");
        }
        wert
    }

    /// The payload of a frame `Ereignis` as a JSON value; `None` after the error `json_ungueltig`. The event `Starten` may be one level
    /// deeper than other payloads (see [`ereignis_lesen`]).
    fn ereignis_nutzlast(&mut self, nr: u64, nutzlast: &[u8]) -> Option<Value> {
        let wert = ereignis_lesen(nutzlast);
        if wert.is_none() {
            self.fehler(nr, "json_ungueltig");
        }
        wert
    }

    /// A frame `Ereignis` (DI3): checks in the order of the contract, then gives the event to the core with `betrachter` and `t`.
    /// With `lauf` the events `Starten`, `Beenden`, `Umbenennen`, `Fortsetzen`, `Wiederbeleben` and `Loeschen` are the service's own
    /// (Nachtrag 26.11.2026, DI-L3) and the others go to the core of their session.
    #[allow(clippy::too_many_lines)] // the checks of DI3 and the switch of DI-E5 in the order of the contract
    fn ereignis_rahmen(&mut self, nr: u64, nutzlast: &[u8]) {
        let Some(wert) = self.ereignis_nutzlast(nr, nutzlast) else {
            return;
        };
        let Some(objekt) = wert.as_object() else {
            return self.fehler(nr, "ereignis_ungueltig");
        };
        let Some(art) = objekt.get("art").and_then(Value::as_str) else {
            return self.fehler(nr, "ereignis_ungueltig");
        };
        let Some(verbindung) = self.betrachter.get(&nr).map(|b| b.art) else {
            return;
        };
        // DI-E5 point 4: the first step of the switch is the check of the kind of DI3, its fixed refusals come right after
        // `feld_verboten`
        let urteil = weiche::weiche(art, verbindung);
        if let Urteil::Fehler(code) = urteil {
            return self.fehler(nr, code);
        }
        if VERBOTEN.iter().any(|k| objekt.contains_key(*k)) {
            return self.fehler(nr, "feld_verboten");
        }
        if let Urteil::Ablehnung(grund) = urteil {
            return self.ablehnen(nr, &json!({"grund": grund}));
        }
        let lauf = self.cfg.lauf.is_some();
        let eigene = lauf && weiche::im_lauf(art);
        let art = art.to_owned();
        if arbeitsordner::ist_eigen(&art) {
            self.arbeitsordner_ereignis(nr, objekt);
            self.flush_alle();
            return;
        }
        if lauf && art == "Starten" {
            self.starten(nr, objekt);
            self.flush_alle();
            return;
        }
        // "L4 und L10 im Dienst" point 1: in a run the service takes it, not a core
        if lauf && art == "EinstellungSetzen" {
            self.einstellung_setzen(nr, objekt);
            self.flush_alle();
            return;
        }
        if eigene {
            match art.as_str() {
                "Beenden" => self.beenden_ereignis(nr, objekt),
                "Umbenennen" => self.umbenennen(nr, objekt),
                "Fortsetzen" => self.fortsetzen(nr, objekt, false),
                "Wiederbeleben" => self.fortsetzen(nr, objekt, true),
                // Nachtrag 08.12.2026 (`ruhe.rs`)
                "Pausieren" | "Abschalten" | "Wecken" => self.ruhe_ereignis(nr, &art, objekt),
                _ => self.loeschen(nr, objekt),
            }
            self.flush_alle();
            return;
        }
        if art == "Freigabe" || art == "Abnahme" {
            self.an_die_stelle(&art, nr, objekt);
            self.flush_alle();
            return;
        }
        let Some(name) = self.betrachter.get(&nr).map(|b| b.name.clone()) else {
            return;
        };
        let mut e = wert.clone();
        e["t"] = json!(self.jetzt());
        e["betrachter"] = json!(name);
        // A size with fewer than the smallest number of columns is refused here, before the core sees it (decision of 20.11.2026).
        let spalten = ganz(e.get("spalten"));
        if matches!(art.as_str(), "Abo" | "Groesse")
            && spalten.is_some_and(|s| s < i64::try_from(KLEINSTE_SPALTEN).unwrap_or(2))
        {
            self.ablehnen(nr, &json!({"grund": "groesse_ungueltig"}));
            return;
        }
        let k = if lauf {
            match e
                .get("sitzung")
                .and_then(Value::as_str)
                .and_then(|s| self.finde(s))
            {
                Some(k) => k,
                None => return self.ablehnen(nr, &json!({"grund": "sitzung_unbekannt"})),
            }
        } else {
            // the single mode has one core, at index 0
            0
        };
        // DI12 point 4 (P25): a session whose raster number went to a later session cannot be watched live any more
        if lauf
            && art == "Abo"
            && e.get("an") != Some(&Value::Bool(false))
            && self.sitzungen.get(k).is_some_and(|s| s.nr.is_none())
        {
            return self.ablehnen(nr, &json!({"grund": "sitzung_ohne_nummer"}));
        }
        let sid = self.sitzungen.get(k).and_then(|s| s.sid.clone());
        if let Ok(w) = self.schritt(k, e.clone()) {
            if w.ablehnungen.is_empty()
                && let (Some(b), Some(sid)) = (self.betrachter.get_mut(&nr), &sid)
            {
                abo_nachfuehren(&mut b.abos, sid, &art, &e);
            }
            self.wirkungen(k, w, Some(nr));
        } else {
            self.kern_neu(k);
        }
        self.flush_alle();
    }

    // ---------------------------------------------------------------------------------------------- working folder (L9)

    /// `OrdnerLesen` and `InhaltSuchen` (contract, "Nachtrag 26.11.2026: Ordner lesen und durchsuchen (L9)"): the answer goes to the
    /// sender alone, as a message `Ordnerinhalt` or `Suchtreffer` or as an `Ablehnung` with a fixed reason. The core sees neither.
    fn arbeitsordner_ereignis(&mut self, nr: u64, ereignis: &Map<String, Value>) {
        match self.arbeitsordner_antwort(nr, ereignis) {
            Ok(mut antwort) => {
                antwort["t"] = json!(self.jetzt());
                self.nachricht_an(nr, &antwort, None);
            }
            Err(grund) => self.ablehnen(nr, &json!({"grund": grund})),
        }
    }

    /// The order of the checks: the form, the session, its room, then the text, the class and the file system (`arbeitsordner.rs`).
    fn arbeitsordner_antwort(
        &mut self,
        nr: u64,
        ereignis: &Map<String, Value>,
    ) -> Result<Value, &'static str> {
        let anfrage = arbeitsordner::form(ereignis)?;
        let k = self
            .finde(anfrage.sitzung())
            .ok_or(arbeitsordner::SITZUNG_UNBEKANNT)?;
        if !self.im_raum(nr, k) {
            return Err(arbeitsordner::FREMDER_KUNDENRAUM);
        }
        let wurzel = self.sitzungen.get(k).and_then(|s| s.arbeitsordner.clone());
        // the clock of the service (DI7): in test mode it stands still, so the limit of the run time never ends a search there
        let pruefmodus = self.cfg.pruefmodus;
        let beginn = self.start;
        let mut uhr = move || {
            if pruefmodus {
                0
            } else {
                u64::try_from(beginn.elapsed().as_millis()).unwrap_or(u64::MAX)
            }
        };
        arbeitsordner::beantworten(
            &anfrage,
            wurzel.as_deref(),
            &arbeitsordner::GRENZEN,
            &mut uhr,
        )
    }

    /// Whether the viewer `nr` is in the customer room of the session `k`, as its core knows both (the core refuses `Abo` with
    /// `fremder_kundenraum` by the same comparison). A viewer or a session the core does not name is not in the room.
    fn im_raum(&self, nr: u64, k: usize) -> bool {
        let (Some(b), Some(s)) = (self.betrachter.get(&nr), self.sitzungen.get(k)) else {
            return false;
        };
        let zustand = s.kern.zustand();
        let raum = zustand
            .get("betrachter")
            .and_then(|x| x.get(&b.name))
            .and_then(|x| x.get("raum"))
            .and_then(Value::as_str);
        let kundenraum = zustand
            .get("sitzungen")
            .and_then(Value::as_array)
            .and_then(|l| {
                l.iter()
                    .find(|x| x.get("id").and_then(Value::as_str) == s.sid.as_deref())
            })
            .and_then(|x| x.get("kundenraum"))
            .and_then(Value::as_str);
        raum.is_some() && raum == kundenraum
    }

    // ---------------------------------------------------------------------------------------------- Freigabe (DI-L6, Kanal zur Stelle)

    /// `Freigabe` of a viewer (addendum points 10 and 11). The switch of `ereignis_rahmen` (`weiche::weiche`, DI-E5 point 4) lets
    /// only a `Freigabe` of the local way with `lauf.stelle` come here; `freigabe_nur_lokal` and `stelle_nicht_erreichbar` before
    /// it are the switch's. Here: the fields that would name or prove who decides (`feld_verboten`, an error as for `t` and
    /// `betrachter`), then the checks, then `mcp.entscheiden` on the thread of the channel. Every refusal goes to the sender only;
    /// the core never sees a `Freigabe` of the view.
    fn freigabe_ereignis(&mut self, nr: u64, e: &Map<String, Value>) {
        if crate::stelle::VERBOTEN.iter().any(|k| e.contains_key(*k)) {
            return self.fehler(nr, "feld_verboten");
        }
        if let Err(grund) = self.freigabe_lokal(nr, e) {
            self.ablehnen(nr, &grund);
        }
    }

    /// The measured account of viewer `nr` (`uid-<uid>` or `sid-<SID>`): only the account of the local way (DI-L11 point 2), never
    /// a field of the event or of the start file. A viewer of `dienst.sock` has none.
    fn konto_von(&self, nr: u64) -> Option<String> {
        let wer = self.betrachter.get(&nr)?.wer.as_ref()?;
        crate::stelle::konto_aus(&wer.json())
    }

    /// A release of the local way with `lauf.stelle`: DI-L6 point 4 (form, count, request, room, state); then the measured account
    /// and the key; then the proof of the service and `mcp.entscheiden` with `anfrage`, `entscheidung` and `nachweis` (the reason
    /// stays here).
    fn freigabe_lokal(&mut self, nr: u64, e: &Map<String, Value>) -> Result<(), Value> {
        use crate::stelle::{Auftrag, Fehlschlag, KONTO_OHNE_PERSON, NICHT_ERREICHBAR, ablehnung};
        let grund = |g: &str| json!({"grund": g});
        let f = crate::stelle::freigabe_form(e).map_err(grund)?;
        let offen = self.stelle_stand.anfragen.get(&f.anfrage).cloned();
        let k = offen.as_ref().and_then(|o| self.finde(&o.sitzung));
        let zustand = k.and_then(|k| {
            let z = self.sitzungen.get(k)?.kern.zustand();
            z.get("anfragen")?
                .get(&f.anfrage)?
                .as_str()
                .map(str::to_owned)
        });
        crate::stelle::freigabe_lage(
            k.is_some(),
            k.is_some_and(|k| self.im_raum(nr, k)),
            zustand.as_deref(),
            self.stelle_stand.wartend.contains_key(&f.anfrage),
        )
        .map_err(grund)?;
        // the file of the identity service as it is now, for the role `freigabe` below (`regelebenen` 15.23.4 rules 1 and 8)
        self.identitaet_auffrischen();
        let (Some(offen), Some(faden)) = (offen, &self.stelle) else {
            return Err(ablehnung(&Fehlschlag::Dienst(NICHT_ERREICHBAR)));
        };
        let konto = self.konto_von(nr).ok_or_else(|| grund(KONTO_OHNE_PERSON))?;
        // `regelebenen` 15.23.4 rule 8 (Nachtrag 18.12.2026): with the option `freigaberolle` only the role `freigabe` releases
        self.ebenen
            .freigabe_pruefen(&konto, crate::stelle::wanduhr_ms())
            .map_err(grund)?;
        // `"konten": "eigenes"` (Nachtrag 19.12.2026): the own account, and its pseudonym from the decision point
        let eigenes_konto = crate::arbeitskopie::eigenes_konto()
            .and_then(|k| crate::firmenvorgabe::kennung_von(&k));
        let ort = self.cfg.lauf.as_ref().and_then(|l| l.stelle.as_ref());
        let ort_nachweis = crate::stelle::nachweis_fuer(
            faden.nachweis.as_ref(),
            &konto,
            eigenes_konto.as_deref(),
            || crate::stelle::pseudonym(ort?, &konto),
        );
        let nachweis =
            crate::stelle::nachweis_bilden(ort_nachweis.as_ref(), &konto, &offen, f.entscheidung)
                .map_err(grund)?;
        let auftrag = Auftrag::Entscheiden {
            nr,
            anfrage: f.anfrage.clone(),
            entscheidung: f.entscheidung.to_owned(),
            nachweis,
        };
        if !faden.auftrag(auftrag) {
            return Err(ablehnung(&Fehlschlag::Dienst(NICHT_ERREICHBAR)));
        }
        self.stelle_stand
            .wartend
            .insert(f.anfrage, (nr, f.begruendung));
        Ok(())
    }

    /// The answer of the point to a release: a decision gives the core `AnfrageStand` with the reason of the event (DI-L6 point
    /// 5), a failure the rejection to the sender. An answer without a waiting release is dropped.
    fn stelle_entschieden(
        &mut self,
        nr: u64,
        anfrage: &str,
        ergebnis: Result<crate::stelle::Entschieden, crate::stelle::Fehlschlag>,
    ) {
        let Some((_, begruendung)) = self.stelle_stand.wartend.remove(anfrage) else {
            return;
        };
        let ent = match ergebnis {
            Err(f) => return self.ablehnen(nr, &crate::stelle::ablehnung(&f)),
            Ok(ent) => ent,
        };
        let zustand = match ent {
            crate::stelle::Entschieden::Erteilt => "erteilt",
            crate::stelle::Entschieden::Abgelehnt => "abgelehnt",
        };
        let k = self
            .stelle_stand
            .anfragen
            .get(anfrage)
            .and_then(|o| self.finde(&o.sitzung));
        if let Some(k) = k {
            // the reason only when there is one: the core takes `begruendung` only as a text (R-L6 point 2)
            let mut e = json!({"t": self.jetzt(), "art": "AnfrageStand", "id": anfrage, "zustand": zustand});
            if let Some(b) = begruendung {
                e["begruendung"] = json!(b);
            }
            self.ereignis(k, e, Some(nr));
        }
    }

    /// The answers of the channel; open requests the cores do not know yet become `Anfrage` (DI-L6 point 3). Then `mcp.offene`
    /// again once a second while a viewer is connected.
    fn stelle_runde(&mut self) {
        use crate::stelle::{Auftrag, Rueckmeldung};
        let rueck = self
            .stelle
            .as_ref()
            .map(crate::stelle::Faden::abholen)
            .unwrap_or_default();
        for r in rueck {
            match r {
                Rueckmeldung::Entschieden {
                    nr,
                    anfrage,
                    ergebnis,
                } => self.stelle_entschieden(nr, &anfrage, ergebnis),
                Rueckmeldung::Offene(Ok(liste)) => {
                    let wand = crate::stelle::wanduhr_ms();
                    for o in liste {
                        if self.stelle_stand.anfragen.contains_key(&o.anfrage) {
                            continue;
                        }
                        let Some(k) = self.finde(&o.sitzung) else {
                            continue;
                        };
                        let jetzt = self.jetzt();
                        let frist =
                            jetzt.saturating_add(o.frist_bis_ms.saturating_sub(wand).max(0));
                        let e = json!({"t": jetzt, "art": "Anfrage", "id": o.anfrage, "sitzung": o.sitzung,
                                       "werkzeug": o.werkzeug, "vorschau": o.vorschau, "frist": frist});
                        self.stelle_stand.anfragen.insert(o.anfrage.clone(), o);
                        self.ereignis(k, e, None);
                    }
                }
                // a failed fetch makes no new request; the known ones stay as the cores know them
                Rueckmeldung::Offene(Err(_)) => {}
                Rueckmeldung::Pseudonym { nr, pseudonym } => {
                    self.pseudonym_mit_budget(nr, pseudonym);
                }
                Rueckmeldung::Angefordert {
                    fuer,
                    anforderung,
                    ergebnis,
                } => self.stelle_angefordert(&fuer, &anforderung, ergebnis),
                Rueckmeldung::Gestartet { sitzung, ergebnis } => {
                    self.stelle_gestartet(&sitzung, ergebnis);
                }
                Rueckmeldung::Abgenommen {
                    inhalt,
                    pfad,
                    ergebnis,
                } => self.abgenommen(&inhalt, &pfad, ergebnis),
            }
        }
        let faellig = self
            .stelle_stand
            .offene_zuletzt
            .is_none_or(|t| t.elapsed() >= crate::stelle::OFFENE_TAKT);
        if let Some(faden) = &self.stelle
            && !self.betrachter.is_empty()
            && faellig
            && faden.auftrag(Auftrag::Offene)
        {
            self.stelle_stand.offene_zuletzt = Some(Instant::now());
        }
    }

    // ---------------------------------------------------------------------------------------------- Starten, Beenden (DI12)

    /// The list of the sessions (DI12 point 5): in the order of the start, the session of `kind` first; ended ones stay, at most
    /// `lauf.beendet_max` of them (P26).
    fn liste_nachricht(&mut self) -> Value {
        let sitzungen: Vec<Value> = self
            .sitzungen
            .iter()
            .filter(|s| !s.sid.as_ref().is_some_and(|sid| self.entfernt.contains(sid)))
            // the successor of a waking stays out until its fold (Nachtrag 08.12.2026, DI-R5 point 4)
            .filter(|s| !self.verborgen(s))
            .filter_map(|s| {
                let sid = s.sid.as_ref()?;
                let mut x = json!({"id": sid, "harness": s.meta[0], "modell": s.meta[1], "route": s.meta[2],
                                   "kunde": s.meta[3], "zustand": if s.ist_beendet() { "beendet" } else { "laeuft" },
                                   "nr": s.nr});
                if let Some(code) = s.ende_code() {
                    x["code"] = json!(code);
                }
                if let Some(grund) = &s.grund {
                    x["grund"] = json!(grund);
                }
                // Nachtrag 26.11.2026, DI-L5 point 1
                s.listenfelder(&mut x);
                // A78, Nachtrag 08.12.2026 point 1a: the working folder waits for a human
                self.entwurf.listenfeld(sid, &mut x);
                Some(x)
            })
            .collect();
        json!({"t": self.jetzt(), "art": "Sitzungsliste", "sitzungen": sitzungen})
    }

    /// The list to every viewer that can take it (after a start and after the end of a child).
    pub(crate) fn liste_senden(&mut self) {
        let nummern: Vec<u64> = self.betrachter.keys().copied().collect();
        for nr in nummern {
            if sendbar(self.betrachter.get(&nr)) {
                let liste = self.liste_nachricht();
                self.nachricht_an(nr, &liste, None);
            }
        }
    }

    /// The message `Startwahl` (DI12 point 10): what the page needs for the start form, read from `lauf.einstellungen`. `nur` is
    /// the viewer that just connected; if the content differs from the last one that went out, every viewer gets it. With
    /// `nur_geaendert` nothing goes out when the content is the same. A file that cannot be read gives no message.
    pub(crate) fn startwahl_senden(&mut self, nur: Option<u64>, nur_geaendert: bool) {
        let Some(lauf) = &self.cfg.lauf else {
            return;
        };
        let Some(einst) = einstellungen_laden(&lauf.einstellungen) else {
            return;
        };
        self.startwahl_aus(&einst, nur, nur_geaendert);
    }

    /// With `lauf.modellwahl` and a viewer: at most every [`STARTWAHL_TAKT`] the loop builds `Startwahl` again and sends it when it
    /// changed, so a new list of the holder reaches the page (DI12 point 10, Nachtrag 29.11.2026). It reads two files, the settings and
    /// the list of `copilot`; it never asks a server. It starts the measurements of the open local routes that are due, each in a
    /// thread of its own (Nachtrag 30.11.2026, point 1).
    fn startwahl_pruefen(&mut self) {
        let Some(lauf) = &self.cfg.lauf else {
            return;
        };
        let Some(heim) = lauf.modellwahl_heim.clone() else {
            return;
        };
        if self.betrachter.is_empty() {
            return;
        }
        let jetzt = Instant::now();
        if !startwahl_faellig(self.startwahl_geprueft, jetzt) {
            return;
        }
        self.startwahl_geprueft = Some(jetzt);
        let Some(einst) = einstellungen_laden(&lauf.einstellungen) else {
            return;
        };
        self.namen_messen(&einst, Path::new(&heim), jetzt);
        self.startwahl_aus(&einst, None, true);
    }

    /// Starts each measurement of a pair that is due (`namen::Namen::faellige`) in a thread; its result comes back as
    /// [`Botschaft::Namen`]. A thread that cannot be made ends the measurement without a result.
    fn namen_messen(&mut self, einst: &Einstellungen, heim: &Path, jetzt: Instant) {
        for (paar, ziel, messung) in self.namen.faellige(einst, heim, jetzt) {
            let wecker = self.wecker.clone();
            let p = paar.clone();
            let faden = std::thread::Builder::new()
                .name("namen".to_owned())
                .spawn(move || {
                    // the loop is gone (the end of the service): the result goes nowhere
                    let _ = wecker.senden(Botschaft::Namen(
                        p,
                        Box::new(ziel),
                        Box::new(messung.messen()),
                    ));
                });
            if faden.is_err() {
                self.namen.beendet(&paar, Instant::now());
            }
        }
    }

    /// The result of the measurement of `paar` (Nachtrag 30.11.2026, point 4): it replaces the stored one unless it began earlier,
    /// and `Startwahl` goes out at once when its content changed.
    fn namen_da(
        &mut self,
        paar: crate::namen::Paar,
        ziel: einstellungen::Ziel,
        gemessen: crate::rueckfall::Gemessen,
    ) {
        self.namen.beendet(&paar, Instant::now());
        if self.namen.ersetzen(paar, ziel, gemessen) {
            self.startwahl_senden(None, true);
        }
    }

    /// `Startwahl` from settings that are read already (see `startwahl_senden`).
    fn startwahl_aus(&mut self, einst: &Einstellungen, nur: Option<u64>, nur_geaendert: bool) {
        let heim = self
            .cfg
            .lauf
            .as_ref()
            .and_then(|l| l.modellwahl_heim.as_deref())
            .map(Path::new);
        let (inhalt, fremd) = self.startwahl_mit_lage(einst, heim);
        self.routen_fremd_melden(fremd);
        let gleich = self.startwahl_letzt.as_ref() == Some(&inhalt);
        if nur_geaendert && gleich {
            return;
        }
        let nur = if gleich { nur } else { None };
        self.startwahl_letzt = Some(inhalt.clone());
        let mut nachricht = inhalt;
        nachricht["t"] = json!(self.jetzt());
        nachricht["art"] = json!("Startwahl");
        let nummern: Vec<u64> = self.betrachter.keys().copied().collect();
        for nr in nummern {
            if nur.is_some_and(|n| n != nr) || !sendbar(self.betrachter.get(&nr)) {
                continue;
            }
            self.nachricht_an(nr, &nachricht, None);
        }
    }

    /// The refusal of `Starten`: `grund`, `code` and `text` (DI12 point 3).
    pub(crate) fn start_ablehnen(&mut self, nr: u64, a: &Abgelehnt) {
        self.ablehnen(nr, &a.nutzlast());
    }

    /// Whether a session of the chosen folder `ordner` runs or rests, or a start of it waits for the authority. The key of this lock is
    /// the chosen folder alone, never the name of the agent (that is new for every agent, `git_feld`).
    fn agent_laeuft(&self, ordner: &str) -> bool {
        self.sitzungen
            .iter()
            .any(|s| s.sid.is_some() && !s.ist_beendet() && s.angaben.ordner == ordner)
            || self
                .wartend
                .values()
                .any(|w| arbeitsordner_von(&w.anfrage) == ordner)
    }

    /// Sessions that run: not ended, and the starts that wait for the answer of the authority (stage 2, point 3).
    fn laufende(&self) -> usize {
        self.sitzungen
            .iter()
            .filter(|s| s.sid.is_some() && s.kind_ende.is_none())
            .count()
            + self.wartend.len()
    }

    /// `Starten` (DI12 point 3). The first violation answers and nothing starts. The core never sees the event.
    pub(crate) fn starten(&mut self, nr: u64, ereignis: &Map<String, Value>) {
        let start = match starten_form(ereignis) {
            Ok(s) => s.clone(),
            Err(a) => return self.start_ablehnen(nr, &a),
        };
        // Nachtrag 29.11.2026 (`startkennung.rs`): the same identifier starts once; a repeat gets the same answer
        // Nachtrag "Die Start-Kennung ist Pflicht": without `kennung` nothing starts (`kennung_fehlt`)
        let kennung = match ereignis.get("kennung") {
            None => return self.start_ablehnen(nr, &Abgelehnt::fest("kennung_fehlt")),
            Some(k) if crate::startkennung::form_gut(k) => k.as_str().map(str::to_owned),
            Some(_) => return self.start_ablehnen(nr, &Abgelehnt::fest("start_form")),
        };
        if let Some(k) = &kennung {
            match self.starts.annehmen(k, nr, Instant::now()) {
                StartAnnahme::Neu => {}
                StartAnnahme::Warten => return,
                StartAnnahme::Antwort(a) => return self.ausgang_senden(nr, &a),
                StartAnnahme::Voll => {
                    return self.start_ablehnen(nr, &Abgelehnt::fest("starts_voll"));
                }
            }
        }
        // DI-L1 point 2: the form of `orchestrator` and `rolle` is checked after stages 1 to 13 (in `starten_fuer`)
        let worker = worker_form(ereignis);
        self.starten_fuer(Ziel::Betrachter(nr, kennung), &start, worker, None, None);
    }

    /// The way of `Starten` from DI12 point 3.1 on, for `Starten`, `Fortsetzen` and `Wiederbeleben` (DI-L3 points 2 and 3). `worker`
    /// is the orchestrator and the role (DI-L1); `alt` is the session that `Fortsetzen` or `Wiederbeleben` continues.
    pub(crate) fn starten_mit(
        &mut self,
        nr: u64,
        start: &Value,
        worker: Result<Option<(String, String)>, Abgelehnt>,
        alt: Option<&str>,
    ) {
        self.starten_fuer(Ziel::Betrachter(nr, None), start, worker, alt, None);
    }

    /// [`Self::starten_mit`] for a viewer or for the run of an orchestrator (`ziel`, Nachtrag 28.11.2026, stage 2). With
    /// `lauf.stelle` the start has two steps: after the checks and the folder the service asks the authority `sitzung.starten` with
    /// the bytes of the start file (`zusage`: the promise of `worker.anfordern`), and `lauf` starts only after its answer
    /// ([`Self::stelle_gestartet`]).
    #[allow(clippy::too_many_lines)] // the checks of DI12 point 3 in the order of the contract
    pub(crate) fn starten_fuer(
        &mut self,
        ziel: Ziel,
        start: &Value,
        worker: Result<Option<(String, String)>, Abgelehnt>,
        alt: Option<&str>,
        zusage: Option<&str>,
    ) {
        let Some(lauf) = self.cfg.lauf.clone() else {
            return;
        };
        // SECURITY: the one place of the check of the structure (see `starten.rs`): stages 1 to 13 of the crate `start`, then the settings file
        // (`einstellungen`), then stages 14 to 17; the first violation answers and nothing starts
        let anfrage = match start_form(start) {
            Ok(a) => a,
            Err(a) => return self.ziel_ablehnen(&ziel, &a),
        };
        let worker = match worker {
            Ok(w) => w,
            Err(a) => return self.ziel_ablehnen(&ziel, &a),
        };
        if let Some((orchestrator, _)) = &worker
            && let Err(a) = self.orchestrator_pruefen(orchestrator, &meta_von(&anfrage)[3])
        {
            return self.ziel_ablehnen(&ziel, &a);
        }
        // contract 1, "Modell oder Effort beim Worker nicht waehlbar": a worker always needs a model; a start without one (only copilot
        // may leave it out, then the CLI chooses) is refused right after the checks of DI-L1 point 2 and before the settings
        if worker.is_some() && anfrage.modell_waehlt_cli() {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("worker_ohne_modell"));
        }
        // Nachtrag "Arbeitskopie nach E4" point 6: after an error of the working copy every start is refused until a restart
        if let Some(code) = self.einstellungsdatei {
            return self.ziel_ablehnen(&ziel, &crate::arbeitskopie::ablehnung(code));
        }
        let einst = match self.einstellungen_und_routenlage(&lauf.einstellungen, &anfrage) {
            Ok(e) => e,
            Err(a) => return self.ziel_ablehnen(&ziel, &a),
        };
        let m = crate::messung::Messstart {
            ziel,
            start: start.clone(),
            anfrage,
            einst,
            worker,
            alt: alt.map(str::to_owned),
            zusage: zusage.map(str::to_owned),
        };
        self.starten_ab_rueckfall(m, None);
    }

    /// The way of `Starten` from the fallback on (Nachtrag "Modellwahl beim Start", point 3): a start without the mark of a worker
    /// takes the fallback before the start file is written; the start in that form goes through stages 1 to 18 again, and a refusal
    /// there is the answer. A start whose list is a measurement of a local server waits for it in a thread (Nachtrag "Messung im
    /// eigenen Faden (29.11.2026)"); the loop comes back here with its result (`gemessen`) and goes on in the same order.
    #[allow(clippy::too_many_lines)] // the checks of DI12 point 3 in the order of the contract
    pub(crate) fn starten_ab_rueckfall(
        &mut self,
        m: crate::messung::Messstart,
        gemessen: Option<crate::rueckfall::Gemessen>,
    ) {
        let Some(lauf) = self.cfg.lauf.clone() else {
            return;
        };
        let vorlauf = self.rueckfall(&m.anfrage, &m.start, &m.einst, m.worker.is_some(), gemessen);
        let (anfrage, rueckfall) = match vorlauf {
            crate::rueckfall::Vorlauf::Messen(messung) => return self.messung_starten(m, messung),
            crate::rueckfall::Vorlauf::Fertig(Ok(x)) => x,
            crate::rueckfall::Vorlauf::Fertig(Err(a)) => return self.ziel_ablehnen(&m.ziel, &a),
        };
        let crate::messung::Messstart {
            ziel,
            start,
            einst,
            worker,
            alt,
            zusage,
            ..
        } = m;
        let (start, alt, zusage) = (&start, alt.as_deref(), zusage.as_deref());
        // stage 16a with the entries of `modellklassen` of the person who starts; without one with every list (the narrowest)
        let wer = match &ziel {
            Ziel::Betrachter(nr, _) => self.betrachter.get(nr).and_then(|b| b.pseudonym.clone()),
            Ziel::Meldung(_) => None,
        };
        for eintraege in crate::starten::modellklassen_listen(&self.ebenen.stand, wer.as_deref()) {
            if let Err(a) = crate::starten::start_pruefen_mit(
                &anfrage,
                &einst,
                eintraege.as_deref().map_err(|&()| ()),
            ) {
                return self.ziel_ablehnen(&ziel, &a);
            }
        }
        // Nachtrag 21g: under Windows `lauf.env` names the `SystemRoot` of the system, else every start is refused before its child,
        // its number and its folder
        if !crate::sys::systemroot_gut(&lauf.env) {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("dienst.systemroot"));
        }
        if self.laufende() >= SITZUNGEN_MAX {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("zu_viele_sitzungen"));
        }
        // DI12 point 4 (P25): with every raster number held the start is refused before the identifier loop, so point 15a removes an
        // old target list only for a start that is handed out (whether a raster number is free does not depend on the identifier)
        if self
            // mutants: rueckfall_rahmen
            .rahmen_waehlen(self.naechste + 1, lauf.rahmen_max)
            .is_none()
        {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("nummern_erschoepft"));
        }
        // DI12 points 13 and 15: skip every identifier whose entry under `lauf.sitzungen` or whose target list under `lauf.ziellisten`
        // still exists (`lstat`: any kind, a dead link too); point 15a in `nummer_vergebbar`: the identifiers count from `s-1` again
        // after a restart, so this is where an identifier of an ended session of an earlier run is handed out again
        let mut n = self.naechste + 1;
        loop {
            if n > lauf.nummer_max {
                return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("nummern_erschoepft"));
            }
            match nummer_vergebbar(&lauf, n) {
                Ok(false) => break,
                Ok(true) => n += 1,
                Err(()) => return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("start_ordner")),
            }
        }
        // DI12 point 4 (P25): the raster number is separate from the identifier. Every number held: the start is refused, before
        // anything is made. The number is taken only after the folder, the child and the core exist (see below).
        let Some(nummer) = self.rahmen_waehlen(n, lauf.rahmen_max) else {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("nummern_erschoepft"));
        };
        let kennung = format!("s-{n}");
        // OPEN 62: the field `git` of the start file, only when step 6g of `lauf` runs; the service is its only writer
        let git = match crate::git_feld::feld_bestimmen(
            &self.cfg,
            anfrage.fassung(),
            arbeitsordner_von(&anfrage),
        ) {
            Ok(g) => g,
            Err(a) => return self.ziel_ablehnen(&ziel, &a),
        };
        // a limit of the pilot: one agent per chosen folder at a time (the folder of the agent is the clone of that one agent)
        if git.is_some() && self.agent_laeuft(arbeitsordner_von(&anfrage)) {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest(crate::git_feld::AGENT_LAEUFT));
        }
        // DI-L3 point 2: the start file of a continued session names the old one (`fortsetzung_von`), written by the crate `start`
        let angelegt = ordner_anlegen(
            Path::new(&self.cfg.ordner),
            self.wurzel.as_fd(),
            &kennung,
            &anfrage,
            self.marker.as_ref(),
            alt,
            git.as_ref(),
        );
        let Ok((ordner, datei)) = angelegt else {
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("start_ordner"));
        };
        let w = Wartestart {
            ziel,
            n,
            kennung,
            ordner,
            datei,
            anfrage,
            start: start.clone(),
            worker,
            alt: alt.map(str::to_owned),
            rueckfall,
            git,
        };
        if self.stelle.is_some() {
            return self.stelle_fragen(w, zusage);
        }
        self.start_abschliessen(w, nummer);
    }

    /// The route state of `lauf.routenlage` (Nachtrag "Routenlage (A46, A129)"), read anew at every call; without the key
    /// [`crate::routenlage::Quelle::Ohne`], and `Startwahl` stays as before. With it `Startwahl` is version 3 with status, reason,
    /// zone and choice per route.
    fn routenlage(&self) -> crate::routenlage::Quelle {
        crate::routenlage::Quelle::laden(
            self.cfg.lauf.as_ref().and_then(|l| l.routenlage.as_deref()),
        )
    }

    /// `Startwahl` of the settings, version 3 when `lauf.routenlage` is set (see [`Self::routenlage`]), and the routes of that file
    /// that the settings do not have.
    fn startwahl_mit_lage(
        &self,
        einst: &Einstellungen,
        heim: Option<&Path>,
    ) -> (Value, Vec<String>) {
        let lage = self.routenlage();
        let inhalt = lage.startwahl(startwahl_von(einst, heim, &self.namen));
        (inhalt, lage.fremde(einst))
    }

    /// Reports the routes of `lauf.routenlage` that the settings do not have, one line each, once per change of the list: such an
    /// entry has no effect, and the route it was meant for is blocked. The names have the key form, so a line carries no other text.
    fn routen_fremd_melden(&mut self, fremd: Vec<String>) {
        use std::io::Write;
        if self.routen_fremd == fremd {
            return;
        }
        for route in &fremd {
            let _ = writeln!(
                std::io::stderr(),
                "wb-dienst: routenlage_route_unbekannt: {route}"
            );
        }
        self.routen_fremd = fremd;
    }

    /// DI12 point 3.2 of `Starten`: the settings file (`einst_unlesbar` without one), `Startwahl` when it changed, then the check of
    /// the route state (Nachtrag "Routenlage (A46, A129)"): a blocked route, with zones a route without a zone, and a zone that may
    /// not see the class of the session are refused here, before the fallback, the folder and the child, so nothing goes to a model.
    fn einstellungen_und_routenlage(
        &mut self,
        pfad: &str,
        anfrage: &start::Startanfrage,
    ) -> Result<Einstellungen, Abgelehnt> {
        let einst = einstellungen_laden(pfad).ok_or_else(|| Abgelehnt::fest("einst_unlesbar"))?;
        self.startwahl_aus(&einst, None, true);
        self.routenlage().pruefen(&lauf_von(anfrage), &einst)?;
        Ok(einst)
    }

    /// The check of the route state again, right before a start that waited (for the authority or a measurement) goes on: the file and
    /// the settings are read anew, and a route blocked meanwhile answers with the same code as before the wait. Without
    /// `lauf.routenlage` nothing is read.
    pub(crate) fn routenlage_erneut(&self, anfrage: &start::Startanfrage) -> Result<(), Abgelehnt> {
        let lage = self.routenlage();
        let Some(lauf) = &self.cfg.lauf else {
            return Ok(());
        };
        if lage == crate::routenlage::Quelle::Ohne {
            return Ok(());
        }
        let einst = einstellungen_laden(&lauf.einstellungen)
            .ok_or_else(|| Abgelehnt::fest("einst_unlesbar"))?;
        lage.pruefen(&lauf_von(anfrage), &einst).map(|_| ())
    }

    /// The second half of `Starten` (DI12 point 3): the socket of the report and `lauf`, the core, the entry in the list and
    /// `Gestartet` to the sender (or `frei <kennung>` to the run of the orchestrator).
    // The second half of the start in the order of DI12 point 3, with hub, zone and (macOS) the mark of a refused start
    // (`waechter.rs`).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn start_abschliessen(&mut self, w: Wartestart, nummer: u8) {
        let Some(lauf) = self.cfg.lauf.clone() else {
            return;
        };
        let Wartestart {
            ziel,
            n,
            kennung,
            ordner,
            datei,
            anfrage,
            start,
            worker,
            alt,
            rueckfall,
            git: _,
        } = w;
        let alt = alt.as_deref();
        // A78: the files of the working folder before the agent runs; without a usable state folder no start
        if let Err(a) = self.entwurf_anfang(&kennung, arbeitsordner_von(&anfrage)) {
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), &kennung);
            return self.ziel_ablehnen(&ziel, &a);
        }
        // point 1 of the Nachtrag "Modellwahl beim Start": a start with `orchestrator` (DI-L1, also after a request on the report
        // path) is a worker, and only it gets `--worker`
        let meta = meta_von(&anfrage);
        // Nachtrag "Routenlage (A46, A129)": the zone of the route for the list, read again at the end of the start
        let zone = self.routenlage().zone_anzeige(&meta[2]);
        // Nachtrag 18.12.2026 "MCP-Hub je Sitzung": the hub before the child; a failure starts the session without MCP tools. On every
        // return below before the session joins the list, the hub is dropped, which stops its units and removes its folder.
        #[cfg(unix)]
        let hub = self.hub_starten(&kennung);
        #[cfg(unix)]
        let hub_socket = hub.as_ref().map(crate::mcp_hub::Hub::socket);
        #[cfg(not(unix))]
        let hub_socket: Option<PathBuf> = None;
        let (kind, meldung, gate) = match self.lauf_starten(
            &kennung,
            &ordner,
            &datei,
            worker.is_some(),
            &meta[0],
            hub_socket.as_deref(),
        ) {
            Ok(x) => x,
            Err(a) => return self.ziel_ablehnen(&ziel, &a),
        };
        let eintrag = eintrag_fuer(
            &kennung,
            &meta[2],
            &self.cfg.raum,
            &self.cfg.person,
            lauf.groesse,
        );
        let anfang = anfang_fuer(
            &self.cfg.anfang,
            Some(&eintrag),
            &Traegerstand::anfang(lauf.groesse),
        );
        let Ok(kern) = zustandskern::Sitzungskern::neu_mit(&anfang, self.kern_grenze) else {
            for sid in kinder_verwerfen(vec![kind]) {
                self.waisen.jagen(sid, Instant::now());
            }
            #[cfg(target_os = "macos")]
            crate::waechter::verwerfen(self.wurzel.as_fd(), &kennung);
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), &kennung);
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("programm_nicht_startbar"));
        };
        let mut sitzung = Sitzung::gestartet(
            kennung.clone(),
            nummer,
            kern,
            kind,
            eintrag,
            meta,
            (ordner, Arc::clone(&self.wurzel), meldung),
        );
        sitzung.gate = gate;
        #[cfg(unix)]
        {
            sitzung.hub = hub;
        }
        sitzung.arbeitsordner = Some(PathBuf::from(arbeitsordner_von(&anfrage)));
        angaben_setzen(&mut sitzung, &anfrage, &start, worker);
        sitzung.angaben.zone = zone;
        sitzung.angaben.modellwahl = rueckfall;
        // DI-L3 point 2: the new session names the old one and takes its name; the old one names the new one once it is in the list
        let vorher = alt.and_then(|a| self.finde(a));
        if let (Some(a), Some(v)) = (alt, vorher) {
            sitzung.angaben.fortsetzung_von = Some(a.to_owned());
            sitzung
                .angaben
                .name
                .clone_from(&self.sitzungen[v].angaben.name);
        }
        let Ziel::Betrachter(..) = ziel else {
            // the run of an orchestrator has no viewer: the list goes to everyone, `frei <kennung>` to the run once the worker sent
            // `laeuft` (Nachtrag "Modellwahl beim Start", point 2; the deadline counts from the start of the child)
            if let Ziel::Meldung(orchestrator) = &ziel {
                sitzung.antwort_an =
                    Some((orchestrator.clone(), Instant::now() + self.start_frist()));
            }
            if !self.gestartet_aufnehmen(sitzung, n, nummer) {
                // Windows: the child had no job and is ended (section 21a point 4)
                return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("programm_nicht_startbar"));
            }
            return self.gestartet_melden(&ziel, &kennung);
        };
        if !self.gestartet_aufnehmen(sitzung, n, nummer) {
            // Windows: the child had no job and is ended (section 21a point 4); the refusal goes to the viewer, and the identifier of
            // the start keeps it, so a repeat gets the same refusal
            return self.ziel_ablehnen(&ziel, &Abgelehnt::fest("programm_nicht_startbar"));
        }
        if let Some(v) = vorher {
            self.sitzungen[v].angaben.fortgesetzt_als = Some(kennung.clone());
        }
        self.gestartet_melden(&ziel, &kennung);
    }

    /// The new session is in the list: the cores learn the viewers, the list goes to everyone (with `Agenten` behind it when the
    /// workers changed, DI-L1 point 4), then `Gestartet` to the sender alone (DI12 point 3.7). The run of an orchestrator gets its
    /// answer later, after the first line of the worker (Nachtrag "Modellwahl beim Start", point 2, `anfordern.rs`).
    fn gestartet_melden(&mut self, ziel: &Ziel, kennung: &str) {
        let k = self.sitzungen.len() - 1;
        let t = self.jetzt();
        let nummern: Vec<u64> = self.betrachter.keys().copied().collect();
        for b in &nummern {
            let e = self.verbinden_ereignis(t, *b);
            self.ereignis(k, e, None);
        }
        self.liste_und_agenten();
        match ziel {
            Ziel::Betrachter(nr, start_kennung) => {
                let gestartet = json!({"t": self.jetzt(), "art": "Gestartet", "sitzung": kennung});
                self.nachricht_an(*nr, &gestartet, None);
                if let Some(k) = start_kennung {
                    self.start_ausgang(k, &Ausgang::Gestartet(kennung.to_owned()));
                }
            }
            Ziel::Meldung(_) => {}
        }
    }

    /// DI-L1 point 2: the orchestrator is a running session of `Starten` in the list, no worker itself, with the same customer.
    pub(crate) fn orchestrator_pruefen(
        &self,
        orchestrator: &str,
        kunde: &str,
    ) -> Result<(), Abgelehnt> {
        let o = self
            .finde(orchestrator)
            .and_then(|k| self.sitzungen.get(k))
            .filter(|o| o.eintrag.is_some())
            .ok_or_else(|| Abgelehnt::fest("orchestrator_unbekannt"))?;
        // a resting session is no running orchestrator (Nachtrag 08.12.2026, DI-R6 point 5)
        if o.ist_beendet() || o.ruht() {
            return Err(Abgelehnt::fest("orchestrator_beendet"));
        }
        if o.angaben.orchestrator.is_some() {
            return Err(Abgelehnt::fest("orchestrator_ist_worker"));
        }
        if o.meta[3] != kunde {
            return Err(Abgelehnt::fest("orchestrator_fremder_kunde"));
        }
        Ok(())
    }

    /// The new session of `Starten` takes its identifier `s-<n>` and the raster number `nummer` and joins the list. Under Windows a
    /// child without a job is ended instead, the folder of the session removed, and the start refused (section 21a point 4, fail
    /// closed); then `false`, and the caller sends the refusal.
    fn gestartet_aufnehmen(&mut self, sitzung: Sitzung, n: usize, nummer: u8) -> bool {
        #[cfg(windows)]
        let Some(sitzung) = crate::sys::sitzung_mit_job(self, sitzung) else {
            return false;
        };
        // a start that waits for the authority has taken a later identifier already (stage 2): the counter never goes back
        self.naechste = self.naechste.max(n);
        self.rahmen_nehmen(nummer);
        // Nachtrag "Seite Aufsicht": the session of `Starten` started last; a continuation is no new start
        if sitzung.angaben.fortsetzung_von.is_none() {
            self.schutz.letzter_sid.clone_from(&sitzung.sid);
        }
        self.sitzungen.push(sitzung);
        true
    }

    /// Nachtrag 18.12.2026 "MCP-Hub je Sitzung", points 2 to 4: the hub of the session `kennung`, or `None` (no hub wanted, or a step
    /// failed: then one line `wb-dienst: mcp-hub <kennung> <code>` in the operating log, fail closed). The servers of `mcp` come from
    /// the settings file read anew; an unreadable file has none. The person is the pseudonym of the service's own account.
    #[cfg(unix)]
    fn hub_starten(&self, kennung: &str) -> Option<crate::mcp_hub::Hub> {
        let lauf = self.cfg.lauf.as_ref()?;
        let ort = lauf.mcp_hub.as_ref()?;
        let mcp: Vec<String> = einstellungen_laden(&lauf.einstellungen)
            .map(|e| e.mcp().iter().map(|s| s.name().to_owned()).collect())
            .unwrap_or_default();
        let stelle = lauf
            .stelle
            .as_ref()
            .and_then(|o| match (&o.ordner, &o.erwartet) {
                (Some(d), peerkanal::Erwartet::Unix { uid }) => Some((d.clone(), *uid)),
                _ => None,
            });
        let anlass = crate::mcp_hub::Anlass {
            sitzung: kennung,
            mcp,
            stelle,
        };
        let person = || {
            let konto = crate::arbeitskopie::eigenes_konto()?;
            pseudonym_von(lauf.stelle.as_ref(), &konto)
        };
        let einheit: Arc<dyn crate::mcp_hub::Einheit> = Arc::new(crate::mcp_hub::Systemctl);
        match crate::mcp_hub::starten(Some(ort), &anlass, &person, &einheit) {
            Ok(hub) => hub,
            Err(code) => {
                crate::mcp_hub::protokoll(kennung, code);
                None
            }
        }
    }

    /// The socket of the report (section 18) and the child `lauf` of a session of `Starten`: the socket exists, listening, before the child starts. A path too
    /// long for `sun_path` or a child that cannot start refuses the start; the folder of the session is removed again, with the socket in it.
    /// With `lauf.gate_kanal` the report channel of the gate follows (section 22 point 2, `harness` of the start structure): after
    /// `meldung.sock`, before the child; a failure there does not stop the start, the session runs without it.
    fn lauf_starten(
        &self,
        kennung: &str,
        ordner: &Path,
        datei: &Path,
        worker: bool,
        harness: &str,
        hub: Option<&Path>,
    ) -> Result<(traeger::Kind, Meldeweg, Option<crate::gatekanal::Gatekanal>), Abgelehnt> {
        // macOS (contract `dienst/macos`, "Merkmal-Ordner"): the mark of the run exists before "Lauf starten" starts; without it no start
        #[cfg(target_os = "macos")]
        if crate::waechter::anlegen(self.wurzel.as_fd(), kennung).is_err() {
            crate::waechter::verwerfen(self.wurzel.as_fd(), kennung);
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), kennung);
            return Err(Abgelehnt::fest("start_ordner"));
        }
        let meldung_pfad = ordner.join(SOCKET_NAME);
        let Ok(mut meldung) = Meldeweg::binden(&meldung_pfad) else {
            #[cfg(target_os = "macos")]
            crate::waechter::verwerfen(self.wurzel.as_fd(), kennung);
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), kennung);
            return Err(Abgelehnt::fest("meldung_kanal"));
        };
        // section 22 point 12: under Windows no session gets a channel
        #[cfg(unix)]
        let gate =
            crate::gatekanal::mit_kanal(crate::gatekanal::SYSTEM_WINDOWS, self.cfg.gate_kanal)
                .then(|| {
                    crate::gatekanal::Gatekanal::anlegen(
                        self.wurzel.as_fd(),
                        kennung,
                        ordner,
                        harness,
                    )
                })
                .flatten();
        #[cfg(not(unix))]
        let gate: Option<crate::gatekanal::Gatekanal> = {
            let _ = harness;
            None
        };
        let gate_pfad = ordner.join(crate::gatekanal::SOCKET_NAME);
        let kind = KindStart::von_lauf(
            &self.cfg,
            datei,
            &meldung_pfad,
            worker,
            gate.as_ref().map(|_| gate_pfad.as_path()),
        )
        .map(|ks| hub_anhaengen(ks, hub))
        .ok_or(())
        .and_then(|ks| kind_starten(&ks, self.huelle.as_deref()).map_err(|_| ()));
        let Ok(kind) = kind else {
            #[cfg(target_os = "macos")]
            crate::waechter::verwerfen(self.wurzel.as_fd(), kennung);
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), kennung);
            return Err(Abgelehnt::fest("programm_nicht_startbar"));
        };
        meldung.kind_setzen(kind.pid().unwrap_or(0));
        // stage 2: with `lauf.stelle` a valid request of the run goes to the authority (`anfordern.rs`)
        if self.stelle.is_some() {
            meldung.ueber_stelle_setzen();
        }
        Ok((kind, meldung, gate))
    }

    /// `Beenden` (DI12 point 6): SIGHUP, up to 1 s, SIGKILL; the loop does the waiting. The session stays in the list.
    fn beenden_ereignis(&mut self, nr: u64, ereignis: &Map<String, Value>) {
        let Some(sid) = ereignis
            .get("sitzung")
            .and_then(Value::as_str)
            .filter(|_| ereignis.keys().all(|k| k == "art" || k == "sitzung"))
        else {
            return self.ablehnen(nr, &json!({"grund": "beenden_form"}));
        };
        let Some(k) = self.finde(sid) else {
            return self.ablehnen(nr, &json!({"grund": "sitzung_unbekannt"}));
        };
        // Nachtrag 08.12.2026, DI-R6 point 1
        if self.sitzungen[k].ruht() {
            return self.ruhe_beenden(nr, k);
        }
        if self.sitzungen[k].ist_beendet() {
            return self.ablehnen(nr, &json!({"grund": "sitzung_beendet"}));
        }
        self.sitzungen[k].angaben.beendet_von_uns = true;
        self.sitzungen[k].beenden_anstossen();
    }

    /// The frames of the test mode (DI9).
    fn pruef_rahmen(&mut self, nr: u64, art: u8, nutzlast: &[u8]) {
        match art {
            A_UHR => {
                let Some(wert) = self.json_nutzlast(nr, nutzlast) else {
                    return;
                };
                let t = wert
                    .as_object()
                    .filter(|o| o.len() == 1)
                    .and_then(|o| ganz(o.get("t")))
                    .filter(|t| *t >= 0);
                let Some(t) = t else {
                    return self.fehler(nr, "uhr_ungueltig");
                };
                if t < self.t_ein {
                    return self.fehler(nr, "uhr_faellt");
                }
                self.t_ein = t;
                self.an_alle_kerne(&json!({"t": t, "art": "Takt"}));
                self.flush_alle();
            }
            A_STUMM => {
                let Some(wert) = self.json_nutzlast(nr, nutzlast) else {
                    return;
                };
                let an = wert
                    .as_object()
                    .filter(|o| o.len() == 1)
                    .and_then(|o| o.get("an"))
                    .and_then(Value::as_bool);
                let Some(an) = an else {
                    return self.fehler(nr, "stumm_ungueltig");
                };
                if an {
                    // the receipt goes out before the viewer turns mute
                    self.senden(nr, rahmen(A_STUMM, &[]));
                    if let Some(b) = self.betrachter.get_mut(&nr) {
                        b.stumm = true;
                    }
                } else {
                    if let Some(b) = self.betrachter.get_mut(&nr) {
                        b.stumm = false;
                    }
                    self.flush_alle();
                    // and behind the queue when it turns loud again
                    self.senden(nr, rahmen(A_STUMM, &[]));
                }
                self.flush_alle();
            }
            A_ZUSTAND => {
                let z = self.pruefzustand();
                self.senden(nr, json_rahmen(A_ZUSTAND, &z));
            }
            _ => {
                // with `lauf` the frame is not allowed (DI12 point 7); the rebuild per session stays a duty of the service
                if self.cfg.lauf.is_some() {
                    return self.fehler(nr, weiche::NICHT_ERLAUBT);
                }
                self.kern_neu(0);
            }
        }
    }

    /// The answer to the frame `Zustand` (DI9): the state of the core without `stand`, and the state of the service. With `lauf`
    /// the sessions come in the order of their start, the viewers hold the `abos` of all cores and `ausstehend` of the room core.
    fn pruefzustand(&self) -> Value {
        const SITZUNG: [&str; 10] = [
            "id",
            "titel",
            "zustand",
            "code",
            "groesse",
            "letzte_eingabe",
            "dialog",
            "bracketed_paste",
            "invers",
            "cursor",
        ];
        const BETRACHTER: [&str; 6] = [
            "person",
            "raum",
            "abos",
            "ausstehend",
            "verfallen",
            "rueckstand",
        ];
        let lauf = self.cfg.lauf.is_some();
        let mut sitzungen: Vec<Value> = Vec::new();
        let mut betrachter = Map::new();
        for s in &self.sitzungen {
            let z = s.kern.zustand();
            if let Some(liste) = z.get("sitzungen").and_then(Value::as_array) {
                sitzungen.extend(liste.iter().map(|x| waehle(x, &SITZUNG)));
            }
            let Some(karte) = z.get("betrachter").and_then(Value::as_object) else {
                continue;
            };
            for (name, b) in karte {
                let neu = waehle(b, &BETRACHTER);
                match betrachter.get_mut(name) {
                    // the first core (the room core, or the only one) gives the shape; the others add their `abos`
                    Some(Value::Object(da)) => betrachter_zusammenfuehren(da, &neu),
                    Some(_) => {}
                    None => {
                        betrachter.insert(name.clone(), neu);
                    }
                }
            }
        }
        let dienst_betrachter: Map<String, Value> = self
            .betrachter
            .values()
            .map(|b| {
                let mut eintrag = json!({"warteschlange": b.laenge, "stumm": b.stumm});
                // DI-L11 point 4: only here, in the answer of the test mode, the account of a connection of the local way
                if let Some(wer) = &b.wer {
                    eintrag["wer"] = wer.json();
                }
                (b.name.clone(), eintrag)
            })
            .collect();
        let kernbau: u32 = self.sitzungen.iter().map(|s| s.kernbau).sum();
        let mut dienst = json!({
            "betrachter": dienst_betrachter,
            "kernbau": kernbau,
            "warteschlange_max": self.cfg.warteschlange_max,
        });
        let kind_von = |s: &Sitzung| json!({"ende": s.kind_ende.is_some(), "code": s.kind_ende});
        let zeilen_von = |s: &Sitzung| {
            s.kind
                .as_ref()
                .map(|k| k.raster().zeilen())
                .unwrap_or_default()
        };
        if lauf {
            let mut kind = Map::new();
            let mut zeilen = Map::new();
            let mut nummern = Map::new();
            for s in self.sitzungen.iter().filter(|s| s.sid.is_some()) {
                let sid = s.sid.clone().unwrap_or_default();
                kind.insert(sid.clone(), kind_von(s));
                zeilen.insert(sid.clone(), json!(zeilen_von(s)));
                nummern.insert(sid, json!(s.nr));
            }
            dienst["kind"] = Value::Object(kind);
            dienst["traeger_zeilen"] = Value::Object(zeilen);
            dienst["nummern"] = Value::Object(nummern);
            dienst["gestartet"] = json!(self.naechste);
            // DI-E2 point 5: only with lauf.firmenvorgabe
            if let Some(v) = self.ebenen.zustand() {
                dienst["firmenvorgabe"] = v;
            }
            // Nachtrag "Arbeitskopie nach E4" point 6: only with an error
            if let Some(code) = self.einstellungsdatei {
                dienst["einstellungsdatei"] = json!({ "code": code });
            }
            // section 22 point 10: only for the sessions with a channel, and only when one has it
            let gate: Map<String, Value> = self
                .sitzungen
                .iter()
                .filter_map(|s| Some((s.sid.clone()?, s.gate.as_ref()?.zaehler.json())))
                .collect();
            if !gate.is_empty() {
                dienst["gate"] = Value::Object(gate);
            }
        } else if let Some(s) = self.sitzungen.first() {
            dienst["kind"] = kind_von(s);
            dienst["traeger_zeilen"] = json!(zeilen_von(s));
        }
        json!({"kern": {"sitzungen": sitzungen, "betrachter": betrachter}, "dienst": dienst})
    }

    // ---------------------------------------------------------------------------------------------- end

    /// Closes the viewers, removes the socket file, ends every child and removes the folders of `Starten` (DI2 point 7, DI8,
    /// DI12 point 8). Can be called again. SECURITY: no child survives; only folders the service made itself are removed.
    fn aufraeumen(&mut self) {
        // DI-L5 point 2: every running session is `beendet` with `dienst.ende` in the Bestand before the children are ended
        // (a second call, from `drop`, writes the same content again)
        if self.cfg.lauf.as_ref().is_some_and(|l| l.bestand.is_some()) {
            for s in &mut self.sitzungen {
                // a resting session stays resting (Nachtrag 08.12.2026, DI-R8 point 2)
                if s.eintrag.is_some() && !s.ist_beendet() && !s.ruht() {
                    s.angaben.ende = Some(crate::verwaltung::EndeArt::Dienstende);
                    s.grund = Some("dienst.ende".to_owned());
                }
            }
            self.bestand_schreiben();
        }
        for b in self.betrachter.values() {
            b.schliessen_strom();
        }
        for nr in self.betrachter.keys() {
            self.bereit.weg(*nr);
        }
        self.betrachter.clear();
        self.bereit.weg(SCHLUESSEL_HOERER);
        self.hoerer = None;
        if self.socket_da {
            crate::loeschen::datei_entfernen(self.wurzel.as_fd(), &self.cfg.name);
            self.socket_da = false;
        }
        lokal_entfernen(&self.wurzel, self.lokal.take());
        // the starts that wait for the authority have a folder and no child yet
        for kennung in std::mem::take(&mut self.wartend).into_keys() {
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), &kennung);
        }
        // the starts that wait for a measurement have neither (`messung.rs`); their threads are not waited for
        self.messend.clear();
        let sids: Vec<u32> = self
            .sitzungen
            .iter()
            .filter(|s| s.kind.is_some())
            .filter_map(|s| s.blick.pid())
            .collect();
        kinder_beenden(Self::kinder_nehmen(&mut self.sitzungen));
        // the children are collected now: their orphans get the whole order (SIGHUP, up to 1 s, SIGKILL) before the folders go
        self.waisen.alle_beenden(&sids, &[]);
        // the carriers have collected every child: no own child is left
        for s in &mut self.sitzungen {
            // A78 (Nachtrag 08.12.2026 point 3): a child that ran until now is marked like at every other end
            self.entwurf
                .ende(s.sid.as_deref(), s.arbeitsordner.as_deref());
            s.ende_aufraeumen(&[]);
        }
        // macOS: the service ends only after the watch ended the runs (contract `macos-einschluss`, M15)
        #[cfg(target_os = "macos")]
        crate::waechter::abwarten(self.wurzel.as_fd());
    }
}

impl Drop for Dienst {
    fn drop(&mut self) {
        self.aufraeumen();
    }
}

/// The turn of reading a child ends when a piece gave no event and no data: only then is the rest not there yet.
fn lesen_endet(ohne_ereignis: bool, daten_gelesen: bool) -> bool {
    ohne_ereignis && !daten_gelesen
}

/// Catches SIGTERM and SIGINT (the signals wait in the returned value until [`Dienst::laufen`] takes them).
///
/// # Errors
/// The error of the system when a handler cannot be set.
#[cfg(unix)]
pub fn signale_anmelden() -> std::io::Result<signal_hook::iterator::Signals> {
    use signal_hook::consts::{SIGINT, SIGTERM};
    signal_hook::iterator::Signals::new([SIGTERM, SIGINT])
}

// Windows: the caught console events and their registration are in `sys/windows.rs` (contract section 21).
#[cfg(windows)]
pub use crate::sys::{Signale, signale_anmelden};

/// The session of `kind` at the start of the service. Under Windows a child without a job is a start error (section 21a point 4, fail
/// closed; DI8: exit code 4): the child is ended and nothing stays (`sys::mit_job`).
#[cfg(unix)]
#[allow(clippy::unnecessary_wraps)]
fn mit_job(sitzung: Sitzung) -> Result<Sitzung, StartFehler> {
    Ok(sitzung)
}

#[cfg(windows)]
use crate::sys::mit_job;

/// What the start binds after the children: the socket of the bridge, the wake socket, the set the loop waits for and the local way.
struct Anschluss {
    hoerer: UnixListener,
    bereit: Bereitschaft,
    post: Post,
    weck_schreib: Arc<UnixStream>,
    wecker: Wecker,
    lokal: Option<Lokal>,
}

/// Binds the local way (DI-L11 point 3), then the socket of the bridge, the wake socket and the set of the loop, and starts the threads
/// of the local way. The local way comes first, so that a taken name of it leaves no socket of the bridge behind. On every error what
/// this step made is removed again (the children are the caller's). On Linux the last step is the readiness message to systemd.
fn anschliessen(cfg: &Startdatei, wurzel: &Ordner) -> Result<Anschluss, StartFehler> {
    let lokal = match cfg.lokal.as_deref() {
        None => None,
        Some(kanal) => Some(Lokal::anlegen(kanal, Path::new(&cfg.ordner))?),
    };
    let hoerer = match socket_binden(Path::new(&cfg.pfad), wurzel.as_fd()) {
        Ok(h) => h,
        Err(f) => {
            lokal_entfernen(wurzel, lokal);
            return Err(f);
        }
    };
    let gebaut = (|| {
        hoerer
            .set_nonblocking(true)
            .map_err(|e| StartFehler::neu(1, &format!("nonblocking: {}", e.kind())))?;
        let (wecker, post, weck_schreib) = crate::weck::paar()
            .map_err(|e| StartFehler::neu(1, &format!("wake socket: {}", e.kind())))?;
        let mut bereit =
            Bereitschaft::neu().map_err(|e| StartFehler::neu(1, &format!("poll: {}", e.kind())))?;
        bereit
            .hinzu(post.strom(), SCHLUESSEL_WECK)
            .and_then(|()| bereit.hinzu(&hoerer, SCHLUESSEL_HOERER))
            .map_err(|e| StartFehler::neu(1, &format!("poll: {}", e.kind())))?;
        if let Some(l) = &lokal {
            l.starten(&wecker)?;
        }
        Ok((bereit, post, weck_schreib, wecker))
    })();
    match gebaut {
        Ok((bereit, post, weck_schreib, wecker)) => {
            // the socket is bound and listens, the first `accept` comes with the loop: systemd may now call the service started
            #[cfg(target_os = "linux")]
            if crate::systemd::bereit_melden(std::env::var_os("NOTIFY_SOCKET"))
                == crate::systemd::Sendung::Gescheitert
            {
                let _ = writeln!(std::io::stderr(), "{}", crate::systemd::ZEILE_GESCHEITERT);
            }
            Ok(Anschluss {
                hoerer,
                bereit,
                post,
                weck_schreib,
                wecker,
                lokal,
            })
        }
        Err(f) => {
            drop(hoerer);
            crate::loeschen::datei_entfernen(wurzel.as_fd(), &cfg.name);
            lokal_entfernen(wurzel, lokal);
            Err(f)
        }
    }
}

/// The end of the local way: no thread hands a connection to the loop any more, and the socket file goes (Unix; a pipe under Windows
/// ends with its handles).
fn lokal_entfernen(wurzel: &Ordner, lokal: Option<Lokal>) {
    if let Some(l) = lokal {
        l.beenden();
        if let Some(datei) = &l.datei {
            crate::loeschen::datei_entfernen(wurzel.as_fd(), datei);
        }
    }
}

/// The pids of the own children of `sitzungen` that the carriers have not collected yet ([`Dienst::eigene_kinder`]).
fn kinder_der(sitzungen: &[Sitzung]) -> Vec<u32> {
    sitzungen.iter().filter_map(Sitzung::eigenes_kind).collect()
}

/// Nachtrag 26.11.2026: the fields of the list and of the Bestand of a new session (DI-L1, DI-L5).
fn angaben_setzen(
    sitzung: &mut Sitzung,
    anfrage: &start::Startanfrage,
    start: &Value,
    worker: Option<(String, String)>,
) {
    let a = &mut sitzung.angaben;
    arbeitsordner_von(anfrage).clone_into(&mut a.ordner);
    a.start = Some(start.clone());
    if let Some((orchestrator, rolle)) = worker {
        a.orchestrator = Some(orchestrator);
        a.rolle = Some(rolle);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    /// P23 after P26: a session whose child has ended and whose carrier was given back keeps the pid of its child
    /// (`Kind::pid`), but that child is collected, so the own children hold only the pid of the child that still runs. A collected
    /// pid in the list would protect a stranger that took the number; a missing running one would let the end of another session
    /// signal it.
    #[test]
    fn eigene_kinder_nach_der_freigabe_nur_das_laufende_kind() {
        let start = |argv: &[&str]| traeger::Start {
            argv: argv.iter().map(|a| (*a).to_owned()).collect(),
            env: Vec::new(),
            cwd: PathBuf::from("/"),
            spalten: 20,
            zeilen: 5,
            ruecklauf: 10,
        };
        let kern = || {
            let basis = json!({"personen": {"anna": {}}, "sitzungen": []});
            zustandskern::Sitzungskern::neu(&basis).expect("core")
        };
        let kind = |argv: &[&str]| traeger::Kind::starten(start(argv)).expect("child starts");
        let mut sitzungen = vec![
            Sitzung::raum(kern()),
            Sitzung::neu("s-1".to_owned(), kern(), kind(&["/bin/sh", "-c", "exit 0"])),
            Sitzung::neu("s-2".to_owned(), kern(), kind(&["/bin/sleep", "30"])),
        ];
        let pid = |s: &Sitzung| s.kind.as_ref().and_then(traeger::Kind::pid).expect("pid");
        let (a, b) = (pid(&sitzungen[1]), pid(&sitzungen[2]));
        let mut beide = kinder_der(&sitzungen);
        beide.sort_unstable();
        let mut erwartet = vec![a, b];
        erwartet.sort_unstable();
        assert_eq!(beide, erwartet, "both children run");
        // the child of s-1 ends: the carrier reads up to `Kindende` and collects it, then gives the PTY back (P26)
        let frist = Instant::now() + Duration::from_secs(10);
        let ende = loop {
            let kind = sitzungen[1].kind.as_mut().expect("carrier");
            let ereignisse = kind.lies(Duration::from_millis(50));
            if let Some(e) = ereignisse
                .iter()
                .find(|e| matches!(e, Ereignis::Kindende { .. }))
            {
                break e.clone();
            }
            assert!(Instant::now() < frist, "the child of s-1 ends within 10 s");
        };
        assert!(matches!(ende, Ereignis::Kindende { code: 0 }), "{ende:?}");
        // as at the end of a session: the own children are read before the carrier is given back
        assert_eq!(kinder_der(&sitzungen), vec![b], "before the release");
        let kind = sitzungen[1].kind.as_mut().expect("carrier");
        kind.freigeben();
        assert!(kind.freigegeben(), "the carrier of s-1 is given back");
        assert_eq!(
            kind.pid(),
            Some(a),
            "the pid stays with the released carrier"
        );
        assert_eq!(kinder_der(&sitzungen), vec![b], "after the release");
    }

    /// Nachtrag 29.11.2026, point 4: the first time, and from exactly 2 s after the last time on; never in between.
    #[test]
    fn startwahl_is_built_again_at_most_every_two_seconds() {
        let t = Instant::now();
        assert!(startwahl_faellig(None, t));
        assert!(!startwahl_faellig(Some(t), t));
        assert!(!startwahl_faellig(Some(t), t + Duration::from_millis(1999)));
        assert!(startwahl_faellig(Some(t), t + STARTWAHL_TAKT));
        assert!(startwahl_faellig(
            Some(t),
            t + STARTWAHL_TAKT + Duration::from_secs(1)
        ));
    }

    #[test]
    fn the_reading_of_a_child_goes_on_past_data_without_an_event() {
        assert!(lesen_endet(true, false));
        assert!(!lesen_endet(true, true));
        assert!(!lesen_endet(false, true));
        assert!(!lesen_endet(false, false));
    }

    #[test]
    fn takt_und_frist() {
        assert_eq!(warte_dauer(false, None), Duration::from_millis(2));
        assert_eq!(warte_dauer(true, None), Duration::from_millis(1));
        assert_eq!(warte_dauer(false, Some(1)), Duration::from_millis(1));
        assert_eq!(warte_dauer(false, Some(0)), Duration::ZERO);
        assert_eq!(warte_dauer(false, Some(-5)), Duration::ZERO);
        assert_eq!(warte_dauer(false, Some(500)), Duration::from_millis(2));
        assert_eq!(warte_dauer(true, Some(1)), Duration::from_millis(1));
    }

    fn fehler(art: ErrorKind) -> std::io::Result<usize> {
        Err(std::io::Error::from(art))
    }

    #[test]
    fn restzeit_bis_zur_frist() {
        assert_eq!(rest_ms(1016, 1000), 16);
        assert_eq!(rest_ms(1000, 1000), 0);
        assert_eq!(rest_ms(990, 1000), -10);
        assert_eq!(rest_ms(5, 0), 5);
    }

    #[test]
    fn sendbar_nur_ein_vorhandener_nicht_endender() {
        let (a, _g) = UnixStream::pair().expect("pair");
        let mut b = Betrachter::neu(1, a, false);
        assert!(sendbar(Some(&b)));
        assert!(!sendbar(None));
        b.schliessen = true;
        assert!(!sendbar(Some(&b)));
    }

    #[test]
    fn nur_eine_kuerzere_schlange_wird_gemeldet() {
        assert!(kuerzer(10, 9));
        assert!(kuerzer(1, 0));
        assert!(!kuerzer(10, 10));
        assert!(!kuerzer(0, 0));
        assert!(!kuerzer(10, 11));
    }

    #[test]
    fn lesen_ergebnis_bedeutung() {
        assert_eq!(gelesen(Ok(0)), Gelesen::Ende);
        assert_eq!(gelesen(Ok(1)), Gelesen::Daten(1));
        assert_eq!(gelesen(Ok(65536)), Gelesen::Daten(65536));
        assert_eq!(gelesen(fehler(ErrorKind::WouldBlock)), Gelesen::Nochmal);
        assert_eq!(gelesen(fehler(ErrorKind::Interrupted)), Gelesen::Nochmal);
        for art in [
            ErrorKind::ConnectionReset,
            ErrorKind::BrokenPipe,
            ErrorKind::PermissionDenied,
            ErrorKind::UnexpectedEof,
            ErrorKind::TimedOut,
        ] {
            assert_eq!(gelesen(fehler(art)), Gelesen::Ende, "{art:?}");
        }
    }

    #[test]
    fn annahme_ergebnis_bedeutung() {
        assert_eq!(annahme(Ok(7)), Annahme::Neu(7));
        let leer = |art| annahme::<u8>(Err(std::io::Error::from(art)));
        assert_eq!(leer(ErrorKind::Interrupted), Annahme::Nochmal);
        assert_eq!(leer(ErrorKind::WouldBlock), Annahme::Keine);
        assert_eq!(leer(ErrorKind::PermissionDenied), Annahme::Keine);
        assert_eq!(leer(ErrorKind::ConnectionAborted), Annahme::Keine);
    }

    #[test]
    fn rueckstand_nur_bei_wartenden_frames_eines_nicht_stummen() {
        let mut karte = BTreeMap::new();
        assert!(!hat_rueckstand(&karte));
        let (a, _ga) = UnixStream::pair().expect("pair");
        let (b, _gb) = UnixStream::pair().expect("pair");
        karte.insert(1, Betrachter::neu(1, a, false));
        karte.insert(2, Betrachter::neu(2, b, false));
        assert!(!hat_rueckstand(&karte), "empty queues");
        if let Some(b) = karte.get_mut(&2) {
            b.stumm = true;
            b.einreihen(vec![1]);
        }
        assert!(!hat_rueckstand(&karte), "a muted viewer does not count");
        if let Some(b) = karte.get_mut(&1) {
            b.einreihen(vec![1]);
        }
        assert!(
            hat_rueckstand(&karte),
            "a frame waits for a viewer that is not muted"
        );
        if let Some(b) = karte.get_mut(&2) {
            b.stumm = false;
        }
        if let Some(b) = karte.get_mut(&1) {
            b.verwerfen();
        }
        assert!(hat_rueckstand(&karte), "the other viewer has one now");
    }

    #[test]
    fn abo_wird_fuer_den_neubau_nachgefuehrt() {
        let mut abos = BTreeMap::new();
        let abo = |an: Option<Value>, sp: Value, ze: Value| {
            let mut e = json!({"art": "Abo", "spalten": sp, "zeilen": ze});
            if let Some(an) = an {
                e["an"] = an;
            }
            e
        };
        // a Groesse without a Abo is nothing
        abo_nachfuehren(
            &mut abos,
            "s",
            "Groesse",
            &json!({"spalten": 5, "zeilen": 6}),
        );
        assert!(abos.is_empty());
        // a Abo without `an` and with `an` true
        abo_nachfuehren(&mut abos, "s", "Abo", &abo(None, json!(40), json!(10)));
        assert_eq!(abos.get("s"), Some(&(40, 10)));
        abo_nachfuehren(
            &mut abos,
            "s",
            "Abo",
            &abo(Some(json!(true)), json!(41), json!(11)),
        );
        assert_eq!(abos.get("s"), Some(&(41, 11)));
        // a Groesse of a session that has a Abo changes the size
        abo_nachfuehren(
            &mut abos,
            "s",
            "Groesse",
            &json!({"spalten": 30, "zeilen": 8}),
        );
        assert_eq!(abos.get("s"), Some(&(30, 8)));
        // a Groesse for another session does nothing
        abo_nachfuehren(
            &mut abos,
            "t",
            "Groesse",
            &json!({"spalten": 3, "zeilen": 4}),
        );
        assert_eq!(abos.len(), 1);
        // sizes that are no whole numbers change nothing
        abo_nachfuehren(
            &mut abos,
            "s",
            "Groesse",
            &json!({"spalten": 30.5, "zeilen": 8}),
        );
        abo_nachfuehren(
            &mut abos,
            "s",
            "Groesse",
            &json!({"spalten": true, "zeilen": 8}),
        );
        abo_nachfuehren(&mut abos, "s", "Abo", &abo(None, json!("40"), json!(10)));
        assert_eq!(abos.get("s"), Some(&(30, 8)));
        // an other `an` than true or false does nothing
        abo_nachfuehren(
            &mut abos,
            "s",
            "Abo",
            &abo(Some(json!("nein")), json!(1), json!(1)),
        );
        abo_nachfuehren(
            &mut abos,
            "s",
            "Abo",
            &abo(Some(json!(0)), json!(1), json!(1)),
        );
        assert_eq!(abos.get("s"), Some(&(30, 8)));
        // any other kind of event does nothing
        abo_nachfuehren(&mut abos, "s", "Text", &json!({"spalten": 1, "zeilen": 1}));
        assert_eq!(abos.get("s"), Some(&(30, 8)));
        // `an` false forgets it, and a later Groesse does not bring it back
        abo_nachfuehren(
            &mut abos,
            "s",
            "Abo",
            &abo(Some(json!(false)), json!(40), json!(10)),
        );
        assert!(abos.is_empty());
        abo_nachfuehren(
            &mut abos,
            "s",
            "Groesse",
            &json!({"spalten": 30, "zeilen": 8}),
        );
        assert!(abos.is_empty());
    }

    #[test]
    fn betrachter_der_kerne_werden_zusammengefuehrt() {
        let mut da = json!({"abos": [{"sitzung": "s-1"}], "ausstehend": 7, "verfallen": 2, "rueckstand": {"a": 1}});
        let neu = json!({"abos": [{"sitzung": "s-2"}], "ausstehend": 9, "verfallen": 3, "rueckstand": {"b": 2}});
        let Some(karte) = da.as_object_mut() else {
            panic!("object");
        };
        betrachter_zusammenfuehren(karte, &neu);
        assert_eq!(
            da,
            json!({"abos": [{"sitzung": "s-1"}, {"sitzung": "s-2"}], "ausstehend": 7, "verfallen": 5,
                   "rueckstand": {"a": 1, "b": 2}})
        );
        // a viewer without the keys keeps what it had
        let mut leer = json!({});
        let Some(karte) = leer.as_object_mut() else {
            panic!("object");
        };
        betrachter_zusammenfuehren(karte, &json!({}));
        assert_eq!(leer, json!({"verfallen": 0}));
    }

    #[test]
    fn waehle_nimmt_nur_genannte_schluessel() {
        let w = json!({"a": 1, "b": 2, "c": 3});
        assert_eq!(waehle(&w, &["a", "c", "z"]), json!({"a": 1, "c": 3}));
        assert_eq!(waehle(&json!(5), &["a"]), json!({}));
    }

    #[test]
    fn ganz_ist_keine_wahrheit_und_keine_kommazahl() {
        assert_eq!(ganz(Some(&json!(5))), Some(5));
        assert_eq!(ganz(Some(&json!(-5))), Some(-5));
        assert_eq!(ganz(Some(&json!(true))), None);
        assert_eq!(ganz(Some(&json!(5.5))), None);
        assert_eq!(ganz(Some(&json!("5"))), None);
        assert_eq!(ganz(None), None);
    }

    /// The start file of a service of the tests below, without a first session: `lauf` with a child program that no test starts and
    /// the keys of `zusatz` (called with the folder), in a new throw-away folder below the real path of `/tmp` (mode 0700, with the
    /// socket folder `o`). The caller removes the folder.
    fn probestart(name: &str, zusatz: impl FnOnce(&Path) -> Value) -> (Startdatei, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let ordner = std::fs::canonicalize("/tmp")
            .expect("/tmp")
            .join(format!("du-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let o = ordner.join("o");
        for pfad in [&ordner, &o] {
            std::fs::create_dir(pfad).expect("folder");
            std::fs::set_permissions(pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
        }
        let mut lauf = json!({"programm": "/bin/echo", "env": {"PATH": "/usr/bin:/bin"}, "groesse": [40, 10],
                              "einstellungen": ordner.join("einst.json").to_string_lossy()});
        if let (Some(l), Value::Object(z)) = (lauf.as_object_mut(), zusatz(&ordner)) {
            l.extend(z);
        }
        let start = json!({
            "socket": {"ordner": o.to_string_lossy()},
            "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
            "deflate": false,
            "pruefmodus": true,
            "anfang": {"personen": {"anna": {"art": "mensch", "rolle": "nutzer"}}, "sitzungen": []},
            "lauf": lauf,
        });
        (
            crate::startdatei::pruefen(&start).expect("start file"),
            ordner,
        )
    }

    /// A87 and A29 at the start of a worker: `stufe:<name>` stands for a model of that stage on the route of the orchestrator, chosen by
    /// the rule a direct start of the worker passes. The switch off takes the first pair, the switch on the free pair; a stage without
    /// a pair and an unknown stage refuse with their codes, never with a pair of another stage; a route with a fixed model offers only
    /// that model; a harness with a measurement waits for it; a value outside the catalogue refuses.
    #[test]
    fn eine_stufe_steht_fuer_ein_modell_der_stufe() {
        use crate::stelle::{Anforderung, Fuer};
        use crate::stufenwahl::Aufloesung;
        let (cfg, ordner) = probestart("stufe", |_| json!({}));
        let einst = json!({"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
            "routen": [{"schluessel": "r-eins", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11434/v1",
                        "netzziele": []},
                       {"schluessel": "r-fest", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11435/v1",
                        "modell": "m2", "netzziele": []}],
            "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}});
        let mut d = Dienst::neu_mit(cfg, &Optionen::default()).expect("service");
        // written after the start of the service: its working copy of the settings is not under test here
        std::fs::write(ordner.join("einst.json"), einst.to_string()).expect("settings");
        let kern =
            zustandskern::Sitzungskern::neu(&json!({"personen": {"anna": {}}, "sitzungen": []}))
                .expect("core");
        let mut s = Sitzung::raum(kern);
        s.sid = Some("s-1".to_owned());
        s.angaben.start = Some(
            json!({"arbeitsordner": ordner.to_string_lossy(), "route": "r-eins", "kunde": null}),
        );
        d.sitzungen.push(s);
        let fuer = |route: &str| Fuer {
            sitzung: "s-1".to_owned(),
            laufend: 0,
            route: route.to_owned(),
            kunde: None,
        };
        let anforderung = |harness: &str| Anforderung {
            rolle: "pruefer".to_owned(),
            harness: harness.to_owned(),
            modell: "stufe:alpha".to_owned(),
            effort: "low".to_owned(),
        };
        let paar = |r: &str, m: &str| json!({"route": r, "modell": m});
        let firma = |nach_preis: bool| {
            json!({"modellwahl.stufen": [
                       {"name": "alpha", "eintraege": [paar("r-eins", "m1"), paar("r-eins", "m2"), paar("r-zwei", "m4")]},
                       {"name": "beta", "eintraege": [paar("r-zwei", "m3")]},
                       {"name": "delta", "eintraege": [paar("r-fest", "m1"), paar("r-fest", "m2")]}],
                   "modellwahl.nach_preis": nach_preis,
                   "kosten.preise": {"waehrung": "EUR", "einheit": 9, "routen": {"r-eins": [
                       {"modell": "m1", "preis_ein": 30, "preis_aus": 150},
                       {"modell": "m2", "preis_ein": 0, "preis_aus": 0}],
                       "r-zwei": [{"modell": "m3", "preis_ein": 1, "preis_aus": 1}]}}})
        };
        let setzen = |d: &mut Dienst, werte: &Value| {
            d.ebenen.stand.werte.firma.clear();
            for (k, v) in werte.as_object().expect("object") {
                d.ebenen.stand.werte.firma.insert(k.clone(), v.clone());
            }
        };
        let modell = |d: &Dienst, name: &str, route: &str, harness: &str| {
            d.stufe_aufloesen(name, &fuer(route), &anforderung(harness), None)
                .map(|a| match a {
                    Aufloesung::Modell(m) => m,
                    Aufloesung::Messen(_) => "messen".to_owned(),
                })
        };
        // no value: no stage
        assert_eq!(
            modell(&d, "alpha", "r-eins", "claude"),
            Err("modellwahl.stufe_unbekannt")
        );
        setzen(&mut d, &firma(false));
        assert_eq!(modell(&d, "alpha", "r-eins", "claude"), Ok("m1".to_owned()));
        setzen(&mut d, &firma(true));
        assert_eq!(modell(&d, "alpha", "r-eins", "claude"), Ok("m2".to_owned()));
        // the worker runs on the route of its orchestrator: a stage with no pair of that route is empty, and "beta" is not tried
        assert_eq!(
            modell(&d, "alpha", "r-drei", "claude"),
            Err("modellwahl.stufe_leer")
        );
        assert_eq!(
            modell(&d, "beta", "r-eins", "claude"),
            Err("modellwahl.stufe_leer")
        );
        assert_eq!(
            modell(&d, "gamma", "r-eins", "claude"),
            Err("modellwahl.stufe_unbekannt")
        );
        // a route with a fixed model offers only that model, as stage 15 of a direct start does
        setzen(&mut d, &firma(false));
        assert_eq!(modell(&d, "delta", "r-fest", "claude"), Ok("m2".to_owned()));
        // `pi` on a local route with a target needs its measurement first; the loop never measures
        assert_eq!(modell(&d, "alpha", "r-eins", "pi"), Ok("messen".to_owned()));
        // a value outside the catalogue
        setzen(&mut d, &json!({"modellwahl.nach_preis": "an"}));
        assert_eq!(
            modell(&d, "alpha", "r-eins", "claude"),
            Err("ebenen.wert_ungueltig")
        );
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// `Anhalter::runden` counts the turns of the loop: none before the first, then one per turn.
    #[test]
    fn der_anhalter_zaehlt_die_runden() {
        let (cfg, ordner) = probestart("runden", |_| json!({}));
        let mut d = Dienst::neu_mit(cfg, &Optionen::default()).expect("service");
        let anhalter = d.anhalter();
        assert_eq!(anhalter.runden(), 0, "no turn yet");
        let mut puffer = vec![0_u8; LESE_GROESSE];
        for _ in 0..3 {
            d.runde(&mut puffer);
        }
        assert_eq!(anhalter.runden(), 3, "three turns");
        anhalter.anhalten();
        assert_eq!(d.schleife(), 0);
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// DI12 point 14: the service reads the marker file of `lauf.marker_datei` at its start. A file with the mode 0644 instead of
    /// 0600 is exit code 2 with its fixed reason; a valid file gives its markers; without the key there are none.
    #[test]
    fn die_markerdatei_wird_beim_start_gelesen() {
        use std::os::unix::fs::PermissionsExt;
        let mit = |modus: u32| {
            move |ordner: &Path| {
                let datei = ordner.join("marker.json");
                std::fs::write(&datei, r#"{"liste": ["MP-2C5"]}"#).expect("marker file");
                std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(modus))
                    .expect("mode");
                json!({"marker_datei": datei.to_string_lossy(), "marker_ordner": "/var/lib/probelauf/mp-2c5"})
            }
        };
        let (cfg, ordner) = probestart("marker-offen", mit(0o644));
        let fehler = marker_lesen(&cfg).expect_err("a marker file with the mode 0644");
        let _ = std::fs::remove_dir_all(&ordner);
        assert_eq!(
            (fehler.code, fehler.text.as_str()),
            (2, "lauf.marker_datei ungueltig: datei_modus")
        );
        let (cfg, ordner) = probestart("marker-gut", mit(0o600));
        let gelesen = marker_lesen(&cfg);
        let _ = std::fs::remove_dir_all(&ordner);
        assert!(
            matches!(gelesen, Ok(Some(_))),
            "the markers of a valid file: {gelesen:?}"
        );
        let (cfg, ordner) = probestart("marker-ohne", |_| json!({}));
        let gelesen = marker_lesen(&cfg);
        let _ = std::fs::remove_dir_all(&ordner);
        assert!(matches!(gelesen, Ok(None)), "no key: {gelesen:?}");
    }

    /// P26: a session marked `entfernt` leaves the list only when no step waits in `arbeit`, because the waiting steps name the
    /// sessions by their index; while one waits, the session stays and stays marked. Steps after `flush_alle` (the choice of the
    /// start, the deadlines) can send a message and so leave a report in `arbeit` at the end of a turn.
    #[test]
    fn entfernte_gehen_erst_ohne_wartenden_schritt() {
        let (cfg, ordner) = probestart("entfernt", |_| json!({}));
        let mut d = Dienst::neu_mit(cfg, &Optionen::default()).expect("service");
        let kern =
            zustandskern::Sitzungskern::neu(&json!({"personen": {"anna": {}}, "sitzungen": []}))
                .expect("core");
        let mut s = Sitzung::raum(kern);
        s.sid = Some("s-1".to_owned());
        d.sitzungen.push(s);
        let da = |d: &Dienst| d.finde("s-1").is_some();
        d.entfernt.insert("s-1".to_owned());
        d.arbeit.push_back((json!({}), None, 0));
        d.entfernte_wegnehmen();
        assert!(da(&d), "a step waits: the session stays");
        assert!(d.entfernt.contains("s-1"), "and stays marked");
        d.arbeit.clear();
        d.entfernte_wegnehmen();
        assert!(!da(&d), "no step waits: the session goes");
        assert!(d.entfernt.is_empty());
        let anhalter = d.anhalter();
        anhalter.anhalten();
        assert_eq!(d.schleife(), 0);
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// Nachtrag "Modellwahl beim Start", point 2: a worker whose deadline for the answer has come loses the open answer (its
    /// orchestrator gets `abgelehnt start_frist`) and is ended as `Beenden` does it (SIGHUP, then SIGKILL); a worker whose deadline
    /// has not come keeps both.
    #[test]
    fn die_startfrist_beendet_den_worker_ohne_antwort() {
        let (cfg, ordner) = probestart("startfrist", |_| json!({}));
        let mut d = Dienst::neu_mit(cfg, &Optionen::default()).expect("service");
        let sitzung = |sid: &str, bis: Instant| {
            let kern = zustandskern::Sitzungskern::neu(
                &json!({"personen": {"anna": {}}, "sitzungen": []}),
            )
            .expect("core");
            let kind = traeger::Kind::starten(traeger::Start {
                argv: vec!["/bin/sleep".to_owned(), "30".to_owned()],
                env: Vec::new(),
                cwd: PathBuf::from("/"),
                spalten: 20,
                zeilen: 5,
                ruecklauf: 10,
            })
            .expect("child starts");
            let mut s = Sitzung::neu(sid.to_owned(), kern, kind);
            s.antwort_an = Some(("s-9".to_owned(), bis));
            s
        };
        d.sitzungen.push(sitzung("s-1", Instant::now()));
        d.sitzungen
            .push(sitzung("s-2", Instant::now() + Duration::from_secs(600)));
        d.startfristen_pruefen();
        let faellig = d.sitzungen.iter().find(|s| s.sid.as_deref() == Some("s-1"));
        let offen = d.sitzungen.iter().find(|s| s.sid.as_deref() == Some("s-2"));
        let (Some(faellig), Some(offen)) = (faellig, offen) else {
            panic!("both sessions");
        };
        let stand = |s: &Sitzung| {
            (
                s.antwort_an.is_some(),
                s.angaben.beendet_von_uns,
                s.kill_ab.is_some(),
            )
        };
        assert_eq!(
            stand(faellig),
            (false, true, true),
            "due: answered and ended"
        );
        assert_eq!(stand(offen), (true, false, false), "not due: untouched");
        let anhalter = d.anhalter();
        anhalter.anhalten();
        assert_eq!(d.schleife(), 0);
        let _ = std::fs::remove_dir_all(&ordner);
    }
}

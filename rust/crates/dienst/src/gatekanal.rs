//! The report channel of the gate (contract `dienst`, section 22): a Unix stream socket `gate.sock` in the folder of a session, only
//! with the switch `lauf.gate_kanal` of the start file. The hook program `wb-gate` runs as a child of the harness in the enclosure and
//! sends one protocol line per call (`--melden /run/brain/gate.sock`, contract `gate`, section 15.3). The service takes the line,
//! checks its form, counts it per session and forgets it.
//!
//! SECURITY: the channel is a hint only (E4 of contract `gate`). Every connection counts as `agent`: every process in the enclosure and
//! every process of the person (the same uid, also outside every enclosure) can write the same lines and fill the counters of any
//! session, so the counters prove nothing, not even between sessions. The channel is apart from `meldung.sock` (own listener, own
//! reader): a line here is never a code line, never `laeuft` and never a request, changes neither `code` nor `grund` nor `zustand` of
//! the session, goes to no core, no viewer and not to the decision point, and never into the chain. The service writes nothing on it.
//! The work per session is bounded: at most [`RUNDE_MAX`] accepts per turn, [`OFFEN_MAX`] open connections with [`LESEN_MAX`] bytes
//! each, [`FENSTER_MAX`] read connections per [`FENSTER_MS`] of the clock of the service; it never reads blocking.
//!
//! Windows has no channel (point 12): the decisions [`start_zeile`] and [`mit_kanal`] are built there, the channel is never made.
#![cfg_attr(
    windows,
    allow(
        dead_code,
        reason = "under Windows no session gets a channel (point 12)"
    )
)]

use std::collections::BTreeMap;
use std::io::Read;
#[cfg(unix)]
use std::io::Write as _;
#[cfg(unix)]
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::dienst::{Annahme, Gelesen, annahme, gelesen};
use crate::sys::{UnixListener, UnixStream};

/// The fixed name of the socket in the folder of the session (point 2).
pub(crate) const SOCKET_NAME: &str = "gate.sock";
/// The option of `lauf` with the path of the socket (point 3; after `--worker`, right before the start file).
pub(crate) const OPTION: &str = "--gate-kanal";
/// The backlog of the socket (point 2).
#[cfg(unix)]
const RUECKSTAU: i32 = 16;
/// The longest line without its line end (point 6).
const ZEILE_MAX: usize = 200;
/// The most bytes read from one connection: a line and its `\n`.
const LESEN_MAX: usize = ZEILE_MAX + 1;
/// The most accepts of one session in one turn of the loop (point 5).
const RUNDE_MAX: usize = 16;
/// The most accepted connections of one session open at once (point 5).
const OFFEN_MAX: usize = 8;
/// The `\n` must come within this many milliseconds of the clock after the `accept` (point 6).
const FRIST_MS: i64 = 1000;
/// The window of the flood limit in milliseconds of the clock (point 9).
const FENSTER_MS: i64 = 1000;
/// The most connections taken for reading in one window (point 9).
const FENSTER_MAX: u32 = 100;
/// The line under Windows, once per start of the service (point 12; review of the maintainers, point 5).
const WINDOWS_ZEILE: &str = "wb-dienst: gate-kanal unter Windows nicht gebaut";

/// The seven keys of a line (contract `gate`, section 15.1), sorted.
const FELDER: [&str; 7] = [
    "aktionsname",
    "ergebnis",
    "fassung",
    "grund",
    "harness",
    "werkzeug",
    "werkzeugklasse",
];
/// The codes of the kind "Ablehnung" (contract `gate`, section 6.2).
pub(crate) const ABLEHNUNG: [&str; 9] = [
    "gate.werkzeug_unbekannt",
    "gate.argumente",
    "gate.pfad_ausserhalb",
    "gate.befehl_gesperrt",
    "gate.push_git_config_env",
    "gate.push_hookpfad",
    "gate.push_no_verify",
    "gate.push_unklar",
    "gate.commit_no_verify",
];
/// The code of an unknown tool: no tool and no class in the line.
const UNBEKANNT: &str = "gate.werkzeug_unbekannt";
/// The codes of the kind "Fehler" (contract `gate`, section 6.2).
pub(crate) const FEHLER: [&str; 5] = [
    "gate.frist",
    "gate.eingabe",
    "gate.eingabe_gross",
    "gate.regeln",
    "gate.intern",
];
/// The harnesses that send (point 7).
const HARNESSE: [&str; 3] = ["copilot", "pi", "opencode"];
/// The classes of a tool (point 7).
pub(crate) const KLASSEN: [&str; 5] = ["lesen", "schreiben", "shell", "sonst", "mcp"];
/// The longest name of a tool.
const WERKZEUG_MAX: usize = 32;

/// `true` when the service runs under Windows. The crate builds only under Unix and Windows (`lib.rs`), so this is the negation of
/// Unix; the decisions below take it as an argument and stay testable on every system (point 12, review of the maintainers, point 5).
pub(crate) const SYSTEM_WINDOWS: bool = !cfg!(unix);

/// The line the service writes at its start under Windows with the switch on (point 12): once per start, never per session.
/// `windows` is the system the service runs on; the rule stays testable on every system.
pub(crate) fn start_zeile(windows: bool, gate_kanal: bool) -> Option<&'static str> {
    (windows && gate_kanal).then_some(WINDOWS_ZEILE)
}

/// Whether a session of `Starten` gets a channel (points 1 and 12): only with the switch and never under Windows. A session without one
/// tries nothing and writes no line.
pub(crate) fn mit_kanal(windows: bool, gate_kanal: bool) -> bool {
    gate_kanal && !windows
}

/// What the bytes read so far say (point 6; review of the maintainers, point 1: after the first `\n` the line counts, the rest is not judged).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lesung<'a> {
    /// No `\n` yet and fewer than [`LESEN_MAX`] bytes: read on.
    Weiter,
    /// The bytes before the first `\n`.
    Zeile(&'a [u8]),
    /// [`LESEN_MAX`] bytes without `\n`.
    Ungueltig,
}

/// Judges the bytes read from one connection against the read limit.
pub(crate) fn lesung(puffer: &[u8]) -> Lesung<'_> {
    match puffer.iter().position(|b| *b == b'\n') {
        Some(ende) => Lesung::Zeile(&puffer[..ende]),
        None if puffer.len() >= LESEN_MAX => Lesung::Ungueltig,
        None => Lesung::Weiter,
    }
}

/// `null` gives `Ok(None)`, a text `Ok(Some(text))`, any other type an error.
fn text_oder_null(wert: &Value) -> Result<Option<&str>, ()> {
    match wert {
        Value::Null => Ok(None),
        Value::String(t) => Ok(Some(t.as_str())),
        _ => Err(()),
    }
}

/// A name of a tool: 1 to [`WERKZEUG_MAX`] characters of `[A-Za-z_]` (the table of the gate has capitals).
fn werkzeug_gut(text: &str) -> bool {
    (1..=WERKZEUG_MAX).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_')
}

/// The key of the counter of a valid line (point 7 and 8): `<aktionsname> <ergebnis> <grund> <werkzeugklasse>` with `-` for `null`.
/// `None` for every line that is not exactly the form of contract `gate`, section 15.1, or whose `harness` is not that of the session.
pub(crate) fn schluessel(zeile: &[u8], harness: &str) -> Option<String> {
    if !zeile.is_ascii() {
        return None;
    }
    let text = std::str::from_utf8(zeile).ok()?;
    let wert: Value = serde_json::from_str(text).ok()?;
    let o = wert.as_object()?;
    if o.len() != FELDER.len() || !FELDER.iter().all(|k| o.contains_key(*k)) {
        return None;
    }
    // one valid spelling for every content: the keys sorted as RFC 8785, no white space, no other escape or number form (a doubled
    // key is gone in the value, so its spelling differs too)
    if formate::kette::kanonisch(&wert).ok()? != text {
        return None;
    }
    if o["fassung"].as_u64() != Some(1) {
        return None;
    }
    let aktion = o["aktionsname"].as_str()?;
    let ergebnis = o["ergebnis"].as_str()?;
    let grund = text_oder_null(&o["grund"]).ok()?;
    let harness_zeile = text_oder_null(&o["harness"]).ok()?;
    let werkzeug = text_oder_null(&o["werkzeug"]).ok()?;
    let klasse = text_oder_null(&o["werkzeugklasse"]).ok()?;
    // `true` where the line names neither tool nor class: an error, an unknown tool, a start or an end
    let ohne_werkzeug = match (aktion, ergebnis, grund) {
        ("gate.vor", "erlaubt", None) => false,
        ("gate.vor", "abgelehnt", Some(g)) if ABLEHNUNG.contains(&g) => g == UNBEKANNT,
        ("gate.vor", "fehler", Some(g)) if FEHLER.contains(&g) => true,
        ("gate.start" | "gate.nach", "gesehen", None) => true,
        _ => return None,
    };
    let harness_gut = match harness_zeile {
        Some(h) => HARNESSE.contains(&h) && h == harness,
        None => ergebnis == "fehler",
    };
    let klasse_gut = match klasse {
        Some(k) => !ohne_werkzeug && KLASSEN.contains(&k),
        None => ohne_werkzeug,
    };
    let werkzeug_null = ohne_werkzeug || klasse == Some("mcp");
    let werkzeug_gut = match werkzeug {
        Some(w) => !werkzeug_null && werkzeug_gut(w),
        None => werkzeug_null,
    };
    (harness_gut && klasse_gut && werkzeug_gut).then(|| {
        format!(
            "{aktion} {ergebnis} {} {}",
            grund.unwrap_or("-"),
            klasse.unwrap_or("-")
        )
    })
}

/// How one connection ended.
#[derive(Debug, PartialEq, Eq)]
enum Schluss {
    /// The bytes before the first `\n`.
    Zeile(Vec<u8>),
    /// No line: [`LESEN_MAX`] bytes without `\n`, or the end of the connection before it.
    Form,
    /// No `\n` within [`FRIST_MS`].
    Frist,
}

/// The counters of one session (point 8): only in memory, kept after the end of the session (point 10).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Zaehler {
    /// Valid lines by key.
    schluessel: BTreeMap<String, u64>,
    flut: u64,
    form: u64,
    frist: u64,
    fremd: u64,
    /// The clock of the service at the last valid line (DI7).
    zuletzt: Option<i64>,
}

/// One more, standing still at 2^64 − 1.
fn plus(zahl: &mut u64) {
    *zahl = zahl.saturating_add(1);
}

impl Zaehler {
    /// Counts the end of one connection that was read.
    fn zaehlen(&mut self, schluss: Schluss, harness: &str, jetzt: i64) {
        match schluss {
            Schluss::Zeile(zeile) => match schluessel(&zeile, harness) {
                Some(k) => {
                    plus(self.schluessel.entry(k).or_insert(0));
                    self.zuletzt = Some(jetzt);
                }
                None => plus(&mut self.form),
            },
            Schluss::Form => plus(&mut self.form),
            Schluss::Frist => plus(&mut self.frist),
        }
    }

    /// The sum of the valid lines, standing still at 2^64 − 1.
    pub(crate) fn angenommen(&self) -> u64 {
        self.schluessel
            .values()
            .fold(0, |summe, n| summe.saturating_add(*n))
    }

    /// The sum of `verworfen`, standing still at 2^64 − 1.
    pub(crate) fn verworfen(&self) -> u64 {
        [self.flut, self.form, self.frist, self.fremd]
            .iter()
            .fold(0, |summe, n| summe.saturating_add(*n))
    }

    /// The value of `dienst.gate.<kennung>` in `Zustand` (point 10).
    pub(crate) fn json(&self) -> Value {
        let zaehler: Map<String, Value> = self
            .schluessel
            .iter()
            .map(|(k, n)| (k.clone(), json!(n)))
            .collect();
        json!({
            "zaehler": zaehler,
            "verworfen": {"flut": self.flut, "form": self.form, "frist": self.frist, "fremd": self.fremd},
            "zuletzt": self.zuletzt,
        })
    }
}

/// One accepted connection that is read.
struct Verbindung {
    strom: UnixStream,
    puffer: Vec<u8>,
    /// The clock of the service at the `accept`.
    seit: i64,
}

impl Verbindung {
    /// Reads what came, without blocking; `Some` once the connection is done (it is closed by dropping it).
    fn weiter(&mut self, jetzt: i64) -> Option<Schluss> {
        loop {
            match lesung(&self.puffer) {
                Lesung::Zeile(zeile) => return Some(Schluss::Zeile(zeile.to_vec())),
                Lesung::Ungueltig => return Some(Schluss::Form),
                Lesung::Weiter => {}
            }
            let mut stueck = [0_u8; LESEN_MAX];
            let frei = LESEN_MAX - self.puffer.len();
            match gelesen(self.strom.read(&mut stueck[..frei])) {
                Gelesen::Daten(n) => self.puffer.extend_from_slice(&stueck[..n]),
                Gelesen::Ende => return Some(Schluss::Form),
                Gelesen::Nochmal => break,
            }
        }
        (jetzt - self.seit >= FRIST_MS).then_some(Schluss::Frist)
    }
}

/// The uid of the peer of `strom` (point 4): Linux `SO_PEERCRED`, macOS `LOCAL_PEERCRED`; `None` when the measurement fails. Unix only:
/// under Windows no channel is made (point 12).
#[cfg(unix)]
fn uid_messen(strom: &UnixStream) -> Option<u32> {
    #[cfg(target_os = "linux")]
    {
        rustix::net::sockopt::socket_peercred(strom)
            .ok()
            .map(|c| c.uid.as_raw())
    }
    #[cfg(target_os = "macos")]
    {
        use nix::sys::socket::{getsockopt, sockopt};
        getsockopt(strom, sockopt::LocalPeerCred)
            .ok()
            .map(|c| c.uid())
    }
}

/// The channel of one session: the socket, the open connections and the counters.
pub(crate) struct Gatekanal {
    /// The listening socket (non-blocking); `None` after the end of the session.
    hoerer: Option<UnixListener>,
    offen: Vec<Verbindung>,
    /// The `harness` of the start structure of the session (DI12 point 5).
    harness: String,
    /// The effective user of the service.
    euid: u32,
    /// The measurement of the uid of the peer; a test puts another one in (there is no second account in a test).
    messen: fn(&UnixStream) -> Option<u32>,
    /// The start of the window of the flood limit and the connections read in it.
    fenster: Option<(i64, u32)>,
    pub(crate) zaehler: Zaehler,
}

impl Gatekanal {
    /// Binds `<ordner>/gate.sock` (mode 0600, backlog [`RUECKSTAU`], [`crate::meldung::socket_binden`]). A failure does not stop the
    /// start (point 2): what may be left at the name is removed through the descriptor of the socket folder, the line
    /// `wb-dienst: gate-kanal <kennung> nicht angelegt` goes to stderr, and the session runs without a channel (`None`).
    #[cfg(unix)]
    pub(crate) fn anlegen(
        wurzel: crate::sys::BorrowedFd<'_>,
        kennung: &str,
        ordner: &Path,
        harness: &str,
    ) -> Option<Self> {
        if let Ok(hoerer) = crate::meldung::socket_binden(&ordner.join(SOCKET_NAME), RUECKSTAU) {
            return Some(Self::mit(hoerer, harness));
        }
        entfernen(wurzel, kennung);
        let _ = writeln!(
            std::io::stderr(),
            "wb-dienst: gate-kanal {kennung} nicht angelegt"
        );
        None
    }

    #[cfg(unix)]
    fn mit(hoerer: UnixListener, harness: &str) -> Self {
        Self {
            hoerer: Some(hoerer),
            offen: Vec::new(),
            harness: harness.to_owned(),
            euid: rustix::process::geteuid().as_raw(),
            messen: uid_messen,
            fenster: None,
            zaehler: Zaehler::default(),
        }
    }

    /// One turn (point 5): accepts what waits, at most [`RUNDE_MAX`], and reads every open connection, without blocking.
    pub(crate) fn abfragen(&mut self, jetzt: i64) {
        self.annehmen(jetzt);
        let (zaehler, harness) = (&mut self.zaehler, self.harness.as_str());
        self.offen.retain_mut(|v| match v.weiter(jetzt) {
            Some(schluss) => {
                zaehler.zaehlen(schluss, harness, jetzt);
                false
            }
            None => true,
        });
    }

    fn annehmen(&mut self, jetzt: i64) {
        for _ in 0..RUNDE_MAX {
            let Some(hoerer) = &self.hoerer else {
                return;
            };
            match annahme(hoerer.accept().map(|(strom, _)| strom)) {
                Annahme::Neu(strom) => self.neu(strom, jetzt),
                Annahme::Nochmal => {}
                Annahme::Keine => return,
            }
        }
    }

    /// A new connection: the uid first (point 4), then the open connections (point 5) and the window (point 9). A connection that is
    /// not read is dropped here: closed, never read.
    fn neu(&mut self, strom: UnixStream, jetzt: i64) {
        if (self.messen)(&strom) != Some(self.euid) {
            plus(&mut self.zaehler.fremd);
            return;
        }
        if self.offen.len() >= OFFEN_MAX || !self.fenster_frei(jetzt) {
            plus(&mut self.zaehler.flut);
            return;
        }
        if strom.set_nonblocking(true).is_err() {
            plus(&mut self.zaehler.form);
            return;
        }
        let mut v = Verbindung {
            strom,
            puffer: Vec::new(),
            seit: jetzt,
        };
        // read at once: a sender that wrote its line and closed (the gate does) holds no place among the open ones, so that up to
        // [`RUNDE_MAX`] such connections count in one turn
        match v.weiter(jetzt) {
            Some(schluss) => self.zaehler.zaehlen(schluss, &self.harness, jetzt),
            None => self.offen.push(v),
        }
    }

    /// `true` and counted when one more connection may be read in the window; a window begins with the first connection after the end
    /// of the one before (point 9).
    fn fenster_frei(&mut self, jetzt: i64) -> bool {
        match &mut self.fenster {
            Some((anfang, n)) if jetzt - *anfang < FENSTER_MS => {
                if *n >= FENSTER_MAX {
                    return false;
                }
                *n += 1;
                true
            }
            _ => {
                self.fenster = Some((jetzt, 1));
                true
            }
        }
    }

    /// The end of the session: what waits is read once more, then the listener and every open connection are closed; the counters stay
    /// (point 10). `true` the first time only.
    pub(crate) fn schliessen(&mut self, jetzt: i64) -> bool {
        if self.hoerer.is_none() {
            return false;
        }
        self.abfragen(jetzt);
        self.hoerer = None;
        self.offen.clear();
        true
    }

    /// The line on stderr at the end of the session (point 10): the sums, never a key and never a content.
    pub(crate) fn ende_zeile(&self, kennung: &str) -> String {
        format!(
            "wb-dienst: gate {kennung} angenommen {} verworfen {}",
            self.zaehler.angenommen(),
            self.zaehler.verworfen()
        )
    }
}

/// Removes `<kennung>/gate.sock` below the socket folder, only through descriptors (section 18 point 1, `loeschen.rs`): the folder of
/// the session is opened without following a link, the entry is removed without following one. A refused name does nothing.
#[cfg(unix)]
fn entfernen(wurzel: std::os::fd::BorrowedFd<'_>, kennung: &str) {
    use std::os::fd::AsFd;
    if !crate::loeschen::sitzungsname_gut(kennung) {
        return;
    }
    if let Ok(ordner) = rustix::fs::openat(
        wurzel,
        kennung,
        crate::loeschen::ORDNER_OFFEN,
        rustix::fs::Mode::empty(),
    ) {
        crate::loeschen::datei_entfernen(ordner.as_fd(), SOCKET_NAME);
    }
}

/// Point 12 (review of the maintainers, point 5): the decisions without a query of the system, so this case runs on every system and is built for
/// the Windows target too.
#[cfg(test)]
mod plattform {
    use super::{WINDOWS_ZEILE, mit_kanal, start_zeile};

    /// The lines of one start of the service with `sitzungen` starts of `Starten`, by the decisions of the service: the line of the start,
    /// then per session a channel or nothing (a session without a channel writes no line).
    fn zeilen(windows: bool, gate_kanal: bool, sitzungen: usize) -> (Vec<&'static str>, usize) {
        let zeilen: Vec<&str> = start_zeile(windows, gate_kanal).into_iter().collect();
        let kanaele = (0..sitzungen)
            .filter(|_| mit_kanal(windows, gate_kanal))
            .count();
        (zeilen, kanaele)
    }

    #[test]
    fn unter_windows_genau_eine_zeile_bei_zwei_sitzungen_und_kein_kanal() {
        assert_eq!(zeilen(true, true, 2), (vec![WINDOWS_ZEILE], 0));
        assert_eq!(zeilen(true, false, 2), (vec![], 0));
        assert_eq!(zeilen(false, true, 2), (vec![], 2));
        assert_eq!(zeilen(false, false, 2), (vec![], 0));
        assert_eq!(
            WINDOWS_ZEILE,
            "wb-dienst: gate-kanal unter Windows nicht gebaut"
        );
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};

    /// The expected `gate.vor` lines on stderr of the cases G-24 to G-31 of contract `gate` (without their `\n`), with the harness of each.
    fn faelle() -> Vec<(String, Option<String>)> {
        let ordner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/gate/faelle");
        let mut zeilen = Vec::new();
        for n in 24..=31 {
            let text = std::fs::read_to_string(ordner.join(format!("g-{n}.json"))).expect("case");
            let fall: Value = serde_json::from_str(&text).expect("json");
            for probe in fall["proben"].as_array().expect("probes") {
                let stderr = probe["erwartet"]["stderr"].as_str().expect("stderr");
                if let Some(zeile) = stderr.strip_suffix('\n') {
                    let wert: Value = serde_json::from_str(zeile).expect("line");
                    let harness = wert["harness"].as_str().map(str::to_owned);
                    zeilen.push((zeile.to_owned(), harness));
                }
            }
        }
        zeilen
    }

    const START: &str = r#"{"aktionsname":"gate.start","ergebnis":"gesehen","fassung":1,"grund":null,"harness":"copilot","werkzeug":null,"werkzeugklasse":null}"#;
    const NACH: &str = r#"{"aktionsname":"gate.nach","ergebnis":"gesehen","fassung":1,"grund":null,"harness":"copilot","werkzeug":null,"werkzeugklasse":null}"#;
    const ZEILE_LESEN: &str = r#"{"aktionsname":"gate.vor","ergebnis":"erlaubt","fassung":1,"grund":null,"harness":"copilot","werkzeug":"view","werkzeugklasse":"lesen"}"#;

    fn s(zeile: &str, harness: &str) -> Option<String> {
        schluessel(zeile.as_bytes(), harness)
    }

    /// A line of the form with the given values (each a JSON text), in the canonical spelling.
    fn zeile(
        aktion: &str,
        ergebnis: &str,
        grund: &str,
        harness: &str,
        werkzeug: &str,
        klasse: &str,
    ) -> String {
        format!(
            r#"{{"aktionsname":{aktion},"ergebnis":{ergebnis},"fassung":1,"grund":{grund},"harness":{harness},"werkzeug":{werkzeug},"werkzeugklasse":{klasse}}}"#
        )
    }

    #[test]
    fn die_zeilen_der_faelle_g24_bis_g31_gelten_nur_mit_dem_harness_der_sitzung() {
        let zeilen = faelle();
        assert_eq!(
            zeilen.len(),
            23,
            "the lines of G-24 to G-30 (G-31 has none)"
        );
        for (z, harness) in &zeilen {
            match harness {
                Some(h) => {
                    assert!(s(z, h).is_some(), "{z}");
                    for anderer in ["copilot", "pi", "opencode", "claude"] {
                        if anderer != h {
                            assert_eq!(s(z, anderer), None, "{z} with {anderer}");
                        }
                    }
                }
                // `harness` null: only with `fehler`, valid in every session
                None => {
                    for h in ["copilot", "pi", "opencode", "claude"] {
                        assert!(s(z, h).is_some(), "{z} with {h}");
                    }
                }
            }
        }
        for z in [START, NACH] {
            assert!(s(z, "copilot").is_some(), "{z}");
            assert_eq!(s(z, "pi"), None, "{z}");
            assert_eq!(s(z, "opencode"), None, "{z}");
        }
    }

    #[test]
    fn die_schluessel_mit_strich_fuer_null() {
        assert_eq!(
            s(ZEILE_LESEN, "copilot").as_deref(),
            Some("gate.vor erlaubt - lesen")
        );
        assert_eq!(s(NACH, "copilot").as_deref(), Some("gate.nach gesehen - -"));
        assert_eq!(
            s(START, "copilot").as_deref(),
            Some("gate.start gesehen - -")
        );
        let z = zeile(
            r#""gate.vor""#,
            r#""abgelehnt""#,
            r#""gate.pfad_ausserhalb""#,
            r#""pi""#,
            r#""write""#,
            r#""schreiben""#,
        );
        assert_eq!(
            s(&z, "pi").as_deref(),
            Some("gate.vor abgelehnt gate.pfad_ausserhalb schreiben")
        );
        let z = zeile(
            r#""gate.vor""#,
            r#""fehler""#,
            r#""gate.intern""#,
            "null",
            "null",
            "null",
        );
        assert_eq!(
            s(&z, "pi").as_deref(),
            Some("gate.vor fehler gate.intern -")
        );
    }

    #[test]
    fn nur_ascii_genau_sieben_schluessel_keiner_doppelt() {
        // not ASCII (a valid JSON text with a non-ASCII byte in a value)
        let z = ZEILE_LESEN.replace("view", "v\u{e4}w");
        assert_eq!(s(&z, "copilot"), None);
        // a key less, a key more, a key renamed
        let weniger = ZEILE_LESEN.replace(r#","werkzeugklasse":"lesen""#, "");
        assert_eq!(s(&weniger, "copilot"), None);
        let mehr = ZEILE_LESEN.replace(r#"{"aktionsname""#, r#"{"a":1,"aktionsname""#);
        assert_eq!(s(&mehr, "copilot"), None);
        let anders = ZEILE_LESEN.replace(r#""grund":null"#, r#""grunt":null"#);
        assert_eq!(s(&anders, "copilot"), None);
        // a doubled key: eight members in the text, seven in the value
        let doppelt = ZEILE_LESEN.replace(r#""fassung":1,"#, r#""fassung":1,"fassung":1,"#);
        assert_eq!(s(&doppelt, "copilot"), None);
        // no object, no JSON, empty
        for z in ["[]", "1", "null", "{", ""] {
            assert_eq!(s(z, "copilot"), None, "{z}");
        }
        assert!(s(ZEILE_LESEN, "copilot").is_some());
    }

    #[test]
    fn nur_die_kanonische_schreibung() {
        for z in [
            ZEILE_LESEN.replace(r#","grund""#, r#", "grund""#),
            ZEILE_LESEN.replace(r#""fassung":1"#, r#""fassung" :1"#),
            format!(" {ZEILE_LESEN}"),
            format!("{ZEILE_LESEN} "),
            format!("{ZEILE_LESEN}\r"),
            ZEILE_LESEN.replace(r#""fassung":1"#, r#""fassung":1.0"#),
            // `e` written as a JSON escape (backslash, `u0065`)
            ZEILE_LESEN.replace("view", &format!("vi{}u0065w", '\\')),
            // the keys not sorted
            ZEILE_LESEN.replace(
                r#""aktionsname":"gate.vor","ergebnis":"erlaubt""#,
                r#""ergebnis":"erlaubt","aktionsname":"gate.vor""#,
            ),
        ] {
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
    }

    #[test]
    fn fassung_genau_1_und_aktionsname_aus_der_menge() {
        for f in ["2", "0", "\"1\"", "true", "null", "-1"] {
            let z = ZEILE_LESEN.replace(r#""fassung":1"#, &format!(r#""fassung":{f}"#));
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        for a in ["gate.vorher", "gate.ende", "Gate.vor", "gate", ""] {
            let z = ZEILE_LESEN.replace("gate.vor", a);
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        let z = ZEILE_LESEN.replace(r#""gate.vor""#, "null");
        assert_eq!(s(&z, "copilot"), None);
    }

    #[test]
    fn ergebnis_und_grund_der_art_nach() {
        let vor = |ergebnis: &str, grund: &str, werkzeug: &str, klasse: &str| {
            zeile(
                r#""gate.vor""#,
                ergebnis,
                grund,
                r#""copilot""#,
                werkzeug,
                klasse,
            )
        };
        // erlaubt only with grund null
        assert!(
            s(
                &vor(r#""erlaubt""#, "null", r#""bash""#, r#""shell""#),
                "copilot"
            )
            .is_some()
        );
        let mit_grund = vor(
            r#""erlaubt""#,
            r#""gate.argumente""#,
            r#""bash""#,
            r#""shell""#,
        );
        assert_eq!(s(&mit_grund, "copilot"), None);
        // abgelehnt with every code of the kind "Ablehnung", never with one of the kind "Fehler" or with null
        for g in ABLEHNUNG.iter().filter(|g| **g != UNBEKANNT) {
            let z = vor(
                r#""abgelehnt""#,
                &format!(r#""{g}""#),
                r#""bash""#,
                r#""shell""#,
            );
            assert!(s(&z, "copilot").is_some(), "{z}");
        }
        // the refusal of a commit without hooks (stage 9a of the gate) is a code of the kind "Ablehnung"
        let ohne_hooks = vor(
            r#""abgelehnt""#,
            r#""gate.commit_no_verify""#,
            r#""bash""#,
            r#""shell""#,
        );
        assert!(s(&ohne_hooks, "copilot").is_some(), "{ohne_hooks}");
        for g in FEHLER {
            let z = vor(
                r#""abgelehnt""#,
                &format!(r#""{g}""#),
                r#""bash""#,
                r#""shell""#,
            );
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        assert_eq!(
            s(
                &vor(r#""abgelehnt""#, "null", r#""bash""#, r#""shell""#),
                "copilot"
            ),
            None
        );
        assert_eq!(
            s(
                &vor(
                    r#""abgelehnt""#,
                    r#""gate.anders""#,
                    r#""bash""#,
                    r#""shell""#
                ),
                "copilot"
            ),
            None
        );
        // fehler with every code of the kind "Fehler", never with one of the kind "Ablehnung"
        for g in FEHLER {
            let z = vor(r#""fehler""#, &format!(r#""{g}""#), "null", "null");
            assert!(s(&z, "copilot").is_some(), "{z}");
        }
        for g in ABLEHNUNG {
            let z = vor(r#""fehler""#, &format!(r#""{g}""#), "null", "null");
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        assert_eq!(
            s(&vor(r#""fehler""#, "null", "null", "null"), "copilot"),
            None
        );
        // `gesehen` belongs to start and end, never to `gate.vor`; start and end know nothing else
        assert_eq!(
            s(&vor(r#""gesehen""#, "null", "null", "null"), "copilot"),
            None
        );
        for ergebnis in [r#""erlaubt""#, r#""fehler""#, r#""abgelehnt""#] {
            let z = NACH.replace(r#""gesehen""#, ergebnis);
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        let z = NACH.replace(r#""grund":null"#, r#""grund":"gate.frist""#);
        assert_eq!(s(&z, "copilot"), None);
        let z = START.replace(r#""werkzeug":null"#, r#""werkzeug":"bash""#);
        assert_eq!(s(&z, "copilot"), None);
        let z = START.replace(r#""werkzeugklasse":null"#, r#""werkzeugklasse":"shell""#);
        assert_eq!(s(&z, "copilot"), None);
        // a type that is no text
        let z = ZEILE_LESEN.replace(r#""erlaubt""#, "1");
        assert_eq!(s(&z, "copilot"), None);
        let z = ZEILE_LESEN.replace(r#""grund":null"#, r#""grund":5"#);
        assert_eq!(s(&z, "copilot"), None);
    }

    #[test]
    fn harness_aus_der_menge_gleich_der_sitzung_null_nur_bei_fehler() {
        for h in HARNESSE {
            let z = ZEILE_LESEN.replace(r#""copilot""#, &format!(r#""{h}""#));
            assert!(s(&z, h).is_some(), "{z}");
        }
        // a harness outside the set, even when the session says the same
        let claude = ZEILE_LESEN.replace(r#""copilot""#, r#""claude""#);
        assert_eq!(s(&claude, "claude"), None);
        // null only with `fehler`
        let null = ZEILE_LESEN.replace(r#""copilot""#, "null");
        assert_eq!(s(&null, "copilot"), None);
        assert_eq!(s(&NACH.replace(r#""copilot""#, "null"), "copilot"), None);
        let z = ZEILE_LESEN.replace(r#""copilot""#, "5");
        assert_eq!(s(&z, "copilot"), None);
    }

    #[test]
    fn werkzeugklasse_aus_der_menge_null_genau_bei_fehler_unbekannt_und_gesehen() {
        for k in KLASSEN {
            let werkzeug = if k == "mcp" { "null" } else { r#""bash""# };
            let z = zeile(
                r#""gate.vor""#,
                r#""erlaubt""#,
                "null",
                r#""copilot""#,
                werkzeug,
                &format!(r#""{k}""#),
            );
            assert!(s(&z, "copilot").is_some(), "{z}");
        }
        for k in [r#""netz""#, r#""Lesen""#, r#""""#, "null"] {
            let z = ZEILE_LESEN.replace(r#""lesen""#, k);
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        // with a class where null is due
        let unbekannt = zeile(
            r#""gate.vor""#,
            r#""abgelehnt""#,
            r#""gate.werkzeug_unbekannt""#,
            r#""copilot""#,
            "null",
            r#""shell""#,
        );
        assert_eq!(s(&unbekannt, "copilot"), None);
        let fehler = zeile(
            r#""gate.vor""#,
            r#""fehler""#,
            r#""gate.frist""#,
            r#""copilot""#,
            "null",
            r#""shell""#,
        );
        assert_eq!(s(&fehler, "copilot"), None);
        let unbekannt_gut = unbekannt.replace(r#""shell""#, "null");
        assert!(s(&unbekannt_gut, "copilot").is_some());
    }

    #[test]
    fn werkzeug_null_genau_bei_fehler_unbekannt_mcp_und_gesehen() {
        // a name of 1 to 32 characters of [A-Za-z_], also capitals (the table of the gate has `Write`)
        for w in [
            "a",
            "Write",
            "str_replace_editor",
            &"a".repeat(32),
            "AskUserQuestion",
        ] {
            let z = ZEILE_LESEN.replace(r#""view""#, &format!(r#""{w}""#));
            assert!(s(&z, "copilot").is_some(), "{z}");
        }
        for w in [
            r#""""#,
            &format!(r#""{}""#, "a".repeat(33)),
            r#""web-fetch""#,
            r#""view2""#,
            r#""a b""#,
            r#""a.b""#,
            "null",
            "1",
        ] {
            let z = ZEILE_LESEN.replace(r#""view""#, w);
            assert_eq!(s(&z, "copilot"), None, "{z}");
        }
        // mcp: no tool
        let mcp = zeile(
            r#""gate.vor""#,
            r#""erlaubt""#,
            "null",
            r#""copilot""#,
            "null",
            r#""mcp""#,
        );
        assert!(s(&mcp, "copilot").is_some());
        assert_eq!(
            s(
                &mcp.replace(r#""werkzeug":null"#, r#""werkzeug":"tickets""#),
                "copilot"
            ),
            None
        );
        // fehler and unknown: no tool
        let fehler = zeile(
            r#""gate.vor""#,
            r#""fehler""#,
            r#""gate.regeln""#,
            "null",
            r#""bash""#,
            "null",
        );
        assert_eq!(s(&fehler, "copilot"), None);
        let unbekannt = zeile(
            r#""gate.vor""#,
            r#""abgelehnt""#,
            r#""gate.werkzeug_unbekannt""#,
            r#""pi""#,
            r#""list""#,
            "null",
        );
        assert_eq!(s(&unbekannt, "pi"), None);
    }

    /// Every key the closed sets of point 7 allow, each with a valid line: 5 + 7 * 5 + 1 + 5 + 2 = 48.
    fn alle_zeilen() -> Vec<String> {
        let mut alle = Vec::new();
        let q = |t: &str| format!(r#""{t}""#);
        for k in KLASSEN {
            let w = if k == "mcp" {
                "null".to_owned()
            } else {
                q("bash")
            };
            alle.push(zeile(
                &q("gate.vor"),
                &q("erlaubt"),
                "null",
                &q("copilot"),
                &w,
                &q(k),
            ));
            for g in ABLEHNUNG.iter().filter(|g| **g != UNBEKANNT) {
                alle.push(zeile(
                    &q("gate.vor"),
                    &q("abgelehnt"),
                    &q(g),
                    &q("copilot"),
                    &w,
                    &q(k),
                ));
            }
        }
        alle.push(zeile(
            &q("gate.vor"),
            &q("abgelehnt"),
            &q(UNBEKANNT),
            &q("copilot"),
            "null",
            "null",
        ));
        for g in FEHLER {
            alle.push(zeile(
                &q("gate.vor"),
                &q("fehler"),
                &q(g),
                "null",
                "null",
                "null",
            ));
        }
        alle.push(START.to_owned());
        alle.push(NACH.to_owned());
        alle
    }

    /// Point 10, "Größe in `Zustand`" (review of the maintainers, point 2): the largest `dienst.gate` stays far below the limit of a frame (section 8
    /// point 20, `zustand_zu_gross`). 519 sessions with all 53 keys, every number at 2^64 − 1 (also `zuletzt`, 20 digits), identifiers
    /// with nine digits: at most 1 866 334 bytes in the compact form, and below `RAHMEN_MAX` also in the form of the frames.
    #[test]
    fn das_groesste_dienst_gate_bleibt_weit_unter_der_rahmengrenze() {
        let alle = alle_zeilen();
        let mut z = Zaehler::default();
        for zeile in &alle {
            let k = s(zeile, "copilot").expect("valid");
            z.schluessel.insert(k, u64::MAX);
        }
        assert_eq!(z.schluessel.len(), 53, "the closed sets give 53 keys");
        let laengster = z.schluessel.keys().map(String::len).max();
        assert_eq!(
            laengster,
            Some(53),
            "gate.vor abgelehnt gate.push_git_config_env schreiben"
        );
        z.flut = u64::MAX;
        z.form = u64::MAX;
        z.frist = u64::MAX;
        z.fremd = u64::MAX;
        let mut eintrag = z.json();
        eintrag["zuletzt"] = json!(u64::MAX);
        let mut gate = Map::new();
        for n in 0..519_u32 {
            gate.insert(format!("s-{}", 999_999_999 - n), eintrag.clone());
        }
        let wert = json!({"gate": gate});
        let kompakt = serde_json::to_vec(&wert).expect("json").len();
        assert!(kompakt <= 1_866_334, "{kompakt} bytes");
        // the frame of the state as the viewer gets it; not the short frame instead of it (that holds no counters)
        let rahmen = crate::betrachter::json_rahmen(crate::rahmen::A_ZUSTAND, &wert).len();
        assert!(rahmen > kompakt, "{rahmen} bytes: the short frame");
        assert!(
            rahmen * 5 < rasterauszug::RAHMEN_MAX,
            "{rahmen} bytes against {}",
            rasterauszug::RAHMEN_MAX
        );
    }

    #[test]
    fn die_lesegrenze() {
        // 200 bytes and `\n` pass the limit (judged by the form after it); 201 without `\n` do not
        // fixed numbers, not the constants: a wider limit must turn this case red
        assert_eq!((ZEILE_MAX, LESEN_MAX), (200, 201));
        let mut zweihundert = vec![b'a'; 200];
        zweihundert.push(b'\n');
        assert_eq!(lesung(&zweihundert), Lesung::Zeile(&[b'a'; 200][..]));
        assert_eq!(lesung(&[b'a'; 201]), Lesung::Ungueltig);
        assert_eq!(lesung(&[b'a'; 200]), Lesung::Weiter);
        assert_eq!(lesung(b""), Lesung::Weiter);
        // the line ends with the first `\n`; the rest is not judged (review of the maintainers, point 1)
        assert_eq!(lesung(b"ab\ncd"), Lesung::Zeile(&b"ab"[..]));
        assert_eq!(lesung(b"\n"), Lesung::Zeile(&b""[..]));
    }

    #[test]
    fn die_zaehler_bleiben_bei_der_hoechsten_zahl_stehen() {
        let mut z = Zaehler {
            form: u64::MAX,
            ..Zaehler::default()
        };
        z.zaehlen(Schluss::Form, "copilot", 1);
        assert_eq!(z.form, u64::MAX);
        z.schluessel
            .insert("gate.nach gesehen - -".to_owned(), u64::MAX);
        z.zaehlen(Schluss::Zeile(NACH.as_bytes().to_vec()), "copilot", 7);
        assert_eq!(z.schluessel["gate.nach gesehen - -"], u64::MAX);
        assert_eq!(z.zuletzt, Some(7));
        z.zaehlen(Schluss::Zeile(START.as_bytes().to_vec()), "copilot", 8);
        assert_eq!(z.angenommen(), u64::MAX, "the sum stands still too");
        assert_eq!(z.verworfen(), u64::MAX);
        z.flut = 2;
        z.form = 3;
        z.frist = 4;
        z.fremd = 5;
        assert_eq!(z.verworfen(), 14);
        z.schluessel.clear();
        z.zaehlen(Schluss::Zeile(START.as_bytes().to_vec()), "copilot", 9);
        z.zaehlen(Schluss::Zeile(START.as_bytes().to_vec()), "copilot", 10);
        z.zaehlen(Schluss::Zeile(NACH.as_bytes().to_vec()), "copilot", 11);
        assert_eq!(z.angenommen(), 3);
        z.zaehlen(Schluss::Frist, "copilot", 12);
        assert_eq!(
            (z.frist, z.zuletzt),
            (5, Some(11)),
            "only a valid line sets zuletzt"
        );
        // an invalid line counts under `form`
        z.zaehlen(Schluss::Zeile(b"x".to_vec()), "copilot", 13);
        assert_eq!(z.form, 4);
    }

    // ------------------------------------------------------------------------------------------- sockets

    /// A throw-away folder of this test only: the socket folder with one session folder `s-1`.
    struct Wegwerf(std::path::PathBuf);

    impl Wegwerf {
        fn neu(name: &str) -> Self {
            let pfad = std::env::temp_dir().join(format!("dg-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&pfad);
            std::fs::create_dir_all(pfad.join("s-1")).expect("folder");
            Self(pfad)
        }

        fn wurzel(&self) -> std::os::fd::OwnedFd {
            rustix::fs::open(
                &self.0,
                crate::loeschen::ORDNER_OFFEN,
                rustix::fs::Mode::empty(),
            )
            .expect("open")
        }

        fn kanal(&self) -> Gatekanal {
            use std::os::fd::AsFd;
            Gatekanal::anlegen(self.wurzel().as_fd(), "s-1", &self.0.join("s-1"), "copilot")
                .expect("binds")
        }

        fn sock(&self) -> std::path::PathBuf {
            self.0.join("s-1").join(SOCKET_NAME)
        }
    }

    impl Drop for Wegwerf {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn senden(w: &Wegwerf, bytes: &[u8]) -> UnixStream {
        let mut c = UnixStream::connect(w.sock()).expect("connect");
        std::io::Write::write_all(&mut c, bytes).expect("write");
        c
    }

    fn zeile_n(z: &str) -> Vec<u8> {
        let mut b = z.as_bytes().to_vec();
        b.push(b'\n');
        b
    }

    /// The throw-away folder leaves nothing behind in the temporary folder: after the drop the folder with its socket is gone.
    #[test]
    fn der_wegwerfordner_ist_nach_dem_ende_weg() {
        let w = Wegwerf::neu("weg");
        let g = w.kanal();
        let pfad = w.0.clone();
        assert!(w.sock().exists());
        drop(g);
        drop(w);
        assert!(!pfad.exists(), "{} is left", pfad.display());
    }

    #[test]
    fn anlegen_mit_0600_und_ein_scheitern_haelt_nichts_auf_und_laesst_nichts_zurueck() {
        use std::os::fd::AsFd;
        let w = Wegwerf::neu("anlegen");
        let g = w.kanal();
        let meta = std::fs::symlink_metadata(w.sock()).expect("exists");
        assert!(meta.file_type().is_socket());
        assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
        drop(g);
        // the name is taken: no channel, and what was at the name is gone through the descriptors
        assert!(
            Gatekanal::anlegen(w.wurzel().as_fd(), "s-1", &w.0.join("s-1"), "copilot").is_none()
        );
        assert!(std::fs::symlink_metadata(w.sock()).is_err(), "removed");
        // a path longer than 100 bytes: no channel
        let lang = w.0.join("x".repeat(100));
        assert!(Gatekanal::anlegen(w.wurzel().as_fd(), "s-1", &lang, "copilot").is_none());
    }

    #[test]
    fn entfernen_nur_im_ordner_der_sitzung_und_nur_mit_ihrem_namen() {
        use std::os::fd::AsFd;
        let w = Wegwerf::neu("entfernen");
        std::fs::write(w.sock(), b"x").expect("file");
        // a name that is no session folder does nothing
        entfernen(w.wurzel().as_fd(), "anders");
        assert!(w.sock().exists());
        std::fs::create_dir(w.0.join("anders")).expect("folder");
        std::fs::write(w.0.join("anders").join(SOCKET_NAME), b"x").expect("file");
        entfernen(w.wurzel().as_fd(), "anders");
        assert!(w.0.join("anders").join(SOCKET_NAME).exists());
        entfernen(w.wurzel().as_fd(), "s-1");
        assert!(!w.sock().exists());
        assert!(w.0.join("s-1").is_dir(), "the folder stays");
    }

    #[test]
    fn gueltige_und_ungueltige_verbindungen_werden_gezaehlt() {
        let w = Wegwerf::neu("zaehlen");
        let mut g = w.kanal();
        drop(senden(&w, &zeile_n(ZEILE_LESEN)));
        drop(senden(&w, &zeile_n(NACH)));
        // the rest after the first `\n` in the same write is not judged (review of the maintainers, point 1)
        let mut mit_rest = zeile_n(NACH);
        mit_rest.extend_from_slice(b"rest");
        drop(senden(&w, &mit_rest));
        // the end before `\n`, also without a byte; an empty line; a line with white space
        drop(senden(&w, ZEILE_LESEN.as_bytes()));
        drop(senden(&w, b""));
        drop(senden(&w, b"\n"));
        drop(senden(&w, &zeile_n(&ZEILE_LESEN.replace(',', ", "))));
        g.abfragen(5);
        assert!(g.offen.is_empty());
        let j = g.zaehler.json();
        assert_eq!(
            j,
            json!({"zaehler": {"gate.nach gesehen - -": 2, "gate.vor erlaubt - lesen": 1},
                   "verworfen": {"flut": 0, "form": 4, "frist": 0, "fremd": 0}, "zuletzt": 5})
        );
        assert_eq!(
            g.ende_zeile("s-1"),
            "wb-dienst: gate s-1 angenommen 3 verworfen 4"
        );
        assert!(g.schliessen(6));
        assert!(!g.schliessen(7), "once only");
        assert!(
            UnixStream::connect(w.sock()).is_err(),
            "the listener is closed"
        );
        assert_eq!(g.zaehler.angenommen(), 3, "the counters stay");
    }

    #[test]
    fn nie_mehr_als_201_byte_und_ohne_zeilenende_ungueltig() {
        let w = Wegwerf::neu("grenze");
        let mut g = w.kanal();
        // 201 bytes without `\n` on an open connection: closed at once, nothing more is read
        let c = senden(&w, &[b'a'; 201]);
        g.abfragen(0);
        assert_eq!(g.zaehler.form, 1);
        assert!(g.offen.is_empty(), "closed at once");
        drop(c);
        // 200 bytes without `\n` wait for more
        let mut c = senden(&w, &[b'a'; 200]);
        g.abfragen(1);
        assert_eq!((g.offen.len(), g.zaehler.form), (1, 1));
        std::io::Write::write_all(&mut c, b"\n").expect("write");
        g.abfragen(2);
        assert_eq!(
            (g.offen.len(), g.zaehler.form),
            (0, 2),
            "200 bytes and the line end: judged by the form"
        );
        // a valid line in pieces over several turns
        let mut c = senden(&w, &ZEILE_LESEN.as_bytes()[..10]);
        g.abfragen(1);
        assert_eq!(g.offen.len(), 1);
        assert_eq!(g.offen[0].puffer.len(), 10);
        std::io::Write::write_all(&mut c, &zeile_n(ZEILE_LESEN)[10..]).expect("write");
        g.abfragen(2);
        assert!(g.offen.is_empty());
        assert_eq!(g.zaehler.angenommen(), 1);
    }

    #[test]
    fn die_frist_von_1000_ms_ueber_die_uhr() {
        let w = Wegwerf::neu("frist");
        let mut g = w.kanal();
        let _c = senden(&w, b"{");
        g.abfragen(100);
        g.abfragen(1099);
        assert_eq!(g.offen.len(), 1, "still open at 999 ms");
        assert_eq!(g.zaehler.frist, 0);
        g.abfragen(1100);
        assert!(g.offen.is_empty());
        assert_eq!(g.zaehler.frist, 1);
        assert_eq!(g.zaehler.form, 0);
    }

    #[test]
    fn hoechstens_8_offen() {
        let w = Wegwerf::neu("offen");
        let mut g = w.kanal();
        let mut halten = Vec::new();
        for _ in 0..OFFEN_MAX {
            halten.push(senden(&w, b"{"));
        }
        g.abfragen(0);
        assert_eq!(g.offen.len(), OFFEN_MAX);
        halten.push(senden(&w, &zeile_n(NACH)));
        g.abfragen(1);
        assert_eq!(g.zaehler.flut, 1, "the ninth is closed unread");
        assert_eq!(g.zaehler.angenommen(), 0);
        assert_eq!(g.offen.len(), OFFEN_MAX);
        // one ends: there is room again
        std::io::Write::write_all(&mut halten[0], b"\n").expect("write");
        g.abfragen(2);
        assert_eq!(g.offen.len(), OFFEN_MAX - 1);
        halten.push(senden(&w, &zeile_n(NACH)));
        g.abfragen(3);
        assert_eq!(g.zaehler.angenommen(), 1);
    }

    #[test]
    fn hoechstens_16_annahmen_je_runde() {
        let w = Wegwerf::neu("runde");
        // more than 16 must wait at once, so the listener here has the larger backlog of `std` (the backlog of 16 of the channel
        // refuses the 17th under macOS and blocks it under Linux)
        let hoerer = UnixListener::bind(w.sock()).expect("bind");
        hoerer.set_nonblocking(true).expect("non-blocking");
        let mut g = Gatekanal::mit(hoerer, "copilot");
        for _ in 0..(RUNDE_MAX + 4) {
            drop(senden(&w, &zeile_n(NACH)));
        }
        g.abfragen(0);
        assert_eq!(
            g.zaehler.angenommen(),
            u64::try_from(RUNDE_MAX).expect("16")
        );
        g.abfragen(0);
        assert_eq!(
            g.zaehler.angenommen(),
            u64::try_from(RUNDE_MAX + 4).expect("20")
        );
    }

    #[test]
    fn die_101_verbindung_im_fenster_wird_verworfen_im_naechsten_gelesen() {
        let w = Wegwerf::neu("flut");
        let mut g = w.kanal();
        let mut t = 50;
        // each connection is taken before the next one: under Linux a connect beyond the backlog of 16 blocks, so a channel that
        // takes nothing must turn the case red at the first connection, not hang at the seventeenth
        for n in 1..=FENSTER_MAX {
            drop(senden(&w, &zeile_n(NACH)));
            g.abfragen(t);
            assert_eq!(g.zaehler.angenommen(), u64::from(n));
            t += 9;
        }
        assert_eq!(g.zaehler.angenommen(), 100);
        assert_eq!(g.zaehler.flut, 0);
        // the window began at 50: at 1049 it still holds
        drop(senden(&w, &zeile_n(NACH)));
        g.abfragen(1049);
        assert_eq!((g.zaehler.angenommen(), g.zaehler.flut), (100, 1));
        // at 1050 a new window begins
        drop(senden(&w, &zeile_n(NACH)));
        g.abfragen(1050);
        assert_eq!((g.zaehler.angenommen(), g.zaehler.flut), (101, 1));
        // and holds 100 again
        for n in 1..FENSTER_MAX {
            drop(senden(&w, &zeile_n(NACH)));
            g.abfragen(1050);
            assert_eq!(g.zaehler.angenommen(), 101 + u64::from(n));
        }
        drop(senden(&w, &zeile_n(NACH)));
        g.abfragen(2049);
        assert_eq!((g.zaehler.angenommen(), g.zaehler.flut), (200, 2));
    }

    #[test]
    fn eine_fremde_uid_wird_ungelesen_geschlossen() {
        let w = Wegwerf::neu("fremd");
        let mut g = w.kanal();
        g.messen = |_| Some(u32::MAX - 7);
        drop(senden(&w, &zeile_n(NACH)));
        g.abfragen(0);
        g.messen = |_| None;
        drop(senden(&w, &zeile_n(NACH)));
        g.abfragen(0);
        assert_eq!(g.zaehler.fremd, 2);
        assert_eq!(g.zaehler.angenommen(), 0);
        assert!(g.offen.is_empty());
        // the own uid, measured for real
        g.messen = uid_messen;
        drop(senden(&w, &zeile_n(NACH)));
        g.abfragen(0);
        assert_eq!(g.zaehler.angenommen(), 1);
        assert_eq!(g.zaehler.json()["verworfen"]["fremd"], json!(2));
    }

    /// The codes of the gate by kind, read as text from the table test of `crates/gate/src/code.rs` (contract `gate`, section
    /// 6.2): each row is `(Code::…, "<name>", "<grund>", <rc copilot>, <rc wb>)`, on one or more lines; rc 0 in the format
    /// `copilot` is a refusal (`deny`), rc 2 an error. `None` when the table cannot be found or a row has another form.
    fn codes_des_gate(text: &str) -> Option<(Vec<String>, Vec<String>)> {
        let start = text.find("fn tabelle_des_vertrags")?;
        let rest = &text[start..];
        let anfang = rest.find("let zeilen = [")?;
        let ende = rest[anfang..].find("];")? + anfang;
        let (mut ablehnung, mut fehler) = (Vec::new(), Vec::new());
        for zeile in rest[anfang..ende].split("Code::").skip(1) {
            let teile: Vec<&str> = zeile.split('"').collect();
            let [_, name, _, _, zahlen, ..] = teile.as_slice() else {
                return None;
            };
            let copilot = zahlen.trim_start_matches(',').split(',').next()?.trim();
            match copilot {
                "0" => ablehnung.push((*name).to_owned()),
                "2" => fehler.push((*name).to_owned()),
                _ => return None,
            }
        }
        Some((ablehnung, fehler))
    }

    /// Whether the lists of the channel hold the same codes as the gate, per kind, in any order.
    fn gleiche_codes(
        gate: &(Vec<String>, Vec<String>),
        ablehnung: &[&str],
        fehler: &[&str],
    ) -> bool {
        let menge = |l: &[&str]| {
            l.iter()
                .map(|c| (*c).to_owned())
                .collect::<std::collections::BTreeSet<_>>()
        };
        let menge_gate =
            |l: &[String]| l.iter().cloned().collect::<std::collections::BTreeSet<_>>();
        menge(ablehnung) == menge_gate(&gate.0) && menge(fehler) == menge_gate(&gate.1)
    }

    /// ABLEHNUNG and FEHLER hold exactly the codes of the gate of each kind: a code on one side only is red. The counter-probes
    /// change a list in memory (one code missing, one code more, one code of the other kind, one code only in the gate).
    #[test]
    fn codes_gleich_dem_gate() {
        let pfad = Path::new(env!("CARGO_MANIFEST_DIR")).join("../gate/src/code.rs");
        let text = std::fs::read_to_string(&pfad).expect("code.rs of the gate");
        let gate = codes_des_gate(&text).expect("table of section 6.2 in code.rs");
        assert_eq!(gate.0.len(), 9, "{gate:?}");
        assert_eq!(gate.1.len(), 5, "{gate:?}");
        assert!(gleiche_codes(&gate, &ABLEHNUNG, &FEHLER), "{gate:?}");
        // counter-probes
        let ohne_letzten = &ABLEHNUNG[..ABLEHNUNG.len() - 1];
        assert!(!gleiche_codes(&gate, ohne_letzten, &FEHLER));
        let mut mehr = ABLEHNUNG.to_vec();
        mehr.push("gate.weiterer_code");
        assert!(!gleiche_codes(&gate, &mehr, &FEHLER));
        let mut getauscht = ABLEHNUNG.to_vec();
        getauscht.push(FEHLER[0]);
        assert!(!gleiche_codes(&gate, &getauscht, &FEHLER[1..]));
        let mut fremd = gate.clone();
        fremd.0.push("gate.nur_im_gate".to_owned());
        assert!(!gleiche_codes(&fremd, &ABLEHNUNG, &FEHLER));
        // a table in another form is no answer
        assert_eq!(codes_des_gate("fn andere() {}"), None);
        assert_eq!(
            codes_des_gate(
                r#"fn tabelle_des_vertrags() { let zeilen = [(Code::X, "gate.x", "Grund", 7, 1)]; }"#
            ),
            None
        );
    }
}

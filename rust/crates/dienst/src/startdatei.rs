//! The start file (contract section 3, DI1): one JSON object that says everything the service needs. Every error is an exit
//! code 2 with one line on stderr; nothing is started and nothing is left behind. A start file that others could write is exit
//! code 6 (`DI1a`): under Linux and macOS `eigner.rs`, under Windows the module `startdatei_eigner` of `sys/windows.rs`.

use std::io::Read;
use std::path::Path;

use serde_json::{Map, Value};
use zustandskern::Sitzungskern;

use crate::fehler::StartFehler;

#[cfg(unix)]
pub(crate) mod eigner;

/// The most bytes of the start file.
pub const MAX_START: usize = 1_048_576;
/// The most bytes of the path of the socket (the limit of `sun_path` on the Mac).
pub const SOCKET_PFAD_MAX: usize = 100;
/// The hard upper bound of the queue of a viewer in bytes (DI5), and the largest value of `warteschlange_max`.
pub const WARTESCHLANGE_MAX: usize = 33_554_432;
/// The fewest columns of a session. The one place in the service: the carrier says it, the start file and the events of the
/// view follow it (decision of 20.11.2026).
pub const KLEINSTE_SPALTEN: usize = traeger::SPALTEN_MIN;

/// The keys on the top level of the start file; every other key is invalid.
const OBERSTE_SCHLUESSEL: [&str; 11] = [
    "socket",
    "betrachter",
    "kind",
    "groesse",
    "ruecklauf",
    "deflate",
    "pruefmodus",
    "anfang",
    "warteschlange_max",
    "lauf",
    "lokal",
];

/// The most raster numbers of the sessions of `Starten` at the same time (DI12 point 4, P25): the number is one byte in the raster
/// frame (RA), 0 is the session of `kind`. A raster number is used again once its session has ended and no viewer subscribes it.
pub const NUMMER_MAX: usize = 255;
/// The most identifiers `s-<n>` that `Starten` hands out in one run (DI12 point 4, P25): nine digits, the form `^s-[0-9]{1,9}$` that
/// the target lists and the runners check. An identifier is never used again; at a million starts a day it lasts over 2700 years.
pub const KENNUNG_MAX: usize = 999_999_999;
/// The most ended sessions of `Starten` the `Sitzungsliste` holds (DI12 point 5, P26, Projektentscheid, 23.11.2026): a later end that raises the
/// count above it takes the entry out that ended longest ago and that no viewer subscribes.
pub const BEENDET_MAX: usize = 256;

/// The key `lauf` of the start file (DI12): what `Starten` needs. The paths come from here and from nowhere else.
#[derive(Debug, Clone, PartialEq)]
pub struct Lauf {
    /// The program of every started session (absolute); its `argv` is `[programm, <start.json>]`.
    pub programm: String,
    /// The environment of every started child: exactly these variables.
    pub env: Vec<(String, String)>,
    /// Columns and rows of the PTY of a started session.
    pub groesse: (usize, usize),
    /// The path of the settings file (absolute).
    pub einstellungen: String,
    /// The folder of the session folders of the started program (absolute), optional: a number whose entry
    /// `<sitzungen>/s-<n>` still exists is not handed out again (DI12 point 13).
    pub sitzungen: Option<String>,
    /// The folder of the target lists of the sessions (optional, absolute): a number whose entry `<ziellisten>/s-<n>.zielliste.json` still
    /// exists is not handed out again either (DI12 point 15).
    pub ziellisten: Option<String>,
    /// The folder of the runtime of the sessions (optional, absolute): a number whose socket folder `<laufzeit>/s-<n>` still exists is not
    /// handed out again either (DI12 point 15).
    pub laufzeit: Option<String>,
    /// The marker file of a trial run (optional, absolute path, DI12 point 14): read once at the start of the service.
    pub marker_datei: Option<String>,
    /// The folder of the count of the markers (optional, absolute path, from the start file, DI12 point 14).
    pub marker_ordner: Option<String>,
    /// The most identifiers `Starten` hands out; [`KENNUNG_MAX`] unless the start file lowers it (test mode only).
    pub nummer_max: usize,
    /// The most raster numbers at the same time; [`NUMMER_MAX`] unless the start file lowers it (test mode only).
    pub rahmen_max: usize,
    /// The most ended sessions in the list; [`BEENDET_MAX`] unless the start file lowers it (test mode only).
    pub beendet_max: usize,
    /// Where the decision point is and who it must be (addendum "Kanal zur Stelle (L6, Nr. 98)"), optional: without it
    /// there is no channel and every `Freigabe` on the local way is `stelle_nicht_erreichbar`.
    pub stelle: Option<crate::stelle::Ort>,
    /// The file of the Bestand (optional, absolute path, Nachtrag 26.11.2026, DI-L5 point 3): the list of the sessions across a restart.
    pub bestand: Option<String>,
    /// The folder of the conversations of the harnesses (optional, absolute path, Nachtrag 27.11.2026, DI-E4 point 2 and DI12 point 15):
    /// `Loeschen` removes `<gespraeche>/<kennung>`, and a number whose entry `<gespraeche>/s-<n>` exists is not handed out again.
    pub gespraeche: Option<String>,
    /// The file of the Firmenvorgabe (optional, absolute path, Nachtrag 27.11.2026, DI-E1 point 2): read once at the start (DI-E2). Without it
    /// there is no Firmenvorgabe and no admin.
    pub firmenvorgabe: Option<String>,
    /// The socket of the writing helper (optional, absolute path, Nachtrag 27.11.2026, DI-E1 point 2): without it every change of the
    /// Firmenvorgabe ends with `firmenvorgabe.helfer_nicht_erreichbar`.
    pub vorgabe_helfer: Option<String>,
    /// The folder of the chain of contract 5 (optional, absolute path, Nachtrag 04.12.2026, DI-P3): the service writes the lines
    /// `vorgabe.geladen` and `vorgabe.abgelehnt` there (source `vorgabe`). With `firmenvorgabe` and without it, the Firmenvorgabe does not
    /// count (`firmenvorgabe.protokoll`, fail closed).
    pub protokoll: Option<String>,
    /// The date of the green trial run of the containment (`YYYY-MM-DD`, optional, Nachtrag "Seite Aufsicht", 27.11.2026).
    pub einschluss_probelauf: Option<String>,
    /// The date the holder was set up at the installation (`YYYY-MM-DD`, optional).
    pub halter_eingerichtet: Option<String>,
    /// The company file of contract 2 for the network targets of the origin `firma` (optional, absolute path).
    pub firmendatei: Option<String>,
    /// The deadline of the answer to a worker start in ms (Nachtrag "Modellwahl beim Start", point 2): only the test build (feature
    /// `pruefbau`) reads the key `start_frist_ms` (1 to 330000); the delivered build refuses it, and without it the deadline is the
    /// fixed `START_FRIST` of the service.
    pub start_frist_ms: Option<u64>,
    /// The home of the user whose holder lays down the list of `copilot` (`lauf.modellwahl.heim`, optional, absolute path; Nachtrag
    /// "Modellwahl beim Start", point 3). With it the service decides the fallback of a start by the human; without it every start
    /// goes as it came.
    pub modellwahl_heim: Option<String>,
    /// The duty file of the gate (optional, absolute path, Nachtrag 08.12.2026 "Entwurfsmarkierung"): the service reads the switch
    /// `entwurfsmarkierung` from it at the start of each session. Without it the marking is off (default of A78).
    pub pflichten: Option<String>,
    /// The folder of the state of the draft marking (optional, absolute path, Nachtrag 08.12.2026 "Entwurfsmarkierung", point 1a):
    /// one file per session while its child runs and while its working folder is open. With the marking on and without this
    /// key a session does not start (`entwurf.zustand_fehlt`).
    pub entwurf: Option<String>,
    /// The most start identifiers the service keeps at once (Nachtrag 29.11.2026, `startkennung.rs`); 256 unless the start file
    /// lowers it (test mode only, 1 to 256).
    pub start_kennungen_max: usize,
    /// How long the service keeps a start identifier in milliseconds (Nachtrag "Die Start-Kennung ist Pflicht"); 300 000 unless the
    /// start file shortens it (test mode only, 1 to 300 000): a test with more than 256 starts lets the identifiers run out.
    pub start_kennungen_frist_ms: u64,
    /// A test aid only (test mode only, absolute path, Nachtrag "Gespräche unter Windows"): the file `lauf.json` that the service reads
    /// under Windows for the check of `gespraeche` instead of the one of the package; outside the test mode exit code 2.
    pub laufkonfig: Option<String>,
    /// The folder of the agents (optional, absolute path, Nachtrag 15.12.2026 "Feld `git` der Startdatei einer Sitzung", point 8): below it
    /// the service makes `<agenten>/<name>`, the empty working folder of an agent in a repository of the person (Unix). Without it a start
    /// that needs such a folder is refused (`git_agentenordner`).
    pub agenten: Option<String>,
    /// The file of the route state and the zones (optional, absolute path, Nachtrag "Routenlage (A46, A129)"): read at every
    /// `Startwahl` and every `Starten` (`routenlage.rs`). Without it every route is open, has no zone, and `Startwahl` stays as before.
    pub routenlage: Option<String>,
    /// The places of the MCP hub of a session (optional, Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 1): without it no session gets
    /// a hub and no MCP tool.
    pub mcp_hub: Option<crate::mcp_hub::HubOrt>,
}

/// What the start file says, checked.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent switches of the start file (mit_kind, deflate, pruefmodus, lauf.gate_kanal), no states of one machine"
)]
pub struct Startdatei {
    /// The folder of the socket (absolute, not `/`).
    pub ordner: String,
    /// The file name of the socket.
    pub name: String,
    /// `ordner/name`, at most [`SOCKET_PFAD_MAX`] bytes.
    pub pfad: String,
    /// The person every viewer is.
    pub person: String,
    /// The room every viewer is in.
    pub raum: String,
    /// `fenster` or `browser`.
    pub ansicht: String,
    /// The program (absolute) and its arguments.
    pub argv: Vec<String>,
    /// The environment of the child: exactly these variables.
    pub env: Vec<(String, String)>,
    /// The working directory of the child (absolute).
    pub cwd: String,
    /// Columns and rows.
    pub groesse: (usize, usize),
    /// Lines of scrollback of the carrier.
    pub ruecklauf: usize,
    /// Raw Deflate on the raster frames.
    pub deflate: bool,
    /// The frames `Uhr`, `Stumm`, `Zustand`, `Kernfehler` and the clock from outside (DI9).
    pub pruefmodus: bool,
    /// The upper bound of the queue of a viewer (DI5); below [`WARTESCHLANGE_MAX`] only in test mode.
    pub warteschlange_max: usize,
    /// The start of the core (`VT` section 3) with exactly one session.
    pub anfang: Value,
    /// The identifier of that session; empty without a first session (`mit_kind` false).
    pub sid: String,
    /// `true` if the start file has `kind` and `groesse`, so that the service starts a first session (number 0). Without it
    /// (only with `lauf`) `argv`, `env`, `cwd` and `groesse` are empty and the service starts with no session (DI12).
    pub mit_kind: bool,
    /// The key `lauf`: several sessions (DI12). `None`: the single mode.
    pub lauf: Option<Lauf>,
    /// The switch `lauf.gate_kanal` (section 22 point 1): every session of `Starten` gets the report channel of the gate. `false` when
    /// the key is missing and always without `lauf`.
    pub gate_kanal: bool,
    /// The channel name of the key `lokal` (DI-L11 point 1): the local way for viewers without the bridge, the Unix socket
    /// `ordner/<kanal>.sock` (Windows: the named pipe `\\.\pipe\<kanal>`). `None`: no local way.
    pub lokal: Option<String>,
    /// The key `kind.einschluss` (contract, section 21a point 5, Nachtrag 29.11.2026): the child of `kind` runs as an agent in the
    /// enclosure of Windows. `None`: no enclosure.
    pub einschluss: Option<Einschluss>,
}

/// The enclosure of the child of `kind` under Windows (contract `dienst`, section 21a point 5, Nachtrag 29.11.2026; contract
/// `windows-einschluss`): the app container the agent starts in and the fields of `lauf_start` at the control pipe of the platform
/// service. The identifier of the run is the identifier of the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einschluss {
    /// The name of the app container: `wb.` and 32 small hex characters.
    pub appcontainer: String,
    /// The folder key: 64 small hex characters.
    pub ordner: String,
    /// The session ports of the run: 1 to 4 different numbers from 1 to 65535.
    pub ports: Vec<u16>,
}

/// `true` when `text` is exactly `laenge` small hex characters.
fn hex_klein(text: &str, laenge: usize) -> bool {
    text.len() == laenge
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The key `kind.einschluss`: exactly `appcontainer`, `ordner` and `ports` in their forms. Valid on every system; only Windows starts
/// a child with it (the caller refuses it elsewhere).
fn einschluss_lesen(wert: &Value) -> Result<Einschluss, StartFehler> {
    let falsch = || ungueltig("kind.einschluss");
    let Some(karte) = wert.as_object().filter(|k| {
        k.len() == 3
            && ["appcontainer", "ordner", "ports"]
                .iter()
                .all(|n| k.contains_key(*n))
    }) else {
        return falsch();
    };
    let appcontainer = karte["appcontainer"].as_str().unwrap_or_default();
    let name_gut = appcontainer
        .strip_prefix("wb.")
        .is_some_and(|rest| hex_klein(rest, 32));
    let ordner = karte["ordner"].as_str().unwrap_or_default();
    let ports: Option<Vec<u16>> = karte["ports"].as_array().and_then(|liste| {
        liste
            .iter()
            .map(|p| {
                ganz(p)
                    .and_then(|n| u16::try_from(n).ok())
                    .filter(|n| *n > 0)
            })
            .collect()
    });
    let Some(ports) = ports.filter(|l| {
        (1..=4).contains(&l.len()) && l.iter().enumerate().all(|(i, p)| !l[..i].contains(p))
    }) else {
        return falsch();
    };
    if !name_gut || !hex_klein(ordner, 64) {
        return falsch();
    }
    Ok(Einschluss {
        appcontainer: appcontainer.to_owned(),
        ordner: ordner.to_owned(),
        ports,
    })
}

fn ungueltig<T>(grund: &str) -> Result<T, StartFehler> {
    Err(StartFehler::neu(
        2,
        &format!("Startdatei ungueltig: {grund}"),
    ))
}

/// A whole number that is no truth value.
fn ganz(wert: &Value) -> Option<i64> {
    wert.as_i64()
}

/// The depth of a JSON value as the contract counts it: the top level is 1, every nesting adds 1.
fn tiefe(wert: &Value) -> usize {
    let mut tiefste = 0;
    let mut stapel = vec![(wert, 1_usize)];
    while let Some((x, n)) = stapel.pop() {
        tiefste = tiefste.max(n);
        match x {
            Value::Array(liste) => stapel.extend(liste.iter().map(|v| (v, n + 1))),
            Value::Object(karte) => stapel.extend(karte.values().map(|v| (v, n + 1))),
            _ => {}
        }
    }
    tiefste
}

fn env_ok(wert: &Value) -> Option<Vec<(String, String)>> {
    let karte = wert.as_object()?;
    if karte.len() > 256 {
        return None;
    }
    let mut aus = Vec::with_capacity(karte.len());
    for (name, wert) in karte {
        let wert = wert.as_str()?;
        if name.is_empty() || name.contains('=') || name.contains('\0') || wert.contains('\0') {
            return None;
        }
        aus.push((name.clone(), wert.to_owned()));
    }
    Some(aus)
}

fn text_ok(wert: &Value, laenge_max: usize) -> Option<&str> {
    let t = wert.as_str()?;
    (!t.is_empty() && t.len() <= laenge_max && !t.contains('\0')).then_some(t)
}

/// Reads and checks the start file (exit code 2 on every error of section 3, exit code 6 when it is not safe, `DI1a`).
///
/// # Errors
/// The file is missing, unreadable, larger than [`MAX_START`] bytes, not UTF-8, not JSON, deeper than 128 levels or invalid (2); a
/// link, not a regular file, or file, folder or a parent not safe (6): by `eigner::sicher` under Linux and macOS, by the rule of
/// `sys/windows.rs` (module `startdatei_eigner`) under Windows.
pub fn lesen(pfad: &Path) -> Result<Startdatei, StartFehler> {
    #[cfg(unix)]
    {
        // DI1a: file and folder are checked at their descriptors before one byte is read; the parents count outside the test mode,
        // which the checked content says
        let offen = eigner::oeffnen(pfad, crate::sys::euid())?;
        let start = inhalt_lesen(&offen.datei)?;
        if !start.pruefmodus {
            offen.eltern_pruefen()?;
        }
        Ok(start)
    }
    // DI1a under Windows (Nachtrag "Eigner der Startdatei unter Windows"): the same order with access lists instead of modes
    #[cfg(windows)]
    {
        crate::sys::startdatei_lesen(pfad)
    }
}

fn nicht_lesbar(e: &std::io::Error) -> StartFehler {
    StartFehler::neu(2, &format!("Startdatei nicht lesbar: {}", e.kind()))
}

/// Section 3 for the bytes of `datei`: at most [`MAX_START`] bytes, UTF-8, JSON, depth and every rule (exit code 2).
pub(crate) fn inhalt_lesen(mut datei: impl Read) -> Result<Startdatei, StartFehler> {
    let mut roh = Vec::new();
    (&mut datei)
        .take(MAX_START as u64 + 1)
        .read_to_end(&mut roh)
        .map_err(|e| nicht_lesbar(&e))?;
    if roh.len() > MAX_START {
        return ungueltig_gross();
    }
    let text = std::str::from_utf8(&roh)
        .map_err(|_| StartFehler::neu(2, "Startdatei nicht lesbar: kein UTF-8"))?;
    let wert: Value = serde_json::from_str(text)
        .map_err(|_| StartFehler::neu(2, "Startdatei nicht lesbar: kein JSON"))?;
    if tiefe(&wert) > 128 {
        return Err(StartFehler::neu(
            2,
            "Startdatei ist tiefer als 128 Ebenen verschachtelt",
        ));
    }
    pruefen(&wert)
}

fn ungueltig_gross() -> Result<Startdatei, StartFehler> {
    Err(StartFehler::neu(
        2,
        "Startdatei ist groesser als 1048576 Byte",
    ))
}

/// Checks the start as a JSON value.
///
/// # Errors
/// Exit code 2 with the reason: every rule of section 3 of the contract.
pub fn pruefen(o: &Value) -> Result<Startdatei, StartFehler> {
    let Some(o) = o.as_object() else {
        return ungueltig("kein Objekt");
    };
    if let Some(k) = o.keys().find(|k| !OBERSTE_SCHLUESSEL.contains(&k.as_str())) {
        return ungueltig(&format!("unbekannter Schluessel {k}"));
    }
    let lauf_da = o.contains_key("lauf");
    let pflicht: &[&str] = if lauf_da {
        &["socket", "betrachter", "anfang"]
    } else {
        &["socket", "betrachter", "kind", "groesse", "anfang"]
    };
    for k in pflicht {
        if !o.contains_key(*k) {
            return ungueltig(&format!("Feld fehlt: {k}"));
        }
    }
    let mit_kind = o.contains_key("kind");
    if mit_kind != o.contains_key("groesse") {
        return ungueltig("kind und groesse gehoeren zusammen (beide oder keines)");
    }
    let pruefmodus = wahrheit(o.get("pruefmodus"), false)?;
    let lauf = match o.get("lauf") {
        None => None,
        Some(l) => Some(lauf_lesen(l, pruefmodus)?),
    };
    let gate_kanal = gate_kanal_lesen(o.get("lauf").and_then(|l| l.get("gate_kanal")))?;
    let (ordner, name) = socket_lesen(&o["socket"])?;
    let pfad = format!("{}/{name}", ordner.trim_end_matches('/'));
    if pfad.len() > SOCKET_PFAD_MAX {
        return ungueltig(&format!(
            "Socket-Pfad ist laenger als {SOCKET_PFAD_MAX} Byte"
        ));
    }
    let lokal = match o.get("lokal") {
        None => None,
        Some(l) => Some(lokal_lesen(l, &ordner, &name)?),
    };
    let (person, raum, ansicht) = betrachter_lesen(&o["betrachter"])?;
    let (argv, env, cwd, einschluss) = match o.get("kind") {
        Some(k) => kind_lesen(k)?,
        None => (Vec::new(), Vec::new(), String::new(), None),
    };
    let groesse = match o.get("groesse") {
        Some(g) => groesse_lesen(g)?,
        None => (0, 0),
    };
    let ruecklauf = match o.get("ruecklauf") {
        None => traeger::RUECKLAUF_VORGABE,
        Some(w) => match ganz(w).and_then(|n| usize::try_from(n).ok()) {
            Some(n) if n <= 100_000 => n,
            _ => return ungueltig("ruecklauf"),
        },
    };
    let deflate = wahrheit(o.get("deflate"), true)?;
    let warteschlange_max = match o.get("warteschlange_max") {
        None => WARTESCHLANGE_MAX,
        Some(w) => match ganz(w).and_then(|n| usize::try_from(n).ok()) {
            Some(n) if (1..=WARTESCHLANGE_MAX).contains(&n) => {
                if !pruefmodus {
                    return ungueltig("warteschlange_max nur im Pruefmodus");
                }
                n
            }
            _ => return ungueltig("warteschlange_max"),
        },
    };
    let (anfang, sid) = anfang_lesen(
        &o["anfang"],
        mit_kind.then_some(groesse),
        &person,
        lauf.is_some(),
    )?;
    Ok(Startdatei {
        ordner,
        name,
        pfad,
        person,
        raum,
        ansicht,
        argv,
        env,
        cwd,
        groesse,
        ruecklauf,
        deflate,
        pruefmodus,
        warteschlange_max,
        anfang,
        sid,
        mit_kind,
        lauf,
        gate_kanal,
        lokal,
        einschluss,
    })
}

/// `lauf.gate_kanal` (section 22 point 1): `true` or `false`, missing is `false`; every other value is exit code 2. Read from the start file
/// only, never from a request, `lauf.json` or the settings file.
fn gate_kanal_lesen(wert: Option<&Value>) -> Result<bool, StartFehler> {
    match wert {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => ungueltig("lauf.gate_kanal muss true oder false sein"),
    }
}

/// A path of the key `lauf`: text of 1 to 4096 bytes, no NUL, absolute.
fn lauf_pfad(wert: Option<&Value>) -> Option<String> {
    let t = text_ok(wert?, 4096)?;
    t.starts_with('/').then(|| t.to_owned())
}

/// An optional path of the key `lauf`: missing gives `None`, otherwise it must be a path of [`lauf_pfad`].
fn lauf_pfad_wahl(
    karte: &Map<String, Value>,
    schluessel: &str,
) -> Result<Option<String>, StartFehler> {
    match karte.get(schluessel) {
        None => Ok(None),
        Some(w) => match lauf_pfad(Some(w)) {
            Some(p) => Ok(Some(p)),
            None => ungueltig(&format!("lauf.{schluessel} muss ein absoluter Pfad sein")),
        },
    }
}

/// `true` for a date `YYYY-MM-DD` of the proleptic Gregorian calendar (year 0001 to 9999, month 01 to 12, day of that month).
pub(crate) fn datum_gut(text: &str) -> bool {
    let zeichen = text.as_bytes();
    if zeichen.len() != 10 || zeichen[4] != b'-' || zeichen[7] != b'-' {
        return false;
    }
    let zahl = |r: std::ops::Range<usize>| {
        zeichen[r].iter().try_fold(0u32, |n, c| {
            c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0'))
        })
    };
    let (Some(jahr), Some(monat), Some(tag)) = (zahl(0..4), zahl(5..7), zahl(8..10)) else {
        return false;
    };
    let schalt = (jahr % 4 == 0 && jahr % 100 != 0) || jahr % 400 == 0;
    let tage = match monat {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if schalt => 29,
        2 => 28,
        _ => return false,
    };
    jahr >= 1 && (1..=tage).contains(&tag)
}

/// An optional date of `lauf` (Nachtrag "Seite Aufsicht"): missing is `None`, any other form exit code 2.
fn datum_wahl(karte: &Map<String, Value>, schluessel: &str) -> Result<Option<String>, StartFehler> {
    match karte.get(schluessel) {
        None => Ok(None),
        Some(Value::String(t)) if datum_gut(t) => Ok(Some(t.clone())),
        Some(_) => ungueltig(&format!("lauf.{schluessel} muss ein Datum sein")),
    }
}

/// The key `lauf` (DI12): exactly `programm`, `env`, `groesse`, `einstellungen`; `nummer_max`, `rahmen_max` and `beendet_max` only in test mode.
#[allow(
    clippy::too_many_lines,
    reason = "one check per key of `lauf`, in the order of the contract"
)]
fn lauf_lesen(wert: &Value, pruefmodus: bool) -> Result<Lauf, StartFehler> {
    let Some(karte) = wert.as_object() else {
        return ungueltig("lauf");
    };
    let pflicht = ["programm", "env", "groesse", "einstellungen"];
    if karte.keys().any(|k| {
        !pflicht.contains(&k.as_str())
            && ![
                "nummer_max",
                "rahmen_max",
                "beendet_max",
                "sitzungen",
                "ziellisten",
                "laufzeit",
                "marker_datei",
                "marker_ordner",
                "stelle",
                "bestand",
                "gespraeche",
                "firmenvorgabe",
                "vorgabe_helfer",
                "protokoll",
                "einschluss_probelauf",
                "halter_eingerichtet",
                "firmendatei",
                "pflichten",
                "entwurf",
                "modellwahl",
                "start_kennungen_max",
                "start_kennungen_frist_ms",
                "laufkonfig",
                "agenten",
                "gate_kanal",
                "routenlage",
                "mcp_hub",
            ]
            .contains(&k.as_str())
            // Nachtrag "Modellwahl beim Start", point 2: a shorter deadline in the test build only
            && (!cfg!(feature = "pruefbau") || k != "start_frist_ms")
    }) || !pflicht.iter().all(|k| karte.contains_key(*k))
    {
        return ungueltig("lauf");
    }
    let Some(programm) = lauf_pfad(karte.get("programm")) else {
        return ungueltig("lauf.programm muss ein absoluter Pfad sein");
    };
    let Some(einstellungen) = lauf_pfad(karte.get("einstellungen")) else {
        return ungueltig("lauf.einstellungen muss ein absoluter Pfad sein");
    };
    let sitzungen = lauf_pfad_wahl(karte, "sitzungen")?;
    let ziellisten = lauf_pfad_wahl(karte, "ziellisten")?;
    let laufzeit = lauf_pfad_wahl(karte, "laufzeit")?;
    let marker_datei = lauf_pfad_wahl(karte, "marker_datei")?;
    let marker_ordner = lauf_pfad_wahl(karte, "marker_ordner")?;
    let bestand = lauf_pfad_wahl(karte, "bestand")?;
    let gespraeche = lauf_pfad_wahl(karte, "gespraeche")?;
    let agenten = lauf_pfad_wahl(karte, "agenten")?;
    let routenlage = lauf_pfad_wahl(karte, "routenlage")?;
    let laufkonfig = lauf_pfad_wahl(karte, "laufkonfig")?;
    if laufkonfig.is_some() && !pruefmodus {
        return ungueltig("lauf.laufkonfig nur im Pruefmodus");
    }
    let firmenvorgabe = lauf_pfad_wahl(karte, "firmenvorgabe")?;
    let vorgabe_helfer = lauf_pfad_wahl(karte, "vorgabe_helfer")?;
    let protokoll = lauf_pfad_wahl(karte, "protokoll")?;
    let firmendatei = lauf_pfad_wahl(karte, "firmendatei")?;
    let pflichten = lauf_pfad_wahl(karte, "pflichten")?;
    let entwurf = lauf_pfad_wahl(karte, "entwurf")?;
    let einschluss_probelauf = datum_wahl(karte, "einschluss_probelauf")?;
    let halter_eingerichtet = datum_wahl(karte, "halter_eingerichtet")?;
    let Some(env) = env_ok(&karte["env"]) else {
        return ungueltig("lauf.env");
    };
    let nummer_max = match karte.get("nummer_max") {
        None => KENNUNG_MAX,
        Some(w) => match ganz(w).and_then(|n| usize::try_from(n).ok()) {
            Some(n) if (1..=KENNUNG_MAX).contains(&n) && pruefmodus => n,
            _ => return ungueltig("lauf.nummer_max"),
        },
    };
    let rahmen_max = match karte.get("rahmen_max") {
        None => NUMMER_MAX,
        Some(w) => match ganz(w).and_then(|n| usize::try_from(n).ok()) {
            Some(n) if (1..=NUMMER_MAX).contains(&n) && pruefmodus => n,
            _ => return ungueltig("lauf.rahmen_max"),
        },
    };
    let Some(beendet_max) = testgrenze(karte.get("beendet_max"), BEENDET_MAX, pruefmodus) else {
        return ungueltig("lauf.beendet_max");
    };
    let Some(start_kennungen_max) = testgrenze(
        karte.get("start_kennungen_max"),
        crate::startkennung::MAX,
        pruefmodus,
    ) else {
        return ungueltig("lauf.start_kennungen_max");
    };
    let frist_max = crate::startkennung::FRIST.as_millis();
    let Some(start_kennungen_frist_ms) = testgrenze(
        karte.get("start_kennungen_frist_ms"),
        usize::try_from(frist_max).unwrap_or(usize::MAX),
        pruefmodus,
    )
    .and_then(|n| u64::try_from(n).ok()) else {
        return ungueltig("lauf.start_kennungen_frist_ms");
    };
    let Ok(groesse) = groesse_lesen(&karte["groesse"]) else {
        return ungueltig("lauf.groesse");
    };
    let stelle = stelle_lesen(karte.get("stelle"))?;
    let start_frist_ms = match karte.get("start_frist_ms") {
        None => None,
        Some(w) => match w.as_u64() {
            Some(ms) if (1..=START_FRIST_MS_MAX).contains(&ms) => Some(ms),
            _ => return ungueltig("lauf.start_frist_ms"),
        },
    };
    let mcp_hub = match karte.get("mcp_hub") {
        None => None,
        Some(Value::Object(m))
            if m.len() == 3
                && ["ordner", "stand", "halter"]
                    .iter()
                    .all(|k| m.contains_key(*k)) =>
        {
            match (
                lauf_pfad(m.get("ordner")),
                lauf_pfad(m.get("stand")),
                lauf_pfad(m.get("halter")),
            ) {
                (Some(ordner), Some(stand), Some(halter)) => Some(crate::mcp_hub::HubOrt {
                    ordner: ordner.into(),
                    stand: stand.into(),
                    halter: halter.into(),
                }),
                _ => return ungueltig("lauf.mcp_hub"),
            }
        }
        Some(_) => return ungueltig("lauf.mcp_hub"),
    };
    let modellwahl_heim = match karte.get("modellwahl") {
        None => None,
        Some(Value::Object(m)) if m.len() == 1 => match lauf_pfad(m.get("heim")) {
            Some(heim) => Some(heim),
            None => return ungueltig("lauf.modellwahl"),
        },
        Some(_) => return ungueltig("lauf.modellwahl"),
    };
    Ok(Lauf {
        programm,
        env,
        groesse,
        einstellungen,
        sitzungen,
        ziellisten,
        laufzeit,
        marker_datei,
        marker_ordner,
        nummer_max,
        rahmen_max,
        beendet_max,
        stelle,
        bestand,
        gespraeche,
        firmenvorgabe,
        vorgabe_helfer,
        protokoll,
        einschluss_probelauf,
        halter_eingerichtet,
        firmendatei,
        start_frist_ms,
        modellwahl_heim,
        pflichten,
        entwurf,
        start_kennungen_max,
        start_kennungen_frist_ms,
        laufkonfig,
        agenten,
        routenlage,
        mcp_hub,
    })
}

/// The longest deadline the test build may set (`lauf.start_frist_ms`): the fixed deadline of 330 s.
const START_FRIST_MS_MAX: u64 = 330_000;

/// `lauf.stelle` (addendum "Kanal zur Stelle (L6, Nr. 98)"): optional; `erwartet` is mandatory, so there is no channel
/// without the expected identity of the point and no fallback to whoever sits at the socket.
fn stelle_lesen(wert: Option<&Value>) -> Result<Option<crate::stelle::Ort>, StartFehler> {
    match wert {
        None => Ok(None),
        Some(w) => crate::stelle::ort_lesen(w)
            .map(Some)
            .map_or_else(|| ungueltig("lauf_stelle_ungueltig"), Ok),
    }
}

/// A limit that only test mode may lower: missing gives `max`, otherwise a whole number from 1 to `max` in test mode; anything else is
/// `None` (P26, `lauf.beendet_max`).
fn testgrenze(wert: Option<&Value>, max: usize, pruefmodus: bool) -> Option<usize> {
    let Some(w) = wert else {
        return Some(max);
    };
    ganz(w)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| (1..=max).contains(n) && pruefmodus)
}

/// `true` for an identifier of the form `s-<n>` (digits only): those belong to `Starten` (DI12).
pub(crate) fn ist_start_kennung(id: &str) -> bool {
    id.strip_prefix("s-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn wahrheit(wert: Option<&Value>, vorgabe: bool) -> Result<bool, StartFehler> {
    match wert {
        None => Ok(vorgabe),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => ungueltig("deflate oder pruefmodus"),
    }
}

fn socket_lesen(wert: &Value) -> Result<(String, String), StartFehler> {
    let Some(karte) = wert.as_object() else {
        return ungueltig("socket");
    };
    if karte.keys().any(|k| k != "ordner" && k != "name") {
        return ungueltig("socket");
    }
    let Some(ordner) = karte.get("ordner").and_then(Value::as_str) else {
        return ungueltig("socket");
    };
    let name = match karte.get("name") {
        None => "dienst.sock",
        Some(Value::String(n)) => n.as_str(),
        Some(_) => return ungueltig("socket.name"),
    };
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('\0')
        || name.len() > 64
        || name.contains('/')
        || name.starts_with("..")
        // Windows (section 21): a backslash separates folders and a colon names a stream; neither belongs in a plain name
        || (cfg!(windows) && name.contains(['\\', ':']))
    {
        return ungueltig("socket.name");
    }
    if !ordner.starts_with('/') || ordner.contains('\0') || ordner == "/" {
        return ungueltig("socket.ordner muss ein absoluter Pfad sein");
    }
    Ok((ordner.to_owned(), name.to_owned()))
}

/// The key `lokal` (DI-L11 point 1): exactly `{"kanal": <name>}`, the name in the form of a channel of `peerkanal`
/// (`^[a-z0-9][a-z0-9._-]{0,63}$`). `<kanal>.sock` is not the name of the socket of the bridge, on every system. Unix: the path
/// `ordner/<kanal>.sock` has at most [`SOCKET_PFAD_MAX`] bytes. Windows (decision of the owner of `dienst`, 16.12.2026): the local
/// way is the named pipe `\\.\pipe\<kanal>`, no path in the folder; its name has at most [`PIPE_NAME_MAX`] characters instead.
/// alt: "The rule holds on every system, so that one start file means the same everywhere."
fn lokal_lesen(wert: &Value, ordner: &str, name: &str) -> Result<String, StartFehler> {
    // the system as `peerkanal` names it, so that both forms are checked on every system
    lokal_lesen_fuer(
        wert,
        ordner,
        name,
        peerkanal::System::aktuell().ist_windows(),
    )
}

/// The longest name of a named pipe with its prefix `\\.\pipe\`: 256 characters, the bound of `lpName` of `CreateNamedPipeW`
/// ("The entire pipe name string can be up to 256 characters long", Win32 documentation of `CreateNamedPipeW`).
pub const PIPE_NAME_MAX: usize = 256;

/// [`lokal_lesen`] for the system `windows` or Unix.
fn lokal_lesen_fuer(
    wert: &Value,
    ordner: &str,
    name: &str,
    windows: bool,
) -> Result<String, StartFehler> {
    let Some(karte) = wert.as_object() else {
        return ungueltig("lokal");
    };
    let kanal = match (karte.len(), karte.get("kanal")) {
        (1, Some(Value::String(k))) => k.as_str(),
        _ => return ungueltig("lokal"),
    };
    if peerkanal::Kanalname::neu(kanal).is_err() {
        return ungueltig("lokal.kanal");
    }
    let datei = format!("{kanal}.sock");
    if datei == name {
        return ungueltig("lokal.kanal ist der Name des Sockets");
    }
    if windows {
        // a channel of at most 64 characters never passes the bound; the check stays as the rule of the system
        if format!(r"\\.\pipe\{kanal}").chars().count() > PIPE_NAME_MAX {
            return ungueltig(&format!(
                "Name der Pipe von lokal ist laenger als {PIPE_NAME_MAX} Zeichen"
            ));
        }
    } else if format!("{}/{datei}", ordner.trim_end_matches('/')).len() > SOCKET_PFAD_MAX {
        return ungueltig(&format!(
            "Pfad von lokal ist laenger als {SOCKET_PFAD_MAX} Byte"
        ));
    }
    Ok(kanal.to_owned())
}

fn betrachter_lesen(wert: &Value) -> Result<(String, String, String), StartFehler> {
    let Some(karte) = wert.as_object() else {
        return ungueltig("betrachter");
    };
    let feld = |k: &str| karte.get(k).and_then(Value::as_str);
    match (karte.len(), feld("person"), feld("raum"), feld("ansicht")) {
        (3, Some(p), Some(r), Some(a)) if a == "fenster" || a == "browser" => {
            Ok((p.to_owned(), r.to_owned(), a.to_owned()))
        }
        _ => ungueltig("betrachter"),
    }
}

type KindFelder = (
    Vec<String>,
    Vec<(String, String)>,
    String,
    Option<Einschluss>,
);

fn kind_lesen(wert: &Value) -> Result<KindFelder, StartFehler> {
    let Some(karte) = wert.as_object() else {
        return ungueltig("kind");
    };
    if karte
        .keys()
        .any(|k| !["argv", "env", "cwd", "einschluss"].contains(&k.as_str()))
        || !karte.contains_key("argv")
        || !karte.contains_key("env")
    {
        return ungueltig("kind");
    }
    let argv: Option<Vec<String>> = karte["argv"].as_array().and_then(|liste| {
        if (1..=256).contains(&liste.len()) {
            liste
                .iter()
                .map(|x| text_ok(x, 4096).map(str::to_owned))
                .collect()
        } else {
            None
        }
    });
    let Some(argv) = argv else {
        return ungueltig("kind.argv");
    };
    if !argv[0].starts_with('/') {
        return ungueltig("kind.argv[0] muss ein absoluter Pfad sein");
    }
    let Some(env) = env_ok(&karte["env"]) else {
        return ungueltig("kind.env");
    };
    let cwd = match karte.get("cwd") {
        None => "/",
        Some(Value::String(c)) if c.starts_with('/') && !c.contains('\0') => c.as_str(),
        Some(_) => return ungueltig("kind.cwd"),
    };
    let einschluss = match karte.get("einschluss") {
        None => None,
        Some(e) => Some(einschluss_lesen(e)?),
    };
    // the enclosure exists under Windows only (section 21a point 5): elsewhere a start file that asks for it is refused (fail closed)
    if einschluss.is_some() && !crate::sys::EINSCHLUSS {
        return ungueltig("kind.einschluss nur unter Windows");
    }
    Ok((argv, env, cwd.to_owned(), einschluss))
}

fn groesse_lesen(wert: &Value) -> Result<(usize, usize), StartFehler> {
    let paar = wert.as_array().filter(|l| l.len() == 2).and_then(|l| {
        let g = |x: &Value| ganz(x).and_then(|n| usize::try_from(n).ok());
        Some((g(&l[0])?, g(&l[1])?))
    });
    let Some((spalten, zeilen)) = paar else {
        return ungueltig("groesse");
    };
    if zeilen < 1 || spalten > 1000 || zeilen > 1000 {
        return ungueltig("groesse");
    }
    if spalten < KLEINSTE_SPALTEN {
        return ungueltig(&format!(
            "groesse hat weniger als {KLEINSTE_SPALTEN} Spalten"
        ));
    }
    Ok((spalten, zeilen))
}

fn anfang_lesen(
    wert: &Value,
    groesse: Option<(usize, usize)>,
    person: &str,
    lauf: bool,
) -> Result<(Value, String), StartFehler> {
    let Some(karte) = wert.as_object() else {
        return ungueltig("anfang");
    };
    let mut wert = wert.clone();
    let sid = if let Some(groesse) = groesse {
        let Some(sitzungen) = karte
            .get("sitzungen")
            .and_then(Value::as_array)
            .filter(|l| l.len() == 1)
        else {
            return ungueltig("anfang.sitzungen muss genau eine Sitzung nennen");
        };
        let Some(s0) = sitzungen[0].as_object() else {
            return ungueltig("anfang.sitzungen");
        };
        let Some(sid) = s0.get("id").and_then(Value::as_str) else {
            return ungueltig("Sitzung ohne id");
        };
        if lauf && ist_start_kennung(sid) {
            return ungueltig("anfang.sitzungen[0].id gehoert mit lauf den Sitzungen von Starten");
        }
        for feld in ["zeilen", "stand", "bracketed_paste", "invers", "cursor"] {
            if s0.contains_key(feld) {
                return ungueltig(&format!("anfang.sitzungen[0].{feld} gehoert dem Traeger"));
            }
        }
        if s0
            .get("groesse")
            .is_some_and(|g| *g != serde_json::json!([groesse.0, groesse.1]))
        {
            return ungueltig("anfang.sitzungen[0].groesse widerspricht groesse");
        }
        sid.to_owned()
    } else {
        // DI12: without `kind` the service starts with no session; `sitzungen` is absent, null or empty
        if !matches!(karte.get("sitzungen"), None | Some(Value::Null))
            && karte.get("sitzungen").and_then(Value::as_array) != Some(&Vec::new())
        {
            return ungueltig("anfang.sitzungen muss ohne kind fehlen oder leer sein");
        }
        if let Some(o) = wert.as_object_mut() {
            o.insert("sitzungen".to_owned(), serde_json::json!([]));
        }
        String::new()
    };
    if !karte
        .get("personen")
        .and_then(Value::as_object)
        .is_some_and(|p| p.contains_key(person))
    {
        return ungueltig("betrachter.person fehlt in anfang.personen");
    }
    if let Err(e) = Sitzungskern::neu(&wert) {
        return ungueltig(&format!("anfang: {e}"));
    }
    Ok((wert, sid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn gut() -> Value {
        json!({
            "socket": {"ordner": "/tmp/x"},
            "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
            "kind": {"argv": ["/bin/echo", "a"], "env": {"TERM": "xterm"}},
            "groesse": [40, 10],
            "anfang": {"personen": {"anna": {"art": "mensch", "rolle": "nutzer"}},
                       "sitzungen": [{"id": "s-alpha", "kundenraum": "raum-nord", "person": "anna"}]}
        })
    }

    fn mit(f: impl FnOnce(&mut Map<String, Value>)) -> Result<Startdatei, StartFehler> {
        let mut v = gut();
        if let Some(o) = v.as_object_mut() {
            f(o);
        }
        pruefen(&v)
    }

    fn rot(r: &Result<Startdatei, StartFehler>) {
        match r {
            Err(f) => {
                assert_eq!(f.code, 2);
                assert_ne!(f.text, "");
            }
            Ok(_) => panic!("accepted a start file that is invalid"),
        }
    }

    #[test]
    fn gueltig_mit_vorgaben() {
        let Ok(s) = pruefen(&gut()) else {
            panic!("valid start file");
        };
        assert_eq!(s.ordner, "/tmp/x");
        assert_eq!(s.name, "dienst.sock");
        assert_eq!(s.pfad, "/tmp/x/dienst.sock");
        assert_eq!((s.person.as_str(), s.raum.as_str()), ("anna", "raum-nord"));
        assert_eq!(s.ansicht, "fenster");
        assert_eq!(s.argv, vec!["/bin/echo", "a"]);
        assert_eq!(s.env, vec![("TERM".to_owned(), "xterm".to_owned())]);
        assert_eq!(s.cwd, "/");
        assert_eq!(s.groesse, (40, 10));
        assert_eq!(s.ruecklauf, 2000);
        assert!(s.deflate);
        assert!(!s.pruefmodus);
        assert_eq!(s.warteschlange_max, 33_554_432);
        assert_eq!(s.sid, "s-alpha");
    }

    #[test]
    fn unbekannter_schluessel_und_fehlende_felder() {
        rot(&mit(|o| {
            o.insert("lauf".into(), json!({}));
        }));
        rot(&mit(|o| {
            o.insert("deflat".into(), json!(true));
        }));
        for k in ["socket", "betrachter", "kind", "groesse", "anfang"] {
            rot(&mit(|o| {
                o.remove(k);
            }));
        }
        rot(&pruefen(&json!([])));
        rot(&pruefen(&json!("x")));
    }

    /// DI-L11 point 1: `lokal` is optional, exactly `{"kanal": <name>}`, the name in the form of `peerkanal`, the path at most 100
    /// bytes and not the path of `socket.name`; every other form is exit code 2.
    #[test]
    fn lokal() {
        let Ok(s) = pruefen(&gut()) else {
            panic!("valid start file");
        };
        assert_eq!(s.lokal, None);
        let mit_lokal = |l: Value| {
            mit(move |o| {
                o.insert("lokal".into(), l);
            })
        };
        let Ok(s) = mit_lokal(json!({"kanal": "fenster"})) else {
            panic!("valid key lokal");
        };
        assert_eq!(s.lokal.as_deref(), Some("fenster"));
        for gut in ["a", "0", "fenster.1", "a-b_c", &"k".repeat(64)] {
            assert_eq!(
                mit_lokal(json!({"kanal": gut})).ok().and_then(|s| s.lokal),
                Some(gut.to_owned()),
                "{gut}"
            );
        }
        for schlecht in [
            json!({"kanal": "Fenster"}),
            json!({"kanal": ""}),
            json!({"kanal": "-a"}),
            json!({"kanal": ".a"}),
            json!({"kanal": "a/b"}),
            json!({"kanal": "k".repeat(65)}),
            json!({"kanal": 1}),
            json!({"kanal": "fenster", "x": 1}),
            json!({}),
            json!("fenster"),
            json!(null),
            // the same path as the socket of the bridge
            json!({"kanal": "dienst"}),
        ] {
            rot(&mit_lokal(schlecht));
        }
        // the name of the socket counts, not the default
        let anders = mit(|o| {
            o.insert(
                "socket".into(),
                json!({"ordner": "/tmp/x", "name": "a.sock"}),
            );
            o.insert("lokal".into(), json!({"kanal": "dienst"}));
        });
        assert_eq!(anders.ok().and_then(|s| s.lokal).as_deref(), Some("dienst"));
        rot(&mit(|o| {
            o.insert(
                "socket".into(),
                json!({"ordner": "/tmp/x", "name": "a.sock"}),
            );
            o.insert("lokal".into(), json!({"kanal": "a"}));
        }));
        // 100 bytes are the limit of the path `<ordner>/<kanal>.sock`
        let ordner = format!("/{}", "o".repeat(36));
        let mit_ordner = |kanal: &str| {
            let ordner = ordner.clone();
            let kanal = kanal.to_owned();
            mit(move |o| {
                o.insert("socket".into(), json!({"ordner": ordner}));
                o.insert("lokal".into(), json!({"kanal": kanal}));
            })
        };
        // 37 + 1 + 57 + 5 = 100 bytes; one more counts under Unix only (under Windows the local way is a named pipe, no path)
        assert!(mit_ordner(&"k".repeat(57)).is_ok());
        if peerkanal::System::aktuell().ist_windows() {
            assert!(mit_ordner(&"k".repeat(58)).is_ok());
        } else {
            rot(&mit_ordner(&"k".repeat(58)));
        }
        // a slash at the end of the folder does not count twice
        let mit_strich = mit(|o| {
            o.insert(
                "socket".into(),
                json!({"ordner": format!("/{}/", "o".repeat(36))}),
            );
            o.insert("lokal".into(), json!({"kanal": "k".repeat(57)}));
        });
        assert!(mit_strich.is_ok());
    }

    /// DI-L11 point 1 for both systems on every system (decision of the owner of `dienst`, 16.12.2026): under Windows a socket
    /// folder with which `<ordner>/<kanal>.sock` would pass 100 bytes is taken, because the local way is the pipe `\\.\pipe\<kanal>`;
    /// under Unix the same value is refused. The name of the socket of the bridge counts on both.
    #[test]
    fn lokal_unter_windows_ohne_pfadgrenze() {
        let ordner = format!("/{}", "o".repeat(200));
        let k = json!({"kanal": "fenster"});
        assert_eq!(
            lokal_lesen_fuer(&k, &ordner, "dienst.sock", true).ok(),
            Some("fenster".to_owned())
        );
        let unix = lokal_lesen_fuer(&k, &ordner, "dienst.sock", false).expect_err("over 100 bytes");
        assert_eq!(unix.code, 2);
        assert!(unix.text.contains("Pfad von lokal"), "{}", unix.text);
        // the longest channel under Windows, and the bound of the pipe name
        let lang = json!({"kanal": "k".repeat(64)});
        assert!(lokal_lesen_fuer(&lang, &ordner, "dienst.sock", true).is_ok());
        assert!(format!(r"\\.\pipe\{}", "k".repeat(64)).chars().count() <= PIPE_NAME_MAX);
        assert_eq!(PIPE_NAME_MAX, 256);
        // `lokal.kanal` is the name of the socket: refused on both systems
        for windows in [true, false] {
            assert!(
                lokal_lesen_fuer(&json!({"kanal": "a"}), "/tmp/x", "a.sock", windows).is_err(),
                "{windows}"
            );
            assert!(lokal_lesen_fuer(&json!({"kanal": "A"}), "/tmp/x", "d.sock", windows).is_err());
        }
    }

    /// The case of a profile name of 40 characters (decision of the owner of `dienst`, 16.12.2026): `socket.ordner` is
    /// `/Users/<40>/AppData/Local/agent-workbench/dienst` (84 bytes). Under Windows the local way is taken; under Unix the same
    /// channel is refused, because `<ordner>/<kanal>.sock` passes 100 bytes. The socket of the service (96 bytes) still fits.
    #[test]
    fn ein_profilname_mit_40_zeichen_bekommt_unter_windows_den_lokalen_weg() {
        let ordner = format!(
            "/Users/{}/AppData/Local/agent-workbench/dienst",
            "p".repeat(40)
        );
        assert_eq!(ordner.len(), 84);
        assert!(format!("{ordner}/dienst.sock").len() <= SOCKET_PFAD_MAX);
        // 84 + 1 + 16 + 5 = 106 bytes
        let k = json!({"kanal": "fenster-der-anna"});
        assert_eq!(
            lokal_lesen_fuer(&k, &ordner, "dienst.sock", true).ok(),
            Some("fenster-der-anna".to_owned())
        );
        assert!(lokal_lesen_fuer(&k, &ordner, "dienst.sock", false).is_err());
    }

    /// The counter case: with the same folder `<ordner>/s-<n>/meldung.sock` passes 100 bytes from `s-1` on (101 bytes; with
    /// `s-255`, [`NUMMER_MAX`], 103 bytes). The bound of the socket of the report stays on every system (section 18; under Windows
    /// `sys::windows::meldung_binden`, a socket `AF_UNIX`, no pipe): `Meldeweg::binden` refuses before anything is made, and
    /// `lauf_starten` in `dienst.rs` answers the start with the code `meldung_kanal` ("Meldekanal der Sitzung nicht anlegbar"), not
    /// with `start_ordner`, and removes the folder of the session again. This case holds the answer of today; the bound at the start
    /// is not changed here.
    /// The parts of the bound for profile names under Windows, pinned. The program `wb` computes the same bound,
    /// `len(socket.ordner) + 1 + (2 + d) + 1 + 12 <= 100` (`d`: the digits of the highest identifier `s-<n>`), from these places:
    /// [`SOCKET_PFAD_MAX`] (`startdatei.rs`), the identifier `format!("s-{n}")` (`dienst.rs`, `starten`), [`NUMMER_MAX`]
    /// (`startdatei.rs`), `meldung.sock` (`meldung.rs`, `SOCKET_NAME`) and `gate.sock` (`gatekanal.rs`, `SOCKET_NAME`). Whoever
    /// changes one of them here changes the computation in `wb` with it.
    #[test]
    fn die_teile_der_grenze_fuer_profilnamen_unter_windows() {
        assert_eq!(SOCKET_PFAD_MAX, 100);
        assert_eq!(NUMMER_MAX, 255);
        assert_eq!(crate::meldung::SOCKET_NAME, "meldung.sock");
        assert_eq!(crate::gatekanal::SOCKET_NAME, "gate.sock");
        assert!(
            include_str!("dienst.rs").contains(r#"let kennung = format!("s-{n}");"#),
            "the identifier of a session"
        );
        // the 12 of the formula is the longer of both names in the folder of a session
        let laengster = crate::meldung::SOCKET_NAME
            .len()
            .max(crate::gatekanal::SOCKET_NAME.len());
        assert_eq!(laengster, 12);
        // the formula, at its edge, with `d` the digits of `NUMMER_MAX`
        let d = NUMMER_MAX.to_string().len();
        let ordner_max = SOCKET_PFAD_MAX - (1 + (2 + d) + 1 + laengster);
        assert_eq!(ordner_max, 81);
        let ordner = format!("/{}", "o".repeat(ordner_max - 1));
        let pfad = |o: &str| format!("{o}/s-{NUMMER_MAX}/{}", crate::meldung::SOCKET_NAME);
        assert_eq!(pfad(&ordner).len(), SOCKET_PFAD_MAX);
        assert_eq!(pfad(&format!("{ordner}o")).len(), SOCKET_PFAD_MAX + 1);
    }

    #[test]
    fn mit_diesem_ordner_ist_der_meldesocket_zu_lang() {
        let ordner = format!(
            "/Users/{}/AppData/Local/agent-workbench/dienst",
            "p".repeat(40)
        );
        for (n, laenge) in [(1, 101), (NUMMER_MAX, 103)] {
            let pfad = Path::new(&ordner)
                .join(format!("s-{n}"))
                .join(crate::meldung::SOCKET_NAME);
            assert_eq!(pfad.as_os_str().len(), laenge, "s-{n}");
            assert!(pfad.as_os_str().len() > SOCKET_PFAD_MAX);
            // refused on the length alone, before a socket is made
            assert!(crate::meldung::Meldeweg::binden(&pfad).is_err(), "s-{n}");
        }
    }

    #[test]
    fn socket() {
        let name = |n: Value| {
            mit(move |o| {
                o.insert("socket".into(), json!({"ordner": "/tmp/x", "name": n}));
            })
        };
        for gut in ["a", "dienst.sock", "x.y", "a..b", "."] {
            if gut == "." {
                rot(&name(json!(gut)));
            } else {
                assert!(name(json!(gut)).is_ok(), "{gut}");
            }
        }
        for schlecht in [
            json!(""),
            json!(".."),
            json!("a/b"),
            json!("..x"),
            json!("a\u{0}b"),
            json!(1),
            json!("n".repeat(65)),
        ] {
            rot(&name(schlecht));
        }
        assert!(name(json!("n".repeat(64))).is_ok(), "64 bytes are valid");
        let ordner = |o: Value| {
            mit(move |m| {
                m.insert("socket".into(), json!({"ordner": o}));
            })
        };
        assert!(ordner(json!("/tmp/x/")).is_ok());
        for schlecht in [json!("/"), json!("tmp"), json!("/a\u{0}"), json!(5)] {
            rot(&ordner(schlecht));
        }
        rot(&mit(|o| {
            o.insert("socket".into(), json!({"ordner": "/tmp/x", "extra": 1}));
        }));
        rot(&mit(|o| {
            o.insert("socket".into(), json!({"name": "a"}));
        }));
        rot(&mit(|o| {
            o.insert("socket".into(), json!([]));
        }));
    }

    #[test]
    fn socketname_mit_backslash_oder_doppelpunkt_nur_unter_windows_ungueltig() {
        // section 21 point 10: only Windows forbids `\` and `:` in `socket.name`; elsewhere they are plain bytes of the name
        for n in ["a\\b", "a:b", ":", "\\"] {
            let r = mit(move |o| {
                o.insert("socket".into(), json!({"ordner": "/tmp/x", "name": n}));
            });
            if cfg!(windows) {
                rot(&r);
            } else {
                assert_eq!(r.map(|s| s.pfad), Ok(format!("/tmp/x/{n}")), "{n}");
            }
        }
    }

    #[test]
    fn pfad_grenze_100_byte() {
        // "/" + folder + "/" + name: exactly 100 bytes is valid, 101 is not
        let pfad = |n: usize| {
            let ordner = format!("/{}", "o".repeat(n - 1 - 1 - 4));
            mit(move |o| {
                o.insert("socket".into(), json!({"ordner": ordner, "name": "s.sk"}));
            })
        };
        let Ok(s) = pfad(100) else {
            panic!("100 bytes are valid");
        };
        assert_eq!(s.pfad.len(), 100);
        rot(&pfad(101));
        // trailing slashes of the folder do not count
        assert_eq!(
            mit(|o| {
                o.insert("socket".into(), json!({"ordner": "/tmp/x//", "name": "a"}));
            })
            .map(|s| s.pfad),
            Ok("/tmp/x/a".to_owned())
        );
    }

    #[test]
    fn betrachter() {
        let b = |v: Value| {
            mit(move |o| {
                o.insert("betrachter".into(), v);
            })
        };
        assert!(b(json!({"person": "anna", "raum": "r", "ansicht": "browser"})).is_ok());
        rot(&b(json!({"person": "anna", "raum": "r", "ansicht": "x"})));
        rot(&b(json!({"person": "anna", "raum": "r"})));
        rot(&b(
            json!({"person": "anna", "raum": "r", "ansicht": "fenster", "x": 1}),
        ));
        rot(&b(json!({"person": 1, "raum": "r", "ansicht": "fenster"})));
        rot(&b(
            json!({"person": "bert", "raum": "r", "ansicht": "fenster"}),
        ));
        rot(&b(json!([])));
    }

    #[test]
    fn kind() {
        let k = |v: Value| {
            mit(move |o| {
                o.insert("kind".into(), v);
            })
        };
        assert!(k(json!({"argv": ["/a"], "env": {}, "cwd": "/tmp"})).is_ok());
        rot(&k(json!({"argv": [], "env": {}})));
        rot(&k(json!({"argv": ["a"], "env": {}})));
        rot(&k(json!({"argv": [""], "env": {}})));
        rot(&k(json!({"argv": ["/a\u{0}"], "env": {}})));
        rot(&k(json!({"argv": ["/a"]})));
        rot(&k(json!({"env": {}})));
        rot(&k(json!({"argv": ["/a"], "env": {}, "cwd": "tmp"})));
        rot(&k(json!({"argv": ["/a"], "env": {}, "cwd": 1})));
        rot(&k(json!({"argv": ["/a"], "env": {}, "x": 1})));
        rot(&k(json!({"argv": "/a", "env": {}})));
        rot(&k(json!({"argv": [1], "env": {}})));
        rot(&k(json!([])));
        let viele: Vec<String> = (0..257).map(|_| "/a".to_owned()).collect();
        rot(&k(json!({"argv": viele, "env": {}})));
        let genau: Vec<String> = (0..256).map(|_| "/a".to_owned()).collect();
        assert!(k(json!({"argv": genau, "env": {}})).is_ok());
        assert!(k(json!({"argv": [format!("/{}", "a".repeat(4095))], "env": {}})).is_ok());
        rot(&k(
            json!({"argv": [format!("/{}", "a".repeat(4096))], "env": {}}),
        ));
    }

    /// Section 21a point 5 (Nachtrag 29.11.2026): `kind.einschluss` has exactly three keys in their forms; under Unix a valid one is
    /// refused with its own reason, under Windows it is taken.
    #[test]
    fn kind_einschluss() {
        let name = format!("wb.{}", "0a".repeat(16));
        let ordner = "f9".repeat(32);
        let k = |e: Value| {
            mit(move |o| {
                o.insert(
                    "kind".into(),
                    json!({"argv": ["/a"], "env": {}, "einschluss": e}),
                );
            })
        };
        let gut = json!({"appcontainer": name, "ordner": ordner, "ports": [1, 65535, 4242, 7]});
        let text = |r: Result<Startdatei, StartFehler>| r.err().map(|f| f.text);
        let gesperrt = Some("Startdatei ungueltig: kind.einschluss nur unter Windows".to_owned());
        if crate::sys::EINSCHLUSS {
            let s = k(gut.clone()).expect("valid under Windows");
            assert_eq!(
                s.einschluss,
                Some(Einschluss {
                    appcontainer: name.clone(),
                    ordner: ordner.clone(),
                    ports: vec![1, 65535, 4242, 7]
                })
            );
        } else {
            assert_eq!(text(k(gut.clone())), gesperrt);
        }
        let falsch = Some("Startdatei ungueltig: kind.einschluss".to_owned());
        let mit_feld = |n: &str, v: Value| {
            let mut e = gut.clone();
            e[n] = v;
            e
        };
        for e in [
            json!([]),
            json!({"appcontainer": name, "ordner": ordner}),
            json!({"appcontainer": name, "ordner": ordner, "ports": [1], "x": 1}),
            json!({"appcontainer": name, "ports": [1], "x": 1}),
            mit_feld("appcontainer", json!(format!("wb.{}", "0a".repeat(15)))),
            mit_feld("appcontainer", json!(format!("wb.{}0", "0a".repeat(16)))),
            mit_feld("appcontainer", json!(format!("wb.{}", "0A".repeat(16)))),
            mit_feld("appcontainer", json!(format!("wb.{}g", "0".repeat(31)))),
            mit_feld("appcontainer", json!(format!("wc.{}", "0a".repeat(16)))),
            mit_feld("appcontainer", json!(format!("wb{}", "0a".repeat(16)))),
            mit_feld("appcontainer", json!(1)),
            mit_feld("ordner", json!("f9".repeat(31))),
            mit_feld("ordner", json!(format!("{}f", "f9".repeat(32)))),
            mit_feld("ordner", json!("F9".repeat(32))),
            mit_feld("ordner", json!(format!("{}`", "0".repeat(63)))),
            mit_feld("ordner", json!(format!("{}/", "0".repeat(63)))),
            mit_feld("ordner", json!(format!("{}:", "0".repeat(63)))),
            mit_feld("ordner", json!(null)),
            mit_feld("ports", json!([])),
            mit_feld("ports", json!([1, 2, 3, 4, 5])),
            mit_feld("ports", json!([0])),
            mit_feld("ports", json!([65536])),
            mit_feld("ports", json!([-1])),
            mit_feld("ports", json!([1, 2, 1])),
            mit_feld("ports", json!([2, 2])),
            mit_feld("ports", json!(["1"])),
            mit_feld("ports", json!([1.0])),
            mit_feld("ports", json!(1)),
        ] {
            assert_eq!(text(k(e.clone())), falsch, "{e}");
        }
        for e in [
            mit_feld("ports", json!([1])),
            mit_feld("ports", json!([9, 8, 7, 6])),
            mit_feld("ordner", json!(format!("{}a", "0".repeat(63)))),
            mit_feld("ordner", json!("0123456789abcdef".repeat(4))),
            mit_feld("appcontainer", json!(format!("wb.{}", "9f".repeat(16)))),
        ] {
            if crate::sys::EINSCHLUSS {
                assert!(k(e.clone()).is_ok(), "{e}");
            } else {
                assert_eq!(text(k(e.clone())), gesperrt, "{e}");
            }
        }
        let ohne = mit(|o| {
            o.insert("kind".into(), json!({"argv": ["/a"], "env": {}}));
        })
        .expect("valid");
        assert_eq!(ohne.einschluss, None);
    }
    #[test]
    fn umgebung() {
        let e = |v: Value| {
            mit(move |o| {
                o.insert("kind".into(), json!({"argv": ["/a"], "env": v}));
            })
        };
        assert!(e(json!({"A": "b", "B": ""})).is_ok());
        rot(&e(json!({"": "b"})));
        rot(&e(json!({"A=": "b"})));
        rot(&e(json!({"A\u{0}": "b"})));
        rot(&e(json!({"A": "b\u{0}"})));
        rot(&e(json!({"A": 1})));
        rot(&e(json!([])));
        let genau: Map<String, Value> = (0..256).map(|i| (format!("V{i}"), json!("x"))).collect();
        assert!(e(Value::Object(genau.clone())).is_ok());
        let mut zu_viel = genau;
        zu_viel.insert("V256".into(), json!("x"));
        rot(&e(Value::Object(zu_viel)));
    }

    #[test]
    fn groesse() {
        let g = |v: Value| {
            mit(move |o| {
                o.insert("groesse".into(), v);
            })
        };
        assert_eq!(g(json!([2, 1])).map(|s| s.groesse), Ok((2, 1)));
        assert_eq!(g(json!([1000, 1000])).map(|s| s.groesse), Ok((1000, 1000)));
        for schlecht in [
            json!([1, 10]),
            json!([0, 10]),
            json!([40, 0]),
            json!([1001, 10]),
            json!([40, 1001]),
            json!([40]),
            json!([40, 10, 1]),
            json!([40.5, 10]),
            json!([true, 10]),
            json!([40, false]),
            json!(["40", 10]),
            json!([-40, 10]),
            json!(40),
        ] {
            rot(&g(schlecht));
        }
        // the sitzung may name the same size, not another
        let mit_groesse = |gr: Value| {
            mit(move |o| {
                o.insert(
                    "anfang".into(),
                    json!({"personen": {"anna": {}}, "sitzungen": [{"id": "s", "groesse": gr}]}),
                );
            })
        };
        assert!(mit_groesse(json!([40, 10])).is_ok());
        rot(&mit_groesse(json!([40, 11])));
    }

    #[test]
    fn kleinste_spalten_ist_die_des_traegers() {
        assert_eq!(KLEINSTE_SPALTEN, 2);
        assert_eq!(KLEINSTE_SPALTEN, traeger::SPALTEN_MIN);
    }

    #[test]
    fn ruecklauf_deflate_pruefmodus() {
        let r = |v: Value| {
            mit(move |o| {
                o.insert("ruecklauf".into(), v);
            })
        };
        assert_eq!(r(json!(0)).map(|s| s.ruecklauf), Ok(0));
        assert_eq!(r(json!(100_000)).map(|s| s.ruecklauf), Ok(100_000));
        for schlecht in [
            json!(100_001),
            json!(-1),
            json!(1.5),
            json!("1"),
            json!(true),
        ] {
            rot(&r(schlecht));
        }
        let d = |k: &'static str, v: Value| {
            mit(move |o| {
                o.insert(k.into(), v);
            })
        };
        assert_eq!(d("deflate", json!(false)).map(|s| s.deflate), Ok(false));
        assert_eq!(d("pruefmodus", json!(true)).map(|s| s.pruefmodus), Ok(true));
        rot(&d("deflate", json!(1)));
        rot(&d("pruefmodus", json!("true")));
    }

    #[test]
    fn warteschlange_max() {
        let w = |v: Value, pm: bool| {
            mit(move |o| {
                o.insert("warteschlange_max".into(), v);
                o.insert("pruefmodus".into(), json!(pm));
            })
        };
        assert_eq!(w(json!(1), true).map(|s| s.warteschlange_max), Ok(1));
        assert_eq!(
            w(json!(33_554_432), true).map(|s| s.warteschlange_max),
            Ok(33_554_432)
        );
        rot(&w(json!(33_554_433), true));
        rot(&w(json!(0), true));
        rot(&w(json!(-5), true));
        rot(&w(json!(2.5), true));
        rot(&w(json!("9"), true));
        rot(&w(json!(100), false));
    }

    #[test]
    fn anfang() {
        let a = |v: Value| {
            mit(move |o| {
                o.insert("anfang".into(), v);
            })
        };
        rot(&a(json!([])));
        rot(&a(json!({"personen": {"anna": {}}})));
        rot(&a(json!({"personen": {"anna": {}}, "sitzungen": []})));
        rot(&a(
            json!({"personen": {"anna": {}}, "sitzungen": [{"id": "a"}, {"id": "b"}]}),
        ));
        rot(&a(
            json!({"personen": {"anna": {}}, "sitzungen": [{"titel": "x"}]}),
        ));
        rot(&a(json!({"personen": {"anna": {}}, "sitzungen": ["x"]})));
        rot(&a(json!({"sitzungen": [{"id": "a"}]})));
        rot(&a(
            json!({"personen": {"bert": {}}, "sitzungen": [{"id": "a"}]}),
        ));
        rot(&a(json!({"personen": [], "sitzungen": [{"id": "a"}]})));
        for feld in ["zeilen", "stand", "bracketed_paste", "invers", "cursor"] {
            let mut s = json!({"id": "a"});
            s[feld] = json!(1);
            rot(&a(json!({"personen": {"anna": {}}, "sitzungen": [s]})));
        }
        // the core must take it: a person that is no object
        rot(&a(
            json!({"personen": {"anna": 5}, "sitzungen": [{"id": "a"}]}),
        ));
    }

    #[test]
    fn tiefe_zaehlt_wie_der_vertrag() {
        assert_eq!(tiefe(&json!(1)), 1);
        assert_eq!(tiefe(&json!({"a": 1})), 2);
        assert_eq!(tiefe(&json!([[]])), 2);
        assert_eq!(tiefe(&json!({"a": [1, {"b": 2}]})), 4);
    }

    /// The start file in a folder of its own (0700) below the real temporary folder, mode 0600 (`DI1a`: without the test mode the
    /// parents count, so the path holds no link).
    fn datei(inhalt: &[u8]) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let ordner = std::fs::canonicalize(std::env::temp_dir())
            .expect("temporary folder")
            .join(format!(
                "dienst-start-{}-{}",
                std::process::id(),
                ZAEHLER.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir(&ordner).expect("folder");
        let pfad = ordner.join("start.json");
        std::fs::write(&pfad, inhalt).expect("write start file");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700))
                .expect("mode");
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600)).expect("mode");
        }
        pfad
    }

    fn gelesen(inhalt: &[u8]) -> Result<Startdatei, StartFehler> {
        let pfad = datei(inhalt);
        let r = lesen(&pfad);
        if let Some(o) = pfad.parent() {
            let _ = std::fs::remove_dir_all(o);
        }
        r
    }

    #[test]
    fn datei_lesen() {
        let text = gut().to_string();
        assert!(gelesen(text.as_bytes()).is_ok());
        rot(&gelesen(b"{"));
        rot(&gelesen(b""));
        rot(&gelesen(&[0xff, 0xfe]));
        rot(&gelesen(b"[1]"));
        let mut nan = text.clone();
        nan.insert_str(1, "\"x\": NaN,");
        rot(&gelesen(nan.as_bytes()));
        rot(&lesen(Path::new("/nicht/da/start.json")));
        rot(&lesen(Path::new("/")));
    }

    /// `DI1a` point 4: the parents count without the test mode only; file and folder always (exit code 6, before the content).
    #[cfg(unix)]
    #[test]
    fn eltern_zaehlen_nur_ohne_pruefmodus() {
        use std::os::unix::fs::PermissionsExt;
        let setze = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        let mut pm = gut();
        pm["pruefmodus"] = json!(true);
        let pfad = datei(gut().to_string().as_bytes());
        let ordner = pfad.parent().expect("folder").to_path_buf();
        let unten = ordner.join("unten");
        std::fs::create_dir(&unten).expect("folder");
        setze(&unten, 0o700);
        let d = unten.join("start.json");
        for (inhalt, ok) in [(gut(), false), (pm, true)] {
            std::fs::write(&d, inhalt.to_string()).expect("file");
            setze(&d, 0o600);
            setze(&ordner, 0o777);
            let r = lesen(&d);
            setze(&ordner, 0o700);
            assert_eq!(r.is_ok(), ok, "{r:?}");
            if !ok {
                assert_eq!(r.err().map(|f| f.code), Some(eigner::CODE));
            }
            assert!(lesen(&d).is_ok(), "safe parents");
        }
        // a file that others may write is refused before the content counts, also in the test mode and also when it is no JSON
        setze(&d, 0o666);
        assert_eq!(lesen(&d).err().map(|f| f.code), Some(eigner::CODE));
        std::fs::write(&d, b"{").expect("file");
        assert_eq!(lesen(&d).err().map(|f| f.code), Some(eigner::CODE));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn datei_grenze_ein_megabyte() {
        let mut text = gut().to_string().into_bytes();
        text.resize(MAX_START, b' ');
        assert!(gelesen(&text).is_ok(), "exactly 1 MiB is valid");
        text.push(b' ');
        rot(&gelesen(&text));
    }

    #[test]
    fn datei_tiefe_128() {
        // 126 arrays around a 1 make depth 127 + 1; the start object itself holds one more level: a field with n levels
        let tief = |n: usize| {
            let mut t = String::from("1");
            for _ in 0..n {
                t = format!("[{t}]");
            }
            let mut v = gut();
            v["anfang"]["personen"]["anna"]["x"] = Value::Null;
            let text = v.to_string().replacen("null", &t, 1);
            gelesen(text.as_bytes())
        };
        // anfang (2) + personen (3) + anna (4) + x (5) + n arrays + the number
        assert!(tief(120).is_ok());
        assert!(tief(123).is_ok(), "depth 128 exactly");
        rot(&tief(124));
        rot(&tief(200));
    }

    fn lauf_gut() -> Value {
        json!({"programm": "/bin/echo", "env": {"A": "1"}, "groesse": [30, 9], "einstellungen": "/etc/e.json"})
    }

    /// A start file with `lauf` and without `kind` and `groesse`.
    fn ohne_kind(f: impl FnOnce(&mut Map<String, Value>)) -> Result<Startdatei, StartFehler> {
        mit(|o| {
            o.remove("kind");
            o.remove("groesse");
            o.insert("anfang".into(), json!({"personen": {"anna": {}}}));
            o.insert("lauf".into(), lauf_gut());
            f(o);
        })
    }

    #[test]
    fn lauf_ohne_kind_startet_ohne_sitzung() {
        let Ok(s) = ohne_kind(|_| {}) else {
            panic!("valid");
        };
        assert!(!s.mit_kind);
        assert_eq!(s.sid, "");
        assert_eq!(
            (s.argv.len(), s.env.len(), s.cwd.as_str(), s.groesse),
            (0, 0, "", (0, 0))
        );
        assert_eq!(s.anfang["sitzungen"], json!([]));
        let l = s.lauf.expect("lauf");
        assert_eq!(l.programm, "/bin/echo");
        assert_eq!(l.env, vec![("A".to_owned(), "1".to_owned())]);
        assert_eq!(
            (l.groesse, l.einstellungen.as_str()),
            ((30, 9), "/etc/e.json")
        );
        assert_eq!(l.nummer_max, KENNUNG_MAX);
        assert_eq!(l.rahmen_max, NUMMER_MAX);
        assert_eq!(l.beendet_max, BEENDET_MAX);
    }

    #[test]
    fn lauf_mit_kind_und_nur_zusammen() {
        let Ok(s) = mit(|o| {
            o.insert("lauf".into(), lauf_gut());
        }) else {
            panic!("valid");
        };
        assert!(s.mit_kind && s.lauf.is_some());
        assert_eq!(s.sid, "s-alpha");
        assert_eq!(s.groesse, (40, 10));
        // `kind` without `groesse` and the other way round: only both or none
        rot(&ohne_kind(|o| {
            o.insert("kind".into(), json!({"argv": ["/bin/echo"], "env": {}}));
        }));
        rot(&ohne_kind(|o| {
            o.insert("groesse".into(), json!([40, 10]));
        }));
        // without `lauf` both stay required
        rot(&mit(|o| {
            o.remove("kind");
            o.remove("groesse");
        }));
        // `anfang` stays required with `lauf`
        rot(&ohne_kind(|o| {
            o.remove("anfang");
        }));
    }

    /// Section 22 point 1: `lauf.gate_kanal` is `true` or `false`, missing is `false`; every other value is exit code 2 with the line of
    /// Nachtrag "MCP-Hub je Sitzung", point 1: `lauf.mcp_hub` is optional and exactly three absolute paths; every other form is exit
    /// code 2 with `lauf.mcp_hub`.
    #[test]
    fn lauf_mcp_hub_genau_drei_absolute_pfade() {
        let mit_hub = |wert: Option<Value>| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                if let Some(w) = wert {
                    l["mcp_hub"] = w;
                }
                o.insert("lauf".into(), l);
            })
        };
        let lauf = |s: &Startdatei| s.lauf.clone().expect("lauf");
        assert_eq!(lauf(&mit_hub(None).expect("ok")).mcp_hub, None);
        let gut = json!({"ordner": "/run/user/1000/werkbank/hub", "stand": "/h/.local/state/werkbank/hub-stand", "halter": "/etc/werkbank/halter.json"});
        assert_eq!(
            lauf(&mit_hub(Some(gut.clone())).expect("ok")).mcp_hub,
            Some(crate::mcp_hub::HubOrt {
                ordner: "/run/user/1000/werkbank/hub".into(),
                stand: "/h/.local/state/werkbank/hub-stand".into(),
                halter: "/etc/werkbank/halter.json".into(),
            })
        );
        let mut extra = gut.clone();
        extra["mehr"] = json!("/x");
        let mut ohne = gut.clone();
        ohne.as_object_mut().expect("object").remove("halter");
        let mut relativ = gut.clone();
        relativ["stand"] = json!("stand");
        let mut zahl = gut;
        zahl["ordner"] = json!(1);
        for schlecht in [
            extra,
            ohne,
            relativ,
            zahl,
            json!(true),
            json!(null),
            json!({}),
        ] {
            match mit_hub(Some(schlecht.clone())) {
                Err(f) => {
                    assert_eq!(f.code, 2, "{schlecht}");
                    assert_eq!(f.text, "Startdatei ungueltig: lauf.mcp_hub", "{schlecht}");
                }
                Ok(_) => panic!("accepted {schlecht}"),
            }
        }
    }

    /// the contract. Without `lauf` there is no switch.
    #[test]
    fn lauf_gate_kanal_nur_wahrheitswert_und_fehlt_als_false() {
        let mit_schalter = |wert: Option<Value>| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                if let Some(w) = wert {
                    l["gate_kanal"] = w;
                }
                o.insert("lauf".into(), l);
            })
        };
        assert!(!mit_schalter(None).expect("ok").gate_kanal);
        assert!(!mit_schalter(Some(json!(false))).expect("ok").gate_kanal);
        assert!(mit_schalter(Some(json!(true))).expect("ok").gate_kanal);
        for schlecht in [
            json!(1),
            json!(0),
            json!("true"),
            json!(null),
            json!([]),
            json!({}),
        ] {
            match mit_schalter(Some(schlecht.clone())) {
                Err(f) => {
                    assert_eq!(f.code, 2, "{schlecht}");
                    assert_eq!(
                        f.text, "Startdatei ungueltig: lauf.gate_kanal muss true oder false sein",
                        "{schlecht}"
                    );
                }
                Ok(_) => panic!("accepted {schlecht}"),
            }
        }
        let Ok(ohne_lauf) = mit(|_| {}) else {
            panic!("valid");
        };
        assert!(!ohne_lauf.gate_kanal);
        // the key belongs into `lauf`, not to the top level
        rot(&ohne_kind(|o| {
            o.insert("gate_kanal".into(), json!(true));
        }));
    }

    #[test]
    fn lauf_schluessel_und_werte() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        assert!(mit_lauf(&|_| {}).is_ok());
        for k in ["programm", "env", "groesse", "einstellungen"] {
            rot(&mit_lauf(&|l| {
                l.as_object_mut().expect("o").remove(k);
            }));
        }
        rot(&mit_lauf(&|l| l["fremd"] = json!(1)));
        rot(&ohne_kind(|o| {
            o.insert("lauf".into(), json!([]));
        }));
        for schlecht in ["", "relativ/pfad", "a\u{0}b"] {
            rot(&mit_lauf(&|l| l["programm"] = json!(schlecht)));
            rot(&mit_lauf(&|l| l["einstellungen"] = json!(schlecht)));
        }
        rot(&mit_lauf(&|l| l["programm"] = json!(5)));
        rot(&mit_lauf(&|l| l["einstellungen"] = json!(null)));
        let lang = format!("/{}", "a".repeat(4095));
        assert!(
            mit_lauf(&|l| l["programm"] = json!(lang)).is_ok(),
            "4096 bytes"
        );
        let zu_lang = format!("/{}", "a".repeat(4096));
        rot(&mit_lauf(&|l| l["programm"] = json!(zu_lang)));
        rot(&mit_lauf(&|l| l["einstellungen"] = json!(zu_lang)));
        rot(&mit_lauf(&|l| l["env"] = json!({"A=B": "1"})));
        rot(&mit_lauf(&|l| l["env"] = json!({"A": 1})));
        for g in [
            json!([1, 9]),
            json!([30, 0]),
            json!([1001, 9]),
            json!([30, 1001]),
            json!([30]),
            json!("x"),
            json!([true, 9]),
        ] {
            rot(&mit_lauf(&|l| l["groesse"] = g.clone()));
        }
        assert!(mit_lauf(&|l| l["groesse"] = json!([2, 1])).is_ok());
        assert!(mit_lauf(&|l| l["groesse"] = json!([1000, 1000])).is_ok());
    }

    /// `lauf.pflichten` (Nachtrag 08.12.2026 "Entwurfsmarkierung"): optional, an absolute path, nothing else.
    #[test]
    fn lauf_pflichten_optional_und_absolut() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        let l = mit_lauf(&|_| {}).expect("ok").lauf.expect("lauf");
        assert_eq!(l.pflichten, None);
        let l = mit_lauf(&|l| l["pflichten"] = json!("/etc/werkbank/pflichten.json"))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(l.pflichten.as_deref(), Some("/etc/werkbank/pflichten.json"));
        for schlecht in [
            json!("relativ"),
            json!(""),
            json!(1),
            json!(null),
            json!("/a\u{0}b"),
        ] {
            let e = mit_lauf(&|l| l["pflichten"] = schlecht.clone());
            assert!(
                format!("{e:?}").contains("lauf.pflichten muss ein absoluter Pfad sein"),
                "{schlecht}: {e:?}"
            );
        }
    }

    /// `lauf.entwurf` (Nachtrag 08.12.2026 "Entwurfsmarkierung", point 1a): optional, an absolute path, nothing else.
    #[test]
    fn lauf_entwurf_optional_und_absolut() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        let l = mit_lauf(&|_| {}).expect("ok").lauf.expect("lauf");
        assert_eq!(l.entwurf, None);
        let l = mit_lauf(&|l| l["entwurf"] = json!("/var/lib/werkbank/entwurf"))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(l.entwurf.as_deref(), Some("/var/lib/werkbank/entwurf"));
        assert_eq!(l.pflichten, None, "a key of its own");
        for schlecht in [
            json!("relativ"),
            json!(""),
            json!(1),
            json!(null),
            json!("/a\u{0}b"),
        ] {
            let e = mit_lauf(&|l| l["entwurf"] = schlecht.clone());
            assert!(
                format!("{e:?}").contains("lauf.entwurf muss ein absoluter Pfad sein"),
                "{schlecht}: {e:?}"
            );
        }
    }

    #[test]
    fn lauf_schutzstand_und_firmenvorgabe_optional() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        let l = mit_lauf(&|_| {}).expect("ok").lauf.expect("lauf");
        assert_eq!(
            (
                l.einschluss_probelauf,
                l.halter_eingerichtet,
                l.firmendatei,
                l.firmenvorgabe,
                l.vorgabe_helfer,
                l.protokoll
            ),
            (None, None, None, None, None, None)
        );
        let l = mit_lauf(&|l| {
            l["einschluss_probelauf"] = json!("2026-11-27");
            l["halter_eingerichtet"] = json!("2024-02-29");
            l["firmendatei"] = json!("/etc/werkbank/vorgabe.json");
            l["firmenvorgabe"] = json!("/etc/werkbank/vorgabe/firmenvorgabe.json");
            l["vorgabe_helfer"] = json!("/run/werkbank-vorgabe/vorgabe.sock");
            l["protokoll"] = json!("/var/lib/werkbank/protokoll");
        })
        .expect("ok")
        .lauf
        .expect("lauf");
        assert_eq!(l.einschluss_probelauf.as_deref(), Some("2026-11-27"));
        assert_eq!(l.halter_eingerichtet.as_deref(), Some("2024-02-29"));
        assert_eq!(l.firmendatei.as_deref(), Some("/etc/werkbank/vorgabe.json"));
        assert_eq!(
            l.firmenvorgabe.as_deref(),
            Some("/etc/werkbank/vorgabe/firmenvorgabe.json")
        );
        assert_eq!(
            l.vorgabe_helfer.as_deref(),
            Some("/run/werkbank-vorgabe/vorgabe.sock")
        );
        assert_eq!(l.protokoll.as_deref(), Some("/var/lib/werkbank/protokoll"));
        for k in ["einschluss_probelauf", "halter_eingerichtet"] {
            for schlecht in [
                json!("2026-02-29"),
                json!("2026-13-01"),
                json!("2026-00-10"),
                json!("2026-04-31"),
                json!("0000-01-01"),
                json!("2026-1-01"),
                json!("2026-11-27 "),
                json!("2026/11/27"),
                json!("２026-11-27"),
                json!(20_261_127),
                json!(null),
            ] {
                let e = mit_lauf(&|l| l[k] = schlecht.clone());
                assert!(
                    format!("{e:?}").contains(&format!("lauf.{k} muss ein Datum sein")),
                    "{k} {schlecht}: {e:?}"
                );
            }
        }
        for k in [
            "firmendatei",
            "firmenvorgabe",
            "vorgabe_helfer",
            "protokoll",
        ] {
            for schlecht in [json!("relativ"), json!(""), json!(1), json!("/a\u{0}b")] {
                let e = mit_lauf(&|l| l[k] = schlecht.clone());
                assert!(
                    format!("{e:?}").contains(&format!("lauf.{k} muss ein absoluter Pfad sein")),
                    "{k} {schlecht}: {e:?}"
                );
            }
        }
        assert!(datum_gut("2000-02-29") && !datum_gut("1900-02-29") && datum_gut("9999-12-31"));
        assert!(datum_gut("2024-02-29") && !datum_gut("2023-02-29") && datum_gut("2023-02-28"));
        for schlecht in [
            "2026x11-27",
            "2026-11x27",
            "2026-00-10",
            "0000-01-01",
            "2026-04-31",
        ] {
            assert!(!datum_gut(schlecht), "{schlecht}");
        }
    }

    #[test]
    fn lauf_sitzungen_optional_und_ein_absoluter_pfad() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        assert_eq!(
            mit_lauf(&|_| {}).expect("ok").lauf.expect("lauf").sitzungen,
            None
        );
        let l = mit_lauf(&|l| l["sitzungen"] = json!("/var/lib/s"))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(l.sitzungen.as_deref(), Some("/var/lib/s"));
        let lang = format!("/{}", "a".repeat(4095));
        assert!(mit_lauf(&|l| l["sitzungen"] = json!(lang)).is_ok());
        for schlecht in [
            json!("relativ"),
            json!(""),
            json!(5),
            json!(null),
            json!("/a\u{0}b"),
            json!(format!("/{}", "a".repeat(4096))),
        ] {
            let e = mit_lauf(&|l| l["sitzungen"] = schlecht.clone());
            assert!(
                format!("{e:?}").contains("lauf.sitzungen muss ein absoluter Pfad sein"),
                "{schlecht}: {e:?}"
            );
        }
    }

    #[test]
    fn lauf_ziellisten_und_laufzeit_optional_und_absolute_pfade() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        let l = mit_lauf(&|_| {}).expect("ok").lauf.expect("lauf");
        assert_eq!((l.ziellisten, l.laufzeit), (None, None));
        let l = mit_lauf(&|l| l["ziellisten"] = json!("/var/lib/werkbank/nutzer/sitzungen"))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(
            l.ziellisten.as_deref(),
            Some("/var/lib/werkbank/nutzer/sitzungen")
        );
        let l = mit_lauf(&|l| l["laufzeit"] = json!("/var/lib/werkbank/l/1000"))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(l.laufzeit.as_deref(), Some("/var/lib/werkbank/l/1000"));
        let lang = format!("/{}", "a".repeat(4095));
        assert!(mit_lauf(&|l| l["ziellisten"] = json!(lang)).is_ok());
        assert!(mit_lauf(&|l| l["laufzeit"] = json!(lang)).is_ok());
        for schluessel in ["ziellisten", "laufzeit"] {
            for schlecht in [
                json!("relativ"),
                json!(""),
                json!(5),
                json!(null),
                json!("/a\u{0}b"),
                json!(format!("/{}", "a".repeat(4096))),
            ] {
                let e = mit_lauf(&|l| l[schluessel] = schlecht.clone());
                assert!(
                    format!("{e:?}")
                        .contains(&format!("lauf.{schluessel} muss ein absoluter Pfad sein")),
                    "{schluessel} {schlecht}: {e:?}"
                );
            }
        }
    }

    #[test]
    fn lauf_marker_datei_und_marker_ordner_optional_und_absolute_pfade() {
        let mit_lauf = |f: &dyn Fn(&mut Value)| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                f(&mut l);
                o.insert("lauf".into(), l);
            })
        };
        let lauf = |a: Result<Startdatei, StartFehler>| a.expect("ok").lauf.expect("lauf");
        let l = lauf(mit_lauf(&|_| {}));
        assert_eq!((l.marker_datei, l.marker_ordner), (None, None));
        let l = lauf(mit_lauf(&|l| {
            l["marker_datei"] = json!("/run/user/1000/werkbank-probelauf/marker.json");
            l["marker_ordner"] = json!("/var/lib/z");
        }));
        assert_eq!(
            l.marker_datei.as_deref(),
            Some("/run/user/1000/werkbank-probelauf/marker.json")
        );
        assert_eq!(l.marker_ordner.as_deref(), Some("/var/lib/z"));
        let lang = format!("/{}", "a".repeat(4095));
        assert!(mit_lauf(&|l| l["marker_datei"] = json!(lang)).is_ok());
        assert!(mit_lauf(&|l| l["marker_ordner"] = json!(lang)).is_ok());
        for (schluessel, zeile) in [
            (
                "marker_datei",
                "lauf.marker_datei muss ein absoluter Pfad sein",
            ),
            (
                "marker_ordner",
                "lauf.marker_ordner muss ein absoluter Pfad sein",
            ),
        ] {
            for schlecht in [
                json!("relativ"),
                json!(""),
                json!(5),
                json!(null),
                json!("/a\u{0}b"),
                json!(format!("/{}", "a".repeat(4096))),
            ] {
                let e = mit_lauf(&|l| l[schluessel] = schlecht.clone());
                assert!(format!("{e:?}").contains(zeile), "{schlecht}: {e:?}");
            }
        }
    }

    #[test]
    fn lauf_start_kennungen_max_nur_im_pruefmodus_von_1_bis_256() {
        let mit_max = |n: Option<Value>, pruefmodus: bool| {
            ohne_kind(|o| {
                o.insert("pruefmodus".into(), json!(pruefmodus));
                let mut l = lauf_gut();
                if let Some(n) = n {
                    l["start_kennungen_max"] = n;
                }
                o.insert("lauf".into(), l);
            })
            .map(|s| s.lauf.expect("l").start_kennungen_max)
        };
        assert_eq!(mit_max(None, false).expect("ohne"), 256);
        assert_eq!(mit_max(Some(json!(1)), true).expect("1"), 1);
        assert_eq!(mit_max(Some(json!(256)), true).expect("256"), 256);
        for falsch in [json!(0), json!(257), json!("2"), json!(1.5)] {
            assert!(mit_max(Some(falsch), true).is_err());
        }
        assert!(mit_max(Some(json!(2)), false).is_err());
    }

    #[test]
    fn lauf_start_kennungen_frist_ms_nur_im_pruefmodus_von_1_bis_300000() {
        let mit_frist = |n: Option<Value>, pruefmodus: bool| {
            ohne_kind(|o| {
                o.insert("pruefmodus".into(), json!(pruefmodus));
                let mut l = lauf_gut();
                if let Some(n) = n {
                    l["start_kennungen_frist_ms"] = n;
                }
                o.insert("lauf".into(), l);
            })
            .map(|s| s.lauf.expect("l").start_kennungen_frist_ms)
        };
        assert_eq!(mit_frist(None, false).expect("ohne"), 300_000);
        assert_eq!(mit_frist(Some(json!(1)), true).expect("1"), 1);
        assert_eq!(mit_frist(Some(json!(300_000)), true).expect("max"), 300_000);
        for falsch in [json!(0), json!(300_001), json!("2"), json!(1.5)] {
            assert!(mit_frist(Some(falsch), true).is_err());
        }
        assert!(mit_frist(Some(json!(2)), false).is_err());
    }

    #[test]
    fn lauf_nummer_max_nur_im_pruefmodus_von_1_bis_999999999() {
        let mit_max = |n: Value, pruefmodus: bool| {
            ohne_kind(|o| {
                o.insert("pruefmodus".into(), json!(pruefmodus));
                let mut l = lauf_gut();
                l["nummer_max"] = n;
                o.insert("lauf".into(), l);
            })
        };
        assert_eq!(
            mit_max(json!(1), true)
                .expect("1")
                .lauf
                .expect("l")
                .nummer_max,
            1
        );
        assert_eq!(
            mit_max(json!(999_999_999), true)
                .expect("999999999")
                .lauf
                .expect("l")
                .nummer_max,
            999_999_999
        );
        assert_eq!(
            mit_max(json!(7), true)
                .expect("7")
                .lauf
                .expect("l")
                .nummer_max,
            7
        );
        for schlecht in [
            json!(0),
            json!(1_000_000_000),
            json!(-1),
            json!(1.5),
            json!("3"),
            json!(true),
        ] {
            rot(&mit_max(schlecht, true));
        }
        rot(&mit_max(json!(3), false));
    }

    #[test]
    fn lauf_beendet_max_nur_im_pruefmodus_von_1_bis_256() {
        let mit_max = |n: Value, pruefmodus: bool| {
            ohne_kind(|o| {
                o.insert("pruefmodus".into(), json!(pruefmodus));
                let mut l = lauf_gut();
                l["beendet_max"] = n;
                o.insert("lauf".into(), l);
            })
        };
        for gut in [1, 3, 256] {
            let l = mit_max(json!(gut), true).expect("valid").lauf.expect("l");
            assert_eq!(l.beendet_max, gut);
        }
        for schlecht in [json!(0), json!(257), json!(-1), json!(1.5), json!("3")] {
            rot(&mit_max(schlecht, true));
        }
        rot(&mit_max(json!(3), false));
    }

    #[test]
    fn lauf_rahmen_max_nur_im_pruefmodus_von_1_bis_255() {
        let mit_max = |n: Value, pruefmodus: bool| {
            ohne_kind(|o| {
                o.insert("pruefmodus".into(), json!(pruefmodus));
                let mut l = lauf_gut();
                l["rahmen_max"] = n;
                o.insert("lauf".into(), l);
            })
        };
        for gut in [1, 7, 255] {
            let l = mit_max(json!(gut), true).expect("valid").lauf.expect("l");
            assert_eq!(l.rahmen_max, gut);
        }
        for schlecht in [
            json!(0),
            json!(256),
            json!(-1),
            json!(1.5),
            json!("3"),
            json!(true),
        ] {
            rot(&mit_max(schlecht, true));
        }
        rot(&mit_max(json!(3), false));
    }

    #[test]
    fn lauf_anfang_ohne_kind_und_kennungen_von_starten() {
        for gut in [json!(null), json!([])] {
            assert!(
                ohne_kind(|o| {
                    o.insert(
                        "anfang".into(),
                        json!({"personen": {"anna": {}}, "sitzungen": gut}),
                    );
                })
                .is_ok()
            );
        }
        rot(&ohne_kind(|o| {
            o.insert(
                "anfang".into(),
                json!({"personen": {"anna": {}}, "sitzungen": [{"id": "x"}]}),
            );
        }));
        rot(&ohne_kind(|o| {
            o.insert(
                "anfang".into(),
                json!({"personen": {"anna": {}}, "sitzungen": {}}),
            );
        }));
        rot(&ohne_kind(|o| {
            o.insert("anfang".into(), json!({"personen": {"bert": {}}}));
        }));
        // the identifier of the session of `kind` may not look like `s-<n>`
        let kennung = |id: &str| {
            mit(|o| {
                o.insert("lauf".into(), lauf_gut());
                o["anfang"]["sitzungen"][0]["id"] = json!(id);
            })
        };
        for belegt in ["s-1", "s-12", "s-01", "s-0"] {
            rot(&kennung(belegt));
        }
        for frei in ["s-", "s-a", "s-1a", "x-1", "s1", "S-1", "s--1", "s-alpha"] {
            assert!(kennung(frei).is_ok(), "{frei}");
        }
        // without `lauf` the identifier is free
        assert!(mit(|o| o["anfang"]["sitzungen"][0]["id"] = json!("s-1")).is_ok());
        assert!(ist_start_kennung("s-5") && !ist_start_kennung("s-") && !ist_start_kennung("s-5x"));
    }

    /// Nachtrag "Modellwahl beim Start", point 2: only the test build reads `lauf.start_frist_ms` (1 to 330000 ms); the delivered
    /// build refuses the key, and without it there is no value (the fixed deadline of the service holds).
    #[test]
    fn die_frist_des_worker_starts_setzt_nur_der_pruefbau() {
        let mit_frist = |w: Option<Value>| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                if let Some(w) = &w {
                    l["start_frist_ms"] = w.clone();
                }
                o.insert("lauf".into(), l);
            })
        };
        let ohne = mit_frist(None).expect("ok").lauf.expect("lauf");
        assert_eq!(ohne.start_frist_ms, None);
        for ms in [1_u64, 1500, 330_000] {
            let r = mit_frist(Some(json!(ms)));
            if cfg!(feature = "pruefbau") {
                assert_eq!(r.expect("ok").lauf.expect("lauf").start_frist_ms, Some(ms));
            } else {
                assert!(r.is_err(), "{ms}");
            }
        }
        for schlecht in [
            json!(0),
            json!(330_001),
            json!(-1),
            json!(1.5),
            json!("1500"),
            json!(null),
        ] {
            assert!(mit_frist(Some(schlecht.clone())).is_err(), "{schlecht}");
        }
    }

    /// Nachtrag "Routenlage (A46, A129)": `lauf.routenlage` is optional and an absolute path.
    #[test]
    fn routenlage_ist_wahlweise_ein_absoluter_pfad() {
        let mit = |w: Option<Value>| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                if let Some(w) = &w {
                    l["routenlage"] = w.clone();
                }
                o.insert("lauf".into(), l);
            })
        };
        assert_eq!(mit(None).expect("ok").lauf.expect("lauf").routenlage, None);
        let l = mit(Some(json!("/etc/werkbank/routenlage.json")))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(
            l.routenlage.as_deref(),
            Some("/etc/werkbank/routenlage.json")
        );
        for schlecht in [
            json!("routenlage.json"),
            json!(1),
            json!(null),
            json!({"pfad": "/r"}),
        ] {
            assert!(mit(Some(schlecht.clone())).is_err(), "{schlecht}");
        }
    }

    /// Nachtrag "Modellwahl beim Start", point 3: `lauf.modellwahl` is optional and exactly `{"heim": <absolute path>}`.
    #[test]
    fn modellwahl_ist_wahlweise_genau_ein_absolutes_heim() {
        let mit = |w: Option<Value>| {
            ohne_kind(|o| {
                let mut l = lauf_gut();
                if let Some(w) = &w {
                    l["modellwahl"] = w.clone();
                }
                o.insert("lauf".into(), l);
            })
        };
        assert_eq!(
            mit(None).expect("ok").lauf.expect("lauf").modellwahl_heim,
            None
        );
        let l = mit(Some(json!({"heim": "/home/beispiel"})))
            .expect("ok")
            .lauf
            .expect("lauf");
        assert_eq!(l.modellwahl_heim.as_deref(), Some("/home/beispiel"));
        for schlecht in [
            json!({}),
            json!({"heim": "heim"}),
            json!({"heim": 1}),
            json!({"heim": "/h", "x": 1}),
            json!("/h"),
            json!(null),
        ] {
            assert!(mit(Some(schlecht.clone())).is_err(), "{schlecht}");
        }
    }
}

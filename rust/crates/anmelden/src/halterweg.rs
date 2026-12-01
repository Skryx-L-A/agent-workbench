//! The sign-in under Windows (contract 9, section 3d): the order of the steps, the two lines to the holder and their answers, the
//! environment of the child `copilot login`, the search of the CLI by `PATH` and `PATHEXT`, the names of the throw-away homes and
//! the console events. Everything here is pure and built on every system, so that the tests run on the Mac and under Linux; the
//! system stands behind the trait [`Welt`], whose Windows form lies in `src/sys/windows.rs`.
//!
//! The token never leaves this module except in the line of `anmeldung.uebergeben` (Base64, holder contract, section 4); no error
//! and no note names it.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::fehler::Fehler;
use crate::form::{Fund, Token, token_aus_config, token_form_ok};

/// The name of the secret at the holder (holder contract, section 4; the name of the key file under Linux).
pub const NAME: &str = "anmeldung.copilot";

/// The name of the pipe of the holder (`\\.\pipe\wb-halter`, holder contract, section 2.2).
pub const KANAL: &str = "wb-halter";

/// The name of the virtual service account of the holder (`NT SERVICE\wb-halter`): its SID must own the pipe instance.
pub const DIENST: &str = "wb-halter";

/// The `id` of the question `schluessel.vorhanden`.
pub const ID_VORHANDEN: u64 = 1;

/// The `id` of the hand-over `anmeldung.uebergeben`.
pub const ID_UEBERGEBEN: u64 = 2;

/// The longest answer line of the holder that is read (without the LF). The two answers here have fewer than 100 bytes.
pub const ANTWORT_MAX: usize = 4096;

/// The prefix of the name of a throw-away home: `wb-anmelden-<pid>-<nanos>` (contract 9, section 3a).
const WEGWERF_PRAEFIX: &str = "wb-anmelden-";

/// The extensions that count when `PATHEXT` is missing or empty (the default of `cmd.exe`, reduced to programs and scripts).
const PATHEXT_VORGABE: &str = ".COM;.EXE;.BAT;.CMD";

/// The variables of the caller that the CLI may keep (contract 9, section 3, step 6; the same list as under Linux).
pub const DURCHREICHEN: [&str; 14] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
    "NO_PROXY",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
    "TERM",
    "LANG",
    "LC_ALL",
];

/// The form of the call (contract 9, section 2): `(uebernehmen, neu)`.
///
/// # Errors
/// `Aufruf` for every other form.
pub fn aufruf_lesen(args: &[&str]) -> Result<(bool, bool), Fehler> {
    match args {
        ["copilot"] => Ok((false, false)),
        ["copilot", "--neu"] => Ok((false, true)),
        ["copilot", "--uebernehmen"] => Ok((true, false)),
        ["copilot", "--uebernehmen", "--neu"] => Ok((true, true)),
        _ => Err(Fehler::Aufruf),
    }
}

/// Base64 with padding (RFC 4648, section 4), the form of `wert_b64`.
#[must_use]
pub fn base64(daten: &[u8]) -> String {
    const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b = [
            block[0],
            block.get(1).copied().unwrap_or(0),
            block.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, schritt) in [18_u32, 12, 6, 0].into_iter().enumerate() {
            if i <= block.len() {
                aus.push(char::from(ZEICHEN[((n >> schritt) & 63) as usize]));
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

/// One request line: the canonical bytes of `wert` (RFC 8785, holder contract, section 3) and LF. The values here are objects of
/// ASCII texts and small whole numbers; `serde_json` writes their keys sorted and without blanks, which is the canonical form.
fn zeile(wert: &Value) -> Vec<u8> {
    let mut bytes = wert.to_string().into_bytes();
    bytes.push(b'\n');
    bytes
}

/// Step 2 under Windows: `schluessel.vorhanden` with `name` [`NAME`] (role `oberflaeche`, the own account).
#[must_use]
pub fn anfrage_vorhanden() -> Vec<u8> {
    zeile(&json!({"fassung": 1, "id": ID_VORHANDEN, "name": NAME, "op": "schluessel.vorhanden"}))
}

/// Step 9 under Windows: `anmeldung.uebergeben` with `name` [`NAME`] and `wert_b64`, the token without LF in Base64.
#[must_use]
pub fn anfrage_uebergeben(token: &Token) -> Vec<u8> {
    zeile(&json!({
        "fassung": 1,
        "id": ID_UEBERGEBEN,
        "name": NAME,
        "op": "anmeldung.uebergeben",
        "wert_b64": base64(token.as_str().as_bytes()),
    }))
}

/// A successful answer of the holder to the request `id`: one JSON object with `art` `antwort`, `fassung` 1, the same `id`, `ok`
/// `true` and besides these exactly the keys `mehr` (holder contract, section 5). Every other line is `HalterAbgelehnt`: a code of
/// the holder, a broken line, another `id` or another field. The code of the holder is never read out.
fn gelungen(zeile: &[u8], id: u64, mehr: &[&str]) -> Result<Map<String, Value>, Fehler> {
    let Ok(Value::Object(karte)) = serde_json::from_slice::<Value>(zeile) else {
        return Err(Fehler::HalterAbgelehnt);
    };
    let gleich = karte.get("art") == Some(&json!("antwort"))
        && karte.get("fassung") == Some(&json!(1))
        && karte.get("id") == Some(&json!(id))
        && karte.get("ok") == Some(&json!(true))
        && karte.len() == 4 + mehr.len()
        && mehr.iter().all(|k| karte.contains_key(*k));
    if gleich {
        Ok(karte)
    } else {
        Err(Fehler::HalterAbgelehnt)
    }
}

/// The answer to [`anfrage_vorhanden`]: `vorhanden` as a bool.
///
/// # Errors
/// `HalterAbgelehnt` for every answer but a successful one with a bool `vorhanden`.
pub fn vorhanden_aus(zeile: &[u8]) -> Result<bool, Fehler> {
    match gelungen(zeile, ID_VORHANDEN, &["vorhanden"])?.get("vorhanden") {
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(Fehler::HalterAbgelehnt),
    }
}

/// The answer to [`anfrage_uebergeben`]: only `ok: true` without another field is a success.
///
/// # Errors
/// `HalterAbgelehnt` for every other answer.
pub fn uebergeben_aus(zeile: &[u8]) -> Result<(), Fehler> {
    gelungen(zeile, ID_UEBERGEBEN, &[]).map(|_| ())
}

/// One exchange on an open connection to the holder: writes `anfrage` (with its LF) and reads one answer line of at most
/// [`ANTWORT_MAX`] bytes before its LF. Returns the line without LF.
///
/// # Errors
/// `HalterAbgelehnt` when the write or the read fails, the connection ends before the LF or the line is too long: the connection
/// existed, so the holder did not take the request.
pub fn fragen(strom: &mut (impl Read + Write), anfrage: &[u8]) -> Result<Vec<u8>, Fehler> {
    strom
        .write_all(anfrage)
        .map_err(|_| Fehler::HalterAbgelehnt)?;
    let mut zeile = Vec::new();
    let mut byte = [0_u8; 1];
    loop {
        match strom.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => return Ok(zeile),
            Ok(1) if zeile.len() < ANTWORT_MAX => zeile.push(byte[0]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => return Err(Fehler::HalterAbgelehnt),
        }
    }
}

/// The token of the `config.json` the CLI wrote into the throw-away home (contract 9, steps 7 and 8).
///
/// # Errors
/// `KeinToken` when the text holds not exactly one token in the measured form (M1), `FormFalsch` when the token has not the form
/// of step 8.
pub fn token_aus(text: &[u8]) -> Result<Token, Fehler> {
    match token_aus_config(text) {
        Fund::Eins(token) if token_form_ok(token.as_str()) => Ok(token),
        Fund::Eins(_) => Err(Fehler::FormFalsch),
        _ => Err(Fehler::KeinToken),
    }
}

/// The console event as the number of a signal of the same meaning, for the exit code `128 + n` (contract 9, section 3d: the
/// codes are fixed by the build): `CTRL_C_EVENT` (0) as SIGINT (2, exit 130), `CTRL_BREAK_EVENT` (1) as SIGTERM (15, exit 143) and
/// `CTRL_CLOSE_EVENT` (2, the window closes) as SIGHUP (1, exit 129). Any other event is none of them.
#[must_use]
pub fn konsole_signal(ereignis: u32) -> Option<i32> {
    match ereignis {
        0 => Some(2),
        1 => Some(15),
        2 => Some(1),
        _ => None,
    }
}

/// The name of the throw-away home of this run.
#[must_use]
pub fn wegwerf_name(pid: u32, nanos: u128) -> String {
    format!("{WEGWERF_PRAEFIX}{pid}-{nanos}")
}

/// The pid in the name of a throw-away home (contract 9, section 3a): exactly `wb-anmelden-<pid>-<nanos>`, both parts non-empty
/// runs of ASCII digits, the pid a number from 1 to `u32::MAX`. `None` for every other name.
#[must_use]
pub fn rest_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(WEGWERF_PRAEFIX)?;
    let (pid, nanos) = rest.split_once('-')?;
    let ziffern = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !ziffern(pid) || !ziffern(nanos) {
        return None;
    }
    pid.parse::<u32>().ok().filter(|p| *p > 0)
}

/// The folders of a Windows `PATH`: split at `;`, without empty parts and without the quotes around a part.
#[must_use]
pub fn suchpfad_teile(suchpfad: &OsStr) -> Vec<PathBuf> {
    suchpfad
        .to_string_lossy()
        .split(';')
        .map(|t| t.trim_matches('"'))
        .filter(|t| !t.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// The file names under which `name` may stand: `name` with each extension of `PATHEXT` (in its order; the default when it is
/// missing or empty). A name without an extension is never a program under Windows.
#[must_use]
pub fn kandidaten(name: &str, pathext: Option<&OsStr>) -> Vec<String> {
    let text = pathext
        .map(OsStr::to_string_lossy)
        .filter(|t| !t.trim().is_empty())
        .map_or_else(|| PATHEXT_VORGABE.to_owned(), std::borrow::Cow::into_owned);
    text.split(';')
        .map(str::trim)
        .filter(|e| e.starts_with('.') && e.len() > 1)
        .map(|e| format!("{name}{}", e.to_ascii_lowercase()))
        .collect()
}

/// The first file `<ordner>\<name><ext>` of the folders of `suchpfad` in order, and within a folder in the order of `PATHEXT`, for
/// which `ist_datei` holds.
#[must_use]
pub fn finde(
    suchpfad: &OsStr,
    pathext: Option<&OsStr>,
    name: &str,
    ist_datei: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let namen = kandidaten(name, pathext);
    suchpfad_teile(suchpfad)
        .into_iter()
        .flat_map(|ordner| namen.iter().map(move |n| ordner.join(n)))
        .find(|p| ist_datei(p))
}

/// `PATH` for the CLI: the folders of `suchpfad` without every folder that holds a program `gh` (contract 9, step 6), joined with
/// `;`.
#[must_use]
pub fn pfad_ohne_gh(
    suchpfad: &OsStr,
    pathext: Option<&OsStr>,
    ist_datei: impl Fn(&Path) -> bool,
) -> OsString {
    let gh = kandidaten("gh", pathext);
    let bleiben: Vec<String> = suchpfad_teile(suchpfad)
        .into_iter()
        .filter(|ordner| !gh.iter().any(|n| ist_datei(&ordner.join(n))))
        .map(|o| o.to_string_lossy().into_owned())
        .collect();
    OsString::from(bleiben.join(";"))
}

/// Everything the environment of the child gets (contract 9, section 3d, step 6).
pub struct Kindumgebung<'a> {
    /// The variables of the caller of the list [`DURCHREICHEN`] that are set.
    pub durchreichen: &'a [(OsString, OsString)],
    /// The folder `heim` of the throw-away home.
    pub heim: &'a Path,
    /// The folder `heim\.copilot`.
    pub copilot_heim: &'a Path,
    /// `PATH` without the folders with `gh` ([`pfad_ohne_gh`]).
    pub pfad: OsString,
    /// `SystemRoot` of the system, if known.
    pub system_root: Option<OsString>,
    /// `PATHEXT` of the system, if known.
    pub pathext: Option<OsString>,
}

/// The whole environment of `copilot login` under Windows; the caller clears every other variable. The variables of the caller
/// come first, the fixed ones after them, so that a fixed one always wins (`NODE_USE_SYSTEM_CA` is `1` whatever the caller set).
/// No CA is set by the command (decision W5: the certificate store stays unchanged); `NODE_EXTRA_CA_CERTS` of the caller passes.
#[must_use]
pub fn kindumgebung(k: Kindumgebung<'_>) -> Vec<(OsString, OsString)> {
    let mut alle: Vec<(OsString, OsString)> = k
        .durchreichen
        .iter()
        .filter(|(n, _)| DURCHREICHEN.iter().any(|d| OsStr::new(d) == n))
        .cloned()
        .collect();
    let fest: [(&str, Option<OsString>); 7] = [
        ("HOME", Some(k.heim.as_os_str().to_owned())),
        ("USERPROFILE", Some(k.heim.as_os_str().to_owned())),
        ("COPILOT_HOME", Some(k.copilot_heim.as_os_str().to_owned())),
        ("PATH", Some(k.pfad)),
        ("NODE_USE_SYSTEM_CA", Some(OsString::from("1"))),
        ("SystemRoot", k.system_root),
        ("PATHEXT", k.pathext),
    ];
    alle.extend(
        fest.into_iter()
            .filter_map(|(n, w)| w.map(|w| (OsString::from(n), w))),
    );
    alle
}

/// What a successful run reports besides the hand-over.
#[derive(Debug, PartialEq, Eq)]
pub struct Gespeichert {
    /// `false`: no keychain tool was asked (under Windows always; contract 9, OPEN 12).
    pub bund_geprueft: bool,
}

/// The system as the steps of section 3d need it. The Windows form lies in `src/sys/windows.rs`; the tests give a stand-in.
pub trait Welt {
    /// Step 1a: deletes the left-overs of dead runs and returns their number.
    ///
    /// # Errors
    /// `RestNichtLoeschbar`.
    fn reste_raeumen(&mut self) -> Result<usize, Fehler>;
    /// Writes one note line (with LF) to stderr.
    fn hinweis(&mut self, zeile: &str);
    /// One request at the holder on a connection of its own, after the check of the owner of the pipe instance; returns the answer
    /// line without LF ([`fragen`]).
    ///
    /// # Errors
    /// `HalterFehlt` when the pipe is missing, busy or owned by another; `HalterAbgelehnt` when the exchange fails.
    fn halter(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Fehler>;
    /// Step 4: the CLI `copilot` in the `PATH` of the caller.
    fn cli_finden(&mut self) -> Option<PathBuf>;
    /// Step 5: makes the throw-away home with `heim\.copilot\settings.json`; on an error nothing of it stays.
    ///
    /// # Errors
    /// `HeimNichtAnlegbar`.
    fn heim_anlegen(&mut self) -> Result<(), Fehler>;
    /// Step 6: runs `copilot login --device-code` in the throw-away home and waits for it; on a console event it ends the CLI.
    ///
    /// # Errors
    /// `LoginAbgebrochen`, `Signal`.
    fn login(&mut self, cli: &Path) -> Result<(), Fehler>;
    /// Step 7: the bytes of `heim\.copilot\config.json` (at most 1 MiB).
    ///
    /// # Errors
    /// `KeinToken` when the file is missing or cannot be read.
    fn config_lesen(&mut self) -> Result<Vec<u8>, Fehler>;
    /// Step 10: deletes the throw-away home (only through handles). A failure leaves a left-over for the next start.
    fn heim_loeschen(&mut self);
    /// The console event that came, as a signal number ([`konsole_signal`]).
    fn signal(&mut self) -> Option<i32>;
    /// Step 11: `true` when the keychain was asked, `false` when it was not.
    ///
    /// # Errors
    /// `EchteAnmeldung` when a login of the CLI lies in the real home.
    fn echtes_heim_pruefen(&mut self) -> Result<bool, Fehler>;
}

/// The steps of section 3d in their order; the first error ends the run. The throw-away home goes on every way after it was made.
///
/// # Errors
/// Every `Fehler` of the steps; `DateiDa` when the holder has the secret already and `neu` is missing.
pub fn ablauf(w: &mut impl Welt, neu: bool) -> Result<Gespeichert, Fehler> {
    let n = w.reste_raeumen()?;
    if n > 0 {
        w.hinweis(&format!(
            "Hinweis: Reste frueherer Anmeldungen wurden geloescht: {n}"
        ));
    }
    let vorhanden = vorhanden_aus(&w.halter(&anfrage_vorhanden())?)?;
    if vorhanden && !neu {
        return Err(Fehler::DateiDa);
    }
    let cli = w.cli_finden().ok_or(Fehler::CliFehlt)?;
    w.heim_anlegen()?;
    let ergebnis = anmelden_und_uebergeben(w, &cli);
    w.heim_loeschen();
    ergebnis?;
    w.echtes_heim_pruefen()
        .map(|bund_geprueft| Gespeichert { bund_geprueft })
}

/// Steps 6 to 9: the login, the token, the last look for a console event, the hand-over.
fn anmelden_und_uebergeben(w: &mut impl Welt, cli: &Path) -> Result<(), Fehler> {
    w.login(cli)?;
    let token = token_aus(&w.config_lesen()?)?;
    if let Some(n) = w.signal() {
        return Err(Fehler::Signal(n));
    }
    uebergeben_aus(&w.halter(&anfrage_uebergeben(&token))?)
}

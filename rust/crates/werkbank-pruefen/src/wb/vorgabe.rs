//! `wb vorgabe pruefen [<konto>]` and `wb vorgabe zeigen [<konto>]` (contract `rust/spec/paket`, section "Das Programm wb unter
//! Windows", part "wb vorgabe"): the files that an administrator sets. `pruefen` and `zeigen` only read; `setzen harness` writes
//! the one file of the harnesses, `setzen route-lokal` the route `lokal` of `vorgabe.json` of a person, `setzen schluessel` one
//! entry of `schluessel` in `lauf.json` of a person, `setzen zielrepo` one target repository in the options file of the export gate
//! of a person, `setzen repo-projekt` the project of one remote in the same file.
//!
//! - `pruefen` reads each file of the list of the system ([`dateien`]) with the reader of the product and prints one line per
//!   file with a fixed code, without content, path, SID or name; then one closing line. rc 0 when every file is good, rc 1 for
//!   any finding, rc 64 for a wrong call.
//! - `setzen harness <name> <programm> [--ordner <pfad>]…` (Windows only) enters one harness into `admin\harness.json`
//!   ([`setzen`]).
//! - `setzen route-lokal <konto> --ziel <url> --modell <name>` (Windows only) sets the route `lokal` in `vorgabe.json` of a person
//!   ([`setzen::route`]).
//! - `setzen schluessel <konto> <route> <pfad>` (Windows only) sets the path of the key file of a local route in `lauf.json` of a
//!   person ([`setzen::schluessel`]); it never opens the key file.
//! - `setzen zielrepo <konto> <url>` (Linux only) enters the normal form of `url` into `push_tor.zielrepos` of the options file
//!   that `hook.json` of the person names ([`setzen::zielrepo`]).
//! - `setzen repo-projekt <konto> <url> <projekt>` (Linux only) maps the normal form of `url` to `projekt` in
//!   `push_tor.repo_projekte` of the same file, on the same way of writing ([`setzen::repo_projekt`]).
//! - `zeigen` prints the values of the files that were read, in a fixed order, without secrets; a file that cannot be read gives
//!   its code instead of values.
//! - `zeigen --alle` (both systems, without `<konto>`) prints every key of the catalogue of `regelebenen` with default, value of the
//!   company, effective value and origin, and the value of the service ([`alle`]; A30, A134).
//!
//! The files of a person (`lauf.json`, `vorgabe.json`, `einschluss.json` in `lauf\<SID>\`) are read only with `<konto>`, and only
//! under Windows; under Linux each of them is a single file of the machine and the call takes no account.
//!
//! Each form is judged by the reader of the product: `vorgabe_leser::pruefen_oder_fehlt` (company default, with owner and list),
//! `laufdateien::harness_datei`, `halter::konfig::lesen_als`, `einstellungen::lesen` (`vorgabe.json`) and
//! `einschluss::konfig_windows::lesen` (stages 1 to 9), `lauf::konfig_form` (`lauf.json`, the reader of "Lauf starten"). A file whose
//! reader of the product is not linked into `wb` (`anker\stamm.json`) gives `wb.vorgabe_leser_fehlt` (red, never quietly green):
//! `wb` has no second parser of its own. Nothing here but [`setzen`] changes the machine.

use einschluss::konfig_windows;
use serde_json::Value;
use winsys::Sid;

use super::{Echt, Ende, System, laufdateien, laufordner};

pub mod alle;
pub mod setzen;
use crate::bewerte::{Ergebnis, Strom};

/// The files an administrator sets, by their fixed name in the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Datei {
    /// The company default `firmenvorgabe.json` (`regelebenen` 15.12.4).
    Firmenvorgabe,
    /// The file of the harnesses `admin\harness.json` (Windows only).
    Harness,
    /// The file of the holder `halter.json` (holder contract 2.2a, 2.3a).
    Halter,
    /// The root file of the release anchor `anker\stamm.json` (freigabe-anker 3.1).
    Anker,
    /// The run file `lauf.json`.
    Lauf,
    /// The default of the firm for the network targets `vorgabe.json` (settings contract 2).
    Vorgabe,
    /// The enclosure file `einschluss.json` of a person (Windows only).
    Einschluss,
}

impl Datei {
    /// The fixed name in the lines (ASCII, no path).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Datei::Firmenvorgabe => "firmenvorgabe",
            Datei::Harness => "harness",
            Datei::Halter => "halter",
            Datei::Anker => "anker",
            Datei::Lauf => "lauf",
            Datei::Vorgabe => "vorgabe",
            Datei::Einschluss => "einschluss",
        }
    }

    /// Whether `wb` holds the reader of the product for this file. The others wait for their reader (dependency of the crate).
    #[must_use]
    pub fn leser_da(self) -> bool {
        !matches!(self, Datei::Anker)
    }
}

/// The system whose files are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plattform {
    /// `%ProgramData%\agent-workbench\…`.
    Windows,
    /// `/etc/werkbank/…` (also any other system that is not Windows).
    Linux,
}

/// One file of the list: which, whether the pilot needs it, whether it belongs to a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eintrag {
    /// The file.
    pub datei: Datei,
    /// A missing file is a finding (`true`) or allowed (`false`).
    pub noetig: bool,
    /// The file lies in the run folder of a person (read only with `<konto>`).
    pub person: bool,
}

const fn e(datei: Datei, noetig: bool, person: bool) -> Eintrag {
    Eintrag {
        datei,
        noetig,
        person,
    }
}

/// The files of `plattform` in their fixed order.
#[must_use]
pub fn dateien(plattform: Plattform) -> &'static [Eintrag] {
    const WINDOWS: [Eintrag; 6] = [
        e(Datei::Firmenvorgabe, false, false),
        e(Datei::Harness, true, false),
        e(Datei::Halter, true, false),
        e(Datei::Lauf, true, true),
        e(Datei::Vorgabe, true, true),
        e(Datei::Einschluss, true, true),
    ];
    const LINUX: [Eintrag; 5] = [
        e(Datei::Firmenvorgabe, false, false),
        e(Datei::Halter, true, false),
        e(Datei::Anker, false, false),
        e(Datei::Lauf, true, false),
        e(Datei::Vorgabe, true, false),
    ];
    match plattform {
        Plattform::Windows => &WINDOWS,
        Plattform::Linux => &LINUX,
    }
}

/// What the opening of a file gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lesung {
    /// The bytes, at most the bound of the reader and one more.
    Bytes(Vec<u8>),
    /// The file is missing.
    Fehlt,
    /// The file or a folder above it is redirected, not kept by the administrators, or has an open list.
    Unsicher,
    /// A call of the system failed.
    System,
}

/// The verdict on one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Befund {
    /// Read and in the form of its contract.
    Gut,
    /// Missing, and not needed.
    FehltErlaubt,
    /// Missing, but needed.
    Fehlt,
    /// Redirected or not kept by the administrators.
    Unsicher,
    /// Against the form of its contract, with the code of the reader where it has one.
    Form(Option<&'static str>),
    /// The reader of the product is not linked into `wb` yet.
    LeserFehlt,
    /// A call of the system failed.
    System,
}

impl Befund {
    /// Whether the verdict counts as a finding (rc 1).
    #[must_use]
    pub fn rot(self) -> bool {
        !matches!(self, Befund::Gut | Befund::FehltErlaubt)
    }

    /// The fixed code of the line.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Befund::Gut => "wb.vorgabe_gut",
            Befund::FehltErlaubt => "wb.vorgabe_fehlt_erlaubt",
            Befund::Fehlt => "wb.vorgabe_fehlt",
            Befund::Unsicher => "wb.vorgabe_unsicher",
            Befund::Form(_) => "wb.vorgabe_form",
            Befund::LeserFehlt => "wb.vorgabe_leser_fehlt",
            Befund::System => "wb.vorgabe_system",
        }
    }

    /// The fixed line for `datei` (ASCII, no path, no SID, no name).
    #[must_use]
    pub fn zeile(self, datei: Datei) -> String {
        let d = datei.name();
        let satz = match self {
            Befund::Gut => "Die Datei hat die Form ihres Vertrags",
            Befund::FehltErlaubt => "Die Datei fehlt; sie ist nicht noetig",
            Befund::Fehlt => "Die Datei fehlt; sie ist noetig",
            Befund::Unsicher => {
                "Die Datei ist umgelenkt oder nicht in der Hand der Administratoren"
            }
            Befund::Form(_) => "Die Datei hat eine falsche Form",
            Befund::LeserFehlt => "Der Leser des Produkts ist in wb noch nicht eingebunden",
            Befund::System => "Ein Aufruf des Systems scheiterte",
        };
        match self {
            Befund::Form(Some(c)) => format!("{}: {satz} ({d}, {c}).", self.code()),
            _ => format!("{}: {satz} ({d}).", self.code()),
        }
    }
}

/// The line when the account of `<konto>` is not a person of this machine or cannot be checked; the files of the person are
/// then not read.
pub const KONTO: &str =
    "wb.vorgabe_konto: Das Konto ist keine Person dieses Rechners oder nicht pruefbar.";

/// The closing line when every file is good.
pub const GRUEN: &str = "wb.vorgabe_gruen: Jede Datei ist gut.";

/// The closing line with `n` findings.
#[must_use]
pub fn rot(n: usize) -> String {
    format!("wb.vorgabe_rot: {n} Befunde.")
}

/// What `wb vorgabe` reads from the machine. [`Echt`] is the real form; the tests use their own.
pub trait Quelle {
    /// The system of the list of files.
    fn plattform(&self) -> Plattform;
    /// The SID of the person `konto` (the way of `wb laufordner anlegen`, step 3).
    ///
    /// # Errors
    /// The end of the lookup; every one of them is the line [`KONTO`].
    fn person(&self, konto: &str) -> Result<Sid, Ende>;
    /// The folder of the installation (for the check of the harness folders).
    ///
    /// # Errors
    /// The end of the lookup.
    fn installation(&self) -> Result<String, Ende>;
    /// Opens `datei` (of the person `person` for a file of a person) as the product opens it and reads its bytes.
    fn lesen(&self, datei: Datei, person: Option<&Sid>) -> Lesung;
    /// The whole content of the company default through `vorgabe_leser::pruefen_oder_fehlt`, the reader of the service and of
    /// "Lauf starten": `Ok(None)` when the file is missing.
    ///
    /// # Errors
    /// The verdict of the failure ([`firmenvorgabe_befund`]).
    fn firmenvorgabe(&self) -> Result<Option<Value>, Befund>;
    /// The effective values of `sicht` of the service by key (`regelebenen` 15.5, the field `werte` of the message
    /// `Einstellungen`), for `zeigen --alle` ([`alle`]).
    ///
    /// # Errors
    /// The fixed code why the service is not reached. `wb` holds no client of the channel of the service yet (it accepts only the
    /// account of its person), so every source says [`alle::DIENST_FEHLT`] unless it gives its own way.
    fn dienst_sicht(&self) -> Result<serde_json::Map<String, Value>, &'static str> {
        Err(alle::DIENST_FEHLT)
    }
    /// Writes the line of a refused `wb vorgabe setzen` ([`ablehnung_zeile`]) into the log of the machine, with the account of
    /// the caller (A135; package contract, part "wb vorgabe"). A failed write changes nothing: the call has ended already.
    fn ablehnung_melden(&self, _zeile: &str) {}
}

/// The subcommands of `wb vorgabe setzen` by name; another word of the call stands as `unbekannt` (no input of the caller in the
/// log).
const SETZEN_BEFEHLE: [&str; 5] = [
    "harness",
    "route-lokal",
    "schluessel",
    "zielrepo",
    "repo-projekt",
];

/// The codes of `wb vorgabe setzen` that refuse a change for a missing authority: no rights of an administrator, a file or folder
/// not in the hand of the administrators, a run file of the person that differs from its list. A wrong call (`wb.aufruf`), a
/// value out of form and a failure of the system are no such refusal and are not logged (package contract, part "wb vorgabe").
pub const BEFUGNIS_CODES: [&str; 5] = [
    "wb.nicht_erhoeht",
    "wb.harness_unsicher",
    "wb.paketordner_unsicher",
    "wb.vorgabe_datei_unsicher",
    "wb.laufdatei_fremd",
];

/// The line of a `wb vorgabe setzen` refused for a missing authority, for the log of the machine, without the account (A135):
/// `wb vorgabe setzen <befehl> abgelehnt: <code>`. `<befehl>` is one of [`SETZEN_BEFEHLE`] or `unbekannt`; `<code>` the code of
/// the first line of the result, one of [`BEFUGNIS_CODES`]. No path, no value, no name. `None` for every other call, for rc 0 and
/// for every other code.
#[must_use]
pub fn ablehnung_zeile(argumente: &[&str], ergebnis: &Ergebnis) -> Option<String> {
    let ["setzen", rest @ ..] = argumente else {
        return None;
    };
    if ergebnis.rc == 0 {
        return None;
    }
    let befehl = rest
        .first()
        .copied()
        .filter(|b| SETZEN_BEFEHLE.contains(b))
        .unwrap_or("unbekannt");
    let code = ergebnis
        .zeilen
        .first()
        .and_then(|z| z.split(':').next())
        .filter(|c| BEFUGNIS_CODES.contains(c))?;
    Some(format!("wb vorgabe setzen {befehl} abgelehnt: {code}"))
}

/// The line with the account of the caller as a number, never as a name (the log of Windows is read by every user):
/// ` (konto uid <n>)` under Linux, ` (konto sid <SID>)` under Windows, ` (konto unbekannt)` when it cannot be read.
#[must_use]
pub fn mit_konto(zeile: &str, uid: Option<u32>, sid: Option<&str>) -> String {
    match (uid, sid) {
        (_, Some(s)) => format!("{zeile} (konto sid {s})"),
        (Some(u), None) => format!("{zeile} (konto uid {u})"),
        (None, None) => format!("{zeile} (konto unbekannt)"),
    }
}

/// The real user id of this process under Unix (`/proc/self/status`), `None` elsewhere.
#[cfg(unix)]
fn eigene_uid() -> Option<u32> {
    crate::sammeln::reale_uid()
}

/// The real user id of this process under Unix; Windows names the account by its SID.
#[cfg(not(unix))]
fn eigene_uid() -> Option<u32> {
    None
}

/// The id of the event of a refused `wb vorgabe setzen` in the Application log of Windows, source `wb`.
pub const EREIGNIS_ABLEHNUNG: u32 = 135;

/// Writes `text` into the log of the machine. Linux: `/usr/bin/logger` with tag `wb-vorgabe` and priority `auth.warning` (the
/// journal through syslog; no new package, no shell). Windows: the Application log, source `wb`, warning, id
/// [`EREIGNIS_ABLEHNUNG`] (`dienstrahmen`). A failure is ignored.
fn systemprotokoll(text: &str) {
    #[cfg(windows)]
    {
        let _ = dienstrahmen::sys::protokoll_ereignis_von(
            "wb",
            dienstrahmen::ereignis::Ereignistyp::Warnung,
            EREIGNIS_ABLEHNUNG,
            text,
        );
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("/usr/bin/logger")
            .args(["-t", "wb-vorgabe", "-p", "auth.warning", "--", text])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// The code of `vorgabe_leser` for a file that is missing in a folder that passed, unsafe, or whose call failed.
pub const FIRMENVORGABE_UNSICHER: &str = "firmenvorgabe.datei_unsicher";

/// The verdict of the code of an error of `vorgabe_leser`: [`FIRMENVORGABE_UNSICHER`] is [`Befund::Unsicher`], every other code
/// (`firmenvorgabe.ladefehler`) is [`Befund::Form`] with that code.
#[must_use]
pub fn firmenvorgabe_befund(code: &'static str) -> Befund {
    if code == FIRMENVORGABE_UNSICHER {
        Befund::Unsicher
    } else {
        Befund::Form(Some(code))
    }
}

/// The parts of a key that `zeigen` never prints, without regard to case: keys, tokens, secrets and passwords by name, and the
/// accounts (names, uids, SIDs) of `admins` and `konten`. Such a key stands as `(verborgen)` (in doubt not shown).
pub const VERBORGEN: [&str; 8] = [
    "schluessel",
    "token",
    "geheim",
    "passwort",
    "kid",
    "admins",
    "konten",
    "secret",
];

/// The text of a hidden value.
pub const VERBORGEN_WERT: &str = "(verborgen)";

/// Whether `zeigen` hides the value of the key `schluessel` ([`VERBORGEN`]).
#[must_use]
pub fn verborgen(schluessel: &str) -> bool {
    let k = schluessel.to_ascii_lowercase();
    VERBORGEN.iter().any(|v| k.contains(v))
}

/// The leaves of `wert` below the key `pfad` as pairs `a.b[0].c` and value, in the order of the reader; a hidden key
/// ([`verborgen`]) stands once with [`VERBORGEN_WERT`], an empty object or list with `{}` or `[]`.
pub fn flach(pfad: &str, wert: &Value, aus: &mut Werte) {
    match wert {
        Value::Object(m) if !m.is_empty() => {
            for (k, v) in m {
                let p = if pfad.is_empty() {
                    k.clone()
                } else {
                    format!("{pfad}.{k}")
                };
                if verborgen(k) {
                    aus.push((p, VERBORGEN_WERT.to_owned()));
                } else {
                    flach(&p, v, aus);
                }
            }
        }
        Value::Array(a) if !a.is_empty() => {
            for (i, v) in a.iter().enumerate() {
                flach(&format!("{pfad}[{i}]"), v, aus);
            }
        }
        Value::String(t) => aus.push((pfad.to_owned(), t.clone())),
        anders => aus.push((pfad.to_owned(), anders.to_string())),
    }
}

/// The values of the bytes of a file that its reader has accepted, read once more without a duplicate key
/// (`crate::ohne_doppel`, the reader of the manifest) only to print them.
fn werte_von(bytes: &[u8]) -> Werte {
    let mut w = Vec::new();
    if let Ok(wert) = crate::ohne_doppel::lesen(bytes) {
        flach("", &wert, &mut w);
    }
    w
}

/// The values of a file that `zeigen` prints, as pairs of key and value.
pub type Werte = Vec<(String, String)>;

/// The verdict on `datei` from the reading `lesung`, with the values of the file when it is good.
#[must_use]
pub fn urteil(eintrag: Eintrag, lesung: Lesung, quelle: &impl Quelle) -> (Befund, Werte) {
    let bytes = match lesung {
        Lesung::Bytes(b) => b,
        Lesung::Fehlt if eintrag.noetig => return (Befund::Fehlt, Vec::new()),
        Lesung::Fehlt => return (Befund::FehltErlaubt, Vec::new()),
        Lesung::Unsicher => return (Befund::Unsicher, Vec::new()),
        Lesung::System => return (Befund::System, Vec::new()),
    };
    match eintrag.datei {
        Datei::Harness => {
            let Ok(installation) = quelle.installation() else {
                return (Befund::System, Vec::new());
            };
            match laufdateien::harness_datei(&bytes, &installation) {
                Ok(h) => (Befund::Gut, harness_werte(&h)),
                Err(_) => (Befund::Form(None), Vec::new()),
            }
        }
        Datei::Einschluss => match konfig_windows::lesen(&bytes) {
            Ok(d) => (Befund::Gut, einschluss_werte(&d)),
            Err(f) => (Befund::Form(Some(f.code())), Vec::new()),
        },
        Datei::Halter => {
            let plattform = match quelle.plattform() {
                Plattform::Windows => halter::konfig::Plattform::Windows,
                Plattform::Linux => halter::konfig::Plattform::Linux,
            };
            match halter::konfig::lesen_als(&bytes, plattform) {
                Ok(_) => (Befund::Gut, werte_von(&bytes)),
                Err(_) => (Befund::Form(None), Vec::new()),
            }
        }
        Datei::Vorgabe => match einstellungen::lesen(&bytes) {
            Ok(_) => (Befund::Gut, werte_von(&bytes)),
            Err(f) => (Befund::Form(Some(f.code())), Vec::new()),
        },
        Datei::Lauf => {
            if lauf_form(quelle.plattform(), &bytes) {
                (Befund::Gut, werte_von(&bytes))
            } else {
                // the reader of "Lauf starten" gives no code of its own in this form: every fault is `lauf.konfig_kaputt`
                (Befund::Form(Some("lauf.konfig_kaputt")), Vec::new())
            }
        }
        Datei::Firmenvorgabe | Datei::Anker => (Befund::LeserFehlt, Vec::new()),
    }
}

/// Whether `bytes` is `lauf.json` in the form of the reader of "Lauf starten" for `plattform`: `lauf::konfig_form::lesen_text_windows`
/// under Windows, `lauf::konfig::lesen_text` under Linux. Both give `None` for every fault.
fn lauf_form(plattform: Plattform, bytes: &[u8]) -> bool {
    match plattform {
        Plattform::Windows => lauf::konfig_form::lesen_text_windows(bytes).is_some(),
        Plattform::Linux => lauf_linux(bytes),
    }
}

#[cfg(unix)]
fn lauf_linux(bytes: &[u8]) -> bool {
    lauf::konfig::lesen_text(bytes).is_some()
}

/// Outside Unix the Linux form is never read (fail closed).
#[cfg(not(unix))]
fn lauf_linux(_bytes: &[u8]) -> bool {
    false
}

/// The values of the file of the harnesses: no secret by its contract (decision of the orchestrator, 11.12.2026).
fn harness_werte(h: &laufdateien::Harness) -> Werte {
    let mut w = vec![("fassung".to_owned(), "1".to_owned())];
    for name in laufdateien::HARNESSE {
        if let Some(Value::String(p)) = h.harness.get(name) {
            w.push((format!("harness.{name}"), p.clone()));
        }
    }
    for o in &h.ordner {
        w.push(("programmordner".to_owned(), o.clone()));
    }
    w
}

/// The values of the enclosure file: no secret by its contract (windows-einschluss, "Einschlussdatei").
fn einschluss_werte(d: &konfig_windows::Einschlussdatei) -> Werte {
    let mut w = vec![("fassung".to_owned(), d.fassung.to_string())];
    for p in &d.projektwurzeln {
        w.push(("projektwurzeln".to_owned(), p.clone()));
    }
    for p in &d.programmordner {
        w.push(("programmordner".to_owned(), p.clone()));
    }
    let shell = match d.shell {
        konfig_windows::Shell::Powershell => "powershell",
    };
    w.push(("shell".to_owned(), shell.to_owned()));
    w
}

/// What both subcommands read: the verdict and the values of each file in the order of the list, and whether the account was
/// found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// Each file read, with its verdict and its values.
    pub dateien: Vec<(Datei, Befund, Werte)>,
    /// `Some(false)` when `<konto>` was given and is no person; `None` without `<konto>`.
    pub konto_gut: Option<bool>,
}

/// Reads every file of the list for the person `konto`, if given. Without `konto` the files of a person are left out.
#[must_use]
pub fn lesen(konto: Option<&str>, quelle: &impl Quelle) -> Stand {
    let person = konto.map(|k| quelle.person(k));
    let konto_gut = person.as_ref().map(Result::is_ok);
    let mut dateien = Vec::new();
    for eintrag in dateien_von(quelle.plattform()) {
        let sid = match (&person, eintrag.person) {
            (_, false) => None,
            (Some(Ok(sid)), true) => Some(sid),
            (_, true) => continue,
        };
        let (befund, werte) = if !eintrag.datei.leser_da() {
            (Befund::LeserFehlt, Vec::new())
        } else if eintrag.datei == Datei::Firmenvorgabe {
            firmenvorgabe_urteil(*eintrag, quelle.firmenvorgabe())
        } else {
            urteil(*eintrag, quelle.lesen(eintrag.datei, sid), quelle)
        };
        dateien.push((eintrag.datei, befund, werte));
    }
    Stand { dateien, konto_gut }
}

/// The verdict on the company default from the answer of its reader.
#[must_use]
pub fn firmenvorgabe_urteil(
    eintrag: Eintrag,
    antwort: Result<Option<Value>, Befund>,
) -> (Befund, Werte) {
    match antwort {
        Ok(Some(inhalt)) => {
            let mut w = Vec::new();
            flach("", &inhalt, &mut w);
            (Befund::Gut, w)
        }
        Ok(None) if eintrag.noetig => (Befund::Fehlt, Vec::new()),
        Ok(None) => (Befund::FehltErlaubt, Vec::new()),
        Err(b) => (b, Vec::new()),
    }
}

fn dateien_von(plattform: Plattform) -> impl Iterator<Item = &'static Eintrag> {
    dateien(plattform).iter()
}

/// The lines and the exit code of `wb vorgabe pruefen`.
#[must_use]
pub fn pruefen(stand: &Stand) -> Ergebnis {
    let mut zeilen: Vec<String> = stand.dateien.iter().map(|(d, b, _)| b.zeile(*d)).collect();
    let mut n = stand.dateien.iter().filter(|(_, b, _)| b.rot()).count();
    if stand.konto_gut == Some(false) {
        zeilen.push(KONTO.to_owned());
        n += 1;
    }
    zeilen.push(if n == 0 { GRUEN.to_owned() } else { rot(n) });
    Ergebnis {
        rc: u8::from(n > 0),
        strom: Strom::Stdout,
        zeilen,
    }
}

/// A value in ASCII: every character outside `0x20..=0x7e` stands as `\u{<hex>}`, so a line never carries a control character
/// or a byte outside ASCII.
#[must_use]
pub fn ascii(text: &str) -> String {
    use std::fmt::Write;
    let mut aus = String::with_capacity(text.len());
    for c in text.chars() {
        if (' '..='~').contains(&c) {
            aus.push(c);
        } else {
            let _ = write!(aus, "\\u{{{:x}}}", u32::from(c));
        }
    }
    aus
}

/// The lines and the exit code of `wb vorgabe zeigen`: per good file `<datei>.<schluessel> = <wert>` in the order of the reader;
/// per other file `<datei> = <code>`. rc 0 when every file is good or allowed to be missing, rc 1 otherwise.
#[must_use]
pub fn zeigen(stand: &Stand) -> Ergebnis {
    let mut zeilen = Vec::new();
    let mut rot = false;
    for (d, b, werte) in &stand.dateien {
        if *b == Befund::Gut {
            for (k, v) in werte {
                zeilen.push(format!("{}.{} = {}", d.name(), ascii(k), ascii(v)));
            }
        } else {
            rot |= b.rot();
            zeilen.push(format!("{} = {}", d.name(), b.code()));
        }
    }
    if stand.konto_gut == Some(false) {
        rot = true;
        zeilen.push(KONTO.to_owned());
    }
    Ergebnis {
        rc: u8::from(rot),
        strom: Strom::Stdout,
        zeilen,
    }
}

/// Runs `wb vorgabe <argumente>` against `quelle`: `pruefen` or `zeigen`, with `<konto>` only under Windows; under Windows
/// `setzen harness …` ([`setzen`]), `setzen route-lokal …` ([`setzen::route`]) and `setzen schluessel …` ([`setzen::schluessel`]);
/// under Linux `setzen zielrepo …` ([`setzen::zielrepo`]) and `setzen repo-projekt …` ([`setzen::repo_projekt`]). Every other
/// call is `wb.aufruf` (64).
#[must_use]
pub fn ausfuehren(
    argumente: &[&str],
    quelle: &(impl Quelle + setzen::Schreiber + setzen::route::Schreiber + setzen::zielrepo::Schreiber),
) -> Ergebnis {
    let ergebnis = ausfuehren_ohne_meldung(argumente, quelle);
    // a refusal of `setzen` for a missing authority goes into the log of the machine, with the account (A135)
    if let Some(zeile) = ablehnung_zeile(argumente, &ergebnis) {
        quelle.ablehnung_melden(&zeile);
    }
    ergebnis
}

fn ausfuehren_ohne_meldung(
    argumente: &[&str],
    quelle: &(impl Quelle + setzen::Schreiber + setzen::route::Schreiber + setzen::zielrepo::Schreiber),
) -> Ergebnis {
    if let ["setzen", "zielrepo", r @ ..] = argumente {
        // the place of the options file is fixed only under Linux (package contract, part "wb vorgabe")
        if quelle.plattform() != Plattform::Linux {
            return Ende::Aufruf.ergebnis();
        }
        return setzen::zielrepo::ausfuehren(r, quelle);
    }
    if let ["setzen", "repo-projekt", r @ ..] = argumente {
        // the same file as `setzen zielrepo`, fixed only under Linux
        if quelle.plattform() != Plattform::Linux {
            return Ende::Aufruf.ergebnis();
        }
        return setzen::repo_projekt::ausfuehren(r, quelle);
    }
    if let ["setzen", rest @ ..] = argumente {
        if quelle.plattform() != Plattform::Windows {
            return Ende::Aufruf.ergebnis();
        }
        return match rest {
            ["route-lokal", r @ ..] => setzen::route::ausfuehren(r, quelle),
            ["schluessel", r @ ..] => setzen::schluessel::ausfuehren(r, quelle),
            _ => setzen::ausfuehren(rest, quelle),
        };
    }
    if argumente == ["zeigen", "--alle"] {
        return alle::zeigen(quelle.firmenvorgabe(), &quelle.dienst_sicht());
    }
    let (befehl, konto) = match argumente {
        [b] => (*b, None),
        [b, k] if quelle.plattform() == Plattform::Windows => (*b, Some(*k)),
        _ => return Ende::Aufruf.ergebnis(),
    };
    match befehl {
        "pruefen" => pruefen(&lesen(konto, quelle)),
        "zeigen" => zeigen(&lesen(konto, quelle)),
        _ => Ende::Aufruf.ergebnis(),
    }
}

/// The company default under Linux (`regelebenen` 15.12.4).
pub const LINUX_FIRMENVORGABE: &str = "/etc/werkbank/vorgabe/firmenvorgabe.json";

/// The file of the holder under Linux (holder contract 2.3a).
pub const LINUX_HALTER: &str = "/etc/werkbank/halter.json";

/// The default of the firm for the network targets under Linux (settings contract, "Vorgabe der Firma für die Netzziele").
pub const LINUX_VORGABE: &str = "/etc/werkbank/vorgabe.json";

/// The configuration of "Lauf starten" under Linux (`lauf::konfig::KONFIG_PFAD`; the module `lauf::konfig` exists only on Unix).
pub const LINUX_LAUF: &str = "/etc/werkbank/lauf.json";

/// The service of the holder under Windows (`NT SERVICE\wb-halter`), whose SID is a reader of `halter.json` (holder contract
/// 2.2a, `halter::start_windows::leser`).
pub const HALTER_DIENST: &str = "wb-halter";

/// The most bytes of `vorgabe.json` ("Lauf starten", `konfig_form::VORGABE_MAX`).
pub const VORGABE_MAX: u64 = 65_536;

/// The name of the file of `datei` in the run folder of a person.
fn laufname(datei: Datei) -> Option<&'static str> {
    match datei {
        Datei::Lauf => Some("lauf.json"),
        Datei::Vorgabe => Some("vorgabe.json"),
        Datei::Einschluss => Some("einschluss.json"),
        _ => None,
    }
}

/// The bound of the reading of `datei`: the bound of its reader and one more byte, so that the reader refuses a larger file whole.
fn grenze(datei: Datei) -> u64 {
    let max = match datei {
        Datei::Halter => halter::konfig::GROESSE_MAX as u64,
        Datei::Vorgabe => VORGABE_MAX,
        Datei::Lauf => lauf::konfig_form::KONFIG_MAX,
        Datei::Harness => laufdateien::DATEI_MAX as u64,
        _ => konfig_windows::GROESSE_MAX as u64,
    };
    max + 1
}

/// The reading of an error of `winsys` when a file is opened: missing is [`Lesung::Fehlt`]; a redirection, an entry that is no
/// file, another owner, an open list and another volume are [`Lesung::Unsicher`]; every other error is [`Lesung::System`].
#[must_use]
pub fn oeffnen_fehler(f: winsys::Fehler) -> Lesung {
    match f {
        winsys::Fehler::Fehlt => Lesung::Fehlt,
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen
        | winsys::Fehler::Volume => Lesung::Unsicher,
        _ => Lesung::System,
    }
}

/// The reading of an end of [`System::harness_datei`].
#[must_use]
pub fn harness_lesung(e: Ende) -> Lesung {
    match e {
        Ende::HarnessFehlt => Lesung::Fehlt,
        Ende::HarnessUnsicher | Ende::OrtFremd => Lesung::Unsicher,
        _ => Lesung::System,
    }
}

/// The real machine: under Windows through `winsys`, under Linux through the owner and mode of the files.
impl Quelle for Echt {
    fn plattform(&self) -> Plattform {
        if cfg!(windows) {
            Plattform::Windows
        } else {
            Plattform::Linux
        }
    }

    fn person(&self, konto: &str) -> Result<Sid, Ende> {
        laufordner::person(konto, self)
    }

    fn installation(&self) -> Result<String, Ende> {
        System::installation(self)
    }

    fn lesen(&self, datei: Datei, person: Option<&Sid>) -> Lesung {
        if Quelle::plattform(self) == Plattform::Linux {
            return match datei {
                Datei::Halter => unix_lesen(LINUX_HALTER, grenze(datei)),
                Datei::Vorgabe => unix_lesen(LINUX_VORGABE, grenze(datei)),
                Datei::Lauf => unix_lesen(LINUX_LAUF, grenze(datei)),
                _ => Lesung::System,
            };
        }
        let Ok(programmdaten) = self.programmdaten() else {
            return Lesung::System;
        };
        let Some(ebene) = laufordner::ebene(&programmdaten) else {
            return Lesung::System;
        };
        match datei {
            Datei::Harness => {
                match harness_bytes(&format!("{ebene}\\{}", laufdateien::HARNESS_DATEI)) {
                    Ok(b) => Lesung::Bytes(b),
                    Err(e) => harness_lesung(e),
                }
            }
            Datei::Halter => {
                let leser = halter::start_windows::leser(&winsys::dienst_sid(HALTER_DIENST));
                let pfad = format!("{ebene}\\halter\\halter.json");
                begrenzt(
                    winsys::verwaltet_oeffnen_leser(
                        std::path::Path::new(&pfad),
                        winsys::Art::Datei,
                        &leser,
                    ),
                    grenze(datei),
                )
            }
            _ => {
                let (Some(sid), Some(name)) = (person, laufname(datei)) else {
                    return Lesung::System;
                };
                let Some(ordner) = laufordner::pfad(&programmdaten, sid) else {
                    return Lesung::System;
                };
                let pfad = format!("{ordner}\\{name}");
                // the way of "Lauf starten": the person is the reader (steps 4a and 6a)
                begrenzt(
                    winsys::verwaltet_oeffnen(std::path::Path::new(&pfad), winsys::Art::Datei, sid),
                    grenze(datei),
                )
            }
        }
    }

    fn ablehnung_melden(&self, zeile: &str) {
        let sid = if cfg!(windows) {
            winsys::eigene_sid().ok().as_ref().map(Sid::text)
        } else {
            None
        };
        systemprotokoll(&mit_konto(zeile, eigene_uid(), sid.as_deref()));
    }

    fn firmenvorgabe(&self) -> Result<Option<Value>, Befund> {
        let pfad = if Quelle::plattform(self) == Plattform::Windows {
            let programmdaten = self.programmdaten().map_err(|_| Befund::System)?;
            let ebene = laufordner::ebene(&programmdaten).ok_or(Befund::System)?;
            format!(
                "{ebene}\\{}\\{}",
                vorgabe_leser::ORDNER_WINDOWS,
                vorgabe_leser::NAME
            )
        } else {
            LINUX_FIRMENVORGABE.to_owned()
        };
        vorgabe_leser::pruefen_oder_fehlt(&pfad, vorgabe_leser::Eigner::helfer())
            .map(|f| f.map(|f| f.inhalt))
            .map_err(|f| firmenvorgabe_befund(f.text()))
    }
}

/// The bytes of the file of the harnesses `pfad` (at most [`laufdateien::DATEI_MAX`] and one more), opened with
/// `winsys::verwaltet_oeffnen_leser` and the users as the only reader (the list of `admin\` and of `wb vorgabe setzen harness`).
/// `System::harness_datei` names a person besides the users; without a person the users stand once, since the call refuses a
/// reader named twice.
///
/// # Errors
/// The ends of `harness_fehler`; [`Ende::System`] when reading fails.
pub(crate) fn harness_bytes(pfad: &str) -> Result<Vec<u8>, Ende> {
    use std::io::Read;
    let benutzer = Sid::aus_text(super::BENUTZER).map_err(|_| Ende::System)?;
    let griff = winsys::verwaltet_oeffnen_leser(
        std::path::Path::new(pfad),
        winsys::Art::Datei,
        std::slice::from_ref(&benutzer),
    )
    .map_err(super::harness_fehler)?;
    let mut bytes = Vec::new();
    griff
        .take(laufdateien::DATEI_MAX as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Ende::System)?;
    Ok(bytes)
}

/// The bytes of a file opened by `winsys`, at most `max`.
fn begrenzt(griff: Result<std::fs::File, winsys::Fehler>, max: u64) -> Lesung {
    use std::io::Read;
    let griff = match griff {
        Ok(g) => g,
        Err(f) => return oeffnen_fehler(f),
    };
    let mut bytes = Vec::new();
    match griff.take(max).read_to_end(&mut bytes) {
        Ok(_) => Lesung::Bytes(bytes),
        Err(_) => Lesung::System,
    }
}

/// The rule of a file of the administrators under Linux and of its folder, after `lstat`: a folder (`ordner`) or a regular file,
/// no link, owned by root, not writable for group and others (holder contract 2.3a; `lauf` for `vorgabe.json`).
#[must_use]
pub fn unix_gut(art_ordner: bool, art_datei: bool, ordner: bool, uid: u32, modus: u32) -> bool {
    (if ordner { art_ordner } else { art_datei }) && uid == 0 && modus & 0o022 == 0
}

/// Under Linux: the folder and the file `pfad` after [`unix_gut`], then at most `max` bytes. The check is made on the path, not
/// on the open handle; `wb vorgabe` only reads.
#[cfg(unix)]
fn unix_lesen(pfad: &str, max: u64) -> Lesung {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let pfad = std::path::Path::new(pfad);
    let gut = |m: &std::fs::Metadata, ordner: bool| {
        let t = m.file_type();
        unix_gut(t.is_dir(), t.is_file(), ordner, m.uid(), m.mode())
    };
    match pfad.parent().map(std::fs::symlink_metadata) {
        Some(Ok(m)) if gut(&m, true) => {}
        Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Lesung::Fehlt,
        _ => return Lesung::Unsicher,
    }
    match std::fs::symlink_metadata(pfad) {
        Ok(m) if gut(&m, false) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Lesung::Fehlt,
        _ => return Lesung::Unsicher,
    }
    let mut bytes = Vec::new();
    match std::fs::File::open(pfad).and_then(|f| f.take(max).read_to_end(&mut bytes)) {
        Ok(_) => Lesung::Bytes(bytes),
        Err(_) => Lesung::System,
    }
}

/// On a system without Unix owners nothing is read (fail closed).
#[cfg(not(unix))]
fn unix_lesen(_pfad: &str, _max: u64) -> Lesung {
    Lesung::System
}

#[cfg(test)]
mod tests;

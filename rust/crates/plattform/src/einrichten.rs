//! The setup by the installer: `wb-plattform --einrichten [--erst]` and `wb-plattform --entfernen [--rollback]` (contract
//! `rust/spec/windows-einschluss/README.md`, addendum "Einrichtung durch den Installer").
//!
//! The MSI runs the program as `SYSTEM` (custom action, deferred, without impersonation). This module holds the pure part: the
//! call ([`aufruf`]), the exit codes, the access lists of the level `%ProgramData%\agent-workbench` and its folders, the first
//! `halter.json`, the values of the service frame to read back, the five entries of the filter engine, and the course of both
//! modes over a system part ([`System`]). The system part under Windows stands in `src/sys/einrichten_windows.rs`; a test
//! gives a stand-in. Every step is fail closed: the first deviation ends the run with its code, nothing is repaired silently.
//!
//! The exit codes of the program `wb-plattform` over all modes, each with one meaning: 0 success; 5 the search for libraries
//! could not be set (`dllsuche`); 64 an unknown call ([`crate::AUFRUF`]); 69 not under Windows, or the service without the
//! service control manager ([`crate::sys::NICHT_WINDOWS`]); 70 a call of the system failed or a value read back differs
//! ([`SYSTEMAUFRUF`]); 71 a service is missing, or a place is redirected or not as the contract says ([`ORT`]); 73 the level or
//! a folder exists already under `--erst` ([`BESTEHT`]); 77 the process is not `SYSTEM` ([`NICHT_SYSTEM`]); 78 the load check of
//! the C runtime is red ([`crate::sys::LAUFZEIT_FREMD`], the same check and code as at the start of the service); 1 the service
//! ended with an error of the frame.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use dienstrahmen::konfig;
use winsys::Fehler;

use crate::ladepfad::Befund;

/// A call of the system failed, or a value read back differs from the value written (`EX_SOFTWARE`).
pub const SYSTEMAUFRUF: u8 = 70;
/// A service of the frame is missing, or a place is redirected, on another volume, of another owner, or with another access
/// list than the contract names (`EX_OSERR`). alt: 78 in the proposal of the package; 78 is the load check of the service.
pub const ORT: u8 = 71;
/// The level or one of its folders exists already under `--erst` (`EX_CANTCREAT`).
pub const BESTEHT: u8 = 73;
/// The process does not run as `SYSTEM` (`EX_NOPERM`).
pub const NICHT_SYSTEM: u8 = 77;

/// The services of the frame whose configuration `--einrichten` sets and reads back, in this order.
pub const DIENSTE: [&str; 2] = ["wb-plattform", "wb-halter"];
/// The required privileges of the service `wb-plattform`: `SeChangeNotifyPrivilege` alone, without `SeImpersonatePrivilege`
/// (contract, section "Einrichtung durch den Installer", values of the frame of the services; assignment of the orchestrator,
/// 03.12.2026). The service no longer reads the token of its caller; its `ImpersonateNamedPipeClient` before the first read
/// fails with 1368 with and without the privilege, and with `SeChangeNotifyPrivilege` alone 100 of 100 `lauf_start` were ok
/// (measured in the Windows VM). alt: [`konfig::RECHTE`] for every service.
pub const RECHTE_PLATTFORM: [&str; 1] = ["SeChangeNotifyPrivilege"];
/// The required privileges of the service `wb-halter`: `SeChangeNotifyPrivilege` alone, without `SeImpersonatePrivilege`
/// (same section; decision of the orchestrator, 03.12.2026). The holder impersonates its peer at the level identification
/// after the first read; as a service with `SeChangeNotifyPrivilege` alone 100 of 100 peer runs were ok (measured in the
/// Windows VM). alt: [`konfig::RECHTE`].
pub const RECHTE_HALTER: [&str; 1] = ["SeChangeNotifyPrivilege"];

/// The required privileges that `--einrichten` sets for the service `dienst` and expects when it reads them back:
/// [`RECHTE_PLATTFORM`] for `wb-plattform`, [`RECHTE_HALTER`] for `wb-halter`, and [`konfig::RECHTE`] of the frame for every
/// other service.
#[must_use]
pub fn rechte_von(dienst: &str) -> &'static [&'static str] {
    match dienst {
        "wb-plattform" => &RECHTE_PLATTFORM,
        "wb-halter" => &RECHTE_HALTER,
        _ => &konfig::RECHTE,
    }
}
/// The account of the holder; its SID stands in the lists of `halter\` and `halter.json`.
pub const HALTER_KONTO: &str = r"NT SERVICE\wb-halter";
/// The account of the platform service; its SID gets the five entries of the filter engine.
pub const PLATTFORM_KONTO: &str = winsys::PLATTFORM_KONTO;
/// The name of the level below `%ProgramData%`.
pub const EBENE: &str = "agent-workbench";
/// `SERVICE_SID_TYPE_UNRESTRICTED`.
pub const SID_UNBESCHRAENKT: u32 = 1;
/// The SID of `SYSTEM`.
pub const SYSTEM_SID: &str = "S-1-5-18";

/// The access list of the level: administrators and `SYSTEM` full access, users read and execute, inherited (the value of the
/// package, `EBENE_SDDL` in `rust/paket/bau.py`).
pub const EBENE_SDDL: &str = "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
/// The access list of `lauf\`: users only traverse, not inherited (the value of the package, `LAUF_SDDL`).
pub const LAUF_SDDL: &str = "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x100020;;;BU)";
/// The access list of `admin\`: the list of the level, protected and set at the creation; administrators and `SYSTEM` full
/// access, users read, no right to write for users or service SIDs, the owner as the level (decision of the orchestrator,
/// 02.12.2026).
pub const ADMIN_SDDL: &str = EBENE_SDDL;

/// The name of the mark of a first installation below the level: a folder that only `--erst` makes, right after the level, and
/// that `--einrichten` without `--erst` removes when the installation has gone through (the commit action of the MSI, and every
/// update or repair). While it stands, the level and everything in it come from a run of `--erst` that has not gone through, and
/// only then does `--entfernen --rollback` take anything (package contract, part B4, OPEN 42).
pub const MARKE: &str = "erst-offen";
/// The access list of the mark: administrators and `SYSTEM` full access, nothing for anyone else, not inherited, owner the
/// administrators. Nobody but an administrator or `SYSTEM` can make a folder of this owner and list in the level.
pub const MARKE_SDDL: &str = "O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)";

/// The path of the mark of a first installation ([`MARKE`]).
#[must_use]
pub fn marke_pfad(programmdaten: &Path) -> PathBuf {
    Teil::Ebene.pfad(programmdaten).join(MARKE)
}

/// The first `halter.json`, the start form of the holder contract (`rust/spec/halter/README.md`, section 2.2a; decision of the
/// orchestrator, 02.12.2026): no account, no role, no target, no server, so the holder serves nobody until an administrator writes
/// the file. alt: the reader of the holder needs one account in `konten` under Windows and ends with 78 on this form until it
/// takes the start form.
pub const HALTER_JSON: &str =
    r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#;

/// One folder of the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Teil {
    /// `%ProgramData%\agent-workbench` itself.
    Ebene,
    /// `lauf\`.
    Lauf,
    /// `halter\`.
    Halter,
    /// `admin\`.
    Admin,
}

impl Teil {
    /// The order of `--erst`: the level first, then its folders.
    pub const ANLEGEN: [Teil; 4] = [Teil::Ebene, Teil::Lauf, Teil::Halter, Teil::Admin];
    /// The order of `--entfernen`: the folders first, the level last.
    pub const ENTFERNEN: [Teil; 4] = [Teil::Admin, Teil::Lauf, Teil::Halter, Teil::Ebene];

    /// The path below `%ProgramData%`.
    #[must_use]
    pub fn pfad(self, programmdaten: &Path) -> PathBuf {
        let ebene = programmdaten.join(EBENE);
        match self {
            Teil::Ebene => ebene,
            Teil::Lauf => ebene.join("lauf"),
            Teil::Halter => ebene.join("halter"),
            Teil::Admin => ebene.join("admin"),
        }
    }

    /// The access list in SDDL; `halter` is the SID of [`HALTER_KONTO`].
    #[must_use]
    pub fn sddl(self, halter: &str) -> String {
        match self {
            Teil::Ebene => EBENE_SDDL.to_owned(),
            Teil::Lauf => LAUF_SDDL.to_owned(),
            Teil::Halter => format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{halter})"),
            Teil::Admin => ADMIN_SDDL.to_owned(),
        }
    }

    /// The fixed word of the folder in a line.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Teil::Ebene => "ebene",
            Teil::Lauf => "lauf",
            Teil::Halter => "halter",
            Teil::Admin => "admin",
        }
    }
}

/// The access list of `halter.json`; `halter` is the SID of [`HALTER_KONTO`].
#[must_use]
pub fn halter_json_sddl(halter: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{halter})")
}

/// The path of `halter.json`.
#[must_use]
pub fn halter_json_pfad(programmdaten: &Path) -> PathBuf {
    Teil::Halter.pfad(programmdaten).join("halter.json")
}

// ---- the call -----------------------------------------------------------------------------------------------------------

/// A mode of the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modus {
    /// `--einrichten`, with `--erst` at the first installation.
    Einrichten {
        /// `--erst`: make the level and its folders (none may exist).
        erst: bool,
    },
    /// `--entfernen`, with `--rollback` as the rollback of `--einrichten --erst`.
    Entfernen {
        /// `--rollback`: takes only what a run of `--erst` made that has not gone through (its mark stands); see [`ausfuehren`].
        /// alt: "the same effect; the mode stands in the event".
        rollback: bool,
    },
}

impl Modus {
    /// The number of the mode in the data of the event: 1 `--einrichten`, 2 `--einrichten --erst`, 3 `--entfernen`,
    /// 4 `--entfernen --rollback`.
    #[must_use]
    pub fn nummer(self) -> u32 {
        match self {
            Modus::Einrichten { erst: false } => 1,
            Modus::Einrichten { erst: true } => 2,
            Modus::Entfernen { rollback: false } => 3,
            Modus::Entfernen { rollback: true } => 4,
        }
    }

    /// The words of the call, for the line on stderr.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Modus::Einrichten { erst: false } => "--einrichten",
            Modus::Einrichten { erst: true } => "--einrichten --erst",
            Modus::Entfernen { rollback: false } => "--entfernen",
            Modus::Entfernen { rollback: true } => "--entfernen --rollback",
        }
    }
}

/// What the arguments of the program ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufruf {
    /// No argument: the service.
    Dienst,
    /// A mode of the setup.
    Einrichtung(Modus),
    /// Anything else: exit code 64.
    Falsch,
}

/// The call from the arguments after the name of the program. Only these forms count, in this order: none, `--einrichten`,
/// `--einrichten --erst`, `--entfernen`, `--entfernen --rollback`. Every other argument, another order, a repetition and an
/// argument that is no UTF-8 is [`Aufruf::Falsch`].
#[must_use]
pub fn aufruf(argumente: &[OsString]) -> Aufruf {
    let mut texte = Vec::with_capacity(argumente.len());
    for a in argumente {
        let Some(t) = a.to_str() else {
            return Aufruf::Falsch;
        };
        texte.push(t);
    }
    match texte.as_slice() {
        [] => Aufruf::Dienst,
        ["--einrichten"] => Aufruf::Einrichtung(Modus::Einrichten { erst: false }),
        ["--einrichten", "--erst"] => Aufruf::Einrichtung(Modus::Einrichten { erst: true }),
        ["--entfernen"] => Aufruf::Einrichtung(Modus::Entfernen { rollback: false }),
        ["--entfernen", "--rollback"] => Aufruf::Einrichtung(Modus::Entfernen { rollback: true }),
        _ => Aufruf::Falsch,
    }
}

/// The line of a call that is [`Aufruf::Falsch`], without its LF.
pub const FALSCH_ZEILE: &str = "wb-plattform: unbekannter Aufruf; erlaubt sind kein Argument (Dienst), --einrichten [--erst] und --entfernen [--rollback]";

/// The line outside Windows, without its LF.
pub const NICHT_WINDOWS_ZEILE: &str =
    "wb-plattform: die Einrichtung läuft nur unter Windows (als SYSTEM, aus dem Installer)";

/// Outside Windows there is nothing to set up: one line on stderr, exit code [`crate::sys::NICHT_WINDOWS`].
#[cfg(not(windows))]
#[must_use]
pub fn programm(_modus: Modus) -> std::process::ExitCode {
    use std::io::Write as _;
    let _ = writeln!(std::io::stderr(), "{NICHT_WINDOWS_ZEILE}");
    std::process::ExitCode::from(crate::sys::NICHT_WINDOWS)
}

/// Under Windows the system part runs the mode (see `src/sys/einrichten_windows.rs`).
#[cfg(windows)]
pub use crate::sys::einrichten_windows::programm;

// ---- the result -----------------------------------------------------------------------------------------------------------

/// The end of a run: the exit code, the step (a fixed word) and a number (the Win32 code, or 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ende {
    /// The exit code.
    pub code: u8,
    /// The step that ended the run, `ok` on success.
    pub schritt: String,
    /// The Win32 code of the step, or 0.
    pub zahl: u32,
}

impl Ende {
    fn ok() -> Self {
        Self {
            code: 0,
            schritt: "ok".to_owned(),
            zahl: 0,
        }
    }

    fn mit(code: u8, schritt: impl Into<String>, zahl: u32) -> Self {
        Self {
            code,
            schritt: schritt.into(),
            zahl,
        }
    }

    /// The end of an error of the system part in the step `schritt`: see [`code_von`].
    #[must_use]
    pub fn aus(schritt: impl Into<String>, fehler: Fehler) -> Self {
        let (code, zahl) = code_von(fehler);
        Self::mit(code, schritt, zahl)
    }

    /// The line on stderr for a code other than 0, without a path or a SID; `None` on success.
    #[must_use]
    pub fn zeile(&self, modus: Modus) -> Option<String> {
        (self.code != 0).then(|| {
            format!(
                "wb-plattform {}: {} plattform.einrichten_{} (Fehler {})",
                modus.wort(),
                self.code,
                self.schritt,
                self.zahl
            )
        })
    }
}

/// `ERROR_SERVICE_DOES_NOT_EXIST`.
pub const DIENST_FEHLT: i32 = 1060;
/// `ERROR_NONE_MAPPED`: `LookupAccountNameW` knows no such account (the service is not installed).
pub const KONTO_FEHLT: i32 = 1332;
/// `ERROR_FILE_NOT_FOUND`: the entry is missing. The system part keeps the code, so that line and event name it.
pub const DATEI_FEHLT: i32 = 2;
/// `ERROR_PATH_NOT_FOUND`: a folder on the way is missing (for instance `%ProgramData%` itself at `--erst`).
pub const WEG_FEHLT: i32 = 3;
/// `ERROR_INVALID_DATA`: the number of a failed query of a final path that has no Win32 code of its own.
pub const UNGUELTIGE_DATEN: u32 = 13;
/// `ERROR_NO_UNICODE_TRANSLATION`: the number of a final path that is not valid UTF-16.
pub const KEIN_UNICODE: u32 = 1113;

/// The exit code and the number of an error of the system part: an existing entry is [`BESTEHT`]; a missing entry, a missing
/// service or account, a redirection, another volume, owner, art or access list is [`ORT`] (with the Win32 code 2, 3, 1060 or
/// 1332 where the system gave one); every other error is [`SYSTEMAUFRUF`] with its code (0 when it has none).
#[must_use]
pub fn code_von(fehler: Fehler) -> (u8, u32) {
    match fehler {
        Fehler::Besteht => (BESTEHT, 183),
        Fehler::Fehlt
        | Fehler::Umgelenkt
        | Fehler::Volume
        | Fehler::Fremd
        | Fehler::Offen
        | Fehler::Art => (ORT, 0),
        Fehler::Os(c @ (DATEI_FEHLT | WEG_FEHLT | DIENST_FEHLT | KONTO_FEHLT)) => {
            (ORT, c.cast_unsigned())
        }
        Fehler::Os(c) => (SYSTEMAUFRUF, c.cast_unsigned()),
        _ => (SYSTEMAUFRUF, 0),
    }
}

/// The number in the finding of the load check when `winsys::kanonisch` fails on a final path: the Win32 code of
/// [`Fehler::Os`], [`KEIN_UNICODE`] for a path that is not valid UTF-16 ([`Fehler::Form`]), and [`UNGUELTIGE_DATEN`] for every
/// other error and for a code 0. The number is never 0, so the line always names a cause; the finding stays red either way.
#[must_use]
pub fn endpfad_code(fehler: Fehler) -> u32 {
    match fehler {
        Fehler::Os(c) if c != 0 => c.cast_unsigned(),
        Fehler::Form => KEIN_UNICODE,
        _ => UNGUELTIGE_DATEN,
    }
}

/// The first event ID of the setup under the source `wb-plattform`. The setup uses 200 to 299, the service its own IDs (70, 99,
/// 101 to 118), so the two ranges never overlap (decision of the owner of the event IDs, 03.12.2026).
pub const EREIGNIS_BASIS: u32 = 200;

/// The event ID of a run of the setup: [`EREIGNIS_BASIS`] plus the exit code.
#[must_use]
pub fn ereignis_id(code: u8) -> u32 {
    EREIGNIS_BASIS + u32::from(code)
}

/// The data of the event of a run (8 bytes): the number of the step's Win32 code and the number of the mode, each as a 32-bit
/// value in little endian. The event ID is [`ereignis_id`] of the exit code; the event has no text.
#[must_use]
pub fn ereignisdaten(modus: Modus, zahl: u32) -> [u8; 8] {
    let mut d = [0u8; 8];
    d[..4].copy_from_slice(&zahl.to_le_bytes());
    d[4..].copy_from_slice(&modus.nummer().to_le_bytes());
    d
}

// ---- the system part ------------------------------------------------------------------------------------------------------

/// The five objects of the filter engine that get an entry for the platform service (requirement A122).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Objekt {
    /// The engine itself, `0xC`.
    Engine,
    /// The container of the sublayers, `0x21`.
    Unterschichten,
    /// The container of the filters, `0x21`.
    Filter,
    /// The layer `FWPM_LAYER_ALE_AUTH_CONNECT_V4`, `0x2`.
    VerbindenV4,
    /// The layer `FWPM_LAYER_ALE_AUTH_CONNECT_V6`, `0x2`.
    VerbindenV6,
}

impl Objekt {
    /// The five objects in their order.
    pub const ALLE: [Objekt; 5] = [
        Objekt::Engine,
        Objekt::Unterschichten,
        Objekt::Filter,
        Objekt::VerbindenV4,
        Objekt::VerbindenV6,
    ];

    /// The access mask of the entry of the platform service (contract windows-einschluss, table "Bausteine und Rechte").
    #[must_use]
    pub fn maske(self) -> u32 {
        match self {
            Objekt::Engine => 0xC,
            Objekt::Unterschichten | Objekt::Filter => 0x21,
            Objekt::VerbindenV4 | Objekt::VerbindenV6 => 0x2,
        }
    }

    /// The fixed word of the object in a line.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Objekt::Engine => "engine",
            Objekt::Unterschichten => "sublayers",
            Objekt::Filter => "filters",
            Objekt::VerbindenV4 => "connect_v4",
            Objekt::VerbindenV6 => "connect_v6",
        }
    }
}

/// The configuration of a service at the service control manager, as read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rahmen {
    /// The required privileges.
    pub rechte: Vec<String>,
    /// The reset of the restart in seconds.
    pub ruecksetzen_s: u32,
    /// The actions after a crash.
    pub aktionen: Vec<konfig::Aktion>,
    /// Whether the actions apply also without a crash.
    pub auch_ohne_absturz: bool,
    /// The type of the service SID.
    pub sid_typ: u32,
}

/// Whether `ist` is the configuration of the frame for the service `dienst` (contract, section "Dienstrahmen", points 5 and 6,
/// the type `unrestricted` of the section "Startform", and the privileges of each service of the section "Einrichtung durch
/// den Installer"):exactly the privileges of [`rechte_von`] in any order, the reset of [`konfig::RUECKSETZEN_S`], the actions of
/// [`konfig::aktionen`] in their order, [`konfig::AUCH_OHNE_ABSTURZ`] and [`SID_UNBESCHRAENKT`].
#[must_use]
pub fn rahmen_gleich(dienst: &str, ist: &Rahmen) -> bool {
    let mut rechte: Vec<&str> = ist.rechte.iter().map(String::as_str).collect();
    rechte.sort_unstable();
    let mut soll = rechte_von(dienst).to_vec();
    soll.sort_unstable();
    rechte == soll
        && ist.ruecksetzen_s == konfig::RUECKSETZEN_S
        && ist.aktionen.as_slice() == konfig::aktionen().as_slice()
        && ist.auch_ohne_absturz == konfig::AUCH_OHNE_ABSTURZ
        && ist.sid_typ == SID_UNBESCHRAENKT
}

/// What became of a folder in `--entfernen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entfernt {
    /// Removed.
    Ja,
    /// Left: it is not empty.
    NichtLeer,
    /// Left: its access list is not the one the setup gives (not an own folder).
    Fremd,
    /// There was no such folder.
    Fehlt,
}

/// The system part of the setup. Every function names the error of the system as a [`Fehler`]; the course in [`ausfuehren`]
/// turns it into the exit code ([`code_von`]). Access lists come and go as SDDL text with owner and DACL.
pub trait System {
    /// The SID of the user of the token of the process (`SYSTEM` is [`SYSTEM_SID`]).
    ///
    /// # Errors
    /// When the token cannot be read.
    fn nutzer_sid(&mut self) -> Result<String, Fehler>;
    /// The load check of the C runtime, as at the start of the service.
    ///
    /// # Errors
    /// The finding of [`crate::ladepfad`].
    fn laufzeit(&mut self) -> Result<(), Befund>;
    /// `%ProgramData%` (`winsys::programmdaten`).
    ///
    /// # Errors
    /// As `winsys::programmdaten`.
    fn programmdaten(&mut self) -> Result<PathBuf, Fehler>;
    /// The SID of the virtual account of the installed service `name`.
    ///
    /// # Errors
    /// `Fehler::Os(1060)` when the service is not installed; the errors of `winsys::konto_sid`.
    fn dienst_sid(&mut self, name: &str) -> Result<String, Fehler>;
    /// Makes the folder `pfad` with the access list `sddl` at its creation.
    ///
    /// # Errors
    /// [`Fehler::Besteht`] when an entry of that name exists (also a link or a junction); [`Fehler::Os`].
    fn ordner_anlegen(&mut self, pfad: &Path, sddl: &str) -> Result<(), Fehler>;
    /// Opens and checks the level with `winsys::eltern_oeffnen` and holds it until the end of the run; returns its access list.
    ///
    /// # Errors
    /// The errors of `winsys::eltern_oeffnen`.
    fn ebene_halten(&mut self, pfad: &Path) -> Result<String, Fehler>;
    /// Opens and checks the level with `winsys::eltern_oeffnen` as [`System::ebene_halten`] does, and closes it again at once:
    /// `--entfernen` checks the level so before it opens it for deletion (the handle of the check does not share deletion).
    ///
    /// # Errors
    /// The errors of `winsys::eltern_oeffnen`.
    fn ebene_pruefen(&mut self, pfad: &Path) -> Result<(), Fehler>;
    /// Whether an entry of the name `pfad` exists (also a link), without opening it.
    ///
    /// # Errors
    /// [`Fehler::Os`] when the system cannot say.
    fn eintrag_da(&mut self, pfad: &Path) -> Result<bool, Fehler>;
    /// Opens the folder `pfad` without following a reparse point, checks that it is a folder, no reparse point and not
    /// redirected, and returns its access list.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] or [`Fehler::Os`] with [`DATEI_FEHLT`] or [`WEG_FEHLT`], [`Fehler::Umgelenkt`], [`Fehler::Art`],
    /// [`Fehler::Os`].
    fn ordner_lesen(&mut self, pfad: &Path) -> Result<String, Fehler>;
    /// Makes the file `pfad` with the access list `sddl` at its creation and writes `inhalt`; `Ok(false)` without a change when
    /// an entry of that name exists.
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn datei_anlegen(&mut self, pfad: &Path, sddl: &str, inhalt: &[u8]) -> Result<bool, Fehler>;
    /// Opens the file `pfad` with `winsys::verwaltet_oeffnen` and the reader `leser` (the check of the holder at its start) and
    /// returns its access list.
    ///
    /// # Errors
    /// The errors of `winsys::verwaltet_oeffnen`.
    fn datei_lesen(&mut self, pfad: &Path, leser: &str) -> Result<String, Fehler>;
    /// Sets the required privileges `rechte`, the restart and the SID type `unrestricted` of the service `name`.
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn rahmen_setzen(&mut self, name: &str, rechte: &[&str]) -> Result<(), Fehler>;
    /// Reads the configuration of the service `name` back.
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn rahmen_lesen(&mut self, name: &str) -> Result<Rahmen, Fehler>;
    /// The DACL of the object of the filter engine, as SDDL (`D:…`).
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn filter_lesen(&mut self, objekt: Objekt) -> Result<String, Fehler>;
    /// Writes the DACL `dacl` (SDDL `D:…`) to the object of the filter engine.
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn filter_setzen(&mut self, objekt: Objekt, dacl: &str) -> Result<(), Fehler>;
    /// Opens the folder `pfad` for deletion without following a reparse point, checks that it is a folder and not redirected,
    /// and removes it only when `eigen` holds for its access list and it is empty.
    ///
    /// # Errors
    /// [`Fehler::Umgelenkt`], [`Fehler::Art`], [`Fehler::Os`].
    fn ordner_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
    ) -> Result<Entfernt, Fehler>;
    /// Opens the file `pfad` for deletion without following a reparse point, checks that it is a file and not redirected, and
    /// removes it only when `eigen` holds for its access list and its content is exactly `inhalt`; otherwise
    /// [`Entfernt::Fremd`] (another list or another content), [`Entfernt::Fehlt`] without such a file.
    ///
    /// # Errors
    /// [`Fehler::Umgelenkt`], [`Fehler::Art`], [`Fehler::Os`].
    fn datei_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
        inhalt: &[u8],
    ) -> Result<Entfernt, Fehler>;
}

/// Runs the mode over the system part `sys` and returns its end. Order of `--einrichten`: `SYSTEM` (77), load check (78),
/// `%ProgramData%`, every service of [`DIENSTE`] installed and the SID of the holder (71); with `--erst` the level and its three
/// folders made with their lists, the mark [`MARKE`] right after the level (73 when one exists); the level held and checked,
/// each folder checked against its list (71, right after `--erst` 70); `halter.json` made when it is missing and checked (an
/// existing one stays as it is); the frame of each service set and read back (70); the five entries of the filter engine set
/// where they are not exact, and read back (70); without `--erst` at last the mark removed (71 when it is not own or not empty).
/// `--entfernen`: `SYSTEM`, `%ProgramData%`, then each own empty folder removed in the order of [`Teil::ENTFERNEN`], the own
/// mark before the level, the level checked as in `--einrichten` before. `--rollback` takes only what a run of `--erst` made
/// that has not gone through: without the own mark only an own empty level; with it `halter.json` in the start form, then the
/// own empty folders, the mark and the level; a `halter.json` of another list or content keeps everything (alt: "removes nothing
/// while `halter.json` exists").
#[must_use]
pub fn ausfuehren(sys: &mut impl System, modus: Modus) -> Ende {
    match nutzer_ist_system(sys) {
        Ok(()) => {}
        Err(e) => return e,
    }
    let ergebnis = match modus {
        Modus::Einrichten { erst } => einrichten(sys, erst),
        Modus::Entfernen { rollback } => entfernen(sys, rollback),
    };
    ergebnis.err().unwrap_or_else(Ende::ok)
}

fn nutzer_ist_system(sys: &mut impl System) -> Result<(), Ende> {
    let sid = sys.nutzer_sid().map_err(|f| Ende::aus("token", f))?;
    if sid == SYSTEM_SID {
        Ok(())
    } else {
        Err(Ende::mit(NICHT_SYSTEM, "nicht_system", 0))
    }
}

fn einrichten(sys: &mut impl System, erst: bool) -> Result<(), Ende> {
    sys.laufzeit().map_err(|b| {
        let (schritt, zahl) = match b {
            Befund::Fremd { modul } => (format!("laufzeit_fremd_{modul}"), 0),
            Befund::Fehlt { modul } => (format!("laufzeit_fehlt_{modul}"), 0),
            Befund::Abfrage { schritt, code } => (format!("laufzeit_abfrage_{schritt}"), code),
        };
        Ende::mit(crate::sys::LAUFZEIT_FREMD, schritt, zahl)
    })?;
    let pd = sys
        .programmdaten()
        .map_err(|f| Ende::aus("programmdaten", f))?;
    // every service of the frame is installed before anything is made (71 otherwise)
    let plattform = sys
        .dienst_sid("wb-plattform")
        .map_err(|f| Ende::aus("dienst_wb-plattform", f))?;
    let halter = sys
        .dienst_sid("wb-halter")
        .map_err(|f| Ende::aus("dienst_wb-halter", f))?;
    if erst {
        for t in Teil::ANLEGEN {
            sys.ordner_anlegen(&t.pfad(&pd), &t.sddl(&halter))
                .map_err(|f| Ende::aus(format!("{}_anlegen", t.wort()), f))?;
            if t == Teil::Ebene {
                // the mark of this run, before anything else lands in the level; it stays until the installation went through
                sys.ordner_anlegen(&marke_pfad(&pd), MARKE_SDDL)
                    .map_err(|f| Ende::aus("marke_anlegen", f))?;
            }
        }
    }
    // after `--erst` a list that differs is a value read back (70); otherwise a place not as the contract says (71)
    let abweichung = if erst { SYSTEMAUFRUF } else { ORT };
    let ebene = sys
        .ebene_halten(&Teil::Ebene.pfad(&pd))
        .map_err(|f| Ende::aus("ebene", f))?;
    if !sddl_gleich(&ebene, &Teil::Ebene.sddl(&halter)) {
        return Err(Ende::mit(abweichung, "ebene_liste", 0));
    }
    for t in [Teil::Lauf, Teil::Halter, Teil::Admin] {
        let ist = sys
            .ordner_lesen(&t.pfad(&pd))
            .map_err(|f| Ende::aus(t.wort(), f))?;
        if !sddl_gleich(&ist, &t.sddl(&halter)) {
            return Err(Ende::mit(abweichung, format!("{}_liste", t.wort()), 0));
        }
    }
    let json = halter_json_pfad(&pd);
    let soll = halter_json_sddl(&halter);
    let neu = sys
        .datei_anlegen(&json, &soll, HALTER_JSON.as_bytes())
        .map_err(|f| Ende::aus("halter_json_anlegen", f))?;
    let ist = sys
        .datei_lesen(&json, &halter)
        .map_err(|f| Ende::aus("halter_json", f))?;
    if neu && !sddl_gleich(&ist, &soll) {
        return Err(Ende::mit(SYSTEMAUFRUF, "halter_json_liste", 0));
    }
    for d in DIENSTE {
        sys.rahmen_setzen(d, rechte_von(d))
            .map_err(|f| Ende::aus(format!("rahmen_{d}"), f))?;
        let ist = sys
            .rahmen_lesen(d)
            .map_err(|f| Ende::aus(format!("rahmen_lesen_{d}"), f))?;
        if !rahmen_gleich(d, &ist) {
            return Err(Ende::mit(SYSTEMAUFRUF, format!("rahmen_zurueck_{d}"), 0));
        }
    }
    for o in Objekt::ALLE {
        filter_eintragen(sys, o, &plattform)?;
    }
    if !erst {
        // the installation has gone through (commit action) or is an older one (update, repair): its level is no longer a run of
        // `--erst` that a rollback may take
        match sys
            .ordner_entfernen(&marke_pfad(&pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
            .map_err(|f| Ende::aus("marke", f))?
        {
            Entfernt::Ja | Entfernt::Fehlt => {}
            Entfernt::Fremd | Entfernt::NichtLeer => return Err(Ende::mit(ORT, "marke", 0)),
        }
    }
    Ok(())
}

fn filter_eintragen(sys: &mut impl System, o: Objekt, sid: &str) -> Result<(), Ende> {
    let schritt = |s: &str| format!("filter_{}{s}", o.wort());
    let vorher = sys.filter_lesen(o).map_err(|f| Ende::aus(schritt(""), f))?;
    if eintrag_genau(&vorher, sid, o.maske()) == Some(true) {
        return Ok(());
    }
    let neu = eintrag_setzen(&vorher, sid, o.maske())
        .ok_or_else(|| Ende::mit(SYSTEMAUFRUF, schritt("_form"), 0))?;
    sys.filter_setzen(o, &neu)
        .map_err(|f| Ende::aus(schritt("_setzen"), f))?;
    let nachher = sys.filter_lesen(o).map_err(|f| Ende::aus(schritt(""), f))?;
    if eintrag_genau(&nachher, sid, o.maske()) == Some(true) {
        Ok(())
    } else {
        Err(Ende::mit(SYSTEMAUFRUF, schritt("_zurueck"), 0))
    }
}

fn entfernen(sys: &mut impl System, rollback: bool) -> Result<(), Ende> {
    let pd = sys
        .programmdaten()
        .map_err(|f| Ende::aus("programmdaten", f))?;
    if rollback {
        return zurueckrollen(sys, &pd);
    }
    // without the account of the holder its folder cannot be proven own; it stays (and with it the level)
    let halter = sys.dienst_sid("wb-halter").ok();
    for t in Teil::ENTFERNEN {
        if t == Teil::Halter && halter.is_none() {
            continue;
        }
        if t == Teil::Ebene {
            if !ebene_eigen(sys, &pd)? {
                continue;
            }
            // a mark left by a run of `--erst` is own as well and would keep the level
            sys.ordner_entfernen(&marke_pfad(&pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
                .map_err(|f| Ende::aus("marke_entfernen", f))?;
        }
        ordner_weg(sys, &pd, t, halter.as_deref())?;
    }
    Ok(())
}

/// Checks the level as in step 3.7 before it is removed: `false` for a missing level, another owner or a list that gives others
/// deletion (not own, it stays without an error); every other finding (redirected, another volume) ends the run.
fn ebene_eigen(sys: &mut impl System, pd: &Path) -> Result<bool, Ende> {
    match sys.ebene_pruefen(&Teil::Ebene.pfad(pd)) {
        Ok(()) => Ok(true),
        Err(
            Fehler::Fehlt | Fehler::Fremd | Fehler::Offen | Fehler::Os(DATEI_FEHLT | WEG_FEHLT),
        ) => Ok(false),
        Err(f) => Err(Ende::aus("ebene_entfernen", f)),
    }
}

/// Removes the folder `t` when it is own and empty; `halter` is the SID of the holder (its folder is never own without it).
fn ordner_weg(
    sys: &mut impl System,
    pd: &Path,
    t: Teil,
    halter: Option<&str>,
) -> Result<Entfernt, Ende> {
    let soll = t.sddl(halter.unwrap_or(""));
    sys.ordner_entfernen(&t.pfad(pd), &|ist| sddl_gleich(ist, &soll))
        .map_err(|f| Ende::aus(format!("{}_entfernen", t.wort()), f))
}

/// `--entfernen --rollback`, the rollback action of `--einrichten --erst` (package contract, part B4, OPEN 42). It takes only
/// what a run of `--erst` made that has not gone through, and it reads only what is on the disk:
/// - The level must be own (checked as in step 3.7); otherwise nothing goes. A level that `--erst` found (73) is never own
///   to this run: either it carries no own mark, or it is an installation that went through (its mark is gone).
/// - Without the own mark [`MARKE`] only an own empty level goes (a run that ended between the level and its mark).
/// - With the mark the level and all in it come from that run, since only administrators and `SYSTEM` write in it. First
///   `halter.json`, only in the start form with its list; a file of another list or content keeps everything. Then `admin\`,
///   `lauf\` and `halter\`, each only own and empty; the mark and the level go only when all three are gone.
fn zurueckrollen(sys: &mut impl System, pd: &Path) -> Result<(), Ende> {
    if !ebene_eigen(sys, pd)? {
        return Ok(());
    }
    let marke = match sys.ordner_lesen(&marke_pfad(pd)) {
        Ok(ist) => sddl_gleich(&ist, MARKE_SDDL),
        Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => false,
        Err(f) => return Err(Ende::aus("rollback_marke", f)),
    };
    if marke {
        // without the account of the holder neither `halter.json` nor `halter\` can be proven own: both stay, and so the level
        let halter = sys.dienst_sid("wb-halter").ok();
        let soll = halter.as_deref().map(halter_json_sddl);
        let json = sys
            .datei_entfernen(
                &halter_json_pfad(pd),
                &|ist| soll.as_deref().is_some_and(|s| sddl_gleich(ist, s)),
                HALTER_JSON.as_bytes(),
            )
            .map_err(|f| Ende::aus("halter_json_entfernen", f))?;
        if !matches!(json, Entfernt::Ja | Entfernt::Fehlt) {
            return Ok(());
        }
        let mut alle = true;
        for t in [Teil::Admin, Teil::Lauf, Teil::Halter] {
            // without the SID of the holder the list of `halter\` names no reader, so the folder is never own and stays
            let weg = ordner_weg(sys, pd, t, halter.as_deref())?;
            alle &= matches!(weg, Entfernt::Ja | Entfernt::Fehlt);
        }
        if !alle {
            return Ok(());
        }
        sys.ordner_entfernen(&marke_pfad(pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
            .map_err(|f| Ende::aus("marke_entfernen", f))?;
    }
    ordner_weg(sys, pd, Teil::Ebene, None).map(drop)
}

// ---- SDDL -----------------------------------------------------------------------------------------------------------------

/// One entry (ACE) of an access list in SDDL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    /// The text between the brackets, as it stands.
    pub roh: String,
    /// The type (`A`, `D`, …).
    pub art: String,
    /// The flags in pairs of letters (`OI`, `CI`, `ID`, …), sorted.
    pub schalter: Vec<String>,
    /// The rights as they stand (`FA`, `0x1200a9`, `LCSW`, …).
    pub rechte: String,
    /// The SID or its alias.
    pub sid: String,
}

impl Eintrag {
    /// Whether the entry was inherited (`ID`).
    #[must_use]
    pub fn geerbt(&self) -> bool {
        self.schalter.iter().any(|s| s == "ID")
    }
}

/// A security descriptor in SDDL: owner, group and DACL (a SACL is not read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beschreibung {
    /// `O:`, if present.
    pub besitzer: Option<String>,
    /// `G:`, if present.
    pub gruppe: Option<String>,
    /// The flags of the DACL (`P`, `AI`, `AR`), sorted; `None` without `D:`.
    pub schalter: Option<Vec<String>>,
    /// The entries of the DACL in their order.
    pub eintraege: Vec<Eintrag>,
}

/// The rights of SDDL as letters, with their values (`sddl.h`).
const RECHTE_BUCHSTABEN: [(&str, u32); 27] = [
    ("GA", 0x1000_0000),
    ("GR", 0x8000_0000),
    ("GW", 0x4000_0000),
    ("GX", 0x2000_0000),
    ("RC", 0x0002_0000),
    ("SD", 0x0001_0000),
    ("WD", 0x0004_0000),
    ("WO", 0x0008_0000),
    ("RP", 0x10),
    ("WP", 0x20),
    ("CC", 0x1),
    ("DC", 0x2),
    ("LC", 0x4),
    ("SW", 0x8),
    ("LO", 0x80),
    ("DT", 0x40),
    ("CR", 0x100),
    ("FA", 0x001F_01FF),
    ("FR", 0x0012_0089),
    ("FW", 0x0012_0116),
    ("FX", 0x0012_00A0),
    ("KA", 0x000F_003F),
    ("KR", 0x0002_0019),
    ("KW", 0x0002_0006),
    ("KX", 0x0002_0019),
    ("NR", 0x1),
    ("NW", 0x2),
];

/// The access mask of the rights `rechte` of an entry: `0x…` in hexadecimal, or pairs of letters of SDDL. `None` for an empty
/// text, an unknown pair or a number that does not fit.
#[must_use]
pub fn maske(rechte: &str) -> Option<u32> {
    if let Some(hex) = rechte
        .strip_prefix("0x")
        .or_else(|| rechte.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16).ok();
    }
    if rechte.is_empty() || !rechte.len().is_multiple_of(2) {
        return None;
    }
    let mut m = 0u32;
    for paar in rechte.as_bytes().chunks(2) {
        let paar = std::str::from_utf8(paar).ok()?;
        let wert = RECHTE_BUCHSTABEN
            .iter()
            .find(|(n, _)| *n == paar)
            .map(|(_, w)| *w)?;
        m |= wert;
    }
    Some(m)
}

/// The text up to the next `G:`, `D:` or `S:` of `rest`, and the rest from there.
fn feld(rest: &str) -> (&str, &str) {
    // the letters and `:` are ASCII, so the position is a boundary of a character
    let ende = rest
        .as_bytes()
        .windows(2)
        .position(|w| matches!(w[0], b'G' | b'D' | b'S') && w[1] == b':')
        .unwrap_or(rest.len());
    rest.split_at(ende)
}

/// Splits `text` at `;` outside brackets.
fn teile(text: &str) -> Vec<&str> {
    let mut aus = Vec::new();
    let mut tiefe = 0usize;
    let mut anfang = 0;
    for (i, c) in text.char_indices() {
        match c {
            '(' => tiefe += 1,
            ')' => tiefe = tiefe.saturating_sub(1),
            ';' if tiefe == 0 => {
                aus.push(&text[anfang..i]);
                anfang = i + 1;
            }
            _ => {}
        }
    }
    aus.push(&text[anfang..]);
    aus
}

fn paare(text: &str) -> Option<Vec<String>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    let mut v: Vec<String> = text
        .as_bytes()
        .chunks(2)
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect();
    v.sort();
    Some(v)
}

fn eintrag(roh: &str) -> Option<Eintrag> {
    let t = teile(roh);
    if t.len() < 6 {
        return None;
    }
    Some(Eintrag {
        roh: roh.to_owned(),
        art: t[0].to_owned(),
        schalter: paare(t[1])?,
        rechte: t[2].to_owned(),
        sid: t[5].to_owned(),
    })
}

/// The flags of a DACL: `P`, `AI`, `AR` in any order and number, or `NO_ACCESS_CONTROL`.
fn listenschalter(mut text: &str) -> Option<Vec<String>> {
    let mut v = Vec::new();
    while !text.is_empty() {
        let n = ["NO_ACCESS_CONTROL", "AI", "AR", "P"]
            .into_iter()
            .find(|s| text.starts_with(s))?;
        v.push(n.to_owned());
        text = &text[n.len()..];
    }
    v.sort();
    Some(v)
}

/// Reads a security descriptor in SDDL (owner, group, DACL; a SACL ends the reading). `None` for a text of another form.
#[must_use]
pub fn sddl_lesen(text: &str) -> Option<Beschreibung> {
    let mut b = Beschreibung {
        besitzer: None,
        gruppe: None,
        schalter: None,
        eintraege: Vec::new(),
    };
    let mut rest = text;
    while !rest.is_empty() {
        let (kopf, danach) = rest.split_at_checked(2)?;
        match kopf {
            "O:" | "G:" => {
                let (wert, weiter) = feld(danach);
                if wert.is_empty() {
                    return None;
                }
                if kopf == "O:" {
                    b.besitzer = Some(wert.to_owned());
                } else {
                    b.gruppe = Some(wert.to_owned());
                }
                rest = weiter;
            }
            "D:" => {
                let klammer = danach.find('(').unwrap_or(danach.len());
                let ende_schalter = danach.find("S:").map_or(klammer, |s| s.min(klammer));
                b.schalter = Some(listenschalter(&danach[..ende_schalter])?);
                let mut r = &danach[ende_schalter..];
                while let Some(innen) = r.strip_prefix('(') {
                    let mut tiefe = 1usize;
                    let mut ende = None;
                    for (i, c) in innen.char_indices() {
                        match c {
                            '(' => tiefe += 1,
                            ')' => {
                                tiefe -= 1;
                                if tiefe == 0 {
                                    ende = Some(i);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let ende = ende?;
                    b.eintraege.push(eintrag(&innen[..ende])?);
                    r = &innen[ende + 1..];
                }
                rest = r;
            }
            "S:" => break,
            _ => return None,
        }
    }
    Some(b)
}

fn eintrag_gleich(a: &Eintrag, b: &Eintrag) -> bool {
    a.art == b.art
        && a.schalter == b.schalter
        && a.sid.eq_ignore_ascii_case(&b.sid)
        && maske(&a.rechte).is_some()
        && maske(&a.rechte) == maske(&b.rechte)
}

/// Whether the access list `ist` (as the system writes it, with owner and DACL) is the list `soll` of this module: the same owner,
/// the DACL protected (`P`) with the same flags apart from `AI`, which the system sets itself, and the same entries in the same
/// order (type, flags, mask and SID; the mask may stand as letters or as a number). The group of `soll` is not compared: the
/// system part reads owner and DACL only. Every text that cannot be read is unequal.
#[must_use]
pub fn sddl_gleich(ist: &str, soll: &str) -> bool {
    let (Some(a), Some(b)) = (sddl_lesen(ist), sddl_lesen(soll)) else {
        return false;
    };
    let ohne_ai = |s: &Option<Vec<String>>| {
        s.as_ref()
            .map(|v| v.iter().filter(|x| *x != "AI").cloned().collect::<Vec<_>>())
    };
    a.besitzer.is_some()
        && a.besitzer == b.besitzer
        && ohne_ai(&a.schalter).is_some_and(|s| s.iter().any(|x| x == "P"))
        && ohne_ai(&a.schalter) == ohne_ai(&b.schalter)
        && a.eintraege.len() == b.eintraege.len()
        && a.eintraege
            .iter()
            .zip(&b.eintraege)
            .all(|(x, y)| eintrag_gleich(x, y))
}

/// Whether the DACL `dacl` (SDDL `D:…`) holds for `sid` exactly one entry that is not inherited, and that this entry allows
/// (`A`) exactly `maske`, without a flag. `None` when the text cannot be read.
#[must_use]
pub fn eintrag_genau(dacl: &str, sid: &str, maske_soll: u32) -> Option<bool> {
    let b = sddl_lesen(dacl)?;
    let eigene: Vec<&Eintrag> = b
        .eintraege
        .iter()
        .filter(|e| !e.geerbt() && e.sid.eq_ignore_ascii_case(sid))
        .collect();
    Some(match eigene.as_slice() {
        [e] => e.art == "A" && e.schalter.is_empty() && maske(&e.rechte) == Some(maske_soll),
        _ => false,
    })
}

/// The DACL `dacl` (SDDL `D:…`) with exactly one own entry for `sid`: every entry for `sid` that is not inherited goes, and
/// `(A;;0x…;;;sid)` stands after the last entry that is not inherited, before the inherited ones (the canonical order). The
/// flags of the list and every other entry stay as they stand. `None` when the text cannot be read or has no DACL.
#[must_use]
pub fn eintrag_setzen(dacl: &str, sid: &str, maske_soll: u32) -> Option<String> {
    let b = sddl_lesen(dacl)?;
    let schalter = b.schalter?;
    let mut aus = String::from("D:");
    for s in ["P", "AI", "AR", "NO_ACCESS_CONTROL"] {
        if schalter.iter().any(|x| x == s) {
            aus.push_str(s);
        }
    }
    let neu = format!("(A;;0x{maske_soll:x};;;{sid})");
    let mut gesetzt = false;
    for e in &b.eintraege {
        if e.geerbt() && !gesetzt {
            aus.push_str(&neu);
            gesetzt = true;
        }
        if !e.geerbt() && e.sid.eq_ignore_ascii_case(sid) {
            continue;
        }
        aus.push('(');
        aus.push_str(&e.roh);
        aus.push(')');
    }
    if !gesetzt {
        aus.push_str(&neu);
    }
    Some(aus)
}

/// The names of a `REG_MULTI_SZ` in UTF-16 (the form of `SERVICE_REQUIRED_PRIVILEGES_INFOW`): up to the first empty name.
/// `None` when the units end before that, or a name is no UTF-16.
#[must_use]
pub fn mehrfach_lesen(einheiten: &[u16]) -> Option<Vec<String>> {
    let mut aus = Vec::new();
    // each part ends with its NUL; only the last part may lack it, and then the units ended too early
    for teil in einheiten.split_inclusive(|&u| u == 0) {
        let (&ende, name) = teil.split_last()?;
        if ende != 0 {
            return None;
        }
        if name.is_empty() {
            return Some(aus);
        }
        aus.push(String::from_utf16(name).ok()?);
    }
    None
}

#[cfg(test)]
mod tests;

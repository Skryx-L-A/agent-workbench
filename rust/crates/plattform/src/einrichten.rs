//! The setup by the installer: `wb-plattform --einrichten [--erst]` and `wb-plattform --entfernen [--rollback]` (contract
//! `rust/spec/windows-einschluss/README.md`, addendum "Einrichtung durch den Installer").
//!
//! The MSI runs the program as `SYSTEM` (custom action, deferred, without impersonation). This module holds the pure part: the
//! call ([`aufruf`]), the exit codes, the access lists of the level `%ProgramData%\agent-workbench` and its folders, the first
//! `halter.json`, the values of the service frame to read back, the six entries of the filter engine, and the course of both
//! modes over a system part ([`System`]). The system part under Windows stands in `src/sys/einrichten_windows.rs`; a test
//! gives a stand-in. Every step is fail closed: the first deviation ends the run with its code, nothing is repaired silently.
//! The one exception (decision of the orchestrator, 05.12.2026): without `--erst` a missing folder of [`Teil::NACHHOLEN`] is made
//! with its list at the creation, after the list of the level is checked, and the run names it in its line and its event.
//!
//! The exit codes of the program `wb-plattform` over all modes, each with one meaning: 0 success; 5 the search for libraries
//! could not be set (`dllsuche`); 64 an unknown call ([`crate::AUFRUF`]); 69 not under Windows, or the service without the
//! service control manager ([`crate::sys::NICHT_WINDOWS`]); 70 a call of the system failed or a value read back differs
//! ([`SYSTEMAUFRUF`]); 71 a service is missing, or a place is redirected or not as the contract says ([`ORT`]), also an existing
//! level under `--erst` that is no kept own level ([`BEHALTEN`]); 73 a folder exists already under `--erst` in a level the run
//! made ([`BESTEHT`]); 74 `--entfernen` could not take the entries of the filter engine, or
//! its own provider, sublayer or a filter of the own sublayer ([`FILTER`]); 77 the process is not `SYSTEM` ([`NICHT_SYSTEM`]); 78 the load check of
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
/// One of the folders of the level exists already under `--erst` in a level this run made (`EX_CANTCREAT`). An existing level
/// is no longer 73: it is taken over when it is a kept own level ([`BEHALTEN`]), otherwise 71 ([`ORT`]). alt: "the level or one
/// of its folders exists already under `--erst`".
pub const BESTEHT: u8 = 73;
/// `--entfernen` could not take the own objects of the filter engine: the six entries of the platform service, or the own
/// provider, sublayer and the filters of the own sublayer (Schritt N1; contract windows-einschluss, Nachtrag "Netzgrenze je
/// AppContainer-SID", point 7). A call of the engine failed, its list could not be read, an entry is still there when read
/// back, or a filter of the own sublayer stays (a foreign one bars the sublayer, which then bars the provider, since the
/// engine never deletes an object another object still refers to) (`EX_IOERR`). The folders go regardless; a step of the
/// folders that fails takes precedence (decision of the orchestrator, 03.12.2026: the entries are configuration of the system,
/// not data of a user; the same holds for the provider, the sublayer and its filters).
pub const FILTER: u8 = 74;
/// The process does not run as `SYSTEM` (`EX_NOPERM`).
pub const NICHT_SYSTEM: u8 = 77;

/// The services of the frame whose configuration `--einrichten` sets and reads back, in this order.
pub const DIENSTE: [&str; 4] = ["wb-plattform", "wb-halter", "wb-stelle", "wb-modellweg"];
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
/// The required privileges of the service `wb-stelle`: `SeChangeNotifyPrivilege` alone, without `SeImpersonatePrivilege`
/// (contract stelle, section 16.2 "Rechte", decision of the contract holder, 04.12.2026). The measurement of the other side
/// impersonates only after the first read and only at the level identification; the holder did that 100 of 100 times with exactly
/// this privilege (contract `peerkanal`, section "Messung durch einen Dienst unter `NT SERVICE`", measured 03.12.2026).
/// alt: [`konfig::RECHTE`].
pub const RECHTE_STELLE: [&str; 1] = ["SeChangeNotifyPrivilege"];
/// The required privileges of the service `wb-modellweg`, the service part of the model route: `SeChangeNotifyPrivilege` alone
/// (contract modellweg, section 17a.10, point 3, "Rechte"). Its pipe impersonates the person only at the level identification,
/// as the holder does with exactly this privilege. alt: [`konfig::RECHTE`].
pub const RECHTE_MODELLWEG: [&str; 1] = ["SeChangeNotifyPrivilege"];

/// The required privileges that `--einrichten` sets for the service `dienst` and expects when it reads them back:
/// [`RECHTE_PLATTFORM`] for `wb-plattform`, [`RECHTE_HALTER`] for `wb-halter`, [`RECHTE_STELLE`] for `wb-stelle`,
/// [`RECHTE_MODELLWEG`] for `wb-modellweg`, and [`konfig::RECHTE`] of the frame for every other service.
#[must_use]
pub fn rechte_von(dienst: &str) -> &'static [&'static str] {
    match dienst {
        "wb-plattform" => &RECHTE_PLATTFORM,
        "wb-halter" => &RECHTE_HALTER,
        "wb-stelle" => &RECHTE_STELLE,
        "wb-modellweg" => &RECHTE_MODELLWEG,
        _ => &konfig::RECHTE,
    }
}
/// The account of the holder; its SID stands in the lists of `halter\` and `halter.json`.
pub const HALTER_KONTO: &str = r"NT SERVICE\wb-halter";
/// The account of the service part of the model route; its SID reads `halter\` and `halter.json` (contract modellweg, section
/// 17a.10, point 3, step 2: the same check as at the holder, with both as readers).
pub const MODELLWEG_KONTO: &str = r"NT SERVICE\wb-modellweg";
/// The account of the platform service; its SID gets the six entries of the filter engine.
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
/// The access list of `protokoll\`: the list of `lauf\`, the same users only traverse (the value of the package, `LAUF_SDDL`).
pub const PROTOKOLL_SDDL: &str = LAUF_SDDL;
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

/// The name of the mark of a kept level below the level (decision of the orchestrator, 18.12.2026): a folder of the list
/// [`MARKE_SDDL`] that `--entfernen` and `--entfernen --alles` make when an own level stays after the removal (it keeps the
/// data of the holder or of the stelle). The MSI lets a first installation start over a level only with this mark
/// (`EBENE_BEDINGUNG` in `rust/paket/bau.py` searches it), and `--einrichten --erst` takes such a level over only after its
/// full check ([`ausfuehren`]); the commit action `--einrichten` removes it when the new installation has gone through. The
/// same name is `EBENE_MARKE` in `rust/paket/bau.py`. alt: no mark; a first installation over an existing level always stopped
/// (73 at `--erst`, before it the launch condition).
pub const BEHALTEN: &str = "daten-behalten";

/// The path of the mark of a kept level ([`BEHALTEN`]).
#[must_use]
pub fn behalten_pfad(programmdaten: &Path) -> PathBuf {
    Teil::Ebene.pfad(programmdaten).join(BEHALTEN)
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
    /// `protokoll\`: the protocol folder of the level, next to `lauf\`, with the same list and the same handling.
    Protokoll,
    /// `halter\`.
    Halter,
    /// `admin\`.
    Admin,
}

impl Teil {
    /// The order of `--erst`: the level first, then its folders.
    pub const ANLEGEN: [Teil; 5] = [
        Teil::Ebene,
        Teil::Lauf,
        Teil::Protokoll,
        Teil::Halter,
        Teil::Admin,
    ];
    /// The order of `--entfernen`: the folders first, the level last.
    pub const ENTFERNEN: [Teil; 5] = [
        Teil::Admin,
        Teil::Protokoll,
        Teil::Lauf,
        Teil::Halter,
        Teil::Ebene,
    ];
    /// The folders that `--einrichten` without `--erst` (update, repair) makes when they are missing, with their list at the
    /// creation; every other missing folder stays 71 until it is decided on its own (decision of the orchestrator, 05.12.2026:
    /// an installed version without `protokoll\` would stay red at every update). A folder that exists is never changed.
    pub const NACHHOLEN: [Teil; 1] = [Teil::Protokoll];

    /// The path below `%ProgramData%`.
    #[must_use]
    pub fn pfad(self, programmdaten: &Path) -> PathBuf {
        let ebene = programmdaten.join(EBENE);
        match self {
            Teil::Ebene => ebene,
            Teil::Lauf => ebene.join("lauf"),
            Teil::Protokoll => ebene.join("protokoll"),
            Teil::Halter => ebene.join("halter"),
            Teil::Admin => ebene.join("admin"),
        }
    }

    /// The access list in SDDL; `halter` is the SID of [`HALTER_KONTO`], `modellweg` the SID of [`MODELLWEG_KONTO`] (both only in
    /// the list of `halter\`, [`halter_ordner_sddl`]).
    #[must_use]
    pub fn sddl(self, halter: &str, modellweg: &str) -> String {
        match self {
            Teil::Ebene => EBENE_SDDL.to_owned(),
            Teil::Lauf => LAUF_SDDL.to_owned(),
            Teil::Protokoll => PROTOKOLL_SDDL.to_owned(),
            Teil::Halter => halter_ordner_sddl(halter, modellweg),
            Teil::Admin => ADMIN_SDDL.to_owned(),
        }
    }

    /// The fixed word of the folder in a line.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Teil::Ebene => "ebene",
            Teil::Lauf => "lauf",
            Teil::Protokoll => "protokoll",
            Teil::Halter => "halter",
            Teil::Admin => "admin",
        }
    }
}

/// The access list of `halter\`: the holder reads, traverses and makes its folders inside (`0x1200ad`); the service part of the
/// model route reads and traverses (`0x1200a9`, contract modellweg, 17a.10, point 3, step 2). `halter` is the SID of
/// [`HALTER_KONTO`], `modellweg` the SID of [`MODELLWEG_KONTO`]. alt: [`halter_ordner_sddl_alt`], the holder as the one reader.
#[must_use]
pub fn halter_ordner_sddl(halter: &str, modellweg: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{halter})(A;;0x1200a9;;;{modellweg})")
}

/// The former list of `halter\` with the holder as its one reader. `--einrichten` without `--erst` raises exactly this form to
/// [`halter_ordner_sddl`] ([`Leserteil`], decision of the orchestrator, 08.12.2026), the rollback lowers a raised one back, and a
/// removal takes a folder of this list as own. alt: "`--einrichten` refuses it (71, no path of an update; the update of the
/// readers is open)".
#[must_use]
pub fn halter_ordner_sddl_alt(halter: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{halter})")
}

/// The access list of `halter.json`: reading for the holder and for the service part of the model route, writing only for the
/// administrators and `SYSTEM`. alt: [`halter_json_sddl_alt`], the holder as the one reader.
#[must_use]
pub fn halter_json_sddl(halter: &str, modellweg: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{halter})(A;;FR;;;{modellweg})")
}

/// The former list of `halter.json` with the holder as its one reader; handled as [`halter_ordner_sddl_alt`].
#[must_use]
pub fn halter_json_sddl_alt(halter: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{halter})")
}

/// One of the two places whose readers `--einrichten` raises (decision of the orchestrator, 08.12.2026; contract modellweg,
/// OPEN 55): an installation made before the service part of the model route was a reader carries the former list
/// ([`halter_ordner_sddl_alt`], [`halter_json_sddl_alt`]). `--einrichten` without `--erst` raises a place of exactly that form to
/// the new list, each place on its own: first its mark ([`Leserteil::marke`]), then the list on one open handle
/// ([`System::liste_tauschen`]: checked, written, read back). Every other form stays 71 and unchanged. The mark stays until a run
/// of `--einrichten` that raises nothing at that place (the commit action, or the next update or repair) removes it; while it
/// stands, `--entfernen --rollback` lowers the place back to the former list, so that the version that comes back finds the
/// list it was made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leserteil {
    /// `halter\`.
    Ordner,
    /// `halter.json`.
    Datei,
}

impl Leserteil {
    /// Both places, in the order of `--einrichten`.
    pub const ALLE: [Leserteil; 2] = [Leserteil::Ordner, Leserteil::Datei];

    /// The path of the place.
    #[must_use]
    pub fn pfad(self, programmdaten: &Path) -> PathBuf {
        match self {
            Leserteil::Ordner => Teil::Halter.pfad(programmdaten),
            Leserteil::Datei => halter_json_pfad(programmdaten),
        }
    }

    /// The mark of a raise of this place: a folder of the list [`MARKE_SDDL`] in the level, as [`MARKE`].
    #[must_use]
    pub fn marke(self, programmdaten: &Path) -> PathBuf {
        let name = match self {
            Leserteil::Ordner => "leser-halter-offen",
            Leserteil::Datei => "leser-halter-json-offen",
        };
        Teil::Ebene.pfad(programmdaten).join(name)
    }

    /// The former list of the place, with the holder `halter` as its one reader.
    #[must_use]
    pub fn alt(self, halter: &str) -> String {
        match self {
            Leserteil::Ordner => halter_ordner_sddl_alt(halter),
            Leserteil::Datei => halter_json_sddl_alt(halter),
        }
    }

    /// The list of the place with both readers.
    #[must_use]
    pub fn neu(self, halter: &str, modellweg: &str) -> String {
        match self {
            Leserteil::Ordner => halter_ordner_sddl(halter, modellweg),
            Leserteil::Datei => halter_json_sddl(halter, modellweg),
        }
    }

    /// The fixed word of the place in a step.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Leserteil::Ordner => "halter",
            Leserteil::Datei => "halter_json",
        }
    }

    /// The bit of the place in the number of the steps `leser_angehoben` and `leser_zurueck`: 1 `halter\`, 2 `halter.json`.
    #[must_use]
    pub fn bit(self) -> u32 {
        match self {
            Leserteil::Ordner => 1,
            Leserteil::Datei => 2,
        }
    }
}

/// The result of [`System::liste_tauschen`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Getauscht {
    /// The list did not have the asked form; nothing was written. The list as read.
    Nein(String),
    /// The new list was written; the list as read back on the same handle.
    Ja(String),
}

/// The lists of `halter\` that a removal takes as own: the list of this setup and the former one. Without the SID of the holder no
/// list is own, without that of the service part of the model route only the former one.
fn halter_ordner_eigen(halter: Option<&str>, modellweg: Option<&str>) -> Vec<String> {
    halter.map_or_else(Vec::new, |h| {
        let mut v = vec![halter_ordner_sddl_alt(h)];
        v.extend(modellweg.map(|m| halter_ordner_sddl(h, m)));
        v
    })
}

/// The lists of `halter.json` that a removal takes as own, as [`halter_ordner_eigen`].
fn halter_json_eigen(halter: Option<&str>, modellweg: Option<&str>) -> Vec<String> {
    halter.map_or_else(Vec::new, |h| {
        let mut v = vec![halter_json_sddl_alt(h)];
        v.extend(modellweg.map(|m| halter_json_sddl(h, m)));
        v
    })
}

/// Whether `ist` is one of the lists `eigen`.
fn eine_von(ist: &str, eigen: &[String]) -> bool {
    eigen.iter().any(|s| sddl_gleich(ist, s))
}

/// The path of `halter.json`.
#[must_use]
pub fn halter_json_pfad(programmdaten: &Path) -> PathBuf {
    Teil::Halter.pfad(programmdaten).join("halter.json")
}

/// The folder `stelle\` of the level (contract stelle, section 16.5): kept by the administrators, the service `wb-stelle` reads it
/// and makes its own folders inside. `--einrichten` makes it when it is missing, with and without `--erst`, and never changes one
/// that exists (decision of the contract holder, 05.12.2026).
#[must_use]
pub fn stelle_pfad(programmdaten: &Path) -> PathBuf {
    Teil::Ebene.pfad(programmdaten).join("stelle")
}

/// The access list of `stelle\` (contract stelle, 16.5, rule `verwaltet_ordner`); `stelle` is the SID of `NT SERVICE\wb-stelle`.
/// The same form as `halter\`: the reader lists and reads, and makes the folders of its own data.
#[must_use]
pub fn stelle_sddl(stelle: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{stelle})")
}

/// The access list of `stelle.json` and of the settings of the stelle (contract stelle, 16.5, rule `verwaltet_datei`): the same as
/// the former list of `halter.json` ([`halter_json_sddl_alt`]), with the SID `stelle` as the one reader.
#[must_use]
pub fn stelle_datei_sddl(stelle: &str) -> String {
    halter_json_sddl_alt(stelle)
}

/// The path of `stelle.json` (contract stelle, 16.4, "Ort").
#[must_use]
pub fn stelle_json_pfad(programmdaten: &Path) -> PathBuf {
    stelle_pfad(programmdaten).join("stelle.json")
}

/// The path of the settings of the stelle, as the start form names it.
#[must_use]
pub fn stelle_einstellungen_pfad(programmdaten: &Path) -> PathBuf {
    stelle_pfad(programmdaten).join("einstellungen.json")
}

/// The text of a place below `stelle\` as `stelle.json` names it, with `\` as the separator on every system.
fn stelle_ort(programmdaten: &Path, name: &str) -> String {
    let basis = programmdaten.to_string_lossy();
    format!("{}\\{EBENE}\\stelle\\{name}", basis.trim_end_matches('\\'))
}

/// The first `stelle.json`, the start form of contract stelle, section 16.4: all three lists empty, so the stelle makes no pipe
/// and serves nobody; the five places in their fixed position below `stelle\` (16.5). `--einrichten` writes it only when it is
/// missing (decision of the contract holder, 05.12.2026).
#[must_use]
pub fn stelle_json(programmdaten: &Path) -> String {
    serde_json::json!({
        "fassung": 1,
        "erlaubt": {"kern": [], "hub": [], "mensch": []},
        "einstellungen": stelle_ort(programmdaten, "einstellungen.json"),
        "schluessel_h1": stelle_ort(programmdaten, "geheim\\h1"),
        "protokoll": stelle_ort(programmdaten, "protokoll"),
        "personenbezug": stelle_ort(programmdaten, "personen"),
        "vorgabe": stelle_ort(programmdaten, "vorgabe.json"),
    })
    .to_string()
}

/// The first settings of the stelle, the default form (decision of the contract holder, 05.12.2026): the smallest file that
/// `laden` takes (contract 2, version 1), with its default values: one class, one local route, no customer, so no route for the
/// data of a customer, and `kundendaten_an_cloud` with `nie` and no release.
pub const STELLE_EINSTELLUNGEN: &str = r#"{"fassung":1,"klassen":["intern"],"routen":[{"schluessel":"lokal","art":"lokal","klasse":"intern"}],"kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// The folders of the data of the stelle below `stelle\` that the stelle makes itself with `winsys::eigen_anlegen` (contract
/// stelle, 16.5): the chain, the store of contract 9 and the folder of the key `h1`, each with its number in the event
/// [`LOESCHEN_ID`] (4 to 6, after the three of the holder). They go at `--entfernen --alles` and at the rollback of a first
/// installation, as those of the holder (decision of the contract holder, 05.12.2026).
pub const STELLE_DATEN: [(&str, u32); 3] = [("protokoll", 4), ("personen", 5), ("geheim", 6)];

/// The folders of the data of the holder below `halter\` that the holder makes itself with `winsys::eigen_anlegen` (holder
/// contract, table of the folders): the store, the chain and the list of models. `--entfernen --alles` takes all three.
pub const HALTER_DATEN: [&str; 3] = ["geheim", "protokoll", "modellwahl"];
/// The folders of the data of the holder that the holder makes at its start (step 3), and that the rollback of an open run of
/// `--erst` takes (holder contract, W8; decision of the orchestrator, 03.12.2026). `modellwahl\` comes only with the first write
/// and stays (then `halter\` and the level stay as well).
pub const HALTER_DATEN_ROLLBACK: [&str; 2] = ["geheim", "protokoll"];

/// The number of the run folder `lauf\<SID>\` of a person in the event [`LOESCHEN_ID`], after the six of the holder and the
/// stelle. Its folders go only at `--entfernen --alles` in an own level ([`personen_weg`]).
pub const LAUF_PERSON_NUMMER: u32 = 7;
/// The number of the log folder `protokoll\<SID>\` of a person in the event [`LOESCHEN_ID`]; as [`LAUF_PERSON_NUMMER`].
pub const PROTOKOLL_PERSON_NUMMER: u32 = 8;

/// The access list of the run folder `lauf\<SID>\` of the person `sid` as `winsys::verwaltet_anlegen_mit_leser` with
/// `Art::Ordner` writes it (`wb laufordner anlegen`): owner the administrators, protected, administrators and `SYSTEM` full, the
/// person lists and reads the files.
#[must_use]
pub fn lauf_person_sddl(sid: &str) -> String {
    format!("O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;{sid})(A;OIIO;FR;;;{sid})")
}

/// The access list of a run file in `lauf\<SID>\` (`lauf.json`, `vorgabe.json`, `einschluss.json`, `kern.json`) as
/// `winsys::verwaltet_anlegen_mit_leser` with `Art::Datei` writes it, and as `winsys::verwaltet_ersetzen` gives its new file.
#[must_use]
pub fn lauf_datei_sddl(sid: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{sid})")
}

/// Whether the access list `ist` (as the system writes it) is the one of a file of the chain in the log folder of the person
/// `person`, as `winsys::protokoll_datei_anlegen` checks it: the owner the person, the service of the model route
/// (`winsys::MODELLWEG_DIENST`), the administrators or `SYSTEM`; the list not protected, and exactly the four entries the
/// folder hands down to a file (`ID` alone), in their order. A subfolder (its entries carry `OICI` as well), a list set by hand
/// and every text that cannot be read are no file of the chain.
#[must_use]
pub fn protokoll_datei_eigen(ist: &str, person: &str) -> bool {
    let dienst = winsys::dienst_sid(winsys::MODELLWEG_DIENST).text();
    let soll = format!(
        "D:AI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1301bf;;;{person})(A;ID;0x1301bf;;;{dienst})"
    );
    let (Some(a), Some(b)) = (sddl_lesen(ist), sddl_lesen(&soll)) else {
        return false;
    };
    let besitzer = [
        person,
        dienst.as_str(),
        "BA",
        "SY",
        "S-1-5-32-544",
        "S-1-5-18",
    ];
    a.besitzer
        .as_deref()
        .is_some_and(|o| besitzer.iter().any(|s| o.eq_ignore_ascii_case(s)))
        && a.schalter
            .as_ref()
            .is_some_and(|s| !s.iter().any(|x| x == "P" || x == "NO_ACCESS_CONTROL"))
        && a.eintraege.len() == b.eintraege.len()
        && a.eintraege
            .iter()
            .zip(&b.eintraege)
            .all(|(x, y)| eintrag_gleich(x, y))
}

/// The SID of a folder of a person below `lauf\` or `protokoll\` from its name: a SID in its text form, exactly as its text
/// writes it back, and neither the administrators, `SYSTEM` nor the service of the model route (none of them is a person).
/// `None` for every other name; such a folder stays.
fn person_aus_name(name: &str) -> Option<winsys::Sid> {
    winsys::Sid::aus_text(name).ok().filter(|s| {
        s.text() == name
            && *s != winsys::Sid::administratoren()
            && *s != winsys::Sid::system()
            && *s != winsys::dienst_sid(winsys::MODELLWEG_DIENST)
    })
}

/// The access list of a folder of the data of the holder as `winsys::eigen_anlegen` writes it: owner the SID `halter` of the
/// service, protected, one entry with full access for that SID, inherited by folders and files.
#[must_use]
pub fn halter_daten_sddl(halter: &str) -> String {
    format!("O:{halter}D:P(A;OICI;FA;;;{halter})")
}

/// Whether the owner of the access list `sddl` (as the system writes it) is the SID `sid`. Every text that cannot be read, and a
/// list without an owner, is another owner.
#[must_use]
pub fn besitzer_ist(sddl: &str, sid: &str) -> bool {
    sddl_lesen(sddl)
        .and_then(|b| b.besitzer)
        .is_some_and(|o| o.eq_ignore_ascii_case(sid))
}

/// The most entries below the root of a tree that [`System::baum_entfernen`] takes; a larger tree ends with
/// [`Fehler::Os`] [`ZU_VIELE`] before anything goes, since every entry stays open until the deletion.
pub const BAUM_HOECHSTENS: usize = 4096;
/// The deepest level below the root of a tree that [`System::baum_entfernen`] reads; a deeper folder ends with [`Fehler::Os`]
/// [`ZU_VIELE`] before anything goes.
pub const BAUM_TIEFE: usize = 16;
/// `ERROR_TOO_MANY_OPEN_FILES`: the number of a tree larger than [`BAUM_HOECHSTENS`] or deeper than [`BAUM_TIEFE`].
pub const ZU_VIELE: i32 = 4;

/// `FILE_ATTRIBUTE_DIRECTORY`.
pub const ATTR_ORDNER: u32 = 0x10;
/// `FILE_ATTRIBUTE_REPARSE_POINT`.
pub const ATTR_UMLENKUNG: u32 = 0x400;

/// Whether the delete of a tree descends into an entry of the attributes `attribute` (read at its open handle): only a folder
/// that is no reparse point. A file and every reparse point, also a junction or a link to a folder, go as themselves; their
/// target is never opened.
#[must_use]
pub fn absteigen(attribute: u32) -> bool {
    attribute & ATTR_ORDNER != 0 && attribute & ATTR_UMLENKUNG == 0
}

/// Whether `name` (UTF-16, from a listing of a folder) can be opened as one entry relative to its folder: not empty, not `.` or
/// `..`, and without `\`, `/`, `:` or NUL, so that it never names another folder, a stream or a parent.
#[must_use]
pub fn name_gut(name: &[u16]) -> bool {
    let punkt = u16::from(b'.');
    !name.is_empty()
        && name != [punkt]
        && name != [punkt, punkt]
        && !name
            .iter()
            .any(|&u| u == 0 || b"\\/:".iter().any(|&b| u == u16::from(b)))
}

/// The offset of `FileAttributes` in a record `FILE_FULL_DIR_INFO`.
const ATTRIBUTE_AB: usize = 56;
/// The offset of `FileNameLength` (in bytes).
const NAMENSLAENGE_AB: usize = 60;
/// The offset of `FileName` (UTF-16 without NUL).
const NAME_AB: usize = 68;

fn u32_bei(puffer: &[u8], ab: usize) -> Option<u32> {
    let bytes = puffer.get(ab..ab.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// The names and attributes of one buffer of `GetFileInformationByHandleEx` with `FileFullDirectoryInfo`: a chain of records
/// `FILE_FULL_DIR_INFO`, each with `NextEntryOffset` (0 for the last), `FileAttributes`, `FileNameLength` and the name in UTF-16
/// behind. `.` and `..` are left out. A record that leaves the buffer, an offset that does not move past the fixed part, and a
/// name of an odd length make the whole buffer invalid (`None`), and the delete stops before anything goes (fail closed). The
/// pattern of `winsys` (part D), here with the name in UTF-16, so that no name is refused for its spelling.
#[must_use]
pub fn verzeichnis_lesen(puffer: &[u8]) -> Option<Vec<(Vec<u16>, u32)>> {
    let mut namen = Vec::new();
    let mut ab = 0_usize;
    let punkt = u16::from(b'.');
    loop {
        let weiter = usize::try_from(u32_bei(puffer, ab)?).ok()?;
        let attribute = u32_bei(puffer, ab.checked_add(ATTRIBUTE_AB)?)?;
        let laenge = usize::try_from(u32_bei(puffer, ab.checked_add(NAMENSLAENGE_AB)?)?).ok()?;
        let von = ab.checked_add(NAME_AB)?;
        let roh = puffer.get(von..von.checked_add(laenge)?)?;
        let (paare, rest) = roh.as_chunks::<2>();
        if !rest.is_empty() {
            return None;
        }
        let name: Vec<u16> = paare.iter().map(|c| u16::from_le_bytes(*c)).collect();
        if name != [punkt] && name != [punkt, punkt] {
            namen.push((name, attribute));
        }
        if weiter == 0 {
            return Some(namen);
        }
        // a record is at least as long as its fixed part: an offset that points into it would read the same bytes again
        if weiter < NAME_AB {
            return None;
        }
        ab = ab.checked_add(weiter)?;
    }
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
    /// `--entfernen`, with `--rollback` as the rollback of `--einrichten --erst`, or with `--alles` as the removal of all data
    /// (the switch `PURGE=1` of the MSI). alt: `Entfernen { rollback: bool }` without `--alles`.
    Entfernen {
        /// What goes; see [`Entfernung`] and [`ausfuehren`].
        art: Entfernung,
    },
}

/// The three forms of `--entfernen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entfernung {
    /// `--entfernen`, the removal by `msiexec /x`: the entries of the filter engine, `protokoll\`, `lauf\`, `admin\` and the mark
    /// go; the data of the holder stay. alt: without the entries of the filter engine.
    Einfach,
    /// `--entfernen --rollback`: takes only what a run of `--erst` made that has not gone through (its mark stands).
    Rollback,
    /// `--entfernen --alles`, the removal by `msiexec /x` with `PURGE=1`: as [`Entfernung::Einfach`], and in an own level also
    /// `halter.json`, the data of the holder, `halter\`, the folders of the persons in `protokoll\` and `lauf\`, and the level.
    Alles,
}

impl Modus {
    /// The number of the mode in the data of the event: 1 `--einrichten`, 2 `--einrichten --erst`, 3 `--entfernen`,
    /// 4 `--entfernen --rollback`, 5 `--entfernen --alles`.
    #[must_use]
    pub fn nummer(self) -> u32 {
        match self {
            Modus::Einrichten { erst: false } => 1,
            Modus::Einrichten { erst: true } => 2,
            Modus::Entfernen {
                art: Entfernung::Einfach,
            } => 3,
            Modus::Entfernen {
                art: Entfernung::Rollback,
            } => 4,
            Modus::Entfernen {
                art: Entfernung::Alles,
            } => 5,
        }
    }

    /// The words of the call, for the line on stderr.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Modus::Einrichten { erst: false } => "--einrichten",
            Modus::Einrichten { erst: true } => "--einrichten --erst",
            Modus::Entfernen {
                art: Entfernung::Einfach,
            } => "--entfernen",
            Modus::Entfernen {
                art: Entfernung::Rollback,
            } => "--entfernen --rollback",
            Modus::Entfernen {
                art: Entfernung::Alles,
            } => "--entfernen --alles",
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
/// `--einrichten --erst`, `--entfernen`, `--entfernen --rollback`, `--entfernen --alles`. Every other argument, another order, a repetition and an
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
        ["--entfernen"] => Aufruf::Einrichtung(Modus::Entfernen {
            art: Entfernung::Einfach,
        }),
        ["--entfernen", "--rollback"] => Aufruf::Einrichtung(Modus::Entfernen {
            art: Entfernung::Rollback,
        }),
        ["--entfernen", "--alles"] => Aufruf::Einrichtung(Modus::Entfernen {
            art: Entfernung::Alles,
        }),
        _ => Aufruf::Falsch,
    }
}

/// The line of a call that is [`Aufruf::Falsch`], without its LF. alt: "… und --entfernen [--rollback]".
pub const FALSCH_ZEILE: &str = "wb-plattform: unbekannter Aufruf; erlaubt sind kein Argument (Dienst), --einrichten [--erst] und --entfernen [--rollback | --alles]";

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

    /// The line on stderr for a code other than 0, or for the code 0 with a Win32 code ([`OHNE_DIENST`]), without a path or a
    /// SID; `None` on a success without a number. alt: only for a code other than 0.
    #[must_use]
    pub fn zeile(&self, modus: Modus) -> Option<String> {
        (self.code != 0 || self.zahl != 0).then(|| {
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
/// value in little endian. The event ID is [`ereignis_id`] of the exit code; its text is [`ereignis_zeile`] of that ID. alt:
/// "the event has no text".
#[must_use]
pub fn ereignisdaten(modus: Modus, zahl: u32) -> [u8; 8] {
    let mut d = [0u8; 8];
    d[..4].copy_from_slice(&zahl.to_le_bytes());
    d[4..].copy_from_slice(&modus.nummer().to_le_bytes());
    d
}

/// The event ID that the setup writes right before it deletes a folder of the data of the holder (package contract, addendum
/// "Entfernen und `PURGE=1`"; decision of the orchestrator, 03.12.2026): the last ID of the range of the setup. It is
/// [`ereignis_id`] of the exit code 99, which the setup never ends with; that code stays reserved, so the ID names only this
/// event.
pub const LOESCHEN_ID: u32 = 299;

/// The text of an event of the setup with the ID `id` (200 to 299): the fixed line of that ID in the message table of the source
/// `wb-plattform` (`meldungen/tabelle.rs`, the same file the resource comes from). The setup writes it as the first insertion
/// string, so a message file that reports `%1` per ID shows this line (Paket-Vertrag, OPEN 41). `None` for an ID outside the
/// range of the setup. alt: the events of the setup had no text.
#[must_use]
pub fn ereignis_zeile(id: u32) -> Option<String> {
    if id < EREIGNIS_BASIS {
        return None;
    }
    crate::meldungen::eintraege()
        .into_iter()
        .find(|(i, _)| *i == id)
        .map(|(_, t)| t)
}

/// The number of the folder of the data of the holder `name` in the event [`LOESCHEN_ID`]: its place in [`HALTER_DATEN`] plus
/// one (1 `geheim`, 2 `protokoll`, 3 `modellwahl`); 0 for another name.
#[must_use]
pub fn daten_nummer(name: &str) -> u32 {
    HALTER_DATEN
        .iter()
        .position(|n| *n == name)
        .and_then(|i| u32::try_from(i + 1).ok())
        .unwrap_or(0)
}

/// The data of the event [`LOESCHEN_ID`] (12 bytes): the number of entries below the folder (as the check of the whole tree
/// counted them, the folder itself not counted), the number of the folder ([`daten_nummer`]) and the number of the mode, each as
/// a 32-bit value in little endian. A number beyond `u32` is `u32::MAX`. Its text is [`ereignis_zeile`] of [`LOESCHEN_ID`];
/// alt: "the event has no text".
#[must_use]
pub fn loeschdaten(modus: Modus, ordner: u32, zahl: usize) -> [u8; 12] {
    let mut d = [0u8; 12];
    d[..4].copy_from_slice(&u32::try_from(zahl).unwrap_or(u32::MAX).to_le_bytes());
    d[4..8].copy_from_slice(&ordner.to_le_bytes());
    d[8..].copy_from_slice(&modus.nummer().to_le_bytes());
    d
}

/// The result of [`System::baum_pruefen`]: the first phase of the delete of a tree, before anything goes.
#[derive(Debug, PartialEq, Eq)]
pub enum Geprueft<B> {
    /// No folder of that name.
    Fehlt,
    /// The root or one entry below it fails its check; the whole tree stays.
    Fremd,
    /// Every entry is read, checked and held; `baum` goes to [`System::baum_loeschen`].
    Bereit {
        /// The number of entries below the root, the root not counted.
        zahl: usize,
        /// The tree, held until it goes or drops.
        baum: B,
    },
}

// ---- the system part ------------------------------------------------------------------------------------------------------

/// The six objects of the filter engine that get an entry for the platform service (requirement A122; the container of the
/// providers since W16, 09.12.2026, alt: five objects without it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Objekt {
    /// The engine itself, `0xC`.
    Engine,
    /// The container of the providers, `0x21`: `projekt_neu` reads and adds the own provider (W16 run 3: without the entry
    /// `FwpmProviderGetByKey0` or `FwpmProviderAdd0` gave `0x5`).
    Provider,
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
    /// The six objects in their order.
    pub const ALLE: [Objekt; 6] = [
        Objekt::Engine,
        Objekt::Provider,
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
            Objekt::Provider | Objekt::Unterschichten | Objekt::Filter => 0x21,
            Objekt::VerbindenV4 | Objekt::VerbindenV6 => 0x2,
        }
    }

    /// The fixed word of the object in a line.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Objekt::Engine => "engine",
            Objekt::Provider => "providers",
            Objekt::Unterschichten => "sublayers",
            Objekt::Filter => "filters",
            Objekt::VerbindenV4 => "connect_v4",
            Objekt::VerbindenV6 => "connect_v6",
        }
    }
}

/// The fixed key of the own provider in the filter engine (`NT SERVICE\wb-plattform` owns no other with this GUID): a fixed
/// key, so that `--entfernen` can name it after any restart.
pub const WFP_PROVIDER: &str = "e3b7e26e-8845-4759-b12e-37818fcb6220";
/// The fixed key of the own sublayer in the filter engine, which holds the dauerhafte Sperre of every project and the
/// dynamic allowance of every run (Schritt N1).
pub const WFP_SUBLAYER: &str = "bcfd7911-9d24-48a5-b60b-dbd6d098ef71";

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
    /// Opens the file `pfad` with `winsys::verwaltet_oeffnen_leser` and the readers `leser` (the check of the holder and of the
    /// service part of the model route at their start; the stelle with itself alone) and returns its access list.
    ///
    /// # Errors
    /// The errors of `winsys::verwaltet_oeffnen_leser`.
    fn datei_lesen(&mut self, pfad: &Path, leser: &[&str]) -> Result<String, Fehler>;
    /// Opens the folder (`ordner`) or the file `pfad` once, without following a reparse point; it must be of that art, no reparse
    /// point and not redirected, a file with exactly one name. On that one handle it reads the list (owner and DACL); only when
    /// `wenn` holds for it, it writes the protected DACL of `neu` there (the owner stays) and reads the list back there. The
    /// handle is never opened again through the path between the check, the write and the read back (contract modellweg,
    /// OPEN 55). [`Getauscht::Nein`] with the list read when `wenn` did not hold, [`Getauscht::Ja`] with the list read back.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] or [`Fehler::Os`] with [`DATEI_FEHLT`] or [`WEG_FEHLT`], [`Fehler::Umgelenkt`], [`Fehler::Art`],
    /// [`Fehler::Os`].
    fn liste_tauschen(
        &mut self,
        pfad: &Path,
        ordner: bool,
        wenn: &dyn Fn(&str) -> bool,
        neu: &str,
    ) -> Result<Getauscht, Fehler>;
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
    /// removes it only when `eigen` holds for its access list and, with `Some(inhalt)`, its content is exactly `inhalt`;
    /// otherwise [`Entfernt::Fremd`] (another list or another content), [`Entfernt::Fehlt`] without such a file. `None` takes
    /// any content (`--entfernen --alles`). alt: `inhalt: &[u8]`, always compared.
    ///
    /// # Errors
    /// [`Fehler::Umgelenkt`], [`Fehler::Art`], [`Fehler::Os`].
    fn datei_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
        inhalt: Option<&[u8]>,
    ) -> Result<Entfernt, Fehler>;
    /// The names of the entries of the folder `pfad`, opened without following a reparse point (it must be a folder that is not
    /// redirected), each name as [`name_gut`] takes it and as UTF-16 that reads as text; another name is left out (its entry
    /// stays, and the folder with it). An empty list without such a folder. Nothing is opened below the folder; the caller
    /// checks each entry on its own way ([`System::baum_pruefen`]).
    ///
    /// # Errors
    /// [`Fehler::Umgelenkt`], [`Fehler::Art`], [`Fehler::Os`] with [`ZU_VIELE`] beyond [`BAUM_HOECHSTENS`] names,
    /// [`Fehler::Form`] for a listing that cannot be read, [`Fehler::Os`].
    fn namen_lesen(&mut self, pfad: &Path) -> Result<Vec<String>, Fehler>;
    /// A tree that [`System::baum_pruefen`] read and checked whole: every entry stays open until [`System::baum_loeschen`]
    /// takes it, or until the value drops (then nothing goes).
    type Baum;
    /// The first phase of the removal of the folder `pfad` with everything below it, never following a reparse point; nothing
    /// goes here. The root is opened for deletion without following a reparse point and must be a folder that is not
    /// redirected, with an access list for which `wurzel` holds; otherwise [`Geprueft::Fremd`]. Then every entry below is
    /// opened by its name relative to the open handle of its folder (never through a path), without following a reparse point,
    /// and held without sharing deletion; `eintrag` must hold for the access list of each one. A folder that is no reparse point
    /// ([`absteigen`]) is read in turn; a reparse point is one entry, its target is never opened. One entry for which `eintrag`
    /// does not hold keeps the whole tree ([`Geprueft::Fremd`]); [`Geprueft::Fehlt`] without such a folder. Only when every
    /// entry is read and checked is the tree [`Geprueft::Bereit`], with the number of entries below the root. alt: one call
    /// `baum_entfernen(pfad, wurzel, eintrag) -> Entfernt` for both phases; the split lets the course write the event
    /// [`LOESCHEN_ID`] between them.
    ///
    /// # Errors
    /// [`Fehler::Umgelenkt`] for a root that is a reparse point or redirected, [`Fehler::Art`] for a root that is no folder,
    /// [`Fehler::Os`] with [`ZU_VIELE`] for a tree beyond [`BAUM_HOECHSTENS`] or [`BAUM_TIEFE`], [`Fehler::Form`] for a listing
    /// that cannot be read or a name that [`name_gut`] refuses, [`Fehler::Os`].
    fn baum_pruefen(
        &mut self,
        pfad: &Path,
        wurzel: &dyn Fn(&str) -> bool,
        eintrag: &dyn Fn(&str) -> bool,
    ) -> Result<Geprueft<Self::Baum>, Fehler>;
    /// The second phase: deletes the checked tree `baum`, the deepest first, the root last, each entry on its own handle.
    /// [`Entfernt::NichtLeer`] when a folder got a new entry meanwhile (what was deleted until then stays deleted).
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn baum_loeschen(&mut self, baum: Self::Baum) -> Result<Entfernt, Fehler>;
    /// Writes the event [`LOESCHEN_ID`] with the 12 bytes `daten` of [`loeschdaten`]: source `wb-plattform`, type
    /// information, the text [`ereignis_zeile`] of the ID (alt: "no text").
    ///
    /// # Errors
    /// [`Fehler::Os`] with the Win32 code when the event is not written.
    fn loeschen_melden(&mut self, daten: &[u8; 12]) -> Result<(), Fehler>;
    /// The entries of the capability of the enclosure that the installer owns (contract windows-einschluss, addendum "Vorprobe
    /// V1", point 2, table; OPEN 13): `(RA,S)` without inheritance for `werkbankEinschluss` on the folder of the profiles and
    /// the root of its drive (`C:\Users`, `C:\`). With `setzen` `winsys::installer_freigaben_setzen`, without it
    /// `winsys::installer_freigaben_entfernen`; both leave every other entry and are repeatable.
    ///
    /// # Errors
    /// The errors of those calls.
    fn einschluss_eintraege(&mut self, setzen: bool) -> Result<(), Fehler>;
    /// Removes every filter of the own sublayer ([`WFP_SUBLAYER`]), one call per filter found there, and reads the sublayer
    /// back. [`Entfernt::Fehlt`] when the sublayer itself does not exist (nothing to enumerate); [`Entfernt::Ja`] when it
    /// exists and no filter is left in it afterwards (also when it held none); [`Entfernt::NichtLeer`] when at least one
    /// filter stays, because its own delete failed (a filter the engine refuses to delete for this caller, a foreign one in
    /// the own sublayer). A filter whose delete fails does not stop the removal of the others.
    ///
    /// # Errors
    /// [`Fehler::Os`] when the engine itself, or the enumeration of the sublayer, fails — never for a single filter's own
    /// delete, which only keeps that filter.
    fn wfp_filter_austragen(&mut self) -> Result<Entfernt, Fehler>;
    /// Removes the own sublayer ([`WFP_SUBLAYER`]) by its fixed key and reads it back. [`Entfernt::Fehlt`] when it did not
    /// exist; [`Entfernt::NichtLeer`] when the engine refuses the delete because a filter still refers to it
    /// ([`System::wfp_filter_austragen`] could not take it); [`Entfernt::Ja`] otherwise.
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn wfp_sublayer_austragen(&mut self) -> Result<Entfernt, Fehler>;
    /// Removes the own provider ([`WFP_PROVIDER`]) by its fixed key and reads it back. [`Entfernt::Fehlt`] when it did not
    /// exist; [`Entfernt::NichtLeer`] when the engine refuses the delete because the own sublayer still refers to it;
    /// [`Entfernt::Ja`] otherwise.
    ///
    /// # Errors
    /// [`Fehler::Os`].
    fn wfp_provider_austragen(&mut self) -> Result<Entfernt, Fehler>;
}

/// Runs the mode over the system part `sys` and returns its end. Order of `--einrichten`: `SYSTEM` (77), load check (78),
/// `%ProgramData%`, every service of [`DIENSTE`] installed and the SID of the holder (71); with `--erst` the level and its four
/// folders made with their lists, the mark [`MARKE`] right after the level (73 when a folder exists in the level made here);
/// with `--erst` over an existing level that level taken over only after a check that writes nothing (`behalten_pruefen`:
/// held, not redirected, owner and list, the own mark [`BEHALTEN`], no mark [`MARKE`], every place of the contract that
/// stands of its list; 71 otherwise, alt: 73 `ebene_anlegen`), then as without `--erst`, except that every missing folder is
/// made, no mark is made and none removed, and the end is 0 with the step `ebene_uebernommen` and the number 183; the level held and checked,
/// each folder checked against its list (71, right after `--erst` 70); without `--erst` a missing folder of [`Teil::NACHHOLEN`]
/// made with its list at the creation and read back (70), named by the end 0 with the step `<word>_angelegt` and the number 2
/// behind every error (an entry of that name made meanwhile is checked as an existing folder); `halter.json` made when it is
/// missing and checked (an existing one stays as it is); without `--erst` `halter\` and `halter.json` of exactly the former list
/// raised to the new one, each on its own ([`Leserteil`]), named by the end 0 with the step
/// `leser_angehoben` and the bits of the raised places; the frame of each service set and read back (70); the six entries of
/// the filter engine set where they are not exact, and read back (70); the entries of the capability of the enclosure on the
/// folder of the profiles and the root of its drive set where they are missing, and read back
/// ([`System::einschluss_eintraege`]); without `--erst` at last the mark removed (71 when it is not own or not empty), the mark
/// [`BEHALTEN`] as well, and the mark of a raise of the readers at every place this run did not raise.
/// `--entfernen`: `SYSTEM`, `%ProgramData%`, then each own empty folder removed in the order of [`Teil::ENTFERNEN`], the own
/// mark [`MARKE`] (with `--alles` also [`BEHALTEN`]) before the level, the level checked as in `--einrichten` before; an own level that stays
/// gets the mark [`BEHALTEN`] at the end (also with `--alles`, before its 71 `ebene_bleibt`; `behalten_setzen`). `--rollback` takes only what a run of `--erst` made
/// that has not gone through: without the own mark every place of the readers with its own mark lowered back to the former
/// list, then only an own empty level; with it `halter.json` in the start form, then the
/// own empty folders, the mark and the level; a `halter.json` of another list or content keeps everything (alt: "removes nothing
/// while `halter.json` exists"); with the mark also `halter\geheim\` and `halter\protokoll\` with everything in them, in an own
/// `halter\` (holder contract, W8). `--alles` checks the level first; in an own level it takes, before `halter\`, also
/// `halter.json` of the own list with any content and the three folders of [`HALTER_DATEN`] with everything in them, and before
/// `protokoll\` and `lauf\` the folders of the persons in them ([`personen_weg`]); at the end a level that still stands is 71
/// `ebene_bleibt`. Before a folder of the data of the holder goes (rollback and `--alles`), the
/// event [`LOESCHEN_ID`] names the number of its entries. `--entfernen`, `--alles` and a rollback under the own mark first
/// take the entries of the platform service from the six objects of the filter engine, and the own provider, sublayer and
/// every filter of the own sublayer (Schritt N1), in that order filter then sublayer then provider; an error of either is 74
/// ([`FILTER`]) after the folders, and an error of the folders takes precedence. A missing sublayer or provider is success,
/// also on a repeated run; a filter that stays (a foreign one in the own sublayer) keeps the sublayer and the provider
/// standing as well. They take as well the entries of the capability of the enclosure ([`System::einschluss_eintraege`],
/// OPEN 13 of the contract windows-einschluss); an error there comes after an error of the folders and before one of the
/// filter engine. alt: the entries of the filter engine stayed. A platform service that is no longer installed ends such a
/// run with 0 and the number 1060 ([`OHNE_DIENST`]), after the folders and behind any error of the folders; any other error of
/// the query of its account is 74. `--einrichten` touches none of the objects of the filter engine.
#[must_use]
pub fn ausfuehren(sys: &mut impl System, modus: Modus) -> Ende {
    match nutzer_ist_system(sys) {
        Ok(()) => {}
        Err(e) => return e,
    }
    let ergebnis = match modus {
        Modus::Einrichten { erst } => einrichten(sys, erst),
        Modus::Entfernen { art } => entfernen(sys, art),
    };
    match ergebnis {
        Ok(hinweis) => hinweis.unwrap_or_else(Ende::ok),
        Err(e) => e,
    }
}

fn nutzer_ist_system(sys: &mut impl System) -> Result<(), Ende> {
    let sid = sys.nutzer_sid().map_err(|f| Ende::aus("token", f))?;
    if sid == SYSTEM_SID {
        Ok(())
    } else {
        Err(Ende::mit(NICHT_SYSTEM, "nicht_system", 0))
    }
}

/// The stelle must be installed before anything is made (71 otherwise, step `dienst_wb-stelle`); its SID is the reader of
/// `stelle\`, `stelle.json` and the settings of the stelle.
fn stelle_sid(sys: &mut impl System) -> Result<String, Ende> {
    sys.dienst_sid("wb-stelle")
        .map_err(|f| Ende::aus("dienst_wb-stelle", f))
}

/// The service part of the model route must be installed before anything is made (71 otherwise, step `dienst_wb-modellweg`);
/// its SID is the second reader of `halter\` and `halter.json`.
fn modellweg_sid(sys: &mut impl System) -> Result<String, Ende> {
    sys.dienst_sid("wb-modellweg")
        .map_err(|f| Ende::aus("dienst_wb-modellweg", f))
}

/// `halter.json` in the start form when it is missing (holder contract, 2.2a), checked as the holder and the service part of the
/// model route check it at their start (both as readers). The list must be exactly [`halter_json_sddl`]: a file made here with
/// another list read back is 70, and so is an existing one of another list after `--erst`. Without `--erst` an existing file of
/// exactly the former list with the holder as the one reader ([`halter_json_sddl_alt`]) is raised ([`leser_anheben`]; decision
/// of the orchestrator, 08.12.2026); every other list is 71. alt: "also one of the former list: there is no path of an update of
/// the readers yet, and a service part that cannot read the file would not start". Returns the bit of the place when it was
/// raised, else 0.
fn halter_json_einrichten(
    sys: &mut impl System,
    pd: &Path,
    (halter, modellweg): (&str, &str),
    erst: bool,
) -> Result<u32, Ende> {
    let json = halter_json_pfad(pd);
    let soll = halter_json_sddl(halter, modellweg);
    let neu = sys
        .datei_anlegen(&json, &soll, HALTER_JSON.as_bytes())
        .map_err(|f| Ende::aus("halter_json_anlegen", f))?;
    let ist = sys
        .datei_lesen(&json, &[halter, modellweg])
        .map_err(|f| Ende::aus("halter_json", f))?;
    if sddl_gleich(&ist, &soll) {
        return Ok(0);
    }
    if neu || erst {
        return Err(Ende::mit(SYSTEMAUFRUF, "halter_json_liste", 0));
    }
    leser_anheben(sys, pd, Leserteil::Datei, &ist, (halter, modellweg))
}

/// Raises the place `teil`, whose list `ist` is not the new one, in a run without `--erst` (decision of the orchestrator,
/// 08.12.2026): only when `ist` is exactly the former list ([`Leserteil::alt`]: owner, protection, entries and their order),
/// otherwise 71 `<word>_liste` and nothing is made or written. Then the mark of the place (an existing one only of its own list,
/// else 71 `<word>_marke`), then [`System::liste_tauschen`] with the same check on the one handle: a list that is no longer the
/// former one is 71 `<word>_liste`, a list read back other than the new one 71 `<word>_anheben`. Returns the bit of the place.
fn leser_anheben(
    sys: &mut impl System,
    pd: &Path,
    teil: Leserteil,
    ist: &str,
    (halter, modellweg): (&str, &str),
) -> Result<u32, Ende> {
    let wort = teil.wort();
    let alt = teil.alt(halter);
    if !sddl_gleich(ist, &alt) {
        return Err(Ende::mit(ORT, format!("{wort}_liste"), 0));
    }
    let marke = teil.marke(pd);
    match sys.ordner_anlegen(&marke, MARKE_SDDL) {
        Ok(()) => {}
        Err(Fehler::Besteht) => {
            let m = sys
                .ordner_lesen(&marke)
                .map_err(|f| Ende::aus(format!("{wort}_marke"), f))?;
            if !sddl_gleich(&m, MARKE_SDDL) {
                return Err(Ende::mit(ORT, format!("{wort}_marke"), 0));
            }
        }
        Err(f) => return Err(Ende::aus(format!("{wort}_marke"), f)),
    }
    let neu = teil.neu(halter, modellweg);
    let ordner = teil == Leserteil::Ordner;
    match sys
        .liste_tauschen(&teil.pfad(pd), ordner, &|l| sddl_gleich(l, &alt), &neu)
        .map_err(|f| Ende::aus(format!("{wort}_anheben"), f))?
    {
        Getauscht::Ja(zurueck) if sddl_gleich(&zurueck, &neu) => Ok(teil.bit()),
        Getauscht::Ja(_) => Err(Ende::mit(ORT, format!("{wort}_anheben"), 0)),
        Getauscht::Nein(_) => Err(Ende::mit(ORT, format!("{wort}_liste"), 0)),
    }
}

/// The end of a run of `--einrichten` without `--erst`: the installation has gone through (commit action) or is an older one
/// (update, repair), so its level is no longer a run of `--erst` that a rollback may take; the own empty mark [`MARKE`] goes (71
/// `marke` when it is not own or not empty), and so does the own empty mark of a kept level [`BEHALTEN`], which a first
/// installation over that level left for this commit (71 `behalten` when it is not own or not empty). Then the marks of the
/// readers ([`leser_marken_weg`]).
fn marken_weg(sys: &mut impl System, pd: &Path, angehoben: u32) -> Result<(), Ende> {
    for (pfad, wort) in [(marke_pfad(pd), "marke"), (behalten_pfad(pd), "behalten")] {
        match sys
            .ordner_entfernen(&pfad, &|ist| sddl_gleich(ist, MARKE_SDDL))
            .map_err(|f| Ende::aus(wort, f))?
        {
            Entfernt::Ja | Entfernt::Fehlt => {}
            Entfernt::Fremd | Entfernt::NichtLeer => return Err(Ende::mit(ORT, wort, 0)),
        }
    }
    // the marks of a raise of the readers stay only for a place raised by this run (for its rollback)
    leser_marken_weg(sys, pd, angehoben)
}

/// The end of a run of `--einrichten` without `--erst` for the marks of the readers: the mark of every place that this run did not
/// raise (not in `angehoben`) goes, when it is own and empty; a foreign or full one is 71 `<word>_marke`. A run that raised a place
/// keeps its mark for a rollback; the commit action, or the next update or repair, removes it.
fn leser_marken_weg(sys: &mut impl System, pd: &Path, angehoben: u32) -> Result<(), Ende> {
    for teil in Leserteil::ALLE {
        if angehoben & teil.bit() != 0 {
            continue;
        }
        let wort = teil.wort();
        match sys
            .ordner_entfernen(&teil.marke(pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
            .map_err(|f| Ende::aus(format!("{wort}_marke"), f))?
        {
            Entfernt::Ja | Entfernt::Fehlt => {}
            Entfernt::Fremd | Entfernt::NichtLeer => {
                return Err(Ende::mit(ORT, format!("{wort}_marke"), 0));
            }
        }
    }
    Ok(())
}

/// The rollback of a raise of the readers, in a level without the mark of `--erst` (decision of the owner of the contract
/// modellweg, 08.12.2026): for each place with its own mark the list goes back to the former one ([`leser_zurueck`]). Each place
/// on its own; an error of one does not keep the other, the first error is the end. 0 with the step `leser_zurueck` and the bits
/// of the places that were lowered.
fn leser_zuruecksetzen(sys: &mut impl System, pd: &Path) -> Result<Hinweis, Ende> {
    let mut gesenkt = 0;
    let mut fehler = None;
    for teil in Leserteil::ALLE {
        match leser_zurueck(sys, pd, teil) {
            Ok(true) => gesenkt |= teil.bit(),
            Ok(false) => {}
            Err(e) => {
                fehler.get_or_insert(e);
            }
        }
    }
    match fehler {
        Some(e) => Err(e),
        None => Ok((gesenkt != 0).then(|| Ende::mit(0, "leser_zurueck", gesenkt))),
    }
}

/// One place of [`leser_zuruecksetzen`]: without its own mark nothing happens (`false`). With it the list is lowered on one
/// handle ([`System::liste_tauschen`]) only when it is exactly the new list, and read back as the former one (`true`); a list that
/// is still the former one (the run ended between the mark and the write) stays (`false`). Then the mark goes. Every other list,
/// a list read back other than the former one, and a missing account of the holder or of the service part are 71
/// `<word>_zurueck`, and the mark stays.
fn leser_zurueck(sys: &mut impl System, pd: &Path, teil: Leserteil) -> Result<bool, Ende> {
    let wort = teil.wort();
    let marke = teil.marke(pd);
    match sys.ordner_lesen(&marke) {
        Ok(ist) if sddl_gleich(&ist, MARKE_SDDL) => {}
        Ok(_) | Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => return Ok(false),
        Err(f) => return Err(Ende::aus(format!("{wort}_marke"), f)),
    }
    let (Ok(halter), Ok(modellweg)) = (sys.dienst_sid("wb-halter"), sys.dienst_sid("wb-modellweg"))
    else {
        return Err(Ende::mit(ORT, format!("{wort}_zurueck"), 0));
    };
    let alt = teil.alt(&halter);
    let neu = teil.neu(&halter, &modellweg);
    let ordner = teil == Leserteil::Ordner;
    let gesenkt = match sys
        .liste_tauschen(&teil.pfad(pd), ordner, &|l| sddl_gleich(l, &neu), &alt)
        .map_err(|f| Ende::aus(format!("{wort}_zurueck"), f))?
    {
        Getauscht::Ja(zurueck) if sddl_gleich(&zurueck, &alt) => true,
        Getauscht::Nein(ist) if sddl_gleich(&ist, &alt) => false,
        Getauscht::Ja(_) | Getauscht::Nein(_) => {
            return Err(Ende::mit(ORT, format!("{wort}_zurueck"), 0));
        }
    };
    match sys
        .ordner_entfernen(&marke, &|ist| sddl_gleich(ist, MARKE_SDDL))
        .map_err(|f| Ende::aus(format!("{wort}_marke"), f))?
    {
        Entfernt::Ja | Entfernt::Fehlt => Ok(gesenkt),
        Entfernt::Fremd | Entfernt::NichtLeer => Err(Ende::mit(ORT, format!("{wort}_marke"), 0)),
    }
}

/// The folder `stelle\`, `stelle.json` in the start form and the settings in the default form (contract stelle, 16.4 and 16.5;
/// decision of the contract holder, 05.12.2026), each made only when it is missing, with its list at the creation; nothing that
/// exists is overwritten. A folder made here with another list read back is 70; an existing folder of another list is
/// `abweichung` (70 after `--erst`, 71 otherwise). A file made here with another list is 70; every file is checked as the stelle
/// checks it at its start (`winsys::verwaltet_oeffnen` with the reader `stelle`).
fn stelle_einrichten(
    sys: &mut impl System,
    pd: &Path,
    stelle: &str,
    abweichung: u8,
) -> Result<(), Ende> {
    let ordner = stelle_pfad(pd);
    let soll = stelle_sddl(stelle);
    let neu = match sys.ordner_anlegen(&ordner, &soll) {
        Ok(()) => true,
        Err(Fehler::Besteht) => false,
        Err(f) => return Err(Ende::aus("stelle_anlegen", f)),
    };
    let ist = sys
        .ordner_lesen(&ordner)
        .map_err(|f| Ende::aus("stelle", f))?;
    if !sddl_gleich(&ist, &soll) {
        let code = if neu { SYSTEMAUFRUF } else { abweichung };
        return Err(Ende::mit(code, "stelle_liste", 0));
    }
    let datei = stelle_datei_sddl(stelle);
    for (pfad, inhalt, wort) in [
        (stelle_json_pfad(pd), stelle_json(pd), "stelle_json"),
        (
            stelle_einstellungen_pfad(pd),
            STELLE_EINSTELLUNGEN.to_owned(),
            "stelle_einstellungen",
        ),
    ] {
        let neu = sys
            .datei_anlegen(&pfad, &datei, inhalt.as_bytes())
            .map_err(|f| Ende::aus(format!("{wort}_anlegen"), f))?;
        let ist = sys
            .datei_lesen(&pfad, &[stelle])
            .map_err(|f| Ende::aus(wort, f))?;
        if neu && !sddl_gleich(&ist, &datei) {
            return Err(Ende::mit(SYSTEMAUFRUF, format!("{wort}_liste"), 0));
        }
    }
    Ok(())
}

/// `ERROR_ALREADY_EXISTS`: the number of the end `ebene_uebernommen`, a level that existed and was taken over.
pub const BESTEHT_ZAHL: u32 = 183;

/// The level a run of `--einrichten` works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stand {
    /// `--erst` made the level here.
    Neu,
    /// `--erst` found a kept own level and took it over ([`behalten_pruefen`]).
    Behalten,
    /// Without `--erst`: an installed level (update, repair, commit action).
    Da,
}

/// The first part of `--erst`: the level and its four folders made with their lists, the mark [`MARKE`] right after the level.
/// An existing level is checked by [`behalten_pruefen`] before anything is made, and taken over when it passes
/// ([`Stand::Behalten`]); its check ends the run otherwise (decision of the orchestrator, 18.12.2026: fail closed for every other
/// level). A folder that exists in a level made here is 73 as before.
fn erst_anlegen(
    sys: &mut impl System,
    pd: &Path,
    (halter, modellweg, stelle): (&str, &str, &str),
) -> Result<Stand, Ende> {
    for t in Teil::ANLEGEN {
        match sys.ordner_anlegen(&t.pfad(pd), &t.sddl(halter, modellweg)) {
            Ok(()) => {}
            Err(Fehler::Besteht) if t == Teil::Ebene => {
                behalten_pruefen(sys, pd, (halter, modellweg, stelle))?;
                return Ok(Stand::Behalten);
            }
            Err(f) => return Err(Ende::aus(format!("{}_anlegen", t.wort()), f)),
        }
        if t == Teil::Ebene {
            // the mark of this run, before anything else lands in the level; it stays until the installation went through
            sys.ordner_anlegen(&marke_pfad(pd), MARKE_SDDL)
                .map_err(|f| Ende::aus("marke_anlegen", f))?;
        }
    }
    Ok(Stand::Neu)
}

/// The check of an existing level at `--erst`, before anything is made or written (decision of the orchestrator, 18.12.2026):
/// - the level held and checked as in every run ([`System::ebene_halten`]: a folder, not redirected, on the volume of
///   `%ProgramData%`, kept by the administrators), of exactly the list [`EBENE_SDDL`] with its owner (71 `ebene_liste`);
/// - the mark of a kept level [`BEHALTEN`]: a folder, no reparse point, of exactly [`MARKE_SDDL`] (71 `behalten` when it is
///   missing, redirected or no folder, 71 `behalten_liste` for another list);
/// - no mark [`MARKE`] of a run of `--erst` that has not gone through (71 `marke`): its rollback would take the data of the holder;
/// - every place of the contract that stands: `lauf\`, `protokoll\`, `halter\`, `admin\`, `stelle\` of their lists (`halter\`
///   also of its former list, which the run raises), `halter.json` of its list or its former one, `stelle.json` and the settings
///   read as the stelle reads them (71 `<word>_liste`, or the code of the error of the place, for instance 71 for a reparse
///   point or a reader with more than reading).
///
/// A missing place is no deviation: the run makes it. The data folders below `halter\` and `stelle\` are not read here; the
/// holder and the stelle check them at their start, as after an update.
fn behalten_pruefen(
    sys: &mut impl System,
    pd: &Path,
    (halter, modellweg, stelle): (&str, &str, &str),
) -> Result<(), Ende> {
    let ebene = sys
        .ebene_halten(&Teil::Ebene.pfad(pd))
        .map_err(|f| Ende::aus("ebene", f))?;
    if !sddl_gleich(&ebene, EBENE_SDDL) {
        return Err(Ende::mit(ORT, "ebene_liste", 0));
    }
    let marke = sys
        .ordner_lesen(&behalten_pfad(pd))
        .map_err(|f| Ende::aus("behalten", f))?;
    if !sddl_gleich(&marke, MARKE_SDDL) {
        return Err(Ende::mit(ORT, "behalten_liste", 0));
    }
    if sys
        .eintrag_da(&marke_pfad(pd))
        .map_err(|f| Ende::aus("marke", f))?
    {
        return Err(Ende::mit(ORT, "marke", 0));
    }
    let ordner = [
        (Teil::Lauf.pfad(pd), "lauf", vec![LAUF_SDDL.to_owned()]),
        (
            Teil::Protokoll.pfad(pd),
            "protokoll",
            vec![PROTOKOLL_SDDL.to_owned()],
        ),
        (
            Teil::Halter.pfad(pd),
            "halter",
            halter_ordner_eigen(Some(halter), Some(modellweg)),
        ),
        (Teil::Admin.pfad(pd), "admin", vec![ADMIN_SDDL.to_owned()]),
        (stelle_pfad(pd), "stelle", vec![stelle_sddl(stelle)]),
    ];
    for (pfad, wort, eigen) in ordner {
        match sys.ordner_lesen(&pfad) {
            Ok(ist) if eine_von(&ist, &eigen) => {}
            Ok(_) => return Err(Ende::mit(ORT, format!("{wort}_liste"), 0)),
            Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT)) => {}
            Err(f) => return Err(Ende::aus(wort, f)),
        }
    }
    // `halter.json` of its list or of its former one; the two files of the stelle as the stelle and an update check them
    // ([`stelle_einrichten`]: read as the stelle reads them, no list of its own compared)
    let dateien = [
        (
            halter_json_pfad(pd),
            "halter_json",
            vec![halter, modellweg],
            Some(halter_json_eigen(Some(halter), Some(modellweg))),
        ),
        (stelle_json_pfad(pd), "stelle_json", vec![stelle], None),
        (
            stelle_einstellungen_pfad(pd),
            "stelle_einstellungen",
            vec![stelle],
            None,
        ),
    ];
    for (pfad, wort, leser, eigen) in dateien {
        if !sys.eintrag_da(&pfad).map_err(|f| Ende::aus(wort, f))? {
            continue;
        }
        let ist = sys
            .datei_lesen(&pfad, &leser)
            .map_err(|f| Ende::aus(wort, f))?;
        if eigen.is_some_and(|e| !eine_von(&ist, &e)) {
            return Err(Ende::mit(ORT, format!("{wort}_liste"), 0));
        }
    }
    Ok(())
}

fn einrichten(sys: &mut impl System, erst: bool) -> Result<Option<Ende>, Ende> {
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
    let stelle = stelle_sid(sys)?;
    let modellweg = modellweg_sid(sys)?;
    let stand = if erst {
        erst_anlegen(sys, &pd, (&halter, &modellweg, &stelle))?
    } else {
        Stand::Da
    };
    // after `--erst` in a level made here a list that differs is a value read back (70); otherwise a place not as the contract
    // says (71)
    let abweichung = if stand == Stand::Neu {
        SYSTEMAUFRUF
    } else {
        ORT
    };
    let ebene = sys
        .ebene_halten(&Teil::Ebene.pfad(&pd))
        .map_err(|f| Ende::aus("ebene", f))?;
    if !sddl_gleich(&ebene, &Teil::Ebene.sddl(&halter, &modellweg)) {
        return Err(Ende::mit(abweichung, "ebene_liste", 0));
    }
    let mut nachgeholt = None;
    let mut angehoben = 0;
    for t in [Teil::Lauf, Teil::Protokoll, Teil::Halter, Teil::Admin] {
        let p = t.pfad(&pd);
        let (ist, neu) = match sys.ordner_lesen(&p) {
            // the one exception to "nothing is repaired" (decision of the orchestrator, 05.12.2026): made only after the list of
            // the level is checked, with the list at the creation; an entry of that name made meanwhile is checked as it is
            // a level taken over gets every folder `--entfernen` took (decision of the orchestrator, 18.12.2026)
            Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT))
                if stand == Stand::Behalten
                    || (stand == Stand::Da && Teil::NACHHOLEN.contains(&t)) =>
            {
                let neu = match sys.ordner_anlegen(&p, &t.sddl(&halter, &modellweg)) {
                    Ok(()) => true,
                    Err(Fehler::Besteht) => false,
                    Err(f) => return Err(Ende::aus(format!("{}_anlegen", t.wort()), f)),
                };
                let ist = sys.ordner_lesen(&p).map_err(|f| Ende::aus(t.wort(), f))?;
                (ist, neu)
            }
            gelesen => (gelesen.map_err(|f| Ende::aus(t.wort(), f))?, false),
        };
        // `halter\` of exactly the former list (the holder as the one reader) is raised without `--erst` (decision of the
        // orchestrator, 08.12.2026), and in a level taken over; every other deviation stays one. alt: "is a deviation as well:
        // no path of an update yet"
        if !sddl_gleich(&ist, &t.sddl(&halter, &modellweg)) {
            if t == Teil::Halter && stand != Stand::Neu {
                angehoben |=
                    leser_anheben(sys, &pd, Leserteil::Ordner, &ist, (&halter, &modellweg))?;
                continue;
            }
            let code = if neu { SYSTEMAUFRUF } else { abweichung };
            return Err(Ende::mit(code, format!("{}_liste", t.wort()), 0));
        }
        if neu {
            nachgeholt = Some(Ende::mit(
                0,
                format!("{}_angelegt", t.wort()),
                DATEI_FEHLT.cast_unsigned(),
            ));
        }
    }
    angehoben |= halter_json_einrichten(sys, &pd, (&halter, &modellweg), stand == Stand::Neu)?;
    stelle_einrichten(sys, &pd, &stelle, abweichung)?;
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
    // the entries of the capability on `C:\` and `C:\Users`, which no standard account may write (step 6d of "Lauf starten"
    // needs them); set where they are missing, so an upgrade and a repair set them again
    sys.einschluss_eintraege(true)
        .map_err(|f| Ende::aus("einschluss_eintraege", f))?;
    // the marks go only without `--erst`: in a level taken over the mark [`BEHALTEN`] stays for the commit action, so that a
    // first installation that rolls back leaves the level as it found it, ready for the next one
    if stand == Stand::Da {
        marken_weg(sys, &pd, angehoben)?;
    }
    if stand == Stand::Behalten {
        return Ok(Some(Ende::mit(0, "ebene_uebernommen", BESTEHT_ZAHL)));
    }
    // a raise of the readers is named before a folder made again: it changed a list that existed
    if angehoben != 0 {
        return Ok(Some(Ende::mit(0, "leser_angehoben", angehoben)));
    }
    Ok(nachgeholt)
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

/// The step of a run of `--entfernen` that ends with 0 although the account of the platform service was not resolvable because
/// the service is no longer installed (Win32 code [`DIENST_FEHLT`]): its entries in the filter engine cannot be named and stay.
/// The end carries the code 1060 as its number, so the event of the run (200, the data of [`ereignisdaten`]) and the line on
/// stderr ([`Ende::zeile`]) name it; the exit code stays 0, since without the service no entry could have been set (decision of
/// the orchestrator, 03.12.2026). alt: the run stayed silent with 0.
pub const OHNE_DIENST: &str = "filter_ohne_dienst";

/// What [`filter_austragen`] leaves to the end of the run: `None` when the entries went or there were none, or the end with
/// code 0 of [`OHNE_DIENST`].
type Hinweis = Option<Ende>;

/// Takes the entries of the platform service from the six objects of the filter engine (contract windows-einschluss, point 9):
/// each object independent of the others, its first error named ([`FILTER`]). Without the account of the platform service the
/// entries cannot be named, and they stay: a missing service ([`DIENST_FEHLT`]) gives the hint [`OHNE_DIENST`], every other
/// error of the query is [`FILTER`] in the step `filter_konto` with its Win32 code (alt: both stayed silent with 0).
fn filter_austragen(sys: &mut impl System) -> Result<Hinweis, Ende> {
    let sid = match sys.dienst_sid("wb-plattform") {
        Ok(sid) => sid,
        Err(Fehler::Os(DIENST_FEHLT)) => {
            return Ok(Some(Ende::mit(
                0,
                OHNE_DIENST,
                DIENST_FEHLT.cast_unsigned(),
            )));
        }
        Err(f) => return Err(Ende::mit(FILTER, "filter_konto", code_von(f).1)),
    };
    let mut erstes = Ok(None);
    for o in Objekt::ALLE {
        let r = filter_austragen_aus(sys, o, &sid);
        if erstes.is_ok() {
            erstes = r.map(|()| None);
        }
    }
    erstes
}

/// Takes every entry of `sid` that is not inherited from the object `o` ([`eintrag_entfernen`]) and reads the list back. An
/// object without such an entry is not written. Every other entry stays as it stands.
fn filter_austragen_aus(sys: &mut impl System, o: Objekt, sid: &str) -> Result<(), Ende> {
    let schritt = |s: &str| format!("filter_{}_austragen{s}", o.wort());
    let fehler = |s: &str, f: Fehler| Ende::mit(FILTER, schritt(s), code_von(f).1);
    let vorher = sys.filter_lesen(o).map_err(|f| fehler("", f))?;
    let neu = match eigener_eintrag_da(&vorher, sid) {
        Some(false) => return Ok(()),
        Some(true) => eintrag_entfernen(&vorher, sid),
        None => None,
    }
    .ok_or_else(|| Ende::mit(FILTER, schritt("_form"), 0))?;
    sys.filter_setzen(o, &neu)
        .map_err(|f| fehler("_setzen", f))?;
    let nachher = sys.filter_lesen(o).map_err(|f| fehler("", f))?;
    if eigener_eintrag_da(&nachher, sid) == Some(false) {
        Ok(())
    } else {
        Err(Ende::mit(FILTER, schritt("_zurueck"), 0))
    }
}

/// Takes the own objects of the filter engine (Schritt N1; contract windows-einschluss, Nachtrag "Netzgrenze je
/// AppContainer-SID", point 7), in the order filter, sublayer, provider: every filter of [`System::wfp_filter_austragen`],
/// then the sublayer, then the provider. A missing sublayer or a missing provider is success, also on a repeated run. A
/// filter that stays — a foreign one in the own sublayer — keeps the sublayer standing as well, since the engine never
/// deletes an object that another object still refers to (Microsoft, "Object Management": "An object cannot be deleted
/// until all objects that reference it have first been deleted"); the standing sublayer keeps the provider in turn. The
/// first such remnant ends the run with [`FILTER`].
fn wfp_austragen(sys: &mut impl System) -> Result<(), Ende> {
    let fehler = |schritt: &str, f: Fehler| Ende::mit(FILTER, schritt, code_von(f).1);
    match sys
        .wfp_filter_austragen()
        .map_err(|f| fehler("wfp_filter", f))?
    {
        Entfernt::Ja | Entfernt::Fehlt => {}
        Entfernt::NichtLeer | Entfernt::Fremd => return Err(Ende::mit(FILTER, "wfp_filter", 0)),
    }
    match sys
        .wfp_sublayer_austragen()
        .map_err(|f| fehler("wfp_sublayer", f))?
    {
        Entfernt::Ja | Entfernt::Fehlt => {}
        Entfernt::NichtLeer | Entfernt::Fremd => return Err(Ende::mit(FILTER, "wfp_sublayer", 0)),
    }
    match sys
        .wfp_provider_austragen()
        .map_err(|f| fehler("wfp_provider", f))?
    {
        Entfernt::Ja | Entfernt::Fehlt => {}
        Entfernt::NichtLeer | Entfernt::Fremd => return Err(Ende::mit(FILTER, "wfp_provider", 0)),
    }
    Ok(())
}

/// Combines the end of [`filter_austragen`] (or of the same step under [`zurueckrollen`]) with the end of [`wfp_austragen`]:
/// an error of the six entries takes precedence (it may carry [`OHNE_DIENST`] as a success with a number); only when they
/// went without error does an error of the own provider, sublayer or filters surface.
fn filter_und_wfp(filter: Result<Hinweis, Ende>, wfp: Result<(), Ende>) -> Result<Hinweis, Ende> {
    match filter {
        Err(e) => Err(e),
        Ok(hinweis) => wfp.map(|()| hinweis),
    }
}

fn entfernen(sys: &mut impl System, art: Entfernung) -> Result<Hinweis, Ende> {
    let pd = sys
        .programmdaten()
        .map_err(|f| Ende::aus("programmdaten", f))?;
    if art == Entfernung::Rollback {
        return zurueckrollen(sys, &pd);
    }
    // the entries of the filter engine and the own objects of the engine (provider, sublayer, filters) first, so that no
    // step of the folders keeps them; an error of the folders takes precedence, and the folders go regardless of either
    let filter = filter_austragen(sys);
    let wfp = wfp_austragen(sys);
    let einschluss = sys.einschluss_eintraege(false);
    ordner_entfernen_alle(sys, &pd, art)?;
    einschluss.map_err(|f| Ende::aus("einschluss_entfernen", f))?;
    filter_und_wfp(filter, wfp)
}

/// The folders, the mark and the data of `--entfernen` and `--entfernen --alles`.
fn ordner_entfernen_alle(sys: &mut impl System, pd: &Path, art: Entfernung) -> Result<(), Ende> {
    // without the account of the holder its folder cannot be proven own; it stays (and with it the level); without the account of
    // the service part of the model route only the former lists of `halter\` and `halter.json` are own
    let halter = sys.dienst_sid("wb-halter").ok();
    let modellweg = sys.dienst_sid("wb-modellweg").ok();
    // `--alles` takes the data of the holder only in an own level, checked before anything goes
    let alles = art == Entfernung::Alles && ebene_eigen(sys, pd)?;
    for t in Teil::ENTFERNEN {
        if t == Teil::Halter {
            let Some(h) = halter.as_deref() else {
                continue;
            };
            if alles {
                let eigen = halter_json_eigen(Some(h), modellweg.as_deref());
                sys.datei_entfernen(&halter_json_pfad(pd), &|ist| eine_von(ist, &eigen), None)
                    .map_err(|f| Ende::aus("halter_json_entfernen", f))?;
                halter_daten_weg(sys, pd, h, &HALTER_DATEN, Modus::Entfernen { art })?;
            }
        }
        if t == Teil::Ebene {
            // the stelle as the holder, before the level: its data only with `--alles`, `stelle\` only own and empty; a folder
            // that stays keeps the level
            stelle_weg(sys, pd, alles, Modus::Entfernen { art })?;
            if !ebene_eigen(sys, pd)? {
                continue;
            }
            // a mark left by a run of `--erst` is own as well and would keep the level; with `--alles` so is the mark of a kept
            // level (without it the level stays anyway, and the mark with it)
            sys.ordner_entfernen(&marke_pfad(pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
                .map_err(|f| Ende::aus("marke_entfernen", f))?;
            if alles {
                sys.ordner_entfernen(&behalten_pfad(pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
                    .map_err(|f| Ende::aus("behalten_entfernen", f))?;
            }
        }
        if alles && matches!(t, Teil::Lauf | Teil::Protokoll) {
            personen_weg(sys, pd, t, Modus::Entfernen { art })?;
        }
        ordner_weg(sys, pd, t, (halter.as_deref(), modellweg.as_deref()))?;
    }
    behalten_setzen(sys, pd)?;
    if art == Entfernung::Alles {
        // the switch asked for everything: a level that stands still (not own, data of another owner, redirected) is named
        match sys.ordner_lesen(&Teil::Ebene.pfad(pd)) {
            Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => {}
            _ => return Err(Ende::mit(ORT, "ebene_bleibt", 0)),
        }
    }
    Ok(())
}

/// Removes the folders `namen` of the data of the holder below `halter\` with everything in them, each only when it is a folder of
/// the holder ([`halter_daten_sddl`]) and everything in it belongs to the holder ([`besitzer_ist`]); `halter` is the SID of the
/// holder. A folder of another owner or list, or with an entry of another owner, stays whole; a redirected one ends the run.
/// The delete is final (a rollback of the removal brings nothing back): after the check of the whole tree and before its first
/// entry goes, the event [`LOESCHEN_ID`] names the number of entries, the folder and the mode `modus`, one event per folder. An
/// event that cannot be written ends the run before anything of that folder goes (`halter_<name>_ereignis`); a folder that
/// stays (missing, of another owner) writes no event.
fn halter_daten_weg(
    sys: &mut impl System,
    pd: &Path,
    halter: &str,
    namen: &[&str],
    modus: Modus,
) -> Result<(), Ende> {
    let nummern: Vec<(&str, u32)> = namen.iter().map(|n| (*n, daten_nummer(n))).collect();
    daten_weg(
        sys,
        &Teil::Halter.pfad(pd),
        ("halter", halter),
        &nummern,
        modus,
    )
}

/// The one way to delete the folders of the data of a service (the holder below `halter\`, the stelle below `stelle\`): each
/// folder `name` below `ordner` with everything in it, only when it is a folder of the service (`winsys::eigen_anlegen` with its
/// SID, [`halter_daten_sddl`]) and everything in it belongs to the service ([`besitzer_ist`]). `dienst` is the word of the steps
/// and the SID of the service; each name carries its number in the event [`LOESCHEN_ID`], one event per folder after the check
/// of its whole tree and before its first entry goes. An event that cannot be written ends the run before anything of that folder
/// goes (`<wort>_<name>_ereignis`); a folder that stays (missing, of another owner) writes no event.
fn daten_weg(
    sys: &mut impl System,
    ordner: &Path,
    dienst: (&str, &str),
    namen: &[(&str, u32)],
    modus: Modus,
) -> Result<(), Ende> {
    let (wort, sid) = dienst;
    let wurzel = halter_daten_sddl(sid);
    for (name, nummer) in namen {
        let schritt = format!("{wort}_{name}_entfernen");
        let geprueft = sys
            .baum_pruefen(
                &ordner.join(name),
                &|ist| sddl_gleich(ist, &wurzel),
                &|ist| besitzer_ist(ist, sid),
            )
            .map_err(|f| Ende::aus(schritt.clone(), f))?;
        let Geprueft::Bereit { zahl, baum } = geprueft else {
            continue;
        };
        sys.loeschen_melden(&loeschdaten(modus, *nummer, zahl))
            .map_err(|f| Ende::aus(format!("{wort}_{name}_ereignis"), f))?;
        sys.baum_loeschen(baum).map_err(|f| Ende::aus(schritt, f))?;
    }
    Ok(())
}

/// The folders of the persons below `t` (`lauf\` or `protokoll\`) at `--entfernen --alles` in an own level, before `t` itself
/// goes (`wb laufordner anlegen` makes them; without this a single run folder keeps `lauf\` and the level). Only in a `t` of its
/// own list; each folder only when its name is the SID of a person ([`person_aus_name`]) and its list is exactly the one the
/// package gives it for that SID: `lauf\<SID>\` [`lauf_person_sddl`] with every entry of [`lauf_datei_sddl`] of the same SID,
/// `protokoll\<SID>\` `winsys::protokoll_sddl` with every entry a file of the chain ([`protokoll_datei_eigen`]). The way of
/// [`daten_weg`]: the whole tree checked ([`System::baum_pruefen`]), then the event [`LOESCHEN_ID`] with
/// [`LAUF_PERSON_NUMMER`] or [`PROTOKOLL_PERSON_NUMMER`], then the delete. A folder of another name, list or entry stays whole and
/// keeps `t` and the level (71 `ebene_bleibt` at the end); a redirected one ends the run (`<wort>_person_entfernen`), an event
/// that cannot be written as well, before anything of that folder goes (`<wort>_person_ereignis`). alt: the folders of the
/// persons stay, and with them `t` and the level.
fn personen_weg(sys: &mut impl System, pd: &Path, t: Teil, modus: Modus) -> Result<(), Ende> {
    let ordner = t.pfad(pd);
    let wort = t.wort();
    let schritt = format!("{wort}_person_entfernen");
    match sys.ordner_lesen(&ordner) {
        Ok(ist) if sddl_gleich(&ist, &t.sddl("", "")) => {}
        Ok(_) | Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => return Ok(()),
        Err(f) => return Err(Ende::aus(schritt, f)),
    }
    let namen = sys
        .namen_lesen(&ordner)
        .map_err(|f| Ende::aus(schritt.clone(), f))?;
    for name in namen {
        let Some(person) = person_aus_name(&name) else {
            continue;
        };
        let lauf = t == Teil::Lauf;
        let (wurzel, nummer) = if lauf {
            (lauf_person_sddl(&name), LAUF_PERSON_NUMMER)
        } else {
            (winsys::protokoll_sddl(&person), PROTOKOLL_PERSON_NUMMER)
        };
        let datei = lauf_datei_sddl(&name);
        let geprueft = sys
            .baum_pruefen(
                &ordner.join(&name),
                &|ist| sddl_gleich(ist, &wurzel),
                &|ist| {
                    if lauf {
                        sddl_gleich(ist, &datei)
                    } else {
                        protokoll_datei_eigen(ist, &name)
                    }
                },
            )
            .map_err(|f| Ende::aus(schritt.clone(), f))?;
        let Geprueft::Bereit { zahl, baum } = geprueft else {
            continue;
        };
        sys.loeschen_melden(&loeschdaten(modus, nummer, zahl))
            .map_err(|f| Ende::aus(format!("{wort}_person_ereignis"), f))?;
        sys.baum_loeschen(baum)
            .map_err(|f| Ende::aus(schritt.clone(), f))?;
    }
    Ok(())
}

/// The part of the stelle in a removal (contract stelle, 16.5; decision of the contract holder, 05.12.2026), on the pattern of the
/// holder. Without the account of the stelle nothing of it can be proven own, and everything stays.
/// - `daten` (`--entfernen --alles` in an own level, and the rollback of a first installation): first `stelle.json` and the
///   settings, each only with the list of [`stelle_datei_sddl`]; at the rollback only while they are still the start form and
///   the default form, and a file of another content keeps `stelle\` whole (`false`). Then the three folders of
///   [`STELLE_DATEN`] with everything in them over [`daten_weg`]; at the rollback only in an own `stelle\`.
/// - Then `stelle\` itself, only own and empty; `true` when it is gone or was missing.
fn stelle_weg(sys: &mut impl System, pd: &Path, daten: bool, modus: Modus) -> Result<bool, Ende> {
    let Some(stelle) = sys.dienst_sid("wb-stelle").ok() else {
        return ordner_weg_mit(sys, &stelle_pfad(pd), "stelle", None);
    };
    let soll = stelle_sddl(&stelle);
    if daten {
        let nur_vorgabe = matches!(
            modus,
            Modus::Entfernen {
                art: Entfernung::Rollback
            }
        );
        let liste = stelle_datei_sddl(&stelle);
        let json = stelle_json(pd);
        for (pfad, inhalt, wort) in [
            (stelle_json_pfad(pd), json.as_bytes(), "stelle_json"),
            (
                stelle_einstellungen_pfad(pd),
                STELLE_EINSTELLUNGEN.as_bytes(),
                "stelle_einstellungen",
            ),
        ] {
            let weg = sys
                .datei_entfernen(
                    &pfad,
                    &|ist| sddl_gleich(ist, &liste),
                    nur_vorgabe.then_some(inhalt),
                )
                .map_err(|f| Ende::aus(format!("{wort}_entfernen"), f))?;
            if nur_vorgabe && !matches!(weg, Entfernt::Ja | Entfernt::Fehlt) {
                return Ok(false);
            }
        }
        let eigen = !nur_vorgabe
            || match sys.ordner_lesen(&stelle_pfad(pd)) {
                Ok(ist) => sddl_gleich(&ist, &soll),
                Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => false,
                Err(f) => return Err(Ende::aus("stelle_entfernen", f)),
            };
        if eigen {
            daten_weg(
                sys,
                &stelle_pfad(pd),
                ("stelle", &stelle),
                &STELLE_DATEN,
                modus,
            )?;
        }
    }
    ordner_weg_mit(sys, &stelle_pfad(pd), "stelle", Some(&soll))
}

/// Removes the folder `pfad` when its list is `soll` and it is empty; without `soll` the folder is never own and stays. `true`
/// when it is gone or was missing.
fn ordner_weg_mit(
    sys: &mut impl System,
    pfad: &Path,
    wort: &str,
    soll: Option<&str>,
) -> Result<bool, Ende> {
    let weg = sys
        .ordner_entfernen(pfad, &|ist| soll.is_some_and(|s| sddl_gleich(ist, s)))
        .map_err(|f| Ende::aus(format!("{wort}_entfernen"), f))?;
    Ok(matches!(weg, Entfernt::Ja | Entfernt::Fehlt))
}

/// The mark of a kept level [`BEHALTEN`] at the end of `--entfernen` and `--entfernen --alles` (decision of the orchestrator,
/// 18.12.2026): only in an own level that still stands ([`ebene_eigen`] and the list [`EBENE_SDDL`]; a missing or foreign level
/// gets nothing). The mark is made with [`MARKE_SDDL`] at its creation and read back (70 `behalten_liste`); an existing one of
/// that list stays, one of another list is 71 `behalten_liste`. alt: no mark.
fn behalten_setzen(sys: &mut impl System, pd: &Path) -> Result<(), Ende> {
    if !ebene_eigen(sys, pd)? {
        return Ok(());
    }
    match sys.ordner_lesen(&Teil::Ebene.pfad(pd)) {
        Ok(ist) if sddl_gleich(&ist, EBENE_SDDL) => {}
        Ok(_) | Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => return Ok(()),
        Err(f) => return Err(Ende::aus("behalten", f)),
    }
    let pfad = behalten_pfad(pd);
    let neu = match sys.ordner_anlegen(&pfad, MARKE_SDDL) {
        Ok(()) => true,
        Err(Fehler::Besteht) => false,
        Err(f) => return Err(Ende::aus("behalten_anlegen", f)),
    };
    let ist = sys
        .ordner_lesen(&pfad)
        .map_err(|f| Ende::aus("behalten", f))?;
    if !sddl_gleich(&ist, MARKE_SDDL) {
        let code = if neu { SYSTEMAUFRUF } else { ORT };
        return Err(Ende::mit(code, "behalten_liste", 0));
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

/// Removes the folder `t` when it is own and empty; `halter` and `modellweg` are the SIDs of the holder and of the service part
/// of the model route (`halter\` is never own without the first, and only of the former list without the second,
/// [`halter_ordner_eigen`]).
fn ordner_weg(
    sys: &mut impl System,
    pd: &Path,
    t: Teil,
    (halter, modellweg): (Option<&str>, Option<&str>),
) -> Result<Entfernt, Ende> {
    let eigen = if t == Teil::Halter {
        halter_ordner_eigen(halter, modellweg)
    } else {
        vec![t.sddl("", "")]
    };
    sys.ordner_entfernen(&t.pfad(pd), &|ist| eine_von(ist, &eigen))
        .map_err(|f| Ende::aus(format!("{}_entfernen", t.wort()), f))
}

/// `--entfernen --rollback`, the rollback action of `--einrichten --erst` (package contract, part B4, OPEN 42). It takes only
/// what a run of `--erst` made that has not gone through, and it reads only what is on the disk:
/// - The level must be own (checked as in step 3.7); otherwise nothing goes. A level that `--erst` found (73) is never own
///   to this run: either it carries no own mark, or it is an installation that went through (its mark is gone).
/// - Without the own mark [`MARKE`] (also the rollback action of `--einrichten` at an update or a repair) first every place of the
///   readers with its own mark goes back to the former list ([`leser_zuruecksetzen`]); then only an own empty level goes (a run
///   that ended between the level and its mark). alt: "only an own empty level goes".
/// - With the mark the level and all in it come from that run, since only administrators and `SYSTEM` write in it. First
///   `halter.json`, only in the start form with its list; a file of another list or content keeps everything. Then, in an own
///   `halter\`, `geheim\` and `protokoll\` with everything in them (the holder made them at its start; a folder or an entry of
///   another owner keeps that folder whole). Then `admin\`, `protokoll\`, `lauf\` and `halter\`, each only own and empty; the mark
///   and the level go only when all four are gone. Before all that the entries of the filter engine go, and the own provider,
///   sublayer and filters with them: the run of `--erst` set them, and no installation that went through holds them yet
///   (without the mark they stay).
fn zurueckrollen(sys: &mut impl System, pd: &Path) -> Result<Hinweis, Ende> {
    if !ebene_eigen(sys, pd)? {
        return Ok(None);
    }
    let marke = match sys.ordner_lesen(&marke_pfad(pd)) {
        Ok(ist) => sddl_gleich(&ist, MARKE_SDDL),
        Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => false,
        Err(f) => return Err(Ende::aus("rollback_marke", f)),
    };
    if !marke {
        // an update or a repair: a raise of the readers with its own mark goes back to the former list (decision of the owner of
        // the contract modellweg, 08.12.2026); then only an own empty level goes
        let gesenkt = leser_zuruecksetzen(sys, pd);
        ordner_weg(sys, pd, Teil::Ebene, (None, None))?;
        return gesenkt;
    }
    // the run of `--erst` set the entries of the filter engine, its own objects and the entries of the capability; no
    // installation that went through holds them yet
    let filter = filter_austragen(sys);
    let wfp = wfp_austragen(sys);
    let einschluss = sys.einschluss_eintraege(false);
    if rollback_mit_marke(sys, pd)? {
        ordner_weg(sys, pd, Teil::Ebene, (None, None))?;
    }
    einschluss.map_err(|f| Ende::aus("einschluss_entfernen", f))?;
    filter_und_wfp(filter, wfp)
}

/// The part of the rollback under the own mark, without the entries of the filter engine: `true` when the level may go.
fn rollback_mit_marke(sys: &mut impl System, pd: &Path) -> Result<bool, Ende> {
    // without the account of the holder neither `halter.json` nor `halter\` can be proven own: both stay, and so the level
    let halter = sys.dienst_sid("wb-halter").ok();
    let modellweg = sys.dienst_sid("wb-modellweg").ok();
    let eigen = halter_json_eigen(halter.as_deref(), modellweg.as_deref());
    let json = sys
        .datei_entfernen(
            &halter_json_pfad(pd),
            &|ist| eine_von(ist, &eigen),
            Some(HALTER_JSON.as_bytes()),
        )
        .map_err(|f| Ende::aus("halter_json_entfernen", f))?;
    if !matches!(json, Entfernt::Ja | Entfernt::Fehlt) {
        return Ok(false);
    }
    // the holder ran (its start makes the store and the chain): both go, but only in an own `halter\` (holder contract, W8)
    if let Some(h) = halter.as_deref() {
        let halter_eigen = match sys.ordner_lesen(&Teil::Halter.pfad(pd)) {
            Ok(ist) => eine_von(&ist, &halter_ordner_eigen(Some(h), modellweg.as_deref())),
            Err(Fehler::Fehlt | Fehler::Os(DATEI_FEHLT | WEG_FEHLT)) => false,
            Err(f) => return Err(Ende::aus("halter_entfernen", f)),
        };
        if halter_eigen {
            halter_daten_weg(
                sys,
                pd,
                h,
                &HALTER_DATEN_ROLLBACK,
                Modus::Entfernen {
                    art: Entfernung::Rollback,
                },
            )?;
        }
    }
    let mut alle = true;
    for t in [Teil::Admin, Teil::Protokoll, Teil::Lauf, Teil::Halter] {
        // without the SID of the holder the list of `halter\` names no reader, so the folder is never own and stays
        let weg = ordner_weg(sys, pd, t, (halter.as_deref(), modellweg.as_deref()))?;
        alle &= matches!(weg, Entfernt::Ja | Entfernt::Fehlt);
    }
    // the stelle ran in its start form and made its own folders: they go as those of the holder, then `stelle\` when empty
    alle &= stelle_weg(
        sys,
        pd,
        true,
        Modus::Entfernen {
            art: Entfernung::Rollback,
        },
    )?;
    if !alle {
        return Ok(false);
    }
    sys.ordner_entfernen(&marke_pfad(pd), &|ist| sddl_gleich(ist, MARKE_SDDL))
        .map_err(|f| Ende::aus("marke_entfernen", f))?;
    Ok(true)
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
    dacl_ohne(dacl, sid, Some(&format!("(A;;0x{maske_soll:x};;;{sid})")))
}

/// Whether the DACL `dacl` (SDDL `D:…`) holds an entry for `sid` that is not inherited, of any type, mask or flag. `None` when
/// the text cannot be read.
#[must_use]
pub fn eigener_eintrag_da(dacl: &str, sid: &str) -> Option<bool> {
    let b = sddl_lesen(dacl)?;
    Some(
        b.eintraege
            .iter()
            .any(|e| !e.geerbt() && e.sid.eq_ignore_ascii_case(sid)),
    )
}

/// The DACL `dacl` (SDDL `D:…`) without any entry for `sid` that is not inherited (the removal of `--entfernen`). The flags of
/// the list, the inherited entries of `sid` and every entry of another SID stay as they stand, in their order. `None` when the
/// text cannot be read or has no DACL.
#[must_use]
pub fn eintrag_entfernen(dacl: &str, sid: &str) -> Option<String> {
    dacl_ohne(dacl, sid, None)
}

/// The DACL `dacl` without the entries of `sid` that are not inherited, with `neu` after the last entry that is not inherited.
fn dacl_ohne(dacl: &str, sid: &str, neu: Option<&str>) -> Option<String> {
    let b = sddl_lesen(dacl)?;
    let schalter = b.schalter?;
    let mut aus = String::from("D:");
    for s in ["P", "AI", "AR", "NO_ACCESS_CONTROL"] {
        if schalter.iter().any(|x| x == s) {
            aus.push_str(s);
        }
    }
    let mut neu = neu;
    for e in &b.eintraege {
        if e.geerbt()
            && let Some(n) = neu.take()
        {
            aus.push_str(n);
        }
        if !e.geerbt() && e.sid.eq_ignore_ascii_case(sid) {
            continue;
        }
        aus.push('(');
        aus.push_str(&e.roh);
        aus.push(')');
    }
    if let Some(n) = neu {
        aus.push_str(n);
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

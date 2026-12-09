//! The program `wb` of the Windows package (contract `rust/spec/paket`, section "Das Programm wb unter Windows"): the call, its
//! fixed codes and its subcommands.
//!
//! - `wb --version`: the version of the program.
//! - `wb pruefen`: the check command of Windows with its six checks ([`pruefen`]).
//! - `wb lizenzen`: the bill of materials from `lizenzen\sbom.cdx.json` of the product folder ([`lizenzen`]).
//! - `wb stelle einrichten`: hands over to the program of the decision point; that program is not built for Windows yet.
//! - `wb laufordner anlegen <konto>`: the folder `%ProgramData%\agent-workbench\lauf\<SID>\` of one person and, next to it, the
//!   folder `%ProgramData%\agent-workbench\protokoll\<SID>\` of the log of the core service, for the administrators
//!   ([`laufordner`]).
//!
//! The decisions are pure and stand here; what reads or changes the machine goes through the trait [`System`]. Its real form
//! [`Echt`] uses `winsys` only. Every building block that is still missing ends the call with a fixed code (fail closed), never
//! with a weaker form of the step.

pub mod laufordner;
pub mod lizenzen;
pub mod pruefen;

use crate::bewerte::{AUFRUF, Ergebnis, Strom};
use winsys::Sid;

/// The building blocks that the program needs and that are not there. Each one ends its call with [`Ende::Baustein`] and exit
/// code 69.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baustein {
    /// The program of the decision point under Windows.
    Stelle,
}

impl Baustein {
    /// The fixed name of the building block in the line `wb.baustein_fehlt`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Baustein::Stelle => "stelle",
        }
    }
}

/// How a call ends when it does not succeed: one fixed line on stderr and a fixed exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ende {
    /// A call the program does not know (exit 64).
    Aufruf,
    /// The process does not run elevated (exit 77).
    NichtErhoeht,
    /// The account is not known on this machine (exit 67).
    KontoUnbekannt,
    /// The SID is not one of an account of a person (exit 65).
    KeinePerson,
    /// The system cannot say whether a SID in text form is one of a person, such as for a domain that cannot be reached (exit
    /// 69).
    KontoNichtPruefbar,
    /// A folder of the package above the run folder (`%ProgramData%\agent-workbench` or its `lauf`) is missing; the MSI makes
    /// them, `wb` never does (exit 69).
    PaketordnerFehlt,
    /// The level `%ProgramData%\agent-workbench` is a reparse point or redirected, has another owner than the administrators or
    /// `SYSTEM`, or a list that gives another account a right to delete or to change list or owner (`winsys::eltern_oeffnen`
    /// refuses it; decision of the orchestrator, 01.12.2026); nothing is made (exit 69).
    PaketordnerUnsicher,
    /// The place of the package is not known: `%ProgramData%` cannot be read from the system or has no form of the contract, or the
    /// level or a folder below it lies on another volume than the folder of Windows (`winsys::Fehler::Volume`); nothing is made
    /// (exit 69; decision of the orchestrator, 02.12.2026).
    OrtFremd,
    /// The folder of the person exists already (exit 73). With the log folder: both folders exist already.
    Besteht,
    /// The log folder `%ProgramData%\agent-workbench\protokoll\<SID>` of the person cannot be made as the contract says: its
    /// parent `protokoll\` is missing, or the list read back after the creation is not the list of the contract; nothing is written
    /// over (exit 69; decision of the orchestrator, 05.12.2026).
    Protokollordner,
    /// A building block is missing (exit 69).
    Baustein(Baustein),
    /// A call of the system failed (exit 70).
    System,
    /// The bill of materials is missing or cannot be read (exit 66).
    StuecklisteFehlt,
    /// The bill of materials breaks its form (exit 65).
    StuecklisteForm,
}

impl Ende {
    /// The exit code.
    #[must_use]
    pub fn rc(self) -> u8 {
        match self {
            Ende::Aufruf => 64,
            Ende::NichtErhoeht => 77,
            Ende::KontoUnbekannt => 67,
            Ende::KeinePerson | Ende::StuecklisteForm => 65,
            Ende::Besteht => 73,
            Ende::Baustein(_)
            | Ende::KontoNichtPruefbar
            | Ende::PaketordnerFehlt
            | Ende::PaketordnerUnsicher
            | Ende::Protokollordner
            | Ende::OrtFremd => 69,
            Ende::System => 70,
            Ende::StuecklisteFehlt => 66,
        }
    }

    /// The fixed line (ASCII, no path, no SID, no name).
    #[must_use]
    pub fn zeile(self) -> String {
        match self {
            Ende::Aufruf => "wb.aufruf: Das Programm kennt diesen Aufruf nicht.".to_owned(),
            Ende::NichtErhoeht => {
                "wb.nicht_erhoeht: Der Befehl verlangt die Rechte eines Administrators.".to_owned()
            }
            Ende::KontoUnbekannt => {
                "wb.konto_unbekannt: Das Konto ist auf diesem Rechner nicht bekannt.".to_owned()
            }
            Ende::KeinePerson => {
                "wb.keine_person: Die SID ist nicht die eines Kontos einer Person.".to_owned()
            }
            Ende::KontoNichtPruefbar => {
                "wb.konto_nicht_pruefbar: Das System kann das Konto der SID nicht pruefen.".to_owned()
            }
            Ende::PaketordnerFehlt => {
                "wb.paketordner_fehlt: Der Ordner des Pakets fehlt; MSI reparieren oder neu installieren."
                    .to_owned()
            }
            Ende::PaketordnerUnsicher => {
                "wb.paketordner_unsicher: Der Ordner des Pakets ist umgelenkt oder nicht in der Hand der Administratoren; MSI reparieren oder neu installieren."
                    .to_owned()
            }
            Ende::OrtFremd => {
                "wb.ort_fremd: Der Ort des Pakets ist nicht bestimmbar oder liegt nicht auf dem Laufwerk von Windows."
                    .to_owned()
            }
            Ende::Besteht => {
                "wb.laufordner_besteht: Der Laufordner der Person besteht schon.".to_owned()
            }
            Ende::Protokollordner => {
                "wb.protokollordner: Der Protokollordner der Person fehlt im Paket oder seine Liste weicht ab; nichts ist ueberschrieben."
                    .to_owned()
            }
            Ende::Baustein(b) => format!(
                "wb.baustein_fehlt: Ein Baustein fehlt unter Windows noch ({}).",
                b.name()
            ),
            Ende::System => "wb.system: Ein Aufruf des Systems scheiterte.".to_owned(),
            Ende::StuecklisteFehlt => {
                "wb.stueckliste_fehlt: Die Stueckliste des Pakets fehlt oder ist nicht lesbar."
                    .to_owned()
            }
            Ende::StuecklisteForm => {
                "wb.stueckliste_form: Die Stueckliste des Pakets hat eine falsche Form.".to_owned()
            }
        }
    }

    /// The result of this end: the line on stderr with the exit code.
    #[must_use]
    pub fn ergebnis(self) -> Ergebnis {
        Ergebnis {
            rc: self.rc(),
            strom: Strom::Stderr,
            zeilen: vec![self.zeile()],
        }
    }
}

/// The line of `wb laufordner anlegen` on success.
pub const ANGELEGT: &str = "wb.laufordner_angelegt: Der Laufordner der Person ist angelegt.";

/// What the program reads from or changes on the machine. [`Echt`] is the real form; the tests use their own.
pub trait System {
    /// Whether the process runs with the rights of an administrator (elevated token).
    ///
    /// # Errors
    /// [`Ende::System`] when the check fails.
    fn erhoeht(&self) -> Result<bool, Ende>;
    /// The SID of the account `konto`, only when the system names it a user.
    ///
    /// # Errors
    /// [`Ende::KontoUnbekannt`] for an unknown account, [`Ende::KeinePerson`] for an account that is no user, [`Ende::System`]
    /// otherwise.
    fn konto_person(&self, konto: &str) -> Result<Sid, Ende>;
    /// Whether the system names the SID `sid` a user.
    ///
    /// # Errors
    /// [`Ende::KeinePerson`] for a SID that is no user, [`Ende::KontoNichtPruefbar`] when the lookup fails, [`Ende::System`]
    /// otherwise.
    fn sid_person(&self, sid: &Sid) -> Result<(), Ende>;
    /// The folder `%ProgramData%` as the system names it (`winsys::programmdaten`, never from the environment).
    ///
    /// # Errors
    /// The ends of [`ort_fehler`].
    fn programmdaten(&self) -> Result<String, Ende>;
    /// Checks the level `pfad` (`%ProgramData%\agent-workbench`) with `winsys::eltern_oeffnen`: no reparse point, not redirected,
    /// owner the administrators or `SYSTEM`, a list without a right of another account to delete or to change list or owner.
    /// Nothing of it stays open after the return.
    ///
    /// # Errors
    /// The ends of [`ebene_fehler`].
    fn ebene_pruefen(&self, pfad: &str) -> Result<(), Ende>;
    /// Makes the folder `pfad` of the person `person`: owner the administrators, a protected list, the person only reads. Its
    /// parent must exist; it is never made here. Nothing of the new folder stays open after the return.
    ///
    /// # Errors
    /// The ends of [`anlegen_fehler`].
    fn laufordner_anlegen(&self, pfad: &str, person: &Sid) -> Result<(), Ende>;
    /// Makes the log folder `pfad` of the person `person` (`%ProgramData%\agent-workbench\protokoll\<SID>`) with `winsys`, which
    /// alone builds and checks its list (package contract, step 5b); `wb` has no list and no SDDL text of its own. Its parent must
    /// exist; it is never made here. A folder that exists already is checked, never written over: [`Ende::Besteht`] when its list
    /// is the one of the contract, [`Ende::Protokollordner`] otherwise. Nothing of the folder stays open after the return.
    ///
    /// # Errors
    /// The ends of [`protokoll_fehler`].
    fn protokollordner_anlegen(&self, pfad: &str, person: &Sid) -> Result<(), Ende>;
    /// The bytes of `lizenzen\sbom.cdx.json` of the product folder.
    ///
    /// # Errors
    /// [`Ende::StuecklisteFehlt`].
    fn stueckliste_lesen(&self) -> Result<Vec<u8>, Ende>;
    /// The state of the machine for `wb pruefen`.
    fn pruef_lage(&self) -> pruefen::WinLage;
}

/// The version that `wb --version` prints.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs the call `argumente` (without the program name) against `system`.
#[must_use]
pub fn ausfuehren(argumente: &[String], system: &impl System) -> Ergebnis {
    let a: Vec<&str> = argumente.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["--version"] => Ergebnis {
            rc: 0,
            strom: Strom::Stdout,
            zeilen: vec![format!("wb {VERSION}")],
        },
        ["pruefen"] => pruefen::bewerte(&system.pruef_lage()),
        ["pruefen", ..] => Ergebnis {
            rc: 64,
            strom: Strom::Stderr,
            zeilen: vec![AUFRUF.to_owned()],
        },
        ["lizenzen"] => match system
            .stueckliste_lesen()
            .and_then(|b| lizenzen::zeilen(&b))
        {
            Ok(zeilen) => Ergebnis {
                rc: 0,
                strom: Strom::Stdout,
                zeilen,
            },
            Err(e) => e.ergebnis(),
        },
        ["stelle", "einrichten"] => Ende::Baustein(Baustein::Stelle).ergebnis(),
        ["laufordner", "anlegen", konto] => match laufordner::anlegen(konto, system) {
            Ok(()) => Ergebnis {
                rc: 0,
                strom: Strom::Stdout,
                zeilen: vec![ANGELEGT.to_owned()],
            },
            Err(e) => e.ergebnis(),
        },
        _ => Ende::Aufruf.ergebnis(),
    }
}

/// The real machine, through `winsys` only. Outside Windows every call of `winsys` fails (fail closed).
#[derive(Debug, Clone, Copy, Default)]
pub struct Echt;

/// `ERROR_NONE_MAPPED`: `LookupAccountNameW` knows no account of that name.
const KEIN_KONTO: i32 = 1332;

/// The largest bill of materials that is read (4 MiB); a larger file counts as one that cannot be read.
const STUECKLISTE_MAX: u64 = 4 << 20;

/// The end of an error of `winsys::konto_person`. The name has [`laufordner::konto_form`] before the call, so
/// `winsys::Fehler::Form` stands for an account that is no user.
#[must_use]
pub fn konto_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Os(KEIN_KONTO) => Ende::KontoUnbekannt,
        winsys::Fehler::Form => Ende::KeinePerson,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::sid_person`. Every error of the lookup itself (`winsys::Fehler::Os`, also 1332 for a SID the
/// system cannot resolve, which a domain out of reach gives as well) leaves open whether the SID is a person, so nothing is made.
#[must_use]
pub fn sid_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Form => Ende::KeinePerson,
        winsys::Fehler::Os(_) => Ende::KontoNichtPruefbar,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::verwaltet_anlegen_mit_leser` for the run folder (step 5 of `wb laufordner anlegen`).
/// `winsys::Fehler::Fehlt` comes from the check of the parent `lauf\` (`winsys::eltern_oeffnen`): a folder of the package above the
/// run folder is missing, and `wb` does not make it. A redirection, another owner or an open list of `lauf\` is
/// [`Ende::PaketordnerUnsicher`] (decision of the orchestrator, 02.12.2026; alt: [`Ende::System`]); another volume than the folder
/// of Windows is [`Ende::OrtFremd`]. Every other error is [`Ende::System`].
#[must_use]
pub fn anlegen_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Besteht => Ende::Besteht,
        winsys::Fehler::Fehlt => Ende::PaketordnerFehlt,
        winsys::Fehler::Umgelenkt | winsys::Fehler::Fremd | winsys::Fehler::Offen => {
            Ende::PaketordnerUnsicher
        }
        winsys::Fehler::Volume => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of the creation of the log folder (step 5b of `wb laufordner anlegen`). The parent `protokoll\` is checked
/// as `lauf\` is: missing is [`Ende::Protokollordner`] (the MSI of an older package made no such folder), a redirection, another
/// owner or an open list is [`Ende::PaketordnerUnsicher`], another volume is [`Ende::OrtFremd`]; a list read back that is not the one
/// of the contract is [`Ende::Protokollordner`], and the new folder is removed again by the call of `winsys`. Every other error is
/// [`Ende::System`].
#[must_use]
pub fn protokoll_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Besteht => Ende::Besteht,
        winsys::Fehler::Fehlt | winsys::Fehler::Zurueckgelesen => Ende::Protokollordner,
        winsys::Fehler::Umgelenkt | winsys::Fehler::Fremd | winsys::Fehler::Offen => {
            Ende::PaketordnerUnsicher
        }
        winsys::Fehler::Volume => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::protokoll_oeffnen`, the check of a log folder that exists already (`winsys::protokoll_anlegen`
/// ended with [`winsys::Fehler::Besteht`]). The folder is judged by its list alone: another owner, another list, a folder that
/// vanished meanwhile, or a list that is not the one of the contract is [`Ende::Protokollordner`]; a redirection is
/// [`Ende::PaketordnerUnsicher`], another volume is [`Ende::OrtFremd`]; every other error is [`Ende::System`]. Nothing is written
/// over: the folder stays as it is.
#[must_use]
pub fn protokoll_oeffnen_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fremd | winsys::Fehler::Offen | winsys::Fehler::Fehlt => {
            Ende::Protokollordner
        }
        winsys::Fehler::Umgelenkt => Ende::PaketordnerUnsicher,
        winsys::Fehler::Volume => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::eltern_oeffnen` for the level `%ProgramData%\agent-workbench`: a missing level is
/// [`Ende::PaketordnerFehlt`]; a reparse point, a redirection, an entry that is no folder, another owner and an open list are
/// [`Ende::PaketordnerUnsicher`]; a level on another volume than the folder of Windows is [`Ende::OrtFremd`]; every other error is
/// [`Ende::System`].
#[must_use]
pub fn ebene_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fehlt => Ende::PaketordnerFehlt,
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen => Ende::PaketordnerUnsicher,
        winsys::Fehler::Volume => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::programmdaten`: outside Windows [`Ende::System`]; every other error (the value cannot be read,
/// has another form, the folder of Windows has no drive) is [`Ende::OrtFremd`] (decision of the orchestrator, 02.12.2026; alt:
/// [`Ende::System`]).
#[must_use]
pub fn ort_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::System => Ende::System,
        _ => Ende::OrtFremd,
    }
}

impl System for Echt {
    fn erhoeht(&self) -> Result<bool, Ende> {
        winsys::erhoeht().map_err(|_| Ende::System)
    }

    fn konto_person(&self, konto: &str) -> Result<Sid, Ende> {
        winsys::konto_person(konto).map_err(konto_fehler)
    }

    fn sid_person(&self, sid: &Sid) -> Result<(), Ende> {
        winsys::sid_person(sid).map_err(sid_fehler)
    }

    fn programmdaten(&self) -> Result<String, Ende> {
        winsys::programmdaten()
            .map_err(ort_fehler)?
            .to_str()
            .map(str::to_owned)
            .ok_or(Ende::OrtFremd)
    }

    fn ebene_pruefen(&self, pfad: &str) -> Result<(), Ende> {
        winsys::eltern_oeffnen(std::path::Path::new(pfad))
            .map(drop)
            .map_err(ebene_fehler)
    }

    fn laufordner_anlegen(&self, pfad: &str, person: &Sid) -> Result<(), Ende> {
        let griff = winsys::verwaltet_anlegen_mit_leser(
            std::path::Path::new(pfad),
            winsys::Art::Ordner,
            person,
        )
        .map_err(anlegen_fehler)?;
        // The handle of the new folder is closed before the end of the call.
        drop(griff);
        Ok(())
    }

    fn protokollordner_anlegen(&self, pfad: &str, person: &Sid) -> Result<(), Ende> {
        let pfad = std::path::Path::new(pfad);
        match winsys::protokoll_anlegen(pfad, person) {
            // The handle of the new folder is closed before the end of the call.
            Ok(griff) => {
                drop(griff);
                Ok(())
            }
            // The folder exists: it is opened and its owner and list are checked, never written over. A folder with exactly the
            // list of the contract is `Besteht`, any other one is `Protokollordner`.
            Err(winsys::Fehler::Besteht) => {
                winsys::protokoll_oeffnen(pfad, person).map_err(protokoll_oeffnen_fehler)?;
                Err(Ende::Besteht)
            }
            Err(f) => Err(protokoll_fehler(f)),
        }
    }

    fn stueckliste_lesen(&self) -> Result<Vec<u8>, Ende> {
        use std::io::Read;
        // bin\wb.exe -> the product folder -> lizenzen\sbom.cdx.json
        let datei = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent()?.parent().map(std::path::Path::to_path_buf))
            .map(|p| p.join("lizenzen").join("sbom.cdx.json"))
            .ok_or(Ende::StuecklisteFehlt)?;
        let f = std::fs::File::open(datei).map_err(|_| Ende::StuecklisteFehlt)?;
        let mut bytes = Vec::new();
        f.take(STUECKLISTE_MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Ende::StuecklisteFehlt)?;
        if bytes.len() as u64 > STUECKLISTE_MAX {
            return Err(Ende::StuecklisteFehlt);
        }
        Ok(bytes)
    }

    fn pruef_lage(&self) -> pruefen::WinLage {
        // Only the check `laufzeit` is collected: the load check of the C runtime of this process, the function of the platform
        // service (decision of the orchestrator, 03.12.2026). No collection exists yet for the other five: the services need the
        // frame of the service (H-W2), the filters, the settings, the vault and the package state their own readers. They are
        // therefore `nicht_pruefbar` (red, never quietly green). The state `unkonfiguriert` of the holder has no reader either:
        // `halter.json` is not readable for a person (holder contract 2.2a), and a running service without its pipe needs the
        // frame of the service.
        pruefen::gesammelt(&plattform::sys::laufzeit_pruefen())
    }
}

#[cfg(test)]
pub(crate) mod probe {
    //! A machine for the tests of the modules of `wb`.
    use super::{Ende, System, pruefen};
    use std::cell::RefCell;
    use winsys::Sid;

    /// A machine for the tests: every answer is set by the test, every creation is written down.
    pub(crate) struct Probe {
        pub(crate) erhoeht: Result<bool, Ende>,
        pub(crate) konto: Result<Sid, Ende>,
        pub(crate) sid: Result<(), Ende>,
        pub(crate) programmdaten: Result<String, Ende>,
        pub(crate) ebene: Result<(), Ende>,
        /// The levels checked through `ebene_pruefen`.
        pub(crate) ebene_gefragt: RefCell<Vec<String>>,
        pub(crate) anlegen: Result<(), Ende>,
        /// The answer of the creation of the log folder.
        pub(crate) protokoll: Result<(), Ende>,
        /// The log folders made through `protokollordner_anlegen` (path, SID in text form), in order, with the run folders in
        /// `ablauf`.
        pub(crate) protokoll_angelegt: RefCell<Vec<(String, String)>>,
        /// Every creation, in the order of the calls: `lauf` or `protokoll` with the path.
        pub(crate) ablauf: RefCell<Vec<String>>,
        pub(crate) stueckliste: Result<Vec<u8>, Ende>,
        pub(crate) angelegt: RefCell<Vec<(String, String)>>,
        /// The names looked up through `konto_person`.
        pub(crate) gefragt: RefCell<Vec<String>>,
        /// The SIDs looked up through `sid_person`, in text form.
        pub(crate) sid_gefragt: RefCell<Vec<String>>,
    }

    impl Probe {
        pub(crate) fn gut() -> Self {
            Probe {
                erhoeht: Ok(true),
                konto: Ok(Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid")),
                sid: Ok(()),
                programmdaten: Ok("C:\\ProgramData".to_owned()),
                ebene: Ok(()),
                ebene_gefragt: RefCell::new(Vec::new()),
                anlegen: Ok(()),
                protokoll: Ok(()),
                protokoll_angelegt: RefCell::new(Vec::new()),
                ablauf: RefCell::new(Vec::new()),
                stueckliste: Err(Ende::StuecklisteFehlt),
                angelegt: RefCell::new(Vec::new()),
                gefragt: RefCell::new(Vec::new()),
                sid_gefragt: RefCell::new(Vec::new()),
            }
        }
    }

    impl System for Probe {
        fn erhoeht(&self) -> Result<bool, Ende> {
            self.erhoeht
        }
        fn konto_person(&self, konto: &str) -> Result<Sid, Ende> {
            self.gefragt.borrow_mut().push(konto.to_owned());
            self.konto.clone()
        }
        fn sid_person(&self, sid: &Sid) -> Result<(), Ende> {
            self.sid_gefragt.borrow_mut().push(sid.text());
            self.sid
        }
        fn programmdaten(&self) -> Result<String, Ende> {
            self.programmdaten.clone()
        }
        fn ebene_pruefen(&self, pfad: &str) -> Result<(), Ende> {
            self.ebene_gefragt.borrow_mut().push(pfad.to_owned());
            self.ebene
        }
        fn laufordner_anlegen(&self, pfad: &str, person: &Sid) -> Result<(), Ende> {
            self.angelegt
                .borrow_mut()
                .push((pfad.to_owned(), person.text()));
            self.ablauf.borrow_mut().push(format!("lauf {pfad}"));
            self.anlegen
        }
        fn protokollordner_anlegen(&self, pfad: &str, person: &Sid) -> Result<(), Ende> {
            self.protokoll_angelegt
                .borrow_mut()
                .push((pfad.to_owned(), person.text()));
            self.ablauf.borrow_mut().push(format!("protokoll {pfad}"));
            self.protokoll
        }
        fn stueckliste_lesen(&self) -> Result<Vec<u8>, Ende> {
            self.stueckliste.clone()
        }
        fn pruef_lage(&self) -> pruefen::WinLage {
            pruefen::WinLage::nicht_pruefbar()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::probe::Probe;
    use super::*;

    fn rufe(a: &[&str], s: &Probe) -> Ergebnis {
        let a: Vec<String> = a.iter().map(|x| (*x).to_owned()).collect();
        ausfuehren(&a, s)
    }

    #[test]
    fn version_prints_one_line_with_the_version() {
        let e = rufe(&["--version"], &Probe::gut());
        assert_eq!(e.rc, 0);
        assert_eq!(e.strom, Strom::Stdout);
        assert_eq!(e.zeilen, vec![format!("wb {VERSION}")]);
    }

    #[test]
    fn unknown_calls_end_with_64() {
        for a in [
            &[][..],
            &["--version", "x"],
            &["Pruefen"],
            &["stelle"],
            &["stelle", "einrichten", "x"],
            &["laufordner"],
            &["laufordner", "anlegen"],
            &["laufordner", "anlegen", "a", "b"],
            &["laufordner", "loeschen", "a"],
            &["lizenzen", "x"],
            &["-h"],
        ] {
            let e = rufe(a, &Probe::gut());
            assert_eq!(e.rc, 64, "{a:?}");
            assert_eq!(e.strom, Strom::Stderr);
            assert_eq!(e.zeilen, vec![Ende::Aufruf.zeile()]);
        }
    }

    #[test]
    fn pruefen_with_an_argument_is_the_line_of_the_check_command() {
        let e = rufe(&["pruefen", "--vor-entfernen"], &Probe::gut());
        assert_eq!(e.rc, 64);
        assert_eq!(e.strom, Strom::Stderr);
        assert_eq!(e.zeilen, vec![AUFRUF.to_owned()]);
    }

    #[test]
    fn pruefen_without_collection_is_red_in_all_six_checks() {
        let e = rufe(&["pruefen"], &Probe::gut());
        assert_eq!(e.rc, 1);
        assert_eq!(e.strom, Strom::Stdout);
        assert_eq!(e.zeilen.len(), 7);
        assert_eq!(e.zeilen[6], "pruef.rot: 6 Befunde.");
    }

    #[test]
    fn stelle_einrichten_ends_at_the_missing_building_block() {
        let e = rufe(&["stelle", "einrichten"], &Probe::gut());
        assert_eq!(e.rc, 69);
        assert_eq!(
            e.zeilen,
            vec!["wb.baustein_fehlt: Ein Baustein fehlt unter Windows noch (stelle).".to_owned()]
        );
    }

    #[test]
    fn laufordner_success_prints_the_fixed_line() {
        let s = Probe::gut();
        let e = rufe(&["laufordner", "anlegen", "beispiel"], &s);
        assert_eq!(e.rc, 0);
        assert_eq!(e.strom, Strom::Stdout);
        assert_eq!(e.zeilen, vec![ANGELEGT.to_owned()]);
        assert_eq!(
            s.angelegt.borrow().as_slice(),
            &[(
                "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001".to_owned(),
                "S-1-5-21-1-2-3-1001".to_owned()
            )]
        );
        assert_eq!(
            s.protokoll_angelegt.borrow().as_slice(),
            &[(
                "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001".to_owned(),
                "S-1-5-21-1-2-3-1001".to_owned()
            )]
        );
    }

    #[test]
    fn lizenzen_without_file_ends_with_66() {
        let e = rufe(&["lizenzen"], &Probe::gut());
        assert_eq!(e.rc, 66);
        assert_eq!(e.zeilen, vec![Ende::StuecklisteFehlt.zeile()]);
    }

    #[test]
    fn lizenzen_prints_the_lines_of_the_file() {
        let mut s = Probe::gut();
        s.stueckliste = Ok(br#"{"components":[{"type":"library","name":"serde","version":"1.0.0","licenses":[{"expression":"MIT OR Apache-2.0"}],"purl":"pkg:cargo/serde@1.0.0"}]}"#.to_vec());
        let e = rufe(&["lizenzen"], &s);
        assert_eq!(e.rc, 0);
        assert_eq!(e.strom, Strom::Stdout);
        assert_eq!(
            e.zeilen,
            vec!["serde\t1.0.0\tMIT OR Apache-2.0\tcrates.io".to_owned()]
        );
    }

    #[test]
    fn every_end_has_its_code_and_an_ascii_line() {
        let alle = [
            (Ende::Aufruf, 64),
            (Ende::NichtErhoeht, 77),
            (Ende::KontoUnbekannt, 67),
            (Ende::KeinePerson, 65),
            (Ende::Besteht, 73),
            (Ende::KontoNichtPruefbar, 69),
            (Ende::PaketordnerFehlt, 69),
            (Ende::PaketordnerUnsicher, 69),
            (Ende::Protokollordner, 69),
            (Ende::Baustein(Baustein::Stelle), 69),
            (Ende::System, 70),
            (Ende::StuecklisteFehlt, 66),
            (Ende::StuecklisteForm, 65),
        ];
        for (e, rc) in alle {
            assert_eq!(e.rc(), rc, "{e:?}");
            let z = e.zeile();
            assert!(z.starts_with("wb."), "{z}");
            assert!(z.is_ascii() && z.len() <= 200, "{z}");
            assert_eq!(e.ergebnis().strom, Strom::Stderr);
        }
    }

    #[test]
    fn the_errors_of_the_account_have_their_end() {
        assert_eq!(konto_fehler(winsys::Fehler::Os(1332)), Ende::KontoUnbekannt);
        assert_eq!(konto_fehler(winsys::Fehler::Form), Ende::KeinePerson);
        // counter-checks: another code of the system, and an error outside Windows, are no answer about the account
        for f in [
            winsys::Fehler::Os(1331),
            winsys::Fehler::Os(5),
            winsys::Fehler::System,
            winsys::Fehler::Fehlt,
        ] {
            assert_eq!(konto_fehler(f), Ende::System, "{f:?}");
        }
    }

    #[test]
    fn the_errors_of_the_sid_have_their_end() {
        assert_eq!(sid_fehler(winsys::Fehler::Form), Ende::KeinePerson);
        // the lookup fails: an unresolved SID (1332), a domain out of reach (1789, 1722), no access (5)
        for c in [1332, 1789, 1722, 5] {
            assert_eq!(
                sid_fehler(winsys::Fehler::Os(c)),
                Ende::KontoNichtPruefbar,
                "{c}"
            );
        }
        // counter-checks: outside Windows, and an error that is no answer of the lookup
        for f in [winsys::Fehler::System, winsys::Fehler::Fehlt] {
            assert_eq!(sid_fehler(f), Ende::System, "{f:?}");
        }
    }

    /// Each end has its own line, also where two ends share an exit code.
    #[test]
    fn the_lines_of_69_are_distinct() {
        let z = [
            Ende::KontoNichtPruefbar.zeile(),
            Ende::PaketordnerFehlt.zeile(),
            Ende::Baustein(Baustein::Stelle).zeile(),
            Ende::PaketordnerUnsicher.zeile(),
            Ende::OrtFremd.zeile(),
            Ende::Protokollordner.zeile(),
        ];
        assert!(z[4].starts_with("wb.ort_fremd: "), "{}", z[4]);
        assert!(z[5].starts_with("wb.protokollordner: "), "{}", z[5]);
        assert_eq!(Ende::OrtFremd.rc(), 69);
        assert!(z.iter().all(|l| l.is_ascii()));
        let verschieden: std::collections::BTreeSet<&String> = z.iter().collect();
        assert_eq!(verschieden.len(), z.len());
        assert!(z[0].starts_with("wb.konto_nicht_pruefbar: "), "{}", z[0]);
        assert!(z[1].starts_with("wb.paketordner_fehlt: "), "{}", z[1]);
        assert!(z[1].contains("MSI reparieren oder neu installieren"));
        assert!(z[2].starts_with("wb.baustein_fehlt: "), "{}", z[2]);
        assert!(z[3].starts_with("wb.paketordner_unsicher: "), "{}", z[3]);
        assert!(z[3].contains("MSI reparieren oder neu installieren"));
    }

    #[test]
    fn the_errors_of_the_level_have_their_end() {
        assert_eq!(ebene_fehler(winsys::Fehler::Fehlt), Ende::PaketordnerFehlt);
        // a junction or link (also anywhere on the path), no folder, another owner, an open list
        for f in [
            winsys::Fehler::Umgelenkt,
            winsys::Fehler::Art,
            winsys::Fehler::Fremd,
            winsys::Fehler::Offen,
        ] {
            assert_eq!(ebene_fehler(f), Ende::PaketordnerUnsicher, "{f:?}");
        }
        // a level on another volume than the folder of Windows
        assert_eq!(ebene_fehler(winsys::Fehler::Volume), Ende::OrtFremd);
        // counter-checks: an error that is no answer about the level
        for f in [
            winsys::Fehler::Form,
            winsys::Fehler::System,
            winsys::Fehler::Os(5),
            winsys::Fehler::Besteht,
        ] {
            assert_eq!(ebene_fehler(f), Ende::System, "{f:?}");
        }
    }

    #[test]
    fn the_errors_of_the_creation_have_their_end() {
        assert_eq!(anlegen_fehler(winsys::Fehler::Besteht), Ende::Besteht);
        assert_eq!(
            anlegen_fehler(winsys::Fehler::Fehlt),
            Ende::PaketordnerFehlt
        );
        // step 5 (decision of the orchestrator, 02.12.2026): `lauf\` redirected, with another owner or an open list is 69
        // `wb.paketordner_unsicher`, not 70 `wb.system`
        for f in [
            winsys::Fehler::Umgelenkt,
            winsys::Fehler::Fremd,
            winsys::Fehler::Offen,
        ] {
            assert_eq!(anlegen_fehler(f), Ende::PaketordnerUnsicher, "{f:?}");
            assert_eq!(anlegen_fehler(f).rc(), 69, "{f:?}");
        }
        assert_eq!(anlegen_fehler(winsys::Fehler::Volume), Ende::OrtFremd);
        // counter-checks: no folder, a list read back wrong, no elevation (1307)
        for f in [
            winsys::Fehler::Art,
            winsys::Fehler::Zurueckgelesen,
            winsys::Fehler::Form,
            winsys::Fehler::System,
            winsys::Fehler::Os(1307),
        ] {
            assert_eq!(anlegen_fehler(f), Ende::System, "{f:?}");
        }
    }

    #[test]
    fn the_errors_of_the_check_of_an_existing_log_folder_have_their_end() {
        // another owner, another list or a folder that vanished: the list is not the one of the contract
        for f in [
            winsys::Fehler::Fremd,
            winsys::Fehler::Offen,
            winsys::Fehler::Fehlt,
        ] {
            assert_eq!(protokoll_oeffnen_fehler(f), Ende::Protokollordner, "{f:?}");
            assert_eq!(protokoll_oeffnen_fehler(f).rc(), 69, "{f:?}");
        }
        assert_eq!(
            protokoll_oeffnen_fehler(winsys::Fehler::Umgelenkt),
            Ende::PaketordnerUnsicher
        );
        assert_eq!(
            protokoll_oeffnen_fehler(winsys::Fehler::Volume),
            Ende::OrtFremd
        );
        // counter-checks: no folder, a wrong form, a failed call and the answer of the creation are no answer about the list
        for f in [
            winsys::Fehler::Art,
            winsys::Fehler::Form,
            winsys::Fehler::System,
            winsys::Fehler::Besteht,
            winsys::Fehler::Zurueckgelesen,
            winsys::Fehler::Os(5),
        ] {
            assert_eq!(protokoll_oeffnen_fehler(f), Ende::System, "{f:?}");
        }
    }

    #[test]
    fn the_errors_of_the_log_folder_have_their_end() {
        assert_eq!(protokoll_fehler(winsys::Fehler::Besteht), Ende::Besteht);
        // the parent `protokoll\` is missing, or the list read back is not the one of the contract (decision of the orchestrator,
        // 05.12.2026: one fixed code for both)
        for f in [winsys::Fehler::Fehlt, winsys::Fehler::Zurueckgelesen] {
            assert_eq!(protokoll_fehler(f), Ende::Protokollordner, "{f:?}");
            assert_eq!(protokoll_fehler(f).rc(), 69, "{f:?}");
        }
        for f in [
            winsys::Fehler::Umgelenkt,
            winsys::Fehler::Fremd,
            winsys::Fehler::Offen,
        ] {
            assert_eq!(protokoll_fehler(f), Ende::PaketordnerUnsicher, "{f:?}");
        }
        assert_eq!(protokoll_fehler(winsys::Fehler::Volume), Ende::OrtFremd);
        // counter-checks: no folder, a wrong form, no elevation (1307) and a failed call are no answer about the list
        for f in [
            winsys::Fehler::Art,
            winsys::Fehler::Form,
            winsys::Fehler::System,
            winsys::Fehler::Os(1307),
        ] {
            assert_eq!(protokoll_fehler(f), Ende::System, "{f:?}");
        }
        // the run folder keeps its own mapping: a list read back wrong there is still `wb.system`
        assert_eq!(anlegen_fehler(winsys::Fehler::Zurueckgelesen), Ende::System);
    }

    /// Outside Windows the real machine has no log folder to make: `winsys::protokoll_anlegen` ends with `Fehler::System`, and
    /// the call ends with 70, makes nothing and never ends as a missing building block (the answer of the run folder is the same).
    #[cfg(not(windows))]
    #[test]
    fn outside_windows_the_real_machine_makes_no_log_folder() {
        let sid = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid");
        assert_eq!(
            Echt.protokollordner_anlegen(
                "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001",
                &sid
            ),
            Err(Ende::System)
        );
        // counter-check: a path without the form of the contract is no answer of the system either
        assert_eq!(
            Echt.protokollordner_anlegen("protokoll\\S-1-5-21-1-2-3-1001", &sid),
            Err(Ende::System)
        );
    }

    #[test]
    fn the_errors_of_the_place_have_their_end() {
        assert_eq!(ort_fehler(winsys::Fehler::System), Ende::System);
        for f in [
            winsys::Fehler::Form,
            winsys::Fehler::Fehlt,
            winsys::Fehler::Os(5),
            winsys::Fehler::Volume,
        ] {
            assert_eq!(ort_fehler(f), Ende::OrtFremd, "{f:?}");
        }
    }

    #[test]
    fn the_real_machine_collects_only_the_runtime_for_pruefen() {
        let lage = Echt.pruef_lage();
        assert_eq!(
            lage,
            pruefen::gesammelt(&plattform::sys::laufzeit_pruefen())
        );
        // Outside Windows the load check is not possible: every check is red.
        #[cfg(not(windows))]
        assert_eq!(lage, pruefen::WinLage::nicht_pruefbar());
    }

    #[cfg(not(windows))]
    #[test]
    fn outside_windows_the_real_machine_refuses() {
        assert_eq!(Echt.erhoeht(), Err(Ende::System));
        assert_eq!(Echt.programmdaten(), Err(Ende::System));
        assert_eq!(
            Echt.ebene_pruefen("C:\\ProgramData\\agent-workbench"),
            Err(Ende::System)
        );
        assert_eq!(Echt.konto_person("beispiel"), Err(Ende::System));
        let sid = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid");
        assert_eq!(Echt.sid_person(&sid), Err(Ende::System));
        assert_eq!(
            Echt.laufordner_anlegen(
                "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001",
                &sid
            ),
            Err(Ende::System)
        );
    }

    /// The whole call through the stand-in, one case for each code of `wb laufordner anlegen`, each with its counter-check.
    #[test]
    fn laufordner_each_code_through_the_stand_in() {
        let fall = |s: &Probe, konto: &str| rufe(&["laufordner", "anlegen", konto], s);
        let gut = fall(&Probe::gut(), "beispiel");
        assert_eq!((gut.rc, gut.strom), (0, Strom::Stdout));

        let mut s = Probe::gut();
        s.erhoeht = Ok(false);
        let e = fall(&s, "beispiel");
        assert_eq!(e.rc, 77);
        assert_eq!(e.zeilen, vec![Ende::NichtErhoeht.zeile()]);
        assert!(s.gefragt.borrow().is_empty() && s.angelegt.borrow().is_empty());

        let mut s = Probe::gut();
        s.konto = Err(Ende::KeinePerson);
        assert_eq!(fall(&s, "Administratoren").rc, 65);
        assert!(s.angelegt.borrow().is_empty());

        let mut s = Probe::gut();
        s.konto = Err(Ende::KontoUnbekannt);
        assert_eq!(fall(&s, "niemand").rc, 67);
        assert!(s.angelegt.borrow().is_empty());

        // 73 only when both folders exist; a run folder alone that exists is no end (its counter-check)
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        s.protokoll = Err(Ende::Besteht);
        assert_eq!(fall(&s, "beispiel").rc, 73);
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        assert_eq!(fall(&s, "beispiel").rc, 0);

        let mut s = Probe::gut();
        s.protokoll = Err(Ende::Protokollordner);
        let e = fall(&s, "beispiel");
        assert_eq!(e.rc, 69);
        assert_eq!(e.zeilen, vec![Ende::Protokollordner.zeile()]);
        assert_eq!(s.angelegt.borrow().len(), 1);

        let mut s = Probe::gut();
        s.protokoll = Err(Ende::PaketordnerUnsicher);
        let e = fall(&s, "beispiel");
        assert_eq!(e.rc, 69);
        assert_eq!(e.zeilen, vec![Ende::PaketordnerUnsicher.zeile()]);

        let mut s = Probe::gut();
        s.anlegen = Err(Ende::PaketordnerFehlt);
        let e = fall(&s, "beispiel");
        assert_eq!(e.rc, 69);
        assert_eq!(e.zeilen, vec![Ende::PaketordnerFehlt.zeile()]);
        assert_eq!(s.angelegt.borrow().len(), 1);

        // the level is a junction or has another owner: 69 before the creation; the counter-check is the case rc 0 above
        for (ebene, ende) in [
            (Ende::PaketordnerUnsicher, Ende::PaketordnerUnsicher),
            (Ende::PaketordnerFehlt, Ende::PaketordnerFehlt),
        ] {
            let mut s = Probe::gut();
            s.ebene = Err(ebene);
            let e = fall(&s, "beispiel");
            assert_eq!(e.rc, 69);
            assert_eq!(e.zeilen, vec![ende.zeile()]);
            assert_eq!(
                s.ebene_gefragt.borrow().as_slice(),
                &["C:\\ProgramData\\agent-workbench".to_owned()]
            );
            assert!(s.angelegt.borrow().is_empty());
        }

        // a SID in text form: the system judges its kind; its counter-check is the case rc 0 below
        let sid = "S-1-5-21-1-2-3-1001";
        let s = Probe::gut();
        let e = fall(&s, sid);
        assert_eq!((e.rc, e.strom), (0, Strom::Stdout));
        assert_eq!(s.sid_gefragt.borrow().as_slice(), &[sid.to_owned()]);
        assert_eq!(s.angelegt.borrow().len(), 1);

        let mut s = Probe::gut();
        s.sid = Err(Ende::KeinePerson);
        let e = fall(&s, sid);
        assert_eq!(e.rc, 65);
        assert_eq!(e.zeilen, vec![Ende::KeinePerson.zeile()]);
        assert!(s.angelegt.borrow().is_empty());

        let mut s = Probe::gut();
        s.sid = Err(Ende::KontoNichtPruefbar);
        let e = fall(&s, sid);
        assert_eq!(e.rc, 69);
        assert_eq!(e.zeilen, vec![Ende::KontoNichtPruefbar.zeile()]);
        assert!(s.angelegt.borrow().is_empty());
    }
}

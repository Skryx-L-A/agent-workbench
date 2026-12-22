//! The program `wb` of the Windows package (contract `rust/spec/paket`, section "Das Programm wb unter Windows"): the call, its
//! fixed codes and its subcommands.
//!
//! - `wb --version`: the version of the program.
//! - `wb pruefen`: the check command of Windows with its six checks ([`pruefen`]).
//! - `wb lizenzen`: the bill of materials from `lizenzen\sbom.cdx.json` of the product folder ([`lizenzen`]).
//! - `wb stelle einrichten`: hands over to the program of the decision point; that program is not built for Windows yet.
//! - `wb laufordner anlegen <konto> --projektwurzel <pfad> … [--ca-zulassung <wert>]`: the folder
//!   `%ProgramData%\agent-workbench\lauf\<SID>\` of one person and, next to it, the folder
//!   `%ProgramData%\agent-workbench\protokoll\<SID>\` of the log of the core service, for the administrators ([`laufordner`]), and
//!   then the four files `lauf.json`, `vorgabe.json`, `einschluss.json` and `kern.json` in the run folder from the templates of the installation
//!   ([`laufdateien`]; OPEN 40).
//! - `wb vorgabe pruefen [<konto>]` and `wb vorgabe zeigen [<konto>]`: the files an administrator sets, read only, also outside
//!   Windows ([`vorgabe`]).
//! - `wb protokoll einsicht|abholen|export …`: a person with the role `einsicht` looks into one month of the audit chain through the
//!   channel `stelle-konsole` of the decision point; Unix only ([`protokoll`]).
//! - `wb halter einrichten <konto>`: enters one person into `halter.json` and starts the holder and the service part of mode 2
//!   again ([`halter`]).
//!
//! The decisions are pure and stand here; what reads or changes the machine goes through the trait [`System`]. Its real form
//! [`Echt`] uses `winsys` only. Every building block that is still missing ends the call with a fixed code (fail closed), never
//! with a weaker form of the step.

pub mod halter;
pub mod laufdateien;
pub mod laufordner;
pub mod lizenzen;
pub mod person_form;
pub mod protokoll;
pub mod pruefen;
pub mod sicherung;
pub mod vorgabe;

use crate::bewerte::{AUFRUF, Ergebnis, Strom};
use winsys::Sid;

// The readers of the machine under Windows.
pub mod sammeln_win;

/// The building blocks that the program needs and that are not there. Each one ends its call with [`Ende::Baustein`] and exit
/// code 69.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baustein {
    /// The program of the decision point under Windows.
    Stelle,
    /// `winsys::profil_von`, the profile folder of a person from its SID (decision of the orchestrator, 11.12.2026). The real
    /// machine no longer ends with it since the merge of the call (11.12.2026); the name stays fixed.
    Profil,
    /// `winsys::ungefolgt_oeffnen` and `winsys::deskriptor`, the way to read a template and the owner and list of a folder of a
    /// harness (decision of the orchestrator, 11.12.2026). The real machine no longer ends with it since the merge of both calls.
    Deskriptor,
}

impl Baustein {
    /// The fixed name of the building block in the line `wb.baustein_fehlt`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Baustein::Stelle => "stelle",
            Baustein::Profil => "profil",
            Baustein::Deskriptor => "deskriptor",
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
    /// `wb laufordner anlegen` without the option `--projektwurzel`; nothing is made (exit 64; decision of the orchestrator,
    /// 11.12.2026).
    ProjektwurzelFehlt,
    /// A project root without the form of `winsys::windows_pfad`, a doubled one, more than 16, or an enclosure file longer than
    /// 4096 bytes; nothing is made (exit 64).
    ProjektwurzelForm,
    /// The person has no entry in the list of profiles of this machine (never signed in); no file is made (exit 69).
    ProfilFehlt,
    /// The profile folder of the person is too long for the sockets of the core service: a socket of a session
    /// `<socket.ordner>/s-<n>/meldung.sock` would pass 100 bytes (contract `dienst`, DI1; `laufdateien::sitzung_socket_laenge`). With
    /// `C:\Users\<name>` a name of more than 37 bytes (UTF-8); no file is made (exit 69; Entscheid des Orchestrators, 16.12.2026).
    ProfilLang,
    /// A template of the run files is missing, redirected, or another account than the administrators, `SYSTEM` or
    /// `TrustedInstaller` owns it or may change it; no file is made (exit 69).
    VorlageUnsicher,
    /// A template of the run files breaks its form; no file is made (exit 69).
    VorlageForm,
    /// The file of the harnesses `%ProgramData%\agent-workbench\admin\harness.json` is missing; no file is made (exit 69).
    HarnessFehlt,
    /// The file of the harnesses is redirected, not kept by the administrators or `SYSTEM`, has an open or only inherited list, or
    /// lies on another volume; no file is made (exit 69).
    HarnessUnsicher,
    /// The file of the harnesses breaks its form; no file is made (exit 69).
    HarnessForm,
    /// A folder of a harness of the template is redirected, missing, not kept by the administrators, writable for another account
    /// or not readable for `AppContainer` processes; no file is made (exit 69; decision of the orchestrator, 11.12.2026, point b).
    HarnessOrdner,
    /// A run file that exists already is not kept by the administrators for the person only to read; nothing is written over
    /// (exit 69).
    Laufdatei,
    /// The administrator may not change the list of a parent of a project root (`winsys::wurzel_eltern_setzen`, error 5 of the
    /// system); no entry is changed, the run files are made (exit 69; decision of the orchestrator, 12.12.2026).
    ElternGesperrt,
    /// A parent of a project root is missing, redirected or no folder; no entry is changed, the run files are made (exit 69).
    ElternOrdner,
}

impl Ende {
    /// The exit code.
    #[must_use]
    pub fn rc(self) -> u8 {
        match self {
            Ende::Aufruf | Ende::ProjektwurzelFehlt | Ende::ProjektwurzelForm => 64,
            Ende::NichtErhoeht => 77,
            Ende::KontoUnbekannt => 67,
            Ende::KeinePerson | Ende::StuecklisteForm => 65,
            Ende::Besteht => 73,
            Ende::Baustein(_)
            | Ende::KontoNichtPruefbar
            | Ende::PaketordnerFehlt
            | Ende::PaketordnerUnsicher
            | Ende::Protokollordner
            | Ende::ProfilFehlt
            | Ende::ProfilLang
            | Ende::VorlageUnsicher
            | Ende::VorlageForm
            | Ende::HarnessOrdner
            | Ende::HarnessFehlt
            | Ende::HarnessUnsicher
            | Ende::HarnessForm
            | Ende::Laufdatei
            | Ende::ElternGesperrt
            | Ende::ElternOrdner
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
            Ende::ProjektwurzelFehlt => {
                "wb.projektwurzel_fehlt: Der Befehl verlangt mindestens eine Option --projektwurzel <pfad>; nichts ist angelegt."
                    .to_owned()
            }
            Ende::ProjektwurzelForm => {
                "wb.projektwurzel_form: Eine Projektwurzel ist kein lokaler Windows-Pfad, doppelt oder zu viel; nichts ist angelegt."
                    .to_owned()
            }
            Ende::ProfilFehlt => {
                "wb.profil_fehlt: Die Person hat noch kein Profil; sie meldet sich einmal an, dann den Befehl wiederholen."
                    .to_owned()
            }
            Ende::ProfilLang => {
                "wb.profil_lang: Der Profilordner der Person ist fuer die Sockets des Kern-Dienstes zu lang; keine Datei ist angelegt."
                    .to_owned()
            }
            Ende::VorlageUnsicher => {
                "wb.vorlage_unsicher: Eine Vorlage der Laufdateien fehlt oder ist nicht in der Hand der Administratoren; MSI reparieren."
                    .to_owned()
            }
            Ende::VorlageForm => {
                "wb.vorlage_form: Eine Vorlage der Laufdateien hat eine falsche Form; keine Datei ist angelegt.".to_owned()
            }
            Ende::HarnessOrdner => {
                "wb.harness_ordner: Ein Harness-Ordner ist umgelenkt, offen oder fuer AppContainer gesperrt; Harness unter Program Files installieren."
                    .to_owned()
            }
            Ende::HarnessFehlt => {
                "wb.harness_fehlt: Die Datei admin\\harness.json fehlt; ein Administrator traegt dort die Harness ein. Keine Datei ist angelegt."
                    .to_owned()
            }
            Ende::HarnessUnsicher => {
                "wb.harness_unsicher: Die Datei admin\\harness.json ist nicht in der Hand der Administratoren oder erbt ihre Liste. Keine Datei ist angelegt."
                    .to_owned()
            }
            Ende::HarnessForm => {
                "wb.harness_form: Die Datei admin\\harness.json hat eine falsche Form. Keine Datei ist angelegt.".to_owned()
            }
            Ende::Laufdatei => {
                "wb.laufdatei_fremd: Eine bestehende Laufdatei der Person weicht von der Liste ab; nichts ist ueberschrieben."
                    .to_owned()
            }
            Ende::ElternGesperrt => {
                "wb.eltern_gesperrt: Das Konto darf die Liste eines Elternordners einer Projektwurzel nicht aendern; kein Eintrag ist geaendert, die Laufdateien sind angelegt."
                    .to_owned()
            }
            Ende::ElternOrdner => {
                "wb.eltern_ordner: Ein Elternordner einer Projektwurzel fehlt, ist umgelenkt oder kein Ordner; kein Eintrag ist geaendert, die Laufdateien sind angelegt."
                    .to_owned()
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
    /// The profile folder of the person `person` as the list of profiles of the machine names it (`winsys::profil_von`).
    ///
    /// # Errors
    /// [`Ende::ProfilFehlt`] without an entry and the other ends of [`profil_fehler`].
    fn profil(&self, person: &Sid) -> Result<String, Ende>;
    /// The folder of Windows of the system (`winsys::windows_ordner`, never from the environment).
    ///
    /// # Errors
    /// The ends of [`ort_fehler`].
    fn windows_ordner(&self) -> Result<String, Ende>;
    /// The folder of the installation from the own program path (`<Installation>\bin\wb.exe`), canonical: each of the folders of
    /// [`laufdateien::PROGRAMMORDNER`] is opened and must not be redirected (no link, no junction, no short name), and the text is
    /// the final path of the open folder of the installation.
    ///
    /// # Errors
    /// The ends of [`installation_fehler`]; [`Ende::OrtFremd`] for a program path without that form.
    fn installation(&self) -> Result<String, Ende>;
    /// The bytes of the template `pfad` (at most [`laufdateien::DATEI_MAX`] and one more) with the owner and the list read at the
    /// same open handle; no reparse point is followed, and the path is not redirected. The caller judges the list.
    ///
    /// # Errors
    /// [`Ende::VorlageUnsicher`] for a missing, redirected or unreadable template and the other ends of [`vorlage_fehler`].
    fn vorlage_lesen(&self, pfad: &str) -> Result<(Vec<u8>, laufdateien::Liste), Ende>;
    /// The bytes of the file of the harnesses `pfad` (at most [`laufdateien::DATEI_MAX`] and one more), opened with
    /// `winsys::verwaltet_oeffnen_leser` with the readers `person` and the users: owner the administrators or `SYSTEM`, a protected
    /// list without an inherited entry, no right to write for anyone else (the rule of `firmenvorgabe.json` in the same folder).
    ///
    /// # Errors
    /// [`Ende::HarnessFehlt`], [`Ende::HarnessUnsicher`] and the other ends of [`harness_fehler`].
    fn harness_datei(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Ende>;
    /// The folder `pfad` of a harness: its canonical path and its owner and list, read at the open handle, which must not be
    /// redirected. The caller judges the list.
    ///
    /// # Errors
    /// [`Ende::HarnessOrdner`] for a missing or redirected folder and the other ends of [`harness_ordner_fehler`].
    fn harness_ordner(&self, pfad: &str) -> Result<(String, laufdateien::Liste), Ende>;
    /// Makes the file `pfad` with the bytes `bytes`: owner the administrators, the person `person` only reads
    /// (`winsys::verwaltet_anlegen_mit_leser` with `Art::Datei`). A file that exists is opened with `winsys::verwaltet_oeffnen`
    /// and never written over.
    ///
    /// # Errors
    /// [`Ende::Besteht`] for an existing file that passes the check, [`Ende::Laufdatei`] for one that does not; the ends of
    /// [`anlegen_fehler`]; [`Ende::System`] when writing fails.
    fn datei_anlegen(&self, pfad: &str, person: &Sid, bytes: &[u8]) -> Result<(), Ende>;
    /// Writes the entry `(RA,S)` of the capability on every parent of the project roots `wurzeln` outside `C:\`, `C:\Users` and
    /// the profile `profil` of the person, only where it is missing (`winsys::wurzel_eltern_setzen`): each folder, with whether
    /// its entry was written now (`true`) or stood already (`false`).
    ///
    /// # Errors
    /// The ends of [`eltern_fehler`].
    fn wurzel_eltern(&self, wurzeln: &[String], profil: &str) -> Result<Vec<(String, bool)>, Ende>;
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
        ["pruefen"] => pruefen::mit_grenze(&system.pruef_lage()),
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
        ["laufordner", "anlegen", rest @ ..] if !rest.is_empty() => {
            match laufordner::anlegen_mit_dateien(rest, system) {
                Ok(eltern) => Ergebnis {
                    rc: 0,
                    strom: Strom::Stdout,
                    zeilen: std::iter::once(ANGELEGT.to_owned()).chain(eltern).collect(),
                },
                Err(e) => e.ergebnis(),
            }
        }
        ["halter", "einrichten", konto] => halter::aufruf(konto, system, &halter::Echt),
        _ => Ende::Aufruf.ergebnis(),
    }
}

/// The real machine, through `winsys` only. Outside Windows every call of `winsys` fails (fail closed).
#[derive(Debug, Clone, Copy, Default)]
pub struct Echt;

/// `ERROR_NONE_MAPPED`: `LookupAccountNameW` knows no account of that name.
const KEIN_KONTO: i32 = 1332;

/// `BUILTIN\Users`, the readers of the files of `admin\` (`regelebenen` 15.12.4: `*S-1-5-32-545:RX`).
const BENUTZER: &str = "S-1-5-32-545";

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

/// The end of an error of `winsys::nicht_umgelenkt_oeffnen` for a folder of the installation ([`System::installation`]): a missing
/// folder is [`Ende::PaketordnerFehlt`]; a redirection or an entry that is no folder is [`Ende::PaketordnerUnsicher`]; a path without
/// the form of the contract is [`Ende::OrtFremd`]; every other error is [`Ende::System`].
#[must_use]
pub fn installation_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fehlt => Ende::PaketordnerFehlt,
        winsys::Fehler::Umgelenkt | winsys::Fehler::Art => Ende::PaketordnerUnsicher,
        winsys::Fehler::Form => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::verwaltet_oeffnen` for a run file that exists already: a redirection, an entry that is no file,
/// another owner, a list with a right of the person to write, or a file that vanished meanwhile is [`Ende::Laufdatei`]; another
/// volume is [`Ende::OrtFremd`]; every other error is [`Ende::System`]. Nothing is written over.
#[must_use]
pub fn laufdatei_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen
        | winsys::Fehler::Fehlt => Ende::Laufdatei,
        winsys::Fehler::Volume => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::wurzel_eltern_setzen`: error 5 of the system is [`Ende::ElternGesperrt`]; a parent that is
/// missing, redirected or no folder is [`Ende::ElternOrdner`]; every other error is [`Ende::System`].
#[must_use]
pub fn eltern_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Os(5) => Ende::ElternGesperrt,
        winsys::Fehler::Fehlt | winsys::Fehler::Umgelenkt | winsys::Fehler::Art => {
            Ende::ElternOrdner
        }
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::verwaltet_oeffnen_leser` for the file of the harnesses: missing is [`Ende::HarnessFehlt`]; a
/// redirection, an entry that is no file, another owner or an open or inherited list is [`Ende::HarnessUnsicher`]; another volume is
/// [`Ende::OrtFremd`]; every other error is [`Ende::System`].
#[must_use]
pub fn harness_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fehlt => Ende::HarnessFehlt,
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen => Ende::HarnessUnsicher,
        winsys::Fehler::Volume => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::profil_von`: no entry in `ProfileList` is [`Ende::ProfilFehlt`]; a profile folder of another
/// form, redirected, missing or no folder is [`Ende::OrtFremd`] (no file is made); every other error is [`Ende::System`].
#[must_use]
pub fn profil_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::ProfilFehlt => Ende::ProfilFehlt,
        winsys::Fehler::Form
        | winsys::Fehler::Umgelenkt
        | winsys::Fehler::Fehlt
        | winsys::Fehler::Art => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::ungefolgt_oeffnen` for a template: missing, redirected or no file is [`Ende::VorlageUnsicher`];
/// another volume or a path of another form is [`Ende::OrtFremd`]; every other error is [`Ende::System`].
#[must_use]
pub fn vorlage_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fehlt | winsys::Fehler::Umgelenkt | winsys::Fehler::Art => {
            Ende::VorlageUnsicher
        }
        winsys::Fehler::Volume | winsys::Fehler::Form => Ende::OrtFremd,
        _ => Ende::System,
    }
}

/// The end of an error of `winsys::ungefolgt_oeffnen` for a folder of a harness: missing, redirected (link, junction), no folder,
/// on another volume or of another form is [`Ende::HarnessOrdner`] (the advice to install it below `Program Files`); every other
/// error is [`Ende::System`].
#[must_use]
pub fn harness_ordner_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fehlt
        | winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Volume
        | winsys::Fehler::Form => Ende::HarnessOrdner,
        _ => Ende::System,
    }
}

/// The owner and the list of `griff` in the form of the pure judgement: a descriptor without owner or with a list that
/// `winsys::deskriptor` cannot take apart is `unsicher`; every other error is [`Ende::System`]. A denying entry stays as one
/// (`erlaubt` false); whether the list is protected does not count (the templates inherit theirs).
fn liste_von(griff: &std::fs::File, unsicher: Ende) -> Result<laufdateien::Liste, Ende> {
    let d = winsys::deskriptor(griff).map_err(|f| match f {
        winsys::Fehler::Fremd | winsys::Fehler::Offen => unsicher,
        _ => Ende::System,
    })?;
    Ok(liste_aus(d))
}

/// The descriptor of winsys as the list of the pure judgement.
fn liste_aus(d: winsys::Deskriptor) -> laufdateien::Liste {
    laufdateien::Liste {
        besitzer: d.besitzer,
        eintraege: d
            .eintraege
            .into_iter()
            .map(|a| laufdateien::Ace {
                erlaubt: a.erlaubt && !a.verboten,
                flags: a.flags,
                maske: a.maske,
                sid: a.sid,
            })
            .collect(),
    }
}

/// The final path of an open handle without the prefix `\\?\`, only in the form of `winsys::windows_pfad`.
fn endpfad(griff: &std::fs::File) -> Option<String> {
    let k = winsys::kanonisch(griff).ok()?;
    let p = k.strip_prefix("\\\\?\\")?;
    winsys::windows_pfad(p).then(|| p.to_owned())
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
        // The load check of the C runtime of this process (decision of the orchestrator, 03.12.2026) and the five readers of
        // `sammeln_win` (services, filter engine, settings, vault, package state). Whatever a reader cannot read is
        // `nicht_pruefbar` (red, never quietly green). The state `unkonfiguriert` of the holder is a running service without its
        // pipe: `halter.json` is not readable for a person (holder contract 2.2a), the listing of the pipe folder is.
        sammeln_win::sammeln_echt(&plattform::sys::laufzeit_pruefen())
    }

    fn profil(&self, person: &Sid) -> Result<String, Ende> {
        winsys::profil_von(person)
            .map_err(profil_fehler)?
            .to_str()
            .map(str::to_owned)
            .ok_or(Ende::OrtFremd)
    }

    fn windows_ordner(&self) -> Result<String, Ende> {
        winsys::windows_ordner()
            .map_err(ort_fehler)?
            .to_str()
            .map(str::to_owned)
            .ok_or(Ende::OrtFremd)
    }

    fn installation(&self) -> Result<String, Ende> {
        // <Installation>\bin\wb.exe -> <Installation>
        let programm = std::env::current_exe().map_err(|_| Ende::System)?;
        let bin = programm.parent().ok_or(Ende::OrtFremd)?;
        let name_gut = |p: &std::path::Path, n: &str| {
            p.file_name()
                .and_then(std::ffi::OsStr::to_str)
                .is_some_and(|x| x.eq_ignore_ascii_case(n))
        };
        if !name_gut(&programm, "wb.exe") || !name_gut(bin, "bin") {
            return Err(Ende::OrtFremd);
        }
        let basis = bin
            .parent()
            .and_then(std::path::Path::to_str)
            .filter(|p| winsys::windows_pfad(p))
            .ok_or(Ende::OrtFremd)?;
        // The folder of the installation first: its final path is the text of every folder (no link, no junction, no short name).
        let griff =
            winsys::nicht_umgelenkt_oeffnen(std::path::Path::new(basis), winsys::Art::Ordner)
                .map_err(installation_fehler)?;
        let kanonisch = endpfad(&griff).ok_or(Ende::PaketordnerUnsicher)?;
        for ordner in laufdateien::programmordner(&kanonisch) {
            winsys::nicht_umgelenkt_oeffnen(std::path::Path::new(&ordner), winsys::Art::Ordner)
                .map(drop)
                .map_err(installation_fehler)?;
        }
        drop(griff);
        Ok(kanonisch)
    }

    fn vorlage_lesen(&self, pfad: &str) -> Result<(Vec<u8>, laufdateien::Liste), Ende> {
        use std::io::Read;
        // The template inherits the list of the product folder, which `winsys::verwaltet_oeffnen` refuses: opened without
        // following a reparse point, owner and list read at the same handle and judged by `wb` (laufdateien::verwaltung_urteil).
        let griff = winsys::ungefolgt_oeffnen(std::path::Path::new(pfad), winsys::Art::Datei)
            .map_err(vorlage_fehler)?;
        let liste = liste_von(&griff, Ende::VorlageUnsicher)?;
        let mut bytes = Vec::new();
        griff
            .take(laufdateien::DATEI_MAX as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Ende::System)?;
        Ok((bytes, liste))
    }

    fn harness_datei(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Ende> {
        use std::io::Read;
        let leser = [
            person.clone(),
            Sid::aus_text(BENUTZER).map_err(|_| Ende::System)?,
        ];
        let griff =
            winsys::verwaltet_oeffnen_leser(std::path::Path::new(pfad), winsys::Art::Datei, &leser)
                .map_err(harness_fehler)?;
        let mut bytes = Vec::new();
        griff
            .take(laufdateien::DATEI_MAX as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Ende::System)?;
        Ok(bytes)
    }

    fn harness_ordner(&self, pfad: &str) -> Result<(String, laufdateien::Liste), Ende> {
        // canonical, no link or junction on the way (decision of the orchestrator, 11.12.2026, point b); the list is judged by `wb`
        let griff = winsys::ungefolgt_oeffnen(std::path::Path::new(pfad), winsys::Art::Ordner)
            .map_err(harness_ordner_fehler)?;
        let kanonisch = endpfad(&griff).ok_or(Ende::HarnessOrdner)?;
        let liste = liste_von(&griff, Ende::HarnessOrdner)?;
        Ok((kanonisch, liste))
    }

    fn datei_anlegen(&self, pfad: &str, person: &Sid, bytes: &[u8]) -> Result<(), Ende> {
        use std::io::Write;
        let pfad = std::path::Path::new(pfad);
        match winsys::verwaltet_anlegen_mit_leser(pfad, winsys::Art::Datei, person) {
            // The handle is open for writing and shares neither writing nor deletion; it is closed before the end of the call.
            Ok(mut griff) => griff
                .write_all(bytes)
                .and_then(|()| griff.sync_all())
                .map_err(|_| Ende::System),
            // The file exists: it is checked as `lauf` reads it, never written over.
            Err(winsys::Fehler::Besteht) => {
                winsys::verwaltet_oeffnen(pfad, winsys::Art::Datei, person)
                    .map_err(laufdatei_fehler)?;
                Err(Ende::Besteht)
            }
            Err(f) => Err(anlegen_fehler(f)),
        }
    }

    fn wurzel_eltern(&self, wurzeln: &[String], profil: &str) -> Result<Vec<(String, bool)>, Ende> {
        let w: Vec<&str> = wurzeln.iter().map(String::as_str).collect();
        winsys::wurzel_eltern_setzen(&w, profil).map_err(eltern_fehler)
    }
}

#[cfg(test)]
pub(crate) mod probe {
    //! A machine for the tests of the modules of `wb`.
    use super::laufdateien::{Ace, Liste};
    use super::{Ende, System, pruefen};
    use std::cell::RefCell;
    use winsys::Sid;

    /// An answer with the owner and the list of an entry.
    pub(crate) type Antwort<T> = Result<(T, Liste), Ende>;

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
        pub(crate) profil: Result<String, Ende>,
        pub(crate) windows: Result<String, Ende>,
        pub(crate) installation: Result<String, Ende>,
        /// The templates by their path; a path that is missing here is [`Ende::VorlageUnsicher`].
        pub(crate) vorlagen: Vec<(String, Antwort<Vec<u8>>)>,
        /// The answer of the file of the harnesses.
        pub(crate) harness_datei: Result<Vec<u8>, Ende>,
        /// The folders of the harnesses by their path; a path that is missing here is [`Ende::HarnessOrdner`].
        pub(crate) harness: Vec<(String, Antwort<String>)>,
        /// The answer of the creation of a file by its name (`lauf.json`, …); a name that is missing here is made.
        pub(crate) datei: Vec<(String, Result<(), Ende>)>,
        /// The files made or tried through `datei_anlegen` (path, SID in text form, bytes), in order.
        pub(crate) dateien: RefCell<Vec<(String, String, Vec<u8>)>>,
        /// Every read of a template and of a folder of a harness, in order.
        pub(crate) gelesen: RefCell<Vec<String>>,
        /// The answer of `wurzel_eltern`.
        pub(crate) eltern: Result<Vec<(String, bool)>, Ende>,
        /// The calls of `wurzel_eltern`: the roots, the profile and the number of creations in `ablauf` before the call.
        pub(crate) eltern_gefragt: RefCell<Vec<(Vec<String>, String, usize)>>,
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
                profil: Ok("C:\\Users\\beispiel".to_owned()),
                windows: Ok("C:\\Windows".to_owned()),
                installation: Ok(INSTALLATION.to_owned()),
                vorlagen: vec![
                    (
                        format!("{INSTALLATION}\\vorlage\\lauf\\lauf.json"),
                        Ok((LAUF_VORLAGE.as_bytes().to_vec(), verwaltet())),
                    ),
                    (
                        format!("{INSTALLATION}\\vorlage\\lauf\\vorgabe.json"),
                        Ok((VORGABE_VORLAGE.as_bytes().to_vec(), verwaltet())),
                    ),
                ],
                harness_datei: Ok(HARNESS_DATEI.as_bytes().to_vec()),
                harness: vec![(
                    HARNESS.to_owned(),
                    Ok((HARNESS.to_owned(), programme_liste())),
                )],
                datei: Vec::new(),
                dateien: RefCell::new(Vec::new()),
                gelesen: RefCell::new(Vec::new()),
                eltern: Ok(Vec::new()),
                eltern_gefragt: RefCell::new(Vec::new()),
            }
        }
    }

    /// The folder of the installation of the tests.
    pub(crate) const INSTALLATION: &str = "C:\\Program Files\\agent-workbench";

    /// The folder of a harness of the template of the tests.
    pub(crate) const HARNESS: &str = "C:\\Program Files\\nodejs\\node_modules\\@github\\copilot";

    /// A template of `lauf.json` of the tests, with every placeholder.
    pub(crate) const LAUF_VORLAGE: &str = r#"{"fassung":1,"einstellungen":"@daten@\\einstellungen.json","vault":"@daten@\\vault","protokoll":"@protokoll@","zustand":"@daten@\\zustand","laufzeit":"@daten@\\laufzeit","sitzungen":"@daten@\\sitzungen","gespraeche":"@daten@\\gespraeche","heim":"@daten@\\heim","path":"@windows@\\System32","programme":{"rangkern":"@installation@\\bin\\rangkern.exe","modellweg":"@installation@\\bin\\modellweg.exe","kind":"@installation@\\bin\\wb-dienst.exe","such_mcp":"@installation@\\bin\\such-mcp.exe"},"schluessel":{},"ca_zulassung":"offen"}"#;

    /// The file of the harnesses of the tests: copilot below one folder.
    pub(crate) const HARNESS_DATEI: &str = r#"{"fassung":1,"harness":{"copilot":"C:\\Program Files\\nodejs\\node_modules\\@github\\copilot\\index.js"},"programmordner":["C:\\Program Files\\nodejs\\node_modules\\@github\\copilot"]}"#;

    /// A template of `vorgabe.json` of the tests.
    pub(crate) const VORGABE_VORLAGE: &str = "{\"fassung\": 2}\n";

    fn sid(t: &str) -> Sid {
        Sid::aus_text(t).expect("sid")
    }

    /// The list of a template: owner the administrators, `SYSTEM` and the administrators full, the users read (inherited).
    pub(crate) fn verwaltet() -> Liste {
        Liste {
            besitzer: Sid::administratoren(),
            eintraege: vec![
                Ace {
                    erlaubt: true,
                    flags: 0x10,
                    maske: 0x1f_01ff,
                    sid: Sid::system(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x10,
                    maske: 0x1f_01ff,
                    sid: Sid::administratoren(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x10,
                    maske: 0x12_00a9,
                    sid: sid("S-1-5-32-545"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x10,
                    maske: 0x12_00a9,
                    sid: sid("S-1-3-4"),
                },
            ],
        }
    }

    /// The list of a folder below `Program Files` as Windows gives it (measured form of `C:\\Program Files`).
    pub(crate) fn programme_liste() -> Liste {
        let ti = sid(super::laufdateien::TRUSTED_INSTALLER);
        Liste {
            besitzer: ti.clone(),
            eintraege: vec![
                Ace {
                    erlaubt: true,
                    flags: 0,
                    maske: 0x1f_01ff,
                    sid: ti.clone(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0x1000_0000,
                    sid: ti,
                },
                Ace {
                    erlaubt: true,
                    flags: 0,
                    maske: 0x1f_01ff,
                    sid: Sid::system(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0x1000_0000,
                    sid: Sid::system(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0,
                    maske: 0x1f_01ff,
                    sid: Sid::administratoren(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0x1000_0000,
                    sid: Sid::administratoren(),
                },
                Ace {
                    erlaubt: true,
                    flags: 0,
                    maske: 0x12_00a9,
                    sid: sid("S-1-5-32-545"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0xa000_0000,
                    sid: sid("S-1-5-32-545"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0x1000_0000,
                    sid: sid("S-1-3-0"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0,
                    maske: 0x12_00a9,
                    sid: sid("S-1-15-2-1"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0xa000_0000,
                    sid: sid("S-1-15-2-1"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0,
                    maske: 0x12_00a9,
                    sid: sid("S-1-15-2-2"),
                },
                Ace {
                    erlaubt: true,
                    flags: 0x0b,
                    maske: 0xa000_0000,
                    sid: sid("S-1-15-2-2"),
                },
            ],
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
        fn profil(&self, _person: &Sid) -> Result<String, Ende> {
            self.profil.clone()
        }
        fn windows_ordner(&self) -> Result<String, Ende> {
            self.windows.clone()
        }
        fn installation(&self) -> Result<String, Ende> {
            self.installation.clone()
        }
        fn vorlage_lesen(&self, pfad: &str) -> Result<(Vec<u8>, Liste), Ende> {
            self.gelesen.borrow_mut().push(format!("vorlage {pfad}"));
            self.vorlagen
                .iter()
                .find(|(p, _)| p == pfad)
                .map_or(Err(Ende::VorlageUnsicher), |(_, a)| a.clone())
        }
        fn harness_datei(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Ende> {
            self.gelesen
                .borrow_mut()
                .push(format!("harness.json {pfad} {}", person.text()));
            self.harness_datei.clone()
        }
        fn harness_ordner(&self, pfad: &str) -> Result<(String, Liste), Ende> {
            self.gelesen.borrow_mut().push(format!("harness {pfad}"));
            self.harness
                .iter()
                .find(|(p, _)| p == pfad)
                .map_or(Err(Ende::HarnessOrdner), |(_, a)| a.clone())
        }
        fn datei_anlegen(&self, pfad: &str, person: &Sid, bytes: &[u8]) -> Result<(), Ende> {
            self.dateien
                .borrow_mut()
                .push((pfad.to_owned(), person.text(), bytes.to_vec()));
            self.ablauf.borrow_mut().push(format!("datei {pfad}"));
            let name = pfad.rsplit('\\').next().unwrap_or_default();
            self.datei
                .iter()
                .find(|(n, _)| n == name)
                .map_or(Ok(()), |(_, a)| *a)
        }
        fn wurzel_eltern(
            &self,
            wurzeln: &[String],
            profil: &str,
        ) -> Result<Vec<(String, bool)>, Ende> {
            self.eltern_gefragt.borrow_mut().push((
                wurzeln.to_vec(),
                profil.to_owned(),
                self.ablauf.borrow().len(),
            ));
            self.eltern.clone()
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

    /// Without `--projektwurzel` nothing is made (decision of the orchestrator, 11.12.2026: own code, no file). alt: the call with
    /// the account alone made the two folders and ended with 0.
    #[test]
    fn laufordner_without_a_root_makes_nothing() {
        let s = Probe::gut();
        let e = rufe(&["laufordner", "anlegen", "beispiel"], &s);
        assert_eq!(e.rc, 64);
        assert_eq!(e.strom, Strom::Stderr);
        assert_eq!(e.zeilen, vec![Ende::ProjektwurzelFehlt.zeile()]);
        assert!(s.ablauf.borrow().is_empty() && s.gefragt.borrow().is_empty());
    }

    #[test]
    fn laufordner_success_prints_the_fixed_line() {
        let s = Probe::gut();
        let e = rufe(
            &[
                "laufordner",
                "anlegen",
                "beispiel",
                "--projektwurzel",
                "C:\\Projekte\\a",
            ],
            &s,
        );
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
            (Ende::ProjektwurzelFehlt, 64),
            (Ende::ProjektwurzelForm, 64),
            (Ende::ProfilFehlt, 69),
            (Ende::ProfilLang, 69),
            (Ende::VorlageUnsicher, 69),
            (Ende::VorlageForm, 69),
            (Ende::HarnessOrdner, 69),
            (Ende::Laufdatei, 69),
            (Ende::ElternGesperrt, 69),
            (Ende::ElternOrdner, 69),
            (Ende::HarnessFehlt, 69),
            (Ende::HarnessUnsicher, 69),
            (Ende::HarnessForm, 69),
            (Ende::Baustein(Baustein::Profil), 69),
            (Ende::Baustein(Baustein::Deskriptor), 69),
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
    fn the_errors_of_the_installation_have_their_end() {
        assert_eq!(
            installation_fehler(winsys::Fehler::Fehlt),
            Ende::PaketordnerFehlt
        );
        assert_eq!(
            installation_fehler(winsys::Fehler::Umgelenkt),
            Ende::PaketordnerUnsicher
        );
        assert_eq!(
            installation_fehler(winsys::Fehler::Art),
            Ende::PaketordnerUnsicher
        );
        assert_eq!(installation_fehler(winsys::Fehler::Form), Ende::OrtFremd);
        for f in [
            winsys::Fehler::System,
            winsys::Fehler::Os(5),
            winsys::Fehler::Volume,
            winsys::Fehler::Besteht,
        ] {
            assert_eq!(installation_fehler(f), Ende::System, "{f:?}");
        }
    }

    #[test]
    fn the_errors_of_profile_template_and_harness_folder_have_their_end() {
        use winsys::Fehler as F;
        assert_eq!(profil_fehler(F::ProfilFehlt), Ende::ProfilFehlt);
        for f in [F::Form, F::Umgelenkt, F::Fehlt, F::Art] {
            assert_eq!(profil_fehler(f), Ende::OrtFremd, "{f:?}");
            assert_eq!(harness_ordner_fehler(f), Ende::HarnessOrdner, "{f:?}");
        }
        for f in [F::Fehlt, F::Umgelenkt, F::Art] {
            assert_eq!(vorlage_fehler(f), Ende::VorlageUnsicher, "{f:?}");
        }
        for f in [F::Volume, F::Form] {
            assert_eq!(vorlage_fehler(f), Ende::OrtFremd, "{f:?}");
        }
        assert_eq!(harness_ordner_fehler(F::Volume), Ende::HarnessOrdner);
        for f in [F::System, F::Os(5)] {
            assert_eq!(profil_fehler(f), Ende::System, "{f:?}");
            assert_eq!(vorlage_fehler(f), Ende::System, "{f:?}");
            assert_eq!(harness_ordner_fehler(f), Ende::System, "{f:?}");
        }
    }

    /// The descriptor of winsys becomes the list of the pure judgement: a denying entry never counts as allowing.
    #[test]
    fn the_descriptor_becomes_the_list_of_the_judgement() {
        let sid = |t: &str| Sid::aus_text(t).expect("sid");
        let d = winsys::Deskriptor {
            besitzer: sid("S-1-5-32-544"),
            geschuetzt: false,
            eintraege: vec![
                winsys::Ace {
                    erlaubt: true,
                    verboten: false,
                    flags: 0x13,
                    maske: 0x001f_01ff,
                    sid: sid("S-1-5-18"),
                },
                winsys::Ace {
                    erlaubt: false,
                    verboten: true,
                    flags: 0,
                    maske: 0x2,
                    sid: sid("S-1-5-32-545"),
                },
            ],
        };
        let l = liste_aus(d);
        assert_eq!(l.besitzer, sid("S-1-5-32-544"));
        assert_eq!(l.eintraege.len(), 2);
        assert!(l.eintraege[0].erlaubt);
        assert_eq!(
            (l.eintraege[0].flags, l.eintraege[0].maske),
            (0x13, 0x001f_01ff)
        );
        assert!(!l.eintraege[1].erlaubt, "a denying entry stays denying");
        assert_eq!(l.eintraege[1].sid, sid("S-1-5-32-545"));
    }

    #[test]
    fn the_errors_of_the_file_of_the_harnesses_have_their_end() {
        assert_eq!(harness_fehler(winsys::Fehler::Fehlt), Ende::HarnessFehlt);
        for f in [
            winsys::Fehler::Umgelenkt,
            winsys::Fehler::Art,
            winsys::Fehler::Fremd,
            winsys::Fehler::Offen,
        ] {
            assert_eq!(harness_fehler(f), Ende::HarnessUnsicher, "{f:?}");
        }
        assert_eq!(harness_fehler(winsys::Fehler::Volume), Ende::OrtFremd);
        for f in [
            winsys::Fehler::System,
            winsys::Fehler::Os(5),
            winsys::Fehler::Form,
        ] {
            assert_eq!(harness_fehler(f), Ende::System, "{f:?}");
        }
    }

    /// Error 5 on a parent of a project root is the missing right of the administrator; a parent of another form has its own
    /// end; every other error, another number of the system included, is [`Ende::System`].
    #[test]
    fn the_errors_of_the_parents_of_the_roots_have_their_end() {
        assert_eq!(eltern_fehler(winsys::Fehler::Os(5)), Ende::ElternGesperrt);
        for f in [
            winsys::Fehler::Fehlt,
            winsys::Fehler::Umgelenkt,
            winsys::Fehler::Art,
        ] {
            assert_eq!(eltern_fehler(f), Ende::ElternOrdner, "{f:?}");
        }
        for f in [
            winsys::Fehler::Os(2),
            winsys::Fehler::Os(1307),
            winsys::Fehler::System,
            winsys::Fehler::Form,
            winsys::Fehler::Zurueckgelesen,
            winsys::Fehler::Fremd,
        ] {
            assert_eq!(eltern_fehler(f), Ende::System, "{f:?}");
        }
    }

    #[test]
    fn the_errors_of_an_existing_run_file_have_their_end() {
        for f in [
            winsys::Fehler::Umgelenkt,
            winsys::Fehler::Art,
            winsys::Fehler::Fremd,
            winsys::Fehler::Offen,
            winsys::Fehler::Fehlt,
        ] {
            assert_eq!(laufdatei_fehler(f), Ende::Laufdatei, "{f:?}");
        }
        assert_eq!(laufdatei_fehler(winsys::Fehler::Volume), Ende::OrtFremd);
        for f in [
            winsys::Fehler::System,
            winsys::Fehler::Os(5),
            winsys::Fehler::Form,
        ] {
            assert_eq!(laufdatei_fehler(f), Ende::System, "{f:?}");
        }
    }

    /// Outside Windows the steps of the run files end fail closed with [`Ende::System`]; no file is made.
    #[cfg(not(windows))]
    #[test]
    fn outside_windows_the_real_machine_makes_no_run_file() {
        let sid = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid");
        assert_eq!(
            Echt.datei_anlegen(
                "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001\\lauf.json",
                &sid,
                b"{}"
            ),
            Err(Ende::System)
        );
        if !cfg!(windows) {
            assert_eq!(Echt.profil(&sid), Err(Ende::System));
            assert_eq!(
                Echt.vorlage_lesen("C:\\Program Files\\agent-workbench\\vorlage\\lauf\\lauf.json"),
                Err(Ende::System)
            );
            assert_eq!(
                Echt.harness_ordner("C:\\Program Files\\nodejs"),
                Err(Ende::System)
            );
            assert_eq!(
                Echt.harness_datei(
                    "C:\\ProgramData\\agent-workbench\\admin\\harness.json",
                    &sid
                ),
                Err(Ende::System)
            );
            assert_eq!(Echt.windows_ordner(), Err(Ende::System));
            // the program of the test is no `bin\wb.exe`
            assert_eq!(Echt.installation(), Err(Ende::OrtFremd));
        }
    }

    #[test]
    fn the_real_machine_collects_the_runtime_for_pruefen() {
        let ergebnis = plattform::sys::laufzeit_pruefen();
        let lage = Echt.pruef_lage();
        assert_eq!(lage.laufzeit, pruefen::laufzeit_aus(&ergebnis));
        // Under Windows the states of the services, the filters and the package depend on the machine; the readers have their own
        // tests (`sammeln_win`). Outside Windows nothing can be read: every check is red.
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
        // the call with a project root (decision of the orchestrator, 11.12.2026); alt: the account alone
        let fall = |s: &Probe, konto: &str| {
            rufe(
                &[
                    "laufordner",
                    "anlegen",
                    konto,
                    "--projektwurzel",
                    "C:\\Projekte\\a",
                ],
                s,
            )
        };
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

        // 73 only when both folders (and the four run files) exist; a run folder alone that exists is no end (its counter-check)
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        s.protokoll = Err(Ende::Besteht);
        s.datei = ["lauf.json", "vorgabe.json", "einschluss.json", "kern.json"]
            .iter()
            .map(|n| ((*n).to_owned(), Err(Ende::Besteht)))
            .collect();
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

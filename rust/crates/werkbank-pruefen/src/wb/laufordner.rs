//! `wb laufordner anlegen <konto>` (contract `rust/spec/paket`, section "Das Programm wb unter Windows"; decision of the
//! orchestrator, 01.12.2026): an administrator makes the folder `%ProgramData%\agent-workbench\lauf\<SID>\` of one person. The
//! MSI makes only the folders `lauf\` and `protokoll\` below `%ProgramData%\agent-workbench\`; `wb` never makes a folder above
//! the folders of the person.
//!
//! Order of the steps, each one ends the call with its fixed code: the form of the argument, the elevation of the process
//! (`winsys::erhoeht`), the SID of the person (`winsys::konto_person` for a name, `winsys::sid_person` for a SID in text form),
//! the folder `%ProgramData%`, the two paths, the level `%ProgramData%\agent-workbench` (`winsys::eltern_oeffnen`), the creation of
//! the run folder (`winsys::verwaltet_anlegen_mit_leser`) and then, in the same elevated call, of the log folder
//! `%ProgramData%\agent-workbench\protokoll\<SID>\` (decision of the orchestrator, 05.12.2026): there the person may write
//! lines but not change the list. Each of the two folders is made on its own and never written over. The call ends with
//! [`Ende::Besteht`] only when both exist already; a folder that exists is left as it is, and the other one is still made, so a
//! person whose run folder is older than the log folder gets it with the next call.
//!
//! The call of the program is `wb laufordner anlegen <konto> --projektwurzel <pfad> … [--ca-zulassung <wert>]`
//! ([`anlegen_mit_dateien`]; decisions of the orchestrator, 11.12.2026, OPEN 40): after the two folders it writes the three run
//! files from the templates of the installation ([`super::laufdateien`]). Without `--projektwurzel` nothing is made.

use super::laufdateien::{self, Werte};
use super::{Ende, System};
use winsys::Sid;

/// The longest account name that is passed to the system (`UNLEN` is 256; a domain prefix may stand before it).
const KONTO_MAX: usize = 256;

/// Whether `text` is a SID in its text form (it starts with `S-` or `s-`). Such an argument is never looked up as a name.
#[must_use]
pub fn ist_sid_text(text: &str) -> bool {
    text.starts_with("S-") || text.starts_with("s-")
}

/// Whether `konto` may be passed to the system as an account name: 1 to [`KONTO_MAX`] bytes, no control character, no NUL.
#[must_use]
pub fn konto_form(konto: &str) -> bool {
    !konto.is_empty() && konto.len() <= KONTO_MAX && !konto.chars().any(char::is_control)
}

/// Whether `sid` has the form of the account of a person: `S-1-5-21-<a>-<b>-<c>-<rid>` with `rid` at least 1000, or an account
/// of Entra ID `S-1-12-1-<a>-<b>-<c>-<d>` (the rule of [`super::person_form::ist_person`], decision of the orchestrator,
/// 16.12.2026; alt: only the first form). The form does not tell a user from a group of the domain; the kind of the account comes
/// from [`System::konto_person`] for a name and from [`System::sid_person`] for a SID, and this form is checked in addition (fail
/// closed: the built-in account `Administrator` is no person).
#[must_use]
pub fn person_form(sid: &Sid) -> bool {
    super::person_form::ist_person(sid)
}

/// The level `<programmdaten>\agent-workbench` above the run folders. `None` when the result is not a Windows path of the
/// contract (`winsys::windows_pfad`).
#[must_use]
pub fn ebene(programmdaten: &str) -> Option<String> {
    let basis = programmdaten.strip_suffix('\\').unwrap_or(programmdaten);
    let p = format!("{basis}\\agent-workbench");
    winsys::windows_pfad(&p).then_some(p)
}

/// The path `<programmdaten>\agent-workbench\lauf\<SID>` of the person `sid`. `None` when the result is not a Windows path of
/// the contract (`winsys::windows_pfad`).
#[must_use]
pub fn pfad(programmdaten: &str, sid: &Sid) -> Option<String> {
    let p = format!("{}\\lauf\\{}", ebene(programmdaten)?, sid.text());
    winsys::windows_pfad(&p).then_some(p)
}

/// The path `<programmdaten>\agent-workbench\protokoll\<SID>` of the log folder of the person `sid`, next to the run folder
/// ([`pfad`]). `None` when the result is not a Windows path of the contract (`winsys::windows_pfad`).
#[must_use]
pub fn protokoll_pfad(programmdaten: &str, sid: &Sid) -> Option<String> {
    let p = format!("{}\\protokoll\\{}", ebene(programmdaten)?, sid.text());
    winsys::windows_pfad(&p).then_some(p)
}

/// The SID of the argument. A SID in text form is read without the system and checked in its form ([`person_form`]); only then
/// the system judges its kind through [`System::sid_person`]. A name is looked up through [`System::konto_person`], which takes
/// only a user, and its SID is checked in its form. Both ways take only a user (decision of the orchestrator, 01.12.2026).
///
/// # Errors
/// [`Ende::Aufruf`] for a name without [`konto_form`]; [`Ende::KeinePerson`] for a SID text without a valid form or without
/// [`person_form`], also for a looked-up account; the errors of [`System::konto_person`] and [`System::sid_person`].
pub fn person(konto: &str, system: &impl System) -> Result<Sid, Ende> {
    if ist_sid_text(konto) {
        let sid = Sid::aus_text(&konto.to_ascii_uppercase()).map_err(|_| Ende::KeinePerson)?;
        if !person_form(&sid) {
            return Err(Ende::KeinePerson);
        }
        system.sid_person(&sid)?;
        return Ok(sid);
    }
    if !konto_form(konto) {
        return Err(Ende::Aufruf);
    }
    let sid = system.konto_person(konto)?;
    if person_form(&sid) {
        Ok(sid)
    } else {
        Err(Ende::KeinePerson)
    }
}

/// The whole subcommand for the argument `konto`.
///
/// # Errors
/// [`Ende::Aufruf`] for an argument without form (before anything else); [`Ende::NichtErhoeht`] or the error of
/// [`System::erhoeht`]; the errors of [`person`]; the errors of [`System::programmdaten`], and [`Ende::OrtFremd`] when the level or
/// the path has no valid form (decision of the orchestrator, 02.12.2026; alt: [`Ende::System`]); the errors of
/// [`System::ebene_pruefen`] for the level [`ebene`] (decision of the orchestrator, 01.12.2026: every user of the level checks it,
/// fail closed); the errors of [`System::laufordner_anlegen`]; then the errors of [`System::protokollordner_anlegen`], also
/// [`Ende::Baustein`] while `winsys` has no call for it (the run folder is made by then).
pub fn anlegen(konto: &str, system: &impl System) -> Result<(), Ende> {
    match ordner(konto, system)? {
        (_, _, true) => Err(Ende::Besteht),
        _ => Ok(()),
    }
}

/// The steps of [`anlegen`]: the SID of the person, the folder `%ProgramData%`, and whether both folders existed already.
fn ordner(konto: &str, system: &impl System) -> Result<(Sid, String, bool), Ende> {
    if !ist_sid_text(konto) && !konto_form(konto) {
        return Err(Ende::Aufruf);
    }
    if !system.erhoeht()? {
        return Err(Ende::NichtErhoeht);
    }
    let sid = person(konto, system)?;
    let basis = system.programmdaten()?;
    let oben = ebene(&basis).ok_or(Ende::OrtFremd)?;
    let ziel = pfad(&basis, &sid).ok_or(Ende::OrtFremd)?;
    let protokoll = protokoll_pfad(&basis, &sid).ok_or(Ende::OrtFremd)?;
    system.ebene_pruefen(&oben)?;
    let lauf_besteht = match system.laufordner_anlegen(&ziel, &sid) {
        Ok(()) => false,
        Err(Ende::Besteht) => true,
        Err(e) => return Err(e),
    };
    match (
        system.protokollordner_anlegen(&protokoll, &sid),
        lauf_besteht,
    ) {
        // both exist already: the call ends with 73
        (Err(Ende::Besteht), true) => Ok((sid, basis, true)),
        // one of the two is new: made, the call ends with 0
        (Ok(()) | Err(Ende::Besteht), _) => Ok((sid, basis, false)),
        (Err(e), _) => Err(e),
    }
}

/// The whole subcommand with the three run files (package contract, section "Laufordner einer Person", step 6; OPEN 40). The
/// arguments `argumente` are those after `laufordner anlegen` ([`laufdateien::aufruf`]). Order, each step ends the call with its
/// code:
///
/// 1. The form of the call, before anything else ([`laufdateien::aufruf`]).
/// 2. The two folders as [`anlegen`] makes them.
/// 3. The profile of the person ([`System::profil`]), the folder of Windows and the folder of the installation (canonical).
/// 4. The two templates, each with its list judged ([`laufdateien::verwaltung_urteil`], else [`Ende::VorlageUnsicher`]), and the
///    form of the template of `lauf.json`.
/// 5. The file of the harnesses `admin\harness.json` ([`System::harness_datei`], [`laufdateien::harness_datei`]) and each folder
///    it names ([`laufdateien::harness_urteil`], else [`Ende::HarnessOrdner`]).
/// 6. The bytes of the four files; only then `lauf.json`, `vorgabe.json`, `einschluss.json` and `kern.json` (the start file of the
///    core service of the person, [`laufdateien::kern_json`]) are made, in this order. A file that exists is left as it is; the
///    others are still made. alt: three files, without `kern.json`.
///
/// 7. The entry `(RA,S)` of the capability on every parent of each project root outside `C:\`, `C:\Users` and the profile of
///    the person, only where it is missing ([`System::wurzel_eltern`]; contract windows-einschluss, addendum "Elternordner einer
///    Projektwurzel"; decision of the orchestrator, 12.12.2026). The person cannot write it there, and step 6d of `lauf` needs
///    it. A missing right ends the call with [`Ende::ElternGesperrt`] before any entry is changed; the files of step 6 stay, and
///    the next call writes the entries.
///
/// So every end before step 6 leaves no file. The call ends with [`Ende::Besteht`] only when both folders and all four files
/// existed already and every entry of step 7 stood already. On success it returns one line per parent of step 7
/// ([`eltern_zeile`]).
///
/// # Errors
/// The ends of each step.
pub fn anlegen_mit_dateien(argumente: &[&str], system: &impl System) -> Result<Vec<String>, Ende> {
    let aufruf = laufdateien::aufruf(argumente)?;
    let (sid, basis, ordner_bestehen) = ordner(&aufruf.konto, system)?;
    let profil = system.profil(&sid)?;
    let werte = Werte {
        daten: laufdateien::daten(&profil).ok_or(Ende::OrtFremd)?,
        protokoll: protokoll_pfad(&basis, &sid).ok_or(Ende::OrtFremd)?,
        windows: system.windows_ordner()?,
        installation: system.installation()?,
    };
    let mut vorlagen = Vec::new();
    for name in ["lauf.json", "vorgabe.json"] {
        let (bytes, liste) =
            system.vorlage_lesen(&laufdateien::vorlage_pfad(&werte.installation, name))?;
        if !laufdateien::verwaltung_urteil(&liste) {
            return Err(Ende::VorlageUnsicher);
        }
        vorlagen.push(bytes);
    }
    let vorlage = laufdateien::lauf_vorlage(&vorlagen[0], &werte)?;
    let oben = ebene(&basis).ok_or(Ende::OrtFremd)?;
    let harness = laufdateien::harness_datei(
        &system.harness_datei(&format!("{oben}\\{}", laufdateien::HARNESS_DATEI), &sid)?,
        &werte.installation,
    )?;
    let mut programmordner = laufdateien::programmordner(&werte.installation);
    for h in &harness.ordner {
        let (kanonisch, liste) = system.harness_ordner(h)?;
        if !laufdateien::harness_urteil(&liste) {
            return Err(Ende::HarnessOrdner);
        }
        programmordner.push(kanonisch);
    }
    let bytes = [
        laufdateien::lauf_json(&vorlage, aufruf.ca, &harness, &programmordner)?,
        laufdateien::vorgabe_json(&vorlagen[1])?,
        laufdateien::einschluss_json(&aufruf.projektwurzeln, &programmordner)?,
        laufdateien::kern_json(&vorlage, &sid, &werte)?,
    ];
    let ziel = pfad(&basis, &sid).ok_or(Ende::OrtFremd)?;
    let mut alles_bestand = ordner_bestehen;
    for (name, inhalt) in laufdateien::DATEIEN.iter().zip(&bytes) {
        match system.datei_anlegen(&format!("{ziel}\\{name}"), &sid, inhalt) {
            Ok(()) => alles_bestand = false,
            Err(Ende::Besteht) => {}
            Err(e) => return Err(e),
        }
    }
    let eltern = system.wurzel_eltern(&aufruf.projektwurzeln, &profil)?;
    if alles_bestand && eltern.iter().all(|(_, neu)| !neu) {
        Err(Ende::Besteht)
    } else {
        Ok(eltern
            .iter()
            .map(|(p, neu)| eltern_zeile(p, *neu))
            .collect())
    }
}

/// The line of one parent of step 7 of [`anlegen_mit_dateien`] on stdout: `wb.elternordner_gesetzt: <pfad>` when its entry was
/// written now, `wb.elternordner_bestand: <pfad>` when it stood already.
#[must_use]
pub fn eltern_zeile(pfad: &str, neu: bool) -> String {
    if neu {
        format!("wb.elternordner_gesetzt: {pfad}")
    } else {
        format!("wb.elternordner_bestand: {pfad}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::probe::Probe;
    use super::*;

    fn sid(t: &str) -> Sid {
        Sid::aus_text(t).expect("sid")
    }

    #[test]
    fn a_person_has_the_form_of_a_local_or_domain_account() {
        assert!(person_form(&sid("S-1-5-21-1-2-3-1000")));
        assert!(person_form(&sid(
            "S-1-5-21-3623811015-3361044348-30300820-1013"
        )));
        for t in [
            "S-1-5-18",
            "S-1-5-32-544",
            "S-1-5-21-1-2-3-500",
            "S-1-5-21-1-2-3-999",
            "S-1-5-21-1-2-1001",
            "S-1-5-21-1-2-3-4-1001",
            "S-1-5-22-1-2-3-1001",
            "S-1-16-21-1-2-3-1001",
            "S-1-15-2-1-2-3-4-5-6-7",
        ] {
            assert!(!person_form(&sid(t)), "{t}");
        }
    }

    #[test]
    fn the_path_lies_below_programdata() {
        let s = sid("S-1-5-21-1-2-3-1001");
        let erwartet = "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001";
        assert_eq!(pfad("C:\\ProgramData", &s).as_deref(), Some(erwartet));
        assert_eq!(pfad("C:\\ProgramData\\", &s).as_deref(), Some(erwartet));
        assert_eq!(
            pfad("D:\\Daten\\ProgramData", &s).as_deref(),
            Some("D:\\Daten\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001")
        );
        for basis in [
            "",
            "ProgramData",
            "\\\\server\\freigabe",
            "\\\\?\\C:\\ProgramData",
            "/heim/beispiel",
        ] {
            assert_eq!(pfad(basis, &s), None, "{basis}");
        }
    }

    #[test]
    fn account_names_need_a_form() {
        assert!(konto_form("beispiel"));
        assert!(konto_form("BEISPIEL\\person"));
        assert!(konto_form(&"a".repeat(256)));
        assert!(!konto_form(""));
        assert!(!konto_form(&"a".repeat(257)));
        assert!(!konto_form("bei\0spiel"));
        assert!(!konto_form("bei\nspiel"));
    }

    #[test]
    fn a_sid_text_is_read_in_its_form_and_judged_by_the_system() {
        let s = Probe::gut();
        assert_eq!(
            person("S-1-5-21-7-8-9-1002", &s),
            Ok(sid("S-1-5-21-7-8-9-1002"))
        );
        assert_eq!(
            person("s-1-5-21-7-8-9-1002", &s),
            Ok(sid("S-1-5-21-7-8-9-1002"))
        );
        // never looked up as a name; the system judges the SID itself
        assert!(s.gefragt.borrow().is_empty());
        assert_eq!(
            s.sid_gefragt.borrow().as_slice(),
            &[
                "S-1-5-21-7-8-9-1002".to_owned(),
                "S-1-5-21-7-8-9-1002".to_owned()
            ]
        );
        // a text without the form of a person never reaches the system
        let s = Probe::gut();
        for t in [
            "S-1-5-21-01-2-3-1001",
            "S-1-5-21-x",
            "S-",
            "S-1-5-32-544",
            "S-1-5-21-1-2-3-500",
        ] {
            assert_eq!(person(t, &s), Err(Ende::KeinePerson), "{t}");
        }
        assert!(s.gefragt.borrow().is_empty() && s.sid_gefragt.borrow().is_empty());
    }

    /// A SID with the form of a person that the system names no user (such as a group of the domain), or whose kind the system
    /// cannot tell, is refused.
    #[test]
    fn a_sid_the_system_does_not_name_a_user_is_refused() {
        let mut s = Probe::gut();
        for e in [Ende::KeinePerson, Ende::KontoNichtPruefbar, Ende::System] {
            s.sid = Err(e);
            assert_eq!(person("S-1-5-21-1-2-3-1001", &s), Err(e), "{e:?}");
        }
    }

    #[test]
    fn a_name_is_looked_up_and_its_sid_checked() {
        let mut s = Probe::gut();
        assert_eq!(person("beispiel", &s), Ok(sid("S-1-5-21-1-2-3-1001")));
        assert_eq!(s.gefragt.borrow().as_slice(), &["beispiel".to_owned()]);
        s.konto = Ok(Sid::administratoren());
        assert_eq!(person("Administratoren", &s), Err(Ende::KeinePerson));
        // a user that the system names so, but a built-in account below 1000: the form refuses it in addition
        s.konto = Ok(sid("S-1-5-21-1-2-3-500"));
        assert_eq!(person("Administrator", &s), Err(Ende::KeinePerson));
        s.konto = Err(Ende::KeinePerson);
        assert_eq!(person("Benutzer", &s), Err(Ende::KeinePerson));
        s.konto = Err(Ende::KontoUnbekannt);
        assert_eq!(person("niemand", &s), Err(Ende::KontoUnbekannt));
        assert_eq!(person("", &s), Err(Ende::Aufruf));
    }

    #[test]
    fn without_elevation_nothing_is_looked_up_or_made() {
        let mut s = Probe::gut();
        s.erhoeht = Ok(false);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::NichtErhoeht));
        s.erhoeht = Err(Ende::System);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::System));
        assert!(s.gefragt.borrow().is_empty());
        assert!(s.angelegt.borrow().is_empty());
    }

    #[test]
    fn an_argument_without_form_ends_before_the_elevation() {
        let mut s = Probe::gut();
        s.erhoeht = Ok(false);
        assert_eq!(anlegen("", &s), Err(Ende::Aufruf));
        assert_eq!(anlegen("a\tb", &s), Err(Ende::Aufruf));
    }

    #[test]
    fn each_later_step_keeps_its_code() {
        let mut s = Probe::gut();
        s.konto = Err(Ende::KontoUnbekannt);
        assert_eq!(anlegen("niemand", &s), Err(Ende::KontoUnbekannt));

        for e in [Ende::System, Ende::OrtFremd] {
            let mut s = Probe::gut();
            s.programmdaten = Err(e);
            assert_eq!(anlegen("beispiel", &s), Err(e));
            assert!(s.ebene_gefragt.borrow().is_empty());
            assert!(s.angelegt.borrow().is_empty());
        }

        // a place without the form of the contract (a share) is a foreign place (decision of the orchestrator, 02.12.2026)
        let mut s = Probe::gut();
        s.programmdaten = Ok("\\\\server\\freigabe".to_owned());
        assert_eq!(anlegen("beispiel", &s), Err(Ende::OrtFremd));
        assert!(s.angelegt.borrow().is_empty());

        let mut s = Probe::gut();
        s.sid = Err(Ende::KontoNichtPruefbar);
        assert_eq!(
            anlegen("S-1-5-21-1-2-3-1001", &s),
            Err(Ende::KontoNichtPruefbar)
        );
        assert!(s.angelegt.borrow().is_empty());

        for e in [
            Ende::System,
            Ende::PaketordnerFehlt,
            Ende::PaketordnerUnsicher,
            Ende::OrtFremd,
        ] {
            let mut s = Probe::gut();
            s.anlegen = Err(e);
            assert_eq!(anlegen("S-1-5-21-1-2-3-1001", &s), Err(e));
            assert_eq!(s.angelegt.borrow().len(), 1);
        }
        // a run folder that exists is no end of the call (the log folder is then made, see `an_existing_folder_does_not_stop_…`)
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        assert_eq!(anlegen("S-1-5-21-1-2-3-1001", &s), Ok(()));

        // the level is checked after the path and before the creation; each refusal makes nothing
        for e in [
            Ende::PaketordnerUnsicher,
            Ende::PaketordnerFehlt,
            Ende::OrtFremd,
            Ende::System,
        ] {
            let mut s = Probe::gut();
            s.ebene = Err(e);
            assert_eq!(anlegen("S-1-5-21-1-2-3-1001", &s), Err(e));
            assert_eq!(s.ebene_gefragt.borrow().len(), 1);
            assert!(s.angelegt.borrow().is_empty());
        }

        // without a path of the contract the level is not checked either
        let mut s = Probe::gut();
        s.programmdaten = Ok("\\\\server\\freigabe".to_owned());
        assert_eq!(anlegen("beispiel", &s), Err(Ende::OrtFremd));
        assert!(s.ebene_gefragt.borrow().is_empty());
    }

    #[test]
    fn the_log_folder_lies_next_to_the_run_folder() {
        let s = sid("S-1-5-21-1-2-3-1001");
        assert_eq!(
            protokoll_pfad("C:\\ProgramData", &s).as_deref(),
            Some("C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001")
        );
        assert_eq!(
            protokoll_pfad("C:\\ProgramData\\", &s),
            protokoll_pfad("C:\\ProgramData", &s)
        );
        // the same level, the same SID, another folder than the run folder
        let lauf = pfad("C:\\ProgramData", &s).expect("run folder");
        let prot = protokoll_pfad("C:\\ProgramData", &s).expect("log folder");
        assert_ne!(lauf, prot);
        assert_eq!(
            lauf.rsplit_once('\\').map(|x| x.1),
            prot.rsplit_once('\\').map(|x| x.1)
        );
        assert_eq!(
            lauf.rsplit_once("\\lauf\\").map(|x| x.0),
            prot.rsplit_once("\\protokoll\\").map(|x| x.0)
        );
        for basis in ["", "ProgramData", "\\\\server\\freigabe", "/heim/beispiel"] {
            assert_eq!(protokoll_pfad(basis, &s), None, "{basis}");
        }
    }

    /// Both folders are made in one call, the run folder first and the log folder second, for the same SID, below the same level,
    /// and the level is checked once, before the first creation.
    #[test]
    fn both_folders_are_made_in_one_elevated_call_in_this_order() {
        let s = Probe::gut();
        assert_eq!(anlegen("beispiel", &s), Ok(()));
        let id = "S-1-5-21-1-2-3-1001".to_owned();
        assert_eq!(
            s.angelegt.borrow().as_slice(),
            &[(
                "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001".to_owned(),
                id.clone()
            )]
        );
        assert_eq!(
            s.protokoll_angelegt.borrow().as_slice(),
            &[(
                "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001".to_owned(),
                id
            )]
        );
        assert_eq!(
            s.ablauf.borrow().as_slice(),
            &[
                "lauf C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001".to_owned(),
                "protokoll C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001"
                    .to_owned()
            ]
        );
        assert_eq!(s.ebene_gefragt.borrow().len(), 1);
    }

    /// The log folder is made only after the run folder; a refusal before or at the run folder makes no log folder. Counter-check
    /// to the test above: every end before the second creation leaves the list of log folders empty.
    #[test]
    fn no_log_folder_is_made_when_an_earlier_step_ends_the_call() {
        for e in [
            Ende::System,
            Ende::PaketordnerFehlt,
            Ende::PaketordnerUnsicher,
            Ende::OrtFremd,
        ] {
            let mut s = Probe::gut();
            s.anlegen = Err(e);
            assert_eq!(anlegen("beispiel", &s), Err(e), "{e:?}");
            assert!(s.protokoll_angelegt.borrow().is_empty(), "{e:?}");
        }
        let mut s = Probe::gut();
        s.ebene = Err(Ende::PaketordnerUnsicher);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::PaketordnerUnsicher));
        assert!(s.angelegt.borrow().is_empty() && s.protokoll_angelegt.borrow().is_empty());
        let mut s = Probe::gut();
        s.erhoeht = Ok(false);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::NichtErhoeht));
        assert!(s.protokoll_angelegt.borrow().is_empty());
        let mut s = Probe::gut();
        s.programmdaten = Ok("\\\\server\\freigabe".to_owned());
        assert_eq!(anlegen("beispiel", &s), Err(Ende::OrtFremd));
        assert!(s.protokoll_angelegt.borrow().is_empty() && s.ebene_gefragt.borrow().is_empty());
    }

    /// Every end of the creation of the log folder is the end of the call, with its code; the run folder was made by then.
    #[test]
    fn each_end_of_the_log_folder_keeps_its_code() {
        for e in [
            Ende::Protokollordner,
            Ende::PaketordnerUnsicher,
            Ende::OrtFremd,
            Ende::System,
        ] {
            let mut s = Probe::gut();
            s.protokoll = Err(e);
            assert_eq!(anlegen("beispiel", &s), Err(e), "{e:?}");
            assert_eq!(
                s.angelegt.borrow().len(),
                1,
                "{e:?}: the run folder is made first"
            );
            assert_eq!(s.protokoll_angelegt.borrow().len(), 1, "{e:?}");
        }
    }

    /// An existing folder is left as it is and never written over; the call ends with `Besteht` only when both exist already.
    #[test]
    fn an_existing_folder_does_not_stop_the_other_one() {
        // both exist: 73
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        s.protokoll = Err(Ende::Besteht);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::Besteht));
        assert_eq!(s.angelegt.borrow().len(), 1);
        assert_eq!(s.protokoll_angelegt.borrow().len(), 1);
        // the run folder exists, the log folder is new (a run folder from before the log folder): made, the call ends with 0
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        assert_eq!(anlegen("beispiel", &s), Ok(()));
        assert_eq!(s.protokoll_angelegt.borrow().len(), 1);
        // the log folder exists, the run folder is new: 0
        let mut s = Probe::gut();
        s.protokoll = Err(Ende::Besteht);
        assert_eq!(anlegen("beispiel", &s), Ok(()));
        // counter-check: a run folder that exists is no end of the call when the log folder then fails
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        s.protokoll = Err(Ende::Protokollordner);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::Protokollordner));
    }

    #[test]
    fn the_level_lies_above_the_run_folders() {
        assert_eq!(
            ebene("C:\\ProgramData").as_deref(),
            Some("C:\\ProgramData\\agent-workbench")
        );
        assert_eq!(
            ebene("C:\\ProgramData\\").as_deref(),
            Some("C:\\ProgramData\\agent-workbench")
        );
        let s = sid("S-1-5-21-1-2-3-1001");
        let p = pfad("C:\\ProgramData", &s).expect("path");
        assert!(p.starts_with(&format!("{}\\", ebene("C:\\ProgramData").expect("level"))));
        for basis in ["", "ProgramData", "\\\\server\\freigabe", "/heim/beispiel"] {
            assert_eq!(ebene(basis), None, "{basis}");
        }
    }

    // ---- the three run files (OPEN 40; decisions of the orchestrator, 11.12.2026) ----------------------------------------------

    use super::super::laufdateien::{Ace, Liste};
    use super::super::probe::{HARNESS, INSTALLATION, programme_liste, verwaltet};

    const LAUF: &str = "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001";
    const WURZEL: [&str; 3] = ["beispiel", "--projektwurzel", "C:\\Projekte\\a"];

    fn json(b: &[u8]) -> serde_json::Value {
        serde_json::from_slice(b).expect("json")
    }

    fn vorlage(name: &str) -> String {
        format!("{INSTALLATION}\\vorlage\\lauf\\{name}")
    }

    #[test]
    fn the_four_files_are_made_after_the_folders_for_the_person() {
        let s = Probe::gut();
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Ok(Vec::new()));
        assert_eq!(
            s.ablauf.borrow().as_slice(),
            &[
                format!("lauf {LAUF}"),
                "protokoll C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001"
                    .to_owned(),
                format!("datei {LAUF}\\lauf.json"),
                format!("datei {LAUF}\\vorgabe.json"),
                format!("datei {LAUF}\\einschluss.json"),
                format!("datei {LAUF}\\kern.json"),
            ]
        );
        assert_eq!(
            s.gelesen.borrow().as_slice(),
            &[
                format!("vorlage {}", vorlage("lauf.json")),
                format!("vorlage {}", vorlage("vorgabe.json")),
                "harness.json C:\\ProgramData\\agent-workbench\\admin\\harness.json S-1-5-21-1-2-3-1001".to_owned(),
                format!("harness {HARNESS}"),
            ]
        );
        let d = s.dateien.borrow();
        assert!(d.iter().all(|(_, sid, _)| sid == "S-1-5-21-1-2-3-1001"));
        let lauf = json(&d[0].2);
        let mut ordner = laufdateien::programmordner(INSTALLATION);
        ordner.push(HARNESS.to_owned());
        assert_eq!(lauf["programmordner"], serde_json::json!(ordner));
        assert_eq!(lauf["ca_zulassung"], "offen");
        assert_eq!(
            lauf["protokoll"],
            "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001"
        );
        assert_eq!(
            lauf["vault"],
            "C:\\Users\\beispiel\\AppData\\Local\\agent-workbench\\vault"
        );
        assert_eq!(d[1].2, super::super::probe::VORGABE_VORLAGE.as_bytes());
        let einschluss = json(&d[2].2);
        assert_eq!(einschluss["programmordner"], serde_json::json!(ordner));
        assert_eq!(
            einschluss["projektwurzeln"],
            serde_json::json!(["C:\\Projekte\\a"])
        );
        assert_eq!(einschluss["shell"], "powershell");
        assert_eq!(
            lauf["harness"]["copilot"],
            "C:\\Program Files\\nodejs\\node_modules\\@github\\copilot\\index.js"
        );
    }

    /// The file of the harnesses: missing, unsafe or of another form ends the call with its own code, and no file is made.
    #[test]
    fn without_a_valid_file_of_the_harnesses_no_file_is_made() {
        for (antwort, e) in [
            (Err(Ende::HarnessFehlt), Ende::HarnessFehlt),
            (Err(Ende::HarnessUnsicher), Ende::HarnessUnsicher),
            (Err(Ende::OrtFremd), Ende::OrtFremd),
            (Ok(b"{}".to_vec()), Ende::HarnessForm),
        ] {
            let mut s = Probe::gut();
            s.harness_datei = antwort;
            assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(e), "{e:?}");
            assert!(s.dateien.borrow().is_empty(), "{e:?}");
            assert!(
                !s.gelesen
                    .borrow()
                    .iter()
                    .any(|g| g.starts_with("harness C:")),
                "{e:?}: no folder checked"
            );
        }
    }

    #[test]
    fn only_the_option_allows_the_ca() {
        let s = Probe::gut();
        let mut a = WURZEL.to_vec();
        a.extend(["--ca-zulassung", "zugelassen"]);
        assert_eq!(anlegen_mit_dateien(&a, &s), Ok(Vec::new()));
        assert_eq!(json(&s.dateien.borrow()[0].2)["ca_zulassung"], "zugelassen");
    }

    /// The folder of the harness is written in the spelling of its final path, in both files.
    #[test]
    fn the_harness_folder_is_written_canonical() {
        let mut s = Probe::gut();
        let kanonisch = "C:\\Program Files\\NodeJS\\node_modules\\@github\\copilot".to_owned();
        s.harness = vec![(
            HARNESS.to_owned(),
            Ok((kanonisch.clone(), programme_liste())),
        )];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Ok(Vec::new()));
        let d = s.dateien.borrow();
        assert_eq!(json(&d[0].2)["programmordner"][5], kanonisch.as_str());
        assert_eq!(json(&d[2].2)["programmordner"][5], kanonisch.as_str());
    }

    /// Every end before the files leaves no file; the ends of the call itself leave nothing at all.
    #[test]
    fn every_end_before_the_files_makes_no_file() {
        let s = Probe::gut();
        assert_eq!(
            anlegen_mit_dateien(&["beispiel"], &s),
            Err(Ende::ProjektwurzelFehlt)
        );
        assert!(s.ablauf.borrow().is_empty() && s.gefragt.borrow().is_empty());
        let mut s = Probe::gut();
        s.erhoeht = Ok(false);
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::NichtErhoeht));
        assert!(s.ablauf.borrow().is_empty());
        for (s, e) in fruehe_enden() {
            assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(e), "{e:?}");
            assert!(s.dateien.borrow().is_empty(), "{e:?}");
            // the folders were made before
            assert_eq!(s.angelegt.borrow().len(), 1, "{e:?}");
        }
    }

    /// The machines of the ends after the folders and before the files, each with its end.
    fn fruehe_enden() -> Vec<(Probe, Ende)> {
        let profil_weg = |e: Ende| {
            let mut s = Probe::gut();
            s.profil = Err(e);
            s
        };
        vec![
            (profil_weg(Ende::ProfilFehlt), Ende::ProfilFehlt),
            (
                profil_weg(Ende::Baustein(super::super::Baustein::Profil)),
                Ende::Baustein(super::super::Baustein::Profil),
            ),
            (
                {
                    let mut s = Probe::gut();
                    s.profil = Ok("\\\\server\\profil".to_owned());
                    s
                },
                Ende::OrtFremd,
            ),
            (
                {
                    let mut s = Probe::gut();
                    s.windows = Err(Ende::OrtFremd);
                    s
                },
                Ende::OrtFremd,
            ),
            (
                {
                    let mut s = Probe::gut();
                    s.installation = Err(Ende::PaketordnerUnsicher);
                    s
                },
                Ende::PaketordnerUnsicher,
            ),
            (
                {
                    let mut s = Probe::gut();
                    drop(s.vorlagen.remove(1));
                    s
                },
                Ende::VorlageUnsicher,
            ),
            (
                {
                    let mut s = Probe::gut();
                    let mut l = verwaltet();
                    l.eintraege.push(Ace {
                        erlaubt: true,
                        flags: 0x10,
                        maske: 0x0013_01bf,
                        sid: sid("S-1-5-11"),
                    });
                    s.vorlagen[0].1 =
                        Ok((super::super::probe::LAUF_VORLAGE.as_bytes().to_vec(), l));
                    s
                },
                Ende::VorlageUnsicher,
            ),
            (
                {
                    let mut s = Probe::gut();
                    let mut l = verwaltet();
                    l.besitzer = sid("S-1-5-21-1-2-3-1001");
                    s.vorlagen[1].1 = Ok((b"{}".to_vec(), l));
                    s
                },
                Ende::VorlageUnsicher,
            ),
            (
                {
                    let mut s = Probe::gut();
                    s.vorlagen[0].1 = Ok((b"{\"fassung\":1}".to_vec(), verwaltet()));
                    s
                },
                Ende::VorlageForm,
            ),
            (
                {
                    let mut s = Probe::gut();
                    s.vorlagen[1].1 = Ok((b"[]".to_vec(), verwaltet()));
                    s
                },
                Ende::VorlageForm,
            ),
            (
                {
                    let mut s = Probe::gut();
                    s.vorlagen[0].1 = Err(Ende::Baustein(super::super::Baustein::Deskriptor));
                    s
                },
                Ende::Baustein(super::super::Baustein::Deskriptor),
            ),
        ]
    }

    /// Case "Harness im Profil": owner and full control of the person; no file.
    #[test]
    fn a_harness_in_the_profile_makes_no_file() {
        let mut s = Probe::gut();
        let person = sid("S-1-5-21-1-2-3-1001");
        let mut l = programme_liste();
        l.besitzer = person.clone();
        l.eintraege.push(Ace {
            erlaubt: true,
            flags: 0x03,
            maske: 0x1f_01ff,
            sid: person,
        });
        s.harness = vec![(HARNESS.to_owned(), Ok((HARNESS.to_owned(), l)))];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::HarnessOrdner));
        assert!(s.dateien.borrow().is_empty());
        // counter-check: the same call with the list of Program Files makes the files
        let s = Probe::gut();
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Ok(Vec::new()));
        assert_eq!(s.dateien.borrow().len(), 4);
    }

    /// Case "Harness ueber Junction": the folder is redirected, so `System::harness_ordner` refuses it; no file.
    #[test]
    fn a_harness_behind_a_junction_makes_no_file() {
        let mut s = Probe::gut();
        s.harness = vec![(HARNESS.to_owned(), Err(Ende::HarnessOrdner))];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::HarnessOrdner));
        assert!(s.dateien.borrow().is_empty());
        let mut s = Probe::gut();
        s.harness = vec![(
            HARNESS.to_owned(),
            Err(Ende::Baustein(super::super::Baustein::Deskriptor)),
        )];
        assert_eq!(
            anlegen_mit_dateien(&WURZEL, &s),
            Err(Ende::Baustein(super::super::Baustein::Deskriptor))
        );
        assert!(s.dateien.borrow().is_empty());
    }

    /// Case "Harness ohne AC-Recht".
    #[test]
    fn a_harness_without_the_right_of_the_appcontainers_makes_no_file() {
        let mut s = Probe::gut();
        let mut l: Liste = programme_liste();
        l.eintraege
            .retain(|e| !e.sid.text().starts_with("S-1-15-2-"));
        s.harness = vec![(HARNESS.to_owned(), Ok((HARNESS.to_owned(), l)))];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::HarnessOrdner));
        assert!(s.dateien.borrow().is_empty());
    }

    /// A file that exists is never written over; the others are still made. 73 only when everything existed.
    #[test]
    fn an_existing_file_does_not_stop_the_others() {
        let besteht = |namen: &[&str], ordner: bool| {
            let mut s = Probe::gut();
            s.datei = namen
                .iter()
                .map(|n| ((*n).to_owned(), Err(Ende::Besteht)))
                .collect();
            if ordner {
                s.anlegen = Err(Ende::Besteht);
                s.protokoll = Err(Ende::Besteht);
            }
            let e = anlegen_mit_dateien(&WURZEL, &s);
            assert_eq!(s.dateien.borrow().len(), 4);
            e
        };
        let alle = ["lauf.json", "vorgabe.json", "einschluss.json", "kern.json"];
        assert_eq!(besteht(&alle, true), Err(Ende::Besteht));
        assert_eq!(besteht(&alle, false), Ok(Vec::new()));
        assert_eq!(besteht(&alle[..2], true), Ok(Vec::new()));
        assert_eq!(besteht(&alle[1..], true), Ok(Vec::new()));
        assert_eq!(besteht(&[], true), Ok(Vec::new()));
        // the old call with the account alone ends with 73 for both folders, as before
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        s.protokoll = Err(Ende::Besteht);
        assert_eq!(anlegen("beispiel", &s), Err(Ende::Besteht));
    }

    /// Step 7: after the four files, the parents of the roots outside the profile, with the roots and the profile of the
    /// person; one line per parent on stdout, written or standing.
    #[test]
    fn the_parents_of_the_roots_come_after_the_files_with_one_line_each() {
        let mut s = Probe::gut();
        s.eltern = Ok(vec![
            ("C:\\g3\\proj".to_owned(), true),
            ("C:\\g3".to_owned(), false),
        ]);
        let a = [
            "beispiel",
            "--projektwurzel",
            "C:\\g3\\proj\\a",
            "--projektwurzel",
            "C:\\Projekte\\b",
        ];
        assert_eq!(
            anlegen_mit_dateien(&a, &s),
            Ok(vec![
                "wb.elternordner_gesetzt: C:\\g3\\proj".to_owned(),
                "wb.elternordner_bestand: C:\\g3".to_owned(),
            ])
        );
        assert_eq!(
            s.eltern_gefragt.borrow().as_slice(),
            &[(
                vec!["C:\\g3\\proj\\a".to_owned(), "C:\\Projekte\\b".to_owned()],
                "C:\\Users\\beispiel".to_owned(),
                6,
            )]
        );
        assert_eq!(s.dateien.borrow().len(), 4);
    }

    /// A missing right on a parent, a parent of another form or any other error ends the call with its own code after the
    /// files; an end before the files asks for no parent.
    #[test]
    fn an_end_of_the_parents_keeps_its_code_and_the_files() {
        for e in [Ende::ElternGesperrt, Ende::ElternOrdner, Ende::System] {
            let mut s = Probe::gut();
            s.eltern = Err(e);
            assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(e), "{e:?}");
            assert_eq!(e.rc(), if e == Ende::System { 70 } else { 69 });
            assert_eq!(s.dateien.borrow().len(), 4, "{e:?}");
            assert_eq!(s.eltern_gefragt.borrow().len(), 1, "{e:?}");
        }
        let mut s = Probe::gut();
        s.datei = vec![("einschluss.json".to_owned(), Err(Ende::Laufdatei))];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::Laufdatei));
        assert!(s.eltern_gefragt.borrow().is_empty());
    }

    /// 73 only when the folders, the four files and every entry of a parent stood already; one entry written now is success.
    #[test]
    fn a_new_entry_on_a_parent_is_no_repeat() {
        let alles_da = |eltern: Vec<(String, bool)>| {
            let mut s = Probe::gut();
            s.anlegen = Err(Ende::Besteht);
            s.protokoll = Err(Ende::Besteht);
            s.datei = ["lauf.json", "vorgabe.json", "einschluss.json", "kern.json"]
                .iter()
                .map(|n| ((*n).to_owned(), Err(Ende::Besteht)))
                .collect();
            s.eltern = Ok(eltern);
            anlegen_mit_dateien(&WURZEL, &s)
        };
        assert_eq!(alles_da(Vec::new()), Err(Ende::Besteht));
        assert_eq!(
            alles_da(vec![("C:\\g3".to_owned(), false)]),
            Err(Ende::Besteht)
        );
        assert_eq!(
            alles_da(vec![("C:\\g3".to_owned(), true)]),
            Ok(vec!["wb.elternordner_gesetzt: C:\\g3".to_owned()])
        );
    }

    /// Every other end of a file ends the call; the files after it are not tried.
    #[test]
    fn an_end_of_a_file_ends_the_call() {
        for e in [
            Ende::Laufdatei,
            Ende::System,
            Ende::PaketordnerUnsicher,
            Ende::OrtFremd,
        ] {
            let mut s = Probe::gut();
            s.datei = vec![("vorgabe.json".to_owned(), Err(e))];
            assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(e), "{e:?}");
            assert_eq!(s.dateien.borrow().len(), 2, "{e:?}");
        }
    }

    // ---- kern.json, the start file of the core service of the person (contract dienst DI-L11; Entscheid des Orchestrators,
    // 16.12.2026) --------------------------------------------------------------------------------------------------------------

    /// The fourth file is made after the other three, for the person, with the same list (owner the administrators, the person
    /// only reads, `verwaltet_anlegen_mit_leser`), and its paths are those of `lauf.json` in the form of the start file.
    #[test]
    fn kern_json_is_the_fourth_file_with_the_paths_of_lauf_json() {
        let s = Probe::gut();
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Ok(Vec::new()));
        let d = s.dateien.borrow();
        assert_eq!(d.len(), 4);
        assert_eq!(d[3].0, format!("{LAUF}\\kern.json"));
        assert_eq!(d[3].1, "S-1-5-21-1-2-3-1001");
        let lauf = json(&d[0].2);
        let kern = json(&d[3].2);
        let form = |k: &str| {
            laufdateien::startdatei_pfad(lauf[k].as_str().expect("text"), "C:\\Windows")
                .expect("form")
        };
        for k in [
            "einstellungen",
            "sitzungen",
            "laufzeit",
            "gespraeche",
            "protokoll",
        ] {
            assert_eq!(kern["lauf"][k], form(k).as_str(), "{k}");
        }
        assert_eq!(
            kern["lauf"]["ziellisten"],
            format!("{}/sitzungen", form("zustand")).as_str()
        );
        assert_eq!(kern["lokal"]["kanal"], "werkbank-fenster-c169ebe52e9c0ba4");
        assert_eq!(kern["betrachter"]["person"], "sid-s-1-5-21-1-2-3-1001");
    }

    /// A SID given in lower case names the same person: the folder, the channel and the identifier come from the SID the system
    /// confirmed, never from the text of the argument.
    #[test]
    fn a_sid_in_lower_case_gives_the_same_start_file() {
        let gross = Probe::gut();
        let a = ["S-1-5-21-1-2-3-1001", "--projektwurzel", "C:\\Projekte\\a"];
        assert_eq!(anlegen_mit_dateien(&a, &gross), Ok(Vec::new()));
        let klein = Probe::gut();
        let b = ["s-1-5-21-1-2-3-1001", "--projektwurzel", "C:\\Projekte\\a"];
        assert_eq!(anlegen_mit_dateien(&b, &klein), Ok(Vec::new()));
        assert_eq!(*gross.dateien.borrow(), *klein.dateien.borrow());
        assert_eq!(
            klein.sid_gefragt.borrow().as_slice(),
            &["S-1-5-21-1-2-3-1001".to_owned()]
        );
        assert_eq!(
            json(&klein.dateien.borrow()[3].2)["lokal"]["kanal"],
            "werkbank-fenster-c169ebe52e9c0ba4"
        );
    }

    /// An existing kern.json is checked and left; one of another owner or with an open list ends the call (`wb.laufdatei_fremd`)
    /// and nothing is written over. A missing kern.json next to three existing files is made alone, and the call ends with 0.
    #[test]
    fn an_existing_or_foreign_kern_json() {
        let mut s = Probe::gut();
        s.datei = vec![("kern.json".to_owned(), Err(Ende::Laufdatei))];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::Laufdatei));
        assert_eq!(s.dateien.borrow().len(), 4);
        assert!(s.eltern_gefragt.borrow().is_empty());
        let mut s = Probe::gut();
        s.anlegen = Err(Ende::Besteht);
        s.protokoll = Err(Ende::Besteht);
        s.datei = ["lauf.json", "vorgabe.json", "einschluss.json"]
            .iter()
            .map(|n| ((*n).to_owned(), Err(Ende::Besteht)))
            .collect();
        assert_eq!(
            anlegen_mit_dateien(&WURZEL, &s),
            Ok(Vec::new()),
            "kern.json was missing: no repeat"
        );
        let mut s = Probe::gut();
        s.datei = vec![("kern.json".to_owned(), Err(Ende::Besteht))];
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Ok(Vec::new()));
    }

    /// A profile on another drive than Windows gives no file at all: kern.json is computed before the first file is made.
    #[test]
    fn a_profile_on_another_drive_makes_no_file() {
        let mut s = Probe::gut();
        s.profil = Ok("D:\\Users\\beispiel".to_owned());
        assert_eq!(anlegen_mit_dateien(&WURZEL, &s), Err(Ende::OrtFremd));
        assert!(s.dateien.borrow().is_empty());
    }
}

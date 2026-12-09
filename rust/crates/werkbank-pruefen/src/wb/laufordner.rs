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

use super::{Ende, System};
use winsys::Sid;

/// The longest account name that is passed to the system (`UNLEN` is 256; a domain prefix may stand before it).
const KONTO_MAX: usize = 256;

/// The lowest relative identifier of an account that a person or the domain made (`0x3E8`); below it stand the built-in
/// accounts such as `Administrator` (500) and `Guest` (501).
const RID_MIN: u32 = 1000;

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

/// Whether `sid` has the form of the account of a person: `S-1-5-21-<a>-<b>-<c>-<rid>` with `rid` at least [`RID_MIN`]. The form
/// does not tell a user from a group of the domain; the kind of the account comes from [`System::konto_person`] for a name and
/// from [`System::sid_person`] for a SID, and this form is checked in addition (fail closed: the built-in account
/// `Administrator` is no person).
#[must_use]
pub fn person_form(sid: &Sid) -> bool {
    let unter = sid.unter();
    sid.autoritaet() == 5
        && unter.len() == 5
        && unter.first() == Some(&21)
        && unter.last().is_some_and(|rid| *rid >= RID_MIN)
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
        (Err(Ende::Besteht), true) => Err(Ende::Besteht),
        // one of the two is new: made, the call ends with 0
        (Ok(()) | Err(Ende::Besteht), _) => Ok(()),
        (Err(e), _) => Err(e),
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
}

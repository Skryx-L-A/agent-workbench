//! The git folder of an agent in the order of Windows, against a stand-in of the system that runs the real git of the machine in the
//! world of `git_ordner`: what Windows itself does (the rights, the app container, the starter) is not measured here, only in the VM
//! (contract windows-einschluss, the cases `win-g-*`).

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::fs;
use std::process::Command;

use super::*;
use crate::git_ordner::GIT;
use crate::git_ordner::tests::{Welt, g, s};

const SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

/// The stand-in: the step and the git calls are real, each grant and each run of the starter writes a line.
#[allow(clippy::struct_excessive_bools)] // four switches of the stand-in, one per case
struct System<'a> {
    welt: &'a Welt,
    log: RefCell<Vec<String>>,
    /// Whether a grant succeeds.
    recht: bool,
    /// The runs of the starter that are refused.
    abgelehnt: bool,
    runde: Cell<u32>,
    /// The start goes without the way of the git folder (no key or no field).
    ohne_weg: bool,
    /// [`GitSystem::tor_offen`].
    offen: bool,
}

impl<'a> System<'a> {
    fn neu(welt: &'a Welt) -> Self {
        System {
            welt,
            log: RefCell::default(),
            recht: true,
            abgelehnt: false,
            runde: Cell::new(0),
            ohne_weg: false,
            offen: true,
        }
    }

    /// The lines so far, taken away.
    fn log(&self) -> Vec<String> {
        self.log.take()
    }
}

impl GitSystem for System<'_> {
    fn tor_offen(&self) -> bool {
        self.offen
    }

    fn git_einrichten(&self, e: &Eingabe<'_>) -> Result<Option<Einrichtung>, Fehler> {
        assert_eq!(e.sid, SID);
        if self.ohne_weg {
            return Ok(None);
        }
        self.welt
            .schritt(Some(&self.welt.angaben()), &[], e.arbeitsordner)
    }

    fn objekte_freigeben(&self, sid: &str, objekte: &Path, setzen: bool) -> bool {
        assert_eq!(sid, SID);
        self.log
            .borrow_mut()
            .push(format!("objekte {} {setzen}", objekte.display()));
        self.recht
    }

    fn git_programm(&self) -> Option<String> {
        Some(GIT.to_owned())
    }

    fn git_zufall(&self) -> Option<String> {
        self.runde.set(self.runde.get() + 1);
        Some(format!("{:032x}", self.runde.get()))
    }

    fn git_melden(&self, _text: &str) {}

    fn kurz_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
        _frist: Duration,
        ausgabe: Ausgabe,
    ) -> Option<Lauf> {
        let (kopf, git) = argv.split_at(9);
        self.log
            .borrow_mut()
            .push(format!("{} {}", kopf[6], git[1]));
        if self.abgelehnt {
            return Some(Lauf {
                code: Some(69),
                aus: Vec::new(),
                fehler: b"lauf.einschluss_fehlt: x\n".to_vec(),
            });
        }
        let aus = Command::new(&git[0])
            .args(&git[1..])
            .env_clear()
            .envs(umgebung.iter().map(|(n, w)| (n, w)))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(ordner)
            .output()
            .ok()?;
        // the limits of the host, as `kurz_starten` of Windows reads
        let fehler = Ausgabe::Hoechstens(crate::git_kurz::FEHLER_MAX);
        Some(Lauf {
            code: aus.status.code(),
            aus: crate::git_kurz::lesen(&aus.stdout[..], ausgabe)?,
            fehler: crate::git_kurz::lesen(&aus.stderr[..], fehler)?,
        })
    }
}

/// The argv of the starter of the agent, as [`super::super::uebergabe::starter_argv`] makes it.
fn starter() -> Vec<String> {
    [
        "wb-dienst.exe",
        "--starter",
        "geerbt",
        "--einschluss",
        "appcontainer",
        "schluessel",
        "s-1",
        "40001",
        "--",
        "pi.exe",
        "--x",
    ]
    .map(str::to_owned)
    .to_vec()
}

fn konfig() -> crate::konfig_form::Konfig {
    crate::konfig_form::lesen_text_windows(super::super::tests::konfig_text().as_bytes())
        .expect("valid")
}

/// The step for the agent of the world, with the state folder of the world.
fn schritt_oder_nichts(sys: &System<'_>) -> Result<Option<Einrichtung>, Fehler> {
    let mut konfig = konfig();
    konfig.zustand.clone_from(&sys.welt.zustand);
    einrichten(
        sys,
        &Eingabe {
            konfig: &konfig,
            angaben: None,
            arbeitsordner: &sys.welt.arbeit,
            sid: SID,
        },
    )
}

/// The step for the agent of the world, with the way of the git folder.
fn schritt(sys: &System<'_>) -> Result<Einrichtung, Fehler> {
    schritt_oder_nichts(sys).map(|g| g.expect("git part"))
}

fn kurz<'a>(
    sys: &'a System<'a>,
    starter: &'a [String],
    umgebung: &'a [(String, String)],
) -> Kurz<'a, System<'a>> {
    Kurz {
        sys,
        starter,
        ordner: &sys.welt.arbeit,
        umgebung,
    }
}

/// The delivered build stays closed: only the test build and a measured build go the way.
#[test]
fn the_way_is_open_only_in_the_test_build_until_it_is_measured() {
    assert_eq!(offen(), GEMESSEN || cfg!(feature = "pruefbau"));
    const { assert!(!GEMESSEN, "the cases of the VM are not green yet") };
}

#[test]
fn the_entry_on_the_objects_follows_the_form_of_the_record() {
    let w = Welt::neu();
    let mut sys = System::neu(&w);
    let objekte = w.git.join("objects");
    // the first start with the consent: a shared clone and the entry
    drop(schritt(&sys).expect("start"));
    assert_eq!(sys.log(), [format!("objekte {} true", objekte.display())]);
    // a fault of the entry is the fault of step 6d
    sys.recht = false;
    let f = schritt(&sys).expect_err("no entry");
    assert_eq!(f, Fehler::EinschlussFehlt.im_schritt(Schritt::Freigabe));
    assert_eq!((f.exitcode(), f.code()), (69, "lauf.einschluss_fehlt"));
    sys.recht = true;
    sys.log();
    // H16: the person turns to `ohne-anker`; the shared clone goes on as under Linux, with the entry and without the check of its
    // anchor (`g-start2-anker-weg`), and the binding of Linux names the same folder
    g(&w.person, &["config", "werkbank.agentenrefs", "ohne-anker"]);
    g(
        &w.person,
        &["update-ref", "-d", "refs/agenten/agent-1/basis"],
    );
    let e = schritt(&sys).expect("start");
    assert_eq!(sys.log(), [format!("objekte {} true", objekte.display())]);
    assert_eq!(e.ordner.objekte, Some(objekte.clone()));
    assert_eq!(e.zustimmung, crate::git_person::Zustimmung::OhneAnker);
    drop(e);
    // a new agent with `ohne-anker` is a full copy: no entry at all
    let w = Welt::neu();
    w.zustimmung("ohne-anker");
    let sys = System::neu(&w);
    assert_eq!(schritt(&sys).expect("start").ordner.objekte, None);
    assert_eq!(sys.log(), Vec::<String>::new());
}

/// `g-aufbau-name-belegt` in the order of Windows (`win-g-name-belegt`): the first start refuses a name that has refs at the person
/// already, after the checks of the base and before the anchor, the clone and the entry on the objects; a foreign name does not, and
/// a later start of the agent that owns the refs does not either.
#[test]
fn a_taken_name_ends_the_first_start_before_any_entry() {
    let w = Welt::neu();
    let sys = System::neu(&w);
    let refs = || {
        g(
            &w.person,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        )
    };
    for zustimmung in ["erlaubt", "ohne-anker"] {
        w.zustimmung(zustimmung);
        g(
            &w.person,
            &["update-ref", "refs/agenten/agent-1/zweige/x", "zwei"],
        );
        let vorher = refs();
        assert_eq!(
            schritt(&sys).map(|_| ()),
            Err(Fehler::GitNameBelegt),
            "{zustimmung}"
        );
        assert_eq!(
            (
                Fehler::GitNameBelegt.exitcode(),
                Fehler::GitNameBelegt.code()
            ),
            (69, "lauf.git_name_belegt")
        );
        // nothing at the person, no clone, no record, no entry
        assert_eq!(refs(), vorher);
        assert_eq!(fs::read_dir(&w.arbeit).expect("folder").count(), 0);
        assert_eq!(w.eintraege(), Vec::<std::path::PathBuf>::new());
        assert_eq!(sys.log(), Vec::<String>::new());
        g(
            &w.person,
            &["update-ref", "-d", "refs/agenten/agent-1/zweige/x"],
        );
    }
    // only foreign names: the start runs, and the entry follows
    w.zustimmung("erlaubt");
    for fremd in ["refs/agenten/agent-10/zweige/x", "refs/agenten/agent/basis"] {
        g(&w.person, &["update-ref", fremd, "zwei"]);
    }
    drop(schritt(&sys).expect("start"));
    let objekte = w.git.join("objects");
    assert_eq!(sys.log(), [format!("objekte {} true", objekte.display())]);
    // the same agent goes on with his own fetched branch
    g(
        &w.person,
        &["update-ref", "refs/agenten/agent-1/zweige/x", "zwei"],
    );
    drop(schritt(&sys).expect("second start"));
    assert_eq!(sys.log(), [format!("objekte {} true", objekte.display())]);
}

/// K4-S7: a start without the way (no key `ausfuhrtor`, or no field `git`) takes the entry of an earlier start back, and every doubt
/// refuses; without a record, for a full copy and in a build that does not go the way nothing happens.
#[test]
fn a_start_without_the_way_takes_the_entry_back() {
    let w = Welt::neu();
    let mut sys = System::neu(&w);
    let objekte = w.git.join("objects");
    // no record yet: nothing to take back
    sys.ohne_weg = true;
    assert!(matches!(schritt_oder_nichts(&sys), Ok(None)));
    assert_eq!(sys.log(), Vec::<String>::new());
    // a start with the way sets the entry, the next one without it takes it back
    sys.ohne_weg = false;
    drop(schritt(&sys).expect("start"));
    assert_eq!(sys.log(), [format!("objekte {} true", objekte.display())]);
    sys.ohne_weg = true;
    assert!(matches!(schritt_oder_nichts(&sys), Ok(None)));
    assert_eq!(sys.log(), [format!("objekte {} false", objekte.display())]);
    // again: the call repeats, the record stays
    assert!(matches!(schritt_oder_nichts(&sys), Ok(None)));
    assert_eq!(sys.log().len(), 1);
    // a fault of the entry refuses the start
    sys.recht = false;
    let f = schritt_oder_nichts(&sys).expect_err("refused");
    assert_eq!(f, Fehler::EinschlussFehlt.im_schritt(Schritt::Freigabe));
    sys.recht = true;
    sys.log();
    // the build that does not go the way does not touch it
    sys.offen = false;
    assert!(matches!(schritt_oder_nichts(&sys), Ok(None)));
    assert_eq!(sys.log(), Vec::<String>::new());
    sys.offen = true;
    // a record that cannot be read refuses, with no call of the system
    let eintrag = w
        .eintraege()
        .into_iter()
        .find(|p| p.extension() == Some(OsString::from("json").as_os_str()))
        .expect("record");
    fs::write(&eintrag, "{}").expect("broken");
    let f = schritt_oder_nichts(&sys).expect_err("refused");
    assert_eq!(f, Fehler::EinschlussFehlt.im_schritt(Schritt::Freigabe));
    assert_eq!(sys.log(), Vec::<String>::new());
    // a full copy has no entry
    let w = Welt::neu();
    g(&w.person, &["config", "werkbank.agentenrefs", "ohne-anker"]);
    let mut sys = System::neu(&w);
    drop(schritt(&sys).expect("start"));
    sys.ohne_weg = true;
    assert!(matches!(schritt_oder_nichts(&sys), Ok(None)));
    assert_eq!(sys.log(), Vec::<String>::new());
}

#[test]
fn a_full_copy_gets_no_entry() {
    let w = Welt::neu();
    g(&w.person, &["config", "werkbank.agentenrefs", "ohne-anker"]);
    let sys = System::neu(&w);
    let e = schritt(&sys).expect("start");
    assert_eq!(e.ordner.objekte, None);
    assert_eq!(sys.log(), Vec::<String>::new());
}

#[test]
fn the_environment_has_the_eight_values_of_linux() {
    let w = Welt::neu();
    let sys = System::neu(&w);
    let e = schritt(&sys).expect("start");
    let soll = [
        ("GIT_CONFIG_COUNT", "3"),
        ("GIT_CONFIG_KEY_0", "core.hooksPath"),
        ("GIT_CONFIG_VALUE_0", s(&w.hooks)),
        ("GIT_CONFIG_KEY_1", "gc.auto"),
        ("GIT_CONFIG_VALUE_1", "0"),
        ("GIT_CONFIG_KEY_2", "maintenance.auto"),
        ("GIT_CONFIG_VALUE_2", "false"),
        ("GIT_ALLOW_PROTOCOL", "https:ssh"),
    ]
    .map(|(n, w)| (n.to_owned(), w.to_owned()));
    assert_eq!(umgebung(&e), soll);
}

#[test]
fn a_short_run_takes_the_enclosure_of_the_agent_and_a_session_of_its_own() {
    let git = ["git.exe", "ls-files"].map(str::to_owned);
    let v = kurz_argv(&starter(), "git-1", &git).expect("argv");
    let mut soll = starter();
    soll[6] = "git-1".to_owned();
    soll.truncate(9);
    soll.extend(git.clone());
    assert_eq!(v, soll);
    // another form gives none
    for (stelle, wert) in [(1, "--exec"), (3, "x"), (8, "-")] {
        let mut falsch = starter();
        falsch[stelle] = wert.to_owned();
        assert_eq!(kurz_argv(&falsch, "git-1", &git), None);
    }
    assert_eq!(kurz_argv(&starter()[..8], "git-1", &git), None);
}

/// The whole way with real git: the first start, a commit of the agent, the fetch after the run; then the second start with its
/// check.
#[test]
fn the_work_comes_to_the_person_after_the_run() {
    let w = Welt::neu();
    let sys = System::neu(&w);
    let mut e = schritt(&sys).expect("start");
    let (argv, umg) = (starter(), umgebung(&e));
    assert_eq!(
        kurz(&sys, &argv, &umg).vor_harness(&mut e),
        Ok(String::new())
    );
    fs::write(w.arbeit.join("neu"), "x").expect("file");
    g(&w.arbeit, &["add", "neu"]);
    g(&w.arbeit, &["commit", "-q", "--no-verify", "-m", "neu"]);
    sys.log();
    let k = kurz(&sys, &argv, &umg);
    // a process may still live: nothing runs, one line says so; a fault before the starter says nothing
    assert_eq!(k.nach_harness(&mut e, &Ende::Agent(0), false), HINWEIS_LEBT);
    let f = Ende::Fehler(Fehler::HarnessFehlt);
    assert_eq!(k.nach_harness(&mut e, &f, true), "");
    assert_eq!(sys.log(), Vec::<String>::new());
    assert_eq!(k.nach_harness(&mut e, &Ende::Agent(3), true), "");
    let laeufe = sys.log();
    assert_eq!(
        laeufe
            .iter()
            .map(|z| z.split_once(' ').expect("session").1)
            .collect::<Vec<_>>(),
        ["ls-files", "rev-list", "bundle"]
    );
    let mut sitzungen: Vec<&str> = laeufe.iter().map(|z| &z[..36]).collect();
    sitzungen.dedup();
    assert_eq!(sitzungen.len(), 3, "each run has a session of its own");
    assert!(sitzungen.iter().all(|s| s.starts_with("git-")));
    assert_eq!(
        g(
            &w.person,
            &["rev-parse", "refs/agenten/agent-1/zweige/main"]
        ),
        g(&w.arbeit, &["rev-parse", "HEAD"])
    );
    drop(e);
    let mut e = schritt(&sys).expect("second start");
    sys.log();
    assert_eq!(
        kurz(&sys, &argv, &umg).vor_harness(&mut e),
        Ok(String::new())
    );
    assert_eq!(sys.log().len(), 2, "the check: the index and the objects");
}

#[test]
fn a_refused_enclosure_ends_the_second_start_and_is_silent_after_a_refused_run() {
    let w = Welt::neu();
    let mut sys = System::neu(&w);
    drop(schritt(&sys).expect("start"));
    let mut e = schritt(&sys).expect("second start");
    let (argv, umg) = (starter(), umgebung(&e));
    sys.abgelehnt = true;
    let k = kurz(&sys, &argv, &umg);
    assert_eq!(k.vor_harness(&mut e), Err(Fehler::EinschlussFehlt));
    assert_eq!(k.nach_harness(&mut e, &Ende::Agent(69), true), "");
    let text = k.nach_harness(&mut e, &Ende::Agent(0), true);
    assert!(text.starts_with("lauf.git_buendel"), "{text}");
}

/// `einschluss-loeschen` finds the object folder through the record: none without a record and for a full copy, the one of a shared
/// clone; a record of another form is a fault.
#[test]
fn the_record_names_the_objects_whose_entry_goes() {
    use crate::git_ordner::objekte_des_agenten;
    let w = Welt::neu();
    assert_eq!(objekte_des_agenten(&w.zustand, &w.arbeit), Ok(None));
    let sys = System::neu(&w);
    drop(schritt(&sys).expect("start"));
    assert_eq!(
        objekte_des_agenten(&w.zustand, &w.arbeit),
        Ok(Some(w.git.join("objects")))
    );
    let eintrag = fs::read_dir(w.zustand.join("agenten"))
        .expect("records")
        .map(|e| e.expect("entry").path())
        .find(|p| p.extension() == Some(OsString::from("json").as_os_str()))
        .expect("record");
    fs::write(eintrag, "{}").expect("broken");
    assert!(objekte_des_agenten(&w.zustand, &w.arbeit).is_err());

    let w = Welt::neu();
    g(&w.person, &["config", "werkbank.agentenrefs", "ohne-anker"]);
    let sys = System::neu(&w);
    drop(schritt(&sys).expect("start"));
    assert_eq!(objekte_des_agenten(&w.zustand, &w.arbeit), Ok(None));
}

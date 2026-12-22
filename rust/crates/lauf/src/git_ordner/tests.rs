//! The cases of step 6g with real git ([`GIT`]) and a stand-in of the trampoline: a shell script that records its arguments
//! and its environment and ends with 1 when the file `<kind>.nein` exists (its content goes to standard error), else with 0. The real `einrichtung-pruefen` runs in
//! `tests/git_einrichtung.rs`.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::fehler::Fehler;
use crate::konfig_form::Ausfuhrtor;
use crate::testhilfe::Ordner;

/// The world: the repository `person` with the branches `main` and `zwei` (one commit more) and the tag `t`, as
/// `einrichtung-umstellen` leaves it; the empty working folder `arbeit`, the state folder `zustand`, the home `heim` with the
/// identity of the person, the hook folder `hooks` and the stand-in of the trampoline `kind`.
pub(crate) struct Welt {
    pub(crate) ordner: Ordner,
    pub(crate) person: PathBuf,
    pub(crate) git: PathBuf,
    pub(crate) arbeit: PathBuf,
    pub(crate) heim: PathBuf,
    pub(crate) zustand: PathBuf,
    pub(crate) hooks: PathBuf,
    pub(crate) kind: PathBuf,
}

/// Runs `f` again while it ends with `lauf.git_aufbau grund=belegt`, up to ten seconds.
///
/// Why: the lock of the agent is a `flock` of an open file. It is let go when the last descriptor of that open file is closed. A
/// parallel case that starts a process (git, a shell) has a short moment between `fork` and `exec` in which the child holds a copy
/// of every descriptor of the test process, also one that `O_CLOEXEC` closes only at the `exec`. A lock that a case let go of
/// with `drop` can therefore still stand for a few milliseconds when the next call asks for it. The program runs alone, so there
/// the lock is let go with the end of the process.
pub(crate) fn bis_frei<T>(mut f: impl FnMut() -> Result<T, Fehler>) -> Result<T, Fehler> {
    let ende = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match f() {
            Err(Fehler::GitPerson {
                grund: PersonGrund::Belegt,
                ..
            }) if std::time::Instant::now() < ende => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            r => return r,
        }
    }
}

/// The record place and the lock of the agent in the working folder of `w`, asked for again while the lock stands, up to ten
/// seconds (the reason is the one of [`bis_frei`]: a child of a parallel case still holds a copy of the descriptor of the lock
/// of the start before). Another fault, and a lock that still stands after the time, end the case.
fn sperre_bis_frei(w: &Welt) -> (PathBuf, fs::File) {
    let ende = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match sperren(&w.zustand, &w.arbeit) {
            Err(PersonGrund::Belegt) if std::time::Instant::now() < ende => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            r => return r.expect("lock"),
        }
    }
}

/// The stand-in `kind` has just been written. While a child of a parallel case, between `fork` and `exec`, still holds a copy of
/// the descriptor of that write, the system refuses to run the file (`ETXTBSY`), and a step would end with another fault than
/// the one the case means. The stand-in runs once here, again while the system refuses, up to ten seconds; the notes of that run
/// are removed.
fn bereit(kind: &Path) {
    let ende = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match Command::new(kind).output() {
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && std::time::Instant::now() < ende =>
            {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            r => {
                r.expect("the stand-in runs");
                break;
            }
        }
    }
    for endung in ["argv", "env"] {
        let _ = fs::remove_file(kind.with_extension(endung));
    }
}

/// The account of the cases: one that does not own the hook folder of the world.
fn konto() -> u32 {
    rustix::process::getuid().as_raw().wrapping_add(1)
}

/// git for the set-up of the world, in `ordner`, with an identity of the test and nothing of the own configuration.
pub(crate) fn g(ordner: &Path, args: &[&str]) -> String {
    let aus = Command::new(GIT)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(ordner)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t",
            "-c",
            "init.defaultBranch=main",
            // no maintenance in the background: its lock would change the folders while a case compares them
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
        ])
        .args(args)
        .output()
        .expect("git");
    assert!(
        aus.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&aus.stderr)
    );
    String::from_utf8(aus.stdout).expect("utf-8")
}

pub(crate) fn s(p: &Path) -> &str {
    p.to_str().expect("utf-8")
}

/// What the service says about the repository, read the way "Lauf starten" reads it: from a start file.
fn angaben(repo: &Path, name: &str, grundzweig: &str) -> GitAngaben {
    let text = serde_json::json!({
        "fassung": 2, "sitzung": "s-1", "harness": "pi", "modell": "m", "route": "r", "kunde": null,
        "arbeitsordner": "/srv/a", "effort": null, "name": null, "fortsetzung_von": null,
        "git": {"repo": s(repo), "name": name, "grundzweig": grundzweig},
    });
    start::lesen_datei(text.to_string().as_bytes())
        .expect("start file")
        .git()
        .expect("git")
        .clone()
}

/// Every entry below `ordner` with its bytes, sorted.
pub(crate) fn stand(ordner: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut r = Vec::new();
    for e in fs::read_dir(ordner).expect("folder") {
        let e = e.expect("entry");
        if e.file_type().expect("kind").is_dir() {
            r.extend(stand(&e.path()));
        }
        r.push((e.path(), fs::read(e.path()).ok()));
    }
    r.sort();
    r
}

impl Welt {
    pub(crate) fn neu() -> Welt {
        let ordner = Ordner::neu("git");
        let w = fs::canonicalize(&ordner.0).expect("canonical");
        let ort = |n: &str| w.join(n);
        for n in ["person", "arbeit", "heim", "zustand", "hooks"] {
            fs::create_dir(ort(n)).expect("folder");
        }
        fs::set_permissions(ort("zustand"), fs::Permissions::from_mode(0o700)).expect("mode");
        let (person, hooks) = (ort("person"), ort("hooks"));
        g(&person, &["init", "-q"]);
        for (zweig, datei) in [("main", "a"), ("zwei", "b")] {
            g(&person, &["checkout", "-q", "-B", zweig]);
            fs::write(person.join(datei), "x\n").expect("file");
            g(&person, &["add", datei]);
            g(&person, &["commit", "-q", "-m", datei]);
        }
        g(&person, &["tag", "t"]);
        g(&person, &["checkout", "-q", "main"]);
        g(&person, &["config", "core.hooksPath", s(&hooks)]);
        g(&person, &["config", "werkbank.agentenrefs", "erlaubt"]);
        let git = person.join(".git");
        for (ort, modus) in [(&git, 0o755), (&git.join("config"), 0o644)] {
            fs::set_permissions(ort, fs::Permissions::from_mode(modus)).expect("mode");
        }
        fs::write(
            ort("heim").join(".gitconfig"),
            "[user]\n\tname = Ada \\\"L\\\" B # x\n\temail = ada@example.org\n",
        )
        .expect("file");
        let kind = ort("kind");
        fs::write(
            &kind,
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$0.argv\"\nenv > \"$0.env\"\nif [ -f \"$0.nein\" ]; then cat \"$0.nein\" >&2; exit 1; fi\n",
        )
        .expect("stand-in");
        fs::set_permissions(&kind, fs::Permissions::from_mode(0o755)).expect("mode");
        bereit(&kind);
        Welt {
            person,
            git,
            arbeit: ort("arbeit"),
            heim: ort("heim"),
            zustand: ort("zustand"),
            hooks,
            kind,
            ordner,
        }
    }

    pub(crate) fn tor(&self) -> Ausfuhrtor {
        Ausfuhrtor {
            hookordner: s(&self.hooks).to_owned(),
            konto: Some(konto()),
        }
    }

    /// The step for the working folder `arbeit` with `angaben` and the variables `namen` in the environment. A lock that a
    /// lock-holder let go of a moment ago may still stand: see [`bis_frei`].
    pub(crate) fn schritt(
        &self,
        angaben: Option<&GitAngaben>,
        namen: &[&str],
        arbeit: &Path,
    ) -> Result<Option<Einrichtung>, Fehler> {
        bis_frei(|| self.schritt_einmal(angaben, namen, arbeit))
    }

    /// The same, once: a lock that stands is the answer (for the cases that hold the lock on purpose).
    pub(crate) fn schritt_einmal(
        &self,
        angaben: Option<&GitAngaben>,
        namen: &[&str],
        arbeit: &Path,
    ) -> Result<Option<Einrichtung>, Fehler> {
        let namen: Vec<OsString> = namen.iter().map(OsString::from).collect();
        let orte = Orte {
            heim: &self.heim,
            zustand: &self.zustand,
            kind: &self.kind,
            harness: &[],
            grenzen: Grenzen::aus(|_| None),
            container: None,
        };
        einrichten(Some(&self.tor()), angaben, &namen, arbeit, &orte)
    }

    pub(crate) fn angaben(&self) -> GitAngaben {
        angaben(&self.person, "agent-1", "main")
    }

    /// The step of a start for the agent `agent-1` on `main`; the lock goes with the result.
    fn einrichten(&self) -> Result<Option<einschluss::GitOrdner>, Fehler> {
        self.mit(&self.angaben(), &self.arbeit)
    }

    fn mit(
        &self,
        angaben: &GitAngaben,
        arbeit: &Path,
    ) -> Result<Option<einschluss::GitOrdner>, Fehler> {
        self.schritt(Some(angaben), &[], arbeit)
            .map(|o| o.map(|e| e.ordner))
    }

    fn geteilt(&self) -> einschluss::GitOrdner {
        einschluss::GitOrdner {
            objekte: Some(self.git.join("objects")),
            hookordner: self.hooks.clone(),
            ausgabe: None,
        }
    }

    fn nein<T>(&self, grund: PersonGrund) -> Result<T, Fehler> {
        Err(Fehler::GitPerson {
            grund,
            repo: self.person.clone(),
            hookordner: self.hooks.clone(),
        })
    }

    /// The calls of the stand-in of the trampoline, one line each.
    fn aufrufe(&self) -> Vec<String> {
        fs::read_to_string(self.kind.with_extension("argv"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The anchor of `agent-1`, empty without one.
    fn anker(&self) -> String {
        g(
            &self.person,
            &["for-each-ref", "--format=%(objectname)", "refs/agenten/"],
        )
        .trim_end()
        .to_owned()
    }

    fn hash(&self, stand: &str) -> String {
        g(&self.person, &["rev-parse", stand]).trim_end().to_owned()
    }

    fn arbeit_leer(&self) -> bool {
        fs::read_dir(&self.arbeit).expect("folder").next().is_none()
    }

    /// The records (`json`) in the state folder.
    pub(crate) fn eintraege(&self) -> Vec<PathBuf> {
        fs::read_dir(self.zustand.join(AGENTEN))
            .into_iter()
            .flatten()
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension() != Some(OsStr::new("sperre")))
            .collect()
    }

    pub(crate) fn zustimmung(&self, wert: &str) {
        g(&self.person, &["config", "werkbank.agentenrefs", wert]);
    }
}

#[test]
fn the_names_of_the_environment_that_end_the_start() {
    for n in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_CONFIG",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_NOSYSTEM",
        "GIT_CONFIG_PARAMETERS",
    ] {
        assert!(umgebung_gesetzt(&[OsString::from(n)]), "{n}");
    }
    for n in [
        "GIT_TRACE",
        "GIT_SSH_COMMAND",
        "PATH",
        "GIT_DIRX",
        "XGIT_DIR",
        "git_dir",
    ] {
        assert!(!umgebung_gesetzt(&[OsString::from(n)]), "{n}");
    }
}

#[test]
fn without_the_key_nothing_changes_and_nothing_is_called() {
    let w = Welt::neu();
    let orte = Orte {
        heim: &w.heim,
        zustand: &w.zustand,
        kind: &w.kind,
        harness: &[],
        grenzen: Grenzen::aus(|_| None),
        container: None,
    };
    let namen = [OsString::from("GIT_DIR")];
    let r = einrichten(None, Some(&w.angaben()), &namen, &w.arbeit, &orte);
    assert!(matches!(r, Ok(None)));
    assert_eq!(w.aufrufe(), Vec::<String>::new());
    assert!(w.arbeit_leer() && w.eintraege().is_empty());
}

/// Without the field `git` of the start file a folder outside every repository starts as before; one in a repository does not
/// start without its checks.
#[test]
fn a_working_folder_in_a_repository_needs_the_field_of_the_service() {
    let w = Welt::neu();
    assert!(
        !w.arbeit.ancestors().any(git_da),
        "a .git above the temporary folder: the case cannot be told apart"
    );
    assert!(matches!(w.schritt(None, &[], &w.arbeit), Ok(None)));
    let unten = w.person.join("unten");
    fs::create_dir(&unten).expect("folder");
    let verweis = w.ordner.0.join("verweis");
    fs::create_dir(&verweis).expect("folder");
    symlink("/fehlt", verweis.join(".git")).expect("link");
    for ort in [&w.person, &unten, &verweis] {
        assert_eq!(
            w.schritt(None, &[], ort).map(|_| ()),
            Err(Fehler::GitPerson {
                grund: PersonGrund::Angaben,
                repo: ort.clone(),
                hookordner: w.hooks.clone(),
            })
        );
    }
    assert_eq!(w.aufrufe(), Vec::<String>::new());
}

/// `g-aufbau-geteilt`: the objects are borrowed from the person, only the one branch and no tag come along, the anchor names the
/// base. The second start makes nothing.
#[test]
fn the_first_start_makes_a_shared_clone_with_an_anchor_and_the_second_one_keeps_it() {
    let w = Welt::neu();
    let vorher = stand(&w.person);
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    assert_eq!(
        fs::read_to_string(w.arbeit.join(".git/objects/info/alternates")).expect("file"),
        format!("{}/objects\n", s(&w.git))
    );
    let refs = |ort: &Path| g(ort, &["for-each-ref", "--format=%(refname)"]);
    assert_eq!(
        refs(&w.arbeit),
        "refs/heads/main\nrefs/remotes/origin/main\n"
    );
    assert_eq!(w.anker(), w.hash("main"));
    assert_eq!(
        g(&w.arbeit, &["rev-parse", "HEAD"]).trim_end(),
        w.hash("main")
    );
    assert_eq!(fs::read_to_string(w.arbeit.join("a")).expect("a"), "x\n");
    // at the person only the anchor is new
    let neu: Vec<_> = stand(&w.person)
        .into_iter()
        .filter(|e| !vorher.contains(e))
        .map(|(p, _)| p)
        .collect();
    let agenten = w.git.join("refs/agenten");
    assert_eq!(
        neu,
        [
            agenten.clone(),
            agenten.join("agent-1"),
            agenten.join("agent-1/basis")
        ]
    );
    // the gate checked the repository of the person before
    let k = konto();
    assert_eq!(
        w.aufrufe(),
        [format!(
            "--einrichtung {} {} {k}",
            s(&w.hooks),
            s(&w.person)
        )]
    );
    // the record: one file, 0600
    let eintraege = w.eintraege();
    assert_eq!(eintraege.len(), 1);
    let modus = fs::metadata(&eintraege[0])
        .expect("file")
        .permissions()
        .mode();
    assert_eq!(modus & 0o7777, 0o600);
    // the second start: the work of the agent and the repository of the person stay byte for byte
    fs::write(w.arbeit.join("neu"), "arbeit").expect("file");
    let (arbeit, person) = (stand(&w.arbeit), stand(&w.person));
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    assert_eq!((stand(&w.arbeit), stand(&w.person)), (arbeit, person));
    // counter-probe: without the two switches the second branch and the tag come along
    g(
        &w.ordner.0,
        &["clone", "-q", "--shared", s(&w.git), "offen"],
    );
    let offen = refs(&w.ordner.0.join("offen"));
    assert!(
        offen.contains("origin/zwei") && offen.contains("refs/tags/t"),
        "{offen}"
    );
}

/// `g-aufbau-kopie`: with `ohne-anker` the first and the second start make no ref and need nothing of the person, also when his
/// history is gone.
#[test]
fn without_the_anchor_the_agent_gets_a_full_copy() {
    let w = Welt::neu();
    w.zustimmung("ohne-anker");
    let kopie = einschluss::GitOrdner {
        objekte: None,
        ..w.geteilt()
    };
    let vorher = stand(&w.person);
    assert_eq!(w.einrichten(), Ok(Some(kopie.clone())));
    assert!(!w.arbeit.join(".git/objects/info/alternates").exists());
    assert_eq!(stand(&w.person), vorher);
    let refs = g(&w.arbeit, &["for-each-ref", "--format=%(refname)"]);
    assert!(
        !refs.contains("zwei") && !refs.contains("refs/tags"),
        "{refs}"
    );
    // the copy stays a copy, also when the person allows the anchor later, and the base may be gone at the person
    w.zustimmung("erlaubt");
    g(&w.person, &["checkout", "-q", "--orphan", "leer"]);
    g(&w.person, &["commit", "-q", "-m", "neu"]);
    g(&w.person, &["branch", "-q", "-D", "main", "zwei"]);
    g(&w.person, &["tag", "-d", "t"]);
    g(&w.person, &["reflog", "expire", "--expire=now", "--all"]);
    g(&w.person, &["gc", "-q", "--prune=now"]);
    assert_eq!(w.einrichten(), Ok(Some(kopie)));
    assert_eq!(w.anker(), "");
    g(&w.arbeit, &["fsck", "--connectivity-only"]);
}

/// `g-aufbau-identitaet`: the identity and the line end of the person stand in the `config` of the agent, from the repository or
/// from the home, before the files are checked out; what is not set is not written.
#[test]
fn the_clone_carries_the_identity_and_the_line_end_of_the_person() {
    let w = Welt::neu();
    let wert = |w: &Welt, k: &str| {
        let aus = git_befehl(&[
            os(&format!("--git-dir={}/.git", s(&w.arbeit))),
            os("config"),
            os("--local"),
            os("--get"),
            os(k),
        ])
        .output()
        .expect("git");
        String::from_utf8(aus.stdout).expect("utf-8")
    };
    g(&w.person, &["config", "user.email", "repo@example.org"]);
    g(&w.person, &["config", "core.autocrlf", "On"]);
    g(&w.person, &["config", "core.safecrlf", "warn"]);
    assert!(matches!(w.einrichten(), Ok(Some(_))));
    for (k, soll) in [
        ("user.name", "Ada \"L\" B\n"),
        ("user.email", "repo@example.org\n"),
        ("core.autocrlf", "true\n"),
        ("core.safecrlf", "warn\n"),
        ("core.eol", ""),
    ] {
        assert_eq!(wert(&w, k), soll, "{k}");
    }
    assert_eq!(fs::read(w.arbeit.join("a")).expect("a"), b"x\r\n");
    let commit = |w: &Welt| {
        Command::new(GIT)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(&w.arbeit)
            .args([
                "-c",
                "user.useConfigOnly=true",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ])
            .output()
            .expect("git")
            .status
            .code()
    };
    assert_eq!(commit(&w), Some(0));
    assert_eq!(
        g(&w.arbeit, &["log", "-1", "--format=%an <%ae>"]),
        "Ada \"L\" B <repo@example.org>\n"
    );
    // counter-probe: a person without an identity gets a start, and the agent cannot commit
    let w = Welt::neu();
    fs::remove_file(w.heim.join(".gitconfig")).expect("remove");
    assert!(matches!(w.einrichten(), Ok(Some(_))));
    assert_eq!(wert(&w, "user.name") + &wert(&w, "user.email"), "");
    assert_eq!(commit(&w), Some(128));
}

/// `g-aufbau-teilweise`: without a record an anchor or a folder that is not empty is a half-made set-up; nothing is changed.
#[test]
fn what_an_earlier_try_left_ends_the_first_start() {
    let w = Welt::neu();
    let anker = "refs/agenten/agent-1/basis";
    g(&w.person, &["update-ref", anker, "zwei"]);
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Teilweise));
    assert_eq!(w.anker(), w.hash("zwei"));
    g(&w.person, &["update-ref", "-d", anker]);
    fs::write(w.arbeit.join("da"), "da").expect("file");
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Teilweise));
    assert_eq!(fs::read(w.arbeit.join("da")).expect("da"), b"da");
    assert_eq!(w.anker(), "");
    fs::remove_file(w.arbeit.join("da")).expect("remove");
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
}

/// `g-aufbau-name-belegt`: two agents with the same name in one repository would write the same refs below
/// `refs/agenten/<name>/zweige/`. A ref in that place ends the first start, whatever its name; a foreign name does not, and a
/// later start of the agent that owns the refs does not either.
#[test]
fn a_ref_of_the_name_ends_the_first_start_and_a_foreign_name_does_not() {
    let w = Welt::neu();
    let refs = |w: &Welt| {
        g(
            &w.person,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        )
    };
    // (a) a fetched branch of another agent with the name `agent-1`, with and without the consent to an anchor
    for zustimmung in ["erlaubt", "ohne-anker"] {
        w.zustimmung(zustimmung);
        g(
            &w.person,
            &["update-ref", "refs/agenten/agent-1/zweige/x", "zwei"],
        );
        let (vorher, vorher_refs) = (stand(&w.person), refs(&w));
        assert_eq!(w.einrichten(), Err(Fehler::GitNameBelegt), "{zustimmung}");
        // nothing at the person, no clone, no record
        assert_eq!((stand(&w.person), refs(&w)), (vorher, vorher_refs));
        assert!(w.arbeit_leer() && w.eintraege().is_empty());
        g(
            &w.person,
            &["update-ref", "-d", "refs/agenten/agent-1/zweige/x"],
        );
    }
    // (b) only foreign names stand there: a longer one with the same start, a shorter one, and another one
    w.zustimmung("erlaubt");
    for fremd in [
        "refs/agenten/agent-10/zweige/x",
        "refs/agenten/agent/basis",
        "refs/agenten/agent-2/basis",
    ] {
        g(&w.person, &["update-ref", fremd, "zwei"]);
    }
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    assert_eq!(
        g(
            &w.person,
            &[
                "rev-parse",
                "refs/agenten/agent-1/basis",
                "refs/agenten/agent-10/zweige/x"
            ]
        ),
        format!("{}\n{}\n", w.hash("main"), w.hash("zwei"))
    );
    // (c) the same agent goes on: his own anchor and his own fetched branch stand there, the record is there, the folder is full
    g(
        &w.person,
        &["update-ref", "refs/agenten/agent-1/zweige/x", "zwei"],
    );
    fs::write(w.arbeit.join("neu"), "arbeit").expect("file");
    let vorher = (stand(&w.arbeit), stand(&w.person));
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    assert_eq!((stand(&w.arbeit), stand(&w.person)), vorher);
}

/// `g-aufbau-anker`, `g-aufbau-klon` and `g-person-grundzweig-fehlt`: each fault takes back what the start made, and the same world
/// starts once the cause is gone.
#[test]
fn a_fault_of_the_set_up_leaves_nothing_behind() {
    let w = Welt::neu();
    let nichts = |w: &Welt, anker: &str| {
        assert!(w.arbeit_leer() && w.eintraege().is_empty());
        assert_eq!(w.anker(), anker);
    };
    let fehlt = angaben(&w.person, "agent-1", "fehlt");
    assert_eq!(w.mit(&fehlt, &w.arbeit), w.nein(PersonGrund::Grundzweig));
    nichts(&w, "");
    // a tag is no branch
    let tag = angaben(&w.person, "agent-1", "t");
    assert_eq!(w.mit(&tag, &w.arbeit), w.nein(PersonGrund::Grundzweig));
    nichts(&w, "");
    // a ref in the place of the folder of the anchor
    g(&w.person, &["update-ref", "refs/agenten/agent-1", "main"]);
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Anker));
    nichts(&w, &w.hash("main"));
    g(&w.person, &["update-ref", "-d", "refs/agenten/agent-1"]);
    // git cannot write into the working folder
    fs::set_permissions(&w.arbeit, fs::Permissions::from_mode(0o555)).expect("mode");
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Klon));
    fs::set_permissions(&w.arbeit, fs::Permissions::from_mode(0o755)).expect("mode");
    nichts(&w, "");
    // the record cannot be written: a folder in the place of the new file
    let agent_json = sperre_bis_frei(&w).0;
    let neu = agent_json.with_extension("neu");
    fs::create_dir(&neu).expect("folder");
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Eintrag));
    fs::remove_dir(&neu).expect("remove");
    nichts(&w, "");
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
}

/// `g-aufbau-grundzweig-bewegt`: the clone has another commit than the anchor. The anchor and the clone go again, an anchor that
/// moved meanwhile stays.
#[test]
fn a_branch_that_moves_between_the_anchor_and_the_clone_ends_the_start() {
    let w = Welt::neu();
    let agent = Agent {
        git: w.git.clone(),
        ordner: w.arbeit.clone(),
        name: "agent-1".to_owned(),
        grundzweig: "main".to_owned(),
        grenzen: Grenzen::aus(|_| None),
    };
    let datei = sperre_bis_frei(&w).0;
    let bauen = |basis: &str| {
        let e = Eintrag {
            basis: w.hash(basis),
            geteilt: true,
            geholt: true,
        };
        agent.aufbauen(&e, &Einstellungen::default(), &datei)
    };
    assert_eq!(bauen("zwei"), Err(PersonGrund::Bewegt));
    assert!(w.arbeit_leer() && w.eintraege().is_empty());
    assert_eq!(w.anker(), "");
    // counter-probe: the same call with the commit of the branch
    assert_eq!(bauen("main"), Ok(()));
    assert_eq!(w.anker(), w.hash("main"));
    // over an existing anchor never
    ordner_leeren(&w.arbeit);
    assert_eq!(bauen("zwei"), Err(PersonGrund::Anker));
    assert_eq!(w.anker(), w.hash("main"));
}

/// `g-aufbau-ort`: the folder of the agent in the work tree of the person, in his git folder, or around it.
#[test]
fn the_folder_of_the_agent_lies_apart_from_the_repository_of_the_person() {
    let w = Welt::neu();
    let person_unten = w.person.join("unten");
    let git_unten = w.git.join("unten");
    for o in [&person_unten, &git_unten] {
        fs::create_dir(o).expect("folder");
    }
    for ort in [&person_unten, &git_unten, &w.person, &w.git, &w.ordner.0] {
        assert_eq!(
            w.mit(&w.angaben(), ort),
            w.nein(PersonGrund::Ort),
            "{ort:?}"
        );
    }
    assert_eq!(w.anker(), "");
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
}

/// `g-aufbau-zwei-starts`: while one start holds the lock, a second one ends without a change; another agent starts beside it.
#[test]
fn a_second_start_at_the_same_time_ends() {
    let w = Welt::neu();
    let erster = w
        .schritt(Some(&w.angaben()), &[], &w.arbeit)
        .expect("starts")
        .expect("repository");
    let vorher = (stand(&w.arbeit), stand(&w.person));
    // the lock stands on purpose: asked once, no waiting
    assert_eq!(
        w.schritt_einmal(Some(&w.angaben()), &[], &w.arbeit)
            .map(|o| o.map(|e| e.ordner)),
        w.nein(PersonGrund::Belegt)
    );
    assert_eq!((stand(&w.arbeit), stand(&w.person)), vorher);
    let daneben = w.ordner.0.join("daneben");
    fs::create_dir(&daneben).expect("folder");
    let zwei = angaben(&w.person, "agent-2", "zwei");
    assert!(matches!(w.mit(&zwei, &daneben), Ok(Some(_))));
    drop(erster);
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
}

/// `g-start2-anker-weg`: from the second start on the anchor must stand where the record says; with `ohne-anker` it may go.
#[test]
fn a_missing_or_moved_anchor_ends_the_second_start() {
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    let anker = "refs/agenten/agent-1/basis";
    for schritt in [
        &["update-ref", anker, "zwei"][..],
        &["update-ref", "-d", anker],
    ] {
        g(&w.person, schritt);
        assert_eq!(w.einrichten(), Err(Fehler::GitAnkerFehlt), "{schritt:?}");
    }
    assert_eq!(w.anker(), "");
    w.zustimmung("ohne-anker");
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    w.zustimmung("erlaubt");
    g(&w.person, &["update-ref", anker, "main"]);
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
}

/// The record ties the folder to the repository, the name and the branch; another value or another form ends the start.
#[test]
fn a_record_of_another_agent_or_in_another_form_ends_the_start() {
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    for fremd in [
        angaben(&w.person, "agent-2", "main"),
        angaben(&w.person, "agent-1", "zwei"),
    ] {
        assert_eq!(w.mit(&fremd, &w.arbeit), w.nein(PersonGrund::Eintrag));
    }
    let datei = w.eintraege().remove(0);
    let gut = fs::read_to_string(&datei).expect("file");
    let basis = w.hash("main");
    for schlecht in [
        String::new(),
        "{}".to_owned(),
        gut.replace("geteilt", "halb"),
        gut.replace("\"geholt\":true", "\"geholt\":1"),
        gut.replace(&basis, "main"),
        gut.replacen('{', "{\"x\":1,", 1),
        gut.replace(s(&w.git), "/srv/fremd"),
    ] {
        fs::write(&datei, &schlecht).expect("file");
        assert_eq!(w.einrichten(), w.nein(PersonGrund::Eintrag), "{schlecht}");
    }
    let anderswo = w.ordner.0.join("eintrag");
    fs::write(&anderswo, &gut).expect("file");
    fs::remove_file(&datei).expect("remove");
    symlink(&anderswo, &datei).expect("link");
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Eintrag));
    fs::remove_file(&datei).expect("remove");
    fs::write(&datei, &gut).expect("file");
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    // the folder of the records readable for others
    let agenten = w.zustand.join(AGENTEN);
    fs::set_permissions(&agenten, fs::Permissions::from_mode(0o755)).expect("mode");
    assert_eq!(w.einrichten(), w.nein(PersonGrund::Eintrag));
}

/// `g-host-startordner`: programs that the agent names in his configuration never run on the host, also when the start is made
/// from his folder.
#[test]
fn nothing_the_agent_configures_runs_at_the_second_start() {
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    let marke = w.ordner.0.join("marke");
    let programm = w.ordner.0.join("programm");
    fs::write(&programm, format!("#!/bin/sh\n: > '{}'\n", s(&marke))).expect("file");
    fs::set_permissions(&programm, fs::Permissions::from_mode(0o755)).expect("mode");
    g(&w.arbeit, &["config", "core.fsmonitor", s(&programm)]);
    let aus = Command::new(std::env::current_exe().expect("test program"))
        .args([
            "--exact",
            "git_ordner::tests::start_folder_helper",
            "--nocapture",
        ])
        .env(crate::testhilfe::FALL, s(&w.ordner.0))
        .current_dir(&w.arbeit)
        .output()
        .expect("helper");
    let text = String::from_utf8_lossy(&aus.stdout);
    assert!(
        aus.status.success() && text.contains(crate::testhilfe::OK),
        "{text}{}",
        String::from_utf8_lossy(&aus.stderr)
    );
    assert!(!marke.exists());
    // counter-probe: git status there runs the program
    g(&w.arbeit, &["status"]);
    assert!(marke.exists());
}

/// The helper of the case above: the second start of the world in the folder the case names, from the folder of the agent.
#[test]
fn start_folder_helper() {
    let Some(welt) = crate::testhilfe::fall().filter(|f| f.starts_with('/')) else {
        return;
    };
    let w = fs::canonicalize(welt).expect("canonical");
    let tor = Ausfuhrtor {
        hookordner: s(&w.join("hooks")).to_owned(),
        konto: Some(konto()),
    };
    let orte = Orte {
        heim: &w.join("heim"),
        zustand: &w.join("zustand"),
        kind: &w.join("kind"),
        harness: &[],
        grenzen: Grenzen::aus(|_| None),
        container: None,
    };
    let a = angaben(&w.join("person"), "agent-1", "main");
    let r = einrichten(Some(&tor), Some(&a), &[], &w.join("arbeit"), &orte);
    assert!(matches!(r, Ok(Some(_))), "{r:?}");
    crate::testhilfe::fertig();
}

/// The repository of the person as a linked worktree and as a bare folder: the same common folder. A `.git` in another form is no
/// repository.
#[test]
fn the_common_git_folder_is_found_without_a_search_of_git() {
    let w = Welt::neu();
    let baum = w.ordner.0.join("baum");
    g(&w.person, &["worktree", "add", "-q", s(&baum), "zwei"]);
    assert_eq!(git_der_person(&w.person), Some(w.git.clone()));
    assert_eq!(git_der_person(&baum), Some(w.git.clone()));
    assert_eq!(git_der_person(&w.git), Some(w.git.clone()));
    assert_eq!(
        w.mit(&angaben(&baum, "agent-1", "main"), &w.arbeit),
        Ok(Some(w.geteilt()))
    );
    let punkt_git = baum.join(".git");
    for text in [
        "",
        "gitdir: ../person/.git/worktrees/baum\n",
        "gitdir: /srv/x\n",
        "gitdir: /srv/worktrees/x",
        "gitdir: /srv\n/worktrees/x\n",
    ] {
        fs::write(&punkt_git, text).expect("file");
        assert_eq!(git_der_person(&baum), None, "{text:?}");
    }
    fs::remove_file(&punkt_git).expect("remove");
    symlink(&w.git, &punkt_git).expect("link");
    assert_eq!(git_der_person(&baum), None);
    // a folder without a repository ends at its missing config
    let leer = w.ordner.0.join("leer");
    fs::create_dir(&leer).expect("folder");
    let r = w.mit(&angaben(&leer, "agent-1", "main"), &w.arbeit);
    assert!(matches!(
        r,
        Err(Fehler::GitPerson {
            grund: PersonGrund::ConfigDatei,
            ..
        })
    ));
}

#[test]
fn every_variable_of_the_list_ends_the_start_before_anything_is_written() {
    let w = Welt::neu();
    for n in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_NOSYSTEM",
    ] {
        let r = w.schritt(Some(&w.angaben()), &["PATH", n], &w.arbeit);
        assert_eq!(r.map(|_| ()), Err(Fehler::GitUmgebung), "{n}");
    }
    assert_eq!(w.aufrufe(), Vec::<String>::new());
    assert!(w.arbeit_leer());
    // a variable of git outside the list does not end the start (it never reaches a git call of the step: see
    // `git_trace_of_the_own_environment_never_reaches_git`)
    assert!(matches!(
        w.schritt(Some(&w.angaben()), &["GIT_TRACE"], &w.arbeit),
        Ok(Some(_))
    ));
}

#[test]
fn a_broken_key_ends_the_start_and_never_starts_without_the_gate() {
    let w = Welt::neu();
    let ort = |n: &str| w.ordner.0.join(n);
    symlink(&w.hooks, ort("hooks-link")).expect("link");
    fs::write(ort("hooks-datei"), "x\n").expect("file");
    for n in ["hooks#zwei", "hooks "] {
        fs::create_dir(ort(n)).expect("folder");
    }
    let orte = Orte {
        heim: &w.heim,
        zustand: &w.zustand,
        kind: &w.kind,
        harness: &[],
        grenzen: Grenzen::aus(|_| None),
        container: None,
    };
    for (h, konto) in [
        (PathBuf::from("hooks"), Some(konto())),
        (ort("fehlt"), Some(konto())),
        (ort("hooks-datei"), Some(konto())),
        (ort("hooks-link"), Some(konto())),
        (ort("hooks#zwei"), Some(konto())),
        (ort("hooks "), Some(konto())),
        // owned by the account
        (w.hooks.clone(), None),
    ] {
        let tor = Ausfuhrtor {
            hookordner: s(&h).to_owned(),
            konto,
        };
        let r = einrichten(Some(&tor), Some(&w.angaben()), &[], &w.arbeit, &orte);
        assert_eq!(r.map(|_| ()), Err(Fehler::HookpfadFehlt), "{h:?}");
    }
    assert_eq!(w.aufrufe(), Vec::<String>::new());
}

/// Each check at the repository of the person ends the step with its reason; he keeps every byte and no agent folder is made. The
/// checks one by one are the cases of `git_person/tests.rs`.
#[test]
fn a_check_at_the_repository_of_the_person_ends_the_start_before_anything_is_written() {
    let w = Welt::neu();
    let rot = |grund: PersonGrund| {
        let vorher = stand(&w.person);
        assert_eq!(w.einrichten(), w.nein(grund));
        assert_eq!(stand(&w.person), vorher, "{grund:?}");
        assert!(w.arbeit_leer() && w.eintraege().is_empty(), "{grund:?}");
    };
    let config = fs::read(w.git.join("config")).expect("file");
    let mut aufrufe = 0;
    for (schluessel, wert, grund, tor) in [
        (
            "werkbank.agentenrefs",
            "ja",
            PersonGrund::ZustimmungFremd,
            false,
        ),
        ("core.eol", "cr", PersonGrund::Eol, true),
        // git itself ends with this value as soon as it reads a tree: the reason is still the one of the setting
        ("core.autocrlf", "ja", PersonGrund::Autocrlf, true),
    ] {
        g(&w.person, &["config", schluessel, wert]);
        rot(grund);
        aufrufe += usize::from(tor);
        assert_eq!(w.aufrufe().len(), aufrufe, "{grund:?}");
        fs::write(w.git.join("config"), &config).expect("file");
    }
    let alternates = w.git.join("objects/info/alternates");
    fs::write(&alternates, "/fehlt\n").expect("file");
    rot(PersonGrund::Alternates);
    fs::remove_file(&alternates).expect("remove");
    let nein = w.kind.with_extension("nein");
    fs::write(&nein, "").expect("file");
    rot(PersonGrund::Einrichtung);
    fs::remove_file(&nein).expect("remove");
    // a gitlink in the branch of the agent; the same one in another branch starts (counter-probe)
    let eintrag = format!("160000,{},sub", w.hash("main"));
    g(&w.person, &["checkout", "-q", "zwei"]);
    g(
        &w.person,
        &["update-index", "--add", "--cacheinfo", &eintrag],
    );
    g(&w.person, &["commit", "-q", "-m", "sub"]);
    let zwei = angaben(&w.person, "agent-1", "zwei");
    assert_eq!(w.mit(&zwei, &w.arbeit), w.nein(PersonGrund::Gitlink));
    assert!(w.arbeit_leer() && w.anker().is_empty());
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
}

/// Each code of the export gate has its own reason; another text, or the code elsewhere than in the first line, is none of them.
#[test]
fn the_code_of_the_export_gate_gives_the_reason() {
    for (text, soll) in [
        (
            "wb-export-tor: et.hook_fehlt: x\n",
            PersonGrund::TorHookFehlt,
        ),
        (
            "wb-export-tor: et.hookordner_schreibbar: x\n",
            PersonGrund::TorSchreibbar,
        ),
        (
            "wb-export-tor: et.hook_ohne_endung\n",
            PersonGrund::TorEndung,
        ),
        (
            "wb-export-tor: et.hookpfad_falsch: x\nmehr\n",
            PersonGrund::TorHookpfad,
        ),
        ("wb-export-tor: et.hook: x\n", PersonGrund::Einrichtung),
        ("et.hook_fehlt\n", PersonGrund::Einrichtung),
        (
            "x\nwb-export-tor: et.hook_fehlt\n",
            PersonGrund::Einrichtung,
        ),
        ("", PersonGrund::Einrichtung),
    ] {
        assert_eq!(tor_grund(text.as_bytes()), soll, "{text:?}");
    }
}

#[test]
fn the_trampoline_gets_a_cleared_environment() {
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
    let env = fs::read_to_string(w.kind.with_extension("env")).expect("environment");
    let namen: Vec<&str> = env
        .lines()
        .filter_map(|z| z.split_once('=').map(|(n, _)| n))
        .collect();
    for (n, v) in UMGEBUNG {
        assert!(env.lines().any(|z| z == format!("{n}={v}")), "{n}: {env}");
    }
    // the shell adds PWD, SHLVL and `_`; nothing else of the test process comes through
    for n in &namen {
        assert!(
            UMGEBUNG.iter().any(|(u, _)| u == n) || matches!(*n, "PWD" | "SHLVL" | "_" | "OLDPWD"),
            "{n} came through: {env}"
        );
    }
}

/// The helper of the case below: with the case `spur` it runs the git calls of the step with `GIT_TRACE` in its own
/// environment; with `spur-gegen` it runs git without clearing the environment (the counter-probe). Without a case it does
/// nothing (the parent counts the line [`crate::testhilfe::OK`]).
#[test]
fn git_trace_helper() {
    let Some(fall) = crate::testhilfe::fall() else {
        return;
    };
    match fall.as_str() {
        "spur" => {
            let w = Welt::neu();
            assert_eq!(w.einrichten(), Ok(Some(w.geteilt())));
            let env = fs::read_to_string(w.kind.with_extension("env")).expect("environment");
            assert!(!env.contains("GIT_TRACE"), "{env}");
        }
        "spur-gegen" => {
            let status = Command::new(GIT).arg("version").status().expect("git");
            assert!(status.success());
        }
        _ => panic!("unknown case {fall}"),
    }
    crate::testhilfe::fertig();
}

#[test]
fn git_trace_of_the_own_environment_never_reaches_git() {
    let o = Ordner::neu("spur");
    let lauf = |fall: &str| {
        let spur = o.0.join(format!("{fall}.trace"));
        let aus = Command::new(std::env::current_exe().expect("test program"))
            .args([
                "--exact",
                "git_ordner::tests::git_trace_helper",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(crate::testhilfe::FALL, fall)
            .env("GIT_TRACE", &spur)
            .output()
            .expect("helper");
        let text = String::from_utf8_lossy(&aus.stdout).into_owned();
        assert!(
            aus.status.success() && text.contains(crate::testhilfe::OK),
            "{fall}: {text}{}",
            String::from_utf8_lossy(&aus.stderr)
        );
        spur.exists()
    };
    // the step with GIT_TRACE in its environment: no trace
    assert!(!lauf("spur"), "GIT_TRACE reached a git call of the step");
    // counter-probe: git without the cleared environment writes the trace
    assert!(lauf("spur-gegen"), "the counter-probe wrote no trace");
}

/// A clone out of time leaves neither an anchor nor a file; the next start makes both.
#[test]
fn a_clone_out_of_time_leaves_nothing() {
    let w = Welt::neu();
    let angaben = w.angaben();
    let mit = |frist| {
        let orte = Orte {
            heim: &w.heim,
            zustand: &w.zustand,
            kind: &w.kind,
            harness: &[],
            grenzen: Grenzen {
                frist,
                ..Grenzen::aus(|_| None)
            },
            container: None,
        };
        einrichten(Some(&w.tor()), Some(&angaben), &[], &w.arbeit, &orte)
            .map(|e| e.map(|e| e.ordner))
    };
    assert_eq!(mit(std::time::Duration::ZERO), w.nein(PersonGrund::Klon));
    assert!(w.arbeit_leer() && w.eintraege().is_empty());
    assert_eq!(w.anker(), "");
    // the lock of the start that ran out of time may still stand for a moment: see [`bis_frei`]
    assert_eq!(
        bis_frei(|| mit(crate::git_holen::FRIST)),
        Ok(Some(w.geteilt()))
    );
}

/// The refusal of the helper with its text: the line `lauf.git_befund` after the reason, the code of the answer unchanged.
fn abgewiesen(w: &Welt) -> Fehler {
    w.einrichten().expect_err("refused")
}

#[test]
fn a_failed_helper_shows_its_exit_code_and_its_text_in_the_diagnosis() {
    let w = Welt::neu();
    fs::write(
        w.kind.with_extension("nein"),
        "boom: Text file busy\nsecond line\n",
    )
    .expect("file");
    let f = abgewiesen(&w);
    assert_eq!(
        f,
        w.nein::<()>(PersonGrund::Einrichtung).expect_err("refusal")
    );
    assert_eq!((f.code(), f.exitcode()), ("lauf.hookpfad_fehlt", 69));
    let zeile = f.zeile();
    assert!(
        zeile.starts_with("lauf.hookpfad_fehlt: Hookpfad der Sitzung nicht einrichtbar\nlauf.git_hookpfad grund=einrichtung_pruefen\n"),
        "{zeile}"
    );
    assert!(
        zeile.ends_with("lauf.git_befund: rc=1: boom: Text file busy | second line\n"),
        "{zeile}"
    );
    assert!(w.arbeit_leer());
}

#[test]
fn the_text_of_a_failed_helper_is_cut_and_made_safe() {
    let w = Welt::neu();
    let roh = format!("a\u{1b}[31m\tb\u{e4}\u{0}c{}\n", "x".repeat(1000));
    fs::write(w.kind.with_extension("nein"), roh).expect("file");
    let zeile = abgewiesen(&w).zeile();
    let befund = zeile
        .lines()
        .find_map(|z| z.strip_prefix("lauf.git_befund: "))
        .expect("finding");
    assert!(befund.starts_with("rc=1: a?[31m?b??c"), "{befund}");
    assert!(befund.ends_with("xxx..."), "{befund}");
    assert!(befund.chars().count() <= 240 + 3, "{}", befund.len());
    assert!(befund.chars().all(|c| c.is_ascii_graphic() || c == ' '));
    assert_eq!(zeile.lines().count(), 4, "{zeile}");
}

#[test]
fn a_helper_that_does_not_start_shows_the_error_of_the_system() {
    let w = Welt::neu();
    fs::set_permissions(&w.kind, fs::Permissions::from_mode(0o644)).expect("mode");
    let zeile = abgewiesen(&w).zeile();
    assert!(
        zeile.contains("\nlauf.git_befund: start: Permission denied (os error 13)\n"),
        "{zeile}"
    );
    fs::remove_file(&w.kind).expect("remove");
    let zeile = abgewiesen(&w).zeile();
    assert!(
        zeile.contains("\nlauf.git_befund: start: No such file or directory (os error 2)\n"),
        "{zeile}"
    );
    assert!(w.arbeit_leer());
}

#[test]
fn a_code_of_the_gate_has_no_finding() {
    let w = Welt::neu();
    fs::write(
        w.kind.with_extension("nein"),
        "wb-export-tor: et.hook_fehlt\n",
    )
    .expect("file");
    let f = abgewiesen(&w);
    assert_eq!(
        f,
        w.nein::<()>(PersonGrund::TorHookFehlt)
            .expect_err("refusal")
    );
    assert!(!f.zeile().contains("lauf.git_befund"), "{}", f.zeile());
}

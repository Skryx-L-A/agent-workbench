//! The cases of step 6g with real git ([`GIT`]) and a stand-in of the trampoline: a shell script that records its arguments
//! and its environment and ends with 1 for a repository named in the file `<kind>.nein`, else with 0. The real
//! `einrichtung-pruefen` runs in `tests/git_einrichtung.rs`.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::fehler::Fehler;
use crate::konfig_form::Ausfuhrtor;
use crate::testhilfe::Ordner;

/// The world: the bare git folder `repo.git` (`core.bare=true` in its `config.worktree`) with the worktree of the agent
/// `arbeit` (branch `agent`) and the worktree of the human `mensch` (branch `main`, `core.hooksPath` in its own
/// configuration), the hook folder `hooks` and the stand-in of the trampoline `kind`.
struct Welt {
    ordner: Ordner,
    git: PathBuf,
    arbeit: PathBuf,
    mensch: PathBuf,
    hooks: PathBuf,
    kind: PathBuf,
}

/// The account of the cases: one that does not own the hook folder of the world.
fn konto() -> u32 {
    rustix::process::getuid().as_raw().wrapping_add(1)
}

/// git for the set-up of the world, in `ordner`, with an identity of the test and nothing of the own configuration.
fn g(ordner: &Path, args: &[&str]) -> String {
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

fn s(p: &Path) -> &str {
    p.to_str().expect("utf-8")
}

impl Welt {
    fn neu() -> Welt {
        let ordner = Ordner::neu("git");
        let w = ordner.0.clone();
        let saat = w.join("saat");
        fs::create_dir(&saat).expect("folder");
        g(&saat, &["init", "-q"]);
        fs::write(saat.join("a"), "a\n").expect("file");
        g(&saat, &["add", "a"]);
        g(&saat, &["commit", "-q", "-m", "a"]);
        g(&w, &["clone", "-q", "--bare", "saat", "repo.git"]);
        fs::remove_dir_all(&saat).expect("remove");
        let git = w.join("repo.git");
        g(&git, &["config", "extensions.worktreeConfig", "true"]);
        g(&git, &["config", "--unset", "core.bare"]);
        fs::write(git.join("config.worktree"), "[core]\n\tbare = true\n").expect("file");
        let mensch = w.join("mensch");
        let arbeit = w.join("arbeit");
        g(&git, &["worktree", "add", "-q", s(&mensch), "main"]);
        g(
            &git,
            &["worktree", "add", "-q", "-b", "agent", s(&arbeit), "main"],
        );
        let hooks = w.join("hooks");
        fs::create_dir(&hooks).expect("folder");
        g(
            &mensch,
            &["config", "--worktree", "core.hooksPath", s(&hooks)],
        );
        let kind = w.join("kind");
        fs::write(
            &kind,
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$0.argv\"\nenv > \"$0.env\"\n\
             if [ -f \"$0.nein\" ] && grep -qxF \"$3\" \"$0.nein\"; then exit 1; fi\nexit 0\n",
        )
        .expect("stand-in");
        fs::set_permissions(&kind, fs::Permissions::from_mode(0o755)).expect("mode");
        Welt {
            ordner,
            git,
            arbeit,
            mensch,
            hooks,
            kind,
        }
    }

    fn tor(&self) -> Ausfuhrtor {
        Ausfuhrtor {
            hookordner: s(&self.hooks).to_owned(),
            konto: Some(konto()),
        }
    }

    fn verwaltung(&self) -> PathBuf {
        self.git.join("worktrees").join("arbeit")
    }

    fn einrichten(&self) -> Result<Option<einschluss::GitOrdner>, Fehler> {
        self.einrichtung().map(|o| o.map(|e| e.ordner))
    }

    fn einrichtung(&self) -> Result<Option<Einrichtung>, Fehler> {
        einrichten(Some(&self.tor()), &[], &self.arbeit, &self.kind)
    }

    fn agent(&self, namen: &[OsString]) -> Result<Option<Eingerichtet>, Fehler> {
        agent_einrichten(&self.tor(), namen, &self.arbeit, &self.kind)
    }

    /// The calls of the stand-in of the trampoline, one line each.
    fn aufrufe(&self) -> Vec<String> {
        fs::read_to_string(self.kind.with_extension("argv"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn nein(&self, repo: &Path) {
        let mut t = fs::read_to_string(self.kind.with_extension("nein")).unwrap_or_default();
        t.push_str(s(repo));
        t.push('\n');
        fs::write(self.kind.with_extension("nein"), t).expect("file");
    }

    fn wert(&self, datei: &str, schluessel: &str) -> String {
        let f = format!("--file={}", s(&self.git.join(datei)));
        let aus = git_befehl(&[os("config"), os(&f), os("--get"), os(schluessel)])
            .output()
            .expect("git");
        String::from_utf8(aus.stdout).expect("utf-8")
    }
}

fn gut(w: &Welt) -> einschluss::GitOrdner {
    einschluss::GitOrdner {
        ordner: w.git.clone(),
        name: "arbeit".to_owned(),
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
    let vorher = fs::read(w.verwaltung().join("config.worktree")).ok();
    assert_eq!(einrichten(None, &[], &w.arbeit, &w.kind), Ok(None));
    assert_eq!(
        fs::read(w.verwaltung().join("config.worktree")).ok(),
        vorher
    );
    assert_eq!(w.aufrufe(), Vec::<String>::new());
}

#[test]
fn a_working_folder_without_git_up_to_the_root_starts_unchanged() {
    let o = Ordner::neu("ohne-git");
    let w = Welt::neu();
    assert!(
        suchen(&o.0).is_none(),
        "a .git above the temporary folder: the case cannot be told apart"
    );
    assert_eq!(
        einrichten(Some(&w.tor()), &[], &o.0, &w.kind).map(|g| g.is_none()),
        Ok(true)
    );
    assert_eq!(w.aufrufe(), Vec::<String>::new());
}

#[test]
fn the_set_up_of_a_bare_folder_passes_and_writes_the_session() {
    let w = Welt::neu();
    for o in ORDNER {
        let _ = fs::remove_dir_all(w.git.join(o));
    }
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
    // the fixed bytes, mode 0600
    let v = w.verwaltung().join("config.worktree");
    assert_eq!(
        fs::read_to_string(&v).expect("file"),
        sitzungs_konfig(s(&w.hooks))
    );
    assert_eq!(
        fs::metadata(&v).expect("file").permissions().mode() & 0o7777,
        0o600
    );
    // no leftover of the new file
    let rest: Vec<_> = fs::read_dir(w.verwaltung())
        .expect("folder")
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains("lauf-"))
        .collect();
    assert!(rest.is_empty(), "{rest:?}");
    // the keys of the session
    for (k, soll) in [
        ("extensions.worktreeConfig", "true"),
        ("branch.autoSetupMerge", "false"),
        ("push.default", "current"),
        ("push.autoSetupRemote", "false"),
        ("branch.agent.remote", "origin"),
        ("branch.agent.merge", "refs/heads/agent"),
        ("werkbank.arbeit.zweig", "agent"),
    ] {
        assert_eq!(w.wert("config", k), format!("{soll}\n"), "{k}");
    }
    // the folders, empty, 0700
    for o in ORDNER {
        let m = fs::symlink_metadata(w.git.join(o)).expect(o);
        assert!(m.is_dir(), "{o}");
        assert_eq!(m.permissions().mode() & 0o077, 0, "{o}");
    }
    // git in the worktree of the agent reads the hook folder
    let pfad = g(&w.arbeit, &["config", "--get", "core.hooksPath"]);
    assert_eq!(pfad, format!("{}\n", s(&w.hooks)));
    // einrichtung-pruefen for the agent and for the human, in this order
    let k = konto();
    assert_eq!(
        w.aufrufe(),
        vec![
            format!("--einrichtung {} {} {k}", s(&w.hooks), s(&w.arbeit)),
            format!("--einrichtung {} {} {k}", s(&w.hooks), s(&w.mensch)),
        ]
    );
}

#[test]
fn what_is_there_stays_and_old_bytes_of_the_worktree_are_replaced() {
    let w = Welt::neu();
    fs::create_dir_all(w.git.join("info")).expect("folder");
    fs::write(w.git.join("info").join("exclude"), "eigen\n").expect("file");
    fs::write(
        w.verwaltung().join("config.worktree"),
        "[core]\n\thooksPath = /anderswo\n",
    )
    .expect("file");
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
    assert_eq!(
        fs::read_to_string(w.git.join("info").join("exclude")).expect("file"),
        "eigen\n"
    );
    assert_eq!(
        fs::read_to_string(w.verwaltung().join("config.worktree")).expect("file"),
        sitzungs_konfig(s(&w.hooks))
    );
    // a file in the place of a folder is never overwritten (the starter refuses it with 5)
    fs::remove_dir_all(w.git.join("modules")).expect("remove");
    fs::write(w.git.join("modules"), "datei\n").expect("file");
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
    assert_eq!(
        fs::read_to_string(w.git.join("modules")).expect("file"),
        "datei\n"
    );
}

#[test]
fn every_variable_of_the_list_ends_the_start_before_anything_is_written() {
    let w = Welt::neu();
    let vorher = fs::read(w.verwaltung().join("config.worktree")).ok();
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
        assert_eq!(
            w.agent(&[OsString::from("PATH"), OsString::from(n)]),
            Err(Fehler::GitUmgebung),
            "{n}"
        );
    }
    assert_eq!(
        fs::read(w.verwaltung().join("config.worktree")).ok(),
        vorher
    );
    assert_eq!(w.aufrufe(), Vec::<String>::new());
    // a variable of git outside the list does not end the start (it never reaches a git call of the step: see
    // `git_trace_of_the_own_environment_never_reaches_git`)
    assert!(matches!(
        w.agent(&[OsString::from("GIT_TRACE")]),
        Ok(Some(_))
    ));
}

#[test]
fn a_broken_key_ends_the_start_and_never_starts_without_the_gate() {
    let w = Welt::neu();
    let link = w.ordner.0.join("hooks-link");
    std::os::unix::fs::symlink(&w.hooks, &link).expect("link");
    let datei = w.ordner.0.join("hooks-datei");
    fs::write(&datei, "x\n").expect("file");
    let mit_raute = w.ordner.0.join("hooks#zwei");
    fs::create_dir(&mit_raute).expect("folder");
    let mit_raum = w.ordner.0.join("hooks ");
    fs::create_dir(&mit_raum).expect("folder");
    for (h, konto) in [
        ("hooks".to_owned(), Some(konto())),
        (s(&w.ordner.0.join("fehlt")).to_owned(), Some(konto())),
        (s(&datei).to_owned(), Some(konto())),
        (s(&link).to_owned(), Some(konto())),
        (s(&mit_raute).to_owned(), Some(konto())),
        (s(&mit_raum).to_owned(), Some(konto())),
        // owned by the account
        (s(&w.hooks).to_owned(), None),
    ] {
        let tor = Ausfuhrtor {
            hookordner: h.clone(),
            konto,
        };
        assert_eq!(
            einrichten(Some(&tor), &[], &w.arbeit, &w.kind),
            Err(Fehler::HookpfadFehlt),
            "{h:?}"
        );
    }
    assert_eq!(w.aufrufe(), Vec::<String>::new());
}

#[test]
fn a_working_folder_below_a_repository_and_an_own_repository_end_the_start() {
    let w = Welt::neu();
    let unten = w.arbeit.join("unten");
    fs::create_dir(&unten).expect("folder");
    assert_eq!(
        einrichten(Some(&w.tor()), &[], &unten, &w.kind),
        Err(Fehler::HookpfadFehlt)
    );
    let eigen = w.ordner.0.join("eigen");
    fs::create_dir(&eigen).expect("folder");
    g(&eigen, &["init", "-q"]);
    assert_eq!(
        einrichten(Some(&w.tor()), &[], &eigen, &w.kind),
        Err(Fehler::GitNichtNackt(w.hooks.clone()))
    );
    // `.git` as a link
    let verweis = w.ordner.0.join("verweis");
    fs::create_dir(&verweis).expect("folder");
    std::os::unix::fs::symlink(w.arbeit.join(".git"), verweis.join(".git")).expect("link");
    assert_eq!(
        einrichten(Some(&w.tor()), &[], &verweis, &w.kind),
        Err(Fehler::HookpfadFehlt)
    );
    assert_eq!(w.aufrufe(), Vec::<String>::new());
}

#[test]
fn the_rule_of_the_bare_folder_with_its_counter_probe() {
    let nicht_nackt = |w: &Welt| -> Result<Option<einschluss::GitOrdner>, Fehler> {
        Err(Fehler::GitNichtNackt(w.hooks.clone()))
    };
    // core.bare=true in the shared config
    let w = Welt::neu();
    g(&w.git, &["config", "--file", "config", "core.bare", "true"]);
    assert_eq!(w.einrichten(), nicht_nackt(&w));
    // core.worktree in the shared config
    let w = Welt::neu();
    g(
        &w.git,
        &["config", "--file", "config", "core.worktree", s(&w.mensch)],
    );
    assert_eq!(w.einrichten(), nicht_nackt(&w));
    // config.worktree without core.bare, and without the file
    let w = Welt::neu();
    fs::write(w.git.join("config.worktree"), "").expect("file");
    assert_eq!(w.einrichten(), nicht_nackt(&w));
    fs::remove_file(w.git.join("config.worktree")).expect("remove");
    assert_eq!(w.einrichten(), nicht_nackt(&w));
    // core.bare=false in config.worktree
    let w = Welt::neu();
    fs::write(w.git.join("config.worktree"), "[core]\n\tbare = false\n").expect("file");
    assert_eq!(w.einrichten(), nicht_nackt(&w));
    // nothing was written and nothing called on the way
    assert_eq!(w.aufrufe(), Vec::<String>::new());
    // counter-probe: the right layout starts, also with core.bare=false in the shared config
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
    g(
        &w.git,
        &["config", "--file", "config", "core.bare", "false"],
    );
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
}

#[test]
fn an_included_file_ends_the_start() {
    for datei in ["config", "config.worktree"] {
        let w = Welt::neu();
        let fremd = w.ordner.0.join("fremd.cfg");
        fs::write(&fremd, "[core]\n\thooksPath = /dev/null\n").expect("file");
        g(
            &w.git,
            &["config", "--file", datei, "include.path", s(&fremd)],
        );
        assert_eq!(w.einrichten(), Err(Fehler::HookpfadFehlt), "{datei}");
        let w = Welt::neu();
        g(
            &w.git,
            &[
                "config",
                "--file",
                datei,
                "includeIf.gitdir:/.path",
                s(&fremd),
            ],
        );
        assert_eq!(w.einrichten(), Err(Fehler::HookpfadFehlt), "{datei}");
    }
}

#[test]
fn a_detached_head_and_a_refusal_of_the_agent_end_the_start() {
    let w = Welt::neu();
    let kopf = g(&w.arbeit, &["rev-parse", "HEAD"]);
    fs::write(w.verwaltung().join("HEAD"), kopf).expect("file");
    assert_eq!(w.einrichten(), Err(Fehler::HookpfadFehlt));
    let w = Welt::neu();
    w.nein(&w.arbeit);
    assert_eq!(w.einrichten(), Err(Fehler::HookpfadFehlt));
}

#[test]
fn another_branch_in_head_starts_without_tracking_with_its_counter_probe() {
    let w = Welt::neu();
    let mit = |w: &Welt, hinweis: Option<&str>| -> Result<Option<Einrichtung>, Fehler> {
        Ok(Some(Einrichtung {
            ordner: gut(w),
            hinweis: hinweis.map(str::to_owned),
        }))
    };
    // a branch of the human that no worktree has checked out, tracked from another remote
    g(&w.mensch, &["branch", "-q", "feature"]);
    g(
        &w.git,
        &[
            "config",
            "--file",
            "config",
            "branch.feature.remote",
            "oben",
        ],
    );
    // the first set-up records the branch agent and writes its tracking
    assert_eq!(w.einrichtung(), mit(&w, None));
    assert_eq!(w.wert("config", "werkbank.arbeit.zweig"), "agent\n");
    assert_eq!(w.wert("config", "branch.agent.remote"), "origin\n");
    // in the session the agent makes a new branch (checkout -b): the next start goes on, without any tracking, and the
    // common configuration stays as it is
    g(&w.arbeit, &["checkout", "-q", "-b", "neu"]);
    let vorher = fs::read(w.git.join("config")).expect("file");
    assert_eq!(
        w.einrichtung(),
        mit(
            &w,
            Some("lauf.git_zweig: agent, HEAD: neu, keine Verfolgung gesetzt")
        )
    );
    assert_eq!(fs::read(w.git.join("config")).expect("file"), vorher);
    assert_eq!(w.wert("config", "branch.neu.remote"), "");
    // HEAD on the branch feature of the human: the same, its tracking stays
    fs::write(w.verwaltung().join("HEAD"), "ref: refs/heads/feature\n").expect("file");
    assert_eq!(
        w.einrichtung(),
        mit(
            &w,
            Some("lauf.git_zweig: agent, HEAD: feature, keine Verfolgung gesetzt")
        )
    );
    assert_eq!(fs::read(w.git.join("config")).expect("file"), vorher);
    assert_eq!(w.wert("config", "branch.feature.remote"), "oben\n");
    // a detached HEAD after the first set-up: the same
    let kopf = g(&w.arbeit, &["rev-parse", "HEAD"]);
    fs::write(w.verwaltung().join("HEAD"), kopf).expect("file");
    assert_eq!(
        w.einrichtung(),
        mit(
            &w,
            Some("lauf.git_zweig: agent, HEAD: -, keine Verfolgung gesetzt")
        )
    );
    assert_eq!(fs::read(w.git.join("config")).expect("file"), vorher);
    // counter-probe: without the binding the keys of the session take the tracking of feature from the human
    fs::write(w.verwaltung().join("HEAD"), "ref: refs/heads/feature\n").expect("file");
    let zweig = zweig_lesen(&w.verwaltung());
    assert_eq!(zweig.as_deref(), Some("feature"));
    sitzung_setzen(&w.git.join("config"), zweig.as_deref()).expect("keys");
    assert_eq!(w.wert("config", "branch.feature.remote"), "origin\n");
    // back on the branch of the first set-up the tracking is written again
    g(
        &w.git,
        &[
            "config",
            "--file",
            "config",
            "--unset",
            "branch.agent.remote",
        ],
    );
    fs::write(w.verwaltung().join("HEAD"), "ref: refs/heads/agent\n").expect("file");
    assert_eq!(w.einrichtung(), mit(&w, None));
    assert_eq!(w.wert("config", "branch.agent.remote"), "origin\n");
}

#[test]
fn head_on_the_checked_out_branch_of_the_human_ends_the_start_with_its_counter_probe() {
    let fremd = |w: &Welt| -> Result<Option<einschluss::GitOrdner>, Fehler> {
        Err(Fehler::GitZweigFremd {
            zweig: "main".to_owned(),
            worktree: w.mensch.clone(),
        })
    };
    // after the first set-up
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
    fs::write(w.verwaltung().join("HEAD"), "ref: refs/heads/main\n").expect("file");
    let vorher = fs::read(w.git.join("config")).expect("file");
    assert_eq!(w.einrichten(), fremd(&w));
    assert_eq!(fs::read(w.git.join("config")).expect("file"), vorher);
    // also at the first set-up, which then records nothing
    let w = Welt::neu();
    fs::write(w.verwaltung().join("HEAD"), "ref: refs/heads/main\n").expect("file");
    assert_eq!(w.einrichten(), fremd(&w));
    assert_eq!(w.wert("config", "werkbank.arbeit.zweig"), "");
    assert_eq!(w.wert("config", "branch.main.remote"), "");
    // counter-probe: without the check the keys of the session take the tracking of the branch that the human has
    // checked out
    sitzung_setzen(
        &w.git.join("config"),
        zweig_lesen(&w.verwaltung()).as_deref(),
    )
    .expect("keys");
    assert_eq!(w.wert("config", "branch.main.remote"), "origin\n");
}

#[test]
fn every_worktree_of_the_human_needs_the_hook_path_with_its_counter_probe() {
    let fehlt = |w: &Welt, wt: &Path| -> Result<Option<einschluss::GitOrdner>, Fehler> {
        Err(Fehler::MenschHookpfadFehlt {
            worktree: wt.to_path_buf(),
            hookordner: w.hooks.clone(),
        })
    };
    // the worktree of the human without core.hooksPath
    let w = Welt::neu();
    g(
        &w.mensch,
        &["config", "--worktree", "--unset", "core.hooksPath"],
    );
    let vorher = fs::read(
        w.git
            .join("worktrees")
            .join("mensch")
            .join("config.worktree"),
    )
    .expect("file");
    assert_eq!(w.einrichten(), fehlt(&w, &w.mensch));
    // never changed silently
    assert_eq!(
        fs::read(
            w.git
                .join("worktrees")
                .join("mensch")
                .join("config.worktree")
        )
        .expect("file"),
        vorher
    );
    // counter-probe: without the check of the worktrees of the human the same world starts
    assert!(matches!(w.agent(&[]), Ok(Some(_))));
    // the hook path in the shared config only is not enough: it must stand in the worktree's own configuration
    g(
        &w.git,
        &["config", "--file", "config", "core.hooksPath", s(&w.hooks)],
    );
    assert_eq!(w.einrichten(), fehlt(&w, &w.mensch));
    // another folder
    let w = Welt::neu();
    let anders = w.ordner.0.join("anders");
    fs::create_dir(&anders).expect("folder");
    g(
        &w.mensch,
        &["config", "--worktree", "core.hooksPath", s(&anders)],
    );
    assert_eq!(w.einrichten(), fehlt(&w, &w.mensch));
    // with core.hooksPath, but einrichtung-pruefen refuses
    let w = Welt::neu();
    w.nein(&w.mensch);
    assert_eq!(w.einrichten(), fehlt(&w, &w.mensch));
    // a second, old worktree without core.hooksPath, its folder gone
    let w = Welt::neu();
    let alt = w.ordner.0.join("alt");
    g(
        &w.git,
        &["worktree", "add", "-q", "-b", "alt", s(&alt), "main"],
    );
    fs::remove_dir_all(&alt).expect("remove");
    assert_eq!(w.einrichten(), fehlt(&w, &alt));
    // and the same one still there, with core.hooksPath: the start goes on
    let w = Welt::neu();
    let alt = w.ordner.0.join("alt");
    g(
        &w.git,
        &["worktree", "add", "-q", "-b", "alt", s(&alt), "main"],
    );
    assert_eq!(w.einrichten(), fehlt(&w, &alt));
    g(
        &alt,
        &["config", "--worktree", "core.hooksPath", s(&w.hooks)],
    );
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
}

#[test]
fn the_trampoline_gets_a_cleared_environment() {
    let w = Welt::neu();
    assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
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
            assert_eq!(w.einrichten(), Ok(Some(gut(&w))));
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

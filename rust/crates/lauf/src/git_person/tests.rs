//! Each check at the repository of the person with real git, with a counter-probe: the same world without the deviation passes.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::Command;

use super::*;
use crate::git_ordner::GIT;
use crate::testhilfe::Ordner;

/// A repository `repo` with one commit as `einrichtung-umstellen` leaves it, the hook folder `hooks` and an empty home `heim`.
struct Welt {
    ordner: Ordner,
    git: PathBuf,
    hooks: PathBuf,
    heim: PathBuf,
}

fn g(ordner: &Path, args: &[&str]) -> String {
    let aus = Command::new(GIT)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(ordner)
        .args(["-c", "user.name=t", "-c", "user.email=t"])
        .args(["-c", "init.defaultBranch=main"])
        // no maintenance in the background: after a `commit` git starts one that is detached, and it removes a folder below
        // `worktrees/` that has no `gitdir` file, also the folder `worktrees` itself, while a case works in them
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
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

fn modus(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).expect("mode");
}

impl Welt {
    fn neu() -> Welt {
        let ordner = Ordner::neu("person");
        let w = ordner.0.clone();
        let (repo, hooks, heim) = (w.join("repo"), w.join("hooks"), w.join("heim"));
        for o in [&repo, &hooks, &heim] {
            fs::create_dir(o).expect("folder");
        }
        g(&repo, &["init", "-q"]);
        fs::write(repo.join("a"), "a\n").expect("file");
        g(&repo, &["add", "a"]);
        g(&repo, &["commit", "-q", "-m", "a"]);
        let git = repo.join(".git");
        let welt = Welt {
            ordner,
            git,
            hooks,
            heim,
        };
        welt.config("");
        modus(&welt.git, 0o755);
        welt
    }

    fn repo(&self) -> &Path {
        self.git.parent().expect("parent")
    }

    /// The two lines of the set-up.
    fn gut(&self) -> String {
        format!(
            "[core]\n\thooksPath = {}\n[werkbank]\n\tagentenrefs = erlaubt\n",
            self.hooks.display()
        )
    }

    /// Writes the `config` with the lines of the set-up and `dazu`.
    fn config(&self, dazu: &str) {
        self.config_roh(&format!("{}{dazu}", self.gut()));
    }

    fn config_roh(&self, text: &str) {
        let c = self.git.join("config");
        fs::write(&c, format!("[core]\n\trepositoryformatversion = 0\n{text}")).expect("config");
        modus(&c, 0o644);
    }

    fn pruefen(&self) -> Result<(), PersonGrund> {
        pruefen(&self.git, &self.hooks).and_then(|_| objekte_pruefen(&self.git))
    }

    fn zeilenende(&self) -> Result<Zeilenende, PersonGrund> {
        einstellungen_lesen(&self.git, &self.heim).map(|e| e.zeilenende)
    }
}

#[test]
fn the_config_is_a_plain_file_of_the_account_that_no_other_writes() {
    let w = Welt::neu();
    assert_eq!(w.pruefen(), Ok(()));
    let config = w.git.join("config");
    for (ort, gut) in [(&config, 0o644), (&w.git, 0o755)] {
        for bit in [0o020, 0o002] {
            modus(ort, gut | bit);
            assert_eq!(w.pruefen(), Err(PersonGrund::ConfigRechte), "{bit:o}");
        }
        modus(ort, gut);
        assert_eq!(w.pruefen(), Ok(()));
    }
    // a link to the right file, a folder, no file, a file git cannot split
    let anderswo = w.ordner.0.join("anderswo");
    fs::rename(&config, &anderswo).expect("move");
    symlink(&anderswo, &config).expect("link");
    assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei));
    fs::remove_file(&config).expect("remove");
    assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei));
    fs::create_dir(&config).expect("folder");
    assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei));
    fs::remove_dir(&config).expect("remove");
    w.config("[core\n");
    assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei));
    w.config("[core]\n\tsharedRepository = group\n");
    assert_eq!(w.pruefen(), Err(PersonGrund::Geteilt));
    w.config("");
    assert_eq!(w.pruefen(), Ok(()));
}

#[test]
fn every_hook_path_of_the_config_names_the_hook_folder_as_an_absolute_path() {
    let w = Welt::neu();
    let h = w.hooks.display().to_string();
    let verweis = w.ordner.0.join("verweis");
    symlink(&w.hooks, &verweis).expect("link");
    let pfad = |p: &str| format!("[core]\n\thooksPath = {p}\n");
    let erlaubt = "[werkbank]\n\tagentenrefs = erlaubt\n";
    let mit = |text: String| {
        w.config_roh(&format!("{text}{erlaubt}"));
        w.pruefen()
    };
    assert_eq!(mit(String::new()), Err(PersonGrund::HookpfadFehlt));
    for falsch in [
        pfad("/"),
        pfad("../hooks"),
        pfad(&format!("{h}/fehlt")),
        "[core]\n\thooksPath\n".to_owned(),
        format!("{}{}", pfad(&h), pfad("/")),
        format!("{}{}", pfad("/"), pfad(&h)),
    ] {
        assert_eq!(
            mit(falsch.clone()),
            Err(PersonGrund::HookpfadFalsch),
            "{falsch}"
        );
    }
    for gut in [
        pfad(&h),
        format!("{}{}", pfad(&h), pfad(&h)),
        pfad(&verweis.display().to_string()),
    ] {
        assert_eq!(mit(gut.clone()), Ok(()), "{gut}");
    }
}

#[test]
fn an_include_ends_the_start_in_every_file() {
    let w = Welt::neu();
    for name in ["[include]", "[includeIf \"gitdir:/\"]", "[INCLUDE]"] {
        let text = format!("{name}\n\tpath = /fehlt\n");
        w.config(&text);
        assert_eq!(w.pruefen(), Err(PersonGrund::Include), "{name}");
        w.config("");
        fs::write(w.git.join("config.worktree"), &text).expect("file");
        assert_eq!(w.pruefen(), Err(PersonGrund::Include), "{name}");
        fs::remove_file(w.git.join("config.worktree")).expect("remove");
        assert_eq!(w.pruefen(), Ok(()));
    }
}

#[test]
fn the_consent_is_one_of_two_words_and_the_last_one_counts() {
    let w = Welt::neu();
    let hook = format!("[core]\n\thooksPath = {}\n", w.hooks.display());
    for (text, soll) in [
        ("", Err(PersonGrund::ZustimmungFehlt)),
        ("agentenrefs = erlaubt", Ok(())),
        ("agentenrefs = ohne-anker", Ok(())),
        ("AgentenRefs = erlaubt", Ok(())),
        ("agentenrefs = ja", Err(PersonGrund::ZustimmungFremd)),
        ("agentenrefs = Erlaubt", Err(PersonGrund::ZustimmungFremd)),
        ("agentenrefs =", Err(PersonGrund::ZustimmungFremd)),
        ("agentenrefs", Err(PersonGrund::ZustimmungFremd)),
        (
            "agentenrefs = erlaubt\n\tagentenrefs = nein",
            Err(PersonGrund::ZustimmungFremd),
        ),
        ("agentenrefs = nein\n\tagentenrefs = erlaubt", Ok(())),
    ] {
        w.config_roh(&format!("{hook}[werkbank]\n\t{text}\n"));
        assert_eq!(w.pruefen(), soll, "{text}");
    }
    // the two words are two answers
    for (wort, soll) in [
        ("erlaubt", Zustimmung::Erlaubt),
        ("ohne-anker", Zustimmung::OhneAnker),
    ] {
        w.config_roh(&format!("{hook}[werkbank]\n\tagentenrefs = {wort}\n"));
        assert_eq!(pruefen(&w.git, &w.hooks), Ok(soll));
    }
}

/// Every `config.worktree`, with the extension on and off.
#[test]
fn a_config_worktree_of_the_person_names_no_hook_path() {
    let w = Welt::neu();
    let baeume = w.git.join("worktrees");
    let zustand = |p: &Path| {
        format!(
            "{p:?}: {:?}",
            fs::symlink_metadata(p).map(|m| m.file_type())
        )
    };
    fs::create_dir_all(baeume.join("zwei")).expect("folder");
    // a plain file below worktrees/ is no folder of a work tree
    fs::write(baeume.join("datei"), "").expect("file");
    let hook = format!("[core]\n\thooksPath = {}\n", w.hooks.display());
    for erweiterung in ["", "[extensions]\n\tworktreeConfig = true\n"] {
        w.config(erweiterung);
        for datei in [
            w.git.join("config.worktree"),
            baeume.join("zwei/config.worktree"),
        ] {
            for (text, soll) in [
                (hook.as_str(), Err(PersonGrund::HookpfadWorktree)),
                (
                    "[core]\n\tsharedRepository = group\n",
                    Err(PersonGrund::Geteilt),
                ),
                ("[core\n", Err(PersonGrund::ConfigDatei)),
                ("[core]\n\tsparseCheckout = true\n", Ok(())),
            ] {
                // a folder that goes missing under the case (seen once in a run of the whole crate) names itself in the message
                fs::write(&datei, text).unwrap_or_else(|e| {
                    panic!(
                        "file {datei:?}: {e}; {}; {}; {}",
                        zustand(&w.ordner.0),
                        zustand(&w.git),
                        zustand(&baeume)
                    )
                });
                assert_eq!(w.pruefen(), soll, "{datei:?} {text}");
            }
            fs::remove_file(&datei).expect("remove");
            symlink("/dev/null", &datei).expect("link");
            assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei), "{datei:?}");
            fs::remove_file(&datei).expect("remove");
        }
        assert_eq!(w.pruefen(), Ok(()));
    }
    // a folder that cannot be looked into (a link to itself) is not the same as one without the file
    fs::remove_dir(baeume.join("zwei")).expect("remove");
    symlink("zwei", baeume.join("zwei")).expect("link");
    assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei));
    fs::remove_file(baeume.join("zwei")).expect("remove");
    assert_eq!(w.pruefen(), Ok(()));
    // a place that cannot be listed
    fs::remove_dir_all(&baeume).expect("remove");
    assert_eq!(w.pruefen(), Ok(()));
    fs::write(&baeume, "").expect("file");
    assert_eq!(w.pruefen(), Err(PersonGrund::ConfigDatei));
}

#[test]
fn the_object_folder_is_a_folder_and_borrows_nothing() {
    let w = Welt::neu();
    let objekte = w.git.join("objects");
    let info = objekte.join("info");
    let datei = info.join("alternates");
    fs::create_dir_all(&info).expect("folder");
    for (text, soll) in [
        ("", Ok(())),
        ("\n\n", Ok(())),
        ("/fehlt/objects\n", Err(PersonGrund::Alternates)),
        ("\n/fehlt/objects", Err(PersonGrund::Alternates)),
        (" ", Err(PersonGrund::Alternates)),
    ] {
        fs::write(&datei, text).expect("file");
        assert_eq!(w.pruefen(), soll, "{text:?}");
    }
    fs::remove_file(&datei).expect("remove");
    symlink("/dev/null", &datei).expect("link");
    assert_eq!(w.pruefen(), Err(PersonGrund::Alternates));
    fs::remove_file(&datei).expect("remove");
    fs::remove_dir(&info).expect("remove");
    assert_eq!(w.pruefen(), Ok(()));
    // a folder that cannot be looked into (a link to itself)
    symlink("info", &info).expect("link");
    assert_eq!(w.pruefen(), Err(PersonGrund::Alternates));
    fs::remove_file(&info).expect("remove");
    let anderswo = w.ordner.0.join("objekte");
    fs::rename(&objekte, &anderswo).expect("move");
    assert_eq!(w.pruefen(), Err(PersonGrund::Objekte));
    symlink(&anderswo, &objekte).expect("link");
    assert_eq!(w.pruefen(), Err(PersonGrund::Objekte));
}

#[test]
fn a_submodule_in_the_tree_ends_the_start_and_one_in_another_branch_does_not() {
    let w = Welt::neu();
    let repo = w.repo();
    assert_eq!(untermodul_pruefen(&w.git, "refs/heads/main"), Ok(()));
    let kopf = g(repo, &["rev-parse", "HEAD"]);
    g(repo, &["checkout", "-q", "-b", "link"]);
    let eintrag = format!("160000,{},tief/sub", kopf.trim_end());
    g(repo, &["update-index", "--add", "--cacheinfo", &eintrag]);
    g(repo, &["commit", "-q", "-m", "link"]);
    g(repo, &["checkout", "-q", "-b", "datei", "main"]);
    fs::write(repo.join(".gitmodules"), "").expect("file");
    g(repo, &["add", ".gitmodules"]);
    g(repo, &["commit", "-q", "-m", "datei"]);
    g(repo, &["checkout", "-q", "-b", "unten", "main"]);
    fs::create_dir(repo.join("d")).expect("folder");
    for name in ["d/.gitmodules", "x.gitmodules"] {
        fs::write(repo.join(name), "").expect("file");
        g(repo, &["add", name]);
    }
    g(repo, &["commit", "-q", "-m", "unten"]);
    for (zweig, soll) in [
        ("link", Err(PersonGrund::Gitlink)),
        ("datei", Err(PersonGrund::Gitmodules)),
        // git reads the file only at the top
        ("unten", Ok(())),
        ("main", Ok(())),
        ("fehlt", Err(PersonGrund::Grundzweig)),
    ] {
        let stand = format!("refs/heads/{zweig}");
        assert_eq!(untermodul_pruefen(&w.git, &stand), soll, "{zweig}");
    }
}

#[test]
fn the_line_end_has_every_spelling_of_git_and_refuses_what_git_does_not_know() {
    let w = Welt::neu();
    let mit = |zeile: &str| {
        w.config(&format!("[core]\n\t{zeile}\n"));
        w.zeilenende()
    };
    let wahr = ["true", "TRUE", "yes", "On", "1", "2"];
    let falsch = ["false", "False", "no", "OFF", "0", ""];
    for (werte, soll) in [(wahr, "true"), (falsch, "false")] {
        for v in werte {
            let z = mit(&format!("autocrlf = {v}")).expect("known");
            assert_eq!(z.autocrlf, Some(soll), "autocrlf {v:?}");
            let z = mit(&format!("safecrlf = {v}")).expect("known");
            assert_eq!(z.safecrlf, Some(soll), "safecrlf {v:?}");
        }
    }
    assert_eq!(mit("autocrlf").expect("known").autocrlf, Some("true"));
    assert_eq!(mit("safecrlf").expect("known").safecrlf, Some("true"));
    assert_eq!(
        mit("autocrlf = INPUT").expect("known").autocrlf,
        Some("input")
    );
    assert_eq!(
        mit("safecrlf = Warn").expect("known").safecrlf,
        Some("warn")
    );
    for (v, soll) in [("lf", "lf"), ("CRLF", "crlf"), ("Native", "native")] {
        assert_eq!(mit(&format!("eol = {v}")).expect("known").eol, Some(soll));
    }
    // the last value counts
    assert_eq!(
        mit("eol = lf\n\teol = crlf").expect("known").eol,
        Some("crlf")
    );
    for (zeile, grund) in [
        ("autocrlf = warn", PersonGrund::Autocrlf),
        ("autocrlf = ja", PersonGrund::Autocrlf),
        ("safecrlf = input", PersonGrund::Safecrlf),
        ("eol = cr", PersonGrund::Eol),
        ("eol = true", PersonGrund::Eol),
        ("eol =", PersonGrund::Eol),
        ("eol", PersonGrund::Eol),
    ] {
        assert_eq!(mit(zeile), Err(grund), "{zeile}");
    }
    // not set is no fault
    w.config("");
    assert_eq!(w.zeilenende(), Ok(Zeilenende::default()));
}

/// The configuration of the person counts, the one of the repository beats it, and the other calls never read it.
#[test]
fn the_line_end_comes_from_the_configuration_of_the_person_too() {
    let w = Welt::neu();
    let global = w.heim.join(".gitconfig");
    fs::write(&global, "[core]\n\tautocrlf = input\n\teol = lf\n").expect("file");
    w.config("[core]\n\teol = crlf\n");
    assert_eq!(
        w.zeilenende(),
        Ok(Zeilenende {
            autocrlf: Some("input"),
            eol: Some("crlf"),
            safecrlf: None,
        })
    );
    fs::write(&global, "[core]\n\tautocrlf = kaputt\n").expect("file");
    assert_eq!(w.zeilenende(), Err(PersonGrund::Autocrlf));
    fs::write(&global, "[core\n").expect("file");
    assert_eq!(w.zeilenende(), Err(PersonGrund::ZeilenendeUnlesbar));
    assert_eq!(w.pruefen(), Ok(()));
}

/// The identity comes from the repository or from the home, the one of the repository beats the other; not set, empty and
/// without a value are no identity and no fault.
#[test]
fn the_identity_is_read_like_the_line_end() {
    let w = Welt::neu();
    let lesen = || {
        let e = einstellungen_lesen(&w.git, &w.heim).expect("known");
        (e.name, e.email)
    };
    let text = |t: &str| Some(OsString::from(t));
    assert_eq!(lesen(), (None, None));
    let global = w.heim.join(".gitconfig");
    fs::write(&global, "[user]\n\tname = Ada L\n\temail = a@example.org\n").expect("file");
    assert_eq!(lesen(), (text("Ada L"), text("a@example.org")));
    w.config("[user]\n\tname = Bo\n\temail =\n");
    assert_eq!(lesen(), (text("Bo"), None));
    w.config("[user]\n\tname\n");
    assert_eq!(lesen(), (None, text("a@example.org")));
}

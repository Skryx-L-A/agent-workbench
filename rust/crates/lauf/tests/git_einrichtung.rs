//! Step 6g with the real trampoline `werkbank-lauf-kind --einrichtung` and the real `einrichtung-pruefen` of the export gate
//! (contract 1, section "Eigener Git-Ordner des Agenten", point 6; contract `export-tor`, 13.4): the repository of the
//! person, an empty folder for the agent, and a hook folder that the account of the case does not own.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use lauf::fehler::{Fehler, PersonGrund};
use lauf::git_ordner::{GIT, Orte, einrichten};
use lauf::konfig_form::Ausfuhrtor;

const KIND: &str = env!("CARGO_BIN_EXE_werkbank-lauf-kind");

/// A folder of its own below the temporary folder, removed at the end.
struct Ordner(PathBuf);

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn g(ordner: &Path, args: &[&str]) {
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
}

/// Whether [`GIT`], the git of the export gate on this host, is 2.54 (contract `export-tor`, 13.3): the gate starts no git with it
/// and refuses every check with `et.git_fassung_hooks`, which "Lauf starten" reads as [`PersonGrund::Einrichtung`]. A test then
/// expects that refusal for the same cases and an empty work folder (no clone ran); on every other host its former expectations.
/// One line on the error output names the branch; nothing is skipped.
#[allow(
    clippy::print_stderr,
    reason = "the branch a test took goes to the error output of the test, one line"
)]
fn git_2_54(test: &str) -> bool {
    let aus = Command::new(GIT)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .arg("--version")
        .output()
        .expect("git --version");
    let ausgabe = String::from_utf8_lossy(&aus.stdout);
    let mut teile = ausgabe
        .trim_end()
        .strip_prefix("git version ")
        .unwrap_or_default()
        .split(['.', ' ']);
    let gesperrt = aus.status.success() && teile.next() == Some("2") && teile.next() == Some("54");
    eprintln!(
        "{test}: Zweig {}",
        if gesperrt {
            "git 2.54, Ablehnung et.git_fassung_hooks"
        } else {
            "git nach Vertrag 13.3, bisherige Erwartung"
        }
    );
    gesperrt
}

/// The answer of the gate when [`git_2_54`] holds: exit code 1 and the code alone.
const ABGELEHNT: &str = "wb-export-tor: et.git_fassung_hooks\n";

fn s(p: &Path) -> &str {
    p.to_str().expect("utf-8")
}

/// What the service says about the repository, read the way "Lauf starten" reads it: from a start file.
fn angaben(repo: &Path, name: &str, grundzweig: &str) -> start::GitAngaben {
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

/// The account of the case: not the owner of anything the case makes.
fn konto() -> u32 {
    rustix::process::getuid().as_raw().wrapping_add(1)
}

struct Welt {
    _ordner: Ordner,
    wurzel: PathBuf,
    person: PathBuf,
    arbeit: PathBuf,
    hooks: PathBuf,
}

impl Welt {
    fn neu(name: &str) -> Welt {
        let o = std::env::temp_dir().join(format!(
            "lauf-git-einrichtung-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&o);
        fs::create_dir_all(&o).expect("folder");
        fs::set_permissions(&o, fs::Permissions::from_mode(0o755)).expect("mode");
        let w = fs::canonicalize(&o).expect("canonical");
        let ordner = Ordner(w.clone());
        let (person, arbeit) = (w.join("person"), w.join("arbeit"));
        for (o, modus) in [
            (&person, 0o755),
            (&arbeit, 0o755),
            (&w.join("zustand"), 0o700),
        ] {
            fs::create_dir(o).expect("folder");
            fs::set_permissions(o, fs::Permissions::from_mode(modus)).expect("mode");
        }
        g(&person, &["init", "-q"]);
        fs::write(person.join("a"), "a\n").expect("file");
        g(&person, &["add", "a"]);
        g(&person, &["commit", "-q", "-m", "a"]);
        // the hook folder of the export gate: pre-push, pre-commit and hook.json, the account of the case named, nothing writable for it
        let hooks = w.join("hooks");
        fs::create_dir(&hooks).expect("folder");
        fs::set_permissions(&hooks, fs::Permissions::from_mode(0o755)).expect("mode");
        fs::write(hooks.join("pre-push"), "#!/bin/sh\nexit 1\n").expect("file");
        fs::set_permissions(hooks.join("pre-push"), fs::Permissions::from_mode(0o755))
            .expect("mode");
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n").expect("file");
        fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755))
            .expect("mode");
        fs::write(
            hooks.join("hook.json"),
            format!(
                "{{\"fassung\":1,\"konto\":\"{}\",\"optionen\":\"{}\",\"pflichten\":\"{}\"}}",
                konto(),
                s(&w.join("optionen.json")),
                s(&w.join("pflichten.json"))
            ),
        )
        .expect("file");
        fs::set_permissions(hooks.join("hook.json"), fs::Permissions::from_mode(0o644))
            .expect("mode");
        // what einrichtung-umstellen leaves in the repository of the person
        g(&person, &["config", "core.hooksPath", s(&hooks)]);
        g(&person, &["config", "werkbank.agentenrefs", "erlaubt"]);
        let git = person.join(".git");
        for (ort, modus) in [(&git, 0o755), (&git.join("config"), 0o644)] {
            fs::set_permissions(ort, fs::Permissions::from_mode(modus)).expect("mode");
        }
        Welt {
            _ordner: ordner,
            wurzel: w,
            person,
            arbeit,
            hooks,
        }
    }

    fn einrichten(&self) -> Result<Option<einschluss::GitOrdner>, Fehler> {
        let tor = Ausfuhrtor {
            hookordner: s(&self.hooks).to_owned(),
            konto: Some(konto()),
        };
        let orte = Orte {
            heim: &self.wurzel,
            zustand: &self.wurzel.join("zustand"),
            kind: Path::new(KIND),
            harness: &[],
            grenzen: lauf::git_holen::Grenzen::aus(|_| None),
            container: None,
        };
        let a = angaben(&self.person, "agent", "main");
        einrichten(Some(&tor), Some(&a), &[], &self.arbeit, &orte).map(|o| o.map(|e| e.ordner))
    }

    fn person(&self, grund: PersonGrund) -> Fehler {
        Fehler::GitPerson {
            grund,
            repo: self.person.clone(),
            hookordner: self.hooks.clone(),
        }
    }

    /// Whether the work folder of the agent is still empty: nothing was cloned into it.
    fn arbeit_leer(&self) -> bool {
        fs::read_dir(&self.arbeit).expect("folder").next().is_none()
    }

    /// The real `einrichtung-pruefen` for the repository of the person: its exit code and standard error.
    fn tor(&self) -> (Option<i32>, String) {
        let aus = Command::new(KIND)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .args([
                "--einrichtung",
                s(&self.hooks),
                s(&self.person),
                &konto().to_string(),
            ])
            .output()
            .expect("trampoline");
        (
            aus.status.code(),
            String::from_utf8_lossy(&aus.stderr).into_owned(),
        )
    }
}

#[test]
fn the_real_check_passes_before_and_after_the_set_up() {
    let gesperrt = git_2_54("the_real_check_passes_before_and_after_the_set_up");
    let w = Welt::neu("gut");
    let tor = if gesperrt {
        (Some(1), ABGELEHNT.to_owned())
    } else {
        (Some(0), String::new())
    };
    assert_eq!(w.tor(), tor);
    let soll = if gesperrt {
        Err(w.person(PersonGrund::Einrichtung))
    } else {
        Ok(Some(einschluss::GitOrdner {
            objekte: Some(w.person.join(".git/objects")),
            hookordner: w.hooks.clone(),
            ausgabe: None,
        }))
    };
    for _ in 0..2 {
        assert_eq!(w.einrichten(), soll);
        if gesperrt {
            assert!(w.arbeit_leer());
        }
        // the anchor and the clone do not disturb the gate
        assert_eq!(w.tor(), tor);
    }
}

#[test]
fn the_real_check_refuses_a_writable_hook_folder() {
    let gesperrt = git_2_54("the_real_check_refuses_a_writable_hook_folder");
    let w = Welt::neu("schreibbar");
    fs::set_permissions(&w.hooks, fs::Permissions::from_mode(0o777)).expect("mode");
    let grund = if gesperrt {
        PersonGrund::Einrichtung
    } else {
        PersonGrund::TorSchreibbar
    };
    assert_eq!(w.einrichten(), Err(w.person(grund)));
    if gesperrt {
        assert!(w.arbeit_leer());
    }
}

/// The own check of "Lauf starten" and the one of the gate agree: an include and a hook path in the `config.worktree` of the
/// person are red in both, and green in both once they are gone.
#[test]
fn the_real_check_refuses_a_person_whose_include_gives_another_hook_path() {
    let gesperrt =
        git_2_54("the_real_check_refuses_a_person_whose_include_gives_another_hook_path");
    let w = Welt::neu("include");
    g(&w.person, &["config", "extensions.worktreeConfig", "true"]);
    let fremd = w.wurzel.join("fremd.cfg");
    fs::write(&fremd, "[core]\n\thooksPath = /dev/null\n").expect("file");
    for (schluessel, wert, grund) in [
        ("include.path", s(&fremd), PersonGrund::Include),
        ("core.hooksPath", s(&w.hooks), PersonGrund::HookpfadWorktree),
    ] {
        g(&w.person, &["config", "--worktree", schluessel, wert]);
        assert_eq!(w.tor().0, Some(1), "{schluessel}");
        // the own check of "Lauf starten" reads the files itself and refuses before the gate, also with git 2.54
        assert_eq!(w.einrichten(), Err(w.person(grund)), "{schluessel}");
        // counter-probe: without the key the same world passes; with git 2.54 it stays refused, and nothing is cloned
        g(&w.person, &["config", "--worktree", "--unset", schluessel]);
        if gesperrt {
            assert_eq!(
                w.einrichten(),
                Err(w.person(PersonGrund::Einrichtung)),
                "{schluessel}"
            );
            assert!(w.arbeit_leer(), "{schluessel}");
            assert_eq!(w.tor(), (Some(1), ABGELEHNT.to_owned()), "{schluessel}");
        } else {
            assert!(matches!(w.einrichten(), Ok(Some(_))), "{schluessel}");
            assert_eq!(w.tor().0, Some(0), "{schluessel}");
        }
    }
}

#[test]
fn the_trampoline_refuses_another_form_of_the_check() {
    let aus = Command::new(KIND)
        .env_clear()
        .args(["--einrichtung", "/a", "/b"])
        .output()
        .expect("trampoline");
    assert_eq!(aus.status.code(), Some(64));
}

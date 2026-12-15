//! Step 6g with the real trampoline `werkbank-lauf-kind --einrichtung` and the real `einrichtung-pruefen` of the export gate
//! (contract 1, section "Git-Ordner eines verknüpften Worktrees", point 6; contract `export-tor`, 13.4): a bare git folder
//! with the worktree of the agent and of the human, and a hook folder that the account of the case does not own.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use lauf::fehler::Fehler;
use lauf::git_ordner::{GIT, einrichten};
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

fn s(p: &Path) -> &str {
    p.to_str().expect("utf-8")
}

/// The account of the case: not the owner of anything the case makes.
fn konto() -> u32 {
    rustix::process::getuid().as_raw().wrapping_add(1)
}

struct Welt {
    _ordner: Ordner,
    wurzel: PathBuf,
    git: PathBuf,
    arbeit: PathBuf,
    mensch: PathBuf,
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
        g(
            &mensch,
            &["config", "--worktree", "core.hooksPath", s(&hooks)],
        );
        Welt {
            _ordner: ordner,
            wurzel: w,
            git,
            arbeit,
            mensch,
            hooks,
        }
    }

    fn einrichten(&self) -> Result<Option<einschluss::GitOrdner>, Fehler> {
        let tor = Ausfuhrtor {
            hookordner: s(&self.hooks).to_owned(),
            konto: Some(konto()),
        };
        einrichten(Some(&tor), &[], &self.arbeit, Path::new(KIND)).map(|o| o.map(|e| e.ordner))
    }
}

#[test]
fn the_real_check_passes_for_the_agent_and_the_human() {
    let w = Welt::neu("gut");
    assert_eq!(
        w.einrichten(),
        Ok(Some(einschluss::GitOrdner {
            ordner: w.git.clone(),
            name: "arbeit".to_owned(),
        }))
    );
}

#[test]
fn the_real_check_refuses_a_writable_hook_folder() {
    let w = Welt::neu("schreibbar");
    fs::set_permissions(&w.hooks, fs::Permissions::from_mode(0o777)).expect("mode");
    assert_eq!(w.einrichten(), Err(Fehler::HookpfadFehlt));
}

#[test]
fn the_real_check_refuses_a_human_whose_include_gives_another_hook_path() {
    // `config --worktree` of the step reads the file alone and finds the hook folder; einrichtung-pruefen reads every level
    // with the included file and finds /dev/null last, so it refuses
    let w = Welt::neu("include");
    let fremd = w.wurzel.join("fremd.cfg");
    fs::write(&fremd, "[core]\n\thooksPath = /dev/null\n").expect("file");
    g(
        &w.mensch,
        &["config", "--worktree", "include.path", s(&fremd)],
    );
    assert_eq!(
        w.einrichten(),
        Err(Fehler::MenschHookpfadFehlt {
            worktree: w.mensch.clone(),
            hookordner: w.hooks.clone(),
        })
    );
    // counter-probe: without the include the same world passes
    g(
        &w.mensch,
        &["config", "--worktree", "--unset", "include.path"],
    );
    assert!(matches!(w.einrichten(), Ok(Some(_))));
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

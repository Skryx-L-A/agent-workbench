//! The git adapter against a real throw-away repository that the test makes in its own folder under the target folder of
//! cargo: a link in the tree, locked folders at any depth, a hook and settings in the configuration of the repository.
//!
//! What each test shows:
//!
//! - A link is not followed and not read (`link`). A locked folder (`90-secrets`, a dot folder, `_meta`, in any depth and
//!   in any case) is neither opened nor listed (`gesperrt`). The proof that nothing of that is read: the objects of all these
//!   files are deleted from the repository after the commit, so a read through `cat-file` would fail; the adapter still
//!   reads the other notes.
//! - [`Vault::inhalt`] hands out only a note that was read and graded: a locked path, a file of another kind and a note outside
//!   the selection give an error.
//! - The head of a real note takes effect through [`vault_lesen`]: with a byte order mark, and as unreadable when it is not closed
//!   or its first line is no key.
//! - A hook (`reference-transaction`) and a program for `core.fsmonitor` in the configuration of the repository are not run.
//!   The control that this proves something: the same git, without the settings of the adapter, runs both (the markers
//!   of both exist after a plain `git update-ref` and a plain `git status`). Then the adapter reads the vault, and both
//!   markers are still absent. The adapter's own commands (`merge-base`, `ls-tree`, `cat-file`) trigger neither, which is why the
//!   fixed `-c core.hooksPath=/dev/null` and `-c core.fsmonitor=false` in its calls are the second line of defence and not
//!   the only one.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use datentor::Vorgabe;
use serde_json::json;
use uebergang::klassen::Klassen;
use wissensquellen::git::{Fehler, GitFehler, Vault, vault_lesen};
use wissensquellen::{Quellendatei, RegelStand, Untergrenzen};

/// The own folder of one test; removed at the end.
struct Wurzel(PathBuf);

impl Wurzel {
    fn neu(name: &str) -> Self {
        let pfad = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("wq-git-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&pfad);
        fs::create_dir_all(&pfad).expect("own folder");
        Self(pfad)
    }
}

impl Drop for Wurzel {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(ordner: &Path, args: &[&str]) -> String {
    let aus = Command::new("/usr/bin/git")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", ordner)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.org")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.org")
        .current_dir(ordner)
        .args(args)
        .output()
        .expect("git starts");
    assert!(
        aus.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&aus.stderr)
    );
    String::from_utf8(aus.stdout)
        .expect("text")
        .trim()
        .to_owned()
}

fn schreibe(repo: &Path, rel: &str, inhalt: &str) {
    let pfad = repo.join(rel);
    fs::create_dir_all(pfad.parent().expect("a parent")).expect("folder");
    fs::write(pfad, inhalt).expect("file");
}

/// A script that writes its marker file when it runs.
fn skript(pfad: &Path, marke: &Path) {
    fs::write(pfad, format!("#!/bin/sh\n: > {}\n", marke.display())).expect("script");
    fs::set_permissions(pfad, fs::Permissions::from_mode(0o755)).expect("mode");
}

fn klassen() -> Klassen {
    let namen = ["oeffentlich", "intern", "vertraulich"]
        .map(str::to_owned)
        .to_vec();
    let v = Vorgabe::neu(namen, None, Vec::new(), Vec::new(), Vec::new()).expect("settings");
    Klassen::aus_vorgabe(&v)
}

/// The repository of the test: one commit on `main`, the objects of everything that must not be read deleted.
struct Probe {
    wurzel: Wurzel,
    repo: PathBuf,
    commit: String,
}

fn repo_bauen(name: &str, objekte_loeschen: bool) -> Probe {
    let wurzel = Wurzel::neu(name);
    let repo = wurzel.0.join("repo");
    fs::create_dir(&repo).expect("repo folder");
    git(&repo, &["init", "-q"]);
    git(&repo, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    schreibe(&repo, "notiz.md", "# Notiz\n");
    schreibe(&repo, "projekte/a.md", "# A\n");
    schreibe(&repo, "bild.png", "png\n");
    let gesperrt = [
        "90-secrets/geheim.md",
        "a/b/90-Secrets/tief.md",
        ".versteckt/x.md",
        "a/.git-artig/y.md",
        "_meta/m.md",
        ".obsidian/c.md",
    ];
    for (i, rel) in gesperrt.iter().enumerate() {
        schreibe(&repo, rel, &format!("geheim {i}\n"));
    }
    symlink("notiz.md", repo.join("link.md")).expect("link");
    symlink("projekte", repo.join("verweis")).expect("link");
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "x"]);
    let commit = git(&repo, &["rev-parse", "HEAD"]);
    // A read of any of these would fail: the objects are gone. (A test that commits again keeps them.)
    let zu_loeschen: &[&str] = if objekte_loeschen { &gesperrt } else { &[] };
    let weitere: &[&str] = if objekte_loeschen {
        &["link.md", "verweis", "bild.png"]
    } else {
        &[]
    };
    for rel in zu_loeschen.iter().chain(weitere) {
        let oid = git(&repo, &["rev-parse", &format!("HEAD:{rel}")]);
        let objekt = repo.join(".git/objects").join(&oid[..2]).join(&oid[2..]);
        fs::remove_file(&objekt).unwrap_or_else(|e| panic!("{}: {e}", objekt.display()));
    }
    Probe {
        wurzel,
        repo,
        commit,
    }
}

fn quellen(repo: &Path, klassen: &Klassen) -> Quellendatei {
    let wert = json!({"fassung": 1, "quellen": {"notizen": {
        "art": "markdown-vault",
        "ort": {"repo": repo.display().to_string(), "zweig": "main"},
        "datenklasse": "intern"}}});
    let bytes = serde_json::to_vec(&wert).expect("bytes");
    Quellendatei::lesen(&bytes, klassen).expect("a valid source file")
}

#[test]
fn link_und_gesperrte_ordner_werden_nicht_gelesen() {
    let p = repo_bauen("sperre", true);
    // A file of the working copy that is not in the commit is never read.
    schreibe(&p.repo, "unversioniert.md", "# nur im Arbeitsordner\n");
    let k = klassen();
    let qd = quellen(&p.repo, &k);
    let (gelesen, vault) = vault_lesen(
        &k,
        &qd,
        &BTreeMap::<String, RegelStand>::new(),
        "notizen",
        &p.commit,
        &Untergrenzen::keine(),
    )
    .expect("the vault is read");
    let pfade: Vec<&str> = gelesen.dokumente.iter().map(|d| d.pfad.as_str()).collect();
    assert_eq!(pfade, ["notiz.md", "projekte/a.md"]);
    assert_eq!(
        gelesen.ausgelassen,
        BTreeMap::from([("gesperrt", 6), ("kein-markdown", 1), ("link", 2)])
    );
    assert_eq!(vault.inhalt("link.md"), Err(GitFehler::Link));
    assert_eq!(vault.inhalt("verweis"), Err(GitFehler::Link));
    assert_eq!(
        vault.inhalt("unversioniert.md"),
        Err(GitFehler::NichtCommittet)
    );
    assert_eq!(
        vault.inhalt("notiz.md").expect("a regular file"),
        b"# Notiz\n"
    );
    assert_eq!(
        vault.inhalt("90-secrets/geheim.md"),
        Err(GitFehler::Gesperrt)
    );
    assert_eq!(
        vault.inhalt("90-secrets/gibt-es-nicht.md"),
        Err(GitFehler::Gesperrt)
    );
    assert_eq!(vault.inhalt("bild.png"), Err(GitFehler::NichtGelesen));
}

#[test]
fn inhalt_nur_fuer_gelesene_notizen() {
    // Here every object is there, so only the rule of the adapter keeps the content back.
    let p = repo_bauen("inhalt", false);
    let k = klassen();
    let mut qd = quellen(&p.repo, &k);
    qd.quellen.get_mut("notizen").expect("the source").nur = Some(vec!["projekte".to_owned()]);
    let (_, vault) = vault_lesen(
        &k,
        &qd,
        &BTreeMap::<String, RegelStand>::new(),
        "notizen",
        &p.commit,
        &Untergrenzen::keine(),
    )
    .expect("the vault is read");
    assert_eq!(vault.inhalt("projekte/a.md").expect("a note"), b"# A\n");
    assert_eq!(vault.inhalt("notiz.md"), Err(GitFehler::NichtGelesen));
    for rel in [
        "90-secrets/geheim.md",
        "a/b/90-Secrets/tief.md",
        "_meta/m.md",
    ] {
        assert_eq!(vault.inhalt(rel), Err(GitFehler::Gesperrt), "{rel}");
    }
    // A repository that is only opened has read nothing yet.
    let offen = Vault::oeffnen(&p.repo, "main", &p.commit).expect("the repository");
    assert_eq!(offen.inhalt("projekte/a.md"), Err(GitFehler::NichtGelesen));
}

#[test]
fn kopf_echter_notizen_hebt_die_klasse() {
    const FELDER: &str = "datenklasse: vertraulich\nkunde: k-brot\n";
    let p = repo_bauen("kopf", false);
    let kunde = Some("k-brot");
    let faelle = [
        (
            "bom",
            format!("\u{feff}---\n{FELDER}---\nText\n"),
            "vertraulich",
            kunde,
        ),
        (
            "gut",
            format!("---\n{FELDER}---\nText\n"),
            "vertraulich",
            kunde,
        ),
        (
            "offen",
            format!("---\n{FELDER}\nText\n"),
            "vertraulich",
            None,
        ),
        ("ohne", "Text\n\n---\n".to_owned(), "intern", None),
        (
            "zeile",
            format!("---\nSchlüssel: x\n{FELDER}---\nText\n"),
            "vertraulich",
            None,
        ),
    ];
    for (name, text, ..) in &faelle {
        schreibe(&p.repo, &format!("kopf/{name}.md"), text);
    }
    git(&p.repo, &["add", "kopf"]);
    git(&p.repo, &["commit", "-q", "-m", "heads"]);
    let commit = git(&p.repo, &["rev-parse", "HEAD"]);
    let k = klassen();
    let mut qd = quellen(&p.repo, &k);
    qd.quellen.get_mut("notizen").expect("the source").nur = Some(vec!["kopf".to_owned()]);
    let (gelesen, _) = vault_lesen(
        &k,
        &qd,
        &BTreeMap::<String, RegelStand>::new(),
        "notizen",
        &commit,
        &Untergrenzen::keine(),
    )
    .expect("the vault is read");
    let ist: Vec<(&str, &str, Option<&str>)> = gelesen
        .dokumente
        .iter()
        .map(|d| {
            (
                d.pfad.as_str(),
                d.einheit.datenklasse.as_str(),
                d.einheit.kunde.as_deref(),
            )
        })
        .collect();
    let pfade: Vec<String> = faelle
        .iter()
        .map(|(n, ..)| format!("kopf/{n}.md"))
        .collect();
    let soll: Vec<(&str, &str, Option<&str>)> = faelle
        .iter()
        .zip(&pfade)
        .map(|((_, _, klasse, kunde), pfad)| (pfad.as_str(), *klasse, *kunde))
        .collect();
    assert_eq!(ist, soll);
}

#[test]
fn haken_und_einstellungen_des_repos_laufen_nicht() {
    let p = repo_bauen("haken", true);
    let w = &p.wurzel.0;
    let haken = w.join("haken");
    fs::create_dir(&haken).expect("hooks folder");
    let (marke_haken, marke_fsm) = (w.join("marke-haken"), w.join("marke-fsmonitor"));
    skript(&haken.join("reference-transaction"), &marke_haken);
    skript(&w.join("fsmonitor.sh"), &marke_fsm);
    git(
        &p.repo,
        &["config", "core.hooksPath", &haken.display().to_string()],
    );
    git(
        &p.repo,
        &[
            "config",
            "core.fsmonitor",
            &w.join("fsmonitor.sh").display().to_string(),
        ],
    );

    // Control: the same git runs both when nothing stops it.
    git(&p.repo, &["update-ref", "refs/heads/probe", &p.commit]);
    assert!(
        marke_haken.exists(),
        "the control hook does not run: the test would prove nothing"
    );
    git(&p.repo, &["update-ref", "-d", "refs/heads/probe"]);
    git(&p.repo, &["status", "--porcelain"]);
    assert!(
        marke_fsm.exists(),
        "the control fsmonitor does not run: the test would prove nothing"
    );
    fs::remove_file(&marke_haken).expect("marker");
    fs::remove_file(&marke_fsm).expect("marker");

    // The adapter reads the vault; neither the hook nor the program runs.
    let k = klassen();
    let qd = quellen(&p.repo, &k);
    let (gelesen, _) = vault_lesen(
        &k,
        &qd,
        &BTreeMap::<String, RegelStand>::new(),
        "notizen",
        &p.commit,
        &Untergrenzen::keine(),
    )
    .expect("the vault is read");
    assert_eq!(gelesen.dokumente.len(), 2);
    assert!(!marke_haken.exists(), "a hook of the repository ran");
    assert!(!marke_fsm.exists(), "the program of core.fsmonitor ran");
}

#[test]
fn commit_ausserhalb_des_zweigs_wird_nicht_gelesen() {
    let p = repo_bauen("zweig", false);
    git(&p.repo, &["checkout", "-q", "-b", "andere"]);
    schreibe(&p.repo, "nur-andere.md", "# anders\n");
    git(&p.repo, &["add", "nur-andere.md"]);
    git(&p.repo, &["commit", "-q", "-m", "y"]);
    let fremd = git(&p.repo, &["rev-parse", "HEAD"]);
    let k = klassen();
    let qd = quellen(&p.repo, &k);
    let ergebnis = vault_lesen(
        &k,
        &qd,
        &BTreeMap::<String, RegelStand>::new(),
        "notizen",
        &fremd,
        &Untergrenzen::keine(),
    );
    assert!(matches!(
        ergebnis,
        Err(Fehler::Git(GitFehler::CommitNichtImZweig))
    ));
    // A short hash is no full commit.
    let kurz = vault_lesen(
        &k,
        &qd,
        &BTreeMap::<String, RegelStand>::new(),
        "notizen",
        &fremd[..12],
        &Untergrenzen::keine(),
    );
    assert!(matches!(kurz, Err(Fehler::Vault(_))));
    assert!(Vault::oeffnen(&p.repo, "main", &p.commit).is_ok());
}

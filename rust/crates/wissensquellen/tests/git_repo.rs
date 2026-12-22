//! The git-repo adapter against real throw-away repositories that each test makes in its own folder under the target folder of
//! cargo: the text kinds, the extensions left out, binary files, the limit per file, links, locked folders, a hook and a
//! program in the configuration of the repository, and the counts per reason.
//!
//! What each test shows:
//!
//! - Text kinds by extension are read, sorted by the bytes of the path (`textarten_werden_gelesen`).
//! - Another extension is left out; the match ignores the case, and a name without a dot from the list is read
//!   (`fremde_endung`).
//! - A NUL byte in the first 8 KiB makes a file binary; the same byte after those 8 KiB does not (`nul_datei`).
//! - A file of more than the limit is left out; exactly the limit is read (`datei_ueber_der_grenze`).
//! - The limit per file is the one of the admins: the location before the kind before the default; a value up to 16 MiB takes
//!   effect; a refused value stops the read (`grenze_der_admins_wirkt_ort_vor_art`, `grenze_bis_16_mib_wirkt`,
//!   `grenzen_abgelehnt`).
//! - The origin has the number of lines, and an empty file has none (`zeilen_stehen_in_der_herkunft`).
//! - A link is never read (`link`).
//! - A hook (`reference-transaction`) and a program for `core.fsmonitor` in the configuration of the repository do not run.
//!   The control that this proves something: the same git, without the settings of the adapter, runs both (`haken`).
//! - The counts per reason are exact for one repository with every reason (`zaehler`).
//! - A source of another kind is refused (`andere_art`).
#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use datentor::Vorgabe;
use serde_json::json;
use uebergang::klassen::Klassen;
use wissensquellen::git_repo::{Fehler, git_repo_lesen};
use wissensquellen::grenzen::{DATEI_MAX_OBEN, Grenzen};
use wissensquellen::vault::{Gelesen, Grund};
use wissensquellen::{Quellendatei, Untergrenzen};

/// The own folder of one test; removed at the end.
struct Wurzel(PathBuf);

impl Wurzel {
    fn neu(name: &str) -> Self {
        let pfad = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("git-repo-{name}-{}", std::process::id()));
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

fn schreibe(repo: &Path, rel: &str, inhalt: &[u8]) {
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

/// A repository of the test: one commit on `main` with the given files and links (link, target).
struct Probe {
    wurzel: Wurzel,
    repo: PathBuf,
    commit: String,
}

fn repo_bauen(name: &str, dateien: &[(&str, Vec<u8>)], links: &[(&str, &str)]) -> Probe {
    let wurzel = Wurzel::neu(name);
    let repo = wurzel.0.join("repo");
    fs::create_dir(&repo).expect("repo folder");
    git(&repo, &["init", "-q"]);
    git(&repo, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    for (rel, inhalt) in dateien {
        schreibe(&repo, rel, inhalt);
    }
    for (rel, ziel) in links {
        symlink(ziel, repo.join(rel)).expect("link");
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "x"]);
    let commit = git(&repo, &["rev-parse", "HEAD"]);
    Probe {
        wurzel,
        repo,
        commit,
    }
}

fn quellen(repo: &Path, art: &str) -> Quellendatei {
    let wert = json!({"fassung": 1, "quellen": {"code": {
        "art": art,
        "ort": {"repo": repo.display().to_string(), "zweig": "main"},
        "datenklasse": "intern"}}});
    let bytes = serde_json::to_vec(&wert).expect("bytes");
    Quellendatei::lesen(&bytes, &klassen()).expect("a valid source file")
}

fn lesen(p: &Probe, grenzen: &Grenzen) -> Gelesen {
    git_repo_lesen(
        &klassen(),
        &quellen(&p.repo, "git-repo"),
        "code",
        &p.commit,
        &Untergrenzen::keine(),
        grenzen,
    )
    .expect("the repository is read")
}

fn pfade(g: &Gelesen) -> Vec<&str> {
    g.dokumente.iter().map(|d| d.pfad.as_str()).collect()
}

#[test]
fn textarten_werden_gelesen() {
    let p = repo_bauen(
        "textarten",
        &[
            ("README.md", b"# Titel\n".to_vec()),
            ("doc/a.txt", b"text\n".to_vec()),
            ("src/main.rs", b"fn main() {}\n".to_vec()),
            ("Cargo.toml", b"[package]\n".to_vec()),
            ("data/x.json", b"{}\n".to_vec()),
        ],
        &[],
    );
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(
        pfade(&g),
        [
            "Cargo.toml",
            "README.md",
            "data/x.json",
            "doc/a.txt",
            "src/main.rs"
        ]
    );
    assert!(g.dokumente.iter().all(|d| d.commit == p.commit));
    assert_eq!(g.ausgelassen, BTreeMap::new());
}

#[test]
fn fremde_endung_wird_ausgelassen() {
    let p = repo_bauen(
        "endung",
        &[
            ("a.md", b"a\n".to_vec()),
            ("bild.png", b"png\n".to_vec()),
            ("tool.exe", b"exe\n".to_vec()),
            ("LICENSE", b"lizenz\n".to_vec()),
            ("NOTIZ.MD", b"gross\n".to_vec()),
            ("Run.PY", b"x = 1\n".to_vec()),
            ("Cargo.lock", b"lock\n".to_vec()),
        ],
        &[],
    );
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(pfade(&g), ["LICENSE", "NOTIZ.MD", "Run.PY", "a.md"]);
    assert_eq!(g.ausgelassen, BTreeMap::from([("kein-text", 3)]));
}

#[test]
fn nul_datei_wird_ausgelassen() {
    let mut spaet = vec![b'a'; 8192];
    spaet.push(0);
    spaet.extend_from_slice(b"rest\n");
    let p = repo_bauen(
        "nul",
        &[("daten.txt", b"abc\0def\n".to_vec()), ("spaet.txt", spaet)],
        &[],
    );
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(pfade(&g), ["spaet.txt"]);
    assert_eq!(g.ausgelassen, BTreeMap::from([("binaer", 1)]));
}

#[test]
fn datei_ueber_der_grenze_wird_ausgelassen() {
    let p = repo_bauen(
        "grenze",
        &[
            ("klein.txt", vec![b'a'; 1_048_576]),
            ("gross.txt", vec![b'a'; 1_048_577]),
        ],
        &[],
    );
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(pfade(&g), ["klein.txt"]);
    assert_eq!(g.ausgelassen, BTreeMap::from([("zu-gross", 1)]));
}

fn grenzen(wert: &serde_json::Value) -> Grenzen {
    let g = Grenzen::aus_json(Some(wert));
    assert!(g.pruefen().is_ok(), "the limits of the test are valid");
    g
}

#[test]
fn grenze_der_admins_wirkt_ort_vor_art() {
    let p = repo_bauen(
        "admins",
        &[
            ("klein.md", vec![b'a'; 1024]),
            ("mittel.txt", vec![b'b'; 100_000]),
        ],
        &[],
    );
    let art = grenzen(&json!({"arten": {"git-repo": {"datei_max": 2048}}}));
    let g = lesen(&p, &art);
    assert_eq!(pfade(&g), ["klein.md"]);
    assert_eq!(g.ausgelassen, BTreeMap::from([("zu-gross", 1)]));

    let ort = grenzen(&json!({
        "arten": {"git-repo": {"datei_max": 2048}},
        "orte": [{"zugang": "git", "ort": p.repo.display().to_string(), "datei_max": 200_000}],
    }));
    let g = lesen(&p, &ort);
    assert_eq!(pfade(&g), ["klein.md", "mittel.txt"]);
    assert_eq!(g.ausgelassen, BTreeMap::new());

    // The location of another repository does not apply.
    let fremd = grenzen(&json!({
        "arten": {"git-repo": {"datei_max": 2048}},
        "orte": [{"zugang": "git", "ort": "/anderswo/repo", "datei_max": 200_000}],
    }));
    assert_eq!(pfade(&lesen(&p, &fremd)), ["klein.md"]);
}

#[test]
fn grenze_bis_16_mib_wirkt() {
    let p = repo_bauen("sechzehn", &[("gross.txt", vec![b'a'; 2_097_152])], &[]);
    assert_eq!(pfade(&lesen(&p, &Grenzen::keine())), Vec::<&str>::new());
    let g = grenzen(&json!({"arten": {"git-repo": {"datei_max": DATEI_MAX_OBEN}}}));
    let gelesen = lesen(&p, &g);
    assert_eq!(pfade(&gelesen), ["gross.txt"]);
    assert_eq!(gelesen.dokumente[0].zeilen, Some(1));
    assert_eq!(wissensquellen::git::INHALT_MAX, DATEI_MAX_OBEN);
}

#[test]
fn grenzen_abgelehnt() {
    let p = repo_bauen("abgelehnt", &[("a.md", b"a\n".to_vec())], &[]);
    for (wert, code) in [
        (
            json!({"arten": {"git-repo": {"datei_max": 1023}}}),
            "grenzen-wert",
        ),
        (
            json!({"arten": {"git-repo": {"datei_max": 16_777_217}}}),
            "grenzen-wert",
        ),
        (
            json!({"arten": {"git-repo": {"datei_max": "1024"}}}),
            "grenzen-form",
        ),
    ] {
        let g = Grenzen::aus_json(Some(&wert));
        let e = git_repo_lesen(
            &klassen(),
            &quellen(&p.repo, "git-repo"),
            "code",
            &p.commit,
            &Untergrenzen::keine(),
            &g,
        )
        .expect_err("refused");
        let Fehler::Quelle(grund) = e else {
            panic!("a reason of the source expected, got {e:?}");
        };
        assert_eq!(grund.code(), code);
    }
}

#[test]
fn zeilen_stehen_in_der_herkunft() {
    let p = repo_bauen(
        "zeilen",
        &[
            ("a.md", b"eins\nzwei\n".to_vec()),
            ("b.md", b"eins\nzwei".to_vec()),
            ("c.md", b"\n".to_vec()),
            ("leer.md", Vec::new()),
        ],
        &[],
    );
    let g = lesen(&p, &Grenzen::keine());
    let zeilen: Vec<(&str, Option<u64>)> = g
        .dokumente
        .iter()
        .map(|d| (d.pfad.as_str(), d.zeilen))
        .collect();
    assert_eq!(
        zeilen,
        [
            ("a.md", Some(2)),
            ("b.md", Some(2)),
            ("c.md", Some(1)),
            ("leer.md", None)
        ]
    );
}

#[test]
fn link_wird_nicht_verfolgt() {
    let p = repo_bauen(
        "link",
        &[
            ("README.md", b"# R\n".to_vec()),
            ("doc/a.md", b"a\n".to_vec()),
        ],
        &[("link.md", "README.md"), ("verweis", "doc")],
    );
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(pfade(&g), ["README.md", "doc/a.md"]);
    assert_eq!(g.ausgelassen, BTreeMap::from([("link", 2)]));
}

#[test]
fn haken_und_einstellungen_des_repos_laufen_nicht() {
    let p = repo_bauen(
        "haken",
        &[
            ("notiz.md", b"# N\n".to_vec()),
            ("doc/x.txt", b"x\n".to_vec()),
        ],
        &[],
    );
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

    // The adapter reads the repository; neither the hook nor the program runs.
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(g.dokumente.len(), 2);
    assert!(!marke_haken.exists(), "a hook of the repository ran");
    assert!(!marke_fsm.exists(), "the program of core.fsmonitor ran");
}

#[test]
fn zaehler_stimmen() {
    let p = repo_bauen(
        "zaehler",
        &[
            ("README.md", b"# R\n".to_vec()),
            ("src/lib.rs", b"pub fn x() {}\n".to_vec()),
            ("img/logo.png", b"png".to_vec()),
            ("bin/tool", b"x".to_vec()),
            ("Cargo.lock", b"lock".to_vec()),
            ("daten/roh.txt", b"a\0b".to_vec()),
            ("big.txt", vec![b'a'; 1_048_577]),
            (".env", b"X=1\n".to_vec()),
            ("90-secrets/geheim.md", b"g".to_vec()),
            (".versteckt/x.md", b"x".to_vec()),
        ],
        &[("link.md", "README.md")],
    );
    let g = lesen(&p, &Grenzen::keine());
    assert_eq!(pfade(&g), ["README.md", "src/lib.rs"]);
    assert_eq!(
        g.ausgelassen,
        BTreeMap::from([
            ("binaer", 1),
            ("kein-text", 3),
            ("gesperrt", 3),
            ("link", 1),
            ("zu-gross", 1),
        ])
    );
}

#[test]
fn andere_art_wird_nicht_gelesen() {
    let p = repo_bauen("art", &[("a.md", b"a\n".to_vec())], &[]);
    let ergebnis = git_repo_lesen(
        &klassen(),
        &quellen(&p.repo, "markdown-vault"),
        "code",
        &p.commit,
        &Untergrenzen::keine(),
        &Grenzen::keine(),
    );
    assert_eq!(
        ergebnis.expect_err("a source of another kind is refused"),
        Fehler::Quelle(Grund::NichtGitRepo)
    );
}

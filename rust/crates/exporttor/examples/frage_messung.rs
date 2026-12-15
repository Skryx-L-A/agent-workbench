//! Measures the rules of A83 (contract `rust/spec/export-tor`, section 9.6, stage 15) over a checked-out public repository, for
//! the open question 9 of the contract (false alarms in real repositories):
//!
//! `cargo run --release -p exporttor --example frage_messung -- <repository> <hit-file> [<most-commits>]`
//!
//! The program asks the library, not a copy of its rules: every tracked text file and every commit message goes through
//! `exporttor::entscheid::entscheide`, and a finding of the stage `et.frage_an_person` is a hit. The tag of the rule in the
//! hit file comes from a copy of the four patterns in this file; a hit that no copy explains is counted as `unklar` (it would
//! show that the copy and the library differ). The hit file holds one line per hit (source, place, line, rules, text) and stays
//! on the machine of the run; stdout holds only counts.
//!
//! Files that are no text are skipped like the gate skips them: binary files, files over 4 MiB and files that are neither UTF-8
//! nor UTF-16 with a byte order mark. The 100 findings of one decision must not cut off a hit; a piece with more than 100 findings is counted in `abgeschnitten`. A file goes in as one piece with its real path
//! (the exception of the decorator lines in contract 9.6 needs the whole file and its ending); commit messages go in as before.

#![allow(
    clippy::print_stdout,
    reason = "the example reports its counts on stdout"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::LazyLock;

use exporttor::code::Code;
use exporttor::eingabe::{Commit, Datei, DateiArt, Eingabe, Identitaet, Seite, Ziel};
use exporttor::entscheid::entscheide;
use exporttor::optionen::Optionen;
use regex::Regex;

const PFLICHTEN: &str =
    r#"{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}"#;
const ZIEL: &str = "git.example.invalid/team/produkt";
const URL: &str = "https://git.example.invalid/team/produkt.git";
const COMMITS_JE_STUECK: usize = 20;
const DATEI_MAX: usize = 4 * 1024 * 1024;
const TEXT_MAX: usize = 200;

// The copy of the four rules, only to name the rule of a hit (see the header). The exceptions that need more than the line (a
// citation key, a decorator line of the file, the capitals in `TODO(`) are not in the copy: a hit stays explained by the copy,
// whatever the library let through.
static ANREDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\p{L}\p{N}_])@([a-z0-9][a-z0-9_-]*) [\p{L}\p{N}_]").expect("pattern")
});
const DOKU_MARKEN: [&str; 40] = [
    "param",
    "return",
    "returns",
    "throws",
    "throw",
    "see",
    "since",
    "type",
    "typedef",
    "example",
    "deprecated",
    "link",
    "inheritdoc",
    "override",
    "import",
    "keyframes",
    "font-face",
    "media",
    "charset",
    "namespace",
    "supports",
    "page",
    "layer",
    "property",
    "class",
    "requires",
    "author",
    "license",
    "module",
    "constructor",
    "extends",
    "private",
    "public",
    "static",
    "staticmethod",
    "classmethod",
    "wraps",
    "task",
    "display",
    "setup",
];
static MARKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[ \t]*(?:(?:<!--|/\*+|//[/!]?|--|#+|;+|\*)[ \t]*)?(?:FRAGE:|ANMERKUNG:|QUESTION:|NOTE TO |(?:TODO|FIXME)\([^)\s])")
        .expect("pattern")
});
static DU: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[^\p{L}\p{N}_])(?:du|dich|dir|dein|deine|deinen|deinem|deiner|euch|euer|kannst|könntest|koenntest|could you|can you|would you|will you)(?:$|[^\p{L}\p{N}_])",
    )
    .expect("pattern")
});
static BITTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)bitte prüfen|bitte pruefen|bitte klären|bitte klaeren|bitte bestätigen|please check|please confirm|please clarify|rückfrage|klärungsfrage",
    )
    .expect("pattern")
});

/// The numbers of the rules that explain a line.
fn regeln(zeile: &str) -> Vec<u8> {
    let mut aus = Vec::new();
    if ANREDE
        .captures_iter(zeile)
        .any(|c| !DOKU_MARKEN.contains(&&c[1]))
    {
        aus.push(1);
    }
    if MARKE.is_match(zeile) {
        aus.push(2);
    }
    if zeile.trim_end().ends_with('?') && DU.is_match(zeile) {
        aus.push(3);
    }
    if BITTE.is_match(zeile) {
        aus.push(4);
    }
    aus
}

/// Counts of one source (files or commit messages).
#[derive(Default)]
struct Zaehler {
    zeilen: usize,
    treffer: usize,
    je_regel: [usize; 5],
    unklar: usize,
}

impl Zaehler {
    fn treffer_zaehlen(&mut self, regeln: &[u8]) {
        self.treffer += 1;
        if regeln.is_empty() {
            self.unklar += 1;
        }
        for r in regeln {
            self.je_regel[usize::from(*r)] += 1;
        }
    }

    fn zeigen(&self, name: &str) {
        println!(
            "{name}: zeilen={} treffer={} regel1={} regel2={} regel3={} regel4={} unklar={}",
            self.zeilen,
            self.treffer,
            self.je_regel[1],
            self.je_regel[2],
            self.je_regel[3],
            self.je_regel[4],
            self.unklar
        );
    }
}

fn kurz(zeile: &str) -> String {
    zeile
        .trim_end_matches('\r')
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(TEXT_MAX)
        .collect()
}

fn eingabe(seite: Seite, aenderungen: Vec<Datei>, commits: Vec<Commit>) -> Eingabe {
    let push = seite == Seite::Push;
    Eingabe {
        seite,
        projekt: Some("p-beispiel".to_owned()),
        kunde: None,
        ziel: Ziel {
            url: URL.to_owned(),
            zweig: push.then(|| "feature/x".to_owned()),
            hauptzweig: push.then(|| "main".to_owned()),
        },
        commits,
        aenderungen,
        freigabe: None,
    }
}

/// The hits of stage 15 as `(change index or commit index, line)`, and whether the decision cut findings off.
fn treffer_von(e: &Eingabe, optionen: &Optionen, commits: bool) -> (Vec<(usize, usize)>, bool) {
    let ent = entscheide(e, optionen, Some(PFLICHTEN.as_bytes()), &[]);
    let abgeschnitten = ent.weitere > 0;
    let aus = ent
        .funde
        .iter()
        .filter(|f| f.stufe == Code::FrageAnPerson)
        .filter_map(|f| {
            let ort = if commits { f.commit } else { f.aenderung };
            Some((ort?, f.zeile?))
        })
        .collect();
    (aus, abgeschnitten)
}

fn git(repo: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let aus = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    aus.status.success().then_some(aus.stdout)
}

/// Everything one run counts.
#[derive(Default)]
struct Messung {
    treffer: String,
    dateien: Zaehler,
    nachrichten: Zaehler,
    abgeschnitten: usize,
    gesamt: usize,
    gelesen: usize,
    binaer: usize,
    kein_utf8: usize,
    zu_gross: usize,
    sonst: usize,
    je_endung: BTreeMap<String, (usize, usize)>,
}

/// The file as the library gets it (one change with its real path) and the text of its lines; `None` when the file is no text
/// for the gate.
fn stueck_von(pfad: &str, bytes: Vec<u8>) -> Option<(Datei, Option<String>)> {
    let bom = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
    let neu = |inhalt: Vec<u8>| Datei {
        pfad: pfad.to_owned(),
        art: DateiArt::Neu,
        inhalt: Some(inhalt),
    };
    match String::from_utf8(bytes) {
        Ok(t) => Some((neu(t.clone().into_bytes()), Some(t))),
        Err(e) if bom => Some((neu(e.into_bytes()), None)),
        Err(_) => None,
    }
}

impl Messung {
    /// One tracked file of the repository.
    fn datei(&mut self, repo: &Path, roh: &[u8], optionen: &Optionen) {
        self.gesamt += 1;
        let pfad = String::from_utf8_lossy(roh).into_owned();
        let voll = repo.join(&pfad);
        let Ok(meta) = fs::symlink_metadata(&voll) else {
            self.sonst += 1;
            return;
        };
        if !meta.is_file() {
            self.sonst += 1;
            return;
        }
        if meta.len() > DATEI_MAX as u64 {
            self.zu_gross += 1;
            return;
        }
        let Ok(bytes) = fs::read(&voll) else {
            self.sonst += 1;
            return;
        };
        let bom = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
        if !bom && bytes.iter().take(8000).any(|b| *b == 0) {
            self.binaer += 1;
            return;
        }
        let Some((stueck, text)) = stueck_von(&pfad, bytes) else {
            self.kein_utf8 += 1;
            return;
        };
        self.gelesen += 1;
        let zeilen: Vec<&str> = text
            .as_deref()
            .map(|t| t.split('\n').collect())
            .unwrap_or_default();
        self.dateien.zeilen += zeilen.len();
        let endung = Path::new(&pfad)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("-")
            .to_ascii_lowercase();
        let ein = self.je_endung.entry(endung).or_default();
        ein.0 += zeilen.len();
        let e = eingabe(Seite::Export, vec![stueck], Vec::new());
        let (funde, ab) = treffer_von(&e, optionen, false);
        self.abgeschnitten += usize::from(ab);
        for (_, z) in funde {
            let zeile = zeilen.get(z - 1).copied().unwrap_or("(utf-16)");
            let r = regeln(zeile);
            self.dateien.treffer_zaehlen(&r);
            ein.1 += 1;
            let _ = writeln!(
                self.treffer,
                "datei\t{pfad}\t{z}\t{}\t{}",
                benennen(&r),
                kurz(zeile)
            );
        }
    }

    /// The commit messages, newest first, at most `hoechstens`; returns how many were checked.
    fn commits(&mut self, repo: &Path, hoechstens: usize, optionen: &Optionen) -> usize {
        let n = format!("-n{hoechstens}");
        let roh = git(repo, &["log", "-z", "--format=%B", &n]).unwrap_or_default();
        let alle: Vec<String> = roh
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect();
        let ident = Identitaet {
            name: "Mira Muster".to_owned(),
            mail: "mira.muster@example.invalid".to_owned(),
        };
        for (gruppe, stueck) in alle.chunks(COMMITS_JE_STUECK).enumerate() {
            let commits: Vec<Commit> = stueck
                .iter()
                .map(|m| Commit {
                    hash: "1".repeat(40),
                    nachricht: m.clone(),
                    autor: ident.clone(),
                    committer: ident.clone(),
                })
                .collect();
            let e = eingabe(Seite::Push, Vec::new(), commits);
            let (funde, ab) = treffer_von(&e, optionen, true);
            self.abgeschnitten += usize::from(ab);
            for m in stueck {
                self.nachrichten.zeilen += m.split('\n').count();
            }
            for (c, z) in funde {
                let index = gruppe * COMMITS_JE_STUECK + c;
                let zeile = stueck[c].split('\n').nth(z - 1).unwrap_or("");
                let r = regeln(zeile);
                self.nachrichten.treffer_zaehlen(&r);
                let _ = writeln!(
                    self.treffer,
                    "commit\t{index}\t{z}\t{}\t{}",
                    benennen(&r),
                    kurz(zeile)
                );
            }
        }
        alle.len()
    }

    fn zeigen(&self, commits: usize) {
        println!(
            "dateien: tracked={} gelesen={} binaer={} kein_utf8={} zu_gross={} sonst={}",
            self.gesamt, self.gelesen, self.binaer, self.kein_utf8, self.zu_gross, self.sonst
        );
        self.dateien.zeigen("inhalt");
        println!("commits: geprueft={commits}");
        self.nachrichten.zeigen("nachrichten");
        println!("abgeschnitten={}", self.abgeschnitten);
        for (endung, (z, t)) in &self.je_endung {
            if *t > 0 {
                println!("endung {endung}: zeilen={z} treffer={t}");
            }
        }
    }
}

fn benennen(regeln: &[u8]) -> String {
    let tags: Vec<String> = regeln.iter().map(u8::to_string).collect();
    tags.join(",")
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(repo), Some(treffer_datei)) = (args.next(), args.next()) else {
        println!("usage: frage_messung <repository> <hit-file> [<most-commits>]");
        return ExitCode::from(64);
    };
    let hoechstens: usize = args
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5000)
        .max(1);
    let repo = Path::new(&repo);
    let optionen = Optionen {
        zielrepos: vec![ZIEL.to_owned()],
        ..Optionen::default()
    };
    let Some(liste) = git(repo, &["ls-files", "-z"]) else {
        println!("git ls-files failed");
        return ExitCode::from(66);
    };
    let mut m = Messung::default();
    for roh in liste.split(|b| *b == 0).filter(|p| !p.is_empty()) {
        m.datei(repo, roh, &optionen);
    }
    let commits = m.commits(repo, hoechstens, &optionen);
    if fs::write(&treffer_datei, &m.treffer).is_err() {
        println!("hit file not written");
        return ExitCode::from(73);
    }
    m.zeigen(commits);
    ExitCode::SUCCESS
}

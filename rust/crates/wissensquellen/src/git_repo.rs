//! The second adapter: the text files of a git repository at one full commit (rule Q23, section 8.2, kind `git-repo`).
//!
//! The adapter reads only. It takes the tree of one commit of the branch of its source from [`crate::git::Vault`], the
//! reader of the first adapter, and reads the text files of that tree. Every read file is graded by [`crate::einstufen`]
//! without a head: a file of a repository has no head, and a source of this kind has no rule file. Git is called only by
//! [`crate::git`], with its fixed environment, its settings against hooks and programs of the repository and its limits.
//!
//! The rule of the files is one place, [`grund`]. A file is read only when all of the following hold, checked in this order; a
//! file that fails a check is left out and counted under the first reason that applies:
//!
//! - its path is a plain path and lies in no locked folder (`gesperrt`);
//! - it is a regular file, never a link (`link`);
//! - it is in the commit (`nicht-committet`);
//! - it is a text kind by its name, see [`text_art`] (`kein-text`);
//! - it lies in the selection of the source, when the source names one (`ausserhalb-auswahl`);
//! - it is at most the limit per file of the admins in bytes, see [`crate::grenzen::Grenzen::datei_max`] (`zu-gross`);
//! - no NUL byte lies in its first [`NUL_FENSTER`] bytes (`binaer`).
//!
//! [`auswerten`] applies the rule to measured files and has no git; [`git_repo_lesen`] measures the files of a repository, reads
//! only those that pass the checks before the content, and calls it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use uebergang::klassen::Klassen;

use crate::einstufen::{Anfrage, Regeldateien, einstufen};
use crate::form::{absolut_form, commit_form, deckt, ort_norm, pfad_form, pfad_gesperrt};
use crate::git::{GitFehler, Vault};
use crate::grenzen::Grenzen;
use crate::quellen::{Art, Quelle, Quellendatei};
use crate::untergrenze::Untergrenzen;
use crate::vault::{Gelesen, Grund, Notiz};

/// The extensions of the documents and data that are read, in lower case.
pub const ENDUNGEN_DOKUMENT: &[&str] = &[
    "md", "txt", "rst", "adoc", "org", "json", "yaml", "yml", "toml", "csv",
];

/// The extensions of the source code that are read, in lower case.
pub const ENDUNGEN_QUELLTEXT: &[&str] = &[
    "rs", "py", "js", "mjs", "cjs", "ts", "tsx", "jsx", "java", "kt", "kts", "scala", "go", "c",
    "h", "cc", "cpp", "cxx", "hpp", "cs", "swift", "dart", "rb", "php", "pl", "pm", "lua", "r",
    "sh", "bash", "zsh", "ps1", "sql", "html", "htm", "css", "scss", "xml", "vue", "svelte",
    "gradle", "ini", "cfg", "tex",
];

/// The names without a dot that are read, in lower case.
pub const NAMEN: &[&str] = &[
    "readme",
    "license",
    "copying",
    "changelog",
    "notice",
    "authors",
    "makefile",
    "dockerfile",
];

/// The number of leading bytes in which a NUL byte marks a file as binary (places 0 to 8191).
pub const NUL_FENSTER: usize = 8 * 1024;

/// Why the source or the repository is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler {
    /// The source is refused before any file is read.
    Quelle(Grund),
    /// The repository is not read.
    Git(GitFehler),
}

/// What is known of one file of the commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Messung {
    /// The path in the repository, with `/`.
    pub rel: String,
    /// The size in bytes.
    pub groesse: u64,
    /// The file is a symbolic link (or anything else than a regular file); it is never followed.
    pub link: bool,
    /// The file is in the commit; `false` for a file that is only in the working copy.
    pub committet: bool,
    /// The place of the first NUL byte, when the content is known and has one.
    pub nul: Option<usize>,
    /// The number of lines, when the content is known: the number of line feeds, plus one when the file does not end in one;
    /// `None` for an empty file.
    pub zeilen: Option<u64>,
}

/// Whether the name of a path is a text kind: its extension (the part after the last dot of the file name, in ASCII lower case)
/// is in [`ENDUNGEN_DOKUMENT`] or [`ENDUNGEN_QUELLTEXT`], or, without a dot, the name is in [`NAMEN`].
#[must_use]
pub fn text_art(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel).to_ascii_lowercase();
    match name.rsplit_once('.') {
        Some((_, endung)) => {
            ENDUNGEN_DOKUMENT.contains(&endung) || ENDUNGEN_QUELLTEXT.contains(&endung)
        }
        None => NAMEN.contains(&name.as_str()),
    }
}

/// The reason a file is left out, in the order of the module documentation; `None` for a file that is read. A place of the NUL
/// byte that is not known counts as none.
#[must_use]
pub fn grund(q: &Quelle, m: &Messung, datei_max: u64) -> Option<&'static str> {
    if !pfad_form(&m.rel) || pfad_gesperrt(&m.rel) {
        Some("gesperrt")
    } else if m.link {
        Some("link")
    } else if !m.committet {
        Some("nicht-committet")
    } else if !text_art(&m.rel) {
        Some("kein-text")
    } else if q
        .nur
        .as_ref()
        .is_some_and(|nur| !nur.iter().any(|n| deckt(n, &m.rel)))
    {
        Some("ausserhalb-auswahl")
    } else if m.groesse > datei_max {
        Some("zu-gross")
    } else if m.nul.is_some_and(|n| n < NUL_FENSTER) {
        Some("binaer")
    } else {
        None
    }
}

/// The place of the first NUL byte in the first [`NUL_FENSTER`] bytes, and the number of lines.
fn messen(bytes: &[u8]) -> (Option<usize>, Option<u64>) {
    let fenster = &bytes[..bytes.len().min(NUL_FENSTER)];
    let nul = fenster.iter().position(|b| *b == 0);
    let umbrueche = bytes.split(|b| *b == b'\n').count() - 1;
    let mut zeilen = u64::try_from(umbrueche).unwrap_or(u64::MAX);
    if bytes.last().is_some_and(|b| *b != b'\n') {
        zeilen = zeilen.saturating_add(1);
    }
    (nul, (!bytes.is_empty()).then_some(zeilen))
}

/// The source and the limit per file after the checks before any file is read.
struct Lage<'a> {
    q: &'a Quelle,
    datei_max: u64,
}

/// Checks the source before anything is read: it exists, it is of the kind `git-repo`, it is on, the commit is a full hash, the
/// limits of the admins are valid, and the limit per file is known.
fn lage<'a>(
    quellen: &'a Quellendatei,
    quelle: &str,
    commit: &str,
    untergrenzen: &Untergrenzen,
    grenzen: &Grenzen,
) -> Result<Lage<'a>, Grund> {
    let q = quellen.quellen.get(quelle).ok_or(Grund::QuelleUnbekannt)?;
    if q.art != Art::GitRepo {
        return Err(Grund::NichtGitRepo);
    }
    if !q.an {
        return Err(Grund::QuelleAus);
    }
    if !commit_form(commit) {
        return Err(Grund::CommitForm);
    }
    untergrenzen.pruefen().map_err(Grund::Untergrenze)?;
    let datei_max = grenzen.datei_max(q).map_err(Grund::Grenzen)?;
    Ok(Lage { q, datei_max })
}

/// Grades the files that pass [`grund`], sorted by the bytes of the path, and counts the others per reason.
fn bewerten(
    klassen: &Klassen,
    quellen: &Quellendatei,
    l: &Lage<'_>,
    quelle: &str,
    commit: &str,
    messungen: &[Messung],
    untergrenzen: &Untergrenzen,
) -> Result<Gelesen, Grund> {
    let mut sortiert: Vec<&Messung> = messungen.iter().collect();
    sortiert.sort_by(|a, b| a.rel.as_bytes().cmp(b.rel.as_bytes()));
    let regeln = Regeldateien::new();
    let repo = ort_norm(l.q.ort_feld("repo"));
    let mut dokumente = Vec::new();
    let mut ausgelassen: BTreeMap<&'static str, usize> = BTreeMap::new();
    for m in sortiert {
        if let Some(g) = grund(l.q, m, l.datei_max) {
            *ausgelassen.entry(g).or_insert(0) += 1;
            continue;
        }
        let anfrage = Anfrage::pfad(&m.rel);
        // As in the first adapter: a piece that the grading refuses gives the reason `anfrage-form`.
        let e = einstufen(klassen, quellen, &regeln, quelle, &anfrage, untergrenzen)
            .map_err(|_| Grund::AnfrageForm)?;
        dokumente.push(Notiz {
            quelle: quelle.to_owned(),
            repo: repo.clone(),
            pfad: m.rel.clone(),
            commit: commit.to_owned(),
            zeilen: m.zeilen,
            einheit: e.einheit,
            datenklasse_herkunft: e.herkunft,
            bereich: e.bereich,
            befunde: e.befunde,
        });
    }
    Ok(Gelesen {
        dokumente,
        ausgelassen,
    })
}

/// Applies the rule of the files to measured files of a commit, without git: the checks of the source first, then each file,
/// graded one by one and sorted by the bytes of the path.
///
/// # Errors
///
/// The [`Grund`] that stops everything.
pub fn auswerten(
    klassen: &Klassen,
    quellen: &Quellendatei,
    quelle: &str,
    commit: &str,
    messungen: &[Messung],
    untergrenzen: &Untergrenzen,
    grenzen: &Grenzen,
) -> Result<Gelesen, Grund> {
    let l = lage(quellen, quelle, commit, untergrenzen, grenzen)?;
    bewerten(
        klassen,
        quellen,
        &l,
        quelle,
        commit,
        messungen,
        untergrenzen,
    )
}

/// Reads the text files of a git repository at a full commit of the branch of its source, graded one by one and sorted by
/// the bytes of the path. The result has the type of the first adapter: notes with their origin and unit, and the number of
/// the files left out per reason, without paths.
///
/// The limit per file is the one of `grenzen` for the source (the location, else the kind, else 1 MiB). A file is opened only
/// when it passes the checks before its content: a file that is too large, a link, a file of another kind or a locked path is
/// never read, and a file is never read in part.
///
/// # Errors
///
/// [`Fehler`] when the source is not read or the repository cannot be read. A file that git cannot read ends the whole read.
pub fn git_repo_lesen(
    klassen: &Klassen,
    quellen: &Quellendatei,
    quelle: &str,
    commit: &str,
    untergrenzen: &Untergrenzen,
    grenzen: &Grenzen,
) -> Result<Gelesen, Fehler> {
    let l = lage(quellen, quelle, commit, untergrenzen, grenzen).map_err(Fehler::Quelle)?;
    let repo = l.q.ort_feld("repo");
    if !absolut_form(repo) {
        return Err(Fehler::Git(GitFehler::KeinOrt));
    }
    let vault =
        Vault::oeffnen(&PathBuf::from(repo), l.q.ort_feld("zweig"), commit).map_err(Fehler::Git)?;
    let mut messungen: Vec<Messung> = vault
        .eintraege()
        .iter()
        .map(|e| Messung {
            rel: e.rel.clone(),
            groesse: e.groesse,
            link: e.link,
            committet: true,
            nul: None,
            zeilen: None,
        })
        .collect();
    let zu_lesen: Vec<usize> = (0..messungen.len())
        .filter(|i| grund(l.q, &messungen[*i], l.datei_max).is_none())
        .collect();
    vault
        .gruppen_lesen(&zu_lesen, |i, bytes| {
            (messungen[i].nul, messungen[i].zeilen) = messen(bytes);
        })
        .map_err(Fehler::Git)?;
    bewerten(
        klassen,
        quellen,
        &l,
        quelle,
        commit,
        &messungen,
        untergrenzen,
    )
    .map_err(Fehler::Quelle)
}

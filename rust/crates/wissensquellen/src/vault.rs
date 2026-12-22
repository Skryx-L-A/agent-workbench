//! The first adapter, the pure part: which files of a vault at one commit are read and how each is graded (rule Q12, section 8).
//!
//! The adapter reads only; it writes nothing into the vault, the repository or the rule file. The input is the list of the
//! files of one full commit ([`Stand`]); the module [`crate::git`] makes it from a repository. Heads of notes come from
//! the reader of `notiz-kern`.

use std::collections::BTreeMap;

use notiz_kern::text::{is_space, split_lines, strip};
use notiz_kern::{Field, parse_fields, split_blocks};
use uebergang::klassen::Klassen;

use crate::einstufen::{
    Anfrage, Befund, Datenherkunft, Einheit, KopfFeld, KopfFelder, RegelStand, Regeldateien,
    einstufen,
};
use crate::form::{commit_form, deckt, ort_norm, pfad_form, pfad_gesperrt};
use crate::grenzen;
use crate::quellen::{Art, Quelle, Quellendatei};
use crate::untergrenze::{self, Untergrenzen};

/// One file of the commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datei {
    /// The path in the vault, with `/`.
    pub rel: String,
    /// The file is a symbolic link (or anything else than a regular file); it is never followed.
    pub link: bool,
    /// The file is in the commit; `false` for a file that is only in the working copy.
    pub committet: bool,
    /// The head of the note, only for a file that is read.
    pub kopf: KopfFeld,
}

/// The files of one full commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    /// The commit, 40 or 64 lower case hex characters.
    pub commit: String,
    /// The files.
    pub dateien: Vec<Datei>,
}

/// A note that is read: origin, unit and where the data class comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notiz {
    /// The key of the source.
    pub quelle: String,
    /// The repository, normalised by section 4.4.
    pub repo: String,
    /// The path in the vault.
    pub pfad: String,
    /// The commit.
    pub commit: String,
    /// The unit for the gate.
    pub einheit: Einheit,
    /// Where the data class comes from.
    pub datenklasse_herkunft: Datenherkunft,
    /// The number of lines of the file, for the origin `zeilen` of `[1, n]`; only the adapter of a repository gives it, and not
    /// for an empty file.
    pub zeilen: Option<u64>,
    /// The area: the entry of the rule file or of the areas of the source.
    pub bereich: Option<String>,
    /// The findings on the head, sorted.
    pub befunde: Vec<Befund>,
}

/// The result: the notes sorted by the bytes of the path and the number of the files left out per reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    /// The notes.
    pub dokumente: Vec<Notiz>,
    /// The reason to the number; no path is named.
    pub ausgelassen: BTreeMap<&'static str, usize>,
}

/// Why nothing is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// The source is not in the file.
    QuelleUnbekannt,
    /// The source is no vault.
    NichtVault,
    /// The source is no git repository (kind `git-repo`).
    NichtGitRepo,
    /// The source is off.
    QuelleAus,
    /// The commit is no full hash.
    CommitForm,
    /// The rule file is missing.
    RegeldateiFehlt,
    /// The rule file is invalid.
    RegeldateiUngueltig,
    /// A head has a wrong form (cannot happen with a head made by this crate).
    AnfrageForm,
    /// The limits of the admins are refused: `untergrenze-form` or `untergrenze-datenklasse-unbekannt`.
    Untergrenze(untergrenze::Grund),
    /// The limit per file is refused: `grenzen-form` or `grenzen-wert`.
    Grenzen(grenzen::Grund),
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::QuelleUnbekannt => "quelle-unbekannt",
            Self::NichtVault => "nicht-vault",
            Self::NichtGitRepo => "nicht-git-repo",
            Self::QuelleAus => "quelle-aus",
            Self::CommitForm => "commit-form",
            Self::RegeldateiFehlt => "regeldatei-fehlt",
            Self::RegeldateiUngueltig => "regeldatei-ungueltig",
            Self::AnfrageForm => "anfrage-form",
            Self::Untergrenze(g) => g.code(),
            Self::Grenzen(g) => g.code(),
        }
    }
}

/// The reason a file is left out, in the order of section 8; `None` for a file that is read. This is the one place of the
/// rule: a file left out is not opened, so the adapter reads no head of it.
#[must_use]
pub fn ausgelassen_grund(q: &Quelle, d: &Datei) -> Option<&'static str> {
    if !pfad_form(&d.rel) || pfad_gesperrt(&d.rel) {
        Some("gesperrt")
    } else if d.link {
        Some("link")
    } else if !d.committet {
        Some("nicht-committet")
    } else if d.rel.strip_suffix(".md").is_none() {
        Some("kein-markdown")
    } else if q
        .nur
        .as_ref()
        .is_some_and(|nur| !nur.iter().any(|n| deckt(n, &d.rel)))
    {
        Some("ausserhalb-auswahl")
    } else {
        None
    }
}

/// Checks the source and its rule file before anything is read; the adapter that makes the list of files calls it first.
///
/// # Errors
///
/// The [`Grund`] that stops everything.
pub fn quelle_pruefen<'a>(
    quellen: &'a Quellendatei,
    regeln: &Regeldateien,
    quelle: &str,
    commit: &str,
) -> Result<&'a Quelle, Grund> {
    let q = quellen.quellen.get(quelle).ok_or(Grund::QuelleUnbekannt)?;
    if q.art != Art::MarkdownVault {
        return Err(Grund::NichtVault);
    }
    if !q.an {
        return Err(Grund::QuelleAus);
    }
    if !commit_form(commit) {
        return Err(Grund::CommitForm);
    }
    if q.regeldatei.is_some() {
        match regeln.get(quelle) {
            None | Some(RegelStand::Fehlt) => return Err(Grund::RegeldateiFehlt),
            Some(RegelStand::Ungueltig) => return Err(Grund::RegeldateiUngueltig),
            Some(RegelStand::Gelesen(_)) => {}
        }
    }
    Ok(q)
}

/// Reads the notes of a vault at a commit: graded one by one, sorted by the bytes of the path.
///
/// # Errors
///
/// The [`Grund`] that stops everything.
pub fn lesen(
    klassen: &Klassen,
    quellen: &Quellendatei,
    regeln: &Regeldateien,
    quelle: &str,
    stand: &Stand,
    untergrenzen: &Untergrenzen,
) -> Result<Gelesen, Grund> {
    let q = quelle_pruefen(quellen, regeln, quelle, &stand.commit)?;
    untergrenzen.pruefen().map_err(Grund::Untergrenze)?;
    let mut sortiert: Vec<&Datei> = stand.dateien.iter().collect();
    sortiert.sort_by(|a, b| a.rel.as_bytes().cmp(b.rel.as_bytes()));
    let mut dokumente = Vec::new();
    let mut ausgelassen = BTreeMap::new();
    for d in sortiert {
        if let Some(grund) = ausgelassen_grund(q, d) {
            *ausgelassen.entry(grund).or_insert(0) += 1;
            continue;
        }
        let anfrage = Anfrage::pfad(&d.rel).mit_kopf(d.kopf.clone());
        let e = einstufen(klassen, quellen, regeln, quelle, &anfrage, untergrenzen)
            .map_err(|_| Grund::AnfrageForm)?;
        dokumente.push(Notiz {
            quelle: quelle.to_owned(),
            repo: ort_norm(q.ort_feld("repo")),
            pfad: d.rel.clone(),
            commit: stand.commit.clone(),
            zeilen: None,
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

/// Whether a text starts with `---` after byte order marks and white space: it opens a head.
fn oeffnet_kopf(text: &str) -> bool {
    text.trim_start_matches(|c: char| c == '\u{feff}' || is_space(c))
        .starts_with("---")
}

/// Whether a line writes one of the two fields in a way that the reader of fields does not take as that field: with a space
/// before the colon, in quotes, indented or in another case.
fn feld_verfehlt(zeile: &str) -> bool {
    let Some((name, _)) = zeile.split_once(':') else {
        return false;
    };
    let gemeint = strip(name)
        .trim_matches(['"', '\''])
        .trim_end_matches(is_space)
        .to_lowercase();
    matches!(gemeint.as_str(), "datenklasse" | "kunde") && name != gemeint
}

/// Whether one of the two fields stands more than once in the blocks. The reader of fields keeps the last value, which can be the
/// lower class or drop the customer.
fn feld_doppelt(bloecke: &[&str]) -> bool {
    ["datenklasse", "kunde"].into_iter().any(|feld| {
        bloecke
            .iter()
            .flat_map(|b| split_lines(b))
            .filter(|z| z.split_once(':').is_some_and(|(name, _)| name == feld))
            .count()
            > 1
    })
}

/// The head of a note as far as the grading reads it. A text without a head has none. Bytes that are no UTF-8 are unreadable and
/// get the highest data class, and so does a text that opens a head which is not read in full: a block that is not closed, whose
/// first line is no `key: value`, a further block of that kind behind a good one, a line that misses one of the two fields by
/// its spelling, or one of the two fields more than once. Byte order marks at the start are dropped first. A value that is a list counts as a value that is no text: the data class is unknown
/// and the customer is several.
#[must_use]
pub fn kopf_aus_bytes(bytes: &[u8]) -> KopfFeld {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return KopfFeld::Unlesbar;
    };
    // The same rule for line ends as `notiz-kern parse`.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let (bloecke, rest) = split_blocks(&text, true);
    let verfehlt = bloecke
        .iter()
        .any(|b| split_lines(b).into_iter().any(feld_verfehlt));
    if verfehlt || feld_doppelt(&bloecke) || oeffnet_kopf(rest) {
        return KopfFeld::Unlesbar;
    }
    if bloecke.is_empty() {
        return KopfFeld::Null;
    }
    let felder = parse_fields(&bloecke);
    let text_von = |name: &str| {
        felder.get(name).map(|f| match f {
            Field::Text(t) => Some(t.clone()),
            Field::List(_) => None,
        })
    };
    KopfFeld::Felder(KopfFelder {
        datenklasse: text_von("datenklasse"),
        kunde: text_von("kunde"),
    })
}

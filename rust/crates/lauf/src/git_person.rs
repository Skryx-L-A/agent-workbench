//! The checks of step 6g at the repository of the person (contract 1, section "Eigener Git-Ordner des Agenten", point 6), before
//! anything is written and outside the enclosure. "Lauf starten" only reads here: the common `config` and every
//! `config.worktree` file by file, the object folder, the tree the agent starts from, the line end and the identity. The
//! first deviation ends the start with 69 and its own reason ([`PersonGrund`]). The rule of the hook path is the one of the
//! start check of the export gate (contract `export-tor`, 13.4, rows (b) and (c)).

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind::{NotADirectory, NotFound};
use std::path::{Path, PathBuf};

use crate::fehler::PersonGrund;
use crate::git_ordner::{git, git_befehl, option, os, platz};

/// One entry of a configuration: the name as git gives it (section and variable in lower case) and the value, `None` for a key
/// without `=`.
type Eintrag = (Vec<u8>, Option<Vec<u8>>);

/// The settings of the line end of the person, each in the one form that git knows, `None` when it is not set. They go into the
/// repository of the agent when it is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Zeilenende {
    /// `core.autocrlf`: `true`, `false` or `input`.
    pub autocrlf: Option<&'static str>,
    /// `core.eol`: `lf`, `crlf` or `native`.
    pub eol: Option<&'static str>,
    /// `core.safecrlf`: `true`, `false` or `warn`.
    pub safecrlf: Option<&'static str>,
}

/// The settings of the person for the repository of the agent: the line end and the identity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Einstellungen {
    /// The settings of the line end.
    pub zeilenende: Zeilenende,
    /// `user.name` as it stands, `None` when it is not set or empty.
    pub name: Option<OsString>,
    /// `user.email` as it stands, `None` when it is not set or empty.
    pub email: Option<OsString>,
}

impl Einstellungen {
    /// The keys that are set, with their values.
    pub fn eintraege(&self) -> impl Iterator<Item = (&'static str, &OsStr)> {
        let z = &self.zeilenende;
        [
            ("user.name", self.name.as_deref()),
            ("user.email", self.email.as_deref()),
            ("core.autocrlf", z.autocrlf.map(OsStr::new)),
            ("core.eol", z.eol.map(OsStr::new)),
            ("core.safecrlf", z.safecrlf.map(OsStr::new)),
        ]
        .into_iter()
        .filter_map(|(k, w)| Some((k, w?)))
    }
}

/// The consent of the person in `werkbank.agentenrefs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zustimmung {
    /// `erlaubt`: refs below `refs/agenten/`, so the clone of the agent shares the objects.
    Erlaubt,
    /// `ohne-anker`: no ref at the person, so the agent gets a full copy.
    OhneAnker,
}

/// The checks at the common git folder `git` of the person: `config`, the hook path, the consent and every `config.worktree`.
///
/// # Errors
/// The reason of the first deviation.
pub fn pruefen(git: &Path, hookordner: &Path) -> Result<Zustimmung, PersonGrund> {
    let config = git.join("config");
    if !platz::config_eigen(&config) {
        return Err(PersonGrund::ConfigDatei);
    }
    let eintraege = datei_eintraege(git, &config).ok_or(PersonGrund::ConfigDatei)?;
    if hat(&eintraege, b"core.sharedrepository") {
        return Err(PersonGrund::Geteilt);
    }
    if !platz::config_rechte(git, &config) {
        return Err(PersonGrund::ConfigRechte);
    }
    if bindet_ein(&eintraege) {
        return Err(PersonGrund::Include);
    }
    hookpfad_pruefen(&eintraege, hookordner)?;
    let zustimmung = zustimmung_pruefen(&eintraege)?;
    for datei in worktree_dateien(git).ok_or(PersonGrund::ConfigDatei)? {
        worktree_datei_pruefen(git, &datei)?;
    }
    Ok(zustimmung)
}

/// The object folder of the person is a folder and borrows nothing.
///
/// # Errors
/// [`PersonGrund::Objekte`] or [`PersonGrund::Alternates`].
pub fn objekte_pruefen(git: &Path) -> Result<(), PersonGrund> {
    let objekte = git.join("objects");
    if !fs::symlink_metadata(&objekte).is_ok_and(|m| m.is_dir()) {
        return Err(PersonGrund::Objekte);
    }
    alternates_pruefen(&objekte.join("info").join("alternates"))
}

/// `core.hooksPath` stands in the `config`, and every entry is an absolute path that resolves to the hook folder.
fn hookpfad_pruefen(eintraege: &[Eintrag], hookordner: &Path) -> Result<(), PersonGrund> {
    let soll = fs::canonicalize(hookordner).map_err(|_| PersonGrund::HookpfadFalsch)?;
    let mut da = false;
    for (_, wert) in eintraege.iter().filter(|(n, _)| n == b"core.hookspath") {
        da = true;
        let gut = wert
            .as_deref()
            .and_then(platz::aus_bytes)
            .map(PathBuf::from)
            .is_some_and(|p| p.is_absolute() && fs::canonicalize(p).is_ok_and(|echt| echt == soll));
        if !gut {
            return Err(PersonGrund::HookpfadFalsch);
        }
    }
    if da {
        Ok(())
    } else {
        Err(PersonGrund::HookpfadFehlt)
    }
}

/// The last value of `werkbank.agentenrefs`, the one git takes, is `erlaubt` or `ohne-anker`.
fn zustimmung_pruefen(eintraege: &[Eintrag]) -> Result<Zustimmung, PersonGrund> {
    let Some((_, wert)) = letzter(eintraege, b"werkbank.agentenrefs") else {
        return Err(PersonGrund::ZustimmungFehlt);
    };
    match wert.as_deref() {
        Some(b"erlaubt") => Ok(Zustimmung::Erlaubt),
        Some(b"ohne-anker") => Ok(Zustimmung::OhneAnker),
        _ => Err(PersonGrund::ZustimmungFremd),
    }
}

/// A `config.worktree` of the person: a plain file that names no hook path, no shared repository and no other file, whether
/// `extensions.worktreeConfig` is on or not.
fn worktree_datei_pruefen(git: &Path, datei: &Path) -> Result<(), PersonGrund> {
    if !fs::symlink_metadata(datei).is_ok_and(|m| m.is_file()) {
        return Err(PersonGrund::ConfigDatei);
    }
    let eintraege = datei_eintraege(git, datei).ok_or(PersonGrund::ConfigDatei)?;
    if bindet_ein(&eintraege) {
        Err(PersonGrund::Include)
    } else if hat(&eintraege, b"core.hookspath") {
        Err(PersonGrund::HookpfadWorktree)
    } else if hat(&eintraege, b"core.sharedrepository") {
        Err(PersonGrund::Geteilt)
    } else {
        Ok(())
    }
}

/// Every `config.worktree` of the common git folder: its own one and the one of each folder below `worktrees/`. `None` when a
/// folder or an entry cannot be read (fail closed).
fn worktree_dateien(git: &Path) -> Option<Vec<PathBuf>> {
    let mut ordner = vec![git.to_path_buf()];
    match fs::read_dir(git.join("worktrees")) {
        Ok(liste) => {
            for e in liste {
                ordner.push(e.ok()?.path());
            }
        }
        Err(e) if e.kind() == NotFound => {}
        Err(_) => return None,
    }
    let mut dateien = Vec::new();
    for o in ordner {
        let datei = o.join("config.worktree");
        match fs::symlink_metadata(&datei) {
            Ok(_) => dateien.push(datei),
            Err(e) if matches!(e.kind(), NotFound | NotADirectory) => {}
            Err(_) => return None,
        }
    }
    Some(dateien)
}

/// `objects/info/alternates` is missing or carries only empty lines; whether a named folder exists does not count.
fn alternates_pruefen(datei: &Path) -> Result<(), PersonGrund> {
    match fs::symlink_metadata(datei) {
        Err(e) if e.kind() == NotFound => return Ok(()),
        Ok(m) if m.is_file() => {}
        _ => return Err(PersonGrund::Alternates),
    }
    let inhalt = fs::read(datei).map_err(|_| PersonGrund::Alternates)?;
    if inhalt.iter().all(|b| *b == b'\n') {
        Ok(())
    } else {
        Err(PersonGrund::Alternates)
    }
}

/// The tree of `stand` in the git folder `git_dir` has no gitlink (mode 160000) and no `.gitmodules` at its top.
///
/// # Errors
/// The kind of the submodule, or [`PersonGrund::Grundzweig`] when git cannot list the tree.
pub fn untermodul_pruefen(git_dir: &Path, stand: &str) -> Result<(), PersonGrund> {
    let d = option("git-dir", git_dir);
    let args = [
        d.as_os_str(),
        os("ls-tree"),
        os("-r"),
        os("-z"),
        os("--full-tree"),
        os(stand),
    ];
    let Some((0, aus)) = git(&args) else {
        return Err(PersonGrund::Grundzweig);
    };
    for zeile in aus.split(|b| *b == 0) {
        if zeile.starts_with(b"160000 ") {
            return Err(PersonGrund::Gitlink);
        }
        if zeile.ends_with(b"\t.gitmodules") {
            return Err(PersonGrund::Gitmodules);
        }
    }
    Ok(())
}

/// The settings that hold in the repository of the person, read with the configuration of the system and of the person (`heim`):
/// the identity mostly stands in the one of the person, and under Windows `core.autocrlf` in the one of the system. Nothing but
/// `HOME` comes from outside. An identity that is not set is no fault.
///
/// # Errors
/// The key whose value git does not know, or [`PersonGrund::ZeilenendeUnlesbar`].
pub fn einstellungen_lesen(git_dir: &Path, heim: &Path) -> Result<Einstellungen, PersonGrund> {
    let d = option("git-dir", git_dir);
    let mut c = git_befehl(&[d.as_os_str(), os("config"), os("--list"), os("-z")]);
    let aus = c
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_GLOBAL")
        .env("HOME", heim)
        .output()
        .ok()
        .filter(|a| a.status.success())
        .ok_or(PersonGrund::ZeilenendeUnlesbar)?;
    let e = eintraege_lesen(&aus.stdout);
    let text = |name: &[u8]| {
        letzter(&e, name)
            .and_then(|(_, wert)| wert.as_deref())
            .filter(|w| !w.is_empty())
            .and_then(platz::aus_bytes)
    };
    let zeilenende = Zeilenende {
        autocrlf: wert_lesen(
            git_dir,
            &e,
            b"core.autocrlf",
            &["input"],
            true,
            PersonGrund::Autocrlf,
        )?,
        eol: wert_lesen(
            git_dir,
            &e,
            b"core.eol",
            &["lf", "crlf", "native"],
            false,
            PersonGrund::Eol,
        )?,
        safecrlf: wert_lesen(
            git_dir,
            &e,
            b"core.safecrlf",
            &["warn"],
            true,
            PersonGrund::Safecrlf,
        )?,
    };
    Ok(Einstellungen {
        zeilenende,
        name: text(b"user.name"),
        email: text(b"user.email"),
    })
}

/// The setting `name` in its one form: one of `worte` in any case, else with `bool` a truth value as git reads it (a key
/// without a value is true); `None` when it is not set, `grund` for a value git does not know. The call of git names the git folder
/// `git_dir`, so it searches for none.
fn wert_lesen(
    git_dir: &Path,
    eintraege: &[Eintrag],
    name: &[u8],
    worte: &[&'static str],
    bool: bool,
    grund: PersonGrund,
) -> Result<Option<&'static str>, PersonGrund> {
    let Some((_, wert)) = letzter(eintraege, name) else {
        return Ok(None);
    };
    let Some(text) = wert else {
        return if bool { Ok(Some("true")) } else { Err(grund) };
    };
    if let Some(w) = worte
        .iter()
        .find(|w| text.eq_ignore_ascii_case(w.as_bytes()))
    {
        return Ok(Some(w));
    }
    if !bool {
        return Err(grund);
    }
    // git itself decides about every other spelling (yes, on, 1, no, off, 0, the empty text, a number)
    let mut setzung = OsString::from("werkbank.wert=");
    setzung.push(platz::aus_bytes(text).ok_or(grund)?);
    let d = option("git-dir", git_dir);
    let args = [
        d.as_os_str(),
        os("-c"),
        setzung.as_os_str(),
        os("config"),
        os("--type=bool"),
        os("--get"),
        os("werkbank.wert"),
    ];
    match git(&args) {
        // with --type=bool git writes nothing but these two words
        Some((0, aus)) if aus == b"true\n" => Ok(Some("true")),
        Some((0, _)) => Ok(Some("false")),
        _ => Err(grund),
    }
}

/// The entries of the file `datei` alone, never of an included file; `None` when git cannot read it. The call names the git folder
/// `git` of the person, so it searches for none.
fn datei_eintraege(git_ordner: &Path, datei: &Path) -> Option<Vec<Eintrag>> {
    let (d, f) = (option("git-dir", git_ordner), option("file", datei));
    match git(&[
        d.as_os_str(),
        os("config"),
        f.as_os_str(),
        os("--list"),
        os("-z"),
    ]) {
        Some((0, aus)) => Some(eintraege_lesen(&aus)),
        _ => None,
    }
}

/// The output of `git config --list -z`: per entry the name, LF and the value, or the name alone for a key without `=`.
fn eintraege_lesen(aus: &[u8]) -> Vec<Eintrag> {
    aus.split(|b| *b == 0)
        .filter(|e| !e.is_empty())
        .map(|e| match e.iter().position(|b| *b == b'\n') {
            Some(i) => (e[..i].to_vec(), Some(e[i + 1..].to_vec())),
            None => (e.to_vec(), None),
        })
        .collect()
}

fn hat(eintraege: &[Eintrag], name: &[u8]) -> bool {
    eintraege.iter().any(|(n, _)| n == name)
}

/// The last entry of `name`, the one git takes.
fn letzter<'a>(eintraege: &'a [Eintrag], name: &[u8]) -> Option<&'a Eintrag> {
    eintraege.iter().rev().find(|(n, _)| n == name)
}

/// Whether an entry is `include.*` or `includeIf.*`: an included file could give another hook path after the start.
fn bindet_ein(eintraege: &[Eintrag]) -> bool {
    eintraege
        .iter()
        .any(|(n, _)| n.starts_with(b"include.") || n.starts_with(b"includeif."))
}

#[cfg(all(test, unix))]
mod tests;

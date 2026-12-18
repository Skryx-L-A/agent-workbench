//! The part of the profile for the tool cell (decision G9-4 (c), contract 1, "Werkzeug-Zelle", [`crate::zelle`]). Without
//! forbidden places the profile has no word of it, byte for byte as before.
//!
//! | Words | Why |
//! |---|---|
//! | `--ro-bind <shell> /run/wb-zelle<shell>` for each shell of [`ZELLE_SHELLS`] | the real shells, read-only below the private `/run`, before the cell covers them; the anchor ([`ANKER_SHELL`]) and the cell start them from there |
//! | `--ro-bind <git> /run/wb-zelle<git>` for each real file of `git` (`System::zelle_shells`, [`ist_git`]) | the real `git`, the same way |
//! | `--ro-bind /usr/lib/werkbank/werkbank-zelle <file>` for each real file of the shells and of `git` (`System::zelle_shells`) | every shell and every `git` a harness starts is the cell; `bwrap` mounts on no link, so the cell lies over the target of `sh` |
//! | `--perms 0644 --ro-bind-data <fd> /run/wb-zelle/verboten` | the list of forbidden places with device and inode ([`liste_text`]), on the descriptor after the data files |
//!
//! The part stands after the read-only binds and before the read-only end of the profile; the anchor then calls
//! [`ANKER_SHELL`] instead of `/usr/bin/sh`, so the harness starts outside the cell.

use std::path::{Path, PathBuf};

use crate::beschreibung::Beschreibung;
use crate::fehler::Fehler;
use crate::pfad::{innerhalb, normal};
use crate::zelle::{
    ANKER_SHELL, Eintrag, Kennung, VERBOTEN_MAX, ZELLE_ORDNER, ZELLE_PROGRAMM, ZELLE_SHELLS,
    ZELLE_VERBOTEN, ZELLE_ZIELE, ist_git, verboten_schreiben,
};

/// The shell of the anchor without the cell.
const ANKER_OHNE_ZELLE: &str = "/usr/bin/sh";

/// The places of the system a forbidden place may neither be nor hold: without them no command of the cell runs (the
/// shells, the libraries, the loader, the cell itself).
pub const ZELLE_SYSTEM: [&str; 9] = [
    "/usr/bin",
    "/usr/sbin",
    "/usr/lib",
    "/usr/lib32",
    "/usr/lib64",
    "/usr/libexec",
    "/usr/share",
    "/usr/local/bin",
    ZELLE_PROGRAMM,
];

/// The shell the anchor calls: [`ANKER_SHELL`] with the cell, else `/usr/bin/sh` as before.
#[must_use]
pub fn anker_shell(mit_zelle: bool) -> &'static str {
    if mit_zelle {
        ANKER_SHELL
    } else {
        ANKER_OHNE_ZELLE
    }
}

/// The words of the cell for the list on descriptor `fd`, laid over the real files `shells` (see the table of the module).
#[must_use]
pub fn zelle_teil(fd: i32, shells: &[String]) -> Vec<String> {
    let mut k: Vec<String> = Vec::new();
    for shell in ZELLE_SHELLS {
        k.extend([
            "--ro-bind".to_owned(),
            shell.to_owned(),
            format!("{ZELLE_ORDNER}{shell}"),
        ]);
    }
    for git in shells.iter().filter(|s| ist_git(s)) {
        k.extend([
            "--ro-bind".to_owned(),
            git.clone(),
            format!("{ZELLE_ORDNER}{git}"),
        ]);
    }
    for shell in shells {
        k.extend(["--ro-bind", ZELLE_PROGRAMM, shell].map(str::to_owned));
    }
    k.extend(["--perms", "0644", "--ro-bind-data"].map(str::to_owned));
    k.extend([fd.to_string(), ZELLE_VERBOTEN.to_owned()]);
    k
}

/// `true` when `wort` names the cell: its folder or a path below it, its program, or a shell it lies over.
fn zelle_wort(wort: &str, shells: &[String]) -> bool {
    let p = Path::new(wort);
    innerhalb(p, Path::new(ZELLE_ORDNER))
        || wort == ZELLE_PROGRAMM
        || ZELLE_SHELLS.contains(&wort)
        || ZELLE_ZIELE.contains(&wort)
        || shells.iter().any(|s| s == wort && ist_git(s))
}

/// The check of the text. With the cell (`fd` is `Some`) the words of [`zelle_teil`] stand exactly once, after the
/// private `/run` and right before the read-only end (`--remount-ro /dev`, no word between them; opencode makes a folder
/// of the home read-only before the part), and no other word names the cell ([`zelle_wort`]); without it no word names
/// the cell.
///
/// # Errors
/// [`Fehler::Verboten`] as above.
pub fn zelle_text_pruefen(
    kopf: &[String],
    fd: Option<i32>,
    shells: &[String],
) -> Result<(), Fehler> {
    let Some(fd) = fd else {
        if kopf.iter().any(|w| zelle_wort(w, shells)) {
            return Err(Fehler::Verboten("a word of the profile names the cell"));
        }
        return Ok(());
    };
    let teil = zelle_teil(fd, shells);
    let stellen: Vec<usize> = kopf
        .windows(teil.len())
        .enumerate()
        .filter(|(_, w)| *w == teil.as_slice())
        .map(|(i, _)| i)
        .collect();
    let &[s] = stellen.as_slice() else {
        return Err(Fehler::Verboten("profile lacks the cell"));
    };
    let run = kopf
        .windows(2)
        .position(|w| w[0] == "--tmpfs" && w[1] == "/run");
    let ende = kopf
        .windows(2)
        .position(|w| w[0] == "--remount-ro" && w[1] == "/dev");
    if run.is_none_or(|r| r >= s) || ende.is_none_or(|e| s + teil.len() > e) {
        return Err(Fehler::Verboten("the cell outside the private /run"));
    }
    // a bind after the part (`--ro-bind X /usr`, `--tmpfs /usr/bin`) names no place of the cell and still hides it over
    // the shells: the read-only end follows the part at once
    if ende != Some(s + teil.len()) {
        return Err(Fehler::Verboten(
            "a word between the cell and the read-only end",
        ));
    }
    let fremd = kopf
        .iter()
        .enumerate()
        .any(|(i, w)| !(s..s + teil.len()).contains(&i) && zelle_wort(w, shells));
    if fremd {
        return Err(Fehler::Verboten("a word of the profile names the cell"));
    }
    Ok(())
}

/// The forbidden places of a description: each plain, none twice, at most [`VERBOTEN_MAX`] with the package; each lies
/// strictly below `/usr`, or in or at a program folder, or in or at the place of the package of copilot (`paket_ziel`);
/// none is or holds a place of [`ZELLE_SYSTEM`].
///
/// # Errors
/// [`Fehler::BeschreibungUngueltig`] with `zelle_verboten`.
pub fn orte_pruefen(
    verboten: &[PathBuf],
    programmordner: &[PathBuf],
    paket_ziel: Option<&Path>,
) -> Result<(), Fehler> {
    let ungueltig = Fehler::BeschreibungUngueltig("zelle_verboten");
    if verboten.len() + usize::from(paket_ziel.is_some()) > VERBOTEN_MAX {
        return Err(ungueltig);
    }
    for (i, ort) in verboten.iter().enumerate() {
        if !normal(ort) || verboten[..i].contains(ort) {
            return Err(ungueltig);
        }
        let usr = ort != Path::new("/usr") && innerhalb(ort, Path::new("/usr"));
        let programm = programmordner.iter().any(|p| innerhalb(ort, p));
        let paket = paket_ziel.is_some_and(|z| innerhalb(ort, z));
        if !(usr || programm || paket) {
            return Err(ungueltig);
        }
        if ZELLE_SYSTEM.iter().any(|s| innerhalb(Path::new(s), ort)) {
            return Err(ungueltig);
        }
    }
    Ok(())
}

/// The forbidden places with their source on the host, sorted: each place of `verboten` at the same path (the profile
/// binds `/usr` and the program folders there), and the place of the package of copilot (`paket` as place and source)
/// with each place below it. Empty without forbidden places: then the session has no cell, also with a package.
#[must_use]
pub fn orte(verboten: &[PathBuf], paket: Option<(&Path, &Path)>) -> Vec<(PathBuf, PathBuf)> {
    if verboten.is_empty() {
        return Vec::new();
    }
    // a place below the package (whole segments, like [`innerhalb`]) takes its source from the package
    let quelle = |ort: &Path| -> PathBuf {
        match paket.map(|(ziel, q)| (ort.strip_prefix(ziel), q)) {
            Some((Ok(rest), q)) if rest.as_os_str().is_empty() => q.to_path_buf(),
            Some((Ok(rest), q)) => q.join(rest),
            _ => ort.to_path_buf(),
        }
    };
    let mut alle: Vec<(PathBuf, PathBuf)> = verboten
        .iter()
        .map(|o| (o.clone(), quelle(o)))
        .chain(paket.map(|(ziel, q)| (ziel.to_path_buf(), q.to_path_buf())))
        .collect();
    alle.sort();
    alle.dedup();
    alle
}

/// The text of the list file ([`crate::zelle::verboten_lesen`]): each place of `orte` whose source exists on the host,
/// with the device and inode of the source (`kennung`, by `lstat`). A missing source has nothing to protect and no line;
/// a source the host cannot read ends the start in the caller (`Profil::daten_legen`, fail closed).
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] when the list cannot be written (a place not plain, too many).
pub fn liste_text(
    orte: &[(PathBuf, PathBuf)],
    mut kennung: impl FnMut(&Path) -> Option<Kennung>,
) -> Result<String, Fehler> {
    let liste: Vec<Eintrag> = orte
        .iter()
        .filter_map(|(ort, quelle)| {
            kennung(quelle).map(|k| Eintrag {
                pfad: ort.clone(),
                kennung: k,
            })
        })
        .collect();
    verboten_schreiben(&liste).map_err(|_| Fehler::QuelleUnbrauchbar("list of the cell"))
}

/// The place of the package of copilot inside and its source on the host, when the description has a package.
fn paket_paar(b: &Beschreibung) -> Option<(PathBuf, PathBuf)> {
    b.paket.as_ref().map(|p| {
        (
            crate::beschreibung::paket_ziel(&b.heim, &p.plattform, &p.fassung),
            p.quelle.clone(),
        )
    })
}

/// The descriptor of the list of the cell: right above the channel of the mark ([`crate::MARKE_FD`]` + 1`), so above the
/// data files of any description ([`crate::DATEN_FD`] and up, at most [`crate::DATEN_JE_BESCHREIBUNG`] of them) and above that
/// channel. alt: the one after the data files (`DATEN_FD + n`), which met the channel of the mark with the two data files of
/// copilot.
pub const ZELLE_FD: i32 = crate::MARKE_FD + 1;

/// [`ZELLE_FD`] with forbidden places; `None` without them (no cell).
#[must_use]
pub fn zelle_fd(b: &Beschreibung) -> Option<i32> {
    (!b.zelle_verboten.is_empty()).then_some(ZELLE_FD)
}

/// The words of the cell for the description, empty without forbidden places.
#[must_use]
pub fn teil_fuer(b: &Beschreibung) -> Vec<String> {
    zelle_fd(b)
        .map(|fd| zelle_teil(fd, &b.system.zelle_shells))
        .unwrap_or_default()
}

/// With forbidden places `/usr` is merged ([`usr_verbunden`]) and the host has real files of the shells, each one of
/// [`ZELLE_ZIELE`], at least one, and real files of `git` ([`ist_git`], none when the host has no `git`); without them
/// nothing is asked.
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] when `/bin` or `/sbin` is no link into `/usr`, or a shell or a `git` resolves to
/// another place or no shell is known (the cell would not cover it).
fn shells_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    if b.zelle_verboten.is_empty() {
        return Ok(());
    }
    usr_verbunden(&b.system)?;
    let s = &b.system.zelle_shells;
    let shell = |x: &String| ZELLE_ZIELE.contains(&x.as_str());
    if s.iter().any(shell) && s.iter().all(|x| shell(x) || ist_git(x)) {
        Ok(())
    } else {
        Err(Fehler::QuelleUnbrauchbar("shell of the cell"))
    }
}

/// The real file of a shell or a `git` of the host for `System::zelle_shells`, from the result of `canonicalize`:
/// `Ok(None)` when the path is missing.
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] when the path cannot be resolved for another reason or its target is no text (fail
/// closed: the cell would lie over a place the starter did not see).
pub fn host_ziel(echt: std::io::Result<PathBuf>) -> Result<Option<String>, Fehler> {
    match echt {
        Ok(p) => p
            .into_os_string()
            .into_string()
            .map(Some)
            .map_err(|_| Fehler::QuelleUnbrauchbar("shell of the cell")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Fehler::QuelleUnbrauchbar("shell of the cell")),
    }
}

/// The link texts each of `/bin` and `/sbin` may have with the cell (merged `/usr`; Arch links `/sbin` to `usr/bin`).
const USR_VERWEISE: [(&str, &[&str]); 2] = [
    ("/bin", &["usr/bin", "/usr/bin"]),
    ("/sbin", &["usr/sbin", "/usr/sbin", "usr/bin", "/usr/bin"]),
];

/// `/bin` and `/sbin` of the host are links into `/usr` ([`USR_VERWEISE`]) or absent. A real `/bin` holds a `/bin/bash`
/// beside `/usr/bin/bash`; the measured harnesses call `/bin/bash` with the full path (S1) and would get a shell
/// outside the cell, which lies over `/usr/bin` only.
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] for a real folder or a link elsewhere.
fn usr_verbunden(system: &crate::beschreibung::System) -> Result<(), Fehler> {
    for (ort, texte) in USR_VERWEISE {
        let echt = system.ro_binds.iter().any(|(_, ziel)| ziel == ort);
        let anders = system
            .symlinks
            .iter()
            .any(|(text, ziel)| ziel == ort && !texte.contains(&text.as_str()));
        if echt || anders {
            return Err(Fehler::QuelleUnbrauchbar("/bin or /sbin outside /usr"));
        }
    }
    Ok(())
}

/// The host part of the cell before the profile is built: with forbidden places every folder of `PATH` is checked in the
/// view of the enclosure ([`pfad::pruefen`]), and every `git` found there that the cell does not cover yet joins
/// `System::zelle_shells`, when its host source is the same path (bound at the same path, as `/usr` and the program
/// folders). Without forbidden places it does nothing.
///
/// # Errors
/// [`Fehler::PathSchreibbar`] from the check; [`Fehler::QuelleUnbrauchbar`] for a `git` whose source lies elsewhere; the
/// errors of [`crate::profil::Profil::bauen`].
pub fn pfad_lesen(b: &mut Beschreibung) -> Result<(), Fehler> {
    if b.zelle_verboten.is_empty() {
        return Ok(());
    }
    let profil = crate::profil::Profil::bauen(b)?;
    let sicht = pfad::Sicht::aus(&profil.kopf);
    let gefunden = pfad::pruefen(&sicht, &b.umgebung.path, &mut pfad::Echt)?;
    let shells = pfad::shells(&sicht, &b.umgebung.path, &mut pfad::Echt)?;
    shells_gedeckt(b, &shells)?;
    git_aufnehmen(b, gefunden)
}

/// Every `git` of `gefunden` not yet in `System::zelle_shells` joins it, when its source is its own path.
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] for a `git` whose source lies elsewhere.
fn git_aufnehmen(
    b: &mut Beschreibung,
    gefunden: Vec<(PathBuf, Option<PathBuf>)>,
) -> Result<(), Fehler> {
    for (ort, quelle) in gefunden {
        let Some(text) = ort.to_str().map(str::to_owned) else {
            return Err(Fehler::QuelleUnbrauchbar("git of the cell"));
        };
        if b.system.zelle_shells.contains(&text) {
            continue;
        }
        if quelle.as_deref() != Some(ort.as_path()) || !ist_git(&text) {
            return Err(Fehler::QuelleUnbrauchbar("git of the cell"));
        }
        b.system.zelle_shells.push(text);
    }
    b.system.zelle_shells.sort();
    b.system.zelle_shells.dedup();
    Ok(())
}

/// The check of the starter before the start ([`crate::profil::Profil::vorpruefen`]): with forbidden places `PATH` is
/// checked once more in the view of the finished profile, and every `git` found there must be one the cell covers.
///
/// # Errors
/// [`Fehler::PathSchreibbar`]; [`Fehler::QuelleUnbrauchbar`] for a `git` outside the cell.
#[cfg(unix)]
pub(crate) fn pfad_pruefen_echt(profil: &crate::profil::Profil) -> Result<(), Fehler> {
    let b = &profil.beschreibung;
    if b.zelle_verboten.is_empty() {
        return Ok(());
    }
    let sicht = pfad::Sicht::aus(&profil.kopf);
    let gefunden = pfad::pruefen(&sicht, &b.umgebung.path, &mut pfad::Echt)?;
    shells_gedeckt(b, &pfad::shells(&sicht, &b.umgebung.path, &mut pfad::Echt)?)?;
    git_gedeckt(b, &gefunden)
}

/// Every shell found through `PATH` ([`pfad::shells`]) is a real file of a shell the cell lies over: a `bash` or `sh`
/// early in `PATH` that is not one of them (`/usr/local/bin/bash`, one in a program folder) would start the tool shell of a
/// harness that looks it up by name outside the cell. The measured harnesses call `/usr/bin/bash` or `/bin/bash` with
/// the full path (S1); this closes the way for any other.
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] for the first shell outside the cell.
fn shells_gedeckt(b: &Beschreibung, gefunden: &[PathBuf]) -> Result<(), Fehler> {
    let gedeckt = |ort: &PathBuf| {
        b.system
            .zelle_shells
            .iter()
            .any(|s| !ist_git(s) && Path::new(s) == ort)
    };
    if gefunden.iter().all(gedeckt) {
        Ok(())
    } else {
        Err(Fehler::QuelleUnbrauchbar("shell outside the cell"))
    }
}

/// Every `git` of `gefunden` is in `System::zelle_shells`.
///
/// # Errors
/// [`Fehler::QuelleUnbrauchbar`] for the first one that is not.
#[cfg(any(unix, test))]
fn git_gedeckt(b: &Beschreibung, gefunden: &[(PathBuf, Option<PathBuf>)]) -> Result<(), Fehler> {
    if gefunden
        .iter()
        .all(|(ort, _)| b.system.zelle_shells.iter().any(|s| Path::new(s) == ort))
    {
        Ok(())
    } else {
        Err(Fehler::QuelleUnbrauchbar("git outside the cell"))
    }
}

/// [`orte_pruefen`] for the description.
///
/// # Errors
/// As [`orte_pruefen`].
pub fn beschreibung_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    shells_pruefen(b)?;
    let paket = paket_paar(b);
    orte_pruefen(
        &b.zelle_verboten,
        &b.programmordner,
        paket.as_ref().map(|(ziel, _)| ziel.as_path()),
    )
}

/// [`orte`] for the description.
#[must_use]
pub fn beschreibung_orte(b: &Beschreibung) -> Vec<(PathBuf, PathBuf)> {
    let paket = paket_paar(b);
    orte(
        &b.zelle_verboten,
        paket.as_ref().map(|(z, q)| (z.as_path(), q.as_path())),
    )
}

impl crate::profil::Profil {
    /// Takes the program of the cell from another absolute path, as [`crate::profil::Profil::mit_bwrap`] takes `bwrap`:
    /// each bind of [`ZELLE_PROGRAMM`] over a shell gets `pfad` as its source; the profile is otherwise the same. Only for
    /// the test build and its tests (the starter always binds the program of the package). Without the cell it changes
    /// nothing.
    #[must_use]
    pub fn mit_zelle(mut self, pfad: &Path) -> crate::profil::Profil {
        let text = pfad.to_string_lossy().into_owned();
        for i in 1..self.kopf.len() {
            if self.kopf[i] == ZELLE_PROGRAMM && self.kopf[i - 1] == "--ro-bind" {
                self.kopf[i].clone_from(&text);
            }
        }
        self
    }
}

/// The check of the starter before a start with a cell (contract 1, "Werkzeug-Zelle"): with forbidden places the kernel
/// must hold the domain of the cell (`verfuegbar`, [`crate::zelle::landlock_verfuegbar`]); without them it asks nothing.
///
/// # Errors
/// [`Fehler::LandlockFehlt`] with forbidden places and without Landlock (fail closed).
pub fn landlock_pruefen(b: &Beschreibung, verfuegbar: impl FnOnce() -> bool) -> Result<(), Fehler> {
    if b.zelle_verboten.is_empty() || verfuegbar() {
        Ok(())
    } else {
        Err(Fehler::LandlockFehlt)
    }
}

pub mod pfad;

#[cfg(test)]
mod tests;

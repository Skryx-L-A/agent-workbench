//! `PATH` with the tool cell (contract 1, "Werkzeug-Zelle", „PATH und git“): every folder of `PATH` must be read-only in
//! the enclosure, judged by the mounts of the profile, not by its name; and every `git` the harness finds there lies under
//! the cell.
//!
//! Read-only is not enough on its own. A process of the session cannot rename a mount point, but it can rename the folder
//! above it when that folder lies in a writable place, and then put a folder of its own at the old name (measured with
//! `bwrap` 0.12.0 on the Linux build host, 10.12.2026: `mv <home>/.local` works although `<home>/.local/bin` is a
//! read-only mount). So a place is stable only when each part of its path is a mount point or lies in a read-only mount,
//! and the same holds for each part of the target of every link on the way ([`Sicht::aufloesen`]).
//!
//! The view ([`Sicht`]) is read from the words of the profile alone. Only the content of bound host folders comes from
//! the host ([`Wirt`]): whether a name there is a folder, a file, a link or missing.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use crate::fehler::Fehler;
use crate::pfad::innerhalb;

/// At most this many links on the way to one place; more ends the check (fail closed), as the kernel ends at 40.
const VERWEISE_MAX: usize = 40;

/// Options of `bwrap` that take values but lay nothing in the tree, with the number of values. Their values are skipped,
/// so a value never reads as an option.
const WERTE: [(&str, usize); 25] = [
    ("--setenv", 2),
    ("--unsetenv", 1),
    ("--size", 1),
    ("--perms", 1),
    ("--chdir", 1),
    ("--uid", 1),
    ("--gid", 1),
    ("--hostname", 1),
    ("--args", 1),
    ("--chmod", 2),
    ("--cap-add", 1),
    ("--cap-drop", 1),
    ("--userns", 1),
    ("--userns2", 1),
    ("--pidns", 1),
    ("--sync-fd", 1),
    ("--info-fd", 1),
    ("--json-status-fd", 1),
    ("--block-fd", 1),
    ("--userns-block-fd", 1),
    ("--seccomp", 1),
    ("--add-seccomp-fd", 1),
    ("--exec-label", 1),
    ("--file-label", 1),
    ("--argv0", 1),
];

/// What the host has at a path, without following a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WirtArt {
    /// Nothing there.
    Fehlt,
    /// A folder.
    Ordner,
    /// A file or anything else that is not a folder or a link.
    Datei,
    /// A link with its text.
    Verweis(PathBuf),
    /// A name the host cannot read (`lstat` or `readlink` fails for another reason than a missing path or a file above
    /// it). It ends the check (fail closed): the starter cannot tell what the session finds there.
    Unklar,
}

/// The host part of the check.
pub trait Wirt {
    /// What the host has at `pfad` (`lstat`, `readlink`). A missing path is [`WirtArt::Fehlt`], a name below a file
    /// (`ENOTDIR`) [`WirtArt::Datei`]: neither can exist. Every other error is [`WirtArt::Unklar`].
    fn art(&mut self, pfad: &Path) -> WirtArt;
    /// `Some(true)` when `pfad` is no folder after its links are followed, as `bwrap` follows the source of a bind (a
    /// path that does not exist counts as a folder: `bwrap` refuses to bind it, so it is no file of the enclosure).
    /// `None` when the host cannot read it for another reason (fail closed).
    fn datei(&mut self, pfad: &Path) -> Option<bool>;
    /// The names of the links in the host folder `ordner`, empty when it does not exist. `None` when the folder or one
    /// of its entries cannot be read (fail closed: a link the starter cannot see is no link it checked).
    fn verweise(&mut self, ordner: &Path) -> Option<Vec<OsString>>;
}

/// One mount of the enclosure as the profile lays it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Einbindung {
    ziel: PathBuf,
    /// The host source of a bind; `None` for a tmpfs, `/dev`, `/proc` or data written by `bwrap`.
    quelle: Option<PathBuf>,
    schreibbar: bool,
    /// Data written by `bwrap` (`--ro-bind-data`, `--bind-data`, `--file`): a file.
    daten: bool,
}

/// The tree of the enclosure as the profile builds it: the mounts still visible at the end, the links and folders
/// `bwrap` makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sicht {
    einbindungen: Vec<Einbindung>,
    verweise: Vec<(PathBuf, PathBuf)>,
    ordner: Vec<PathBuf>,
}

/// Where a path leads in the enclosure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel {
    /// The place without links.
    pub pfad: PathBuf,
    /// Its source on the host, when a bind holds it.
    pub quelle: Option<PathBuf>,
    /// What is there.
    pub art: Art,
    /// Whether the mount that holds it is writable.
    pub schreibbar: bool,
}

/// What is at a place of the enclosure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// Nothing; the folder above it is read-only, so nothing can come.
    Fehlt,
    /// A folder.
    Ordner,
    /// A file.
    Datei,
}

impl Sicht {
    /// The view from the words of a profile (`kopf`). The root of `bwrap` is a writable tmpfs until a `--remount-ro /`.
    #[must_use]
    pub fn aus(kopf: &[String]) -> Sicht {
        let mut s = Sicht {
            einbindungen: vec![Einbindung {
                ziel: PathBuf::from("/"),
                quelle: None,
                schreibbar: true,
                daten: false,
            }],
            verweise: Vec::new(),
            ordner: Vec::new(),
        };
        let mut i = 0;
        while i < kopf.len() {
            let a = kopf.get(i + 1).map(PathBuf::from);
            let b = kopf.get(i + 2).map(PathBuf::from);
            match (kopf[i].as_str(), a, b) {
                ("--", _, _) => break,
                (
                    "--bind" | "--bind-try" | "--dev-bind" | "--dev-bind-try",
                    Some(quelle),
                    Some(ziel),
                ) => {
                    s.einbinden(ziel, Some(quelle), true, false);
                    i += 2;
                }
                ("--ro-bind" | "--ro-bind-try", Some(quelle), Some(ziel)) => {
                    s.einbinden(ziel, Some(quelle), false, false);
                    i += 2;
                }
                ("--ro-bind-data", Some(_), Some(ziel)) => {
                    s.einbinden(ziel, None, false, true);
                    i += 2;
                }
                ("--bind-data" | "--file", Some(_), Some(ziel)) => {
                    s.einbinden(ziel, None, true, true);
                    i += 2;
                }
                ("--tmpfs" | "--dev" | "--proc" | "--mqueue", Some(ziel), _) => {
                    s.einbinden(ziel, None, true, false);
                    i += 1;
                }
                ("--symlink", Some(text), Some(ziel)) => {
                    s.verweise.push((ziel, text));
                    i += 2;
                }
                ("--dir", Some(ziel), _) => {
                    s.ordner.push(ziel);
                    i += 1;
                }
                ("--remount-ro", Some(ziel), _) => {
                    for e in &mut s.einbindungen {
                        if e.ziel == ziel {
                            e.schreibbar = false;
                        }
                    }
                    i += 1;
                }
                (wort, _, _) => {
                    i += WERTE
                        .iter()
                        .find(|(o, _)| *o == wort)
                        .map_or(0, |(_, n)| *n);
                }
            }
            i += 1;
        }
        s
    }

    /// A new mount at `ziel` hides every mount, link and folder at or below it.
    fn einbinden(&mut self, ziel: PathBuf, quelle: Option<PathBuf>, schreibbar: bool, daten: bool) {
        self.einbindungen.retain(|e| !innerhalb(&e.ziel, &ziel));
        self.verweise.retain(|(z, _)| !innerhalb(z, &ziel));
        self.ordner.retain(|z| !innerhalb(z, &ziel));
        self.einbindungen.push(Einbindung {
            ziel,
            quelle,
            schreibbar,
            daten,
        });
    }

    /// The mount that holds `pfad`: the one with the longest target at or above it.
    fn deckend(&self, pfad: &Path) -> &Einbindung {
        self.einbindungen
            .iter()
            .filter(|e| innerhalb(pfad, &e.ziel))
            .max_by_key(|e| e.ziel.components().count())
            .unwrap_or(&self.einbindungen[0])
    }

    fn einhaengepunkt(&self, pfad: &Path) -> Option<&Einbindung> {
        self.einbindungen.iter().find(|e| e.ziel == pfad)
    }

    /// `true` when `bwrap` makes `pfad` as a folder: a mount, link or folder of the profile lies below it.
    fn gemacht(&self, pfad: &Path) -> bool {
        let unter = |z: &PathBuf| z != pfad && innerhalb(z, pfad);
        self.einbindungen.iter().any(|e| unter(&e.ziel))
            || self.verweise.iter().any(|(z, _)| unter(z))
            || self.ordner.iter().any(|z| z == pfad || unter(z))
    }

    /// Resolves `pfad` (absolute) in the enclosure and checks on the way that no part can be swapped by the session:
    /// each part is a mount point or lies in a read-only mount, also each part of the target of every link.
    ///
    /// # Errors
    /// The first part that the session could swap, the part where more than [`VERWEISE_MAX`] links were followed, or
    /// the first part the host cannot read ([`WirtArt::Unklar`], or the source of a bind for [`Wirt::datei`]).
    pub fn aufloesen(&self, pfad: &Path, wirt: &mut impl Wirt) -> Result<Ziel, PathBuf> {
        let mut fertig = PathBuf::from("/");
        let mut rest: VecDeque<OsString> = teile(pfad);
        let mut sprung = 0;
        while let Some(teil) = rest.pop_front() {
            if teil == ".." {
                fertig.pop();
                continue;
            }
            let kand = fertig.join(&teil);
            let punkt = self.einhaengepunkt(&kand);
            if punkt.is_none() && self.deckend(&fertig).schreibbar {
                return Err(kand);
            }
            let art = if let Some((_, text)) = self.verweise.iter().find(|(z, _)| *z == kand) {
                WirtArt::Verweis(text.clone())
            } else if let Some(e) = punkt {
                // `bwrap` follows a link of the source; what counts is what lies behind it
                let datei = match &e.quelle {
                    Some(q) => wirt.datei(q),
                    None => Some(e.daten),
                };
                let Some(datei) = datei else {
                    return Err(kand);
                };
                if datei {
                    WirtArt::Datei
                } else {
                    WirtArt::Ordner
                }
            } else {
                match self.quelle(&kand) {
                    Some(q) => wirt.art(&q),
                    None if self.gemacht(&kand) => WirtArt::Ordner,
                    None => WirtArt::Fehlt,
                }
            };
            match art {
                WirtArt::Unklar => return Err(kand),
                WirtArt::Verweis(text) => {
                    sprung += 1;
                    if sprung > VERWEISE_MAX {
                        return Err(kand);
                    }
                    if text.is_absolute() {
                        fertig = PathBuf::from("/");
                    }
                    for t in teile(&text).into_iter().rev() {
                        rest.push_front(t);
                    }
                }
                WirtArt::Fehlt => {
                    return Ok(Ziel {
                        quelle: None,
                        schreibbar: self.deckend(&fertig).schreibbar,
                        pfad: kand,
                        art: Art::Fehlt,
                    });
                }
                WirtArt::Ordner | WirtArt::Datei => {
                    fertig = kand;
                    if art == WirtArt::Datei && !rest.is_empty() {
                        // a name below a file does not exist
                        return Ok(Ziel {
                            quelle: None,
                            schreibbar: false,
                            pfad: fertig.join(rest.iter().collect::<PathBuf>()),
                            art: Art::Fehlt,
                        });
                    }
                    if rest.is_empty() {
                        return Ok(Ziel {
                            quelle: self.quelle(&fertig),
                            schreibbar: self.deckend(&fertig).schreibbar,
                            pfad: fertig,
                            art: if art == WirtArt::Datei {
                                Art::Datei
                            } else {
                                Art::Ordner
                            },
                        });
                    }
                }
            }
        }
        Ok(Ziel {
            quelle: self.quelle(&fertig),
            schreibbar: self.deckend(&fertig).schreibbar,
            pfad: fertig,
            art: Art::Ordner,
        })
    }

    /// The host path behind `pfad` when a bind holds it.
    fn quelle(&self, pfad: &Path) -> Option<PathBuf> {
        let e = self.deckend(pfad);
        let q = e.quelle.as_ref()?;
        let rest = pfad.strip_prefix(&e.ziel).ok()?;
        Some(if rest.as_os_str().is_empty() {
            q.clone()
        } else {
            q.join(rest)
        })
    }
}

/// The parts of a path, without the root and without `.`.
fn teile(pfad: &Path) -> VecDeque<OsString> {
    pfad.components()
        .filter_map(|c| match c {
            Component::Normal(t) => Some(t.to_os_string()),
            Component::ParentDir => Some(OsString::from("..")),
            _ => None,
        })
        .collect()
}

/// The check of `PATH` with the cell. For each folder of `pfad` (the text of `PATH`): it is not writable and no part of it
/// can be swapped ([`Sicht::aufloesen`]); the same for each link in it (a link of a read-only folder can lead into a
/// writable place). Each `git` found in a folder gives its place and its host source. A folder whose links the host
/// cannot list ([`Wirt::verweise`]) fails, as does any part the host cannot read on the way.
///
/// # Errors
/// [`Fehler::PathSchreibbar`] with the folder or the link that fails.
pub fn pruefen(
    sicht: &Sicht,
    pfad: &str,
    wirt: &mut impl Wirt,
) -> Result<Vec<(PathBuf, Option<PathBuf>)>, Fehler> {
    let mut git = Vec::new();
    for ordner in pfad.split(':') {
        let o = Path::new(ordner);
        if !o.is_absolute() {
            return Err(Fehler::PathSchreibbar(o.to_path_buf()));
        }
        let ziel = sicht
            .aufloesen(o, wirt)
            .map_err(|_| Fehler::PathSchreibbar(o.to_path_buf()))?;
        if ziel.art != Art::Ordner {
            continue;
        }
        if ziel.schreibbar {
            return Err(Fehler::PathSchreibbar(o.to_path_buf()));
        }
        if let Some(q) = &ziel.quelle {
            let namen = wirt
                .verweise(q)
                .ok_or_else(|| Fehler::PathSchreibbar(o.to_path_buf()))?;
            for name in namen {
                let eintrag = ziel.pfad.join(&name);
                sicht
                    .aufloesen(&eintrag, wirt)
                    .map_err(|_| Fehler::PathSchreibbar(o.join(&name)))?;
            }
        }
        let g = sicht
            .aufloesen(&ziel.pfad.join("git"), wirt)
            .map_err(|_| Fehler::PathSchreibbar(o.join("git")))?;
        if g.art == Art::Datei {
            git.push((g.pfad, g.quelle));
        }
    }
    Ok(git)
}

/// The names of a shell a harness could look up through `PATH` (`env bash`, `sh -c` without a path). `dash` is not
/// among them: the cell lies over `dash` only as the target of `sh` (Ubuntu), and no harness calls it by name.
pub const SHELL_NAMEN: [&str; 2] = ["bash", "sh"];

/// Every shell of [`SHELL_NAMEN`] in the folders of `pfad`, as the place it resolves to in the enclosure. Call it after
/// [`pruefen`]: the folders are then read-only and stable.
///
/// # Errors
/// [`Fehler::PathSchreibbar`] for a relative folder or a way that could be swapped.
pub fn shells(sicht: &Sicht, pfad: &str, wirt: &mut impl Wirt) -> Result<Vec<PathBuf>, Fehler> {
    let mut gefunden = Vec::new();
    for ordner in pfad.split(':') {
        let o = Path::new(ordner);
        if !o.is_absolute() {
            return Err(Fehler::PathSchreibbar(o.to_path_buf()));
        }
        for name in SHELL_NAMEN {
            let z = sicht
                .aufloesen(&o.join(name), wirt)
                .map_err(|_| Fehler::PathSchreibbar(o.join(name)))?;
            if z.art == Art::Datei {
                gefunden.push(z.pfad);
            }
        }
    }
    Ok(gefunden)
}

/// The host as [`Wirt`].
pub struct Echt;

impl Wirt for Echt {
    fn art(&mut self, pfad: &Path) -> WirtArt {
        use std::io::ErrorKind;
        match std::fs::symlink_metadata(pfad) {
            Err(e) if e.kind() == ErrorKind::NotFound => WirtArt::Fehlt,
            // a name below a file
            Err(e) if e.kind() == ErrorKind::NotADirectory => WirtArt::Datei,
            Err(_) => WirtArt::Unklar,
            Ok(m) if m.file_type().is_symlink() => {
                std::fs::read_link(pfad).map_or(WirtArt::Unklar, WirtArt::Verweis)
            }
            Ok(m) if m.is_dir() => WirtArt::Ordner,
            Ok(_) => WirtArt::Datei,
        }
    }

    fn datei(&mut self, pfad: &Path) -> Option<bool> {
        match std::fs::metadata(pfad) {
            Ok(m) => Some(!m.is_dir()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
            Err(_) => None,
        }
    }

    fn verweise(&mut self, ordner: &Path) -> Option<Vec<OsString>> {
        let liste = match std::fs::read_dir(ordner) {
            Ok(l) => l,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
            Err(_) => return None,
        };
        let mut namen = Vec::new();
        for eintrag in liste {
            let eintrag = eintrag.ok()?;
            if eintrag.file_type().ok()?.is_symlink() {
                namen.push(eintrag.file_name());
            }
        }
        Some(namen)
    }
}

#[cfg(test)]
mod tests;

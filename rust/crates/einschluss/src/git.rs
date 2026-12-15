//! The common git folder of a linked worktree inside the enclosure (contract 1, "Git-Ordner eines verknüpften Worktrees";
//! decision of the orchestrator, 14.12.2026).
//!
//! The working folder is a linked worktree; its file `.git` names the admin folder `<git>/worktrees/<name>`. git needs to
//! write the common git folder `<git>` (objects, refs, logs) and the admin folder (`HEAD`, `index`). The hook path of the
//! session stands in `<admin>/config.worktree`; with a writable git folder one file command switched it off (the file
//! `.git`, `commondir`, a renamed or new admin folder, a second worktree; measured on the Linux build host, 14.12.2026).
//! So the profile binds, right after the working folder and in this order:
//!
//! | Bind | Why |
//! | --- | --- |
//! | `--ro-bind <working folder>/.git` | it names the admin folder; rewritten, git reads another one |
//! | `--bind <git>` | objects, refs and logs |
//! | `--ro-bind <git>/worktrees` | no admin folder can be renamed, made or removed |
//! | `--bind <git>/worktrees/<name>` | the own admin folder: `HEAD`, `index`, `logs`, the locks of git |
//! | `--ro-bind <git>/config` | the shared configuration: `extensions.worktreeConfig`, identity, remote, tracking |
//! | `--ro-bind <git>/hooks` | the hooks of the main worktree: a way to a human outside the enclosure |
//! | `--ro-bind <git>/config.worktree` | the configuration of the main worktree (`core.bare`, `core.fsmonitor`, `core.hooksPath`): a way to a human outside the enclosure |
//! | `--ro-bind <git>/info` | `attributes` and `exclude` of every worktree |
//! | `--ro-bind <git>/modules` | the git folders of submodules of the main worktree |
//! | `--ro-bind <admin>/config.worktree` | the hook path of the session |
//! | `--ro-bind <admin>/commondir` | it names the common git folder; rewritten, git reads another configuration |
//! | `--ro-bind <admin>/gitdir` | it names the working folder for `git worktree prune` and `repair` |
//!
//! The git folder lies outside every writable place of the enclosure (the home, `/tmp`, the working folder, the state
//! folder, the folder of the conversation) and outside every other folder or file of the description; inside, the
//! folders above it lie in the root, which is read-only at the end. The check of the text wants exactly this run of
//! words once, right after the bind of the working folder, no other word with a path in the git folder or with the file
//! `.git`, no writable mount above the git folder before the run and no mount above either after it.
//!
//! These binds keep the hook path. They make no hook a boundary: `git commit-tree` with `git update-ref`,
//! `git send-pack`, a push from a clone and `GIT_COMMON_DIR` run without a hook (measured, the cases of
//! `tests/git_ordner.rs`). The boundary stays the server.

use std::path::{Path, PathBuf};

use crate::beschreibung::{Beschreibung, GitOrdner};
use crate::fehler::Fehler;
use crate::pfad::{gast_pfad, innerhalb, normal, ueberlappt};
use crate::profil::{ort_von, text, zeichen};
use crate::verbote::{beruehrt_anmeldespeicher, hat_geheimnisteil};

/// The file of a linked worktree that names its admin folder.
pub(crate) const GIT_DATEI: &str = ".git";

/// The folder of the admin folders below the common git folder.
pub(crate) const VERWALTUNG: &str = "worktrees";

/// The places in the common git folder bound read-only after the admin folder, in this order.
pub(crate) const GEMEINSAM_NUR_LESEND: [&str; 5] =
    ["config", "hooks", "config.worktree", "info", "modules"];

/// The places of [`GEMEINSAM_NUR_LESEND`] that are folders; the others are files. Only the check of the sources on the host
/// reads it, which exists on Unix only.
#[cfg(unix)]
pub(crate) const GEMEINSAME_ORDNER: [&str; 3] = ["hooks", "info", "modules"];

/// The places in the admin folder bound read-only after them, in this order.
pub(crate) const EIGEN_NUR_LESEND: [&str; 3] = ["config.worktree", "commondir", "gitdir"];

/// The admin folder `<git>/worktrees/<name>`, as a path inside the enclosure.
pub(crate) fn verwaltung(g: &GitOrdner) -> PathBuf {
    gast_pfad(&gast_pfad(&g.ordner, VERWALTUNG), &g.name)
}

/// The run of words of the binds of the git folder (see the table of the module).
pub(crate) fn teil(arbeitsordner: &Path, g: &GitOrdner) -> Vec<String> {
    let datei = text(&gast_pfad(arbeitsordner, GIT_DATEI));
    let git = text(&g.ordner);
    let alle = text(&gast_pfad(&g.ordner, VERWALTUNG));
    let eigen = verwaltung(g);
    let eigen_text = text(&eigen);
    let mut k = Vec::new();
    zeichen(&mut k, &["--ro-bind", &datei, &datei]);
    zeichen(&mut k, &["--bind", &git, &git]);
    zeichen(&mut k, &["--ro-bind", &alle, &alle]);
    zeichen(&mut k, &["--bind", &eigen_text, &eigen_text]);
    for (basis, namen) in [
        (g.ordner.as_path(), GEMEINSAM_NUR_LESEND.as_slice()),
        (eigen.as_path(), EIGEN_NUR_LESEND.as_slice()),
    ] {
        for &name in namen {
            let ort = text(&gast_pfad(basis, name));
            zeichen(&mut k, &["--ro-bind", &ort, &ort]);
        }
    }
    k
}

/// Appends [`teil`] when the description has a git folder; called right after the bind of the working folder.
pub(crate) fn binden(k: &mut Vec<String>, b: &Beschreibung) {
    if let Some(g) = &b.git {
        k.extend(teil(&b.arbeitsordner, g));
    }
}

/// The name of the admin folder is one plain segment: not empty, no control character, not `.` or `..`, no `/`, at
/// most 255 bytes.
pub(crate) fn name_gut(name: &str) -> bool {
    !name.is_empty()
        && !name.chars().any(char::is_control)
        && name != "."
        && name != ".."
        && !name.contains('/')
        && name.len() <= 255
}

/// The checks of form: the git folder a normal path, the name of the admin folder a plain segment.
pub(crate) fn felder_pruefen(g: &GitOrdner) -> Result<(), Fehler> {
    if !normal(&g.ordner) {
        return Err(Fehler::BeschreibungUngueltig("git.ordner"));
    }
    if !name_gut(&g.name) {
        return Err(Fehler::BeschreibungUngueltig("git.name"));
    }
    Ok(())
}

/// The place of the git folder: no secret segment and no login store; not in or over the home and not below `/tmp`
/// (both are writable tmpfs inside, so the folders above it could be renamed there); and apart from every other folder
/// and file of the description, the writable ones first among them. The paths are normal at this point.
pub(crate) fn lage_pruefen(b: &Beschreibung, g: &GitOrdner) -> Result<(), Fehler> {
    let git = g.ordner.as_path();
    if hat_geheimnisteil(git) || beruehrt_anmeldespeicher(git, &b.heim, &b.harness) {
        return Err(Fehler::Verboten(
            "the git folder has a secret segment or touches a login store",
        ));
    }
    if ueberlappt(git, &b.heim) || innerhalb(git, Path::new("/tmp")) {
        return Err(Fehler::Verboten(
            "the git folder lies in a writable place of the enclosure",
        ));
    }
    let mut andere: Vec<&Path> = vec![&b.arbeitsordner, &b.zustand.host, &b.such_socket];
    andere.extend(b.zustand.gespraech.as_deref());
    andere.extend(b.programmordner.iter().map(PathBuf::as_path));
    andere.extend(b.geschuetzt.iter().map(PathBuf::as_path));
    andere.extend(b.modell_socket.as_deref());
    andere.extend(b.anfordern_socket.as_deref());
    andere.extend(b.gate_socket.as_deref());
    andere.extend(b.lokal_weiter.as_deref());
    andere.extend(b.marke_vorlader.as_deref());
    andere.extend(b.dateien.iter().map(|d| d.quelle.as_path()));
    andere.extend(b.daten.iter().map(|d| d.quelle.as_path()));
    if let Some(c) = &b.cloud {
        andere.extend([&c.weiterreicher, &c.weiter_programm, &c.bundle].map(PathBuf::as_path));
    }
    andere.extend(b.paket.iter().map(|p| p.quelle.as_path()));
    if andere.iter().any(|o| ueberlappt(git, o)) {
        return Err(Fehler::Ueberlappt(
            "the git folder overlaps another folder or file of the description",
        ));
    }
    Ok(())
}

/// The check of [`binden`] in the text, for a description with a git folder: the run of [`teil`] stands exactly once,
/// right after `--bind <working folder> <working folder>`; no word outside it names a path in the git folder or the file
/// `.git`; no writable mount (`--bind`, `--bind-try`, `--tmpfs`) before it lies on the git folder or above it; and no
/// mount after it lies on the git folder, on the file `.git` or above either. Without a git folder there is nothing to
/// check.
pub(crate) fn text_pruefen(kopf: &[String], b: &Beschreibung) -> Result<(), Fehler> {
    let Some(g) = &b.git else {
        return Ok(());
    };
    let fehlt = Fehler::Verboten("profile lacks the read-only binding of the git folder");
    let teil = teil(&b.arbeitsordner, g);
    let stellen: Vec<usize> = kopf
        .windows(teil.len())
        .enumerate()
        .filter(|(_, w)| *w == teil.as_slice())
        .map(|(i, _)| i)
        .collect();
    let &[s] = stellen.as_slice() else {
        return Err(fehlt);
    };
    let arbeit = text(&b.arbeitsordner);
    if s < 3 || kopf[s - 3..s] != ["--bind", arbeit.as_str(), arbeit.as_str()] {
        return Err(fehlt);
    }
    let ende = s + teil.len();
    let git = g.ordner.as_path();
    let datei = gast_pfad(&b.arbeitsordner, GIT_DATEI);
    let fremd = kopf.iter().enumerate().any(|(i, wort)| {
        let p = Path::new(wort);
        !(s..ende).contains(&i) && (innerhalb(p, git) || p == datei)
    });
    if fremd {
        return Err(Fehler::Verboten(
            "a word outside the binding of the git folder names a path in it",
        ));
    }
    let schreibbar_darueber = (0..s).any(|i| {
        matches!(kopf[i].as_str(), "--bind" | "--bind-try" | "--tmpfs")
            && ort_von(kopf, i).is_some_and(|z| innerhalb(git, Path::new(z)))
    });
    if schreibbar_darueber {
        return Err(Fehler::Verboten(
            "a writable mount before the binding of the git folder lies above it",
        ));
    }
    let bedeckt = (ende..kopf.len()).any(|i| {
        ort_von(kopf, i).is_some_and(|z| {
            let z = Path::new(z);
            innerhalb(git, z) || innerhalb(&datei, z)
        })
    });
    if bedeckt {
        return Err(Fehler::Verboten(
            "a mount after the binding of the git folder covers it",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

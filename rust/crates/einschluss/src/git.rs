//! The git part of the enclosure (contract 1, "Eigener Git-Ordner des Agenten", points 2 to 5; decision of the orchestrator,
//! 15.12.2026).
//!
//! The agent works in a repository of its own: the working folder with the folder `.git` in it, writable through the general
//! bind of the working folder. Its `objects/info/alternates` names the object folder of the person, so the profile binds, right
//! after the working folder, exactly one place of the repository of the person:
//!
//! | Bind | Why |
//! | --- | --- |
//! | `--ro-bind <git>/objects` | git of the agent reads the objects of the person there |
//! | `--bind <output>` | only in the short enclosure for the bundle: the one folder of the host it writes ([`GitOrdner::ausgabe`]) |
//!
//! A full copy has no `alternates` and gets no bind of the person at all. Nothing else of the repository of the person is visible: not its
//! `config`, `hooks`, `refs` or `HEAD`, and not its work tree.
//!
//! The git folder of the person lies outside every writable place of the enclosure (`/tmp`, the working folder, the state
//! folder, the folder of the conversation) and outside every other folder or file of the description. It may lie below the home
//! (decision of the owner of the contract, 15.12.2026): the home inside is an empty tmpfs, in which the bind makes only the
//! empty folders above the objects; the agent could rename those, but only in its own view. Elsewhere these folders lie in the
//! root, which is read-only at the end. The check of the text wants the bind exactly once, right after the bind of the working
//! folder, no other word with a path in the git folder of the person, no writable mount but the tmpfs of the home above the
//! objects before the bind and no mount above them after it. [`teil`] is the only place that makes these words.
//!
//! The hook path of the session does not stand in a file: the environment of the harness carries it ([`umgebung`], exactly
//! eight variables), and these values beat every configuration file of git. [`umgebung_lesen`] takes exactly this form.
//!
//! The variables make no hook a boundary: the agent can drop them in a shell of its own, and `git commit-tree` with `git
//! update-ref`, `git send-pack` and `--no-verify` run without a hook (measured, the cases of `tests/git_ordner.rs`). The
//! boundary is the push of the person and the server.

use std::path::{Path, PathBuf};

use crate::beschreibung::{Beschreibung, GitOrdner};
use crate::fehler::Fehler;
use crate::pfad::{innerhalb, normal, ueberlappt};
use crate::profil::{ort_von, text, zeichen};
use crate::verbote::{beruehrt_anmeldespeicher, hat_geheimnisteil};

/// The git folder of the agent, below the working folder.
#[cfg(unix)]
pub(crate) const GIT_ORDNER: &str = ".git";

/// The name of the object folder in the git folder of the person.
pub(crate) const OBJEKTE: &str = "objects";

/// The protocols git may use for the agent. The local ones stay off: only the calls of the host for the clone need them.
const PROTOKOLLE: &str = "https:ssh";

/// The names of the eight variables, in their fixed order.
pub(crate) const UMGEBUNG_NAMEN: [&str; 8] = [
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_KEY_0",
    "GIT_CONFIG_VALUE_0",
    "GIT_CONFIG_KEY_1",
    "GIT_CONFIG_VALUE_1",
    "GIT_CONFIG_KEY_2",
    "GIT_CONFIG_VALUE_2",
    "GIT_ALLOW_PROTOCOL",
];

/// The values of [`UMGEBUNG_NAMEN`] for the hook folder `hookordner`: three keys, `core.hooksPath` first, then no automatic
/// `gc` and no automatic maintenance (the export gate accepts exactly this form for a push over ssh), and [`PROTOKOLLE`].
fn umgebung_werte(hookordner: &str) -> [&str; 8] {
    [
        "3",
        "core.hooksPath",
        hookordner,
        "gc.auto",
        "0",
        "maintenance.auto",
        "false",
        PROTOKOLLE,
    ]
}

/// The eight variables of git for the hook folder `hookordner`, in their fixed order: for the environment of the agent under
/// Windows, where no description carries them (contract windows-einschluss, addendum "Eigener Git-Ordner des Agenten", point 10).
#[must_use]
pub fn git_umgebung(hookordner: &str) -> Vec<(String, String)> {
    UMGEBUNG_NAMEN
        .into_iter()
        .zip(umgebung_werte(hookordner))
        .map(|(n, w)| (n.to_owned(), w.to_owned()))
        .collect()
}

/// Appends the eight variables when the description has a git part.
pub(crate) fn umgebung(k: &mut Vec<String>, b: &Beschreibung) {
    if let Some(g) = &b.git {
        let h = text(&g.hookordner);
        for (name, wert) in UMGEBUNG_NAMEN.into_iter().zip(umgebung_werte(&h)) {
            zeichen(k, &["--setenv", name, wert]);
        }
    }
}

/// The hook folder of the variables of git in the text, `None` without any. Every `--setenv` of a name that begins with `GIT_`
/// counts: together they are exactly the eight names with their values, once each and in their order, and the hook folder is a
/// normal path.
pub(crate) fn umgebung_lesen(kopf: &[String]) -> Result<Option<&str>, Fehler> {
    let ist: Vec<(&str, &str)> = kopf
        .windows(3)
        .filter(|w| w[0] == "--setenv" && w[1].starts_with("GIT_"))
        .map(|w| (w[1].as_str(), w[2].as_str()))
        .collect();
    if ist.is_empty() {
        return Ok(None);
    }
    let hookordner = ist.get(2).map_or("", |(_, w)| *w);
    let soll = UMGEBUNG_NAMEN.into_iter().zip(umgebung_werte(hookordner));
    if !ist.iter().copied().eq(soll) || !normal(Path::new(hookordner)) {
        return Err(Fehler::Verboten("variables of git in another form"));
    }
    Ok(Some(hookordner))
}

/// The variables of git in the text are those of the description: the hook folder of its git part, none without one.
pub(crate) fn umgebung_pruefen(kopf: &[String], b: &Beschreibung) -> Result<(), Fehler> {
    let soll = b.git.as_ref().map(|g| text(&g.hookordner));
    if umgebung_lesen(kopf)? == soll.as_deref() {
        Ok(())
    } else {
        Err(Fehler::Verboten(
            "variables of git other than those of the description",
        ))
    }
}

/// The words of the binds (see the table of the module): the objects of the person, none for a full copy, then the folder for the
/// bundle, none for the harness.
pub(crate) fn teil(g: &GitOrdner) -> Vec<String> {
    let mut k = Vec::new();
    if let Some(o) = &g.objekte {
        let o = text(o);
        zeichen(&mut k, &["--ro-bind", &o, &o]);
    }
    if let Some(a) = &g.ausgabe {
        let a = text(a);
        zeichen(&mut k, &["--bind", &a, &a]);
    }
    k
}

/// The places on the host that the enclosure binds for git: the working folder (the repository of the agent) and the source
/// of every bind of [`teil`]. They are read from the words of [`teil`] itself, so they follow every change of the binds.
/// "Lauf starten" refuses a harness whose package lies in one of them (contract 1, "Werkzeug-Zelle").
#[must_use]
pub fn git_orte(arbeitsordner: &Path, g: &GitOrdner) -> Vec<PathBuf> {
    let teil = teil(g);
    let quellen = teil
        .windows(2)
        .filter(|w| matches!(w[0].as_str(), "--bind" | "--ro-bind"))
        .map(|w| PathBuf::from(&w[1]));
    std::iter::once(arbeitsordner.to_path_buf())
        .chain(quellen)
        .collect()
}

/// Appends [`teil`] when the description has a git part; called right after the bind of the working folder.
pub(crate) fn binden(k: &mut Vec<String>, b: &Beschreibung) {
    if let Some(g) = &b.git {
        k.extend(teil(g));
    }
}

/// The checks of form: the objects a normal path that ends in [`OBJEKTE`], the hook folder and the folder for the bundle normal
/// paths.
pub(crate) fn felder_pruefen(g: &GitOrdner) -> Result<(), Fehler> {
    if let Some(o) = &g.objekte
        && !(normal(o) && o.file_name().is_some_and(|n| n == OBJEKTE))
    {
        return Err(Fehler::BeschreibungUngueltig("git.objekte"));
    }
    if !normal(&g.hookordner) {
        return Err(Fehler::BeschreibungUngueltig("git.hookordner"));
    }
    if g.ausgabe.as_deref().is_some_and(|a| !normal(a)) {
        return Err(Fehler::BeschreibungUngueltig("git.ausgabe"));
    }
    Ok(())
}

/// The git folder of the person: the folder above the objects. `None` for a full copy.
fn git_der_person(g: &GitOrdner) -> Option<&Path> {
    g.objekte.as_deref().and_then(Path::parent)
}

/// The place of the git folder of the person: no secret segment and no login store (so it is never the home or above it); not
/// below `/tmp`; and apart from every other folder and file of the description, the writable ones first among them. The paths
/// are normal at this point.
///
/// The folder for the bundle likewise lies apart from every other folder and file; like the state folder it may lie below a
/// protected folder (the state folder of the installation is one), and never holds one.
pub(crate) fn lage_pruefen(b: &Beschreibung, g: &GitOrdner) -> Result<(), Fehler> {
    let git = git_der_person(g);
    for ort in git.into_iter().chain(g.ausgabe.as_deref()) {
        if hat_geheimnisteil(ort) || beruehrt_anmeldespeicher(ort, &b.heim, &b.harness) {
            return Err(Fehler::Verboten(
                "the git folder has a secret segment or touches a login store",
            ));
        }
    }
    if git.is_some_and(|git| innerhalb(git, Path::new("/tmp"))) {
        return Err(Fehler::Verboten(
            "the git folder lies in a writable place of the enclosure",
        ));
    }
    let mut andere: Vec<&Path> = vec![&b.arbeitsordner, &b.zustand.host, &b.such_socket];
    andere.extend(b.zustand.gespraech.as_deref());
    andere.extend(b.programmordner.iter().map(PathBuf::as_path));
    andere.extend(b.modell_socket.as_deref());
    andere.extend(b.anfordern_socket.as_deref());
    andere.extend(b.gate_socket.as_deref());
    andere.extend(b.mcp_socket.as_deref());
    andere.extend(b.lokal_weiter.as_deref());
    andere.extend(b.marke_vorlader.as_deref());
    andere.extend(b.dateien.iter().map(|d| d.quelle.as_path()));
    andere.extend(b.daten.iter().map(|d| d.quelle.as_path()));
    if let Some(c) = &b.cloud {
        andere.extend([&c.weiterreicher, &c.weiter_programm, &c.bundle].map(PathBuf::as_path));
    }
    andere.extend(b.paket.iter().map(|p| p.quelle.as_path()));
    if let Some(git) = git
        && andere
            .iter()
            .copied()
            .chain(b.geschuetzt.iter().map(PathBuf::as_path))
            .any(|o| ueberlappt(git, o))
    {
        return Err(Fehler::Ueberlappt(
            "the git folder overlaps another folder or file of the description",
        ));
    }
    if let Some(a) = &g.ausgabe
        && (andere
            .iter()
            .copied()
            .chain(git)
            .chain([g.hookordner.as_path()])
            .any(|o| ueberlappt(a, o))
            || b.geschuetzt.iter().any(|s| innerhalb(s, a)))
    {
        return Err(Fehler::Ueberlappt(
            "the folder for the bundle overlaps another folder or file of the description",
        ));
    }
    Ok(())
}

/// The check of [`binden`] in the text, for a description with a bind: the words of [`teil`] stand
/// exactly once, right after `--bind <working folder> <working folder>`; no word outside them names a path in the git folder of
/// the person; no writable mount (`--bind`, `--bind-try`, `--tmpfs`) before them lies on the objects or above them but the
/// tmpfs of the home; and no mount after them does. A full copy has no objects of the person, so only the place of the words is
/// checked. Without a bind there is nothing to check.
pub(crate) fn text_pruefen(kopf: &[String], b: &Beschreibung) -> Result<(), Fehler> {
    let Some(g) = &b.git else {
        return Ok(());
    };
    let teil = teil(g);
    if teil.is_empty() {
        return Ok(());
    }
    let fehlt =
        Fehler::Verboten("profile lacks the read-only binding of the objects of the person");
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
    let (Some(objekte), Some(git)) = (g.objekte.as_deref(), git_der_person(g)) else {
        return Ok(());
    };
    let fremd = kopf
        .iter()
        .enumerate()
        .any(|(i, wort)| !(s..ende).contains(&i) && innerhalb(Path::new(wort), git));
    if fremd {
        return Err(Fehler::Verboten(
            "a word outside the binding of the objects names a path in the git folder of the person",
        ));
    }
    let schreibbar_darueber = (0..s).any(|i| {
        matches!(kopf[i].as_str(), "--bind" | "--bind-try" | "--tmpfs")
            && ort_von(kopf, i).is_some_and(|z| {
                innerhalb(objekte, Path::new(z))
                    && !(kopf[i] == "--tmpfs" && Path::new(z) == b.heim)
            })
    });
    if schreibbar_darueber {
        return Err(Fehler::Verboten(
            "a writable mount before the binding of the objects lies above them",
        ));
    }
    let bedeckt = (ende..kopf.len())
        .any(|i| ort_von(kopf, i).is_some_and(|z| innerhalb(objekte, Path::new(z))));
    if bedeckt {
        return Err(Fehler::Verboten(
            "a mount after the binding of the objects covers them",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

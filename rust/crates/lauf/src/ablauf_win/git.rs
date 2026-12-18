//! The git folder of an agent in the order of Windows (contract windows-einschluss, addendum "Eigener Git-Ordner des Agenten"; contract
//! 1, section of the same name): after the grants of step 6d the checks, the clone and the record of [`crate::git_ordner`] and the
//! grant on the objects of the person; the eight variables in the environment of the agent; right before the hand-over and after the
//! end of the run the short enclosure, here one run of the starter for each git call ([`crate::git_kurz`]).
//!
//! No part of it is measured in the Windows VM yet. So a start with the key `ausfuhrtor` stays refused in the delivered build until
//! [`GEMESSEN`] is `true` ([`offen`]).

use std::path::Path;
use std::time::{Duration, Instant};

use super::uebergabe::Ende;
use crate::fehler::{Fehler, Schritt};
use crate::git_holen::KurzEnde;
use crate::git_kurz::{Ausgabe, Lauf};
use crate::git_ordner::Einrichtung;

/// Whether the cases `win-g-*` of contract windows-einschluss are green in the VM at the built product. Only a change of this line
/// with the proof of the case `win-g-ablauf` and of the others of the list opens the way; no configuration, variable or argument does.
pub const GEMESSEN: bool = false;

/// Whether this build goes the way of the git folder: after the measurement every build, before it only the test build, with which
/// the cases are measured.
#[must_use]
pub const fn offen() -> bool {
    GEMESSEN || cfg!(feature = "pruefbau")
}

/// What the step takes from the start.
#[derive(Debug, Clone, Copy)]
pub struct Eingabe<'a> {
    /// The own configuration.
    pub konfig: &'a crate::konfig_form::Konfig,
    /// The field `git` of the start file.
    pub angaben: Option<&'a start::GitAngaben>,
    /// The final path of the working folder.
    pub arbeitsordner: &'a Path,
    /// The SID of the app container of the project.
    pub sid: &'a str,
}

/// The calls of the system for the git folder of an agent.
pub trait GitSystem {
    /// Whether a start with the key `ausfuhrtor` goes the way of this module ([`offen`] in the program).
    fn tor_offen(&self) -> bool;

    /// The checks, the clone and the record ([`crate::git_ordner::einrichten`]).
    ///
    /// # Errors
    /// As there.
    fn git_einrichten(&self, e: &Eingabe<'_>) -> Result<Option<Einrichtung>, Fehler>;

    /// Sets or takes back the one entry of `sid` on the object folder of the person (`winsys::gitordner`); `false` for every error.
    fn objekte_freigeben(&self, sid: &str, objekte: &Path, setzen: bool) -> bool;

    /// The program git, a fixed path outside every folder of the agent. `None` when the system does not name its folder.
    fn git_programm(&self) -> Option<String>;

    /// 32 lower-case hex characters from the randomness of the system.
    fn git_zufall(&self) -> Option<String>;

    /// Writes lines on standard error beside the one of a fault (best effort); nothing for an empty text.
    fn git_melden(&self, text: &str);

    /// One run of the starter `argv` in the folder `ordner` with both streams read, standard output as `ausgabe` says and standard
    /// error with at most [`crate::git_kurz::FEHLER_MAX`] ([`crate::git_kurz::lesen`]), at most `frist`; at the limit every process of
    /// it ends. `None` when it did not start or did not end, or when a stream went beyond its limit.
    fn kurz_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
        frist: Duration,
        ausgabe: Ausgabe,
    ) -> Option<Lauf>;
}

/// The step after the grants of 6d: the git folder of the agent, then the entry on the objects of the person for a shared clone. The
/// form of the record decides, not the consent of today: a shared clone made with `erlaubt` goes on with `ohne-anker` as under Linux,
/// only without the check of its anchor. A start without the way takes the entry back.
///
/// # Errors
/// As [`crate::git_ordner::einrichten`]; 69 `lauf.einschluss_fehlt` for every fault of the entry.
pub fn einrichten<S: GitSystem>(sys: &S, e: &Eingabe<'_>) -> Result<Option<Einrichtung>, Fehler> {
    let Some(g) = sys.git_einrichten(e)? else {
        // a start without the way (no key `ausfuhrtor`, or no field `git` and no `.git`): an entry of an earlier start goes
        if sys.tor_offen() {
            ohne_weg_zuruecknehmen(sys, e)?;
        }
        return Ok(None);
    };
    // the form of the record decides, as the binding under Linux: a shared clone reads the objects of the person, also after a
    // turn to `ohne-anker` (contract 1, point 1, "Zustimmung und Form")
    if let Some(objekte) = &g.ordner.objekte
        && !sys.objekte_freigeben(e.sid, objekte, true)
    {
        return Err(Fehler::EinschlussFehlt.im_schritt(Schritt::Freigabe));
    }
    Ok(Some(g))
}

/// A start without the way of the git folder takes back the entry of `sid` on the object folder that the record of the agent in the
/// working folder names, so a later run of the project without the way reads no object of the person. Nothing to take back without a
/// record and for a full copy. Every doubt refuses: a record that cannot be read or has another form, and every fault of the entry.
/// The record stays; a later start with the way sets the entry again.
///
/// # Errors
/// 69 `lauf.einschluss_fehlt` in the step of the grants.
fn ohne_weg_zuruecknehmen<S: GitSystem>(sys: &S, e: &Eingabe<'_>) -> Result<(), Fehler> {
    let nein = || Fehler::EinschlussFehlt.im_schritt(Schritt::Freigabe);
    match crate::git_ordner::objekte_des_agenten(&e.konfig.zustand, e.arbeitsordner) {
        Ok(None) => Ok(()),
        Ok(Some(objekte)) if sys.objekte_freigeben(e.sid, &objekte, false) => Ok(()),
        _ => Err(nein()),
    }
}

/// The eight variables of git for the environment of the agent, the same as under Linux.
#[must_use]
pub fn umgebung(g: &Einrichtung) -> Vec<(String, String)> {
    einschluss::git_umgebung(&g.ordner.hookordner.to_string_lossy())
}

/// The argv of the starter for one git call: that of the run of the agent with the session `sitzung` and `git` behind `--`. `None`
/// for an argv of another form.
#[must_use]
pub fn kurz_argv(starter: &[String], sitzung: &str, git: &[String]) -> Option<Vec<String>> {
    let kopf = starter.get(..9)?;
    if kopf[1] != "--starter" || kopf[3] != "--einschluss" || kopf[8] != "--" {
        return None;
    }
    let mut v = kopf.to_vec();
    sitzung.clone_into(&mut v[6]);
    v.extend_from_slice(git);
    Some(v)
}

/// The short enclosure: the app container, the ports and the environment of the run of the agent.
pub struct Kurz<'a, S> {
    /// The system.
    pub sys: &'a S,
    /// The argv of the starter of the agent.
    pub starter: &'a [String],
    /// The working folder of the agent.
    pub ordner: &'a Path,
    /// The environment of the agent.
    pub umgebung: &'a [(String, String)],
}

impl<'a, S: GitSystem> Kurz<'a, S> {
    /// The short enclosure of the run `g` in the working folder `ordner`.
    pub fn neu<H, M>(sys: &'a S, g: &'a super::sitzung::Gestartet<H, M>, ordner: &'a str) -> Self {
        Kurz {
            sys,
            starter: &g.argv,
            ordner: Path::new(ordner),
            umgebung: &g.umgebung,
        }
    }

    /// One job of [`crate::git_holen`]; all its git calls share the time `frist`.
    fn fahren(&self, argv: &[String], frist: Duration) -> KurzEnde {
        let bis = Instant::now() + frist;
        let programm = self.sys.git_programm()?;
        crate::git_kurz::fahren(argv, &mut |args, ausgabe| {
            let mut git = vec![programm.clone()];
            git.extend(args.iter().map(|a| (*a).to_owned()));
            // a session of its own for each run: the platform service knows a name only once
            let sitzung = format!("git-{}", self.sys.git_zufall()?);
            let v = kurz_argv(self.starter, &sitzung, &git)?;
            let rest = bis.checked_duration_since(Instant::now())?;
            self.sys
                .kurz_starten(&v, self.ordner, self.umgebung, rest, ausgabe)
        })
    }

    /// Right before the hand-over ([`crate::git_ordner::Arbeit::vor_harness`]): the lines for standard error.
    ///
    /// # Errors
    /// As there.
    pub fn vor_harness(&self, g: &mut Einrichtung) -> Result<String, Fehler> {
        g.arbeit
            .vor_harness(&mut |_, argv, frist| self.fahren(&argv, frist))
    }

    /// After the end `ende` of the starter ([`crate::git_ordner::Arbeit::nach_harness`]): the lines for standard error. While a process
    /// of the run may still live (`job_leer` is `false`), nothing is fetched: it could change the bundle and the folder. The record
    /// then still says "to fetch", and the next start does it.
    pub fn nach_harness(&self, g: &mut Einrichtung, ende: &Ende, job_leer: bool) -> String {
        match ende {
            Ende::Fehler(_) => String::new(),
            Ende::Agent(_) if !job_leer => HINWEIS_LEBT.to_owned(),
            Ende::Agent(code) => {
                let abgelehnt = *code == i32::from(Fehler::EinschlussFehlt.exitcode());
                g.arbeit
                    .nach_harness(&mut |_, argv, frist| self.fahren(&argv, frist), abgelehnt)
            }
        }
    }
}

/// The line when the work stays where it is because a process of the run may still live.
pub const HINWEIS_LEBT: &str = "lauf.git_hinweis: Arbeit nicht geholt, ein Prozess des Laufs kann noch leben; der naechste Start holt sie\n";

#[cfg(all(test, unix))]
mod tests;

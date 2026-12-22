//! Step 6g of "Lauf starten" (contract 1, section "Eigener Git-Ordner des Agenten"), only with the key `ausfuhrtor` of the own
//! configuration and the field `git` of the start file. First the checks at the repository of the person, which only read
//! ([`crate::git_person`]). The first start sets the anchor `refs/agenten/<name>/basis` there, clones the branch into the empty
//! working folder and records the agent in the state folder; every later start compares that record and the anchor and makes
//! nothing but the search for inner repositories. After the first start the host never runs git with the git folder of the agent:
//! his configuration would name programs. How his work comes to the person stands in [`crate::git_holen`]. Every git call of this step starts in `/` with a cleared environment, the values of [`UMGEBUNG`] and the settings
//! of [`FESTE_WERTE`]; `einrichtung-pruefen` runs in the trampoline with the same environment ([`EINRICHTUNG`]). Without the key,
//! and without the field and a `.git` from the working folder up to `/`, nothing changes.
//!
//! Unix and Windows share this order; what differs (the program and its environment, rights, locks, the form of a path) stands in
//! `platz`: `crate::git_sys` under Unix, `crate::sys::windows::git` under Windows (contract windows-einschluss, addendum "Eigener
//! Git-Ordner des Agenten").

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind::{AlreadyExists, NotADirectory, NotFound};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use start::GitAngaben;

use crate::fehler::{Fehler, PersonGrund};
use crate::git_holen::{Ende, Grenzen};
use crate::git_person::{self, Einstellungen, Zustimmung};
use crate::konfig_form::Ausfuhrtor;

#[cfg(unix)]
pub(crate) use crate::git_sys as platz;
#[cfg(unix)]
pub use crate::git_sys::{GIT, UMGEBUNG};
#[cfg(windows)]
pub(crate) use crate::sys::windows::git as platz;

/// `GIT_ALLOW_PROTOCOL` of the clone and of the two fetches ([`crate::git_holen`]) alone: with the value of every other call git
/// refuses a path.
pub(crate) const PROTOKOLLE_HOST: &str = "https:ssh:file";

/// The folder of the records of the agents and of their locks below the state folder (0700): no place of the enclosure.
pub(crate) const AGENTEN: &str = "agenten";

/// The settings on the command line of every git call of this step, after `--no-replace-objects`: those of the hook of the
/// export gate (contract `export-tor`, 13.3), no helper that asks for a login, and no automatic clean-up in the repository of
/// the person. No hook and no fsmonitor of the repository runs.
pub const FESTE_WERTE: [&str; 9] = [
    OHNE_HOOKS,
    "core.fsmonitor=false",
    "protocol.ext.allow=never",
    "core.sshCommand=ssh",
    "core.gitProxy=",
    "credential.helper=",
    "core.askPass=",
    "gc.auto=0",
    "maintenance.auto=false",
];

/// The first of [`FESTE_WERTE`]: no hook folder. Under Windows `/dev/null` names a real path (a folder below the drive root, which every
/// account may make), so there `platz::ohne_hooks` takes its place: `keine-hooks` below the program of git, where no folder can come
/// into being (decision of the orchestrator, 16.12.2026; alt: "an empty folder of the person beside the records of the agents").
pub const OHNE_HOOKS: &str = "core.hooksPath=/dev/null";

/// The variables that end the start with `lauf.git_umgebung`: they name another repository, work tree, index or object
/// folder. Every name that begins with [`GIT_CONFIG`] counts as well.
pub const GIT_VARIABLEN: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
];

/// The prefix of the variables of the configuration (`GIT_CONFIG`, `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>`,
/// `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_NOSYSTEM` and every other).
pub const GIT_CONFIG: &str = "GIT_CONFIG";

/// The first argument of the trampoline in the role of `einrichtung-pruefen`: `werkbank-lauf-kind --einrichtung
/// <hookordner> <repo> <konto>` ([`einrichtung`]).
pub const EINRICHTUNG: &str = "--einrichtung";

/// Whether a name of [`GIT_VARIABLEN`] or one that begins with [`GIT_CONFIG`] is among `namen`.
#[must_use]
pub fn umgebung_gesetzt(namen: &[OsString]) -> bool {
    namen.iter().any(|n| {
        let n = n.to_string_lossy();
        // Windows does not tell the spellings apart
        let n = if cfg!(windows) {
            n.to_ascii_uppercase()
        } else {
            n.into_owned()
        };
        n.starts_with(GIT_CONFIG) || GIT_VARIABLEN.contains(&n.as_str())
    })
}

/// A git call of this step: the git of the system with a cleared environment, its fixed values and folder (`platz::git_leer`) and
/// [`FESTE_WERTE`] in front of `args`. Standard input is closed, standard error discarded.
#[must_use]
pub fn git_befehl(args: &[&OsStr]) -> Command {
    let mut c = platz::git_leer();
    c.stdin(Stdio::null())
        .stderr(Stdio::null())
        .arg("--no-replace-objects");
    for w in FESTE_WERTE {
        c.arg("-c");
        if w == OHNE_HOOKS {
            c.arg(platz::ohne_hooks());
        } else {
            c.arg(w);
        }
    }
    c.args(args);
    c
}

/// Runs [`git_befehl`]: the exit code and standard output, `None` when git does not start or ends by a signal.
pub(crate) fn git(args: &[&OsStr]) -> Option<(i32, Vec<u8>)> {
    let aus = git_befehl(args).output().ok()?;
    Some((aus.status.code()?, aus.stdout))
}

pub(crate) fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

/// `--<name>=<pfad>` as one argument, the path as git names it.
pub(crate) fn option(name: &str, pfad: &Path) -> OsString {
    let mut o = OsString::from(format!("--{name}="));
    o.push(platz::fuer_git(pfad));
    o
}

/// The places of the host that the step needs beside the working folder.
#[derive(Debug, Clone, Copy)]
pub struct Orte<'a> {
    /// The home of the person, for the git configuration there.
    pub heim: &'a Path,
    /// The state folder of the own configuration: the records of the agents lie below it.
    pub zustand: &'a Path,
    /// The trampoline, for `einrichtung-pruefen`.
    pub kind: &'a Path,
    /// The harness programs of the own configuration: none lies in a place the enclosure binds for git.
    pub harness: &'a [&'a Path],
    /// The limits of the calls that move objects.
    pub grenzen: Grenzen,
    /// Windows: the SID of the app container of the project, for the check of the export gate and the folder of the bundle.
    pub container: Option<&'a str>,
}

/// What the step gives the start.
#[derive(Debug)]
pub struct Einrichtung {
    /// The git part for the description.
    pub ordner: einschluss::GitOrdner,
    /// The lock at the record of the agent: held as long as the value lives, so no second start works with the same folder.
    pub sperre: fs::File,
    /// What the fetch after the harness needs.
    pub arbeit: Arbeit,
    /// The consent of the person as it stands now; a shared clone may have been made with another one.
    pub zustimmung: Zustimmung,
}

/// An agent with his record, for the steps right before and after the harness ([`crate::git_holen`]).
#[derive(Debug)]
pub struct Arbeit {
    pub(crate) agent: Agent,
    pub(crate) eintrag: Eintrag,
    /// The place of the record.
    pub(crate) datei: PathBuf,
    /// The hook folder of the key, for the message of a fault.
    pub(crate) hookordner: PathBuf,
    /// This start made the clone.
    pub(crate) neu: bool,
    /// As in [`Orte`].
    pub(crate) container: Option<String>,
}

impl Arbeit {
    /// Writes into the record whether the work of the agent came to the person.
    pub(crate) fn vermerken(&mut self, geholt: bool) -> Result<(), PersonGrund> {
        self.eintrag.geholt = geholt;
        self.agent.eintrag_schreiben(&self.datei, &self.eintrag)
    }
}

/// The step: the git part for the description and the lock, `Ok(None)` without the key or, without `angaben`, when no `.git`
/// lies in the working folder or above it. `angaben` come from the start file, so only from the service.
///
/// The order is the one of the table in the contract (point 6). Up to the first start's anchor nothing is written but the lock
/// in the state folder.
///
/// # Errors
/// `lauf.git_umgebung`, `lauf.hookpfad_fehlt`, `lauf.git_anker_fehlt`, `lauf.harness_form_ungemessen` with `git-ort` and the codes
/// of [`PersonGrund`]; at the first start `lauf.git_name_belegt`, from the second start on `lauf.git_inneres_repo` too (each 69).
pub fn einrichten(
    tor: Option<&Ausfuhrtor>,
    angaben: Option<&GitAngaben>,
    namen: &[OsString],
    arbeitsordner: &Path,
    orte: &Orte,
) -> Result<Option<Einrichtung>, Fehler> {
    let Some(tor) = tor else {
        return Ok(None);
    };
    if umgebung_gesetzt(namen) {
        return Err(Fehler::GitUmgebung);
    }
    let konto = platz::konto(tor).ok_or(Fehler::HookpfadFehlt)?;
    let hookordner = platz::hookordner_pruefen(&tor.hookordner, &konto)?;
    let repo = angaben.map_or(arbeitsordner, |a| Path::new(a.repo()));
    let person = |grund: PersonGrund| Fehler::GitPerson {
        grund,
        repo: repo.to_path_buf(),
        hookordner: hookordner.clone(),
    };
    let Some(angaben) = angaben else {
        return if arbeitsordner.ancestors().any(git_da) {
            Err(person(PersonGrund::Angaben))
        } else {
            Ok(None)
        };
    };
    platz::vorbereiten(orte.zustand, orte.kind).map_err(person)?;
    let git = git_der_person(repo).ok_or_else(|| person(PersonGrund::ConfigDatei))?;
    let zustimmung = git_person::pruefen(&git, &hookordner).map_err(person)?;
    platz::einrichtung_pruefen(orte.kind, &hookordner, repo, &konto, orte.container).map_err(
        |a| match a.befund {
            Some(befund) => person(a.grund).mit_befund(&befund),
            None => person(a.grund),
        },
    )?;
    git_person::objekte_pruefen(&git).map_err(person)?;
    ort_pruefen(arbeitsordner, &git).map_err(person)?;
    // before the tree: git ends already there with a value of `core.autocrlf` it does not know
    let einstellungen = git_person::einstellungen_lesen(&git, orte.heim).map_err(person)?;
    let (datei, sperre) = sperren(orte.zustand, arbeitsordner).map_err(person)?;
    let agent = Agent {
        git: git.clone(),
        ordner: arbeitsordner.to_path_buf(),
        name: angaben.name().to_owned(),
        grundzweig: angaben.grundzweig().to_owned(),
        grenzen: orte.grenzen,
    };
    let eintrag = agent.eintrag_lesen(&datei).map_err(person)?;
    let geteilt = eintrag
        .as_ref()
        .map_or(zustimmung == Zustimmung::Erlaubt, |e| e.geteilt);
    let ordner = einschluss::GitOrdner {
        objekte: geteilt.then(|| git.join("objects")),
        hookordner: hookordner.clone(),
        ausgabe: None,
    };
    // before the anchor and the clone: a refused start leaves nothing
    crate::harness::harness_ausser_git(
        orte.harness.iter().copied(),
        &einschluss::git_orte(arbeitsordner, &ordner),
    )
    .map_err(Fehler::HarnessFormUngemessen)?;
    let neu = eintrag.is_none();
    let eintrag = if let Some(e) = eintrag {
        // the anchor before the tree: without it the tree of the base may be gone too
        if e.geteilt && zustimmung == Zustimmung::Erlaubt {
            let stand = agent.anker_stand().map_err(person)?;
            if stand != e.basis {
                return Err(Fehler::GitAnkerFehlt);
            }
        }
        // a full copy needs nothing of the person, so its base may be gone there
        if e.geteilt {
            git_person::untermodul_pruefen(&git, &e.basis).map_err(person)?;
        }
        let funde = agent.innen_suchen();
        if !funde.is_empty() {
            return Err(Fehler::GitInneresRepo(funde));
        }
        e
    } else {
        // the first start is the one without a record (see `Agent::eintrag_lesen`); a later start never gets here, so it never
        // meets its own refs as a foreign name
        let basis = agent.basis_pruefen().map_err(person)?;
        // before the anchor and the clone: no write at the person yet
        if agent.name_belegt().map_err(person)? {
            return Err(Fehler::GitNameBelegt);
        }
        agent
            .erster_start(basis, geteilt, &einstellungen, &datei)
            .map_err(person)?
    };
    Ok(Some(Einrichtung {
        ordner,
        sperre,
        arbeit: Arbeit {
            agent,
            eintrag,
            datei,
            hookordner,
            neu,
            container: orte.container.map(str::to_owned),
        },
        zustimmung,
    }))
}

/// `.git` (file, folder or anything else) lies in `ordner`; a place that cannot be looked at counts as one (fail closed).
fn git_da(ordner: &Path) -> bool {
    !matches!(fs::symlink_metadata(ordner.join(".git")), Err(e) if matches!(e.kind(), NotFound | NotADirectory))
}

/// The common git folder of the repository `repo`, without links in its path: the folder `.git`, the folder that the file
/// `.git` of a linked worktree names, or `repo` itself when it has no `.git`. Found by hand, so no git call searches for one.
/// `None` for another form.
fn git_der_person(repo: &Path) -> Option<PathBuf> {
    let punkt_git = repo.join(".git");
    let git = match fs::symlink_metadata(&punkt_git) {
        Ok(m) if m.is_dir() => punkt_git,
        Ok(m) if m.is_file() => verwaltung_lesen(&punkt_git)?,
        Err(e) if e.kind() == NotFound => repo.to_path_buf(),
        _ => return None,
    };
    platz::aufgeloest(&git).ok()
}

/// The file `.git` of a linked worktree: `gitdir: <git>/worktrees/<name>` and one LF, the path absolute. The common git folder.
fn verwaltung_lesen(punkt_git: &Path) -> Option<PathBuf> {
    let text = platz::klein_lesen(punkt_git, 4096)?;
    let pfad = text.strip_prefix("gitdir: ")?.strip_suffix('\n')?;
    let worktrees = Path::new(pfad).parent()?;
    let gut =
        Path::new(pfad).is_absolute() && !pfad.contains('\n') && worktrees.ends_with("worktrees");
    gut.then(|| worktrees.parent().map(Path::to_path_buf))?
}

/// The folder of the agent lies in no work tree (no folder above it has a `.git`), not in the git folder of the person and not
/// around it.
fn ort_pruefen(arbeitsordner: &Path, git: &Path) -> Result<(), PersonGrund> {
    let agent = platz::aufgeloest(arbeitsordner).map_err(|_| PersonGrund::Ort)?;
    if agent.ancestors().skip(1).any(git_da) || agent.starts_with(git) || git.starts_with(&agent) {
        Err(PersonGrund::Ort)
    } else {
        Ok(())
    }
}

/// The place of the record of the agent in `arbeitsordner` and the lock beside it, taken at once or not at all. Both names
/// are the sha256 of the path.
fn sperren(zustand: &Path, arbeitsordner: &Path) -> Result<(PathBuf, fs::File), PersonGrund> {
    let ordner = zustand.join(AGENTEN);
    match platz::ordner_neu(&ordner) {
        Err(e) if e.kind() != AlreadyExists => return Err(PersonGrund::Eintrag),
        _ => {}
    }
    if !platz::eigener_ordner(&ordner) {
        return Err(PersonGrund::Eintrag);
    }
    let name = schluessel(arbeitsordner);
    let sperre = sperre_nehmen(&ordner, &name)?;
    Ok((ordner.join(format!("{name}.json")), sperre))
}

/// The name of the record, of the lock and of the folder of the agent in `arbeitsordner`.
pub(crate) fn schluessel(arbeitsordner: &Path) -> String {
    formate::kette::sha256_hex(arbeitsordner.as_os_str().as_encoded_bytes())
}

/// The lock `<name>.sperre` in the folder of the records, taken at once or not at all.
pub(crate) fn sperre_nehmen(ordner: &Path, name: &str) -> Result<fs::File, PersonGrund> {
    platz::sperre_nehmen(&ordner.join(format!("{name}.sperre")))
}

/// The record of an agent, as far as a later start needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Eintrag {
    /// The full hash of the commit the agent started from.
    pub(crate) basis: String,
    /// The repository borrows the objects of the person (else it is a full copy without an anchor).
    geteilt: bool,
    /// The work of the last session came to the person.
    pub(crate) geholt: bool,
}

/// One agent: the git folder of the person, the working folder, what the service said, and the limits of the calls.
#[derive(Debug)]
pub(crate) struct Agent {
    pub(crate) git: PathBuf,
    pub(crate) ordner: PathBuf,
    pub(crate) name: String,
    pub(crate) grundzweig: String,
    pub(crate) grenzen: Grenzen,
}

impl Agent {
    /// A git call in the git folder of the person.
    pub(crate) fn git(&self, args: &[&str]) -> Option<(i32, Vec<u8>)> {
        let d = option("git-dir", &self.git);
        let mut alle = vec![d.as_os_str()];
        alle.extend(args.iter().map(|a| os(a)));
        git(&alle)
    }

    fn anker(&self) -> String {
        format!("refs/agenten/{}/basis", self.name)
    }

    /// The hash the anchor names; empty when there is none. A ref below the place of the anchor counts as another one.
    fn anker_stand(&self) -> Result<String, PersonGrund> {
        match self.git(&["for-each-ref", "--format=%(objectname)", &self.anker()]) {
            Some((0, aus)) => Ok(String::from_utf8_lossy(&aus).trim_end().to_owned()),
            _ => Err(PersonGrund::Anker),
        }
    }

    /// The one form of the record: it ties the working folder to the repository, the name and the branch.
    fn eintrag(&self, e: &Eintrag) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "fassung": 1,
            "agent": self.ordner.to_str()?,
            "git": self.git.to_str()?,
            "name": self.name,
            "grundzweig": self.grundzweig,
            "basis": e.basis,
            "form": if e.geteilt { "geteilt" } else { "kopie" },
            "geholt": e.geholt,
        }))
    }

    /// The agent and his record as `datei` names them, for a call that no start file describes.
    pub(crate) fn aus_eintrag(datei: &Path, grenzen: Grenzen) -> Option<(Agent, Eintrag)> {
        let wert: serde_json::Value =
            serde_json::from_str(&platz::klein_lesen(datei, 65_536)?).ok()?;
        let text = |name: &str| wert[name].as_str().map(str::to_owned);
        let agent = Agent {
            git: text("git")?.into(),
            ordner: text("agent")?.into(),
            name: text("name")?,
            grundzweig: text("grundzweig")?,
            grenzen,
        };
        let eintrag = agent.eintrag_lesen(datei).ok()??;
        Some((agent, eintrag))
    }

    /// The record in `datei`, `Ok(None)` when there is none: the first start. One of another agent, repository, name or branch
    /// and one in another form end the start.
    fn eintrag_lesen(&self, datei: &Path) -> Result<Option<Eintrag>, PersonGrund> {
        if matches!(fs::symlink_metadata(datei), Err(e) if e.kind() == NotFound) {
            return Ok(None);
        }
        let lesen = || {
            let wert: serde_json::Value =
                serde_json::from_str(&platz::klein_lesen(datei, 65_536)?).ok()?;
            let e = Eintrag {
                basis: wert["basis"].as_str().filter(|b| ist_hash(b))?.to_owned(),
                geteilt: wert["form"] == "geteilt",
                geholt: wert["geholt"].as_bool()?,
            };
            (self.eintrag(&e)? == wert).then_some(e)
        };
        lesen().map(Some).ok_or(PersonGrund::Eintrag)
    }

    /// Writes the record beside its place and renames it, so there is a whole one or none. The caller holds the lock.
    fn eintrag_schreiben(&self, datei: &Path, e: &Eintrag) -> Result<(), PersonGrund> {
        let text = self.eintrag(e).ok_or(PersonGrund::Eintrag)?.to_string();
        let neu = datei.with_extension("neu");
        let _ = fs::remove_file(&neu);
        platz::datei_neu(&neu, text.as_bytes())
            .and_then(|()| fs::rename(&neu, datei))
            .map_err(|_| PersonGrund::Eintrag)
    }

    /// Some ref stands below `refs/agenten/<name>/` at the person, whatever it is called (the anchor, a fetched branch of another
    /// agent with this name). The slash at the end keeps `agent-1` apart from `agent-10`. It only reads.
    fn name_belegt(&self) -> Result<bool, PersonGrund> {
        let raum = format!("refs/agenten/{}/", self.name);
        match self.git(&["for-each-ref", "--format=%(refname)", &raum]) {
            Some((0, aus)) => Ok(!aus.is_empty()),
            _ => Err(PersonGrund::Anker),
        }
    }

    /// The checks of the first start before anything is written: the branch and its tree, then nothing of an earlier try. Gives
    /// the base.
    fn basis_pruefen(&self) -> Result<String, PersonGrund> {
        let zweig = format!("refs/heads/{}^{{commit}}", self.grundzweig);
        let basis = match self.git(&["rev-parse", "--verify", "--quiet", &zweig]) {
            Some((0, aus)) => String::from_utf8_lossy(&aus).trim_end().to_owned(),
            _ => return Err(PersonGrund::Grundzweig),
        };
        if !ist_hash(&basis) {
            return Err(PersonGrund::Grundzweig);
        }
        git_person::untermodul_pruefen(&self.git, &basis)?;
        let leer = fs::read_dir(&self.ordner).is_ok_and(|mut l| l.next().is_none());
        if !leer || !self.anker_stand()?.is_empty() {
            return Err(PersonGrund::Teilweise);
        }
        Ok(basis)
    }

    /// The first start after [`Agent::basis_pruefen`] and [`Agent::name_belegt`]: [`Agent::aufbauen`].
    fn erster_start(
        &self,
        basis: String,
        geteilt: bool,
        einstellungen: &Einstellungen,
        datei: &Path,
    ) -> Result<Eintrag, PersonGrund> {
        // nothing to fetch yet: the hand-over changes it
        let e = Eintrag {
            basis,
            geteilt,
            geholt: true,
        };
        self.aufbauen(&e, einstellungen, datei)?;
        Ok(e)
    }

    /// Anchor (only for a shared clone), clone, record. A fault takes back what this call made: the content of the working
    /// folder, which was empty, and the anchor while it still names the base.
    fn aufbauen(
        &self,
        e: &Eintrag,
        einstellungen: &Einstellungen,
        datei: &Path,
    ) -> Result<(), PersonGrund> {
        let anker = self.anker();
        // the empty old value: only a new ref, never over an existing one
        if e.geteilt
            && !matches!(
                self.git(&["update-ref", &anker, &e.basis, ""]),
                Some((0, _))
            )
        {
            return Err(PersonGrund::Anker);
        }
        let fertig = self
            .klonen(e, einstellungen)
            .and_then(|()| self.eintrag_schreiben(datei, e));
        if fertig.is_err() {
            ordner_leeren(&self.ordner);
            if e.geteilt {
                let _ = self.git(&["update-ref", "-d", &anker, &e.basis]);
            }
        }
        fertig
    }

    /// The clone of the one branch with the settings of the person in its `config`, then the two checks: the objects are
    /// borrowed from the person alone (or from nobody), and `HEAD` is the base. The `rev-parse` is the last git call of the host
    /// with this git folder; no agent has written there yet.
    fn klonen(&self, e: &Eintrag, einstellungen: &Einstellungen) -> Result<(), PersonGrund> {
        let art = if e.geteilt { "--shared" } else { "--no-local" };
        let mut args: Vec<OsString> = [
            "-c",
            "fetch.fsckObjects=true",
            "-c",
            "transfer.fsckObjects=true",
            "clone",
            "--quiet",
            art,
            "--single-branch",
            "--no-tags",
        ]
        .map(OsString::from)
        .to_vec();
        for (schluessel, wert) in einstellungen.eintraege() {
            let mut setzung = OsString::from(format!("--config={schluessel}="));
            setzung.push(wert);
            args.push(setzung);
        }
        args.extend(["-b", self.grundzweig.as_str(), "--"].map(OsString::from));
        args.push(platz::fuer_git(&self.git));
        args.push(platz::fuer_git(&self.ordner));
        let args: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
        let mut klon = git_befehl(&args);
        klon.env("GIT_ALLOW_PROTOCOL", PROTOKOLLE_HOST);
        let gut = platz::mit_frist(klon, self.grenzen.frist, |_| false) == Ende::Gut;
        let eigen = self.ordner.join(".git");
        let alternates = fs::read(eigen.join("objects").join("info").join("alternates")).ok();
        let mut soll = platz::fuer_git(&self.git.join("objects"));
        soll.push("\n");
        if !gut || alternates.as_deref() != e.geteilt.then_some(soll.as_encoded_bytes()) {
            return Err(PersonGrund::Klon);
        }
        let d = option("git-dir", &eigen);
        match git(&[d.as_os_str(), os("rev-parse"), os("HEAD")]) {
            Some((0, aus)) if aus.strip_suffix(b"\n") == Some(e.basis.as_bytes()) => Ok(()),
            _ => Err(PersonGrund::Bewegt),
        }
    }
}

/// A full hash of git: 40 or 64 hexadecimal digits in lower case.
fn ist_hash(t: &str) -> bool {
    matches!(t.len(), 40 | 64) && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Removes every entry of `ordner`, never the folder and never through a link.
fn ordner_leeren(ordner: &Path) {
    for e in fs::read_dir(ordner).into_iter().flatten().flatten() {
        let pfad = e.path();
        let _ = match e.file_type() {
            Ok(t) if t.is_dir() => fs::remove_dir_all(&pfad),
            _ => fs::remove_file(&pfad),
        };
    }
}

/// A refusal of `einrichtung-pruefen`: the reason, and for [`PersonGrund::Einrichtung`] what the helper said, as a finding for
/// the line `lauf.git_befund` ([`Fehler::mit_befund`]). The reason alone is the code of the answer; the finding is only for
/// the human, so a red run shows why.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Abweisung {
    pub(crate) grund: PersonGrund,
    pub(crate) befund: Option<String>,
}

impl Abweisung {
    /// The helper did not answer: it did not start, or its paths have no form for it. `ursache` is a fixed word and the error of
    /// the system without a path. Under Windows the gate runs in this process, so there is no start that can fail.
    #[cfg(unix)]
    pub(crate) fn ohne_antwort(ursache: &str) -> Self {
        Self {
            grund: PersonGrund::Einrichtung,
            befund: Some(ursache.to_owned()),
        }
    }

    /// The helper ended with `ende` (`rc=<code>` or `signal=<number>`) and `stderr`: the reason of its first line, and for no
    /// code of the gate the beginning of what it wrote.
    pub(crate) fn nach_ende(ende: &str, stderr: &[u8]) -> Self {
        let grund = tor_grund(stderr);
        let befund = (grund == PersonGrund::Einrichtung).then(|| {
            // more than the finding keeps would only be cut again
            let kopf = &stderr[..stderr.len().min(4 * crate::fehler::BEFUND_MAX)];
            format!("{ende}: {}", String::from_utf8_lossy(kopf))
        });
        Self { grund, befund }
    }
}

/// The reason for the code in the first line of the standard error of the export gate (`wb-export-tor: <code>: <text>`);
/// [`PersonGrund::Einrichtung`] for another line or none.
pub(crate) fn tor_grund(stderr: &[u8]) -> PersonGrund {
    let zeile = stderr.split(|b| *b == b'\n').next().unwrap_or_default();
    let code = zeile
        .strip_prefix(b"wb-export-tor: ")
        .and_then(|r| r.split(|b| *b == b':').next());
    match code {
        Some(b"et.hook_fehlt") => PersonGrund::TorHookFehlt,
        Some(b"et.hookordner_schreibbar") => PersonGrund::TorSchreibbar,
        Some(b"et.hook_ohne_endung") => PersonGrund::TorEndung,
        Some(b"et.hookpfad_falsch") => PersonGrund::TorHookpfad,
        _ => PersonGrund::Einrichtung,
    }
}

/// The trampoline in the role of `einrichtung-pruefen` for "Lauf starten" (`<hookordner> <repo> <konto>`), in the environment
/// that "Lauf starten" gave it: the answer of the export gate on its two streams, its exit code; 64 for another form. Under Windows
/// there is no trampoline: the gate runs in this process and clears the environment of its git calls itself.
#[cfg(unix)]
#[must_use]
pub fn einrichtung(args: &[String]) -> i32 {
    use std::io::Write;

    use exporttor::programm::Anschluss;
    let [h, r, k] = args else {
        return 64;
    };
    let aus = exporttor::hook::Gebaut.einrichtung_pruefen(
        Path::new(h),
        Path::new(r),
        OsStr::new(k),
        None,
    );
    let _ = std::io::stdout().write_all(aus.stdout.as_bytes());
    let _ = std::io::stderr().write_all(aus.stderr.as_bytes());
    i32::from(aus.rc)
}

/// The object folder of the person that the record of the agent in `arbeitsordner` names, for the program that deletes the enclosure
/// of a project under Windows and for a start there without the way of the git folder: both take the grant back there. `Ok(None)`
/// without a record and for a full copy.
///
/// # Errors
/// The record cannot be read or has another form.
pub(crate) fn objekte_des_agenten(
    zustand: &Path,
    arbeitsordner: &Path,
) -> Result<Option<PathBuf>, PersonGrund> {
    let datei = zustand
        .join(AGENTEN)
        .join(format!("{}.json", schluessel(arbeitsordner)));
    if matches!(fs::symlink_metadata(&datei), Err(e) if matches!(e.kind(), NotFound | NotADirectory))
    {
        return Ok(None);
    }
    let (agent, eintrag) =
        Agent::aus_eintrag(&datei, Grenzen::aus(|_| None)).ok_or(PersonGrund::Eintrag)?;
    if agent.ordner != arbeitsordner {
        return Err(PersonGrund::Eintrag);
    }
    Ok(eintrag.geteilt.then(|| agent.git.join("objects")))
}

#[cfg(all(test, unix))]
pub(crate) mod tests;

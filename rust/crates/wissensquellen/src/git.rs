//! The first adapter, the reading part: a local repository at one full commit (rule Q12, section 8). Reading only.
//!
//! Git is called as the other crates of the workspace call it for the host: the program `/usr/bin/git`, a cleared
//! environment, no system and no global configuration, no hooks, no filter, no helper for credentials, no lazy fetch, no
//! replace objects, and an explicit git folder; nothing of the own environment goes through. Only the plumbing commands
//! `merge-base`, `ls-tree`, `cat-file` and `rev-parse` run, and none of them writes. The files of the working copy are
//! never opened: the tree of the commit is the only source, and a link in it is never followed. There is no network in this
//! crate; a repository at a URL is read from the local copy that the holder keeps.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use uebergang::klassen::Klassen;

use crate::einstufen::{KopfFeld, Regeldateien};
use crate::form::{absolut_form, commit_form, pfad_gesperrt, zweig_form};
use crate::quellen::{Art, Quelle, Quellendatei};
use crate::untergrenze::Untergrenzen;
use crate::vault::{
    Datei, Gelesen, Grund, Stand, ausgelassen_grund, kopf_aus_bytes, lesen, quelle_pruefen,
};
use crate::verbindung::Probe;

/// The fixed program of every git call.
const GIT: &str = "/usr/bin/git";

/// The environment of every git call; nothing of the own environment goes through.
const UMGEBUNG: [(&str, &str); 9] = [
    ("PATH", "/usr/bin:/bin"),
    ("LC_ALL", "C"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_ALLOW_PROTOCOL", "none"),
    ("GIT_PROXY_COMMAND", ""),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_NO_LAZY_FETCH", "1"),
];

/// The settings on the command line of every git call.
const FESTE_WERTE: [&str; 9] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "protocol.ext.allow=never",
    "core.sshCommand=ssh",
    "core.gitProxy=",
    "credential.helper=",
    "core.askPass=",
    "gc.auto=0",
    "maintenance.auto=false",
];

/// The time of one git call.
pub const FRIST: Duration = Duration::from_secs(60);
/// The most bytes of the list of the tree of a commit.
pub const BAUM_MAX: usize = 64 * 1024 * 1024;
/// The most files of the tree of a commit.
pub const DATEIEN_MAX: usize = 500_000;
/// The largest note whose head is read; a larger one is unreadable and gets the highest class.
pub const KOPF_BLOB_MAX: u64 = 4 * 1024 * 1024;
/// The most bytes of the notes that one call of `cat-file` reads.
pub const BATCH_MAX: u64 = 64 * 1024 * 1024;
/// The largest file [`Vault::inhalt`] hands out: the upper bound of the limit per file that the admins can set (rule Q23), so that
/// every value of the admins takes effect.
pub const INHALT_MAX: u64 = crate::grenzen::DATEI_MAX_OBEN;

/// Why the repository is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitFehler {
    /// The location is no local repository (a URL, or a path that is no git folder).
    KeinOrt,
    /// The repository or the object cannot be read, or git does not start or does not end in time.
    NichtLesbar,
    /// The commit is not on the branch of the source.
    CommitNichtImZweig,
    /// The tree is larger than the limits.
    ZuGross,
    /// The file is not in the commit.
    NichtCommittet,
    /// The path is a link or no regular file; it is never read.
    Link,
    /// The path lies in a locked folder; whether it is in the commit is not said.
    Gesperrt,
    /// The file is in the commit, but the adapter did not read it: it has no data class.
    NichtGelesen,
}

/// How the reading of a vault ends without a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler {
    /// Nothing is read for a reason of the source.
    Vault(Grund),
    /// The repository is not read.
    Git(GitFehler),
}

/// One git call: the exit code (`None` for a signal) and the output up to `max_aus` bytes.
fn lauf(
    git_ordner: &Path,
    args: &[&str],
    eingabe: Vec<u8>,
    max_aus: usize,
) -> Result<(Option<i32>, Vec<u8>), GitFehler> {
    let mut ordner = std::ffi::OsString::from("--git-dir=");
    ordner.push(git_ordner);
    let mut befehl = Command::new(GIT);
    befehl
        .env_clear()
        .envs(UMGEBUNG)
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .arg("--no-replace-objects");
    for wert in FESTE_WERTE {
        befehl.arg("-c").arg(wert);
    }
    befehl.arg(ordner).args(args);
    let mut kind = befehl.spawn().map_err(|_| GitFehler::NichtLesbar)?;
    let stdin = kind.stdin.take();
    let Some(stdout) = kind.stdout.take() else {
        let _ = kind.kill();
        let _ = kind.wait();
        return Err(GitFehler::NichtLesbar);
    };
    let kind = Arc::new(Mutex::new(kind));
    let fertig = Arc::new(AtomicBool::new(false));
    let abgelaufen = Arc::new(AtomicBool::new(false));
    let wache = {
        let (kind, fertig, abgelaufen) = (kind.clone(), fertig.clone(), abgelaufen.clone());
        thread::spawn(move || {
            let ende = Instant::now() + FRIST;
            while Instant::now() < ende {
                if fertig.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
            abgelaufen.store(true, Ordering::Relaxed);
            if let Ok(mut k) = kind.lock() {
                let _ = k.kill();
            }
        })
    };
    let schreiber = thread::spawn(move || {
        if let Some(mut s) = stdin {
            let _ = s.write_all(&eingabe);
        }
    });
    let mut aus = Vec::new();
    let grenze = u64::try_from(max_aus).unwrap_or(u64::MAX).saturating_add(1);
    let gelesen = stdout.take(grenze).read_to_end(&mut aus);
    let zu_gross = aus.len() > max_aus;
    fertig.store(true, Ordering::Relaxed);
    let status = kind.lock().ok().and_then(|mut k| {
        if zu_gross || gelesen.is_err() {
            let _ = k.kill();
        }
        k.wait().ok()
    });
    let _ = schreiber.join();
    let _ = wache.join();
    if abgelaufen.load(Ordering::Relaxed) || gelesen.is_err() {
        return Err(GitFehler::NichtLesbar);
    }
    if zu_gross {
        return Err(GitFehler::ZuGross);
    }
    Ok((status.and_then(|s| s.code()), aus))
}

/// The git folder of a repository at an absolute path: `<repo>/.git` as a folder (never a link, never a file that names
/// another place), else the folder itself when it is a bare repository.
///
/// # Errors
///
/// [`GitFehler::KeinOrt`] for a path that is not absolute or no repository.
pub fn git_ordner(repo: &Path) -> Result<PathBuf, GitFehler> {
    let wahr = |p: &Path, f: fn(&std::fs::Metadata) -> bool| {
        std::fs::symlink_metadata(p).is_ok_and(|m| f(&m))
    };
    let ordner = |m: &std::fs::Metadata| m.is_dir();
    let datei = |m: &std::fs::Metadata| m.is_file();
    if !repo.is_absolute() {
        return Err(GitFehler::KeinOrt);
    }
    let innen = repo.join(".git");
    if wahr(&innen, ordner) {
        return Ok(innen);
    }
    if wahr(repo, ordner) && wahr(&repo.join("objects"), ordner) && wahr(&repo.join("HEAD"), datei)
    {
        return Ok(repo.to_path_buf());
    }
    Err(GitFehler::KeinOrt)
}

/// The local path of the repository of a source: only an absolute path is a local place.
fn lokaler_pfad(q: &Quelle) -> Result<PathBuf, GitFehler> {
    let repo = q.ort_feld("repo");
    if absolut_form(repo) {
        Ok(PathBuf::from(repo))
    } else {
        Err(GitFehler::KeinOrt)
    }
}

/// A file of the tree of the commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Eintrag {
    pub(crate) rel: String,
    oid: String,
    pub(crate) groesse: u64,
    pub(crate) link: bool,
}

/// The tree of a commit: every file, with link marks. A path that is no UTF-8 gets the name `""`, which the rule of the
/// adapter counts as locked.
fn baum_lesen(git_ordner: &Path, commit: &str) -> Result<Vec<Eintrag>, GitFehler> {
    let (code, aus) = lauf(
        git_ordner,
        &["ls-tree", "-r", "-l", "-z", "--full-tree", commit],
        Vec::new(),
        BAUM_MAX,
    )?;
    if code != Some(0) {
        return Err(GitFehler::NichtLesbar);
    }
    let mut liste = Vec::new();
    for teil in aus.split(|b| *b == 0).filter(|t| !t.is_empty()) {
        if liste.len() >= DATEIEN_MAX {
            return Err(GitFehler::ZuGross);
        }
        let Some(tab) = teil.iter().position(|b| *b == b'\t') else {
            return Err(GitFehler::NichtLesbar);
        };
        let kopf = std::str::from_utf8(&teil[..tab]).map_err(|_| GitFehler::NichtLesbar)?;
        let mut felder = kopf.split_whitespace();
        let (Some(modus), Some(art), Some(oid), Some(groesse)) =
            (felder.next(), felder.next(), felder.next(), felder.next())
        else {
            return Err(GitFehler::NichtLesbar);
        };
        let regulaer = art == "blob" && matches!(modus, "100644" | "100755");
        liste.push(Eintrag {
            rel: String::from_utf8(teil[tab + 1..].to_vec()).unwrap_or_default(),
            oid: oid.to_owned(),
            groesse: groesse.parse().unwrap_or(u64::MAX),
            link: !regulaer,
        });
    }
    Ok(liste)
}

/// Reads blobs through one `cat-file --batch`; the answer of a missing object is an error.
fn blobs_lesen(git_ordner: &Path, oids: &[&str], summe: u64) -> Result<Vec<Vec<u8>>, GitFehler> {
    let mut eingabe = Vec::new();
    for oid in oids {
        eingabe.extend_from_slice(oid.as_bytes());
        eingabe.push(b'\n');
    }
    let rahmen = oids.len().saturating_mul(160);
    let max = usize::try_from(summe)
        .unwrap_or(usize::MAX)
        .saturating_add(rahmen);
    let (code, aus) = lauf(git_ordner, &["cat-file", "--batch"], eingabe, max)?;
    if code != Some(0) {
        return Err(GitFehler::NichtLesbar);
    }
    let mut rest = aus.as_slice();
    let mut ergebnis = Vec::with_capacity(oids.len());
    for oid in oids {
        let Some(zeile_ende) = rest.iter().position(|b| *b == b'\n') else {
            return Err(GitFehler::NichtLesbar);
        };
        let zeile = std::str::from_utf8(&rest[..zeile_ende]).map_err(|_| GitFehler::NichtLesbar)?;
        let mut teile = zeile.split(' ');
        let (Some(o), Some("blob"), Some(groesse), None) =
            (teile.next(), teile.next(), teile.next(), teile.next())
        else {
            return Err(GitFehler::NichtLesbar);
        };
        let n: usize = groesse.parse().map_err(|_| GitFehler::NichtLesbar)?;
        let start = zeile_ende + 1;
        let Some(inhalt) = rest.get(start..start.saturating_add(n)) else {
            return Err(GitFehler::NichtLesbar);
        };
        if o != *oid {
            return Err(GitFehler::NichtLesbar);
        }
        ergebnis.push(inhalt.to_vec());
        rest = rest.get(start + n + 1..).unwrap_or_default();
    }
    Ok(ergebnis)
}

/// A vault at one full commit of the branch of its source.
#[derive(Clone, Debug)]
pub struct Vault {
    git_ordner: PathBuf,
    commit: String,
    eintraege: Vec<Eintrag>,
    /// The paths of the notes that [`vault_lesen`] graded; only these have a content for the caller.
    gelesen: BTreeSet<String>,
}

impl Vault {
    /// Opens the repository: the commit must be a full hash that lies on the branch (`refs/heads/<zweig>`, else the branch
    /// of the remote `origin` in the local copy).
    ///
    /// # Errors
    ///
    /// [`GitFehler`] for a place that is no local repository, a commit that is not on the branch, a tree beyond the limits
    /// or any fault of git.
    pub fn oeffnen(repo: &Path, zweig: &str, commit: &str) -> Result<Self, GitFehler> {
        if !commit_form(commit) || !zweig_form(zweig) {
            return Err(GitFehler::NichtLesbar);
        }
        let git_ordner = git_ordner(repo)?;
        let objekt = format!("{commit}^{{commit}}");
        let mut gefunden = false;
        for ref_name in [
            format!("refs/heads/{zweig}"),
            format!("refs/remotes/origin/{zweig}"),
        ] {
            let (code, _) = lauf(
                &git_ordner,
                &["merge-base", "--is-ancestor", &objekt, &ref_name],
                Vec::new(),
                1024,
            )?;
            match code {
                Some(0) => {
                    gefunden = true;
                    break;
                }
                Some(1 | 128) => {}
                _ => return Err(GitFehler::NichtLesbar),
            }
        }
        if !gefunden {
            return Err(GitFehler::CommitNichtImZweig);
        }
        let eintraege = baum_lesen(&git_ordner, commit)?;
        Ok(Self {
            git_ordner,
            commit: commit.to_owned(),
            eintraege,
            gelesen: BTreeSet::new(),
        })
    }

    /// The files of the commit with the heads of the notes that are read. A file that is left out by the rule of the
    /// adapter is not opened.
    ///
    /// # Errors
    ///
    /// [`GitFehler`] when git cannot read an object.
    pub fn stand(&self, q: &Quelle) -> Result<Stand, GitFehler> {
        let mut dateien: Vec<Datei> = self
            .eintraege
            .iter()
            .map(|e| Datei {
                rel: e.rel.clone(),
                link: e.link,
                committet: true,
                kopf: KopfFeld::Null,
            })
            .collect();
        let mut zu_lesen: Vec<usize> = Vec::new();
        for (i, d) in dateien.iter_mut().enumerate() {
            if ausgelassen_grund(q, d).is_some() {
                continue;
            }
            if self.eintraege[i].groesse > KOPF_BLOB_MAX {
                d.kopf = KopfFeld::Unlesbar;
            } else {
                zu_lesen.push(i);
            }
        }
        self.gruppen_lesen(&zu_lesen, |i, inhalt| {
            dateien[i].kopf = kopf_aus_bytes(inhalt);
        })?;
        Ok(Stand {
            commit: self.commit.clone(),
            dateien,
        })
    }

    /// The files of the tree of the commit, in the order of git.
    pub(crate) fn eintraege(&self) -> &[Eintrag] {
        &self.eintraege
    }

    /// Reads the files at the given places of [`Vault::eintraege`] in groups of at most [`BATCH_MAX`] bytes with one call of
    /// `cat-file` per group, and hands each one to `je` with its place. Nothing is kept: the bytes are dropped after `je`.
    ///
    /// # Errors
    ///
    /// [`GitFehler`] when git cannot read an object.
    pub(crate) fn gruppen_lesen(
        &self,
        zu_lesen: &[usize],
        mut je: impl FnMut(usize, &[u8]),
    ) -> Result<(), GitFehler> {
        let mut start = 0;
        while start < zu_lesen.len() {
            let mut ende = start;
            let mut summe = 0;
            while ende < zu_lesen.len()
                && (ende == start || summe + self.eintraege[zu_lesen[ende]].groesse <= BATCH_MAX)
            {
                summe += self.eintraege[zu_lesen[ende]].groesse;
                ende += 1;
            }
            let gruppe = &zu_lesen[start..ende];
            let oids: Vec<&str> = gruppe
                .iter()
                .map(|i| self.eintraege[*i].oid.as_str())
                .collect();
            let inhalte = blobs_lesen(&self.git_ordner, &oids, summe)?;
            for (i, inhalt) in gruppe.iter().zip(inhalte) {
                je(*i, &inhalt);
            }
            start = ende;
        }
        Ok(())
    }

    /// The bytes of a note that [`vault_lesen`] read and graded, at most [`INHALT_MAX`]. Any other path gives an error: a content
    /// without a data class never leaves the adapter.
    ///
    /// # Errors
    ///
    /// [`GitFehler::Gesperrt`] for a path in a locked folder, [`GitFehler::NichtCommittet`] for a path that is not in the commit,
    /// [`GitFehler::Link`] for a link or a file that is no regular file, [`GitFehler::NichtGelesen`] for a file that was left out,
    /// [`GitFehler::ZuGross`] for a file beyond the limit.
    pub fn inhalt(&self, rel: &str) -> Result<Vec<u8>, GitFehler> {
        if pfad_gesperrt(rel) {
            return Err(GitFehler::Gesperrt);
        }
        let e = self
            .eintraege
            .iter()
            .find(|e| e.rel == rel)
            .ok_or(GitFehler::NichtCommittet)?;
        if e.link {
            return Err(GitFehler::Link);
        }
        if !self.gelesen.contains(rel) {
            return Err(GitFehler::NichtGelesen);
        }
        if e.groesse > INHALT_MAX {
            return Err(GitFehler::ZuGross);
        }
        let mut blobs = blobs_lesen(&self.git_ordner, &[e.oid.as_str()], e.groesse)?;
        blobs.pop().ok_or(GitFehler::NichtLesbar)
    }
}

/// Reads the notes of a vault source at a full commit of its branch, from the local copy of the repository.
///
/// # Errors
///
/// [`Fehler::Vault`] for a source that is not read, [`Fehler::Git`] for a repository that is not read.
pub fn vault_lesen(
    klassen: &Klassen,
    quellen: &Quellendatei,
    regeln: &Regeldateien,
    quelle: &str,
    commit: &str,
    untergrenzen: &Untergrenzen,
) -> Result<(Gelesen, Vault), Fehler> {
    let q = quelle_pruefen(quellen, regeln, quelle, commit).map_err(Fehler::Vault)?;
    debug_assert_eq!(q.art, Art::MarkdownVault);
    let pfad = lokaler_pfad(q).map_err(Fehler::Git)?;
    let mut vault = Vault::oeffnen(&pfad, q.ort_feld("zweig"), commit).map_err(Fehler::Git)?;
    let stand = vault.stand(q).map_err(Fehler::Git)?;
    let gelesen =
        lesen(klassen, quellen, regeln, quelle, &stand, untergrenzen).map_err(Fehler::Vault)?;
    vault.gelesen = gelesen.dokumente.iter().map(|d| d.pfad.clone()).collect();
    Ok((gelesen, vault))
}

/// The probe of a local repository: reachable when the folder is there, readable when git reads it, never writable (this
/// adapter only reads). A source at a URL is probed by the holder, not here.
#[must_use]
pub fn probe(repo: &Path) -> Probe {
    let erreichbar = repo.is_dir();
    let lesbar = git_ordner(repo).is_ok_and(|g| {
        lauf(&g, &["rev-parse", "--git-dir"], Vec::new(), 4096).is_ok_and(|(c, _)| c == Some(0))
    });
    Probe {
        erreichbar,
        lesbar,
        schreibbar: false,
    }
}

/// The index of the sources of a file that this adapter can read: the vaults at a local path, by key.
#[must_use]
pub fn lokale_vaults(quellen: &Quellendatei) -> BTreeMap<String, PathBuf> {
    quellen
        .quellen
        .iter()
        .filter(|(_, q)| q.art == Art::MarkdownVault)
        .filter_map(|(s, q)| lokaler_pfad(q).ok().map(|p| (s.clone(), p)))
        .collect()
}

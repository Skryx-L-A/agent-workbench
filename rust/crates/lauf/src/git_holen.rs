//! The work of the agent comes to the person (contract 1, section "Eigener Git-Ordner des Agenten", points 12 and 14), only for a
//! start with the git part of step 6g ([`crate::git_ordner`]).
//!
//! The host never runs git with the git folder of the agent. A short enclosure writes a bundle into a folder of the host, which the
//! harness never sees ([`BUENDEL_SKRIPT`]). The host opens that file once, checks it at the descriptor and copies it
//! ([`kopieren`]); it fetches the copy into a quarantine, a new bare repository that borrows the objects of the person, and only
//! from there into `refs/agenten/<name>/zweige/` of the person ([`einholen`]). Nothing is pruned, and no `FETCH_HEAD` is written
//! at the person. Quarantine, copy and bundle go after a success and after a fault. A fault leaves the working folder as it is.
//!
//! The record of the agent says whether the work came over. It says no from right before the hand-over until the fetch is done, so
//! after a hard end the next start fetches first; the service can do it with `holen --buendel <path>` ([`holen`]).
//!
//! After the harness and at every later start the host looks for inner repositories by the names of the files alone
//! ([`innere_repos`]) and for gitlinks in the fetched branches ([`gitlinks_geholt`]); the gitlinks in the index of the agent come
//! from the short enclosure. Afterwards a find is a warning, at a start it ends the start.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use crate::fehler::{BuendelGrund, Fehler, PersonGrund};
use crate::git_ordner::{
    self, AGENTEN, Agent, Arbeit, PROTOKOLLE_HOST, git, git_befehl, option, os, platz,
};
use crate::git_person;
use crate::konfig_form::Ausfuhrtor;
use platz::mit_frist;

/// The largest bundle (contract 1, open point 69: provisional).
pub const BUENDEL_MAX: u64 = 1 << 30;

/// The time for the clone, for each fetch, for each short enclosure and for one search (contract 1, open point 69: provisional).
pub const FRIST: Duration = Duration::from_secs(120);

/// How many finds one search names at most.
pub(crate) const FUNDE_MAX: usize = 20;

/// The folder for the bundle below the folder of the agent in the state folder.
const AUSGABE: &str = "ausgabe";

/// The prefix of the names of the quarantines beside it.
const QUARANTAENE: &str = "q-";

/// The name of [`PRUEF_SKRIPT`] in its argv.
pub(crate) const PRUEFEN: &str = "lauf-pruefen";

/// The name of [`BUENDEL_SKRIPT`] in its argv.
pub(crate) const BUENDEL: &str = "lauf-buendel";

/// The shell of the short enclosure.
const SHELL: &str = "/usr/bin/sh";

/// The line before a gitlink of the index on standard error of the short enclosure.
pub(crate) const GITLINK: &str = "lauf-gitlink ";

/// The exit code of [`BUENDEL_SKRIPT`] without new commits.
pub(crate) const LEER: i32 = 42;

/// The exit code of [`PRUEF_SKRIPT`] for a gitlink in the index.
pub(crate) const GITLINK_DA: i32 = 44;

/// In the short enclosure: the gitlinks of the index on standard error, then the bundle `$2` of the branches of the repository `$1`
/// without the history of the commit `$3` (all of it when `$3` is empty). 42 without a new commit, 41 for a fault.
const BUENDEL_SKRIPT: &str = "cd \"$1\" || exit 41
b=$2
if [ -n \"$3\" ]; then set -- --branches --not \"$3\"; else set -- --branches; fi
/usr/bin/git ls-files -s | sed -n 's/^160000 [0-9a-f]* [0-3]\t/lauf-gitlink /p' | head -n 20 >&2
n=$(/usr/bin/git rev-list --count \"$@\") || exit 41
[ \"$n\" != 0 ] || exit 42
/usr/bin/git bundle create -q \"$b\" \"$@\" || exit 41";

/// In the short enclosure from the second start on: no gitlink in the index of the repository `$1` (else 44, the paths on standard
/// error), and every object its refs and its index need is there (else 43).
const PRUEF_SKRIPT: &str = "cd \"$1\" || exit 43
i=$(/usr/bin/git ls-files -s) || exit 43
g=$(printf '%s\\n' \"$i\" | sed -n 's/^160000 [0-9a-f]* [0-3]\t/lauf-gitlink /p' | head -n 20)
[ -z \"$g\" ] || { printf '%s\\n' \"$g\" >&2; exit 44; }
/usr/bin/git fsck --connectivity-only --no-dangling --no-progress >&2 || exit 43";

/// The line after a session without new commits.
const HINWEIS_LEER: &str = "lauf.git_hinweis: keine neuen Commits des Agenten\n";

/// The limits of the host and the switch for a hard end. Only the variables of the own environment of the program set them, only
/// with `WB_TESTUMGEBUNG=1`, and they only lower a limit; nothing of them reaches the enclosure, and nothing of it reaches them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grenzen {
    /// The largest bundle in bytes.
    pub buendel: u64,
    /// The time of each call.
    pub frist: Duration,
    /// The program ends itself with SIGKILL between the bundle and the fetch.
    pub hartes_ende: bool,
}

impl Grenzen {
    /// The limits with the variables that `lesen` gives.
    pub fn aus(lesen: impl Fn(&str) -> Option<String>) -> Grenzen {
        let test = lesen("WB_TESTUMGEBUNG").as_deref() == Some("1");
        let zahl = |name: &str| {
            lesen(name)
                .filter(|_| test)
                .and_then(|t| t.parse::<u64>().ok())
        };
        Grenzen {
            buendel: zahl("WB_TEST_BUENDEL_MAX").map_or(BUENDEL_MAX, |n| n.min(BUENDEL_MAX)),
            frist: zahl("WB_TEST_GIT_FRIST_MS")
                .map_or(FRIST, |n| Duration::from_millis(n).min(FRIST)),
            hartes_ende: zahl("WB_TEST_HARTES_ENDE") == Some(1),
        }
    }

    /// The limits with the environment of this process.
    #[must_use]
    pub fn eigene() -> Grenzen {
        Grenzen::aus(|n| std::env::var(n).ok())
    }
}

/// How a call with a time limit ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ende {
    /// With the exit code 0, or stopped by the reader that had enough.
    Gut,
    /// With another code, by a signal, or it did not start.
    Schlecht,
    /// The time was up: the call and its children are ended.
    Frist,
}

/// The end of a short enclosure: the exit code and the end of standard error; `None` when it did not start or ran out of time.
pub type KurzEnde = Option<(Option<i32>, Vec<u8>)>;

/// One run in the short enclosure: the folder for the bundle to bind, the argv and the time. The exit code and the end of standard
/// error; `None` when it did not start or ran out of time.
pub type Einschluss<'a> = dyn FnMut(Option<&Path>, Vec<String>, Duration) -> KurzEnde + 'a;

/// The start of the line with which the starter refuses (`einschluss::starter`, the code `lauf.einschluss_fehlt`).
pub(crate) const STARTER_ABBRUCH: &[u8] = b"lauf.einschluss_fehlt:";

impl Arbeit {
    /// Right before the hand-over, with the enclosure ready. From the second start on: the index of the agent has no gitlink and his
    /// repository is whole, and work an earlier session left is fetched. Then the record says that the work of this session is
    /// still to fetch. The lines for standard error: a fault of the fetch does not end the start, the work stays where it is.
    ///
    /// # Errors
    /// `lauf.git_inneres_repo`, `lauf.git_agent_kaputt`, `lauf.einschluss_fehlt`, or the record cannot be written (each 69).
    pub fn vor_harness(&mut self, laufen: &mut Einschluss) -> Result<String, Fehler> {
        let mut text = String::new();
        if !self.neu {
            let argv = self.argv(PRUEF_SKRIPT, PRUEFEN, []);
            match laufen(None, argv, self.agent.grenzen.frist) {
                Some((Some(0), _)) => {}
                Some((Some(GITLINK_DA), fehler)) => {
                    return Err(Fehler::GitInneresRepo(gitlinks_lesen(&fehler)));
                }
                Some((_, fehler)) if fehler.starts_with(STARTER_ABBRUCH) => {
                    return Err(Fehler::EinschlussFehlt);
                }
                _ => return Err(Fehler::GitAgentKaputt),
            }
            if !self.eintrag.geholt {
                match self.sichern(laufen, &mut Vec::new()) {
                    Ok(_) => {}
                    Err(grund) => text = self.nicht_geholt(grund).zeile(),
                }
            }
        }
        self.vermerken(false).map_err(|grund| Fehler::GitPerson {
            grund,
            repo: self.agent.git.clone(),
            hookordner: self.hookordner.clone(),
        })?;
        Ok(text)
    }

    /// After the harness, when none of its processes lives any more: fetches the work and looks for inner repositories. The lines
    /// for standard error. `abgelehnt`: the harness ended with the code the starter refuses with; then the short enclosure is
    /// refused as well, and a second line would say nothing new.
    pub fn nach_harness(&mut self, laufen: &mut Einschluss, abgelehnt: bool) -> String {
        let mut funde = Vec::new();
        let mut text = match self.sichern(laufen, &mut funde) {
            Ok(neu) => {
                // a fault here costs one more fetch at the next start
                let _ = self.vermerken(true);
                if neu {
                    String::new()
                } else {
                    HINWEIS_LEER.to_owned()
                }
            }
            Err(BuendelGrund::Einschluss) if abgelehnt => String::new(),
            Err(grund) => self.nicht_geholt(grund).zeile(),
        };
        funde.extend(self.agent.innen_suchen());
        // the index and a branch may name the same gitlink
        funde.sort();
        funde.dedup();
        if !funde.is_empty() {
            text.push_str(&Fehler::GitInneresRepo(funde).zeile());
        }
        text
    }

    fn nicht_geholt(&self, grund: BuendelGrund) -> Fehler {
        Fehler::GitBuendel {
            grund,
            pfad: self.agent.ordner.clone(),
        }
    }

    /// `sh -c <skript> <name> <working folder> <weiter...>`. Windows has no such shell in the enclosure: there
    /// [`crate::git_kurz::fahren`] reads the name and what follows and runs the git calls of the script one by one.
    fn argv<const N: usize>(&self, skript: &str, name: &str, weiter: [String; N]) -> Vec<String> {
        let mut argv = [SHELL, "-c", skript, name].map(str::to_owned).to_vec();
        argv.push(self.agent.ordner.to_string_lossy().into_owned());
        argv.extend(weiter);
        argv
    }

    /// Bundle, check, quarantine and fetch; `Ok(false)` without new commits. The gitlinks of the index go to `funde`.
    fn sichern(
        &self,
        laufen: &mut Einschluss,
        funde: &mut Vec<String>,
    ) -> Result<bool, BuendelGrund> {
        let ablage = self.datei.with_extension("");
        let ausgabe = ausgabe_neu(&ablage, self.container.as_deref()).ok_or(BuendelGrund::Pfad)?;
        let buendel = ausgabe.join(format!("{}.bundle", self.agent.name));
        // a full copy may start from a commit that is gone at the person: then the bundle carries the whole history
        let basis = if self.agent.hat_stand(&self.eintrag.basis) {
            self.eintrag.basis.clone()
        } else {
            String::new()
        };
        let argv = self.argv(
            BUENDEL_SKRIPT,
            BUENDEL,
            [buendel.to_string_lossy().into_owned(), basis],
        );
        let ende = laufen(Some(&ausgabe), argv, self.agent.grenzen.frist);
        if let Some((_, fehler)) = &ende {
            funde.extend(gitlinks_lesen(fehler));
        }
        let ergebnis = match ende {
            Some((Some(0), _)) => {
                if self.agent.grenzen.hartes_ende {
                    platz::hartes_ende();
                }
                einholen(&self.agent, &ablage).map(|()| true)
            }
            Some((Some(LEER), _)) => Ok(false),
            _ => Err(BuendelGrund::Einschluss),
        };
        aufraeumen(&ablage, true);
        ergebnis
    }
}

/// The paths after [`GITLINK`] on standard error of the short enclosure.
fn gitlinks_lesen(fehler: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(fehler)
        .lines()
        .filter_map(|z| z.strip_prefix(GITLINK).map(str::to_owned))
        .take(FUNDE_MAX)
        .collect()
}

/// Empties the folder `ablage` of the agent (made when it is missing) and makes the folder for the bundle anew.
fn ausgabe_neu(ablage: &Path, container: Option<&str>) -> Option<PathBuf> {
    if !ablage.exists() {
        platz::ordner_neu(ablage).ok()?;
    }
    if !platz::eigener_ordner(ablage) {
        return None;
    }
    aufraeumen(ablage, true);
    let ausgabe = ablage.join(AUSGABE);
    platz::ausgabe_anlegen(&ausgabe, container).ok()?;
    Some(ausgabe)
}

/// Removes the quarantines in `ablage`, and with `alles` the folder for the bundle. Never through a link.
fn aufraeumen(ablage: &Path, alles: bool) {
    for e in fs::read_dir(ablage).into_iter().flatten().flatten() {
        let name = e.file_name();
        let quarantaene = name.as_encoded_bytes().starts_with(QUARANTAENE.as_bytes());
        if !(quarantaene || alles && name == AUSGABE) {
            continue;
        }
        let pfad = e.path();
        // the agent could write into the folder for the bundle: what he made unremovable goes aside
        if !platz::baum_loeschen(&pfad)
            && !quarantaene
            && let Some(neu) = quarantaene_name(ablage)
        {
            let _ = fs::rename(&pfad, neu);
        }
    }
}

/// A new name for a quarantine in `ablage`.
fn quarantaene_name(ablage: &Path) -> Option<PathBuf> {
    Some(ablage.join(format!("{QUARANTAENE}{}", platz::zufall()?)))
}

/// The bundle in the folder for it comes to the person (contract 1, point 12, steps 3 to 5). The caller holds the lock and cleans up.
fn einholen(agent: &Agent, ablage: &Path) -> Result<(), BuendelGrund> {
    let q = quarantaene_name(ablage).ok_or(BuendelGrund::Quarantaene)?;
    let ergebnis = ueber_quarantaene(agent, ablage, &q);
    platz::schreibschutz_weg(&q.join("repo").join("objects").join("pack"));
    ergebnis
}

/// The steps of [`einholen`] with the new quarantine `q`.
fn ueber_quarantaene(agent: &Agent, ablage: &Path, q: &Path) -> Result<(), BuendelGrund> {
    let ausgabe = ablage.join(AUSGABE);
    if !platz::ausgabe_gut(&ausgabe) {
        return Err(BuendelGrund::Pfad);
    }
    let fehlt = |_| BuendelGrund::Quarantaene;
    platz::ordner_neu(q).map_err(fehlt)?;
    let kopie = q.join("kopie.bundle");
    kopieren(
        &ausgabe.join(format!("{}.bundle", agent.name)),
        &kopie,
        agent.grenzen.buendel,
    )?;
    // the person may have added alternates of his own during the session: the quarantine would read them too
    git_person::objekte_pruefen(&agent.git).map_err(|_| BuendelGrund::Quarantaene)?;
    let repo = q.join("repo");
    let form = match agent.git(&["rev-parse", "--show-object-format"]) {
        Some((0, aus)) => String::from_utf8_lossy(&aus).trim_end().to_owned(),
        _ => return Err(BuendelGrund::Quarantaene),
    };
    let form = OsString::from(format!("--object-format={form}"));
    let (repo_git, kopie_git) = (platz::fuer_git(&repo), platz::fuer_git(&kopie));
    // the new folder as `--git-dir`, like every other call: git searches for no repository
    let neu = option("git-dir", &repo);
    let init = [
        neu.as_os_str(),
        os("init"),
        os("--quiet"),
        os("--bare"),
        os("--template="),
        &form,
    ];
    if !matches!(git(&init), Some((0, _))) {
        return Err(BuendelGrund::Quarantaene);
    }
    let mut zeile = platz::fuer_git(&agent.git.join("objects"));
    zeile.push("\n");
    let info = repo.join("objects").join("info");
    fs::create_dir_all(&info).map_err(fehlt)?;
    platz::datei_neu(&info.join("alternates"), zeile.as_encoded_bytes()).map_err(fehlt)?;
    let fetch = |ziel: &Path, weiter: &[&OsStr], schlecht: BuendelGrund| {
        let d = option("git-dir", ziel);
        let mut args = vec![d.as_os_str()];
        args.extend(
            [
                "-c",
                "fetch.fsckObjects=true",
                "-c",
                "transfer.fsckObjects=true",
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-prune",
                "--no-write-fetch-head",
                "--no-recurse-submodules",
            ]
            .map(os),
        );
        args.extend(weiter);
        let mut c = git_befehl(&args);
        c.env("GIT_ALLOW_PROTOCOL", PROTOKOLLE_HOST);
        match mit_frist(c, agent.grenzen.frist, |_| false) {
            Ende::Gut => Ok(()),
            Ende::Schlecht => Err(schlecht),
            Ende::Frist => Err(BuendelGrund::Frist),
        }
    };
    fetch(
        &repo,
        &[&kopie_git, os("+refs/heads/*:refs/heads/*")],
        BuendelGrund::Quarantaene,
    )?;
    let ziel = OsString::from(format!("+refs/heads/*:{}*", agent.zweige()));
    fetch(
        &agent.git,
        &[os("--atomic"), &repo_git, &ziel],
        BuendelGrund::Holen,
    )
}

/// Copies the bundle: opened once and never through a link, a plain file with one name and at most `max` bytes. What is checked at
/// the descriptor is what is copied.
fn kopieren(quelle: &Path, ziel: &Path, max: u64) -> Result<(), BuendelGrund> {
    let datei = platz::buendel_oeffnen(quelle)?;
    let m = datei.metadata().map_err(|_| BuendelGrund::Art)?;
    if m.len() > max {
        return Err(BuendelGrund::Groesse);
    }
    let mut neu = platz::datei_anlegen(ziel).map_err(|_| BuendelGrund::Quarantaene)?;
    match std::io::copy(&mut datei.take(max + 1), &mut neu) {
        Ok(n) if n <= max => Ok(()),
        Ok(_) => Err(BuendelGrund::Groesse),
        Err(_) => Err(BuendelGrund::Quarantaene),
    }
}

impl Agent {
    /// The prefix of the refs of the agent at the person.
    fn zweige(&self) -> String {
        format!("refs/agenten/{}/zweige/", self.name)
    }

    /// The commit `stand` is at the person.
    fn hat_stand(&self, stand: &str) -> bool {
        let stand = format!("{stand}^{{commit}}");
        matches!(self.git(&["cat-file", "-e", &stand]), Some((0, _)))
    }

    /// The inner repositories in the working folder and the gitlinks in the fetched branches, at most [`FUNDE_MAX`] of each.
    pub(crate) fn innen_suchen(&self) -> Vec<String> {
        let bis = Instant::now() + self.grenzen.frist;
        let mut funde: Vec<String> = innere_repos(&self.ordner, bis)
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        funde.extend(self.gitlinks_geholt(bis));
        funde
    }

    /// The paths with mode 160000 in the fetched branches. A branch that cannot be listed until `bis` counts with its own name: the
    /// agent made its trees (fail closed).
    fn gitlinks_geholt(&self, bis: Instant) -> Vec<String> {
        let rest = || bis.saturating_duration_since(Instant::now());
        let d = option("git-dir", &self.git);
        let zweige = self.zweige();
        let mut liste = Vec::new();
        let refs = git_befehl(&[
            &d,
            os("for-each-ref"),
            os("--format=%(objectname) %(refname)"),
            os(&zweige),
        ]);
        let ende = mit_frist(refs, rest(), |stueck| {
            liste.extend_from_slice(stueck);
            false
        });
        if ende != Ende::Gut {
            return vec![zweige];
        }
        let mut funde = Vec::new();
        let mut gesehen = std::collections::BTreeSet::new();
        for zeile in String::from_utf8_lossy(&liste).lines() {
            let Some((stand, name)) = zeile.split_once(' ') else {
                continue;
            };
            if funde.len() >= FUNDE_MAX || !gesehen.insert(stand.to_owned()) {
                continue;
            }
            let baum = git_befehl(&[
                &d,
                os("ls-tree"),
                os("-r"),
                os("-z"),
                os("--full-tree"),
                os(stand),
            ]);
            let mut offen = Vec::new();
            let ende = mit_frist(baum, rest(), |stueck| {
                offen.extend_from_slice(stueck);
                while let Some(i) = offen.iter().position(|b| *b == 0) {
                    let eintrag: Vec<u8> = offen.drain(..=i).collect();
                    let pfad = eintrag[..i].splitn(2, |b| *b == b'\t').nth(1);
                    if eintrag.starts_with(b"160000 ")
                        && let Some(p) = pfad
                    {
                        funde.push(String::from_utf8_lossy(p).into_owned());
                    }
                }
                funde.len() >= FUNDE_MAX
            });
            if ende != Ende::Gut {
                funde.push(name.to_owned());
            }
        }
        funde
    }
}

/// Every entry of the working folder `ordner` whose name git takes for `.git` ([`ist_git_name`]), of any kind, without following a
/// link; only `<ordner>/.git` itself, byte for byte, is the repository of the agent. A folder that cannot be read, and the folder
/// the search has reached at `bis`, count as a find (fail closed).
fn innere_repos(ordner: &Path, bis: Instant) -> Vec<PathBuf> {
    let mut funde = Vec::new();
    let mut offen = vec![ordner.to_path_buf()];
    while let Some(o) = offen.pop() {
        if funde.len() >= FUNDE_MAX {
            break;
        }
        if Instant::now() >= bis {
            funde.push(o);
            break;
        }
        let liste = match fs::read_dir(&o) {
            Ok(l) => l,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                funde.push(o);
                continue;
            }
        };
        for e in liste {
            let Ok(e) = e else {
                funde.push(o.clone());
                break;
            };
            let name = e.file_name();
            if o == ordner && name == ".git" {
                continue;
            }
            if ist_git_name(name.as_encoded_bytes()) {
                funde.push(e.path());
            } else if e.file_type().map_or(true, |t| t.is_dir()) {
                offen.push(e.path());
            }
        }
    }
    funde.sort();
    funde.truncate(FUNDE_MAX);
    funde
}

/// Whether git takes `name` for `.git` on some system: without upper and lower case, without the characters HFS+ ignores, and in the
/// forms of NTFS (the short name `git~1`, dots and spaces at the end, a stream after `:`, a part after `\`).
fn ist_git_name(name: &[u8]) -> bool {
    let ohne: String = String::from_utf8_lossy(name)
        .chars()
        .filter(|c| {
            !matches!(u32::from(*c), 0x200c..=0x200f | 0x202a..=0x202e | 0x206a..=0x206f | 0xfeff)
        })
        .collect();
    ohne.split('\\').any(|teil| {
        let teil = teil.split(':').next().unwrap_or_default();
        let teil = teil.trim_end_matches(['.', ' ']);
        teil.eq_ignore_ascii_case(".git") || teil.eq_ignore_ascii_case("git~1")
    })
}

/// The bundle that the call `holen --buendel <path>` names; `None` for every other call (then it is a start).
#[must_use]
pub fn holen_aufruf(args: &[OsString]) -> Option<&Path> {
    match args {
        [h, o, pfad] if h == "holen" && o == "--buendel" => Some(Path::new(pfad)),
        _ => None,
    }
}

/// The call `holen --buendel <pfad>` with the configuration of this build: fetches a bundle that a session left when it ended hard.
/// The lines for standard error on success.
///
/// # Errors
/// The faults of the configuration, the codes of the repository of the person and `lauf.git_buendel` with its reason.
pub fn holen(pfad: &Path) -> Result<String, Fehler> {
    let konfig = platz::konfig()?;
    holen_mit(
        &konfig.zustand,
        &konfig.programme.kind,
        konfig.ausfuhrtor.as_ref(),
        pfad,
        Grenzen::eigene(),
    )
}

/// [`holen`] for the state folder `zustand`. The path is exactly `<zustand>/agenten/<key>/ausgabe/<name>.bundle` of an agent with a
/// record, else the reason is `pfad`. Repository, name and base come from the record, and the repository of the person is checked
/// as at a start. `kind` is the trampoline of the product, by which Windows finds the product folder.
fn holen_mit(
    zustand: &Path,
    kind: &Path,
    tor: Option<&Ausfuhrtor>,
    pfad: &Path,
    grenzen: Grenzen,
) -> Result<String, Fehler> {
    let fremd = || Fehler::GitBuendel {
        grund: BuendelGrund::Pfad,
        pfad: pfad.to_path_buf(),
    };
    let agenten = zustand.join(AGENTEN);
    let teile: Vec<&OsStr> = pfad
        .strip_prefix(&agenten)
        .map_err(|_| fremd())?
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n),
            _ => None,
        })
        .collect();
    let &[schluessel, ausgabe, name] = teile.as_slice() else {
        return Err(fremd());
    };
    let gleich = agenten.join(schluessel).join(ausgabe).join(name);
    let (Some(tor), Some(schluessel)) = (tor, schluessel.to_str()) else {
        return Err(fremd());
    };
    let datei = agenten.join(format!("{schluessel}.json"));
    if gleich.as_os_str() != pfad.as_os_str() || ausgabe != AUSGABE || !datei.is_file() {
        return Err(fremd());
    }
    let konto = platz::konto(tor).ok_or(Fehler::HookpfadFehlt)?;
    let hookordner = platz::hookordner_pruefen(&tor.hookordner, &konto)?;
    let person = |repo: &Path, grund: PersonGrund| Fehler::GitPerson {
        grund,
        repo: repo.to_path_buf(),
        hookordner: hookordner.clone(),
    };
    let sperre = git_ordner::sperre_nehmen(&agenten, schluessel).map_err(|g| person(pfad, g))?;
    let (agent, eintrag) = Agent::aus_eintrag(&datei, grenzen)
        .filter(|(a, _)| {
            git_ordner::schluessel(&a.ordner) == schluessel
                && name.to_str() == Some(format!("{}.bundle", a.name).as_str())
        })
        .ok_or_else(fremd)?;
    platz::vorbereiten(zustand, kind).map_err(|g| person(&agent.git, g))?;
    git_person::pruefen(&agent.git, &hookordner).map_err(|g| person(&agent.git, g))?;
    git_person::objekte_pruefen(&agent.git).map_err(|g| person(&agent.git, g))?;
    let mut arbeit = Arbeit {
        agent,
        eintrag,
        datei,
        hookordner: hookordner.clone(),
        neu: false,
        container: None,
    };
    let ablage = agenten.join(schluessel);
    aufraeumen(&ablage, false);
    let ergebnis = einholen(&arbeit.agent, &ablage);
    aufraeumen(&ablage, true);
    ergebnis.map_err(|g| arbeit.nicht_geholt(g))?;
    let _ = arbeit.vermerken(true);
    drop(sperre);
    let funde = arbeit.agent.innen_suchen();
    Ok(if funde.is_empty() {
        String::new()
    } else {
        Fehler::GitInneresRepo(funde).zeile()
    })
}

#[cfg(all(test, unix))]
mod tests;

//! The step `einrichtung-umstellen` of a human (contract section 13.7): with the consent `--hookpfad-setzen` it writes into the
//! `config` of the repository of the human the hook path of the gate and the consent to `refs/agenten/<name>/`, and takes the
//! right to write that file and the git folder from group and others. Nothing else in the repository changes.
//!
//! Order (fail closed): the call ([`crate::aufruf`]), a trusted git, `hook.json`, the rights of the hook folder, the git that
//! `hook.json` names, the hook folder that the installation names, the git folder of the repository, the locks ([`Befund`]).
//! Without the consent the step writes nothing and names what is missing. Every git call is built by
//! [`crate::hook::git_befehl`], the one place of the fixed environment, and carries [`WERTE`].

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::aufruf::UmstellenAufruf;
use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::hook::{
    Ebenen, GRUND_OHNE_HOOKPFAD, HookDatei, Ort, ausfuehren, config_urteil, fuer_andere_schreibbar,
    git_befehl, git_waehlen, hookleer_pruefen, ordner_pruefen, os, rechte, vertrautes_git,
    wer_im_hook, zeile,
};
use crate::mensch::{Wegwerf, kurz};
use crate::programm::{DATEI_GRENZE, datei_lesen};
use crate::repopruefung::{self, Wessen};

/// The own configuration of "Lauf starten", owned by root: the installation names the hook folder there, and the step only reads
/// it.
const LAUF_JSON: &str = "/etc/werkbank/lauf.json";

/// The settings of every git call of the step, besides the fixed ones of the hook: no credential program, no question program
/// and no check of signatures (it starts `gpg.program`).
const WERTE: [&str; 3] = [
    "credential.helper=",
    "core.askPass=",
    "log.showSignature=false",
];

/// The key of the hook path.
const HOOKPFAD: &str = "core.hooksPath";

/// The key of the consent that the host writes below `refs/agenten/<name>/`, and its two values: with the anchor
/// `refs/agenten/<name>/basis`, or without it (the agent then gets a full copy of the branch only).
const AGENTENREFS: &str = "werkbank.agentenrefs";
const ERLAUBT: &str = "erlaubt";
const OHNE_ANKER: &str = "ohne-anker";

/// Runs the step with the content of [`LAUF_JSON`].
pub(crate) fn umstellen(aufruf: &UmstellenAufruf) -> Ausgang {
    let lauf = datei_lesen(Path::new(LAUF_JSON), DATEI_GRENZE);
    ablauf(aufruf, lauf.as_deref()).unwrap_or_else(kurz)
}

/// Test build only: runs the step with `lauf` as the content of `/etc/werkbank/lauf.json`, `None` when it cannot be read. The
/// unit tests and the feature `pruefbau` (the visible cases) compile it; the delivered library does not hold it, because it
/// would pass the check against the installation with any text.
#[cfg(any(test, feature = "pruefbau"))]
#[must_use]
pub fn umstellen_mit(aufruf: &UmstellenAufruf, lauf: Option<&[u8]>) -> Ausgang {
    ablauf(aufruf, lauf).unwrap_or_else(kurz)
}

/// The steps of 13.7 in their order.
fn ablauf(a: &UmstellenAufruf, lauf: Option<&[u8]>) -> Result<Ausgang, Code> {
    vertrautes_git().ok_or(Code::Intern)?;
    hookleer_pruefen()?;
    let ordner = fs::canonicalize(&a.hookordner).map_err(|_| Code::HookFehlt)?;
    let datei = HookDatei::lesen(&ordner)?;
    let wer = wer_im_hook(&datei.konto, &a.repo);
    let ordner = ordner_pruefen(&ordner, &wer)?;
    git_waehlen(&datei, &wer)?;
    if let Some(befund) = installation_pruefen(lauf, &ordner) {
        return Ok(gesperrt(&Sperre {
            befund,
            pfad: PathBuf::from(LAUF_JSON),
        }));
    }
    let repo = fs::canonicalize(&a.repo).map_err(|_| Code::UmstellungLage)?;
    let gemeinsam = gemeinsam_finden(&repo).ok_or(Code::UmstellungLage)?;
    let config = gemeinsam.join("config");
    let uid = {
        let wegwerf = Wegwerf::anlegen().ok_or(Code::Intern)?;
        rechte(&wegwerf.0).map(|(uid, _)| uid)
    };
    let namen = match sperren(&repo, &gemeinsam, uid)? {
        Ok(namen) => namen,
        Err(s) => return Ok(gesperrt(&s)),
    };
    let mut lage = Lage::lesen(&gemeinsam, &namen, &ordner).ok_or(Code::UmstellungLage)?;
    let mut zeilen = String::new();
    let code = if a.hookpfad_setzen {
        if lage.agentenrefs == Wert::Anders {
            return Ok(gesperrt(&Sperre {
                befund: Befund::Agentenrefs,
                pfad: config,
            }));
        }
        lage.einrichten(&config, &ordner, a.ohne_anker, &mut zeilen)
            .err()
    } else {
        lage.fehlendes(&config, &repo, &ordner, &mut zeilen);
        None
    };
    Ok(antwort(&gemeinsam, &repo, &lage, code, zeilen))
}

// ---------------------------------------------------------------------------------------------------------------------------
// git

/// Runs git at `ort` with the fixed environment and [`WERTE`]; stdout when it ends with 0.
fn git(ort: Ort<'_>, args: &[&OsStr]) -> Option<Vec<u8>> {
    let mut a: Vec<&OsStr> = Vec::new();
    for w in WERTE {
        a.extend([os("-c"), os(w)]);
    }
    a.extend(args);
    ausfuehren(git_befehl(ort, Ebenen::Fest, None, &a)?, None)
}

/// `git config --file <datei> <args>` with an absolute path; includes are not followed with a named file. It runs in `/`, outside
/// every repository: neither the repository of `datei` nor a broken `.git` file in the folder of the caller enters the call.
fn konfig(datei: &Path, args: &[&OsStr]) -> Option<Vec<u8>> {
    let mut a: Vec<&OsStr> = vec![os("config"), os("--file"), datei.as_os_str()];
    a.extend(args);
    git(Ort::Ausserhalb(Path::new("/")), &a)
}

/// The last value of `schluessel` in the file `datei`, the one that git takes.
fn letzter(datei: &Path, schluessel: &str) -> Option<String> {
    zeile(&konfig(datei, &[os("--get"), os(schluessel)])?)
}

// ---------------------------------------------------------------------------------------------------------------------------
// The installation

/// Whether `ausfuhrtor.hookordner` of the file `lauf` names `ordner` after following links; the starter takes the hook folder
/// from there. `None` when it does.
fn installation_pruefen(lauf: Option<&[u8]>, ordner: &Path) -> Option<Befund> {
    let wert = lauf.and_then(|roh| crate::json::lesen(roh).ok());
    let Some(h) = wert
        .as_ref()
        .and_then(|w| w.get("ausfuhrtor")?.get("hookordner"))
        .and_then(Value::as_str)
    else {
        return Some(Befund::InstallationFehlt);
    };
    let gleich = fs::canonicalize(h).is_ok_and(|p| p == ordner);
    (!gleich).then_some(Befund::InstallationAnders)
}

// ---------------------------------------------------------------------------------------------------------------------------
// The repository and its locks

fn da(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// The common git folder of `repo`, read without git: `.git` itself when it is a folder without `commondir`, or the place that
/// the file `.git` of a linked work tree and the `commondir` behind it name.
fn gemeinsam_finden(repo: &Path) -> Option<PathBuf> {
    let punkt = repo.join(".git");
    let art = fs::symlink_metadata(&punkt).ok()?.file_type();
    if art.is_dir() {
        return (!da(&punkt.join("commondir"))).then_some(punkt);
    }
    if !art.is_file() {
        return None;
    }
    let eigen = repo.join(verweis(&punkt, "gitdir: ")?);
    let gemeinsam = eigen.join(verweis(&eigen.join("commondir"), "")?);
    fs::canonicalize(gemeinsam).ok()
}

/// The path in a file of one line after `vor`.
fn verweis(datei: &Path, vor: &str) -> Option<String> {
    zeile(&fs::read(datei).ok()?)?
        .strip_prefix(vor)
        .map(str::to_owned)
}

/// Why the installation, the configuration or the content of the repository locks the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Befund {
    /// The installation names no hook folder.
    InstallationFehlt,
    /// The installation names another hook folder.
    InstallationAnders,
    /// No regular file, or a link.
    Art,
    /// The caller does not own the file.
    Besitzer,
    /// git or the step cannot read it.
    Unlesbar,
    /// `include.*` or `includeIf.*`.
    Include,
    /// `core.hooksPath` in a `config.worktree`.
    HookpfadWorktree,
    /// `core.sharedRepository`: the person wants the rights of the group.
    Geteilt,
    /// The repository takes objects from another one.
    Alternates,
    /// A submodule.
    Untermodul,
    /// `werkbank.agentenrefs` with another value.
    Agentenrefs,
}

impl Befund {
    /// The code of the answer: a shared repository has its own.
    fn code(self) -> Code {
        if self == Self::Geteilt {
            Code::UmstellungGeteilt
        } else {
            Code::UmstellungGesperrt
        }
    }

    /// The word of the answer.
    fn wort(self) -> &'static str {
        match self {
            Self::InstallationFehlt => "installation_fehlt",
            Self::InstallationAnders => "installation_anders",
            Self::Art => "art",
            Self::Besitzer => "besitzer",
            Self::Unlesbar => "unlesbar",
            Self::Include => "include",
            Self::HookpfadWorktree => "hookpfad_worktree",
            Self::Geteilt => "geteilt",
            Self::Alternates => "alternates",
            Self::Untermodul => "untermodul",
            Self::Agentenrefs => "agentenrefs",
        }
    }

    /// The fixed hint for the human (ASCII).
    fn hinweis(self) -> &'static str {
        match self {
            Self::InstallationFehlt => {
                "nennt keinen Hookordner; Schritt der Installation (root): ausfuhrtor.hookordner eintragen"
            }
            Self::InstallationAnders => {
                "ausfuhrtor.hookordner nennt einen anderen Ordner als --hookordner"
            }
            Self::Art => "keine gewoehnliche Datei; durch eine Datei ersetzen",
            Self::Besitzer => {
                "gehoert nicht dem Aufrufer; der Besitzer des Repos muss den Befehl selbst ausfuehren"
            }
            Self::Unlesbar => "nicht lesbar",
            Self::Include => {
                "include.* oder includeIf.* ist nicht erlaubt; Werte in die Datei uebernehmen"
            }
            Self::HookpfadWorktree => {
                "core.hooksPath ist hier nicht erlaubt; er gehoert in die gemeinsame config"
            }
            Self::Geteilt => {
                "core.sharedRepository ist gesetzt; das Repo gibt einer Gruppe Schreibrechte, das Tor verlangt ein Repo ohne sie"
            }
            Self::Alternates => {
                "leiht sich Objekte aus einem anderen Repo (etwa git clone --reference); das wird nicht unterstuetzt"
            }
            Self::Untermodul => "Untermodule werden nicht unterstuetzt",
            Self::Agentenrefs => {
                "werkbank.agentenrefs hat einen anderen Wert als erlaubt oder ohne-anker"
            }
        }
    }
}

/// A finding and the file that carries it.
#[derive(Debug, PartialEq, Eq)]
struct Sperre {
    befund: Befund,
    pfad: PathBuf,
}

/// The answer of a locked repository (rc 69, for a shared one 1).
fn gesperrt(s: &Sperre) -> Ausgang {
    let code = s.befund.code();
    Ausgang {
        rc: code.rc(),
        stdout: format!(
            "{{\"entscheidung\":\"abgelehnt\",\"code\":\"{}\",\"befund\":\"{}\",\"pfad\":{}}}\n",
            code.text(),
            s.befund.wort(),
            json_text(&s.pfad.to_string_lossy())
        ),
        stderr: format!(
            "wb-export-tor: {}: {}\nwb-export-tor: {}\n",
            s.pfad.display(),
            s.befund.hinweis(),
            code.text()
        ),
    }
}

/// The names of the keys of one configuration file in lower case, when it is a regular file without an include.
fn config_namen(datei: &Path) -> Result<Vec<String>, Befund> {
    if !fs::symlink_metadata(datei).is_ok_and(|m| m.file_type().is_file()) {
        return Err(Befund::Art);
    }
    let roh =
        konfig(datei, &[os("--name-only"), os("--list"), os("-z")]).ok_or(Befund::Unlesbar)?;
    let namen: Vec<String> = roh
        .split(|b| *b == 0)
        .map(|n| String::from_utf8_lossy(n).to_lowercase())
        .collect();
    if namen
        .iter()
        .any(|n| n.starts_with("include.") || n.starts_with("includeif."))
    {
        return Err(Befund::Include);
    }
    Ok(namen)
}

/// The locks in their order: the common `config` (its owner `uid` calls the step: git writes the file anew, and it would
/// belong to another account then), every `config.worktree`, the objects of another repository, and last a submodule, the only check with git in the repository.
/// The names of the keys of the common `config` when nothing locks.
fn sperren(
    repo: &Path,
    gemeinsam: &Path,
    uid: Option<u32>,
) -> Result<Result<Vec<String>, Sperre>, Code> {
    let namen = match konfig_pruefen(gemeinsam, uid) {
        Ok(namen) => namen,
        Err(s) => return Ok(Err(s)),
    };
    if let Some(s) = alternates(gemeinsam) {
        return Ok(Err(s));
    }
    Ok(match untermodul(repo)? {
        Some(pfad) => Err(Sperre {
            befund: Befund::Untermodul,
            pfad,
        }),
        None => Ok(namen),
    })
}

/// The common `config`, then every `config.worktree` of the common folder and of each folder below `worktrees/`, whether git
/// reads it today or not: an include there could bring a hook path as well.
fn konfig_pruefen(gemeinsam: &Path, uid: Option<u32>) -> Result<Vec<String>, Sperre> {
    let sperre = |befund: Befund, pfad: &Path| Sperre {
        befund,
        pfad: pfad.to_path_buf(),
    };
    let config = gemeinsam.join("config");
    let namen = config_namen(&config).map_err(|b| sperre(b, &config))?;
    if uid.is_none() || rechte(&config).map(|(besitzer, _)| besitzer) != uid {
        return Err(sperre(Befund::Besitzer, &config));
    }
    let geteilt = |namen: &[String]| namen.iter().any(|n| n == "core.sharedrepository");
    if geteilt(&namen) {
        return Err(sperre(Befund::Geteilt, &config));
    }
    let mut weitere = vec![gemeinsam.join("config.worktree")];
    let alle = gemeinsam.join("worktrees");
    if da(&alle) {
        for e in fs::read_dir(&alle).map_err(|_| sperre(Befund::Unlesbar, &alle))? {
            let e = e.map_err(|_| sperre(Befund::Unlesbar, &alle))?;
            weitere.push(e.path().join("config.worktree"));
        }
    }
    weitere.sort();
    for datei in weitere.iter().filter(|d| da(d)) {
        let namen = config_namen(datei).map_err(|b| sperre(b, datei))?;
        if namen.iter().any(|n| n == "core.hookspath") {
            return Err(sperre(Befund::HookpfadWorktree, datei));
        }
        if geteilt(&namen) {
            return Err(sperre(Befund::Geteilt, datei));
        }
    }
    Ok(namen)
}

/// `objects/info/alternates` or `objects/info/http-alternates` with content: the clone of the agent would follow the chain to
/// folders that the enclosure does not bind. An empty file is no finding.
fn alternates(gemeinsam: &Path) -> Option<Sperre> {
    ["alternates", "http-alternates"].iter().find_map(|n| {
        let pfad = gemeinsam.join("objects").join("info").join(n);
        if !da(&pfad) {
            return None;
        }
        let befund = match fs::read(&pfad) {
            Ok(inhalt) if inhalt.is_empty() => return None,
            Ok(_) => Befund::Alternates,
            Err(_) => Befund::Unlesbar,
        };
        Some(Sperre { befund, pfad })
    })
}

/// A submodule of the work tree `repo`: the file `.gitmodules`, or the path of the first entry with mode 160000 in the index;
/// `et.umstellung_lage` when git cannot read the index.
fn untermodul(repo: &Path) -> Result<Option<PathBuf>, Code> {
    let datei = repo.join(".gitmodules");
    if da(&datei) {
        return Ok(Some(datei));
    }
    let ort = Ort::Repo {
        ordner: Some(repo),
        wessen: Wessen::Person,
    };
    let index = git(ort, &[os("ls-files"), os("--stage"), os("-z")]).ok_or(Code::UmstellungLage)?;
    let eintrag = index.split(|c| *c == 0).find(|e| e.starts_with(b"160000 "));
    Ok(eintrag.map(|e| {
        let pfad = e.splitn(2, |c| *c == b'\t').nth(1).unwrap_or_default();
        repo.join(String::from_utf8_lossy(pfad).as_ref())
    }))
}

// ---------------------------------------------------------------------------------------------------------------------------
// The three settings

/// One key of the `config`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wert {
    /// No value.
    Fehlt,
    /// The wanted value was there.
    Schon,
    /// The step wrote it.
    Gesetzt,
    /// The step wrote it in place of the other wanted value.
    Ersetzt,
    /// Another value; the step never overwrites it.
    Anders,
}

impl Wert {
    fn wort(self) -> &'static str {
        match self {
            Self::Fehlt => "nicht_gesetzt",
            Self::Schon => "schon_gesetzt",
            Self::Gesetzt => "gesetzt",
            Self::Ersetzt => "ersetzt",
            Self::Anders => "anders",
        }
    }
}

/// The right of group and others to write the git folder or its `config`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Schreibrecht {
    /// They have none.
    Keines,
    /// They have it.
    Offen,
    /// The step took it away.
    Entfernt,
}

impl Schreibrecht {
    fn wort(self) -> &'static str {
        match self {
            Self::Keines => "keines",
            Self::Offen => "offen",
            Self::Entfernt => "entfernt",
        }
    }
}

/// The state of the three settings.
#[derive(Debug, PartialEq, Eq)]
struct Lage {
    hookpfad: Wert,
    agentenrefs: Wert,
    /// Which of the two values `agentenrefs` has.
    anker: Option<&'static str>,
    schreibrecht: Schreibrecht,
    /// Where group or others could write when the step read the state: the git folder, its `config`.
    offen: Vec<PathBuf>,
}

impl Lage {
    /// The state of the git folder `gemeinsam`, whose `config` has the keys `namen`. The hook path and the rights are judged by
    /// the rules of the start check (contract 13.4).
    fn lesen(gemeinsam: &Path, namen: &[String], ordner: &Path) -> Option<Self> {
        let config = gemeinsam.join("config");
        let eintraege = repopruefung::eintraege(&config, Ort::Ausserhalb(Path::new("/"))).ok()?;
        let hookpfad = match config_urteil(&eintraege, ordner) {
            Ok(()) => Wert::Schon,
            Err(GRUND_OHNE_HOOKPFAD) => Wert::Fehlt,
            Err(_) => Wert::Anders,
        };
        let refs = letzter(&config, AGENTENREFS);
        let anker = [ERLAUBT, OHNE_ANKER]
            .into_iter()
            .find(|w| refs.as_deref() == Some(*w));
        let agentenrefs = if anker.is_some() {
            Wert::Schon
        } else if namen.iter().any(|n| n == AGENTENREFS) {
            Wert::Anders
        } else {
            Wert::Fehlt
        };
        let mut offen = Vec::new();
        for pfad in [gemeinsam, config.as_path()] {
            let (_, modus) = rechte(pfad)?;
            if fuer_andere_schreibbar(modus, false) {
                offen.push(pfad.to_path_buf());
            }
        }
        Some(Self {
            hookpfad,
            agentenrefs,
            anker,
            schreibrecht: if offen.is_empty() {
                Schreibrecht::Keines
            } else {
                Schreibrecht::Offen
            },
            offen,
        })
    }

    /// With the consent: takes the right to write away, then sets the missing keys. An own hook path refuses before the first
    /// change; after a failed write the state names what is done, and a second call completes it. Of the two values of the
    /// consent only an explicit `ohne_anker` replaces the other one, and every case with the other one is named.
    fn einrichten(
        &mut self,
        config: &Path,
        ordner: &Path,
        ohne_anker: bool,
        zeilen: &mut String,
    ) -> Result<(), Code> {
        if self.hookpfad == Wert::Anders {
            return Err(Code::HookpfadFalsch);
        }
        if self.schreibrecht == Schreibrecht::Offen {
            for pfad in &self.offen {
                schreibrecht_entfernen(pfad).ok_or(Code::UmstellungGescheitert)?;
                let _ = writeln!(
                    zeilen,
                    "wb-export-tor: Schreibrecht fuer Gruppe und andere entfernt: {}",
                    pfad.display()
                );
            }
            self.schreibrecht = Schreibrecht::Entfernt;
        }
        let setzen = |schluessel: &str, inhalt: &OsStr| {
            konfig(config, &[os("--replace-all"), os(schluessel), inhalt])
                .ok_or(Code::UmstellungGescheitert)
        };
        if self.hookpfad == Wert::Fehlt {
            setzen(HOOKPFAD, ordner.as_os_str())?;
            self.hookpfad = Wert::Gesetzt;
        }
        let soll = if ohne_anker { OHNE_ANKER } else { ERLAUBT };
        match self.anker {
            None => {
                setzen(AGENTENREFS, os(soll))?;
                self.agentenrefs = Wert::Gesetzt;
                self.anker = Some(soll);
            }
            Some(ERLAUBT) if ohne_anker => {
                setzen(AGENTENREFS, os(soll))?;
                self.agentenrefs = Wert::Ersetzt;
                self.anker = Some(soll);
                let _ = writeln!(
                    zeilen,
                    "wb-export-tor: {}: werkbank.agentenrefs von erlaubt auf ohne-anker geaendert",
                    config.display()
                );
            }
            Some(OHNE_ANKER) if !ohne_anker => {
                let _ = writeln!(
                    zeilen,
                    "wb-export-tor: {}: werkbank.agentenrefs bleibt ohne-anker",
                    config.display()
                );
            }
            Some(_) => {}
        }
        Ok(())
    }

    /// Without the consent: one line for everything that is missing, and the call that sets it.
    fn fehlendes(&self, config: &Path, repo: &Path, ordner: &Path, zeilen: &mut String) {
        let mut offen: Vec<(&Path, &str)> = Vec::new();
        match self.hookpfad {
            Wert::Fehlt => offen.push((config, "core.hooksPath fehlt")),
            Wert::Anders => offen.push((
                config,
                "core.hooksPath nennt nicht in jedem Eintrag den Hookordner als absoluten Pfad",
            )),
            Wert::Schon | Wert::Gesetzt | Wert::Ersetzt => {}
        }
        match self.agentenrefs {
            Wert::Fehlt => offen.push((config, "werkbank.agentenrefs fehlt")),
            Wert::Anders => offen.push((config, Befund::Agentenrefs.hinweis())),
            Wert::Schon | Wert::Gesetzt | Wert::Ersetzt => {}
        }
        for pfad in &self.offen {
            offen.push((pfad.as_path(), "Gruppe oder andere duerfen schreiben"));
        }
        for (pfad, was) in &offen {
            let _ = writeln!(zeilen, "wb-export-tor: {}: {was}", pfad.display());
        }
        if !offen.is_empty() {
            let _ = writeln!(
                zeilen,
                "wb-export-tor: Schritt: wb-export-tor einrichtung-umstellen --hookordner {} --repo {} --hookpfad-setzen",
                ordner.display(),
                repo.display()
            );
        }
    }
}

/// Takes the right to write from group and others at `datei`; every other bit stays. One function with the platform choice
/// inside: cargo-mutants reads the source as text and does not evaluate `cfg`.
fn schreibrecht_entfernen(datei: &Path) -> Option<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modus = fs::metadata(datei).ok()?.permissions().mode();
        fs::set_permissions(datei, fs::Permissions::from_mode(modus & 0o7755)).ok()
    }
    #[cfg(not(unix))]
    {
        let _ = datei;
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------------------
// The answer

/// A JSON string.
fn json_text(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "null".to_owned())
}

/// The full line of the answer with the state of the three settings.
fn antwort(
    gemeinsam: &Path,
    repo: &Path,
    l: &Lage,
    code: Option<Code>,
    mut fehler: String,
) -> Ausgang {
    let (entscheidung, code_text, rc) = match code {
        Some(c) => {
            let _ = writeln!(fehler, "wb-export-tor: {}", c.text());
            ("abgelehnt", json_text(c.text()), c.rc())
        }
        None => ("erlaubt", "null".to_owned(), 0),
    };
    Ausgang {
        rc,
        stdout: format!(
            "{{\"entscheidung\":\"{entscheidung}\",\"code\":{code_text},\"git\":{},\"worktree\":{},\"hookpfad\":\"{}\",\"agentenrefs\":\"{}\",\"wert\":{},\"schreibrecht\":\"{}\"}}\n",
            json_text(&gemeinsam.to_string_lossy()),
            json_text(&repo.to_string_lossy()),
            l.hookpfad.wort(),
            l.agentenrefs.wort(),
            l.anker.map_or_else(|| "null".to_owned(), json_text),
            l.schreibrecht.wort()
        ),
        stderr: fehler,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    /// Runs git in `ordner` and needs success.
    fn g(ordner: &Path, args: &[&str]) -> Vec<u8> {
        let a: Vec<&OsStr> = args.iter().map(|s| os(s)).collect();
        crate::hook::git(Some(ordner), &a, Wessen::Hook).unwrap_or_else(|| panic!("git {args:?}"))
    }

    /// A throwaway folder, resolved, with the repository `repo` with one commit and the hook folder `hooks`.
    fn probe() -> (Wegwerf, PathBuf) {
        let w = Wegwerf::anlegen().expect("throwaway folder");
        let wurzel = fs::canonicalize(&w.0).expect("path");
        g(&wurzel, &["init", "-q", "-b", "main", "repo"]);
        let repo = wurzel.join("repo");
        for (k, v) in [
            ("user.name", "Mensch Beispiel"),
            ("user.email", concat!("mensch", "@", "example.invalid")),
            ("maintenance.auto", "false"),
        ] {
            g(&repo, &["config", k, v]);
        }
        fs::write(repo.join("a.txt"), "eins\n").expect("file");
        g(&repo, &["add", "a.txt"]);
        g(&repo, &["commit", "-q", "-m", "Basis"]);
        fs::create_dir(wurzel.join("hooks")).expect("folder");
        modus_setzen(&repo.join(".git"), 0o755);
        modus_setzen(&repo.join(".git/config"), 0o644);
        (w, wurzel)
    }

    fn modus_setzen(p: &Path, m: u32) {
        fs::set_permissions(p, fs::Permissions::from_mode(m)).expect("mode");
    }

    fn modus(p: &Path) -> u32 {
        rechte(p).expect("file").1 & 0o7777
    }

    fn uid(p: &Path) -> Option<u32> {
        rechte(p).map(|(uid, _)| uid)
    }

    /// Only the hook folder itself passes, also over a link; without file, valid JSON or the key as a text it is missing.
    #[test]
    fn hookordner_der_installation() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let ordner = wurzel.join("hooks");
        let link = wurzel.join("link");
        symlink(&ordner, &link).expect("link");
        let fehlt = Some(Befund::InstallationFehlt);
        let anders = Some(Befund::InstallationAnders);
        assert_eq!(installation_pruefen(None, &ordner), fehlt);
        let mit = |p: &Path| format!("{{\"ausfuhrtor\":{{\"hookordner\":\"{}\"}}}}", p.display());
        for (text, soll) in [
            (mit(&ordner), None),
            (mit(&link), None),
            (mit(&wurzel), anders),
            (mit(&wurzel.join("fehlt")), anders),
            ("{}".to_owned(), fehlt),
            ("{\"ausfuhrtor\":{}}".to_owned(), fehlt),
            ("{\"ausfuhrtor\":{\"hookordner\":1}}".to_owned(), fehlt),
            ("{".to_owned(), fehlt),
        ] {
            assert_eq!(
                installation_pruefen(Some(text.as_bytes()), &ordner),
                soll,
                "{text}"
            );
        }
    }

    #[test]
    fn gemeinsamer_ordner_ohne_git() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let repo = wurzel.join("repo");
        let punkt = repo.join(".git");
        assert_eq!(gemeinsam_finden(&repo), Some(punkt.clone()));
        g(&repo, &["worktree", "add", "-q", "../zweig", "-b", "zweig"]);
        let zweig = wurzel.join("zweig");
        assert_eq!(gemeinsam_finden(&zweig), Some(punkt.clone()));
        assert_eq!(gemeinsam_finden(&wurzel), None);
        fs::write(zweig.join(".git"), "anders\n").expect("file");
        assert_eq!(gemeinsam_finden(&zweig), None);
        fs::write(punkt.join("commondir"), "..\n").expect("file");
        assert_eq!(gemeinsam_finden(&repo), None);
        fs::remove_file(punkt.join("commondir")).expect("removed");
        let verweis = wurzel.join("verweis");
        fs::create_dir(&verweis).expect("folder");
        symlink(&punkt, verweis.join(".git")).expect("link");
        assert_eq!(gemeinsam_finden(&verweis), None);
    }

    /// Each lock of the common `config` and of both kinds of `config.worktree`, with the path of the file.
    #[test]
    fn jede_sperre_der_konfiguration() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let gemeinsam = wurzel.join("repo/.git");
        let config = gemeinsam.join("config");
        let alt = fs::read_to_string(&config).expect("config");
        let ich = uid(&config);
        let nein = |befund: Befund, pfad: &Path| {
            Err(Sperre {
                befund,
                pfad: pfad.to_path_buf(),
            })
        };
        let pruefen = |uid: Option<u32>| konfig_pruefen(&gemeinsam, uid).map(|_| ());
        assert_eq!(pruefen(ich), Ok(()));
        assert!(
            konfig_pruefen(&gemeinsam, ich)
                .expect("names")
                .contains(&"core.bare".to_owned())
        );
        assert_eq!(pruefen(None), nein(Befund::Besitzer, &config));
        assert_eq!(pruefen(ich.map(|u| u + 1)), nein(Befund::Besitzer, &config));
        fs::create_dir_all(gemeinsam.join("worktrees/a")).expect("folder");
        fs::create_dir_all(gemeinsam.join("worktrees/b")).expect("folder");
        for (ort, vorher) in [
            ("config", alt.as_str()),
            ("config.worktree", ""),
            ("worktrees/b/config.worktree", ""),
        ] {
            let datei = gemeinsam.join(ort);
            for (text, befund) in [
                ("[include]\n\tpath = x\n", Befund::Include),
                ("[includeIf \"gitdir:/\"]\n\tpath = x\n", Befund::Include),
                ("[kaputt\n", Befund::Unlesbar),
            ] {
                fs::write(&datei, format!("{vorher}{text}")).expect("file");
                assert_eq!(pruefen(ich), nein(befund, &datei), "{ort}: {text}");
            }
            fs::write(&datei, format!("{vorher}[core]\n\thooksPath = /x\n")).expect("file");
            let soll = if ort == "config" {
                Ok(())
            } else {
                nein(Befund::HookpfadWorktree, &datei)
            };
            assert_eq!(pruefen(ich), soll, "{ort}");
            for wert in ["group", "false"] {
                let text = format!("{vorher}[core]\n\tsharedRepository = {wert}\n");
                fs::write(&datei, text).expect("file");
                assert_eq!(pruefen(ich), nein(Befund::Geteilt, &datei), "{ort}: {wert}");
            }
            let anderswo = wurzel.join("anderswo");
            fs::write(&anderswo, vorher).expect("file");
            fs::remove_file(&datei).expect("removed");
            symlink(&anderswo, &datei).expect("link");
            assert_eq!(pruefen(ich), nein(Befund::Art, &datei), "{ort}: link");
            fs::remove_file(&datei).expect("removed");
            if ort == "config" {
                assert_eq!(pruefen(ich), nein(Befund::Art, &datei));
                fs::write(&datei, vorher).expect("file");
            }
            assert_eq!(pruefen(ich), Ok(()), "{ort}");
        }
        // Other keys there are no finding (`git sparse-checkout` writes such a file).
        for ort in ["config.worktree", "worktrees/b/config.worktree"] {
            let datei = gemeinsam.join(ort);
            fs::write(&datei, "[core]\n\tsparseCheckout = true\n").expect("file");
            assert_eq!(pruefen(ich), Ok(()), "{ort}: harmless");
            fs::remove_file(&datei).expect("removed");
        }
        let alle = gemeinsam.join("worktrees");
        fs::remove_dir_all(&alle).expect("removed");
        assert_eq!(pruefen(ich), Ok(()));
        fs::write(&alle, "").expect("file");
        assert_eq!(pruefen(ich), nein(Befund::Unlesbar, &alle));
    }

    /// Both files: missing and empty pass, any content locks, and what cannot be read locks too.
    #[test]
    fn objekte_eines_anderen_repos() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let gemeinsam = wurzel.join("repo/.git");
        assert_eq!(alternates(&gemeinsam), None);
        for n in ["alternates", "http-alternates"] {
            let pfad = gemeinsam.join("objects/info").join(n);
            let nein = |befund: Befund| {
                Some(Sperre {
                    befund,
                    pfad: pfad.clone(),
                })
            };
            fs::write(&pfad, "").expect("file");
            assert_eq!(alternates(&gemeinsam), None, "{n}: empty");
            fs::write(&pfad, "/x\n").expect("file");
            assert_eq!(alternates(&gemeinsam), nein(Befund::Alternates), "{n}");
            fs::remove_file(&pfad).expect("removed");
            symlink("fehlt", &pfad).expect("link");
            assert_eq!(alternates(&gemeinsam), nein(Befund::Unlesbar), "{n}: link");
            fs::remove_file(&pfad).expect("removed");
        }
    }

    #[test]
    fn untermodul_in_jeder_form() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let repo = wurzel.join("repo");
        assert_eq!(untermodul(&repo), Ok(None));
        assert_eq!(untermodul(&wurzel.join("hooks")), Err(Code::UmstellungLage));
        // git itself would pass over the empty folder and read the index of `repo` above it.
        let innen = repo.join("innen");
        fs::create_dir_all(innen.join(".git")).expect("folder");
        assert_eq!(untermodul(&innen), Err(Code::UmstellungLage));
        let kopf = String::from_utf8(g(&repo, &["rev-parse", "HEAD"])).expect("hash");
        let eintrag = format!("160000,{},unter/modul", kopf.trim());
        g(&repo, &["update-index", "--add", "--cacheinfo", &eintrag]);
        assert_eq!(untermodul(&repo), Ok(Some(repo.join("unter/modul"))));
        fs::write(repo.join(".gitmodules"), "").expect("file");
        assert_eq!(untermodul(&repo), Ok(Some(repo.join(".gitmodules"))));
    }

    /// The state of the keys in every form: missing, right, another value, no value, several. Every hook path must be the right
    /// absolute one; of the consent the last value counts.
    #[test]
    fn lage_jedes_schluessels() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let repo = wurzel.join("repo");
        let ordner = wurzel.join("hooks");
        let gemeinsam = repo.join(".git");
        let config = gemeinsam.join("config");
        let lage = |text: &str| {
            fs::write(&config, text).expect("config");
            let namen = config_namen(&config).expect("names");
            let l = Lage::lesen(&gemeinsam, &namen, &ordner).expect("state");
            assert_eq!(l.offen.is_empty(), l.schreibrecht == Schreibrecht::Keines);
            (l.hookpfad, l.agentenrefs, l.schreibrecht)
        };
        let keines = Schreibrecht::Keines;
        assert_eq!(lage(""), (Wert::Fehlt, Wert::Fehlt, keines));
        let voll = ordner.display();
        for (text, soll) in [
            (format!("hooksPath = {voll}"), Wert::Schon),
            (format!("hookspath = {voll}"), Wert::Schon),
            (
                format!("hooksPath = {voll}\n\thooksPath = {voll}"),
                Wert::Schon,
            ),
            ("hookspath = ../hooks".to_owned(), Wert::Anders),
            (format!("hooksPath = /\n\thooksPath = {voll}"), Wert::Anders),
            (format!("hooksPath = {voll}\n\thooksPath = /"), Wert::Anders),
            ("hooksPath = /fehlt/ganz".to_owned(), Wert::Anders),
            ("hooksPath".to_owned(), Wert::Anders),
        ] {
            let ist = lage(&format!("[core]\n\t{text}\n"));
            assert_eq!(ist, (soll, Wert::Fehlt, keines), "{text}");
        }
        for (text, soll) in [
            ("agentenrefs = erlaubt", Wert::Schon),
            ("agentenRefs = erlaubt", Wert::Schon),
            ("agentenrefs = ohne-anker", Wert::Schon),
            ("agentenrefs = ohne-Anker", Wert::Anders),
            ("agentenrefs = Erlaubt", Wert::Anders),
            ("agentenrefs = verboten", Wert::Anders),
            ("agentenrefs", Wert::Anders),
            ("agentenrefs = erlaubt\n\tagentenrefs = nein", Wert::Anders),
        ] {
            let ist = lage(&format!("[werkbank]\n\t{text}\n"));
            assert_eq!(ist, (Wert::Fehlt, soll, keines), "{text}");
        }
        for (m, soll) in [
            (0o664, Schreibrecht::Offen),
            (0o646, Schreibrecht::Offen),
            (0o600, Schreibrecht::Keines),
        ] {
            modus_setzen(&config, m);
            assert_eq!(lage("").2, soll, "{m:o}");
        }
        for (m, soll) in [
            (0o775, Schreibrecht::Offen),
            (0o757, Schreibrecht::Offen),
            (0o700, Schreibrecht::Keines),
        ] {
            modus_setzen(&gemeinsam, m);
            assert_eq!(lage("").2, soll, "folder {m:o}");
        }
    }

    /// The two values of the consent: only the explicit `ohne_anker` replaces `erlaubt`, also over several old values.
    #[test]
    fn anker_nur_ausdruecklich_ersetzt() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let repo = wurzel.join("repo");
        let ordner = wurzel.join("hooks");
        let config = repo.join(".git/config");
        let geaendert = format!(
            "wb-export-tor: {}: werkbank.agentenrefs von erlaubt auf ohne-anker geaendert\n",
            config.display()
        );
        let bleibt = format!(
            "wb-export-tor: {}: werkbank.agentenrefs bleibt ohne-anker\n",
            config.display()
        );
        for (vorher, ohne_anker, wert, anker, text) in [
            ("", false, Wert::Gesetzt, ERLAUBT, ""),
            ("", true, Wert::Gesetzt, OHNE_ANKER, ""),
            ("erlaubt", false, Wert::Schon, ERLAUBT, ""),
            (
                "erlaubt",
                true,
                Wert::Ersetzt,
                OHNE_ANKER,
                geaendert.as_str(),
            ),
            (
                "x\n\tagentenrefs = erlaubt",
                true,
                Wert::Ersetzt,
                OHNE_ANKER,
                geaendert.as_str(),
            ),
            ("ohne-anker", true, Wert::Schon, OHNE_ANKER, ""),
            (
                "ohne-anker",
                false,
                Wert::Schon,
                OHNE_ANKER,
                bleibt.as_str(),
            ),
        ] {
            let inhalt = if vorher.is_empty() {
                String::new()
            } else {
                format!("[werkbank]\n\tagentenrefs = {vorher}\n")
            };
            fs::write(&config, inhalt).expect("config");
            let namen = config_namen(&config).expect("names");
            let mut l = Lage::lesen(&repo.join(".git"), &namen, &ordner).expect("state");
            let mut zeilen = String::new();
            l.einrichten(&config, &ordner, ohne_anker, &mut zeilen)
                .expect("written");
            let fall = format!("{vorher:?} {ohne_anker}");
            assert_eq!((l.agentenrefs, l.anker), (wert, Some(anker)), "{fall}");
            assert_eq!(zeilen, text, "{fall}");
            assert_eq!(
                letzter(&config, AGENTENREFS).as_deref(),
                Some(anker),
                "{fall}"
            );
        }
    }

    /// The hook folder of `wurzel` with `hook.json` for the account `konto`; the content of `lauf.json` that names it.
    fn hookordner(wurzel: &Path, konto: u32) -> String {
        let ordner = wurzel.join("hooks");
        modus_setzen(&ordner, 0o755);
        for (name, inhalt) in [
            ("pre-push", "#!/bin/sh\n".to_owned()),
            ("pre-commit", "#!/bin/sh\n".to_owned()),
            (
                "hook.json",
                format!(
                    "{{\"fassung\":1,\"konto\":\"{konto}\",\"optionen\":\"/o\",\"pflichten\":\"/p\"}}"
                ),
            ),
        ] {
            fs::write(ordner.join(name), inhalt).expect("hook folder");
            modus_setzen(&ordner.join(name), 0o755);
        }
        format!(
            "{{\"ausfuhrtor\":{{\"hookordner\":{}}}}}",
            json_text(&ordner.to_string_lossy())
        )
    }

    /// The whole step: without the consent every missing point is named and nothing changes, with it the keys are set and the
    /// right to write goes, and a second call changes nothing.
    #[test]
    fn ablauf_bis_zur_zustimmung() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let konto = uid(&wurzel).expect("uid") + 1;
        let lauf = hookordner(&wurzel, konto);
        let (repo, ordner) = (wurzel.join("repo"), wurzel.join("hooks"));
        let config = repo.join(".git/config");
        let (worktree, hooks, datei) = (repo.display(), ordner.display(), config.display());
        let rufen = |hookpfad_setzen: bool| {
            let a = UmstellenAufruf {
                hookordner: ordner.clone(),
                repo: repo.clone(),
                hookpfad_setzen,
                ohne_anker: false,
            };
            umstellen_mit(&a, Some(lauf.as_bytes()))
        };
        let zeile = |code: Option<&str>, worte: [&str; 4]| {
            let (entscheidung, code) = code.map_or(("erlaubt", "null".to_owned()), |c| {
                ("abgelehnt", format!("\"{c}\""))
            });
            let [hookpfad, refs, wert, recht] = worte;
            format!(
                "{{\"entscheidung\":\"{entscheidung}\",\"code\":{code},\"git\":\"{worktree}/.git\",\"worktree\":\"{worktree}\",\"hookpfad\":\"{hookpfad}\",\"agentenrefs\":\"{refs}\",\"wert\":{wert},\"schreibrecht\":\"{recht}\"}}\n"
            )
        };
        let schritt = format!(
            "wb-export-tor: Schritt: wb-export-tor einrichtung-umstellen --hookordner {hooks} --repo {worktree} --hookpfad-setzen\n"
        );
        let vorher = fs::read(&config).expect("config");

        let git = repo.join(".git");
        let punkt = git.display();
        modus_setzen(&git, 0o775);
        modus_setzen(&config, 0o664);
        let aus = rufen(false);
        assert_eq!(aus.rc, 0);
        assert_eq!(
            aus.stdout,
            zeile(None, ["nicht_gesetzt", "nicht_gesetzt", "null", "offen"])
        );
        assert_eq!(
            aus.stderr,
            format!(
                "wb-export-tor: {datei}: core.hooksPath fehlt\nwb-export-tor: {datei}: werkbank.agentenrefs fehlt\nwb-export-tor: {punkt}: Gruppe oder andere duerfen schreiben\nwb-export-tor: {datei}: Gruppe oder andere duerfen schreiben\n{schritt}"
            )
        );
        assert_eq!(fs::read(&config).expect("config"), vorher);
        assert_eq!((modus(&git), modus(&config)), (0o775, 0o664));

        g(&repo, &["config", HOOKPFAD, "eigen"]);
        let eigen = fs::read(&config).expect("config");
        assert!(
            rufen(false)
                .stderr
                .contains("core.hooksPath nennt nicht in jedem Eintrag den Hookordner")
        );
        let aus = rufen(true);
        assert_eq!(
            (aus.rc, aus.stdout, aus.stderr.as_str()),
            (
                1,
                zeile(
                    Some("et.hookpfad_falsch"),
                    ["anders", "nicht_gesetzt", "null", "offen"]
                ),
                "wb-export-tor: et.hookpfad_falsch\n"
            )
        );
        assert_eq!(fs::read(&config).expect("config"), eigen);
        fs::write(&config, &vorher).expect("config");

        fs::write(repo.join(".git/config.lock"), "").expect("lock");
        let aus = rufen(true);
        assert_eq!(aus.rc, 1);
        assert_eq!(
            aus.stdout,
            zeile(
                Some("et.umstellung_gescheitert"),
                ["nicht_gesetzt", "nicht_gesetzt", "null", "entfernt"]
            )
        );
        let weg = "wb-export-tor: Schreibrecht fuer Gruppe und andere entfernt:";
        assert_eq!(
            aus.stderr,
            format!("{weg} {punkt}\n{weg} {datei}\nwb-export-tor: et.umstellung_gescheitert\n")
        );
        assert_eq!((modus(&git), modus(&config)), (0o755, 0o644));
        fs::remove_file(repo.join(".git/config.lock")).expect("unlocked");

        let wert = "\"erlaubt\"";
        for (worte, schon) in [
            (["gesetzt", "gesetzt", wert, "keines"], false),
            (["schon_gesetzt", "schon_gesetzt", wert, "keines"], true),
        ] {
            let vor = fs::read(&config).expect("config");
            let aus = rufen(true);
            assert_eq!((aus.rc, aus.stdout), (0, zeile(None, worte)));
            assert_eq!(aus.stderr, "");
            assert_eq!(fs::read(&config).expect("config") == vor, schon);
        }
        assert_eq!(rufen(false).stderr, "", "nothing is missing");
        assert_eq!(letzter(&config, HOOKPFAD).as_deref(), ordner.to_str());
    }

    /// Every stage that ends the step, with its code and, for a lock, with finding and path; the `config` stays.
    #[test]
    fn ablauf_endet_mit_der_ersten_roten_stufe() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let eigen = uid(&wurzel).expect("uid");
        let lauf = hookordner(&wurzel, eigen + 1);
        let repo = wurzel.join("repo");
        let config = repo.join(".git/config");
        let rufen = |ordner: &str, repo: &str, lauf: Option<&str>| {
            let a = UmstellenAufruf {
                hookordner: wurzel.join(ordner),
                repo: wurzel.join(repo),
                hookpfad_setzen: true,
                ohne_anker: false,
            };
            umstellen_mit(&a, lauf.map(str::as_bytes))
        };
        let kurz_mit = |rc: u8, code: &str| Ausgang {
            rc,
            stdout: format!("{{\"entscheidung\":\"abgelehnt\",\"code\":\"{code}\"}}\n"),
            stderr: format!("wb-export-tor: {code}\n"),
        };
        let sperre = |befund: Befund, pfad: &Path| Ausgang {
            rc: 69,
            stdout: format!(
                "{{\"entscheidung\":\"abgelehnt\",\"code\":\"et.umstellung_gesperrt\",\"befund\":\"{}\",\"pfad\":\"{}\"}}\n",
                befund.wort(),
                pfad.display()
            ),
            stderr: format!(
                "wb-export-tor: {}: {}\nwb-export-tor: et.umstellung_gesperrt\n",
                pfad.display(),
                befund.hinweis()
            ),
        };
        let vorher = fs::read(&config).expect("config");
        let l = Some(lauf.as_str());
        let fest = Path::new(LAUF_JSON);
        for (ist, soll) in [
            (rufen("fehlt", "repo", l), kurz_mit(1, "et.hook_fehlt")),
            (rufen("repo", "repo", l), kurz_mit(1, "et.hook_fehlt")),
            (
                rufen("hooks", "fehlt", l),
                kurz_mit(1, "et.umstellung_lage"),
            ),
            (
                rufen("hooks", "hooks", l),
                kurz_mit(1, "et.umstellung_lage"),
            ),
            (
                rufen("hooks", "repo", None),
                sperre(Befund::InstallationFehlt, fest),
            ),
            (
                rufen(
                    "hooks",
                    "repo",
                    Some("{\"ausfuhrtor\":{\"hookordner\":\"/\"}}"),
                ),
                sperre(Befund::InstallationAnders, fest),
            ),
        ] {
            assert_eq!(ist, soll);
        }
        assert_eq!(fs::read(&config).expect("config"), vorher);

        for (schluessel, befund) in [
            (AGENTENREFS, Befund::Agentenrefs),
            ("include.path", Befund::Include),
        ] {
            g(&repo, &["config", schluessel, "x"]);
            let vor = fs::read(&config).expect("config");
            assert_eq!(rufen("hooks", "repo", l), sperre(befund, &config));
            assert_eq!(fs::read(&config).expect("config"), vor);
        }
        // A shared repository keeps its rights and its keys.
        fs::write(&config, &vorher).expect("config");
        g(&repo, &["config", "core.sharedRepository", "group"]);
        modus_setzen(&repo.join(".git"), 0o775);
        let vor = fs::read(&config).expect("config");
        let aus = rufen("hooks", "repo", l);
        assert_eq!(aus.rc, 1);
        assert!(
            aus.stdout
                .contains("\"code\":\"et.umstellung_geteilt\",\"befund\":\"geteilt\"")
        );
        assert!(
            aus.stderr
                .ends_with("\nwb-export-tor: et.umstellung_geteilt\n")
        );
        assert_eq!(fs::read(&config).expect("config"), vor);
        assert_eq!(modus(&repo.join(".git")), 0o775);
        hookordner(&wurzel, eigen);
        assert_eq!(
            rufen("hooks", "repo", l),
            kurz_mit(1, "et.hookordner_schreibbar")
        );
    }

    /// The words of the answer; the keys differ in one state each.
    #[test]
    fn worte_der_antwort() {
        assert_eq!(
            [
                Wert::Fehlt,
                Wert::Schon,
                Wert::Gesetzt,
                Wert::Ersetzt,
                Wert::Anders
            ]
            .map(Wert::wort),
            [
                "nicht_gesetzt",
                "schon_gesetzt",
                "gesetzt",
                "ersetzt",
                "anders"
            ]
        );
        let alle = [
            Befund::InstallationFehlt,
            Befund::InstallationAnders,
            Befund::Art,
            Befund::Besitzer,
            Befund::Unlesbar,
            Befund::Include,
            Befund::HookpfadWorktree,
            Befund::Geteilt,
            Befund::Alternates,
            Befund::Untermodul,
            Befund::Agentenrefs,
        ];
        assert_eq!(
            alle.map(Befund::wort),
            [
                "installation_fehlt",
                "installation_anders",
                "art",
                "besitzer",
                "unlesbar",
                "include",
                "hookpfad_worktree",
                "geteilt",
                "alternates",
                "untermodul",
                "agentenrefs"
            ]
        );
        for b in alle {
            assert!(b.hinweis().is_ascii() && b.hinweis().len() > 10, "{b:?}");
        }
        assert_eq!(json_text("a\"b"), "\"a\\\"b\"");
    }

    /// Only the right to write of group and others goes; every other bit stays.
    #[test]
    fn schreibrecht_nur_fuer_den_besitzer() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let datei = wurzel.join("repo/a.txt");
        for (vorher, nachher) in [
            (0o664, 0o644),
            (0o646, 0o644),
            (0o777, 0o755),
            (0o600, 0o600),
        ] {
            modus_setzen(&datei, vorher);
            assert_eq!(schreibrecht_entfernen(&datei), Some(()));
            assert_eq!(modus(&datei), nachher, "{vorher:o}");
        }
        assert_eq!(schreibrecht_entfernen(&wurzel.join("fehlt")), None);
    }

    /// Every git call of the step carries the fixed values of the hook and [`WERTE`], whatever the repository says.
    #[test]
    fn feste_werte_vor_jedem_aufruf() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (_w, wurzel) = probe();
        let repo = wurzel.join("repo");
        for (k, v) in [
            ("credential.helper", "boese"),
            ("core.askPass", "boese"),
            ("log.showSignature", "true"),
            ("core.fsmonitor", "boese"),
        ] {
            g(&repo, &["config", k, v]);
        }
        let ort = Ort::Repo {
            ordner: Some(&repo),
            wessen: Wessen::Person,
        };
        for (k, soll) in [
            ("credential.helper", "\n"),
            ("core.askPass", "\n"),
            ("log.showSignature", "false\n"),
            ("core.fsmonitor", "false\n"),
            (HOOKPFAD, "/dev/null\n"),
        ] {
            let ist = git(ort, &[os("config"), os("--get"), os(k)]);
            assert_eq!(ist.as_deref(), Some(soll.as_bytes()), "{k}");
        }
    }
}

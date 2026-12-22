//! The calls that need the repository and the account (contract section 13): the hook `pre-push` (13.3) and the start check
//! `einrichtung-pruefen` (13.4); the command `push` of a human (13.6) is in [`crate::mensch`] and the step
//! `einrichtung-umstellen` (13.7) in [`crate::umstellen`]; both build their git calls here. The hook `pre-commit`
//! (A77 before the commit) is in [`crate::vorcommit`].
//!
//! **Where the hook finds its files (build note of 13.3).** The hook folder holds, next to `pre-push` and `pre-commit`, the file
//! `hook.json` that the product writes. It names the account of the agent and the absolute paths of the options, the duty file,
//! the file of the session (project and customer), the approval and the used approvals. The hook finds the folder through `core.hooksPath`,
//! the value git started it with. Before every run it checks the folder and `hook.json` with the same rights as the start
//! check; a red check or a missing `hook.json` ends the hook with a refusal (fail closed). No path comes from the environment
//! (principle 8) but `core.hooksPath` itself, which the starter gives the agent with `GIT_CONFIG_COUNT` ([`sitzungspfad`]): git
//! started the hook from that folder, and its rights are checked as any other. No other git setting is read: an agent can change every setting but `core.hooksPath` and `include.*`
//! with `git config` (rank 2 of the push stage of the gate covers only those).
//!
//! **Form of the hooks.** Under POSIX `pre-push` and `pre-commit` are files that call the program. Under Windows they are the
//! program itself, `pre-push.exe` and `pre-commit.exe`, and no name without extension may stand next to them
//! ([`namen_ohne_endung`]): git would take that one, and a script does not run in the app container (contract 13.3).
//!
//! **What the hook reads from git.** Author and committer with `%an`, `%ae`, `%cn` and `%ce` and the message with `%B`, never
//! through a `.mailmap`; the contents with `git cat-file` (no filter, no text conversion); every git call with
//! `--no-replace-objects` (a replace ref of the agent would show other objects than the push sends) and with the fixed
//! environment of [`git_befehl`], so no program from the configuration of the agent starts (contract 13.3); the main branch
//! of the remote outside every repository.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::aufruf::{PreReceiveAufruf, PushAufruf, UmstellenAufruf};
use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::eingabe::{Eingabe, Seite};
use crate::entscheid::{Entscheid, Ergebnis, entscheide_ref};
use crate::form::{objekt, schluessel_gueltig};
use crate::optionen::Optionen;
use crate::programm::{
    Anschluss, DATEI_GRENZE, GRENZE, datei_lesen, verbrauch_eintragen, verbraucht_lesen,
};
use crate::repopruefung::{self, Eintrag, Fehler, GitOrdner, Wessen};
use crate::text::zweig_gefaltet;
use crate::zielrepo::{normalform, ssh_teile};

/// The name of the file of the hook folder that names the files of the hook.
pub const HOOK_JSON: &str = "hook.json";

/// The connection of the delivered program: the hook and the start check over git and the file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gebaut;

impl Anschluss for Gebaut {
    fn hook_pre_push(&self, remote: &OsStr, url: &OsStr, stdin: &mut dyn Read) -> Ausgang {
        match repopruefung::im_hook(Path::new(".")) {
            Ok(()) => hook(remote, url, stdin).unwrap_or_else(Ausgang::fehler),
            Err(f) => f.an(Ausgang::fehler(f.code)),
        }
    }

    fn hook_pre_commit(&self) -> Ausgang {
        crate::vorcommit::hook_pre_commit(Path::new("."))
    }

    fn hook_pre_receive(&self, aufruf: &PreReceiveAufruf, stdin: &mut dyn Read) -> Ausgang {
        crate::server::pre_receive(aufruf, stdin, std::env::vars_os())
            .unwrap_or_else(Ausgang::fehler)
    }

    fn push(&self, aufruf: &PushAufruf) -> Ausgang {
        crate::mensch::push(aufruf)
    }

    fn einrichtung_umstellen(&self, aufruf: &UmstellenAufruf) -> Ausgang {
        crate::umstellen::umstellen(aufruf)
    }

    fn einrichtung_pruefen(
        &self,
        hookordner: &Path,
        repo: &Path,
        konto: &OsStr,
        container: Option<&OsStr>,
    ) -> Ausgang {
        let Some(konto) = konto.to_str().and_then(konto_aus_text) else {
            return Ausgang::aufruf();
        };
        let Some(wer) = wer_einrichtung(&konto, container) else {
            return Ausgang::aufruf();
        };
        match einrichtung(hookordner, repo, &konto, &wer) {
            Ok(()) => Ausgang {
                rc: 0,
                stdout: "{\"entscheidung\":\"erlaubt\",\"code\":null}\n".to_owned(),
                stderr: String::new(),
            },
            Err(f) => startfehler(f, hookordner, HOOK_DATEIEN),
        }
    }
}

/// The second line on stderr for `et.hook_ohne_endung`: the files of `hookordner` ([`namen_ohne_endung`] of `dateien`) and the
/// step (contract 13.4); they are fixed names, never a value of the input. Empty for every other code.
fn endung_zusatz(code: Code, hookordner: &Path, dateien: &[&str]) -> String {
    if code == Code::HookOhneEndung {
        format!(
            "Datei ohne Endung im Hookordner: {}; entfernen oder einrichtung-umstellen neu ausfuehren\n",
            namen_ohne_endung(hookordner, dateien).join(", ")
        )
    } else {
        String::new()
    }
}

/// The answer of the start check to `f`: the line of the code, then its reason or the names without an ending (contract 13.4).
fn startfehler(f: Fehler, hookordner: &Path, dateien: &[&str]) -> Ausgang {
    let mut ausgang = f.an(crate::mensch::kurz(f.code));
    ausgang
        .stderr
        .push_str(&endung_zusatz(f.code, hookordner, dateien));
    ausgang
}

/// The account of the agent: under POSIX the user id; under Windows the SID of the person, in text form (contract 13.4,
/// decision of the owner of the contract, 14.12.2026).
#[cfg(not(windows))]
pub(crate) type Konto = u32;
/// The account of the agent: under POSIX the user id; under Windows the SID of the person, in text form (contract 13.4,
/// decision of the owner of the contract, 14.12.2026).
#[cfg(windows)]
pub(crate) type Konto = winsys::Sid;

/// Whom the rights of an entry are judged for under POSIX: the own accounts. An entry of one of them is writable (contract
/// 13.4). Under Windows the account and the app container SID of the project ([`crate::sys::windows::Wer`]).
#[cfg(not(windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wer {
    /// The account of the agent, `konto` of `hook.json` (for the git of the system the account of this process).
    konto: u32,
    /// A second own account: uid 0 while this process runs as uid 0 ([`wer_posix`]).
    prozess: Option<u32>,
}

#[cfg(not(windows))]
impl Wer {
    /// Whether `besitzer` is one of the own accounts.
    fn besitzt(self, besitzer: u32) -> bool {
        besitzer == self.konto || self.prozess == Some(besitzer)
    }
}

/// For the tests of other modules: the own accounts as given, without the rule of [`wer_posix`].
#[cfg(all(test, not(windows)))]
impl Wer {
    pub(crate) fn aus(konto: u32, prozess: Option<u32>) -> Self {
        Self { konto, prozess }
    }
}

/// The own accounts for `konto` and the uid `prozess` of this process: the uid counts only when it is 0. In an enclosure with
/// `--uid 0` the files of the agent belong to uid 0, while `konto` is the uid of the host; then root is not a stranger. Every
/// other uid of the process is either `konto` (the agent) or a human, whose own hook folder stays good.
#[cfg(not(windows))]
fn wer_posix(konto: u32, prozess: Option<u32>) -> Wer {
    Wer {
        konto,
        prozess: prozess.filter(|uid| *uid == 0),
    }
}

/// Whom the rights of an entry are judged for: under Windows the account and the app container SID of the project.
#[cfg(windows)]
pub(crate) use crate::sys::windows::Wer;

/// The account in the form of the platform: [`konto_lesen`] under POSIX, the SID in text form under Windows. One function with
/// the platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`.
pub(crate) fn konto_aus_text(text: &str) -> Option<Konto> {
    #[cfg(not(windows))]
    {
        konto_lesen(text)
    }
    #[cfg(windows)]
    {
        crate::sys::windows::konto_lesen(text)
    }
}

/// Whom the start check judges for: under POSIX the own accounts ([`wer_posix`]), and the call has no `--container`; under
/// Windows the account and the app container SID of `--container`, which must be given (`None`: the call is refused).
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn wer_einrichtung(konto: &Konto, container: Option<&OsStr>) -> Option<Wer> {
    #[cfg(not(windows))]
    {
        container
            .is_none()
            .then(|| wer_posix(*konto, eigenes_konto()))
    }
    #[cfg(windows)]
    {
        crate::sys::windows::wer(konto, container?.to_str()?)
    }
}

/// Whom the hook judges for: under POSIX the own accounts ([`wer_posix`]); under Windows the account and the app container SID
/// that the starter derives from the work folder, here from the root of the work tree `baum` (contract, OPEN of the derivation
/// at the hook).
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
pub(crate) fn wer_im_hook(konto: &Konto, baum: &Path) -> Wer {
    #[cfg(not(windows))]
    {
        let _ = baum;
        wer_posix(*konto, eigenes_konto())
    }
    #[cfg(windows)]
    {
        crate::sys::windows::wer_im_hook(konto, baum)
    }
}

/// The text of a path as `std::fs::canonicalize` gives it under Windows (`\\?\C:\…`) without the prefix `\\?\`, for the
/// calls of winsys, which never open a device path, and for git ([`pfad_fuer_git`]). Only a drive letter, a colon and a
/// backslash after the prefix pass; a UNC share (`\\?\UNC\…`), a volume (`\\?\Volume{…}`) and a path without the prefix give
/// `None` (fail closed).
pub(crate) fn ohne_geraetepfad(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(r"\\?\")?;
    match rest.as_bytes() {
        [l, b':', b'\\', ..] if l.is_ascii_alphabetic() => Some(rest),
        _ => None,
    }
}

/// The resolved path `pfad` as a variable for git names it: without the prefix of a device path of Windows
/// ([`ohne_geraetepfad`]); every other path as it is.
pub(crate) fn pfad_fuer_git(pfad: &Path) -> &Path {
    pfad.to_str()
        .and_then(ohne_geraetepfad)
        .map_or(pfad, Path::new)
}

/// An account under POSIX: the decimal user id, without sign and without a leading zero.
#[cfg_attr(
    windows,
    allow(dead_code, reason = "a uid; under Windows the account is a SID")
)]
fn konto_lesen(text: &str) -> Option<u32> {
    let gut = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if gut { text.parse().ok() } else { None }
}

// ---------------------------------------------------------------------------------------------------------------------------
// Rights

/// Whether an entry is writable for the account: it owns the entry (`eigen`), or group or others may write by the mode `modus`.
/// A folder with the sticky bit is not writable for others in this sense when `klebrig_ok` is set (only the owner of an entry
/// renames or deletes it there).
#[cfg_attr(
    windows,
    allow(
        dead_code,
        reason = "the POSIX rule; Windows judges the access list in winsys"
    )
)]
fn schreibbar(eigen: bool, modus: u32, klebrig_ok: bool) -> bool {
    eigen || fuer_andere_schreibbar(modus, klebrig_ok)
}

/// The part of [`schreibbar`] without the owner: group or others may write, and no sticky bit keeps them out.
pub(crate) fn fuer_andere_schreibbar(modus: u32, klebrig_ok: bool) -> bool {
    modus & 0o022 != 0 && !(klebrig_ok && modus & 0o1000 != 0)
}

/// The mounts as this process sees them (Linux). Other systems have no such file; there the root never counts as read-only.
#[cfg_attr(
    windows,
    allow(
        dead_code,
        reason = "the POSIX rule; Windows judges the access list in winsys"
    )
)]
const EINHAENGUNGEN: &str = "/proc/self/mountinfo";

/// [`schreibbar`] for the entry `pfad` with the one exception of contract 13.4: the root `/` itself may belong to the account
/// while it is mounted read-only (in the enclosure under Linux `/` belongs to the account of the agent); the bits for group and
/// others still count. Every other folder of the account stays writable, also on a read-only mount: a second, writable way to the
/// same folder may exist. `eigen` says whether the entry belongs to an own account; the exception holds for each of them.
/// `nur_lesend` says whether `/` is mounted read-only and is asked only for a root of the account.
#[cfg_attr(
    windows,
    allow(
        dead_code,
        reason = "the POSIX rule; Windows judges the access list in winsys"
    )
)]
fn schreibbar_am_ort(
    pfad: &Path,
    eigen: bool,
    modus: u32,
    klebrig_ok: bool,
    nur_lesend: impl FnOnce() -> bool,
) -> bool {
    if eigen && pfad == Path::new("/") && nur_lesend() {
        fuer_andere_schreibbar(modus, klebrig_ok)
    } else {
        schreibbar(eigen, modus, klebrig_ok)
    }
}

/// Whether `/` is mounted read-only by the mount table `datei` (the form of [`EINHAENGUNGEN`]); `false` when it cannot be read
/// (fail closed).
#[cfg_attr(
    windows,
    allow(
        dead_code,
        reason = "the POSIX rule; Windows judges the access list in winsys"
    )
)]
fn wurzel_nur_lesend(datei: &Path) -> bool {
    std::fs::read(datei).is_ok_and(|roh| wurzel_nur_lesend_in(&String::from_utf8_lossy(&roh)))
}

/// Whether the one mount at `/` in the text of a mount table is read-only. `false` without a mount at `/`, with more than one
/// (the process keeps the root it has when something is mounted over it later, and the table does not say which line that is),
/// and when any line has not the form of [`einhaengung`] (fail closed).
fn wurzel_nur_lesend_in(text: &str) -> bool {
    let mut wurzel = None;
    for zeile in text.lines() {
        match einhaengung(zeile) {
            None => return false,
            Some(("/", _)) if wurzel.is_some() => return false,
            Some(("/", ro)) => wurzel = Some(ro),
            Some(_) => {}
        }
    }
    wurzel == Some(true)
}

/// The mount point of one line of the mount table and whether it is read-only: the option `ro` of the mount (field 6) or of its
/// superblock (the third field after the separator `-`, which ends the optional fields). The kernel writes a space in a name as
/// `\040`, so a space always ends a field; the mount point stays in that form, and only the root is written as `/`.
fn einhaengung(zeile: &str) -> Option<(&str, bool)> {
    let mut felder = zeile.split(' ');
    let punkt = felder.nth(4)?;
    let optionen = felder.next()?;
    felder.find(|f| *f == "-")?;
    let superblock = felder.nth(2)?;
    let ro = |o: &str| o.split(',').any(|w| w == "ro");
    Some((punkt, ro(optionen) || ro(superblock)))
}

/// Owner and mode of an entry after following its links; `None` without POSIX rights (the command `push` reads the effective
/// uid from it). One function with the platform choice inside: cargo-mutants reads the source as text and does not evaluate
/// `cfg`.
pub(crate) fn rechte(pfad: &Path) -> Option<(u32, u32)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(pfad).ok()?;
        Some((m.uid(), m.mode()))
    }
    #[cfg(not(unix))]
    {
        let _ = pfad;
        None
    }
}

/// Whether the entry `pfad` is writable for `wer`, or its rights cannot be read (fail closed). Under POSIX: owner and mode
/// ([`schreibbar`], for a read-only root [`schreibbar_am_ort`]); with `oben` (a folder above the hook folder) the sticky bit
/// keeps others out. Under Windows: the access
/// list as the system judges it for the person and its app container ([`crate::sys::windows::schreibbar`]); with `oben` only
/// the rights that rename or replace what lies inside count. One function with the platform choice inside.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
pub(crate) fn eintrag_schreibbar(pfad: &Path, wer: &Wer, oben: bool) -> bool {
    #[cfg(not(windows))]
    {
        rechte(pfad).is_none_or(|(besitzer, modus)| {
            schreibbar_am_ort(pfad, wer.besitzt(besitzer), modus, oben, || {
                wurzel_nur_lesend(Path::new(EINHAENGUNGEN))
            })
        })
    }
    #[cfg(windows)]
    {
        crate::sys::windows::schreibbar(pfad, wer, oben)
    }
}

/// [`HOOK_DATEIEN`] under POSIX: the hooks are files that call the program.
const HOOK_DATEIEN_POSIX: [&str; 3] = ["pre-push", "pre-commit", HOOK_JSON];

/// The name of the empty file in the product folder, the hook folder, under Windows that `GIT_CONFIG_GLOBAL` of every git call names
/// (contract 13.3, „Festes Netz jedes git-Aufrufs“): 0 bytes, in the root of the folder with the programs of the product. The
/// product does not make it; the package lays it there (contract `paket`, „Leere git-Konfiguration unter Windows“), and the check
/// of the hook folder holds it like the other files. The same name and place as `LEERE_KONFIG` of the crate `lauf`
/// (`src/sys/windows/git.rs`), whose function `leere_konfig` is the counterpart of [`leere_datei`].
const LEERE_KONFIG: &str = "leer.gitconfig";

/// [`HOOK_DATEIEN`] under Windows: the hooks are the program itself (contract 13.3), and the empty configuration file for git.
const HOOK_DATEIEN_WINDOWS: [&str; 4] = ["pre-push.exe", "pre-commit.exe", HOOK_JSON, LEERE_KONFIG];

/// The files of the hook folder that the start check and every run of a hook check: the two hooks in the form of the platform
/// and `hook.json`, under Windows also [`LEERE_KONFIG`].
pub const HOOK_DATEIEN: &[&str] = if cfg!(windows) {
    &HOOK_DATEIEN_WINDOWS
} else {
    &HOOK_DATEIEN_POSIX
};

/// The names of `dateien` with the extension `.exe` that stand in `ordner` without it as well, whatever the entry is (git takes
/// that name before the program, contract 13.4). An entry that cannot be read counts as present (fail closed). With the names
/// of POSIX always empty.
fn namen_ohne_endung<'a>(ordner: &Path, dateien: &[&'a str]) -> Vec<&'a str> {
    dateien
        .iter()
        .filter_map(|datei| datei.strip_suffix(".exe"))
        .filter(|name| {
            !matches!(
                std::fs::symlink_metadata(ordner.join(name)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound
            )
        })
        .collect()
}

/// The most links on the way of a file of [`HOOK_DATEIEN`] (the limit of Linux, `MAXSYMLINKS`); a longer chain counts as
/// writable (contract 13.4).
const GLIEDER_HOECHSTENS: usize = 40;

/// The folders that hold a link on the way of `pfad`, resolved link by link with `read_link`: for each link the folder it
/// stands in, itself free of links, in the order of the way. A link to a folder in the middle of the path counts as well as a
/// link of the last part. `None` when an entry on the way cannot be read or there are more than [`GLIEDER_HOECHSTENS`] links
/// (the caller counts it as writable, fail closed).
fn glied_ordner(pfad: &Path) -> Option<Vec<PathBuf>> {
    let teile = |p: &Path| -> Vec<PathBuf> {
        p.components()
            .rev()
            .map(|c| PathBuf::from(c.as_os_str()))
            .collect()
    };
    // The parts still to walk, the next one last; `aktuell` is the way so far, free of links.
    let mut stapel = teile(pfad);
    let mut aktuell = PathBuf::new();
    let mut halter = Vec::new();
    let mut glieder = 0_usize;
    while let Some(teil) = stapel.pop() {
        match teil.components().next() {
            // A drive or the root: `push` puts it in place of the way so far (a root alone keeps the drive).
            Some(Component::Prefix(_) | Component::RootDir) => aktuell.push(&teil),
            Some(Component::ParentDir) => {
                aktuell.pop();
            }
            Some(Component::Normal(_)) => {
                let kandidat = aktuell.join(&teil);
                if std::fs::symlink_metadata(&kandidat)
                    .ok()?
                    .file_type()
                    .is_symlink()
                {
                    glieder += 1;
                    if glieder > GLIEDER_HOECHSTENS {
                        return None;
                    }
                    halter.push(aktuell.clone());
                    // A relative target starts in `aktuell`, an absolute one at its root.
                    stapel.extend(teile(&std::fs::read_link(&kandidat).ok()?));
                } else {
                    aktuell = kandidat;
                }
            }
            Some(Component::CurDir) | None => {}
        }
    }
    Some(halter)
}

/// The hook folder, resolved, after the checks of the first two rows of 13.4 for `wer`: the folder, every folder above it
/// (whoever may rename a parent can put another folder in its place), each file of [`HOOK_DATEIEN`] with the folder it
/// resolves into and every folder above that one (the same rule: a link into a folder below a writable one is replaced there),
/// and every folder that holds a link on their way ([`glied_ordner`]) with every folder above it, by the rule for a folder
/// above (whoever may replace a link in the middle of the chain sends git to another file).
/// `Err(et.hook_fehlt)` when an entry is missing or one of the files is no file, `Err(et.hookordner_schreibbar)` when
/// one is writable for the account, its rights cannot be read, or the chain cannot be read or is too long; after the rights
/// `Err(et.hook_ohne_endung)` when a hook stands there without its extension as well ([`namen_ohne_endung`]).
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
pub(crate) fn ordner_pruefen(hookordner: &Path, wer: &Wer) -> Result<PathBuf, Code> {
    let ordner = ordner_pruefen_mit(hookordner, wer, HOOK_DATEIEN)?;
    leere_konfig_merken(&ordner)?;
    Ok(ordner)
}

/// [`ordner_pruefen`] for the files `dateien`, so the form of Windows is tested on every system.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn ordner_pruefen_mit(hookordner: &Path, wer: &Wer, dateien: &[&str]) -> Result<PathBuf, Code> {
    let ordner = std::fs::canonicalize(hookordner).map_err(|_| Code::HookFehlt)?;
    if !ordner.is_dir() {
        return Err(Code::HookFehlt);
    }
    let mut zu_pruefen: Vec<(PathBuf, bool)> = vec![(ordner.clone(), false)];
    let mut ziele = vec![ordner.clone()];
    let mut halter = Vec::new();
    for name in dateien {
        let datei = std::fs::canonicalize(ordner.join(name)).map_err(|_| Code::HookFehlt)?;
        if !datei.is_file() {
            return Err(Code::HookFehlt);
        }
        if let Some(eltern) = datei.parent() {
            zu_pruefen.push((eltern.to_path_buf(), false));
            ziele.push(eltern.to_path_buf());
        }
        zu_pruefen.push((datei, false));
        halter.extend(glied_ordner(&ordner.join(name)).ok_or(Code::HookordnerSchreibbar)?);
    }
    let ueber_zielen = ziele.iter().flat_map(|z| z.ancestors().skip(1));
    for oben in ueber_zielen.chain(halter.iter().flat_map(|h| h.ancestors())) {
        let eintrag = (oben.to_path_buf(), true);
        if !zu_pruefen.contains(&eintrag) {
            zu_pruefen.push(eintrag);
        }
    }
    if zu_pruefen
        .iter()
        .any(|(pfad, oben)| eintrag_schreibbar(pfad, wer, *oben))
    {
        return Err(Code::HookordnerSchreibbar);
    }
    // The rights come first: in a writable folder the names say nothing.
    if !namen_ohne_endung(&ordner, dateien).is_empty() {
        return Err(Code::HookOhneEndung);
    }
    Ok(ordner)
}

// ---------------------------------------------------------------------------------------------------------------------------
// git

/// The protocols the git calls of the hook may use: the forms that have a normal form (contract section 7, point 1).
const PROTOKOLLE: [&str; 2] = ["https", "ssh"];

/// The options of the net, in this order in front of every git call: no pager, no replaced object, no optional lock (so
/// `status` writes no index and starts no `post-index-change`; `GIT_OPTIONAL_LOCKS=0` stays as well). The same list as the net of
/// `lauf` (contract 13.3, „Festes Netz jedes git-Aufrufs“).
const NETZ_OPTIONEN: [&str; 3] = ["--no-pager", "--no-replace-objects", "--no-optional-locks"];

/// The settings of the net, each after `-c`, under every allowed version of git ([`netz_fuer`]): no hook folder, no fsmonitor,
/// no program for signatures, for diffs or as an editor, no automatic clean-up, no `ext::`, the plain `ssh` and no proxy for
/// `git://`. In every call a repository also gets [`FESTE_WERTE_REPO`]; both together are the list `NETZ_WERTE` of `lauf`, in its
/// order. A setting on the command line beats the configuration of the repository, which the agent writes.
const NETZ_WERTE: [&str; 12] = [
    OHNE_HOOKS,
    "core.fsmonitor=false",
    "log.showSignature=false",
    "diff.external=",
    "commit.gpgSign=false",
    "core.editor=false",
    "sequence.editor=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "protocol.ext.allow=never",
    "core.sshCommand=ssh",
    "core.gitProxy=",
];

/// The 28 events of `githooks` (git 2.55): from 2.55 on each gets `-c hook.<event>.enabled=false` after the settings, so no hook
/// of the configuration (`hook.<name>.command` with `hook.<name>.event`) runs for it, under whatever name (contract 13.3, „Festes
/// Netz jedes git-Aufrufs“; measured with git 2.55.0 and 2.56.0). A hook in the folder of `core.hooksPath` still runs.
const HOOK_EREIGNISSE: [&str; 28] = [
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-prepare-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "post-index-change",
];

/// The first of [`NETZ_WERTE`]: no hook folder. Under Unix `/dev/null` is a device and no folder, so no hook lies below it. Under
/// Windows git can take `/dev/null` as a folder below the drive root, which every account may make; there [`ohne_hooks`] puts a path
/// below the file of the program git in its place (contract 13.3, „Kein Hookordner unter Windows“).
const OHNE_HOOKS: &str = "core.hooksPath=/dev/null";

/// The name below the file of the program git that `core.hooksPath` names under Windows ([`ohne_hooks`]).
const KEINE_HOOKS: &str = "keine-hooks";

/// The setting of [`OHNE_HOOKS`] for the program `programm` (resolved, as [`git_pruefen`] gives it): under Unix (`windows` false)
/// `/dev/null`; under Windows `core.hooksPath=<programm>\keine-hooks`. No folder can come into being below a file, so git finds no
/// hook there, whoever writes the drive root. Under Windows checked before every call: `programm` is a file and no link, and
/// nothing stands below it. `None` otherwise (fail closed: git does not start). One function for both systems, so the form of
/// Windows is tested on every system.
fn ohne_hooks(programm: &Path, windows: bool) -> Option<OsString> {
    if !windows {
        return Some(OsString::from(OHNE_HOOKS));
    }
    let datei = std::fs::symlink_metadata(programm).is_ok_and(|m| m.is_file());
    let darunter = programm.join(KEINE_HOOKS);
    if !datei || std::fs::symlink_metadata(&darunter).is_ok() {
        return None;
    }
    let mut wert = OsString::from("core.hooksPath=");
    wert.push(pfad_fuer_git(&darunter));
    Some(wert)
}

/// The value of `GIT_CONFIG_GLOBAL` of a git call with [`Ebenen::Fest`]: under Unix `/dev/null`; under Windows (`windows` true) the
/// path of the empty file `datei` of the hook folder ([`LEERE_KONFIG`]), not `NUL` and not `/dev/null`, which nobody measured
/// there. `datei` must be a plain file, no link, and empty; `None` otherwise and without a place (fail closed: git does not
/// start, and the product never makes the file itself). One function for both systems, so the form of Windows is tested on every
/// system.
fn global_wert(windows: bool, datei: Option<&Path>) -> Option<OsString> {
    if !windows {
        return Some(OsString::from("/dev/null"));
    }
    let datei = datei?;
    leere_datei(datei).then(|| pfad_fuer_git(datei).as_os_str().to_owned())
}

/// The empty file of the product: under Windows opened without following a reparse point (`FILE_FLAG_OPEN_REPARSE_POINT`), and on
/// the open handle a regular file of 0 bytes that is no reparse point (as `leere_konfig` of the crate `lauf`; its last test, that
/// only `SYSTEM` and the administrators may write the file, is the check of the rights of the hook folder here, which holds the
/// file in [`HOOK_DATEIEN`] and judges it for the person and the app container; OPEN 55). Elsewhere (tests of the form of
/// Windows) a plain file that is no link and has 0 bytes.
fn leere_datei(datei: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
        /// `FILE_FLAG_OPEN_REPARSE_POINT`: the entry itself is opened, never the target of a reparse point.
        const UNGEFOLGT: u32 = 0x0020_0000;
        /// `FILE_ATTRIBUTE_REPARSE_POINT`: a link, a junction or any other reparse point.
        const REPARSE: u32 = 0x400;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(UNGEFOLGT)
            .open(datei)
            .and_then(|d| d.metadata())
            .is_ok_and(|m| m.is_file() && m.file_attributes() & REPARSE == 0 && m.len() == 0)
    }
    #[cfg(not(windows))]
    {
        std::fs::symlink_metadata(datei).is_ok_and(|m| m.is_file() && m.len() == 0)
    }
}

/// The place of the empty file under Windows: set at most once per process, by [`leere_konfig_vorab`] or the check of the hook
/// folder ([`ordner_pruefen`]).
static LEERE_KONFIG_ORT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// After the check of the hook folder `ordner`: under Windows the empty file stands there; a place named before (by
/// [`leere_konfig_vorab`]) must be the same (`et.git_konfig` otherwise). Nothing under Unix.
fn leere_konfig_merken(ordner: &Path) -> Result<(), Code> {
    if !cfg!(windows) {
        return Ok(());
    }
    let datei = ordner.join(LEERE_KONFIG);
    if *LEERE_KONFIG_ORT.get_or_init(|| datei.clone()) == datei {
        Ok(())
    } else {
        Err(Code::GitKonfig)
    }
}

/// For the entries that call git before they know the hook folder (`pre-push` and `pre-commit`; the hook folder is found with
/// git): under Windows the hook is the program itself, so its own folder is the hook folder, and the empty file stands there.
/// The check of the hook folder later has to find the same folder ([`leere_konfig_merken`]). Without a place git does not start
/// for a call with [`Ebenen::Fest`]. Nothing under Unix.
pub(crate) fn leere_konfig_vorab() {
    if !cfg!(windows) {
        return;
    }
    let eigen = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .and_then(|ordner| std::fs::canonicalize(ordner).ok());
    if let Some(ordner) = eigen {
        let _ = LEERE_KONFIG_ORT.set(ordner.join(LEERE_KONFIG));
    }
}

/// Test build under Windows only: a place for the empty file in the temporary folder, made once, so the tests that build a call
/// have a value; the cases of the missing and the non-empty file run through [`global_wert`] and [`befehl_bauen_mit`].
#[cfg(all(test, windows))]
fn leere_konfig_im_test() {
    LEERE_KONFIG_ORT.get_or_init(|| {
        let datei = std::env::temp_dir().join(format!(
            "wb-exporttor-leer-{}.gitconfig",
            std::process::id()
        ));
        let _ = std::fs::write(&datei, b"");
        datei
    });
}

/// The check of [`global_wert`] for the place of this process: `et.git_konfig` when the file is missing or not empty. Each
/// command calls it with [`git_waehlen`], after the check of the hook folder, so a red file has its own code before the first
/// git call; [`git_befehl`] checks again before every call.
fn konfig_pruefen() -> Result<(), Code> {
    global_wert(cfg!(windows), LEERE_KONFIG_ORT.get().map(PathBuf::as_path))
        .map(drop)
        .ok_or(Code::GitKonfig)
}

/// The checks of the program of every later git call ([`git_programm`]) on this system: [`ohne_hooks`] (`et.hookleer` when it
/// is red) and then its version ([`fassung`] and [`netz_fuer`]: `et.git_fassung_hooks` for 2.54, `et.git_fassung` below 2.45 or
/// for a form it does not know); `et.intern` without a trusted git. Each command calls it right after it found the trusted git
/// and again after [`git_waehlen`], so a red check has its own code before the first git call; [`git_befehl`] checks again
/// before every call.
pub(crate) fn hookleer_pruefen() -> Result<(), Code> {
    let programm = git_programm().ok_or(Code::Intern)?;
    ohne_hooks(programm, cfg!(windows)).ok_or(Code::Hookleer)?;
    netz_fuer(fassung(programm)).map(drop)
}

/// The oldest git the gate starts, as major and minor version (as `GIT_MIN` of `lauf`).
const GIT_MIN: (u32, u32) = (2, 45);

/// The version that runs hooks of the configuration and has no switch that turns them off for an event (`RelNotes/2.54.0.adoc`):
/// every 2.54.x is no start.
const GIT_OHNE_SCHALTER: (u32, u32) = (2, 54);

/// The first version with `hook.<event>.enabled` (measured: 2.55.0 has it, 2.54.0 not).
const GIT_SCHALTER: (u32, u32) = (2, 55);

/// The form of the net for the version `fassung` (major, minor; `None`: unread or a form [`fassung_aus`] does not know): `true`
/// with the switch of every event in [`HOOK_EREIGNISSE`] (2.55 and later), `false` without it (2.45 to 2.53, which have no hooks of
/// the configuration and do not know the key). `et.git_fassung` below 2.45 and without a version, `et.git_fassung_hooks` for 2.54
/// (contract 13.3, „Festes Netz jedes git-Aufrufs“; the same rule as `netz_fuer` of `lauf`).
fn netz_fuer(fassung: Option<(u32, u32)>) -> Result<bool, Code> {
    let fassung = fassung.ok_or(Code::GitFassung)?;
    if fassung < GIT_MIN {
        Err(Code::GitFassung)
    } else if fassung < GIT_OHNE_SCHALTER {
        Ok(false)
    } else if fassung < GIT_SCHALTER {
        Err(Code::GitFassungHooks)
    } else {
        Ok(true)
    }
}

/// Major and minor of the answer of `git --version`: one line `git version <a>.<b>…` (`2.53.0`, `2.56.1.windows.1`,
/// `2.54.0 (Apple Git-157)`), read as `fassung_lesen` of `lauf` reads it; a line end `\r\n` counts as `\n`. `None` for every
/// other form: then no call starts.
fn fassung_aus(ausgabe: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(ausgabe).ok()?;
    let zeile = text.strip_suffix('\n').unwrap_or(text);
    let zeile = zeile.strip_suffix('\r').unwrap_or(zeile);
    if zeile.contains(['\n', '\r']) {
        return None;
    }
    let nummer = zeile.strip_prefix("git version ")?.split(' ').next()?;
    let mut teile = nummer.split('.');
    let zahl = |t: Option<&str>| {
        t.filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))?
            .parse::<u32>()
            .ok()
    };
    Some((zahl(teile.next())?, zahl(teile.next())?))
}

/// The version of the program git `programm` ([`fassung_aus`] of `git --version`), read once per program and process. The call
/// gets an empty environment besides [`FESTER_PATH`] and no configuration of system or user (under Windows no value of
/// `GIT_CONFIG_GLOBAL`); `--version` reads no repository.
/// `None` when it does not start, does not end with 0 or gives another form.
fn fassung(programm: &Path) -> Option<(u32, u32)> {
    type Gelesen = Vec<(PathBuf, Option<(u32, u32)>)>;
    static FASSUNGEN: std::sync::Mutex<Gelesen> = std::sync::Mutex::new(Vec::new());
    let mut gelesen = FASSUNGEN.lock().ok()?;
    if let Some((_, f)) = gelesen.iter().find(|(p, _)| p == programm) {
        return *f;
    }
    let mut befehl = Command::new(programm);
    befehl
        .arg("--version")
        .env_clear()
        .env("PATH", FESTER_PATH)
        .env("GIT_CONFIG_NOSYSTEM", "1");
    // Under Windows the empty file is not known yet (the version is read before the hook folder); `--version` reads no
    // configuration, and the cleared environment holds no `HOME` for a user file (not measured).
    if !cfg!(windows) {
        befehl.env("GIT_CONFIG_GLOBAL", "/dev/null");
    }
    let f = ausfuehren(befehl, None).and_then(|aus| fassung_aus(&aus));
    gelesen.push((programm.to_path_buf(), f));
    f
}

/// The line a test with a real git writes to the error output when it skips, because the git of this host is a version the gate
/// does not start with (`{}`: the version, `2.54`, or `unlesbar`). Rust has no skipped state, so such a test shows as ok; a run
/// counts the lines (`grep -c 'übersprungen:'` over the whole output of `cargo test -- --nocapture`), and only a run with none
/// is proof for a test with a real git (contract 13.3, „Festes Netz jedes git-Aufrufs“).
const UEBERSPRUNGEN: &str = "übersprungen: git des Hosts ist {}, exporttor verlangt eine Fassung nach Vertrag 13.3 (nicht 2.54)";

/// The skip line for the first of `programme` whose version [`netz_fuer`] refuses, the one rule of the product ([`fassung`] and
/// [`netz_fuer`]); `None` when every one of them is allowed, so the test runs unchanged.
fn ueberspringen_von(programme: &[&Path]) -> Option<String> {
    programme.iter().find_map(|programm| {
        let gelesen = fassung(programm);
        netz_fuer(gelesen).err()?;
        let name = gelesen.map_or_else(|| String::from("unlesbar"), |(a, b)| format!("{a}.{b}"));
        Some(UEBERSPRUNGEN.replace("{}", &name))
    })
}

/// Test help, the one place of the rule that a test with a real git skips (also for `tests/faelle.rs`, so it is public and
/// hidden): `true` when the git of the product ([`git_programm`]) and `weiteres`, a second git the test starts, are versions the
/// gate starts with; else it writes [`UEBERSPRUNGEN`] to the error output and gives `false`, and the test returns at once. Without
/// a trusted git nothing is skipped, the test fails as before. Proof counts only with no such line in the run.
#[doc(hidden)]
#[must_use]
#[allow(
    clippy::print_stderr,
    reason = "the note of a skipped test goes to the error output of the test, one line"
)]
pub fn git_erlaubt(weiteres: Option<&Path>) -> bool {
    let mut programme: Vec<&Path> = Vec::new();
    if let Some(eigenes) = git_programm() {
        programme.push(eigenes);
    }
    programme.extend(weiteres);
    match ueberspringen_von(&programme) {
        None => true,
        Some(zeile) => {
            eprintln!("{zeile}");
            false
        }
    }
}

/// Test help for a test whose cases need a git call of the gate and that must not skip (contract 13.3, „Festes Netz jedes
/// git-Aufrufs“): `true` when the trusted git of this host ([`git_programm`]) is 2.54, so [`netz_fuer`] gives
/// `et.git_fassung_hooks`. Then it checks the refusal itself: [`git_befehl`] builds no call, so no git starts, and
/// [`hookleer_pruefen`], the check of every command before its first git call, gives that code. The test then expects the
/// refusal for the same cases. `false` on every other host: the test keeps its expectations, and a host without a trusted git
/// or below 2.45 fails as before. One line on the error output names the branch `test` took; it never says `übersprungen:`,
/// because nothing is skipped.
#[cfg(test)]
#[allow(
    clippy::print_stderr,
    reason = "the branch a test took goes to the error output of the test, one line"
)]
pub(crate) fn git_2_54(test: &str) -> bool {
    let gesperrt = git_programm()
        .is_some_and(|programm| netz_fuer(fassung(programm)) == Err(Code::GitFassungHooks));
    if gesperrt {
        let ort = Ort::Ausserhalb(Path::new("/"));
        assert!(
            git_befehl(ort, Ebenen::Fest, None, &[os("--version")]).is_none(),
            "{test}: git 2.54 starts no call"
        );
        if git_programm().is_some_and(|p| ohne_hooks(p, cfg!(windows)).is_some()) {
            assert_eq!(hookleer_pruefen(), Err(Code::GitFassungHooks), "{test}");
        }
    }
    eprintln!(
        "{test}: Zweig {}",
        if gesperrt {
            "git 2.54, Ablehnung et.git_fassung_hooks"
        } else {
            "git nach Vertrag 13.3, bisherige Erwartung"
        }
    );
    gesperrt
}

/// The settings every git call in a repository gets right after [`NETZ_WERTE`], before the switches of the events: no
/// credential helper (the empty value clears the list) and no program that asks for a password. With `GIT_NO_LAZY_FETCH=1` git
/// does not fetch a missing object from a remote the configuration names. Not for `fetch` and `push` of the command `push`,
/// where the login of the human counts; there the net lacks these two of the list of `lauf`.
const FESTE_WERTE_REPO: [&str; 2] = ["credential.helper=", "core.askPass="];

/// Where a git call runs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Ort<'a> {
    /// In the repository of `ordner` (`None`: the current folder). `wessen` says whose it is: for the repository of an agent
    /// [`crate::repopruefung::pruefen`] stands before the call, and git gets the folders it checked instead of the variables
    /// that name another repository.
    Repo {
        ordner: Option<&'a Path>,
        wessen: Wessen<'a>,
    },
    /// In `ordner`, a folder of the product outside every repository: git reads no configuration of a repository, not even
    /// `url.<…>.insteadOf` (`GIT_CEILING_DIRECTORIES` stops the search above it).
    Ausserhalb(&'a Path),
    /// In `ordner`, the throwaway repository of the command `push` (contract 13.6): the variables that name another repository
    /// are dropped, and with `hookordner` the push runs the hook of that folder (`-c core.hooksPath` after the fixed values).
    Wegwerf {
        ordner: &'a Path,
        hookordner: Option<&'a Path>,
    },
}

/// Which configuration files a git call reads besides the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ebenen {
    /// Neither the system nor the user (`GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`): every call but one.
    Fest,
    /// System and user as for the push itself: to read which `core.sshCommand` git took for the push (that call reads a key
    /// and starts no program; with less it would miss an ssh command of the user and map the wrong host), and for `fetch` and
    /// `push` of the command `push` in its throwaway repository, whose caller is a human (contract 13.6).
    WieDerPush,
}

/// The one place that builds a git call of the hook: a fixed environment and the net in front of `args` ([`NETZ_OPTIONEN`],
/// [`NETZ_WERTE`], in a repository [`FESTE_WERTE_REPO`], from git 2.55 on the switches of [`HOOK_EREIGNISSE`]). Under git 2.54, below
/// 2.45 or with a version of a form it does not know ([`fassung`]) git does not start (fail closed). A call of the hook gets
/// only the variables of [`erlaubte_umgebung`] (contract 13.3, fixed environment): a proxy,
/// `GIT_SSL_NO_VERIFY` or `GIT_EXEC_PATH` of the caller stays away, and an answer that needs one fails, so every commit counts
/// as new; the variables that name a repository stay only in the repository of the hook. [`Ort::Wegwerf`] (the push of a human,
/// contract 13.6) keeps the environment of the human and drops only every `GIT_CONFIG*`, `GIT_SSH`, `GIT_SSH_COMMAND`,
/// `GIT_PROXY_COMMAND` and the variables that name a repository or another git program. It sets `GIT_ALLOW_PROTOCOL` to
/// [`PROTOKOLLE`], narrowed by a list the caller already set, never widened. `GIT_PROXY_COMMAND` is set empty: git reads it
/// before `core.gitProxy`, and the first value of `core.gitProxy` wins, so the command line alone does not override the
/// repository (measured). `ssh` names the ssh program for this call instead of `ssh` from `PATH`. The program is always the
/// trusted git of [`vertrautes_git`] by its absolute path, never `git` by its name, and `PATH` of the call is [`FESTER_PATH`]
/// (contract 13.3, „Welches git der Hook ruft“). Without a trusted git the call cannot start, so it fails (fail closed); the
/// entries of the hook end before with `et.intern`. `None` when the check before a call in the repository of an agent is red
/// ([`Wessen::Agent`]) or `.git` has another form ([`Wessen::Person`]): then git does not start there. After a green check git
/// gets the checked folders as `GIT_DIR`, `GIT_COMMON_DIR` and `GIT_WORK_TREE`, so it never searches a repository itself: it
/// would pass over a folder `.git` without a valid content and take one above.
pub(crate) fn git_befehl(
    ort: Ort<'_>,
    ebenen: Ebenen,
    ssh: Option<&str>,
    args: &[&OsStr],
) -> Option<Command> {
    let programm = git_programm().unwrap_or(Path::new(""));
    let ereignisse = netz_fuer(fassung(programm)).ok()?;
    befehl_bauen(programm, ereignisse, ort, ebenen, ssh, args)
}

/// [`git_befehl`] for the program `programm`, whose version is already checked: with `ereignisse` the net holds the switch of
/// every event (git 2.55 and later). A seam of its own, so the tests check both forms of the net on every system.
pub(crate) fn befehl_bauen(
    programm: &Path,
    ereignisse: bool,
    ort: Ort<'_>,
    ebenen: Ebenen,
    ssh: Option<&str>,
    args: &[&OsStr],
) -> Option<Command> {
    #[cfg(all(test, windows))]
    leere_konfig_im_test();
    let global = global_wert(cfg!(windows), LEERE_KONFIG_ORT.get().map(PathBuf::as_path));
    befehl_bauen_mit(programm, ereignisse, global, ort, ebenen, ssh, args)
}

/// [`befehl_bauen`] with the value of `GIT_CONFIG_GLOBAL` ([`global_wert`]) as a seam, so the form of Windows is tested on every
/// system. A call with [`Ebenen::Fest`] and no value does not start (`None`).
pub(crate) fn befehl_bauen_mit(
    programm: &Path,
    ereignisse: bool,
    global: Option<OsString>,
    ort: Ort<'_>,
    ebenen: Ebenen,
    ssh: Option<&str>,
    args: &[&OsStr],
) -> Option<Command> {
    let geprueft = match ort {
        Ort::Repo { ordner, wessen } => {
            let repo = ordner.unwrap_or(Path::new("."));
            match wessen {
                Wessen::Hook => None,
                Wessen::Agent { ausserhalb, streng } => {
                    Some(repopruefung::pruefen(repo, ausserhalb, streng).ok()?)
                }
                Wessen::Person => Some(repopruefung::git_ordner(repo)?),
            }
        }
        Ort::Ausserhalb(_) | Ort::Wegwerf { .. } => None,
    };
    let ohne_repo_variablen = !matches!(
        ort,
        Ort::Repo {
            wessen: Wessen::Hook,
            ..
        }
    );
    let keine = ohne_hooks(programm, cfg!(windows))?;
    let mut befehl = Command::new(programm);
    if let Ort::Wegwerf { .. } = ort {
        for (name, _) in std::env::vars_os() {
            if entfernen(&name.to_string_lossy(), ohne_repo_variablen) {
                befehl.env_remove(&name);
            }
        }
    } else {
        befehl.env_clear().envs(erlaubte_umgebung(
            std::env::vars_os(),
            ohne_repo_variablen,
            ebenen,
        ));
    }
    befehl.args(NETZ_OPTIONEN);
    for w in NETZ_WERTE {
        befehl.arg("-c");
        if w == OHNE_HOOKS {
            befehl.arg(&keine);
        } else {
            befehl.arg(w);
        }
    }
    // The login of a human counts only where the human fetches and pushes: in the throwaway repository (contract 13.6).
    let ohne_anmeldung = match ort {
        Ort::Repo { .. } => true,
        Ort::Ausserhalb(_) => false,
        Ort::Wegwerf { .. } => ebenen == Ebenen::Fest,
    };
    if ohne_anmeldung {
        for w in FESTE_WERTE_REPO {
            befehl.arg("-c").arg(w);
        }
        befehl.env("GIT_NO_LAZY_FETCH", "1");
    }
    if ereignisse {
        for e in HOOK_EREIGNISSE {
            befehl.arg("-c").arg(format!("hook.{e}.enabled=false"));
        }
    }
    if let Ort::Wegwerf {
        hookordner: Some(h),
        ..
    } = ort
    {
        let mut wert = OsString::from("core.hooksPath=");
        wert.push(h);
        befehl.arg("-c").arg(wert);
    }
    befehl.args(args);
    arbeitsordner(&mut befehl, ort);
    if let Some(o) = &geprueft {
        befehl
            .env("GIT_DIR", pfad_fuer_git(&o.eigen))
            .env("GIT_COMMON_DIR", pfad_fuer_git(&o.gemeinsam))
            .env("GIT_WORK_TREE", pfad_fuer_git(&o.baum));
    }
    if ebenen == Ebenen::Fest {
        befehl
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", global?);
    }
    let vorher = std::env::var("GIT_ALLOW_PROTOCOL").ok();
    befehl
        .env("GIT_ALLOW_PROTOCOL", protokolle(vorher.as_deref()))
        .env("GIT_PROXY_COMMAND", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("PATH", FESTER_PATH);
    if let Some(s) = ssh {
        befehl.env("GIT_SSH_COMMAND", s);
    }
    Some(befehl)
}

/// The working folder of the call at `ort`; outside a repository with the parent as `GIT_CEILING_DIRECTORIES`, so git never
/// takes a repository above it.
fn arbeitsordner(befehl: &mut Command, ort: Ort<'_>) {
    match ort {
        Ort::Repo { ordner, .. } => {
            if let Some(o) = ordner {
                befehl.current_dir(o);
            }
        }
        Ort::Ausserhalb(o) => {
            befehl.current_dir(o);
            if let Some(oben) = o.parent() {
                befehl.env("GIT_CEILING_DIRECTORIES", oben);
            }
        }
        Ort::Wegwerf { ordner, .. } => {
            befehl.current_dir(ordner);
        }
    }
}

/// Test build only: the arguments every call of [`befehl_bauen`] starts with, written out from the contract (13.3, „Festes Netz
/// jedes git-Aufrufs“): the three options, the settings with the hook folder `keine` (the whole setting), with `repo` the two of a
/// call in a repository, with `ereignisse` the switch of every event. After them only the hook folder of the push in the
/// throwaway repository and the arguments of the caller follow.
#[cfg(test)]
pub(crate) fn netz_vorne(keine: &str, repo: bool, ereignisse: bool) -> Vec<String> {
    let mut v: Vec<String> = ["--no-pager", "--no-replace-objects", "--no-optional-locks"]
        .map(String::from)
        .to_vec();
    v.extend([String::from("-c"), String::from(keine)]);
    let werte = [
        "core.fsmonitor=false",
        "log.showSignature=false",
        "diff.external=",
        "commit.gpgSign=false",
        "core.editor=false",
        "sequence.editor=false",
        "gc.auto=0",
        "maintenance.auto=false",
        "protocol.ext.allow=never",
        "core.sshCommand=ssh",
        "core.gitProxy=",
    ];
    let im_repo = ["credential.helper=", "core.askPass="];
    for w in werte.iter().chain(if repo { &im_repo[..] } else { &[] }) {
        v.extend([String::from("-c"), String::from(*w)]);
    }
    if ereignisse {
        for e in HOOK_EREIGNISSE {
            v.extend([String::from("-c"), format!("hook.{e}.enabled=false")]);
        }
    }
    v
}

/// The places of git that the hook trusts: system folders of Linux and macOS (`/usr/bin/git` of macOS is the shim of xcrun,
/// which follows `DEVELOPER_DIR`, `SDKROOT`, `TOOLCHAINS` and `xcode-select`; no call of the hook keeps the three variables)
/// and the folders of Git for Windows. Each counts only after the check of [`git_pruefen`] for the account that runs the hook
/// (see [`vertrautes_git`]); a git of the agent or in a folder it may write is not trusted.
const SYSTEM_GIT: [&str; 6] = [
    "/usr/bin/git",
    "/bin/git",
    "/usr/local/bin/git",
    "C:\\Program Files\\Git\\cmd\\git.exe",
    "C:\\Program Files\\Git\\bin\\git.exe",
    "C:\\Program Files\\Git\\mingw64\\bin\\git.exe",
];

/// `PATH` of every git call of the hook: only system folders, so neither git nor a program git starts by its name (`ssh`,
/// a helper of a remote) comes from a folder of the agent.
#[cfg(not(windows))]
const FESTER_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";
/// `PATH` of every git call of the hook under Windows: the folders of the system.
#[cfg(windows)]
const FESTER_PATH: &str = "C:\\Windows\\System32;C:\\Windows";

/// The first place of [`SYSTEM_GIT`] that passes [`git_pruefen`] for the account of this process (the hook runs as the
/// agent), resolved; found once per process ([`git_fuer`]). The same rule as for ssh ([`vertrautes_ssh`]): links resolved,
/// neither the file nor a folder above it writable for the account or owned by it. `None`: no trusted git, and every git call
/// of the hook fails.
pub(crate) fn vertrautes_git() -> Option<&'static Path> {
    static GIT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    GIT.get_or_init(|| git_fuer(wer_des_prozesses().as_ref()))
        .as_deref()
}

/// The first place of [`SYSTEM_GIT`] that passes [`git_pruefen`] for `wer`, resolved; `None` without `wer` (the account of
/// the process cannot be read: fail closed) and when no place passes.
fn git_fuer(wer: Option<&Wer>) -> Option<PathBuf> {
    let wer = wer?;
    SYSTEM_GIT
        .iter()
        .find_map(|g| git_pruefen(Path::new(g), wer).ok())
}

/// Whom the trusted git of the system is judged for: the account of this process, whichever uid it is; under Windows the
/// person and the app container of the token of this process (contract 13.3; alt: under Windows none, OPEN 52 a). `None` when
/// the account cannot be read (fail closed). One function with the platform choice inside.
fn wer_des_prozesses() -> Option<Wer> {
    #[cfg(not(windows))]
    {
        eigenes_konto().map(|konto| wer_posix(konto, None))
    }
    #[cfg(windows)]
    {
        crate::sys::windows::wer_des_prozesses()
    }
}

/// The account of this process: the owner of a new file in the temporary folder, removed at once (the standard library names
/// no user id), found once per process. `None` without POSIX rights or when no file can be made; then no git of the system is
/// trusted, and every call ends before it judges an owner (fail closed).
#[cfg_attr(windows, allow(dead_code, reason = "a uid; Windows has none"))]
fn eigenes_konto() -> Option<u32> {
    static KONTO: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *KONTO.get_or_init(|| {
        let zeit = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let pfad = std::env::temp_dir().join(format!(
            ".wb-export-tor-konto-{}-{zeit}",
            std::process::id()
        ));
        std::fs::File::create_new(&pfad).ok()?;
        let konto = rechte(&pfad).map(|(besitzer, _)| besitzer);
        std::fs::remove_file(&pfad).ok()?;
        konto
    })
}

/// The git program of every git call: the one of [`git_waehlen`] once `hook.json` is read, before that and without the key
/// `git` the one of [`vertrautes_git`].
fn git_programm() -> Option<&'static Path> {
    GEWAEHLT.get().map(PathBuf::as_path).or_else(vertrautes_git)
}

/// The git of the key `git` of `hook.json`, checked; set at most once per process (a process runs one call).
static GEWAEHLT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// After `hook.json` is read: with the key `git` its program for every later git call, after the check of [`git_pruefen`];
/// a red check ends the call with its code, without falling back to [`SYSTEM_GIT`] (decision of the owner of the contract,
/// 15.12.2026). Without the key the trusted git of [`vertrautes_git`], `et.intern` without one. A second, other program in
/// the same process is `et.intern`.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
pub(crate) fn git_waehlen(datei: &HookDatei, wer: &Wer) -> Result<(), Code> {
    let Some(git) = &datei.git else {
        ohne_schluessel(vertrautes_git())?;
        hookleer_pruefen()?;
        return konfig_pruefen();
    };
    let echt = git_pruefen(git, wer)?;
    let gesetzt = GEWAEHLT.get_or_init(|| echt.clone());
    if *gesetzt == echt {
        hookleer_pruefen()?;
        konfig_pruefen()
    } else {
        Err(Code::Intern)
    }
}

/// [`git_waehlen`] without the key `git`: green with the trusted git `vertraut`, `et.intern` without one (also when the
/// account of the process cannot be read, [`git_fuer`]).
fn ohne_schluessel(vertraut: Option<&Path>) -> Result<(), Code> {
    vertraut.map(|_| ()).ok_or(Code::Intern)
}

/// The check of a git program with the rules of the hook folder (13.4), each entry by [`eintrag_schreibbar`]: links resolved, a
/// file; neither it nor its folder is writable for `wer`, nor any folder above (there the sticky bit protects as in
/// [`ordner_pruefen`], and a read-only root may belong to the account), nor any folder that holds a link on the way
/// ([`glied_ordner`]) with the folders above it. `et.hook_fehlt` when it is missing or no file, `et.hookordner_schreibbar` when
/// an entry is writable, its rights cannot be read or the chain cannot be read or is too long.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn git_pruefen(git: &Path, wer: &Wer) -> Result<PathBuf, Code> {
    let echt = std::fs::canonicalize(git).map_err(|_| Code::HookFehlt)?;
    if !echt.is_file() {
        return Err(Code::HookFehlt);
    }
    let halter = glied_ordner(git).ok_or(Code::HookordnerSchreibbar)?;
    // The file and its folder (0 and 1) by the full rule, every folder above by the rule for a folder above.
    let auf_dem_weg = echt
        .ancestors()
        .enumerate()
        .map(|(i, p)| (p, i > 1))
        .chain(halter.iter().flat_map(|h| h.ancestors()).map(|p| (p, true)));
    for (p, oben) in auf_dem_weg {
        if eintrag_schreibbar(p, wer, oben) {
            return Err(Code::HookordnerSchreibbar);
        }
    }
    Ok(echt)
}

/// The value of `GIT_ALLOW_PROTOCOL` for git: [`PROTOKOLLE`], and with a list of the caller only those in both.
fn protokolle(vorher: Option<&str>) -> String {
    PROTOKOLLE
        .iter()
        .filter(|p| vorher.is_none_or(|v| v.split(':').any(|x| x == **p)))
        .copied()
        .collect::<Vec<_>>()
        .join(":")
}

/// Runs git (see [`git_befehl`]) in the repository of `ordner` (or the current folder) and returns stdout when it ends
/// with 0; `wessen` says whose repository it is.
pub(crate) fn git(ordner: Option<&Path>, args: &[&OsStr], wessen: Wessen<'_>) -> Option<Vec<u8>> {
    let ort = Ort::Repo { ordner, wessen };
    ausfuehren(git_befehl(ort, Ebenen::Fest, None, args)?, None)
}

/// Runs `befehl` with `eingabe` on stdin (else none) and returns stdout when it ends with 0 and both streams were complete.
pub(crate) fn ausfuehren(mut befehl: Command, eingabe: Option<Vec<u8>>) -> Option<Vec<u8>> {
    befehl
        .stdin(if eingabe.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut kind = befehl.spawn().ok()?;
    let schreiber = match (eingabe, kind.stdin.take()) {
        (Some(e), Some(mut ein)) => Some(std::thread::spawn(move || ein.write_all(&e).is_ok())),
        _ => None,
    };
    let mut aus = Vec::new();
    let gelesen = kind
        .stdout
        .take()
        .map(|mut s| s.read_to_end(&mut aus).is_ok());
    let geschrieben = schreiber.is_none_or(|s| s.join().unwrap_or(false));
    let status = kind.wait().ok()?;
    (status.success() && gelesen == Some(true) && geschrieben).then_some(aus)
}

/// The variables a git call of the hook keeps from `vars` (the environment of the hook): `HOME` and `SSH_AUTH_SOCK` (`PATH`
/// is fixed, see [`FESTER_PATH`]; alt: also `PATH`);
/// without `ohne_repo_variablen` the variables that name the repository of the hook (git sets them for the hook, as
/// `GIT_INDEX_FILE` of a commit); with [`Ebenen::WieDerPush`] `XDG_CONFIG_HOME`, so the call reads the configuration of the
/// user that the push read. The names count in any case, as Windows reads them. Every other variable stays away; the fixed
/// values come after them.
fn erlaubte_umgebung(
    vars: impl Iterator<Item = (OsString, OsString)>,
    ohne_repo_variablen: bool,
    ebenen: Ebenen,
) -> Vec<(OsString, OsString)> {
    let gleich = |name: &str, liste: &[&str]| liste.iter().any(|n| name.eq_ignore_ascii_case(n));
    vars.filter(|(name, _)| {
        let name = name.to_string_lossy();
        let name: &str = &name;
        gleich(name, &IMMER_BEHALTEN)
            || (!ohne_repo_variablen && gleich(name, &REPO_VARIABLEN))
            || (ebenen == Ebenen::WieDerPush && name.eq_ignore_ascii_case("XDG_CONFIG_HOME"))
    })
    .collect()
}

/// The variables every git call of the hook keeps (contract 13.3, fixed environment).
const IMMER_BEHALTEN: [&str; 2] = ["HOME", "SSH_AUTH_SOCK"];

/// The variables that name a repository.
const REPO_VARIABLEN: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];

/// Whether the variable `name` stays away from the git of [`Ort::Wegwerf`]: every `GIT_CONFIG*` in any case, the ssh and proxy programs of the
/// caller (the call names its own), the variables that choose another git program (`GIT_EXEC_PATH`, and `DEVELOPER_DIR`,
/// `SDKROOT` and `TOOLCHAINS` for the shim of macOS), and with `ohne_repo_variablen` the variables that name another
/// repository. `PATH` stays and is then set to [`FESTER_PATH`].
fn entfernen(name: &str, ohne_repo_variablen: bool) -> bool {
    let repo_variable = REPO_VARIABLEN.contains(&name);
    // In any case: Windows does not tell the spellings apart, and elsewhere git does not read another one.
    let programm = [
        "GIT_SSH",
        "GIT_SSH_COMMAND",
        "GIT_PROXY_COMMAND",
        "GIT_EXEC_PATH",
        "DEVELOPER_DIR",
        "SDKROOT",
        "TOOLCHAINS",
    ]
    .iter()
    .any(|p| name.eq_ignore_ascii_case(p));
    name.to_ascii_uppercase().starts_with("GIT_CONFIG")
        || programm
        || (ohne_repo_variablen && repo_variable)
}

/// A value of the configuration that git has and the hook cannot read: never the same as a key that is not set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Unlesbar;

/// The last value of `git config --show-scope -z --get-all` (`<scope>` NUL `<value>` NUL, repeated) that does not come from the
/// command line: the value of the repository, not the fixed one of [`NETZ_WERTE`]; with `ohne_system` also none of the scope
/// `system`. `Ok(None)` without one. A value may hold a line end or a tab, so only NUL separates; another form or a value that
/// is not UTF-8 is [`Unlesbar`].
fn letzter_wert(aus: &[u8], ohne_system: bool) -> Result<Option<String>, Unlesbar> {
    let text = std::str::from_utf8(aus).map_err(|_| Unlesbar)?;
    let teile: Vec<&str> = text.split('\0').collect();
    let (ende, felder) = teile.split_last().ok_or(Unlesbar)?;
    if !ende.is_empty() || felder.len() % 2 != 0 {
        return Err(Unlesbar);
    }
    Ok(felder
        .chunks(2)
        .rfind(|f| f[0] != "command" && !(ohne_system && f[0] == "system"))
        .map(|f| f[1].to_owned()))
}

pub(crate) fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

/// One line of the output of git without its line end, as UTF-8.
pub(crate) fn zeile(aus: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(aus).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    (!text.is_empty() && !text.contains('\n')).then(|| text.to_owned())
}

/// `core.hooksPath` of the repository in `ordner` as git expands it, resolved against the top of the work tree: the last value
/// of the repository (`<git>/config`, set for the person), never the fixed `/dev/null` of the command line.
pub(crate) fn hookpfad(ordner: &Path, wessen: Wessen<'_>) -> Option<PathBuf> {
    let aus = git(
        Some(ordner),
        &[
            os("config"),
            os("--show-scope"),
            os("--type=path"),
            os("-z"),
            os("--get-all"),
            os("core.hooksPath"),
        ],
        wessen,
    )?;
    let wert = letzter_wert(&aus, false).ok()?.filter(|w| !w.is_empty())?;
    let wert = PathBuf::from(wert);
    if wert.is_absolute() {
        return Some(wert);
    }
    let oben = arbeitsbaum(ordner, wessen)?;
    Some(oben.join(wert))
}

/// `core.hooksPath` of the variables `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>` and `GIT_CONFIG_VALUE_<n>` in `umgebung`, the
/// last one with that key in any case: the way the starter gives the agent the hook folder (contract 13.3). `None` without one.
fn sitzungspfad(umgebung: &[(OsString, OsString)]) -> Option<PathBuf> {
    let wert = |name: &str| {
        umgebung
            .iter()
            .find(|(n, _)| n.as_os_str() == OsStr::new(name))
            .map(|(_, w)| w.as_os_str())
    };
    let zahl: usize = wert("GIT_CONFIG_COUNT")?.to_str()?.parse().ok()?;
    // git ends before any hook when a key is missing, so no valid count is larger than the environment.
    (0..zahl.min(umgebung.len()))
        .rev()
        .find(|i| {
            wert(&format!("GIT_CONFIG_KEY_{i}"))
                .is_some_and(|k| k.eq_ignore_ascii_case("core.hooksPath"))
        })
        .and_then(|i| wert(&format!("GIT_CONFIG_VALUE_{i}")))
        .map(PathBuf::from)
}

/// The hook folder git started this hook from, in the repository of `ordner`: the one of the session ([`sitzungspfad`]), which
/// beats every configuration file in git as well, else the one of the repository ([`hookpfad`]).
pub(crate) fn hookpfad_im_hook(ordner: &Path) -> Option<PathBuf> {
    let umgebung: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    sitzungspfad(&umgebung).or_else(|| hookpfad(ordner, Wessen::Hook))
}

/// The top of the work tree, resolved.
pub(crate) fn arbeitsbaum(ordner: &Path, wessen: Wessen<'_>) -> Option<PathBuf> {
    let aus = git(
        Some(ordner),
        &[os("rev-parse"), os("--show-toplevel")],
        wessen,
    )?;
    std::fs::canonicalize(zeile(&aus)?).ok()
}

// ---------------------------------------------------------------------------------------------------------------------------
// Start check

/// The reasons of `et.hookpfad_falsch` for `core.hooksPath` in the start check, beside those of [`crate::repopruefung`]: fixed
/// texts without a value of a configuration (contract 13.4).
pub(crate) const GRUND_OHNE_HOOKPFAD: &str =
    "core.hooksPath fehlt in der config des Git-Ordners; einrichtung-umstellen ausfuehren";
const GRUND_HOOKPFAD: &str =
    "core.hooksPath in der config des Git-Ordners zeigt nicht auf den Hookordner";
const GRUND_WORKTREE: &str = "core.hooksPath steht in einer config.worktree; entfernen";
const GRUND_UNLESBAR: &str = "Ordner worktrees des Git-Ordners nicht lesbar";

/// The rule of 13.4 for the entries of `<git>/config`: `core.hooksPath` stands there, and every one is an absolute path that
/// resolves to `ordner`. The step `einrichtung-umstellen` judges by the same rule, so the start check agrees with it.
pub(crate) fn config_urteil(eintraege: &[Eintrag], ordner: &Path) -> Result<(), &'static str> {
    let werte: Vec<Option<&[u8]>> = eintraege
        .iter()
        .filter(|(name, _)| name == b"core.hookspath")
        .map(|(_, wert)| wert.as_deref())
        .collect();
    if werte.is_empty() {
        return Err(GRUND_OHNE_HOOKPFAD);
    }
    let alle = werte.into_iter().all(|wert| {
        wert.and_then(|w| std::str::from_utf8(w).ok())
            .map(Path::new)
            .is_some_and(|p| {
                p.is_absolute() && std::fs::canonicalize(p).is_ok_and(|echt| echt == ordner)
            })
    });
    if alle { Ok(()) } else { Err(GRUND_HOOKPFAD) }
}

/// Every `config.worktree` of the common git folder: its own one and the one of each folder below `worktrees/`. `None` when a
/// folder or an entry cannot be read (fail closed).
fn worktree_dateien(gemeinsam: &Path) -> Option<Vec<PathBuf>> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    let mut ordner = vec![gemeinsam.to_path_buf()];
    match std::fs::read_dir(gemeinsam.join("worktrees")) {
        Ok(liste) => {
            for eintrag in liste {
                ordner.push(eintrag.ok()?.path());
            }
        }
        Err(e) if e.kind() == NotFound => {}
        Err(_) => return None,
    }
    let mut dateien = Vec::new();
    for o in ordner {
        let datei = o.join("config.worktree");
        match std::fs::symlink_metadata(&datei) {
            Ok(_) => dateien.push(datei),
            // A plain file in `worktrees/` is no folder of a work tree.
            Err(e) if matches!(e.kind(), NotFound | NotADirectory) => {}
            Err(_) => return None,
        }
    }
    Some(dateien)
}

/// The row of 13.4 for `core.hooksPath` in the repository of the person, whose folders `git` [`repopruefung::pruefen`] checked:
/// read from the files of its common git folder and not through a work tree. The agent works in a repository of its own, which
/// the gate does not check. No `config.worktree` names the key, and none binds another file that could. `Err` with the reason.
fn konfiguration_pruefen(git: &GitOrdner, ordner: &Path) -> Result<(), &'static str> {
    let ort = Ort::Ausserhalb(ordner);
    let config = repopruefung::eintraege(&git.gemeinsam.join("config"), ort)?;
    config_urteil(&config, ordner)?;
    for datei in worktree_dateien(&git.gemeinsam).ok_or(GRUND_UNLESBAR)? {
        let eintraege = repopruefung::worktree_eintraege(&datei, ort)?;
        if eintraege.iter().any(|(name, _)| name == b"core.hookspath") {
            return Err(GRUND_WORKTREE);
        }
    }
    Ok(())
}

/// The rows of 13.4 in their order. `hook.json` must name the same account as the call. The owner of `<git>/config` does not
/// count here: the repository belongs to the person, and on a machine without another account the agent runs as that account.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn einrichtung(hookordner: &Path, repo: &Path, konto: &Konto, wer: &Wer) -> Result<(), Fehler> {
    vertrautes_git().ok_or(Code::Intern)?;
    hookleer_pruefen()?;
    let ordner = ordner_pruefen(hookordner, wer)?;
    let datei = HookDatei::lesen(&ordner)?;
    if datei.konto != *konto {
        return Err(Code::HookFehlt.into());
    }
    git_waehlen(&datei, wer)?;
    let git = repopruefung::pruefen(repo, &ordner, None)?;
    konfiguration_pruefen(&git, &ordner).map_err(Fehler::abweichung)
}

// ---------------------------------------------------------------------------------------------------------------------------
// hook.json

/// The file `hook.json` of the hook folder (strict JSON, at most 16 MiB):
/// `{"fassung": 1, "konto": "<uid>", "optionen": "<pfad>", "pflichten": "<pfad>"` and optionally `"sitzung"`, `"freigabe"`,
/// `"verbraucht"`, `"entwurf"`, `"git"` (each a path or `null`) and `"fremde_ziele"``}`. Every path is absolute. Only
/// `"fremde_ziele": "erlauben"` lets a push to a target that is no target repository pass; a missing key or any other value
/// refuses it. `entwurf` is the state file of the draft of the session (contract 10.3, stage 17). `git` names the git program of
/// every git call after `hook.json` is read (contract 13.3, „Welches git der Hook ruft“; see [`git_waehlen`]).
/// Under Windows `konto` is the SID of the person in text form (contract 13.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HookDatei {
    pub(crate) konto: Konto,
    fremde_ziele: bool,
    optionen: PathBuf,
    pub(crate) pflichten: PathBuf,
    pub(crate) sitzung: Option<PathBuf>,
    freigabe: Option<PathBuf>,
    verbraucht: Option<PathBuf>,
    entwurf: Option<PathBuf>,
    pub(crate) git: Option<PathBuf>,
}

impl HookDatei {
    /// Reads `hook.json` from the resolved hook folder; `et.hook_fehlt` when it is missing or not valid.
    pub(crate) fn lesen(ordner: &Path) -> Result<Self, Code> {
        let roh = datei_lesen(&ordner.join(HOOK_JSON), DATEI_GRENZE).ok_or(Code::HookFehlt)?;
        Self::aus_bytes(&roh).ok_or(Code::HookFehlt)
    }

    fn aus_bytes(roh: &[u8]) -> Option<Self> {
        let wert = crate::json::lesen(roh).ok()?;
        let o = objekt(
            &wert,
            &["fassung", "konto", "optionen", "pflichten"],
            &[
                "sitzung",
                "freigabe",
                "verbraucht",
                "entwurf",
                "git",
                "fremde_ziele",
            ],
        )?;
        if o["fassung"].as_u64() != Some(1) {
            return None;
        }
        let pfad = |v: &Value| -> Option<PathBuf> {
            let p = PathBuf::from(v.as_str()?);
            p.is_absolute().then_some(p)
        };
        let wahlweise = |k: &str| -> Option<Option<PathBuf>> {
            match o.get(k) {
                None | Some(Value::Null) => Some(None),
                Some(v) => pfad(v).map(Some),
            }
        };
        Some(Self {
            konto: konto_aus_text(o["konto"].as_str()?)?,
            fremde_ziele: o.get("fremde_ziele").and_then(Value::as_str) == Some("erlauben"),
            optionen: pfad(&o["optionen"])?,
            pflichten: pfad(&o["pflichten"])?,
            sitzung: wahlweise("sitzung")?,
            freigabe: wahlweise("freigabe")?,
            verbraucht: wahlweise("verbraucht")?,
            entwurf: wahlweise("entwurf")?,
            git: wahlweise("git")?,
        })
    }

    pub(crate) fn pfade(&self) -> impl Iterator<Item = &PathBuf> {
        [&self.optionen, &self.pflichten]
            .into_iter()
            .chain(self.sitzung.iter())
            .chain(self.freigabe.iter())
            .chain(self.verbraucht.iter())
            .chain(self.entwurf.iter())
            .chain(self.git.iter())
    }
}

/// The path of the options file that the hook reads, from the bytes `roh` of a `hook.json`, by the reader of the hook
/// ([`HookDatei`]): `Some` only when the bytes pass that reader and `konto` (the form of the platform, [`konto_aus_text`]) names
/// the account of the file. Public for `wb vorgabe setzen zielrepo` (decision of the orchestrator, 16.12.2026): the place of the
/// options has one source, and `wb` has no second reader of `hook.json`. It reads no file and judges no rights.
#[must_use]
pub fn optionen_pfad(roh: &[u8], konto: &str) -> Option<PathBuf> {
    let datei = HookDatei::aus_bytes(roh)?;
    (konto_aus_text(konto)? == datei.konto).then_some(datei.optionen)
}

/// `pfad` resolved as far as it exists: the path itself, else its folder with the last name.
fn aufgeloest(pfad: &Path) -> PathBuf {
    if let Ok(p) = std::fs::canonicalize(pfad) {
        return p;
    }
    match (pfad.parent(), pfad.file_name()) {
        (Some(e), Some(n)) => {
            std::fs::canonicalize(e).map_or_else(|_| pfad.to_path_buf(), |e| e.join(n))
        }
        _ => pfad.to_path_buf(),
    }
}

/// Whether `pfad` lies in `baum`, as written (without `..`) or resolved.
pub(crate) fn unter(pfad: &Path, baum: &Path) -> bool {
    pfad.components().any(|c| c == Component::ParentDir)
        || pfad.starts_with(baum)
        || aufgeloest(pfad).starts_with(baum)
}

/// A file that may be missing: `Ok(None)` when it does not exist, `Err` when it exists and cannot be read in full.
pub(crate) fn wahlweise_lesen(pfad: Option<&PathBuf>) -> Result<Option<Vec<u8>>, Code> {
    let Some(p) = pfad else {
        return Ok(None);
    };
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => datei_lesen(p, DATEI_GRENZE).map(Some).ok_or(Code::Eingabe),
    }
}

/// The session: `{"projekt": <schluessel>, "kunde": <schluessel> | null}`.
pub(crate) fn sitzung_lesen(roh: &[u8]) -> Option<(String, Option<String>)> {
    let wert = crate::json::lesen(roh).ok()?;
    let o = objekt(&wert, &["projekt", "kunde"], &[])?;
    let projekt = o["projekt"].as_str().filter(|s| schluessel_gueltig(s))?;
    let kunde = match &o["kunde"] {
        Value::Null => None,
        Value::String(s) if schluessel_gueltig(s) => Some(s.clone()),
        _ => return None,
    };
    Some((projekt.to_owned(), kunde))
}

// ---------------------------------------------------------------------------------------------------------------------------
// The hook

/// One line of stdin: `<lokaler ref> <lokaler hash> <remote ref> <remote hash>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RefZeile {
    /// The local ref as git names it: a full name, or the text of the call when that is no ref (a hash, `HEAD`, `x^0`).
    pub(crate) lokal_ref: String,
    pub(crate) lokal: String,
    pub(crate) remote_ref: String,
    pub(crate) remote: String,
}

/// Whether `h` is 40 or 64 lower-case hex digits.
pub(crate) fn hash_form(h: &str) -> bool {
    (h.len() == 40 || h.len() == 64)
        && h.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn null_hash(h: &str) -> bool {
    h.bytes().all(|b| b == b'0')
}

/// The lines of stdin; `None` for any line that is not of the form.
fn ref_zeilen(text: &str) -> Option<Vec<RefZeile>> {
    text.lines()
        .filter(|z| !z.is_empty())
        .map(|z| match z.split(' ').collect::<Vec<_>>()[..] {
            [lokal_ref, lokal, remote_ref, remote]
                if hash_form(lokal)
                    && hash_form(remote)
                    && lokal.len() == remote.len()
                    && !remote_ref.is_empty() =>
            {
                Some(RefZeile {
                    lokal_ref: lokal_ref.to_owned(),
                    lokal: lokal.to_owned(),
                    remote_ref: remote_ref.to_owned(),
                    remote: remote.to_owned(),
                })
            }
            _ => None,
        })
        .collect()
}

/// Whether `name` names a ref below `refs/agenten/`, where the host puts the work of an agent (contract 13.3, Z78): in full or
/// without `refs/`, also as the start of an expression (`refs/agenten/x/arbeit^0`). Compared in the folding of the branch lock
/// ([`zweig_gefaltet`]): a file system that ignores case finds the same ref under `refs/Agenten/`.
fn ist_agentenref(name: &str) -> bool {
    let gefaltet = zweig_gefaltet(name);
    gefaltet
        .strip_prefix("refs/")
        .unwrap_or(&gefaltet)
        .starts_with("agenten/")
}

/// Whether a push of `quelle` sends the work of an agent in the repository of `ordner` (contract 13.3, Z78). `quelle` is the local
/// ref as git names it to the hook, or the text of a call (`HEAD`, a hash, an expression); `hash` is the object it stands for.
/// The text counts, then the ref git finds for it, through symbolic refs. A branch or a tag of the person is no such push,
/// whatever commit it stands on, and neither is another full ref name. Without such a name (a detached `HEAD`, a hash) the object
/// must not be the tip of a ref below `refs/agenten/`. A question git does not answer counts as yes (fail closed); deleting a ref
/// sends nothing.
pub(crate) fn vom_agenten(
    ordner: Option<&Path>,
    quelle: &str,
    hash: &str,
    wessen: Wessen<'_>,
) -> bool {
    if null_hash(hash) {
        return false;
    }
    if ist_agentenref(quelle) {
        return true;
    }
    let args = [
        os("rev-parse"),
        os("--verify"),
        os("--symbolic-full-name"),
        os("--end-of-options"),
        os(quelle),
    ];
    let Some(aus) = git(ordner, &args, wessen) else {
        return true;
    };
    let name = zeile(&aus).unwrap_or_default();
    if ist_agentenref(&name) {
        return true;
    }
    let eigener = name.starts_with("refs/heads/")
        || name.starts_with("refs/tags/")
        || (quelle.starts_with("refs/") && name.starts_with("refs/"));
    if eigener {
        return false;
    }
    // The second hash is the commit of an annotated tag.
    let args = [
        os("for-each-ref"),
        os("--format=%(objectname) %(*objectname)"),
        os("refs/agenten/"),
    ];
    git(ordner, &args, wessen).is_none_or(|spitzen| {
        String::from_utf8_lossy(&spitzen)
            .split_whitespace()
            .any(|h| h == hash)
    })
}

/// What the hook knows about the remote and the session for every line.
pub(crate) struct Lage {
    /// The URL the core checks: for ssh the host after `ssh -G` (see [`pruef_url`]).
    pub(crate) pruef_url: String,
    pub(crate) projekt: Option<String>,
    pub(crate) kunde: Option<String>,
    pub(crate) freigabe: Value,
    /// The branch HEAD of the remote points to; `None` when the remote does not name it.
    pub(crate) hauptzweig: Option<String>,
    /// The commits of this repository that a ref of the remote points to, as the remote names its refs (contract 13.3, OPEN
    /// 21); empty when the remote did not answer (fail closed: every pushed commit counts as new).
    pub(crate) am_remote: Vec<String>,
}

/// The refs of the remote as the remote says it (`git ls-remote --symref`), never from a local ref: the text of the answer.
/// git runs in `ausserhalb`, a folder of the product outside every repository, so no `url.<…>.insteadOf` of the agent leads
/// the query to another remote than the push (contract 13.3). Only https and ssh are asked; over ssh only when `befehl`, the
/// ssh program git takes for the push, is one trusted program without arguments: an argument such as `-o HostName` could lead
/// the push to another host than the query, and an argument of the agent must not run with the rights of a human. `None`
/// otherwise and when the query fails (then the pushed branch counts as the main branch and every pushed commit as new, fail
/// closed).
fn remote_lesen(url: &str, ausserhalb: &Path, befehl: Option<&[String]>) -> Option<String> {
    let ssh = match abfrage_weg(url, befehl)? {
        Abfrage::Https => None,
        Abfrage::Ssh(programm) => Some(programm),
    };
    let args = [os("ls-remote"), os("--symref"), os(url)];
    let befehl = git_befehl(Ort::Ausserhalb(ausserhalb), Ebenen::Fest, ssh, &args)?;
    String::from_utf8(ausfuehren(befehl, None)?).ok()
}

/// One query of the remote (see [`remote_lesen`]) for its main branch and for the commits of this repository its refs point to;
/// without an answer neither (fail closed).
fn remote_befragen(
    url: &str,
    ausserhalb: &Path,
    befehl: Option<&[String]>,
) -> (Option<String>, Vec<String>) {
    let antwort = remote_lesen(url, ausserhalb, befehl);
    let am_remote = antwort
        .as_deref()
        .and_then(remote_hashes)
        .and_then(|h| lokale_commits(&h))
        .unwrap_or_default();
    (antwort.as_deref().and_then(hauptzweig_aus), am_remote)
}

/// The branch HEAD of the remote points to, from the answer of [`remote_lesen`].
fn hauptzweig_aus(text: &str) -> Option<String> {
    text.lines().find_map(|z| {
        z.strip_prefix("ref: refs/heads/")?
            .strip_suffix("\tHEAD")
            .map(str::to_owned)
    })
}

/// The hashes the remote names in the answer of [`remote_lesen`] for `HEAD`, `refs/heads/…` and `refs/tags/…` (also the line
/// `…^{}` of a peeled tag), each once: lines `<hash>` TAB `<ref>`, besides the lines `ref: …` of a symbolic ref. Lines of
/// another namespace (`refs/pull/…` of forks, `refs/changes/…`, `refs/merge-requests/…`, anything else) bound nothing and
/// are ignored, not refused: a commit that hangs only there is a commit nobody of this history decided on (contract 13.3).
/// `None` when a line has another form (the answer is unreadable, fail closed), also a line that is ignored.
fn remote_hashes(text: &str) -> Option<BTreeSet<String>> {
    let mut hashes = BTreeSet::new();
    for z in text.lines() {
        if z.starts_with("ref: ") {
            continue;
        }
        let (hash, name) = z.split_once('\t')?;
        if !hash_form(hash) || name.is_empty() {
            return None;
        }
        if name == "HEAD" || name.starts_with("refs/heads/") || name.starts_with("refs/tags/") {
            hashes.insert(hash.to_owned());
        }
    }
    Some(hashes)
}

/// Of `hashes`, those that are a commit in this repository (`git cat-file --batch-check`); an object the repository does
/// not have, or that is no commit, bounds nothing. `None` when git fails or answers in another form.
pub(crate) fn lokale_commits(hashes: &BTreeSet<String>) -> Option<Vec<String>> {
    if hashes.is_empty() {
        return Some(Vec::new());
    }
    let eingabe: String = hashes.iter().flat_map(|h| [h.as_str(), "\n"]).collect();
    let args = [
        os("cat-file"),
        os("--batch-check=%(objectname) %(objecttype)"),
    ];
    let ort = Ort::Repo {
        ordner: None,
        wessen: Wessen::Hook,
    };
    let aus = ausfuehren(
        git_befehl(ort, Ebenen::Fest, None, &args)?,
        Some(eingabe.into_bytes()),
    )?;
    check_commits(&String::from_utf8(aus).ok()?, hashes)
}

/// The answer of `git cat-file --batch-check` in the form of [`lokale_commits`]: one line per asked hash, in order,
/// `<hash> <type>` or `<hash> missing`; the hashes of the commits.
fn check_commits(text: &str, hashes: &BTreeSet<String>) -> Option<Vec<String>> {
    let zeilen: Vec<&str> = text.lines().collect();
    if zeilen.len() != hashes.len() {
        return None;
    }
    let mut commits = Vec::new();
    for (z, h) in zeilen.iter().zip(hashes) {
        let (hash, art) = z.split_once(' ')?;
        if hash != h {
            return None;
        }
        if art == "commit" {
            commits.push(hash.to_owned());
        }
    }
    Some(commits)
}

/// The way [`remote_lesen`] asks the remote.
#[derive(Debug, PartialEq, Eq)]
enum Abfrage<'a> {
    Https,
    /// Over ssh with this one trusted program.
    Ssh(&'a str),
}

/// How [`remote_lesen`] asks the remote at `url`; `None` when it does not ask (another kind of URL, or ssh without
/// exactly one program in `befehl`).
fn abfrage_weg<'a>(url: &str, befehl: Option<&'a [String]>) -> Option<Abfrage<'a>> {
    match (ssh_teile(url), befehl) {
        (Some(_), Some([programm])) => Some(Abfrage::Ssh(programm.as_str())),
        (None, _) if ist_https(url) => Some(Abfrage::Https),
        _ => None,
    }
}

/// Whether `url` starts with `https://`, in any case.
pub(crate) fn ist_https(url: &str) -> bool {
    url.get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
}

/// Whether the object `hash` is a commit in this repository.
fn ist_commit(hash: &str) -> bool {
    git(
        None,
        &[
            os("cat-file"),
            os("-e"),
            OsStr::new(&format!("{hash}^{{commit}}")),
        ],
        Wessen::Hook,
    )
    .is_some()
}

/// The commit a pushed object stands for (an annotated tag is peeled).
fn commit_von(hash: &str) -> Option<String> {
    let aus = git(
        None,
        &[
            os("rev-parse"),
            os("--verify"),
            os("--quiet"),
            OsStr::new(&format!("{hash}^{{commit}}")),
        ],
        Wessen::Hook,
    )?;
    zeile(&aus).filter(|h| hash_form(h))
}

/// The most tag objects in one chain the hook follows; a longer chain is no input (fail closed).
const TAG_TIEFE: usize = 16;

/// The tag objects from `hash` down to the first object that is no tag, innermost first, each as an entry of `commits`
/// (contract 6.2, T1): the message, the tagger as author and committer (empty without a tagger); and the names in the head lines
/// `tag <name>` of these objects (D3). Both empty for a commit. `None` when git cannot read an object, a tag is no UTF-8, has no
/// name, or the chain is longer than [`TAG_TIEFE`].
fn tag_kette(hash: &str) -> Option<(Vec<Value>, Vec<String>)> {
    let mut aus = Vec::new();
    let mut namen = Vec::new();
    let mut h = hash.to_owned();
    for _ in 0..=TAG_TIEFE {
        let art = zeile(&git(
            None,
            &[os("cat-file"), os("-t"), OsStr::new(&h)],
            Wessen::Hook,
        )?)?;
        if art != "tag" {
            aus.reverse();
            namen.reverse();
            return Some((aus, namen));
        }
        let roh = git(
            None,
            &[os("cat-file"), os("tag"), OsStr::new(&h)],
            Wessen::Hook,
        )?;
        let (objekt, eintrag, name) = tag_lesen(&h, std::str::from_utf8(&roh).ok()?)?;
        aus.push(eintrag);
        namen.push(name);
        h = objekt;
    }
    None
}

/// One tag object as `git cat-file tag` prints it: the object it points to, its entry for `commits` and its name.
fn tag_lesen(hash: &str, text: &str) -> Option<(String, Value, String)> {
    let (kopf, nachricht) = text.split_once("\n\n").unwrap_or((text, ""));
    let mut objekt = None;
    let mut name = None;
    let mut wer = json!({"name": "", "mail": ""});
    for z in kopf.lines() {
        if let Some(o) = z.strip_prefix("object ") {
            objekt = Some(o.to_owned()).filter(|o| hash_form(o));
        } else if let Some(n) = z.strip_prefix("tag ") {
            name = Some(n.to_owned());
        } else if let Some(t) = z.strip_prefix("tagger ") {
            // `Name <mail> <time> <zone>`: the name before ` <`, the address up to the last `>`.
            let (name, rest) = t.split_once(" <").unwrap_or(("", t));
            let mail = rest.rsplit_once('>').map_or("", |(m, _)| m);
            wer = json!({"name": name, "mail": mail});
        }
    }
    Some((
        objekt?,
        json!({"hash": hash, "nachricht": nachricht, "autor": wer, "committer": wer}),
        name?,
    ))
}

/// The new commits from old to new (`git log` with the raw forms of author, committer and message), and the commits at their
/// border (the commits the remote already has, from which the trees are compared). The commits of `ausser` go to git on
/// stdin (`--stdin`), so a remote with many refs does not reach the limit of the command line.
fn neue_commits(kopf: &str, ausser: &[String]) -> Option<(Vec<Value>, Vec<String>)> {
    let ohne: String = ausser
        .iter()
        .flat_map(|h| ["^", h.as_str(), "\n"])
        .collect();
    let commits = log_lesen(&[kopf.into(), "--stdin".into()], Some(ohne.clone()))?;
    let args = [os("rev-list"), os("--boundary"), os(kopf), os("--stdin")];
    let ort = Ort::Repo {
        ordner: None,
        wessen: Wessen::Hook,
    };
    let aus = ausfuehren(
        git_befehl(ort, Ebenen::Fest, None, &args)?,
        Some(ohne.into_bytes()),
    )?;
    let grenze = String::from_utf8(aus).ok()?;
    let grenze = grenze
        .lines()
        .filter_map(|z| z.strip_prefix('-'))
        .map(str::to_owned)
        .collect();
    Some((commits, grenze))
}

/// `git log` over `revisionen` from old to new, with the raw forms `%an`, `%ae`, `%cn`, `%ce` and `%B` (never `%aN` and the
/// like, never a `.mailmap`); `eingabe` goes to stdin (with `--stdin` among `revisionen`).
fn log_lesen(revisionen: &[OsString], eingabe: Option<String>) -> Option<Vec<Value>> {
    let mut args: Vec<OsString> = vec![
        "-c".into(),
        "log.showSignature=false".into(),
        "-c".into(),
        "i18n.logOutputEncoding=UTF-8".into(),
        "log".into(),
        "--no-mailmap".into(),
        "--no-color".into(),
        "--reverse".into(),
        "--format=%H%x00%an%x00%ae%x00%cn%x00%ce%x00%B%x00".into(),
    ];
    args.extend(revisionen.iter().cloned());
    let refs: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
    let ort = Ort::Repo {
        ordner: None,
        wessen: Wessen::Hook,
    };
    commits_lesen(&ausfuehren(
        git_befehl(ort, Ebenen::Fest, None, &refs)?,
        eingabe.map(String::into_bytes),
    )?)
}

/// The output of `git log` with the format of [`log_lesen`]: records of six fields, each ended by NUL; git ends each
/// record with a line end, so the hash of every record after the first starts with one.
fn commits_lesen(aus: &[u8]) -> Option<Vec<Value>> {
    let text = std::str::from_utf8(aus).ok()?;
    let teile: Vec<&str> = text.split('\0').collect();
    let (rest, felder) = teile.split_last()?;
    if !rest.trim_matches('\n').is_empty() || felder.len() % 6 != 0 {
        return None;
    }
    felder
        .chunks(6)
        .map(|c| {
            let hash = c[0].strip_prefix('\n').unwrap_or(c[0]);
            hash_form(hash).then(|| {
                json!({
                    "hash": hash,
                    "nachricht": c[5],
                    "autor": {"name": c[1], "mail": c[2]},
                    "committer": {"name": c[3], "mail": c[4]},
                })
            })
        })
        .collect()
}

/// One changed path: what happened and the object of the content in the pushed tree (`None` for a deleted path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Aenderung {
    pub(crate) art: &'static str,
    pub(crate) objekt: Option<(String, bool)>,
}

/// The output of `git diff-tree -r -z --raw`: `:<mode> <mode> <hash> <hash> <status>` NUL `<pfad>` NUL, repeated. The first
/// entry of a path wins.
fn diff_lesen(aus: &[u8], ziel: &mut BTreeMap<Vec<u8>, Aenderung>) -> Option<()> {
    for (pfad, a) in diff_eintraege(aus)? {
        ziel.entry(pfad).or_insert(a);
    }
    Some(())
}

/// Every entry of the output of `git diff-tree -r -z --raw` (and of `git diff-index --raw -z`, which has the same form), in
/// its order, a path as often as it comes.
pub(crate) fn diff_eintraege(aus: &[u8]) -> Option<Vec<(Vec<u8>, Aenderung)>> {
    let mut eintraege = Vec::new();
    let mut teile = aus.split(|b| *b == 0);
    while let Some(kopf) = teile.next() {
        if kopf.is_empty() {
            continue;
        }
        let kopf = std::str::from_utf8(kopf).ok()?;
        let pfad = teile.next()?.to_vec();
        let f: Vec<&str> = kopf.strip_prefix(':')?.split(' ').collect();
        let [_, modus, _, hash, status] = f[..] else {
            return None;
        };
        let geloescht = status == "D";
        let art = match status {
            "A" => "neu",
            "D" => "geloescht",
            _ => "geaendert",
        };
        let objekt = (!geloescht).then(|| (hash.to_owned(), modus == "160000"));
        eintraege.push((pfad, Aenderung { art, objekt }));
    }
    Some(eintraege)
}

/// The output of `git ls-tree -r -z`: `<mode> <type> <hash>` TAB `<pfad>` NUL, repeated; every path is new.
fn baum_lesen(aus: &[u8], ziel: &mut BTreeMap<Vec<u8>, Aenderung>) -> Option<()> {
    for eintrag in aus.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let tab = eintrag.iter().position(|b| *b == b'\t')?;
        let kopf = std::str::from_utf8(&eintrag[..tab]).ok()?;
        let [modus, _, hash] = kopf.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        ziel.insert(
            eintrag[tab + 1..].to_vec(),
            Aenderung {
                art: "neu",
                objekt: Some((hash.to_owned(), modus == "160000")),
            },
        );
    }
    Some(())
}

/// The changes of the push in the repository of `ordner` (`None`: the current folder): the difference of the trees from every
/// border commit to the head with full content. Without a border every file of the head is new.
fn aenderungen(
    ordner: Option<&Path>,
    kopf: &str,
    grenze: &[String],
) -> Option<BTreeMap<Vec<u8>, Aenderung>> {
    let mut pfade: BTreeMap<Vec<u8>, Aenderung> = BTreeMap::new();
    if grenze.is_empty() {
        let aus = git(
            ordner,
            &[os("ls-tree"), os("-r"), os("-z"), os(kopf)],
            Wessen::Hook,
        )?;
        baum_lesen(&aus, &mut pfade)?;
    }
    for g in grenze {
        let aus = git(
            ordner,
            &[
                os("diff-tree"),
                os("-r"),
                os("-z"),
                os("--no-renames"),
                os("--no-textconv"),
                os("--no-ext-diff"),
                os("--raw"),
                os(g),
                os(kopf),
            ],
            Wessen::Hook,
        )?;
        diff_lesen(&aus, &mut pfade)?;
    }
    Some(pfade)
}

/// The changes of one input: each path with its change.
type Schicht = Vec<(Vec<u8>, Aenderung)>;

/// The versions of the paths that the new commits wrote and that the difference of the trees does not show (contract 13.3,
/// every commit on its own): each commit against each of its parents (`-m`, also a merge), a root commit against nothing.
/// Returned in layers: layer `i` holds the `i`-th such version of each path, so no path stands twice in one input.
fn fassungen(commits: &[Value], schon: &BTreeMap<Vec<u8>, Aenderung>) -> Option<Vec<Schicht>> {
    let mut je_pfad: BTreeMap<Vec<u8>, Vec<Aenderung>> = BTreeMap::new();
    for c in commits {
        let aus = git(
            None,
            &[
                os("diff-tree"),
                os("-r"),
                os("-z"),
                os("-m"),
                os("--root"),
                os("--no-commit-id"),
                os("--no-renames"),
                os("--no-textconv"),
                os("--no-ext-diff"),
                os("--raw"),
                os(c["hash"].as_str()?),
            ],
            Wessen::Hook,
        )?;
        for (pfad, a) in diff_eintraege(&aus)? {
            schicht_einordnen(&mut je_pfad, schon, pfad, a);
        }
    }
    Some(schichten(je_pfad))
}

/// Keeps a written version (not a deletion) of `pfad` once, unless the difference of the trees already holds it.
fn schicht_einordnen(
    je_pfad: &mut BTreeMap<Vec<u8>, Vec<Aenderung>>,
    schon: &BTreeMap<Vec<u8>, Aenderung>,
    pfad: Vec<u8>,
    a: Aenderung,
) {
    if a.objekt.is_none() || schon.get(&pfad).is_some_and(|s| s.objekt == a.objekt) {
        return;
    }
    let liste = je_pfad.entry(pfad).or_default();
    if !liste.iter().any(|x| x.objekt == a.objekt) {
        liste.push(a);
    }
}

/// Layer `i` holds the `i`-th version of each path.
fn schichten(je_pfad: BTreeMap<Vec<u8>, Vec<Aenderung>>) -> Vec<Schicht> {
    let mut aus: Vec<Schicht> = Vec::new();
    for (pfad, liste) in je_pfad {
        for (i, a) in liste.into_iter().enumerate() {
            if aus.len() <= i {
                aus.push(Vec::new());
            }
            aus[i].push((pfad.clone(), a));
        }
    }
    aus
}

/// The changes as the input names them, with full content read from the repository. The sizes of the blobs are read first
/// (`git cat-file --batch-check`); when they add up to more than [`GRENZE`] bytes no content is read and the answer is
/// `et.eingabe_gross` (contract 13.3, OPEN 17). A size that cannot be read is `et.eingabe` (fail closed).
fn als_json(ordner: Option<&Path>, pfade: Vec<(Vec<u8>, Aenderung)>) -> Result<Vec<Value>, Code> {
    let blobs: Vec<&str> = pfade
        .iter()
        .filter_map(|(_, a)| a.objekt.as_ref())
        .filter(|(_, gitlink)| !gitlink)
        .map(|(h, _)| h.as_str())
        .collect();
    groessen_pruefen(groessen_summe(ordner, &blobs).ok_or(Code::Eingabe)?, GRENZE)?;
    let mut inhalte = inhalte_lesen(ordner, &blobs)
        .ok_or(Code::Eingabe)?
        .into_iter();
    pfade
        .into_iter()
        .map(|(pfad, a)| {
            let pfad = String::from_utf8(pfad).ok()?;
            let inhalt = match a.objekt {
                None => Value::Null,
                // A submodule: its content is the hash of its commit.
                Some((h, true)) => json!({"text": h}),
                Some((_, false)) => {
                    let b = inhalte.next()?;
                    match String::from_utf8(b) {
                        Ok(t) => json!({"text": t}),
                        Err(e) => json!({"hex": hex(e.as_bytes())}),
                    }
                }
            };
            Some(json!({"pfad": pfad, "art": a.art, "inhalt": inhalt}))
        })
        .collect::<Option<Vec<Value>>>()
        .ok_or(Code::Eingabe)
}

/// `et.eingabe_gross` when the contents add up to more than `grenze` bytes. The input as JSON is never smaller than its contents,
/// so nothing that the check of the finished input lets pass is refused here.
pub(crate) fn groessen_pruefen(summe: usize, grenze: usize) -> Result<(), Code> {
    if summe > grenze {
        return Err(Code::EingabeGross);
    }
    Ok(())
}

/// The sum of the sizes of the blobs `hashes`, with `git cat-file --batch-check`; no content is read. `None` when git fails or
/// names a blob in another form.
pub(crate) fn groessen_summe(ordner: Option<&Path>, hashes: &[&str]) -> Option<usize> {
    if hashes.is_empty() {
        return Some(0);
    }
    let eingabe: Vec<u8> = hashes
        .iter()
        .flat_map(|h| format!("{h}\n").into_bytes())
        .collect();
    let ort = Ort::Repo {
        ordner,
        wessen: Wessen::Hook,
    };
    let befehl = git_befehl(
        ort,
        Ebenen::Fest,
        None,
        &[os("cat-file"), os("--batch-check")],
    )?;
    let aus = ausfuehren(befehl, Some(eingabe))?;
    check_lesen(&aus, hashes)
}

/// The output of `git cat-file --batch-check` for `hashes`: per blob `<hash> blob <groesse>` LF and nothing after. The sum of the
/// sizes; `None` for any other line, another hash, a missing line, a further line or a sum beyond `usize`.
fn check_lesen(aus: &[u8], hashes: &[&str]) -> Option<usize> {
    let text = std::str::from_utf8(aus).ok()?;
    let mut zeilen = text.split('\n');
    let mut summe: usize = 0;
    for h in hashes {
        let [hash, "blob", groesse] = zeilen.next()?.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        if hash != *h {
            return None;
        }
        summe = summe.checked_add(groesse.parse::<usize>().ok()?)?;
    }
    (zeilen.next() == Some("") && zeilen.next().is_none()).then_some(summe)
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter()
        .fold(String::with_capacity(b.len() * 2), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
}

/// The contents of the blobs, in their order, read with `git cat-file --batch` (no filter, no text conversion).
pub(crate) fn inhalte_lesen(ordner: Option<&Path>, hashes: &[&str]) -> Option<Vec<Vec<u8>>> {
    if hashes.is_empty() {
        return Some(Vec::new());
    }
    let eingabe: Vec<u8> = hashes
        .iter()
        .flat_map(|h| format!("{h}\n").into_bytes())
        .collect();
    let ort = Ort::Repo {
        ordner,
        wessen: Wessen::Hook,
    };
    let befehl = git_befehl(ort, Ebenen::Fest, None, &[os("cat-file"), os("--batch")])?;
    let aus = ausfuehren(befehl, Some(eingabe))?;
    batch_lesen(&aus, hashes)
}

/// The output of `git cat-file --batch` for `hashes`: per blob `<hash> blob <groesse>` LF, the content, LF; nothing after.
fn batch_lesen(aus: &[u8], hashes: &[&str]) -> Option<Vec<Vec<u8>>> {
    let mut rest = aus;
    let mut inhalte = Vec::with_capacity(hashes.len());
    for h in hashes {
        let ende = rest.iter().position(|b| *b == b'\n')?;
        let kopf = std::str::from_utf8(&rest[..ende]).ok()?;
        let [hash, "blob", groesse] = kopf.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        let groesse: usize = groesse.parse().ok()?;
        if hash != *h || rest.len() < ende + 1 + groesse + 1 || rest[ende + 1 + groesse] != b'\n' {
            return None;
        }
        inhalte.push(rest[ende + 1..ende + 1 + groesse].to_vec());
        rest = &rest[ende + 2 + groesse..];
    }
    rest.is_empty().then_some(inhalte)
}

/// Whether the remote hash bounds the new commits: not the zero hash (a new ref) and a commit of this repository
/// (`bekannt`). The refs the remote names bound them in any case (contract 13.3).
fn remote_als_grenze(remote: &str, bekannt: bool) -> bool {
    !null_hash(remote) && bekannt
}

/// The only element of `v`; `None` for none or more than one (fail closed).
fn genau_einer(v: Vec<Value>) -> Option<Value> {
    if v.len() != 1 {
        return None;
    }
    v.into_iter().next()
}

/// The places of the ssh program that the hook trusts for `ssh -G`: a system folder whose file the agent cannot write.
const SYSTEM_SSH: [&str; 4] = [
    "/usr/bin/ssh",
    "/bin/ssh",
    "/usr/local/bin/ssh",
    "C:\\Windows\\System32\\OpenSSH\\ssh.exe",
];

/// The URL the core checks (contract 13.3, H2): for a remote over ssh the host as `ssh -G` resolves it with `befehl`, the
/// program and arguments that git takes and that [`ssh_befehl`] trusts; every other remote as git hands it over. A remote over
/// ssh without a trusted program, or that `ssh -G` does not resolve, gets a form without normal form, so it counts as a
/// target repository (fail closed).
fn pruef_url(url: &str, befehl: Option<&[String]>) -> String {
    let Some((host, port, pfad)) = ssh_teile(url) else {
        return url.to_owned();
    };
    befehl
        .and_then(|befehl| ssh_hostname(befehl, host, port))
        .map_or_else(
            || format!("nicht-abbildbar://{url}"),
            |h| format!("ssh://{h}/{pfad}"),
        )
}

/// The variables by which the starter gives a session its configuration, without `GIT_CONFIG_VALUE_0`, the hook folder
/// (contract 13.3). None of the three keys touches ssh.
const STARTERWERTE: [(&str, &str); 6] = [
    ("GIT_CONFIG_COUNT", "3"),
    ("GIT_CONFIG_KEY_0", "core.hooksPath"),
    ("GIT_CONFIG_KEY_1", "gc.auto"),
    ("GIT_CONFIG_VALUE_1", "0"),
    ("GIT_CONFIG_KEY_2", "maintenance.auto"),
    ("GIT_CONFIG_VALUE_2", "false"),
];

/// Whether the variable `name` can name a configuration to git: every `GIT_CONFIG*` in any case but `GIT_CONFIG_NOSYSTEM`,
/// which only drops a source; the reading of `core.sshCommand` follows it (see [`sshcommand`]).
fn konfig_variable(name: &str) -> bool {
    name.to_ascii_uppercase().starts_with("GIT_CONFIG") && name != "GIT_CONFIG_NOSYSTEM"
}

/// Whether the variables of `umgebung` that name a configuration are exactly the ones of the starter: [`STARTERWERTE`], byte for
/// byte, and `GIT_CONFIG_VALUE_0`, which resolves to `hookordner`, the folder of the running hook. One more, one less or any
/// other number, key, value or order is not.
fn nur_starterwerte(umgebung: &[(String, String)], hookordner: &Path) -> bool {
    let gesetzt: Vec<(&str, &str)> = umgebung
        .iter()
        .filter(|(k, _)| konfig_variable(k))
        .map(|(k, w)| (k.as_str(), w.as_str()))
        .collect();
    gesetzt.len() == STARTERWERTE.len() + 1
        && STARTERWERTE.iter().all(|paar| gesetzt.contains(paar))
        && gesetzt.iter().any(|(k, w)| {
            *k == "GIT_CONFIG_VALUE_0"
                && std::fs::canonicalize(w).is_ok_and(|echt| echt == hookordner)
        })
}

/// The environment `roh` for [`ssh_befehl`]: without the configuration of the starter when it is exactly that
/// ([`nur_starterwerte`]), else with every variable. `None` when a variable `GIT_*` is not UTF-8: git reads it, and the hook
/// could not judge it. Any other such variable is left out.
fn ssh_umgebung(
    roh: Vec<(OsString, OsString)>,
    hookordner: &Path,
) -> Option<Vec<(String, String)>> {
    let mut umgebung = Vec::new();
    for (name, wert) in roh {
        let klar = name.to_string_lossy().to_ascii_uppercase();
        match (name.into_string(), wert.into_string()) {
            (Ok(n), Ok(w)) => umgebung.push((n, w)),
            _ if klar.starts_with("GIT_") => return None,
            _ => {}
        }
    }
    if nur_starterwerte(&umgebung, hookordner) {
        umgebung.retain(|(n, _)| !konfig_variable(n));
    }
    Some(umgebung)
}

/// The ssh program and its arguments as git would start it: `GIT_SSH_COMMAND`, else `core.sshCommand`, else `GIT_SSH`, else
/// `ssh` from `PATH`. `None` when `umgebung` holds a variable that names a configuration ([`konfig_variable`]: git may have read
/// another `core.sshCommand`; [`ssh_umgebung`] takes away the ones of the starter before), when the command holds a shell
/// character, when the program is not one of [`SYSTEM_SSH`] or the account could write it, when an argument is `-F`, `-J` or a
/// proxy option, and when `GIT_SSH_COMMAND` or `GIT_SSH` stands there in another spelling: git reads it under Windows.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn ssh_befehl(
    umgebung: &[(String, String)],
    sshcommand: Option<&str>,
    wer: &Wer,
) -> Option<Vec<String>> {
    let wert = |n: &str| {
        umgebung
            .iter()
            .find(|(k, _)| k == n)
            .map(|(_, v)| v.as_str())
    };
    let andere_schreibweise = |k: &str| {
        ["GIT_SSH_COMMAND", "GIT_SSH"]
            .iter()
            .any(|n| k != *n && k.eq_ignore_ascii_case(n))
    };
    if umgebung
        .iter()
        .any(|(k, _)| konfig_variable(k) || andere_schreibweise(k))
    {
        return None;
    }
    let woerter: Vec<String> = if let Some(b) = wert("GIT_SSH_COMMAND").or(sshcommand) {
        befehl_woerter(b)?
    } else if let Some(p) = wert("GIT_SSH") {
        vec![p.to_owned()]
    } else {
        vec![im_path(wert("PATH")?)?.to_string_lossy().into_owned()]
    };
    let (programm, args) = woerter.split_first()?;
    (vertrautes_ssh(Path::new(programm), wer) && args_erlaubt(args)).then_some(woerter)
}

/// Whether git ran without the system configuration: `GIT_CONFIG_NOSYSTEM` is `1` or `true`. git reads the variable as a switch;
/// with any other value (`0`, `false`) it may read the system scope, whose ssh command the hook must not miss: [`Unlesbar`].
fn ohne_systemkonfiguration(umgebung: &[(String, String)]) -> Result<bool, Unlesbar> {
    let werte: Vec<&str> = umgebung
        .iter()
        .filter(|(k, _)| k == "GIT_CONFIG_NOSYSTEM")
        .map(|(_, w)| w.as_str())
        .collect();
    if werte.iter().any(|w| !matches!(*w, "1" | "true")) {
        return Err(Unlesbar);
    }
    Ok(!werte.is_empty())
}

/// The `core.sshCommand` that git took for the push in the repository of `ordner` (`None`: the current folder): read with
/// [`Ebenen::WieDerPush`], the last value of system, user and repository (see [`letzter_wert`]); with `GIT_CONFIG_NOSYSTEM`
/// in the environment of the push none of the system. `Ok(None)`: not set. [`Unlesbar`]: git has a value the hook cannot read, or
/// git fails; the fixed value of the command line is always there, so a failure never means "not set".
fn sshcommand(
    ordner: Option<&Path>,
    umgebung: &[(String, String)],
) -> Result<Option<String>, Unlesbar> {
    let ohne_system = ohne_systemkonfiguration(umgebung)?;
    let ort = Ort::Repo {
        ordner,
        wessen: Wessen::Hook,
    };
    let args = [
        os("config"),
        os("--show-scope"),
        os("-z"),
        os("--get-all"),
        os("core.sshCommand"),
    ];
    let befehl = git_befehl(ort, Ebenen::WieDerPush, None, &args).ok_or(Unlesbar)?;
    let aus = ausfuehren(befehl, None).ok_or(Unlesbar)?;
    letzter_wert(&aus, ohne_system)
}

/// The words of a command without any shell character; `None` with one.
fn befehl_woerter(befehl: &str) -> Option<Vec<String>> {
    if befehl.contains(|c: char| "$`\\'\";|&<>()*?[]{}~#!\n".contains(c)) {
        return None;
    }
    let woerter: Vec<String> = befehl.split_whitespace().map(str::to_owned).collect();
    (!woerter.is_empty()).then_some(woerter)
}

/// The first file `ssh` in the folders of `path`.
fn im_path(path: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|d| d.join("ssh"))
        .find(|p| p.is_file())
}

/// Whether `programm` is one of [`SYSTEM_SSH`] after resolving links, and neither it nor its folder is writable for `wer`.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn vertrautes_ssh(programm: &Path, wer: &Wer) -> bool {
    let Ok(echt) = std::fs::canonicalize(programm) else {
        return false;
    };
    let bekannt = SYSTEM_SSH
        .iter()
        .filter_map(|s| std::fs::canonicalize(s).ok())
        .any(|s| s == echt);
    bekannt
        && [Some(echt.as_path()), echt.parent()]
            .into_iter()
            .flatten()
            .all(|p| !eintrag_schreibbar(p, wer, false))
}

/// Arguments without another configuration file (`-F`), a jump host (`-J`) or a proxy command (`-o ProxyCommand`,
/// `-o ProxyJump`, in any case and form).
fn args_erlaubt(args: &[String]) -> bool {
    let mut vorher_o = false;
    for a in args {
        let klein = a.to_ascii_lowercase();
        let option = if vorher_o {
            Some(klein.as_str())
        } else {
            klein.strip_prefix("-o")
        };
        if a.starts_with("-F") || a.starts_with("-J") {
            return false;
        }
        if let Some(o) = option.filter(|o| !o.is_empty()) {
            let o = o.trim_start();
            if o.starts_with("proxycommand") || o.starts_with("proxyjump") {
                return false;
            }
        }
        vorher_o = a == "-o";
    }
    !vorher_o
}

/// The host that `ssh -G` names for `host` (and `port`) with the program and arguments of `befehl`; `None` when ssh fails
/// or its output does not name exactly one host.
fn ssh_hostname(befehl: &[String], host: &str, port: Option<&str>) -> Option<String> {
    let (programm, args) = befehl.split_first()?;
    let mut c = Command::new(programm);
    c.args(args).arg("-G");
    if let Some(p) = port {
        c.args(["-p", p]);
    }
    let aus = c
        .arg("--")
        .arg(host)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !aus.status.success() {
        return None;
    }
    hostname_lesen(&String::from_utf8(aus.stdout).ok()?)
}

/// The one line `hostname <name>` of the output of `ssh -G`; `None` without one, with two or with an empty name.
fn hostname_lesen(text: &str) -> Option<String> {
    let mut namen = text.lines().filter_map(|z| z.strip_prefix("hostname "));
    let name = namen.next()?.trim();
    (namen.next().is_none() && !name.is_empty() && !name.contains(char::is_whitespace))
        .then(|| name.to_owned())
}

/// Stage 8 of the hook after the core: a target that is no target repository is refused with `et.ziel_nicht_eingetragen`,
/// unless `hook.json` allows foreign targets.
fn nachstufe_8(e: Entscheid, fremde_ziele: bool) -> Entscheid {
    if e.ergebnis != Ergebnis::NichtEingetragen || fremde_ziele {
        return e;
    }
    Entscheid {
        ergebnis: Ergebnis::Abgelehnt,
        code: Some(Code::ZielNichtEingetragen),
        funde: Vec::new(),
        anzahl: 0,
        weitere: 0,
        ausgeschlossen: None,
        uebernommen: None,
        freigabe: None,
    }
}

/// Stage 17 of the hook after the core and stage 8: an open working folder (`offen`) refuses with `et.entwurf_offen`, before the
/// marking of single files (`et.entwurf`) and stage 18; an earlier stage keeps its refusal.
fn nachstufe_17(e: Entscheid, offen: bool) -> Entscheid {
    let spaeter = matches!(
        e.code,
        None | Some(Code::Entwurf | Code::Identitaet | Code::Trailer)
    );
    if !offen || !spaeter {
        return e;
    }
    Entscheid {
        ergebnis: Ergebnis::Abgelehnt,
        code: Some(Code::EntwurfOffen),
        funde: Vec::new(),
        anzahl: 0,
        weitere: 0,
        ausgeschlossen: None,
        uebernommen: None,
        freigabe: None,
    }
}

/// The stages of the hook after the core: stage 8, then stage 17.
fn nachstufen(e: Entscheid, datei: &HookDatei, wer: &Wer) -> Entscheid {
    nachstufe_17(
        nachstufe_8(e, datei.fremde_ziele),
        stufe_17_offen(datei, wer),
    )
}

/// Stage 17 of the hook: whether the state of the draft of the session refuses the whole push (contract 10.3, state `offen`).
fn stufe_17_offen(datei: &HookDatei, wer: &Wer) -> bool {
    datei
        .entwurf
        .as_deref()
        .is_some_and(|p| entwurf_offen(p, wer))
        && entwurf_sperrt(datei_lesen(&datei.pflichten, DATEI_GRENZE))
}

/// Whether stage 17 is on for the duty file: `entwurfsmarkierung` and `entwurf_sperrt`. A file that cannot be read or is not
/// valid counts as on; the core refuses it at its own stage first.
fn entwurf_sperrt(roh: Option<Vec<u8>>) -> bool {
    roh.and_then(|r| crate::pflichten::Pflichten::laden(&r).ok())
        .is_none_or(|p| p.entwurfsmarkierung && p.entwurf_sperrt)
}

/// Whether the state file `pfad` of the draft of the session refuses the push (contract 10.3, state `offen`): its folder must be
/// a folder of no own account ([`Wer`]; root counts as own while the process runs as uid 0) with exactly the mode 0711, and no
/// folder above it may be writable ([`ueber_dem_ordner_frei`]); then only a missing file (`ENOENT`, without following a link) is
/// no state. Every other answer refuses (fail closed). The hook never reads the file. Under other systems than Unix the folder
/// cannot be checked: always refused.
fn entwurf_offen(pfad: &Path, wer: &Wer) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let ordner_gut = pfad
            .parent()
            .and_then(|o| std::fs::symlink_metadata(o).ok())
            .is_some_and(|m| m.is_dir() && !wer.besitzt(m.uid()) && (m.mode() & 0o7777) == 0o711)
            && pfad.parent().is_some_and(|o| ueber_dem_ordner_frei(o, wer));
        let fehlt = matches!(
            std::fs::symlink_metadata(pfad),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound
        );
        !ordner_gut || !fehlt
    }
    #[cfg(not(unix))]
    {
        let _ = (pfad, wer);
        true
    }
}

/// Whether no folder above `ordner` is writable for `wer`, by the rule for a folder above of [`ordner_pruefen`] (the sticky bit
/// keeps others out, a read-only root may belong to the account): every folder above its resolved place, and every folder that
/// holds a link on its way ([`glied_ordner`]) with the folders above that one. Whoever may write one of them puts another folder
/// at the place. `false` when the way cannot be read (fail closed).
#[cfg_attr(
    windows,
    allow(
        dead_code,
        reason = "Windows has no state of the draft; it always refuses"
    )
)]
fn ueber_dem_ordner_frei(ordner: &Path, wer: &Wer) -> bool {
    let (Ok(echt), Some(halter)) = (std::fs::canonicalize(ordner), glied_ordner(ordner)) else {
        return false;
    };
    echt.ancestors()
        .skip(1)
        .chain(halter.iter().flat_map(|h| h.ancestors()))
        .all(|p| !eintrag_schreibbar(p, wer, true))
}

/// The hook folder of the work tree `baum` after its checks (contract 13.3), resolved, with `hook.json` and whom its rights are
/// judged for. The account comes from `hook.json`; whether `hook.json` may be trusted is the check of its rights. No path of
/// `hook.json` may lie below the work tree.
fn hook_datei(baum: &Path) -> Result<(PathBuf, HookDatei, Wer), Code> {
    let ordner_roh = hookpfad_im_hook(Path::new(".")).ok_or(Code::HookpfadFalsch)?;
    let ordner = std::fs::canonicalize(&ordner_roh).map_err(|_| Code::HookFehlt)?;
    let datei = HookDatei::lesen(&ordner)?;
    let wer = wer_im_hook(&datei.konto, baum);
    ordner_pruefen(&ordner, &wer)?;
    if datei.pfade().any(|p| unter(p, baum)) {
        return Err(Code::HookordnerSchreibbar);
    }
    Ok((ordner, datei, wer))
}

/// The input of `pruefe` for one line of stdin (contract 13.3), as JSON.
pub(crate) fn eingabe_fuer(z: &RefZeile, lage: &Lage) -> Result<Vec<Value>, Code> {
    // A branch without `refs/heads/`; every other ref (a tag, `refs/for/main`) by its full name, which the core treats as a ref
    // without a branch (contract 9.1, Z1).
    let ast = z.remote_ref.strip_prefix("refs/heads/").map(str::to_owned);
    let zweig = ast.clone().unwrap_or_else(|| z.remote_ref.clone());
    // Without the word of the remote every branch counts as its main branch (fail closed).
    let hauptzweig = lage
        .hauptzweig
        .clone()
        .or(ast)
        .unwrap_or_else(|| "main".to_owned());
    let mut schichten_json: Vec<Vec<Value>> = Vec::new();
    let (mut commits, aenderungen) = if null_hash(&z.lokal) {
        // Deleting a ref writes as well: one commit that stands for the delete, with the zero hash and no identity.
        let leer = json!({"name": "", "mail": ""});
        (
            vec![json!({"hash": z.lokal, "nachricht": "", "autor": leer, "committer": leer})],
            Vec::new(),
        )
    } else {
        let kopf = commit_von(&z.lokal).ok_or(Code::Eingabe)?;
        // Bounded by the refs of the remote as the remote names them, and by the old hash of the line, which git took from the
        // remote as well; a local ref never bounds (contract 13.3, OPEN 21).
        let mut ausser = lage.am_remote.clone();
        if remote_als_grenze(&z.remote, ist_commit(&z.remote)) {
            ausser.push(z.remote.clone());
        }
        let (commits, grenze) = neue_commits(&kopf, &ausser).ok_or(Code::Eingabe)?;
        if commits.is_empty() {
            // No new commit (a branch made at a commit the remote has): the head itself stands for the push.
            let kopf_commit = log_lesen(&["-1".into(), kopf.clone().into()], None)
                .and_then(genau_einer)
                .ok_or(Code::Eingabe)?;
            (vec![kopf_commit], Vec::new())
        } else {
            let pfade = aenderungen(None, &kopf, &grenze).ok_or(Code::Eingabe)?;
            for s in fassungen(&commits, &pfade).ok_or(Code::Eingabe)? {
                schichten_json.push(als_json(None, s)?);
            }
            let haupt = als_json(None, pfade.into_iter().collect())?;
            (commits, haupt)
        }
    };
    // An annotated tag: each tag object of the chain after the commits, the pushed object last (contract 6.2, T1). A name in the
    // head of a tag object that differs from the name of the ref is checked as a ref name of its own (D3).
    let mut tagnamen: BTreeSet<String> = BTreeSet::new();
    if !null_hash(&z.lokal) {
        let (eintraege, namen) = tag_kette(&z.lokal).ok_or(Code::Eingabe)?;
        commits.extend(eintraege);
        tagnamen.extend(namen.iter().map(|n| format!("refs/tags/{n}")));
        tagnamen.remove(&zweig);
    }
    let eingabe = |zweig: &str, aenderungen: Vec<Value>| {
        json!({
            "fassung": 1,
            "seite": "push",
            "projekt": lage.projekt,
            "kunde": lage.kunde,
            "ziel": {"url": lage.pruef_url, "zweig": zweig, "hauptzweig": hauptzweig},
            "commits": commits,
            "aenderungen": aenderungen,
            "freigabe": lage.freigabe,
        })
    };
    // The difference of the trees first, then each layer of the versions in between (contract 13.3, every commit on its own),
    // then the difference once more under each other name of a tag object.
    let weitere: Vec<Value> = tagnamen
        .iter()
        .map(|n| eingabe(n, aenderungen.clone()))
        .collect();
    Ok(std::iter::once(aenderungen)
        .chain(schichten_json)
        .map(|a| eingabe(&zweig, a))
        .chain(weitere)
        .collect())
}

/// Project and customer of a push: the session wins; without one the mapping of the remote (13.3), the customer then unknown.
fn projekt_und_kunde(
    datei: &HookDatei,
    optionen: &Optionen,
    pruef_url: &str,
) -> Result<(Option<String>, Option<String>), Code> {
    Ok(match wahlweise_lesen(datei.sitzung.as_ref())? {
        Some(b) => {
            let (p, k) = sitzung_lesen(&b).ok_or(Code::Eingabe)?;
            (Some(p), k)
        }
        None => (projekt_der_zuordnung(optionen, pruef_url), None),
    })
}

/// The project of `url` in `push_tor.repo_projekte` (13.3); `None` without a mapping or for a URL without a normal form.
pub(crate) fn projekt_der_zuordnung(optionen: &Optionen, url: &str) -> Option<String> {
    normalform(url).and_then(|n| {
        optionen
            .repo_projekte
            .iter()
            .find(|(k, _)| n.gleich(k))
            .map(|(_, p)| p.clone())
    })
}

/// The hook: the files of `hook.json`, then one decision per line of stdin. The first refusal or error answers; without one,
/// the answer of the line that used an approval, else of the last line.
fn hook(remote: &OsStr, url: &OsStr, stdin: &mut dyn Read) -> Result<Ausgang, Code> {
    let (Some(_), Some(url)) = (remote.to_str(), url.to_str()) else {
        return Err(Code::Eingabe);
    };
    vertrautes_git().ok_or(Code::Intern)?;
    hookleer_pruefen()?;
    leere_konfig_vorab();
    let baum = arbeitsbaum(Path::new("."), Wessen::Hook).ok_or(Code::Intern)?;
    let (ordner, datei, wer) = hook_datei(&baum)?;
    git_waehlen(&datei, &wer)?;
    let optionen = datei_lesen(&datei.optionen, DATEI_GRENZE)
        .and_then(|roh| Optionen::laden(&roh).ok())
        .ok_or(Code::VorgabeUngueltig)?;
    // The duty file is required in hook.json even where the core would not read it (fail closed); its content counts at stage 9.
    if !datei.pflichten.is_file() {
        return Err(Code::PflichtenUngueltig);
    }
    let roh = begrenzt_lesen(stdin, GRENZE).ok_or(Code::Eingabe)?;
    let zeilen = String::from_utf8(roh)
        .ok()
        .and_then(|t| ref_zeilen(&t))
        .ok_or(Code::Eingabe)?;
    let verbraucht_roh = wahlweise_lesen(datei.verbraucht.as_ref())?;
    let verbraucht = match verbraucht_roh {
        None => Vec::new(),
        Some(_) => datei
            .verbraucht
            .as_deref()
            .and_then(verbraucht_lesen)
            .ok_or(Code::Eingabe)?,
    };
    let freigabe = match wahlweise_lesen(datei.freigabe.as_ref())? {
        None => Value::Null,
        Some(b) => crate::json::lesen(&b).map_err(|_| Code::Eingabe)?,
    };
    // An approval without a list of used ones could pass again: refused, whether hook.json names no list or the file is
    // missing (contract 6.1 and 13.3, F1 and F2, fail closed).
    if !freigabe.is_null() && verbraucht_roh.is_none() {
        return Err(Code::Eingabe);
    }
    let (befehl, pruef_url) = ssh_und_ziel(url, &wer, &ordner);
    let (projekt, kunde) = projekt_und_kunde(&datei, &optionen, &pruef_url)?;
    let (hauptzweig, am_remote) = remote_befragen(url, &ordner, befehl.as_deref());
    let lage = Lage {
        pruef_url,
        projekt,
        kunde,
        freigabe,
        hauptzweig,
        am_remote,
    };
    let pflichten = datei.pflichten.clone();
    let eingaben = zeilen.iter().flat_map(|z| {
        let agentenref = vom_agenten(None, &z.lokal_ref, &z.lokal, Wessen::Hook);
        match eingabe_fuer(z, &lage) {
            Ok(v) => v
                .into_iter()
                .map(|wert| (agentenref, Ok(wert)))
                .collect::<Vec<_>>(),
            Err(c) => vec![(agentenref, Err(c))],
        }
    });
    let entscheide = eingaben.map(|(agentenref, wert)| -> Result<Entscheid, Code> {
        let bytes = eingabe_bytes(&wert?, GRENZE)?;
        let eingabe = Eingabe::lesen(&bytes, Seite::Push)?;
        drop(bytes);
        let e = entscheide_ref(
            &eingabe,
            &optionen,
            || datei_lesen(&pflichten, DATEI_GRENZE),
            &verbraucht,
            agentenref,
        );
        Ok(nachstufen(e, &datei, &wer))
    });
    // No line: git sends nothing, and the gate has nothing to decide.
    let entscheid = antwort_waehlen(entscheide)?.unwrap_or(Entscheid {
        ergebnis: Ergebnis::NichtEingetragen,
        code: None,
        funde: Vec::new(),
        anzahl: 0,
        weitere: 0,
        ausgeschlossen: None,
        uebernommen: None,
        freigabe: None,
    });
    // The used approval is entered before git sends anything: a failed push needs a new approval (contract 6.3).
    if let Some(kennung) = &entscheid.freigabe {
        let pfad = datei.verbraucht.as_deref().ok_or(Code::Eingabe)?;
        verbrauch_eintragen(pfad, kennung)?;
    }
    Ok(Ausgang::entschieden(&entscheid))
}

/// The ssh program git takes for the push (see [`ssh_befehl`], from the environment of the hook in `hookordner`) and the URL the
/// core checks (see [`pruef_url`]).
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn ssh_und_ziel(url: &str, wer: &Wer, hookordner: &Path) -> (Option<Vec<String>>, String) {
    let befehl = ssh_umgebung(std::env::vars_os().collect(), hookordner).and_then(|umgebung| {
        let sshcommand = sshcommand(None, &umgebung).ok()?;
        ssh_befehl(&umgebung, sshcommand.as_deref(), wer)
    });
    let pruef_url = pruef_url(url, befehl.as_deref());
    (befehl, pruef_url)
}

/// At most `grenze` bytes from `ein`; `None` when it holds more or cannot be read.
pub(crate) fn begrenzt_lesen(ein: &mut dyn Read, grenze: usize) -> Option<Vec<u8>> {
    let mut roh = Vec::new();
    if ein.take(grenze as u64 + 1).read_to_end(&mut roh).is_err() || roh.len() > grenze {
        return None;
    }
    Some(roh)
}

/// The input as JSON bytes; `et.eingabe_gross` beyond `grenze` bytes.
pub(crate) fn eingabe_bytes(wert: &Value, grenze: usize) -> Result<Vec<u8>, Code> {
    let bytes = serde_json::to_vec(wert).map_err(|_| Code::Intern)?;
    if bytes.len() > grenze {
        return Err(Code::EingabeGross);
    }
    Ok(bytes)
}

/// The answer over the decisions of all lines, read in order: the first error or refusal ends it; without one the
/// decision that used an approval, else the last; `None` without a line.
pub(crate) fn antwort_waehlen(
    entscheide: impl Iterator<Item = Result<Entscheid, Code>>,
) -> Result<Option<Entscheid>, Code> {
    let mut antwort: Option<Entscheid> = None;
    for e in entscheide {
        let e = e?;
        if e.ergebnis == Ergebnis::Abgelehnt {
            return Ok(Some(e));
        }
        if antwort.as_ref().is_none_or(|a| a.freigabe.is_none()) {
            antwort = Some(e);
        }
    }
    Ok(antwort)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An account in the form of the platform: a uid under POSIX, a SID in text form under Windows (contract 13.4).
    #[cfg(not(windows))]
    const KONTO: &str = "501";
    #[cfg(windows)]
    const KONTO: &str = "S-1-5-21-1-2-3-1001";

    /// `roh` with every `"konto":"501"` and `"konto":"7"` replaced by [`KONTO`].
    fn mit_konto(roh: &[u8]) -> Vec<u8> {
        let ziel = format!("\"konto\":\"{KONTO}\"");
        String::from_utf8_lossy(roh)
            .replace("\"konto\":\"501\"", &ziel)
            .replace("\"konto\":\"7\"", &ziel)
            .into_bytes()
    }

    /// The own account `konto` alone, without the uid of the process.
    #[cfg(not(windows))]
    fn nur(konto: u32) -> Wer {
        Wer {
            konto,
            prozess: None,
        }
    }

    /// Someone who is not the owner of any file of the tests.
    fn fremd() -> Wer {
        #[cfg(not(windows))]
        {
            nur(4242)
        }
        #[cfg(windows)]
        {
            crate::sys::windows::wer(
                &konto_aus_text(KONTO).expect("account"),
                "S-1-15-2-1-2-3-4-5-6-7",
            )
            .expect("app container")
        }
    }

    #[test]
    fn the_path_of_the_options_comes_from_hook_json_of_the_same_account() {
        #[cfg(not(windows))]
        let (ordner, anderes) = ("/h", "502");
        #[cfg(windows)]
        let (ordner, anderes) = ("C:\\\\h", "S-1-5-21-1-2-3-1002");
        let datei = |fassung: u8, optionen: &str| {
            mit_konto(
                format!(
                    r#"{{"fassung":{fassung},"konto":"7","optionen":"{optionen}","pflichten":"{ordner}/p.json"}}"#
                )
                .as_bytes(),
            )
        };
        let gut = datei(1, &format!("{ordner}/optionen.json"));
        let erwartet = PathBuf::from(format!("{ordner}/optionen.json").replace("\\\\", "\\"));
        assert_eq!(optionen_pfad(&gut, KONTO), Some(erwartet));
        assert_eq!(optionen_pfad(&gut, anderes), None);
        assert_eq!(optionen_pfad(&gut, ""), None);
        assert_eq!(
            optionen_pfad(&datei(2, &format!("{ordner}/optionen.json")), KONTO),
            None
        );
        assert_eq!(optionen_pfad(&datei(1, "optionen.json"), KONTO), None);
    }

    #[test]
    fn fremde_ziele_in_hook_json() {
        let basis = r#""fassung":1,"konto":"7","optionen":"/o","pflichten":"/p""#;
        let lies = |zusatz: &str| {
            HookDatei::aus_bytes(&mit_konto(format!("{{{basis}{zusatz}}}").as_bytes()))
        };
        assert!(
            lies(r#","fremde_ziele":"erlauben""#)
                .expect("form")
                .fremde_ziele
        );
        for z in [
            "",
            r#","fremde_ziele":"ablehnen""#,
            r#","fremde_ziele":null"#,
            r#","fremde_ziele":true"#,
            r#","fremde_ziele":"Erlauben""#,
        ] {
            assert!(!lies(z).expect("form").fremde_ziele, "{z}");
        }
    }

    #[test]
    fn stufe_8_nach_dem_kern() {
        let aus = ent(Ergebnis::NichtEingetragen, Some("fg-1"));
        let n = nachstufe_8(aus.clone(), false);
        assert_eq!(n.ergebnis, Ergebnis::Abgelehnt);
        assert_eq!(n.code, Some(Code::ZielNichtEingetragen));
        assert_eq!(n.freigabe, None);
        assert_eq!(nachstufe_8(aus.clone(), true), aus);
        for e in [ent(Ergebnis::Erlaubt, None), ent(Ergebnis::Abgelehnt, None)] {
            assert_eq!(nachstufe_8(e.clone(), false), e);
            assert_eq!(nachstufe_8(e.clone(), true), e);
        }
        assert_eq!(Code::ZielNichtEingetragen.rc(), 1);
    }

    fn aend(art: &'static str, h: Option<&str>) -> Aenderung {
        Aenderung {
            art,
            objekt: h.map(|h| (h.to_owned(), false)),
        }
    }

    #[test]
    fn fassungen_in_schichten() {
        let mut schon = BTreeMap::new();
        schon.insert(b"a".to_vec(), aend("geaendert", Some("a3")));
        let mut je = BTreeMap::new();
        for (pfad, h) in [
            ("a", Some("a1")),
            ("a", Some("a2")),
            ("a", Some("a3")),
            ("a", Some("a1")),
            ("b", Some("b1")),
            ("c", None),
        ] {
            schicht_einordnen(&mut je, &schon, pfad.as_bytes().to_vec(), aend("neu", h));
        }
        let s = schichten(je);
        assert_eq!(
            s,
            vec![
                vec![
                    (b"a".to_vec(), aend("neu", Some("a1"))),
                    (b"b".to_vec(), aend("neu", Some("b1")))
                ],
                vec![(b"a".to_vec(), aend("neu", Some("a2")))],
            ]
        );
        assert_eq!(
            schichten(BTreeMap::new()),
            Vec::<Vec<(Vec<u8>, Aenderung)>>::new()
        );
        let mut nur_geloescht = BTreeMap::new();
        nur_geloescht.insert(b"a".to_vec(), aend("geloescht", None));
        let mut je = BTreeMap::new();
        schicht_einordnen(
            &mut je,
            &nur_geloescht,
            b"a".to_vec(),
            aend("neu", Some("a1")),
        );
        assert_eq!(je.len(), 1);
    }

    #[test]
    fn diff_eintraege_behalten_jede_zeile() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let z = "0".repeat(40);
        let aus = format!(
            ":100644 100644 {a} {b} M\0x\0:100644 100644 {a} {a} M\0x\0:100644 000000 {a} {z} D\0y\0"
        );
        let e = diff_eintraege(aus.as_bytes()).expect("form");
        assert_eq!(e.len(), 3);
        assert_eq!(
            e[0],
            (
                b"x".to_vec(),
                Aenderung {
                    art: "geaendert",
                    objekt: Some((b.clone(), false))
                }
            )
        );
        assert_eq!(
            e[1],
            (
                b"x".to_vec(),
                Aenderung {
                    art: "geaendert",
                    objekt: Some((a.clone(), false))
                }
            )
        );
        assert_eq!(
            e[2],
            (
                b"y".to_vec(),
                Aenderung {
                    art: "geloescht",
                    objekt: None
                }
            )
        );
    }

    #[test]
    fn woerter_eines_ssh_befehls() {
        assert_eq!(
            befehl_woerter("/usr/bin/ssh  -o  A=b"),
            Some(vec![
                "/usr/bin/ssh".to_owned(),
                "-o".to_owned(),
                "A=b".to_owned()
            ])
        );
        assert_eq!(befehl_woerter("   "), None);
        for b in [
            "ssh $X",
            "ssh `x`",
            "ssh \\x",
            "ssh 'x'",
            "ssh \"x\"",
            "ssh;x",
            "ssh|x",
            "ssh&x",
            "ssh>x",
            "ssh<x",
            "ssh(x)",
            "ssh *",
            "ssh ?",
            "ssh [x]",
            "ssh {x}",
            "~/ssh",
            "ssh #",
            "ssh !",
            "ssh\nx",
        ] {
            assert_eq!(befehl_woerter(b), None, "{b}");
        }
    }

    #[test]
    fn erlaubte_ssh_argumente() {
        let a = |v: &[&str]| args_erlaubt(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert!(a(&[]));
        assert!(a(&[
            "-o",
            "HostName=h.example",
            "-p",
            "22",
            "-oBatchMode=yes",
            "-v"
        ]));
        for v in [
            &["-F", "/x"][..],
            &["-F/x"],
            &["-J", "h"],
            &["-Jh"],
            &["-o", "ProxyCommand=nc %h"],
            &["-o", "proxyjump=h"],
            &["-oProxyCommand=x"],
            &["-o", " ProxyJump h"],
            &["-o"],
        ] {
            assert!(!a(v), "{v:?}");
        }
    }

    #[test]
    fn hostname_aus_ssh_g() {
        assert_eq!(
            hostname_lesen("user git\nhostname h.example\nport 22\n").as_deref(),
            Some("h.example")
        );
        for t in [
            "",
            "port 22\n",
            "hostname \n",
            "hostname a\nhostname b\n",
            "hostname a b\n",
            "xhostname a\n",
        ] {
            assert_eq!(hostname_lesen(t), None, "{t:?}");
        }
    }

    fn u(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(k, w)| ((*k).to_owned(), (*w).to_owned()))
            .collect()
    }

    /// A fresh repository in the temporary folder, `git` run there with a fixed identity; removed by the caller.
    fn testrepo(name: &str) -> (PathBuf, impl Fn(&[&str]) -> String) {
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let o = ordner.clone();
        let g = move |args: &[&str]| {
            let aus = Command::new("git")
                .args(args)
                .current_dir(&o)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
                .output()
                .expect("git");
            assert!(aus.status.success(), "git {args:?}");
            String::from_utf8(aus.stdout)
                .expect("utf-8")
                .trim_end()
                .to_owned()
        };
        g(&["init", "-q", "-b", "main"]);
        (ordner, g)
    }

    /// The start check with a real git (contract 13.4): every `core.hooksPath` of `<git>/config` names the hook folder, no
    /// `config.worktree` names one; own values beside it are allowed, an include is not.
    #[cfg(unix)]
    #[test]
    fn einrichtung_mit_dem_hookpfad_der_person() {
        use std::os::unix::fs::PermissionsExt as _;
        if !git_erlaubt(None) {
            return;
        }
        let (ordner, _) = testrepo("einrichtung");
        let ordner = std::fs::canonicalize(&ordner).expect("folder");
        let git = ordner.join(".git");
        for (p, m) in [(&git, 0o755), (&git.join("config"), 0o644)] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        }
        let hooks = ordner.join("aussen").join("hooks");
        let leer = ordner.join("aussen").join("leer");
        for o in [&hooks, &leer] {
            std::fs::create_dir_all(o).expect("folder");
        }
        for o in [&ordner, &ordner.join("aussen"), &hooks] {
            std::fs::set_permissions(o, std::fs::Permissions::from_mode(0o755)).expect("mode");
        }
        let konto = rechte(&ordner).expect("rights").0 + 1;
        let d = |n: &str| ordner.join("aussen").join(n).to_string_lossy().into_owned();
        let hook_json = json!({"fassung": 1, "konto": konto.to_string(), "optionen": d("o.json"), "pflichten": d("p.json")});
        for (name, text) in [
            ("pre-push", "#!/bin/sh\nexit 0\n".to_owned()),
            ("pre-commit", "#!/bin/sh\nexit 0\n".to_owned()),
            (HOOK_JSON, hook_json.to_string()),
        ] {
            std::fs::write(hooks.join(name), text).expect("file");
            std::fs::set_permissions(hooks.join(name), std::fs::Permissions::from_mode(0o644))
                .expect("mode");
        }
        let eigene = git.join("config.worktree");
        let pfad = |o: &Path| format!("[core]\n\thooksPath = {}\n", o.display());
        let wer = wer_einrichtung(&konto, None).expect("no container");
        let pruefen = || einrichtung(&hooks, &ordner, &konto, &wer).map_err(|f| (f.code, f.grund));
        let falsch = |grund| Err((Code::HookpfadFalsch, Some(grund)));
        // No value at all, then another folder alone, before and behind the right one, then the right one alone.
        assert_eq!(pruefen(), falsch(GRUND_OHNE_HOOKPFAD));
        let basis = std::fs::read_to_string(git.join("config")).expect("config");
        let mit = |zusatz: &str| {
            std::fs::write(git.join("config"), format!("{basis}{zusatz}")).expect("config");
            pruefen()
        };
        for anders in [
            pfad(&leer),
            format!("{}{}", pfad(&leer), pfad(&hooks)),
            format!("{}{}", pfad(&hooks), pfad(&leer)),
        ] {
            assert_eq!(mit(&anders), falsch(GRUND_HOOKPFAD), "{anders}");
        }
        let richtig = pfad(&hooks);
        assert_eq!(mit(&richtig), Ok(()));
        // An include behind the right value, even of a missing file.
        let include = format!("[include]\n\tpath = {}\n", d("inc.cfg"));
        assert_eq!(
            mit(&format!("{richtig}{include}")),
            falsch(repopruefung::EINBINDUNG)
        );
        // `config.worktree`, with the extension on and off: own values pass, the hook folder and an include do not.
        for erweiterung in ["true", "false"] {
            let mit_datei = |text: &str| {
                std::fs::write(&eigene, text).expect("config.worktree");
                mit(&format!(
                    "{richtig}[extensions]\n\tworktreeConfig = {erweiterung}\n"
                ))
            };
            assert_eq!(mit_datei("[status]\n\tshort = true\n"), Ok(()));
            assert_eq!(mit_datei(&richtig), falsch(GRUND_WORKTREE));
            assert_eq!(mit_datei(&include), falsch(repopruefung::WORKTREE));
        }
        std::fs::remove_file(&eigene).expect("remove");
        assert_eq!(mit(&richtig), Ok(()));
        // A folder below the repository: git would answer for the repository above it.
        let unten = ordner.join("unten");
        std::fs::create_dir_all(unten.join(".git")).expect("folder");
        assert_eq!(
            einrichtung(&hooks, &unten, &konto, &wer).map_err(|f| f.grund),
            Err(Some(repopruefung::KEINE_DATEI))
        );
        std::fs::remove_dir_all(&ordner).expect("remove");
    }

    #[test]
    fn aenderungen_im_testrepo() {
        if !git_erlaubt(None) {
            return;
        }
        let (ordner, g) = testrepo("aenderungen");
        let schreibe =
            |pfad: &str, text: &str| std::fs::write(ordner.join(pfad), text).expect("file");
        schreibe("a", "1\n");
        schreibe("weg", "x\n");
        schreibe("alt", "r\n");
        g(&["add", "a", "weg", "alt"]);
        g(&["commit", "-q", "-m", "eins"]);
        let basis = g(&["rev-parse", "HEAD"]);
        // A changed file, a deletion and a rename (with --no-renames: the old path deleted, the new one new).
        schreibe("a", "2\n");
        g(&["rm", "-q", "weg"]);
        g(&["mv", "alt", "umbenannt"]);
        g(&["add", "a"]);
        g(&["commit", "-q", "-m", "zwei"]);
        let kopf = g(&["rev-parse", "HEAD"]);
        let blob = |pfad: &str| Some((g(&["rev-parse", &format!("HEAD:{pfad}")]), false));
        let aend = |art: &'static str, objekt| Aenderung { art, objekt };
        let soll: BTreeMap<Vec<u8>, Aenderung> = [
            (b"a".to_vec(), aend("geaendert", blob("a"))),
            (b"alt".to_vec(), aend("geloescht", None)),
            (b"umbenannt".to_vec(), aend("neu", blob("umbenannt"))),
            (b"weg".to_vec(), aend("geloescht", None)),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            aenderungen(Some(&ordner), &kopf, std::slice::from_ref(&basis)),
            Some(soll)
        );
        let alle = aenderungen(Some(&ordner), &kopf, &[]).expect("tree");
        assert_eq!(
            alle.keys().cloned().collect::<Vec<_>>(),
            vec![b"a".to_vec(), b"umbenannt".to_vec()]
        );
        assert!(alle.values().all(|a| a.art == "neu"));
        assert_eq!(aenderungen(Some(&ordner), &kopf, &["0".repeat(40)]), None);
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn sshcommand_im_testrepo() {
        if !git_erlaubt(None) {
            return;
        }
        let (ordner, g) = testrepo("sshcommand");
        g(&["config", "core.sshCommand", "/usr/bin/ssh -o A=eins"]);
        let soll = |wert: &str| Ok(Some(wert.to_owned()));
        assert_eq!(
            sshcommand(Some(&ordner), &[]),
            soll("/usr/bin/ssh -o A=eins")
        );
        g(&[
            "config",
            "--add",
            "core.sshCommand",
            "/usr/bin/ssh -o A=zwei",
        ]);
        let ohne_system = u(&[("GIT_CONFIG_NOSYSTEM", "1")]);
        assert_eq!(
            sshcommand(Some(&ordner), &ohne_system),
            soll("/usr/bin/ssh -o A=zwei")
        );
        // A switch git may read as off.
        assert_eq!(
            sshcommand(Some(&ordner), &u(&[("GIT_CONFIG_NOSYSTEM", "0")])),
            Err(Unlesbar)
        );
        // A value with a line end and a tab stays one value, and no word of it is taken as a command.
        let zwei_zeilen = "exec /fremd\nlocal\t/usr/bin/ssh";
        g(&["config", "--replace-all", "core.sshCommand", zwei_zeilen]);
        assert_eq!(sshcommand(Some(&ordner), &ohne_system), soll(zwei_zeilen));
        assert_eq!(ssh_befehl(&u(&[]), Some(zwei_zeilen), &fremd()), None);
        // A value that is not UTF-8, and a file git cannot read: set or not, the hook does not know.
        let config = ordner.join(".git/config");
        let mut roh = std::fs::read(&config).expect("config");
        roh.extend_from_slice(b"[core]\n\tsshCommand = /fremd\xff\n");
        std::fs::write(&config, roh).expect("config");
        assert_eq!(sshcommand(Some(&ordner), &ohne_system), Err(Unlesbar));
        std::fs::write(&config, "[kaputt\n").expect("config");
        assert_eq!(sshcommand(Some(&ordner), &ohne_system), Err(Unlesbar));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn sshcommand_nicht_gesetzt() {
        if !git_erlaubt(None) {
            return;
        }
        let (ordner, _) = testrepo("sshcommand-leer");
        // System and user of this machine may set one; without both only the fixed value of the command line is left.
        let ort = Ort::Repo {
            ordner: Some(&ordner),
            wessen: Wessen::Hook,
        };
        let args = [
            os("config"),
            os("--show-scope"),
            os("-z"),
            os("--get-all"),
            os("core.sshCommand"),
        ];
        let befehl = git_befehl(ort, Ebenen::Fest, None, &args).expect("command");
        let aus = ausfuehren(befehl, None).expect("value");
        assert_eq!(aus, b"command\0ssh\0");
        assert_eq!(letzter_wert(&aus, false), Ok(None));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn ohne_system_nur_mit_der_variable() {
        for an in ["1", "true"] {
            let umgebung = u(&[("A", "0"), ("GIT_CONFIG_NOSYSTEM", an)]);
            assert_eq!(ohne_systemkonfiguration(&umgebung), Ok(true), "{an}");
        }
        for unklar in ["0", "false", "TRUE", "yes", "2", ""] {
            let umgebung = u(&[("GIT_CONFIG_NOSYSTEM", unklar)]);
            assert_eq!(
                ohne_systemkonfiguration(&umgebung),
                Err(Unlesbar),
                "{unklar:?}"
            );
        }
        let andere = u(&[("GIT_CONFIG_NOSYSTEMX", "1"), ("git_config_nosystem", "1")]);
        assert_eq!(ohne_systemkonfiguration(&andere), Ok(false));
        assert_eq!(ohne_systemkonfiguration(&[]), Ok(false));
    }

    #[test]
    fn sshcommand_nach_scope() {
        let wert = |aus: &str, ohne_system: bool| letzter_wert(aus.as_bytes(), ohne_system);
        let soll = |w: &str| Ok(Some(w.to_owned()));
        let aus = "system\0/usr/bin/ssh -o A=s\0global\0/usr/bin/ssh -o A=g\0local\0/usr/bin/ssh -o A=l\0";
        assert_eq!(wert(aus, false), soll("/usr/bin/ssh -o A=l"));
        assert_eq!(wert(aus, true), soll("/usr/bin/ssh -o A=l"));
        let nur_system = "global\0/usr/bin/ssh -o A=g\0system\0/usr/bin/ssh -o A=s\0";
        assert_eq!(wert(nur_system, false), soll("/usr/bin/ssh -o A=s"));
        assert_eq!(wert(nur_system, true), soll("/usr/bin/ssh -o A=g"));
        assert_eq!(wert("system\0/usr/bin/ssh\0", true), Ok(None));
        assert_eq!(wert("", false), Ok(None));
        // The fixed value of the command line never counts; the value of the repository before it does.
        let mit_fest = "local\0/x/hooks\0command\0/dev/null\0";
        assert_eq!(wert(mit_fest, false), soll("/x/hooks"));
        assert_eq!(wert("command\0ssh\0", false), Ok(None));
        // A line end and a tab belong to the value.
        assert_eq!(
            wert("local\0a\nlocal\tb\0command\0ssh\0", false),
            soll("a\nlocal\tb")
        );
        // Another form: a part without its partner, no NUL at the end, no UTF-8.
        for kaputt in ["local\0", "local\0a", "local\0a\0b\0", "ohne"] {
            assert_eq!(wert(kaputt, false), Err(Unlesbar), "{kaputt:?}");
        }
        assert_eq!(letzter_wert(b"local\0\xff\0", false), Err(Unlesbar));
    }

    #[test]
    fn protokolle_nur_enger() {
        assert_eq!(protokolle(None), "https:ssh");
        assert_eq!(protokolle(Some("https")), "https");
        assert_eq!(protokolle(Some("ssh:file:ext")), "ssh");
        assert_eq!(protokolle(Some("file:ext")), "");
        assert_eq!(protokolle(Some("")), "");
        assert_eq!(protokolle(Some("ext:ssh:https")), "https:ssh");
        assert!(ist_https("https://h.example/x"));
        assert!(ist_https("HTTPS://h.example/x"));
        for u in ["http://h.example/x", "https:/x", "ext::x", "", "git://h/x"] {
            assert!(!ist_https(u), "{u}");
        }
    }

    #[test]
    fn abfrage_nur_https_und_ssh_mit_einem_programm() {
        let eins = [String::from("/usr/bin/ssh")];
        let zwei = [String::from("/usr/bin/ssh"), String::from("-v")];
        for befehl in [None, Some(&eins[..]), Some(&zwei[..])] {
            assert_eq!(
                abfrage_weg("https://h.example/x.git", befehl),
                Some(Abfrage::Https)
            );
        }
        for url in ["ssh://git@h.example/x.git", "git@h.example:x.git"] {
            assert_eq!(
                abfrage_weg(url, Some(&eins)),
                Some(Abfrage::Ssh("/usr/bin/ssh")),
                "{url}"
            );
            assert_eq!(abfrage_weg(url, Some(&zwei)), None, "{url}");
            assert_eq!(abfrage_weg(url, Some(&[])), None, "{url}");
            assert_eq!(abfrage_weg(url, None), None, "{url}");
        }
        for url in [
            "git://h.example/x.git",
            "http://h.example/x.git",
            "/srv/x.git",
            "file:///srv/x.git",
        ] {
            for befehl in [None, Some(&eins[..])] {
                assert_eq!(abfrage_weg(url, befehl), None, "{url}");
            }
        }
    }

    /// The variables of a built call: name and value, `None` for a removed one.
    fn variablen(b: &Command) -> BTreeMap<String, Option<String>> {
        b.get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect()
    }

    #[test]
    fn jeder_aufruf_fest() {
        let programm = git_programm().unwrap_or(Path::new(""));
        // `/dev/null` under Unix, the path below the program git under Windows (contract 13.3, „Kein Hookordner unter Windows“).
        let keine = ohne_hooks(programm, cfg!(windows))
            .expect("hook folder")
            .to_string_lossy()
            .into_owned();
        for ereignisse in [true, false] {
            let befehl = befehl_bauen(
                programm,
                ereignisse,
                Ort::Repo {
                    ordner: None,
                    wessen: Wessen::Hook,
                },
                Ebenen::Fest,
                None,
                &[os("status")],
            )
            .expect("command");
            let args: Vec<String> = befehl
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            let mut soll = netz_vorne(&keine, true, ereignisse);
            soll.push(String::from("status"));
            assert_eq!(args, soll, "{ereignisse}");
            // The net without the switches names no key `hook.` at all: git 2.45 to 2.53 do not know it.
            assert_eq!(
                args.iter().any(|a| a.starts_with("hook.")),
                ereignisse,
                "{ereignisse}"
            );
        }
        let fest = befehl_bauen(
            programm,
            true,
            Ort::Repo {
                ordner: None,
                wessen: Wessen::Hook,
            },
            Ebenen::Fest,
            None,
            &[],
        )
        .expect("command");
        let v = variablen(&fest);
        let wert = |n: &str| v.get(n).cloned().flatten();
        assert_eq!(wert("GIT_CONFIG_NOSYSTEM").as_deref(), Some("1"));
        // Under Unix `/dev/null`, under Windows the empty file of the hook folder (`global_wert`).
        let global = global_wert(cfg!(windows), LEERE_KONFIG_ORT.get().map(PathBuf::as_path));
        assert_eq!(
            wert("GIT_CONFIG_GLOBAL").as_deref(),
            global.as_deref().and_then(OsStr::to_str)
        );
        assert_eq!(
            wert("GIT_CONFIG_GLOBAL").as_deref() == Some("/dev/null"),
            !cfg!(windows)
        );
        // The environment was cleared: only the allow list and the fixed values are set, none is removed singly.
        for (name, wert) in &v {
            assert!(wert.is_some(), "{name}");
            assert!(
                IMMER_BEHALTEN.contains(&name.as_str())
                    || REPO_VARIABLEN.contains(&name.as_str())
                    || [
                        "GIT_CONFIG_NOSYSTEM",
                        "GIT_CONFIG_GLOBAL",
                        "GIT_ALLOW_PROTOCOL",
                        "GIT_PROXY_COMMAND",
                        "GIT_TERMINAL_PROMPT",
                        "GIT_OPTIONAL_LOCKS",
                        "GIT_NO_LAZY_FETCH",
                        "PATH",
                    ]
                    .contains(&name.as_str()),
                "{name}"
            );
        }
        assert_eq!(wert("GIT_PROXY_COMMAND").as_deref(), Some(""));
        assert_eq!(wert("GIT_TERMINAL_PROMPT").as_deref(), Some("0"));
        assert_eq!(wert("GIT_OPTIONAL_LOCKS").as_deref(), Some("0"));
        assert_eq!(wert("GIT_NO_LAZY_FETCH").as_deref(), Some("1"));
        assert_eq!(wert("PATH").as_deref(), Some(FESTER_PATH));
        // The program is the trusted git by its absolute path, never `git` by its name.
        assert_eq!(
            Some(Path::new(fest.get_program())),
            vertrautes_git().or(Some(Path::new("")))
        );
        assert!(Path::new(fest.get_program()).is_absolute() || vertrautes_git().is_none());
        assert!(wert("GIT_ALLOW_PROTOCOL").is_some());
        assert!(wert("GIT_SSH_COMMAND").is_none());
        assert!(wert("GIT_CEILING_DIRECTORIES").is_none());
        assert_eq!(fest.get_current_dir(), None);
    }

    /// `GIT_CONFIG_GLOBAL` of a call with [`Ebenen::Fest`] (contract 13.3, „Festes Netz jedes git-Aufrufs“): under Unix `/dev/null`;
    /// under Windows the path of an empty plain file, never `/dev/null` and never `NUL`; a missing file, a folder, a file with
    /// content and without a place give no value. The counter-check is the empty file of the same test.
    #[test]
    fn globale_konfig_je_plattform() {
        assert_eq!(global_wert(false, None), Some(OsString::from("/dev/null")));
        assert_eq!(
            global_wert(false, Some(Path::new("/gibt/es/nicht"))),
            Some(OsString::from("/dev/null"))
        );
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-leerkonfig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let ordner = std::fs::canonicalize(&ordner).expect("folder");
        let leer = ordner.join(LEERE_KONFIG);
        std::fs::write(&leer, b"").expect("file");
        let wert = global_wert(true, Some(&leer)).expect("empty file");
        assert_eq!(wert, OsString::from(pfad_fuer_git(&leer)));
        assert_ne!(wert, OsString::from("/dev/null"));
        assert_ne!(wert, OsString::from("NUL"));
        assert_eq!(global_wert(true, None), None);
        assert_eq!(global_wert(true, Some(&ordner.join("fehlt"))), None);
        assert_eq!(global_wert(true, Some(&ordner)), None);
        let voll = ordner.join("voll.gitconfig");
        std::fs::write(&voll, b"[core]\n").expect("file");
        assert_eq!(global_wert(true, Some(&voll)), None);
        #[cfg(unix)]
        {
            let link = ordner.join("link.gitconfig");
            std::os::unix::fs::symlink(&leer, &link).expect("link");
            assert_eq!(global_wert(true, Some(&link)), None);
        }
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// Every kind of call with [`Ebenen::Fest`] needs the value of `GIT_CONFIG_GLOBAL`: without it no call starts (`None`); with the
    /// path of the empty file of Windows the environment holds exactly that path, `GIT_CONFIG_NOSYSTEM=1` stays, and the arguments
    /// never name it. The call with [`Ebenen::WieDerPush`] reads the configuration of the human and carries no such variable.
    #[test]
    fn leere_konfig_in_jedem_aufruf() {
        let programm = Path::new("/produkt/git");
        let datei = "C:\\Produkt\\hooks\\leer.gitconfig";
        let hooks = Path::new("/produkt/hooks");
        let orte = [
            Ort::Repo {
                ordner: None,
                wessen: Wessen::Hook,
            },
            Ort::Ausserhalb(Path::new("/ausserhalb")),
            Ort::Wegwerf {
                ordner: Path::new("/wegwerf"),
                hookordner: None,
            },
            Ort::Wegwerf {
                ordner: Path::new("/wegwerf"),
                hookordner: Some(hooks),
            },
        ];
        for ort in orte {
            for ereignisse in [true, false] {
                let bauen = |global: Option<&str>, ebenen: Ebenen| {
                    befehl_bauen_mit(
                        programm,
                        ereignisse,
                        global.map(OsString::from),
                        ort,
                        ebenen,
                        None,
                        &[os("status")],
                    )
                };
                let name = format!("{ort:?} {ereignisse}");
                assert!(bauen(None, Ebenen::Fest).is_none(), "{name}");
                let fest = bauen(Some(datei), Ebenen::Fest).expect("command");
                let v = variablen(&fest);
                assert_eq!(
                    v.get("GIT_CONFIG_GLOBAL").cloned().flatten().as_deref(),
                    Some(datei),
                    "{name}"
                );
                assert_eq!(
                    v.get("GIT_CONFIG_NOSYSTEM").cloned().flatten().as_deref(),
                    Some("1"),
                    "{name}"
                );
                assert!(
                    fest.get_args()
                        .all(|a| !a.to_string_lossy().contains("leer.gitconfig")),
                    "{name}"
                );
                let unix = bauen(Some("/dev/null"), Ebenen::Fest).expect("command");
                assert_eq!(
                    variablen(&unix)
                        .get("GIT_CONFIG_GLOBAL")
                        .cloned()
                        .flatten()
                        .as_deref(),
                    Some("/dev/null"),
                    "{name}"
                );
                // The call of the human reads its own configuration: no value is needed, and none is set.
                let mensch = bauen(None, Ebenen::WieDerPush).expect("command");
                let gesetzt = |n: &str| variablen(&mensch).get(n).cloned().flatten();
                assert_eq!(gesetzt("GIT_CONFIG_GLOBAL"), None, "{name}");
                assert_eq!(gesetzt("GIT_CONFIG_NOSYSTEM"), None, "{name}");
            }
        }
    }

    /// The two other kinds of calls: with the configuration of the caller, and outside every repository.
    #[test]
    fn andere_aufrufe_fest() {
        // Reading the ssh command of the push: system and user stay, the rest is fixed as well.
        let push = variablen(
            &befehl_bauen(
                git_programm().unwrap_or(Path::new("")),
                true,
                Ort::Repo {
                    ordner: None,
                    wessen: Wessen::Hook,
                },
                Ebenen::WieDerPush,
                None,
                &[],
            )
            .expect("command"),
        );
        assert!(!push.contains_key("GIT_CONFIG_NOSYSTEM"));
        assert!(!push.contains_key("GIT_CONFIG_GLOBAL"));
        assert_eq!(
            push.get("GIT_PROXY_COMMAND").cloned().flatten().as_deref(),
            Some("")
        );
    }

    /// The trusted git (contract 13.3, „Welches git der Hook ruft“): a place of the system that the account cannot write.
    #[cfg(unix)]
    #[test]
    fn nur_ein_git_des_systems() {
        // The account of this process is the owner of a file it makes.
        let ordner = std::env::temp_dir().join(format!("wb-exporttor-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let eigen = ordner.join("git");
        std::fs::write(&eigen, "#!/bin/sh\n").expect("file");
        let konto = rechte(&eigen).expect("rights").0;
        assert_eq!(eigenes_konto(), Some(konto));
        // A file of the account is never trusted.
        assert_eq!(
            git_pruefen(&eigen, &nur(konto)),
            Err(Code::HookordnerSchreibbar)
        );
        std::fs::remove_dir_all(&ordner).expect("clean");
        // The git of the system, where the account cannot write it or a folder above: trusted, the first place of the list.
        let erstes = SYSTEM_GIT
            .iter()
            .find_map(|g| git_pruefen(Path::new(g), &nur(konto)).ok());
        assert_eq!(vertrautes_git(), erstes.as_deref());
        if let Ok(echt) = git_pruefen(Path::new("/usr/bin/git"), &nur(konto)) {
            assert_eq!(vertrautes_git(), Some(echt.as_path()));
        }
    }

    /// The forms of `git --version` (contract 13.3, „Festes Netz jedes git-Aufrufs“): Apple, Linux and Git for Windows are read,
    /// every other form is not (fail closed).
    #[test]
    fn fassung_der_ausgabe() {
        // As `fassung_lesen` of `lauf`: major and minor count, the rest of the number is not read.
        let gelesen: [(&[u8], (u32, u32)); 9] = [
            (b"git version 2.54.0 (Apple Git-157)\n", (2, 54)),
            (b"git version 2.53.0\n", (2, 53)),
            (b"git version 2.56.1.windows.1\n", (2, 56)),
            (b"git version 2.55.0\r\n", (2, 55)),
            (b"git version 2.45.0", (2, 45)),
            (b"git version 3.0.1\n", (3, 0)),
            (b"git version 2.55\n", (2, 55)),
            (b"git version 2.55.\n", (2, 55)),
            (b"git version 2.55.0-rc1\n", (2, 55)),
        ];
        for (aus, soll) in gelesen {
            assert_eq!(fassung_aus(aus), Some(soll), "{}", aus.escape_ascii());
        }
        let unbekannt: [&[u8]; 14] = [
            b"",
            b"\n",
            b"git version\n",
            b"git version \n",
            b"git version 2\n",
            b"git version 2.x.0\n",
            b"git version +2.55.0\n",
            b"git version  2.55.0\n",
            b"Git version 2.55.0\n",
            b"version 2.55.0\n",
            b"git version 2.55.0\ngit version 2.55.0\n",
            b"git version 2.55.0\n\n",
            b"git version 99999999999.55.0\n",
            b"git version 2.55.0\xff\n",
        ];
        for aus in unbekannt {
            assert_eq!(fassung_aus(aus), None, "{}", aus.escape_ascii());
        }
    }

    /// The rule „nicht 2.54“: 2.45 to 2.53 start without the switch of the events, 2.55 and later with it; 2.54 is no start with
    /// its own code, below 2.45 and an unknown form with `et.git_fassung`. The four cases of the decision, each with its
    /// counter-check.
    #[test]
    fn fassung_entscheidet_das_netz() {
        fn netz(aus: &[u8]) -> Result<bool, Code> {
            netz_fuer(fassung_aus(aus))
        }
        assert_eq!(
            netz(b"git version 2.54.0 (Apple Git-157)\n"),
            Err(Code::GitFassungHooks)
        );
        assert_eq!(netz(b"git version 2.53.0\n"), Ok(false));
        assert_eq!(netz(b"git version 2.56.1.windows.1\n"), Ok(true));
        assert_eq!(netz(b"git version zwei\n"), Err(Code::GitFassung));
        for (f, soll) in [
            ((2, 54), Err(Code::GitFassungHooks)),
            ((2, 44), Err(Code::GitFassung)),
            ((1, 99), Err(Code::GitFassung)),
            ((2, 45), Ok(false)),
            ((2, 53), Ok(false)),
            ((2, 55), Ok(true)),
            ((2, 56), Ok(true)),
            ((3, 0), Ok(true)),
        ] {
            assert_eq!(netz_fuer(Some(f)), soll, "{f:?}");
        }
        assert_eq!(netz_fuer(None), Err(Code::GitFassung));
    }

    /// The version of a program, read with `git --version` from a program that answers like Apple git 2.54: no start. The same
    /// program with the answer of 2.55 is the counter-check.
    #[cfg(unix)]
    #[test]
    fn fassung_eines_programms() {
        use std::os::unix::fs::PermissionsExt as _;
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-fassung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        for (name, zeile, soll) in [
            ("alt", "git version 2.54.0 (Apple Git-157)", Some((2, 54))),
            ("neu", "git version 2.55.0", Some((2, 55))),
            ("fremd", "unbekannt", None),
        ] {
            let programm = ordner.join(name);
            std::fs::write(&programm, format!("#!/bin/sh\necho '{zeile}'\n")).expect("file");
            std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o755))
                .expect("mode");
            assert_eq!(fassung(&programm), soll, "{name}");
            // Read once per program: the second answer is the remembered one, even when the file is gone.
            std::fs::remove_file(&programm).expect("clean");
            assert_eq!(fassung(&programm), soll, "{name}");
        }
        assert_eq!(fassung(&ordner.join("fehlt")), None);
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// The skip rule of the tests with a real git ([`git_erlaubt`] over [`ueberspringen_von`]), with scripts as the program git: one
    /// that answers like Apple git 2.54 skips with the fixed line; the same script with the answer of 2.55 runs, as does one of
    /// 2.53; an answer of no known form skips with `unlesbar`; of two programs the first refused one counts. The test does not
    /// call [`git_erlaubt`] itself, so it writes no line of its own into the count of a run.
    #[cfg(unix)]
    #[test]
    fn ueberspringen_nach_der_fassung() {
        use std::os::unix::fs::PermissionsExt as _;
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-ueberspringen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let programm = |name: &str, zeile: &str| -> PathBuf {
            let pfad = ordner.join(name);
            std::fs::write(&pfad, format!("#!/bin/sh\necho '{zeile}'\n")).expect("file");
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o755)).expect("mode");
            pfad
        };
        let apple = programm("apple", "git version 2.54.0 (Apple Git-157)");
        let neu = programm("neu", "git version 2.55.0");
        let alt = programm("alt", "git version 2.53.0");
        let fremd = programm("fremd", "unbekannt");
        let zeile = |fassung: &str| {
            format!(
                "übersprungen: git des Hosts ist {fassung}, exporttor verlangt eine Fassung nach Vertrag 13.3 (nicht 2.54)"
            )
        };
        assert_eq!(ueberspringen_von(&[apple.as_path()]), Some(zeile("2.54")));
        assert_eq!(ueberspringen_von(&[neu.as_path()]), None);
        assert_eq!(ueberspringen_von(&[alt.as_path()]), None);
        assert_eq!(
            ueberspringen_von(&[fremd.as_path()]),
            Some(zeile("unlesbar"))
        );
        assert_eq!(
            ueberspringen_von(&[ordner.join("fehlt").as_path()]),
            Some(zeile("unlesbar"))
        );
        assert_eq!(
            ueberspringen_von(&[neu.as_path(), apple.as_path()]),
            Some(zeile("2.54"))
        );
        assert_eq!(
            ueberspringen_von(&[apple.as_path(), neu.as_path()]),
            Some(zeile("2.54"))
        );
        assert_eq!(ueberspringen_von(&[neu.as_path(), alt.as_path()]), None);
        assert_eq!(ueberspringen_von(&[]), None);
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// Every kind of call carries every value of the net (contract 13.3, „Festes Netz jedes git-Aufrufs“), before the arguments of
    /// the caller: the repository of the hook with both levels, outside every repository and the throwaway repository with and
    /// without the hook folder of the push. Without the switch of the events no `hook.` stands there (git 2.45 to 2.53).
    #[test]
    fn jeder_aufruf_traegt_das_netz() {
        let programm = git_programm().unwrap_or(Path::new(""));
        let keine = ohne_hooks(programm, cfg!(windows))
            .expect("hook folder")
            .to_string_lossy()
            .into_owned();
        let ordner = Path::new("/ein/ordner");
        let hooks = Path::new("/produkt/hooks");
        let orte = [
            (
                Ort::Repo {
                    ordner: None,
                    wessen: Wessen::Hook,
                },
                Ebenen::Fest,
            ),
            (
                Ort::Repo {
                    ordner: Some(ordner),
                    wessen: Wessen::Hook,
                },
                Ebenen::WieDerPush,
            ),
            (Ort::Ausserhalb(ordner), Ebenen::Fest),
            (
                Ort::Wegwerf {
                    ordner,
                    hookordner: None,
                },
                Ebenen::Fest,
            ),
            (
                Ort::Wegwerf {
                    ordner,
                    hookordner: Some(hooks),
                },
                Ebenen::WieDerPush,
            ),
        ];
        let paar =
            |args: &[String], wert: &str| args.windows(2).any(|w| w[0] == "-c" && w[1] == wert);
        for (ort, ebenen) in orte {
            for ereignisse in [true, false] {
                let befehl = befehl_bauen(
                    programm,
                    ereignisse,
                    ort,
                    ebenen,
                    None,
                    &[os("unterbefehl")],
                )
                .expect("command");
                let args: Vec<String> = befehl
                    .get_args()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect();
                let fall = format!("{ort:?} {ebenen:?} {ereignisse}");
                let repo = match ort {
                    Ort::Repo { .. } => true,
                    Ort::Ausserhalb(_) => false,
                    Ort::Wegwerf { .. } => ebenen == Ebenen::Fest,
                };
                let vorne = netz_vorne(&keine, repo, ereignisse);
                assert_eq!(args.get(..vorne.len()), Some(&vorne[..]), "{fall}");
                assert_eq!(
                    args.last().map(String::as_str),
                    Some("unterbefehl"),
                    "{fall}"
                );
                for w in NETZ_WERTE {
                    let w = if w == OHNE_HOOKS { keine.as_str() } else { w };
                    assert!(paar(vorne.as_slice(), w), "{fall} {w}");
                }
                assert_eq!(args.get(..3), Some(&vorne[..3]), "{fall}");
                assert_eq!(&vorne[..3], &NETZ_OPTIONEN[..], "{fall}");
                for w in FESTE_WERTE_REPO {
                    assert_eq!(paar(vorne.as_slice(), w), repo, "{fall} {w}");
                }
                for e in HOOK_EREIGNISSE {
                    let schalter = format!("hook.{e}.enabled=false");
                    assert_eq!(
                        paar(args.as_slice(), schalter.as_str()),
                        ereignisse,
                        "{fall} {e}"
                    );
                }
                // Counter-check: the switches are the only keys `hook.` of the call.
                let hook_schluessel = args.iter().filter(|a| a.starts_with("hook.")).count();
                assert_eq!(
                    hook_schluessel,
                    if ereignisse { HOOK_EREIGNISSE.len() } else { 0 },
                    "{fall}"
                );
            }
        }
    }

    /// The lists of the net are those of the contract (13.3, „Festes Netz jedes git-Aufrufs“, lines `netz-werte`,
    /// `netz-ereignisse` and `netz-schalter`).
    #[test]
    fn netz_wie_im_vertrag() {
        let spec = std::env::var_os("EXPORTTOR_FAELLE").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/export-tor"),
            PathBuf::from,
        );
        let text = std::fs::read_to_string(spec.join("README.md")).expect("contract");
        let zeile = |marke: &str| -> Vec<String> {
            let treffer: Vec<Vec<String>> = text
                .lines()
                .filter_map(|z| z.trim().strip_prefix(marke))
                .map(|rest| rest.split(' ').map(str::to_owned).collect())
                .collect();
            assert_eq!(treffer.len(), 1, "{marke}");
            treffer.into_iter().next().unwrap_or_default()
        };
        // The settings of the contract are those of the net and then those of a call in a repository, as in `lauf`.
        let werte: Vec<String> = NETZ_WERTE
            .iter()
            .chain(FESTE_WERTE_REPO.iter())
            .map(|w| String::from(*w))
            .collect();
        assert_eq!(zeile("netz-optionen "), NETZ_OPTIONEN.map(String::from));
        assert_eq!(zeile("netz-werte "), werte);
        assert_eq!(zeile("netz-ereignisse "), HOOK_EREIGNISSE.map(String::from));
        // Counter-check: 28 different events.
        let verschieden: BTreeSet<&str> = HOOK_EREIGNISSE.iter().copied().collect();
        assert_eq!(verschieden.len(), 28);
    }

    /// [`git_befehl`] on this machine: with an allowed version of the trusted git the same call as [`befehl_bauen`] with the net
    /// of that version; with 2.54, below 2.45 or an unknown form no call and `et.git_fassung` from the check of every command.
    #[test]
    #[allow(
        clippy::print_stderr,
        reason = "the note of a skipped case goes to the error output of the test"
    )]
    fn git_befehl_nach_der_fassung() {
        let Some(programm) = git_programm() else {
            eprintln!("übersprungen: kein vertrautes git");
            return;
        };
        let ort = Ort::Repo {
            ordner: None,
            wessen: Wessen::Hook,
        };
        let gebaut = git_befehl(ort, Ebenen::Fest, None, &[os("status")]);
        let args =
            |b: &Command| -> Vec<OsString> { b.get_args().map(OsStr::to_os_string).collect() };
        match netz_fuer(fassung(programm)) {
            Ok(ereignisse) => {
                let soll = befehl_bauen(
                    programm,
                    ereignisse,
                    ort,
                    Ebenen::Fest,
                    None,
                    &[os("status")],
                )
                .expect("command");
                assert_eq!(gebaut.as_ref().map(args), Some(args(&soll)));
            }
            Err(code) => {
                assert!(gebaut.is_none());
                if ohne_hooks(programm, cfg!(windows)).is_some() {
                    assert_eq!(hookleer_pruefen(), Err(code));
                }
            }
        }
    }

    /// A hook of the configuration in the repository of the agent (`hook.x.command` with `hook.x.event`) does not run in a git call
    /// of the gate (contract 13.3, „Festes Netz jedes git-Aufrufs“). Needs a trusted git from 2.55 on (the central run on the Linux
    /// test machine); else it says so and skips. Counter-check: the same `update-ref` without the net runs the hook, also with
    /// `core.hooksPath=/dev/null`.
    #[cfg(unix)]
    #[test]
    #[allow(
        clippy::print_stderr,
        reason = "the note of a skipped case goes to the error output of the test"
    )]
    fn hook_aus_der_konfiguration_laeuft_nicht() {
        if !git_erlaubt(None) {
            return;
        }
        let Some(programm) = vertrautes_git() else {
            eprintln!("übersprungen: kein vertrautes git");
            return;
        };
        if netz_fuer(fassung(programm)) != Ok(true) {
            eprintln!(
                "übersprungen: git {:?} unter {} hat keinen Schalter hook.<event>.enabled",
                fassung(programm),
                programm.display()
            );
            return;
        }
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-hookkonfig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let ordner = std::fs::canonicalize(&ordner).expect("folder");
        let marke = ordner.join("marke");
        // Without the net, but without the configuration of system and user and without the hook folder of the repository.
        let roh = |args: &[&str]| {
            let status = Command::new(programm)
                .args(["-c", "core.hooksPath=/dev/null"])
                .args(args)
                .current_dir(&ordner)
                .env_clear()
                .env("PATH", FESTER_PATH)
                .env("HOME", &ordner)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .expect("git");
            assert!(status.success(), "{args:?}");
        };
        roh(&["init", "-q"]);
        roh(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ]);
        let befehl = format!("touch '{}'", marke.display());
        roh(&["config", "hook.x.command", befehl.as_str()]);
        roh(&["config", "hook.x.event", "reference-transaction"]);
        assert!(!marke.exists());
        let durch_das_tor = git(
            Some(ordner.as_path()),
            &[os("update-ref"), os("refs/heads/tor"), os("HEAD")],
            Wessen::Hook,
        );
        assert!(durch_das_tor.is_some());
        assert!(!marke.exists(), "the hook of the configuration ran");
        roh(&["update-ref", "refs/heads/roh", "HEAD"]);
        assert!(
            marke.exists(),
            "counter-check: the hook did not run without the net"
        );
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// A hook of the configuration of the human (`hook.x.command` with `hook.x.event` in the user file) does not run in a call with
    /// [`Ebenen::WieDerPush`] in the throwaway repository of the command `push` (contract 13.6, „Netz von `fetch` und `push` im
    /// Wegwerf-Repo“): the call reads the configuration of the human, but carries the switch of every event all the same. The test
    /// runs `fetch` from a local repository (it sets `GIT_ALLOW_PROTOCOL=file` on the built call, nothing else of the net), which
    /// updates a ref and so fires `reference-transaction`. Counter-check: the same call of the form without the switches runs the
    /// hook. Needs a trusted git from 2.55 on (the central run on the Linux test machine); else it says so and skips. The limit:
    /// the full command `push` is not run, because it needs a human account, and the `push` itself reaches the remote over a
    /// transport that does not pass this check to the side of the remote.
    #[cfg(unix)]
    #[test]
    #[allow(
        clippy::print_stderr,
        reason = "the note of a skipped case goes to the error output of the test"
    )]
    fn hook_der_nutzerkonfiguration_laeuft_im_wegwerf_repo_nicht() {
        if !git_erlaubt(None) {
            return;
        }
        let Some(programm) = vertrautes_git() else {
            eprintln!("übersprungen: kein vertrautes git");
            return;
        };
        if netz_fuer(fassung(programm)) != Ok(true) {
            eprintln!(
                "übersprungen: git {:?} unter {} hat keinen Schalter hook.<event>.enabled",
                fassung(programm),
                programm.display()
            );
            return;
        }
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-wegwerfhook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let ordner = std::fs::canonicalize(&ordner).expect("folder");
        let (heim, marke, ziel) = (
            ordner.join("heim"),
            ordner.join("marke"),
            ordner.join("ziel.git"),
        );
        std::fs::create_dir(&heim).expect("folder");
        // Plain calls for the set-up: no configuration of system or user, no hook folder of the repository.
        let roh = |im: &Path, args: &[&str]| {
            let aus = Command::new(programm)
                .args(args)
                .current_dir(im)
                .env_clear()
                .env("PATH", FESTER_PATH)
                .env("HOME", &ordner)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .stdin(Stdio::null())
                .output()
                .expect("git");
            assert!(aus.status.success(), "{args:?}");
        };
        roh(&ordner, &["init", "-q", "--bare", "-b", "main", "ziel.git"]);
        roh(&ordner, &["init", "-q", "-b", "main", "quelle"]);
        let quelle = ordner.join("quelle");
        roh(
            &quelle,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ],
        );
        roh(&quelle, &["push", "-q", "../ziel.git", "main"]);
        for name in ["wegwerf1", "wegwerf2"] {
            roh(&ordner, &["init", "-q", name]);
        }
        // The hook of the human: its configuration file, read by a call with `Ebenen::WieDerPush`.
        std::fs::write(
            heim.join(".gitconfig"),
            format!(
                "[hook \"x\"]\n\tcommand = touch '{}'\n\tevent = reference-transaction\n",
                marke.display()
            ),
        )
        .expect("file");
        let holen = [
            os("fetch"),
            os("--no-tags"),
            ziel.as_os_str(),
            os("+refs/heads/*:refs/remotes/ziel/*"),
        ];
        let lauf = |befehl: Option<Command>| {
            let mut befehl = befehl.expect("command");
            befehl
                .env("HOME", &heim)
                .env("XDG_CONFIG_HOME", &heim)
                .env("GIT_ALLOW_PROTOCOL", "file");
            assert!(ausfuehren(befehl, None).is_some(), "fetch");
        };
        let (w1, w2) = (ordner.join("wegwerf1"), ordner.join("wegwerf2"));
        let (ort1, ort2) = (
            Ort::Wegwerf {
                ordner: &w1,
                hookordner: None,
            },
            Ort::Wegwerf {
                ordner: &w2,
                hookordner: None,
            },
        );
        lauf(git_befehl(ort1, Ebenen::WieDerPush, None, &holen));
        roh(&w1, &["rev-parse", "--verify", "refs/remotes/ziel/main"]);
        assert!(!marke.exists(), "the hook of the user file ran");
        // Counter-check: the call without the switches runs the hook.
        lauf(befehl_bauen(
            programm,
            false,
            ort2,
            Ebenen::WieDerPush,
            None,
            &holen,
        ));
        roh(&w2, &["rev-parse", "--verify", "refs/remotes/ziel/main"]);
        assert!(
            marke.exists(),
            "counter-check: the hook did not run without the net"
        );
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// K4-S9 (contract 13.3, „Kein Hookordner unter Windows“): under Unix `/dev/null`, whatever the program; under Windows a path
    /// below the file of the program git, never `/dev/null`. The form of Windows is checked here through the seam `windows`.
    #[test]
    fn ohne_hooks_je_plattform() {
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-ohnehooks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let git = std::fs::canonicalize(&ordner).expect("folder").join("git");
        std::fs::write(&git, "x").expect("file");
        let unix = ohne_hooks(Path::new("/nirgends"), false).expect("unix");
        assert_eq!(unix, OsString::from("core.hooksPath=/dev/null"));
        let windows = ohne_hooks(&git, true).expect("windows");
        let mut erwartet = OsString::from("core.hooksPath=");
        erwartet.push(pfad_fuer_git(&git.join(KEINE_HOOKS)));
        assert_eq!(windows, erwartet);
        // Counter-check: the value of Windows is not that of Unix and names no folder, so git finds no hook below it.
        assert_ne!(windows, unix);
        assert!(!git.join(KEINE_HOOKS).exists());
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// The check of Windows before every call: the program is a file and no link, and nothing stands below it; else no value
    /// (fail closed, `et.hookleer`). The plain file of the same test is the counter-check.
    #[test]
    fn ohne_hooks_unter_windows_lehnt_ab() {
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-ohnehooks-rot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let ordner = std::fs::canonicalize(&ordner).expect("folder");
        let datei = ordner.join("git.exe");
        std::fs::write(&datei, "x").expect("file");
        assert!(ohne_hooks(&datei, true).is_some());
        // A folder in place of the program: it could hold hooks, with a strange content or without.
        let als_ordner = ordner.join("ordner.exe");
        std::fs::create_dir(&als_ordner).expect("folder");
        assert_eq!(ohne_hooks(&als_ordner, true), None);
        std::fs::create_dir(als_ordner.join(KEINE_HOOKS)).expect("folder");
        std::fs::write(
            als_ordner.join(KEINE_HOOKS).join("reference-transaction"),
            "x",
        )
        .expect("file");
        assert_eq!(ohne_hooks(&als_ordner, true), None);
        // Missing, empty and a link to the file.
        assert_eq!(ohne_hooks(&ordner.join("fehlt.exe"), true), None);
        assert_eq!(ohne_hooks(Path::new(""), true), None);
        #[cfg(unix)]
        {
            let link = ordner.join("link.exe");
            std::os::unix::fs::symlink(&datei, &link).expect("link");
            assert_eq!(ohne_hooks(&link, true), None);
        }
        // Under Unix the check does not apply: `/dev/null` is no folder.
        assert!(ohne_hooks(&als_ordner, false).is_some());
        std::fs::remove_dir_all(&ordner).expect("clean");
    }

    /// Under Windows every git call names the path below the program git as hook folder, never `/dev/null` (runs in the Windows
    /// VM only; under Unix [`jeder_aufruf_fest`] holds `/dev/null`).
    #[cfg(windows)]
    #[test]
    fn jeder_aufruf_unter_windows_ohne_hookordner() {
        let Some(git) = vertrautes_git() else {
            return;
        };
        let befehl = git_befehl(
            Ort::Repo {
                ordner: None,
                wessen: Wessen::Hook,
            },
            Ebenen::Fest,
            None,
            &[os("status")],
        )
        .expect("command");
        let args: Vec<OsString> = befehl.get_args().map(OsStr::to_os_string).collect();
        let mut erwartet = OsString::from("core.hooksPath=");
        erwartet.push(pfad_fuer_git(&git.join(KEINE_HOOKS)));
        assert_eq!(args.get(4), Some(&erwartet));
        assert!(!args.contains(&OsString::from("core.hooksPath=/dev/null")));
        assert_eq!(hookleer_pruefen(), Ok(()));
    }

    /// The key `git` of `hook.json`: the rules of the hook folder, no fall back to the list of the system.
    #[cfg(unix)]
    #[test]
    fn git_aus_der_hookdatei() {
        if !git_erlaubt(None) {
            return;
        }
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-hjgit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        let ordner = wurzel.join("bin");
        std::fs::create_dir_all(&ordner).expect("folder");
        let setze = |p: &Path, m: u32| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        setze(&wurzel, 0o755);
        setze(&ordner, 0o755);
        let git = ordner.join("git");
        std::fs::write(&git, "#!/bin/sh\n").expect("file");
        setze(&git, 0o755);
        let wurzel = std::fs::canonicalize(&wurzel).expect("folder");
        let git = wurzel.join("bin").join("git");
        let ordner = wurzel.join("bin");
        let eigen = rechte(&git).expect("rights").0;
        // Another account than the owner: trusted, resolved.
        assert_eq!(git_pruefen(&git, &nur(eigen + 1)), Ok(git.clone()));
        // The account owns it: writable.
        assert_eq!(
            git_pruefen(&git, &nur(eigen)),
            Err(Code::HookordnerSchreibbar)
        );
        // The uid of the process as the second own account: the file belongs to it, so it is writable as well.
        let beide = Wer {
            konto: eigen + 1,
            prozess: Some(eigen),
        };
        assert_eq!(git_pruefen(&git, &beide), Err(Code::HookordnerSchreibbar));
        // Through a link: the end of the chain.
        let link = wurzel.join("verweis");
        std::os::unix::fs::symlink(&git, &link).expect("link");
        assert_eq!(git_pruefen(&link, &nur(eigen + 1)), Ok(git.clone()));
        // A link in a folder others may write: whoever replaces it sends the hook to another program; the sticky bit protects.
        let offen = wurzel.join("offen");
        std::fs::create_dir(&offen).expect("folder");
        let glied = offen.join("git");
        std::os::unix::fs::symlink(&git, &glied).expect("link");
        setze(&offen, 0o777);
        assert_eq!(
            git_pruefen(&glied, &nur(eigen + 1)),
            Err(Code::HookordnerSchreibbar)
        );
        setze(&offen, 0o1777);
        assert_eq!(git_pruefen(&glied, &nur(eigen + 1)), Ok(git.clone()));
        // Missing, or a folder: et.hook_fehlt.
        assert_eq!(
            git_pruefen(&wurzel.join("fehlt"), &nur(eigen + 1)),
            Err(Code::HookFehlt)
        );
        assert_eq!(git_pruefen(&ordner, &nur(eigen + 1)), Err(Code::HookFehlt));
        // The file, its folder or a folder above writable for others.
        setze(&git, 0o757);
        assert_eq!(
            git_pruefen(&git, &nur(eigen + 1)),
            Err(Code::HookordnerSchreibbar)
        );
        setze(&git, 0o755);
        setze(&ordner, 0o1777);
        assert_eq!(
            git_pruefen(&git, &nur(eigen + 1)),
            Err(Code::HookordnerSchreibbar)
        );
        setze(&ordner, 0o755);
        setze(&wurzel, 0o777);
        assert_eq!(
            git_pruefen(&git, &nur(eigen + 1)),
            Err(Code::HookordnerSchreibbar)
        );
        // Above the folder of the file the sticky bit protects, as for the hook folder.
        setze(&wurzel, 0o1777);
        assert_eq!(git_pruefen(&git, &nur(eigen + 1)), Ok(git.clone()));
        setze(&wurzel, 0o755);
        // Without the key: the trusted git of the system, or et.intern without one; never the key of another file.
        let ohne =
            HookDatei::aus_bytes(br#"{"fassung":1,"konto":"7","optionen":"/o","pflichten":"/p"}"#)
                .expect("valid");
        assert_eq!(
            git_waehlen(&ohne, &nur(eigen + 1)).is_ok(),
            vertrautes_git().is_some()
        );
        // A red key ends the call; no fall back to the list.
        let rot = HookDatei {
            git: Some(wurzel.join("fehlt")),
            ..ohne.clone()
        };
        assert_eq!(git_waehlen(&rot, &nur(eigen + 1)), Err(Code::HookFehlt));
        std::fs::remove_dir_all(&wurzel).expect("clean");
    }

    /// Without the account of the process (under Windows: the token cannot be read) no git of the system is trusted, and a
    /// call without the key `git` ends with `et.intern` (contract 13.3).
    #[test]
    fn ohne_konto_kein_git() {
        assert_eq!(git_fuer(None), None);
        assert_eq!(ohne_schluessel(None), Err(Code::Intern));
        assert_eq!(ohne_schluessel(Some(Path::new("/usr/bin/git"))), Ok(()));
    }

    #[test]
    fn aufruf_ausserhalb_fest() {
        // Outside every repository: in the folder, the search stops above it, and the ssh of the call.
        let ordner = Path::new("/ein/ordner");
        let aussen = befehl_bauen(
            git_programm().unwrap_or(Path::new("")),
            true,
            Ort::Ausserhalb(ordner),
            Ebenen::Fest,
            Some("/usr/bin/ssh"),
            &[],
        )
        .expect("command");
        assert_eq!(aussen.get_current_dir(), Some(ordner));
        let a = variablen(&aussen);
        assert_eq!(
            a.get("GIT_CEILING_DIRECTORIES")
                .cloned()
                .flatten()
                .as_deref(),
            Some("/ein")
        );
        assert_eq!(
            a.get("GIT_SSH_COMMAND").cloned().flatten().as_deref(),
            Some("/usr/bin/ssh")
        );
        assert_eq!(
            a.get("GIT_CONFIG_NOSYSTEM").cloned().flatten().as_deref(),
            Some("1")
        );
    }

    #[test]
    fn ssh_programm_und_umgebung() {
        // A GIT_CONFIG variable: git may have read another core.sshCommand.
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_CONFIG_COUNT", "1"), ("PATH", "/usr/bin")]),
                None,
                &fremd()
            ),
            None
        );
        assert_eq!(
            ssh_befehl(
                &u(&[("git_config_parameters", "x")]),
                Some("/usr/bin/ssh"),
                &fremd()
            ),
            None
        );
        // Another spelling of the two variables of ssh, beside a command that would pass.
        for n in ["Git_Ssh_Command", "git_ssh"] {
            let umgebung = u(&[(n, "/usr/bin/ssh"), ("GIT_SSH_COMMAND", "/usr/bin/ssh")]);
            assert_eq!(
                ssh_befehl(&umgebung, Some("/usr/bin/ssh"), &fremd()),
                None,
                "{n}"
            );
        }
        // A program outside the system folders.
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_SSH_COMMAND", "/tmp/ssh")]),
                Some("/usr/bin/ssh"),
                &fremd()
            ),
            None
        );
        assert_eq!(
            ssh_befehl(&u(&[("GIT_SSH", "/tmp/ssh")]), None, &fremd()),
            None
        );
        assert_eq!(ssh_befehl(&u(&[]), Some("ssh -o A=b"), &fremd()), None);
        assert_eq!(ssh_befehl(&u(&[]), None, &fremd()), None);
        assert_eq!(
            ssh_befehl(&u(&[("PATH", "/gibt/es/nicht")]), None, &fremd()),
            None
        );
        assert_eq!(
            pruef_url("https://h.example/a.git", None),
            "https://h.example/a.git"
        );
        assert_eq!(
            pruef_url("ssh://git@h.example/a.git", None),
            "nicht-abbildbar://ssh://git@h.example/a.git"
        );
    }

    /// A stand-in for ssh in a folder of its own: it answers every call with one line `hostname <its arguments joined with
    /// _>`, and with rc 1 when its first argument is `--fehler`. The tests hand it to `ssh_hostname` and `pruef_url`
    /// directly; the trust check never sees it.
    ///
    /// A child shell writes the file. This process never holds a handle to write it, so no test that forks in parallel can
    /// inherit one; with such a handle open, Linux refuses to start the file (`ETXTBSY`, "Text file busy").
    #[cfg(unix)]
    fn ssh_ersatz() -> String {
        let ordner = std::env::temp_dir().join(format!("wb-exporttor-ssh-{}", std::process::id()));
        let _ = std::fs::create_dir(&ordner);
        let datei = ordner.join("ssh");
        if !datei.is_file() {
            let neu = ordner
                .join(format!("ssh-{:?}", std::thread::current().id()).replace(['(', ')'], ""));
            let geschrieben = Command::new("/bin/sh")
                .args([
                    "-c",
                    "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
                    "sh",
                    "#!/bin/sh\n[ \"$1\" = --fehler ] && exit 1\necho \"hostname $(echo \"$*\" | tr ' ' _)\"\n",
                ])
                .arg(&neu)
                .status()
                .expect("sh");
            assert!(geschrieben.success(), "stand-in");
            let _ = std::fs::rename(&neu, &datei);
        }
        datei.to_string_lossy().into_owned()
    }

    #[cfg(unix)]
    #[test]
    fn ssh_g_ueber_einen_ersatz() {
        let e = ssh_ersatz();
        let mit = |args: &[&str]| {
            std::iter::once(e.clone())
                .chain(args.iter().map(|a| (*a).to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ssh_hostname(&mit(&[]), "a.example", Some("2222")).as_deref(),
            Some("-G_-p_2222_--_a.example")
        );
        assert_eq!(
            ssh_hostname(&mit(&["-v"]), "a.example", None).as_deref(),
            Some("-v_-G_--_a.example")
        );
        assert_eq!(ssh_hostname(&mit(&["--fehler"]), "a.example", None), None);
        assert_eq!(ssh_hostname(&[], "a.example", None), None);
        assert_eq!(
            pruef_url(
                "ssh://git@a.example.invalid:2222/team/produkt.git",
                Some(&mit(&[]))
            ),
            "ssh://-G_-p_2222_--_a.example.invalid/team/produkt.git"
        );
        assert_eq!(
            pruef_url(
                "git@a.example.invalid:team/produkt.git",
                Some(&mit(&["-v"]))
            ),
            "ssh://-v_-G_--_a.example.invalid/team/produkt.git"
        );
        assert_eq!(
            pruef_url("ssh://a.example.invalid/x", Some(&mit(&["--fehler"]))),
            "nicht-abbildbar://ssh://a.example.invalid/x"
        );
        assert_eq!(
            pruef_url("https://a.example.invalid/x", Some(&mit(&[]))),
            "https://a.example.invalid/x"
        );
        // The stand-in is no program of the system: the hook would never hand it over.
        assert_eq!(
            ssh_befehl(&u(&[("GIT_SSH", e.as_str())]), None, &fremd()),
            None
        );
    }

    // Not under Windows: there is no `/usr/bin/ssh`, so the case ended before its first check there, and the owner it compares
    // is a uid.
    #[cfg(not(windows))]
    #[test]
    fn ssh_des_systems() {
        if !Path::new("/usr/bin/ssh").is_file() {
            return;
        }
        let soll = Some(vec!["/usr/bin/ssh".to_owned()]);
        assert_eq!(
            ssh_befehl(&u(&[("PATH", "/gibt/es/nicht:/usr/bin")]), None, &fremd()),
            soll
        );
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_CONFIG_NOSYSTEM", "1"), ("PATH", "/usr/bin")]),
                None,
                &fremd()
            ),
            soll
        );
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_CONFIG_NOSYSTEMX", "1"), ("PATH", "/usr/bin")]),
                None,
                &fremd()
            ),
            None
        );
        assert_eq!(
            ssh_befehl(&u(&[("GIT_SSH", "/usr/bin/ssh")]), None, &fremd()),
            soll
        );
        assert_eq!(ssh_befehl(&u(&[]), Some("/usr/bin/ssh"), &fremd()), soll);
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_SSH_COMMAND", "/usr/bin/ssh")]),
                Some("/tmp/ssh"),
                &fremd()
            ),
            soll
        );
        assert_eq!(
            ssh_befehl(&u(&[]), Some("/usr/bin/ssh -F /x"), &fremd()),
            None
        );
        // The owner of the program is never the account (inside a user namespace root shows as another id).
        let besitzer = rechte(Path::new("/usr/bin/ssh")).map_or(0, |(b, _)| b);
        assert!(!vertrautes_ssh(Path::new("/usr/bin/ssh"), &nur(besitzer)));
        assert!(!vertrautes_ssh(Path::new("/gibt/es/nicht/ssh"), &fremd()));
        // Where ssh -G itself fails (in a user namespace the files of root under /etc/ssh show another owner, and ssh refuses
        // them), the hook maps nothing and the target counts as registered (fail closed).
        let g_geht = Command::new("/usr/bin/ssh")
            .args(["-G", "a.example"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        let url = "ssh://git@alias.example.invalid:2222/team/produkt.git";
        let befehl = ssh_befehl(
            &u(&[]),
            Some("/usr/bin/ssh -o HostName=git.example.invalid"),
            &fremd(),
        );
        assert!(befehl.is_some());
        assert_eq!(
            pruef_url(url, befehl.as_deref()),
            if g_geht {
                "ssh://git.example.invalid/team/produkt.git".to_owned()
            } else {
                format!("nicht-abbildbar://{url}")
            }
        );
        assert_eq!(
            ssh_hostname(
                &[
                    "/usr/bin/ssh".to_owned(),
                    "-o".to_owned(),
                    "HostName=h.example".to_owned()
                ],
                "a.example",
                Some("22")
            )
            .as_deref(),
            g_geht.then_some("h.example")
        );
        assert_eq!(
            ssh_hostname(
                &[
                    "/usr/bin/ssh".to_owned(),
                    "-o".to_owned(),
                    "Unbekannt=1".to_owned()
                ],
                "a.example",
                None
            ),
            None
        );
    }

    #[test]
    fn grenze_und_kopf() {
        let null = "0".repeat(40);
        let h = "1".repeat(40);
        assert!(!remote_als_grenze(&null, true));
        assert!(!remote_als_grenze(&null, false));
        assert!(!remote_als_grenze(&h, false));
        assert!(remote_als_grenze(&h, true));
        assert_eq!(genau_einer(vec![]), None);
        assert_eq!(genau_einer(vec![json!(1)]), Some(json!(1)));
        assert_eq!(genau_einer(vec![json!(1), json!(2)]), None);
    }

    #[test]
    fn umgebung_fuer_git() {
        for n in [
            "GIT_CONFIG",
            "GIT_CONFIG_COUNT",
            "git_config_parameters",
            "Git_Config_Global",
        ] {
            assert!(entfernen(n, false), "{n}");
            assert!(entfernen(n, true), "{n}");
        }
        for n in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
        ] {
            assert!(!entfernen(n, false), "{n}");
            assert!(entfernen(n, true), "{n}");
        }
        for n in [
            "GIT_SSH",
            "GIT_SSH_COMMAND",
            "GIT_PROXY_COMMAND",
            "GIT_EXEC_PATH",
            "DEVELOPER_DIR",
            "SDKROOT",
            "TOOLCHAINS",
            "Git_Ssh",
            "git_ssh_command",
        ] {
            assert!(entfernen(n, false), "{n}");
            assert!(entfernen(n, true), "{n}");
        }
        for n in [
            "HOME",
            "PATH",
            "GIT_AUTHOR_NAME",
            "XGIT_CONFIG",
            "GIT_SSH_VARIANT",
        ] {
            assert!(!entfernen(n, false), "{n}");
            assert!(!entfernen(n, true), "{n}");
        }
        // The allow list of a call of the hook (decision of the owner of the contract, 14.12.2026).
        let vars = || {
            [
                "PATH",
                "Path",
                "HOME",
                "SSH_AUTH_SOCK",
                "GIT_DIR",
                "GIT_INDEX_FILE",
                "XDG_CONFIG_HOME",
                "GIT_SSL_NO_VERIFY",
                "https_proxy",
                "HTTPS_PROXY",
                "GIT_EXEC_PATH",
                "GIT_CONFIG_COUNT",
                "GIT_TRACE",
                "LANG",
                "LD_PRELOAD",
                "CURL_CA_BUNDLE",
            ]
            .map(|n| (OsString::from(n), OsString::from("1")))
            .into_iter()
        };
        let namen = |ohne: bool, ebenen: Ebenen| -> Vec<String> {
            erlaubte_umgebung(vars(), ohne, ebenen)
                .into_iter()
                .map(|(k, _)| k.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(namen(true, Ebenen::Fest), ["HOME", "SSH_AUTH_SOCK"]);
        assert_eq!(
            namen(false, Ebenen::Fest),
            ["HOME", "SSH_AUTH_SOCK", "GIT_DIR", "GIT_INDEX_FILE"]
        );
        assert_eq!(
            namen(true, Ebenen::WieDerPush),
            ["HOME", "SSH_AUTH_SOCK", "XDG_CONFIG_HOME"]
        );
    }

    #[test]
    fn git_scheitert_ohne_ergebnis() {
        if !git_erlaubt(None) {
            return;
        }
        assert!(git(None, &[os("--version")], Wessen::Hook).is_some());
        let falsch = git(
            None,
            &[
                os("rev-parse"),
                os("--verify"),
                os("--quiet"),
                os("refs/heads/gibt-es-nicht-xyz"),
            ],
            Wessen::Hook,
        );
        assert_eq!(falsch, None);
        assert!(!ist_commit(&"0".repeat(40)));
    }

    #[test]
    fn eine_zeile() {
        assert_eq!(zeile(b"abc\n").as_deref(), Some("abc"));
        assert_eq!(zeile(b"abc").as_deref(), Some("abc"));
        for t in [&b""[..], b"\n", b"a\nb\n", b"a\nb", b"\xff\n"] {
            assert_eq!(zeile(t), None, "{t:?}");
        }
    }

    #[test]
    fn antwort_von_ls_remote() {
        let (a, b, c) = ("a".repeat(40), "b".repeat(40), "c".repeat(64));
        let text = format!(
            "ref: refs/heads/main\tHEAD\n{a}\tHEAD\n{a}\trefs/heads/main\n{b}\trefs/tags/v1\n{c}\trefs/tags/v1^{{}}\n"
        );
        assert_eq!(hauptzweig_aus(&text).as_deref(), Some("main"));
        let hashes = remote_hashes(&text).expect("readable");
        assert_eq!(
            hashes.into_iter().collect::<Vec<_>>(),
            [a.clone(), b.clone(), c.clone()]
        );
        // Only HEAD, refs/heads/ and refs/tags/ bound the new commits; other namespaces (pull requests of forks, changes,
        // merge requests, notes) are ignored, not refused.
        let pull = "d".repeat(40);
        let neu = "e".repeat(40);
        let mr = "f".repeat(40);
        let notiz = "1".repeat(40);
        let zweig = "2".repeat(40);
        let fremd = format!(
            "{a}\tHEAD\n{pull}\trefs/pull/1/head\n{neu}\trefs/changes/01/1/1\n{mr}\trefs/merge-requests/3/head\n{notiz}\trefs/notes/commits\n{zweig}\trefs/heads/x\n"
        );
        let mut erwartet = vec![a.clone(), zweig.clone()];
        erwartet.sort();
        assert_eq!(
            remote_hashes(&fremd)
                .expect("readable")
                .into_iter()
                .collect::<Vec<_>>(),
            erwartet
        );
        // A peeled tag counts, and a name of another namespace with the form of a prefix does not.
        let getaggt = format!(
            "{b}\trefs/tags/v1\n{c}\trefs/tags/v1^{{}}\n{pull}\trefs/heads\n{neu}\trefs/tagsx/y\n"
        );
        assert_eq!(
            remote_hashes(&getaggt)
                .expect("readable")
                .into_iter()
                .collect::<Vec<_>>(),
            [b.clone(), c.clone()]
        );
        // An ignored line is still read: the form of its hash decides whether the answer is readable.
        assert_eq!(
            remote_hashes(&format!("{}\trefs/pull/1/head\n", "A".repeat(40))),
            None
        );
        // An empty remote names nothing; no symbolic HEAD names no main branch.
        assert_eq!(remote_hashes(""), Some(BTreeSet::new()));
        assert_eq!(hauptzweig_aus(&format!("{a}\tHEAD\n")), None);
        assert_eq!(hauptzweig_aus("ref: refs/tags/x\tHEAD\n"), None);
        // Another form makes the whole answer unreadable (fail closed).
        for falsch in [
            format!("{a}\trefs/heads/main\nunsinn\n"),
            format!("{a} refs/heads/main\n"),
            format!("{}\trefs/heads/main\n", "A".repeat(40)),
            format!("{}\trefs/heads/main\n", "a".repeat(39)),
            format!("{a}\t\n"),
        ] {
            assert_eq!(remote_hashes(&falsch), None, "{falsch}");
        }
    }

    #[test]
    fn nur_lokale_commits_grenzen() {
        let (a, b, c) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
        let hashes: BTreeSet<String> = [a.clone(), b.clone(), c.clone()].into();
        let text = format!("{a} commit\n{b} missing\n{c} tag\n");
        assert_eq!(check_commits(&text, &hashes), Some(vec![a.clone()]));
        assert_eq!(
            check_commits(&format!("{a} commit\n{b} commit\n{c} commit\n"), &hashes),
            Some(vec![a.clone(), b.clone(), c.clone()])
        );
        assert_eq!(
            check_commits(&format!("{b} missing\n{c} blob\n{a} tree\n"), &hashes),
            None
        );
        assert_eq!(
            check_commits(&format!("{a} missing\n{b} missing\n{c} missing\n"), &hashes),
            Some(vec![])
        );
        // One line too few or too many, a line without type, or another hash: no answer.
        for falsch in [
            format!("{a} commit\n{b} commit\n"),
            format!("{a} commit\n{b} commit\n{c} commit\n{c} commit\n"),
            format!("{a} commit\n{b}\n{c} commit\n"),
            format!("{a} commit\n{a} commit\n{c} commit\n"),
        ] {
            assert_eq!(check_commits(&falsch, &hashes), None, "{falsch}");
        }
        assert_eq!(lokale_commits(&BTreeSet::new()), Some(Vec::new()));
    }

    #[test]
    fn batch_ausgabe() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let gut = format!("{a} blob 3\nx\ny\n{b} blob 0\n\n");
        assert_eq!(
            batch_lesen(gut.as_bytes(), &[&a, &b]),
            Some(vec![b"x\ny".to_vec(), Vec::new()])
        );
        for schlecht in [
            format!("{a} blob 3\nx\ny"),
            format!("{a} blob 3\nx\nyz"),
            format!("{a} blob 4\nx\ny\n"),
            format!("{a} blob 2\nx\ny\n"),
            format!("{a} blob 3\nx\ny\nmehr"),
            format!("{b} blob 3\nx\ny\n"),
            format!("{a} tree 3\nx\ny\n"),
            format!("{a} blob x\nx\ny\n"),
            format!("{a} blob 3"),
        ] {
            assert_eq!(
                batch_lesen(schlecht.as_bytes(), &[&a]),
                None,
                "{schlecht:?}"
            );
        }
        assert_eq!(batch_lesen(b"", &[]), Some(Vec::new()));
    }

    #[test]
    fn groessen_aus_batch_check() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let gut = format!("{a} blob 3\n{b} blob 5\n");
        assert_eq!(check_lesen(gut.as_bytes(), &[&a, &b]), Some(8));
        assert_eq!(check_lesen(b"", &[]), Some(0));
        assert_eq!(
            check_lesen(format!("{a} blob 0\n").as_bytes(), &[&a]),
            Some(0)
        );
        let max = usize::MAX;
        assert_eq!(
            check_lesen(format!("{a} blob {max}\n").as_bytes(), &[&a]),
            Some(max)
        );
        for schlecht in [
            format!("{a} blob 3\n"),
            format!("{a} blob 3\n{b} blob 5\nmehr\n"),
            format!("{a} blob 3\n{b} blob 5\n\n"),
            format!("{a} blob 3\n{b} blob 5"),
            format!("{a} blob 3\n{a} blob 5\n"),
            format!("{a} blob 3\n{b} missing\n"),
            format!("{a} blob 3\n{b} tree 5\n"),
            format!("{a} blob 3\n{b} blob -5\n"),
            format!("{a} blob 3\n{b} blob x\n"),
            format!("{a} blob 3 \n{b} blob 5\n"),
            format!("{a} blob {max}\n{b} blob 1\n"),
            String::new(),
        ] {
            assert_eq!(
                check_lesen(schlecht.as_bytes(), &[&a, &b]),
                None,
                "{schlecht:?}"
            );
        }
        assert_eq!(check_lesen(b"\xff\n", &[&a]), None);
    }

    #[test]
    fn die_grenze_der_summe() {
        assert_eq!(groessen_pruefen(0, 0), Ok(()));
        assert_eq!(groessen_pruefen(4, 4), Ok(()));
        assert_eq!(groessen_pruefen(3, 4), Ok(()));
        assert_eq!(groessen_pruefen(5, 4), Err(Code::EingabeGross));
        assert_eq!(groessen_pruefen(1, 0), Err(Code::EingabeGross));
        assert_eq!(
            groessen_pruefen(usize::MAX, GRENZE),
            Err(Code::EingabeGross)
        );
        assert_eq!(groessen_pruefen(GRENZE, GRENZE), Ok(()));
        assert_eq!(
            groessen_pruefen(GRENZE + 1, GRENZE),
            Err(Code::EingabeGross)
        );
    }

    #[test]
    fn grosse_blobs_werden_vor_dem_lesen_abgelehnt() {
        if !git_erlaubt(None) {
            return;
        }
        let (ordner, g) = testrepo("groesse");
        let schreibe = |name: &str, n: usize| {
            std::fs::write(ordner.join(name), vec![b'a'; n]).expect("file");
            g(&["hash-object", "-w", name])
        };
        let klein = schreibe("klein", 2);
        let halb_1 = schreibe("halb1", GRENZE / 2);
        let halb_2 = schreibe("halb2", GRENZE / 2 + 1);
        let gross = schreibe("gross", GRENZE + 1);
        let eintrag = |pfad: &str, hash: &str, gitlink: bool| {
            (
                pfad.as_bytes().to_vec(),
                Aenderung {
                    art: "neu",
                    objekt: Some((hash.to_owned(), gitlink)),
                },
            )
        };
        let aus = |l: Vec<(Vec<u8>, Aenderung)>| als_json(Some(&ordner), l);
        // A small blob is read and named in the input.
        let ok = aus(vec![eintrag("klein", &klein, false)]).expect("small");
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0]["inhalt"], json!({"text": "aa"}));
        // One blob beyond the limit; two blobs that are small alone and beyond the limit together (the sum counts).
        assert_eq!(
            aus(vec![eintrag("gross", &gross, false)]),
            Err(Code::EingabeGross)
        );
        assert_eq!(
            aus(vec![
                eintrag("halb1", &halb_1, false),
                eintrag("halb2", &halb_2, false)
            ]),
            Err(Code::EingabeGross)
        );
        // A path that stands twice counts twice, like its content in the input.
        assert_eq!(
            aus(vec![
                eintrag("a", &halb_2, false),
                eintrag("b", &halb_2, false)
            ]),
            Err(Code::EingabeGross)
        );
        // A submodule has no blob; a blob that does not exist cannot be measured (fail closed).
        let sub = aus(vec![eintrag("sub", &"3".repeat(40), true)]).expect("gitlink");
        assert_eq!(sub[0]["inhalt"], json!({"text": "3".repeat(40)}));
        assert_eq!(
            aus(vec![eintrag("x", &"0".repeat(40), false)]),
            Err(Code::Eingabe)
        );
        let _ = std::fs::remove_dir_all(&ordner);
    }

    struct Kaputt;
    impl Read for Kaputt {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("kaputt"))
        }
    }

    #[test]
    fn stdin_begrenzt() {
        assert_eq!(begrenzt_lesen(&mut &b"abcd"[..], 4), Some(b"abcd".to_vec()));
        assert_eq!(begrenzt_lesen(&mut &b"abc"[..], 4), Some(b"abc".to_vec()));
        assert_eq!(begrenzt_lesen(&mut &b"abcde"[..], 4), None);
        assert_eq!(begrenzt_lesen(&mut &b"abcdef"[..], 4), None);
        assert_eq!(begrenzt_lesen(&mut Kaputt, 4), None);
    }

    #[test]
    fn eingabe_an_der_grenze() {
        let w = json!("ab");
        assert_eq!(eingabe_bytes(&w, 4), Ok(b"\"ab\"".to_vec()));
        assert_eq!(eingabe_bytes(&w, 5), Ok(b"\"ab\"".to_vec()));
        assert_eq!(eingabe_bytes(&w, 3), Err(Code::EingabeGross));
        assert_eq!(eingabe_bytes(&w, 2), Err(Code::EingabeGross));
    }

    fn ent(ergebnis: Ergebnis, freigabe: Option<&str>) -> Entscheid {
        Entscheid {
            ergebnis,
            code: (ergebnis == Ergebnis::Abgelehnt).then_some(Code::Agentendatei),
            funde: Vec::new(),
            anzahl: 0,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: freigabe.map(str::to_owned),
        }
    }

    #[test]
    fn antwort_ueber_alle_zeilen() {
        let erlaubt = ent(Ergebnis::Erlaubt, None);
        let frei = ent(Ergebnis::Erlaubt, Some("fg-1"));
        let nein = ent(Ergebnis::Abgelehnt, None);
        let aus = ent(Ergebnis::NichtEingetragen, None);
        let w = |v: Vec<Result<Entscheid, Code>>| antwort_waehlen(v.into_iter());
        assert_eq!(w(vec![]), Ok(None));
        assert_eq!(
            w(vec![Ok(erlaubt.clone()), Ok(nein.clone()), Ok(aus.clone())]),
            Ok(Some(nein.clone()))
        );
        assert_eq!(
            w(vec![Ok(nein.clone()), Err(Code::Eingabe)]),
            Ok(Some(nein.clone()))
        );
        assert_eq!(
            w(vec![Ok(erlaubt.clone()), Err(Code::Eingabe), Ok(nein)]),
            Err(Code::Eingabe)
        );
        assert_eq!(
            w(vec![Ok(erlaubt.clone()), Ok(aus.clone())]),
            Ok(Some(aus.clone()))
        );
        assert_eq!(
            w(vec![Ok(aus.clone()), Ok(frei.clone()), Ok(erlaubt.clone())]),
            Ok(Some(frei.clone()))
        );
        assert_eq!(w(vec![Ok(frei.clone()), Ok(erlaubt)]), Ok(Some(frei)));
    }

    #[cfg(unix)]
    #[test]
    fn pfade_unter_dem_baum() {
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-unter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(wurzel.join("baum")).expect("tree");
        let wurzel = std::fs::canonicalize(&wurzel).expect("root");
        let baum = wurzel.join("baum");
        std::os::unix::fs::symlink(&baum, wurzel.join("link")).expect("link");
        std::fs::write(baum.join("da"), b"x").expect("file");
        assert!(unter(&wurzel.join("link/da"), &baum));
        assert!(unter(&wurzel.join("link/neu"), &baum));
        assert_eq!(aufgeloest(&wurzel.join("link/neu")), baum.join("neu"));
        assert_eq!(aufgeloest(&wurzel.join("link/da")), baum.join("da"));
        assert_eq!(
            aufgeloest(&wurzel.join("fehlt/neu")),
            wurzel.join("fehlt/neu")
        );
        assert!(!unter(&wurzel.join("anderswo"), &baum));
        assert!(unter(&wurzel.join("baum/x"), &baum));
        assert!(unter(Path::new("/a/../b"), Path::new("/c")));
        assert!(!unter(Path::new("/a/b"), Path::new("/c")));
        // A missing optional file is none; one below a file is an error.
        assert_eq!(wahlweise_lesen(Some(&wurzel.join("fehlt"))), Ok(None));
        assert_eq!(
            wahlweise_lesen(Some(&baum.join("da/x"))),
            Err(Code::Eingabe)
        );
        assert_eq!(
            wahlweise_lesen(Some(&baum.join("da"))),
            Ok(Some(b"x".to_vec()))
        );
        assert_eq!(wahlweise_lesen(None), Ok(None));
        let _ = std::fs::remove_dir_all(&wurzel);
    }

    /// `pre-push`, `pre-commit` or `hook.json` is a link into `offen/innen`, and `offen` is writable for others: whoever may
    /// write `offen` renames `innen` and puts another file in its place, which git then runs or the hook reads. The folders above the resolved
    /// folder count as the folders above the hook folder do (contract 13.4): writable without the sticky bit, not writable with
    /// it.
    #[cfg(unix)]
    #[test]
    fn ueber_dem_ziel_von_pre_push() {
        use std::os::unix::fs::PermissionsExt as _;
        let modus = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-ziel-oben-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(&wurzel).expect("root");
        let wurzel = std::fs::canonicalize(&wurzel).expect("root");
        modus(&wurzel, 0o755);
        // `verlinkt`: the entry that is a link into `offen/innen`; the other ones are plain files in the hook folder.
        let pruefe = |verlinkt: &str, offen_modus: u32| {
            let fall = wurzel.join(format!("{}-{offen_modus:o}", verlinkt.replace('.', "-")));
            let (hook, offen, innen) = (
                fall.join("hook"),
                fall.join("offen"),
                fall.join("offen/innen"),
            );
            for p in [&hook, &innen] {
                std::fs::create_dir_all(p).expect("folder");
            }
            for &name in HOOK_DATEIEN {
                let datei = if name == verlinkt {
                    std::os::unix::fs::symlink(innen.join(name), hook.join(name)).expect("link");
                    innen.join(name)
                } else {
                    hook.join(name)
                };
                std::fs::write(&datei, b"{}").expect("file");
                modus(&datei, 0o644);
            }
            for p in [&fall, &hook, &innen] {
                modus(p, 0o755);
            }
            modus(&offen, offen_modus);
            ordner_pruefen(&hook, &fremd()).map(|_| ())
        };
        let ergebnisse = [
            pruefe("pre-push", 0o777),
            pruefe("pre-commit", 0o777),
            pruefe(HOOK_JSON, 0o777),
            pruefe("pre-push", 0o1777),
            pruefe("pre-push", 0o755),
            pruefe("pre-commit", 0o1777),
            pruefe("pre-commit", 0o755),
        ];
        let _ = std::fs::remove_dir_all(&wurzel);
        assert_eq!(
            ergebnisse,
            [
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
                Ok(()),
                Ok(()),
                Ok(()),
                Ok(()),
            ]
        );
    }

    /// The names of the files of the hook folder per platform (contract 13.3).
    #[test]
    fn hook_dateien_je_plattform() {
        assert_eq!(HOOK_DATEIEN_POSIX, ["pre-push", "pre-commit", "hook.json"]);
        assert_eq!(
            HOOK_DATEIEN_WINDOWS,
            [
                "pre-push.exe",
                "pre-commit.exe",
                "hook.json",
                "leer.gitconfig"
            ]
        );
        let soll: &[&str] = if cfg!(windows) {
            &HOOK_DATEIEN_WINDOWS
        } else {
            &HOOK_DATEIEN_POSIX
        };
        assert_eq!(HOOK_DATEIEN, soll);
    }

    /// The form of Windows over a folder with POSIX rights (contract 13.4, M131): a name without extension next to the programs
    /// is `et.hook_ohne_endung`, as a file, a folder or a link to nothing; a missing program and a writable folder or file come
    /// first. The form of POSIX has no such name.
    #[cfg(unix)]
    #[test]
    fn name_ohne_endung_neben_der_exe() {
        use std::os::unix::fs::PermissionsExt as _;
        let modus = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-endung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(&wurzel).expect("root");
        let wurzel = std::fs::canonicalize(&wurzel).expect("root");
        modus(&wurzel, 0o755);
        // A hook folder with the files `dateien`, changed by `dazu`, checked for the form of Windows or of POSIX.
        let pruefe = |fall: &str, dateien: &[&str], form: &[&str], dazu: &dyn Fn(&Path)| {
            let hook = wurzel.join(fall);
            std::fs::create_dir_all(&hook).expect("folder");
            modus(&hook, 0o755);
            for name in dateien {
                std::fs::write(hook.join(name), b"{}").expect("file");
                modus(&hook.join(name), 0o644);
            }
            dazu(&hook);
            (
                ordner_pruefen_mit(&hook, &fremd(), form).map(|_| ()),
                namen_ohne_endung(&hook, form).join(","),
            )
        };
        let exe = &HOOK_DATEIEN_WINDOWS;
        let datei = |h: &Path, name: &str| {
            std::fs::write(h.join(name), b"x").expect("file");
            modus(&h.join(name), 0o644);
        };
        let ergebnisse = [
            pruefe("sauber", exe, exe, &|_| ()),
            pruefe("push", exe, exe, &|h| datei(h, "pre-push")),
            pruefe("commit-ordner", exe, exe, &|h| {
                std::fs::create_dir(h.join("pre-commit")).expect("folder");
            }),
            pruefe("link-ins-leere", exe, exe, &|h| {
                std::os::unix::fs::symlink("fehlt", h.join("pre-commit")).expect("link");
            }),
            pruefe("beide", exe, exe, &|h| {
                datei(h, "pre-push");
                datei(h, "pre-commit");
            }),
            pruefe("schreibbar", exe, exe, &|h| {
                datei(h, "pre-push");
                modus(h, 0o777);
            }),
            pruefe("exe-schreibbar", exe, exe, &|h| {
                datei(h, "pre-push");
                modus(&h.join("pre-commit.exe"), 0o666);
            }),
            pruefe("nur-skripte", &HOOK_DATEIEN_POSIX, exe, &|_| ()),
            pruefe("posix", &HOOK_DATEIEN_POSIX, &HOOK_DATEIEN_POSIX, &|_| ()),
        ];
        let _ = std::fs::remove_dir_all(&wurzel);
        let soll = |r: Result<(), Code>, namen: &str| (r, namen.to_owned());
        assert_eq!(
            ergebnisse,
            [
                soll(Ok(()), ""),
                soll(Err(Code::HookOhneEndung), "pre-push"),
                soll(Err(Code::HookOhneEndung), "pre-commit"),
                soll(Err(Code::HookOhneEndung), "pre-commit"),
                soll(Err(Code::HookOhneEndung), "pre-push,pre-commit"),
                soll(Err(Code::HookordnerSchreibbar), "pre-push"),
                soll(Err(Code::HookordnerSchreibbar), "pre-push"),
                soll(Err(Code::HookFehlt), "pre-push,pre-commit"),
                soll(Ok(()), ""),
            ]
        );
    }

    /// The answer of the start check: rc 1, for `et.hook_ohne_endung` with a second line on stderr with the names that stand
    /// there and the step, for every other code only the line with the code (contract 13.4, M131).
    #[test]
    fn startfehler_nennt_die_datei_ohne_endung() {
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-startfehler-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let lauf = |code: Code| {
            let a = startfehler(code.into(), &ordner, &HOOK_DATEIEN_WINDOWS);
            (a.rc, a.stdout, a.stderr)
        };
        std::fs::write(ordner.join("pre-commit"), b"x").expect("file");
        let eine = lauf(Code::HookOhneEndung);
        std::fs::write(ordner.join("pre-push"), b"x").expect("file");
        let beide = lauf(Code::HookOhneEndung);
        let andere = lauf(Code::HookordnerSchreibbar);
        let _ = std::fs::remove_dir_all(&ordner);
        let soll = |rc: u8, code: &str, dazu: &str| {
            (
                rc,
                format!("{{\"entscheidung\":\"abgelehnt\",\"code\":\"{code}\"}}\n"),
                format!("wb-export-tor: {code}\n{dazu}"),
            )
        };
        assert_eq!(
            eine,
            soll(
                1,
                "et.hook_ohne_endung",
                "Datei ohne Endung im Hookordner: pre-commit; entfernen oder einrichtung-umstellen neu ausfuehren\n"
            )
        );
        assert_eq!(
            beide,
            soll(
                1,
                "et.hook_ohne_endung",
                "Datei ohne Endung im Hookordner: pre-push, pre-commit; entfernen oder einrichtung-umstellen neu ausfuehren\n"
            )
        );
        assert_eq!(andere, soll(1, "et.hookordner_schreibbar", ""));
    }

    /// The variables of the starter fall away before the trusted ssh only when they are exactly his (contract 13.3, M133); in
    /// every other case they stay, and `ssh_befehl` gives up.
    #[test]
    fn umgebung_des_starters_vor_ssh() {
        let ordner = std::fs::canonicalize(std::env::temp_dir()).expect("folder");
        let hier = ordner.to_str().expect("utf-8").to_owned();
        let starter = [
            ("GIT_CONFIG_COUNT", "3"),
            ("GIT_CONFIG_KEY_0", "core.hooksPath"),
            ("GIT_CONFIG_VALUE_0", hier.as_str()),
            ("GIT_CONFIG_KEY_1", "gc.auto"),
            ("GIT_CONFIG_VALUE_1", "0"),
            ("GIT_CONFIG_KEY_2", "maintenance.auto"),
            ("GIT_CONFIG_VALUE_2", "false"),
        ];
        // What stays of `v`; `PATH` and GIT_CONFIG_NOSYSTEM always do.
        let bleibt = |v: &[(&str, &str)]| {
            let mut roh: Vec<(OsString, OsString)> = vec![
                ("PATH".into(), "/x".into()),
                ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ];
            roh.extend(v.iter().map(|(n, w)| ((*n).into(), (*w).into())));
            let mut rest = ssh_umgebung(roh, &ordner).expect("utf-8");
            assert_eq!(
                rest[..2],
                u(&[("PATH", "/x"), ("GIT_CONFIG_NOSYSTEM", "1")])
            );
            rest.split_off(2)
        };
        assert_eq!(bleibt(&starter), u(&[]));
        assert_eq!(bleibt(&[]), u(&[]));
        // One value changed: another number (also with a space, a zero or a sign), key, case, value or folder.
        for (stelle, wert) in [
            (0, "2"),
            (0, "4"),
            (0, "0"),
            (0, ""),
            (0, " 3"),
            (0, "3 "),
            (0, "03"),
            (0, "+3"),
            (1, "core.sshCommand"),
            (1, "CORE.SSHCOMMAND"),
            (1, "core.hookspath"),
            (2, "/gibt/es/nicht"),
            (2, "/"),
            (2, ""),
            (3, "core.sshCommand"),
            (3, "GC.AUTO"),
            (4, "1"),
            (4, ""),
            (5, "CORE.SSHCOMMAND"),
            (5, "Maintenance.auto"),
            (6, "true"),
            (6, "0"),
        ] {
            let mut v = starter;
            v[stelle].1 = wert;
            assert_eq!(bleibt(&v), u(&v), "{stelle} {wert:?}");
        }
        // One missing, a gap in the numbers included.
        for stelle in 0..starter.len() {
            let mut v = starter.to_vec();
            v.remove(stelle);
            assert_eq!(bleibt(&v), u(&v), "{stelle}");
        }
        // Another order of the keys.
        let mut v = starter;
        (v[3].1, v[4].1, v[5].1, v[6].1) = ("maintenance.auto", "false", "gc.auto", "0");
        assert_eq!(bleibt(&v), u(&v));
        // One more, in any case of its name.
        for mehr in [
            "GIT_CONFIG_PARAMETERS",
            "git_config_parameters",
            "GIT_CONFIG_GLOBAL",
            "GIT_CONFIG_KEY_3",
            "GIT_CONFIG",
        ] {
            let v = [starter.as_slice(), &[(mehr, "x")]].concat();
            assert_eq!(bleibt(&v), u(&v), "{mehr}");
        }
    }

    /// A variable `GIT_*` that is not UTF-8 ends the mapping; any other one is left out.
    #[cfg(unix)]
    #[test]
    fn umgebung_vor_ssh_ohne_utf8() {
        use std::os::unix::ffi::OsStringExt;
        let kaputt = || OsString::from_vec(vec![b'x', 0xff]);
        let lies =
            |name: OsString, wert: OsString| ssh_umgebung(vec![(name, wert)], Path::new("/"));
        assert_eq!(lies("GIT_CONFIG_PARAMETERS".into(), kaputt()), None);
        assert_eq!(lies("GIT_SSH_COMMAND".into(), kaputt()), None);
        assert_eq!(lies("git_ssh".into(), kaputt()), None);
        assert_eq!(
            lies(OsString::from_vec(b"GIT_\xff".to_vec()), "x".into()),
            None
        );
        assert_eq!(lies("PATH".into(), kaputt()), Some(Vec::new()));
        assert_eq!(lies(kaputt(), "x".into()), Some(Vec::new()));
    }

    /// The hook folder of the session from `GIT_CONFIG_COUNT`: the last key in any case, only below the count.
    #[test]
    fn hookpfad_der_sitzung() {
        let lies = |v: &[(&str, &str)]| {
            let umgebung: Vec<(OsString, OsString)> =
                v.iter().map(|(k, w)| ((*k).into(), (*w).into())).collect();
            sitzungspfad(&umgebung)
        };
        let drei = [
            ("GIT_CONFIG_COUNT", "3"),
            ("GIT_CONFIG_KEY_0", "core.hooksPath"),
            ("GIT_CONFIG_VALUE_0", "/h"),
            ("GIT_CONFIG_KEY_1", "gc.auto"),
            ("GIT_CONFIG_VALUE_1", "0"),
            ("GIT_CONFIG_KEY_2", "maintenance.auto"),
            ("GIT_CONFIG_VALUE_2", "false"),
        ];
        assert_eq!(lies(&drei), Some(PathBuf::from("/h")));
        let zwei = |zahl: &'static str| {
            lies(&[
                ("GIT_CONFIG_KEY_0", "core.hooksPath"),
                ("GIT_CONFIG_VALUE_0", "/erster"),
                ("GIT_CONFIG_KEY_1", "CORE.HOOKSPATH"),
                ("GIT_CONFIG_VALUE_1", "/letzter"),
                ("GIT_CONFIG_COUNT", zahl),
            ])
        };
        assert_eq!(zwei("2"), Some(PathBuf::from("/letzter")));
        assert_eq!(zwei("1"), Some(PathBuf::from("/erster")));
        for zahl in ["0", "", "-1", "x"] {
            assert_eq!(zwei(zahl), None, "{zahl}");
        }
        // No count, another key, a key without a value.
        assert_eq!(lies(&drei[1..]), None);
        assert_eq!(
            lies(&[
                ("GIT_CONFIG_COUNT", "1"),
                ("GIT_CONFIG_KEY_0", "core.hooksPathX"),
                ("GIT_CONFIG_VALUE_0", "/h"),
            ]),
            None
        );
        assert_eq!(lies(&drei[..2]), None);
    }

    /// The rules for the entries of `<git>/config` (contract 13.4, M132), without git.
    #[test]
    fn urteil_ueber_die_config() {
        const HOOKPFAD: &str = "core.hookspath";
        let ordner = std::fs::canonicalize(std::env::temp_dir()).expect("folder");
        let hier = ordner.to_str().expect("utf-8").to_owned();
        let nur = |v: &[(&str, Option<&str>)]| {
            let eintraege: Vec<Eintrag> = v
                .iter()
                .map(|(n, w)| (n.as_bytes().to_vec(), w.map(|w| w.as_bytes().to_vec())))
                .collect();
            config_urteil(&eintraege, &ordner)
        };
        // The entries after the right hook path of the person.
        let urteil =
            |v: &[(&str, Option<&str>)]| nur(&[&[(HOOKPFAD, Some(hier.as_str()))][..], v].concat());
        assert_eq!(nur(&[]), Err(GRUND_OHNE_HOOKPFAD));
        assert_eq!(
            nur(&[("core.bare", Some("true")), ("include.path", None)]),
            Err(GRUND_OHNE_HOOKPFAD)
        );
        assert_eq!(urteil(&[]), Ok(()));
        assert_eq!(urteil(&[("core.bare", Some("true"))]), Ok(()));
        // Settings of the person that do not touch the hook path.
        for name in ["extensions.worktreeconfig", "rerere.enabled"] {
            assert_eq!(urteil(&[(name, Some("true"))]), Ok(()), "{name}");
        }
        assert_eq!(urteil(&[(HOOKPFAD, Some(hier.as_str()))]), Ok(()));
        let umweg = format!("{hier}/gibt-es-nicht");
        for falsch in [Some(umweg.as_str()), Some("."), Some(""), Some("/"), None] {
            assert_eq!(
                nur(&[(HOOKPFAD, falsch)]),
                Err(GRUND_HOOKPFAD),
                "{falsch:?}"
            );
            assert_eq!(
                urteil(&[(HOOKPFAD, falsch)]),
                Err(GRUND_HOOKPFAD),
                "{falsch:?}"
            );
        }
        // A value that is not UTF-8 names no folder.
        let roh: [Eintrag; 1] = [(HOOKPFAD.as_bytes().to_vec(), Some(b"/x\xff".to_vec()))];
        assert_eq!(config_urteil(&roh, &ordner), Err(GRUND_HOOKPFAD));
    }

    /// The configuration files of the common git folder with a real git (contract 13.4, M132): `<git>/config`, its own
    /// `config.worktree` and the one of every work tree; what git cannot read is refused. With git 2.54 of the host
    /// ([`git_2_54`]) the gate starts no git, so `config` cannot be split and every case is refused as unreadable.
    #[cfg(unix)]
    #[test]
    fn konfiguration_des_git_ordners() {
        let gesperrt = git_2_54("konfiguration_des_git_ordners");
        let soll = |e: Result<(), &'static str>| {
            if gesperrt {
                Err(repopruefung::UNLESBAR)
            } else {
                e
            }
        };
        let (ordner, _) = testrepo("konfiguration");
        let hooks = ordner.join("hooks");
        std::fs::create_dir_all(&hooks).expect("folder");
        let hooks = std::fs::canonicalize(&hooks).expect("folder");
        let gitordner = ordner.join(".git");
        let basis = std::fs::read_to_string(gitordner.join("config")).expect("config");
        let nur = |zusatz: &str| {
            std::fs::write(gitordner.join("config"), format!("{basis}{zusatz}")).expect("config");
            let git = repopruefung::git_ordner(&ordner).expect("git folder");
            konfiguration_pruefen(&git, &hooks)
        };
        let hookpfad = |p: &Path| format!("[core]\n\thooksPath = {}\n", p.display());
        // The text after the right hook path of the person.
        let mit = |zusatz: &str| nur(&format!("{}{zusatz}", hookpfad(&hooks)));
        assert_eq!(nur(""), soll(Err(GRUND_OHNE_HOOKPFAD)));
        assert_eq!(nur(&hookpfad(&ordner)), soll(Err(GRUND_HOOKPFAD)));
        assert_eq!(mit(""), soll(Ok(())));
        assert_eq!(mit(&hookpfad(&ordner)), soll(Err(GRUND_HOOKPFAD)));
        assert_eq!(mit("[extensions]\n\tworktreeConfig = true\n"), soll(Ok(())));
        assert_eq!(mit("[rerere]\n\tenabled = true\n"), soll(Ok(())));
        assert_eq!(mit("[kaputt\n"), soll(Err(repopruefung::UNLESBAR)));
        // `config.worktree` of the common folder and of a work tree; a plain file in `worktrees/` is none.
        let baeume = gitordner.join("worktrees");
        std::fs::create_dir_all(baeume.join("w")).expect("folder");
        std::fs::write(baeume.join("datei"), "x").expect("file");
        for datei in [
            gitordner.join("config.worktree"),
            baeume.join("w/config.worktree"),
        ] {
            let mit_datei = |text: &str| {
                std::fs::write(&datei, text).expect("config.worktree");
                mit("")
            };
            assert_eq!(mit_datei("[core]\n\tbare = false\n"), soll(Ok(())));
            assert_eq!(mit_datei(&hookpfad(&hooks)), soll(Err(GRUND_WORKTREE)));
            for text in [
                "[kaputt\n",
                "[Include]\n\tPath = /fehlt\n",
                "[includeIf \"gitdir:/A/\"]\n\tpath = /fehlt\n",
            ] {
                assert_eq!(mit_datei(text), soll(Err(repopruefung::WORKTREE)), "{text}");
            }
            std::fs::remove_file(&datei).expect("remove");
            // A link to nothing is an entry that cannot be read.
            std::os::unix::fs::symlink("fehlt", &datei).expect("link");
            assert_eq!(mit(""), soll(Err(repopruefung::WORKTREE)));
            std::fs::remove_file(&datei).expect("remove");
        }
        assert_eq!(mit(""), soll(Ok(())));
        std::fs::remove_dir_all(&baeume).expect("remove");
        std::fs::write(&baeume, "x").expect("file");
        assert_eq!(mit(""), soll(Err(GRUND_UNLESBAR)));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// `pre-push` is a link to a link that lies in `weit/offen`, and the chain ends in `sicher/innen` (contract 13.4, Z70).
    /// Whoever may write `offen` replaces the link in the middle, and git runs another file; `std::fs::canonicalize` names only
    /// the end of the chain. The same holds for a link to a folder in the middle of the target path. The folder that holds a
    /// link counts with every folder above it by the rule for a folder above: writable without the sticky bit, not writable
    /// with it; a writable `weit` above `offen` is writable as well. `pre-commit` and `hook.json` count the same.
    #[cfg(unix)]
    #[test]
    fn glied_einer_linkkette() {
        use std::os::unix::fs::PermissionsExt as _;
        let modus = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-linkkette-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(&wurzel).expect("root");
        let wurzel = std::fs::canonicalize(&wurzel).expect("root");
        modus(&wurzel, 0o755);
        // `verlinkt`: the entry that is the link to the chain; the other ones are plain files in the hook folder.
        // `ordner_glied`: the link in `offen` names the folder `innen`, else the file in it.
        let pruefe = |verlinkt: &str, ordner_glied: bool, offen_modus: u32, weit_modus: u32| {
            let fall = wurzel.join(format!(
                "{}-{ordner_glied}-{offen_modus:o}-{weit_modus:o}",
                verlinkt.replace('.', "-")
            ));
            let (hook, weit, offen, sicher, innen) = (
                fall.join("hook"),
                fall.join("weit"),
                fall.join("weit/offen"),
                fall.join("sicher"),
                fall.join("sicher/innen"),
            );
            for p in [&hook, &offen, &innen] {
                std::fs::create_dir_all(p).expect("folder");
            }
            let ziel = innen.join(verlinkt);
            for &name in HOOK_DATEIEN {
                let datei = if name == verlinkt {
                    ziel.clone()
                } else {
                    hook.join(name)
                };
                std::fs::write(&datei, b"{}").expect("file");
                modus(&datei, 0o644);
            }
            if ordner_glied {
                std::os::unix::fs::symlink(&innen, offen.join("glied")).expect("link");
                std::os::unix::fs::symlink(offen.join("glied").join(verlinkt), hook.join(verlinkt))
                    .expect("link");
            } else {
                std::os::unix::fs::symlink(&ziel, offen.join("glied")).expect("link");
                std::os::unix::fs::symlink(offen.join("glied"), hook.join(verlinkt)).expect("link");
            }
            for p in [&fall, &hook, &sicher, &innen] {
                modus(p, 0o755);
            }
            modus(&offen, offen_modus);
            modus(&weit, weit_modus);
            ordner_pruefen(&hook, &fremd()).map(|_| ())
        };
        let ergebnisse = [
            pruefe("pre-push", false, 0o777, 0o755),
            pruefe("pre-push", true, 0o777, 0o755),
            pruefe("pre-push", false, 0o755, 0o755),
            pruefe("pre-push", true, 0o755, 0o755),
            pruefe("pre-push", false, 0o1777, 0o755),
            pruefe("pre-push", true, 0o1777, 0o755),
            pruefe("pre-push", false, 0o755, 0o777),
            pruefe("pre-push", true, 0o755, 0o777),
            pruefe("pre-commit", false, 0o777, 0o755),
            pruefe("pre-commit", true, 0o777, 0o755),
            pruefe("pre-commit", false, 0o755, 0o755),
            pruefe("pre-commit", true, 0o755, 0o755),
            pruefe(HOOK_JSON, false, 0o777, 0o755),
            pruefe(HOOK_JSON, true, 0o777, 0o755),
        ];
        let _ = std::fs::remove_dir_all(&wurzel);
        assert_eq!(
            ergebnisse,
            [
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
                Ok(()),
                Ok(()),
                Ok(()),
                Ok(()),
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
                Ok(()),
                Ok(()),
                Err(Code::HookordnerSchreibbar),
                Err(Code::HookordnerSchreibbar),
            ]
        );
    }

    /// [`glied_ordner`]: the folder of each link on the way, in order, for a plain file, a link of the last part with a
    /// relative target (with `..` and `.`) and with an absolute one, a link to a folder in the middle, and a chain of two links;
    /// a missing entry on the way is `None`; a chain of exactly 40 links is read, 41 are not (contract 13.4, M120).
    #[cfg(unix)]
    #[test]
    fn glieder_der_kette() {
        use std::os::unix::fs::symlink;
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-glieder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(&wurzel).expect("root");
        let wurzel = std::fs::canonicalize(&wurzel).expect("root");
        let (a, b, c, k) = (
            wurzel.join("a"),
            wurzel.join("b"),
            wurzel.join("b/c"),
            wurzel.join("k"),
        );
        for p in [&a, &c, &k] {
            std::fs::create_dir_all(p).expect("folder");
        }
        let ziel = c.join("ziel");
        std::fs::write(&ziel, b"x").expect("file");
        symlink("../b/./c/ziel", a.join("rel")).expect("link");
        symlink(&ziel, a.join("abs")).expect("link");
        symlink("../b", a.join("ordner")).expect("link");
        symlink("../a/rel", b.join("kette")).expect("link");
        // k/l0 -> l1 -> ... -> l40 -> ziel: 41 links from l0, 40 from l1.
        for i in 0..=40 {
            let nach = if i == 40 {
                ziel.clone()
            } else {
                PathBuf::from(format!("l{}", i + 1))
            };
            symlink(nach, k.join(format!("l{i}"))).expect("link");
        }
        let ergebnisse = [
            glied_ordner(&ziel),
            glied_ordner(&a.join("rel")),
            glied_ordner(&a.join("abs")),
            glied_ordner(&a.join("ordner/c/ziel")),
            glied_ordner(&b.join("kette")),
            glied_ordner(&a.join("fehlt")),
            glied_ordner(&a.join("ordner/fehlt")),
            glied_ordner(&k.join("l1")),
            glied_ordner(&k.join("l0")),
        ];
        let _ = std::fs::remove_dir_all(&wurzel);
        assert_eq!(
            ergebnisse,
            [
                Some(vec![]),
                Some(vec![a.clone()]),
                Some(vec![a.clone()]),
                Some(vec![a.clone()]),
                Some(vec![b.clone(), a.clone()]),
                None,
                None,
                Some(vec![k.clone(); 40]),
                None,
            ]
        );
    }

    /// The prefix `\\?\` of a resolved path under Windows goes; only a drive letter may follow it (contract 13.4).
    #[test]
    fn geraetepfad_nur_mit_laufwerk() {
        assert_eq!(
            ohne_geraetepfad(r"\\?\C:\Programme\wb"),
            Some(r"C:\Programme\wb")
        );
        assert_eq!(ohne_geraetepfad(r"\\?\z:\"), Some(r"z:\"));
        for t in [
            r"C:\Programme",
            r"\\?\UNC\server\teil",
            r"\\?\Volume{0}\x",
            r"\\?\C:",
            r"\\?\C:/x",
            r"\\?\1:\x",
            r"\\.\C:\x",
            r"\\?\",
            "",
        ] {
            assert_eq!(ohne_geraetepfad(t), None, "{t}");
            assert_eq!(pfad_fuer_git(Path::new(t)), Path::new(t), "{t}");
        }
        assert_eq!(
            pfad_fuer_git(Path::new(r"\\?\C:\Programme\wb")),
            Path::new(r"C:\Programme\wb")
        );
    }

    /// The own accounts (contract 13.4): the account of `hook.json` always, the uid of the process only when it is 0. The agent
    /// as uid 1000 is `konto` itself; in an enclosure with `--uid 0` its files belong to uid 0, while `konto` stays 1000.
    #[cfg(not(windows))]
    #[test]
    fn eigene_konten() {
        let agent = wer_posix(1000, Some(1000));
        assert_eq!(agent, nur(1000));
        assert!(agent.besitzt(1000));
        assert!(!agent.besitzt(0), "root is a stranger to uid 1000");
        let agent_als_null = wer_posix(1000, Some(0));
        assert!(agent_als_null.besitzt(1000));
        assert!(agent_als_null.besitzt(0), "root is the agent itself");
        assert!(!agent_als_null.besitzt(65534), "the files of the host");
        // A human with an own account: an own hook folder stays good.
        let mensch = wer_posix(1000, Some(501));
        assert_eq!(mensch, nur(1000));
        assert!(!mensch.besitzt(501));
        assert_eq!(wer_posix(1000, None), nur(1000));
    }

    /// Under POSIX the start check has no `--container`: given, the call is refused (`None`); missing, the own accounts are
    /// whom it judges for, as in the hook.
    #[cfg(not(windows))]
    #[test]
    fn einrichtung_ohne_container() {
        let soll = wer_posix(501, eigenes_konto());
        assert_eq!(wer_einrichtung(&501, None), Some(soll));
        assert_eq!(wer_einrichtung(&501, Some(OsStr::new("S-1-15-2-1"))), None);
        assert_eq!(wer_im_hook(&501, Path::new("/")), soll);
    }

    #[test]
    fn konto_nur_dezimal() {
        assert_eq!(konto_lesen("0"), Some(0));
        assert_eq!(konto_lesen("501"), Some(501));
        assert_eq!(konto_lesen("4294967295"), Some(u32::MAX));
        for t in ["", "05", "+5", "-5", "5a", " 5", "4294967296", "x"] {
            assert_eq!(konto_lesen(t), None, "{t}");
        }
    }

    #[test]
    fn schreibbar_nach_besitzer_und_modus() {
        assert!(!schreibbar(false, 0o755, false));
        assert!(schreibbar(true, 0o555, false));
        assert!(schreibbar(false, 0o775, false));
        assert!(schreibbar(false, 0o757, false));
        assert!(schreibbar(false, 0o1777, false));
        assert!(!schreibbar(false, 0o1777, true));
        assert!(schreibbar(false, 0o777, true));
        assert!(schreibbar(true, 0o1755, true));
        assert!(!schreibbar(false, 0o1755, true));
    }

    /// The one exception of contract 13.4 (Z72): the root of the account counts by its bits for group and others while it is
    /// mounted read-only; every other folder of the account stays writable, and the mount table is asked for nothing else.
    #[test]
    fn wurzel_des_kontos() {
        let wurzel = Path::new("/");
        let am_ort = |pfad: &Path, modus: u32, oben: bool, ro: bool| {
            schreibbar_am_ort(pfad, true, modus, oben, || ro)
        };
        assert!(!am_ort(wurzel, 0o755, true, true));
        assert!(!am_ort(wurzel, 0o755, false, true));
        assert!(am_ort(wurzel, 0o755, true, false));
        assert!(am_ort(wurzel, 0o555, true, false));
        // Another folder of the account on a read-only mount.
        assert!(am_ort(Path::new("/opt"), 0o755, true, true));
        assert!(am_ort(Path::new("/opt/hooks"), 0o555, false, true));
        // The bits for group and others count for the root as before, with the rule of the sticky bit.
        assert!(am_ort(wurzel, 0o775, true, true));
        assert!(am_ort(wurzel, 0o757, true, true));
        assert!(!am_ort(wurzel, 0o1777, true, true));
        assert!(am_ort(wurzel, 0o1777, false, true));
        // A root of another owner: the mount table is not read.
        let nie = || -> bool { panic!("the mount table is read only for a root of the account") };
        assert!(!schreibbar_am_ort(wurzel, false, 0o755, true, nie));
        assert!(schreibbar_am_ort(wurzel, false, 0o777, true, nie));
        assert!(schreibbar_am_ort(Path::new("/opt"), true, 0o755, true, nie));
    }

    /// The mount table (contract 13.4, Z72): only `ro` of the mount or of the superblock of the one mount at `/` counts; a
    /// table without a root or with several, a line without its fields and a table that cannot be read are not read-only.
    #[test]
    fn wurzel_in_der_einhaengetabelle() {
        const RO: &str = "29 1 0:26 /newroot / ro,nosuid,nodev,relatime - tmpfs tmpfs rw,mode=755";
        const RW: &str = "29 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw,errors=remount-ro";
        const SUPER: &str =
            "29 1 8:2 / / rw,relatime shared:1 master:2 - ext4 /dev/sda2 ro,seclabel";
        const USR: &str = "30 29 8:2 /usr /usr ro,nosuid - ext4 /dev/sda2 rw";
        const PROC: &str = "31 29 0:27 / /proc ro,nosuid - proc proc ro";
        let in_tabelle = |zeilen: &[&str]| wurzel_nur_lesend_in(&(zeilen.join("\n") + "\n"));
        assert!(in_tabelle(&[RO]));
        assert!(in_tabelle(&[SUPER]));
        assert!(!in_tabelle(&[RW]));
        // Another read-only mount does not count for the root, whichever comes first, and no later one takes `ro` away.
        assert!(!in_tabelle(&[RW, USR, PROC]));
        assert!(!in_tabelle(&[USR, PROC]));
        assert!(in_tabelle(&[
            RO,
            USR,
            "32 29 8:3 / /arbeit rw - ext4 /dev/sda3 rw"
        ]));
        // Masked spaces: a mount point that begins like the root is another one, and a source with ` - ` stays one field.
        assert!(!in_tabelle(&[
            RW,
            r"33 29 8:4 / /\040ro ro - ext4 /dev/sda4 ro"
        ]));
        assert!(!in_tabelle(&[
            r"29 1 0:30 / / rw - fuse a\040-\040b\040ro rw"
        ]));
        assert!(in_tabelle(&[r"29 1 0:30 / / ro - fuse a\040-\040b rw"]));
        // Several mounts at the root: none counts, whatever their order and also when all are read-only.
        assert!(!in_tabelle(&[RW, USR, RO]));
        assert!(!in_tabelle(&[RO, USR, RW]));
        assert!(!in_tabelle(&[RO, SUPER]));
        // Broken: no separator, a line that ends before the superblock, too few fields, an empty line, an empty table.
        for kaputt in [
            "29 1 0:26 / / ro,nosuid tmpfs tmpfs ro",
            "29 1 0:26 / / ro,nosuid - tmpfs tmpfs",
            "29 1 0:26 / /",
            "",
        ] {
            assert!(!in_tabelle(&[kaputt]), "{kaputt:?}");
            assert!(!in_tabelle(&[RO, kaputt]), "{kaputt:?}");
            assert!(!in_tabelle(&[kaputt, RO]), "{kaputt:?}");
        }
        assert!(!wurzel_nur_lesend_in(""));
        // From a file; a missing one is not read-only. A name that is no UTF-8 in another line does no harm.
        let datei =
            std::env::temp_dir().join(format!("wb-exporttor-einhaengung-{}", std::process::id()));
        let lesen = |inhalt: &[u8]| {
            std::fs::write(&datei, inhalt).expect("file");
            wurzel_nur_lesend(&datei)
        };
        let mut fremder_name = format!("{RO}\n").into_bytes();
        fremder_name.extend_from_slice(b"34 29 8:5 / /\xff rw - ext4 /dev/sda5 rw\n");
        let ergebnisse = [
            lesen(format!("{RO}\n").as_bytes()),
            lesen(format!("{RW}\n").as_bytes()),
            lesen(&fremder_name),
        ];
        let _ = std::fs::remove_file(&datei);
        assert_eq!(ergebnisse, [true, false, true]);
        assert!(!wurzel_nur_lesend(&datei));
    }

    #[test]
    fn hook_datei_form() {
        let gut = br#"{"fassung":1,"konto":"501","optionen":"/a/o.json","pflichten":"/a/p.json"}"#;
        let d = HookDatei::aus_bytes(&mit_konto(gut)).expect("valid");
        assert_eq!(Some(d.konto), konto_aus_text(KONTO));
        assert_eq!(d.optionen, PathBuf::from("/a/o.json"));
        assert_eq!(d.pflichten, PathBuf::from("/a/p.json"));
        assert_eq!((d.sitzung, d.freigabe, d.verbraucht), (None, None, None));
        assert_eq!(d.entwurf, None);
        let voll = br#"{"fassung":1,"konto":"7","optionen":"/o","pflichten":"/p","sitzung":"/s","freigabe":null,"verbraucht":"/v","entwurf":"/z/s-1.json"}"#;
        let d = HookDatei::aus_bytes(&mit_konto(voll)).expect("valid");
        assert_eq!(d.sitzung, Some(PathBuf::from("/s")));
        assert_eq!(d.freigabe, None);
        assert_eq!(d.verbraucht, Some(PathBuf::from("/v")));
        assert_eq!(d.entwurf, Some(PathBuf::from("/z/s-1.json")));
        assert_eq!(d.git, None);
        assert_eq!(d.pfade().count(), 5);
        let mit_git =
            br#"{"fassung":1,"konto":"7","optionen":"/o","pflichten":"/p","git":"/g/git"}"#;
        let d = HookDatei::aus_bytes(mit_git).expect("valid");
        assert_eq!(d.git, Some(PathBuf::from("/g/git")));
        assert_eq!(d.pfade().count(), 3);
        for schlecht in [
            &br#"{"fassung":2,"konto":"501","optionen":"/o","pflichten":"/p"}"#[..],
            br#"{"fassung":1,"konto":"x","optionen":"/o","pflichten":"/p"}"#,
            br#"{"fassung":1,"konto":501,"optionen":"/o","pflichten":"/p"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"o","pflichten":"/p"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"p"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","sitzung":"s"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","freigabe":"f"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","verbraucht":1}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","entwurf":"z.json"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","git":"git"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","git":1}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","x":1}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","optionen":"/o","pflichten":"/p"}"#,
            b"[]",
        ] {
            assert_eq!(
                HookDatei::aus_bytes(&mit_konto(schlecht)),
                None,
                "{}",
                String::from_utf8_lossy(schlecht)
            );
        }
    }

    fn entscheid(ergebnis: Ergebnis, code: Option<Code>) -> Entscheid {
        Entscheid {
            ergebnis,
            code,
            funde: Vec::new(),
            anzahl: 0,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: None,
        }
    }

    /// Stage 17 of the hook: an open working folder refuses what would pass and what a later stage refuses; an earlier stage
    /// keeps its refusal.
    #[test]
    fn nachstufe_17_vor_der_marke_und_stufe_18() {
        let offen = Some(Code::EntwurfOffen);
        for (e, soll) in [
            (entscheid(Ergebnis::Erlaubt, None), offen),
            (entscheid(Ergebnis::NichtEingetragen, None), offen),
            (entscheid(Ergebnis::Abgelehnt, Some(Code::Entwurf)), offen),
            (
                entscheid(Ergebnis::Abgelehnt, Some(Code::Identitaet)),
                offen,
            ),
            (entscheid(Ergebnis::Abgelehnt, Some(Code::Trailer)), offen),
            (
                entscheid(Ergebnis::Abgelehnt, Some(Code::Geheimnis)),
                Some(Code::Geheimnis),
            ),
            (
                entscheid(Ergebnis::Abgelehnt, Some(Code::ZielNichtEingetragen)),
                Some(Code::ZielNichtEingetragen),
            ),
        ] {
            let vorher = e.code;
            assert_eq!(nachstufe_17(e.clone(), false), e, "closed: unchanged");
            let n = nachstufe_17(e, true);
            assert_eq!(n.code, soll, "{vorher:?}");
            if soll == offen {
                assert_eq!(n, entscheid(Ergebnis::Abgelehnt, offen));
            }
        }
    }

    #[test]
    fn entwurf_sperrt_nur_mit_markierung_und_sperre() {
        let pf = |m: bool, s: bool| {
            Some(
                format!(
                    r#"{{"entwurf_sperrt":{s},"entwurfsmarkierung":{m},"fassung":1,"ki_kennzeichnung":{{}}}}"#
                )
                .into_bytes(),
            )
        };
        assert!(entwurf_sperrt(pf(true, true)));
        assert!(!entwurf_sperrt(pf(true, false)));
        assert!(!entwurf_sperrt(pf(false, true)));
        assert!(!entwurf_sperrt(pf(false, false)));
        assert!(entwurf_sperrt(None), "not readable: on");
        assert!(entwurf_sperrt(Some(b"{}".to_vec())), "not valid: on");
    }

    /// Stage 17 of the hook (contract 10.3): it refuses only with a state file named in `hook.json` that counts as `offen` and
    /// a duty file with marking and lock; `/` has no folder above and always counts as `offen`.
    #[test]
    fn stufe_17_nur_mit_entwurf_und_sperre() {
        let o = std::env::temp_dir().join(format!("et-stufe17-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).expect("folder");
        let pflichten = |m: bool, s: bool| {
            let p = o.join(format!("pflichten-{m}-{s}.json"));
            std::fs::write(
                &p,
                format!(
                    r#"{{"entwurf_sperrt":{s},"entwurfsmarkierung":{m},"fassung":1,"ki_kennzeichnung":{{}}}}"#
                ),
            )
            .expect("duty file");
            p
        };
        let datei = |entwurf: Option<&str>, pflichten: PathBuf| HookDatei {
            konto: konto_aus_text(KONTO).expect("account"),
            fremde_ziele: false,
            optionen: PathBuf::from("/o"),
            pflichten,
            sitzung: None,
            freigabe: None,
            verbraucht: None,
            entwurf: entwurf.map(PathBuf::from),
            git: None,
        };
        assert!(stufe_17_offen(
            &datei(Some("/"), pflichten(true, true)),
            &fremd()
        ));
        assert!(!stufe_17_offen(
            &datei(None, pflichten(true, true)),
            &fremd()
        ));
        assert!(!stufe_17_offen(
            &datei(Some("/"), pflichten(true, false)),
            &fremd()
        ));
        assert!(!stufe_17_offen(
            &datei(Some("/"), pflichten(false, true)),
            &fremd()
        ));
        let _ = std::fs::remove_dir_all(&o);
    }

    /// The state file of the draft (contract 10.3): only `ENOENT` in a folder that is not of the agent, with exactly the mode
    /// 0711, is no state; every other answer refuses.
    #[cfg(unix)]
    #[test]
    fn entwurf_offen_nur_ohne_datei_im_richtigen_ordner() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let o = std::env::temp_dir().join(format!("et-entwurf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        let z = o.join("zustand");
        std::fs::create_dir_all(&z).expect("folder");
        let modus = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        modus(&z, 0o711);
        let ich = std::fs::metadata(&z).expect("meta").uid();
        let anderes = nur(ich.wrapping_add(1));
        let datei = z.join("s-1.json");
        assert!(!entwurf_offen(&datei, &anderes), "no file: no state");
        assert!(entwurf_offen(&datei, &nur(ich)), "a folder of the agent");
        std::fs::write(&datei, "{}").expect("write");
        assert!(entwurf_offen(&datei, &anderes), "a file");
        std::fs::remove_file(&datei).expect("remove");
        std::fs::create_dir(&datei).expect("folder");
        assert!(entwurf_offen(&datei, &anderes), "any other kind");
        std::fs::remove_dir(&datei).expect("remove");
        std::os::unix::fs::symlink(o.join("fehlt"), &datei).expect("link");
        assert!(
            entwurf_offen(&datei, &anderes),
            "a dangling link is no ENOENT"
        );
        std::fs::remove_file(&datei).expect("remove");
        for m in [0o700, 0o755, 0o751, 0o713, 0o1711] {
            modus(&z, m);
            assert!(entwurf_offen(&datei, &anderes), "{m:o}");
        }
        modus(&z, 0o711);
        std::os::unix::fs::symlink(&z, o.join("link")).expect("link");
        assert!(
            entwurf_offen(&o.join("link/s-1.json"), &anderes),
            "the folder is no link"
        );
        std::fs::write(o.join("datei"), "").expect("write");
        assert!(
            entwurf_offen(&o.join("datei/s-1.json"), &anderes),
            "the folder is no file"
        );
        assert!(entwurf_offen(Path::new("/"), &anderes), "no folder above");
        let _ = std::fs::remove_dir_all(&o);
    }

    /// The folder of the state belongs to the uid of the process, not to `konto` (the agent in an enclosure with `--uid 0`): it
    /// was good before, now it refuses. A folder above it that others may write refuses as well, also one that only holds a link
    /// on the way; the sticky bit protects (contract 10.3).
    #[cfg(unix)]
    #[test]
    fn entwurf_offen_eigene_konten_und_ordner_darueber() {
        use std::os::unix::fs::PermissionsExt as _;
        let o = std::env::temp_dir().join(format!("et-entwurf-oben-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        let z = o.join("oben/zustand");
        std::fs::create_dir_all(&z).expect("folder");
        let modus = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        modus(&o, 0o755);
        modus(&o.join("oben"), 0o755);
        modus(&z, 0o711);
        let ich = rechte(&z).expect("rights").0;
        let anderes = nur(ich.wrapping_add(1));
        let datei = z.join("s-1.json");
        assert!(
            !entwurf_offen(&datei, &anderes),
            "the same folder of a stranger"
        );
        let als_prozess = Wer {
            prozess: Some(ich),
            ..anderes
        };
        assert!(entwurf_offen(&datei, &als_prozess), "a folder of the agent");
        for (m, offen) in [
            (0o777, true),
            (0o775, true),
            (0o1777, false),
            (0o755, false),
        ] {
            modus(&o.join("oben"), m);
            assert_eq!(entwurf_offen(&datei, &anderes), offen, "{m:o}");
        }
        let halter = o.join("halter");
        std::fs::create_dir(&halter).expect("folder");
        std::os::unix::fs::symlink(o.join("oben"), halter.join("glied")).expect("link");
        let ueber_glied = halter.join("glied/zustand/s-1.json");
        for (m, offen) in [(0o777, true), (0o1777, false), (0o755, false)] {
            modus(&halter, m);
            assert_eq!(entwurf_offen(&ueber_glied, &anderes), offen, "link, {m:o}");
        }
        std::fs::remove_dir_all(&o).expect("remove");
    }

    #[test]
    fn sitzung_form() {
        assert_eq!(
            sitzung_lesen(br#"{"projekt":"p1","kunde":null}"#),
            Some(("p1".to_owned(), None))
        );
        assert_eq!(
            sitzung_lesen(br#"{"projekt":"p1","kunde":"k-1"}"#),
            Some(("p1".to_owned(), Some("k-1".to_owned())))
        );
        for t in [
            &br#"{"projekt":null,"kunde":null}"#[..],
            br#"{"projekt":"P1","kunde":null}"#,
            br#"{"projekt":"p1","kunde":"K"}"#,
            br#"{"projekt":"p1","kunde":1}"#,
            br#"{"projekt":"p1"}"#,
        ] {
            assert_eq!(sitzung_lesen(t), None);
        }
    }

    #[test]
    fn ref_zeilen_form() {
        let a = "a".repeat(40);
        let n = "0".repeat(40);
        let z = ref_zeilen(&format!("refs/heads/x {a} refs/heads/y {n}\n\n")).expect("valid");
        assert_eq!(
            z,
            vec![RefZeile {
                lokal_ref: "refs/heads/x".to_owned(),
                lokal: a.clone(),
                remote_ref: "refs/heads/y".to_owned(),
                remote: n.clone()
            }]
        );
        assert_eq!(ref_zeilen(""), Some(Vec::new()));
        let b = "b".repeat(64);
        for t in [
            format!("x {a} refs/heads/y"),
            format!("x {a} refs/heads/y {n} z"),
            format!("x {a} refs/heads/y {b}"),
            format!("x {} refs/heads/y {n}", "A".repeat(40)),
            format!("x {} refs/heads/y {n}", "g".repeat(40)),
            format!("x {} refs/heads/y {}", "a".repeat(39), "0".repeat(39)),
            format!("x {a}  {n}"),
        ] {
            assert_eq!(ref_zeilen(&t), None, "{t}");
        }
        assert!(hash_form(&b));
        assert!(null_hash(&n));
        assert!(!null_hash(&a));
    }

    /// The names of refs below `refs/agenten/` (contract 13.3, M134); a branch of the person with that word is none.
    #[test]
    fn namen_der_agentenrefs() {
        for n in [
            "refs/agenten/x/arbeit",
            "refs/agenten/x/basis",
            "refs/Agenten/x/arbeit",
            "REFS/AGENTEN/x",
            "agenten/x/arbeit",
            "refs/agenten/x/arbeit^0",
            "agenten/x/arbeit~1",
            "ref\u{17f}/agenten/x/arbeit",
        ] {
            assert!(ist_agentenref(n), "{n}");
        }
        for n in [
            "refs/heads/agenten/x",
            "refs/heads/main",
            "refs/agentenx/y",
            "refs/agenten",
            "refs/refs/agenten/x",
            "HEAD",
            "(delete)",
            "",
        ] {
            assert!(!ist_agentenref(n), "{n}");
        }
        assert!(!ist_agentenref(&"a".repeat(40)));
    }

    /// The work of an agent under every way to name it (contract 13.3, M134): a branch of the person on the same commit is none,
    /// also as `HEAD`; a detached `HEAD`, a hash and an expression count by the tips below `refs/agenten/`.
    #[test]
    fn arbeit_eines_agenten_ohne_namen() {
        if !git_erlaubt(None) {
            return;
        }
        let (ordner, g) = testrepo("agentenarbeit");
        g(&["commit", "-q", "--allow-empty", "-m", "a"]);
        let eigen = g(&["rev-parse", "HEAD"]);
        g(&["commit", "-q", "--allow-empty", "-m", "b"]);
        let arbeit = g(&["rev-parse", "HEAD"]);
        g(&["update-ref", "refs/agenten/x/arbeit", "HEAD"]);
        g(&["symbolic-ref", "refs/heads/zeiger", "refs/agenten/x/arbeit"]);
        g(&["update-ref", "refs/anderswo/y", "HEAD"]);
        g(&["tag", "marke"]);
        let von = |quelle: &str, hash: &str| vom_agenten(Some(&ordner), quelle, hash, Wessen::Hook);
        for q in [
            "refs/agenten/x/arbeit",
            "refs/heads/zeiger",
            "refs/heads/zeiger^0",
            "refs/heads/main^0",
            &arbeit,
            &arbeit[..12],
            "gibt-es-nicht",
        ] {
            assert!(von(q, &arbeit), "{q}");
        }
        for q in [
            "HEAD",
            "refs/heads/main",
            "main",
            "refs/tags/marke",
            "refs/anderswo/y",
        ] {
            assert!(!von(q, &arbeit), "{q}");
        }
        // Another commit than the tip, and deleting a ref.
        assert!(!von(&eigen, &eigen));
        assert!(!von("HEAD~1", &eigen));
        assert!(!von("(delete)", &"0".repeat(40)));
        g(&["update-ref", "--no-deref", "HEAD", "HEAD"]);
        assert!(von("HEAD", &arbeit));
        // An annotated tag as the tip: the tag object and its commit.
        g(&["update-ref", "-d", "refs/agenten/x/arbeit"]);
        assert!(!von("HEAD", &arbeit));
        g(&["tag", "-a", "-m", "t", "objekt"]);
        let tag = g(&["rev-parse", "refs/tags/objekt"]);
        g(&["update-ref", "refs/agenten/x/stand", &tag]);
        assert!(von("HEAD", &arbeit));
        assert!(von(&tag, &tag));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn unter_dem_baum() {
        let baum = Path::new("/nirgends/baum");
        assert!(unter(Path::new("/nirgends/baum/x.json"), baum));
        assert!(unter(Path::new("/nirgends/baum"), baum));
        assert!(unter(Path::new("/a/../nirgends/baum/x"), baum));
        assert!(!unter(Path::new("/nirgends/baumx/y"), baum));
        assert!(!unter(Path::new("/nirgends/anders/y"), baum));
    }

    #[test]
    fn commits_aus_dem_log() {
        let h1 = "1".repeat(40);
        let h2 = "2".repeat(40);
        let aus = format!("{h1}\0A\0a@x\0C\0c@x\0Z1\n\nB\n\0\n{h2}\0D\0d@x\0E\0e@x\0Z2\n\0\n");
        let c = commits_lesen(aus.as_bytes()).expect("valid");
        assert_eq!(c.len(), 2);
        assert_eq!(c[0]["hash"], h1.as_str());
        assert_eq!(c[0]["nachricht"], "Z1\n\nB\n");
        assert_eq!(c[0]["autor"], json!({"name": "A", "mail": "a@x"}));
        assert_eq!(c[0]["committer"], json!({"name": "C", "mail": "c@x"}));
        assert_eq!(c[1]["hash"], h2.as_str());
        assert_eq!(commits_lesen(b""), Some(Vec::new()));
        assert_eq!(commits_lesen(b"\n"), Some(Vec::new()));
        assert_eq!(
            commits_lesen(format!("{h1}\0A\0a\0C\0c\0\n").as_bytes()),
            None
        );
        assert_eq!(commits_lesen(b"xyz\0A\0a\0C\0c\0M\0\n"), None);
        assert_eq!(
            commits_lesen(format!("{h1}\0A\0a\0C\0c\0M\0x").as_bytes()),
            None
        );
        assert_eq!(commits_lesen(&[0xff, 0]), None);
    }

    #[test]
    fn diff_und_baum() {
        let h = "e".repeat(40);
        let n = "0".repeat(40);
        let aus = format!(
            ":000000 100644 {n} {h} A\0neu.txt\0:100644 000000 {h} {n} D\0weg.txt\0:100644 100644 {h} {h} M\0alt.txt\0:000000 160000 {n} {h} A\0sub\0"
        );
        let mut m = BTreeMap::new();
        diff_lesen(aus.as_bytes(), &mut m).expect("valid");
        assert_eq!(
            m[&b"neu.txt".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), false))
            }
        );
        assert_eq!(
            m[&b"weg.txt".to_vec()],
            Aenderung {
                art: "geloescht",
                objekt: None
            }
        );
        assert_eq!(
            m[&b"alt.txt".to_vec()],
            Aenderung {
                art: "geaendert",
                objekt: Some((h.clone(), false))
            }
        );
        assert_eq!(
            m[&b"sub".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), true))
            }
        );
        // A second border does not overwrite what the first one found.
        diff_lesen(
            format!(":100644 100644 {h} {h} M\0neu.txt\0").as_bytes(),
            &mut m,
        )
        .expect("valid");
        assert_eq!(m[&b"neu.txt".to_vec()].art, "neu");
        assert_eq!(diff_lesen(b"x\0p\0", &mut m), None);
        assert_eq!(diff_lesen(b":1 2 3 4\0p\0", &mut m), None);
        assert_eq!(
            diff_lesen(format!(":0 1 {n} {h} A").as_bytes(), &mut BTreeMap::new()),
            None
        );
        let mut b = BTreeMap::new();
        baum_lesen(
            format!("100644 blob {h}\ta/b.txt\0160000 commit {h}\tmod\0").as_bytes(),
            &mut b,
        )
        .expect("valid");
        assert_eq!(
            b[&b"a/b.txt".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), false))
            }
        );
        assert_eq!(
            b[&b"mod".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), true))
            }
        );
        assert_eq!(baum_lesen(b"100644 blob x", &mut b), None);
        assert_eq!(baum_lesen(b"100644 blob\tx\0", &mut b), None);
        assert_eq!(hex(&[0, 0xab, 0x10]), "00ab10");
    }
}

/// The trusted git of the system under Windows on real access lists (contract 13.3): the person and the app container of the
/// token of this process. They run only in the Windows VM; under Linux and macOS they are not built.
#[cfg(all(test, windows))]
mod tests_git_windows {
    use super::*;

    fn prozess() -> Wer {
        wer_des_prozesses().expect("token of the process")
    }

    fn erhoeht() -> bool {
        winsys::erhoeht().expect("elevation")
    }

    /// A program of Windows (owner `TrustedInstaller`, the users read) passes the rule of the git of the system; with an
    /// elevated token the administrators write, and it does not.
    #[test]
    fn programm_von_windows_vertraut() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        assert_eq!(git_pruefen(cmd, &prozess()).is_ok(), !erhoeht());
    }

    /// Git for Windows in `C:\Program Files\Git`, where it is installed: trusted without an elevated token, and then the
    /// trusted git of the process is one of [`SYSTEM_GIT`].
    #[test]
    fn git_unter_program_files() {
        let da: Vec<&str> = SYSTEM_GIT
            .iter()
            .copied()
            .filter(|g| g.starts_with(r"C:\Program Files\Git\") && Path::new(g).is_file())
            .collect();
        for g in &da {
            assert_eq!(
                git_pruefen(Path::new(g), &prozess()).is_ok(),
                !erhoeht(),
                "{g}"
            );
        }
        if !da.is_empty() && !erhoeht() {
            assert!(vertrautes_git().is_some());
        }
    }

    /// A git in a folder of the person (the temporary folder, `%LOCALAPPDATA%`): its owner is the person, so it is not trusted.
    #[test]
    fn git_der_person_nicht_vertraut() {
        let o = std::env::temp_dir().join(format!("et-git-person-{}", std::process::id()));
        std::fs::create_dir_all(&o).expect("folder");
        let git = o.join("git.exe");
        std::fs::write(&git, b"x").expect("file");
        assert_eq!(
            git_pruefen(&git, &prozess()),
            Err(Code::HookordnerSchreibbar)
        );
        let _ = std::fs::remove_dir_all(&o);
        if let Some(lokal) = std::env::var_os("LOCALAPPDATA") {
            let lokal = std::fs::canonicalize(lokal).expect("resolved");
            assert!(eintrag_schreibbar(&lokal, &prozess(), false));
        }
    }

    /// Who reads the token judges for its person, outside an app container without a container.
    #[test]
    fn wer_aus_dem_token() {
        let w = prozess();
        assert!(w.prozess);
        assert_eq!(w.konto, winsys::eigene_sid().expect("own SID"));
        assert_eq!(w.container, None);
    }
}

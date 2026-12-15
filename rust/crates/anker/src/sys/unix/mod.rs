//! The Unix platform of the anchor (Linux and macOS), without `unsafe`: the rights of a path as the kernel shows them
//! (`lstat`, never following a link), files opened with `O_NOFOLLOW`, writes through a new file and `rename`, accounts
//! through the user database, programs started with a fixed path and a fixed environment.
//!
//! - [`endpunkt`]: the Unix socket of the service, the peer measured by the kernel, the client.
//! - [`programme`]: the three programs and the check command.
//! - `konto` (Linux only): the own account of the orchestrator for the check command (section 9.4).
//!
//! Every place comes from [`crate::orte`] under [`Orte::fest`], the root `/` with root as uid 0. `Orte::unter` puts the
//! same places under another folder with another account in the role of root; it is built for the tests of this crate
//! only (`cfg(test)`). No program can call it, and nothing of the environment, the home folder or an argument reaches
//! it.

pub mod endpunkt;
#[cfg(target_os = "linux")]
pub mod konto;
pub mod programme;

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags, RawMode, Stat};

use crate::orte::{System, Wert};
use crate::rechte::{Konten, KontoArt, Rechte};
use crate::stamm::Ablage;

/// The system this build runs on.
#[must_use]
pub fn system() -> System {
    if cfg!(target_os = "macos") {
        System::Macos
    } else {
        System::Linux
    }
}

/// Where the fixed places lie and which account is root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orte {
    wurzel: PathBuf,
    root_uid: u32,
    system: System,
}

impl Orte {
    /// The places of the programs: the root `/`, root is uid 0, the own system.
    #[must_use]
    pub fn fest() -> Orte {
        Orte {
            wurzel: PathBuf::from("/"),
            root_uid: 0,
            system: system(),
        }
    }

    /// Test seam: the same places under `wurzel`, and `root_uid` in the role of root. Built for the tests of this crate
    /// only; no program can call it.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn unter(wurzel: &Path, root_uid: u32) -> Orte {
        Orte {
            wurzel: wurzel.to_path_buf(),
            root_uid,
            system: system(),
        }
    }

    /// The system.
    #[must_use]
    pub fn system(&self) -> System {
        self.system
    }

    /// The account in the role of root.
    #[must_use]
    pub fn root_uid(&self) -> u32 {
        self.root_uid
    }

    /// The path of the fixed place `fest` (absolute, from [`crate::orte`]).
    #[must_use]
    pub fn pfad(&self, fest: &str) -> PathBuf {
        self.wurzel.join(fest.trim_start_matches('/'))
    }

    /// The file `name` in the fixed folder `fest`.
    #[must_use]
    pub fn datei(&self, fest: &str, name: &str) -> PathBuf {
        self.pfad(fest).join(name)
    }

    /// The ancestors of `pfad` that the rule R-ROOT covers: every parent up to the root of these places.
    fn vorfahren<'p>(&self, pfad: &'p Path) -> impl Iterator<Item = &'p Path> {
        let wurzel = self.wurzel.clone();
        let mut fertig = false;
        pfad.ancestors().skip(1).take_while(move |a| {
            let weiter = !fertig;
            fertig = fertig || *a == wurzel.as_path();
            weiter
        })
    }
}

// ------------------------------------------------------------------ accounts

/// The groups whose members count as the person (proposal, OPEN of the contract): they can become root, or read the
/// logs of the system (`adm`). Every other account that is not root is "another account". Grants outside the groups
/// (`sudoers`, polkit, `doas`) the core cannot read safely; the setup checks them (section 3.1). The same list as duty 1
/// of the check command ([`crate::pruefbefehl::ADMIN_GRUPPEN`]).
pub const ADMIN_GRUPPEN: [&str; 5] = crate::pruefbefehl::ADMIN_GRUPPEN;

/// The name of `uid` in the user database, or `uid:<n>` if it has none.
#[must_use]
pub fn name_von_uid(uid: u32) -> String {
    nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(uid))
        .ok()
        .flatten()
        .map_or_else(|| format!("uid:{uid}"), |u| u.name)
}

/// The uid of the account `name` (also of the form `uid:<n>`), or `None`.
#[must_use]
pub fn uid_von_name(name: &str) -> Option<u32> {
    if let Some(zahl) = name.strip_prefix("uid:") {
        return zahl.parse().ok();
    }
    nix::unistd::User::from_name(name)
        .ok()
        .flatten()
        .map(|u| u.uid.as_raw())
}

/// The account `name` is a member of one of [`ADMIN_GRUPPEN`] (listed, or as its primary group).
#[must_use]
pub fn admin_mitglied(name: &str) -> bool {
    let primaer = nix::unistd::User::from_name(name)
        .ok()
        .flatten()
        .map(|u| u.gid);
    ADMIN_GRUPPEN.iter().any(|g| {
        nix::unistd::Group::from_name(g)
            .ok()
            .flatten()
            .is_some_and(|gr| Some(gr.gid) == primaer || gr.mem.iter().any(|m| m == name))
    })
}

/// The kind of an account from what the user database says: the uid of root is root; a member of an admin group is
/// the person; everything else, an unknown account included, is another account.
#[must_use]
pub fn konto_art(uid: Option<u32>, root_uid: u32, admin: bool) -> KontoArt {
    match uid {
        Some(u) if u == root_uid => KontoArt::Root,
        Some(_) if admin => KontoArt::Person,
        _ => KontoArt::Andere,
    }
}

// ------------------------------------------------------------------ rights

/// The rights after `lstat`: the owner reads and writes always (it may change the mode); the group and the others
/// read with any bit and write with the bit `w`. The group is named `gruppe:<gid>`, the others `alle`; neither is ever
/// root.
#[must_use]
pub fn rechte_aus(
    besitzer: String,
    gid: u32,
    modus: u32,
    verweis: bool,
    vorfahren_ok: bool,
) -> Rechte {
    let mut schreibbar = vec![besitzer.clone()];
    let mut lesbar = vec![besitzer.clone()];
    if modus & 0o070 != 0 {
        let g = format!("gruppe:{gid}");
        if modus & 0o020 != 0 {
            schreibbar.push(g.clone());
        }
        lesbar.push(g);
    }
    if modus & 0o007 != 0 {
        if modus & 0o002 != 0 {
            schreibbar.push("alle".to_owned());
        }
        lesbar.push("alle".to_owned());
    }
    Rechte {
        besitzer,
        schreibbar,
        lesbar,
        verweis,
        vorfahren_ok,
    }
}

/// The rule of an ancestor (R-ROOT, as Halter 2.3a H5): a folder, no link, owned by root, not writable for group or
/// others.
#[must_use]
pub fn vorfahr_ok(modus: RawMode, uid: u32, root_uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::Directory && uid == root_uid && modus & 0o022 == 0
}

fn lstat(pfad: &Path) -> io::Result<Stat> {
    rustix::fs::statat(CWD, pfad, AtFlags::SYMLINK_NOFOLLOW).map_err(io::Error::from)
}

/// The mode bits as `u32` (`mode_t` has 32 bits under Linux, 16 under macOS).
#[cfg_attr(
    target_os = "linux",
    allow(
        clippy::useless_conversion,
        reason = "mode_t is u32 under Linux, u16 under macOS"
    )
)]
fn modus_von(st: &Stat) -> u32 {
    u32::from(st.st_mode)
}

/// Every ancestor of `pfad` passes [`vorfahr_ok`].
#[must_use]
pub fn vorfahren_ok(orte: &Orte, pfad: &Path) -> bool {
    orte.vorfahren(pfad)
        .all(|a| lstat(a).is_ok_and(|st| vorfahr_ok(st.st_mode, st.st_uid, orte.root_uid)))
}

/// The form of a place the check command takes from the user database (section 9.4): an absolute path from `/`
/// without an empty part, `.` or `..`, so also without `/` at the end. The kernel follows a link at the end of `…/` or
/// `…/.` even with `lstat`; a place of another form is not measurable.
#[must_use]
pub fn pfad_form_ok(pfad: &str) -> bool {
    pfad.strip_prefix('/').is_some_and(|rest| {
        rest.split('/')
            .all(|teil| !teil.is_empty() && teil != "." && teil != "..")
    })
}

/// The permission bits of `pfad` (`0o7777` at most), without following a link; `None` if it cannot be measured.
#[must_use]
pub fn modus_messen(pfad: &Path) -> Option<u32> {
    lstat(pfad).ok().map(|st| modus_von(&st) & 0o7777)
}

/// Every file and folder below the folder `ordner`, at any depth, as its path relative to `ordner` (parts joined with
/// `/`) and whether it is a folder; sorted. A link below is listed as no folder and not followed. `None` if `ordner` is
/// no folder (a link included), a folder below cannot be read, or a name is not UTF-8. An empty list means "measured:
/// no entry".
#[must_use]
pub fn eintraege_messen(ordner: &Path) -> Option<Vec<(String, bool)>> {
    let st = lstat(ordner).ok()?;
    if FileType::from_raw_mode(st.st_mode) != FileType::Directory {
        return None;
    }
    let mut alle = Vec::new();
    let mut offen = vec![String::new()];
    while let Some(teil) = offen.pop() {
        for e in std::fs::read_dir(ordner.join(&teil)).ok()? {
            let e = e.ok()?;
            let name = e.file_name().into_string().ok()?;
            let rel = if teil.is_empty() {
                name
            } else {
                format!("{teil}/{name}")
            };
            // the type of the entry itself: a link is no folder
            let ist_ordner = e.file_type().ok()?.is_dir();
            if ist_ordner {
                offen.push(rel.clone());
            }
            alle.push((rel, ist_ordner));
        }
    }
    alle.sort();
    Some(alle)
}

/// The measured rights of `pfad`, without following a link; `None` if it does not exist or cannot be measured.
#[must_use]
pub fn messen(orte: &Orte, pfad: &Path) -> Option<Rechte> {
    let st = lstat(pfad).ok()?;
    let modus = modus_von(&st);
    let verweis = FileType::from_raw_mode(st.st_mode) == FileType::Symlink;
    Some(rechte_aus(
        name_von_uid(st.st_uid),
        st.st_gid,
        modus,
        verweis,
        vorfahren_ok(orte, pfad),
    ))
}

// ------------------------------------------------------------------ files

/// Opens `pfad` for reading without following a link and without blocking on a pipe; the file and its `fstat`.
///
/// # Errors
/// Any error of the system; a link is `ELOOP` (macOS and Linux).
pub fn oeffnen(pfad: &Path) -> io::Result<(File, Stat)> {
    let fd: OwnedFd = rustix::fs::openat(
        CWD,
        pfad,
        // `union` instead of `|`: the flags are disjoint, so `|` and `^` would give the same set
        OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::empty(),
    )?;
    let st = rustix::fs::fstat(&fd)?;
    Ok((File::from(fd), st))
}

/// The file is a regular file.
#[must_use]
pub fn regulaer(st: &Stat) -> bool {
    FileType::from_raw_mode(st.st_mode) == FileType::RegularFile
}

/// Reads at most `grenze + 1` bytes from `datei`.
///
/// # Errors
/// Any error of reading.
pub fn lesen_bis(datei: File, grenze: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    datei
        .take(grenze.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The bytes of the regular file `pfad`, at most `grenze + 1` of them; `None` for a link, another kind of file or any
/// error.
#[must_use]
pub fn lies_datei(pfad: &Path, grenze: u64) -> Option<Vec<u8>> {
    let (datei, st) = oeffnen(pfad).ok()?;
    if !regulaer(&st) {
        return None;
    }
    lesen_bis(datei, grenze).ok()
}

/// Writes `bytes` as the file `name` in `ordner` with mode `modus`: a new file `.<name>.neu` (exclusive, no link),
/// written and synced, then renamed over `name` and the folder synced. A reader sees the old or the new file, never a
/// part.
///
/// # Errors
/// Any error of the system.
pub fn schreibe_atomar(ordner: &Path, name: &str, bytes: &[u8], modus: RawMode) -> io::Result<()> {
    let dir: OwnedFd = rustix::fs::openat(CWD, ordner, ORDNER_OEFFNEN, Mode::empty())?;
    let neu = format!(".{name}.neu");
    match rustix::fs::unlinkat(&dir, neu.as_str(), AtFlags::empty()) {
        Ok(()) | Err(rustix::io::Errno::NOENT) => {}
        Err(e) => return Err(e.into()),
    }
    let m = Mode::from_raw_mode(modus);
    let fd: OwnedFd = rustix::fs::openat(
        &dir,
        neu.as_str(),
        OFlags::WRONLY
            .union(OFlags::CREATE)
            .union(OFlags::EXCL)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC),
        m,
    )?;
    rustix::fs::fchmod(&fd, m)?;
    let mut datei = File::from(fd);
    datei.write_all(bytes)?;
    datei.sync_all()?;
    rustix::fs::renameat(&dir, neu.as_str(), &dir, name)?;
    rustix::fs::fsync(&dir)?;
    Ok(())
}

/// Removes the file `name` in `ordner` if it is there.
///
/// # Errors
/// Any error of the system except a missing file.
pub fn entfernen(ordner: &Path, name: &str) -> io::Result<()> {
    let dir: OwnedFd = rustix::fs::openat(CWD, ordner, ORDNER_OEFFNEN, Mode::empty())?;
    match rustix::fs::unlinkat(dir.as_fd(), name, AtFlags::empty()) {
        Ok(()) | Err(rustix::io::Errno::NOENT) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// How a folder is opened to write or remove in it: a folder only, no link.
const ORDNER_OEFFNEN: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// The largest package the anchor copies, in bytes.
pub const PAKET_GRENZE: u64 = 1 << 30;

/// Copies the regular file `von` (no link) into `nach` as `<sha256><endung>` with mode 0600 and returns the sha256 of
/// the copy; the hash is over the bytes written. `None` for a link, another kind of file, a file over `grenze` bytes or
/// any error.
#[must_use]
pub fn kopieren(von: &Path, nach: &Path, endung: &str, grenze: u64) -> Option<String> {
    let bytes = lies_datei(von, grenze)?;
    if bytes.len() as u64 > grenze {
        return None;
    }
    let sha = formate::kette::sha256_hex(&bytes);
    schreibe_atomar(nach, &format!("{sha}{endung}"), &bytes, 0o600).ok()?;
    Some(sha)
}

/// A file name of a folder: 1 to 255 bytes, no `/`, no NUL, not `.` or `..`, no leading dot.
#[must_use]
pub fn name_ok(name: &str) -> bool {
    (1..=255).contains(&name.len())
        && !name.starts_with('.')
        && !name.bytes().any(|c| c == b'/' || c == 0)
}

/// Creates the folder `pfad` with mode 0700 if it is missing; an existing one must be a folder, no link.
///
/// # Errors
/// Any error of the system, or `AlreadyExists` for something else at the path.
pub fn ordner_sichern(pfad: &Path) -> io::Result<()> {
    match rustix::fs::mkdirat(CWD, pfad, Mode::from_raw_mode(0o700)) {
        // something is there already: it must be a folder, measured without following a link
        Err(rustix::io::Errno::EXIST) => {
            if FileType::from_raw_mode(lstat(pfad)?.st_mode) == FileType::Directory {
                Ok(())
            } else {
                Err(io::ErrorKind::AlreadyExists.into())
            }
        }
        r => r.map_err(io::Error::from),
    }
}

/// Creates the folder `pfad` with mode 0755 if it is missing (the mode set on the open folder, whatever the umask); an
/// existing one must be a folder, no link, owned by `uid`.
///
/// # Errors
/// Any error of the system, or `AlreadyExists` for something else at the path or a folder of another owner.
pub fn ordner_offen_sichern(pfad: &Path, uid: u32) -> io::Result<()> {
    match rustix::fs::mkdirat(CWD, pfad, Mode::from_raw_mode(0o700)) {
        Ok(()) => {
            let dir: OwnedFd = rustix::fs::openat(CWD, pfad, ORDNER_OEFFNEN, Mode::empty())?;
            rustix::fs::fchmod(&dir, Mode::from_raw_mode(0o755))?;
            Ok(())
        }
        // something is there already: a folder of `uid`, measured without following a link
        Err(rustix::io::Errno::EXIST) => {
            let st = lstat(pfad)?;
            if FileType::from_raw_mode(st.st_mode) == FileType::Directory && st.st_uid == uid {
                Ok(())
            } else {
                Err(io::ErrorKind::AlreadyExists.into())
            }
        }
        Err(e) => Err(e.into()),
    }
}

/// Removes every entry of the folder `ordner` that is no folder and whose name is not in `behalten` (section 8.4):
/// regular files and links alike, without following a link; folders stay. A missing folder is nothing to do.
///
/// # Errors
/// Any error of the system while listing or removing; the entries removed before stay removed.
pub fn ordner_ausduennen(
    ordner: &Path,
    behalten: &std::collections::BTreeSet<String>,
) -> io::Result<()> {
    let dir: OwnedFd = match rustix::fs::openat(CWD, ordner, ORDNER_OEFFNEN, Mode::empty()) {
        Ok(d) => d,
        Err(rustix::io::Errno::NOENT) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let mut weg = Vec::new();
    let mut liste = rustix::fs::Dir::read_from(&dir)?;
    while let Some(eintrag) = liste.read() {
        let eintrag = eintrag?;
        let name = eintrag.file_name();
        // the type measured without following a link; `.` and `..` are folders and stay
        let st = rustix::fs::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
        let ist_ordner = FileType::from_raw_mode(st.st_mode) == FileType::Directory;
        let bleibt = name.to_str().is_ok_and(|n| behalten.contains(n));
        if !ist_ordner && !bleibt {
            weg.push(name.to_owned());
        }
    }
    drop(liste);
    for name in &weg {
        match rustix::fs::unlinkat(&dir, name.as_c_str(), AtFlags::empty()) {
            Ok(()) | Err(rustix::io::Errno::NOENT) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// 16 bytes of the kernel's random source as 32 lower hex, or `None`.
#[must_use]
pub fn zufall_hex() -> Option<String> {
    let mut b = [0u8; 16];
    File::open("/dev/urandom").ok()?.read_exact(&mut b).ok()?;
    Some(crate::nachweis::hex(&b))
}

/// Now in milliseconds since 1970.
#[must_use]
pub fn jetzt_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

// ------------------------------------------------------------------ programs

/// The fixed environment as text pairs; `None` if a value can only come from the registry of Windows.
#[must_use]
pub fn umgebung_text(u: &[(&'static str, Wert)]) -> Option<Vec<(&'static str, &'static str)>> {
    u.iter()
        .map(|(k, w)| match w {
            Wert::Fest(t) => Some((*k, *t)),
            Wert::SystemRootAusRegistry => None,
        })
        .collect()
}

/// Starts `programm` with exactly `argumente` and exactly the environment `umgebung` (nothing of the own one), no
/// stdin, the folder `/`, and waits; its exit code, or -1 if it cannot start or ends by a signal. `Command` with an
/// absolute path never searches `PATH`.
#[must_use]
pub fn starte(programm: &str, argumente: &[String], umgebung: &[(&str, &str)]) -> i32 {
    if !programm.starts_with('/') {
        return -1;
    }
    Command::new(programm)
        .args(argumente)
        .env_clear()
        .envs(umgebung.iter().copied())
        .stdin(Stdio::null())
        .current_dir("/")
        .status()
        .ok()
        .and_then(|s| s.code())
        .unwrap_or(-1)
}

// ------------------------------------------------------------------ the core's view

/// The platform for the core: accounts, rights and files at the fixed places.
#[derive(Debug, Clone)]
pub struct Unix {
    /// The places.
    pub orte: Orte,
}

impl Konten for Unix {
    fn art(&self, name: &str) -> KontoArt {
        let uid = uid_von_name(name);
        konto_art(
            uid,
            self.orte.root_uid,
            uid.is_some() && admin_mitglied(name),
        )
    }

    /// Free for a role of the root file: an entry of the user database under this name (a name of the form `uid:<n>`
    /// has none) that is another account.
    fn frei(&self, name: &str) -> bool {
        let eingetragen = nix::unistd::User::from_name(name).ok().flatten().is_some();
        eingetragen && self.art(name) == KontoArt::Andere
    }
}

impl Ablage for Unix {
    fn system(&self) -> System {
        self.orte.system
    }

    /// `None` whenever the path cannot be measured, not only when it is missing. A measured result never has empty
    /// lists: the owner is always in both. ACLs are not read (OPEN 14 of the contract).
    fn rechte(&self, pfad: &str) -> Option<Rechte> {
        messen(&self.orte, &self.orte.pfad(pfad))
    }

    fn lies(&self, pfad: &str, grenze: usize) -> Option<Vec<u8>> {
        lies_datei(&self.orte.pfad(pfad), grenze as u64)
    }
}

#[cfg(test)]
mod tests;

//! The own account of the orchestrator under Linux (section 9.4, duties 1 to 3 of section 6.1): every group of the account
//! (`getgrouplist` and the groups of its running processes), its home and its run folder from the user database, and
//! the inbox of the service. Each place is measured without following a link, with its POSIX ACL. What cannot be
//! measured counts as readable and writable for every account.

use std::ffi::CString;
use std::path::Path;

use nix::unistd::{Gid, Group};
use rustix::fs::FileType;
use rustix::io::Errno;

use super::programme::fehlt;
use super::{
    ADMIN_GRUPPEN, Orte, lstat, modus_von, name_von_uid, pfad_form_ok, rechte_aus, vorfahren_ok,
};
use crate::orte;
use crate::pruefbefehl::Konto;
use crate::rechte::Rechte;

/// The folder of the run folders of the accounts (`/run/user/<uid>`, OPEN 24 of the contract).
pub const LAUFORDNER: &str = "/run/user";
/// The extended attribute of the access ACL.
pub const ACL_ZUGRIFF: &str = "system.posix_acl_access";
/// The extended attribute of the default ACL of a folder.
pub const ACL_VORGABE: &str = "system.posix_acl_default";
/// The largest ACL the check reads, in bytes; a larger one counts as not measured.
pub const ACL_GRENZE: usize = 1 << 16;
/// The types of file system (`f_type` of `statfs`) whose access the owner, the mode and a POSIX ACL decide: ext2 to
/// ext4, xfs, btrfs, tmpfs (section 9.4). Only there an `EOPNOTSUPP` for the ACL means "no ACL".
pub const OHNE_ACL: [u32; 4] = [0xEF53, 0x5846_5342, 0x9123_683E, 0x0102_1994];

/// Tag of an ACL entry: the owner.
const USER_OBJ: u16 = 0x01;
/// Tag of an ACL entry: a named account.
const USER: u16 = 0x02;
/// Tag of an ACL entry: the own group.
const GROUP_OBJ: u16 = 0x04;
/// Tag of an ACL entry: a named group.
const GROUP: u16 = 0x08;
/// Tag of an ACL entry: the mask of named entries and the own group.
const MASK: u16 = 0x10;
/// Tag of an ACL entry: every other account.
const OTHER: u16 = 0x20;

/// One entry of a POSIX ACL as Linux stores it: tag, permission bits (`rwx` as 4, 2, 1), id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AclEintrag {
    /// The tag.
    pub tag: u16,
    /// The permission bits.
    pub rechte: u16,
    /// The uid or gid of a named entry.
    pub id: u32,
}

/// The entries of an ACL in the form of Linux (`posix_acl_xattr.h`): version 2 in four bytes, then entries of eight bytes
/// (tag and permission in two bytes each, id in four, little endian). `None` for another version, a broken length, an
/// unknown tag or permission bits above `rwx`.
#[must_use]
pub fn acl_lesen(bytes: &[u8]) -> Option<Vec<AclEintrag>> {
    let (kopf, rest) = bytes.split_first_chunk::<4>()?;
    let (eintraege, uebrig) = rest.as_chunks::<8>();
    if u32::from_le_bytes(*kopf) != 2 || !uebrig.is_empty() {
        return None;
    }
    eintraege
        .iter()
        .map(|&[t0, t1, r0, r1, i0, i1, i2, i3]| {
            let tag = u16::from_le_bytes([t0, t1]);
            let rechte = u16::from_le_bytes([r0, r1]);
            let id = u32::from_le_bytes([i0, i1, i2, i3]);
            let bekannt = [USER_OBJ, USER, GROUP_OBJ, GROUP, MASK, OTHER].contains(&tag);
            (bekannt && rechte <= 0o7).then_some(AclEintrag { tag, rechte, id })
        })
        .collect()
}

/// The rights an ACL gives besides the owner: a named account, a named group and the own group (`gruppe:<gid>`) with the
/// mask, the others (`alle`) without. Any bit reads (passing a folder included), the bit 2 writes. The owner reads and
/// writes always.
#[must_use]
pub fn rechte_aus_acl(
    besitzer: String,
    gid: u32,
    eintraege: &[AclEintrag],
    vorfahren_ok: bool,
) -> Rechte {
    let maske = eintraege
        .iter()
        .find(|e| e.tag == MASK)
        .map_or(0o7, |e| e.rechte);
    let mut r = Rechte {
        besitzer: besitzer.clone(),
        schreibbar: vec![besitzer.clone()],
        lesbar: vec![besitzer],
        verweis: false,
        vorfahren_ok,
    };
    for e in eintraege {
        let (wer, bits) = match e.tag {
            USER => (name_von_uid(e.id), e.rechte & maske),
            GROUP_OBJ => (format!("gruppe:{gid}"), e.rechte & maske),
            GROUP => (format!("gruppe:{}", e.id), e.rechte & maske),
            OTHER => ("alle".to_owned(), e.rechte),
            // the owner is in both lists already; the mask only limits
            _ => continue,
        };
        if bits & 0o2 != 0 {
            r.schreibbar.push(wer.clone());
        }
        if bits != 0 {
            r.lesbar.push(wer);
        }
    }
    r
}

/// What a read of an ACL into `puffer` means (section 9.4): the bytes read, in the form of Linux; no entry for
/// `ENODATA` (no ACL stored; Linux stores no ACL without entries either), and for `EOPNOTSUPP` only if `ohne_acl` says
/// the file system is one of [`OHNE_ACL`]; `None` for every other error and for `EOPNOTSUPP` elsewhere (`NFSv4`, CIFS
/// or FUSE keep an ACL of another form, or decide access in a program).
#[must_use]
pub fn acl_aus(
    gelesen: Result<usize, Errno>,
    puffer: &[u8],
    ohne_acl: impl FnOnce() -> bool,
) -> Option<Vec<AclEintrag>> {
    match gelesen {
        Ok(n) => acl_lesen(puffer.get(..n)?),
        Err(Errno::NODATA) => Some(Vec::new()),
        Err(Errno::NOTSUP) if ohne_acl() => Some(Vec::new()),
        Err(_) => None,
    }
}

/// The type `typ` (`f_type` of `statfs`, as wide as the system has it) is one of [`OHNE_ACL`]; only its low 32 bits
/// count, as the kernel defines the types in 32 bits.
#[must_use]
pub fn typ_ohne_acl(typ: i128) -> bool {
    u32::try_from(typ & 0xffff_ffff).is_ok_and(|t| OHNE_ACL.contains(&t))
}

/// The file system of `pfad` is one of [`OHNE_ACL`]; `false` if it cannot be measured.
fn dateisystem_ohne_acl(pfad: &Path) -> bool {
    rustix::fs::statfs(pfad).is_ok_and(|s| typ_ohne_acl(i128::from(s.f_type)))
}

/// The entries of the ACL `name` of `pfad`, not following a link: no entry if there is none, `None` if it cannot be
/// read, has an unknown form, or the file system answers for no POSIX ACL without being one of [`OHNE_ACL`].
fn acl(pfad: &Path, name: &str) -> Option<Vec<AclEintrag>> {
    let mut puffer = vec![0u8; ACL_GRENZE];
    let gelesen = rustix::fs::lgetxattr(pfad, name, &mut puffer[..]);
    acl_aus(gelesen, &puffer, || dateisystem_ohne_acl(pfad))
}

/// The rights of `pfad` with its POSIX ACL (section 9.4): with an access ACL its entries replace the bits of the group
/// and the others; a default ACL counts like an access ACL, since every new file in the folder gets it. A link is
/// measured as a link. `None` if it does not exist or cannot be measured, also if the path is not of the form
/// [`pfad_form_ok`] (a `/` or `/.` at the end would follow a link).
#[must_use]
pub fn ort_messen(orte: &Orte, pfad: &Path) -> Option<Rechte> {
    if !pfad.to_str().is_some_and(pfad_form_ok) {
        return None;
    }
    let st = lstat(pfad).ok()?;
    let besitzer = name_von_uid(st.st_uid);
    let vorfahren = vorfahren_ok(orte, pfad);
    if FileType::from_raw_mode(st.st_mode) == FileType::Symlink {
        return Some(rechte_aus(
            besitzer,
            st.st_gid,
            modus_von(&st),
            true,
            vorfahren,
        ));
    }
    let zugriff = acl(pfad, ACL_ZUGRIFF)?;
    let vorgabe = acl(pfad, ACL_VORGABE)?;
    let mut r = if zugriff.is_empty() {
        rechte_aus(
            besitzer.clone(),
            st.st_gid,
            modus_von(&st),
            false,
            vorfahren,
        )
    } else {
        rechte_aus_acl(besitzer.clone(), st.st_gid, &zugriff, vorfahren)
    };
    if !vorgabe.is_empty() {
        let v = rechte_aus_acl(besitzer, st.st_gid, &vorgabe, vorfahren);
        r.lesbar.extend(v.lesbar);
        r.schreibbar.extend(v.schreibbar);
    }
    Some(r)
}

/// The names of the groups `gids` (section 9.4, duty 1): the name of each gid after `name_von`, `gid:<n>` without one,
/// and for a gid that one of the groups `admin` (name and gid) carries also that name. A second name of the same gid
/// thus hides no admin group.
#[must_use]
pub fn gruppen_namen(
    gids: &[u32],
    name_von: impl Fn(u32) -> Option<String>,
    admin: &[(&str, u32)],
) -> Vec<String> {
    let mut namen = Vec::new();
    for &g in gids {
        let name = name_von(g).unwrap_or_else(|| format!("gid:{g}"));
        let weitere: Vec<String> = admin
            .iter()
            .filter(|&&(a, ag)| ag == g && name != a)
            .map(|&(a, _)| a.to_owned())
            .collect();
        namen.push(name);
        namen.extend(weitere);
    }
    namen
}

/// The name of every group of the account `name` with its first group `gid` and the groups `prozesse` of its running
/// processes, after [`gruppen_namen`] with the gids of [`ADMIN_GRUPPEN`]; `None` if the list or the gid of an admin
/// group cannot be read.
#[must_use]
pub fn gruppen(name: &str, gid: Gid, prozesse: &[u32]) -> Option<Vec<String>> {
    let c = CString::new(name).ok()?;
    let mut gids: Vec<u32> = nix::unistd::getgrouplist(&c, gid)
        .ok()?
        .into_iter()
        .map(Gid::as_raw)
        .collect();
    for g in prozesse {
        if !gids.contains(g) {
            gids.push(*g);
        }
    }
    let mut admin = Vec::new();
    for a in ADMIN_GRUPPEN {
        if let Some(gr) = Group::from_name(a).ok()? {
            admin.push((a, gr.gid.as_raw()));
        }
    }
    let name_von = |g: u32| {
        Group::from_gid(Gid::from_raw(g))
            .ok()
            .flatten()
            .map(|gr| gr.name)
    };
    Some(gruppen_namen(&gids, name_von, &admin))
}

/// The uids (real, effective, saved, of the file system) and the groups of one `/proc/<pid>/status`; `None` without
/// both lines, without a uid, or with a value that is no number.
#[must_use]
pub fn status_lesen(text: &str) -> Option<(Vec<u32>, Vec<u32>)> {
    let zahlen = |kopf: &str| -> Option<Vec<u32>> {
        text.lines()
            .find_map(|z| z.strip_prefix(kopf))?
            .split_whitespace()
            .map(|n| n.parse::<u32>().ok())
            .collect()
    };
    let uids = zahlen("Uid:").filter(|u| !u.is_empty())?;
    Some((uids, zahlen("Groups:")?))
}

/// The mount of `/proc` in `mountinfo` (`/proc/self/mountinfo`) hides the processes of other accounts: an option
/// `hidepid` other than `0` or `off`. The last mount on `/proc` counts; `None` if there is none.
#[must_use]
pub fn proc_verborgen(mountinfo: &str) -> Option<bool> {
    mountinfo
        .lines()
        .filter_map(|zeile| {
            let (vorn, hinten) = zeile.split_once(" - ")?;
            let ort = vorn.split(' ').nth(4)?;
            let mut h = hinten.split(' ');
            let typ = h.next()?;
            let optionen = h.nth(1)?;
            (ort == "/proc" && typ == "proc").then(|| {
                optionen.split(',').any(|o| {
                    o.strip_prefix("hidepid=")
                        .is_some_and(|w| w != "0" && w != "off")
                })
            })
        })
        .next_back()
}

/// `/proc` hides from the account `eigene_uid` processes of the account `uid` it must see: it hides (`verborgen`), and
/// the reader is neither root nor that account.
#[must_use]
pub fn prozesse_verborgen(verborgen: bool, eigene_uid: u32, uid: u32) -> bool {
    verborgen && eigene_uid != 0 && eigene_uid != uid
}

/// An error reading the status of one process that leaves the measurement whole: the process ended between the list
/// and the read (`ENOENT`, `ESRCH`), or `/proc` hides it (`verborgen`), so it belongs to another account, since the
/// reader is the account or root ([`prozesse_verborgen`]).
#[must_use]
pub fn status_fehler_harmlos(f: &std::io::Error, verborgen: bool) -> bool {
    f.kind() == std::io::ErrorKind::NotFound
        || f.raw_os_error() == Some(Errno::SRCH.raw_os_error())
        || (verborgen && f.kind() == std::io::ErrorKind::PermissionDenied)
}

/// The groups of every running process of the account `uid`, read from `ordner` (`/proc` of the system) by the account
/// `eigene_uid` (section 9.4, duty 1). `None` if they cannot be measured in full: no list of mounts, `/proc` hides the
/// processes of other accounts from this one (`hidepid`, unless it runs as root or as the account), the folder cannot
/// be read, or the status of a process cannot be read for another reason than its end or, under `hidepid`, its account.
#[must_use]
pub fn prozess_gids(ordner: &Path, uid: u32, eigene_uid: u32) -> Option<Vec<u32>> {
    let mountinfo = std::fs::read(ordner.join("self/mountinfo")).ok()?;
    let verborgen = proc_verborgen(&String::from_utf8_lossy(&mountinfo))?;
    if prozesse_verborgen(verborgen, eigene_uid, uid) {
        return None;
    }
    let mut gids = Vec::new();
    for eintrag in std::fs::read_dir(ordner).ok()? {
        let name = eintrag.ok()?.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let text = match std::fs::read(ordner.join(pid).join("status")) {
            Ok(b) => b,
            Err(f) => {
                if status_fehler_harmlos(&f, verborgen) {
                    continue;
                }
                return None;
            }
        };
        let (uids, g) = status_lesen(&String::from_utf8_lossy(&text))?;
        if uids.contains(&uid) {
            for x in g {
                if !gids.contains(&x) {
                    gids.push(x);
                }
            }
        }
    }
    Some(gids)
}

/// The account `name` of the orchestrator with the service account `anker` at the places `orte`: its groups (with the
/// groups of its running processes from `/proc` of these places), its home, its run folder and the inbox. A place that
/// is missing, cannot be measured or is not of the form [`pfad_form_ok`] is [`fehlt`]; an account without an entry in
/// the user database has no groups and no places.
#[must_use]
pub fn messen(orte: &Orte, name: &str, anker: &str) -> Konto {
    let konto = nix::unistd::User::from_name(name).ok().flatten();
    let ort = |fest: Option<String>| {
        fest.filter(|f| pfad_form_ok(f))
            .and_then(|f| ort_messen(orte, &orte.pfad(&f)))
            .unwrap_or_else(fehlt)
    };
    let heim = konto
        .as_ref()
        .and_then(|k| k.dir.to_str().map(str::to_owned));
    let laufordner = konto
        .as_ref()
        .map(|k| format!("{LAUFORDNER}/{}", k.uid.as_raw()));
    let prozesse = konto.as_ref().and_then(|k| {
        prozess_gids(
            &orte.pfad("/proc"),
            k.uid.as_raw(),
            rustix::process::geteuid().as_raw(),
        )
    });
    Konto {
        name: name.to_owned(),
        anker: anker.to_owned(),
        gruppen: konto
            .as_ref()
            .and_then(|k| gruppen(&k.name, k.gid, prozesse.as_deref().unwrap_or_default())),
        prozesse_gemessen: prozesse.is_some(),
        heim: ort(heim),
        laufordner: ort(laufordner),
        eingang: ort(Some(orte::eingang(orte.system()).to_owned())),
    }
}

#[cfg(test)]
mod tests;

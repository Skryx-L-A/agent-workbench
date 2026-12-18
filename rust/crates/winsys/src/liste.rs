//! Access lists without the system: a self-relative security descriptor (the form `GetSecurityInfo` returns) is read here
//! byte by byte, the check "own list" judges what was read, and the lists that this crate writes are built here. The module
//! `sys::windows` only copies the bytes of the system and hands built bytes back to it.
//!
//! Forms (`winnt.h`): `SECURITY_DESCRIPTOR_RELATIVE` is revision (1), a spare byte, the control word, then the offsets of owner,
//! group, SACL and DACL (4 bytes each, little endian, 0 for none), 20 bytes in all. An `ACL` is revision, a spare byte, its
//! size (2 bytes), the count of entries (2 bytes) and 2 spare bytes; then the entries. An entry (`ACE`) is type, flags and
//! size (2 bytes), then for an allowing or denying entry the access mask (4 bytes) and the SID.

use crate::Fehler;
use crate::sid::Sid;

/// `SE_DACL_PRESENT` of the control word.
const SE_DACL_PRESENT: u16 = 0x0004;
/// `SE_DACL_PROTECTED`: the list takes no entry from the parent.
pub(crate) const SE_DACL_PROTECTED: u16 = 0x1000;
/// `SE_SELF_RELATIVE`: the offsets count from the start of the descriptor.
const SE_SELF_RELATIVE: u16 = 0x8000;
/// The size of `SECURITY_DESCRIPTOR_RELATIVE`.
const KOPF_SD: usize = 20;
/// The size of the head of an `ACL`.
const KOPF_ACL: usize = 8;
/// `ACL_REVISION`.
pub(crate) const ACL_REVISION: u8 = 2;
/// `ACL_REVISION_DS`, the other revision the system writes.
const ACL_REVISION_DS: u8 = 4;

/// `ACCESS_ALLOWED_ACE_TYPE`.
pub(crate) const ERLAUBT: u8 = 0;
/// `ACCESS_DENIED_ACE_TYPE`.
pub(crate) const VERBOTEN: u8 = 1;

/// `OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE`: files and folders below take the entry, `(OI)(CI)`.
pub(crate) const VERERBEN: u8 = 0x03;
/// `INHERIT_ONLY_ACE`: the entry is only handed down and does not count for the entry itself.
const NUR_VERERBEN: u8 = 0x08;
/// `INHERITED_ACE`: the entry came from the parent.
pub(crate) const GEERBT: u8 = 0x10;

/// `FILE_ALL_ACCESS`: what the owner holds with mode 0700.
pub(crate) const ALLES: u32 = 0x001F_01FF;
/// `FILE_GENERIC_READ | FILE_GENERIC_WRITE` (`0x0012_0089` and `0x0012_0116`): what the owner holds with mode 0600.
pub(crate) const LESEN_SCHREIBEN: u32 = 0x0012_019F;

/// Whether an entry stands for a file or for a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// A regular file: the counterpart of mode 0600.
    Datei,
    /// A folder: the counterpart of mode 0700.
    Ordner,
}

/// One entry of an access list as it stands in the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Eintrag {
    /// `AceType`.
    pub(crate) typ: u8,
    /// `AceFlags`.
    pub(crate) flags: u8,
    /// The access mask of an allowing or denying entry; 0 for other types.
    pub(crate) maske: u32,
    /// The SID of an allowing or denying entry; `None` for other types.
    pub(crate) sid: Option<Sid>,
    /// The whole entry as it stood, so that a changed list keeps every other entry byte for byte.
    pub(crate) roh: Vec<u8>,
}

/// An access list: its revision and its entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Liste {
    pub(crate) revision: u8,
    pub(crate) eintraege: Vec<Eintrag>,
}

/// What a security descriptor says about owner and access list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sicherheit {
    /// The owner; `None` when the descriptor names none.
    pub(crate) besitzer: Option<Sid>,
    /// The control word.
    pub(crate) steuerung: u16,
    /// The access list; `None` for a missing list and for the null list (which allows everyone everything).
    pub(crate) liste: Option<Liste>,
}

impl Sicherheit {
    /// Whether the list is protected (`SE_DACL_PROTECTED`).
    pub(crate) fn geschuetzt(&self) -> bool {
        self.steuerung & SE_DACL_PROTECTED != 0
    }
}

fn u16_bei(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn u32_bei(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(i)?,
        *b.get(i + 1)?,
        *b.get(i + 2)?,
        *b.get(i + 3)?,
    ]))
}

/// Reads a self-relative security descriptor. `Err(Fehler::Offen)` for every form that is not whole and consistent: another
/// revision, an absolute descriptor, an offset or a size past the end, an entry that does not fit, a SID that does not fit its
/// entry.
pub(crate) fn beschreibung_lesen(b: &[u8]) -> Result<Sicherheit, Fehler> {
    if b.len() < KOPF_SD || b[0] != 1 {
        return Err(Fehler::Offen);
    }
    let steuerung = u16_bei(b, 2).ok_or(Fehler::Offen)?;
    if steuerung & SE_SELF_RELATIVE == 0 {
        return Err(Fehler::Offen);
    }
    let versatz = |i: usize| {
        u32_bei(b, i)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or(Fehler::Offen)
    };
    let besitzer = match versatz(4)? {
        0 => None,
        v => Some(b.get(v..).and_then(Sid::am_anfang).ok_or(Fehler::Offen)?),
    };
    let dacl = versatz(16)?;
    let liste = if steuerung & SE_DACL_PRESENT == 0 || dacl == 0 {
        None
    } else {
        Some(liste_lesen(b.get(dacl..).ok_or(Fehler::Offen)?)?)
    };
    Ok(Sicherheit {
        besitzer,
        steuerung,
        liste,
    })
}

/// Reads an `ACL` at the start of `b`; what follows its size is not read.
pub(crate) fn liste_lesen(b: &[u8]) -> Result<Liste, Fehler> {
    let revision = *b.first().ok_or(Fehler::Offen)?;
    let groesse = usize::from(u16_bei(b, 2).ok_or(Fehler::Offen)?);
    let anzahl = u16_bei(b, 4).ok_or(Fehler::Offen)?;
    if (revision != ACL_REVISION && revision != ACL_REVISION_DS) || groesse < KOPF_ACL {
        return Err(Fehler::Offen);
    }
    let acl = b.get(..groesse).ok_or(Fehler::Offen)?;
    let mut eintraege = Vec::with_capacity(usize::from(anzahl));
    let mut pos = KOPF_ACL;
    for _ in 0..anzahl {
        let typ = *acl.get(pos).ok_or(Fehler::Offen)?;
        let flags = *acl.get(pos + 1).ok_or(Fehler::Offen)?;
        let laenge = usize::from(u16_bei(acl, pos + 2).ok_or(Fehler::Offen)?);
        if laenge < 4 {
            return Err(Fehler::Offen);
        }
        let roh = acl.get(pos..pos + laenge).ok_or(Fehler::Offen)?;
        let (maske, sid) = if typ == ERLAUBT || typ == VERBOTEN {
            let maske = u32_bei(roh, 4).ok_or(Fehler::Offen)?;
            let sid = roh.get(8..).and_then(Sid::am_anfang).ok_or(Fehler::Offen)?;
            (maske, Some(sid))
        } else {
            (0, None)
        };
        eintraege.push(Eintrag {
            typ,
            flags,
            maske,
            sid,
            roh: roh.to_vec(),
        });
        pos += laenge;
    }
    Ok(Liste {
        revision,
        eintraege,
    })
}

/// `FILE_ATTRIBUTE_DIRECTORY`.
pub(crate) const ATTR_ORDNER: u32 = 0x10;
/// `FILE_ATTRIBUTE_REPARSE_POINT`.
pub(crate) const ATTR_UMLENKUNG: u32 = 0x400;

/// The art of an open entry from its attributes (`FILE_ATTRIBUTE_TAG_INFO`) and whether it lies on a disk (`GetFileType` is
/// `FILE_TYPE_DISK`): a reparse point is [`Fehler::Umgelenkt`]; an entry that is no file or folder on a disk (a device such as
/// `NUL`, a pipe) and an entry of the other art are [`Fehler::Art`].
///
/// # Errors
/// As above.
pub(crate) fn art_pruefen(attribute: u32, auf_platte: bool, art: Art) -> Result<(), Fehler> {
    if attribute & ATTR_UMLENKUNG != 0 {
        return Err(Fehler::Umgelenkt);
    }
    let ordner = attribute & ATTR_ORDNER != 0;
    if !auf_platte || ordner != (art == Art::Ordner) {
        return Err(Fehler::Art);
    }
    Ok(())
}

/// The rights the own user needs on an entry of the art `art`: full access for a folder (0700), read and write for a file (0600).
fn noetig(art: Art) -> u32 {
    match art {
        Art::Datei => LESEN_SCHREIBEN,
        Art::Ordner => ALLES,
    }
}

/// The check "own list" of an open file or folder (the Windows form of "own, 0600/0700", contract 1 steps 2, 5a and 5d): the
/// owner is `eigen`; the list exists and is protected; no entry is inherited; every entry is an allowing or denying one; every
/// allowing entry names `eigen` or `SYSTEM`; and one allowing entry of `eigen` that counts for the entry itself holds the rights
/// of the mode. A denying entry only takes away and may name anyone.
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none), [`Fehler::Offen`] for every other breach.
pub(crate) fn eigen_pruefen(s: &Sicherheit, eigen: &Sid, art: Art) -> Result<(), Fehler> {
    if s.besitzer.as_ref() != Some(eigen) {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    if !s.geschuetzt() {
        return Err(Fehler::Offen);
    }
    let system = Sid::system();
    let jeder_gut = liste.eintraege.iter().all(|e| {
        e.flags & GEERBT == 0
            && match (e.typ, e.sid.as_ref()) {
                (VERBOTEN, Some(_)) => true,
                (ERLAUBT, Some(sid)) => sid == eigen || *sid == system,
                _ => false,
            }
    });
    let eigen_darf = liste.eintraege.iter().any(|e| {
        e.typ == ERLAUBT
            && e.flags & NUR_VERERBEN == 0
            && e.sid.as_ref() == Some(eigen)
            && e.maske & noetig(art) == noetig(art)
    });
    if jeder_gut && eigen_darf {
        Ok(())
    } else {
        Err(Fehler::Offen)
    }
}

/// The check of a folder of the own user before its tree is deleted ([`crate::besessen_loeschen`]): the owner is `eigen`; the list
/// exists and is protected; no entry is inherited; and one allowing entry of `eigen` that counts for the folder itself holds full
/// access. Unlike [`eigen_pruefen`], other allowing entries may stand, such as those of an app container and of its capability on
/// the session folder of a start and on its `konfig`: they decide nothing for the delete, which the own user makes with its own
/// entry.
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none), [`Fehler::Offen`] for every other breach.
pub(crate) fn besessen_pruefen(s: &Sicherheit, eigen: &Sid) -> Result<(), Fehler> {
    if s.besitzer.as_ref() != Some(eigen) {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    if !s.geschuetzt() {
        return Err(Fehler::Offen);
    }
    let ohne_erbe = liste.eintraege.iter().all(|e| e.flags & GEERBT == 0);
    let eigen_darf = liste.eintraege.iter().any(|e| {
        e.typ == ERLAUBT
            && e.flags & NUR_VERERBEN == 0
            && e.sid.as_ref() == Some(eigen)
            && e.maske & ALLES == ALLES
    });
    if ohne_erbe && eigen_darf {
        Ok(())
    } else {
        Err(Fehler::Offen)
    }
}

/// The check after an exclusive creation: [`eigen_pruefen`], and the list holds exactly the one entry this crate wrote.
pub(crate) fn genau_eigen(s: &Sicherheit, eigen: &Sid, art: Art) -> Result<(), Fehler> {
    eigen_pruefen(s, eigen, art).map_err(|_| Fehler::Zurueckgelesen)?;
    let erwartet = eintrag_bauen(eigen, ALLES, eigen_flags(art));
    match s.liste.as_ref().map(|l| l.eintraege.as_slice()) {
        Some([nur]) if nur.roh == erwartet => Ok(()),
        _ => Err(Fehler::Zurueckgelesen),
    }
}

/// The flags of the one entry of an own list: a folder hands it down to what is made inside, `(OI)(CI)`; a file has none.
fn eigen_flags(art: Art) -> u8 {
    match art {
        Art::Datei => 0,
        Art::Ordner => VERERBEN,
    }
}

/// An allowing entry for `sid` with `maske` and `flags`, in its bytes.
pub(crate) fn eintrag_bauen(sid: &Sid, maske: u32, flags: u8) -> Vec<u8> {
    let laenge = 8 + sid.bytes().len();
    let mut e = Vec::with_capacity(laenge);
    e.push(ERLAUBT);
    e.push(flags);
    e.extend_from_slice(&u16::try_from(laenge).unwrap_or(u16::MAX).to_le_bytes());
    e.extend_from_slice(&maske.to_le_bytes());
    e.extend_from_slice(sid.bytes());
    e
}

/// An `ACL` of revision `revision` with the entries `eintraege` (each already in its bytes). `None` when it would pass the size
/// an `ACL` can name (65 535 bytes) or the count it can name.
pub(crate) fn liste_bauen<'a>(
    revision: u8,
    eintraege: impl IntoIterator<Item = &'a [u8]>,
) -> Option<Vec<u8>> {
    let mut acl = vec![revision, 0, 0, 0, 0, 0, 0, 0];
    let mut anzahl = 0_u16;
    for e in eintraege {
        acl.extend_from_slice(e);
        anzahl = anzahl.checked_add(1)?;
    }
    let groesse = u16::try_from(acl.len()).ok()?;
    acl[2..4].copy_from_slice(&groesse.to_le_bytes());
    acl[4..6].copy_from_slice(&anzahl.to_le_bytes());
    Some(acl)
}

/// The self-relative descriptor of an exclusive creation: owner `eigen`, a protected list with one allowing entry of `eigen`
/// with full access (handed down for a folder), no group and no SACL (the system takes the primary group of the token).
pub(crate) fn eigene_beschreibung(eigen: &Sid, art: Art) -> Vec<u8> {
    let eintrag = eintrag_bauen(eigen, ALLES, eigen_flags(art));
    geschuetzte_beschreibung(eigen, &[eintrag])
}

/// A self-relative descriptor with the owner `eigen` and a protected list of the entries `eintraege` (each already in its
/// bytes), no group and no SACL. Entries past the size of an `ACL` give a descriptor without the body of its list, which the
/// system refuses (fail closed).
pub(crate) fn geschuetzte_beschreibung(eigen: &Sid, eintraege: &[Vec<u8>]) -> Vec<u8> {
    let acl = liste_bauen(ACL_REVISION, eintraege.iter().map(Vec::as_slice)).unwrap_or_default();
    let besitzer = KOPF_SD;
    let dacl = KOPF_SD + eigen.bytes().len();
    let steuerung = SE_SELF_RELATIVE | SE_DACL_PRESENT | SE_DACL_PROTECTED;
    let mut sd = Vec::with_capacity(dacl + acl.len());
    sd.push(1);
    sd.push(0);
    sd.extend_from_slice(&steuerung.to_le_bytes());
    for v in [besitzer, 0, 0, dacl] {
        sd.extend_from_slice(&u32::try_from(v).unwrap_or(0).to_le_bytes());
    }
    sd.extend_from_slice(eigen.bytes());
    sd.extend_from_slice(&acl);
    sd
}

/// `FILE_WRITE_DATA` (file) or `FILE_ADD_FILE` (folder).
const SCHREIBEN_DATEN: u32 = 0x0002;
/// `FILE_APPEND_DATA` (file) or `FILE_ADD_SUBDIRECTORY` (folder).
const ANHAENGEN_UNTERORDNER: u32 = 0x0004;
/// `FILE_WRITE_EA`.
const SCHREIBEN_EA: u32 = 0x0010;
/// `FILE_DELETE_CHILD`.
const LOESCHEN_KIND: u32 = 0x0040;
/// `FILE_WRITE_ATTRIBUTES`.
const SCHREIBEN_ATTRIBUTE: u32 = 0x0100;
/// `DELETE`.
const LOESCHEN: u32 = 0x0001_0000;
/// `WRITE_DAC`.
const LISTE_SCHREIBEN: u32 = 0x0004_0000;
/// `WRITE_OWNER`.
const BESITZER_SCHREIBEN: u32 = 0x0008_0000;
/// `ACCESS_SYSTEM_SECURITY`.
const SYSTEMSICHERHEIT: u32 = 0x0100_0000;
/// `MAXIMUM_ALLOWED`.
const HOECHSTES: u32 = 0x0200_0000;
/// `GENERIC_ALL`.
const GENERISCH_ALLES: u32 = 0x1000_0000;
/// `GENERIC_WRITE`.
const GENERISCH_SCHREIBEN: u32 = 0x4000_0000;

/// What the reader of an entry kept by the administrators must not hold (holder contract, section 2.2a: "das Dienstkonto hat kein
/// Recht zu schreiben, zu löschen oder die Liste zu ändern"). A folder may grant `FILE_ADD_SUBDIRECTORY`: the reader makes its own
/// folders inside (mask `0x1200ad` of section 2.2a); a file may not grant the same bit, which is `FILE_APPEND_DATA` there.
fn verboten_fuer_leser(art: Art) -> u32 {
    let gemeinsam = SCHREIBEN_DATEN
        | SCHREIBEN_EA
        | LOESCHEN_KIND
        | SCHREIBEN_ATTRIBUTE
        | LOESCHEN
        | LISTE_SCHREIBEN
        | BESITZER_SCHREIBEN
        | SYSTEMSICHERHEIT
        | HOECHSTES
        | GENERISCH_ALLES
        | GENERISCH_SCHREIBEN;
    match art {
        Art::Datei => gemeinsam | ANHAENGEN_UNTERORDNER,
        Art::Ordner => gemeinsam,
    }
}

/// What no account but the administrators and `SYSTEM` may hold on the parent of a managed folder: the rights to remove or
/// rename what lies inside, or to change list or owner (holder contract, section 2.2a, "Ebene darüber").
const ELTERN_VERBOTEN: u32 =
    LOESCHEN | LOESCHEN_KIND | LISTE_SCHREIBEN | BESITZER_SCHREIBEN | GENERISCH_ALLES | HOECHSTES;

/// Whether `sid` is the group of the administrators or `SYSTEM`.
fn verwaltung(sid: &Sid) -> bool {
    *sid == Sid::administratoren() || *sid == Sid::system()
}

/// The check "kept by the administrators" of an open file or folder (holder contract, section 2.2a, step 2 for `halter.json` and its
/// folder): the owner is the group of the administrators or `SYSTEM`; the list exists and is protected; no entry is inherited; every
/// entry is an allowing or denying one; every allowing entry names the administrators, `SYSTEM` or `leser`; and no entry of `leser`
/// holds a right of [`verboten_fuer_leser`], also not one that is only handed down. A denying entry only takes away and may name
/// anyone.
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none), [`Fehler::Offen`] for every other breach.
pub(crate) fn verwaltet_pruefen(s: &Sicherheit, leser: &Sid, art: Art) -> Result<(), Fehler> {
    verwaltet_pruefen_leser(s, std::slice::from_ref(leser), art)
}

/// The check of [`verwaltet_pruefen`] with a list of readers (holder contract, section 2.2a; `halter.json` read by the holder and by
/// the service part of mode 2): every allowing entry names the administrators, `SYSTEM` or one entry of `leser`, and no entry of any
/// reader holds a right of [`verboten_fuer_leser`]. A reader without any entry passes. An empty list and a list that names a reader
/// twice are refused.
///
/// # Errors
/// [`Fehler::Offen`] for an empty `leser` or a reader named twice; otherwise as [`verwaltet_pruefen`].
pub(crate) fn verwaltet_pruefen_leser(
    s: &Sicherheit,
    leser: &[Sid],
    art: Art,
) -> Result<(), Fehler> {
    if leser.is_empty()
        || leser
            .iter()
            .enumerate()
            .any(|(i, l)| leser[..i].contains(l))
    {
        return Err(Fehler::Offen);
    }
    if !s.besitzer.as_ref().is_some_and(verwaltung) {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    if !s.geschuetzt() {
        return Err(Fehler::Offen);
    }
    let verboten = verboten_fuer_leser(art);
    let jeder_gut = liste.eintraege.iter().all(|e| {
        e.flags & GEERBT == 0
            && match (e.typ, e.sid.as_ref()) {
                (VERBOTEN, Some(_)) => true,
                (ERLAUBT, Some(sid)) if leser.contains(sid) => e.maske & verboten == 0,
                (ERLAUBT, Some(sid)) => verwaltung(sid),
                _ => false,
            }
    });
    if jeder_gut {
        Ok(())
    } else {
        Err(Fehler::Offen)
    }
}

/// [`crate::verwaltet_oeffnen`] with a list of readers: the same open and the same checks, with the judgement of
/// [`verwaltet_pruefen_leser`] (every allowing entry names the administrators, `SYSTEM` or one entry of `leser`; no reader holds a
/// right of [`verboten_fuer_leser`]). `halter.json` and its folder are read so by the holder and by the service part of mode 2.
///
/// # Errors
/// As [`crate::verwaltet_oeffnen`]; [`Fehler::Offen`] also for an empty `leser` or a reader named twice.
pub fn verwaltet_oeffnen_leser(
    pfad: &std::path::Path,
    art: Art,
    leser: &[Sid],
) -> Result<std::fs::File, Fehler> {
    crate::pfad::form(pfad)?;
    crate::sys::verwaltet_oeffnen_leser(pfad, art, leser)
}

/// The check of the parent of a managed folder (holder contract, section 2.2a: `%ProgramData%\agent-workbench`): the owner is the
/// group of the administrators or `SYSTEM`; the list exists; and no allowing entry that counts for the folder itself gives an
/// account other than these two a right of [`ELTERN_VERBOTEN`]. An entry that is only handed down (`INHERIT_ONLY_ACE`) does not
/// count, nor does a denying one; an inherited entry counts like an own one. An entry of another type that counts for the folder is
/// refused (fail closed).
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none), [`Fehler::Offen`] for every other breach.
pub(crate) fn eltern_pruefen(s: &Sicherheit) -> Result<(), Fehler> {
    if !s.besitzer.as_ref().is_some_and(verwaltung) {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    let jeder_gut = liste.eintraege.iter().all(|e| {
        e.flags & NUR_VERERBEN != 0
            || match (e.typ, e.sid.as_ref()) {
                (VERBOTEN, Some(_)) => true,
                (ERLAUBT, Some(sid)) => verwaltung(sid) || e.maske & ELTERN_VERBOTEN == 0,
                _ => false,
            }
    });
    if jeder_gut {
        Ok(())
    } else {
        Err(Fehler::Offen)
    }
}

/// `SE_DACL_AUTO_INHERITED`: the list was made by the rules of automatic inheritance.
const SE_DACL_AUTO_INHERITED: u16 = 0x0400;

/// A self-relative descriptor with only the list `acl` (no owner, no group, no SACL), whose control word keeps the protection and
/// the automatic inheritance of `alt`: the form in which the list of a folder is written without handing anything down to what
/// lies inside (`SetKernelObjectSecurity` with `DACL_SECURITY_INFORMATION`).
pub(crate) fn listen_beschreibung(acl: &[u8], alt: u16) -> Vec<u8> {
    let steuerung =
        SE_SELF_RELATIVE | SE_DACL_PRESENT | (alt & (SE_DACL_PROTECTED | SE_DACL_AUTO_INHERITED));
    let mut sd = Vec::with_capacity(KOPF_SD + acl.len());
    sd.push(1);
    sd.push(0);
    sd.extend_from_slice(&steuerung.to_le_bytes());
    for v in [0, 0, 0, KOPF_SD] {
        sd.extend_from_slice(&u32::try_from(v).unwrap_or(0).to_le_bytes());
    }
    sd.extend_from_slice(acl);
    sd
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Whether the words of `teile` have no bit in common, each with each other (every bit stands in at most one of them). For two
    /// words `a | b` and `a ^ b` are equal exactly then.
    pub(crate) fn paarweise_disjunkt(teile: &[u32]) -> bool {
        let mut gesehen = 0_u32;
        for t in teile {
            if gesehen & t != 0 {
                return false;
            }
            gesehen |= t;
        }
        true
    }

    /// The proof that the mutants of the mutation gate that put `^` for `|` in a word built from flags are equivalent: the
    /// flags of each group have no bit in common, so `|` and `^` give the same word (mutants/winsys.liste names this test for
    /// the groups of `src/liste.rs`). A flag that later shares a bit with another of its group breaks this test.
    #[test]
    fn flaggen_ohne_gemeinsames_bit() {
        // the helper itself: disjoint words pass, a shared bit, a word twice and a word inside another do not
        assert!(paarweise_disjunkt(&[]));
        assert!(paarweise_disjunkt(&[1, 2, 4, 0x8000_0000]));
        assert!(!paarweise_disjunkt(&[1, 3]));
        assert!(!paarweise_disjunkt(&[2, 2]));
        assert!(!paarweise_disjunkt(&[4, 1, 5]));
        // `verboten_fuer_leser`: the rights of the reader, with `FILE_APPEND_DATA` for a file
        let gemeinsam = [
            SCHREIBEN_DATEN,
            SCHREIBEN_EA,
            LOESCHEN_KIND,
            SCHREIBEN_ATTRIBUTE,
            LOESCHEN,
            LISTE_SCHREIBEN,
            BESITZER_SCHREIBEN,
            SYSTEMSICHERHEIT,
            HOECHSTES,
            GENERISCH_ALLES,
            GENERISCH_SCHREIBEN,
        ];
        let mut datei = gemeinsam.to_vec();
        datei.push(ANHAENGEN_UNTERORDNER);
        assert!(paarweise_disjunkt(&gemeinsam));
        assert!(paarweise_disjunkt(&datei));
        assert_eq!(
            verboten_fuer_leser(Art::Ordner),
            gemeinsam.iter().fold(0, |a, b| a | b)
        );
        assert_eq!(
            verboten_fuer_leser(Art::Datei),
            datei.iter().fold(0, |a, b| a | b)
        );
        // `ELTERN_VERBOTEN`
        let eltern = [
            LOESCHEN,
            LOESCHEN_KIND,
            LISTE_SCHREIBEN,
            BESITZER_SCHREIBEN,
            GENERISCH_ALLES,
            HOECHSTES,
        ];
        assert!(paarweise_disjunkt(&eltern));
        assert_eq!(ELTERN_VERBOTEN, eltern.iter().fold(0, |a, b| a | b));
        // the control words of `geschuetzte_beschreibung` and `listen_beschreibung`; the third term of the latter, `alt` masked
        // to the last two, lies inside their bits
        let steuerung = [
            u32::from(SE_SELF_RELATIVE),
            u32::from(SE_DACL_PRESENT),
            u32::from(SE_DACL_PROTECTED),
            u32::from(SE_DACL_AUTO_INHERITED),
        ];
        assert!(paarweise_disjunkt(&steuerung));
    }

    /// A user SID of the tests.
    pub(crate) fn nutzer() -> Sid {
        Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form")
    }

    /// Another user.
    pub(crate) fn fremd() -> Sid {
        Sid::aus_text("S-1-5-21-1-2-3-1002").expect("form")
    }

    /// A self-relative descriptor with `besitzer`, the control word `steuerung` (`SE_SELF_RELATIVE` and `SE_DACL_PRESENT` are
    /// added when `acl` is given) and the list `acl`.
    pub(crate) fn sd(besitzer: Option<&Sid>, steuerung: u16, acl: Option<&[u8]>) -> Vec<u8> {
        let mut sd = vec![1, 0, 0, 0];
        let mut s = steuerung | SE_SELF_RELATIVE;
        if acl.is_some() {
            s |= SE_DACL_PRESENT;
        }
        sd[2..4].copy_from_slice(&s.to_le_bytes());
        sd.resize(KOPF_SD, 0);
        if let Some(b) = besitzer {
            let v = u32::try_from(sd.len()).expect("small");
            sd[4..8].copy_from_slice(&v.to_le_bytes());
            sd.extend_from_slice(b.bytes());
        }
        if let Some(a) = acl {
            let v = u32::try_from(sd.len()).expect("small");
            sd[16..20].copy_from_slice(&v.to_le_bytes());
            sd.extend_from_slice(a);
        }
        sd
    }

    /// An entry of any type with a mask and a SID.
    pub(crate) fn eintrag(typ: u8, flags: u8, maske: u32, sid: &Sid) -> Vec<u8> {
        let mut e = eintrag_bauen(sid, maske, flags);
        e[0] = typ;
        e
    }

    pub(crate) fn acl(eintraege: &[Vec<u8>]) -> Vec<u8> {
        liste_bauen(ACL_REVISION, eintraege.iter().map(Vec::as_slice)).expect("size")
    }

    fn pruefen(b: &[u8], art: Art) -> Result<(), Fehler> {
        eigen_pruefen(&beschreibung_lesen(b)?, &nutzer(), art)
    }

    /// The own list of a folder and of a file passes, also with `SYSTEM` and a denying entry of anyone.
    #[test]
    fn eigene_liste_besteht() {
        let n = nutzer();
        let ordner = acl(&[eintrag(ERLAUBT, VERERBEN, ALLES, &n)]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&ordner));
        assert_eq!(pruefen(&b, Art::Ordner), Ok(()));
        assert_eq!(pruefen(&b, Art::Datei), Ok(()));
        let datei = acl(&[eintrag(ERLAUBT, 0, LESEN_SCHREIBEN, &n)]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&datei));
        assert_eq!(pruefen(&b, Art::Datei), Ok(()));
        let mit = acl(&[
            eintrag(VERBOTEN, 0, ALLES, &Sid::aus_text("S-1-1-0").expect("form")),
            eintrag(ERLAUBT, 0, ALLES, &n),
            eintrag(ERLAUBT, VERERBEN, ALLES, &Sid::system()),
        ]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&mit));
        assert_eq!(pruefen(&b, Art::Ordner), Ok(()));
    }

    /// Counter probes of the check: another owner, no owner, no list, a null list, an unprotected list, an inherited entry,
    /// an entry for everyone, for another user, an unknown type, too few rights and rights that only an inherit-only entry
    /// holds; each is refused.
    #[test]
    fn gegenproben_der_eigenen_liste() {
        let n = nutzer();
        let gut = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        let fremder = sd(Some(&fremd()), SE_DACL_PROTECTED, Some(&gut));
        assert_eq!(pruefen(&fremder, Art::Ordner), Err(Fehler::Fremd));
        let ohne_besitzer = sd(None, SE_DACL_PROTECTED, Some(&gut));
        assert_eq!(pruefen(&ohne_besitzer, Art::Ordner), Err(Fehler::Fremd));
        let ohne_liste = sd(Some(&n), SE_DACL_PROTECTED, None);
        assert_eq!(pruefen(&ohne_liste, Art::Ordner), Err(Fehler::Offen));
        let mut null_liste = sd(Some(&n), SE_DACL_PROTECTED | SE_DACL_PRESENT, None);
        null_liste[16..20].copy_from_slice(&0_u32.to_le_bytes());
        assert_eq!(pruefen(&null_liste, Art::Ordner), Err(Fehler::Offen));
        let ungeschuetzt = sd(Some(&n), 0, Some(&gut));
        assert_eq!(pruefen(&ungeschuetzt, Art::Ordner), Err(Fehler::Offen));
        let welt = Sid::aus_text("S-1-1-0").expect("form");
        let faelle: [Vec<Vec<u8>>; 7] = [
            vec![eintrag(ERLAUBT, GEERBT, ALLES, &n)],
            vec![
                eintrag(ERLAUBT, 0, ALLES, &n),
                eintrag(VERBOTEN, GEERBT, ALLES, &welt),
            ],
            vec![
                eintrag(ERLAUBT, 0, ALLES, &n),
                eintrag(ERLAUBT, 0, 0x0012_0089, &welt),
            ],
            vec![
                eintrag(ERLAUBT, 0, ALLES, &n),
                eintrag(ERLAUBT, 0, ALLES, &fremd()),
            ],
            vec![eintrag(ERLAUBT, 0, ALLES, &n), eintrag(0x11, 0, 0, &n)],
            vec![eintrag(ERLAUBT, 0, LESEN_SCHREIBEN, &n)],
            vec![eintrag(ERLAUBT, VERERBEN | NUR_VERERBEN, ALLES, &n)],
        ];
        for (i, f) in faelle.iter().enumerate() {
            let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&acl(f)));
            assert_eq!(pruefen(&b, Art::Ordner), Err(Fehler::Offen), "case {i}");
        }
        let leer = sd(Some(&n), SE_DACL_PROTECTED, Some(&acl(&[])));
        assert_eq!(pruefen(&leer, Art::Datei), Err(Fehler::Offen));
        let nur_lesen = acl(&[eintrag(ERLAUBT, 0, 0x0012_0089, &n)]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&nur_lesen));
        assert_eq!(pruefen(&b, Art::Datei), Err(Fehler::Offen));
        let nur_system = acl(&[eintrag(ERLAUBT, 0, ALLES, &Sid::system())]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&nur_system));
        assert_eq!(pruefen(&b, Art::Datei), Err(Fehler::Offen));
        let verboten_eigen = acl(&[eintrag(VERBOTEN, 0, ALLES, &n)]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&verboten_eigen));
        assert_eq!(pruefen(&b, Art::Datei), Err(Fehler::Offen));
    }

    /// The art of an open entry: a reparse point first, then an entry off a disk, then the other art.
    #[test]
    fn art_der_eintraege() {
        assert_eq!(art_pruefen(0x20, true, Art::Datei), Ok(()));
        assert_eq!(art_pruefen(0x80, true, Art::Datei), Ok(()));
        assert_eq!(art_pruefen(ATTR_ORDNER, true, Art::Ordner), Ok(()));
        assert_eq!(art_pruefen(ATTR_ORDNER | 0x20, true, Art::Ordner), Ok(()));
        assert_eq!(art_pruefen(ATTR_ORDNER, true, Art::Datei), Err(Fehler::Art));
        assert_eq!(art_pruefen(0x20, true, Art::Ordner), Err(Fehler::Art));
        assert_eq!(art_pruefen(0x20, false, Art::Datei), Err(Fehler::Art));
        assert_eq!(
            art_pruefen(ATTR_ORDNER, false, Art::Ordner),
            Err(Fehler::Art)
        );
        assert_eq!(
            art_pruefen(ATTR_UMLENKUNG, true, Art::Datei),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            art_pruefen(ATTR_UMLENKUNG | ATTR_ORDNER, true, Art::Ordner),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            art_pruefen(ATTR_UMLENKUNG, false, Art::Ordner),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            art_pruefen(0x400 | 0x20, true, Art::Datei),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(ATTR_ORDNER, 0x10);
        assert_eq!(ATTR_UMLENKUNG, 0x400);
    }

    /// Read and write of a file is the whole of both generic masks, not only their file bits.
    #[test]
    fn lesen_und_schreiben_ganz() {
        assert_eq!(LESEN_SCHREIBEN, 0x0012_0089 | 0x0012_0116);
        let n = nutzer();
        let teil = acl(&[eintrag(ERLAUBT, 0, 0x0000_019F, &n)]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&teil));
        assert_eq!(pruefen(&b, Art::Datei), Err(Fehler::Offen));
    }

    /// A descriptor of exactly its head reads; one without the bit "list present" or with the null list has no list.
    #[test]
    fn kopf_und_fehlende_liste() {
        let nur_kopf = sd(None, 0, None);
        assert_eq!(nur_kopf.len(), 20);
        let s = beschreibung_lesen(&nur_kopf).expect("head alone");
        assert_eq!((s.besitzer, s.liste), (None, None));
        assert_eq!(beschreibung_lesen(&[]), Err(Fehler::Offen));
        assert_eq!(beschreibung_lesen(&[1]), Err(Fehler::Offen));
        let n = nutzer();
        let gut = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        let mut ohne_bit = sd(Some(&n), SE_DACL_PROTECTED, Some(&gut));
        let s = u16::from_le_bytes([ohne_bit[2], ohne_bit[3]]) & !SE_DACL_PRESENT;
        ohne_bit[2..4].copy_from_slice(&s.to_le_bytes());
        assert_eq!(beschreibung_lesen(&ohne_bit).map(|s| s.liste), Ok(None));
        let mut null_liste = sd(Some(&n), SE_DACL_PROTECTED | SE_DACL_PRESENT, None);
        null_liste[16..20].copy_from_slice(&0_u32.to_le_bytes());
        assert_eq!(beschreibung_lesen(&null_liste).map(|s| s.liste), Ok(None));
    }

    /// Broken forms of descriptor and list are refused, never read in part.
    #[test]
    fn kaputte_formen_werden_abgelehnt() {
        let n = nutzer();
        let gut = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        let b = sd(Some(&n), SE_DACL_PROTECTED, Some(&gut));
        assert!(beschreibung_lesen(&b).is_ok());
        assert_eq!(beschreibung_lesen(&b[..19]), Err(Fehler::Offen));
        let mut revision = b.clone();
        revision[0] = 2;
        assert_eq!(beschreibung_lesen(&revision), Err(Fehler::Offen));
        let mut absolut = b.clone();
        absolut[3] &= 0x7F;
        assert_eq!(beschreibung_lesen(&absolut), Err(Fehler::Offen));
        let mut besitzer_weit = b.clone();
        besitzer_weit[4..8].copy_from_slice(&9999_u32.to_le_bytes());
        assert_eq!(beschreibung_lesen(&besitzer_weit), Err(Fehler::Offen));
        let mut liste_weit = b.clone();
        liste_weit[16..20].copy_from_slice(&9999_u32.to_le_bytes());
        assert_eq!(beschreibung_lesen(&liste_weit), Err(Fehler::Offen));
        assert_eq!(beschreibung_lesen(&b[..b.len() - 1]), Err(Fehler::Offen));
        let mut acl_revision = gut.clone();
        acl_revision[0] = 3;
        assert_eq!(liste_lesen(&acl_revision), Err(Fehler::Offen));
        let mut ds = gut.clone();
        ds[0] = 4;
        assert_eq!(liste_lesen(&ds).map(|l| l.revision), Ok(4));
        let mut klein = gut.clone();
        klein[2..4].copy_from_slice(&7_u16.to_le_bytes());
        assert_eq!(liste_lesen(&klein), Err(Fehler::Offen));
        let mut mehr = gut.clone();
        mehr[4..6].copy_from_slice(&2_u16.to_le_bytes());
        assert_eq!(liste_lesen(&mehr), Err(Fehler::Offen));
        let mut kurz = gut.clone();
        kurz[10..12].copy_from_slice(&3_u16.to_le_bytes());
        assert_eq!(liste_lesen(&kurz), Err(Fehler::Offen));
        let mut sid_zu_lang = gut.clone();
        sid_zu_lang[10..12].copy_from_slice(&12_u16.to_le_bytes());
        assert_eq!(liste_lesen(&sid_zu_lang), Err(Fehler::Offen));
        let mut nachher = gut.clone();
        nachher.extend_from_slice(&[0xEE; 8]);
        assert_eq!(
            liste_lesen(&nachher).map(|l| l.eintraege.len()),
            Ok(1),
            "bytes after the size are not read"
        );
        assert_eq!(liste_lesen(&[]), Err(Fehler::Offen));
        assert_eq!(liste_lesen(&gut[..3]), Err(Fehler::Offen));
        assert_eq!(liste_lesen(&gut[..5]), Err(Fehler::Offen));
        let unbekannt = acl(&[vec![0x11, 0, 4, 0]]);
        let l = liste_lesen(&unbekannt).expect("other type is read");
        assert_eq!(l.eintraege[0].sid, None);
        assert_eq!(l.eintraege[0].maske, 0);
        assert_eq!(l.eintraege[0].roh, [0x11, 0, 4, 0]);
    }

    /// The descriptor of a creation is read back as exactly the own list, for a folder with `(OI)(CI)`.
    #[test]
    fn eigene_beschreibung_ist_genau_eigen() {
        let n = nutzer();
        for art in [Art::Datei, Art::Ordner] {
            let b = eigene_beschreibung(&n, art);
            let s = beschreibung_lesen(&b).expect("form");
            assert_eq!(s.besitzer.as_ref(), Some(&n));
            assert!(s.geschuetzt());
            assert_eq!(genau_eigen(&s, &n, art), Ok(()));
            let l = s.liste.expect("list");
            assert_eq!(l.revision, ACL_REVISION);
            assert_eq!(l.eintraege.len(), 1);
            assert_eq!(l.eintraege[0].maske, ALLES);
            assert_eq!(l.eintraege[0].flags, eigen_flags(art));
        }
        assert_eq!(eigen_flags(Art::Ordner), 0x03);
        assert_eq!(eigen_flags(Art::Datei), 0);
        let b = eigene_beschreibung(&n, Art::Ordner);
        assert_eq!(&b[..4], [1, 0, 0x04, 0x90]);
        assert_eq!(u32_bei(&b, 4), Some(20));
        assert_eq!(u32_bei(&b, 8), Some(0));
        assert_eq!(u32_bei(&b, 12), Some(0));
        assert_eq!(n.bytes().len(), 28);
        assert_eq!(u32_bei(&b, 16), Some(20 + 28));
        assert_eq!(b.len(), 20 + 28 + 8 + 8 + 28);
    }

    /// The check before the delete of a tree of the own user: the own entry with full access on a protected list of the own user
    /// passes, also beside the entries of an app container and of anyone else; another owner, no list, an open list, an inherited
    /// entry, an own entry that is only handed down, one without full access or a denying one fail.
    #[test]
    fn besessen_pruefen_faelle() {
        let n = nutzer();
        let ac = Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form");
        let pruefe = |besitzer: Option<&Sid>, steuerung: u16, eintraege: Option<&[Vec<u8>]>| {
            let a = eintraege.map(acl);
            besessen_pruefen(
                &beschreibung_lesen(&sd(besitzer, steuerung, a.as_deref())).expect("form"),
                &n,
            )
        };
        let gut = [
            eintrag(ERLAUBT, VERERBEN, ALLES, &n),
            eintrag(ERLAUBT, 0, 0x0012_00ad, &ac),
            eintrag(ERLAUBT, 0x09, 0x0012_0089, &ac),
            eintrag(ERLAUBT, 0, 0x0010_0080, &fremd()),
        ];
        assert_eq!(pruefe(Some(&n), SE_DACL_PROTECTED, Some(&gut[..])), Ok(()));
        assert_eq!(
            pruefe(
                Some(&n),
                SE_DACL_PROTECTED,
                Some(&[eintrag(ERLAUBT, 0, ALLES, &n)][..])
            ),
            Ok(())
        );
        assert_eq!(
            pruefe(Some(&fremd()), SE_DACL_PROTECTED, Some(&gut[..])),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            pruefe(None, SE_DACL_PROTECTED, Some(&gut[..])),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            pruefe(Some(&n), SE_DACL_PROTECTED, None),
            Err(Fehler::Offen)
        );
        assert_eq!(pruefe(Some(&n), 0, Some(&gut[..])), Err(Fehler::Offen));
        for schlecht in [
            vec![
                eintrag(ERLAUBT, VERERBEN, ALLES, &n),
                eintrag(ERLAUBT, GEERBT, 0x0012_00a9, &ac),
            ],
            vec![eintrag(ERLAUBT, VERERBEN | GEERBT, ALLES, &n)],
            vec![eintrag(ERLAUBT, VERERBEN | NUR_VERERBEN, ALLES, &n)],
            vec![eintrag(ERLAUBT, VERERBEN, ALLES & !0x0001_0000, &n)],
            vec![eintrag(VERBOTEN, 0, ALLES, &n)],
            vec![eintrag(ERLAUBT, VERERBEN, ALLES, &fremd())],
        ] {
            assert_eq!(
                pruefe(Some(&n), SE_DACL_PROTECTED, Some(&schlecht[..])),
                Err(Fehler::Offen),
                "{schlecht:?}"
            );
        }
    }

    /// After a creation a second entry, the other flags, another mask or a failed check give `Zurueckgelesen`.
    #[test]
    fn genau_eigen_gegenproben() {
        let n = nutzer();
        let zwei = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &n),
            eintrag(ERLAUBT, 0, ALLES, &Sid::system()),
        ]);
        let s = beschreibung_lesen(&sd(Some(&n), SE_DACL_PROTECTED, Some(&zwei))).expect("form");
        assert_eq!(eigen_pruefen(&s, &n, Art::Datei), Ok(()));
        assert_eq!(genau_eigen(&s, &n, Art::Datei), Err(Fehler::Zurueckgelesen));
        let flags = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        let s = beschreibung_lesen(&sd(Some(&n), SE_DACL_PROTECTED, Some(&flags))).expect("form");
        assert_eq!(genau_eigen(&s, &n, Art::Datei), Ok(()));
        assert_eq!(
            genau_eigen(&s, &n, Art::Ordner),
            Err(Fehler::Zurueckgelesen)
        );
        let maske = acl(&[eintrag(ERLAUBT, 0, ALLES | 0x0100_0000, &n)]);
        let s = beschreibung_lesen(&sd(Some(&n), SE_DACL_PROTECTED, Some(&maske))).expect("form");
        assert_eq!(genau_eigen(&s, &n, Art::Datei), Err(Fehler::Zurueckgelesen));
        let s =
            beschreibung_lesen(&sd(Some(&fremd()), SE_DACL_PROTECTED, Some(&flags))).expect("form");
        assert_eq!(genau_eigen(&s, &n, Art::Datei), Err(Fehler::Zurueckgelesen));
    }

    /// The descriptor with only a list keeps protection and automatic inheritance of the old control word and nothing else.
    #[test]
    fn beschreibung_nur_mit_liste() {
        let n = nutzer();
        let a = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        let alt = SE_DACL_PROTECTED | SE_DACL_AUTO_INHERITED | 0x0001 | 0x0008 | 0x0100;
        let b = listen_beschreibung(&a, alt);
        let s = beschreibung_lesen(&b).expect("form");
        assert_eq!(s.besitzer, None);
        assert_eq!(s.steuerung, 0x8000 | 0x0004 | 0x1000 | 0x0400);
        assert_eq!(s.liste, Some(liste_lesen(&a).expect("form")));
        assert_eq!(u32_bei(&b, 16), Some(20));
        assert_eq!(b.len(), 20 + a.len());
        let ohne = beschreibung_lesen(&listen_beschreibung(&a, 0)).expect("form");
        assert_eq!(ohne.steuerung, 0x8000 | 0x0004);
        assert!(!ohne.geschuetzt());
        let nur_schutz =
            beschreibung_lesen(&listen_beschreibung(&a, SE_DACL_PROTECTED)).expect("form");
        assert_eq!(nur_schutz.steuerung, 0x8000 | 0x0004 | 0x1000);
    }

    /// The SID of a service account of the tests (`NT SERVICE\wb-halter`).
    fn dienst() -> Sid {
        Sid::aus_text("S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801")
            .expect("form")
    }

    fn verwaltet(
        besitzer: &Sid,
        steuerung: u16,
        eintraege: &[Vec<u8>],
        art: Art,
    ) -> Result<(), Fehler> {
        let b = sd(Some(besitzer), steuerung, Some(&acl(eintraege)));
        verwaltet_pruefen(&beschreibung_lesen(&b)?, &dienst(), art)
    }

    /// The two descriptors of section 2.2a of the holder contract pass: the folder
    /// `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<halter>)` and the file `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)`;
    /// so do the owner `SYSTEM`, a denying entry of anyone and a reader without any entry.
    #[test]
    fn verwaltete_beschreibungen_bestehen() {
        let (ba, sy, d) = (Sid::administratoren(), Sid::system(), dienst());
        assert_eq!(ba.text(), "S-1-5-32-544");
        let ordner = [
            eintrag(ERLAUBT, 0, ALLES, &ba),
            eintrag(ERLAUBT, 0, ALLES, &sy),
            eintrag(ERLAUBT, 0, 0x0012_00AD, &d),
        ];
        assert_eq!(
            verwaltet(&ba, SE_DACL_PROTECTED, &ordner, Art::Ordner),
            Ok(())
        );
        let datei = [
            eintrag(ERLAUBT, 0, ALLES, &ba),
            eintrag(ERLAUBT, 0, ALLES, &sy),
            eintrag(ERLAUBT, 0, 0x0012_0089, &d),
        ];
        assert_eq!(
            verwaltet(&ba, SE_DACL_PROTECTED, &datei, Art::Datei),
            Ok(())
        );
        assert_eq!(
            verwaltet(&sy, SE_DACL_PROTECTED, &datei, Art::Datei),
            Ok(())
        );
        let welt = Sid::aus_text("S-1-1-0").expect("form");
        let mit_verbot = [
            eintrag(VERBOTEN, 0, ALLES, &welt),
            eintrag(ERLAUBT, 0, ALLES, &ba),
        ];
        assert_eq!(
            verwaltet(&ba, SE_DACL_PROTECTED, &mit_verbot, Art::Datei),
            Ok(())
        );
        assert_eq!(
            verwaltet(&ba, SE_DACL_PROTECTED, &mit_verbot, Art::Ordner),
            Ok(())
        );
    }

    /// A second service account of the tests (`NT SERVICE\wb-modellweg` in the role of the second reader).
    fn zweiter() -> Sid {
        Sid::aus_text("S-1-5-80-1-2-3-4-5").expect("form")
    }

    fn verwaltet_leser(eintraege: &[Vec<u8>], leser: &[Sid], art: Art) -> Result<(), Fehler> {
        let b = sd(
            Some(&Sid::administratoren()),
            SE_DACL_PROTECTED,
            Some(&acl(eintraege)),
        );
        verwaltet_pruefen_leser(&beschreibung_lesen(&b)?, leser, art)
    }

    /// The list of readers: two named readers with the masks of section 2.2a pass for the file and the folder, and so does a
    /// named reader without an entry; a third reader that the list does not name, a right of [`verboten_fuer_leser`] at the
    /// second reader and an empty list end with `Offen`. A list of one reader judges as [`verwaltet_pruefen`].
    #[test]
    fn verwaltet_mit_zwei_lesern() {
        let (ba, sy, d, z) = (Sid::administratoren(), Sid::system(), dienst(), zweiter());
        let beide = [d.clone(), z.clone()];
        for (art, maske) in [(Art::Datei, 0x0012_0089), (Art::Ordner, 0x0012_00AD)] {
            let gut = [
                eintrag(ERLAUBT, 0, ALLES, &ba),
                eintrag(ERLAUBT, 0, ALLES, &sy),
                eintrag(ERLAUBT, 0, maske, &d),
                eintrag(ERLAUBT, 0, 0x0012_0089, &z),
            ];
            assert_eq!(verwaltet_leser(&gut, &beide, art), Ok(()), "{art:?}");
            assert_eq!(verwaltet_leser(&gut[..3], &beide, art), Ok(()), "{art:?}");
            assert_eq!(
                verwaltet_leser(&gut, std::slice::from_ref(&d), art),
                Err(Fehler::Offen),
                "{art:?}"
            );
            assert_eq!(
                verwaltet_leser(&gut[..3], std::slice::from_ref(&d), art),
                verwaltet(&ba, SE_DACL_PROTECTED, &gut[..3], art),
                "{art:?}"
            );
            let dritter = [
                gut[0].clone(),
                gut[2].clone(),
                eintrag(ERLAUBT, 0, 0x0012_0089, &nutzer()),
            ];
            assert_eq!(
                verwaltet_leser(&dritter, &beide, art),
                Err(Fehler::Offen),
                "{art:?}"
            );
            let schreibt = [
                gut[0].clone(),
                gut[2].clone(),
                eintrag(ERLAUBT, 0, 0x0012_0089 | 0x0002, &z),
            ];
            assert_eq!(
                verwaltet_leser(&schreibt, &beide, art),
                Err(Fehler::Offen),
                "{art:?}"
            );
            assert_eq!(
                verwaltet_leser(&gut[..2], &[], art),
                Err(Fehler::Offen),
                "{art:?}"
            );
        }
    }

    /// A list that names a reader twice is refused, also when the entries would pass and also when the twice named reader is not
    /// the first one.
    #[test]
    fn verwaltet_leser_doppelt() {
        let (ba, d, z) = (Sid::administratoren(), dienst(), zweiter());
        let gut = [
            eintrag(ERLAUBT, 0, ALLES, &ba),
            eintrag(ERLAUBT, 0, 0x0012_0089, &d),
            eintrag(ERLAUBT, 0, 0x0012_0089, &z),
        ];
        assert_eq!(
            verwaltet_leser(&gut, &[d.clone(), z.clone()], Art::Datei),
            Ok(())
        );
        for leser in [
            vec![d.clone(), d.clone()],
            vec![d.clone(), z.clone(), d.clone()],
            vec![d.clone(), z.clone(), z.clone()],
        ] {
            assert_eq!(
                verwaltet_leser(&gut, &leser, Art::Datei),
                Err(Fehler::Offen),
                "{leser:?}"
            );
        }
    }

    /// The open with a list checks the form of the path on every system; outside Windows it refuses with `Fehler::System`.
    #[test]
    fn verwaltet_oeffnen_leser_form_und_system() {
        let leser = [dienst(), zweiter()];
        for art in [Art::Datei, Art::Ordner] {
            assert_eq!(
                verwaltet_oeffnen_leser(std::path::Path::new(r"\\server\share\x"), art, &leser)
                    .err(),
                Some(Fehler::Form)
            );
            #[cfg(not(windows))]
            assert_eq!(
                verwaltet_oeffnen_leser(
                    std::path::Path::new(r"C:\ProgramData\agent-workbench\halter\halter.json"),
                    art,
                    &leser
                )
                .err(),
                Some(Fehler::System)
            );
        }
    }

    /// Counter probes of the managed check: another owner (the service, a person, none), an unprotected list, no list, an inherited
    /// entry, an allowing entry of a person or of everyone, an unknown entry, and each right the reader must not hold; the folder
    /// mask may not be the mask of a file.
    #[test]
    fn verwaltet_gegenproben() {
        let (ba, sy, d) = (Sid::administratoren(), Sid::system(), dienst());
        let gut = [
            eintrag(ERLAUBT, 0, ALLES, &ba),
            eintrag(ERLAUBT, 0, 0x0012_0089, &d),
        ];
        for besitzer in [d.clone(), nutzer()] {
            assert_eq!(
                verwaltet(&besitzer, SE_DACL_PROTECTED, &gut, Art::Datei),
                Err(Fehler::Fremd)
            );
        }
        let ohne_besitzer = sd(None, SE_DACL_PROTECTED, Some(&acl(&gut)));
        assert_eq!(
            verwaltet_pruefen(
                &beschreibung_lesen(&ohne_besitzer).expect("form"),
                &d,
                Art::Datei
            ),
            Err(Fehler::Fremd)
        );
        assert_eq!(verwaltet(&ba, 0, &gut, Art::Datei), Err(Fehler::Offen));
        let ohne_liste = sd(Some(&ba), SE_DACL_PROTECTED, None);
        assert_eq!(
            verwaltet_pruefen(
                &beschreibung_lesen(&ohne_liste).expect("form"),
                &d,
                Art::Datei
            ),
            Err(Fehler::Offen)
        );
        let welt = Sid::aus_text("S-1-1-0").expect("form");
        let falsch: [Vec<u8>; 5] = [
            eintrag(ERLAUBT, GEERBT, ALLES, &sy),
            eintrag(ERLAUBT, 0, 0x0012_0089, &nutzer()),
            eintrag(ERLAUBT, 0, 0x0012_0089, &welt),
            eintrag(0x11, 0, 0, &ba),
            eintrag(VERBOTEN, GEERBT, ALLES, &welt),
        ];
        for (i, e) in falsch.iter().enumerate() {
            let liste = [eintrag(ERLAUBT, 0, ALLES, &ba), e.clone()];
            assert_eq!(
                verwaltet(&ba, SE_DACL_PROTECTED, &liste, Art::Datei),
                Err(Fehler::Offen),
                "case {i}"
            );
        }
        for bit in [
            0x0002_u32,
            0x0010,
            0x0040,
            0x0100,
            0x0001_0000,
            0x0004_0000,
            0x0008_0000,
            0x0100_0000,
            0x0200_0000,
            0x1000_0000,
            0x4000_0000,
        ] {
            for art in [Art::Datei, Art::Ordner] {
                let liste = [
                    eintrag(ERLAUBT, 0, ALLES, &ba),
                    eintrag(ERLAUBT, 0, 0x0012_0089 | bit, &d),
                ];
                assert_eq!(
                    verwaltet(&ba, SE_DACL_PROTECTED, &liste, art),
                    Err(Fehler::Offen),
                    "{bit:#x} {art:?}"
                );
                let vererbt = [
                    eintrag(ERLAUBT, 0, ALLES, &ba),
                    eintrag(ERLAUBT, VERERBEN | NUR_VERERBEN, bit, &d),
                ];
                assert_eq!(
                    verwaltet(&ba, SE_DACL_PROTECTED, &vererbt, art),
                    Err(Fehler::Offen),
                    "{bit:#x} {art:?}"
                );
            }
        }
        let ordnermaske = [
            eintrag(ERLAUBT, 0, ALLES, &ba),
            eintrag(ERLAUBT, 0, 0x0012_00AD, &d),
        ];
        assert_eq!(
            verwaltet(&ba, SE_DACL_PROTECTED, &ordnermaske, Art::Datei),
            Err(Fehler::Offen)
        );
        assert_eq!(
            verwaltet(&ba, SE_DACL_PROTECTED, &ordnermaske, Art::Ordner),
            Ok(())
        );
    }

    fn eltern(besitzer: &Sid, eintraege: &[Vec<u8>]) -> Result<(), Fehler> {
        let b = sd(Some(besitzer), 0, Some(&acl(eintraege)));
        eltern_pruefen(&beschreibung_lesen(&b)?)
    }

    /// The parent: the list a folder made by the installer below `%ProgramData%` inherits passes (users may read and add, the creator
    /// owner holds all only for what is handed down); every right to remove, rename or change list or owner for anyone else fails, as
    /// does another owner and a missing list.
    #[test]
    fn eltern_regel() {
        let (ba, sy) = (Sid::administratoren(), Sid::system());
        let nutzer_gruppe = Sid::aus_text("S-1-5-32-545").expect("form");
        let ersteller = Sid::aus_text("S-1-3-0").expect("form");
        let erbe = [
            eintrag(ERLAUBT, GEERBT, ALLES, &sy),
            eintrag(ERLAUBT, GEERBT, ALLES, &ba),
            eintrag(
                ERLAUBT,
                GEERBT | VERERBEN | NUR_VERERBEN,
                GENERISCH_ALLES,
                &ersteller,
            ),
            eintrag(ERLAUBT, GEERBT | VERERBEN, 0x0012_00A9, &nutzer_gruppe),
            eintrag(ERLAUBT, GEERBT | 0x02, 0x0010_0116, &nutzer_gruppe),
            eintrag(VERBOTEN, 0, ALLES, &nutzer()),
        ];
        assert_eq!(eltern(&ba, &erbe), Ok(()));
        assert_eq!(eltern(&sy, &erbe), Ok(()));
        assert_eq!(eltern(&nutzer(), &erbe), Err(Fehler::Fremd));
        for bit in [
            LOESCHEN,
            LOESCHEN_KIND,
            LISTE_SCHREIBEN,
            BESITZER_SCHREIBEN,
            GENERISCH_ALLES,
            HOECHSTES,
        ] {
            for flags in [0, GEERBT] {
                let mit = [
                    eintrag(ERLAUBT, 0, ALLES, &ba),
                    eintrag(ERLAUBT, flags, bit, &nutzer()),
                ];
                assert_eq!(eltern(&ba, &mit), Err(Fehler::Offen), "{bit:#x}");
            }
        }
        let unbekannt = [
            eintrag(ERLAUBT, 0, ALLES, &ba),
            eintrag(0x11, 0, 0, &nutzer()),
        ];
        assert_eq!(eltern(&ba, &unbekannt), Err(Fehler::Offen));
        let ohne_liste = sd(Some(&ba), 0, None);
        assert_eq!(
            eltern_pruefen(&beschreibung_lesen(&ohne_liste).expect("form")),
            Err(Fehler::Offen)
        );
    }

    /// A list of more than 65 535 bytes cannot be built.
    #[test]
    fn zu_grosse_liste_wird_nicht_gebaut() {
        let e = eintrag_bauen(&nutzer(), ALLES, 0);
        let viele: Vec<&[u8]> = std::iter::repeat_n(e.as_slice(), 65_535 / e.len()).collect();
        assert!(liste_bauen(ACL_REVISION, viele.iter().copied()).is_some());
        let zu_viele: Vec<&[u8]> =
            std::iter::repeat_n(e.as_slice(), 65_535 / e.len() + 1).collect();
        assert_eq!(liste_bauen(ACL_REVISION, zu_viele.iter().copied()), None);
        let klein = [0_u8; 4];
        let sehr_viele = std::iter::repeat_n(&klein[..], 65_536);
        assert_eq!(liste_bauen(ACL_REVISION, sehr_viele), None);
    }
}

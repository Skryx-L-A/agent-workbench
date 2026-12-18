//! Grants per app container SID (contract windows-einschluss, "Freigaben"), without the system: which entry each folder gets, and
//! the new list with that entry put in or taken out. The module `sys::windows` reads the list, writes the new one and reads it
//! back.

use crate::Fehler;
use crate::liste::{self, ERLAUBT, GEERBT, Liste, VERBOTEN, VERERBEN};
use crate::pfad::windows_pfad;
use crate::sid::Sid;

pub(crate) mod ohne_eintrag;

/// "Modify" of `icacls` (`M`): read, write, execute and `DELETE`.
pub(crate) const AENDERN: u32 = 0x0013_01BF;
/// "Read and execute" of `icacls` (`RX`).
pub(crate) const LESEN_AUSFUEHREN: u32 = 0x0012_00A9;
/// `(RA,S)` of `icacls`: `FILE_READ_ATTRIBUTES` (`0x0000_0080`) and `SYNCHRONIZE` (`0x0010_0000`). It shows the attributes of a
/// folder and lets a path pass through it, but never the names in it.
pub(crate) const ATTRIBUTE_DURCHGANG: u32 = 0x0010_0080;

/// The entry of one grant: rights and inheritance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Freigabe {
    pub(crate) maske: u32,
    pub(crate) flags: u8,
}

/// The work folder: Modify, handed down to files and folders, `(OI)(CI)`.
pub(crate) const ARBEIT: Freigabe = Freigabe {
    maske: AENDERN,
    flags: VERERBEN,
};
/// A program folder: RX, handed down. Step 6d never writes it; it checks that the app container gets these rights on the folder
/// and on what the folder hands down ([`Wer::Geprueft`]). Stand bis 11.12.2026: 6d set this entry per app container SID.
pub(crate) const PROGRAMM: Freigabe = Freigabe {
    maske: LESEN_AUSFUEHREN,
    flags: VERERBEN,
};
/// A reading folder ([`plan`]): RX for the app container SID, handed down, `(OI)(CI)`. A folder of the person in its own profile
/// (the folder `konfig` of a session of `pi` or `opencode`), not of the installation, so "Lauf starten" writes this entry, only
/// where it is missing, and removing takes it out again: the same entry the program folders got before step 6d checked them
/// (decision of the orchestrator, 11.12.2026).
pub(crate) const LESEN: Freigabe = Freigabe {
    maske: LESEN_AUSFUEHREN,
    flags: VERERBEN,
};
/// A parent of the work folder: `(RA,S)` on the folder itself, not handed down, never RX (contract windows-einschluss,
/// addendum "Vorprobe V1", point 2: "Jeder dieser Ordner bekommt genau einen Eintrag `(RA,S)` ohne Vererbung, also
/// `FILE_READ_ATTRIBUTES` und `SYNCHRONIZE`, nie RX"). With RX the app container would list the names in every parent.
/// Entscheid des Orchestrators, 04.12.2026: the mask is `FILE_READ_ATTRIBUTES | SYNCHRONIZE` without inheritance.
pub(crate) const ELTERN: Freigabe = Freigabe {
    maske: ATTRIBUTE_DURCHGANG,
    flags: 0,
};
/// The entry a parent got before [`ELTERN`] became `(RA,S)`: RX on the folder itself, not handed down. It may still stand on a
/// parent from an earlier grant. Setting [`ELTERN`] and removing it both take this entry of the same SID out as well, so that
/// no parent keeps showing its names ([`alter_eintrag`]).
pub(crate) const ELTERN_RX_ALT: Freigabe = Freigabe {
    maske: LESEN_AUSFUEHREN,
    flags: 0,
};

/// The entry that `f` replaces: [`ELTERN_RX_ALT`] for [`ELTERN`], none for every other grant.
pub(crate) fn alter_eintrag(f: Freigabe) -> Option<Freigabe> {
    (f == ELTERN).then_some(ELTERN_RX_ALT)
}

/// `READ_CONTROL`: read the security descriptor of the object, without its SACL.
pub(crate) const LESEN_KONTROLLE: u32 = 0x0002_0000;

/// Window station and desktop of the session: `READ_CONTROL` on the object itself, nothing handed down (contract
/// windows-einschluss, addendum "Vorprobe V1", point 3: without it `node.exe` ends in the container with `0xC0000142`).
pub(crate) const FENSTER: Freigabe = Freigabe {
    maske: LESEN_KONTROLLE,
    flags: 0,
};

/// How often the read-write-read cycle on the list of window station or desktop runs before [`Fehler::Zurueckgelesen`] stands.
/// Both objects belong to every run of the session; a run that writes between our read and our read-back makes our list differ
/// from the one written, and the next cycle starts from its list (contract windows-einschluss, addendum of 01.12.2026, point 3).
pub(crate) const FENSTER_VERSUCHE: usize = 3;

/// Runs `zyklus` again while it ends with [`Fehler::Zurueckgelesen`], at most `versuche` times in all. Every other result ends
/// at once; after the last try the error stays [`Fehler::Zurueckgelesen`]. With 0 tries `zyklus` never runs and the result is
/// [`Fehler::Zurueckgelesen`] (fail closed).
pub(crate) fn wiederholt<T>(
    versuche: usize,
    mut zyklus: impl FnMut() -> Result<T, Fehler>,
) -> Result<T, Fehler> {
    for _ in 0..versuche {
        match zyklus() {
            Err(Fehler::Zurueckgelesen) => {}
            r => return r,
        }
    }
    Err(Fehler::Zurueckgelesen)
}

/// Whether the list read back holds exactly the entries of the list `geschrieben`, in the same order and byte for byte. For
/// an object without inheritance (window station, desktop): the system writes the list as it is, so every entry of another
/// SID must have stayed and no entry may have come in. A list `geschrieben` without its form is never equal.
pub(crate) fn wie_geschrieben(geschrieben: &[u8], gelesen: &Liste) -> bool {
    liste::liste_lesen(geschrieben).is_ok_and(|l| {
        l.eintraege.len() == gelesen.eintraege.len()
            && l.eintraege
                .iter()
                .zip(&gelesen.eintraege)
                .all(|(a, b)| a.roh == b.roh)
    })
}

/// Whether the list holds the entry of `f` for `sid` exactly: allowing, not inherited, these rights and these flags.
pub(crate) fn hat(l: &Liste, sid: &Sid, f: Freigabe) -> bool {
    l.eintraege.iter().any(|e| ist(e, sid, f))
}

fn ist(e: &liste::Eintrag, sid: &Sid, f: Freigabe) -> bool {
    e.typ == ERLAUBT && e.flags == f.flags && e.maske == f.maske && e.sid.as_ref() == Some(sid)
}

/// Whether the entry is the old entry that `f` replaces ([`alter_eintrag`]).
fn ist_alt(e: &liste::Eintrag, sid: &Sid, f: Freigabe) -> bool {
    alter_eintrag(f).is_some_and(|a| ist(e, sid, a))
}

/// Whether the list stands as [`setzen`] leaves it: the entry of `f` for `sid` is there and the old entry it replaces is not.
pub(crate) fn steht(l: &Liste, sid: &Sid, f: Freigabe) -> bool {
    hat(l, sid, f) && !l.eintraege.iter().any(|e| ist_alt(e, sid, f))
}

/// Whether the list stands as [`entfernen`] leaves it: neither the entry of `f` for `sid` nor the old entry it replaces.
pub(crate) fn weg(l: &Liste, sid: &Sid, f: Freigabe) -> bool {
    !l.eintraege
        .iter()
        .any(|e| ist(e, sid, f) || ist_alt(e, sid, f))
}

/// The new list with the entry of `f` for `sid`: in front of the first inherited entry (the order of the system: own entries
/// before inherited ones), but never in front of an own denying entry. In a list that is not in that order (an own denying
/// entry behind an inherited one) the entry comes right behind the last own denying entry, so that no denial loses against the
/// new grant. The old entry that `f` replaces ([`alter_eintrag`]) goes out in the same list. `None` when the list stands as
/// [`steht`] asks already (setting is idempotent). Every other entry stays byte for byte.
///
/// # Errors
/// [`Fehler::Offen`] when the new list does not fit the size of a list.
pub(crate) fn setzen(l: &Liste, sid: &Sid, f: Freigabe) -> Result<Option<Vec<u8>>, Fehler> {
    let alt: Vec<(&Sid, Freigabe)> = alter_eintrag(f).map(|a| (sid, a)).into_iter().collect();
    umbauen(l, Some((sid, f)), &alt)
}

/// Whether the list stands as [`umbauen`] leaves it: the entry `neu` is there (when one is asked) and no entry of `weg`.
pub(crate) fn umgebaut(l: &Liste, neu: Option<(&Sid, Freigabe)>, weg: &[(&Sid, Freigabe)]) -> bool {
    neu.is_none_or(|(s, f)| hat(l, s, f)) && !l.eintraege.iter().any(|e| trifft(e, weg))
}

fn trifft(e: &liste::Eintrag, weg: &[(&Sid, Freigabe)]) -> bool {
    weg.iter().any(|(s, f)| ist(e, s, *f))
}

/// The new list with the entry `neu` put in at the place of [`einfuegestelle`] (when one is asked and it is not there yet) and
/// every entry of `weg` taken out; `None` when the list stands so already ([`umgebaut`]). Every other entry stays byte for byte,
/// also another entry of the same SID. [`setzen`] is this call with the entry of a grant and the old entry it replaces.
///
/// # Errors
/// [`Fehler::Offen`] when the new list does not fit the size of a list.
pub(crate) fn umbauen(
    l: &Liste,
    neu: Option<(&Sid, Freigabe)>,
    weg: &[(&Sid, Freigabe)],
) -> Result<Option<Vec<u8>>, Fehler> {
    if umgebaut(l, neu, weg) {
        return Ok(None);
    }
    let rest: Vec<&liste::Eintrag> = l.eintraege.iter().filter(|e| !trifft(e, weg)).collect();
    let neu = neu
        .filter(|(s, f)| !hat(l, s, *f))
        .map(|(s, f)| liste::eintrag_bauen(s, f.maske, f.flags));
    let stelle = einfuegestelle(&rest);
    let (vorn, hinten) = rest.split_at(stelle);
    let alle = vorn
        .iter()
        .map(|e| e.roh.as_slice())
        .chain(neu.as_deref())
        .chain(hinten.iter().map(|e| e.roh.as_slice()));
    liste::liste_bauen(l.revision, alle)
        .map(Some)
        .ok_or(Fehler::Offen)
}

/// The place of a new allowing entry: the first inherited entry, or right behind the last own denying entry when that stands
/// further back.
fn einfuegestelle(eintraege: &[&liste::Eintrag]) -> usize {
    let vor_geerbten = eintraege
        .iter()
        .position(|e| e.flags & GEERBT != 0)
        .unwrap_or(eintraege.len());
    let hinter_verboten = eintraege
        .iter()
        .rposition(|e| e.typ == VERBOTEN && e.flags & GEERBT == 0)
        .map_or(0, |i| i + 1);
    vor_geerbten.max(hinter_verboten)
}

/// The new list without every entry of `f` for `sid` and without the old entry that `f` replaces ([`alter_eintrag`]); `None`
/// when it holds neither (removing is idempotent). Every other entry stays, also another entry of the same SID.
pub(crate) fn entfernen(l: &Liste, sid: &Sid, f: Freigabe) -> Option<Vec<u8>> {
    if weg(l, sid, f) {
        return None;
    }
    let rest = l
        .eintraege
        .iter()
        .filter(|e| !ist(e, sid, f) && !ist_alt(e, sid, f))
        .map(|e| e.roh.as_slice());
    liste::liste_bauen(l.revision, rest)
}

/// The parents of the work folder `arbeitsordner`, nearest first, down to the drive root: `C:\a\b` gives `C:\a` and `C:\`.
///
/// # Errors
/// [`Fehler::Form`] when the folder has not the form of [`windows_pfad`] (which the drive root alone has not).
pub(crate) fn elternordner(arbeitsordner: &str) -> Result<Vec<String>, Fehler> {
    if !windows_pfad(arbeitsordner) {
        return Err(Fehler::Form);
    }
    let mut aus = Vec::new();
    let mut rest = arbeitsordner;
    while let Some(i) = rest.rfind('\\') {
        rest = &rest[..i];
        if i == 2 {
            aus.push(format!("{rest}\\"));
            break;
        }
        aus.push(rest.to_owned());
    }
    Ok(aus)
}

/// For whom the entry of a folder of the plan is, and who writes it (contract windows-einschluss, addendum "Vorprobe V1",
/// point 2, table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wer {
    /// The app container SID of the project: the work folder, each reading folder ([`LESEN`]) and the folder of the profile of the container
    /// (`Packages\<Name>`, the parent of the folder of the container). Set and removed with the project. Stand bis 11.12.2026:
    /// also every program folder; now [`Wer::Geprueft`].
    Container,
    /// The capability `werkbankEinschluss`: every other parent of the chains of the work folder, of the reading folders and of
    /// the folder of the container. "Lauf starten" writes it only when it is
    /// missing; nothing of the project removes it (contract, addendum "Vorprobe V1", "Fälle": "die Einträge der Capability
    /// bleiben"; OPEN 13: the uninstaller).
    Faehigkeit,
    /// The capability on a folder whose entry the installer writes (`C:\`, `C:\Users`): "Lauf starten" only checks that it
    /// stands and never writes it.
    Installer,
    /// A program folder ([`PROGRAMM`]), or a parent that only the chain of a program folder needs ([`ELTERN`]): "Lauf starten"
    /// never writes it and never removes anything there. It only checks that the app container, with the capability, gets the
    /// rights of the entry: on the folder itself, and for [`PROGRAMM`] also on a file and a folder that would be made in it
    /// (the system decides, `sys::windows`; [`reicht`]). The installer gives the product folder the entries of
    /// `ALL APPLICATION PACKAGES` and `ALL RESTRICTED APPLICATION PACKAGES`, as Windows does for `C:\Program Files`. Decision of
    /// the orchestrator, 11.12.2026: the person has no `WRITE_DAC` on the folders of the installation.
    Geprueft,
}

/// One folder of the plan: its path, for whom its entry is, and the entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Schritt {
    pub(crate) pfad: String,
    pub(crate) wer: Wer,
    pub(crate) f: Freigabe,
}

impl Schritt {
    fn neu(pfad: &str, wer: Wer, f: Freigabe) -> Self {
        Self {
            pfad: pfad.to_owned(),
            wer,
            f,
        }
    }

    /// Whether the entry is written with inheritance: only a grant of the container that hands its entry down.
    pub(crate) fn vererbt(&self) -> bool {
        self.wer == Wer::Container && self.f.flags != 0
    }

    /// Whether the check of a folder of [`Wer::Geprueft`] also covers what the folder hands down: a new file and a new folder
    /// in it. Only for an entry with inheritance ([`PROGRAMM`]); a parent ([`ELTERN`]) is checked on itself alone.
    pub(crate) fn kinder_pruefen(&self) -> bool {
        self.wer == Wer::Geprueft && self.f.flags & VERERBEN == VERERBEN
    }
}

/// Whether the rights `gewaehrt` that the system granted the app container hold every right of the entry `f`. A mask of 0
/// never suffices (fail closed for an entry without rights).
pub(crate) fn reicht(gewaehrt: u32, f: Freigabe) -> bool {
    f.maske != 0 && gewaehrt & f.maske == f.maske
}

/// `ACCESS_DENIED_CALLBACK_ACE_TYPE`: a denying entry with a condition; its mask and its SID stand where those of a plain
/// denying entry stand.
const VERBOTEN_BEDINGT: u8 = 0x0A;
/// `ACCESS_DENIED_OBJECT_ACE_TYPE` and `ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE`: denying entries whose SID stands behind
/// optional object types.
const VERBOTEN_OBJEKT: [u8; 2] = [0x06, 0x0C];

/// Whether the list holds a denying entry that names the app container: for `ALL APPLICATION PACKAGES` (`S-1-15-2-1`), `ALL
/// RESTRICTED APPLICATION PACKAGES` (`S-1-15-2-2`), the SID `container` or the capability `faehigkeit`, with any rights and
/// any flags (own, inherited, only handed down). A denying entry with a condition counts by its SID, one whose SID does not
/// read counts as such an entry, and so does every denying entry of an object type, whose SID this crate does not read
/// (fail closed).
///
/// Step 6d refuses a program folder and a parent with such an entry, whatever the access check grants (contract
/// windows-einschluss, addendum "Programmordner nur prüfen", point 1; decision of the orchestrator, 13.12.2026): the access
/// check judged a denial for `ALL APPLICATION PACKAGES` beside a grant of the container SID as no denial (measured in the
/// Windows VM on 13.12.2026), and a denial of the administrator shall stop the start where it can be seen.
pub(crate) fn verbot_fuer_container(l: &Liste, container: &Sid, faehigkeit: &Sid) -> bool {
    let trifft = |s: &Sid| s == container || s == faehigkeit || paketgruppe(s);
    l.eintraege.iter().any(|e| match e.typ {
        VERBOTEN => e.sid.as_ref().is_some_and(trifft),
        VERBOTEN_BEDINGT => e
            .roh
            .get(8..)
            .and_then(Sid::am_anfang)
            .is_none_or(|s| trifft(&s)),
        t => VERBOTEN_OBJEKT.contains(&t),
    })
}

/// Whether `s` is `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) or `ALL RESTRICTED APPLICATION PACKAGES` (`S-1-15-2-2`).
fn paketgruppe(s: &Sid) -> bool {
    s.autoritaet() == 15 && matches!(s.unter().as_slice(), [2, 1 | 2])
}

/// An entry of one SID: the SID and the grant.
pub(crate) type Paar<'a> = (&'a Sid, Freigabe);

/// The entries of the app container SID `container` that may stand on a parent of the capability from a grant before:
/// `(RA,S)` and RX, each without inheritance. Both are own entries of the project.
fn eigene_alte(container: &Sid) -> [(&Sid, Freigabe); 2] {
    [(container, ELTERN), (container, ELTERN_RX_ALT)]
}

/// What a step does to the list: the entry it puts in, and the entries it takes out. Setting a grant of the container takes out
/// the old entry it replaces; setting a parent of the capability puts the entry of the capability in and takes out the old
/// entries of the container there; an installer folder gets nothing put in. Removing takes out the entries of the container
/// only, never one of the capability. A folder of [`Wer::Geprueft`] gets nothing in either direction.
fn ziel<'a>(
    s: &Schritt,
    container: &'a Sid,
    faehigkeit: &'a Sid,
    setzen_: bool,
) -> (Option<Paar<'a>>, Vec<Paar<'a>>) {
    match (s.wer, setzen_) {
        (Wer::Container, true) => (
            Some((container, s.f)),
            alter_eintrag(s.f)
                .map(|a| (container, a))
                .into_iter()
                .collect(),
        ),
        (Wer::Container, false) => {
            let mut weg = vec![(container, s.f)];
            weg.extend(alter_eintrag(s.f).map(|a| (container, a)));
            (None, weg)
        }
        (Wer::Faehigkeit, true) => (Some((faehigkeit, ELTERN)), eigene_alte(container).to_vec()),
        (Wer::Faehigkeit | Wer::Installer, false) | (Wer::Installer, true) => {
            (None, eigene_alte(container).to_vec())
        }
        (Wer::Geprueft, _) => (None, Vec::new()),
    }
}

/// The new list of the folder of step `s`, or `None` when it stands as asked already ([`schritt_fertig`]).
///
/// # Errors
/// [`Fehler::Fehlt`] when an installer folder is set and the entry of the capability is not on it: "Lauf starten" never writes
/// it (fail closed, step 6d ends with 69); [`Fehler::Offen`] as [`umbauen`].
pub(crate) fn schritt_liste(
    l: &Liste,
    s: &Schritt,
    container: &Sid,
    faehigkeit: &Sid,
    setzen_: bool,
) -> Result<Option<Vec<u8>>, Fehler> {
    if setzen_ && s.wer == Wer::Installer && !hat(l, faehigkeit, ELTERN) {
        return Err(Fehler::Fehlt);
    }
    let (neu, weg) = ziel(s, container, faehigkeit, setzen_);
    umbauen(l, neu, &weg)
}

/// Whether the list of the folder of step `s` stands as [`schritt_liste`] leaves it; for an installer folder that is set, the
/// entry of the capability must stand too.
pub(crate) fn schritt_fertig(
    l: &Liste,
    s: &Schritt,
    container: &Sid,
    faehigkeit: &Sid,
    setzen_: bool,
) -> bool {
    let (neu, weg) = ziel(s, container, faehigkeit, setzen_);
    let installer = !(setzen_ && s.wer == Wer::Installer) || hat(l, faehigkeit, ELTERN);
    installer && umgebaut(l, neu, &weg)
}

/// Whether `pfad` is the folder `ordner` or lies below it, compared with [`winpfad::pfad_gleich`] on `pfad` and each of its
/// parents.
fn in_ordner(pfad: &str, ordner: &str) -> bool {
    winpfad::pfad_gleich(pfad, ordner)
        || elternordner(pfad).is_ok_and(|e| e.iter().any(|p| winpfad::pfad_gleich(p, ordner)))
}

/// The folders whose entry of the capability the installer writes, from the folder of the profiles of the machine
/// (`ProfilesDirectory`): that folder (`C:\Users`) and the root of its drive (`C:\`), in that order.
///
/// # Errors
/// [`Fehler::Form`] when the folder of the profiles has not the form of [`windows_pfad`].
pub(crate) fn installer_ordner(profile: &str) -> Result<Vec<String>, Fehler> {
    let wurzel = elternordner(profile)?.pop().ok_or(Fehler::Form)?;
    Ok(vec![profile.to_owned(), wurzel])
}

/// The parents of the project roots `wurzeln` on which an administrator writes the entry `(RA,S)` of the capability
/// (`wb laufordner anlegen`; contract windows-einschluss, addendum "Elternordner einer Projektwurzel"; decision of the
/// orchestrator, 12.12.2026): every parent of each root, nearest first and each folder once ([`winpfad::pfad_gleich`]), except
/// a folder of `installer` (`C:\Users` and `C:\`: the installer writes them) and the profile `profil` of the person with every
/// folder inside it ("Lauf starten" writes those as the person). The roots themselves are not in the list.
///
/// # Errors
/// [`Fehler::Form`] for a root or a profile without the form of [`windows_pfad`].
pub(crate) fn wurzel_eltern(
    wurzeln: &[&str],
    installer: &[String],
    profil: &str,
) -> Result<Vec<String>, Fehler> {
    if !windows_pfad(profil) {
        return Err(Fehler::Form);
    }
    let mut aus: Vec<String> = Vec::new();
    for w in wurzeln {
        for p in elternordner(w)? {
            let installer_ordner = installer.iter().any(|i| winpfad::pfad_gleich(i, &p));
            let schon = aus.iter().any(|a| winpfad::pfad_gleich(a, &p));
            if !installer_ordner && !schon && !in_ordner(&p, profil) {
                aus.push(p);
            }
        }
    }
    Ok(aus)
}

/// The plan of the grants of a project with all three chains of the contract (windows-einschluss, addendum "Vorprobe V1",
/// point 2): every parent of the work folder, of each program folder, of each reading folder and of the folder of the container
/// (`containerordner`) down to the drive root. In the order of the call: the parents of the work folder from the drive root down,
/// then those of each program folder, then those of each reading folder, then those of the folder of the container; then the
/// program folders, then the reading folders, then the work folder.
///
/// - The parent of the folder of the container (`Packages\<Name>`) gets `(RA,S)` for the container ([`Wer::Container`]).
/// - A parent that `installer` names (by [`winpfad::pfad_gleich`]) is an installer folder ([`Wer::Installer`]).
/// - A parent that neither the chain of the work folder, nor that of a reading folder, nor that of the folder of the container
///   holds, so only the chain of a program folder, is checked for `(RA,S)` and never written ([`Wer::Geprueft`]).
/// - Every other parent gets `(RA,S)` for the capability ([`Wer::Faehigkeit`]).
/// - Every program folder is checked for RX with inheritance and never written ([`Wer::Geprueft`], [`PROGRAMM`]).
/// - Every reading folder gets RX with inheritance for the container ([`Wer::Container`], [`LESEN`]): a folder of the person in
///   its own profile, written like the work folder (decision of the orchestrator, 11.12.2026). A reading folder that may be the
///   work folder or a program folder, lies inside one or holds one, is refused (fail closed).
/// - A parent that is a work or program folder or lies inside one is left out: the grant of the work folder with inheritance,
///   or the check of the program folder with what it hands down, covers it already. A folder that two chains share stands
///   once, at its first place.
///
/// Stand bis 11.12.2026: every program folder got RX with inheritance for the container ([`Wer::Container`]) and every parent
/// of its chain `(RA,S)` for the capability, written as the person; under `C:\Program Files` the person may not do that.
///
/// A program folder that may name the work folder is refused, fail closed: the text comparison [`winpfad::pfad_gleich`]
/// counts two paths as equal under the simple upper-case and the simple lower-case mapping of every character, not only of
/// ASCII. With an ASCII comparison `C:\P\Ü` and `C:\P\ü` would count as two folders; on NTFS they are one, and the work
/// folder would get RX with inheritance on top of Modify. The exact comparison is not enough either: a caller may pass the
/// folders in another spelling than the one on the disk, as the person typed them. The same comparison joins two parents
/// of two chains; where it counts two folders as one (`k` and U+212A), the second gets no entry and the container cannot pass
/// it (fail closed, never one right more).
///
/// # Errors
/// [`Fehler::Form`] for a path without the form (a drive root alone included, except in `installer`), a program folder
/// that may be the work folder, a reading folder that may be, lie inside or hold the work folder, a program folder or another
/// reading folder (the same reading folder twice included), and a reading folder that lies inside or holds the folder of the
/// container or holds a folder of `installer`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the program calls plan_kette; plan is its form with the folder of the container"
    )
)]
pub(crate) fn plan(
    arbeitsordner: &str,
    programmordner: &[&str],
    leseordner: &[&str],
    containerordner: &str,
    installer: &[&str],
) -> Result<Vec<Schritt>, Fehler> {
    plan_kette(
        arbeitsordner,
        programmordner,
        leseordner,
        Kette::Container(containerordner),
        installer,
    )
}

/// The third chain of the plan: the folder of the container, or what stands in for it when the system no longer names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kette<'a> {
    /// The folder of the container as the system names it (`GetAppContainerFolderPath`): the folder of its profile
    /// (`Packages\<Name>`) gets the entry of the container, its parents as in [`plan`].
    Container(&'a str),
    /// Only for taking the grants out: the system no longer names the folder of the container (its profile is gone, or there
    /// never was one), but the folder of the profiles of the containers (`Packages` in the local application data of the
    /// person) is known. That folder and its parents stand as the chain of the container would have them; the folder of the
    /// profile itself is left out, it went with the profile.
    Pakete(&'a str),
    /// Only for taking the grants out: neither is known; the plan holds the chains of the other folders alone.
    Keine,
}

/// The answer of `GetAppContainerFolderPath` for a SID without a profile: `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`,
/// 0x80070002 (measured in the VM on 12.12.2026, as the person, with the profile deleted; with the profile the answer was 0). Only
/// this answer counts as "no profile" ([`kette_fuer`]).
pub(crate) const OHNE_PROFIL: Fehler = Fehler::Os(-2_147_024_894);

/// The chain of the container for [`plan_kette`] (contract windows-einschluss, addendum of 12.12.2026 "Freigaben ohne Profil";
/// decision of the orchestrator, 12.12.2026). `container` is the folder of the container as the system names it, `pakete` the
/// folder `Packages` of the person. Setting the grants needs the folder of the container (fail closed). Taking them out does
/// not: there more taken out is the safe side, so a folder of the container the system does not name for want of a profile
/// ([`OHNE_PROFIL`]) falls back to `Packages`, and without that to no chain of the container. Every other error of the
/// system stays an error, also when taking out. Stand bis 12.12.2026 (decision of the orchestrator): every error fell back.
///
/// # Errors
/// The error of `container` when the grants are set, and when they are taken out and the error is not [`OHNE_PROFIL`].
pub(crate) fn kette_fuer<'a>(
    container: Result<&'a str, Fehler>,
    pakete: Result<&'a str, Fehler>,
    setzen: bool,
) -> Result<Kette<'a>, Fehler> {
    match (container, setzen) {
        (Ok(c), _) => Ok(Kette::Container(c)),
        (Err(OHNE_PROFIL), false) => Ok(pakete.map_or(Kette::Keine, Kette::Pakete)),
        (Err(e), _) => Err(e),
    }
}

/// [`plan`] with the third chain as [`Kette`]. With [`Kette::Container`] it is [`plan`]. With [`Kette::Pakete`] the folder
/// `Packages` and its parents stand where the parents of the folder of the container stand, and no folder of a container
/// profile is in the plan; a reading folder may neither lie in `Packages` nor hold it. With [`Kette::Keine`] the plan holds the
/// chains of the work, program and reading folders alone.
///
/// # Errors
/// As [`plan`]; [`Fehler::Form`] also for a folder `Packages` without the form.
pub(crate) fn plan_kette(
    arbeitsordner: &str,
    programmordner: &[&str],
    leseordner: &[&str],
    kette: Kette<'_>,
    installer: &[&str],
) -> Result<Vec<Schritt>, Fehler> {
    // the folder that reading folders must keep apart from, the folder of the profile of the container (it gets the entry of
    // the container), and the parents of the third chain, nearest first
    let (grenze, profil, kette_eltern) = match kette {
        Kette::Container(c) => {
            let eltern = elternordner(c)?;
            let profil = eltern.first().cloned().ok_or(Fehler::Form)?;
            (Some(c), Some(profil), eltern)
        }
        Kette::Pakete(p) => {
            let mut eltern = vec![p.to_owned()];
            eltern.extend(elternordner(p)?);
            (Some(p), None, eltern)
        }
        Kette::Keine => (None, None, Vec::new()),
    };
    if installer
        .iter()
        .any(|p| !windows_pfad(p) && !winpfad::ist_laufwerkswurzel(p))
    {
        return Err(Fehler::Form);
    }
    let mut gewaehrt = vec![arbeitsordner];
    for p in programmordner {
        if !windows_pfad(p) || winpfad::pfad_gleich(p, arbeitsordner) {
            return Err(Fehler::Form);
        }
        gewaehrt.push(p);
    }
    // a reading folder is a folder of the person: neither the work folder, a program folder nor another reading folder, in
    // none of them and holding none of them; neither in the folder of the container nor holding it; and holding no folder of
    // the installer (fail closed, finding of the review of 11.12.2026)
    for l in leseordner {
        if !windows_pfad(l)
            || gewaehrt.iter().any(|g| in_ordner(l, g) || in_ordner(g, l))
            || grenze.is_some_and(|c| in_ordner(c, l) || in_ordner(l, c))
            || installer.iter().any(|i| in_ordner(i, l))
        {
            return Err(Fehler::Form);
        }
        gewaehrt.push(l);
    }
    // the parents that the chains of the work folder, of each reading folder and of the folder of the container need; only they
    // are written
    let mut geschrieben = [elternordner(arbeitsordner)?, kette_eltern.clone()].concat();
    for l in leseordner {
        geschrieben.extend(elternordner(l)?);
    }
    let mut ketten = gewaehrt
        .iter()
        .map(|g| elternordner(g))
        .collect::<Result<Vec<_>, _>>()?;
    ketten.push(kette_eltern);
    let mut aus: Vec<Schritt> = Vec::new();
    for mut eltern in ketten {
        eltern.reverse();
        for e in eltern {
            let gedeckt = gewaehrt.iter().any(|g| in_ordner(&e, g))
                || aus.iter().any(|s| winpfad::pfad_gleich(&s.pfad, &e));
            if gedeckt {
                continue;
            }
            let wer = if profil
                .as_deref()
                .is_some_and(|p| winpfad::pfad_gleich(&e, p))
            {
                Wer::Container
            } else if installer.iter().any(|i| winpfad::pfad_gleich(i, &e)) {
                Wer::Installer
            } else if geschrieben.iter().any(|g| winpfad::pfad_gleich(g, &e)) {
                Wer::Faehigkeit
            } else {
                Wer::Geprueft
            };
            aus.push(Schritt::neu(&e, wer, ELTERN));
        }
    }
    for p in programmordner {
        aus.push(Schritt::neu(p, Wer::Geprueft, PROGRAMM));
    }
    for l in leseordner {
        aus.push(Schritt::neu(l, Wer::Container, LESEN));
    }
    aus.push(Schritt::neu(arbeitsordner, Wer::Container, ARBEIT));
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer};
    use crate::liste::{ALLES, liste_lesen};

    fn sid() -> Sid {
        Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form")
    }

    /// The capability of the examples: the form of a named capability, `S-1-15-3-1024-` and eight numbers.
    fn faehigkeit() -> Sid {
        Sid::aus_text("S-1-15-3-1024-1-2-3-4-5-6-7-8").expect("form")
    }

    /// The folder of the container of the examples, as `GetAppContainerFolderPath` names it.
    const AC: &str = r"C:\Users\b\AppData\Local\Packages\wb.0\AC";
    /// The installer folders of the examples ([`installer_ordner`] of the folder of the profiles `C:\Users`).
    const INSTALLER: [&str; 2] = [r"C:\Users", r"C:\"];

    fn stelle(l: &Liste) -> usize {
        einfuegestelle(&l.eintraege.iter().collect::<Vec<_>>())
    }

    /// A denying entry for `ALL APPLICATION PACKAGES`, `ALL RESTRICTED APPLICATION PACKAGES`, the container SID or the
    /// capability counts, with any rights and flags, also behind a grant and inherited; the list of the Windows VM of
    /// 13.12.2026 (`(D;OICI;WP;;;AC)` beside the grant of the container) is one. Counter probes: grants alone, a denial for
    /// another container, another capability, the users and everyone, and a type that is no entry of a SID count not.
    #[test]
    fn verbot_fuer_den_container() {
        let (c, k) = (sid(), faehigkeit());
        let alle = Sid::aus_text("S-1-15-2-1").expect("form");
        let eingeschraenkt = Sid::aus_text("S-1-15-2-2").expect("form");
        let erlaubt = [
            eintrag(ERLAUBT, VERERBEN, 0x0012_00A9, &c),
            eintrag(ERLAUBT, VERERBEN, 0x0012_00A9, &alle),
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
        ];
        let mit = |zusatz: Vec<Vec<u8>>| {
            let mut e = zusatz;
            e.extend(erlaubt.iter().cloned());
            liste_lesen(&acl(&e)).expect("form")
        };
        // the list of the Windows VM: `(D;OICI;WP;;;AC)(A;OICI;0x1200a9;;;<container>)`
        assert!(verbot_fuer_container(
            &mit(vec![eintrag(VERBOTEN, VERERBEN, 0x20, &alle)]),
            &c,
            &k
        ));
        for s in [&alle, &eingeschraenkt, &c, &k] {
            for flags in [0, VERERBEN, VERERBEN | 0x08, GEERBT | VERERBEN] {
                for maske in [0x20, 0x0012_00A9, 0] {
                    let l = mit(vec![eintrag(VERBOTEN, flags, maske, s)]);
                    assert!(
                        verbot_fuer_container(&l, &c, &k),
                        "{s:?} {flags} {maske:#x}"
                    );
                }
            }
            // behind the grants too
            let mut e = erlaubt.to_vec();
            e.push(eintrag(VERBOTEN, 0, 0x20, s));
            assert!(verbot_fuer_container(
                &liste_lesen(&acl(&e)).expect("form"),
                &c,
                &k
            ));
            // with a condition: by its SID
            assert!(verbot_fuer_container(
                &mit(vec![eintrag(VERBOTEN_BEDINGT, 0, 0x20, s)]),
                &c,
                &k
            ));
        }
        // denying entries of an object type: fail closed
        for t in VERBOTEN_OBJEKT {
            assert!(verbot_fuer_container(
                &mit(vec![vec![t, 0, 8, 0, 0x20, 0, 0, 0]]),
                &c,
                &k
            ));
        }
        // counter probes
        assert!(!verbot_fuer_container(&mit(vec![]), &c, &k));
        let andere = [
            Sid::aus_text("S-1-15-2-1-2-3-4-5-6-8").expect("form"),
            Sid::aus_text("S-1-15-3-1024-1-2-3-4-5-6-7-9").expect("form"),
            Sid::aus_text("S-1-15-2-3").expect("form"),
            Sid::aus_text("S-1-5-32-545").expect("form"),
            Sid::aus_text("S-1-1-0").expect("form"),
            fremd(),
        ];
        for s in &andere {
            assert!(
                !verbot_fuer_container(&mit(vec![eintrag(VERBOTEN, VERERBEN, 0x20, s)]), &c, &k),
                "{s:?}"
            );
            assert!(
                !verbot_fuer_container(&mit(vec![eintrag(VERBOTEN_BEDINGT, 0, 0x20, s)]), &c, &k),
                "{s:?}"
            );
        }
        // an entry of another type (an allowing entry with a condition, 0x09) names no denial
        assert!(!verbot_fuer_container(
            &mit(vec![eintrag(0x09, 0, 0x20, &c)]),
            &c,
            &k
        ));
    }

    /// The entry comes in front of the first inherited entry; the rest stays byte for byte; a second set changes nothing.
    #[test]
    fn setzen_vor_den_geerbten() {
        let n = nutzer();
        let alt = acl(&[
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
            eintrag(ERLAUBT, 0, ALLES, &n),
            eintrag(ERLAUBT, GEERBT | VERERBEN, ALLES, &n),
            vec![0x11, GEERBT, 4, 0],
        ]);
        let l = liste_lesen(&alt).expect("form");
        let neu = setzen(&l, &sid(), ARBEIT).expect("fits").expect("changed");
        let nl = liste_lesen(&neu).expect("form");
        assert_eq!(nl.eintraege.len(), 5);
        assert_eq!(nl.eintraege[..2], l.eintraege[..2]);
        assert_eq!(nl.eintraege[3..], l.eintraege[2..]);
        let e = &nl.eintraege[2];
        assert_eq!((e.typ, e.flags, e.maske), (ERLAUBT, VERERBEN, AENDERN));
        assert_eq!(e.sid.as_ref(), Some(&sid()));
        assert!(hat(&nl, &sid(), ARBEIT));
        assert!(!hat(&nl, &sid(), PROGRAMM));
        assert!(!hat(&nl, &sid(), ELTERN));
        assert_eq!(setzen(&nl, &sid(), ARBEIT), Ok(None));
        assert_eq!(nl.revision, l.revision);
    }

    /// A list out of order: an own denying entry of the same SID stands behind an inherited entry. The grant comes behind the
    /// denial, so the denial still wins. Counter probe: the old place (in front of the first inherited entry) lies in front of
    /// the denial. An inherited denying entry does not move the place.
    #[test]
    fn setzen_hinter_das_letzte_eigene_verbot() {
        let s = sid();
        let verbot = eintrag(VERBOTEN, VERERBEN, AENDERN, &s);
        let alt = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            eintrag(ERLAUBT, GEERBT | VERERBEN, ALLES, &nutzer()),
            verbot.clone(),
            eintrag(ERLAUBT, GEERBT, ALLES, &fremd()),
        ]);
        let l = liste_lesen(&alt).expect("form");
        let alte_stelle = l
            .eintraege
            .iter()
            .position(|e| e.flags & GEERBT != 0)
            .expect("an inherited entry");
        assert_eq!(alte_stelle, 1, "the old place lies in front of the denial");
        let nl =
            liste_lesen(&setzen(&l, &s, ARBEIT).expect("fits").expect("changed")).expect("form");
        assert_eq!(nl.eintraege.len(), 5);
        assert_eq!(nl.eintraege[2].roh, verbot);
        let e = &nl.eintraege[3];
        assert_eq!((e.typ, e.flags, e.maske), (ERLAUBT, VERERBEN, AENDERN));
        assert_eq!(e.sid.as_ref(), Some(&s));
        assert_eq!(nl.eintraege[..3], l.eintraege[..3]);
        assert_eq!(nl.eintraege[4..], l.eintraege[3..]);

        // an inherited denying entry is the business of the parent: the place stays in front of the first inherited entry
        let alt = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            eintrag(ERLAUBT, GEERBT, ALLES, &nutzer()),
            eintrag(VERBOTEN, GEERBT, ALLES, &s),
        ]);
        let l = liste_lesen(&alt).expect("form");
        assert_eq!(stelle(&l), 1);
        // own denials in front of the inherited entries: the place of the system
        let alt = acl(&[
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
            eintrag(ERLAUBT, GEERBT, ALLES, &nutzer()),
        ]);
        assert_eq!(stelle(&liste_lesen(&alt).expect("form")), 1);
        // only own denials and no inherited entry: behind the last denial, at the end
        let alt = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
        ]);
        assert_eq!(stelle(&liste_lesen(&alt).expect("form")), 2);
    }

    /// Without inherited entries the entry comes last; an empty list gets it as its only entry; the revision stays.
    #[test]
    fn setzen_ans_ende_und_in_leere_liste() {
        let l = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, ALLES, &nutzer())])).expect("form");
        let nl = liste_lesen(&setzen(&l, &sid(), ELTERN).expect("fits").expect("changed"))
            .expect("form");
        assert_eq!(nl.eintraege.len(), 2);
        assert_eq!(
            (nl.eintraege[1].flags, nl.eintraege[1].maske),
            (0, ATTRIBUTE_DURCHGANG)
        );
        let mut leer = acl(&[]);
        leer[0] = 4;
        let l = liste_lesen(&leer).expect("form");
        let nl = liste_lesen(
            &setzen(&l, &sid(), PROGRAMM)
                .expect("fits")
                .expect("changed"),
        )
        .expect("form");
        assert_eq!(nl.revision, 4);
        assert_eq!(nl.eintraege.len(), 1);
        assert_eq!(
            (nl.eintraege[0].flags, nl.eintraege[0].maske),
            (VERERBEN, LESEN_AUSFUEHREN)
        );
    }

    /// An entry of the same SID with other rights, other flags, an inherited copy or a denying entry is not the grant.
    #[test]
    fn nur_das_genaue_eintrag_zaehlt() {
        let s = sid();
        for anders in [
            eintrag(ERLAUBT, VERERBEN, LESEN_AUSFUEHREN, &s),
            eintrag(ERLAUBT, 0, AENDERN, &s),
            eintrag(ERLAUBT, VERERBEN | GEERBT, AENDERN, &s),
            eintrag(VERBOTEN, VERERBEN, AENDERN, &s),
            eintrag(ERLAUBT, VERERBEN, AENDERN, &nutzer()),
        ] {
            let l = liste_lesen(&acl(std::slice::from_ref(&anders))).expect("form");
            assert!(!hat(&l, &s, ARBEIT), "{anders:?}");
            assert_eq!(entfernen(&l, &s, ARBEIT), None);
            assert!(setzen(&l, &s, ARBEIT).expect("fits").is_some());
        }
    }

    /// Removing takes out every exact entry of the SID and nothing else; a second removal changes nothing.
    #[test]
    fn entfernen_genau_diese_eintraege() {
        let s = sid();
        let anders = eintrag(ERLAUBT, VERERBEN, LESEN_AUSFUEHREN, &s);
        let alt = acl(&[
            eintrag(ERLAUBT, VERERBEN, AENDERN, &s),
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            anders.clone(),
            eintrag(ERLAUBT, VERERBEN, AENDERN, &s),
        ]);
        let l = liste_lesen(&alt).expect("form");
        let neu = entfernen(&l, &s, ARBEIT).expect("changed");
        let nl = liste_lesen(&neu).expect("form");
        assert_eq!(nl.eintraege.len(), 2);
        assert_eq!(nl.eintraege[0], l.eintraege[1]);
        assert_eq!(nl.eintraege[1].roh, anders);
        assert!(!hat(&nl, &s, ARBEIT));
        assert_eq!(entfernen(&nl, &s, ARBEIT), None);
        assert_eq!(nl.revision, l.revision);
    }

    /// A list that would pass the size of a list is refused.
    #[test]
    fn zu_grosse_liste() {
        let e = eintrag(ERLAUBT, 0, ALLES, &nutzer());
        let viele: Vec<Vec<u8>> = std::iter::repeat_n(e, 65_535 / 36 - 1).collect();
        let l = liste_lesen(&acl(&viele)).expect("form");
        assert_eq!(setzen(&l, &sid(), ARBEIT), Err(Fehler::Offen));
    }

    /// The parents down to the drive root, and the plan of a project.
    #[test]
    fn eltern_und_plan() {
        assert_eq!(
            elternordner(r"C:\Users\beispiel\Projekte\a"),
            Ok(vec![
                r"C:\Users\beispiel\Projekte".to_owned(),
                r"C:\Users\beispiel".to_owned(),
                r"C:\Users".to_owned(),
                r"C:\".to_owned()
            ])
        );
        assert_eq!(elternordner(r"D:\a"), Ok(vec![r"D:\".to_owned()]));
        assert_eq!(elternordner(r"C:\"), Err(Fehler::Form));
        assert_eq!(elternordner(r"C:\a\"), Err(Fehler::Form));
        assert_eq!(elternordner("a"), Err(Fehler::Form));
        // the form rules of a program folder, with the folder of a container and the installer folders of the examples below
        let form = |a: &str, p: &[&str]| plan(a, p, &[], AC, &INSTALLER).map(|_| ());
        assert_eq!(form(r"C:\P\a", &[r"C:\Prog\h", r"D:\n"]), Ok(()));
        assert_eq!(form(r"C:\P\a", &[]), Ok(()));
        assert_eq!(form(r"C:\P\a", &[r"C:\"]), Err(Fehler::Form));
        assert_eq!(form(r"C:\P\a", &[r"c:\p\A"]), Err(Fehler::Form));
        // H9: a difference only in the case of a letter outside ASCII is the same folder (fail closed)
        assert_eq!(form("C:\\P\\\u{dc}", &["C:\\P\\\u{fc}"]), Err(Fehler::Form));
        assert_eq!(
            form("C:\\P\\\u{fc}bung", &["c:\\p\\\u{dc}BUNG"]),
            Err(Fehler::Form)
        );
        assert_eq!(
            form("C:\\P\\\u{3a3}", &["C:\\P\\\u{3c3}"]),
            Err(Fehler::Form)
        );
        assert_eq!(form("C:\\P\\k", &["C:\\P\\\u{212a}"]), Err(Fehler::Form));
        // counter tests: another letter outside ASCII, and a name that only starts like the work folder
        assert_eq!(form("C:\\P\\\u{dc}", &["C:\\P\\\u{d6}"]), Ok(()));
        assert_eq!(form(r"C:\P\a", &[r"C:\P\ab"]), Ok(()));
        assert_eq!(form(r"C:\P\a", &[r"C:\x\"]), Err(Fehler::Form));
        assert_eq!(form(r"C:\", &[]), Err(Fehler::Form));
        // the folder of the container and the installer folders need the form too; an installer folder may be a drive root
        assert_eq!(
            plan(r"C:\P\a", &[], &[], r"C:\", &INSTALLER),
            Err(Fehler::Form)
        );
        assert_eq!(
            plan(r"C:\P\a", &[], &[], "AC", &INSTALLER),
            Err(Fehler::Form)
        );
        assert_eq!(plan(r"C:\P\a", &[], &[], AC, &["x"]), Err(Fehler::Form));
        assert_eq!(
            plan(r"C:\P\a", &[], &[], AC, &[r"C:\P\"]),
            Err(Fehler::Form)
        );
        assert_eq!(plan(r"C:\P\a", &[], &[], AC, &[]).map(|_| ()), Ok(()));
    }

    /// The grant of window station and desktop: set behind the own entries, taken out exactly; an entry of another SID with the
    /// same right stays. The list read back must be the list written byte for byte; counter probes: an entry lost, one more
    /// entry, another order, another mask, a list without form.
    #[test]
    fn fenster_freigabe_und_genaues_ruecklesen() {
        assert_eq!(
            FENSTER,
            Freigabe {
                maske: 0x0002_0000,
                flags: 0
            }
        );
        let s = sid();
        let andere = Sid::aus_text("S-1-15-2-9-9-9-9-9-9-9").expect("form");
        let fremd_lesen = eintrag(ERLAUBT, 0, LESEN_KONTROLLE, &andere);
        let alt = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            fremd_lesen.clone(),
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
        ]);
        let l = liste_lesen(&alt).expect("form");
        let neu = setzen(&l, &s, FENSTER).expect("fits").expect("changed");
        let nl = liste_lesen(&neu).expect("form");
        assert!(hat(&nl, &s, FENSTER));
        assert!(!hat(&nl, &s, ARBEIT));
        assert_eq!(nl.eintraege.len(), 4);
        assert_eq!(
            nl.eintraege[3].sid.as_ref(),
            Some(&s),
            "behind the own denial"
        );
        assert!(wie_geschrieben(&neu, &nl));
        assert!(!wie_geschrieben(&neu, &l), "one entry less");
        let zurueck = entfernen(&nl, &s, FENSTER).expect("changed");
        let zl = liste_lesen(&zurueck).expect("form");
        assert_eq!(zl.eintraege, l.eintraege, "exactly the old list");
        assert!(
            zl.eintraege.iter().any(|e| e.roh == fremd_lesen),
            "the other SID stays"
        );
        assert!(wie_geschrieben(&alt, &zl));
        // counter probes
        let mehr = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            fremd_lesen.clone(),
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
            eintrag(ERLAUBT, 0, LESEN_KONTROLLE, &s),
            eintrag(ERLAUBT, 0, ALLES, &fremd()),
        ]);
        assert!(!wie_geschrieben(&neu, &liste_lesen(&mehr).expect("form")));
        let umgestellt = acl(&[
            fremd_lesen.clone(),
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
            eintrag(ERLAUBT, 0, LESEN_KONTROLLE, &s),
        ]);
        assert!(!wie_geschrieben(
            &neu,
            &liste_lesen(&umgestellt).expect("form")
        ));
        let andere_maske = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            fremd_lesen,
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
            eintrag(ERLAUBT, 0, ALLES, &s),
        ]);
        assert!(!wie_geschrieben(
            &neu,
            &liste_lesen(&andere_maske).expect("form")
        ));
        assert!(!wie_geschrieben(&[1, 2, 3], &nl), "a list without form");
    }

    /// The cycle runs again only after `Zurueckgelesen`, at most three times in all; every other result ends it at once.
    #[test]
    fn wiederholung_nur_bei_zurueckgelesen() {
        assert_eq!(FENSTER_VERSUCHE, 3);
        // a list of results, one per run, and the number of runs
        let lauf = |ergebnisse: &[Result<u8, Fehler>], versuche: usize| {
            let mut n = 0;
            let r = wiederholt(versuche, || {
                n += 1;
                ergebnisse[n - 1]
            });
            (r, n)
        };
        let z = Err(Fehler::Zurueckgelesen);
        assert_eq!(lauf(&[Ok(7)], 3), (Ok(7), 1));
        assert_eq!(lauf(&[z, Ok(7)], 3), (Ok(7), 2));
        assert_eq!(lauf(&[z, z, Ok(7)], 3), (Ok(7), 3));
        assert_eq!(lauf(&[z, z, z, Ok(7)], 3), (z, 3), "never a fourth run");
        assert_eq!(lauf(&[z, Ok(7)], 1), (z, 1));
        assert_eq!(lauf(&[Ok(7)], 0), (z, 0), "no try is no success");
        // every other error ends at once
        for e in [Fehler::Offen, Fehler::Form, Fehler::Os(5), Fehler::Fehlt] {
            assert_eq!(lauf(&[Err(e), Ok(7)], 3), (Err(e), 1), "{e:?}");
            assert_eq!(lauf(&[z, Err(e), Ok(7)], 3), (Err(e), 2), "{e:?}");
        }
    }

    /// The entries of the contract: Modify with `(OI)(CI)` for the work folder, RX with inheritance for a program folder, `(RA,S)`
    /// without inheritance for a parent. The numbers stand here by hand, from the contract, not from the code:
    /// `FILE_READ_ATTRIBUTES` is `0x80`, `SYNCHRONIZE` is `0x0010_0000`.
    #[test]
    fn rechte_des_vertrags() {
        assert_eq!(
            ARBEIT,
            Freigabe {
                maske: 0x0013_01BF,
                flags: 0x03
            }
        );
        assert_eq!(
            PROGRAMM,
            Freigabe {
                maske: 0x0012_00A9,
                flags: 0x03
            }
        );
        assert_eq!(
            ELTERN,
            Freigabe {
                maske: 0x0010_0080,
                flags: 0
            }
        );
        assert_eq!(ELTERN.maske, 0x80 | 0x0010_0000);
        // a parent shows no names: neither FILE_LIST_DIRECTORY (0x1) nor FILE_TRAVERSE (0x20) nor any read or write of data
        assert_eq!(ELTERN.maske & 0x0000_FFFF & !0x80, 0);
        assert_eq!(
            ELTERN_RX_ALT,
            Freigabe {
                maske: 0x0012_00A9,
                flags: 0
            }
        );
        assert_eq!(alter_eintrag(ELTERN), Some(ELTERN_RX_ALT));
        for f in [ARBEIT, PROGRAMM, FENSTER, ELTERN_RX_ALT] {
            assert_eq!(alter_eintrag(f), None, "{f:?}");
        }
    }

    /// A parent that still holds the old RX entry of the SID from a grant before `(RA,S)`: setting takes the old entry out and
    /// puts `(RA,S)` in its place, removing takes out both, and each alone. Entries of another SID and other entries of the same
    /// SID stay. Counter probe: for the work folder an RX entry of the same SID is no old entry and stays.
    #[test]
    fn alter_rx_eintrag_der_elternkette() {
        let s = sid();
        let alt_rx = eintrag(ERLAUBT, 0, 0x0012_00A9, &s);
        let fremd_rx = eintrag(ERLAUBT, 0, 0x0012_00A9, &nutzer());
        let geerbt = eintrag(ERLAUBT, GEERBT, ALLES, &nutzer());
        let l =
            liste_lesen(&acl(&[alt_rx.clone(), fremd_rx.clone(), geerbt.clone()])).expect("form");
        assert!(!steht(&l, &s, ELTERN));
        assert!(!weg(&l, &s, ELTERN));
        assert_eq!(
            entfernen(&l, &s, ARBEIT),
            None,
            "not an old entry of the work folder"
        );

        // setting replaces the old entry
        let nl =
            liste_lesen(&setzen(&l, &s, ELTERN).expect("fits").expect("changed")).expect("form");
        assert!(steht(&nl, &s, ELTERN));
        assert_eq!(nl.eintraege.len(), 3);
        assert_eq!(nl.eintraege[0].roh, fremd_rx);
        let e = &nl.eintraege[1];
        assert_eq!((e.typ, e.flags, e.maske), (ERLAUBT, 0, 0x0010_0080));
        assert_eq!(e.sid.as_ref(), Some(&s));
        assert_eq!(nl.eintraege[2].roh, geerbt);
        assert_eq!(setzen(&nl, &s, ELTERN), Ok(None), "idempotent");

        // the old entry next to the new one (a half finished change): setting takes only the old one out
        let beide = liste_lesen(&acl(&[
            eintrag(ERLAUBT, 0, 0x0010_0080, &s),
            alt_rx.clone(),
        ]))
        .expect("form");
        assert!(hat(&beide, &s, ELTERN) && !steht(&beide, &s, ELTERN));
        let nb = liste_lesen(&setzen(&beide, &s, ELTERN).expect("fits").expect("changed"))
            .expect("form");
        assert_eq!(nb.eintraege.len(), 1);
        assert!(steht(&nb, &s, ELTERN));

        // removing takes out the old entry alone, the new one alone, and both
        for liste in [&l, &nl, &beide] {
            let rest = liste_lesen(&entfernen(liste, &s, ELTERN).expect("changed")).expect("form");
            assert!(weg(&rest, &s, ELTERN));
            assert_eq!(
                rest.eintraege.iter().filter(|e| e.roh == fremd_rx).count(),
                liste.eintraege.iter().filter(|e| e.roh == fremd_rx).count(),
                "the entry of the other SID stays"
            );
            assert_eq!(entfernen(&rest, &s, ELTERN), None, "repeatable");
        }
        let rest = liste_lesen(&entfernen(&l, &s, ELTERN).expect("changed")).expect("form");
        assert_eq!(rest.eintraege.len(), 2);
        assert_eq!(rest.eintraege[0].roh, fremd_rx);
        assert_eq!(rest.eintraege[1].roh, geerbt);

        // the work folder: an RX entry of the same SID without inheritance is not touched by its grant
        let w = liste_lesen(&acl(std::slice::from_ref(&alt_rx))).expect("form");
        let nw =
            liste_lesen(&setzen(&w, &s, ARBEIT).expect("fits").expect("changed")).expect("form");
        assert!(nw.eintraege.iter().any(|e| e.roh == alt_rx));
        let rw = liste_lesen(&entfernen(&nw, &s, ARBEIT).expect("changed")).expect("form");
        assert_eq!(rw.eintraege.len(), 1);
        assert_eq!(rw.eintraege[0].roh, alt_rx);
    }

    /// A step of the plan as a tuple, for short expectations.
    fn kurz(p: &[Schritt]) -> Vec<(&str, Wer, Freigabe)> {
        p.iter().map(|s| (s.pfad.as_str(), s.wer, s.f)).collect()
    }

    /// The parents of the folder of the container (contract, addendum "Vorprobe V1", point 2, table), as the plan lists them
    /// when no other chain shares them: `C:\Users` for the installer, profile, `AppData`, `AppData\Local` and `Packages` for the
    /// capability, `Packages\<Name>` for the container.
    fn container_kette() -> Vec<(&'static str, Wer, Freigabe)> {
        vec![
            (r"C:\Users", Wer::Installer, ELTERN),
            (r"C:\Users\b", Wer::Faehigkeit, ELTERN),
            (r"C:\Users\b\AppData", Wer::Faehigkeit, ELTERN),
            (r"C:\Users\b\AppData\Local", Wer::Faehigkeit, ELTERN),
            (
                r"C:\Users\b\AppData\Local\Packages",
                Wer::Faehigkeit,
                ELTERN,
            ),
            (
                r"C:\Users\b\AppData\Local\Packages\wb.0",
                Wer::Container,
                ELTERN,
            ),
        ]
    }

    /// The folder `Packages` of the person in the examples, the parent of the folder of the profile in [`AC`].
    const PAKETE: &str = r"C:\Users\b\AppData\Local\Packages";

    /// The chain of the container for setting and for taking out (addendum of 12.12.2026 "Freigaben ohne Profil"): a folder of
    /// the container the system names is always the chain; setting without it ends with the error of the system (fail closed);
    /// taking out without it goes on with `Packages`, and without that with no chain of the container.
    #[test]
    fn kette_ohne_profil_nur_beim_entfernen() {
        let os = Err(OHNE_PROFIL);
        for setzen in [true, false] {
            assert_eq!(
                kette_fuer(Ok(AC), Ok(PAKETE), setzen),
                Ok(Kette::Container(AC))
            );
            assert_eq!(
                kette_fuer(Ok(AC), Err(Fehler::Form), setzen),
                Ok(Kette::Container(AC))
            );
        }
        // setting needs the folder of the container, whatever `Packages` is
        assert_eq!(kette_fuer(os, Ok(PAKETE), true), os.map(Kette::Container));
        assert_eq!(
            kette_fuer(os, Err(Fehler::Form), true),
            os.map(Kette::Container)
        );
        // taking out: `Packages`, else none
        assert_eq!(kette_fuer(os, Ok(PAKETE), false), Ok(Kette::Pakete(PAKETE)));
        assert_eq!(kette_fuer(os, Err(Fehler::Form), false), Ok(Kette::Keine));
        // 0x80070002 is the measured answer without a profile; every other error stays one, also when taking out
        assert_eq!(OHNE_PROFIL, Fehler::Os(0x8007_0002_u32.cast_signed()));
        for anders in [
            Fehler::Os(0x8007_0005_u32.cast_signed()),
            Fehler::Os(0x8007_0003_u32.cast_signed()),
            Fehler::Os(-1),
            Fehler::Form,
        ] {
            for setzen in [true, false] {
                assert_eq!(
                    kette_fuer(Err(anders), Ok(PAKETE), setzen),
                    Err(anders),
                    "{anders:?} {setzen}"
                );
            }
        }
    }

    /// The plan with `Packages` in place of the folder of the container is the plan of [`plan`] without the folder of the
    /// container profile (`Packages\<Name>`): the same parents with the same entries, in the same order, also when a program
    /// or a reading folder adds a chain. Without a chain of the container only the other chains stand.
    #[test]
    fn plan_ohne_containerordner() {
        let ohne_profil = |p: &[Schritt]| -> Vec<(String, Wer, Freigabe)> {
            p.iter()
                .filter(|s| s.pfad != r"C:\Users\b\AppData\Local\Packages\wb.0")
                .map(|s| (s.pfad.clone(), s.wer, s.f))
                .collect()
        };
        let lang = |p: &[Schritt]| -> Vec<(String, Wer, Freigabe)> {
            p.iter().map(|s| (s.pfad.clone(), s.wer, s.f)).collect()
        };
        for (a, prog, lese) in [
            (r"C:\P\a", vec![], vec![]),
            (r"C:\P\a", vec![r"D:\W\node"], vec![]),
            (
                r"C:\Users\b\Projekte\x",
                vec![],
                vec![r"C:\Users\b\.config\w"],
            ),
        ] {
            let voll = plan(a, &prog, &lese, AC, &INSTALLER).expect("plan");
            let pakete =
                plan_kette(a, &prog, &lese, Kette::Pakete(PAKETE), &INSTALLER).expect("plan");
            assert_eq!(lang(&pakete), ohne_profil(&voll), "{a}");
            assert!(
                pakete
                    .iter()
                    .any(|s| s.pfad == PAKETE && s.wer == Wer::Faehigkeit),
                "{a}"
            );
            assert_eq!(
                plan_kette(a, &prog, &lese, Kette::Container(AC), &INSTALLER),
                Ok(voll),
                "{a}"
            );
        }
        // no chain of the container: the work folder outside the profile has only its own chain
        let p = plan_kette(r"C:\P\a", &[], &[], Kette::Keine, &INSTALLER).expect("plan");
        assert_eq!(
            kurz(&p),
            vec![
                (r"C:\", Wer::Installer, ELTERN),
                (r"C:\P", Wer::Faehigkeit, ELTERN),
                (r"C:\P\a", Wer::Container, ARBEIT),
            ]
        );
        // `Packages` without the form, and a reading folder in `Packages`, are refused
        assert_eq!(
            plan_kette(r"C:\P\a", &[], &[], Kette::Pakete("Packages"), &INSTALLER),
            Err(Fehler::Form)
        );
        assert_eq!(
            plan_kette(
                r"C:\P\a",
                &[],
                &[r"C:\Users\b\AppData\Local\Packages\x"],
                Kette::Pakete(PAKETE),
                &INSTALLER
            ),
            Err(Fehler::Form)
        );
    }

    /// Each chain alone. The work folder outside the profile: its parents `C:\` (installer) and `C:\P` (capability), then the
    /// chain of the container, then the work folder. A program folder on another drive adds its own chain (`D:\`, `D:\W`); the
    /// chain of the container is the same in every plan.
    #[test]
    fn drei_ketten_einzeln() {
        // the chain of the work folder
        let p = plan(r"C:\P\a", &[], &[], AC, &INSTALLER).expect("plan");
        let mut soll = vec![
            (r"C:\", Wer::Installer, ELTERN),
            (r"C:\P", Wer::Faehigkeit, ELTERN),
        ];
        soll.extend(container_kette());
        soll.push((r"C:\P\a", Wer::Container, ARBEIT));
        assert_eq!(kurz(&p), soll);

        // the chain of a program folder, on another drive: the parents of the work folder first, then its own, which only the
        // program folder needs and which are only checked, as is the program folder
        let p = plan(r"C:\P\a", &[r"D:\W\node"], &[], AC, &INSTALLER).expect("plan");
        let mut soll = vec![
            (r"C:\", Wer::Installer, ELTERN),
            (r"C:\P", Wer::Faehigkeit, ELTERN),
            (r"D:\", Wer::Geprueft, ELTERN),
            (r"D:\W", Wer::Geprueft, ELTERN),
        ];
        soll.extend(container_kette());
        soll.push((r"D:\W\node", Wer::Geprueft, PROGRAMM));
        soll.push((r"C:\P\a", Wer::Container, ARBEIT));
        assert_eq!(kurz(&p), soll);

        // the chain of the container: without it the plan would hold no folder of the profile; counter probe, another folder
        // of the container gives other parents and another folder of the container profile
        let p = plan(r"C:\P\a", &[], &[], r"E:\Pk\wb.1\AC", &INSTALLER).expect("plan");
        assert_eq!(
            kurz(&p),
            vec![
                (r"C:\", Wer::Installer, ELTERN),
                (r"C:\P", Wer::Faehigkeit, ELTERN),
                (r"E:\", Wer::Faehigkeit, ELTERN),
                (r"E:\Pk", Wer::Faehigkeit, ELTERN),
                (r"E:\Pk\wb.1", Wer::Container, ELTERN),
                (r"C:\P\a", Wer::Container, ARBEIT),
            ]
        );
        // without installer folders every parent is one of the capability, except the folder of the container profile
        let p = plan(r"C:\P\a", &[], &[], AC, &[]).expect("plan");
        assert_eq!(
            p.iter().filter(|s| s.wer == Wer::Installer).count(),
            0,
            "no installer folder"
        );
        assert_eq!(p[0], Schritt::neu(r"C:\", Wer::Faehigkeit, ELTERN));
    }

    /// A reading folder (the folder `konfig` of a session in the profile of the person) is written like the work folder, only
    /// with RX: RX with inheritance for the container on itself, `(RA,S)` for the capability on each of its parents, never a
    /// check as for a program folder. The program folder beside it stays checked, with the parents only its chain needs.
    #[test]
    fn ein_leseordner_wird_geschrieben_wie_der_arbeitsordner() {
        const KONFIG: &str = r"C:\Users\b\AppData\Local\agent-workbench\sitzungen\s-1\konfig";
        let p = plan(
            r"C:\Users\b\Projekte\x",
            &[r"C:\Program Files\Werkbank\lib"],
            &[KONFIG],
            AC,
            &INSTALLER,
        )
        .expect("plan");
        assert_eq!(
            kurz(&p),
            vec![
                (r"C:\", Wer::Installer, ELTERN),
                (r"C:\Users", Wer::Installer, ELTERN),
                (r"C:\Users\b", Wer::Faehigkeit, ELTERN),
                (r"C:\Users\b\Projekte", Wer::Faehigkeit, ELTERN),
                (r"C:\Program Files", Wer::Geprueft, ELTERN),
                (r"C:\Program Files\Werkbank", Wer::Geprueft, ELTERN),
                (r"C:\Users\b\AppData", Wer::Faehigkeit, ELTERN),
                (r"C:\Users\b\AppData\Local", Wer::Faehigkeit, ELTERN),
                (
                    r"C:\Users\b\AppData\Local\agent-workbench",
                    Wer::Faehigkeit,
                    ELTERN
                ),
                (
                    r"C:\Users\b\AppData\Local\agent-workbench\sitzungen",
                    Wer::Faehigkeit,
                    ELTERN
                ),
                (
                    r"C:\Users\b\AppData\Local\agent-workbench\sitzungen\s-1",
                    Wer::Faehigkeit,
                    ELTERN
                ),
                (
                    r"C:\Users\b\AppData\Local\Packages",
                    Wer::Faehigkeit,
                    ELTERN
                ),
                (
                    r"C:\Users\b\AppData\Local\Packages\wb.0",
                    Wer::Container,
                    ELTERN
                ),
                (r"C:\Program Files\Werkbank\lib", Wer::Geprueft, PROGRAMM),
                (KONFIG, Wer::Container, LESEN),
                (r"C:\Users\b\Projekte\x", Wer::Container, ARBEIT),
            ]
        );
        // the entry of the reading folder: RX, 0x0012_00A9, with (OI)(CI), written with inheritance like the work folder; by
        // hand from the list the case of the VM expects on `konfig`, (A;OICI;0x1200a9;;;<SID>)
        let k = p.iter().find(|s| s.pfad == KONFIG).expect("konfig");
        assert_eq!((k.f.maske, k.f.flags), (0x0012_00A9, VERERBEN));
        assert!(k.vererbt() && !k.kinder_pruefen(), "{k:?}");
        // a reading folder that is the work folder or a program folder, lies inside one or holds one: refused, fail closed
        for (lese, arbeit) in [
            (r"C:\P\a", r"C:\P\a"),
            (r"c:\p\A", r"C:\P\a"),
            (r"C:\P\a\k", r"C:\P\a"),
            (r"C:\P", r"C:\P\a"),
            (r"C:\W\lib\k", r"C:\P\a"),
            (r"C:\W", r"C:\P\a"),
            ("k", r"C:\P\a"),
            // the folder of the container: holding it, lying inside it, or its profile
            (r"C:\Users\b\AppData\Local", r"C:\P\a"),
            (r"C:\Users\b\AppData\Local\Packages\wb.0", r"C:\P\a"),
            (r"C:\Users\b\AppData\Local\Packages\wb.0\AC\k", r"C:\P\a"),
            // a folder of the installer
            (r"C:\Users", r"C:\P\a"),
        ] {
            assert_eq!(
                plan(arbeit, &[r"C:\W\lib"], &[lese], AC, &INSTALLER).map(|_| ()),
                Err(Fehler::Form),
                "{lese}"
            );
        }
        // the same reading folder twice, also in another spelling, or one inside another: refused like the rest
        let gross = KONFIG.to_uppercase();
        let darin = format!(r"{KONFIG}\x");
        for zweiter in [KONFIG, gross.as_str(), darin.as_str()] {
            assert_eq!(
                plan(r"C:\P\a", &[], &[KONFIG, zweiter], AC, &INSTALLER).map(|_| ()),
                Err(Fehler::Form),
                "{zweiter}"
            );
        }
        assert_eq!(
            plan(r"C:\P\a", &[], &[KONFIG], AC, &INSTALLER).map(|_| ()),
            Ok(())
        );
    }

    /// Shared parents stand once, at their first place, also in another spelling; a parent inside a work or program folder is
    /// left out, since the grant with inheritance passes it. Every parent gets exactly `(RA,S)` without inheritance; only the
    /// work and the program folders hand their entries down.
    #[test]
    fn gemeinsame_eltern_einmal_und_ohne_vererbung() {
        // the work folder in the profile: the chains of work folder and container share `C:\`, `C:\Users` and the profile
        let p = plan(
            r"C:\Users\b\Projekte\x",
            &[r"c:\users\B\AppData\Roaming\npm"],
            &[],
            AC,
            &INSTALLER,
        )
        .expect("plan");
        assert_eq!(
            kurz(&p),
            vec![
                (r"C:\", Wer::Installer, ELTERN),
                (r"C:\Users", Wer::Installer, ELTERN),
                (r"C:\Users\b", Wer::Faehigkeit, ELTERN),
                (r"C:\Users\b\Projekte", Wer::Faehigkeit, ELTERN),
                (r"c:\users\B\AppData", Wer::Faehigkeit, ELTERN),
                (r"c:\users\B\AppData\Roaming", Wer::Geprueft, ELTERN),
                (r"C:\Users\b\AppData\Local", Wer::Faehigkeit, ELTERN),
                (
                    r"C:\Users\b\AppData\Local\Packages",
                    Wer::Faehigkeit,
                    ELTERN
                ),
                (
                    r"C:\Users\b\AppData\Local\Packages\wb.0",
                    Wer::Container,
                    ELTERN
                ),
                (r"c:\users\B\AppData\Roaming\npm", Wer::Geprueft, PROGRAMM),
                (r"C:\Users\b\Projekte\x", Wer::Container, ARBEIT),
            ]
        );
        // no folder twice, under the comparison of the paths
        for (i, a) in p.iter().enumerate() {
            for b in &p[..i] {
                assert!(!winpfad::pfad_gleich(&a.pfad, &b.pfad), "{a:?} {b:?}");
            }
        }
        // every parent: (RA,S), 0x0010_0080, no inheritance; by hand from the contract. Only the work folder is written with
        // inheritance; a program folder is checked with what it hands down and never written.
        for s in &p {
            match s.f {
                f if f == ARBEIT => assert!(s.vererbt() && !s.kinder_pruefen(), "{s:?}"),
                f if f == PROGRAMM => {
                    assert_eq!(s.wer, Wer::Geprueft, "{s:?}");
                    assert!(!s.vererbt() && s.kinder_pruefen(), "{s:?}");
                }
                f => {
                    assert_eq!((f.maske, f.flags), (0x0010_0080, 0), "{s:?}");
                    assert!(!s.vererbt() && !s.kinder_pruefen(), "{s:?}");
                }
            }
        }
        // a program folder inside the work folder: the work folder is no parent of the capability, and stands only as itself
        let p = plan(r"C:\P\a", &[r"C:\P\a\bin\x"], &[], AC, &INSTALLER).expect("plan");
        assert!(
            !p.iter()
                .any(|s| s.f == ELTERN && s.pfad.starts_with(r"C:\P\a"))
        );
        assert_eq!(p.iter().filter(|s| s.pfad == r"C:\P\a").count(), 1);
        assert_eq!(p.iter().filter(|s| s.pfad == r"C:\P").count(), 1);
        // counter probe: the same program folder beside the work folder gets its parent, checked only; the parent it shares
        // with the work folder stays one of the capability
        let p = plan(r"C:\P\a", &[r"C:\P\b\bin\x"], &[], AC, &INSTALLER).expect("plan");
        assert!(
            p.iter()
                .any(|s| s.pfad == r"C:\P\b\bin" && s.wer == Wer::Geprueft)
        );
        assert!(
            p.iter()
                .any(|s| s.pfad == r"C:\P" && s.wer == Wer::Faehigkeit)
        );
        // the installer folders: the folder of the profiles and the root of its drive
        assert_eq!(
            installer_ordner(r"C:\Users"),
            Ok(vec![r"C:\Users".to_owned(), r"C:\".to_owned()])
        );
        assert_eq!(
            installer_ordner(r"D:\Konten\Personen"),
            Ok(vec![r"D:\Konten\Personen".to_owned(), r"D:\".to_owned()])
        );
        assert_eq!(installer_ordner(r"C:\"), Err(Fehler::Form));
        assert_eq!(installer_ordner("Users"), Err(Fehler::Form));
    }

    /// The parents of the project roots that an administrator writes: each parent of a root outside the profile once, nearest
    /// first; never `C:\` or `C:\Users`, never the profile of the person or a folder in it, never a root itself.
    #[test]
    fn wurzel_eltern_ohne_installer_und_profil() {
        let installer: Vec<String> = INSTALLER.iter().map(|s| (*s).to_owned()).collect();
        let profil = r"C:\Users\b";
        assert_eq!(
            wurzel_eltern(&[r"C:\g3\proj\a1"], &installer, profil),
            Ok(vec![r"C:\g3\proj".to_owned(), r"C:\g3".to_owned()])
        );
        // two roots share their parents; another spelling of the same folder counts once
        assert_eq!(
            wurzel_eltern(
                &[r"C:\g3\proj\a", r"c:\G3\PROJ\b", r"C:\x"],
                &installer,
                profil
            ),
            Ok(vec![r"C:\g3\proj".to_owned(), r"C:\g3".to_owned()])
        );
        // a root in the profile of the person: its parents are the person's, the installer's or none
        assert_eq!(
            wurzel_eltern(&[r"C:\Users\b\Projekte\a"], &installer, profil),
            Ok(Vec::new())
        );
        // a folder below the folder of the profiles that is not the profile of the person is written
        assert_eq!(
            wurzel_eltern(&[r"C:\Users\Public\p\a"], &installer, profil),
            Ok(vec![
                r"C:\Users\Public\p".to_owned(),
                r"C:\Users\Public".to_owned()
            ])
        );
        // the root of another drive is no folder of the installer
        assert_eq!(
            wurzel_eltern(&[r"D:\p\a"], &installer, profil),
            Ok(vec![r"D:\p".to_owned(), r"D:\".to_owned()])
        );
        // a profile whose name begins like a parent does not hide it
        assert_eq!(
            wurzel_eltern(&[r"C:\Users\bx\a"], &installer, profil),
            Ok(vec![r"C:\Users\bx".to_owned()])
        );
        assert_eq!(
            wurzel_eltern(&[r"C:\"], &installer, profil),
            Err(Fehler::Form)
        );
        assert_eq!(
            wurzel_eltern(&[r"C:\a"], &installer, "b"),
            Err(Fehler::Form)
        );
        assert_eq!(wurzel_eltern(&[], &installer, profil), Ok(Vec::new()));
    }

    /// The list of one step, set and removed: the new list, read again.
    fn nach(l: &Liste, s: &Schritt, setzen_: bool) -> Liste {
        let neu = schritt_liste(l, s, &sid(), &faehigkeit(), setzen_)
            .expect("fits")
            .expect("changed");
        let nl = liste_lesen(&neu).expect("form");
        assert!(schritt_fertig(&nl, s, &sid(), &faehigkeit(), setzen_));
        assert_eq!(
            schritt_liste(&nl, s, &sid(), &faehigkeit(), setzen_),
            Ok(None),
            "a second call changes nothing"
        );
        nl
    }

    /// A parent of the capability: setting puts exactly one entry `(RA,S)` of the capability in, without inheritance, and takes
    /// the old entries of the container there out (RX and `(RA,S)` per SID); removing takes out only those old entries and
    /// leaves the entry of the capability. Entries of other SIDs and an inherited entry of the capability stay.
    #[test]
    fn eltern_der_faehigkeit_setzen_und_entfernen() {
        let c = sid();
        let k = faehigkeit();
        let schritt = Schritt::neu(r"C:\P", Wer::Faehigkeit, ELTERN);
        let andere_k = Sid::aus_text("S-1-15-3-1024-9-9-9-9-9-9-9-9").expect("form");
        let fremd_k = eintrag(ERLAUBT, 0, 0x0010_0080, &andere_k);
        let geerbt_k = eintrag(ERLAUBT, GEERBT, 0x0010_0080, &k);
        let alt_rx = eintrag(ERLAUBT, 0, 0x0012_00A9, &c);
        let alt_ras = eintrag(ERLAUBT, 0, 0x0010_0080, &c);
        let l = liste_lesen(&acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            alt_rx.clone(),
            fremd_k.clone(),
            alt_ras.clone(),
            geerbt_k.clone(),
        ]))
        .expect("form");
        assert!(!schritt_fertig(&l, &schritt, &c, &k, true));
        let nl = nach(&l, &schritt, true);
        let von_k: Vec<_> = nl
            .eintraege
            .iter()
            .filter(|e| e.sid.as_ref() == Some(&k))
            .collect();
        assert_eq!(von_k.len(), 2, "the own entry and the inherited one");
        let e = von_k.iter().find(|e| e.flags & GEERBT == 0).expect("own");
        assert_eq!((e.typ, e.flags, e.maske), (ERLAUBT, 0, 0x0010_0080));
        assert!(
            !nl.eintraege.iter().any(|e| e.sid.as_ref() == Some(&c)),
            "the old entries of the container are out"
        );
        assert!(
            nl.eintraege.iter().any(|e| e.roh == fremd_k),
            "another capability stays"
        );
        assert!(nl.eintraege.iter().any(|e| e.roh == geerbt_k));
        // the own entry stands in front of the inherited one
        let stelle_e = nl
            .eintraege
            .iter()
            .position(|x| x.roh == e.roh)
            .expect("there");
        let stelle_g = nl
            .eintraege
            .iter()
            .position(|x| x.roh == geerbt_k)
            .expect("there");
        assert!(stelle_e < stelle_g);

        // removing: the entry of the capability stays; with old entries of the container they go
        assert_eq!(schritt_liste(&nl, &schritt, &c, &k, false), Ok(None));
        let mit_alt = liste_lesen(&acl(&[
            eintrag(ERLAUBT, 0, 0x0010_0080, &k),
            alt_rx.clone(),
            alt_ras,
        ]))
        .expect("form");
        let rest = nach(&mit_alt, &schritt, false);
        assert_eq!(rest.eintraege.len(), 1);
        assert_eq!(
            (rest.eintraege[0].sid.as_ref(), rest.eintraege[0].maske),
            (Some(&k), 0x0010_0080)
        );

        // a parent that holds the entry of the capability already is not changed: "nur wenn er fehlt"
        let steht_schon = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, 0x0010_0080, &k)])).expect("form");
        assert_eq!(
            schritt_liste(&steht_schon, &schritt, &c, &k, true),
            Ok(None)
        );
        // counter probes: an entry of the capability with another mask, with inheritance, or a denying one is not the entry
        for anders in [
            eintrag(ERLAUBT, 0, 0x0012_00A9, &k),
            eintrag(ERLAUBT, VERERBEN, 0x0010_0080, &k),
            eintrag(VERBOTEN, 0, 0x0010_0080, &k),
        ] {
            let l = liste_lesen(&acl(std::slice::from_ref(&anders))).expect("form");
            let nl = nach(&l, &schritt, true);
            assert!(nl.eintraege.iter().any(|e| e.roh == anders), "it stays");
            assert_eq!(nl.eintraege.len(), 2);
        }
    }

    /// The folder of the container profile (`Packages\<Name>`) and the grants of the project: set and removed for the container,
    /// and an entry of the capability on the same folder stays when they are removed.
    #[test]
    fn eintraege_des_containers_nur_fuer_den_container() {
        let c = sid();
        let k = faehigkeit();
        let kap = eintrag(ERLAUBT, 0, 0x0010_0080, &k);
        for (schritt, maske, flags) in [
            (
                Schritt::neu(r"C:\Pk\wb.0", Wer::Container, ELTERN),
                0x0010_0080,
                0,
            ),
            (
                Schritt::neu(r"C:\P\a", Wer::Container, ARBEIT),
                0x0013_01BF,
                3,
            ),
        ] {
            let l = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, ALLES, &nutzer()), kap.clone()]))
                .expect("form");
            let nl = nach(&l, &schritt, true);
            let e: Vec<_> = nl
                .eintraege
                .iter()
                .filter(|e| e.sid.as_ref() == Some(&c))
                .collect();
            assert_eq!(e.len(), 1, "{schritt:?}");
            assert_eq!(
                (e[0].typ, e[0].flags, e[0].maske),
                (ERLAUBT, flags, maske),
                "{schritt:?}"
            );
            assert!(
                !nl.eintraege
                    .iter()
                    .any(|e| e.sid.as_ref() == Some(&k) && e.roh != kap)
            );
            let rest = nach(&nl, &schritt, false);
            assert_eq!(
                rest.eintraege, l.eintraege,
                "exactly the old list, with the entry of the capability"
            );
        }
        // the folder of the container profile: an old RX of the container goes out when it is set
        let schritt = Schritt::neu(r"C:\Pk\wb.0", Wer::Container, ELTERN);
        let l = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, 0x0012_00A9, &c)])).expect("form");
        let nl = nach(&l, &schritt, true);
        assert_eq!(nl.eintraege.len(), 1);
        assert_eq!(nl.eintraege[0].maske, 0x0010_0080);
    }

    /// An installer folder: "Lauf starten" never writes the entry of the capability. Setting needs it there (otherwise
    /// `Fehlt`, fail closed) and takes only old entries of the container out; removing too.
    #[test]
    fn installer_ordner_nur_pruefen() {
        let c = sid();
        let k = faehigkeit();
        let schritt = Schritt::neu(r"C:\", Wer::Installer, ELTERN);
        let ohne = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, ALLES, &nutzer())])).expect("form");
        assert_eq!(
            schritt_liste(&ohne, &schritt, &c, &k, true),
            Err(Fehler::Fehlt)
        );
        assert!(!schritt_fertig(&ohne, &schritt, &c, &k, true));
        // removing needs no entry of the capability and changes nothing here
        assert_eq!(schritt_liste(&ohne, &schritt, &c, &k, false), Ok(None));
        assert!(schritt_fertig(&ohne, &schritt, &c, &k, false));
        // with the entry of the installer: nothing to write
        let kap = eintrag(ERLAUBT, 0, 0x0010_0080, &k);
        let mit =
            liste_lesen(&acl(&[eintrag(ERLAUBT, 0, ALLES, &nutzer()), kap.clone()])).expect("form");
        assert_eq!(schritt_liste(&mit, &schritt, &c, &k, true), Ok(None));
        assert!(schritt_fertig(&mit, &schritt, &c, &k, true));
        // an old RX of the container goes out, the entry of the capability stays, in both directions
        let alt =
            liste_lesen(&acl(&[kap.clone(), eintrag(ERLAUBT, 0, 0x0012_00A9, &c)])).expect("form");
        for setzen_ in [true, false] {
            let nl = nach(&alt, &schritt, setzen_);
            assert_eq!(nl.eintraege.len(), 1);
            assert_eq!(nl.eintraege[0].roh, kap);
        }
        // counter probe: the entry of another capability is not the entry of the installer
        let andere = Sid::aus_text("S-1-15-3-1024-9-9-9-9-9-9-9-9").expect("form");
        let falsch = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, 0x0010_0080, &andere)])).expect("form");
        assert_eq!(
            schritt_liste(&falsch, &schritt, &c, &k, true),
            Err(Fehler::Fehlt)
        );
    }

    /// `umbauen` with an entry and entries to take out: the general form of `setzen`; with nothing asked it changes nothing.
    #[test]
    fn umbauen_allgemein() {
        let c = sid();
        let k = faehigkeit();
        let l = liste_lesen(&acl(&[eintrag(ERLAUBT, 0, ALLES, &nutzer())])).expect("form");
        assert_eq!(umbauen(&l, None, &[]), Ok(None));
        assert_eq!(umbauen(&l, None, &[(&c, ELTERN)]), Ok(None));
        let nl = liste_lesen(
            &umbauen(&l, Some((&k, ELTERN)), &[])
                .expect("fits")
                .expect("changed"),
        )
        .expect("form");
        assert!(umgebaut(&nl, Some((&k, ELTERN)), &[]));
        assert!(!umgebaut(&l, Some((&k, ELTERN)), &[]));
        assert_eq!(
            setzen(&l, &c, ELTERN),
            umbauen(&l, Some((&c, ELTERN)), &[(&c, ELTERN_RX_ALT)])
        );
    }

    /// Step 6d writes nothing on a program folder or on a parent that only its chain needs (decision of the orchestrator,
    /// 11.12.2026): such a step leaves every list as it is, set or removed, also with an old entry of the container or a
    /// denial there. `C:\` stays an installer folder, and a parent the work folder shares stays one of the capability. Counter
    /// probe E at the level of the step: the old form of a program folder, a grant of the container, changes the list.
    #[test]
    fn programmordner_nur_pruefen() {
        let c = sid();
        let k = faehigkeit();
        let p = plan(
            r"C:\P\a",
            &[r"D:\W\node", r"C:\Program Files\Wb\bin"],
            &[],
            AC,
            &INSTALLER,
        )
        .expect("plan");
        let geprueft: Vec<_> = p
            .iter()
            .filter(|s| s.wer == Wer::Geprueft)
            .map(|s| (s.pfad.as_str(), s.f))
            .collect();
        assert_eq!(
            geprueft,
            vec![
                (r"D:\", ELTERN),
                (r"D:\W", ELTERN),
                (r"C:\Program Files", ELTERN),
                (r"C:\Program Files\Wb", ELTERN),
                (r"D:\W\node", PROGRAMM),
                (r"C:\Program Files\Wb\bin", PROGRAMM),
            ]
        );
        assert!(
            p.iter()
                .any(|s| s.pfad == r"C:\" && s.wer == Wer::Installer)
        );
        assert!(!p.iter().any(|s| s.f == PROGRAMM && s.wer != Wer::Geprueft));
        let listen = [
            acl(&[eintrag(ERLAUBT, 0, ALLES, &nutzer())]),
            acl(&[eintrag(ERLAUBT, VERERBEN, 0x0012_00A9, &c)]),
            acl(&[
                eintrag(VERBOTEN, VERERBEN, 0x0012_00A9, &c),
                eintrag(ERLAUBT, 0, 0x0010_0080, &c),
                eintrag(ERLAUBT, 0, 0x0012_00A9, &c),
            ]),
        ];
        for s in p.iter().filter(|s| s.wer == Wer::Geprueft) {
            for roh in &listen {
                let l = liste_lesen(roh).expect("form");
                for setzen_ in [true, false] {
                    assert_eq!(schritt_liste(&l, s, &c, &k, setzen_), Ok(None), "{s:?}");
                    assert!(schritt_fertig(&l, s, &c, &k, setzen_), "{s:?}");
                }
            }
        }
        // counter probe E: the old form of the step writes the entry of the container
        let alt = Schritt::neu(r"D:\W\node", Wer::Container, PROGRAMM);
        let l = liste_lesen(&listen[0]).expect("form");
        assert!(matches!(schritt_liste(&l, &alt, &c, &k, true), Ok(Some(_))));
        // and the old form of a parent of only a program folder writes the entry of the capability
        let alt = Schritt::neu(r"D:\W", Wer::Faehigkeit, ELTERN);
        assert!(matches!(schritt_liste(&l, &alt, &c, &k, true), Ok(Some(_))));
    }

    /// The rights the system grants must hold every right of the entry: RX is `FILE_GENERIC_READ` and `FILE_EXECUTE`
    /// (traverse), `(RA,S)` is `FILE_READ_ATTRIBUTES` and `SYNCHRONIZE`. An entry without rights never suffices. Only a program
    /// folder is checked with what it hands down.
    #[test]
    fn reicht_nur_mit_allen_rechten() {
        assert!(reicht(0x0012_00A9, PROGRAMM));
        assert!(reicht(0x001F_01FF, PROGRAMM));
        assert!(!reicht(0x0012_0089, PROGRAMM), "without FILE_EXECUTE");
        assert!(!reicht(0x0000_0020, PROGRAMM), "traverse alone");
        assert!(!reicht(0x0010_0080, PROGRAMM));
        assert!(!reicht(0, PROGRAMM));
        assert!(reicht(0x0010_0080, ELTERN));
        assert!(reicht(0x0012_00A9, ELTERN));
        assert!(!reicht(0x0000_0080, ELTERN), "without SYNCHRONIZE");
        assert!(!reicht(0x0010_0000, ELTERN));
        let leer = Freigabe { maske: 0, flags: 0 };
        assert!(!reicht(u32::MAX, leer));
        assert!(Schritt::neu(r"C:\W", Wer::Geprueft, PROGRAMM).kinder_pruefen());
        assert!(!Schritt::neu(r"C:\W", Wer::Geprueft, ELTERN).kinder_pruefen());
        assert!(!Schritt::neu(r"C:\W", Wer::Container, ARBEIT).kinder_pruefen());
        assert!(!Schritt::neu(r"C:\W", Wer::Container, PROGRAMM).kinder_pruefen());
    }
}

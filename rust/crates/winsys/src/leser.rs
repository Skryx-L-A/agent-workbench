//! Own entries with one reader, without the system (holder contract, section 2.2a, "Rechte der Modellliste"; OPEN 30): the list
//! such an entry gets, the check of the list read back at the handle of the maker, and the judgement of the reader over the list
//! it reads. The module `sys::windows` only hands the built bytes to the system and the read bytes back here.
//!
//! The list of a folder: full access for the own SID, handed down to what is made inside, `(OI)(CI)`; for the reader "read and
//! traverse" on the folder itself; and for the reader "read" handed down to files only, `(OI)(IO)`. The list of a file: full
//! access for the own SID and "read" for the reader. The list is protected and takes nothing from above.

use crate::Fehler;
use crate::liste::{self, ALLES, Art, ERLAUBT, GEERBT, Sicherheit, VERBOTEN, VERERBEN};
use crate::sid::Sid;

/// `FILE_GENERIC_READ`: `FILE_READ_DATA`, `FILE_READ_EA`, `FILE_READ_ATTRIBUTES`, `READ_CONTROL`, `SYNCHRONIZE`.
pub(crate) const LESEN: u32 = 0x0012_0089;
/// `FILE_GENERIC_READ | FILE_GENERIC_EXECUTE` of a folder: list, read the attributes, traverse (`FILE_TRAVERSE`).
pub(crate) const LESEN_DURCHQUEREN: u32 = 0x0012_00A9;
/// `OBJECT_INHERIT_ACE`: files below take the entry.
pub(crate) const DATEIEN_ERBEN: u8 = 0x01;
/// `INHERIT_ONLY_ACE`: the entry is only handed down and does not count for the entry itself.
pub(crate) const NUR_VERERBEN: u8 = 0x08;
/// `CONTAINER_INHERIT_ACE`: folders below take the entry.
pub(crate) const ORDNER_ERBEN: u8 = 0x02;
/// `FILE_ADD_SUBDIRECTORY`: make a folder in the folder.
pub(crate) const ORDNER_ANLEGEN: u32 = 0x0000_0004;
/// "Add a file" (`FILE_ADD_FILE`) on a folder.
pub(crate) const DATEI_ANLEGEN: u32 = 0x0000_0002;
/// "Modify" of `icacls` (`M`): `FILE_GENERIC_READ | FILE_GENERIC_WRITE | FILE_GENERIC_EXECUTE | DELETE`; no
/// `FILE_DELETE_CHILD`, no `WRITE_DAC`, no `WRITE_OWNER`.
pub(crate) const AENDERN: u32 = 0x0013_01BF;

/// Every bit a reader of an own entry with a reader may not hold, on a file and on a folder alike: every right to write data,
/// attributes or extended attributes, to add a file or a folder, to delete the entry or a child, to change list or owner, the
/// system list, and every generic right but reading and executing. So the reader holds nothing but reading and traversing.
const LESER_VERBOTEN: u32 = 0x0000_0002 // FILE_WRITE_DATA, FILE_ADD_FILE
    | 0x0000_0004 // FILE_APPEND_DATA, FILE_ADD_SUBDIRECTORY
    | 0x0000_0010 // FILE_WRITE_EA
    | 0x0000_0040 // FILE_DELETE_CHILD
    | 0x0000_0100 // FILE_WRITE_ATTRIBUTES
    | 0x0001_0000 // DELETE
    | 0x0004_0000 // WRITE_DAC
    | 0x0008_0000 // WRITE_OWNER
    | 0x0100_0000 // ACCESS_SYSTEM_SECURITY
    | 0x0200_0000 // MAXIMUM_ALLOWED
    | 0x1000_0000 // GENERIC_ALL
    | 0x4000_0000; // GENERIC_WRITE

/// What the reader holds on the entry itself: "read and traverse" on a folder, "read" on a file.
fn leser_recht(art: Art) -> u32 {
    match art {
        Art::Datei => LESEN,
        Art::Ordner => LESEN_DURCHQUEREN,
    }
}

/// The entries of an own entry with the reader `leser`, each in its bytes, in the order they stand in the list.
pub(crate) fn eintraege(eigen: &Sid, leser: &Sid, art: Art) -> Vec<Vec<u8>> {
    match art {
        Art::Datei => vec![
            liste::eintrag_bauen(eigen, ALLES, 0),
            liste::eintrag_bauen(leser, LESEN, 0),
        ],
        Art::Ordner => vec![
            liste::eintrag_bauen(eigen, ALLES, VERERBEN),
            liste::eintrag_bauen(leser, LESEN_DURCHQUEREN, 0),
            liste::eintrag_bauen(leser, LESEN, DATEIEN_ERBEN | NUR_VERERBEN),
        ],
    }
}

/// The self-relative descriptor of the creation: owner `eigen`, the protected list of [`eintraege`], no group and no SACL.
pub(crate) fn beschreibung(eigen: &Sid, leser: &Sid, art: Art) -> Vec<u8> {
    liste::geschuetzte_beschreibung(eigen, &eintraege(eigen, leser, art))
}

/// The entries of an own folder whose reader also makes folders in it, each in its bytes, in the order they stand in the list:
/// full access for `eigen` handed down, `(OI)(CI)`; "read and traverse" and "make a folder" for `leser` on the folder itself;
/// "read" for `leser` handed down to files only, `(OI)(IO)`; "Modify" for `leser` handed down to folders only, `(CI)(IO)`. So
/// `leser` makes a folder in it and removes that folder again, and never adds a file to the folder itself, deletes or renames an
/// entry it did not make, or changes a list or an owner.
pub(crate) fn eintraege_mit_unterordnern(eigen: &Sid, leser: &Sid) -> Vec<Vec<u8>> {
    vec![
        liste::eintrag_bauen(eigen, ALLES, VERERBEN),
        liste::eintrag_bauen(leser, LESEN_DURCHQUEREN | ORDNER_ANLEGEN, 0),
        liste::eintrag_bauen(leser, LESEN, DATEIEN_ERBEN | NUR_VERERBEN),
        liste::eintrag_bauen(leser, AENDERN, ORDNER_ERBEN | NUR_VERERBEN),
    ]
}

/// The self-relative descriptor of [`eintraege_mit_unterordnern`]: owner `eigen`, protected, no group and no SACL.
pub(crate) fn beschreibung_mit_unterordnern(eigen: &Sid, leser: &Sid) -> Vec<u8> {
    liste::geschuetzte_beschreibung(eigen, &eintraege_mit_unterordnern(eigen, leser))
}

/// The entries of an own folder in which the reader writes, each in its bytes, in the order they stand in the list: full access
/// for `eigen` handed down, `(OI)(CI)`; "read and traverse", "add a file" and "make a folder" for `leser` on the folder itself;
/// "Modify" for `leser` handed down to files and folders, `(OI)(CI)(IO)`. So `leser` adds files and folders to the folder and
/// changes and removes what it made, and never deletes or renames an entry it did not make (it holds neither `DELETE` on such an
/// entry nor `FILE_DELETE_CHILD` on the folder), or changes a list or an owner. An entry the own user makes in it with a list of
/// its own keeps that list.
pub(crate) fn eintraege_mit_schreiber(eigen: &Sid, leser: &Sid) -> Vec<Vec<u8>> {
    vec![
        liste::eintrag_bauen(eigen, ALLES, VERERBEN),
        liste::eintrag_bauen(leser, LESEN_DURCHQUEREN | DATEI_ANLEGEN | ORDNER_ANLEGEN, 0),
        liste::eintrag_bauen(leser, AENDERN, DATEIEN_ERBEN | ORDNER_ERBEN | NUR_VERERBEN),
    ]
}

/// Where an entry of a tree lies whose lists are written one by one ([`eintraege_baum`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stelle {
    /// The folder at the top.
    Oben,
    /// A folder below.
    Ordner,
    /// A file below.
    Datei,
}

/// The entries of one entry of a tree: without `schreiber` the own user alone with full access (the form of an own entry, handed
/// down by a folder); with one the top as [`eintraege_mit_schreiber`], and below it also "Modify" for the writer on the entry
/// itself, as the top would hand it down to a new entry. The writer never holds `FILE_DELETE_CHILD` on the top, `WRITE_DAC` or
/// `WRITE_OWNER`.
pub(crate) fn eintraege_baum(eigen: &Sid, schreiber: Option<&Sid>, stelle: Stelle) -> Vec<Vec<u8>> {
    let flags = if stelle == Stelle::Datei { 0 } else { VERERBEN };
    match schreiber {
        Some(w) if stelle == Stelle::Oben => eintraege_mit_schreiber(eigen, w),
        _ => std::iter::once(liste::eintrag_bauen(eigen, ALLES, flags))
            .chain(schreiber.map(|w| liste::eintrag_bauen(w, AENDERN, flags)))
            .collect(),
    }
}

/// The self-relative descriptor of [`eintraege_mit_schreiber`]: owner `eigen`, protected, no group and no SACL.
pub(crate) fn beschreibung_mit_schreiber(eigen: &Sid, leser: &Sid) -> Vec<u8> {
    liste::geschuetzte_beschreibung(eigen, &eintraege_mit_schreiber(eigen, leser))
}

/// The check of [`genau`] for a folder of [`eintraege_mit_schreiber`].
///
/// # Errors
/// As [`genau`].
pub(crate) fn genau_mit_schreiber(s: &Sicherheit, eigen: &Sid, leser: &Sid) -> Result<(), Fehler> {
    genau_gegen(s, eigen, leser, &eintraege_mit_schreiber(eigen, leser))
}

/// The check of [`genau`] for a folder of [`eintraege_mit_unterordnern`].
///
/// # Errors
/// As [`genau`].
pub(crate) fn genau_mit_unterordnern(
    s: &Sicherheit,
    eigen: &Sid,
    leser: &Sid,
) -> Result<(), Fehler> {
    genau_gegen(s, eigen, leser, &eintraege_mit_unterordnern(eigen, leser))
}

/// The check of the list read back at the handle of the maker (after the creation and when an existing entry is opened): the
/// owner is `eigen`, the list exists and is protected, and it holds exactly the entries of [`eintraege`], byte for byte and in
/// this order. A reader equal to the own SID is refused.
///
/// # Errors
/// [`Fehler::Form`] when `leser` is `eigen`; [`Fehler::Fremd`] for another owner (also none); [`Fehler::Zurueckgelesen`] for
/// every other difference.
pub(crate) fn genau(s: &Sicherheit, eigen: &Sid, leser: &Sid, art: Art) -> Result<(), Fehler> {
    genau_gegen(s, eigen, leser, &eintraege(eigen, leser, art))
}

/// The check of [`genau`] against the entries `erwartet`.
fn genau_gegen(
    s: &Sicherheit,
    eigen: &Sid,
    leser: &Sid,
    erwartet: &[Vec<u8>],
) -> Result<(), Fehler> {
    if leser == eigen {
        return Err(Fehler::Form);
    }
    if s.besitzer.as_ref() != Some(eigen) {
        return Err(Fehler::Fremd);
    }
    let gleich = s.geschuetzt()
        && s.liste.as_ref().is_some_and(|l| {
            l.eintraege.len() == erwartet.len()
                && l.eintraege.iter().zip(erwartet).all(|(e, w)| e.roh == *w)
        });
    if gleich {
        Ok(())
    } else {
        Err(Fehler::Zurueckgelesen)
    }
}

/// The judgement of the reader over the list of an entry it reads (holder contract, section 2.2a, "Rechte der Modellliste"): the
/// owner is `besitzer` (the SID of the service); the list exists and is protected; no entry is inherited; every entry is an
/// allowing or denying one; every allowing entry names `besitzer` or `leser`; no entry of `leser` holds a right to write, delete
/// or change list or owner, also not one that is only handed down; and one allowing entry of `leser` that counts for the entry
/// itself holds "read" (file) or "read and traverse" (folder). A denying entry only takes away and may name anyone. A reader
/// equal to the owner is refused.
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none) and for a reader equal to the owner; [`Fehler::Offen`] for every other breach.
pub(crate) fn urteil(s: &Sicherheit, besitzer: &Sid, leser: &Sid, art: Art) -> Result<(), Fehler> {
    if s.besitzer.as_ref() != Some(besitzer) || leser == besitzer {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    if !s.geschuetzt() {
        return Err(Fehler::Offen);
    }
    let jeder_gut = liste.eintraege.iter().all(|e| {
        e.flags & GEERBT == 0
            && match (e.typ, e.sid.as_ref()) {
                (VERBOTEN, Some(_)) => true,
                (ERLAUBT, Some(sid)) if sid == leser => e.maske & LESER_VERBOTEN == 0,
                (ERLAUBT, Some(sid)) => sid == besitzer,
                _ => false,
            }
    });
    let recht = leser_recht(art);
    let leser_liest = liste.eintraege.iter().any(|e| {
        e.typ == ERLAUBT
            && e.flags & NUR_VERERBEN == 0
            && e.sid.as_ref() == Some(leser)
            && e.maske & recht == recht
    });
    if jeder_gut && leser_liest {
        Ok(())
    } else {
        Err(Fehler::Offen)
    }
}

/// [`urteil`] over the bytes of a self-relative descriptor as `GetSecurityInfo` gives them.
///
/// # Errors
/// [`Fehler::Offen`] for a descriptor without a whole form, else as [`urteil`].
pub(crate) fn urteil_bytes(
    bytes: &[u8],
    besitzer: &Sid,
    leser: &Sid,
    art: Art,
) -> Result<(), Fehler> {
    urteil(&liste::beschreibung_lesen(bytes)?, besitzer, leser, art)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::SE_DACL_PROTECTED;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};

    /// The SID of a service (`NT SERVICE\...`), the owner of the lists.
    fn dienst() -> Sid {
        Sid::aus_text("S-1-5-80-1-2-3-4-5").expect("form")
    }

    fn lesen(b: &[u8]) -> Sicherheit {
        liste::beschreibung_lesen(b).expect("form")
    }

    /// The proof that the mutants of the mutation gate that put `^` for `|` in `LESER_VERBOTEN` are equivalent: its twelve flags
    /// have no bit in common, so `|` and `^` give the same word (mutants/winsys.liste names this test). A flag that later shares a
    /// bit with another breaks this test.
    #[test]
    fn verbotene_rechte_ohne_gemeinsames_bit() {
        let teile = [
            0x0000_0002_u32,
            0x0000_0004,
            0x0000_0010,
            0x0000_0040,
            0x0000_0100,
            0x0001_0000,
            0x0004_0000,
            0x0008_0000,
            0x0100_0000,
            0x0200_0000,
            0x1000_0000,
            0x4000_0000,
        ];
        assert!(liste::tests::paarweise_disjunkt(&teile));
        assert_eq!(teile.iter().fold(0, |a, b| a | b), LESER_VERBOTEN);
        // the flags of the entries that the own list of a file and of a folder hands down
        assert!(liste::tests::paarweise_disjunkt(&[
            u32::from(DATEIEN_ERBEN),
            u32::from(NUR_VERERBEN)
        ]));
    }

    /// The built descriptor has the owner, the protection and the entries in the order of the contract, with the masks and
    /// flags of the contract: `(A;OICI;FA;;;D)(A;;0x1200a9;;;L)(A;OIIO;FR;;;L)` for a folder, `(A;;FA;;;D)(A;;FR;;;L)` for a file.
    #[test]
    fn form_der_liste() {
        let (d, l) = (dienst(), nutzer());
        let s = lesen(&beschreibung(&d, &l, Art::Ordner));
        assert_eq!(s.besitzer.as_ref(), Some(&d));
        assert!(s.geschuetzt());
        let e = &s.liste.as_ref().expect("list").eintraege;
        let form: Vec<_> = e
            .iter()
            .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
            .collect();
        assert_eq!(
            form,
            vec![
                (ERLAUBT, 0x03, 0x001F_01FF, Some(d.clone())),
                (ERLAUBT, 0x00, 0x0012_00A9, Some(l.clone())),
                (ERLAUBT, 0x09, 0x0012_0089, Some(l.clone())),
            ]
        );
        let s = lesen(&beschreibung(&d, &l, Art::Datei));
        let e = &s.liste.as_ref().expect("list").eintraege;
        let form: Vec<_> = e
            .iter()
            .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
            .collect();
        assert_eq!(
            form,
            vec![
                (ERLAUBT, 0x00, 0x001F_01FF, Some(d.clone())),
                (ERLAUBT, 0x00, 0x0012_0089, Some(l.clone())),
            ]
        );
    }

    /// The list of a folder whose reader makes folders in it: owner, protection and the four entries in this order,
    /// `(A;OICI;FA;;;D)(A;;0x1200ad;;;L)(A;OIIO;FR;;;L)(A;CIIO;0x1301bf;;;L)`. It passes the check of its maker and no other.
    /// Counter probes: the list of a folder of [`beschreibung`] fails this check and this list fails that one; the own SID as
    /// reader is `Form`; another owner is `Fremd`.
    #[test]
    fn form_mit_unterordnern() {
        let (d, l) = (dienst(), nutzer());
        let s = lesen(&beschreibung_mit_unterordnern(&d, &l));
        assert_eq!(s.besitzer.as_ref(), Some(&d));
        assert!(s.geschuetzt());
        let form: Vec<_> = s
            .liste
            .as_ref()
            .expect("list")
            .eintraege
            .iter()
            .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
            .collect();
        assert_eq!(
            form,
            vec![
                (ERLAUBT, 0x03, 0x001F_01FF, Some(d.clone())),
                (ERLAUBT, 0x00, 0x0012_00AD, Some(l.clone())),
                (ERLAUBT, 0x09, 0x0012_0089, Some(l.clone())),
                (ERLAUBT, 0x0A, 0x0013_01BF, Some(l.clone())),
            ]
        );
        assert_eq!(genau_mit_unterordnern(&s, &d, &l), Ok(()));
        assert_eq!(genau(&s, &d, &l, Art::Ordner), Err(Fehler::Zurueckgelesen));
        let alt = lesen(&beschreibung(&d, &l, Art::Ordner));
        assert_eq!(
            genau_mit_unterordnern(&alt, &d, &l),
            Err(Fehler::Zurueckgelesen)
        );
        assert_eq!(genau_mit_unterordnern(&s, &d, &d), Err(Fehler::Form));
        assert_eq!(genau_mit_unterordnern(&s, &l, &d), Err(Fehler::Fremd));
    }

    /// The list of a folder in which the reader writes: owner, protection and the three entries in this order,
    /// `(A;OICI;FA;;;D)(A;;0x1200af;;;L)(A;OICIIO;0x1301bf;;;L)`: no `FILE_DELETE_CHILD` (`0x40`) on the folder and no right on
    /// the list or the owner for the reader. It passes the check of its maker and no other. Counter probes: the lists of
    /// [`beschreibung`] and [`beschreibung_mit_unterordnern`] fail this check and this list fails theirs; the own SID as reader is
    /// `Form`; another owner is `Fremd`.
    #[test]
    fn form_mit_schreiber() {
        let (d, l) = (dienst(), nutzer());
        let s = lesen(&beschreibung_mit_schreiber(&d, &l));
        assert_eq!(s.besitzer.as_ref(), Some(&d));
        assert!(s.geschuetzt());
        let form: Vec<_> = s
            .liste
            .as_ref()
            .expect("list")
            .eintraege
            .iter()
            .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
            .collect();
        assert_eq!(
            form,
            vec![
                (ERLAUBT, 0x03, 0x001F_01FF, Some(d.clone())),
                (ERLAUBT, 0x00, 0x0012_00AF, Some(l.clone())),
                (ERLAUBT, 0x0B, 0x0013_01BF, Some(l.clone())),
            ]
        );
        for (_, _, maske, sid) in &form[1..] {
            assert_eq!(maske & 0x0004_0040, 0, "{sid:?}");
        }
        assert_eq!(genau_mit_schreiber(&s, &d, &l), Ok(()));
        assert_eq!(genau(&s, &d, &l, Art::Ordner), Err(Fehler::Zurueckgelesen));
        assert_eq!(
            genau_mit_unterordnern(&s, &d, &l),
            Err(Fehler::Zurueckgelesen)
        );
        for alt in [
            beschreibung(&d, &l, Art::Ordner),
            beschreibung_mit_unterordnern(&d, &l),
        ] {
            assert_eq!(
                genau_mit_schreiber(&lesen(&alt), &d, &l),
                Err(Fehler::Zurueckgelesen)
            );
        }
        assert_eq!(genau_mit_schreiber(&s, &d, &d), Err(Fehler::Form));
        assert_eq!(genau_mit_schreiber(&s, &l, &d), Err(Fehler::Fremd));
    }

    /// The lists of a tree: with a writer the top has the form of [`eintraege_mit_schreiber`], an entry below "Modify" for the
    /// writer beside the own user; without one only the own user stands in every list. Counter probe: no entry of the writer holds
    /// `WRITE_DAC` or `WRITE_OWNER`, and none on the top itself `DELETE` or `FILE_DELETE_CHILD`.
    #[test]
    fn lists_of_a_tree() {
        let (d, l) = (dienst(), nutzer());
        let form = |schreiber: Option<&Sid>, stelle| -> Vec<(u8, u32, Option<Sid>)> {
            lesen(&liste::geschuetzte_beschreibung(
                &d,
                &eintraege_baum(&d, schreiber, stelle),
            ))
            .liste
            .expect("list")
            .eintraege
            .iter()
            .map(|e| (e.flags, e.maske, e.sid.clone()))
            .collect()
        };
        let (wir, sie) = (Some(d.clone()), Some(l.clone()));
        for (stelle, flags) in [
            (Stelle::Oben, 0x03),
            (Stelle::Ordner, 0x03),
            (Stelle::Datei, 0x00),
        ] {
            assert_eq!(
                form(None, stelle),
                [(flags, 0x001F_01FF, wir.clone())],
                "{stelle:?}"
            );
            for (_, maske, sid) in form(Some(&l), stelle) {
                assert!(sid == wir || maske & 0x000C_0000 == 0, "{stelle:?}");
            }
        }
        assert_eq!(
            eintraege_baum(&d, Some(&l), Stelle::Oben),
            eintraege_mit_schreiber(&d, &l)
        );
        for (flags, maske, sid) in form(Some(&l), Stelle::Oben) {
            assert!(sid == wir || flags & NUR_VERERBEN != 0 || maske & 0x0001_0040 == 0);
        }
        assert_eq!(
            form(Some(&l), Stelle::Ordner),
            [
                (0x03, 0x001F_01FF, wir.clone()),
                (0x03, 0x0013_01BF, sie.clone())
            ]
        );
        assert_eq!(
            form(Some(&l), Stelle::Datei),
            [(0x00, 0x001F_01FF, wir), (0x00, 0x0013_01BF, sie)]
        );
    }

    /// The built list passes the check of the maker and the judgement of the reader, for a folder and a file.
    #[test]
    fn gebaute_liste_besteht_beide_pruefungen() {
        let (d, l) = (dienst(), nutzer());
        for art in [Art::Datei, Art::Ordner] {
            let s = lesen(&beschreibung(&d, &l, art));
            assert_eq!(genau(&s, &d, &l, art), Ok(()), "{art:?}");
            assert_eq!(urteil(&s, &d, &l, art), Ok(()), "{art:?}");
            assert_eq!(
                urteil_bytes(&beschreibung(&d, &l, art), &d, &l, art),
                Ok(())
            );
        }
        // the list of a file does not pass as the list of a folder, and the other way round
        let datei = lesen(&beschreibung(&d, &l, Art::Datei));
        assert_eq!(
            genau(&datei, &d, &l, Art::Ordner),
            Err(Fehler::Zurueckgelesen)
        );
        assert_eq!(urteil(&datei, &d, &l, Art::Ordner), Err(Fehler::Offen));
        let ordner = lesen(&beschreibung(&d, &l, Art::Ordner));
        assert_eq!(
            genau(&ordner, &d, &l, Art::Datei),
            Err(Fehler::Zurueckgelesen)
        );
    }

    /// Counter probes of the check of the maker: another owner, no owner, an unprotected list, no list, another reader, one entry
    /// more, one entry less, the entries in another order, an inherited entry, the reader equal to the own SID, and the own list
    /// without a reader of `eigen_anlegen`.
    #[test]
    fn genau_gegenproben() {
        let (d, l) = (dienst(), nutzer());
        let art = Art::Ordner;
        let soll = eintraege(&d, &l, art);
        let gut = acl(&soll);
        let s = |b: Option<&Sid>, st: u16, a: Option<&[u8]>| lesen(&sd(b, st, a));
        assert_eq!(
            genau(
                &s(Some(&fremd()), SE_DACL_PROTECTED, Some(&gut)),
                &d,
                &l,
                art
            ),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            genau(&s(None, SE_DACL_PROTECTED, Some(&gut)), &d, &l, art),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            genau(&s(Some(&d), 0, Some(&gut)), &d, &l, art),
            Err(Fehler::Zurueckgelesen)
        );
        assert_eq!(
            genau(&s(Some(&d), SE_DACL_PROTECTED, None), &d, &l, art),
            Err(Fehler::Zurueckgelesen)
        );
        assert_eq!(
            genau(
                &s(Some(&d), SE_DACL_PROTECTED, Some(&gut)),
                &d,
                &fremd(),
                art
            ),
            Err(Fehler::Zurueckgelesen)
        );
        let mut mehr = soll.clone();
        mehr.push(eintrag(ERLAUBT, 0, LESEN, &Sid::system()));
        let mut weniger = soll.clone();
        weniger.pop();
        let mut umgestellt = soll.clone();
        umgestellt.swap(1, 2);
        let mut geerbt = soll.clone();
        geerbt[1][1] |= GEERBT;
        let ohne_leser = vec![liste::eintrag_bauen(&d, ALLES, VERERBEN)];
        for f in [mehr, weniger, umgestellt, geerbt, ohne_leser] {
            let falsch = sd(Some(&d), SE_DACL_PROTECTED, Some(&acl(&f)));
            assert_eq!(
                genau(&lesen(&falsch), &d, &l, art),
                Err(Fehler::Zurueckgelesen),
                "{f:?}"
            );
        }
        let selbst = sd(Some(&d), SE_DACL_PROTECTED, Some(&gut));
        assert_eq!(genau(&lesen(&selbst), &d, &d, art), Err(Fehler::Form));
    }

    fn urteil_ueber(
        besitzer: Option<&Sid>,
        st: u16,
        e: &[Vec<u8>],
        art: Art,
    ) -> Result<(), Fehler> {
        urteil_bytes(&sd(besitzer, st, Some(&acl(e))), &dienst(), &nutzer(), art)
    }

    /// The judgement of the reader passes lists other than the built one when they keep the rule: a denying entry of anyone, a
    /// second allowing entry of the owner, a reader with only "read" handed down, and a reader with exactly "read".
    #[test]
    fn urteil_besteht() {
        let (d, l) = (dienst(), nutzer());
        let welt = Sid::aus_text("S-1-1-0").expect("form");
        let p = SE_DACL_PROTECTED;
        let mit = vec![
            eintrag(VERBOTEN, 0, ALLES, &welt),
            eintrag(ERLAUBT, 0, ALLES, &d),
            eintrag(ERLAUBT, VERERBEN, ALLES, &d),
            eintrag(ERLAUBT, 0, LESEN_DURCHQUEREN, &l),
            eintrag(ERLAUBT, DATEIEN_ERBEN | NUR_VERERBEN, LESEN, &l),
        ];
        assert_eq!(urteil_ueber(Some(&d), p, &mit, Art::Ordner), Ok(()));
        let datei = vec![
            eintrag(ERLAUBT, 0, ALLES, &d),
            eintrag(ERLAUBT, 0, LESEN, &l),
        ];
        assert_eq!(urteil_ueber(Some(&d), p, &datei, Art::Datei), Ok(()));
        // the reader without the owner's entry still reads
        let nur_leser = vec![eintrag(ERLAUBT, 0, LESEN, &l)];
        assert_eq!(urteil_ueber(Some(&d), p, &nur_leser, Art::Datei), Ok(()));
    }

    /// Counter probes of the judgement of the reader over owner, list and rights: another owner, no owner, the reader as owner,
    /// no list, a null list, an unprotected list, and every right to write for the reader (also only handed down).
    #[test]
    fn urteil_gegenproben() {
        let (d, l) = (dienst(), nutzer());
        let p = SE_DACL_PROTECTED;
        let gut = eintraege(&d, &l, Art::Ordner);
        assert_eq!(
            urteil_ueber(Some(&fremd()), p, &gut, Art::Ordner),
            Err(Fehler::Fremd)
        );
        assert_eq!(urteil_ueber(None, p, &gut, Art::Ordner), Err(Fehler::Fremd));
        assert_eq!(
            urteil_bytes(&sd(Some(&l), p, Some(&acl(&gut))), &l, &l, Art::Ordner),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            urteil_bytes(&sd(Some(&d), p, None), &d, &l, Art::Ordner),
            Err(Fehler::Offen)
        );
        let mut null_liste = sd(Some(&d), p | 0x0004, None);
        null_liste[16..20].copy_from_slice(&0_u32.to_le_bytes());
        assert_eq!(
            urteil_bytes(&null_liste, &d, &l, Art::Ordner),
            Err(Fehler::Offen)
        );
        assert_eq!(
            urteil_ueber(Some(&d), 0, &gut, Art::Ordner),
            Err(Fehler::Offen)
        );
        for bit in [
            0x0000_0002_u32,
            0x0000_0004,
            0x0000_0010,
            0x0000_0040,
            0x0000_0100,
            0x0001_0000,
            0x0004_0000,
            0x0008_0000,
            0x0100_0000,
            0x0200_0000,
            0x1000_0000,
            0x4000_0000,
            ALLES,
        ] {
            for (i, art) in [(1, Art::Ordner), (2, Art::Ordner), (1, Art::Datei)] {
                let mut e = eintraege(&d, &l, art);
                let alt = eintrag(ERLAUBT, e[i][1], LESEN_DURCHQUEREN | bit, &l);
                e[i] = alt;
                assert_eq!(
                    urteil_ueber(Some(&d), p, &e, art),
                    Err(Fehler::Offen),
                    "{bit:#x} {i} {art:?}"
                );
            }
        }
    }

    /// Counter probes of the judgement of the reader over the entries: one more allowing entry (another user, `SYSTEM`, everyone,
    /// the administrators), an inherited entry (allowing and denying), an entry of an unknown type, the missing reader, a reader
    /// who only holds the rights handed down, a reader with too few rights, and bytes without the form of a descriptor.
    #[test]
    fn urteil_gegenproben_der_eintraege() {
        let (d, l) = (dienst(), nutzer());
        let p = SE_DACL_PROTECTED;
        let gut = eintraege(&d, &l, Art::Ordner);
        let welt = Sid::aus_text("S-1-1-0").expect("form");
        for anderer in [fremd(), Sid::system(), welt.clone(), Sid::administratoren()] {
            let mut e = gut.clone();
            e.push(eintrag(ERLAUBT, 0, LESEN, &anderer));
            assert_eq!(
                urteil_ueber(Some(&d), p, &e, Art::Ordner),
                Err(Fehler::Offen),
                "{anderer:?}"
            );
        }
        let mut geerbt = gut.clone();
        geerbt.push(eintrag(ERLAUBT, GEERBT, LESEN, &l));
        assert_eq!(
            urteil_ueber(Some(&d), p, &geerbt, Art::Ordner),
            Err(Fehler::Offen)
        );
        let mut geerbt_verboten = gut.clone();
        geerbt_verboten.insert(0, eintrag(VERBOTEN, GEERBT, ALLES, &welt));
        assert_eq!(
            urteil_ueber(Some(&d), p, &geerbt_verboten, Art::Ordner),
            Err(Fehler::Offen)
        );
        let mut unbekannt = gut.clone();
        unbekannt.push(eintrag(0x11, 0, LESEN, &l));
        assert_eq!(
            urteil_ueber(Some(&d), p, &unbekannt, Art::Ordner),
            Err(Fehler::Offen)
        );
        let ohne_leser = vec![eintrag(ERLAUBT, VERERBEN, ALLES, &d)];
        assert_eq!(
            urteil_ueber(Some(&d), p, &ohne_leser, Art::Ordner),
            Err(Fehler::Offen)
        );
        let nur_vererbt = vec![
            eintrag(ERLAUBT, VERERBEN, ALLES, &d),
            eintrag(ERLAUBT, DATEIEN_ERBEN | NUR_VERERBEN, LESEN_DURCHQUEREN, &l),
        ];
        assert_eq!(
            urteil_ueber(Some(&d), p, &nur_vererbt, Art::Ordner),
            Err(Fehler::Offen)
        );
        // a folder needs traversing; "read" alone is too little there, enough for a file
        let nur_lesen = vec![
            eintrag(ERLAUBT, 0, ALLES, &d),
            eintrag(ERLAUBT, 0, LESEN, &l),
        ];
        assert_eq!(
            urteil_ueber(Some(&d), p, &nur_lesen, Art::Ordner),
            Err(Fehler::Offen)
        );
        assert_eq!(urteil_ueber(Some(&d), p, &nur_lesen, Art::Datei), Ok(()));
        let zu_wenig = vec![
            eintrag(ERLAUBT, 0, ALLES, &d),
            eintrag(ERLAUBT, 0, 0x0002_0000, &l),
        ];
        assert_eq!(
            urteil_ueber(Some(&d), p, &zu_wenig, Art::Datei),
            Err(Fehler::Offen)
        );
        assert_eq!(
            urteil_bytes(&[1, 0], &d, &l, Art::Datei),
            Err(Fehler::Offen)
        );
    }
}

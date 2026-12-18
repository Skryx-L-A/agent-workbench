//! Entries that the administrators make for one reader, without the system (decision of the orchestrator, 01.12.2026: the program
//! `wb` makes the run folder `%ProgramData%\agent-workbench\lauf\<SID>` of a person as an administrator, and the person opens it with
//! [`crate::verwaltet_oeffnen`]): the list such an entry gets, the check of the list read back at the handle of the maker, and the
//! judgement whether an account is a person. The module `sys::windows` only hands the built bytes to the system and the read bytes
//! back here.
//!
//! The list of a folder, owner the group of the administrators (`O:BA`), protected:
//! `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;<leser>)(A;OIIO;FR;;;<leser>)`. The list of a file:
//! `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<leser>)`. So the reader lists the folder and reads its files, and never writes, deletes or
//! changes a list or an owner.

use crate::Fehler;
use crate::leser::{LESEN, LESEN_DURCHQUEREN};
use crate::liste::{self, ALLES, Art, Sicherheit, VERERBEN};
use crate::sid::Sid;

pub(crate) mod dienst;
pub(crate) mod protokoll;

/// `OBJECT_INHERIT_ACE | INHERIT_ONLY_ACE`: handed down to files only and not counting for the folder itself, `(OI)(IO)`.
const DATEIEN_NUR_VERERBEN: u8 = 0x01 | 0x08;

/// `SidTypeUser` of `SID_NAME_USE`: the account is a user, a person (not a group, an alias, a domain or a well-known account).
pub(crate) const SID_TYPE_USER: i32 = 1;

/// A reader that is the group of the administrators or `SYSTEM` would hold full access through its other entry; it is refused.
///
/// # Errors
/// [`Fehler::Form`] for the administrators and `SYSTEM`.
pub(crate) fn leser_pruefen(leser: &Sid) -> Result<(), Fehler> {
    if *leser == Sid::administratoren() || *leser == Sid::system() {
        Err(Fehler::Form)
    } else {
        Ok(())
    }
}

/// The entries of a file kept by the administrators for the readers `leser`, each in its bytes: the administrators and `SYSTEM` with
/// full access, then every reader in the order of `leser` with reading only. `halter.json` carries this list with two readers
/// (holder contract, section 2.2a): `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)(A;;FR;;;<modellweg>)`.
pub(crate) fn datei_eintraege(leser: &[Sid]) -> Vec<Vec<u8>> {
    let (ba, sy) = (Sid::administratoren(), Sid::system());
    [&ba, &sy]
        .into_iter()
        .map(|s| liste::eintrag_bauen(s, ALLES, 0))
        .chain(leser.iter().map(|l| liste::eintrag_bauen(l, LESEN, 0)))
        .collect()
}

/// The descriptor of the creation of a file with the list of [`datei_eintraege`]: owner the group of the administrators, protected.
pub(crate) fn datei_beschreibung(leser: &[Sid]) -> Vec<u8> {
    liste::geschuetzte_beschreibung(&Sid::administratoren(), &datei_eintraege(leser))
}

/// The check that a file carries exactly the owner and the list of [`datei_beschreibung`]: the owner is the group of the
/// administrators, the list is protected and holds the entries of [`datei_eintraege`], byte for byte and in this order.
///
/// # Errors
/// [`Fehler::Form`] for a reader of [`leser_pruefen`]; [`Fehler::Fremd`] for another owner (also none); [`Fehler::Offen`] for every
/// other difference, also for no reader or one named twice.
pub(crate) fn datei_genau(s: &Sicherheit, leser: &[Sid]) -> Result<(), Fehler> {
    leser.iter().try_for_each(leser_pruefen)?;
    if s.besitzer.as_ref() != Some(&Sid::administratoren()) {
        return Err(Fehler::Fremd);
    }
    let erwartet = datei_eintraege(leser);
    let gleich = s.liste.as_ref().is_some_and(|l| {
        l.eintraege.len() == erwartet.len()
            && l.eintraege.iter().zip(&erwartet).all(|(e, w)| e.roh == *w)
    });
    if !gleich {
        return Err(Fehler::Offen);
    }
    // the protection of the list and the rule for `leser` itself
    liste::verwaltet_pruefen_leser(s, leser, Art::Datei)
}

/// The entries of an entry kept by the administrators for the reader `leser`, each in its bytes, in the order they stand in the
/// list.
pub(crate) fn eintraege(leser: &Sid, art: Art) -> Vec<Vec<u8>> {
    let (ba, sy) = (Sid::administratoren(), Sid::system());
    match art {
        Art::Datei => datei_eintraege(std::slice::from_ref(leser)),
        Art::Ordner => vec![
            liste::eintrag_bauen(&ba, ALLES, VERERBEN),
            liste::eintrag_bauen(&sy, ALLES, VERERBEN),
            liste::eintrag_bauen(leser, LESEN_DURCHQUEREN, 0),
            liste::eintrag_bauen(leser, LESEN, DATEIEN_NUR_VERERBEN),
        ],
    }
}

/// The self-relative descriptor of the creation: owner the group of the administrators, the protected list of [`eintraege`], no
/// group and no SACL.
pub(crate) fn beschreibung(leser: &Sid, art: Art) -> Vec<u8> {
    liste::geschuetzte_beschreibung(&Sid::administratoren(), &eintraege(leser, art))
}

/// The check of the list read back at the handle of the maker: the owner is the group of the administrators, the list exists and
/// is protected, and it holds exactly the entries of [`eintraege`], byte for byte and in this order. The check of the reader
/// ([`liste::verwaltet_pruefen`]) passes as well, so that what is made here is always taken by [`crate::verwaltet_oeffnen`].
///
/// # Errors
/// [`Fehler::Form`] for a reader of [`leser_pruefen`]; [`Fehler::Fremd`] for another owner (also none); [`Fehler::Zurueckgelesen`]
/// for every other difference.
pub(crate) fn genau(s: &Sicherheit, leser: &Sid, art: Art) -> Result<(), Fehler> {
    leser_pruefen(leser)?;
    if s.besitzer.as_ref() != Some(&Sid::administratoren()) {
        return Err(Fehler::Fremd);
    }
    let erwartet = eintraege(leser, art);
    let gleich = s.geschuetzt()
        && s.liste.as_ref().is_some_and(|l| {
            l.eintraege.len() == erwartet.len()
                && l.eintraege.iter().zip(&erwartet).all(|(e, w)| e.roh == *w)
        });
    if gleich && liste::verwaltet_pruefen(s, leser, art).is_ok() {
        Ok(())
    } else {
        Err(Fehler::Zurueckgelesen)
    }
}

/// The SID of an account only when the system names it a user (`SidTypeUser`), the judgement of `konto_person` over what
/// `LookupAccountNameW` gave.
///
/// # Errors
/// [`Fehler::Form`] for every other kind: a group, an alias (such as the administrators), a domain, a well-known account (such as
/// `SYSTEM`), a deleted or unknown account, a computer.
pub(crate) fn person(art: i32, sid: Sid) -> Result<Sid, Fehler> {
    if art == SID_TYPE_USER {
        Ok(sid)
    } else {
        Err(Fehler::Form)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};
    use crate::liste::{
        ERLAUBT, GEERBT, SE_DACL_PROTECTED, VERBOTEN, beschreibung_lesen, verwaltet_pruefen,
    };

    fn lesen(b: &[u8]) -> Sicherheit {
        beschreibung_lesen(b).expect("form")
    }

    /// The proof that the mutant of the mutation gate that puts `^` for `|` in `DATEIEN_NUR_VERERBEN` is equivalent: the two
    /// flags have no bit in common (mutants/winsys.liste names this test), and the word is the one of the own list of `leser`.
    #[test]
    fn dateien_nur_vererben_ohne_gemeinsames_bit() {
        use crate::leser::{DATEIEN_ERBEN, NUR_VERERBEN};
        assert_eq!(DATEIEN_ERBEN & NUR_VERERBEN, 0);
        assert_eq!(DATEIEN_NUR_VERERBEN, DATEIEN_ERBEN | NUR_VERERBEN);
    }

    /// The form of the two lists, as the decision gives them in SDDL: the folder
    /// `O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;L)(A;OIIO;FR;;;L)` and the file
    /// `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;L)`, field by field and at the bytes of the head.
    #[test]
    fn form_der_listen() {
        let (ba, sy, l) = (Sid::administratoren(), Sid::system(), nutzer());
        let form = |art| {
            let s = lesen(&beschreibung(&l, art));
            assert_eq!(s.besitzer.as_ref(), Some(&ba));
            assert!(s.geschuetzt());
            s.liste
                .expect("list")
                .eintraege
                .iter()
                .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            form(Art::Ordner),
            vec![
                (ERLAUBT, 0x03, 0x001F_01FF, Some(ba.clone())),
                (ERLAUBT, 0x03, 0x001F_01FF, Some(sy.clone())),
                (ERLAUBT, 0x00, 0x0012_00A9, Some(l.clone())),
                (ERLAUBT, 0x09, 0x0012_0089, Some(l.clone())),
            ]
        );
        assert_eq!(
            form(Art::Datei),
            vec![
                (ERLAUBT, 0x00, 0x001F_01FF, Some(ba.clone())),
                (ERLAUBT, 0x00, 0x001F_01FF, Some(sy.clone())),
                (ERLAUBT, 0x00, 0x0012_0089, Some(l.clone())),
            ]
        );
        // head: revision 1, control SE_SELF_RELATIVE | SE_DACL_PROTECTED | SE_DACL_PRESENT, the owner right after the head
        let b = beschreibung(&l, Art::Ordner);
        assert_eq!(&b[..4], [1, 0, 0x04, 0x90]);
        assert_eq!(&b[4..8], 20_u32.to_le_bytes());
        assert_eq!(&b[8..16], [0; 8]);
        assert_eq!(&b[20..20 + ba.bytes().len()], ba.bytes());
        assert_eq!(ba.text(), "S-1-5-32-544");
        assert_eq!(sy.text(), "S-1-5-18");
    }

    /// The built lists pass the check of the maker and the judgement of [`verwaltet_pruefen`], which `verwaltet_oeffnen` applies.
    #[test]
    fn gebaute_listen_bestehen_beide_pruefungen() {
        let l = nutzer();
        for art in [Art::Datei, Art::Ordner] {
            let s = lesen(&beschreibung(&l, art));
            assert_eq!(genau(&s, &l, art), Ok(()), "{art:?}");
            assert_eq!(verwaltet_pruefen(&s, &l, art), Ok(()), "{art:?}");
        }
        // the list of a file does not pass as the list of a folder, and the other way round
        let datei = lesen(&beschreibung(&l, Art::Datei));
        assert_eq!(genau(&datei, &l, Art::Ordner), Err(Fehler::Zurueckgelesen));
        let ordner = lesen(&beschreibung(&l, Art::Ordner));
        assert_eq!(genau(&ordner, &l, Art::Datei), Err(Fehler::Zurueckgelesen));
    }

    /// Counter probes: an entry of the person with a right to write (also only handed down), a list without `SYSTEM`, an inherited
    /// entry, another owner (the person, `SYSTEM`, none), an unprotected list, another reader, and the administrators or `SYSTEM`
    /// as the reader. The judgement of `verwaltet_oeffnen` refuses the right to write and the inherited entry; a list without
    /// `SYSTEM` it takes (its rule asks for no entry of `SYSTEM`), so the check of the maker refuses it.
    #[test]
    fn gegenproben() {
        let (ba, sy, l) = (Sid::administratoren(), Sid::system(), nutzer());
        let p = SE_DACL_PROTECTED;
        let ueber = |besitzer: Option<&Sid>, st: u16, e: &[Vec<u8>]| {
            lesen(&sd(besitzer, st, Some(&acl(e))))
        };
        for art in [Art::Datei, Art::Ordner] {
            let soll = eintraege(&l, art);
            let leser_index = 2;
            for bit in [
                0x0002_u32,
                0x0010,
                0x0040,
                0x0100,
                0x0001_0000,
                0x0004_0000,
                0x0008_0000,
                0x1000_0000,
                0x4000_0000,
            ] {
                let mut e = soll.clone();
                let flags = e[leser_index][1];
                e[leser_index] = eintrag(ERLAUBT, flags, LESEN_DURCHQUEREN | bit, &l);
                let s = ueber(Some(&ba), p, &e);
                assert_eq!(
                    verwaltet_pruefen(&s, &l, art),
                    Err(Fehler::Offen),
                    "{bit:#x} {art:?}"
                );
                assert_eq!(
                    genau(&s, &l, art),
                    Err(Fehler::Zurueckgelesen),
                    "{bit:#x} {art:?}"
                );
            }
            let ohne_sy: Vec<_> = soll
                .iter()
                .filter(|e| !e.ends_with(sy.bytes()))
                .cloned()
                .collect();
            assert_eq!(ohne_sy.len(), soll.len() - 1);
            let s = ueber(Some(&ba), p, &ohne_sy);
            assert_eq!(verwaltet_pruefen(&s, &l, art), Ok(()), "{art:?}");
            assert_eq!(genau(&s, &l, art), Err(Fehler::Zurueckgelesen), "{art:?}");
            let mut geerbt = soll.clone();
            geerbt[1][1] |= GEERBT;
            let s = ueber(Some(&ba), p, &geerbt);
            assert_eq!(
                verwaltet_pruefen(&s, &l, art),
                Err(Fehler::Offen),
                "{art:?}"
            );
            assert_eq!(genau(&s, &l, art), Err(Fehler::Zurueckgelesen), "{art:?}");
            let mut mehr = soll.clone();
            mehr.push(eintrag(ERLAUBT, GEERBT, LESEN, &l));
            assert_eq!(
                genau(&ueber(Some(&ba), p, &mehr), &l, art),
                Err(Fehler::Zurueckgelesen)
            );
            // a denying entry after the expected ones passes the judgement of the reader (it only takes away), but it is not the
            // list that was made: the check of the maker wants the same count of entries as well as the same bytes
            let mut zusatz = soll.clone();
            zusatz.push(eintrag(VERBOTEN, 0, LESEN, &fremd()));
            let s = ueber(Some(&ba), p, &zusatz);
            assert_eq!(verwaltet_pruefen(&s, &l, art), Ok(()), "{art:?}");
            assert_eq!(genau(&s, &l, art), Err(Fehler::Zurueckgelesen), "{art:?}");
            let kurz = &soll[..soll.len() - 1];
            assert_eq!(
                genau(&ueber(Some(&ba), p, kurz), &l, art),
                Err(Fehler::Zurueckgelesen),
                "{art:?}"
            );
            for besitzer in [Some(&l), Some(&sy)] {
                assert_eq!(
                    genau(&ueber(besitzer, p, &soll), &l, art),
                    Err(Fehler::Fremd)
                );
            }
            assert_eq!(genau(&ueber(None, p, &soll), &l, art), Err(Fehler::Fremd));
            assert_eq!(
                genau(&ueber(Some(&ba), 0, &soll), &l, art),
                Err(Fehler::Zurueckgelesen)
            );
            assert_eq!(
                genau(&lesen(&sd(Some(&ba), p, None)), &l, art),
                Err(Fehler::Zurueckgelesen)
            );
            let anderer = Sid::aus_text("S-1-5-21-1-2-3-1002").expect("form");
            assert_eq!(
                genau(&ueber(Some(&ba), p, &soll), &anderer, art),
                Err(Fehler::Zurueckgelesen)
            );
            for verwaltung in [&ba, &sy] {
                assert_eq!(
                    genau(&ueber(Some(&ba), p, &soll), verwaltung, art),
                    Err(Fehler::Form)
                );
                assert_eq!(leser_pruefen(verwaltung), Err(Fehler::Form));
            }
        }
        assert_eq!(leser_pruefen(&l), Ok(()));
    }

    /// The list of a file with two readers, field by field: the list of `halter.json` (holder contract, section 2.2a). Counter
    /// probes: the former list with one reader, the readers in the other order, a right more, an entry more, another owner, no
    /// protection, no reader, a reader named twice, and the administrators as a reader.
    #[test]
    fn datei_mit_zwei_lesern_genau() {
        let (ba, sy) = (Sid::administratoren(), Sid::system());
        let zwei = [nutzer(), fremd()];
        let p = SE_DACL_PROTECTED;
        let ueber = |besitzer: Option<&Sid>, st: u16, e: &[Vec<u8>]| {
            lesen(&sd(besitzer, st, Some(&acl(e))))
        };
        let gut = lesen(&datei_beschreibung(&zwei));
        assert_eq!(datei_genau(&gut, &zwei), Ok(()));
        assert_eq!(
            gut.liste
                .as_ref()
                .expect("list")
                .eintraege
                .iter()
                .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
                .collect::<Vec<_>>(),
            vec![
                (ERLAUBT, 0, 0x001F_01FF, Some(ba.clone())),
                (ERLAUBT, 0, 0x001F_01FF, Some(sy.clone())),
                (ERLAUBT, 0, 0x0012_0089, Some(nutzer())),
                (ERLAUBT, 0, 0x0012_0089, Some(fremd())),
            ]
        );
        let einer = lesen(&datei_beschreibung(&zwei[..1]));
        assert_eq!(datei_genau(&einer, &zwei), Err(Fehler::Offen));
        assert_eq!(datei_genau(&gut, &zwei[..1]), Err(Fehler::Offen));
        assert_eq!(datei_genau(&gut, &[fremd(), nutzer()]), Err(Fehler::Offen));
        let soll = datei_eintraege(&zwei);
        let mut mehr_recht = soll.clone();
        mehr_recht[3] = eintrag(ERLAUBT, 0, LESEN | 0x2, &fremd());
        let mut mehr = soll.clone();
        mehr.push(eintrag(VERBOTEN, 0, LESEN, &fremd()));
        for e in [&mehr_recht, &mehr] {
            assert_eq!(
                datei_genau(&ueber(Some(&ba), p, e), &zwei),
                Err(Fehler::Offen)
            );
        }
        assert_eq!(datei_genau(&ueber(Some(&ba), p, &soll), &zwei), Ok(()));
        assert_eq!(
            datei_genau(&ueber(Some(&ba), 0, &soll), &zwei),
            Err(Fehler::Offen)
        );
        for besitzer in [Some(&sy), Some(&zwei[0]), None] {
            assert_eq!(
                datei_genau(&ueber(besitzer, p, &soll), &zwei),
                Err(Fehler::Fremd)
            );
        }
        for schlecht in [vec![], vec![nutzer(), nutzer()]] {
            let s = lesen(&datei_beschreibung(&schlecht));
            assert_eq!(datei_genau(&s, &schlecht), Err(Fehler::Offen));
        }
        assert_eq!(datei_genau(&gut, &[ba]), Err(Fehler::Form));
    }

    /// Only a user is a person: every other kind of `SID_NAME_USE` (group 2, domain 3, alias 4, well-known group 5, deleted 6,
    /// invalid 7, unknown 8, computer 9, label 10, logon session 11) is refused.
    #[test]
    fn nur_ein_nutzer_ist_eine_person() {
        let l = nutzer();
        assert_eq!(person(SID_TYPE_USER, l.clone()), Ok(l.clone()));
        for art in [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, -1] {
            assert_eq!(person(art, l.clone()), Err(Fehler::Form), "{art}");
        }
        assert_eq!(person(5, Sid::system()), Err(Fehler::Form));
        assert_eq!(person(4, Sid::administratoren()), Err(Fehler::Form));
    }
}

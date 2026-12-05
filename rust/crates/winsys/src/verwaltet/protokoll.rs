//! The log folder of a person (package contract, section "Laufordner einer Person", step 5b): `%ProgramData%\agent-workbench\
//! protokoll\<SID>`, next to the run folder `lauf\<SID>`, made by the program `wb` as an administrator in the same elevated run.
//! The person writes the lines of the chain of the core service into it, and so does the service of the model way
//! (`NT SERVICE\wb-modellweg`; decision of the orchestrator on the log folder under Windows, 05.12.2026: the SID of that service
//! is a fixed fourth entry); neither changes its list or its owner; the administrators read the logs. This module holds the one
//! source of the list ([`soll`]), builds from it the descriptor of the creation and the SDDL, and judges the list read back; the
//! module `sys::windows` only hands the bytes to the system and the read bytes back here.
//!
//! The list in SDDL, owner the group of the administrators, group `SYSTEM`, protected, nothing from above:
//! `O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;<person>)(A;OICI;0x1301bf;;;<SID of NT SERVICE\wb-modellweg>)`.
//! The mask `0x1301bf` is "modify" without `WRITE_DAC`, `WRITE_OWNER` and `FILE_DELETE_CHILD`, the same for the person and the
//! service; every entry is handed down to files and folders inside, so a file of the chain gets the same list.

use std::fmt::Write as _;

use crate::Fehler;
use crate::liste::{self, ALLES, Sicherheit, VERERBEN};
use crate::sid::Sid;
use crate::verwaltet::dienst::{MODELLWEG_DIENST, dienst_sid};

/// "Modify" without `WRITE_DAC`, `WRITE_OWNER` and `FILE_DELETE_CHILD`: `SYNCHRONIZE | READ_CONTROL | DELETE` and the rights to
/// read and write data, attributes and extended attributes and to traverse.
pub(crate) const AENDERN: u32 = 0x0013_01BF;

/// The SID of the service that writes into the log folder besides the person: `NT SERVICE\wb-modellweg`.
pub(crate) fn dienst() -> Sid {
    dienst_sid(MODELLWEG_DIENST)
}

/// The one source of the list: each entry as its SID and its mask, in the order they stand in the list (the administrators,
/// `SYSTEM`, the person, the service). Every entry is allowing and handed down (`OICI`).
fn soll(person: &Sid) -> [(Sid, u32); 4] {
    [
        (Sid::administratoren(), ALLES),
        (Sid::system(), ALLES),
        (person.clone(), AENDERN),
        (dienst(), AENDERN),
    ]
}

/// The person is no account of the administrators ([`super::leser_pruefen`]) and not the service.
///
/// # Errors
/// [`Fehler::Form`] for each of these.
pub(crate) fn person_pruefen(person: &Sid) -> Result<(), Fehler> {
    super::leser_pruefen(person)?;
    if *person == dienst() {
        Err(Fehler::Form)
    } else {
        Ok(())
    }
}

/// The entries of the log folder, each in its bytes, built from [`soll`].
pub(crate) fn eintraege(person: &Sid) -> Vec<Vec<u8>> {
    soll(person)
        .iter()
        .map(|(sid, maske)| liste::eintrag_bauen(sid, *maske, VERERBEN))
        .collect()
}

/// The list in SDDL, built from [`soll`]: the administrators as `BA`, `SYSTEM` as `SY`, every other SID in its text; full access
/// as `FA`, every other mask in hexadecimal.
pub(crate) fn sddl(person: &Sid) -> String {
    let (ba, sy) = (Sid::administratoren(), Sid::system());
    let mut s = String::from("O:BAG:SYD:P");
    for (sid, maske) in soll(person) {
        let recht = if maske == ALLES {
            "FA".to_owned()
        } else {
            format!("{maske:#x}")
        };
        let wer = if sid == ba {
            "BA".to_owned()
        } else if sid == sy {
            "SY".to_owned()
        } else {
            sid.text()
        };
        // writing into a String cannot fail
        let _ = write!(s, "(A;OICI;{recht};;;{wer})");
    }
    s
}

/// The self-relative descriptor of the creation: owner the group of the administrators, the protected list of [`eintraege`], the
/// group `SYSTEM` after the list, no SACL.
pub(crate) fn beschreibung(person: &Sid) -> Vec<u8> {
    let mut sd = liste::geschuetzte_beschreibung(&Sid::administratoren(), &eintraege(person));
    let gruppe = u32::try_from(sd.len()).unwrap_or(0);
    sd[8..12].copy_from_slice(&gruppe.to_le_bytes());
    sd.extend_from_slice(Sid::system().bytes());
    sd
}

/// The check of the list of an existing log folder, as the person or the service opens it: the person passes
/// [`person_pruefen`], the owner is the group of the administrators, the list exists and is protected, and it holds exactly the
/// entries of [`eintraege`], byte for byte and in this order (nothing inherited, nothing more, nothing less).
///
/// # Errors
/// [`Fehler::Form`] from [`person_pruefen`]; [`Fehler::Fremd`] for another owner (also none, also `SYSTEM`); [`Fehler::Offen`]
/// for every other difference.
pub(crate) fn pruefen(s: &Sicherheit, person: &Sid) -> Result<(), Fehler> {
    person_pruefen(person)?;
    if s.besitzer.as_ref() != Some(&Sid::administratoren()) {
        return Err(Fehler::Fremd);
    }
    let erwartet = eintraege(person);
    let gleich = s.geschuetzt()
        && s.liste.as_ref().is_some_and(|l| {
            l.eintraege.len() == erwartet.len()
                && l.eintraege.iter().zip(&erwartet).all(|(e, w)| e.roh == *w)
        });
    if gleich { Ok(()) } else { Err(Fehler::Offen) }
}

/// The check of the list read back at the handle of the maker: [`pruefen`], with every difference of the list named
/// [`Fehler::Zurueckgelesen`].
///
/// # Errors
/// [`Fehler::Form`] and [`Fehler::Fremd`] as [`pruefen`]; [`Fehler::Zurueckgelesen`] for every other difference.
pub(crate) fn genau(s: &Sicherheit, person: &Sid) -> Result<(), Fehler> {
    match pruefen(s, person) {
        Err(Fehler::Offen) => Err(Fehler::Zurueckgelesen),
        r => r,
    }
}

// ---- Files of the chain in the log folder (decision of the orchestrator, 05.12.2026, gate 3) ----------------------------------

/// The longest name of a file of the chain, in UTF-16 units (the limit of one component on NTFS).
const NAME_MAX: usize = 255;

/// The name of a file of the chain in the log folder: one component, not empty, at most 255 UTF-16 units, without a separator
/// (`\`, `/`), without `:` (no alternate data stream), without `..`, without the characters Windows refuses in a name
/// (`* ? " < > |` and the control characters below 0x20), and not ending in `.` or a space (Windows would drop them, so the
/// name would open another file than it says).
///
/// # Errors
/// [`Fehler::Form`] for every other name.
pub(crate) fn datei_name_pruefen(name: &str) -> Result<(), Fehler> {
    let verboten = |c: char| {
        matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || u32::from(c) < 0x20
    };
    let gut = !name.is_empty()
        && name.encode_utf16().count() <= NAME_MAX
        && !name.contains("..")
        && !name.chars().any(verboten)
        && !name.ends_with(['.', ' ']);
    if gut { Ok(()) } else { Err(Fehler::Form) }
}

/// The person of the log folder `ordnerpfad` (`…\protokoll\<SID>`): the SID in the text of its last component, checked with
/// [`person_pruefen`].
///
/// # Errors
/// [`Fehler::Form`] for a path that is no UTF-8, whose last component is no SID, or whose SID is no person of [`person_pruefen`].
pub(crate) fn person_aus_ordner(ordnerpfad: &std::path::Path) -> Result<Sid, Fehler> {
    let text = ordnerpfad.to_str().ok_or(Fehler::Form)?;
    let letzte = text.rsplit(['\\', '/']).next().unwrap_or_default();
    let person = Sid::aus_text(letzte)?;
    person_pruefen(&person)?;
    Ok(person)
}

/// The path of the file `name` in the log folder `ordnerpfad` and the person of the folder, after [`datei_name_pruefen`] and
/// [`person_aus_ordner`]. The two are joined with `\` in their text, the separator of Windows, on every system, so that the
/// check of the form of the path gives the same answer everywhere.
///
/// # Errors
/// [`Fehler::Form`] from the two checks.
pub(crate) fn datei_pfad(
    ordnerpfad: &std::path::Path,
    name: &str,
) -> Result<(std::path::PathBuf, Sid), Fehler> {
    datei_name_pruefen(name)?;
    let person = person_aus_ordner(ordnerpfad)?;
    let text = ordnerpfad.to_str().ok_or(Fehler::Form)?;
    Ok((std::path::PathBuf::from(format!(r"{text}\{name}")), person))
}

/// The entries a file of the log folder takes from it, each in its bytes, built from [`soll`]: the four entries of the folder,
/// each with `INHERITED_ACE` alone (a file hands nothing down), with the same masks.
pub(crate) fn datei_eintraege(person: &Sid) -> Vec<Vec<u8>> {
    soll(person)
        .iter()
        .map(|(sid, maske)| liste::eintrag_bauen(sid, *maske, liste::GEERBT))
        .collect()
}

/// The check of a file of the chain at its open handle: its owner is the person, the service, the administrators or `SYSTEM`
/// (whoever of them made it), and its list is exactly the one it inherits from the log folder: not protected, the four entries
/// of [`datei_eintraege`] byte for byte and in this order, nothing more. A file whose list was set by hand (also with the same
/// rights) fails.
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none); [`Fehler::Offen`] for every other difference.
pub(crate) fn datei_pruefen(s: &Sicherheit, person: &Sid) -> Result<(), Fehler> {
    let besitzer_gut = s.besitzer.as_ref().is_some_and(|b| {
        *b == *person || *b == dienst() || *b == Sid::administratoren() || *b == Sid::system()
    });
    if !besitzer_gut {
        return Err(Fehler::Fremd);
    }
    let erwartet = datei_eintraege(person);
    let gleich = !s.geschuetzt()
        && s.liste.as_ref().is_some_and(|l| {
            l.eintraege.len() == erwartet.len()
                && l.eintraege.iter().zip(&erwartet).all(|(e, w)| e.roh == *w)
        });
    if gleich { Ok(()) } else { Err(Fehler::Offen) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};
    use crate::liste::{ERLAUBT, GEERBT, SE_DACL_PROTECTED, VERBOTEN, beschreibung_lesen};

    fn lesen(b: &[u8]) -> Sicherheit {
        beschreibung_lesen(b).expect("form")
    }

    /// The SDDL word for word as the decision gives it (gate 1), with the SID of the person of the tests and that of
    /// `NT SERVICE\wb-modellweg`.
    #[test]
    fn sddl_wortgleich() {
        assert_eq!(
            sddl(&nutzer()),
            "O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;S-1-5-21-1-2-3-1001)\
             (A;OICI;0x1301bf;;;S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873)"
        );
        assert_eq!(
            dienst().text(),
            "S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873"
        );
    }

    /// The bytes say what the SDDL says: field by field, and the head with owner, group and list at their bytes.
    #[test]
    fn form_der_liste() {
        let (ba, sy, l, d) = (Sid::administratoren(), Sid::system(), nutzer(), dienst());
        let b = beschreibung(&l);
        let s = lesen(&b);
        assert_eq!(s.besitzer.as_ref(), Some(&ba));
        assert!(s.geschuetzt());
        assert_eq!(
            s.liste
                .expect("list")
                .eintraege
                .iter()
                .map(|e| (e.typ, e.flags, e.maske, e.sid.clone()))
                .collect::<Vec<_>>(),
            vec![
                (ERLAUBT, 0x03, 0x001F_01FF, Some(ba.clone())),
                (ERLAUBT, 0x03, 0x001F_01FF, Some(sy.clone())),
                (ERLAUBT, 0x03, 0x0013_01BF, Some(l.clone())),
                (ERLAUBT, 0x03, 0x0013_01BF, Some(d.clone())),
            ]
        );
        // "modify" without WRITE_DAC (0x40000), WRITE_OWNER (0x80000) and FILE_DELETE_CHILD (0x40), with DELETE (0x10000)
        assert_eq!(AENDERN & 0x000C_0040, 0);
        assert_eq!(AENDERN & 0x0001_0000, 0x0001_0000);
        // head: revision 1, control SE_SELF_RELATIVE | SE_DACL_PROTECTED | SE_DACL_PRESENT, owner right after the head, no SACL,
        // the list after the owner, the group SYSTEM at the end
        assert_eq!(&b[..4], [1, 0, 0x04, 0x90]);
        assert_eq!(&b[4..8], 20_u32.to_le_bytes());
        assert_eq!(&b[12..16], [0; 4]);
        assert_eq!(&b[20..20 + ba.bytes().len()], ba.bytes());
        let dacl = 20 + ba.bytes().len();
        assert_eq!(&b[16..20], u32::try_from(dacl).expect("size").to_le_bytes());
        let gruppe = b.len() - sy.bytes().len();
        assert_eq!(
            &b[8..12],
            u32::try_from(gruppe).expect("size").to_le_bytes()
        );
        assert_eq!(&b[gruppe..], sy.bytes());
        // every part starts at a DWORD boundary, as the system reads a self-relative descriptor
        assert_eq!(dacl % 4, 0);
        assert_eq!(gruppe % 4, 0);
        assert_eq!(ba.text(), "S-1-5-32-544");
        assert_eq!(sy.text(), "S-1-5-18");
    }

    /// The built list passes both checks; so does the same list built over the test helpers.
    #[test]
    fn gebaute_liste_besteht() {
        let (ba, sy, l, d) = (Sid::administratoren(), Sid::system(), nutzer(), dienst());
        let s = lesen(&beschreibung(&l));
        assert_eq!(pruefen(&s, &l), Ok(()));
        assert_eq!(genau(&s, &l), Ok(()));
        let von_hand = [
            eintrag(ERLAUBT, 0x03, 0x001F_01FF, &ba),
            eintrag(ERLAUBT, 0x03, 0x001F_01FF, &sy),
            eintrag(ERLAUBT, 0x03, 0x0013_01BF, &l),
            eintrag(ERLAUBT, 0x03, 0x0013_01BF, &d),
        ];
        let s = lesen(&sd(Some(&ba), SE_DACL_PROTECTED, Some(&acl(&von_hand))));
        assert_eq!(pruefen(&s, &l), Ok(()));
        assert_eq!(genau(&s, &l), Ok(()));
    }

    /// Counter probes: every swap of two entries and a rotation, each missing entry (also the fourth), one entry more (also a
    /// denying one and a second one of the service), an entry of the person or of the service with another mask (with
    /// `WRITE_DAC`, `WRITE_OWNER`, `FILE_DELETE_CHILD`, full access, only reading), other flags or inherited, an inherited entry of
    /// the administrators, the service under another SID (another service, a user), another person, an unprotected list, no list,
    /// another owner (the person, `SYSTEM`, none). Each is refused by the check of an existing folder (`Offen`) and by the check
    /// of the maker (`Zurueckgelesen`), or with `Fremd` for the owner.
    #[test]
    fn gegenproben() {
        let (ba, sy, l, d) = (Sid::administratoren(), Sid::system(), nutzer(), dienst());
        let p = SE_DACL_PROTECTED;
        let ueber = |besitzer: Option<&Sid>, st: u16, e: &[Vec<u8>]| {
            lesen(&sd(besitzer, st, Some(&acl(e))))
        };
        let rot = |s: &Sicherheit, was: &str| {
            assert_eq!(pruefen(s, &l), Err(Fehler::Offen), "{was}");
            assert_eq!(genau(s, &l), Err(Fehler::Zurueckgelesen), "{was}");
        };
        let soll = eintraege(&l);
        assert_eq!(soll.len(), 4);
        for a in 0..4 {
            for b in a + 1..4 {
                let mut e = soll.clone();
                e.swap(a, b);
                rot(&ueber(Some(&ba), p, &e), &format!("swap {a}{b}"));
            }
        }
        let mut kreis = soll.clone();
        kreis.rotate_left(1);
        rot(&ueber(Some(&ba), p, &kreis), "rotated");
        for weg in 0..4 {
            let mut e = soll.clone();
            e.remove(weg);
            rot(&ueber(Some(&ba), p, &e), &format!("without {weg}"));
        }
        for mehr in [
            eintrag(ERLAUBT, 0, 0x0012_0089, &l),
            eintrag(VERBOTEN, 0, 0x0004_0000, &l),
            eintrag(ERLAUBT, VERERBEN, AENDERN, &d),
            eintrag(ERLAUBT, VERERBEN, AENDERN, &fremd()),
        ] {
            let mut e = soll.clone();
            e.push(mehr);
            rot(&ueber(Some(&ba), p, &e), "one more");
        }
        for (i, wer) in [(2, &l), (3, &d)] {
            for (maske, flags) in [
                (AENDERN | 0x0004_0000, VERERBEN),
                (AENDERN | 0x0008_0000, VERERBEN),
                (AENDERN | 0x0000_0040, VERERBEN),
                (ALLES, VERERBEN),
                (0x0012_00A9, VERERBEN),
                (AENDERN, 0),
                (AENDERN, 0x01),
                (AENDERN, 0x02),
                (AENDERN, VERERBEN | 0x08),
                (AENDERN, VERERBEN | GEERBT),
            ] {
                let mut e = soll.clone();
                e[i] = eintrag(ERLAUBT, flags, maske, wer);
                rot(
                    &ueber(Some(&ba), p, &e),
                    &format!("{i} {maske:#x} {flags:#x}"),
                );
            }
        }
        for andere in [
            dienst_sid("wb-halter"),
            dienst_sid("wb-modellweg2"),
            fremd(),
        ] {
            let mut e = soll.clone();
            e[3] = eintrag(ERLAUBT, VERERBEN, AENDERN, &andere);
            rot(&ueber(Some(&ba), p, &e), &format!("service {andere:?}"));
        }
        let mut geerbt = soll.clone();
        geerbt[0][1] |= GEERBT;
        rot(&ueber(Some(&ba), p, &geerbt), "inherited");
        let s = ueber(Some(&ba), p, &soll);
        assert_eq!(pruefen(&s, &fremd()), Err(Fehler::Offen));
        assert_eq!(genau(&s, &fremd()), Err(Fehler::Zurueckgelesen));
        rot(&ueber(Some(&ba), 0, &soll), "unprotected");
        rot(&lesen(&sd(Some(&ba), p, None)), "no list");
        for besitzer in [Some(&l), Some(&sy), Some(&d), None] {
            let s = ueber(besitzer, p, &soll);
            assert_eq!(pruefen(&s, &l), Err(Fehler::Fremd), "{besitzer:?}");
            assert_eq!(genau(&s, &l), Err(Fehler::Fremd), "{besitzer:?}");
        }
    }

    /// The person: the administrators, `SYSTEM` and the service are `Form`, in both checks, before the list is looked at.
    #[test]
    fn person() {
        let (ba, sy, l, d) = (Sid::administratoren(), Sid::system(), nutzer(), dienst());
        assert_eq!(person_pruefen(&l), Ok(()));
        let s = lesen(&beschreibung(&l));
        for falsch in [&ba, &sy, &d] {
            assert_eq!(person_pruefen(falsch), Err(Fehler::Form));
            assert_eq!(pruefen(&s, falsch), Err(Fehler::Form));
            assert_eq!(genau(&s, falsch), Err(Fehler::Form));
        }
    }

    /// Names of files of the chain: the names of the contract pass; a separator, a stream, `..`, a character Windows refuses, a
    /// trailing dot or space, an empty and an overlong name are `Form`.
    #[test]
    fn datei_namen() {
        for gut in [
            "gateway-2026-12.jsonl",
            "vorgabe.anker.jsonl",
            "a",
            "a.b.c",
            ".versteckt",
            "ä-ö",
            &"x".repeat(255),
        ] {
            assert_eq!(datei_name_pruefen(gut), Ok(()), "{gut:?}");
        }
        for schlecht in [
            "",
            ".",
            "..",
            "a..b",
            r"..\a",
            r"a\b",
            "a/b",
            "a:strom",
            "a*",
            "a?",
            "a\"",
            "a<",
            "a>",
            "a|",
            "a\0",
            "a\n",
            "a\u{1f}",
            "a.",
            "a ",
            &"x".repeat(256),
        ] {
            assert_eq!(
                datei_name_pruefen(schlecht),
                Err(Fehler::Form),
                "{schlecht:?}"
            );
        }
        // the limit counts UTF-16 units: 128 characters outside the BMP are 256 units
        assert_eq!(datei_name_pruefen(&"\u{1F600}".repeat(127)), Ok(()));
        assert_eq!(
            datei_name_pruefen(&"\u{1F600}".repeat(128)),
            Err(Fehler::Form)
        );
    }

    /// The person comes from the last component of the folder; a folder whose name is no SID, or the SID of the administrators,
    /// `SYSTEM` or the service, is `Form`.
    #[test]
    fn person_aus_dem_ordner() {
        let l = nutzer();
        let ordner = |sid: &str| {
            std::path::PathBuf::from(format!(r"C:\ProgramData\agent-workbench\protokoll\{sid}"))
        };
        assert_eq!(person_aus_ordner(&ordner(&l.text())), Ok(l.clone()));
        assert_eq!(
            person_aus_ordner(std::path::Path::new("C:/x/S-1-5-21-1-2-3-1001")),
            Ok(l)
        );
        for falsch in [
            "protokoll".to_owned(),
            String::new(),
            "S-1-5-21-1-2-3-1001-".to_owned(),
            Sid::administratoren().text(),
            Sid::system().text(),
            dienst().text(),
        ] {
            assert_eq!(
                person_aus_ordner(&ordner(&falsch)),
                Err(Fehler::Form),
                "{falsch:?}"
            );
        }
    }

    /// The path of a file joins with `\` on every system and returns the person; a bad name or folder is `Form`.
    #[test]
    fn datei_pfad_mit_backslash() {
        let o =
            std::path::Path::new(r"C:\ProgramData\agent-workbench\protokoll\S-1-5-21-1-2-3-1001");
        let (pfad, person) = datei_pfad(o, "gateway-2026-12.jsonl").expect("path");
        assert_eq!(
            pfad.to_str(),
            Some(
                r"C:\ProgramData\agent-workbench\protokoll\S-1-5-21-1-2-3-1001\gateway-2026-12.jsonl"
            )
        );
        assert_eq!(person, nutzer());
        assert_eq!(datei_pfad(o, "a:b").err(), Some(Fehler::Form));
        assert_eq!(
            datei_pfad(std::path::Path::new(r"C:\x\protokoll"), "a").err(),
            Some(Fehler::Form)
        );
    }

    /// The list of a file as it inherits it from the folder passes, with each of the four owners; another owner is `Fremd`; a
    /// list set by hand with the same entries (not inherited, or protected), the list of the folder itself, a missing or
    /// another entry, another order, one more entry and no list are `Offen`.
    #[test]
    fn datei_liste() {
        let (ba, sy, l, d) = (Sid::administratoren(), Sid::system(), nutzer(), dienst());
        let ueber = |besitzer: Option<&Sid>, st: u16, e: &[Vec<u8>]| {
            lesen(&sd(besitzer, st, Some(&acl(e))))
        };
        let soll = datei_eintraege(&l);
        assert_eq!(
            soll.iter()
                .map(|e| (e[0], e[1], u32::from_le_bytes([e[4], e[5], e[6], e[7]])))
                .collect::<Vec<_>>(),
            vec![
                (ERLAUBT, GEERBT, 0x001F_01FF),
                (ERLAUBT, GEERBT, 0x001F_01FF),
                (ERLAUBT, GEERBT, 0x0013_01BF),
                (ERLAUBT, GEERBT, 0x0013_01BF),
            ]
        );
        for besitzer in [&l, &d, &ba, &sy] {
            assert_eq!(datei_pruefen(&ueber(Some(besitzer), 0, &soll), &l), Ok(()));
        }
        for besitzer in [Some(&fremd()), None] {
            assert_eq!(
                datei_pruefen(&ueber(besitzer, 0, &soll), &l),
                Err(Fehler::Fremd)
            );
        }
        let offen = |s: &Sicherheit, was: &str| {
            assert_eq!(datei_pruefen(s, &l), Err(Fehler::Offen), "{was}");
        };
        offen(&ueber(Some(&l), SE_DACL_PROTECTED, &soll), "protected");
        offen(&ueber(Some(&l), 0, &eintraege(&l)), "list of the folder");
        let von_hand: Vec<_> = soll
            .iter()
            .map(|e| {
                let mut e = e.clone();
                e[1] = 0;
                e
            })
            .collect();
        offen(&ueber(Some(&l), 0, &von_hand), "not inherited");
        for weg in 0..4 {
            let mut e = soll.clone();
            e.remove(weg);
            offen(&ueber(Some(&l), 0, &e), &format!("without {weg}"));
        }
        let mut e = soll.clone();
        e.swap(2, 3);
        offen(&ueber(Some(&l), 0, &e), "order");
        let mut e = soll.clone();
        e.push(eintrag(ERLAUBT, GEERBT, 0x0012_0089, &fremd()));
        offen(&ueber(Some(&l), 0, &e), "one more");
        let mut e = soll.clone();
        e[3] = eintrag(ERLAUBT, GEERBT, AENDERN, &fremd());
        offen(&ueber(Some(&l), 0, &e), "other service");
        let mut e = soll.clone();
        e[2] = eintrag(ERLAUBT, GEERBT, AENDERN | 0x0004_0000, &l);
        offen(&ueber(Some(&l), 0, &e), "WRITE_DAC");
        offen(&lesen(&sd(Some(&l), 0, None)), "no list");
        // the list of another person's folder is not this one
        offen(
            &ueber(Some(&ba), 0, &datei_eintraege(&fremd())),
            "other person",
        );
    }
}

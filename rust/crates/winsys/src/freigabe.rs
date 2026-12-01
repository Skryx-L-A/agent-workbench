//! Grants per app container SID (contract windows-einschluss, "Freigaben"), without the system: which entry each folder gets, and
//! the new list with that entry put in or taken out. The module `sys::windows` reads the list, writes the new one and reads it
//! back.

use crate::Fehler;
use crate::liste::{self, ERLAUBT, GEERBT, Liste, VERBOTEN, VERERBEN};
use crate::pfad::windows_pfad;
use crate::sid::Sid;

/// "Modify" of `icacls` (`M`): read, write, execute and `DELETE`.
pub(crate) const AENDERN: u32 = 0x0013_01BF;
/// "Read and execute" of `icacls` (`RX`).
pub(crate) const LESEN_AUSFUEHREN: u32 = 0x0012_00A9;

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
/// A program folder: RX, handed down.
pub(crate) const PROGRAMM: Freigabe = Freigabe {
    maske: LESEN_AUSFUEHREN,
    flags: VERERBEN,
};
/// A parent of the work folder: RX on the folder itself, not handed down.
pub(crate) const ELTERN: Freigabe = Freigabe {
    maske: LESEN_AUSFUEHREN,
    flags: 0,
};

/// Whether the list holds the entry of `f` for `sid` exactly: allowing, not inherited, these rights and these flags.
pub(crate) fn hat(l: &Liste, sid: &Sid, f: Freigabe) -> bool {
    l.eintraege.iter().any(|e| ist(e, sid, f))
}

fn ist(e: &liste::Eintrag, sid: &Sid, f: Freigabe) -> bool {
    e.typ == ERLAUBT && e.flags == f.flags && e.maske == f.maske && e.sid.as_ref() == Some(sid)
}

/// The new list with the entry of `f` for `sid`: in front of the first inherited entry (the order of the system: own entries
/// before inherited ones), but never in front of an own denying entry. In a list that is not in that order (an own denying
/// entry behind an inherited one) the entry comes right behind the last own denying entry, so that no denial loses against the
/// new grant. `None` when the list holds it already (setting is idempotent). Every other entry stays byte for byte.
///
/// # Errors
/// [`Fehler::Offen`] when the new list does not fit the size of a list.
pub(crate) fn setzen(l: &Liste, sid: &Sid, f: Freigabe) -> Result<Option<Vec<u8>>, Fehler> {
    if hat(l, sid, f) {
        return Ok(None);
    }
    let neu = liste::eintrag_bauen(sid, f.maske, f.flags);
    let stelle = einfuegestelle(l);
    let (vorn, hinten) = l.eintraege.split_at(stelle);
    let alle = vorn
        .iter()
        .map(|e| e.roh.as_slice())
        .chain(std::iter::once(neu.as_slice()))
        .chain(hinten.iter().map(|e| e.roh.as_slice()));
    liste::liste_bauen(l.revision, alle)
        .map(Some)
        .ok_or(Fehler::Offen)
}

/// The place of a new allowing entry: the first inherited entry, or right behind the last own denying entry when that stands
/// further back.
fn einfuegestelle(l: &Liste) -> usize {
    let vor_geerbten = l
        .eintraege
        .iter()
        .position(|e| e.flags & GEERBT != 0)
        .unwrap_or(l.eintraege.len());
    let hinter_verboten = l
        .eintraege
        .iter()
        .rposition(|e| e.typ == VERBOTEN && e.flags & GEERBT == 0)
        .map_or(0, |i| i + 1);
    vor_geerbten.max(hinter_verboten)
}

/// The new list without every entry of `f` for `sid`; `None` when it holds none (removing is idempotent). Every other entry stays,
/// also another entry of the same SID.
pub(crate) fn entfernen(l: &Liste, sid: &Sid, f: Freigabe) -> Option<Vec<u8>> {
    if !hat(l, sid, f) {
        return None;
    }
    let rest = l
        .eintraege
        .iter()
        .filter(|e| !ist(e, sid, f))
        .map(|e| e.roh.as_slice());
    liste::liste_bauen(l.revision, rest)
}

/// The parents of the work folder `arbeitsordner`, nearest first, down to the drive root: `C:\a\b` gives `C:\a` and `C:\`.
///
/// # Errors
/// [`Fehler::Form`] when the folder has not the form of [`windows_pfad`] or is the drive root itself.
pub(crate) fn elternordner(arbeitsordner: &str) -> Result<Vec<String>, Fehler> {
    if !windows_pfad(arbeitsordner) || arbeitsordner.len() == 3 {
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

/// The folders of the grants of a project and the entry of each, in the order of the call: the parents from the drive root
/// down, then the program folders, then the work folder. Each path has the form of [`windows_pfad`]; no program folder is the
/// work folder.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form, a drive root as work folder or program folder, and a program folder equal to
/// the work folder.
pub(crate) fn plan(
    arbeitsordner: &str,
    programmordner: &[&str],
) -> Result<Vec<(String, Freigabe)>, Fehler> {
    let mut eltern = elternordner(arbeitsordner)?;
    eltern.reverse();
    let mut aus: Vec<(String, Freigabe)> = eltern.into_iter().map(|p| (p, ELTERN)).collect();
    for p in programmordner {
        if !windows_pfad(p) || p.len() == 3 || p.eq_ignore_ascii_case(arbeitsordner) {
            return Err(Fehler::Form);
        }
        aus.push(((*p).to_owned(), PROGRAMM));
    }
    aus.push((arbeitsordner.to_owned(), ARBEIT));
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
        assert_eq!(einfuegestelle(&l), 1);
        // own denials in front of the inherited entries: the place of the system
        let alt = acl(&[
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
            eintrag(ERLAUBT, GEERBT, ALLES, &nutzer()),
        ]);
        assert_eq!(einfuegestelle(&liste_lesen(&alt).expect("form")), 1);
        // only own denials and no inherited entry: behind the last denial, at the end
        let alt = acl(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
        ]);
        assert_eq!(einfuegestelle(&liste_lesen(&alt).expect("form")), 2);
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
            (0, LESEN_AUSFUEHREN)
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
        let p = plan(r"C:\P\a", &[r"C:\Prog\h", r"D:\n"]).expect("plan");
        assert_eq!(
            p,
            vec![
                (r"C:\".to_owned(), ELTERN),
                (r"C:\P".to_owned(), ELTERN),
                (r"C:\Prog\h".to_owned(), PROGRAMM),
                (r"D:\n".to_owned(), PROGRAMM),
                (r"C:\P\a".to_owned(), ARBEIT),
            ]
        );
        assert_eq!(plan(r"C:\P\a", &[]).map(|p| p.len()), Ok(3));
        assert_eq!(plan(r"C:\P\a", &[r"C:\"]), Err(Fehler::Form));
        assert_eq!(plan(r"C:\P\a", &[r"c:\p\A"]), Err(Fehler::Form));
        assert_eq!(plan(r"C:\P\a", &[r"C:\x\"]), Err(Fehler::Form));
        assert_eq!(plan(r"C:\", &[]), Err(Fehler::Form));
    }

    /// The entries of the contract: Modify with `(OI)(CI)`, RX with and without inheritance.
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
                maske: 0x0012_00A9,
                flags: 0
            }
        );
    }
}

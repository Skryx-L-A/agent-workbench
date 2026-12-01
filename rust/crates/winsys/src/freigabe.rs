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

/// The folders of the grants of a project and the entry of each, in the order of the call: the parents from the drive root
/// down, then the program folders, then the work folder. Each path has the form of [`windows_pfad`]; no program folder is the
/// work folder.
///
/// A program folder that may name the work folder is refused, fail closed: the text comparison [`winpfad::pfad_gleich`]
/// counts two paths as equal under the simple upper-case and the simple lower-case mapping of every character, not only of
/// ASCII. With an ASCII comparison `C:\P\Ü` and `C:\P\ü` would count as two folders; on NTFS they are one, and the work
/// folder would get RX with inheritance on top of Modify. The exact comparison is not enough either: a caller may pass the
/// folders in another spelling than the one on the disk, as the person typed them.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form (a drive root alone included) and a program folder that may be the work
/// folder.
pub(crate) fn plan(
    arbeitsordner: &str,
    programmordner: &[&str],
) -> Result<Vec<(String, Freigabe)>, Fehler> {
    let mut eltern = elternordner(arbeitsordner)?;
    eltern.reverse();
    let mut aus: Vec<(String, Freigabe)> = eltern.into_iter().map(|p| (p, ELTERN)).collect();
    for p in programmordner {
        if !windows_pfad(p) || winpfad::pfad_gleich(p, arbeitsordner) {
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
        // H9: a difference only in the case of a letter outside ASCII is the same folder (fail closed)
        assert_eq!(plan("C:\\P\\\u{dc}", &["C:\\P\\\u{fc}"]), Err(Fehler::Form));
        assert_eq!(
            plan("C:\\P\\\u{fc}bung", &["c:\\p\\\u{dc}BUNG"]),
            Err(Fehler::Form)
        );
        assert_eq!(
            plan("C:\\P\\\u{3a3}", &["C:\\P\\\u{3c3}"]),
            Err(Fehler::Form)
        );
        assert_eq!(plan("C:\\P\\k", &["C:\\P\\\u{212a}"]), Err(Fehler::Form));
        // counter tests: another letter outside ASCII, and a name that only starts like the work folder
        assert_eq!(
            plan("C:\\P\\\u{dc}", &["C:\\P\\\u{d6}"]).map(|p| p.len()),
            Ok(4)
        );
        assert_eq!(plan(r"C:\P\a", &[r"C:\P\ab"]).map(|p| p.len()), Ok(4));
        assert_eq!(plan(r"C:\P\a", &[r"C:\x\"]), Err(Fehler::Form));
        assert_eq!(plan(r"C:\", &[]), Err(Fehler::Form));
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

//! Owner and access list of an open entry as values, for a caller that judges them itself (decision of the orchestrator,
//! 11.12.2026: the templates below the product folder inherit their list, so the program `wb` judges them and this crate only
//! reads). The bytes come from [`crate::beschreibung_von`] and are read by the one reader of the crate
//! ([`crate::liste::beschreibung_lesen`]); every length is checked there before it is used.

use std::fs::File;

use crate::Fehler;
use crate::liste::{self, ERLAUBT, Sicherheit, VERBOTEN};
use crate::sid::Sid;

/// The owner and the access list of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deskriptor {
    /// The owner.
    pub besitzer: Sid,
    /// Whether the list is protected against inheritance (`SE_DACL_PROTECTED`).
    pub geschuetzt: bool,
    /// The entries in their order.
    pub eintraege: Vec<Ace>,
}

/// One entry of the access list: an allowing or a denying entry for a SID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ace {
    /// `ACCESS_ALLOWED_ACE_TYPE`.
    pub erlaubt: bool,
    /// `ACCESS_DENIED_ACE_TYPE`.
    pub verboten: bool,
    /// `AceFlags`, such as `OBJECT_INHERIT_ACE` (0x01), `CONTAINER_INHERIT_ACE` (0x02), `INHERIT_ONLY_ACE` (0x08) and
    /// `INHERITED_ACE` (0x10).
    pub flags: u8,
    /// The access mask.
    pub maske: u32,
    /// The SID of the entry.
    pub sid: Sid,
}

/// The owner and the list of `s` as values.
///
/// # Errors
/// [`Fehler::Fremd`] for a descriptor without owner; [`Fehler::Offen`] for a missing or null list and for an entry of any other
/// type than allowing or denying (an object entry, a callback entry, an audit or label entry in the list).
pub(crate) fn zerlegen(s: &Sicherheit) -> Result<Deskriptor, Fehler> {
    let besitzer = s.besitzer.clone().ok_or(Fehler::Fremd)?;
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    let eintraege = liste
        .eintraege
        .iter()
        .map(|e| match (e.typ, &e.sid) {
            (ERLAUBT | VERBOTEN, Some(sid)) => Ok(Ace {
                erlaubt: e.typ == ERLAUBT,
                verboten: e.typ == VERBOTEN,
                flags: e.flags,
                maske: e.maske,
                sid: sid.clone(),
            }),
            _ => Err(Fehler::Offen),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Deskriptor {
        besitzer,
        geschuetzt: s.geschuetzt(),
        eintraege,
    })
}

/// The owner and the list of the open handle `griff`, as [`crate::deskriptor`] describes it.
///
/// # Errors
/// As [`crate::deskriptor`].
pub(crate) fn deskriptor(griff: &File) -> Result<Deskriptor, Fehler> {
    let bytes = crate::beschreibung_von(griff)?;
    zerlegen(&liste::beschreibung_lesen(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};
    use crate::liste::{ALLES, GEERBT, SE_DACL_PROTECTED, VERERBEN, beschreibung_lesen};

    fn lesen(b: &[u8]) -> Result<Deskriptor, Fehler> {
        zerlegen(&beschreibung_lesen(b)?)
    }

    fn ace(erlaubt: bool, flags: u8, maske: u32, sid: &Sid) -> Ace {
        Ace {
            erlaubt,
            verboten: !erlaubt,
            flags,
            maske,
            sid: sid.clone(),
        }
    }

    /// A protected list with an allowing and a denying entry, in their order.
    #[test]
    fn geschuetzte_liste_mit_verweigern() {
        let (n, f) = (nutzer(), fremd());
        let l = acl(&[
            eintrag(VERBOTEN, 0, 0x0001_0000, &f),
            eintrag(ERLAUBT, VERERBEN, ALLES, &n),
        ]);
        let d = lesen(&sd(Some(&n), SE_DACL_PROTECTED, Some(&l))).expect("read");
        assert_eq!(
            d,
            Deskriptor {
                besitzer: n.clone(),
                geschuetzt: true,
                eintraege: vec![
                    ace(false, 0, 0x0001_0000, &f),
                    ace(true, VERERBEN, ALLES, &n)
                ],
            }
        );
    }

    /// An inherited list: not protected, the entries carry `INHERITED_ACE`; the owner may be another account.
    #[test]
    fn geerbte_liste() {
        let (n, f) = (nutzer(), fremd());
        let l = acl(&[
            eintrag(ERLAUBT, GEERBT | VERERBEN, 0x0012_00a9, &n),
            eintrag(ERLAUBT, GEERBT, ALLES, &Sid::system()),
        ]);
        let d = lesen(&sd(Some(&f), 0, Some(&l))).expect("read");
        assert_eq!(d.besitzer, f);
        assert!(!d.geschuetzt);
        assert_eq!(
            d.eintraege,
            [
                ace(true, GEERBT | VERERBEN, 0x0012_00a9, &n),
                ace(true, GEERBT, ALLES, &Sid::system())
            ]
        );
        let leer = lesen(&sd(Some(&f), 0, Some(&acl(&[])))).expect("empty list");
        assert_eq!(leer.eintraege, Vec::<Ace>::new());
    }

    /// Every other type of entry in the list is `Offen`: the object entries (5, 6), the callback entries (9, 10, 11, 12), an
    /// audit (2) and a label (0x11).
    #[test]
    fn eintrag_anderer_art() {
        let n = nutzer();
        for typ in [2_u8, 5, 6, 9, 10, 11, 12, 0x11] {
            let l = acl(&[eintrag(ERLAUBT, 0, ALLES, &n), eintrag(typ, 0, ALLES, &n)]);
            assert_eq!(
                lesen(&sd(Some(&n), SE_DACL_PROTECTED, Some(&l))),
                Err(Fehler::Offen),
                "{typ}"
            );
        }
    }

    /// No list and the null list are `Offen`; no owner is `Fremd`.
    #[test]
    fn ohne_liste_und_ohne_besitzer() {
        let n = nutzer();
        assert_eq!(lesen(&sd(Some(&n), 0, None)), Err(Fehler::Offen));
        let l = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        assert_eq!(lesen(&sd(None, 0, Some(&l))), Err(Fehler::Fremd));
        // the null list: `SE_DACL_PRESENT` with offset 0
        let mut null = sd(Some(&n), 0, Some(&l));
        null[16..20].copy_from_slice(&0_u32.to_le_bytes());
        assert_eq!(lesen(&null), Err(Fehler::Offen));
    }

    /// The lengths: an entry longer than the list, `AceCount` above the entries, an entry shorter than its head, a SID that does
    /// not fit its entry, and a list longer than the descriptor are `Offen`; nothing is read past them.
    #[test]
    fn laengen() {
        let n = nutzer();
        let gut = acl(&[eintrag(ERLAUBT, 0, ALLES, &n)]);
        let b = |l: &[u8]| sd(Some(&n), SE_DACL_PROTECTED, Some(l));
        assert!(lesen(&b(&gut)).is_ok());
        // AceCount 2 with one entry
        let mut l = gut.clone();
        l[4] = 2;
        assert_eq!(lesen(&b(&l)), Err(Fehler::Offen));
        // the entry says 4 bytes more than the list holds
        let mut l = gut.clone();
        let laenge = u16::from_le_bytes([l[10], l[11]]) + 4;
        l[10..12].copy_from_slice(&laenge.to_le_bytes());
        assert_eq!(lesen(&b(&l)), Err(Fehler::Offen));
        // an entry of 3 bytes
        let mut l = gut.clone();
        l[10..12].copy_from_slice(&3_u16.to_le_bytes());
        assert_eq!(lesen(&b(&l)), Err(Fehler::Offen));
        // the entry ends inside its SID: the list and the entry are 4 bytes shorter
        let mut l = gut.clone();
        l.truncate(l.len() - 4);
        let g = u16::try_from(l.len()).expect("small");
        l[2..4].copy_from_slice(&g.to_le_bytes());
        l[10..12].copy_from_slice(&(g - 8).to_le_bytes());
        assert_eq!(lesen(&b(&l)), Err(Fehler::Offen));
        // the list says more bytes than the descriptor holds
        let mut l = gut;
        let g = u16::from_le_bytes([l[2], l[3]]) + 8;
        l[2..4].copy_from_slice(&g.to_le_bytes());
        assert_eq!(lesen(&b(&l)), Err(Fehler::Offen));
    }

    /// Outside Windows there is no descriptor of an open entry.
    #[cfg(not(windows))]
    #[test]
    fn ausserhalb_von_windows() {
        let f = File::open(std::env::current_exe().expect("own program")).expect("open");
        assert_eq!(deskriptor(&f), Err(Fehler::System));
    }
}

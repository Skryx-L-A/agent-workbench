//! Step 6d, a parent of a project root outside the profiles without the entry `(RA,S)` of the capability (contract
//! windows-einschluss, addendum "Elternordner einer Projektwurzel", Nachtrag 15.12.2026; Entscheid des Orchestrators,
//! 15.12.2026). "Lauf starten" writes that entry as the person; on a folder of the administrator the person may not, and
//! opening the folder with `WRITE_DAC` ends with `ERROR_ACCESS_DENIED` before any change. That case gets its own error
//! ([`Fehler::ElternOhneEintrag`]): the administrator writes the entry with `wb laufordner anlegen`. Nothing here writes,
//! and no check is weaker: the error only names the refusal that stood already. Stand bis 15.12.2026: the case was
//! [`Fehler::Os`] 5 like every other refusal of the system.

use super::{ELTERN, Schritt, Wer, hat, in_ordner};
use crate::Fehler;
use crate::fehler::win32::ERROR_ACCESS_DENIED;
use crate::liste::Liste;
use crate::sid::Sid;

/// Whether the step `s` sets the entry of the capability `faehigkeit` on a parent where it does not stand: the grants are set
/// (`setzen`), the folder is one of [`Wer::Faehigkeit`], and its list `l` (read before any change) holds no own entry `(RA,S)`
/// of the capability ([`hat`]).
pub(crate) fn ohne_eintrag(l: &Liste, s: &Schritt, faehigkeit: &Sid, setzen: bool) -> bool {
    setzen && s.wer == Wer::Faehigkeit && !hat(l, faehigkeit, ELTERN)
}

/// The error of opening the folder of step `s` with `WRITE_DAC`. It is [`Fehler::ElternOhneEintrag`] only when all of this
/// holds, else the error `f` stays as it is:
///
/// - `f` is `ERROR_ACCESS_DENIED` (`Fehler::Os(5)`): the person may not change the list;
/// - `ohne_eintrag` ([`ohne_eintrag`]): the step would put the entry of the capability on a parent where it is missing;
/// - the folder lies outside the folder of the profiles of the machine that `profile` gives (`ProfilesDirectory`, compared
///   with [`in_ordner`]): `wb laufordner anlegen` writes the parents of a root there. Without the folder of the profiles
///   (`None`) the error stays (fail closed: no hint that could be wrong).
///
/// `profile` is asked only when the first two hold.
pub(crate) fn schreibfehler(
    f: Fehler,
    s: &Schritt,
    ohne_eintrag: bool,
    profile: impl FnOnce() -> Option<String>,
) -> Fehler {
    let verweigert = f == Fehler::Os(ERROR_ACCESS_DENIED.cast_signed());
    if verweigert
        && ohne_eintrag
        && s.wer == Wer::Faehigkeit
        && profile().is_some_and(|p| !in_ordner(&s.pfad, &p))
    {
        Fehler::ElternOhneEintrag
    } else {
        f
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ARBEIT, LESEN, PROGRAMM};
    use super::*;
    use crate::liste::tests::{acl, eintrag, nutzer};
    use crate::liste::{ALLES, ERLAUBT, GEERBT, VERBOTEN, VERERBEN, liste_lesen};

    fn container() -> Sid {
        Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form")
    }

    fn faehigkeit() -> Sid {
        Sid::aus_text("S-1-15-3-1024-1-2-3-4-5-6-7-8").expect("form")
    }

    const PROFILE: &str = r"C:\Users";

    /// The folder of the profiles as the system would give it.
    fn profile() -> impl FnOnce() -> Option<String> {
        || Some(PROFILE.to_owned())
    }

    fn liste(eintraege: &[Vec<u8>]) -> Liste {
        liste_lesen(&acl(eintraege)).expect("form")
    }

    fn eltern(pfad: &str) -> Schritt {
        Schritt::neu(pfad, Wer::Faehigkeit, ELTERN)
    }

    /// A parent outside the profiles without the entry of the capability, refused with 5: the own error. The list of the
    /// administrator alone, an entry `(RA)` of the capability, or one with inheritance, an inherited one or a denying one is
    /// no entry `(RA,S)`.
    #[test]
    fn ein_elternordner_ohne_eintrag_hat_sein_wort() {
        let k = faehigkeit();
        let s = eltern(r"C:\Firma\Projekte");
        for l in [
            liste(&[eintrag(ERLAUBT, 0, ALLES, &nutzer())]),
            liste(&[eintrag(ERLAUBT, 0, 0x0000_0080, &k)]),
            liste(&[eintrag(ERLAUBT, VERERBEN, 0x0010_0080, &k)]),
            liste(&[eintrag(ERLAUBT, GEERBT, 0x0010_0080, &k)]),
            liste(&[eintrag(VERBOTEN, 0, 0x0010_0080, &k)]),
            liste(&[eintrag(ERLAUBT, 0, 0x0010_0080, &container())]),
        ] {
            let fehlt = ohne_eintrag(&l, &s, &k, true);
            assert!(fehlt);
            assert_eq!(
                schreibfehler(Fehler::Os(5), &s, fehlt, profile()),
                Fehler::ElternOhneEintrag
            );
        }
        // the root of another drive and its parents are outside the profiles too
        let d = eltern(r"D:\");
        assert_eq!(
            schreibfehler(Fehler::Os(5), &d, true, profile()),
            Fehler::ElternOhneEintrag
        );
    }

    /// Counter probes: with the entry the step sets nothing new; another error of the system, another kind of folder,
    /// removing, a folder in the profiles or an unknown folder of the profiles keep the error as it was.
    #[test]
    fn sonst_bleibt_der_fehler() {
        let k = faehigkeit();
        let s = eltern(r"C:\Firma\Projekte");
        let mit = liste(&[
            eintrag(ERLAUBT, 0, ALLES, &nutzer()),
            eintrag(ERLAUBT, 0, 0x0010_0080, &k),
        ]);
        assert!(!ohne_eintrag(&mit, &s, &k, true));
        assert_eq!(
            schreibfehler(Fehler::Os(5), &s, false, profile()),
            Fehler::Os(5)
        );
        // removing never sets the entry
        let ohne = liste(&[eintrag(ERLAUBT, 0, ALLES, &nutzer())]);
        assert!(!ohne_eintrag(&ohne, &s, &k, false));
        // only a folder of the capability
        for (wer, f) in [
            (Wer::Container, ARBEIT),
            (Wer::Container, LESEN),
            (Wer::Container, ELTERN),
            (Wer::Installer, ELTERN),
            (Wer::Geprueft, PROGRAMM),
        ] {
            let andere = Schritt::neu(r"C:\Firma\Projekte", wer, f);
            assert!(!ohne_eintrag(&ohne, &andere, &k, true), "{wer:?}");
            assert_eq!(
                schreibfehler(Fehler::Os(5), &andere, true, profile()),
                Fehler::Os(5),
                "{wer:?}"
            );
        }
        // every other error stays
        for anders in [
            Fehler::Os(4),
            Fehler::Os(6),
            Fehler::Os(-2_147_024_891),
            Fehler::Fehlt,
            Fehler::Umgelenkt,
            Fehler::Art,
            Fehler::Offen,
            Fehler::Form,
            Fehler::Volume,
            Fehler::NichtFreigegeben,
        ] {
            assert_eq!(schreibfehler(anders, &s, true, profile()), anders);
        }
        // a folder in the profiles, in any spelling: "Lauf starten" writes those as the person
        for innen in [r"C:\Users\b", r"c:\users\b\Projekte", r"C:\USERS\Public\p"] {
            assert_eq!(
                schreibfehler(Fehler::Os(5), &eltern(innen), true, profile()),
                Fehler::Os(5),
                "{innen}"
            );
        }
        // a folder whose name only begins like the folder of the profiles lies outside
        assert_eq!(
            schreibfehler(Fehler::Os(5), &eltern(r"C:\Users2\p"), true, profile()),
            Fehler::ElternOhneEintrag
        );
        // without the folder of the profiles: fail closed, no hint
        assert_eq!(
            schreibfehler(Fehler::Os(5), &s, true, || None),
            Fehler::Os(5)
        );
    }

    /// The folder of the profiles is asked only for a refused step without the entry.
    #[test]
    fn das_profil_nur_wenn_noetig() {
        let s = eltern(r"C:\Firma\Projekte");
        let nie = || -> Option<String> { panic!("asked") };
        assert_eq!(schreibfehler(Fehler::Os(6), &s, true, nie), Fehler::Os(6));
        assert_eq!(schreibfehler(Fehler::Os(5), &s, false, nie), Fehler::Os(5));
    }
}

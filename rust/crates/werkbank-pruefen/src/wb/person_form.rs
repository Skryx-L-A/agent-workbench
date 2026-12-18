//! The form of the SID of a person, one rule for `wb laufordner anlegen` and `wb halter einrichten` (decision of the
//! orchestrator, 16.12.2026; contract `rust/spec/paket`, section "Das Programm wb unter Windows", step 3).
//!
//! A SID has the form of a person when it is one of the two:
//! - `S-1-5-21-<a>-<b>-<c>-<rid>`, a local or a domain account, with `rid` at least [`RID_MIN`] (below it stand the built-in
//!   accounts such as `Administrator`, 500, and `Guest`, 501);
//! - `S-1-12-1-<a>-<b>-<c>-<d>`, an account of Entra ID: authority 12, exactly four sub-authorities after the `1`. It has no lower
//!   bound for the last part: the four parts are the object identifier of the account in the directory, and no built-in account
//!   with a fixed value stands among them (derived, not measured).
//!
//! The text form is read by `winsys::Sid::aus_text` before: only decimal parts without a sign and without a leading zero (but
//! `0`), each at most `u32::MAX`. So this rule sees a SID that has no other defect, and it is the same rule as the holder
//! (`halter::konfig::personen_sid`) and the service part of the model path apply to a key of `halter.json`, except the lower
//! bound of `rid` of the first form.

use winsys::Sid;

/// The lowest relative identifier of an account of the first form that a person or the domain made (`0x3E8`).
const RID_MIN: u32 = 1000;

/// Whether `sid` has the form of the account of a person. See the module.
#[must_use]
pub fn ist_person(sid: &Sid) -> bool {
    let unter = sid.unter();
    match (sid.autoritaet(), unter.as_slice()) {
        (5, [21, _, _, _, rid]) => *rid >= RID_MIN,
        (12, [1, _, _, _, _]) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::probe::Probe;
    use super::super::{Ende, laufordner};
    use super::*;

    fn sid(t: &str) -> Sid {
        Sid::aus_text(t).expect("sid")
    }

    /// The values that the service part of the model path takes as an account of Entra ID (`person_sid`, same rule).
    const ENTRA_JA: [&str; 4] = [
        "S-1-12-1-1-2-3-4",
        "S-1-12-1-0-0-0-0",
        "S-1-12-1-4294967295-4294967295-4294967295-4294967295",
        "S-1-12-1-1234567890-2345678901-3456789012-4123456789",
    ];

    /// The values that it refuses; each of the first six is already no SID for `Sid::aus_text`.
    const ENTRA_NEIN: [&str; 14] = [
        "S-1-12-1-01-2-3-4",
        "S-1-12-1-1-2-3-04",
        "S-1-12-1-1-2-3-4294967296",
        "S-1-12-1-1-2-3-",
        "S-1-12-1--2-3-4",
        "S-1-12-1-1-2-3-+4",
        // a SID in itself, but not of a person
        "S-1-12-1-1-2-3",
        "S-1-12-1-1-2-3-4-5",
        "S-1-12-2-1-2-3-4",
        "S-1-12-2-1-2-3",
        "S-1-12-1",
        "S-1-12-1-1-2-3-a",
        "S-1-5-80-1-2-3-4",
        "S-1-5-21-1-2-3-4-5",
    ];

    #[test]
    fn an_account_of_entra_id_has_exactly_four_parts() {
        for t in ENTRA_JA {
            assert!(ist_person(&sid(t)), "{t}");
            assert!(laufordner::person_form(&sid(t)), "{t}");
        }
        // the parts of the SID are the ones of the text
        assert_eq!(sid("S-1-12-1-1-2-3-4").unter(), vec![1, 1, 2, 3, 4]);
        for t in ENTRA_NEIN {
            if let Ok(s) = Sid::aus_text(t) {
                assert!(!ist_person(&s), "{t}");
                assert!(!laufordner::person_form(&s), "{t}");
            }
        }
        // three and five parts, and another authority or another first part
        for t in [
            "S-1-12-1-1-2-3",
            "S-1-12-1-1-2-3-4-5",
            "S-1-12-2-1-2-3-4",
            "S-1-11-1-1-2-3-4",
            "S-1-5-1-1-2-3-4",
            "S-1-12-21-1-2-3-4",
        ] {
            assert!(!ist_person(&sid(t)), "{t}");
        }
    }

    #[test]
    fn a_local_or_domain_account_is_as_before() {
        for t in [
            "S-1-5-21-1-2-3-1000",
            "S-1-5-21-3623811015-3361044348-30300820-1013",
        ] {
            assert!(ist_person(&sid(t)), "{t}");
        }
        for t in [
            "S-1-5-18",
            "S-1-5-32-544",
            "S-1-5-21-1-2-3-500",
            "S-1-5-21-1-2-3-999",
            "S-1-5-21-1-2-1001",
            "S-1-5-21-1-2-3-4-1001",
            "S-1-5-22-1-2-3-1001",
            "S-1-16-21-1-2-3-1001",
            "S-1-15-2-1-2-3-4-5-6-7",
        ] {
            assert!(!ist_person(&sid(t)), "{t}");
        }
        // the lower bound of the first form is not one of the second
        assert!(ist_person(&sid("S-1-12-1-1-2-3-0")));
        assert!(ist_person(&sid("S-1-12-1-1-2-3-500")));
    }

    /// `wb laufordner anlegen` with a SID in text form: the form comes first, then the system judges the kind.
    #[test]
    fn laufordner_takes_an_entra_sid_as_text() {
        for t in ENTRA_JA {
            let s = Probe::gut();
            assert_eq!(laufordner::anlegen(t, &s), Ok(()), "{t}");
            assert_eq!(s.sid_gefragt.borrow().as_slice(), &[t.to_owned()], "{t}");
            assert!(s.gefragt.borrow().is_empty(), "{t}");
            assert!(
                s.ablauf.borrow().iter().any(|a| a.ends_with(t)),
                "{t}: {:?}",
                s.ablauf.borrow()
            );
            // a lower case text is the same account
            let s = Probe::gut();
            assert_eq!(laufordner::anlegen(&t.to_lowercase(), &s), Ok(()), "{t}");
        }
    }

    #[test]
    fn laufordner_refuses_a_wrong_form_before_the_system() {
        for t in ENTRA_NEIN.iter().chain(&["S-1-12-1-x", "S-1-12-"]) {
            let s = Probe::gut();
            assert_eq!(laufordner::anlegen(t, &s), Err(Ende::KeinePerson), "{t}");
            assert!(s.sid_gefragt.borrow().is_empty(), "{t}");
            assert!(s.gefragt.borrow().is_empty(), "{t}");
            assert!(s.ablauf.borrow().is_empty(), "{t}");
        }
        assert_eq!(Ende::KeinePerson.rc(), 65);
    }

    /// An account of Entra ID that the system names no user is refused as before (the kind comes from the system).
    #[test]
    fn laufordner_asks_the_system_for_the_kind_of_an_entra_sid() {
        let mut s = Probe::gut();
        s.sid = Err(Ende::KeinePerson);
        assert_eq!(
            laufordner::anlegen("S-1-12-1-1-2-3-4", &s),
            Err(Ende::KeinePerson)
        );
        assert!(s.ablauf.borrow().is_empty());
        let mut s = Probe::gut();
        s.sid = Err(Ende::KontoNichtPruefbar);
        assert_eq!(
            laufordner::anlegen("S-1-12-1-1-2-3-4", &s),
            Err(Ende::KontoNichtPruefbar)
        );
    }

    /// A name that the system resolves to an account of Entra ID is taken in the same form; a SID of another form is not.
    #[test]
    fn a_name_is_judged_by_the_same_form() {
        let mut s = Probe::gut();
        s.konto = Ok(sid("S-1-12-1-1-2-3-4"));
        assert_eq!(laufordner::person("wer", &s), Ok(sid("S-1-12-1-1-2-3-4")));
        assert_eq!(laufordner::anlegen("wer", &s), Ok(()));
        for t in ["S-1-12-2-1-2-3-4", "S-1-12-1-1-2-3", "S-1-12-1-1-2-3-4-5"] {
            let mut s = Probe::gut();
            s.konto = Ok(sid(t));
            assert_eq!(laufordner::person("wer", &s), Err(Ende::KeinePerson), "{t}");
            assert_eq!(
                laufordner::anlegen("wer", &s),
                Err(Ende::KeinePerson),
                "{t}"
            );
            assert!(s.ablauf.borrow().is_empty(), "{t}");
        }
        // as before: an account of the first form below 1000 is no person
        let mut s = Probe::gut();
        s.konto = Ok(sid("S-1-5-21-1-2-3-500"));
        assert_eq!(
            laufordner::person("Administrator", &s),
            Err(Ende::KeinePerson)
        );
    }
}

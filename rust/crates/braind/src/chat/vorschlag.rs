//! Part c: the open proposals of a class (contract `braind`, section 8.4): valid 120 s, used once, bound to the pseudonym
//! of the person and to the sha256 of their values.

use std::fmt::Write as _;
use std::fs::File;
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::Fehlercode;
use crate::typen::Vorschlag;
use crate::typen::grenzen::VORSCHLAG_S;

/// Open proposals of one person at most; a further one pushes out the oldest of that person.
pub const JE_PERSON: usize = 20;
/// Open proposals of all persons at most; beyond it a new proposal is refused.
pub const INSGESAMT: usize = 2_000;

/// One open proposal.
#[derive(Clone, Debug)]
pub struct Offen {
    /// The proposal as the browser saw it.
    pub vorschlag: Vorschlag,
    /// The pseudonym of the person of the chat.
    pub person: String,
    /// The sha256 of the values of the proposal and of `vorher_sha256`.
    pub bindung: String,
    /// The reason the model gave.
    pub grund: Option<String>,
    /// The sha256 of the note as the person saw it, for the check of the state at the write gate.
    pub vorher: String,
    /// When the proposal expires.
    pub ablauf: Instant,
}

/// The store of open proposals, in memory only.
#[derive(Debug, Default)]
pub struct Ablage {
    /// The open proposals.
    pub offen: Mutex<Vec<Offen>>,
}

/// `n` random bytes from `/dev/urandom` as `2n` lower hex digits.
///
/// # Errors
///
/// [`Fehlercode::Intern`] when the source cannot be read: no key is made from anything weaker.
pub fn zufall_hex(n: usize) -> Result<String, Fehlercode> {
    let mut puffer = vec![0u8; n];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut puffer))
        .map_err(|_| Fehlercode::Intern)?;
    Ok(puffer.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    }))
}

/// A key `<vorsatz><32 hex digits>`, for `vs-` (proposal) and `u-` (conversation).
///
/// # Errors
///
/// As [`zufall_hex`].
pub fn neue_kennung(vorsatz: &str) -> Result<String, Fehlercode> {
    Ok(format!("{vorsatz}{}", zufall_hex(16)?))
}

/// The binding of a proposal: the sha256 over the values and the state of the note. Fields are length-safe (JSON array).
#[must_use]
pub fn bindung(v: &Vorschlag, grund: Option<&str>, vorher: &str) -> String {
    let text = serde_json::json!([v.raum, v.pfad, v.klasse, v.kunde, grund, vorher]).to_string();
    formate::kette::sha256_hex(text.as_bytes())
}

impl Ablage {
    /// Takes the proposal `kennung` of `person` out of the store. A taken proposal is gone, also when it has expired;
    /// a proposal of another person stays. `None` for an unknown, foreign or expired key, and for a poisoned lock.
    #[must_use]
    pub fn nehmen(&self, person: &str, kennung: &str, jetzt: Instant) -> Option<Offen> {
        let mut offen = self.offen.lock().ok()?;
        let i = offen
            .iter()
            .position(|o| o.vorschlag.kennung == kennung && o.person == person)?;
        let o = offen.remove(i);
        (o.ablauf > jetzt).then_some(o)
    }

    /// Stores a proposal. It first drops every expired one. Of a person the oldest goes when there are [`JE_PERSON`] open.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::Intern`] for a poisoned lock or when [`INSGESAMT`] proposals of other persons are open.
    pub fn ablegen(&self, o: Offen, jetzt: Instant) -> Result<(), Fehlercode> {
        let mut offen = self.offen.lock().map_err(|_| Fehlercode::Intern)?;
        offen.retain(|x| x.ablauf > jetzt);
        while offen.iter().filter(|x| x.person == o.person).count() >= JE_PERSON {
            let Some(i) = offen.iter().position(|x| x.person == o.person) else {
                break;
            };
            offen.remove(i);
        }
        if offen.len() >= INSGESAMT {
            return Err(Fehlercode::Intern);
        }
        offen.push(o);
        Ok(())
    }

    /// The number of proposals in the store.
    #[must_use]
    pub fn anzahl(&self) -> usize {
        self.offen.lock().map_or(0, |o| o.len())
    }
}

/// The time a proposal stays valid.
#[must_use]
pub fn gueltig() -> Duration {
    Duration::from_secs(VORSCHLAG_S)
}

#[cfg(test)]
mod tests {
    use super::{Ablage, INSGESAMT, JE_PERSON, Offen, bindung, gueltig, neue_kennung, zufall_hex};
    use crate::Fehlercode;
    use crate::typen::Vorschlag;
    use std::time::{Duration, Instant};

    fn vorschlag(kennung: &str) -> Vorschlag {
        Vorschlag {
            kennung: kennung.to_owned(),
            raum: "r-eins".into(),
            pfad: "a.md".into(),
            klasse: "intern".into(),
            kunde: None,
            klasse_alt: Some("vertraulich".into()),
        }
    }

    fn offen(kennung: &str, person: &str, ablauf: Instant) -> Offen {
        let v = vorschlag(kennung);
        Offen {
            bindung: bindung(&v, None, "v"),
            vorschlag: v,
            person: person.to_owned(),
            grund: None,
            vorher: "v".to_owned(),
            ablauf,
        }
    }

    #[test]
    fn a_taken_proposal_is_gone_also_when_it_has_expired() {
        let a = Ablage::default();
        let jetzt = Instant::now();
        a.ablegen(offen("vs-1", "ps_a", jetzt + gueltig()), jetzt)
            .expect("store");
        assert!(a.nehmen("ps_a", "vs-1", jetzt).is_some());
        assert!(a.nehmen("ps_a", "vs-1", jetzt).is_none(), "used once");
        a.ablegen(offen("vs-2", "ps_a", jetzt + gueltig()), jetzt)
            .expect("store");
        assert!(
            a.nehmen("ps_a", "vs-2", jetzt + gueltig()).is_none(),
            "expired"
        );
        assert_eq!(
            a.anzahl(),
            0,
            "an expired proposal is gone after it was asked for"
        );
    }

    #[test]
    fn a_proposal_of_another_person_stays() {
        let a = Ablage::default();
        let jetzt = Instant::now();
        a.ablegen(offen("vs-1", "ps_a", jetzt + gueltig()), jetzt)
            .expect("store");
        assert!(a.nehmen("ps_b", "vs-1", jetzt).is_none());
        assert_eq!(a.anzahl(), 1);
        assert!(a.nehmen("ps_a", "vs-1", jetzt).is_some());
    }

    #[test]
    fn the_time_of_a_proposal_is_120_seconds() {
        assert_eq!(gueltig(), Duration::from_secs(120));
    }

    #[test]
    fn storing_drops_the_expired_and_the_oldest_of_a_person() {
        let a = Ablage::default();
        let jetzt = Instant::now();
        a.ablegen(
            offen("vs-alt", "ps_a", jetzt + Duration::from_secs(1)),
            jetzt,
        )
        .expect("store");
        let spaeter = jetzt + Duration::from_secs(2);
        for i in 0..JE_PERSON {
            a.ablegen(
                offen(&format!("vs-{i}"), "ps_a", spaeter + gueltig()),
                spaeter,
            )
            .expect("store");
        }
        assert_eq!(a.anzahl(), JE_PERSON);
        a.ablegen(offen("vs-neu", "ps_a", spaeter + gueltig()), spaeter)
            .expect("store");
        assert_eq!(a.anzahl(), JE_PERSON);
        assert!(
            a.nehmen("ps_a", "vs-0", spaeter).is_none(),
            "the oldest went"
        );
        assert!(a.nehmen("ps_a", "vs-neu", spaeter).is_some());
    }

    #[test]
    fn the_store_is_bounded_over_all_persons() {
        let a = Ablage::default();
        let jetzt = Instant::now();
        for i in 0..INSGESAMT {
            a.ablegen(
                offen(&format!("vs-{i}"), &format!("ps_{i}"), jetzt + gueltig()),
                jetzt,
            )
            .expect("store");
        }
        let r = a.ablegen(offen("vs-x", "ps_neu", jetzt + gueltig()), jetzt);
        assert_eq!(r.expect_err("an error"), Fehlercode::Intern);
    }

    #[test]
    fn the_binding_changes_with_every_value() {
        let v = vorschlag("vs-1");
        let grundlage = bindung(&v, Some("g"), "v");
        assert_eq!(grundlage.len(), 64);
        assert_eq!(grundlage, bindung(&v, Some("g"), "v"));
        assert_ne!(grundlage, bindung(&v, Some("h"), "v"));
        assert_ne!(grundlage, bindung(&v, None, "v"));
        assert_ne!(grundlage, bindung(&v, Some("g"), "w"));
        for aenderung in [
            Vorschlag {
                raum: "r-zwei".into(),
                ..v.clone()
            },
            Vorschlag {
                pfad: "b.md".into(),
                ..v.clone()
            },
            Vorschlag {
                klasse: "oeffentlich".into(),
                ..v.clone()
            },
            Vorschlag {
                kunde: Some("k-eins".into()),
                ..v.clone()
            },
        ] {
            assert_ne!(grundlage, bindung(&aenderung, Some("g"), "v"));
        }
        let verschoben = Vorschlag {
            raum: "r-eins".into(),
            pfad: "a.md".into(),
            ..v.clone()
        };
        assert_eq!(grundlage, bindung(&verschoben, Some("g"), "v"));
    }

    #[test]
    fn a_key_has_the_form_of_the_contract() {
        let k = neue_kennung("vs-").expect("key");
        assert!(k.starts_with("vs-") && k.len() == 3 + 32);
        assert!(
            k[3..]
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_ne!(k, neue_kennung("vs-").expect("key"));
        assert_eq!(zufall_hex(4).expect("hex").len(), 8);
    }
}

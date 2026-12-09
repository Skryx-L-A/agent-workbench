//! The log line `pushtor.entschieden` (contract section 11), without its chain fields. The register of the log does not exist
//! yet, so the program writes no line; this function builds the content that the caller will hand to the register. The line names
//! no path, no branch, no commit message, no name, no address and no value.

use serde_json::{Map, Value};

use crate::eingabe::{Eingabe, Seite};
use crate::entscheid::Entscheid;
use crate::zielrepo::normalform;

/// The ten fields of the line, in the order of RFC 8785 (the keys of a `Map` are sorted).
#[must_use]
pub fn entschieden(eingabe: &Eingabe, entscheid: &Entscheid) -> Map<String, Value> {
    let push = eingabe.seite == Seite::Push;
    let mut z = Map::new();
    z.insert("aktionsname".to_owned(), Value::from("pushtor.entschieden"));
    z.insert("anzahl".to_owned(), Value::from(entscheid.anzahl));
    z.insert(
        "code".to_owned(),
        entscheid
            .code
            .map_or(Value::Null, |c| Value::from(c.text())),
    );
    z.insert(
        "ergebnis".to_owned(),
        Value::from(entscheid.ergebnis.text()),
    );
    z.insert("fassung".to_owned(), Value::from(2));
    let kopf = if push {
        eingabe.commits.last().map(|c| c.hash.as_str())
    } else {
        None
    };
    z.insert("kopf".to_owned(), kopf.map_or(Value::Null, Value::from));
    z.insert(
        "kunde".to_owned(),
        eingabe.kunde.as_deref().map_or(Value::Null, Value::from),
    );
    z.insert(
        "projekt".to_owned(),
        eingabe.projekt.as_deref().map_or(Value::Null, Value::from),
    );
    z.insert(
        "seite".to_owned(),
        Value::from(if push { "push" } else { "export" }),
    );
    let ziel =
        normalform(&eingabe.ziel.url).map(|n| formate::kette::sha256_hex(n.klein().as_bytes()));
    z.insert("ziel".to_owned(), ziel.map_or(Value::Null, Value::from));
    z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::Code;
    use crate::eingabe::{Commit, Identitaet, Ziel};
    use crate::entscheid::{Ergebnis, MAX_FUNDE};

    fn eingabe(seite: Seite, url: &str) -> Eingabe {
        let i = Identitaet {
            name: "Mira Muster".to_owned(),
            mail: "mira.muster@example.invalid".to_owned(),
        };
        Eingabe {
            seite,
            projekt: Some("p-beispiel".to_owned()),
            kunde: Some("k-beispiel".to_owned()),
            ziel: Ziel {
                url: url.to_owned(),
                zweig: Some("feature/x".to_owned()),
                hauptzweig: Some("main".to_owned()),
            },
            commits: if seite == Seite::Push {
                vec![
                    Commit {
                        hash: "1".repeat(40),
                        nachricht: "a".to_owned(),
                        autor: i.clone(),
                        committer: i.clone(),
                    },
                    Commit {
                        hash: "2".repeat(40),
                        nachricht: "b".to_owned(),
                        autor: i.clone(),
                        committer: i,
                    },
                ]
            } else {
                Vec::new()
            },
            aenderungen: Vec::new(),
            freigabe: None,
        }
    }

    fn entscheid(ergebnis: Ergebnis, code: Option<Code>, anzahl: usize) -> Entscheid {
        Entscheid {
            ergebnis,
            code,
            funde: Vec::new(),
            anzahl,
            weitere: anzahl.saturating_sub(MAX_FUNDE),
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: None,
        }
    }

    #[test]
    fn zehn_felder_in_fester_reihenfolge() {
        let e = eingabe(Seite::Push, "https://git.example.invalid/team/produkt.git");
        let z = entschieden(
            &e,
            &entscheid(Ergebnis::Abgelehnt, Some(Code::Sperrliste), 3),
        );
        let text = serde_json::to_string(&z).expect("line");
        let ziel = formate::kette::sha256_hex(b"git.example.invalid/team/produkt");
        assert_eq!(
            text,
            format!(
                "{{\"aktionsname\":\"pushtor.entschieden\",\"anzahl\":3,\"code\":\"et.sperrliste\",\"ergebnis\":\"abgelehnt\",\"fassung\":2,\"kopf\":\"{}\",\"kunde\":\"k-beispiel\",\"projekt\":\"p-beispiel\",\"seite\":\"push\",\"ziel\":\"{ziel}\"}}",
                "2".repeat(40)
            )
        );
        assert_eq!(z.len(), 10);
        // The hash is over the normal form in lower case: another spelling of the path gives the same value.
        let gross = eingabe(Seite::Push, "https://GIT.Example.Invalid/Team/Produkt.git");
        let z2 = entschieden(
            &gross,
            &entscheid(Ergebnis::Abgelehnt, Some(Code::Sperrliste), 3),
        );
        assert_eq!(z2["ziel"], z["ziel"]);
    }

    #[test]
    fn export_ohne_kopf_und_nicht_abbildbar_ohne_ziel() {
        let z = entschieden(
            &eingabe(
                Seite::Export,
                "https://git.example.invalid/team/produkt.git",
            ),
            &entscheid(Ergebnis::Erlaubt, None, 0),
        );
        assert_eq!(
            (
                z["kopf"].clone(),
                z["seite"].clone(),
                z["code"].clone(),
                z["ergebnis"].clone()
            ),
            (
                Value::Null,
                Value::from("export"),
                Value::Null,
                Value::from("erlaubt")
            )
        );
        let mut e = eingabe(Seite::Push, "file:///srv/beispiel/z9.git");
        e.projekt = None;
        e.kunde = None;
        let z = entschieden(&e, &entscheid(Ergebnis::NichtEingetragen, None, 0));
        assert_eq!(
            (z["ziel"].clone(), z["projekt"].clone(), z["kunde"].clone()),
            (Value::Null, Value::Null, Value::Null)
        );
        assert_eq!(z["ergebnis"], "nicht_eingetragen");
    }

    #[test]
    fn die_zeile_nennt_nur_die_normalform_als_pruefsumme() {
        let z = entschieden(
            &eingabe(
                Seite::Push,
                "https://nutzer@GIT.example.invalid:8443/Team/Produkt.git",
            ),
            &entscheid(Ergebnis::Erlaubt, None, 0),
        );
        // The hash is over the normal form in lower case, the path included (cases `a84-url-formen`).
        assert_eq!(
            z["ziel"],
            formate::kette::sha256_hex(b"git.example.invalid/team/produkt")
        );
        let text = serde_json::to_string(&z).expect("line");
        for nicht in ["nutzer", "8443", "feature/x", "Mira", "example.invalid/"] {
            assert!(!text.contains(nicht), "{nicht}");
        }
    }
}

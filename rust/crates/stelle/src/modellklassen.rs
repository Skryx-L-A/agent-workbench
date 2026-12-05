//! The entries of `modellklassen` for stage 16a at the point (contract 6, section 4, "Stufe 16a an der Stelle").
//!
//! The point takes the effective selection of the level `firma` alone, from the company default it reads itself with the
//! owner check of the service (the shell, `huelle::modellklassen_laden`, Unix only). A group or a person only narrows the
//! selection of the company (contract `regelebenen`, section 15.20), so this list is the widest of all: a person never
//! widens it at the point, and the service checks the narrower list of the person before. No entry comes from the input of
//! an operation. Pure: no file, no clock.

use regelebenen::Werte;
use regelebenen::vorgabe::Firmenvorgabe;
use start::Modelleintrag;

/// The source of the entries could not be read, is not safe, or holds a value that is not valid. The gate then blocks every
/// start with a customer (fail closed). It carries no detail: the point names no path and no content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unlesbar;

/// The entries of stage 16a at the point: `Ok` with the list of the level `firma` (empty without a company default),
/// `Err` for a source that cannot be read.
pub type Eintraege = Result<Vec<Modelleintrag>, Unlesbar>;

/// The effective entries of the level `firma` of the loaded company default `vorgabe`, with the classes `klassen` of the
/// settings file (contract 2). Only `werte` counts: `leseklassen` and the admins need no pseudonym here and give no entry.
///
/// # Errors
/// [`Unlesbar`] if the values of the file do not form a state (`firmenvorgabe.ladefehler`) or a value of `modellklassen` is
/// not valid (`ebenen.wert_ungueltig`): then every start with a customer is blocked (fail closed).
pub fn der_firma(vorgabe: &Firmenvorgabe, klassen: &[String]) -> Eintraege {
    let nur_werte = Firmenvorgabe {
        leseklassen: Vec::new(),
        ..vorgabe.clone()
    };
    let stand = nur_werte
        .stand(klassen.to_vec(), Vec::new(), Werte::default(), |_| None)
        .map_err(|_| Unlesbar)?;
    let liste = regelebenen::modellklassen::wirksam(&stand, None).map_err(|_| Unlesbar)?;
    Ok(liste
        .into_iter()
        .map(|m| Modelleintrag {
            anbieter: m.anbieter,
            modell: m.modell,
            klassen: m.klassen,
            sichere_vorgabe: m.sichere_vorgabe,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn klassen() -> Vec<String> {
        ["oeffentlich", "intern", "kundendaten"]
            .iter()
            .map(|k| (*k).to_owned())
            .collect()
    }

    // The point has no pseudonyms: `leseklassen` of the file must not reach the state, or a valid company default with a
    // class for an account would block every start with a customer. Only the entry of `werte` counts.
    #[test]
    fn die_leseklassen_der_vorgabe_sperren_nicht() {
        let inhalt = json!({"admins": ["konto-admin"],
            "leseklassen": [{"ebene": "nutzer", "wer": "konto-a", "klasse": "intern"}],
            "werte": {"modellklassen": [{"anbieter": "copilot", "klassen": ["oeffentlich", "intern"]}]}});
        let vorgabe =
            regelebenen::vorgabe::laden(inhalt.to_string().as_bytes()).expect("company default");
        assert_eq!(vorgabe.leseklassen.len(), 1);
        // with its `leseklassen` the file forms no state without a pseudonym
        assert!(
            vorgabe
                .stand(klassen(), Vec::new(), Werte::default(), |_| None)
                .is_err()
        );
        assert_eq!(
            der_firma(&vorgabe, &klassen()),
            Ok(vec![Modelleintrag {
                anbieter: "copilot".to_owned(),
                modell: None,
                klassen: vec!["oeffentlich".to_owned(), "intern".to_owned()],
                sichere_vorgabe: false,
            }])
        );
    }
}

//! The connection to the setting of the company (contract `kosten-auswertung`, section 3.1).
//!
//! The admin keys `kosten.auswertung`, `kosten.budgets`, `kosten.kunden` and `kosten.preise` stand on the level `firma` only
//! (direction `nur_firma`), and their one source is the field `werte` of the company default (`regelebenen` 15.12.6). The
//! program reads that file through the reader of the crate `vorgabe-leser` (H3 and H4, the same reader as the service and
//! "Lauf starten"), lays `werte` into the level `firma` of an otherwise empty state and calls the loader
//! `regelebenen::auswertung::kosten` (15.18) with it. Every error of the reader or the loader ends with `ka.vorgabe` and the
//! fixed code of the error as the reason (fail closed):
//!
//! - `firmenvorgabe.datei_unsicher`: file, folder or a parent breaks H3, or a call fails;
//! - `firmenvorgabe.ladefehler`: the bytes break H4;
//! - `ebenen.wert_ungueltig`: one of the four keys breaks its line of the catalogue.
//!
//! A missing file ("fehlt": exactly the file is missing, its folder and the parents passed H3) means: the company set no value.
//! The loader then gives the defaults, and the option is "aus" (decision of the orchestrator, 04.12.2026, for the reader).
//!
//! The state carries no classes, groups or admins: the four keys need none, and the program reads no other key. A value of
//! another key is not checked here; the service checks it.

use regelebenen::auswertung::{self, Kosten};
use regelebenen::katalog::Budgetart;
use regelebenen::vorgabe::{Firmenvorgabe, Vorgabefehler};
use regelebenen::{Stand, Werte};

use crate::kern::{Budget, Einstellung, Ziel};

/// The company default of the delivered build outside Windows (contract 2, point "Bezug"; `regelebenen` 15.12.4), owned by
/// the helper user. Its name is [`vorgabe_leser::NAME`].
pub const FIRMENVORGABE_PFAD: &str = "/etc/werkbank/vorgabe/firmenvorgabe.json";

/// The setting from the answer of the reader of the company default.
///
/// # Errors
/// The code of the reader (`firmenvorgabe.datei_unsicher`, `firmenvorgabe.ladefehler`) or of the loader
/// (`ebenen.wert_ungueltig`).
pub fn abbilden(
    gelesen: Result<Option<Firmenvorgabe>, Vorgabefehler>,
) -> Result<Einstellung, String> {
    let werte = gelesen
        .map_err(|f| f.text().to_owned())?
        .map(|fv| fv.werte)
        .unwrap_or_default();
    let stand = Stand {
        werte: Werte {
            firma: werte,
            ..Werte::default()
        },
        ..Stand::default()
    };
    aus_stand(&stand)
}

/// The setting from a state of the levels that the caller loaded already, such as the service (contract section 15.3):
/// the same loader and the same mapping as [`abbilden`], without reading a file.
///
/// # Errors
/// The code of the loader (`ebenen.wert_ungueltig`).
pub fn aus_stand(stand: &Stand) -> Result<Einstellung, String> {
    auswertung::kosten(stand)
        .map(|k| umsetzen(&k))
        .map_err(|f| f.code().to_owned())
}

/// The result of the loader as the setting of the core. A limit outside `u64` cannot pass the catalogue; it would become 0,
/// which [`Einstellung::gueltig`] refuses (`kosten.einstellung_ungueltig`).
fn umsetzen(k: &Kosten) -> Einstellung {
    Einstellung {
        an: k.an,
        budgets: k
            .budgets
            .iter()
            .map(|b| Budget {
                ziel: match b.art {
                    Budgetart::Projekt => Ziel::Projekt(b.kennung.clone()),
                    Budgetart::Kunde => Ziel::Kunde(b.kennung.clone()),
                },
                grenze: u64::try_from(b.grenze).unwrap_or(0),
            })
            .collect(),
        kunden: k.kunden.clone(),
        waehrung: k.waehrung.clone(),
        einheit: k.einheit.map(u32::from),
    }
}

/// The setting from the company default at `pfad`, read with the owner `eigner`.
///
/// # Errors
/// As [`abbilden`].
pub fn lesen(pfad: &str, eigner: vorgabe_leser::Eigner) -> Result<Einstellung, String> {
    abbilden(vorgabe_leser::pruefen_oder_fehlt(pfad, eigner))
}

/// The setting of the evaluation for the program: the company default of this system with the helper user as owner and
/// its parents checked. Under Windows the file is `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`, with
/// `%ProgramData%` from the system; without it the file is unsafe.
///
/// # Errors
/// As [`abbilden`].
pub fn einstellung() -> Result<Einstellung, String> {
    #[cfg(windows)]
    let pfad = match winsys::programmdaten() {
        Ok(p) => format!(
            "{}\\{}\\{}\\{}",
            p.display(),
            vorgabe_leser::EBENE_WINDOWS,
            vorgabe_leser::ORDNER_WINDOWS,
            vorgabe_leser::NAME
        ),
        Err(_) => return Err(Vorgabefehler::DateiUnsicher.text().to_owned()),
    };
    #[cfg(not(windows))]
    let pfad = FIRMENVORGABE_PFAD.to_owned();
    lesen(&pfad, vorgabe_leser::Eigner::helfer())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use regelebenen::vorgabe::{self, Vorgabefehler};
    use serde_json::json;

    use super::{FIRMENVORGABE_PFAD, abbilden};
    use crate::kern::{Budget, Einstellung, Ziel};

    fn geladen(
        inhalt: &serde_json::Value,
    ) -> Result<Option<vorgabe::Firmenvorgabe>, Vorgabefehler> {
        vorgabe::laden(inhalt.to_string().as_bytes()).map(Some)
    }

    #[test]
    fn werte_der_firma_werden_die_einstellung() {
        let e = abbilden(geladen(&json!({"admins": [], "leseklassen": [], "werte": {
            "kosten.auswertung": true,
            "kosten.budgets": [{"projekt": "p-eins", "grenze": 10}, {"kunde": "k-eins", "grenze": 1_000_000_000_000_000_i64}],
            "kosten.kunden": {"p-eins": "k-eins"},
            "kosten.preise": {"waehrung": "EUR", "einheit": 9, "routen": {}}
        }})))
        .expect("Einstellung");
        assert_eq!(
            e,
            Einstellung {
                an: true,
                budgets: vec![
                    Budget {
                        ziel: Ziel::Kunde("k-eins".to_owned()),
                        grenze: 1_000_000_000_000_000,
                    },
                    Budget {
                        ziel: Ziel::Projekt("p-eins".to_owned()),
                        grenze: 10,
                    },
                ],
                kunden: BTreeMap::from([("p-eins".to_owned(), "k-eins".to_owned())]),
                waehrung: Some("EUR".to_owned()),
                einheit: Some(9),
            }
        );
        assert!(e.gueltig());
    }

    #[test]
    fn ohne_werte_und_ohne_datei_aus() {
        let leer = Einstellung {
            an: false,
            budgets: Vec::new(),
            kunden: BTreeMap::new(),
            waehrung: None,
            einheit: None,
        };
        assert_eq!(abbilden(Ok(None)), Ok(leer.clone()));
        assert_eq!(
            abbilden(geladen(&json!({"admins": [], "leseklassen": []}))),
            Ok(leer)
        );
    }

    #[test]
    fn fehler_bleiben_fail_closed() {
        assert_eq!(
            abbilden(Err(Vorgabefehler::DateiUnsicher)),
            Err("firmenvorgabe.datei_unsicher".to_owned())
        );
        assert_eq!(
            abbilden(Err(Vorgabefehler::Ladefehler)),
            Err("firmenvorgabe.ladefehler".to_owned())
        );
        // H4 checks the form of the file only; an invalid value of one of the four keys reaches the loader of 15.18
        for werte in [
            json!({"kosten.auswertung": "ja"}),
            json!({"kosten.budgets": [{"projekt": "p-eins", "grenze": 0}]}),
            json!({"kosten.kunden": {"p-eins": "K"}}),
            json!({"kosten.preise": {"waehrung": "EUR", "einheit": 10, "routen": {}}}),
        ] {
            let e = abbilden(geladen(
                &json!({"admins": [], "leseklassen": [], "werte": werte}),
            ));
            assert_eq!(e, Err("ebenen.wert_ungueltig".to_owned()), "{werte}");
        }
        // a value of another key is not read here
        let fremd = json!({"admins": [], "leseklassen": [], "werte": {"optionen.lokale_ca": "ja"}});
        assert_eq!(abbilden(geladen(&fremd)).map(|e| e.an), Ok(false));
    }

    #[test]
    fn ort_der_vorgabe() {
        assert_eq!(
            FIRMENVORGABE_PFAD,
            "/etc/werkbank/vorgabe/firmenvorgabe.json"
        );
    }
}

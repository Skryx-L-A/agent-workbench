//! The mark `attestiert` and the target of the embedding (contract `modellwahl`, section 11, addendum A159) through
//! [`crate::endpunkt`]. All data are invented.

use einstellungen::json::{Wert, lesen};

use crate::endpunkt::{
    CODE_EINBETTUNG_UNBEKANNT, Einbettung, Endpunkt, GRENZE_ATTESTIERT, GRENZE_CLOUD, GRENZE_LOKAL,
    Standort, einbettung, endpunkt,
};

fn wert(text: &str) -> Wert {
    lesen(text.as_bytes()).expect("json")
}

/// The providers of a registry with an attested, a normal and a local endpoint, in the form of contract 7.
const REGISTRY: &str = r#"[
 {"schluessel": "anb-attestiert", "art": "cloud", "protokoll": "chat", "ziel": null, "halter": "anb-attestiert", "attestiert": true},
 {"schluessel": "anb-cloud-a", "art": "cloud", "protokoll": "messages", "ziel": null, "halter": "anb-cloud-a"},
 {"schluessel": "anb-lokal", "art": "lokal", "protokoll": "chat", "ziel": "http://127.0.0.1:11434", "halter": null}
]"#;

fn registry() -> Vec<Endpunkt> {
    match wert(REGISTRY) {
        Wert::Liste(l) => l
            .iter()
            .map(|e| endpunkt(e).expect("valid entry"))
            .collect(),
        _ => panic!("no list"),
    }
}

/// The acceptance of A159: the mark is visible per endpoint; the embedding stays local while the admin sets nothing.
#[test]
fn a159_abnahme_merkmal_und_einbettung() {
    let r = registry();
    let merkmale: Vec<(&str, bool, &str)> = r
        .iter()
        .map(|e| (e.anbieter.as_str(), e.attestiert, e.merkmal()))
        .collect();
    assert_eq!(
        merkmale,
        [
            ("anb-attestiert", true, "attestiert"),
            ("anb-cloud-a", false, "nicht attestiert"),
            ("anb-lokal", false, "lokal"),
        ]
    );
    assert_eq!(
        r.iter().map(Endpunkt::grenze).collect::<Vec<_>>(),
        [GRENZE_ATTESTIERT, GRENZE_CLOUD, GRENZE_LOKAL]
    );
    let w = einbettung(None, &r);
    assert_eq!((w.ziel, w.hinweis), (Einbettung::Lokal, None));
    // The admin names the attested endpoint: the embedding goes there.
    let w = einbettung(Some("anb-attestiert"), &r);
    assert_eq!((w.ziel, w.hinweis), (Einbettung::Endpunkt(&r[0]), None));
    // A normal cloud endpoint is also a valid choice of the admin; the data gate still decides per unit.
    let w = einbettung(Some("anb-cloud-a"), &r);
    assert_eq!(w.ziel, Einbettung::Endpunkt(&r[1]));
}

/// A name that is no endpoint keeps the embedding local and gives the hint; the comparison is byte for byte.
#[test]
fn einbettung_unbekannt_bleibt_lokal() {
    let r = registry();
    for falsch in ["anb-fehlt", "ANB-ATTESTIERT", " anb-attestiert", ""] {
        let w = einbettung(Some(falsch), &r);
        assert_eq!(
            (w.ziel, w.hinweis),
            (Einbettung::Lokal, Some(CODE_EINBETTUNG_UNBEKANNT)),
            "{falsch:?}"
        );
    }
    let w = einbettung(Some("anb-lokal"), &[]);
    assert_eq!(w.hinweis, Some(CODE_EINBETTUNG_UNBEKANNT));
}

/// The reader of one entry: default not attested, fail closed for every wrong value.
#[test]
fn endpunkt_liest_fail_closed() {
    assert_eq!(
        endpunkt(&wert(r#"{"schluessel": "a", "art": "cloud"}"#)),
        Some(Endpunkt {
            anbieter: "a".to_owned(),
            standort: Standort::Cloud,
            attestiert: false,
        })
    );
    assert_eq!(
        endpunkt(&wert(
            r#"{"schluessel": "a", "art": "lokal", "attestiert": false}"#
        ))
        .map(|e| e.standort),
        Some(Standort::Lokal)
    );
    for falsch in [
        r#"{"schluessel": "a", "art": "lokal", "attestiert": true}"#,
        r#"{"schluessel": "a", "art": "cloud", "attestiert": "ja"}"#,
        r#"{"schluessel": "a", "art": "cloud", "attestiert": null}"#,
        r#"{"schluessel": "a", "art": "cloud", "attestiert": 1}"#,
        r#"{"schluessel": "a", "art": "Cloud"}"#,
        r#"{"schluessel": "a"}"#,
        r#"{"art": "cloud"}"#,
        r#"{"schluessel": "A", "art": "cloud"}"#,
        r#"{"schluessel": "-a", "art": "cloud"}"#,
        r#"{"schluessel": 1, "art": "cloud"}"#,
        r#"["a", "cloud"]"#,
        "null",
    ] {
        assert_eq!(endpunkt(&wert(falsch)), None, "{falsch}");
    }
}

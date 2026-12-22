//! Rule D17 (addendum of 18.12.2026, separate highest class): a class of `strenge_klassen` goes only to a route whose class
//! is exactly this class. All data are invented.

use datentor::{Art, Einheit, Grund, Kunde, Route, Vorgabe, VorgabeFehler, darf};

fn s(x: &str) -> String {
    x.to_owned()
}

fn route(schluessel: &str, klasse: &str) -> Route {
    Route {
        schluessel: s(schluessel),
        art: Art::Lokal,
        klasse: Some(s(klasse)),
    }
}

/// Four classes, the strict one below the highest, as a company may order them; one local route per class.
fn vorgabe() -> Vorgabe {
    Vorgabe::neu(
        vec![s("oeffentlich"), s("intern"), s("streng"), s("kunde")],
        None,
        vec![
            route("r-intern", "intern"),
            route("r-streng", "streng"),
            route("r-kunde", "kunde"),
        ],
        vec![Kunde {
            schluessel: s("k-a"),
            erlaubt: vec![s("r-intern"), s("r-streng"), s("r-kunde")],
            verboten: vec![],
        }],
        vec![],
    )
    .expect("valid settings")
}

fn grund(v: &Vorgabe, klasse: &str, route: &str, kunde: Option<&str>) -> Grund {
    darf(
        v,
        &Einheit {
            klasse: Some(klasse),
        },
        Some(route),
        kunde,
    )
    .grund
}

#[test]
fn strenge_klasse_nur_auf_ihrer_route() {
    let v = vorgabe()
        .mit_strengen_klassen(&[s("streng")])
        .expect("valid list");
    assert_eq!(v.strenge_klassen(), vec!["streng"]);
    // a route of a higher class does not take the strict class, with or without a customer
    assert_eq!(
        grund(&v, "streng", "r-kunde", None),
        Grund::KlasseNurEigeneRoute
    );
    assert_eq!(
        grund(&v, "streng", "r-kunde", Some("k-a")),
        Grund::KlasseNurEigeneRoute
    );
    // the route of exactly this class takes it
    assert_eq!(grund(&v, "streng", "r-streng", None), Grund::Frei);
    assert_eq!(grund(&v, "streng", "r-streng", Some("k-a")), Grund::Frei);
    // a lower route keeps D6, which comes first
    assert_eq!(
        grund(&v, "streng", "r-intern", None),
        Grund::KlasseUeberRoute
    );
    // other classes are not touched: lower classes on higher routes stay free
    assert_eq!(grund(&v, "intern", "r-kunde", None), Grund::Frei);
    assert_eq!(grund(&v, "intern", "r-streng", None), Grund::Frei);
    assert_eq!(grund(&v, "kunde", "r-kunde", Some("k-a")), Grund::Frei);
}

#[test]
fn ohne_liste_gilt_d6_allein() {
    let v = vorgabe();
    assert_eq!(v.strenge_klassen(), Vec::<&str>::new());
    assert_eq!(grund(&v, "streng", "r-kunde", None), Grund::Frei);
}

#[test]
fn liste_wird_geprueft() {
    assert_eq!(
        vorgabe().mit_strengen_klassen(&[s("geheim")]).err(),
        Some(VorgabeFehler::StrengeKlasseUnbekannt(s("geheim")))
    );
    assert_eq!(
        vorgabe()
            .mit_strengen_klassen(&[s("streng"), s("streng")])
            .err(),
        Some(VorgabeFehler::SchluesselDoppelt(s("streng")))
    );
    let zwei = vorgabe()
        .mit_strengen_klassen(&[s("kunde"), s("streng")])
        .expect("valid list");
    assert_eq!(zwei.strenge_klassen(), vec!["kunde", "streng"]);
    assert_eq!(
        VorgabeFehler::StrengeKlasseUnbekannt(s("geheim")).to_string(),
        "class \"geheim\" of strenge_klassen is not in klassen"
    );
}

#[test]
fn code_und_meldung() {
    assert_eq!(
        Grund::KlasseNurEigeneRoute.code(),
        "klasse-nur-eigene-route"
    );
    let v = vorgabe()
        .mit_strengen_klassen(&[s("streng")])
        .expect("valid list");
    let a = darf(
        &v,
        &Einheit {
            klasse: Some("streng"),
        },
        Some("r-kunde"),
        None,
    );
    assert!(!a.darf());
    assert_eq!(a.klasse.as_deref(), Some("streng"));
    assert_eq!(
        a.meldung(Some("r-kunde")),
        "Klasse der Einheit darf nur auf eine Route ihrer Klasse, nicht auf Route r-kunde"
    );
}

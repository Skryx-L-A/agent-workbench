//! Unit tests of the rules D2 to D15 and of the checks of `Vorgabe::neu` (contract sections 2 to 4). All data are invented.

use datentor::{
    Antwort, Art, Einheit, Freigabe, Grund, Kunde, MODELLKLASSEN_MAX, Modellbezug, Modellklassen,
    Rolle, Route, Vorgabe, VorgabeFehler, darf, darf_modell,
};

fn s(x: &str) -> String {
    x.to_owned()
}

fn route(schluessel: &str, art: Art, klasse: Option<&str>) -> Route {
    Route {
        schluessel: s(schluessel),
        art,
        klasse: klasse.map(s),
    }
}

fn kunde(schluessel: &str, erlaubt: &[&str], verboten: &[&str]) -> Kunde {
    Kunde {
        schluessel: s(schluessel),
        erlaubt: erlaubt.iter().map(|x| s(x)).collect(),
        verboten: verboten.iter().map(|x| s(x)).collect(),
    }
}

fn freigabe(route: &str, kunde: &str) -> Freigabe {
    Freigabe {
        route: s(route),
        kunde: s(kunde),
    }
}

fn klassen() -> Vec<String> {
    vec![s("oeffentlich"), s("intern"), s("kundendaten")]
}

fn routen() -> Vec<Route> {
    vec![
        route("c-oef", Art::Cloud, Some("oeffentlich")),
        route("c-int", Art::Cloud, Some("intern")),
        route("c-kd", Art::Cloud, Some("kundendaten")),
        route("l-oef", Art::Lokal, Some("oeffentlich")),
        route("l-int", Art::Lokal, Some("intern")),
        route("l-kd", Art::Lokal, Some("kundendaten")),
        route("l-ohne", Art::Lokal, None),
        route("c-ohne", Art::Cloud, None),
    ]
}

fn kunden() -> Vec<Kunde> {
    vec![
        kunde("k-a", &["l-kd", "c-kd", "c-int", "l-int", "c-oef"], &[]),
        kunde("k-b", &["l-kd", "c-kd"], &[]),
        kunde("k-v", &["l-kd", "c-kd"], &["l-kd"]),
        kunde("k-vo", &[], &["c-kd"]),
        kunde("k-leer", &[], &[]),
        kunde("k-c", &["c-kd", "l-kd"], &[]),
    ]
}

fn vorgabe_mit(stufe: Option<&str>) -> Vorgabe {
    Vorgabe::neu(
        klassen(),
        stufe.map(s),
        routen(),
        kunden(),
        vec![freigabe("c-kd", "k-a"), freigabe("c-int", "k-a")],
    )
    .expect("valid settings")
}

fn vorgabe() -> Vorgabe {
    vorgabe_mit(None)
}

/// The provider of the questions: its entry in `modellklassen` (addendum A194) allows every class of the settings, so the
/// rules D2 to D15 decide as before the addendum. Settings with other classes than [`klassen`] keep no entry; a question on
/// them reaches no cloud route with the highest class (D16 is tested on its own below).
const ANB: &str = "anb-a";

fn frage(v: &Vorgabe, klasse: Option<&str>, route: Option<&str>, kunde: Option<&str>) -> Antwort {
    let alle = Modellklassen {
        anbieter: s(ANB),
        modell: None,
        klassen: klassen(),
    };
    let v = v
        .clone()
        .mit_modellklassen(vec![alle])
        .unwrap_or_else(|_| v.clone());
    let bezug = Modellbezug {
        anbieter: Some(ANB),
        modell: None,
        rolle: Rolle::Arbeitet,
    };
    darf_modell(&v, &Einheit { klasse }, route, kunde, &[bezug])
}

/// The answer must have this reason and this effective class.
#[track_caller]
fn erwarte(a: &Antwort, grund: Grund, klasse: Option<&str>) {
    assert_eq!(a.grund, grund, "reason of {a:?}");
    assert_eq!(a.klasse.as_deref(), klasse, "class of {a:?}");
    assert_eq!(a.darf(), grund == Grund::Frei);
}

#[test]
fn d2_route_fehlt() {
    let v = vorgabe();
    erwarte(
        &frage(&v, Some("intern"), None, None),
        Grund::RouteFehlt,
        Some("intern"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some(""), None),
        Grund::RouteFehlt,
        Some("intern"),
    );
    // The route is not trimmed: a blank is a route that does not exist (D3, D14).
    erwarte(
        &frage(&v, Some("intern"), Some(" "), None),
        Grund::RouteOhneKlasse,
        Some("intern"),
    );
    // D2 comes before D3 and D4; the class is still given as far as it is valid.
    erwarte(
        &frage(&v, Some("geheim"), None, None),
        Grund::RouteFehlt,
        None,
    );
    erwarte(&frage(&v, None, None, None), Grund::RouteFehlt, None);
    erwarte(
        &frage(&v, Some("oeffentlich"), None, Some("k-a")),
        Grund::RouteFehlt,
        Some("oeffentlich"),
    );
}

#[test]
fn d3_route_ohne_klasse() {
    let v = vorgabe();
    erwarte(
        &frage(&v, Some("intern"), Some("gibt-es-nicht"), None),
        Grund::RouteOhneKlasse,
        Some("intern"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some("l-ohne"), None),
        Grund::RouteOhneKlasse,
        Some("intern"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some("c-ohne"), None),
        Grund::RouteOhneKlasse,
        Some("intern"),
    );
    // D3 comes before D4.
    erwarte(
        &frage(&v, Some("geheim"), Some("l-ohne"), None),
        Grund::RouteOhneKlasse,
        None,
    );
    erwarte(
        &frage(&v, Some("geheim"), Some("gibt-es-nicht"), Some("k-a")),
        Grund::RouteOhneKlasse,
        None,
    );
    // D3 comes before D6 and D7..D11.
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-ohne"), None),
        Grund::RouteOhneKlasse,
        Some("kundendaten"),
    );
}

#[test]
fn d4_einheit_ohne_klasse() {
    let v = vorgabe();
    for k in [
        "geheim", "", "INTERN", " intern", "intern ", "intern\n", "inter", "internx",
    ] {
        erwarte(
            &frage(&v, Some(k), Some("l-kd"), None),
            Grund::EinheitOhneKlasse,
            None,
        );
        erwarte(
            &frage(&v, Some(k), Some("l-kd"), Some("k-a")),
            Grund::EinheitOhneKlasse,
            None,
        );
    }
}

#[test]
fn d5_wirksame_klasse() {
    // D4 and D5 (addendum of 18.12.2026): a unit without a class is blocked, whatever the vorgabestufe, with and without a
    // customer, for the bare `darf` and with a model that sees every class.
    for stufe in [
        None,
        Some("oeffentlich"),
        Some("intern"),
        Some("kundendaten"),
    ] {
        let v = vorgabe_mit(stufe);
        for (weg, kunde) in [
            ("l-kd", Some("k-a")),
            ("l-kd", None),
            ("l-int", None),
            ("c-oef", None),
            ("c-kd", Some("k-a")),
        ] {
            erwarte(
                &frage(&v, None, Some(weg), kunde),
                Grund::EinheitOhneKlasse,
                None,
            );
            erwarte(
                &darf(&v, &Einheit { klasse: None }, Some(weg), kunde),
                Grund::EinheitOhneKlasse,
                None,
            );
        }
    }
    // The customer does not raise the class: the own class counts, and the customer rules decide on their own axis.
    let v = vorgabe();
    for k in ["oeffentlich", "intern", "kundendaten"] {
        let hoch = k == "kundendaten";
        erwarte(
            &frage(&v, Some(k), Some("l-int"), Some("k-a")),
            if hoch {
                Grund::KlasseUeberRoute
            } else {
                Grund::Frei
            },
            Some(k),
        );
        erwarte(
            &frage(&v, Some(k), Some("l-kd"), Some("k-a")),
            Grund::Frei,
            Some(k),
        );
        erwarte(
            &frage(&v, Some(k), Some("l-kd"), None),
            if hoch { Grund::KundeFehlt } else { Grund::Frei },
            Some(k),
        );
        // k-b does not allow l-int: below the class of the route the customer rule decides (D10).
        erwarte(
            &frage(&v, Some(k), Some("l-int"), Some("k-b")),
            if hoch {
                Grund::KlasseUeberRoute
            } else {
                Grund::RouteFuerKundeNichtErlaubt
            },
            Some(k),
        );
    }
    // The empty text is a customer without an entry (D8, D14); the class stays.
    erwarte(
        &frage(&v, Some("intern"), Some("l-kd"), Some("")),
        Grund::KundeOhneEintrag,
        Some("intern"),
    );
}

/// The releases of [`vorgabe_mit`], written out for the checks below.
const FREIGABEN: [(&str, &str); 2] = [("c-kd", "k-a"), ("c-int", "k-a")];

/// The conditions of the contract for one allowed question, written out without the rules of the crate (addendum of
/// 18.12.2026): the unit has a class of the settings and the answer names it (D4, D5); the route has a class and the own
/// class lies at or below it (D3, D6); the highest class has a customer (D7); a unit with a customer, whatever its class,
/// has a customer entry that allows the route and does not forbid it, and on a cloud route a release of the pair (D8 to
/// D11); the highest class on a cloud route needs a model that sees it (D16). `modell_sieht_alles` says whether the
/// question names a model whose entry holds every class.
fn erlaubnis_haelt_den_vertrag(
    v: &Vorgabe,
    klasse: Option<&str>,
    route: &str,
    kunde: Option<&str>,
    modell_sieht_alles: bool,
    a: &Antwort,
) -> Result<(), String> {
    let hoechste = v.klassen().len() - 1;
    let r = v.route(route).ok_or("unknown route")?;
    let routenrang = r
        .klasse
        .as_deref()
        .and_then(|k| v.rang(k))
        .ok_or("route without a class")?;
    let eigene = v
        .rang(klasse.ok_or("unit without a class")?)
        .ok_or("unit with an unknown class")?;
    if a.klasse.as_deref() != klasse {
        return Err(format!("effective class {:?}", a.klasse));
    }
    if eigene > routenrang {
        return Err("class above the route".into());
    }
    if eigene == hoechste && r.art == Art::Cloud && !modell_sieht_alles {
        return Err("highest class to a model without it".into());
    }
    let Some(k) = kunde else {
        return if eigene == hoechste {
            Err("highest class without a customer".into())
        } else {
            Ok(())
        };
    };
    let eintrag = v.kunde(k).ok_or("customer without an entry")?;
    if eintrag.verboten.iter().any(|x| x == route) {
        return Err("route forbidden for the customer".into());
    }
    if !eintrag.erlaubt.iter().any(|x| x == route) {
        return Err("route not allowed for the customer".into());
    }
    if r.art == Art::Cloud && !FREIGABEN.contains(&(route, k)) {
        return Err("unit of a customer on a cloud route without a release".into());
    }
    Ok(())
}

/// Every allowance over all units (each class, none, an unknown one), routes, customers (none, the empty text, each entry,
/// an unknown one) and every vorgabestufe holds the conditions of the contract; with the bare `darf` (no model entry) and
/// with a model that sees every class. Class and customer are separate axes (addendum of 18.12.2026): the own class meets
/// the route and the model, and every unit with a customer meets the customer rules.
#[test]
fn jede_erlaubnis_haelt_den_vertrag() {
    let einheiten = [
        None,
        Some("oeffentlich"),
        Some("intern"),
        Some("kundendaten"),
        Some("geheim"),
    ];
    let mut wege: Vec<Option<&str>> = vec![None, Some("gibt-es-nicht")];
    let routen = routen();
    wege.extend(routen.iter().map(|r| Some(r.schluessel.as_str())));
    let kunden = [
        None,
        Some(""),
        Some("k-a"),
        Some("k-b"),
        Some("k-v"),
        Some("k-vo"),
        Some("k-leer"),
        Some("k-c"),
        Some("k-x"),
    ];
    let (mut mit_kunde, mut ohne_kunde, mut kunde_unter_hoechster) = (0, 0, 0);
    for stufe in [
        None,
        Some("oeffentlich"),
        Some("intern"),
        Some("kundendaten"),
    ] {
        let v = vorgabe_mit(stufe);
        for klasse in einheiten {
            for weg in &wege {
                for kunde in kunden {
                    for (a, alles) in [
                        (darf(&v, &Einheit { klasse }, *weg, kunde), false),
                        (frage(&v, klasse, *weg, kunde), true),
                    ] {
                        if !a.darf() {
                            continue;
                        }
                        if kunde.is_some() {
                            mit_kunde += 1;
                            if klasse != Some("kundendaten") {
                                kunde_unter_hoechster += 1;
                            }
                        } else {
                            ohne_kunde += 1;
                        }
                        let route = weg.expect("an allowance has a route");
                        if let Err(e) =
                            erlaubnis_haelt_den_vertrag(&v, klasse, route, kunde, alles, &a)
                        {
                            panic!("{e}: {stufe:?} {klasse:?} {route} {kunde:?} {alles} {a:?}");
                        }
                    }
                }
            }
        }
    }
    // Positive control: the loop met allowances at all, with and without a customer, and with a customer below the
    // highest class (the new axis).
    assert!(
        mit_kunde > 10 && ohne_kunde > 10 && kunde_unter_hoechster > 10,
        "{mit_kunde} {ohne_kunde} {kunde_unter_hoechster}"
    );
}

/// The counter-check of the addendum of 18.12.2026 over every combination of settings (each vorgabestufe, with and without
/// releases, with and without a model entry for every class), unit, route, customer and recipient list: no unit with a
/// customer reaches a cloud route without the release for the pair, and no unit without a valid class gets an allowance.
/// It counts the cloud allowances with a customer, so the check is not empty.
#[test]
fn keine_kundeneinheit_ohne_freigabe_in_der_cloud_und_ohne_klasse_nie() {
    let einheiten = [
        None,
        Some(""),
        Some("geheim"),
        Some("oeffentlich"),
        Some("intern"),
        Some("kundendaten"),
    ];
    let routen = routen();
    let mut wege: Vec<Option<&str>> = vec![None, Some(""), Some("gibt-es-nicht")];
    wege.extend(routen.iter().map(|r| Some(r.schluessel.as_str())));
    let kundenwerte = [
        None,
        Some(""),
        Some("k-a"),
        Some("k-b"),
        Some("k-v"),
        Some("k-vo"),
        Some("k-leer"),
        Some("k-c"),
        Some("k-x"),
    ];
    let alle = Modellklassen {
        anbieter: s(ANB),
        modell: None,
        klassen: klassen(),
    };
    let mit = Modellbezug {
        anbieter: Some(ANB),
        modell: None,
        rolle: Rolle::Arbeitet,
    };
    let empfaenger: [&[Modellbezug<'_>]; 4] = [&[], &[Modellbezug::default()], &[mit], &[mit, mit]];
    let mut cloud_mit_kunde = 0;
    for stufe in [
        None,
        Some("oeffentlich"),
        Some("intern"),
        Some("kundendaten"),
    ] {
        for (freigaben, mit_freigabe) in [
            (
                vec![freigabe("c-kd", "k-a"), freigabe("c-int", "k-a")],
                true,
            ),
            (vec![], false),
        ] {
            let ohne_eintrag =
                Vorgabe::neu(klassen(), stufe.map(s), routen.clone(), kunden(), freigaben)
                    .expect("valid settings");
            let mit_eintrag = ohne_eintrag
                .clone()
                .mit_modellklassen(vec![alle.clone()])
                .expect("valid entry");
            for v in [&ohne_eintrag, &mit_eintrag] {
                for klasse in einheiten {
                    for weg in &wege {
                        for kunde in kundenwerte {
                            for e in empfaenger {
                                let a = darf_modell(v, &Einheit { klasse }, *weg, kunde, e);
                                if !a.darf() {
                                    continue;
                                }
                                let gueltig = klasse.and_then(|k| v.rang(k)).is_some();
                                assert!(
                                    gueltig,
                                    "allowance without a valid class: {klasse:?} {weg:?} {kunde:?}"
                                );
                                let route = weg
                                    .and_then(|r| v.route(r))
                                    .expect("an allowance has a route");
                                if let (Some(k), Art::Cloud) = (kunde, route.art) {
                                    assert!(
                                        mit_freigabe
                                            && FREIGABEN.contains(&(route.schluessel.as_str(), k)),
                                        "customer unit to the cloud without a release: {klasse:?} {weg:?} {k:?}"
                                    );
                                    cloud_mit_kunde += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // Positive control: units of a customer did reach a cloud route with the release.
    assert!(cloud_mit_kunde > 10, "{cloud_mit_kunde}");
}

#[test]
fn d6_klassenordnung() {
    let v = vorgabe();
    let namen = ["oeffentlich", "intern", "kundendaten"];
    let routen = ["l-oef", "l-int", "l-kd"];
    for (u, einheit) in namen.iter().enumerate() {
        for (r, route) in routen.iter().enumerate() {
            let a = frage(&v, Some(einheit), Some(route), None);
            let grund = if u > r {
                Grund::KlasseUeberRoute
            } else if u == 2 {
                Grund::KundeFehlt
            } else {
                Grund::Frei
            };
            erwarte(&a, grund, Some(einheit));
        }
    }
    // A single class: unit and route are on the same step.
    let eine = Vorgabe::neu(
        vec![s("nur")],
        None,
        vec![route("r", Art::Lokal, Some("nur"))],
        vec![kunde("k", &["r"], &[])],
        vec![],
    )
    .expect("valid settings");
    erwarte(
        &frage(&eine, Some("nur"), Some("r"), Some("k")),
        Grund::Frei,
        Some("nur"),
    );
    erwarte(
        &frage(&eine, Some("nur"), Some("r"), None),
        Grund::KundeFehlt,
        Some("nur"),
    );
    erwarte(
        &frage(&eine, None, Some("r"), Some("k")),
        Grund::EinheitOhneKlasse,
        None,
    );
}

#[test]
fn d6_vier_klassen_haengt_an_der_stellung() {
    // The gate compares positions and knows no class name (A29).
    let v = Vorgabe::neu(
        vec![s("a"), s("b"), s("c"), s("d")],
        Some(s("b")),
        vec![
            route("rb", Art::Lokal, Some("b")),
            route("rc", Art::Lokal, Some("c")),
        ],
        vec![],
        vec![],
    )
    .expect("valid settings");
    erwarte(
        &frage(&v, Some("c"), Some("rb"), None),
        Grund::KlasseUeberRoute,
        Some("c"),
    );
    erwarte(
        &frage(&v, Some("b"), Some("rc"), None),
        Grund::Frei,
        Some("b"),
    );
    erwarte(
        &frage(&v, None, Some("rb"), None),
        Grund::EinheitOhneKlasse,
        None,
    );
    erwarte(
        &frage(&v, Some("d"), Some("rc"), None),
        Grund::KlasseUeberRoute,
        Some("d"),
    );
    // The customer does not raise `a` to `d`; it has no entry (D8).
    erwarte(
        &frage(&v, Some("a"), Some("rb"), Some("k")),
        Grund::KundeOhneEintrag,
        Some("a"),
    );
}

#[test]
fn d7_kunde_fehlt() {
    let v = vorgabe();
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-kd"), None),
        Grund::KundeFehlt,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, None, Some("l-kd"), None),
        Grund::EinheitOhneKlasse,
        None,
    );
    // Not customer data: no customer needed, whatever route.
    erwarte(
        &frage(&v, Some("intern"), Some("l-kd"), None),
        Grund::Frei,
        Some("intern"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some("c-kd"), None),
        Grund::Frei,
        Some("intern"),
    );
}

#[test]
fn d8_bis_d10_kundenvorgabe() {
    let v = vorgabe();
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-kd"), Some("k-x")),
        Grund::KundeOhneEintrag,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some("l-kd"), Some("k-x")),
        Grund::KundeOhneEintrag,
        Some("intern"),
    );
    // D9: forbidden goes before allowed, and before D10.
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-kd"), Some("k-v")),
        Grund::RouteFuerKundeVerboten,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-kd"), Some("k-vo")),
        Grund::RouteFuerKundeVerboten,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-kd"), Some("k-vo")),
        Grund::RouteFuerKundeNichtErlaubt,
        Some("kundendaten"),
    );
    // D10: a customer without a list allows nothing; a route not in the list is not allowed.
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-kd"), Some("k-leer")),
        Grund::RouteFuerKundeNichtErlaubt,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-kd"), Some("k-leer")),
        Grund::RouteFuerKundeNichtErlaubt,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, Some("kundendaten"), Some("l-kd"), Some("k-b")),
        Grund::Frei,
        Some("kundendaten"),
    );
    // The list of another customer does not count.
    erwarte(
        &frage(&v, Some("oeffentlich"), Some("l-kd"), Some("k-leer")),
        Grund::RouteFuerKundeNichtErlaubt,
        Some("oeffentlich"),
    );
}

/// Below the class of the route a unit with a customer needs the customer rules and the release (addendum of 18.12.2026):
/// (c-int, k-a) is released, (c-kd, k-b) and (c-oef, k-a) are not; k-b does not allow c-int.
#[test]
fn d11_gilt_auch_unter_der_klasse_der_route() {
    let v = vorgabe();
    erwarte(
        &frage(&v, Some("intern"), Some("c-int"), Some("k-a")),
        Grund::Frei,
        Some("intern"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some("c-kd"), Some("k-b")),
        Grund::KundendatenAnCloud,
        Some("intern"),
    );
    erwarte(
        &frage(&v, Some("oeffentlich"), Some("c-oef"), Some("k-a")),
        Grund::KundendatenAnCloud,
        Some("oeffentlich"),
    );
    erwarte(
        &darf(
            &v,
            &Einheit {
                klasse: Some("oeffentlich"),
            },
            Some("c-oef"),
            Some("k-a"),
        ),
        Grund::KundendatenAnCloud,
        Some("oeffentlich"),
    );
    erwarte(
        &frage(&v, Some("intern"), Some("c-int"), Some("k-b")),
        Grund::RouteFuerKundeNichtErlaubt,
        Some("intern"),
    );
}

#[test]
fn d11_kundendaten_an_cloud() {
    let v = vorgabe();
    // Release for exactly (c-kd, k-a).
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-kd"), Some("k-a")),
        Grund::Frei,
        Some("kundendaten"),
    );
    // Same route, another customer who allows it: no release.
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-kd"), Some("k-b")),
        Grund::KundendatenAnCloud,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-kd"), Some("k-c")),
        Grund::KundendatenAnCloud,
        Some("kundendaten"),
    );
    // The release does not lift the class: (c-int, k-a) is released, but the route sees only `intern` (D6).
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-int"), Some("k-a")),
        Grund::KlasseUeberRoute,
        Some("kundendaten"),
    );
    // Customer allows the route and the route has the class, but there is no release for the pair.
    let ohne = Vorgabe::neu(klassen(), None, routen(), kunden(), vec![]).expect("valid settings");
    erwarte(
        &frage(&ohne, Some("kundendaten"), Some("c-kd"), Some("k-a")),
        Grund::KundendatenAnCloud,
        Some("kundendaten"),
    );
    // A local route needs no release.
    erwarte(
        &frage(&ohne, Some("kundendaten"), Some("l-kd"), Some("k-a")),
        Grund::Frei,
        Some("kundendaten"),
    );
    // A release for the pair is not a release for the route with another customer, nor for the customer with another route.
    let kreuz = Vorgabe::neu(
        klassen(),
        None,
        vec![
            route("c1", Art::Cloud, Some("kundendaten")),
            route("c2", Art::Cloud, Some("kundendaten")),
        ],
        vec![
            kunde("k1", &["c1", "c2"], &[]),
            kunde("k2", &["c1", "c2"], &[]),
        ],
        vec![freigabe("c1", "k1"), freigabe("c2", "k2")],
    )
    .expect("valid settings");
    erwarte(
        &frage(&kreuz, Some("kundendaten"), Some("c1"), Some("k1")),
        Grund::Frei,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&kreuz, Some("kundendaten"), Some("c2"), Some("k2")),
        Grund::Frei,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&kreuz, Some("kundendaten"), Some("c1"), Some("k2")),
        Grund::KundendatenAnCloud,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&kreuz, Some("kundendaten"), Some("c2"), Some("k1")),
        Grund::KundendatenAnCloud,
        Some("kundendaten"),
    );
    // D10 comes before D11: a cloud route the customer does not allow ends in D10, with or without release.
    let nicht_erlaubt = Vorgabe::neu(
        klassen(),
        None,
        vec![route("c", Art::Cloud, Some("kundendaten"))],
        vec![kunde("k", &[], &[])],
        vec![freigabe("c", "k")],
    )
    .expect("valid settings");
    erwarte(
        &frage(&nicht_erlaubt, Some("kundendaten"), Some("c"), Some("k")),
        Grund::RouteFuerKundeNichtErlaubt,
        Some("kundendaten"),
    );
}

#[test]
fn d11_gilt_nur_mit_kunde() {
    // Without a customer: a cloud route needs no release and no customer entry.
    let ohne = Vorgabe::neu(klassen(), None, routen(), kunden(), vec![]).expect("valid settings");
    erwarte(
        &frage(&ohne, Some("intern"), Some("c-int"), None),
        Grund::Frei,
        Some("intern"),
    );
    erwarte(
        &frage(&ohne, Some("oeffentlich"), Some("c-oef"), None),
        Grund::Frei,
        Some("oeffentlich"),
    );
    erwarte(
        &frage(&ohne, Some("oeffentlich"), Some("c-kd"), None),
        Grund::Frei,
        Some("oeffentlich"),
    );
}

#[test]
fn d14_byte_genau() {
    let v = vorgabe();
    for r in [
        "C-KD",
        "c-kd ",
        " c-kd",
        "c-kd\n",
        "c\u{2011}kd",
        "c-k\u{64}\u{301}",
    ] {
        erwarte(
            &frage(&v, Some("intern"), Some(r), None),
            Grund::RouteOhneKlasse,
            Some("intern"),
        );
    }
    for k in ["K-A", "k-a ", " k-a", "k-a\n", "k\u{2011}a"] {
        erwarte(
            &frage(&v, Some("kundendaten"), Some("l-kd"), Some(k)),
            Grund::KundeOhneEintrag,
            Some("kundendaten"),
        );
    }
    for k in ["Intern", "intern\u{0}", "inte\u{301}rn"] {
        erwarte(
            &frage(&v, Some(k), Some("l-kd"), None),
            Grund::EinheitOhneKlasse,
            None,
        );
    }
}

#[test]
fn d15_rein_und_ohne_panik() {
    let v = vorgabe();
    let lang = "x".repeat(100_000);
    let seltsam = [
        "",
        " ",
        "\0",
        "\u{10FFFF}",
        "ä",
        "k-a",
        "c-kd",
        "intern",
        "kundendaten",
        lang.as_str(),
    ];
    for klasse in std::iter::once(None).chain(seltsam.iter().map(|x| Some(*x))) {
        for route in std::iter::once(None).chain(seltsam.iter().map(|x| Some(*x))) {
            for kunde in std::iter::once(None).chain(seltsam.iter().map(|x| Some(*x))) {
                let a = frage(&v, klasse, route, kunde);
                assert_eq!(a, frage(&v, klasse, route, kunde));
                // The message never carries the class or the customer.
                let m = a.meldung(route);
                assert!(!m.contains("k-a") || route == Some("k-a"));
            }
        }
    }
}

#[test]
fn die_antwort_nennt_den_kunden_nie() {
    let v = vorgabe();
    for r in ["l-kd", "c-kd", "c-int", "l-int", "l-ohne", "gibt-es-nicht"] {
        for k in ["k-a", "k-v", "k-vo", "k-x"] {
            let a = frage(&v, Some("kundendaten"), Some(r), Some(k));
            assert!(!a.meldung(Some(r)).contains(k), "{a:?} names the customer");
        }
    }
}

#[test]
fn codes_und_meldungen() {
    let alle = [
        (Grund::Frei, "frei", "frei"),
        (Grund::RouteFehlt, "route-fehlt", "Anfrage ohne Route"),
        (
            Grund::RouteOhneKlasse,
            "route-ohne-klasse",
            "Route r-1 hat keine Klasse",
        ),
        (
            Grund::EinheitOhneKlasse,
            "einheit-ohne-klasse",
            "Einheit ohne gültige Klasse",
        ),
        (
            Grund::KlasseUeberRoute,
            "klasse-ueber-route",
            "Klasse der Einheit liegt über Route r-1",
        ),
        (Grund::KundeFehlt, "kunde-fehlt", "Kundendaten ohne Kunde"),
        (
            Grund::KundeOhneEintrag,
            "kunde-ohne-eintrag",
            "Kunde ohne Eintrag in der Kundenvorgabe",
        ),
        (
            Grund::RouteFuerKundeVerboten,
            "route-fuer-kunde-verboten",
            "Route r-1 ist für diesen Kunden verboten",
        ),
        (
            Grund::RouteFuerKundeNichtErlaubt,
            "route-fuer-kunde-nicht-erlaubt",
            "Route r-1 ist für diesen Kunden nicht erlaubt",
        ),
        (
            Grund::KundendatenAnCloud,
            "kundendaten-an-cloud",
            "Kundendaten an Cloud-Route r-1 ohne Freigabe",
        ),
    ];
    for (grund, code, meldung) in alle {
        assert_eq!(grund.code(), code);
        let a = Antwort {
            grund,
            klasse: None,
        };
        assert_eq!(a.meldung(Some("r-1")), meldung);
        assert_eq!(a.darf(), grund == Grund::Frei);
    }
    // Without a route the placeholder is empty.
    let a = Antwort {
        grund: Grund::RouteOhneKlasse,
        klasse: None,
    };
    assert_eq!(a.meldung(None), "Route  hat keine Klasse");
}

// ---------------------------------------------------------------- Vorgabe::neu

fn schluessel_form_soll(s: &str) -> bool {
    // Written out independently of the library: ^[a-z0-9][a-z0-9._-]{0,63}$
    let b: Vec<char> = s.chars().collect();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    let anfang = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    let rest = |c: char| anfang(c) || c == '.' || c == '_' || c == '-';
    anfang(b[0]) && b[1..].iter().all(|&c| rest(c))
}

fn mit_klasse(k: &str) -> Result<Vorgabe, VorgabeFehler> {
    Vorgabe::neu(vec![s(k)], None, vec![], vec![], vec![])
}

#[test]
fn schluesselform_jedes_ascii_zeichen() {
    for code in 0_u8..=127 {
        let c = char::from(code);
        // As the first character and as a later one; the key also gets a valid partner so only the form matters.
        for k in [format!("{c}"), format!("a{c}"), format!("{c}a")] {
            let ok = mit_klasse(&k).is_ok();
            assert_eq!(ok, schluessel_form_soll(&k), "key {k:?}");
            if !ok {
                assert_eq!(
                    mit_klasse(&k).err(),
                    Some(VorgabeFehler::SchluesselForm(k.clone()))
                );
            }
        }
    }
}

#[test]
fn schluesselform_laenge_und_nicht_ascii() {
    let a63 = "a".repeat(63);
    let a64 = "a".repeat(64);
    let a65 = "a".repeat(65);
    let strich64 = format!("a{}", "-".repeat(63));
    let strich65 = format!("a{}", "-".repeat(64));
    for (k, ok) in [
        ("", false),
        ("a", true),
        ("0", true),
        ("-a", false),
        (".a", false),
        ("_a", false),
        ("a.b_c-d", true),
        (a63.as_str(), true),
        (a64.as_str(), true),
        (a65.as_str(), false),
        (strich64.as_str(), true),
        (strich65.as_str(), false),
        ("ä", false),
        ("aä", false),
        ("a\u{301}", false),
        ("a b", false),
        ("a\n", false),
        ("A", false),
        ("aZ", false),
    ] {
        assert_eq!(mit_klasse(k).is_ok(), ok, "key {k:?}");
    }
}

#[test]
fn neu_ohne_klassen_und_doppelte_klassen() {
    assert_eq!(
        Vorgabe::neu(vec![], None, vec![], vec![], vec![]).err(),
        Some(VorgabeFehler::KlassenLeer)
    );
    assert_eq!(
        Vorgabe::neu(vec![s("a"), s("b"), s("a")], None, vec![], vec![], vec![]).err(),
        Some(VorgabeFehler::SchluesselDoppelt(s("a")))
    );
    assert!(Vorgabe::neu(vec![s("a"), s("b")], None, vec![], vec![], vec![]).is_ok());
}

#[test]
fn neu_vorgabestufe() {
    let f = |stufe: Option<&str>| {
        Vorgabe::neu(vec![s("a"), s("b")], stufe.map(s), vec![], vec![], vec![]).err()
    };
    assert_eq!(
        f(Some("c")),
        Some(VorgabeFehler::VorgabestufeUnbekannt(s("c")))
    );
    assert_eq!(
        f(Some("A")),
        Some(VorgabeFehler::VorgabestufeUnbekannt(s("A")))
    );
    assert_eq!(
        f(Some("")),
        Some(VorgabeFehler::VorgabestufeUnbekannt(s("")))
    );
    assert_eq!(f(Some("a")), None);
    assert_eq!(f(Some("b")), None);
    assert_eq!(f(None), None);
}

#[test]
fn neu_routen() {
    let f =
        |routen: Vec<Route>| Vorgabe::neu(vec![s("a"), s("b")], None, routen, vec![], vec![]).err();
    assert_eq!(
        f(vec![route("R", Art::Cloud, None)]),
        Some(VorgabeFehler::SchluesselForm(s("R")))
    );
    assert_eq!(
        f(vec![
            route("r", Art::Cloud, None),
            route("r", Art::Lokal, Some("a"))
        ]),
        Some(VorgabeFehler::SchluesselDoppelt(s("r")))
    );
    assert_eq!(
        f(vec![route("r", Art::Cloud, Some("c"))]),
        Some(VorgabeFehler::RouteKlasseUnbekannt {
            route: s("r"),
            klasse: s("c")
        })
    );
    assert_eq!(
        f(vec![route("r", Art::Cloud, Some(""))]),
        Some(VorgabeFehler::RouteKlasseUnbekannt {
            route: s("r"),
            klasse: s("")
        })
    );
    assert_eq!(
        f(vec![
            route("r", Art::Cloud, None),
            route("q", Art::Lokal, Some("b"))
        ]),
        None
    );
}

#[test]
fn neu_kunden() {
    let r = || {
        vec![
            route("r1", Art::Lokal, Some("a")),
            route("r2", Art::Cloud, Some("a")),
        ]
    };
    let f = |kunden: Vec<Kunde>| Vorgabe::neu(vec![s("a")], None, r(), kunden, vec![]).err();
    assert_eq!(
        f(vec![kunde("K", &[], &[])]),
        Some(VorgabeFehler::SchluesselForm(s("K")))
    );
    assert_eq!(
        f(vec![kunde("k", &[], &[]), kunde("k", &[], &[])]),
        Some(VorgabeFehler::SchluesselDoppelt(s("k")))
    );
    assert_eq!(
        f(vec![kunde("k", &["r1", "r9"], &[])]),
        Some(VorgabeFehler::RouteUnbekannt {
            kunde: s("k"),
            route: s("r9")
        })
    );
    assert_eq!(
        f(vec![kunde("k", &[], &["r9"])]),
        Some(VorgabeFehler::RouteUnbekannt {
            kunde: s("k"),
            route: s("r9")
        })
    );
    assert_eq!(
        f(vec![kunde("k", &["R1"], &[])]),
        Some(VorgabeFehler::RouteUnbekannt {
            kunde: s("k"),
            route: s("R1")
        })
    );
    // The same route twice in one list is no violation of the contract.
    assert_eq!(f(vec![kunde("k", &["r1", "r1"], &["r2", "r2"])]), None);
    assert_eq!(
        f(vec![
            kunde("k", &["r1", "r2"], &["r1"]),
            kunde("l", &[], &[])
        ]),
        None
    );
}

#[test]
fn neu_freigaben() {
    let r = || {
        vec![
            route("c", Art::Cloud, Some("a")),
            route("l", Art::Lokal, Some("a")),
        ]
    };
    let k = || vec![kunde("k", &["c"], &[])];
    let f = |fr: Vec<Freigabe>| Vorgabe::neu(vec![s("a")], None, r(), k(), fr).err();
    assert_eq!(
        f(vec![freigabe("x", "k")]),
        Some(VorgabeFehler::FreigabeRouteUnbekannt(s("x")))
    );
    assert_eq!(
        f(vec![freigabe("l", "k")]),
        Some(VorgabeFehler::FreigabeRouteLokal(s("l")))
    );
    assert_eq!(
        f(vec![freigabe("c", "x")]),
        Some(VorgabeFehler::FreigabeKundeUnbekannt(s("x")))
    );
    assert_eq!(f(vec![freigabe("c", "k")]), None);
    // A pair twice is no violation of the contract.
    assert_eq!(f(vec![freigabe("c", "k"), freigabe("c", "k")]), None);
    // The first violation counts, in the order of the list.
    assert_eq!(
        f(vec![freigabe("c", "x"), freigabe("l", "k")]),
        Some(VorgabeFehler::FreigabeKundeUnbekannt(s("x")))
    );
    assert_eq!(
        f(vec![freigabe("c", "k"), freigabe("l", "k")]),
        Some(VorgabeFehler::FreigabeRouteLokal(s("l")))
    );
    // A release with a route that does not exist and a customer that does not exist names the route.
    assert_eq!(
        f(vec![freigabe("x", "y")]),
        Some(VorgabeFehler::FreigabeRouteUnbekannt(s("x")))
    );
}

#[test]
fn neu_erste_verletzung_in_der_reihenfolge_des_vertrags() {
    // classes before vorgabestufe before routes before customers before releases
    let r = vec![route("R", Art::Cloud, Some("zz"))];
    let k = vec![kunde("K", &["nix"], &[])];
    let fr = vec![freigabe("x", "y")];
    assert_eq!(
        Vorgabe::neu(vec![s("A")], Some(s("q")), r.clone(), k.clone(), fr.clone()).err(),
        Some(VorgabeFehler::SchluesselForm(s("A")))
    );
    assert_eq!(
        Vorgabe::neu(vec![s("a")], Some(s("q")), r.clone(), k.clone(), fr.clone()).err(),
        Some(VorgabeFehler::VorgabestufeUnbekannt(s("q")))
    );
    assert_eq!(
        Vorgabe::neu(vec![s("a")], None, r.clone(), k.clone(), fr.clone()).err(),
        Some(VorgabeFehler::SchluesselForm(s("R")))
    );
    let r = vec![route("r", Art::Cloud, Some("zz"))];
    assert_eq!(
        Vorgabe::neu(vec![s("a")], None, r, k.clone(), fr.clone()).err(),
        Some(VorgabeFehler::RouteKlasseUnbekannt {
            route: s("r"),
            klasse: s("zz")
        })
    );
    let r = vec![route("r", Art::Cloud, None)];
    assert_eq!(
        Vorgabe::neu(vec![s("a")], None, r.clone(), k, fr.clone()).err(),
        Some(VorgabeFehler::SchluesselForm(s("K")))
    );
    let k = vec![kunde("k", &["nix"], &[])];
    assert_eq!(
        Vorgabe::neu(vec![s("a")], None, r, k, fr).err(),
        Some(VorgabeFehler::RouteUnbekannt {
            kunde: s("k"),
            route: s("nix")
        })
    );
}

#[test]
fn fehlertexte() {
    let faelle = [
        (VorgabeFehler::KlassenLeer, "klassen is empty"),
        (
            VorgabeFehler::SchluesselForm(s("A")),
            "key \"A\" does not have the key form",
        ),
        (
            VorgabeFehler::SchluesselDoppelt(s("a")),
            "key \"a\" occurs twice",
        ),
        (
            VorgabeFehler::VorgabestufeUnbekannt(s("q")),
            "vorgabestufe \"q\" is not in klassen",
        ),
        (
            VorgabeFehler::RouteKlasseUnbekannt {
                route: s("r"),
                klasse: s("z"),
            },
            "class \"z\" of route \"r\" is not in klassen",
        ),
        (
            VorgabeFehler::RouteUnbekannt {
                kunde: s("k"),
                route: s("r"),
            },
            "customer \"k\" names the unknown route \"r\"",
        ),
        (
            VorgabeFehler::FreigabeRouteUnbekannt(s("r")),
            "release names the unknown route \"r\"",
        ),
        (
            VorgabeFehler::FreigabeRouteLokal(s("r")),
            "release names the local route \"r\"",
        ),
        (
            VorgabeFehler::FreigabeKundeUnbekannt(s("k")),
            "release names the unknown customer \"k\"",
        ),
    ];
    for (fehler, text) in faelle {
        assert_eq!(fehler.to_string(), text);
    }
}

#[test]
fn eine_klasse_vorgabestufe_ist_die_hoechste_ohne_angabe() {
    // vorgabestufe None means the highest class, not the first; the gate does not apply it (D4, addendum of 18.12.2026).
    let v = Vorgabe::neu(
        vec![s("a"), s("b"), s("c")],
        None,
        vec![route("r", Art::Lokal, Some("b"))],
        vec![],
        vec![],
    )
    .expect("valid settings");
    assert_eq!(v.vorgabestufe(), "c");
    erwarte(
        &frage(&v, None, Some("r"), None),
        Grund::EinheitOhneKlasse,
        None,
    );
    let v = Vorgabe::neu(
        vec![s("a"), s("b"), s("c")],
        Some(s("a")),
        vec![route("r", Art::Lokal, Some("b"))],
        vec![],
        vec![],
    )
    .expect("valid settings");
    assert_eq!(v.vorgabestufe(), "a");
    erwarte(
        &frage(&v, None, Some("r"), None),
        Grund::EinheitOhneKlasse,
        None,
    );
    erwarte(
        &frage(&v, Some("a"), Some("r"), None),
        Grund::Frei,
        Some("a"),
    );
}

/// D16 (addendum A194): without an entry in `modellklassen` the safe default holds; a cloud route never gets the highest
/// class, even with the customer allowing the route and a release. A lower class without a customer passes; a local route keeps
/// every class.
#[test]
fn d16_ohne_eintrag_sichere_vorgabe() {
    let v = vorgabe();
    erwarte(
        &darf(
            &v,
            &Einheit {
                klasse: Some("kundendaten"),
            },
            Some("c-kd"),
            Some("k-a"),
        ),
        Grund::KlasseNichtFuerModell,
        Some("kundendaten"),
    );
    erwarte(
        &darf(
            &v,
            &Einheit {
                klasse: Some("intern"),
            },
            Some("c-kd"),
            None,
        ),
        Grund::Frei,
        Some("intern"),
    );
    erwarte(
        &darf(
            &v,
            &Einheit {
                klasse: Some("kundendaten"),
            },
            Some("l-kd"),
            Some("k-a"),
        ),
        Grund::Frei,
        Some("kundendaten"),
    );
    // the same question with the entry of the provider is free (D11 with release)
    erwarte(
        &frage(&v, Some("kundendaten"), Some("c-kd"), Some("k-a")),
        Grund::Frei,
        Some("kundendaten"),
    );
}

/// Addendum A199: the question carries a list of recipients; the gate frees only if every recipient sees the class. An
/// advising model has the same rule as the working one; no recipient frees nothing.
#[test]
fn a199_jeder_empfaenger_muss_die_klasse_sehen() {
    let v = vorgabe()
        .mit_modellklassen(vec![
            Modellklassen {
                anbieter: s("anb-a"),
                modell: Some(s("modell-x")),
                klassen: klassen(),
            },
            Modellklassen {
                anbieter: s("anb-a"),
                modell: Some(s("modell-y")),
                klassen: vec![s("oeffentlich"), s("intern")],
            },
            Modellklassen {
                anbieter: s("anb-a"),
                modell: Some(s("modell-z")),
                klassen: vec![s("oeffentlich")],
            },
        ])
        .expect("valid entries");
    let x = Modellbezug {
        anbieter: Some("anb-a"),
        modell: Some("modell-x"),
        rolle: Rolle::Arbeitet,
    };
    let y = Modellbezug {
        anbieter: Some("anb-a"),
        modell: Some("modell-y"),
        rolle: Rolle::Beraet,
    };
    let kd = Einheit {
        klasse: Some("kundendaten"),
    };
    // the customer only with the highest class: a customer lifts every unit to it (D5)
    let frage = |e: &Einheit<'_>, empfaenger: &[Modellbezug<'_>]| {
        let kunde = (e.klasse == Some("kundendaten")).then_some("k-a");
        darf_modell(&v, e, Some("c-kd"), kunde, empfaenger)
    };
    // one recipient without the class blocks, whatever its role
    erwarte(
        &frage(&kd, &[x, y]),
        Grund::KlasseNichtFuerModell,
        Some("kundendaten"),
    );
    erwarte(
        &frage(&kd, &[y, x]),
        Grund::KlasseNichtFuerModell,
        Some("kundendaten"),
    );
    let y_arbeitet = Modellbezug {
        rolle: Rolle::Arbeitet,
        ..y
    };
    erwarte(
        &frage(&kd, &[x, y_arbeitet]),
        Grund::KlasseNichtFuerModell,
        Some("kundendaten"),
    );
    // both see the class: free (D11 with the release for c-kd and k-a)
    erwarte(&frage(&kd, &[x]), Grund::Frei, Some("kundendaten"));
    erwarte(&frage(&kd, &[x, x]), Grund::Frei, Some("kundendaten"));
    let intern = Einheit {
        klasse: Some("intern"),
    };
    // a lower class that every recipient sees is free, whatever the role
    erwarte(
        &frage(&intern, &[y, y_arbeitet]),
        Grund::Frei,
        Some("intern"),
    );
    erwarte(&frage(&intern, &[x, y]), Grund::Frei, Some("intern"));
    // a recipient without the lower class blocks it as well
    let z = Modellbezug {
        modell: Some("modell-z"),
        ..y
    };
    erwarte(
        &frage(&intern, &[x, z]),
        Grund::KlasseNichtFuerModell,
        Some("intern"),
    );
    let oef = Einheit {
        klasse: Some("oeffentlich"),
    };
    erwarte(&frage(&oef, &[x, y]), Grund::Frei, Some("oeffentlich"));
    // no recipient frees nothing, also on a local route
    erwarte(
        &frage(&oef, &[]),
        Grund::KlasseNichtFuerModell,
        Some("oeffentlich"),
    );
    erwarte(
        &darf_modell(&v, &oef, Some("l-kd"), None, &[]),
        Grund::KlasseNichtFuerModell,
        Some("oeffentlich"),
    );
    // darf is the list with one unknown working recipient
    assert_eq!(
        darf(&v, &oef, Some("c-kd"), None),
        darf_modell(&v, &oef, Some("c-kd"), None, &[Modellbezug::default()])
    );
}

// The block may hold exactly MODELLKLASSEN_MAX entries; one more is refused (addendum A194, point 1).
#[test]
fn modellklassen_bis_zur_grenze() {
    let eintraege = |n: usize| -> Vec<Modellklassen> {
        (0..n)
            .map(|i| Modellklassen {
                anbieter: format!("anb-{i}"),
                modell: None,
                klassen: vec![s("intern")],
            })
            .collect()
    };
    assert!(vorgabe().mit_modellklassen(Vec::new()).is_ok());
    assert!(
        vorgabe()
            .mit_modellklassen(eintraege(MODELLKLASSEN_MAX))
            .is_ok()
    );
    assert_eq!(
        vorgabe()
            .mit_modellklassen(eintraege(MODELLKLASSEN_MAX + 1))
            .err(),
        Some(VorgabeFehler::ModellklassenZuViele)
    );
}

// The read accessors give back what `Vorgabe::neu` was built from, in the same order, and nothing else.
#[test]
fn lesezugriffe_geben_die_vorgabe_zurueck() {
    let v = vorgabe();
    assert_eq!(v.klassen(), klassen().as_slice());
    assert_eq!(v.routen(), routen().as_slice());
    assert_eq!(v.kunden(), kunden().as_slice());
}

// Without a named class the default class is the highest one (A35); a named one is given back by its key.
#[test]
fn vorgabestufe_als_schluessel() {
    assert_eq!(vorgabe().vorgabestufe(), "kundendaten");
    assert_eq!(vorgabe_mit(Some("intern")).vorgabestufe(), "intern");
    assert_eq!(
        vorgabe_mit(Some("oeffentlich")).vorgabestufe(),
        "oeffentlich"
    );
}

// A route or customer is found by its exact key only; an unknown key or a key of another case gives `None`.
#[test]
fn route_und_kunde_nach_schluessel() {
    let v = vorgabe();
    assert_eq!(
        v.route("c-int"),
        Some(&route("c-int", Art::Cloud, Some("intern")))
    );
    assert_eq!(v.route("l-ohne"), Some(&route("l-ohne", Art::Lokal, None)));
    assert_eq!(v.route("fehlt"), None);
    assert_eq!(v.route("C-INT"), None);
    assert_eq!(
        v.kunde("k-v"),
        Some(&kunde("k-v", &["l-kd", "c-kd"], &["l-kd"]))
    );
    assert_eq!(v.kunde("k-a").map(|k| k.schluessel.as_str()), Some("k-a"));
    assert_eq!(v.kunde("k-fehlt"), None);
}

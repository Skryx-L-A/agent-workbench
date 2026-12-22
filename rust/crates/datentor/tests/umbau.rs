//! Unit tests of the rebuild mode (addendum A158 of the contract, rules U0 to U6) through `datentor::umbau`. All data are
//! invented.

use datentor::umbau::{
    Auftrag, GRENZE_MODELL, GRENZE_REGELN, REGELTEXT, UMBAUER_MAX, Umbau, UmbauAntwort,
    UmbauFehler, UmbauGrund, Umbauer, darf_umbau, umbauen,
};
use datentor::{
    Art, Einheit, Grund, Kunde, Modellbezug, Modellklassen, Rolle, Route, Vorgabe, darf_modell,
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

fn klassen() -> Vec<String> {
    vec![s("oeffentlich"), s("intern"), s("kundendaten")]
}

fn mk(anbieter: &str, modell: Option<&str>, klassen: &[&str]) -> Modellklassen {
    Modellklassen {
        anbieter: s(anbieter),
        modell: modell.map(s),
        klassen: klassen.iter().map(|x| s(x)).collect(),
    }
}

const ROUTEN: [&str; 7] = ["c-oef", "c-int", "c-kd", "l-oef", "l-int", "l-kd", "l-ohne"];

/// The settings of the tests: three classes, cloud and local routes, two customers, and the selections of the provider
/// `anb-a` (all classes by default, `eng` only `intern`, `oef-nur` only `oeffentlich`) and of `wb-lokal` (all classes).
fn vorgabe() -> Vorgabe {
    Vorgabe::neu(
        klassen(),
        None,
        vec![
            route("c-oef", Art::Cloud, Some("oeffentlich")),
            route("c-int", Art::Cloud, Some("intern")),
            route("c-kd", Art::Cloud, Some("kundendaten")),
            route("l-oef", Art::Lokal, Some("oeffentlich")),
            route("l-int", Art::Lokal, Some("intern")),
            route("l-kd", Art::Lokal, Some("kundendaten")),
            route("l-ohne", Art::Lokal, None),
        ],
        vec![
            kunde("k-a", &["l-kd", "c-kd", "c-int", "l-int"], &[]),
            kunde("k-v", &["c-kd", "c-int"], &["l-kd"]),
        ],
        Vec::new(),
    )
    .expect("valid settings")
    .mit_modellklassen(vec![
        mk("anb-a", None, &["oeffentlich", "intern", "kundendaten"]),
        mk("anb-a", Some("eng"), &["intern"]),
        mk("anb-a", Some("oef-nur"), &["oeffentlich"]),
        mk("wb-lokal", None, &["oeffentlich", "intern", "kundendaten"]),
    ])
    .expect("valid selections")
}

/// The target model of the questions.
const ZIEL: Modellbezug<'static> = Modellbezug {
    anbieter: Some("anb-a"),
    modell: Some("m-ziel"),
    rolle: Rolle::Arbeitet,
};

fn modell(route: &str, anbieter: &str, modell: &str) -> Umbauer {
    Umbauer::Modell {
        route: s(route),
        anbieter: s(anbieter),
        modell: s(modell),
    }
}

fn an(v: &Vorgabe, umbauer: Vec<Umbauer>) -> Umbau {
    Umbau::neu(v, true, umbauer).expect("valid view")
}

fn frage(
    v: &Vorgabe,
    u: &Umbau,
    klasse: Option<&str>,
    route: &str,
    kunde: Option<&str>,
) -> UmbauAntwort {
    darf_umbau(v, u, &Einheit { klasse }, Some(route), kunde, &[ZIEL])
}

/// The answer must be a rebuild by `umbauer` to `ziel` after `anlass`, and never a release (U1, U3).
#[track_caller]
fn erwarte_umbau(a: &UmbauAntwort, anlass: Grund, umbauer: &Umbauer, ziel: &str) {
    assert_eq!(a.grund, UmbauGrund::Umbauen, "{a:?}");
    assert!(!a.darf(), "a rebuild is never a release: {a:?}");
    assert!(a.umbauen());
    assert_eq!(a.grund.code(), "umbauen");
    assert_eq!(a.anlass, Some(anlass));
    assert_eq!(
        a.auftrag,
        Some(Auftrag {
            umbauer: umbauer.clone(),
            zielklasse: s(ziel),
        })
    );
}

/// The answer must be "not allowed" without a rebuilder after `anlass` (U2).
#[track_caller]
fn erwarte_ohne(a: &UmbauAntwort, anlass: Grund) {
    assert_eq!(a.grund, UmbauGrund::OhneUmbauer, "{a:?}");
    assert!(!a.darf() && !a.umbauen());
    assert_eq!(a.grund.code(), "umbau-ohne-umbauer");
    assert_eq!(a.anlass, Some(anlass));
    assert_eq!(a.auftrag, None);
}

/// U0: with the option off the answer is that of `darf_modell` for every unit, route, customer and recipient list, also
/// with model rebuilders in the list. Nothing changes from today.
#[test]
fn u0_option_aus_aendert_nichts() {
    let v = vorgabe();
    let mit_liste = Umbau::neu(
        &v,
        false,
        vec![Umbauer::Regeln, modell("l-kd", "wb-lokal", "lokal-gross")],
    )
    .expect("valid view");
    let unbekannt = Modellbezug::default();
    let eng = Modellbezug {
        modell: Some("eng"),
        ..ZIEL
    };
    let listen: [&[Modellbezug<'_>]; 4] = [&[ZIEL], &[unbekannt], &[ZIEL, eng], &[]];
    for u in [Umbau::aus(), Umbau::default(), mit_liste] {
        assert!(!u.an());
        for klasse in [
            None,
            Some("oeffentlich"),
            Some("intern"),
            Some("kundendaten"),
            Some("geheim"),
        ] {
            for r in ROUTEN.iter().map(|r| Some(*r)).chain([None, Some("")]) {
                for k in [None, Some("k-a"), Some("k-v"), Some("k-x")] {
                    for empfaenger in listen {
                        let e = Einheit { klasse };
                        let a = darf_modell(&v, &e, r, k, empfaenger);
                        let b = darf_umbau(&v, &u, &e, r, k, empfaenger);
                        assert_eq!(b.grund, UmbauGrund::Tor(a.grund), "{klasse:?} {r:?} {k:?}");
                        assert_eq!(b.klasse, a.klasse);
                        assert_eq!((b.anlass, b.auftrag.as_ref()), (None, None));
                        assert_eq!(b.darf(), a.darf());
                        assert_eq!(b.meldung(r), a.meldung(r));
                    }
                }
            }
        }
    }
}

/// The acceptance of A158: a customer note (highest class), an internal route, the option on. The model gets only the
/// rebuilt version, the code names the rebuild and never a release, and no marker of the note reaches the model.
#[test]
fn a158_abnahme_kundennotiz_an_interne_route() {
    let v = vorgabe();
    let u = an(&v, vec![Umbauer::Regeln]);
    let a = frage(&v, &u, Some("kundendaten"), "c-int", Some("k-a"));
    erwarte_umbau(&a, Grund::KlasseUeberRoute, &Umbauer::Regeln, "oeffentlich");
    assert_eq!(a.klasse.as_deref(), Some("kundendaten"));
    let notiz = "Titel: Angebot MARKER-T-4711\nKunde k-a, Ansprechpartner MARKER-P-0815\nPfad /kunden/MARKER-D-2026.md\nInhalt: MARKER-I-1234 Preis 98.000";
    let marker = [
        "MARKER", "4711", "0815", "2026", "1234", "98.000", "k-a", "/kunden/",
    ];
    let aus = umbauen(a.auftrag.as_ref().expect("order"), notiz).expect("rule rebuilder");
    assert_eq!(
        marker.iter().filter(|m| aus.contains(*m)).count(),
        0,
        "{aus}"
    );
    assert_eq!(aus, REGELTEXT);
    // The same note on a local internal route and without a customer: rebuilt as well.
    let b = darf_umbau(
        &v,
        &u,
        &Einheit {
            klasse: Some("kundendaten"),
        },
        Some("l-int"),
        None,
        &[Modellbezug {
            anbieter: Some("wb-lokal"),
            modell: Some("lokal-klein"),
            rolle: Rolle::Arbeitet,
        }],
    );
    erwarte_umbau(&b, Grund::KlasseUeberRoute, &Umbauer::Regeln, "oeffentlich");
}

/// U5: the rule rebuilder does not read the unit; two different notes give the same text, and the text holds no byte
/// sequence of either beyond the fixed words.
#[test]
fn u5_regelumbauer_haengt_nicht_von_der_einheit_ab() {
    let auftrag = Auftrag {
        umbauer: Umbauer::Regeln,
        zielklasse: s("oeffentlich"),
    };
    let eins = umbauen(&auftrag, "MARKER-EINS").expect("rule rebuilder");
    let zwei = umbauen(&auftrag, &"MARKER-ZWEI ".repeat(10_000)).expect("rule rebuilder");
    assert_eq!(eins, zwei);
    assert!(!eins.contains("MARKER"));
    assert_eq!(umbauen(&auftrag, ""), Some(s(REGELTEXT)));
    let fremd = Auftrag {
        umbauer: modell("l-kd", "wb-lokal", "lokal-gross"),
        zielklasse: s("intern"),
    };
    assert_eq!(umbauen(&fremd, "MARKER"), None);
}

/// U1 also after D16: the class fits the route, but not the selection of the model.
#[test]
fn u1_nach_d16() {
    let v = vorgabe();
    let u = an(&v, vec![Umbauer::Regeln]);
    let oef_nur = Modellbezug {
        modell: Some("oef-nur"),
        ..ZIEL
    };
    let a = darf_umbau(
        &v,
        &u,
        &Einheit {
            klasse: Some("intern"),
        },
        Some("c-int"),
        None,
        &[oef_nur],
    );
    erwarte_umbau(
        &a,
        Grund::KlasseNichtFuerModell,
        &Umbauer::Regeln,
        "oeffentlich",
    );
    // The selection of `eng` has no lowest class: the rule version cannot go there either.
    let eng = Modellbezug {
        modell: Some("eng"),
        ..ZIEL
    };
    let b = darf_umbau(
        &v,
        &u,
        &Einheit {
            klasse: Some("kundendaten"),
        },
        Some("c-kd"),
        None,
        &[eng],
    );
    erwarte_ohne(&b, Grund::KlasseNichtFuerModell);
}

/// U4: every reason other than D6 and D16 stays as it is with the option on; an allowed unit stays allowed.
#[test]
fn u4_andere_gruende_bleiben() {
    let v = vorgabe();
    let u = an(
        &v,
        vec![Umbauer::Regeln, modell("l-kd", "wb-lokal", "lokal-gross")],
    );
    for (klasse, r, k, grund) in [
        (Some("intern"), "c-int", None, Grund::Frei),
        (Some("oeffentlich"), "c-oef", None, Grund::Frei),
        (Some("kundendaten"), "l-kd", Some("k-a"), Grund::Frei),
        (Some("intern"), "", None, Grund::RouteFehlt),
        (Some("intern"), "l-ohne", None, Grund::RouteOhneKlasse),
        (Some("intern"), "c-unbekannt", None, Grund::RouteOhneKlasse),
        (Some("geheim"), "c-int", None, Grund::EinheitOhneKlasse),
        (Some("kundendaten"), "l-kd", None, Grund::KundeFehlt),
        (Some("intern"), "c-kd", Some("k-x"), Grund::KundeOhneEintrag),
        (
            Some("intern"),
            "l-kd",
            Some("k-v"),
            Grund::RouteFuerKundeVerboten,
        ),
        // a missing class blocks also with a customer (decision of the operator, 18.12.2026; before: `Frei`)
        (None, "l-kd", Some("k-a"), Grund::EinheitOhneKlasse),
        (
            Some("kundendaten"),
            "c-kd",
            Some("k-a"),
            Grund::KundendatenAnCloud,
        ),
    ] {
        let a = frage(&v, &u, klasse, r, k);
        assert_eq!(a.grund, UmbauGrund::Tor(grund), "{klasse:?} {r} {k:?}");
        assert_eq!(a.darf(), grund == Grund::Frei);
        assert_eq!((a.anlass, a.auftrag), (None, None));
    }
}

/// U2: without an admissible rebuilder the answer is "not allowed" with its own code, never a silent pass.
#[test]
fn u2_ohne_umbauer_gesperrt() {
    let v = vorgabe();
    let leer = an(&v, Vec::new());
    erwarte_ohne(
        &frage(&v, &leer, Some("kundendaten"), "c-int", Some("k-a")),
        Grund::KlasseUeberRoute,
    );
    // An empty list of recipients frees nothing, also not the rebuilt version (A194, point 6).
    let u = an(&v, vec![Umbauer::Regeln]);
    let a = darf_umbau(
        &v,
        &u,
        &Einheit {
            klasse: Some("intern"),
        },
        Some("c-kd"),
        None,
        &[],
    );
    erwarte_ohne(&a, Grund::KlasseNichtFuerModell);
    let m = a.meldung(Some("c-kd"));
    assert_eq!(m, "Kein Umbauer für die Einheit auf Route c-kd");
}

/// U3: a rebuilder is never the target model, and never an advising recipient of the question either.
#[test]
fn u3_nie_das_zielmodell() {
    let v = vorgabe();
    let selbst = modell("l-kd", "anb-a", "m-ziel");
    // The target model on the local route would see the note; it is still not admissible.
    assert!(
        darf_modell(
            &v,
            &Einheit {
                klasse: Some("kundendaten"),
            },
            Some("l-kd"),
            Some("k-a"),
            &[ZIEL],
        )
        .darf()
    );
    let a = frage(
        &v,
        &an(&v, vec![selbst.clone()]),
        Some("kundendaten"),
        "c-int",
        Some("k-a"),
    );
    erwarte_ohne(&a, Grund::KlasseUeberRoute);
    let b = frage(
        &v,
        &an(&v, vec![selbst, Umbauer::Regeln]),
        Some("kundendaten"),
        "c-int",
        Some("k-a"),
    );
    erwarte_umbau(&b, Grund::KlasseUeberRoute, &Umbauer::Regeln, "oeffentlich");
    let rat = Modellbezug {
        modell: Some("m-rat"),
        rolle: Rolle::Beraet,
        ..ZIEL
    };
    let berater = modell("l-kd", "anb-a", "m-rat");
    let c = darf_umbau(
        &v,
        &an(&v, vec![berater]),
        &Einheit {
            klasse: Some("kundendaten"),
        },
        Some("c-int"),
        Some("k-a"),
        &[ZIEL, rat],
    );
    erwarte_ohne(&c, Grund::KlasseUeberRoute);
}

/// U3: a model rebuilder is surely another model when only the model or only the provider differs from the recipient;
/// one difference is enough, both need not differ.
#[test]
fn u3_ein_unterschied_reicht() {
    let v = vorgabe();
    for umbauer in [
        modell("l-kd", "anb-a", "m-anders"),
        modell("l-kd", "anb-b", "m-ziel"),
    ] {
        let a = frage(
            &v,
            &an(&v, vec![umbauer.clone()]),
            Some("kundendaten"),
            "c-int",
            Some("k-a"),
        );
        erwarte_umbau(&a, Grund::KlasseUeberRoute, &umbauer, "intern");
    }
}

/// The texts of the errors of the view name the cause.
#[test]
fn fehlertexte_nennen_die_ursache() {
    assert_eq!(
        UmbauFehler::ZuViele.to_string(),
        format!("more than {UMBAUER_MAX} rebuilders")
    );
    assert_eq!(UmbauFehler::Doppelt.to_string(), "a rebuilder occurs twice");
    assert_eq!(
        UmbauFehler::RouteUnbekannt(s("r")).to_string(),
        "rebuilder names the unknown route \"r\""
    );
    assert_eq!(
        UmbauFehler::SchluesselForm(s("A")).to_string(),
        "key \"A\" does not have the key form"
    );
    assert_eq!(
        UmbauFehler::ModellForm(s("m")).to_string(),
        "model \"m\" breaks the name rule"
    );
}

/// U3: a recipient without provider or model could be any model; no model rebuilder is surely another one.
#[test]
fn u3_unbekannter_empfaenger() {
    let v = vorgabe();
    let gross = modell("l-kd", "wb-lokal", "lokal-gross");
    let u = an(&v, vec![gross.clone(), Umbauer::Regeln]);
    let unbekannt = Modellbezug {
        anbieter: Some("anb-b"),
        modell: None,
        rolle: Rolle::Arbeitet,
    };
    let a = darf_umbau(
        &v,
        &u,
        &Einheit {
            klasse: Some("kundendaten"),
        },
        Some("c-int"),
        None,
        &[unbekannt],
    );
    erwarte_umbau(&a, Grund::KlasseUeberRoute, &Umbauer::Regeln, "oeffentlich");
    let leer = Modellbezug {
        modell: Some(""),
        ..ZIEL
    };
    let b = darf_umbau(
        &v,
        &an(&v, vec![gross]),
        &Einheit {
            klasse: Some("kundendaten"),
        },
        Some("c-int"),
        None,
        &[leer],
    );
    erwarte_ohne(&b, Grund::KlasseUeberRoute);
}

/// U3: a model rebuilder must itself be allowed to see the original, with its own route, selection and the rules of the
/// customer. It never has a lower class than the data.
#[test]
fn u3_umbauer_braucht_die_klasse_der_daten() {
    let v = vorgabe();
    let gross = modell("l-kd", "wb-lokal", "lokal-gross");
    let klein = modell("l-int", "wb-lokal", "lokal-klein");
    let eng = modell("l-kd", "anb-a", "eng");
    let kd = Some("kundendaten");
    // A model on a local route with the highest class: it rebuilds to the highest class the target may see.
    erwarte_umbau(
        &frage(&v, &an(&v, vec![gross.clone()]), kd, "c-int", Some("k-a")),
        Grund::KlasseUeberRoute,
        &gross,
        "intern",
    );
    erwarte_umbau(
        &frage(
            &v,
            &an(&v, vec![gross.clone()]),
            Some("intern"),
            "c-oef",
            None,
        ),
        Grund::KlasseUeberRoute,
        &gross,
        "oeffentlich",
    );
    // Its route lies below the class of the data (D6 for the rebuilder): not admissible.
    erwarte_ohne(
        &frage(&v, &an(&v, vec![klein.clone()]), kd, "c-int", Some("k-a")),
        Grund::KlasseUeberRoute,
    );
    // Its selection lacks the class (D16 for the rebuilder): not admissible.
    erwarte_ohne(
        &frage(&v, &an(&v, vec![eng.clone()]), kd, "c-int", None),
        Grund::KlasseUeberRoute,
    );
    // The customer forbids its route (D9 for the rebuilder): not admissible.
    erwarte_ohne(
        &frage(
            &v,
            &an(&v, vec![gross.clone()]),
            Some("intern"),
            "c-oef",
            Some("k-v"),
        ),
        Grund::KlasseUeberRoute,
    );
    // The first admissible rebuilder of the list counts.
    erwarte_umbau(
        &frage(
            &v,
            &an(&v, vec![klein, eng, Umbauer::Regeln, gross]),
            kd,
            "c-int",
            Some("k-a"),
        ),
        Grund::KlasseUeberRoute,
        &Umbauer::Regeln,
        "oeffentlich",
    );
}

/// The checks of `Umbau::neu`; they hold also with the option off.
#[test]
fn umbau_neu_prueft_die_liste() {
    let v = vorgabe();
    for an in [false, true] {
        let viele: Vec<Umbauer> = (0..=UMBAUER_MAX)
            .map(|i| modell("l-kd", "wb-lokal", &format!("m{i}")))
            .collect();
        assert_eq!(
            Umbau::neu(&v, an, viele[..UMBAUER_MAX].to_vec()).map(|u| u.umbauer().len()),
            Ok(UMBAUER_MAX)
        );
        assert_eq!(Umbau::neu(&v, an, viele), Err(UmbauFehler::ZuViele));
        assert_eq!(
            Umbau::neu(&v, an, vec![Umbauer::Regeln, Umbauer::Regeln]),
            Err(UmbauFehler::Doppelt)
        );
        assert_eq!(
            Umbau::neu(&v, an, vec![modell("l-gibtsnicht", "wb-lokal", "m")]),
            Err(UmbauFehler::RouteUnbekannt(s("l-gibtsnicht")))
        );
        assert_eq!(
            Umbau::neu(&v, an, vec![modell("l-kd", "WB-lokal", "m")]),
            Err(UmbauFehler::SchluesselForm(s("WB-lokal")))
        );
        for falsch in ["", "a b", "m\u{e4}"] {
            assert_eq!(
                Umbau::neu(&v, an, vec![modell("l-kd", "wb-lokal", falsch)]),
                Err(UmbauFehler::ModellForm(s(falsch)))
            );
        }
        let u = Umbau::neu(&v, an, Vec::new()).expect("an empty list is valid");
        assert_eq!((u.an(), u.umbauer().len()), (an, 0));
    }
    assert_eq!(Umbau::aus().umbauer(), &[Umbauer::Regeln]);
}

/// Codes, limits and messages: fixed texts that name no content, customer or model.
#[test]
fn codes_grenzen_und_meldungen() {
    assert_eq!(UmbauGrund::Umbauen.code(), "umbauen");
    assert_eq!(UmbauGrund::OhneUmbauer.code(), "umbau-ohne-umbauer");
    assert_eq!(UmbauGrund::Tor(Grund::Frei).code(), "frei");
    let m = modell("l-kd", "wb-lokal", "lokal-gross");
    assert_eq!((Umbauer::Regeln.code(), m.code()), ("regeln", "modell"));
    assert_eq!(
        (Umbauer::Regeln.grenze(), m.grenze()),
        (GRENZE_REGELN, GRENZE_MODELL)
    );
    let v = vorgabe();
    let a = frage(
        &v,
        &an(&v, vec![m]),
        Some("kundendaten"),
        "c-int",
        Some("k-a"),
    );
    let meldung = a.meldung(Some("c-int"));
    assert_eq!(meldung, "Einheit wird für Route c-int umgebaut");
    for fremd in ["k-a", "wb-lokal", "lokal-gross", "kundendaten", "intern"] {
        assert!(!meldung.contains(fremd), "{fremd}");
        assert!(!REGELTEXT.contains(fremd), "{fremd}");
    }
}

//! Tests of the search over stages: stage choice, second check of R, counting of blocked hits, mix of customers.

use std::sync::Arc;

use super::testhilfe::{AttrappeProzess, AttrappeRechte, GRUND, Regel, lage, roh, sitzung};
use super::{
    GRUND_OHNE_KLASSE, Rohantwort, Stufen, StummerProzess, Suchprozess, rrf, sperre_eintragen,
};
use crate::typen::Feldwert;
use crate::typen::grenzen::K_MAX;
use crate::{Einheit, Fehlercode, Frage, Sperre, Suche, Urteil, Weise};

fn frage(q: &str, k: u32) -> Frage {
    Frage {
        q: q.to_owned(),
        k,
        raeume: Vec::new(),
    }
}

fn chat(route: &str, kunde: Option<&str>) -> Weise {
    Weise::Chat {
        route: route.to_owned(),
        kunde: kunde.map(str::to_owned),
    }
}

/// `Stufen` over the given fake processes; the test keeps its handles.
fn stufen(rechte: &Arc<AttrappeRechte>, prozesse: &[&Arc<AttrappeProzess>]) -> Stufen {
    Stufen {
        rechte: rechte.clone(),
        prozesse: prozesse
            .iter()
            .map(|p| Box::new(Arc::clone(p)) as Box<dyn Suchprozess>)
            .collect(),
        sortierer: super::sortierung::Sortierer::default(),
    }
}

fn pfade(a: &crate::SuchAntwort) -> Vec<&str> {
    a.treffer.iter().map(|t| t.pfad.as_str()).collect()
}

/// A rule by the class of the written field: `oeffentlich` and `intern` pass, `vertraulich` is blocked, a unit of a
/// room `r-fremd` does not exist.
fn nach_klasse() -> Regel {
    Box::new(|e: &Einheit, _| {
        if e.raum == "r-fremd" {
            return Ok(Urteil::Unsichtbar);
        }
        match &e.klasse {
            Feldwert::Text(k) if k == "vertraulich" => Ok(Urteil::Gesperrt),
            Feldwert::Text(_) | Feldwert::Fehlt => Ok(Urteil::Frei),
            Feldwert::KeinText => Ok(Urteil::Gesperrt),
        }
    })
}

#[test]
fn rrf_mixes_by_rank_not_by_score() {
    let a = vec!["a1".to_string(), "a2".to_string()];
    let b = vec!["b1".to_string(), "a2".to_string()];
    assert_eq!(rrf(&[a, b], 15), vec!["a2", "a1", "b1"]);
}

#[test]
fn a_person_without_a_reading_class_gets_no_search() {
    let rechte = Arc::new(AttrappeRechte::frei(None));
    let p = Arc::new(AttrappeProzess::mit("intern", vec![]));
    let s = stufen(&rechte, &[&p]);
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::PersonOhneLeseklasse);
    assert!(p.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn a_reading_class_the_settings_do_not_know_gets_no_search() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("geheim")));
    let p = Arc::new(AttrappeProzess::mit("intern", vec![]));
    let s = stufen(&rechte, &[&p]);
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::PersonOhneLeseklasse);
}

#[test]
fn only_the_stage_of_the_reading_class_is_asked_with_every_room_of_the_person() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let intern = Arc::new(AttrappeProzess::mit(
        "intern",
        vec![roh("r-eins", "a.md", Some("intern"), None)],
    ));
    let hoch = Arc::new(AttrappeProzess::mit("kundendaten", vec![]));
    let s = stufen(&rechte, &[&intern, &hoch]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert_eq!(pfade(&a), vec!["a.md"]);
    let aufrufe = intern.aufrufe.lock().expect("lock").clone();
    assert_eq!(
        aufrufe,
        vec![(
            "x".to_owned(),
            K_MAX,
            vec!["r-eins".to_owned(), "r-zwei".to_owned()]
        )]
    );
    assert!(hoch.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn the_rooms_of_the_request_narrow_the_rooms_and_a_room_without_a_role_is_passed_over() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let p = Arc::new(AttrappeProzess::mit("intern", vec![]));
    let s = stufen(&rechte, &[&p]);
    let mut f = frage("x", 5);
    f.raeume = vec!["r-zwei".to_owned(), "r-ohne-rolle".to_owned()];
    s.suchen(&lage(&[]), &sitzung(), &f, &Weise::Lesen)
        .expect("search");
    let aufrufe = p.aufrufe.lock().expect("lock").clone();
    assert_eq!(aufrufe[0].2, vec!["r-zwei".to_owned()]);
    f.raeume = vec!["r-ohne-rolle".to_owned()];
    let a = s
        .suchen(&lage(&[]), &sitzung(), &f, &Weise::Lesen)
        .expect("search");
    assert_eq!(a.treffer, [] as [crate::typen::Treffer; 0]);
    assert_eq!(
        p.aufrufe.lock().expect("lock").len(),
        1,
        "no process is asked"
    );
}

#[test]
fn a_hit_of_a_room_without_a_role_is_dropped_before_r_and_never_counts() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")).mit_regel(nach_klasse()));
    let p = Arc::new(AttrappeProzess::mit(
        "intern",
        vec![
            roh("r-fremd", "x.md", Some("oeffentlich"), None),
            roh("r-eins", "a.md", Some("intern"), None),
        ],
    ));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert_eq!(pfade(&a), vec!["a.md"]);
    assert_eq!(a.gesperrt, 0);
    assert_eq!(
        rechte.gepruefte(),
        1,
        "the hit of the foreign room never reaches R"
    );
}

#[test]
fn every_hit_passes_r_again_and_a_blocked_one_counts_among_the_first_k() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("vertraulich")).mit_regel(nach_klasse()));
    let p = Arc::new(AttrappeProzess::mit(
        "vertraulich",
        vec![
            roh("r-eins", "a.md", Some("oeffentlich"), None),
            roh("r-eins", "b.md", Some("vertraulich"), None),
            roh("r-eins", "c.md", Some("intern"), None),
            roh("r-eins", "d.md", Some("vertraulich"), None),
            roh("r-eins", "e.md", Some("intern"), None),
        ],
    ));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 3), &Weise::Lesen)
        .expect("search");
    assert_eq!(
        pfade(&a),
        vec!["a.md", "c.md", "e.md"],
        "a blocked hit takes no place"
    );
    assert_eq!(
        a.gesperrt, 1,
        "only b.md lies among the first three of the list"
    );
    assert_eq!(a.gesperrt_kunde, 0);
    assert_eq!(a.sperren, vec![sperre(1, GRUND, Some("vertraulich"), None)]);
    assert_eq!(rechte.gepruefte(), 5);
}

#[test]
fn a_blocked_hit_of_a_customer_counts_for_the_customer() {
    let rechte = Arc::new(
        AttrappeRechte::frei(Some("kundendaten")).mit_regel(Box::new(|e: &Einheit, _| {
            Ok(if e.kunde == Feldwert::Fehlt {
                Urteil::Frei
            } else {
                Urteil::Gesperrt
            })
        })),
    );
    let p = Arc::new(AttrappeProzess::mit(
        "kundendaten",
        vec![roh("r-eins", "a.md", Some("kundendaten"), Some("k-eins"))],
    ));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert_eq!(a.treffer, [] as [crate::typen::Treffer; 0]);
    assert_eq!((a.gesperrt, a.gesperrt_kunde), (1, 1));
    assert_eq!(
        a.sperren,
        vec![sperre(1, GRUND, Some("kundendaten"), Some("k-eins"))]
    );
}

#[test]
fn a_hit_with_a_class_that_is_no_text_counts_as_blocked_even_if_r_says_free() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let mut kaputt = roh("r-eins", "a.md", None, None);
    kaputt.klasse = Feldwert::KeinText;
    let p = Arc::new(AttrappeProzess::mit("intern", vec![kaputt]));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert_eq!(a.treffer, [] as [crate::typen::Treffer; 0]);
    assert_eq!(a.gesperrt, 1);
    assert_eq!(a.sperren, vec![sperre(1, GRUND_OHNE_KLASSE, None, None)]);
}

fn sperre(anzahl: u32, grund: &str, klasse: Option<&str>, kunde: Option<&str>) -> Sperre {
    Sperre {
        anzahl,
        grund: grund.to_owned(),
        klasse: klasse.map(str::to_owned),
        kunde: kunde.map(str::to_owned),
    }
}

#[test]
fn blocked_outputs_of_the_same_reason_class_and_customer_form_one_group_in_the_order_of_first_sight()
 {
    let mut l = Vec::new();
    for s in [
        sperre(1, "a", Some("x"), None),
        sperre(1, "b", Some("x"), None),
        sperre(2, "a", Some("x"), None),
        sperre(1, "a", Some("y"), None),
        sperre(1, "a", Some("x"), Some("k")),
        sperre(1, "b", Some("x"), None),
    ] {
        sperre_eintragen(&mut l, s);
    }
    assert_eq!(
        l,
        vec![
            sperre(3, "a", Some("x"), None),
            sperre(2, "b", Some("x"), None),
            sperre(1, "a", Some("y"), None),
            sperre(1, "a", Some("x"), Some("k")),
        ]
    );
    let mut voll = vec![sperre(u32::MAX, "a", None, None)];
    sperre_eintragen(&mut voll, sperre(1, "a", None, None));
    assert_eq!(voll[0].anzahl, u32::MAX, "the sum stops at the top");
}

#[test]
fn the_groups_of_a_search_add_up_to_the_blocked_count() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("vertraulich")).mit_regel(nach_klasse()));
    let mut kaputt = roh("r-eins", "k.md", None, None);
    kaputt.klasse = Feldwert::KeinText;
    let p = Arc::new(AttrappeProzess::mit(
        "vertraulich",
        vec![
            roh("r-eins", "a.md", Some("vertraulich"), None),
            kaputt,
            roh("r-eins", "b.md", Some("vertraulich"), None),
            roh("r-eins", "c.md", Some("intern"), None),
        ],
    ));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 10), &Weise::Lesen)
        .expect("search");
    assert_eq!(a.gesperrt, 3);
    assert_eq!(
        a.sperren,
        vec![
            sperre(2, GRUND, Some("vertraulich"), None),
            sperre(1, GRUND_OHNE_KLASSE, None, None),
        ]
    );
    assert_eq!(a.sperren.iter().map(|g| g.anzahl).sum::<u32>(), a.gesperrt);
}

#[test]
fn a_block_without_a_reason_ends_the_search_with_an_internal_error() {
    let mut r = AttrappeRechte::frei(Some("vertraulich")).mit_regel(nach_klasse());
    r.grund = None;
    let rechte = Arc::new(r);
    let p = Arc::new(AttrappeProzess::mit(
        "vertraulich",
        vec![roh("r-eins", "a.md", Some("vertraulich"), None)],
    ));
    let s = stufen(&rechte, &[&p]);
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 10), &Weise::Lesen);
    assert_eq!(
        r.expect_err("an error"),
        Fehlercode::Intern,
        "no line can be written without a reason"
    );
}

#[test]
fn a_missing_class_shows_the_default_class_and_a_customer_shows_as_text() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let p = Arc::new(AttrappeProzess::mit(
        "intern",
        vec![
            roh("r-eins", "a.md", None, None),
            roh("r-eins", "b.md", Some("oeffentlich"), Some("k-eins")),
        ],
    ));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert_eq!(
        a.treffer[0].klasse, "intern",
        "the default class of the settings"
    );
    assert_eq!(a.treffer[0].kunde, None);
    assert_eq!(a.treffer[1].kunde.as_deref(), Some("k-eins"));
}

#[test]
fn a_successor_that_r_blocks_does_not_appear_and_the_status_stays() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")).mit_regel(nach_klasse()));
    let mut alt = roh("r-eins", "alt.md", Some("oeffentlich"), None);
    alt.status = "abgeloest".to_owned();
    alt.abgeloest_durch = vec![
        Einheit {
            raum: "r-eins".into(),
            pfad: "neu.md".into(),
            klasse: Feldwert::Text("intern".into()),
            kunde: Feldwert::Fehlt,
        },
        Einheit {
            raum: "r-eins".into(),
            pfad: "geheim.md".into(),
            klasse: Feldwert::Text("vertraulich".into()),
            kunde: Feldwert::Fehlt,
        },
        Einheit {
            raum: "r-fremd".into(),
            pfad: "fremd.md".into(),
            klasse: Feldwert::Text("oeffentlich".into()),
            kunde: Feldwert::Fehlt,
        },
    ];
    let p = Arc::new(AttrappeProzess::mit("intern", vec![alt]));
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    let t = &a.treffer[0];
    assert_eq!(t.status, "abgeloest");
    assert_eq!(t.abgeloest_durch.len(), 1);
    assert_eq!(t.abgeloest_durch[0].pfad, "neu.md");
    assert_eq!(a.gesperrt, 0, "a blocked successor is no blocked hit");
}

#[test]
fn a_person_with_the_highest_class_asks_every_customer_stage_and_the_lists_are_mixed_by_rank() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("kundendaten")));
    let klasse = Arc::new(AttrappeProzess::mit(
        "kundendaten",
        vec![
            roh("r-eins", "k1.md", Some("kundendaten"), None),
            roh("r-eins", "k2.md", Some("kundendaten"), None),
        ],
    ));
    let eins = Arc::new(AttrappeProzess::mit(
        "kundendaten:k-eins",
        vec![roh("r-eins", "e1.md", Some("kundendaten"), Some("k-eins"))],
    ));
    let zwei = Arc::new(AttrappeProzess::mit(
        "kundendaten:k-zwei",
        vec![
            roh("r-eins", "z1.md", Some("kundendaten"), Some("k-zwei")),
            roh("r-eins", "k2.md", Some("kundendaten"), None),
        ],
    ));
    let s = stufen(&rechte, &[&klasse, &eins, &zwei]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 10), &Weise::Lesen)
        .expect("search");
    // k2.md stands in two lists, so it wins; the others have the same score and keep the order of the lists.
    assert_eq!(pfade(&a), vec!["k2.md", "k1.md", "e1.md", "z1.md"]);
}

#[test]
fn a_person_below_the_highest_class_never_asks_a_customer_stage() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("vertraulich")));
    let klasse = Arc::new(AttrappeProzess::mit("vertraulich", vec![]));
    let eins = Arc::new(AttrappeProzess::mit("kundendaten:k-eins", vec![]));
    let s = stufen(&rechte, &[&klasse, &eins]);
    s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert!(eins.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn a_chat_asks_the_stricter_stage_of_the_person_and_the_route() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("kundendaten")));
    let oeffentlich = Arc::new(AttrappeProzess::mit("oeffentlich", vec![]));
    let hoch = Arc::new(AttrappeProzess::mit("kundendaten", vec![]));
    let s = stufen(&rechte, &[&oeffentlich, &hoch]);
    s.suchen(
        &lage(&[]),
        &sitzung(),
        &frage("x", 5),
        &chat("cloud-o", None),
    )
    .expect("search");
    assert_eq!(oeffentlich.aufrufe.lock().expect("lock").len(), 1);
    assert!(hoch.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn a_chat_with_a_customer_asks_only_the_stage_of_that_customer() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("kundendaten")));
    let klasse = Arc::new(AttrappeProzess::mit("kundendaten", vec![]));
    let eins = Arc::new(AttrappeProzess::mit("kundendaten:k-eins", vec![]));
    let zwei = Arc::new(AttrappeProzess::mit("kundendaten:k-zwei", vec![]));
    let s = stufen(&rechte, &[&klasse, &eins, &zwei]);
    s.suchen(
        &lage(&[]),
        &sitzung(),
        &frage("x", 5),
        &chat("lokal-l", Some("k-eins")),
    )
    .expect("search");
    assert_eq!(eins.aufrufe.lock().expect("lock").len(), 1);
    assert!(zwei.aufrufe.lock().expect("lock").is_empty());
    assert_eq!(klasse.aufrufe.lock().expect("lock").len(), 1);
}

#[test]
fn a_chat_on_a_route_without_a_class_gets_no_search() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let p = Arc::new(AttrappeProzess::mit("intern", vec![]));
    let s = stufen(&rechte, &[&p]);
    let r = s.suchen(
        &lage(&[]),
        &sitzung(),
        &frage("x", 5),
        &chat("lokal-n", None),
    );
    assert_eq!(r.expect_err("an error"), Fehlercode::RouteOhneKlasse);
    let r = s.suchen(
        &lage(&[]),
        &sitzung(),
        &frage("x", 5),
        &chat("cloud-x", None),
    );
    assert_eq!(r.expect_err("an error"), Fehlercode::RouteOhneKlasse);
}

#[test]
fn a_missing_stage_is_a_silent_search_and_no_other_stage_stands_in() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let oeffentlich = Arc::new(AttrappeProzess::mit(
        "oeffentlich",
        vec![roh("r-eins", "a.md", Some("oeffentlich"), None)],
    ));
    let s = stufen(&rechte, &[&oeffentlich]);
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::SucheStumm);
}

#[test]
fn a_process_that_does_not_answer_makes_the_search_silent_whatever_the_error() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("kundendaten")));
    let klasse = Arc::new(AttrappeProzess::mit(
        "kundendaten",
        vec![roh("r-eins", "a.md", Some("kundendaten"), None)],
    ));
    let mut stumm = AttrappeProzess::mit("kundendaten:k-eins", vec![]);
    stumm.antwort = Err(Fehlercode::Intern);
    let stumm = Arc::new(stumm);
    let s = stufen(&rechte, &[&klasse, &stumm]);
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::SucheStumm);
}

#[test]
fn a_fallback_of_a_process_shows_in_the_answer_and_in_the_stages() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let mut p = AttrappeProzess::mit("intern", vec![]);
    p.antwort = Ok(Rohantwort {
        treffer: vec![],
        rueckfall: true,
    });
    let p = Arc::new(p);
    let s = stufen(&rechte, &[&p]);
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert!(a.rueckfall);
    let st = s.stufen();
    assert_eq!(st.len(), 1);
    assert_eq!(st[0].stufe, "intern");
    assert!(st[0].erreichbar);
    assert_eq!(st[0].rueckfall, 1);
}

#[test]
fn an_error_of_r_stops_the_search_and_ends_every_process_on_beenden() {
    let rechte = Arc::new(
        AttrappeRechte::frei(Some("intern"))
            .mit_regel(Box::new(|_, _| Err(Fehlercode::ForgejoStumm))),
    );
    let p = Arc::new(AttrappeProzess::mit(
        "intern",
        vec![roh("r-eins", "a.md", Some("intern"), None)],
    ));
    let s = stufen(&rechte, &[&p]);
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::ForgejoStumm);
    s.beenden();
    assert_eq!(p.beendet.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn a_missing_stage_of_a_customer_with_a_local_route_is_silent() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("kundendaten")));
    let klasse = Arc::new(AttrappeProzess::mit("kundendaten", vec![]));
    let s = stufen(&rechte, &[&klasse]);
    let r = s.suchen(
        &lage(&[]),
        &sitzung(),
        &frage("x", 5),
        &chat("lokal-l", Some("k-eins")),
    );
    assert_eq!(
        r.expect_err("an error"),
        Fehlercode::SucheStumm,
        "k-eins has a local route, so its stage must run"
    );
}

#[test]
fn a_customer_without_a_local_route_has_no_stage_and_its_room_gives_no_hit() {
    let rechte = Arc::new(AttrappeRechte::frei(Some("kundendaten")));
    let klasse = Arc::new(AttrappeProzess::mit(
        "kundendaten",
        vec![roh("r-eins", "a.md", Some("kundendaten"), None)],
    ));
    let s = stufen(&rechte, &[&klasse]);
    // k-zwei lists no allowed route, so there is no stage for it: no error, no hit of it.
    let a = s
        .suchen(
            &lage(&[]),
            &sitzung(),
            &frage("x", 5),
            &chat("lokal-l", Some("k-zwei")),
        )
        .expect("search");
    assert_eq!(pfade(&a), vec!["a.md"]);
    assert_eq!(klasse.aufrufe.lock().expect("lock").len(), 1);
    // A person with the highest class asks the stages that exist and never fails for the one that does not.
    let a = s
        .suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen)
        .expect("search");
    assert_eq!(pfade(&a), vec!["a.md"]);
}

#[test]
fn the_silent_stand_in_never_answers_and_shows_as_unreachable() {
    let stumm = StummerProzess::neu("intern");
    assert_eq!(stumm.stufe(), "intern");
    assert_eq!(
        stumm.suchen("x", 5, &[]).expect_err("an error"),
        Fehlercode::SucheStumm
    );
    assert!(!stumm.erreichbar());
    let rechte = Arc::new(AttrappeRechte::frei(Some("intern")));
    let s = Stufen {
        rechte,
        prozesse: vec![Box::new(stumm)],
        sortierer: super::sortierung::Sortierer::default(),
    };
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::SucheStumm);
    let st = s.stufen();
    assert_eq!(
        (st[0].stufe.as_str(), st[0].erreichbar, st[0].rueckfall),
        ("intern", false, 0)
    );
}

#[test]
fn the_start_gives_a_stand_in_for_every_stage_that_cannot_run_and_nothing_for_a_customer_without_route()
 {
    // The program does not exist, so every stage with a plan fails to start. Stages without a plan: `intern` has no route,
    // `kundendaten:k-zwei` has no local route.
    let s = Stufen::starten(&lage(&[]), Arc::new(AttrappeRechte::frei(Some("intern"))));
    let namen: Vec<String> = s.stufen().iter().map(|x| x.stufe.clone()).collect();
    assert_eq!(
        namen,
        vec![
            "oeffentlich",
            "intern",
            "vertraulich",
            "kundendaten",
            "kundendaten:k-eins"
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>(),
    );
    assert!(s.stufen().iter().all(|x| !x.erreichbar));
    let r = s.suchen(&lage(&[]), &sitzung(), &frage("x", 5), &Weise::Lesen);
    assert_eq!(r.expect_err("an error"), Fehlercode::SucheStumm);
}

#[test]
fn a_customer_that_allows_only_a_cloud_route_gets_no_process_and_no_hit_though_a_local_route_exists()
 {
    let mut l = lage(&[]);
    l.vorgabe = super::testhilfe::vorgabe(
        super::testhilfe::routen(),
        vec![datentor::Kunde {
            schluessel: "k-eins".to_owned(),
            erlaubt: vec!["cloud-k".to_owned()],
            verboten: Vec::new(),
        }],
    );
    assert!(
        l.vorgabe.route("lokal-l").is_some(),
        "a local route exists, the customer does not allow it"
    );
    assert_eq!(super::prozess::kundenroute(&l.vorgabe, "k-eins"), None);
    assert!(super::prozess::Startplan::fuer_stufe(&l, "kundendaten:k-eins", 4).is_none());
    let s = Stufen::starten(&l, Arc::new(AttrappeRechte::frei(Some("kundendaten"))));
    assert!(
        s.stufen().iter().all(|x| x.stufe != "kundendaten:k-eins"),
        "no process, not even a silent one"
    );
    // A search for the customer asks no stage of it and finds nothing of it; the stage of the class is silent here only
    // because the test program does not exist.
    let klasse = Arc::new(AttrappeProzess::mit("kundendaten", vec![]));
    let s = stufen(
        &Arc::new(AttrappeRechte::frei(Some("kundendaten"))),
        &[&klasse],
    );
    let a = s
        .suchen(
            &l,
            &sitzung(),
            &frage("x", 5),
            &chat("lokal-l", Some("k-eins")),
        )
        .expect("search");
    assert_eq!(a.treffer, [] as [crate::typen::Treffer; 0]);
}

use serde_json::{Value, json};

use super::{
    Aenderung, Bereich, KONTEXTE_MAX, Pruefkontext, Vorschau, Vorschaufehler, Wirkung,
    anwenden_pruefen, kontexte_lesen, pruefsumme, vorschau,
};
use crate::{Stand, sicht};

const A: &str = "ps_00000000000000000000000000000b01";
const U: &str = "ps_00000000000000000000000000000c01";
const V: &str = "ps_00000000000000000000000000000c02";
/// An entry of the list of locks.
const X: &str = "rm -rf";

#[allow(clippy::needless_pass_by_value)]
fn stand(firma: Value, g_eins: Value, g_zwei: Value, nutzer: Value) -> Stand {
    Stand::aus_wert(&json!({
        "klassen": ["oeffentlich", "intern"], "admins": [A],
        "gruppen": {"g-eins": [U], "g-zwei": [V]},
        "werte": {"firma": firma, "gruppen": {"g-eins": g_eins, "g-zwei": g_zwei}, "nutzer": nutzer}
    }))
    .expect("state")
}

fn einfach(firma: Value) -> Stand {
    stand(firma, json!({}), json!({}), json!({}))
}

fn person(p: &str) -> Pruefkontext {
    Pruefkontext {
        person: Some(p.to_owned()),
        ..Pruefkontext::default()
    }
}

fn team(t: &str) -> Pruefkontext {
    Pruefkontext {
        team: Some(t.to_owned()),
        ..Pruefkontext::default()
    }
}

fn kunde(k: &str) -> Pruefkontext {
    Pruefkontext {
        kunde: Some(k.to_owned()),
        ..Pruefkontext::default()
    }
}

fn fragen(aktiv: &Stand, kandidat: &Stand, k: &[Pruefkontext]) -> Result<Vorschau, Vorschaufehler> {
    vorschau(aktiv, kandidat, A, &Bereich::Firma, k)
}

fn grund(f: &Vorschaufehler) -> Value {
    f.als_wert()["grund"].clone()
}

#[test]
fn a_group_that_drops_a_lock_the_company_still_sets_changes_nothing() {
    let aktiv = stand(
        json!({"gate.sperrliste": [X]}),
        json!({"gate.sperrliste": [X]}),
        json!({}),
        json!({}),
    );
    let kandidat = stand(
        json!({"gate.sperrliste": [X]}),
        json!({}),
        json!({}),
        json!({}),
    );
    let v = fragen(&aktiv, &kandidat, &[person(U), team("g-eins")]).expect("report");
    assert_eq!(v.kontexte.len(), 2);
    assert!(v.kontexte.iter().all(|k| k.aenderungen.is_empty()));
    let neu = sicht(&kandidat, U);
    assert_eq!(
        neu.eintrag("gate.sperrliste").expect("key").wert,
        json!([X])
    );
}

#[test]
fn dropping_the_only_lock_shows_the_opening() {
    let aktiv = einfach(json!({"gate.sperrliste": [X]}));
    let kandidat = einfach(json!({}));
    let v = fragen(&aktiv, &kandidat, &[person(U)]).expect("report");
    let a = &v.kontexte[0].aenderungen;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].schluessel, "gate.sperrliste");
    assert_eq!(a[0].vorher.wert, json!([X]));
    assert_eq!(a[0].nachher.wert, json!([]));
    assert_eq!(
        (
            a[0].vorher.herkunft.as_str(),
            a[0].nachher.herkunft.as_str()
        ),
        ("firma", "firma")
    );
    assert_eq!(
        (a[0].wirkung, a[0].regel),
        (Wirkung::Lockerer, "vereinigung")
    );
}

#[test]
fn a_new_lock_tightens_and_names_the_deciding_level() {
    let aktiv = einfach(json!({}));
    let kandidat = stand(
        json!({}),
        json!({"gate.sperrliste": [X]}),
        json!({}),
        json!({}),
    );
    let v = fragen(&aktiv, &kandidat, &[person(U), person(V)]).expect("report");
    let a = &v.kontexte[0].aenderungen;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].nachher.herkunft, "gruppe g-eins");
    assert_eq!(a[0].wirkung, Wirkung::Strenger);
    // the other group is not touched
    assert_eq!(v.kontexte[1].aenderungen, Vec::<Aenderung>::new());
}

#[test]
fn a_person_who_moves_to_another_group_gets_the_rules_of_the_new_group() {
    let aktiv = stand(
        json!({}),
        json!({"terminal.schriftgroesse": 15}),
        json!({}),
        json!({}),
    );
    let kandidat = Stand::aus_wert(&json!({
        "klassen": ["oeffentlich", "intern"], "admins": [A],
        "gruppen": {"g-eins": [], "g-zwei": [U, V]},
        "werte": {"firma": {}, "gruppen": {"g-eins": {"terminal.schriftgroesse": 15}, "g-zwei": {}}, "nutzer": {}}
    }))
    .expect("state");
    let v = fragen(&aktiv, &kandidat, &[person(U)]).expect("report");
    let a = &v.kontexte[0].aenderungen;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].schluessel, "terminal.schriftgroesse");
    assert_eq!(
        (a[0].vorher.wert.clone(), a[0].nachher.wert.clone()),
        (json!(15), json!(13))
    );
    // a free choice has no order
    assert_eq!(a[0].wirkung, Wirkung::Geaendert);
}

#[test]
fn a_team_context_is_an_imagined_member_of_the_group() {
    let aktiv = einfach(json!({}));
    let kandidat = stand(
        json!({}),
        json!({"terminal.schriftgroesse": 20}),
        json!({}),
        json!({"ps_00000000000000000000000000000c09": {"terminal.schriftgroesse": 30}}),
    );
    let v = fragen(&aktiv, &kandidat, &[team("g-eins"), team("g-zwei")]).expect("report");
    assert_eq!(v.kontexte[0].aenderungen[0].nachher.wert, json!(20));
    assert_eq!(v.kontexte[1].aenderungen, Vec::<Aenderung>::new());
}

#[test]
fn the_imagined_member_is_taken_out_of_both_states() {
    let gast = "ps_00000000000000000000000000000000";
    // a real person with the pseudonym of the imagined member is neither admin nor member nor holder of values here
    let mut aktiv = einfach(json!({}));
    aktiv.admins.push(gast.to_owned());
    aktiv.gruppen[1].1.push(gast.to_owned());
    aktiv.werte.nutzer.insert(
        gast.to_owned(),
        json!({"terminal.schriftgroesse": 31})
            .as_object()
            .cloned()
            .expect("map"),
    );
    let v = fragen(&aktiv, &aktiv, &[team("g-eins"), team("g-zwei")]).expect("report");
    assert!(v.kontexte.iter().all(|k| k.aenderungen.is_empty()));
    let kandidat = einfach(json!({"terminal.schriftgroesse": 11}));
    let v = fragen(&aktiv, &kandidat, &[team("g-zwei")]).expect("report");
    // the value of the person `gast` does not count for the team: 13 (default) becomes 11
    assert_eq!(
        (
            v.kontexte[0].aenderungen[0].vorher.wert.clone(),
            v.kontexte[0].aenderungen[0].nachher.wert.clone()
        ),
        (json!(13), json!(11))
    );
}

#[test]
fn a_context_without_group_sees_only_the_company() {
    let aktiv = einfach(json!({}));
    let kandidat = stand(
        json!({"terminal.schriftgroesse": 11}),
        json!({"terminal.schriftgroesse": 20}),
        json!({}),
        json!({}),
    );
    let v = fragen(&aktiv, &kandidat, &[kunde("k-eins")]).expect("report");
    assert_eq!(v.kontexte[0].aenderungen[0].nachher.wert, json!(11));
}

#[test]
fn values_that_hang_on_a_project_or_a_customer() {
    let aktiv = einfach(json!({"kosten.kunden": {"p-eins": "k-eins"}}));
    let kandidat = einfach(json!({
        "kosten.kunden": {"p-eins": "k-zwei"},
        "kosten.preise": {"waehrung": "EUR", "einheit": 2, "routen": {}},
        "kosten.budgets": [{"projekt": "p-eins", "grenze": 500}, {"kunde": "k-zwei", "grenze": 900}]
    }));
    let k = Pruefkontext {
        projekt: Some("p-eins".to_owned()),
        kunde: Some("k-zwei".to_owned()),
        ..Pruefkontext::default()
    };
    let v = fragen(&aktiv, &kandidat, &[k]).expect("report");
    let namen: Vec<(&str, Wirkung)> = v.kontexte[0]
        .aenderungen
        .iter()
        .map(|a| (a.schluessel.as_str(), a.wirkung))
        .collect();
    for gesucht in [
        ("kosten.kunden/projekt/p-eins", Wirkung::Geaendert),
        ("kosten.budgets/projekt/p-eins", Wirkung::Strenger),
        ("kosten.budgets/kunde/k-zwei", Wirkung::Strenger),
    ] {
        assert!(namen.contains(&gesucht), "{gesucht:?} in {namen:?}");
    }
    let kunden = v.kontexte[0]
        .aenderungen
        .iter()
        .find(|a| a.schluessel == "kosten.kunden/projekt/p-eins")
        .expect("change");
    assert_eq!(
        (kunden.vorher.wert.clone(), kunden.nachher.wert.clone()),
        (json!("k-eins"), json!("k-zwei"))
    );
}

#[test]
fn a_budget_that_goes_or_grows_loosens() {
    let preise = json!({"waehrung": "EUR", "einheit": 2, "routen": {}});
    let aktiv = einfach(json!({
        "kosten.preise": preise,
        "kosten.budgets": [{"projekt": "p-eins", "grenze": 500}, {"projekt": "p-zwei", "grenze": 500}, {"projekt": "p-drei", "grenze": 500}]
    }));
    let kandidat = einfach(json!({
        "kosten.preise": preise,
        "kosten.budgets": [{"projekt": "p-zwei", "grenze": 900}, {"projekt": "p-drei", "grenze": 100}]
    }));
    let projekt = |p: &str| Pruefkontext {
        projekt: Some(p.to_owned()),
        ..Pruefkontext::default()
    };
    let v = fragen(
        &aktiv,
        &kandidat,
        &[projekt("p-eins"), projekt("p-zwei"), projekt("p-drei")],
    )
    .expect("report");
    let wirkung = |i: usize| {
        v.kontexte[i]
            .aenderungen
            .iter()
            .find(|a| a.schluessel.starts_with("kosten.budgets/"))
            .map(|a| a.wirkung)
    };
    assert_eq!(wirkung(0), Some(Wirkung::Lockerer));
    assert_eq!(wirkung(1), Some(Wirkung::Lockerer));
    assert_eq!(wirkung(2), Some(Wirkung::Strenger));
}

#[test]
fn a_value_that_setzen_would_refuse_gives_an_error_and_no_report() {
    let aktiv = einfach(json!({}));
    let ungueltig = [
        (
            json!({"gate.sperrliste": "keine Liste"}),
            json!({}),
            json!({}),
            "firma",
            "gate.sperrliste",
            "ebenen.wert_ungueltig",
        ),
        (
            json!({"gibt.es.nicht": 1}),
            json!({}),
            json!({}),
            "firma",
            "gibt.es.nicht",
            "ebenen.einstellung_unbekannt",
        ),
        (
            json!({}),
            json!({"optionen.herabstufen": true}),
            json!({}),
            "gruppe",
            "optionen.herabstufen",
            "ebenen.lockerung",
        ),
        (
            json!({}),
            json!({"optionen.lokale_ca": true}),
            json!({}),
            "gruppe",
            "optionen.lokale_ca",
            "ebenen.ebene_gesperrt",
        ),
        (
            json!({"terminal.schriftgroesse": null}),
            json!({}),
            json!({}),
            "firma",
            "terminal.schriftgroesse",
            "ebenen.wert_ungueltig",
        ),
        (
            json!({}),
            json!({}),
            json!({U: {"optionen.herabstufen": true}}),
            "nutzer",
            "optionen.herabstufen",
            "ebenen.lockerung",
        ),
    ];
    for (firma, g_eins, nutzer, ebene, schluessel, code) in ungueltig {
        let kandidat = stand(firma, g_eins, json!({}), nutzer);
        let fehler = fragen(&aktiv, &kandidat, &[person(U)]).expect_err(code);
        assert_eq!(
            fehler,
            Vorschaufehler::KandidatUngueltig {
                ebene: ebene.to_owned(),
                schluessel: schluessel.to_owned(),
                code
            }
        );
    }
    // a group that the company file does not have
    let mut kandidat = einfach(json!({}));
    kandidat.werte.gruppen.insert(
        "g-drei".to_owned(),
        json!({"terminal.schriftgroesse": 14})
            .as_object()
            .cloned()
            .expect("map"),
    );
    let fehler = fragen(&aktiv, &kandidat, &[person(U)]).expect_err("group");
    assert_eq!(grund(&fehler), "ebenen.gruppe_unbekannt");
}

#[test]
fn a_loosening_below_a_level_that_the_candidate_holds_is_an_error_too() {
    // the group is checked against the company of the candidate, not against the active company
    let aktiv = stand(
        json!({"optionen.herabstufen": true}),
        json!({"optionen.herabstufen": true}),
        json!({}),
        json!({}),
    );
    let kandidat = stand(
        json!({"optionen.herabstufen": false}),
        json!({"optionen.herabstufen": true}),
        json!({}),
        json!({}),
    );
    let fehler = fragen(&aktiv, &kandidat, &[person(U)]).expect_err("loosening");
    assert_eq!(grund(&fehler), "ebenen.lockerung");
    assert_eq!(fehler.als_wert()["ebene"], "gruppe");
}

#[test]
fn the_session_choice_is_checked_after_the_limits_of_the_same_place() {
    let aktiv = einfach(json!({}));
    // `sitzung.harness` sorts after `harnesses`, but a map hands out `sitzung.harness` first when its name sorts first: both orders
    let kandidat = einfach(json!({
        "sitzung.harness": "pi", "harnesses": {"intern": ["pi"], "oeffentlich": ["pi"]}
    }));
    assert!(fragen(&aktiv, &kandidat, &[person(U)]).is_ok());
    let kandidat = einfach(json!({
        "sitzung.harness": "claude", "harnesses": {"intern": ["pi"], "oeffentlich": ["pi"]}
    }));
    let fehler = fragen(&aktiv, &kandidat, &[person(U)]).expect_err("outside");
    assert_eq!(grund(&fehler), "ebenen.ausser_grenze");
}

#[test]
fn only_an_admin_of_the_active_state_may_ask() {
    let aktiv = einfach(json!({}));
    let mut kandidat = einfach(json!({}));
    kandidat.admins.push(U.to_owned());
    let k = [person(U)];
    for wer in [U, V, "kein pseudonym"] {
        assert_eq!(
            vorschau(&aktiv, &kandidat, wer, &Bereich::Firma, &k),
            Err(Vorschaufehler::NichtBefugt)
        );
    }
    // the stage comes first: an invalid candidate and an empty list tell a non-admin nothing
    let kaputt = einfach(json!({"gibt.es.nicht": 1}));
    assert_eq!(
        vorschau(&aktiv, &kaputt, U, &Bereich::Firma, &k),
        Err(Vorschaufehler::NichtBefugt)
    );
    assert_eq!(
        vorschau(&aktiv, &kaputt, U, &Bereich::Firma, &[]),
        Err(Vorschaufehler::NichtBefugt)
    );
    // an admin of the candidate only is no admin
    let mut nur_kandidat = einfach(json!({}));
    nur_kandidat.admins = vec![U.to_owned()];
    assert_eq!(
        vorschau(&aktiv, &nur_kandidat, U, &Bereich::Firma, &k),
        Err(Vorschaufehler::NichtBefugt)
    );
    assert!(vorschau(&aktiv, &nur_kandidat, A, &Bereich::Firma, &k).is_ok());
}

#[test]
fn contexts_are_checked_by_count_and_form() {
    let aktiv = einfach(json!({}));
    assert_eq!(fragen(&aktiv, &aktiv, &[]), Err(Vorschaufehler::Anzahl));
    let viele = vec![person(U); KONTEXTE_MAX + 1];
    assert_eq!(fragen(&aktiv, &aktiv, &viele), Err(Vorschaufehler::Anzahl));
    assert!(fragen(&aktiv, &aktiv, &viele[..KONTEXTE_MAX]).is_ok());
    let ungueltig = [
        Pruefkontext::default(),
        Pruefkontext {
            person: Some(U.to_owned()),
            team: Some("g-eins".to_owned()),
            ..Pruefkontext::default()
        },
        person("kein-pseudonym"),
        team("g-gibt-es-nicht"),
        team("G Gross"),
        kunde("Kunde"),
        Pruefkontext {
            projekt: Some(String::new()),
            ..Pruefkontext::default()
        },
    ];
    for k in ungueltig {
        assert_eq!(
            fragen(&aktiv, &aktiv, &[person(U), k.clone()]),
            Err(Vorschaufehler::KontextUngueltig(1)),
            "{k:?}"
        );
    }
    // a team that only the candidate has, or only the active state, is a context of the preview
    let mut kandidat = einfach(json!({}));
    kandidat.gruppen.push(("g-neu".to_owned(), vec![]));
    assert!(fragen(&aktiv, &kandidat, &[team("g-neu")]).is_ok());
    assert!(fragen(&kandidat, &aktiv, &[team("g-neu")]).is_ok());
}

#[test]
fn contexts_from_json() {
    let ok = kontexte_lesen(&json!([{"person": U}, {"team": "g-eins", "kunde": "k-eins"}]))
        .expect("list");
    assert_eq!(ok[1].team.as_deref(), Some("g-eins"));
    assert_eq!(
        ok[1].als_wert(),
        json!({"team": "g-eins", "kunde": "k-eins"})
    );
    for schlecht in [
        json!([{"person": U, "extra": 1}]),
        json!([{"person": 7}]),
        json!([{}]),
        json!(["text"]),
        json!([{"person": U, "team": "g-eins"}]),
    ] {
        assert_eq!(
            kontexte_lesen(&schlecht),
            Err(Vorschaufehler::KontextUngueltig(0)),
            "{schlecht}"
        );
    }
    for anzahl in [json!([]), json!({}), json!(null)] {
        assert_eq!(kontexte_lesen(&anzahl), Err(Vorschaufehler::Anzahl));
    }
    let viele: Vec<Value> = (0..=KONTEXTE_MAX).map(|_| json!({"person": U})).collect();
    assert_eq!(
        kontexte_lesen(&Value::Array(viele)),
        Err(Vorschaufehler::Anzahl)
    );
}

#[test]
fn an_admin_of_teams_sees_only_contexts_of_his_area() {
    let aktiv = einfach(json!({}));
    let kandidat = einfach(json!({"terminal.schriftgroesse": 12}));
    let alle = [
        person(U),
        person(V),
        team("g-eins"),
        team("g-zwei"),
        kunde("k-eins"),
        person(A),
    ];
    let bereich = Bereich::Teams(vec!["g-eins".to_owned()]);
    let v = vorschau(&aktiv, &kandidat, A, &bereich, &alle).expect("report");
    let gezeigt: Vec<_> = v.kontexte.iter().map(|k| k.kontext.clone()).collect();
    assert_eq!(gezeigt, [person(U), team("g-eins")]);
    assert_eq!(v.nicht_einsehbar, 4);
    let v = fragen(&aktiv, &kandidat, &alle).expect("report");
    assert_eq!((v.kontexte.len(), v.nicht_einsehbar), (6, 0));
    // the candidate cannot widen the area: a person moved into the team is not yet in it
    let mut kandidat = kandidat;
    kandidat.gruppen[0].1.push(V.to_owned());
    let v = vorschau(&aktiv, &kandidat, A, &bereich, &[person(V)]).expect("report");
    assert_eq!((v.kontexte.len(), v.nicht_einsehbar), (0, 1));
    // an area without a team shows nothing
    let leer = Bereich::Teams(vec![]);
    let v = vorschau(&aktiv, &kandidat, A, &leer, &alle).expect("report");
    assert_eq!((v.kontexte.len(), v.nicht_einsehbar), (0, 6));
}

#[test]
fn the_list_of_readers_names_other_persons_and_stays_out_of_a_team_report() {
    let aktiv = einfach(json!({}));
    let kandidat =
        einfach(json!({"leseklassen": [{"ebene": "nutzer", "wer": U, "klasse": "intern"}]}));
    let v = fragen(&aktiv, &kandidat, &[person(U)]).expect("report");
    assert_eq!(v.kontexte[0].aenderungen[0].schluessel, "leseklassen");
    let bereich = Bereich::Teams(vec!["g-eins".to_owned()]);
    let v = vorschau(&aktiv, &kandidat, A, &bereich, &[person(U)]).expect("report");
    assert_eq!(v.kontexte[0].aenderungen, Vec::<Aenderung>::new());
}

#[test]
fn nothing_is_activated_and_the_sum_follows_the_state() {
    let aktiv = einfach(json!({"gate.sperrliste": [X]}));
    let kandidat = einfach(json!({}));
    let (vor_a, vor_k) = (aktiv.clone(), kandidat.clone());
    let v = fragen(&aktiv, &kandidat, &[person(U)]).expect("report");
    assert_eq!((&aktiv, &kandidat), (&vor_a, &vor_k));
    assert_eq!(v.aktiv, pruefsumme(&aktiv));
    assert_ne!(v.aktiv, v.kandidat);
    assert_eq!(v.aktiv.len(), 64);
    // the same state, built again, has the same sum; any change of a value or of a member has another
    assert_eq!(pruefsumme(&aktiv), pruefsumme(&vor_a));
    let mut anders = aktiv.clone();
    anders.gruppen[1].1.push(U.to_owned());
    assert_ne!(pruefsumme(&anders), pruefsumme(&aktiv));
    let mut anders = aktiv.clone();
    anders
        .werte
        .firma
        .insert("terminal.schriftgroesse".to_owned(), json!(14));
    assert_ne!(pruefsumme(&anders), pruefsumme(&aktiv));
    let mut anders = aktiv.clone();
    anders.admins.push(U.to_owned());
    assert_ne!(pruefsumme(&anders), pruefsumme(&aktiv));
    let mut anders = aktiv.clone();
    anders.klassen.push("kundendaten".to_owned());
    assert_ne!(pruefsumme(&anders), pruefsumme(&aktiv));
    let mut anders = aktiv.clone();
    anders
        .gruppennamen
        .push(("g-eins".to_owned(), "Team Eins".to_owned()));
    assert_ne!(pruefsumme(&anders), pruefsumme(&aktiv));
    let mut anders = aktiv.clone();
    anders
        .werte
        .nutzer
        .insert(U.to_owned(), serde_json::Map::new());
    assert_ne!(pruefsumme(&anders), pruefsumme(&aktiv));
}

#[test]
fn applying_needs_a_new_preview_when_the_active_state_changed() {
    let aktiv = einfach(json!({"gate.sperrliste": [X]}));
    let kandidat = einfach(json!({}));
    let v = fragen(&aktiv, &kandidat, &[person(U)]).expect("report");
    assert_eq!(anwenden_pruefen(&v, &aktiv, &kandidat), Ok(()));
    let inzwischen = einfach(json!({"gate.sperrliste": [X, "dd"]}));
    assert_eq!(
        anwenden_pruefen(&v, &inzwischen, &kandidat),
        Err(Vorschaufehler::Veraltet)
    );
    let anderer = einfach(json!({"terminal.schriftgroesse": 12}));
    assert_eq!(
        anwenden_pruefen(&v, &aktiv, &anderer),
        Err(Vorschaufehler::KandidatAnders)
    );
    // both changed: the active state is named first
    assert_eq!(
        anwenden_pruefen(&v, &inzwischen, &anderer),
        Err(Vorschaufehler::Veraltet)
    );
}

#[test]
fn the_report_and_the_errors_as_json() {
    let aktiv = einfach(json!({"gate.sperrliste": [X]}));
    let kandidat = einfach(json!({}));
    let v = fragen(&aktiv, &kandidat, &[person(U)]).expect("report");
    let w = v.als_wert();
    assert_eq!(w["nicht_einsehbar"], 0);
    assert_eq!(w["kontexte"][0]["kontext"], json!({"person": U}));
    assert_eq!(
        w["kontexte"][0]["aenderungen"][0],
        json!({"schluessel": "gate.sperrliste", "vorher": {"wert": [X], "herkunft": "firma"},
               "nachher": {"wert": [], "herkunft": "firma"}, "wirkung": "lockerer", "regel": "vereinigung"})
    );
    for (f, code) in [
        (Vorschaufehler::NichtBefugt, "vorschau.nicht_befugt"),
        (Vorschaufehler::Anzahl, "vorschau.anzahl"),
        (
            Vorschaufehler::KontextUngueltig(3),
            "vorschau.kontext_ungueltig",
        ),
        (Vorschaufehler::Veraltet, "vorschau.veraltet"),
        (Vorschaufehler::KandidatAnders, "vorschau.kandidat_anders"),
    ] {
        assert_eq!(f.code(), code);
        assert_eq!(f.als_wert()["code"], code);
    }
    assert_eq!(Vorschaufehler::KontextUngueltig(3).als_wert()["index"], 3);
    assert_eq!(
        Vorschaufehler::KandidatUngueltig {
            ebene: "firma".to_owned(),
            schluessel: "x".to_owned(),
            code: "ebenen.lockerung"
        }
        .als_wert(),
        json!({"code": "vorschau.kandidat_ungueltig", "ebene": "firma", "schluessel": "x", "grund": "ebenen.lockerung"})
    );
}

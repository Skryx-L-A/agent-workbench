//! Rule tests on the typed gate: the limits and the corners the cases of the contract do not hit one by one. Every test
//! compares the whole answer, so an empty or an inverted result fails. All data are invented.
#![allow(
    clippy::unnecessary_wraps,
    reason = "test helpers favour short, explicit code"
)]

use datentor::{Art, Kunde, Route, Vorgabe};
use schreibtor::form::{grund_form, ist_hex64, ziel_form};
use schreibtor::json::{MAX_BYTES, antwort_json, lauf};
use schreibtor::{
    Ablehnung, Anfrage, Antwort, Bestand, Erbe, Ergebnis, Felder, Freigabe, Herkunft, Kontext,
    Lage, Regel, Roh, Schreiben, Vorbelegung, Werkzeug, Ziel, entscheide,
};
use serde_json::{Value, json};

const P1: &str = "ps_11111111111111111111111111111111";
const P2: &str = "ps_22222222222222222222222222222222";

fn vorgabe() -> Vorgabe {
    let route = |k: &str, art: Art, klasse: &str| Route {
        schluessel: k.to_owned(),
        art,
        klasse: Some(klasse.to_owned()),
    };
    let kunde = |k: &str| Kunde {
        schluessel: k.to_owned(),
        erlaubt: vec!["lokal".to_owned()],
        verboten: Vec::new(),
    };
    Vorgabe::neu(
        ["oeffentlich", "intern", "kundendaten"]
            .map(str::to_owned)
            .to_vec(),
        None,
        vec![
            route("cloud", Art::Cloud, "intern"),
            route("lokal", Art::Lokal, "kundendaten"),
        ],
        vec![kunde("k-nord"), kunde("k-sued")],
        Vec::new(),
    )
    .expect("the settings are valid")
}

fn hash() -> String {
    "a".repeat(64)
}

fn t(s: &str) -> Option<Roh> {
    Some(Roh::Text(s.to_owned()))
}

fn anlegen(ziel: &str) -> Felder {
    Felder {
        art: t("anlegen"),
        ziel: t(ziel),
        inhalt: t("Text"),
        ..Felder::default()
    }
}

fn aendern(ziel: &str) -> Felder {
    Felder {
        art: t("aendern"),
        ziel: t(ziel),
        inhalt: t("Text neu"),
        vorher_sha256: t(&hash()),
        ..Felder::default()
    }
}

fn umklassieren(klasse: &str, grund: Option<&str>) -> Felder {
    Felder {
        art: t("umklassieren"),
        ziel: t("betrieb/notiz.md"),
        vorher_sha256: t(&hash()),
        klasse: t(klasse),
        kunde: Some(Roh::Null),
        grund: grund.and_then(t),
        ..Felder::default()
    }
}

fn modell() -> Kontext {
    Kontext {
        herkunft: Herkunft::Modell,
        sitzung: Some("s-1".to_owned()),
        route: Some("cloud".to_owned()),
        freigabe: None,
        person: None,
        entscheidend: None,
    }
}

fn mensch() -> Kontext {
    Kontext {
        herkunft: Herkunft::Mensch,
        sitzung: None,
        route: None,
        freigabe: None,
        person: None,
        entscheidend: None,
    }
}

fn lage() -> Lage {
    Lage {
        ziel: Ziel::Neu,
        ort: Some("intern".to_owned()),
        kennzeichen: Vec::new(),
        erkannt: schreibtor::Erkannt::default(),
        erbe: Erbe::Wert {
            klasse: None,
            kunden: Vec::new(),
        },
    }
}

fn bestand(klasse: Roh, kunde: Roh) -> Ziel {
    Ziel::Vorhanden(Bestand {
        sha256: hash(),
        klasse,
        kunde,
    })
}

fn klasse_roh(k: &str) -> Roh {
    Roh::Text(k.to_owned())
}

fn lauf_mit(s: &Schreiben, k: &Kontext, f: Felder, l: &Lage) -> Antwort {
    entscheide(&vorgabe(), s, k, &Anfrage::Felder(f), l)
}

fn lauf_ohne(k: &Kontext, f: Felder, l: &Lage) -> Antwort {
    lauf_mit(&Schreiben::default(), k, f, l)
}

fn antwort(
    ergebnis: Ergebnis,
    klasse: &str,
    kunde: Option<&str>,
    alt: Option<&str>,
    werkzeug: Option<Werkzeug>,
) -> Antwort {
    Antwort {
        ergebnis,
        grund: None,
        klasse: Some(klasse.to_owned()),
        kunde: kunde.map(str::to_owned),
        klasse_alt: alt.map(str::to_owned),
        werkzeug,
    }
}

fn schreiben_als(klasse: &str, kunde: Option<&str>, alt: Option<&str>) -> Antwort {
    antwort(Ergebnis::Schreiben, klasse, kunde, alt, None)
}

fn nein(grund: Ablehnung) -> Antwort {
    Antwort::abgelehnt(grund)
}

fn regel(ordner: &str, kennzeichen: Option<&str>, klasse: &str) -> Regel {
    Regel {
        schluessel: "r".to_owned(),
        ordner: ordner.to_owned(),
        kennzeichen: kennzeichen.map(str::to_owned),
        klasse: klasse.to_owned(),
    }
}

fn mit_regel(r: Regel) -> Schreiben {
    Schreiben {
        vorbelegung_mensch: Vorbelegung::Auto,
        regeln: vec![r],
    }
}

// ---------------------------------------------------------------- form

#[test]
fn eine_fremde_anfrage_ist_ungueltig() {
    let a = entscheide(
        &vorgabe(),
        &Schreiben::default(),
        &mensch(),
        &Anfrage::Fremd,
        &lage(),
    );
    assert_eq!(a, nein(Ablehnung::AnfrageUngueltig));
    let ohne_art = Felder {
        ziel: t("a.md"),
        inhalt: t("x"),
        ..Felder::default()
    };
    assert_eq!(
        lauf_ohne(&mensch(), ohne_art, &lage()),
        nein(Ablehnung::AnfrageUngueltig)
    );
}

#[test]
fn der_grund_hat_acht_bis_500_zeichen_ohne_steuerzeichen_und_rand_leerzeichen() {
    assert!(grund_form(&"x".repeat(8)));
    assert!(!grund_form(&"x".repeat(7)));
    assert!(grund_form(&"x".repeat(500)));
    assert!(!grund_form(&"x".repeat(501)));
    assert!(
        grund_form(&"\u{e4}".repeat(500)),
        "500 characters, 1000 bytes"
    );
    assert!(!grund_form(&"\u{e4}".repeat(501)));
    assert!(grund_form("ein Grund mit Leerzeichen"));
    assert!(!grund_form(" ein Grund mit Leerzeichen"));
    assert!(!grund_form("ein Grund mit Leerzeichen "));
    assert!(!grund_form("ein Grund\nmit Umbruch"));
    assert!(!grund_form("ein Grund\u{7f}mit Steuerzeichen"));
    assert!(grund_form("ein Grund\u{80}mit Zeichen"));
}

#[test]
fn das_ziel_hat_die_form_eines_notizpfads() {
    let lang = |n: usize| format!("{}.md", "a".repeat(n - 3));
    assert!(ziel_form(&lang(512)));
    assert!(!ziel_form(&lang(513)));
    assert!(ziel_form("betrieb/notiz.md"));
    assert!(ziel_form("\u{e4}/\u{f6}.md"));
    for falsch in [
        ".md",
        "a.MD",
        "a.txt",
        "/a.md",
        "a//b.md",
        "a/../b.md",
        "a/./b.md",
        "a/.b.md",
        "a\\b.md",
        "a\nb.md",
        "a/b.md/",
        "",
    ] {
        assert!(!ziel_form(falsch), "{falsch:?}");
    }
}

#[test]
fn der_hash_hat_64_kleine_hexziffern() {
    assert!(ist_hex64(&"0123456789abcdef".repeat(4)));
    assert!(!ist_hex64(&"A".repeat(64)));
    assert!(!ist_hex64(&"a".repeat(63)));
    assert!(!ist_hex64(&"a".repeat(65)));
    assert!(!ist_hex64(&"g".repeat(64)));
}

#[test]
fn der_inhalt_ist_hoechstens_ein_mebibyte() {
    let mut f = anlegen("a.md");
    f.inhalt = t(&"a".repeat(1_048_576));
    assert_eq!(
        lauf_ohne(&mensch(), f, &lage()),
        schreiben_als("intern", None, None)
    );
    let mut f = anlegen("a.md");
    f.inhalt = t(&"a".repeat(1_048_577));
    assert_eq!(
        lauf_ohne(&mensch(), f, &lage()),
        nein(Ablehnung::AnfrageUngueltig)
    );
}

// ---------------------------------------------------------------- class and customer

#[test]
fn eine_regel_trifft_nur_ganze_segmente() {
    let s = mit_regel(regel("kunden/o", None, "kundendaten"));
    let mut l = lage();
    l.ort = Some("oeffentlich".to_owned());
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("kunden/o/x.md"), &l),
        schreiben_als("kundendaten", None, None)
    );
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("kunden/ox/x.md"), &l),
        schreiben_als("oeffentlich", None, None)
    );
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("kunden/o.md"), &l),
        schreiben_als("oeffentlich", None, None)
    );
}

#[test]
fn eine_regel_mit_kennzeichen_gilt_nur_mit_diesem_kennzeichen() {
    let s = mit_regel(regel("kunden/o", Some("k-markt"), "kundendaten"));
    let mut l = lage();
    l.ort = Some("oeffentlich".to_owned());
    l.kennzeichen = vec!["k-markt".to_owned()];
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("kunden/o/x.md"), &l),
        schreiben_als("kundendaten", None, None)
    );
    l.kennzeichen = vec!["k-anders".to_owned()];
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("kunden/o/x.md"), &l),
        schreiben_als("oeffentlich", None, None)
    );
    l.kennzeichen = Vec::new();
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("kunden/o/x.md"), &l),
        schreiben_als("oeffentlich", None, None)
    );
}

#[test]
fn ohne_ort_gilt_die_vorgabestufe_und_eine_regel_hebt_nur() {
    let mut l = lage();
    l.ort = None;
    assert_eq!(
        lauf_ohne(&mensch(), anlegen("a.md"), &l),
        schreiben_als("kundendaten", None, None),
        "no place and no default class: the highest class"
    );
    let s = mit_regel(regel("a", None, "oeffentlich"));
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("a/x.md"), &lage()),
        schreiben_als("intern", None, None),
        "a rule never lowers"
    );
}

#[test]
fn eine_unbekannte_klasse_zaehlt_als_die_hoechste() {
    let mut l = lage();
    l.ort = Some("geheim".to_owned());
    assert_eq!(
        lauf_ohne(&mensch(), anlegen("a.md"), &l),
        schreiben_als("kundendaten", None, None)
    );
    let s = mit_regel(regel("a", None, "geheim"));
    let mut l = lage();
    l.ort = Some("oeffentlich".to_owned());
    assert_eq!(
        lauf_mit(&s, &mensch(), anlegen("a/x.md"), &l),
        schreiben_als("kundendaten", None, None)
    );
}

#[test]
fn ein_modell_ohne_erbe_wird_wie_ein_unklares_erbe_abgelehnt() {
    let mut l = lage();
    l.erbe = Erbe::Keins;
    assert_eq!(
        lauf_ohne(&modell(), anlegen("a.md"), &l),
        nein(Ablehnung::ErbeUnklar)
    );
    l.erbe = Erbe::Unklar;
    assert_eq!(
        lauf_ohne(&modell(), anlegen("a.md"), &l),
        nein(Ablehnung::ErbeUnklar)
    );
    l.erbe = Erbe::Keins;
    assert_eq!(
        lauf_ohne(&mensch(), anlegen("a.md"), &l),
        schreiben_als("intern", None, None)
    );
}

#[test]
fn das_erbe_hebt_ein_modell_und_ein_mensch_erbt_nicht() {
    let mut l = lage();
    l.erbe = Erbe::Wert {
        klasse: Some("kundendaten".to_owned()),
        kunden: vec!["k-nord".to_owned()],
    };
    assert_eq!(
        lauf_ohne(&modell(), anlegen("a.md"), &l),
        antwort(
            Ergebnis::FreigabeNoetig,
            "kundendaten",
            Some("k-nord"),
            None,
            Some(Werkzeug::Schreiben)
        )
    );
    assert_eq!(
        lauf_ohne(&mensch(), anlegen("a.md"), &l),
        schreiben_als("intern", None, None)
    );
}

#[test]
fn ein_bestand_mit_fremdem_klassenwert_hat_keine_klasse() {
    let mut l = lage();
    l.ziel = bestand(Roh::Andere, Roh::Null);
    assert_eq!(
        lauf_ohne(&mensch(), aendern("a.md"), &l),
        nein(Ablehnung::BestandOhneKlasse)
    );
    let mut f = aendern("a.md");
    f.klasse = t("intern");
    assert_eq!(
        lauf_ohne(&mensch(), f, &l),
        schreiben_als("intern", None, None),
        "an explicit class repairs it, and that is no lowering"
    );
}

#[test]
fn ein_bestand_ohne_klasse_hat_die_vorgabestufe_und_ein_fremder_kunde_ist_ein_kunde() {
    let mut l = lage();
    l.ziel = bestand(Roh::Null, Roh::Null);
    assert_eq!(
        lauf_ohne(&mensch(), aendern("a.md"), &l),
        schreiben_als("kundendaten", None, Some("kundendaten"))
    );
    // the automatic class with a customer stays the highest; `klasse_alt` is the own class of the existing note, the customer
    // does not raise it (addendum of 18.12.2026; before: `kundendaten`)
    l.ziel = bestand(klasse_roh("intern"), Roh::Andere);
    assert_eq!(
        lauf_ohne(&mensch(), aendern("a.md"), &l),
        schreiben_als("kundendaten", Some(""), Some("intern"))
    );
}

#[test]
fn zwei_kunden_sind_gemischt_und_ein_kunde_hebt_auf_die_hoechste_klasse() {
    let mut l = lage();
    l.erkannt.kunden = vec!["k-nord".to_owned(), "k-sued".to_owned()];
    assert_eq!(
        lauf_ohne(&mensch(), anlegen("a.md"), &l),
        nein(Ablehnung::KundenGemischt)
    );
    l.erkannt.kunden = vec!["k-nord".to_owned(), "k-nord".to_owned()];
    assert_eq!(
        lauf_ohne(&mensch(), anlegen("a.md"), &l),
        schreiben_als("kundendaten", Some("k-nord"), None)
    );
    l.erkannt.kunden = Vec::new();
    l.ziel = bestand(klasse_roh("oeffentlich"), Roh::Text("k-sued".to_owned()));
    l.erkannt.kunden = vec!["k-nord".to_owned()];
    assert_eq!(
        lauf_ohne(&mensch(), aendern("a.md"), &l),
        nein(Ablehnung::KundenGemischt)
    );
}

// ---------------------------------------------------------------- lowering

#[test]
fn ein_modell_senkt_nur_mit_grund_und_dann_als_senken() {
    let mut l = lage();
    l.ziel = bestand(klasse_roh("intern"), Roh::Null);
    assert_eq!(
        lauf_ohne(&modell(), umklassieren("oeffentlich", None), &l),
        nein(Ablehnung::GrundFehlt)
    );
    assert_eq!(
        lauf_ohne(
            &modell(),
            umklassieren("oeffentlich", Some("Alte Preisliste")),
            &l
        ),
        antwort(
            Ergebnis::FreigabeNoetig,
            "oeffentlich",
            None,
            Some("intern"),
            Some(Werkzeug::Senken)
        )
    );
    assert_eq!(
        lauf_ohne(&modell(), umklassieren("kundendaten", None), &l),
        antwort(
            Ergebnis::FreigabeNoetig,
            "kundendaten",
            None,
            Some("intern"),
            Some(Werkzeug::Schreiben)
        ),
        "raising needs no reason and is the tool for every write"
    );
    assert_eq!(
        lauf_ohne(&modell(), umklassieren("intern", None), &l),
        antwort(
            Ergebnis::FreigabeNoetig,
            "intern",
            None,
            Some("intern"),
            Some(Werkzeug::Schreiben)
        ),
        "the same class is no lowering"
    );
}

#[test]
fn ein_mensch_mit_gewaehlter_klasse_senkt_mit_grund_ueber_die_stelle() {
    let mut l = lage();
    l.ziel = bestand(klasse_roh("kundendaten"), Roh::Null);
    let mut f = aendern("betrieb/notiz.md");
    f.klasse = t("oeffentlich");
    assert_eq!(
        lauf_ohne(&mensch(), f.clone(), &l),
        nein(Ablehnung::GrundFehlt)
    );
    f.grund = t("Preisliste ist veroeffentlicht");
    assert_eq!(
        lauf_ohne(&mensch(), f, &l),
        antwort(
            Ergebnis::FreigabeNoetig,
            "oeffentlich",
            None,
            Some("kundendaten"),
            Some(Werkzeug::Senken)
        )
    );
}

// ---------------------------------------------------------------- second call

fn mit_freigabe(
    mut k: Kontext,
    klasse: &str,
    kunde: Option<&str>,
    werkzeug: Werkzeug,
    zweite_person: bool,
) -> Kontext {
    k.freigabe = Some(Freigabe {
        klasse: klasse.to_owned(),
        kunde: kunde.map(str::to_owned),
        werkzeug,
        zweite_person,
    });
    k
}

fn personen(mut k: Kontext, person: Option<&str>, entscheidend: Option<&str>) -> Kontext {
    k.person = person.map(str::to_owned);
    k.entscheidend = entscheidend.map(str::to_owned);
    k
}

#[test]
fn der_zweite_aufruf_prueft_ergebnis_und_werkzeug() {
    let l = lage();
    let fg = |klasse, kunde| mit_freigabe(modell(), klasse, kunde, Werkzeug::Schreiben, false);
    assert_eq!(
        lauf_ohne(&fg("intern", None), anlegen("a.md"), &l),
        schreiben_als("intern", None, None)
    );
    assert_eq!(
        lauf_ohne(&fg("oeffentlich", None), anlegen("a.md"), &l),
        nein(Ablehnung::ErgebnisAbweichend)
    );
    assert_eq!(
        lauf_ohne(&fg("intern", Some("k-nord")), anlegen("a.md"), &l),
        nein(Ablehnung::ErgebnisAbweichend)
    );
    let falsches_werkzeug = mit_freigabe(modell(), "intern", None, Werkzeug::Senken, false);
    assert_eq!(
        lauf_ohne(&falsches_werkzeug, anlegen("a.md"), &l),
        nein(Ablehnung::WerkzeugAbweichend)
    );
}

#[test]
fn die_zweite_person_muss_da_und_eine_andere_sein() {
    let l = lage();
    let k = |person, entscheidend| {
        personen(
            mit_freigabe(modell(), "intern", None, Werkzeug::Schreiben, true),
            person,
            entscheidend,
        )
    };
    assert_eq!(
        lauf_ohne(&k(None, Some(P2)), anlegen("a.md"), &l),
        nein(Ablehnung::ZweitePersonFehlt)
    );
    assert_eq!(
        lauf_ohne(&k(Some(P1), None), anlegen("a.md"), &l),
        nein(Ablehnung::ZweitePersonFehlt)
    );
    assert_eq!(
        lauf_ohne(&k(Some(P1), Some(P1)), anlegen("a.md"), &l),
        nein(Ablehnung::SelbePerson)
    );
    assert_eq!(
        lauf_ohne(&k(Some(P1), Some(P2)), anlegen("a.md"), &l),
        schreiben_als("intern", None, None)
    );
}

#[test]
fn ein_mensch_handelt_selbst_wenn_keine_zweite_person_gilt() {
    let l = lage();
    let k = |person, entscheidend| {
        personen(
            mit_freigabe(mensch(), "intern", None, Werkzeug::Schreiben, false),
            person,
            entscheidend,
        )
    };
    assert_eq!(
        lauf_ohne(&k(Some(P1), Some(P1)), anlegen("a.md"), &l),
        schreiben_als("intern", None, None)
    );
    assert_eq!(
        lauf_ohne(&k(Some(P1), Some(P2)), anlegen("a.md"), &l),
        nein(Ablehnung::PersonAbweichend)
    );
    assert_eq!(
        lauf_ohne(&k(None, Some(P2)), anlegen("a.md"), &l),
        nein(Ablehnung::PersonAbweichend)
    );
}

#[test]
fn ein_modell_das_senkt_braucht_einen_entscheidenden() {
    let mut l = lage();
    l.ziel = bestand(klasse_roh("intern"), Roh::Null);
    let f = || umklassieren("oeffentlich", Some("Alte Preisliste"));
    let k = |entscheidend| {
        personen(
            mit_freigabe(modell(), "oeffentlich", None, Werkzeug::Senken, false),
            Some(P1),
            entscheidend,
        )
    };
    assert_eq!(
        lauf_ohne(&k(None), f(), &l),
        nein(Ablehnung::EntscheidendFehlt)
    );
    assert_eq!(
        lauf_ohne(&k(Some(P2)), f(), &l),
        schreiben_als("oeffentlich", None, Some("intern"))
    );
}

#[test]
fn ein_modell_ohne_entscheidenden_darf_nach_ohne_freigabe_schreiben() {
    let k = mit_freigabe(modell(), "intern", None, Werkzeug::Schreiben, false);
    assert_eq!(
        lauf_ohne(&k, anlegen("a.md"), &lage()),
        schreiben_als("intern", None, None)
    );
}

// ---------------------------------------------------------------- codes and words

#[test]
fn die_codes_sind_die_des_vertrags() {
    let soll = [
        (Ablehnung::AnfrageUngueltig, "anfrage-ungueltig"),
        (Ablehnung::ZielFehlt, "ziel-fehlt"),
        (Ablehnung::ZielUngueltig, "ziel-ungueltig"),
        (Ablehnung::RouteFehlt, "route-fehlt"),
        (Ablehnung::RouteOhneKlasse, "route-ohne-klasse"),
        (Ablehnung::KlasseNurMensch, "klasse-nur-mensch"),
        (Ablehnung::KlasseWahlFehlt, "klasse-wahl-fehlt"),
        (Ablehnung::KlasseUnbekannt, "klasse-unbekannt"),
        (Ablehnung::KundeUnbekannt, "kunde-unbekannt"),
        (Ablehnung::ZielGesperrt, "ziel-gesperrt"),
        (Ablehnung::ZielVorhanden, "ziel-vorhanden"),
        (Ablehnung::ZielNichtVorhanden, "ziel-nicht-vorhanden"),
        (Ablehnung::StandAbweichend, "stand-abweichend"),
        (Ablehnung::BestandOhneKlasse, "bestand-ohne-klasse"),
        (Ablehnung::GrundFehlt, "grund-fehlt"),
        (Ablehnung::ErbeUnklar, "erbe-unklar"),
        (Ablehnung::KundenGemischt, "kunden-gemischt"),
        (Ablehnung::ErgebnisAbweichend, "ergebnis-abweichend"),
        (Ablehnung::WerkzeugAbweichend, "werkzeug-abweichend"),
        (Ablehnung::ZweitePersonFehlt, "zweite-person-fehlt"),
        (Ablehnung::SelbePerson, "selbe-person"),
        (Ablehnung::PersonAbweichend, "person-abweichend"),
        (Ablehnung::EntscheidendFehlt, "entscheidend-fehlt"),
    ];
    assert_eq!(soll.len(), 23);
    for (grund, code) in soll {
        assert_eq!(grund.code(), code);
    }
    assert_eq!(Ergebnis::Schreiben.name(), "schreiben");
    assert_eq!(Ergebnis::FreigabeNoetig.name(), "freigabe-noetig");
    assert_eq!(Ergebnis::Abgelehnt.name(), "abgelehnt");
    assert_eq!(Werkzeug::Schreiben.name(), "brain_schreiben");
    assert_eq!(Werkzeug::Senken.name(), "brain_senken");
}

#[test]
fn die_antwort_hat_sechs_felder() {
    let a = antwort(
        Ergebnis::FreigabeNoetig,
        "intern",
        Some("k-nord"),
        Some("oeffentlich"),
        Some(Werkzeug::Senken),
    );
    assert_eq!(
        antwort_json(&a),
        json!({"ergebnis": "freigabe-noetig", "grund": null, "klasse": "intern", "kunde": "k-nord",
               "klasse_alt": "oeffentlich", "werkzeug": "brain_senken"})
    );
    assert_eq!(
        antwort_json(&nein(Ablehnung::ZielGesperrt)),
        json!({"ergebnis": "abgelehnt", "grund": "ziel-gesperrt", "klasse": null, "kunde": null,
               "klasse_alt": null, "werkzeug": null})
    );
}

// ---------------------------------------------------------------- JSON side

fn vorgabe_json() -> Value {
    json!({
        "klassen": ["oeffentlich", "intern", "kundendaten"],
        "routen": [{"schluessel": "cloud", "art": "cloud", "klasse": "intern"}],
        "kunden": []
    })
}

fn fall_bytes(anfragen: &Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"vorgabe": vorgabe_json(), "anfragen": anfragen}))
        .expect("the case serializes")
}

fn eintrag_mensch(anfrage: &Value) -> Value {
    json!({
        "kontext": {"herkunft": "mensch", "sitzung": null, "route": null, "freigabe": null,
                    "person": null, "entscheidend": null},
        "anfrage": anfrage,
        "lage": {"ziel": {"vorhanden": false}, "ort": "intern", "kennzeichen": [],
                 "erkannt": {"klasse": null, "kunden": []}, "erbe": null}
    })
}

#[test]
fn ein_doppelter_schluessel_macht_den_fall_ungueltig() {
    let roh = br#"{"vorgabe":{"klassen":["a"],"routen":[],"kunden":[]},"anfragen":[],"beschreibung":{"x":1,"x":2}}"#;
    assert!(lauf(roh).is_err());
    let ohne = br#"{"vorgabe":{"klassen":["a"],"routen":[],"kunden":[]},"anfragen":[],"beschreibung":{"x":1,"y":2}}"#;
    assert_eq!(lauf(ohne), Ok(json!({"antworten": []})));
}

#[test]
fn die_eingabe_ist_hoechstens_vier_mebibyte() {
    let mut roh = fall_bytes(&json!([]));
    roh.resize(MAX_BYTES, b' ');
    assert_eq!(lauf(&roh), Ok(json!({"antworten": []})));
    roh.push(b' ');
    assert!(lauf(&roh).is_err());
}

#[test]
fn eine_falsche_anfrage_ist_eine_antwort_und_kein_fehler() {
    let r = lauf(&fall_bytes(&json!([
        eintrag_mensch(&json!([])),
        eintrag_mensch(&json!({"art": "anlegen", "ziel": "a.md", "inhalt": "x", "fremd": 1})),
        eintrag_mensch(&json!({"art": "anlegen", "ziel": "a.md", "inhalt": "x"})),
    ])))
    .expect("the case is valid");
    assert_eq!(
        r,
        json!({"antworten": [
            {"ergebnis": "abgelehnt", "grund": "anfrage-ungueltig", "klasse": null, "kunde": null,
             "klasse_alt": null, "werkzeug": null},
            {"ergebnis": "abgelehnt", "grund": "anfrage-ungueltig", "klasse": null, "kunde": null,
             "klasse_alt": null, "werkzeug": null},
            {"ergebnis": "schreiben", "grund": null, "klasse": "intern", "kunde": null,
             "klasse_alt": null, "werkzeug": null},
        ]})
    );
}

#[test]
fn ein_schluessel_hat_hoechstens_64_zeichen() {
    let fall = |n: usize| {
        let klasse = "k".repeat(n);
        serde_json::to_vec(&json!({
            "vorgabe": {"klassen": [klasse], "routen": [], "kunden": []},
            "anfragen": []
        }))
        .expect("the case serializes")
    };
    assert_eq!(lauf(&fall(64)), Ok(json!({"antworten": []})));
    assert!(lauf(&fall(65)).is_err());
}

#[test]
fn ein_pseudonym_hat_32_kleine_hexziffern() {
    let mut e = eintrag_mensch(&json!({"art": "anlegen", "ziel": "a.md", "inhalt": "x"}));
    e["kontext"]["person"] = json!(P1);
    assert!(lauf(&fall_bytes(&json!([e.clone()]))).is_ok());
    for falsch in [
        format!("ps_{}", "1".repeat(31)),
        format!("ps_{}", "1".repeat(33)),
        format!("ps_{}G", "1".repeat(31)),
        format!("ps_{}A", "1".repeat(31)),
        format!("pp_{}", "1".repeat(32)),
        "1".repeat(35),
    ] {
        e["kontext"]["person"] = json!(falsch);
        assert!(lauf(&fall_bytes(&json!([e.clone()]))).is_err(), "{falsch}");
    }
}

#[test]
fn die_vorgabe_kennt_keine_pflichten_des_tors() {
    for feld in ["freigabe_modell", "senken_zweite_person"] {
        let mut v = vorgabe_json();
        let mut block = serde_json::Map::new();
        block.insert(feld.to_owned(), json!(true));
        v["schreiben"] = Value::Object(block);
        let roh = serde_json::to_vec(&json!({"vorgabe": v, "anfragen": []})).expect("serializes");
        assert!(lauf(&roh).is_err(), "{feld} in the block");
        let mut v = vorgabe_json();
        v[feld] = json!(false);
        let roh = serde_json::to_vec(&json!({"vorgabe": v, "anfragen": []})).expect("serializes");
        assert!(lauf(&roh).is_err(), "{feld} in the settings");
    }
}

#[test]
fn die_regeln_der_vorgabe_haben_die_form_des_vertrags() {
    let regel = |o: &str| {
        let mut v = vorgabe_json();
        v["schreiben"] = json!({"regeln": [{"schluessel": "r", "ordner": o, "klasse": "intern"}]});
        serde_json::to_vec(&json!({"vorgabe": v, "anfragen": []})).expect("serializes")
    };
    for gut in ["kunden/o", "a", "a b/c"] {
        assert!(lauf(&regel(gut)).is_ok(), "{gut:?}");
    }
    for schlecht in ["", "/a", "a/", "a//b", "a/../b", "..", "a\nb"] {
        assert!(lauf(&regel(schlecht)).is_err(), "{schlecht:?}");
    }
}

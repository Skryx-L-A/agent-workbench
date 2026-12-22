//! Tests of the chat: registry and checks before the first event, the loop with a scripted model path, the rule R on every
//! source, the proposals and their confirmation. All data are invented.
#![allow(
    clippy::unnecessary_wraps,
    reason = "test helpers favour short, explicit code"
)]
#![allow(
    clippy::many_single_char_names,
    reason = "test helpers favour short, explicit code"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::vorschlag::{Offen, bindung, gueltig};
use super::{Gespraech, Modellweg};
use crate::suche::testhilfe::{AttrappeRechte, GRUND, lage, sitzung};
use crate::typen::{Feldwert, Nachricht, Schreibart, Sprecher, Treffer, Verweis, Werkzeug};
use crate::{
    Chat, ChatAnfrage, ChatBilanz, ChatEnde, Einheit, Ereignis, Fehlercode, Frage, Freigabestand,
    Hinweis, Hochgeladen, Hochladen, Lage, Modellziel, Notiz, SchreibAnfrage, Schreibergebnis,
    Schreibweg, Sitzungsdaten, Sperre, Startfehler, Stufenstand, SuchAntwort, Suche, Urteil, Weise,
};

const REGISTRY: [(&str, &str); 4] = [
    ("lokal-l", "lokal-beispiel/modell-a"),
    ("cloud-o", "cloud-beispiel/modell-o"),
    ("cloud-k", "cloud-beispiel/modell-k"),
    ("lokal-n", "lokal-beispiel/modell-n"),
];

/// A scripted model path: the answers in order, every request recorded.
struct Skript {
    route: String,
    erreichbar: bool,
    antworten: Mutex<Vec<Result<Value, Fehlercode>>>,
    anfragen: Mutex<Vec<Value>>,
    aufrufe: AtomicUsize,
}

impl Skript {
    fn neu(route: &str, antworten: Vec<Result<Value, Fehlercode>>) -> Arc<Self> {
        let mut a = antworten;
        a.reverse();
        Arc::new(Self {
            route: route.to_owned(),
            erreichbar: true,
            antworten: Mutex::new(a),
            anfragen: Mutex::new(Vec::new()),
            aufrufe: AtomicUsize::new(0),
        })
    }

    fn zaehler(&self) -> usize {
        self.aufrufe.load(Ordering::SeqCst)
    }

    /// The text of the last message of the role `tool` of the last request.
    fn letztes_ergebnis(&self) -> String {
        let a = self.anfragen.lock().expect("lock");
        let m = a.last().expect("a request")["messages"]
            .as_array()
            .expect("messages")
            .iter()
            .rev()
            .find(|m| m["role"] == "tool")
            .expect("a tool message")
            .clone();
        m["content"].as_str().expect("text").to_owned()
    }
}

impl Modellweg for Arc<Skript> {
    fn route(&self) -> &str {
        &self.route
    }

    fn erreichbar(&self) -> bool {
        self.erreichbar
    }

    fn rufe(&self, anfrage: &Value) -> Result<Value, Fehlercode> {
        self.aufrufe.fetch_add(1, Ordering::SeqCst);
        self.anfragen.lock().expect("lock").push(anfrage.clone());
        self.antworten
            .lock()
            .expect("lock")
            .pop()
            .unwrap_or(Err(Fehlercode::ModellwegStumm))
    }
}

fn text_antwort(t: &str) -> Result<Value, Fehlercode> {
    Ok(json!({"choices": [{"message": {"role": "assistant", "content": t}}]}))
}

fn aufruf_antwort(aufrufe: &[(&str, Value)]) -> Result<Value, Fehlercode> {
    let rufe: Vec<Value> = aufrufe
        .iter()
        .enumerate()
        .map(|(i, (name, args))| {
            json!({"id": format!("c{i}"), "type": "function",
                   "function": {"name": name, "arguments": args.to_string()}})
        })
        .collect();
    Ok(
        json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": rufe}}]}),
    )
}

/// A search that answers a fixed answer and records what it was asked.
struct AttrappeSuche {
    antwort: Result<SuchAntwort, Fehlercode>,
    aufrufe: Mutex<Vec<(Frage, Weise)>>,
}

impl AttrappeSuche {
    fn neu(antwort: Result<SuchAntwort, Fehlercode>) -> Arc<Self> {
        Arc::new(Self {
            antwort,
            aufrufe: Mutex::new(Vec::new()),
        })
    }
}

impl Suche for AttrappeSuche {
    fn suchen(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        frage: &Frage,
        weise: &Weise,
    ) -> Result<SuchAntwort, Fehlercode> {
        self.aufrufe
            .lock()
            .expect("lock")
            .push((frage.clone(), weise.clone()));
        self.antwort.clone()
    }

    fn stufen(&self) -> Vec<Stufenstand> {
        Vec::new()
    }

    fn beenden(&self) {}
}

/// A write path that records every write and answers `Geschrieben`; the check of a proposal answers `vorpruefung`.
#[derive(Default)]
struct AttrappeSchreibweg {
    angefragt: Mutex<Vec<SchreibAnfrage>>,
    vorgeprueft: Mutex<Vec<SchreibAnfrage>>,
    vorpruefung: Mutex<Option<Fehlercode>>,
}

impl Schreibweg for AttrappeSchreibweg {
    fn schreiben(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<Schreibergebnis, Fehlercode> {
        self.angefragt.lock().expect("lock").push(anfrage.clone());
        Ok(Schreibergebnis::Geschrieben {
            raum: anfrage.raum.clone(),
            pfad: anfrage.pfad.clone(),
            klasse: anfrage.klasse.clone().unwrap_or_default(),
            kunde: anfrage.kunde.schluessel().map(str::to_owned),
            sha256: "0".repeat(64),
        })
    }

    fn vorpruefen(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<(), Fehlercode> {
        self.vorgeprueft.lock().expect("lock").push(anfrage.clone());
        self.vorpruefung.lock().expect("lock").map_or(Ok(()), Err)
    }

    fn hochladen(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        _anfrage: &Hochladen,
        _koerper: &[u8],
    ) -> Result<Hochgeladen, Fehlercode> {
        Err(Fehlercode::Intern)
    }

    fn freigabe_stand(
        &self,
        _sitzung: &Sitzungsdaten,
        _kennung: &str,
    ) -> Result<Freigabestand, Fehlercode> {
        Err(Fehlercode::Intern)
    }

    fn freigabe_einloesen(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        _kennung: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        Err(Fehlercode::Intern)
    }
}

/// Everything a test needs: the chat and the handles to its stand-ins.
struct Aufbau {
    gespraech: Gespraech,
    suche: Arc<AttrappeSuche>,
    schreibweg: Arc<AttrappeSchreibweg>,
}

fn aufbau(rechte: AttrappeRechte, suche: SuchAntwort, wege: Vec<Arc<Skript>>) -> Aufbau {
    let rechte = Arc::new(rechte);
    let suche = AttrappeSuche::neu(Ok(suche));
    let schreibweg = Arc::new(AttrappeSchreibweg::default());
    let gespraech = Gespraech {
        rechte,
        suche: suche.clone(),
        schreibweg: schreibweg.clone(),
        modellwege: wege
            .into_iter()
            .map(|w| Box::new(w) as Box<dyn Modellweg>)
            .collect(),
        vorschlaege: super::vorschlag::Ablage::default(),
    };
    Aufbau {
        gespraech,
        suche,
        schreibweg,
    }
}

fn treffer(raum: &str, pfad: &str) -> Treffer {
    Treffer {
        raum: raum.to_owned(),
        pfad: pfad.to_owned(),
        titel: format!("Titel {pfad}"),
        auszug: format!("Auszug {pfad}"),
        klasse: "intern".to_owned(),
        kunde: Some("k-eins".to_owned()),
        status: "aktiv".to_owned(),
        abgeloest_durch: Vec::new(),
    }
}

fn antwort(treffer: Vec<Treffer>, gesperrt: u32, gesperrt_kunde: u32) -> SuchAntwort {
    SuchAntwort {
        treffer,
        gesperrt,
        gesperrt_kunde,
        rueckfall: false,
        sortierung: None,
        sperren: if gesperrt == 0 {
            Vec::new()
        } else {
            vec![Sperre {
                anzahl: gesperrt,
                grund: GRUND.to_owned(),
                klasse: Some("intern".to_owned()),
                kunde: None,
            }]
        },
    }
}

fn anfrage(route: &str, kunde: Option<&str>) -> ChatAnfrage {
    ChatAnfrage {
        route: route.to_owned(),
        kunde: kunde.map(str::to_owned),
        nachrichten: vec![Nachricht {
            rolle: Sprecher::Person,
            text: "marke".to_owned(),
        }],
    }
}

fn lage_chat() -> Lage {
    lage(&REGISTRY)
}

fn fuehren_voll(
    a: &Aufbau,
    lage: &Lage,
    anfrage: &ChatAnfrage,
) -> (Result<ChatBilanz, Fehlercode>, Vec<Ereignis>) {
    let mut ev = Vec::new();
    let r = a.gespraech.fuehren(lage, &sitzung(), anfrage, &mut |e| {
        ev.push(e.clone());
        true
    });
    (r, ev)
}

/// As [`fuehren_voll`], but only how the chat ended.
fn fuehren(
    a: &Aufbau,
    lage: &Lage,
    anfrage: &ChatAnfrage,
) -> (Result<ChatEnde, Fehlercode>, Vec<Ereignis>) {
    let (r, ev) = fuehren_voll(a, lage, anfrage);
    (r.map(|b| b.ende), ev)
}

fn namen(ev: &[Ereignis]) -> Vec<&'static str> {
    ev.iter()
        .map(|e| match e {
            Ereignis::Route { .. } => "route",
            Ereignis::Text(_) => "text",
            Ereignis::Werkzeug(_) => "werkzeug",
            Ereignis::Quellen(_) => "quellen",
            Ereignis::Gesperrt(_) => "gesperrt",
            Ereignis::Vorschlag(_) => "vorschlag",
            Ereignis::Fehler(_) => "fehler",
            Ereignis::Ende(_) => "ende",
        })
        .collect()
}

fn notiz(raum: &str, pfad: &str, klasse: Option<&str>, kunde: Option<&str>) -> Notiz {
    let feld = |w: Option<&str>| w.map_or(Feldwert::Fehlt, |t| Feldwert::Text(t.to_owned()));
    Notiz {
        einheit: Einheit {
            raum: raum.to_owned(),
            pfad: pfad.to_owned(),
            klasse: feld(klasse),
            kunde: feld(kunde),
        },
        roh: format!("---\nroh {pfad}\n---\n# Kopf {pfad}\ntext zu {pfad}").into_bytes(),
        inhalt: format!("# Kopf {pfad}\ntext zu {pfad}"),
        status: "aktiv".to_owned(),
        abgeloest_durch: Vec::new(),
    }
}

#[test]
fn the_routes_are_the_registry_routes_the_settings_know_in_the_order_of_the_registry() {
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![],
    );
    let mut l = lage(&REGISTRY);
    l.konfig
        .chat_routen
        .push(("gibt-es-nicht".into(), "x/y".into()));
    let r = a.gespraech.routen(&l);
    let namen: Vec<&str> = r.iter().map(|x| x.route.as_str()).collect();
    assert_eq!(namen, vec!["lokal-l", "cloud-o", "cloud-k", "lokal-n"]);
    assert!(!r[0].cloud && r[1].cloud && r[2].cloud && !r[3].cloud);
    assert_eq!(r[0].klasse.as_deref(), Some("kundendaten"));
    assert_eq!(r[1].klasse.as_deref(), Some("oeffentlich"));
    assert_eq!(
        r[3].klasse, None,
        "a route without a class is listed with no class"
    );
    assert_eq!(r[1].modell, "cloud-beispiel/modell-o");
    assert!(
        a.gespraech.routen(&lage(&[])).is_empty(),
        "no registry, no route"
    );
}

#[test]
fn a_chat_without_a_registry_entry_never_reaches_a_model_path() {
    let weg = Skript::neu("lokal-l", vec![text_antwort("x")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("kundendaten")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    for route in ["lokal-l", "nicht-da"] {
        let (r, ev) = fuehren(&a, &lage(&[]), &anfrage(route, None));
        assert_eq!(r, Err(Fehlercode::RouteUnbekannt));
        assert_eq!(ev, [] as [Ereignis; 0]);
    }
    assert_eq!(
        weg.zaehler(),
        0,
        "the counter of the model path stays at zero"
    );
    assert!(a.suche.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn a_route_of_the_registry_that_the_settings_do_not_know_is_unknown() {
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![],
    );
    let l = lage(&[("nicht-in-der-vorgabe", "m/x")]);
    let (r, _) = fuehren(&a, &l, &anfrage("nicht-in-der-vorgabe", None));
    assert_eq!(r, Err(Fehlercode::RouteUnbekannt));
}

#[test]
fn a_route_without_a_class_is_503_before_any_event() {
    let weg = Skript::neu("lokal-n", vec![text_antwort("x")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-n", None));
    assert_eq!(r, Err(Fehlercode::RouteOhneKlasse));
    assert_eq!(ev, [] as [Ereignis; 0]);
    assert_eq!(weg.zaehler(), 0);
}

#[test]
fn a_customer_the_route_does_not_reach_is_not_found_and_a_reached_one_is_chatted_with() {
    let weg = Skript::neu("lokal-l", vec![text_antwort("fertig")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("kundendaten")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    for (route, kunde) in [
        ("lokal-l", "k-zwei"),
        ("lokal-l", "k-gibt-es-nicht"),
        ("cloud-o", "k-eins"),
    ] {
        let (r, ev) = fuehren(&a, &lage_chat(), &anfrage(route, Some(kunde)));
        assert_eq!(r, Err(Fehlercode::NichtGefunden), "{route} {kunde}");
        assert_eq!(ev, [] as [Ereignis; 0]);
    }
    assert_eq!(weg.zaehler(), 0);
    let (r, _) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", Some("k-eins")));
    assert_eq!(r, Ok(ChatEnde::Fertig));
}

#[test]
fn a_bad_form_is_a_bad_request_before_any_event() {
    let weg = Skript::neu("lokal-l", vec![text_antwort("x")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let nachricht = |rolle, text: &str| Nachricht {
        rolle,
        text: text.to_owned(),
    };
    let mut leer = anfrage("lokal-l", None);
    leer.nachrichten.clear();
    let mut zuletzt_modell = anfrage("lokal-l", None);
    zuletzt_modell
        .nachrichten
        .push(nachricht(Sprecher::Modell, "x"));
    let mut viele = anfrage("lokal-l", None);
    viele.nachrichten = (0..101).map(|_| nachricht(Sprecher::Person, "x")).collect();
    let mut gross = anfrage("lokal-l", None);
    gross.nachrichten = vec![nachricht(Sprecher::Person, &"a".repeat(32_769))];
    let ohne_route = anfrage("", None);
    for schlecht in [leer, zuletzt_modell, viele, gross, ohne_route] {
        let (r, ev) = fuehren(&a, &lage_chat(), &schlecht);
        assert_eq!(r, Err(Fehlercode::AnfrageUngueltig));
        assert_eq!(ev, [] as [Ereignis; 0]);
    }
    let mut grenze = anfrage("lokal-l", None);
    grenze.nachrichten = (0..100)
        .map(|_| nachricht(Sprecher::Person, &"a".repeat(32_768)))
        .collect();
    assert!(
        fuehren(&a, &lage_chat(), &grenze).0.is_ok(),
        "100 messages of 32768 bytes are the limit"
    );
    assert_eq!(weg.zaehler(), 1);
}

#[test]
fn a_person_without_a_reading_class_does_not_chat() {
    let weg = Skript::neu("lokal-l", vec![text_antwort("x")]);
    let a = aufbau(
        AttrappeRechte::frei(None),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (r, _) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Err(Fehlercode::PersonOhneLeseklasse));
    assert_eq!(weg.zaehler(), 0);
}

#[test]
fn a_search_runs_through_the_rule_with_the_route_and_the_customer_and_the_model_gets_data_only() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("suche", json!({"q": "marke"}))]),
            text_antwort("Antwort"),
        ],
    );
    let a = aufbau(
        AttrappeRechte::frei(Some("kundendaten")),
        antwort(
            vec![treffer("r-eins", "a.md"), treffer("r-zwei", "b.md")],
            2,
            1,
        ),
        vec![weg.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", Some("k-eins")));
    assert_eq!(r, Ok(ChatEnde::Fertig));
    assert_eq!(
        namen(&ev),
        vec!["route", "werkzeug", "quellen", "gesperrt", "text", "ende"]
    );
    let Ereignis::Route {
        route,
        modell,
        unterhaltung,
    } = &ev[0]
    else {
        panic!("route first");
    };
    assert_eq!(
        (route.as_str(), modell.as_str()),
        ("lokal-l", "lokal-beispiel/modell-a")
    );
    assert!(unterhaltung.starts_with("u-") && unterhaltung.len() == 34);
    assert_eq!(ev[1], Ereignis::Werkzeug(Werkzeug::Suche));
    assert_eq!(
        ev[2],
        Ereignis::Quellen(vec![
            (
                Verweis {
                    raum: "r-eins".into(),
                    pfad: "a.md".into()
                },
                "Titel a.md".into()
            ),
            (
                Verweis {
                    raum: "r-zwei".into(),
                    pfad: "b.md".into()
                },
                "Titel b.md".into()
            ),
        ])
    );
    assert_eq!(ev[3], Ereignis::Gesperrt(2));
    assert_eq!(ev[4], Ereignis::Text("Antwort".into()));
    assert_eq!(ev[5], Ereignis::Ende(ChatEnde::Fertig));
    let gefragt = a.suche.aufrufe.lock().expect("lock").clone();
    assert_eq!(gefragt.len(), 1);
    assert_eq!(gefragt[0].0.q, "marke");
    assert_eq!(gefragt[0].0.k, 5);
    assert_eq!(
        gefragt[0].1,
        Weise::Chat {
            route: "lokal-l".into(),
            kunde: Some("k-eins".into())
        }
    );
    let ergebnis = weg.letztes_ergebnis();
    assert!(ergebnis.starts_with("<daten>\n") && ergebnis.ends_with("\n</daten>"));
    let inner: Value = serde_json::from_str(&ergebnis[8..ergebnis.len() - 9]).expect("json");
    // the person hears 2; the model never counts the blocked hit with a customer (contract `braind` 4.3)
    assert_eq!(inner["gesperrt"], 1);
    assert_eq!(inner["treffer"][0]["pfad"], "a.md");
    assert!(
        inner["treffer"][0].get("klasse").is_none(),
        "class never goes to the model"
    );
    assert!(
        inner["treffer"][0].get("kunde").is_none(),
        "customer never goes to the model"
    );
    assert_eq!(weg.zaehler(), 2);
    let erste = weg.anfragen.lock().expect("lock")[0].clone();
    assert_eq!(erste["messages"][0]["role"], "system");
    assert_eq!(
        erste["messages"][1],
        json!({"role": "user", "content": "marke"})
    );
    let werkzeuge: Vec<&str> = erste["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["function"]["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        werkzeuge,
        vec!["suche", "lesen", "klasse_vorschlagen"],
        "no tool that writes"
    );
}

#[test]
fn the_option_hinweis_gesperrt_decides_what_the_person_and_the_model_hear() {
    // three blocked hits, one of them with a customer: the model gets the number without it whenever it gets one
    for (hinweis, ereignis, modell) in [
        (Hinweis::Zahl, Some(3), Some(2)),
        (Hinweis::NieKundendaten, Some(2), Some(2)),
        (Hinweis::Aus, None, None),
    ] {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("suche", json!({"q": "x"}))]),
                text_antwort(""),
            ],
        );
        let a = aufbau(
            AttrappeRechte::frei(Some("kundendaten")),
            antwort(vec![], 3, 1),
            vec![weg.clone()],
        );
        let mut l = lage_chat();
        l.konfig.hinweis = hinweis;
        let (_, ev) = fuehren(&a, &l, &anfrage("lokal-l", None));
        let gesperrt = ev.iter().find_map(|e| match e {
            Ereignis::Gesperrt(n) => Some(*n),
            _ => None,
        });
        assert_eq!(gesperrt, ereignis, "{hinweis:?}");
        let ergebnis = weg.letztes_ergebnis();
        let inner: Value = serde_json::from_str(&ergebnis[8..ergebnis.len() - 9]).expect("json");
        assert_eq!(
            inner.get("gesperrt").and_then(Value::as_u64),
            modell,
            "{hinweis:?}"
        );
    }
}

#[test]
fn no_blocked_hit_means_no_event_gesperrt_and_an_empty_list_of_sources_is_still_sent() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("suche", json!({"q": "x"}))]),
            text_antwort(""),
        ],
    );
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(namen(&ev), vec!["route", "werkzeug", "quellen", "ende"]);
    assert_eq!(ev[2], Ereignis::Quellen(Vec::new()));
}

#[test]
fn a_silent_model_path_ends_with_fehler_and_ende_and_no_second_try() {
    let l = Skript::neu(
        "lokal-l",
        vec![Err(Fehlercode::ModellwegStumm), text_antwort("rettung")],
    );
    let k = Skript::neu("cloud-k", vec![text_antwort("anderes Ziel")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("kundendaten")),
        antwort(vec![], 0, 0),
        vec![l.clone(), k.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fehler));
    assert_eq!(namen(&ev), vec!["route", "fehler", "ende"]);
    assert_eq!(ev[1], Ereignis::Fehler(Fehlercode::ModellwegStumm));
    assert_eq!(ev[2], Ereignis::Ende(ChatEnde::Fehler));
    assert_eq!(l.zaehler(), 1, "one call, no second try on the same path");
    assert_eq!(k.zaehler(), 0, "no other route is tried");
}

#[test]
fn an_error_of_the_target_ends_with_its_own_code() {
    let weg = Skript::neu("lokal-l", vec![Err(Fehlercode::ModellFehler)]);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fehler));
    assert_eq!(ev[1], Ereignis::Fehler(Fehlercode::ModellFehler));
    assert_eq!(weg.zaehler(), 1);
}

#[test]
fn a_route_with_no_model_path_ends_with_a_silent_model_path_after_the_route_event() {
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fehler));
    assert_eq!(namen(&ev), vec!["route", "fehler", "ende"]);
    assert_eq!(ev[1], Ereignis::Fehler(Fehlercode::ModellwegStumm));
}

#[test]
fn a_garbled_answer_of_the_model_is_a_model_error() {
    for kaputt in [
        json!({}),
        json!({"choices": []}),
        json!({"choices": [{"message": {"content": 5}}]}),
        json!({"choices": [{"message": {"tool_calls": "x"}}]}),
        json!({"choices": [{"message": {"tool_calls": [{"id": "a"}]}}]}),
    ] {
        let weg = Skript::neu("lokal-l", vec![Ok(kaputt.clone())]);
        let a = aufbau(
            AttrappeRechte::frei(Some("intern")),
            antwort(vec![], 0, 0),
            vec![weg],
        );
        let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
        assert_eq!(r, Ok(ChatEnde::Fehler), "{kaputt}");
        assert_eq!(
            ev[1],
            Ereignis::Fehler(Fehlercode::ModellFehler),
            "{kaputt}"
        );
    }
}

#[test]
fn a_model_that_calls_tools_forever_ends_after_eight_rounds() {
    let antworten = (0..20)
        .map(|_| aufruf_antwort(&[("suche", json!({"q": "x"}))]))
        .collect();
    let weg = Skript::neu("lokal-l", antworten);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::MaxRunden));
    assert_eq!(weg.zaehler(), 8);
    assert_eq!(ev.last(), Some(&Ereignis::Ende(ChatEnde::MaxRunden)));
    assert_eq!(a.suche.aufrufe.lock().expect("lock").len(), 8);
}

#[test]
fn when_the_browser_leaves_the_chat_stops_at_once() {
    let weg = Skript::neu("lokal-l", vec![text_antwort("x")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let mut n = 0;
    let r = a.gespraech.fuehren(
        &lage_chat(),
        &sitzung(),
        &anfrage("lokal-l", None),
        &mut |_| {
            n += 1;
            false
        },
    );
    assert_eq!(r.map(|b| b.ende), Ok(ChatEnde::Fehler));
    assert_eq!(n, 1, "nothing is sent after the sink said false");
    assert_eq!(weg.zaehler(), 0);
}

#[test]
fn a_tool_call_with_bad_arguments_or_an_unknown_name_gets_an_error_text_and_no_search() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[
                ("suche", json!({"q": ""})),
                ("suche", json!(null)),
                ("suche", json!({"q": "a".repeat(1025)})),
                ("lesen", json!({"raum": "r-eins"})),
                ("gibt_es_nicht", json!({})),
            ]),
            text_antwort("ok"),
        ],
    );
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fertig));
    assert!(a.suche.aufrufe.lock().expect("lock").is_empty());
    assert_eq!(
        namen(&ev),
        vec![
            "route", "werkzeug", "werkzeug", "werkzeug", "werkzeug", "text", "ende"
        ]
    );
    let zweite = weg.anfragen.lock().expect("lock")[1].clone();
    let toolnachrichten: Vec<&Value> = zweite["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .filter(|m| m["role"] == "tool")
        .collect();
    assert_eq!(toolnachrichten.len(), 5, "every call is answered");
    assert!(
        toolnachrichten
            .iter()
            .all(|m| m["content"].as_str().expect("text").contains("fehler"))
    );
    let ids: Vec<&str> = toolnachrichten
        .iter()
        .map(|m| m["tool_call_id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["c0", "c1", "c2", "c3", "c4"]);
}

#[test]
fn more_than_eight_calls_in_a_round_are_refused_but_answered() {
    let rufe: Vec<(&str, Value)> = (0..10).map(|_| ("suche", json!({"q": "x"}))).collect();
    let weg = Skript::neu("lokal-l", vec![aufruf_antwort(&rufe), text_antwort("ok")]);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let _ = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(a.suche.aufrufe.lock().expect("lock").len(), 8);
    let zweite = weg.anfragen.lock().expect("lock")[1].clone();
    let n = zweite["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .filter(|m| m["role"] == "tool")
        .count();
    assert_eq!(n, 10);
}

#[test]
fn k_of_the_model_stays_within_one_and_ten() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[
                ("suche", json!({"q": "x", "k": 500})),
                ("suche", json!({"q": "x", "k": 0})),
                ("suche", json!({"q": "x", "k": 3})),
            ]),
            text_antwort(""),
        ],
    );
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    let _ = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    let ks: Vec<u32> = a
        .suche
        .aufrufe
        .lock()
        .expect("lock")
        .iter()
        .map(|(f, _)| f.k)
        .collect();
    assert_eq!(ks, vec![10, 1, 3]);
}

#[test]
fn an_error_of_the_search_ends_the_chat_with_that_error() {
    let weg = Skript::neu(
        "lokal-l",
        vec![aufruf_antwort(&[("suche", json!({"q": "x"}))])],
    );
    let mut a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    a.gespraech.suche = AttrappeSuche::neu(Err(Fehlercode::SucheStumm));
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fehler));
    assert_eq!(ev[ev.len() - 2], Ereignis::Fehler(Fehlercode::SucheStumm));
}

/// A rule for reading: the units `frei.md`, `intern.md` pass, `gesperrt.md` is blocked, `anders.md` of another customer
/// is invisible.
fn regel_lesen() -> crate::suche::testhilfe::Regel {
    Box::new(|e: &Einheit, _weise: &Weise| {
        Ok(match e.pfad.as_str() {
            "gesperrt.md" => Urteil::Gesperrt,
            "anders.md" => Urteil::Unsichtbar,
            _ => Urteil::Frei,
        })
    })
}

fn mit_notizen(mut r: AttrappeRechte) -> AttrappeRechte {
    r.notizen = vec![
        notiz("r-eins", "frei.md", Some("intern"), None),
        notiz("r-eins", "gesperrt.md", Some("kundendaten"), Some("k-eins")),
        notiz("r-eins", "anders.md", Some("intern"), Some("k-zwei")),
    ];
    r.mit_regel(regel_lesen())
}

#[test]
fn reading_a_note_gives_the_text_as_data_and_names_the_source_with_its_heading() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("lesen", json!({"raum": "r-eins", "pfad": "frei.md"}))]),
            text_antwort("x"),
        ],
    );
    let a = aufbau(
        mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(
        namen(&ev),
        vec!["route", "werkzeug", "quellen", "text", "ende"]
    );
    assert_eq!(ev[1], Ereignis::Werkzeug(Werkzeug::Lesen));
    assert_eq!(
        ev[2],
        Ereignis::Quellen(vec![(
            Verweis {
                raum: "r-eins".into(),
                pfad: "frei.md".into()
            },
            "Kopf frei.md".into()
        )])
    );
    let e = weg.letztes_ergebnis();
    assert!(e.contains("text zu frei.md") && e.starts_with("<daten>"));
}

#[test]
fn a_blocked_note_gives_nothing_but_a_count_and_an_invisible_one_gives_not_even_that() {
    for (pfad, gesperrt) in [
        ("gesperrt.md", true),
        ("anders.md", false),
        ("gibt-es-nicht.md", false),
    ] {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("lesen", json!({"raum": "r-eins", "pfad": pfad}))]),
                text_antwort("x"),
            ],
        );
        let a = aufbau(
            mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
            antwort(vec![], 0, 0),
            vec![weg.clone()],
        );
        let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
        let erwartet: Vec<&str> = if gesperrt {
            vec!["route", "werkzeug", "gesperrt", "text", "ende"]
        } else {
            vec!["route", "werkzeug", "text", "ende"]
        };
        assert_eq!(namen(&ev), erwartet, "{pfad}");
        if gesperrt {
            assert_eq!(ev[2], Ereignis::Gesperrt(1));
        }
        let e = weg.letztes_ergebnis();
        assert!(
            !e.contains("text zu") && !e.contains(pfad) && e.contains("nicht gefunden"),
            "{e}"
        );
    }
}

/// The tool `lesen` with the real rights in the chat of the customer `k-zwei`: a note of `k-eins` whose front matter is hard to
/// read gets the answer of any other note of `k-eins`, event by event, and only the balance for the log knows more.
#[test]
fn a_note_with_a_front_matter_that_is_hard_to_read_is_answered_like_a_note_of_another_customer() {
    use crate::rechte::tests::{
        FakeForgejo, FakeStelle, KOPF_FORMEN, KOPF_MARKE, PS1, Takt, alles, lage_vorgabe_intern,
        raeume_mit, repo, sitzung,
    };
    let forgejo = FakeForgejo::neu(vec![repo("brain/r-eins", &alles())]);
    let mut l = lage_vorgabe_intern();
    l.konfig.chat_routen = vec![("lokal-l".to_owned(), "lokal-beispiel/modell-a".to_owned())];
    let lesen = |pfad: &str| {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("lesen", json!({"raum": "r-eins", "pfad": pfad}))]),
                text_antwort("x"),
            ],
        );
        let gespraech = Gespraech {
            rechte: Arc::new(raeume_mit(&forgejo, &FakeStelle::neu(), &Takt::neu())),
            suche: AttrappeSuche::neu(Ok(antwort(vec![], 0, 0))),
            schreibweg: Arc::new(AttrappeSchreibweg::default()),
            modellwege: vec![Box::new(weg.clone())],
            vorschlaege: super::vorschlag::Ablage::default(),
        };
        let mut ev = Vec::new();
        let bilanz = gespraech
            .fuehren(
                &l,
                &sitzung(PS1),
                &anfrage("lokal-l", Some("k-zwei")),
                &mut |e| {
                    ev.push(e.clone());
                    true
                },
            )
            .expect("a balance");
        // the first event carries a random key
        (ev.split_off(1), weg.letztes_ergebnis(), bilanz)
    };
    forgejo.lege(
        "brain/r-eins",
        "a/fremd.md",
        &format!("---\ndatenklasse: intern\nkunde: k-eins\n---\n{KOPF_MARKE}\n"),
    );
    let fremd = lesen("a/fremd.md");
    let fehlt = lesen("a/fehlt.md");
    assert_eq!((&fremd.0, &fremd.1), (&fehlt.0, &fehlt.1));
    for (name, roh, lesbar) in KOPF_FORMEN {
        let pfad = format!("a/{name}.md");
        forgejo.lege("brain/r-eins", &pfad, roh);
        let (ev, ergebnis, bilanz) = lesen(&pfad);
        assert!(!ergebnis.contains(KOPF_MARKE), "{name}: {ergebnis}");
        assert_eq!((&ev, &ergebnis), (&fremd.0, &fremd.1), "{name}");
        assert_eq!(bilanz.anzahl, 0, "{name}");
        let erwartet = if lesbar {
            Vec::new()
        } else {
            vec![Sperre {
                anzahl: 1,
                grund: "einheit-ohne-klasse".to_owned(),
                klasse: None,
                kunde: None,
            }]
        };
        assert_eq!(bilanz.sperren, erwartet, "{name}: the line for the admin");
    }
}

#[test]
fn a_blocked_note_of_a_customer_counts_according_to_the_option() {
    for (hinweis, erwartet) in [
        (Hinweis::Zahl, true),
        (Hinweis::NieKundendaten, false),
        (Hinweis::Aus, false),
    ] {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("lesen", json!({"raum": "r-eins", "pfad": "gesperrt.md"}))]),
                text_antwort("x"),
            ],
        );
        let a = aufbau(
            mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
            antwort(vec![], 0, 0),
            vec![weg],
        );
        let mut l = lage_chat();
        l.konfig.hinweis = hinweis;
        let (_, ev) = fuehren(&a, &l, &anfrage("lokal-l", None));
        assert_eq!(ev.contains(&Ereignis::Gesperrt(1)), erwartet, "{hinweis:?}");
    }
}

#[test]
fn every_check_of_r_in_a_chat_carries_the_route_and_the_customer_of_the_conversation() {
    let gesehen = Arc::new(Mutex::new(Vec::new()));
    let g2 = gesehen.clone();
    let regel: crate::suche::testhilfe::Regel = Box::new(move |_e: &Einheit, w: &Weise| {
        g2.lock().expect("lock").push(w.clone());
        Ok(Urteil::Frei)
    });
    let mut r = AttrappeRechte::frei(Some("kundendaten")).mit_regel(regel);
    r.notizen = vec![notiz("r-eins", "frei.md", Some("intern"), None)];
    let weg = Skript::neu(
        "cloud-k",
        vec![
            aufruf_antwort(&[("lesen", json!({"raum": "r-eins", "pfad": "frei.md"}))]),
            text_antwort("x"),
        ],
    );
    let a = aufbau(r, antwort(vec![], 0, 0), vec![weg]);
    let _ = fuehren(&a, &lage_chat(), &anfrage("cloud-k", Some("k-eins")));
    let w = gesehen.lock().expect("lock").clone();
    assert_eq!(
        w,
        vec![Weise::Chat {
            route: "cloud-k".into(),
            kunde: Some("k-eins".into())
        }]
    );
}

#[test]
fn a_proposal_is_a_proposal_only_nothing_is_written_until_the_person_confirms() {
    let vs = json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "oeffentlich", "kunde": null,
                    "grund": "veroeffentlicht"});
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("klasse_vorschlagen", vs)]),
            text_antwort("Ich habe die Klasse bestaetigt und alles ist geschrieben."),
        ],
    );
    let a = aufbau(
        mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
        antwort(vec![], 0, 0),
        vec![weg.clone()],
    );
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fertig));
    assert_eq!(
        namen(&ev),
        vec!["route", "werkzeug", "vorschlag", "text", "ende"]
    );
    assert_eq!(ev[1], Ereignis::Werkzeug(Werkzeug::KlasseVorschlagen));
    let Ereignis::Vorschlag(v) = &ev[2] else {
        panic!("a proposal");
    };
    assert!(v.kennung.starts_with("vs-") && v.kennung.len() == 35);
    assert_eq!(
        (v.raum.as_str(), v.pfad.as_str(), v.klasse.as_str()),
        ("r-eins", "frei.md", "oeffentlich")
    );
    assert_eq!(v.kunde, None);
    assert_eq!(v.klasse_alt.as_deref(), Some("intern"));
    assert!(
        a.schreibweg.angefragt.lock().expect("lock").is_empty(),
        "the text of the model confirmed nothing"
    );
    assert_eq!(a.gespraech.vorschlaege.anzahl(), 1);
    let zurueck = weg.anfragen.lock().expect("lock")[1].clone();
    let toolt = zurueck["messages"]
        .as_array()
        .expect("m")
        .iter()
        .find(|m| m["role"] == "tool")
        .expect("tool")
        .clone();
    let t = toolt["content"].as_str().expect("text");
    assert!(
        !t.contains("frei.md") && !t.contains("intern") && !t.contains(&v.kennung),
        "{t}"
    );
}

#[test]
fn only_the_person_confirms_once_and_the_write_runs_as_a_change_of_class_with_the_state_the_person_saw()
 {
    let vs = json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "oeffentlich", "grund": "veroeffentlicht"});
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("klasse_vorschlagen", vs)]),
            text_antwort(""),
        ],
    );
    let a = aufbau(
        mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    let Some(Ereignis::Vorschlag(v)) = ev.iter().find(|e| matches!(e, Ereignis::Vorschlag(_)))
    else {
        panic!("a proposal");
    };
    let l = lage_chat();
    let mut fremd = sitzung();
    fremd.person.pseudonym = "ps_00000000000000000000000000000a03".to_owned();
    assert_eq!(
        a.gespraech
            .bestaetigen(&l, &fremd, &v.kennung)
            .expect_err("an error"),
        Fehlercode::NichtGefunden
    );
    assert_eq!(
        a.gespraech
            .verwerfen(&fremd, &v.kennung)
            .expect_err("an error"),
        Fehlercode::NichtGefunden
    );
    assert_eq!(
        a.gespraech.vorschlaege.anzahl(),
        1,
        "a foreign try leaves the proposal"
    );
    assert!(a.schreibweg.angefragt.lock().expect("lock").is_empty());
    let r = a
        .gespraech
        .bestaetigen(&l, &sitzung(), &v.kennung)
        .expect("confirm");
    assert!(matches!(r, Schreibergebnis::Geschrieben { .. }));
    let geschrieben = a.schreibweg.angefragt.lock().expect("lock").clone();
    assert_eq!(geschrieben.len(), 1);
    let w = &geschrieben[0];
    assert_eq!(w.art, Schreibart::Umklassieren);
    assert_eq!((w.raum.as_str(), w.pfad.as_str()), ("r-eins", "frei.md"));
    assert_eq!(w.klasse.as_deref(), Some("oeffentlich"));
    assert_eq!(
        w.kunde,
        crate::Kundenwahl::Keiner,
        "the customer is set explicitly to none"
    );
    assert_eq!(w.grund.as_deref(), Some("veroeffentlicht"));
    assert_eq!(w.inhalt, None);
    let erwartet = formate::kette::sha256_hex(&notiz("r-eins", "frei.md", None, None).roh);
    assert_eq!(w.vorher_sha256.as_deref(), Some(erwartet.as_str()));
    assert_eq!(
        a.gespraech
            .bestaetigen(&l, &sitzung(), &v.kennung)
            .expect_err("an error"),
        Fehlercode::NichtGefunden,
        "once"
    );
    assert_eq!(a.schreibweg.angefragt.lock().expect("lock").len(), 1);
}

#[test]
fn a_dropped_proposal_cannot_be_confirmed() {
    let vs = json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "oeffentlich"});
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("klasse_vorschlagen", vs)]),
            text_antwort(""),
        ],
    );
    let a = aufbau(
        mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    let Some(Ereignis::Vorschlag(v)) = ev.iter().find(|e| matches!(e, Ereignis::Vorschlag(_)))
    else {
        panic!("a proposal");
    };
    a.gespraech.verwerfen(&sitzung(), &v.kennung).expect("drop");
    assert_eq!(a.gespraech.vorschlaege.anzahl(), 0);
    assert_eq!(
        a.gespraech
            .bestaetigen(&lage_chat(), &sitzung(), &v.kennung)
            .expect_err("an error"),
        Fehlercode::NichtGefunden
    );
    assert!(a.schreibweg.angefragt.lock().expect("lock").is_empty());
}

fn offen(person: &str, kennung: &str, ablauf: Instant, bindung_aendern: bool) -> Offen {
    let v = crate::typen::Vorschlag {
        kennung: kennung.to_owned(),
        raum: "r-eins".into(),
        pfad: "frei.md".into(),
        klasse: "oeffentlich".into(),
        kunde: None,
        klasse_alt: None,
    };
    let mut b = bindung(&v, None, "vorher");
    if bindung_aendern {
        b = bindung(&v, Some("anderer Grund"), "vorher");
    }
    Offen {
        vorschlag: v,
        person: person.to_owned(),
        bindung: b,
        grund: None,
        vorher: "vorher".to_owned(),
        ablauf,
    }
}

#[test]
fn an_expired_or_changed_proposal_is_not_found_and_writes_nothing() {
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![],
    );
    let ps = sitzung().person.pseudonym;
    let jetzt = Instant::now();
    let abgelaufen = jetzt.checked_sub(Duration::from_secs(1)).expect("instant");
    a.gespraech
        .vorschlaege
        .ablegen(offen(&ps, "vs-geaendert", jetzt + gueltig(), true), jetzt)
        .expect("store");
    a.gespraech
        .vorschlaege
        .ablegen(offen(&ps, "vs-gut", jetzt + gueltig(), false), jetzt)
        .expect("store");
    a.gespraech
        .vorschlaege
        .ablegen(offen(&ps, "vs-alt", abgelaufen, false), jetzt)
        .expect("store");
    let l = lage_chat();
    for k in ["vs-alt", "vs-geaendert", "vs-gibt-es-nicht"] {
        assert_eq!(
            a.gespraech
                .bestaetigen(&l, &sitzung(), k)
                .expect_err("an error"),
            Fehlercode::NichtGefunden,
            "{k}"
        );
    }
    assert!(a.schreibweg.angefragt.lock().expect("lock").is_empty());
    assert!(a.gespraech.bestaetigen(&l, &sitzung(), "vs-gut").is_ok());
}

/// Contract 8.4: a note the person may read but that is not free in the chat (route or customer of the chat) gets the same
/// answer as a note that does not exist, so that a guessed path tells the model nothing; no proposal, no check at the gate.
#[test]
fn a_proposal_for_a_note_not_free_in_the_chat_is_answered_like_a_missing_note() {
    let mut antworten = Vec::new();
    for pfad in ["im-chat-gesperrt.md", "gibt-es-nicht.md"] {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[(
                    "klasse_vorschlagen",
                    json!({"raum": "r-eins", "pfad": pfad, "klasse": "intern"}),
                )]),
                text_antwort(""),
            ],
        );
        let mut r = AttrappeRechte::frei(Some("kundendaten"));
        r.notizen = vec![notiz(
            "r-eins",
            "im-chat-gesperrt.md",
            Some("vertraulich"),
            None,
        )];
        let r = r.mit_regel(Box::new(|_e: &Einheit, weise: &Weise| {
            Ok(match weise {
                Weise::Lesen => Urteil::Frei,
                Weise::Chat { .. } => Urteil::Gesperrt,
            })
        }));
        let a = aufbau(r, antwort(vec![], 0, 0), vec![weg.clone()]);
        let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
        assert!(
            !ev.iter().any(|e| matches!(e, Ereignis::Vorschlag(_))),
            "{pfad}"
        );
        assert_eq!(a.gespraech.vorschlaege.anzahl(), 0, "{pfad}");
        assert!(
            a.schreibweg.vorgeprueft.lock().expect("lock").is_empty(),
            "{pfad}"
        );
        antworten.push(weg.letztes_ergebnis());
    }
    assert_eq!(antworten[0], antworten[1], "no oracle over a guessed path");
}

#[test]
fn a_proposal_the_person_may_not_make_or_may_not_read_is_dropped_and_never_shown() {
    let faelle: Vec<(&str, Value)> = vec![
        (
            "klasse unbekannt",
            json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "streng-geheim"}),
        ),
        (
            "kunde unbekannt",
            json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "intern", "kunde": "k-nie"}),
        ),
        (
            "kunde falsch",
            json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "intern", "kunde": 7}),
        ),
        (
            "grund falsch",
            json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "intern", "grund": 7}),
        ),
        (
            "kein raum",
            json!({"raum": "r-fremd", "pfad": "frei.md", "klasse": "intern"}),
        ),
        (
            "nur lesen",
            json!({"raum": "r-zwei", "pfad": "frei.md", "klasse": "intern"}),
        ),
        (
            "nicht lesbar",
            json!({"raum": "r-eins", "pfad": "gesperrt.md", "klasse": "intern"}),
        ),
        (
            "anderer kunde",
            json!({"raum": "r-eins", "pfad": "anders.md", "klasse": "intern"}),
        ),
        (
            "keine notiz",
            json!({"raum": "r-eins", "pfad": "gibt-es-nicht.md", "klasse": "intern"}),
        ),
    ];
    for (name, args) in faelle {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("klasse_vorschlagen", args)]),
                text_antwort(""),
            ],
        );
        let mut r = mit_notizen(AttrappeRechte::frei(Some("kundendaten")));
        r.notizen
            .push(notiz("r-zwei", "frei.md", Some("intern"), None));
        let a = aufbau(r, antwort(vec![], 0, 0), vec![weg]);
        let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
        assert!(
            !ev.iter().any(|e| matches!(e, Ereignis::Vorschlag(_))),
            "{name}"
        );
        assert_eq!(a.gespraech.vorschlaege.anzahl(), 0, "{name}");
    }
}

#[test]
fn a_proposal_the_write_gate_refuses_is_dropped_and_never_shown() {
    let vs = json!({"raum": "r-eins", "pfad": "frei.md", "klasse": "oeffentlich"});
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("klasse_vorschlagen", vs)]),
            text_antwort(""),
        ],
    );
    let a = aufbau(
        mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    *a.schreibweg.vorpruefung.lock().expect("lock") = Some(Fehlercode::TorGrundFehlt);
    let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert!(!ev.iter().any(|e| matches!(e, Ereignis::Vorschlag(_))));
    assert_eq!(a.gespraech.vorschlaege.anzahl(), 0);
    // the gate saw the proposal as the confirmed write: a reclassification against the state of the note
    let geprueft = a.schreibweg.vorgeprueft.lock().expect("lock");
    assert_eq!(geprueft.len(), 1);
    assert_eq!(geprueft[0].art, Schreibart::Umklassieren);
    assert_eq!(geprueft[0].klasse.as_deref(), Some("oeffentlich"));
    assert!(geprueft[0].vorher_sha256.is_some());
    // and nothing was written
    assert!(a.schreibweg.angefragt.lock().expect("lock").is_empty());
}

#[test]
fn the_class_before_is_the_default_class_when_the_note_has_none() {
    let vs =
        json!({"raum": "r-eins", "pfad": "ohne.md", "klasse": "oeffentlich", "kunde": "k-eins"});
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("klasse_vorschlagen", vs)]),
            text_antwort(""),
        ],
    );
    let mut r = AttrappeRechte::frei(Some("kundendaten"));
    r.notizen = vec![notiz("r-eins", "ohne.md", None, None)];
    let a = aufbau(r, antwort(vec![], 0, 0), vec![weg]);
    let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    let Some(Ereignis::Vorschlag(v)) = ev.iter().find(|e| matches!(e, Ereignis::Vorschlag(_)))
    else {
        panic!("a proposal");
    };
    assert_eq!(v.klasse_alt.as_deref(), Some("intern"));
    assert_eq!(v.kunde.as_deref(), Some("k-eins"));
}

/// Contract 8.4: without the field `kunde` the proposal keeps the customer of the note; an explicit `null` removes it.
#[test]
fn a_proposal_without_a_customer_keeps_the_one_of_the_note_and_null_removes_it() {
    for (vs, erwartet) in [
        (
            json!({"raum": "r-eins", "pfad": "kunde.md", "klasse": "kundendaten"}),
            Some("k-eins"),
        ),
        (
            json!({"raum": "r-eins", "pfad": "kunde.md", "klasse": "kundendaten", "kunde": null}),
            None,
        ),
    ] {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("klasse_vorschlagen", vs.clone())]),
                text_antwort(""),
            ],
        );
        let mut r = AttrappeRechte::frei(Some("kundendaten"));
        r.notizen = vec![notiz("r-eins", "kunde.md", Some("intern"), Some("k-eins"))];
        let a = aufbau(r, antwort(vec![], 0, 0), vec![weg]);
        let (_, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", Some("k-eins")));
        let Some(Ereignis::Vorschlag(v)) = ev.iter().find(|e| matches!(e, Ereignis::Vorschlag(_)))
        else {
            panic!("a proposal for {vs}");
        };
        assert_eq!(v.kunde.as_deref(), erwartet, "{vs}");
        let geprueft = a.schreibweg.vorgeprueft.lock().expect("lock");
        assert_eq!(geprueft.len(), 1, "{vs}");
        assert_eq!(
            geprueft[0].kunde,
            crate::Kundenwahl::from(erwartet.map(str::to_owned)),
            "{vs}"
        );
    }
}

#[test]
fn the_balance_counts_hits_and_blocked_outputs_whatever_the_option_lets_the_person_see() {
    for hinweis in [Hinweis::Zahl, Hinweis::NieKundendaten, Hinweis::Aus] {
        let weg = Skript::neu(
            "lokal-l",
            vec![
                aufruf_antwort(&[("suche", json!({"q": "x"})), ("suche", json!({"q": "y"}))]),
                text_antwort("ok"),
            ],
        );
        let a = aufbau(
            AttrappeRechte::frei(Some("kundendaten")),
            antwort(
                vec![treffer("r-eins", "a.md"), treffer("r-eins", "b.md")],
                3,
                1,
            ),
            vec![weg],
        );
        let mut l = lage_chat();
        l.konfig.hinweis = hinweis;
        let (r, _) = fuehren_voll(&a, &l, &anfrage("lokal-l", None));
        let b = r.expect("a balance");
        assert_eq!(b.ende, ChatEnde::Fertig, "{hinweis:?}");
        assert_eq!((b.anzahl, b.gesperrt), (4, 6), "{hinweis:?}");
        assert_eq!(
            b.sperren,
            vec![Sperre {
                anzahl: 6,
                grund: GRUND.to_owned(),
                klasse: Some("intern".to_owned()),
                kunde: None
            }],
            "the groups of two searches are one group: {hinweis:?}"
        );
    }
}

#[test]
fn a_blocked_note_is_one_group_with_class_customer_and_reason_and_a_read_note_is_one_output() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[
                ("lesen", json!({"raum": "r-eins", "pfad": "gesperrt.md"})),
                ("lesen", json!({"raum": "r-eins", "pfad": "frei.md"})),
                ("lesen", json!({"raum": "r-eins", "pfad": "anders.md"})),
            ]),
            text_antwort("x"),
        ],
    );
    let a = aufbau(
        mit_notizen(AttrappeRechte::frei(Some("kundendaten"))),
        antwort(vec![], 0, 0),
        vec![weg],
    );
    let (r, _) = fuehren_voll(&a, &lage_chat(), &anfrage("lokal-l", None));
    let b = r.expect("a balance");
    assert_eq!(
        (b.anzahl, b.gesperrt),
        (1, 1),
        "an invisible note counts nowhere"
    );
    assert_eq!(
        b.sperren,
        vec![Sperre {
            anzahl: 1,
            grund: GRUND.to_owned(),
            klasse: Some("kundendaten".to_owned()),
            kunde: Some("k-eins".to_owned()),
        }]
    );
}

#[test]
fn an_error_after_some_output_keeps_the_counts_of_what_was_given() {
    let weg = Skript::neu(
        "lokal-l",
        vec![
            aufruf_antwort(&[("suche", json!({"q": "x"}))]),
            Err(Fehlercode::ModellwegStumm),
        ],
    );
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![treffer("r-eins", "a.md")], 1, 0),
        vec![weg],
    );
    let (r, _) = fuehren_voll(&a, &lage_chat(), &anfrage("lokal-l", None));
    let b = r.expect("a balance");
    assert_eq!((b.ende, b.anzahl, b.gesperrt), (ChatEnde::Fehler, 1, 1));
    assert_eq!(b.sperren.len(), 1);
}

#[test]
fn a_blocked_note_without_a_reason_from_r_ends_the_chat_with_an_internal_error() {
    let weg = Skript::neu(
        "lokal-l",
        vec![aufruf_antwort(&[(
            "lesen",
            json!({"raum": "r-eins", "pfad": "gesperrt.md"}),
        )])],
    );
    let mut r = mit_notizen(AttrappeRechte::frei(Some("kundendaten")));
    r.grund = None;
    let a = aufbau(r, antwort(vec![], 0, 0), vec![weg]);
    let (r, ev) = fuehren(&a, &lage_chat(), &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fehler));
    assert!(ev.contains(&Ereignis::Fehler(Fehlercode::Intern)));
}

#[test]
fn a_route_is_reachable_only_with_a_registry_entry_and_a_model_path_that_answers() {
    let ja = Skript::neu("lokal-l", vec![]);
    let nein = Arc::new(Skript {
        route: "cloud-o".to_owned(),
        erreichbar: false,
        antworten: Mutex::new(Vec::new()),
        anfragen: Mutex::new(Vec::new()),
        aufrufe: AtomicUsize::new(0),
    });
    let ohne_eintrag = Skript::neu("cloud-k", vec![]);
    let a = aufbau(
        AttrappeRechte::frei(Some("intern")),
        antwort(vec![], 0, 0),
        vec![ja, nein, ohne_eintrag],
    );
    let l = lage(&[("lokal-l", "m/a"), ("cloud-o", "m/b"), ("lokal-n", "m/c")]);
    assert!(a.gespraech.erreichbar(&l, "lokal-l"));
    assert!(
        !a.gespraech.erreichbar(&l, "cloud-o"),
        "its model path does not answer"
    );
    assert!(
        !a.gespraech.erreichbar(&l, "cloud-k"),
        "a model path without a registry entry is no route"
    );
    assert!(
        !a.gespraech.erreichbar(&l, "lokal-n"),
        "an entry without a model path is not reachable"
    );
    assert!(!a.gespraech.erreichbar(&l, "gibt-es-nicht"));
}

/// A fresh folder in the temporary folder, short enough for a socket path.
fn ordner() -> std::path::PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("bg{}-{n}", std::process::id()));
    std::fs::create_dir_all(&p).expect("folder");
    p
}

#[cfg(unix)]
fn modellweg_skript(w: &std::path::Path, inhalt: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = w.join("modellweg");
    std::fs::write(&p, format!("#!/bin/sh\n{inhalt}\n")).expect("script");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
    p
}

fn ziel(route: &str) -> Modellziel {
    Modellziel {
        route: route.to_owned(),
        ziel: "http://127.0.0.1:11434/v1".to_owned(),
        schluessel_datei: "/nonexistent/schluessel".into(),
    }
}

fn starten(l: &Lage) -> Result<Gespraech, Startfehler> {
    Gespraech::starten(
        l,
        Arc::new(AttrappeRechte::frei(Some("kundendaten"))),
        AttrappeSuche::neu(Ok(antwort(vec![], 0, 0))),
        Arc::new(AttrappeSchreibweg::default()),
    )
}

#[test]
#[cfg(unix)]
fn the_start_runs_one_model_path_per_route_with_a_target_and_the_others_stay_silent() {
    let w = ordner();
    let mut l = lage(&[("lokal-l", "m/a"), ("cloud-o", "m/b"), ("lokal-n", "m/c")]);
    l.konfig.modellweg = modellweg_skript(&w, "printf '{\"bereit\":true}\\n'\nexec sleep 30");
    l.konfig.socket_ordner = w.clone();
    l.konfig.protokoll_ordner = w.clone();
    l.konfig.modellziele = vec![ziel("lokal-l"), ziel("lokal-n")];
    // The first route takes the socket m0; the program only reports readiness, so the test listens itself.
    let _hoerer = std::os::unix::net::UnixListener::bind(w.join("m0.sock")).expect("bind");
    let g = starten(&l).expect("start");
    assert_eq!(
        g.modellwege.len(),
        2,
        "cloud-o has no target and so no model path"
    );
    assert!(g.erreichbar(&l, "lokal-l"));
    assert!(
        !g.erreichbar(&l, "lokal-n"),
        "it started but nothing listens"
    );
    assert!(!g.erreichbar(&l, "cloud-o"), "no model path, no fallback");
    drop(g);
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn a_model_path_that_does_not_start_is_silent_and_the_chat_ends_with_the_error_and_no_other_route_answers()
 {
    let w = ordner();
    let mut l = lage(&[("lokal-l", "m/a"), ("cloud-k", "m/b")]);
    l.konfig.modellweg = w.join("gibt-es-nicht");
    l.konfig.socket_ordner = w.clone();
    l.konfig.protokoll_ordner = w.clone();
    l.konfig.modellziele = vec![ziel("lokal-l"), ziel("cloud-k")];
    let g = starten(&l).expect("start");
    assert_eq!(g.modellwege.len(), 2, "a stand-in for each");
    assert!(!g.erreichbar(&l, "lokal-l") && !g.erreichbar(&l, "cloud-k"));
    let a = Aufbau {
        suche: AttrappeSuche::neu(Ok(antwort(vec![], 0, 0))),
        schreibweg: Arc::new(AttrappeSchreibweg::default()),
        gespraech: g,
    };
    let (r, ev) = fuehren(&a, &l, &anfrage("lokal-l", None));
    assert_eq!(r, Ok(ChatEnde::Fehler));
    assert_eq!(namen(&ev), vec!["route", "fehler", "ende"]);
    assert_eq!(ev[1], Ereignis::Fehler(Fehlercode::ModellwegStumm));
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn a_registry_or_target_list_that_does_not_fit_is_an_invalid_configuration() {
    let mut doppelt = lage(&[("lokal-l", "m/a"), ("lokal-l", "m/b")]);
    doppelt.konfig.modellweg = "/nonexistent".into();
    assert_eq!(starten(&doppelt).err(), Some(Startfehler::KonfigUngueltig));
    let mut fremd = lage(&[("lokal-l", "m/a")]);
    fremd.konfig.modellziele = vec![ziel("cloud-o")];
    assert_eq!(
        starten(&fremd).err(),
        Some(Startfehler::KonfigUngueltig),
        "a target of a route not in the registry"
    );
    let mut zweimal = lage(&[("lokal-l", "m/a")]);
    zweimal.konfig.modellziele = vec![ziel("lokal-l"), ziel("lokal-l")];
    assert_eq!(starten(&zweimal).err(), Some(Startfehler::KonfigUngueltig));
    let leer = starten(&lage(&[])).expect("an empty registry is a start without a chat");
    assert!(leer.modellwege.is_empty());
}

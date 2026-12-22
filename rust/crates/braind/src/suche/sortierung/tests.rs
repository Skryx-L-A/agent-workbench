//! The cases of the LLM-Sortierung behind the gates (A138): a stand-in route records every request and answers with a fixed
//! order. The rights are the real rule R2 and R3 (`urteil_person`) over invented settings; every note is invented.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use datentor::person::{Leseeintrag, PersonEbene, Personen};
use datentor::{Art, Route};
use serde_json::{Value, json};

use super::{OFFEN_MAX, Sortierer, Sortierwahl, reihenfolge};
use crate::chat::Modellweg;
use crate::suche::testhilfe::{AttrappeProzess, AttrappeRechte, kunden, lage, sitzung, vorgabe};
use crate::suche::{Rohtreffer, Stufen, Suchprozess};
use crate::typen::Feldwert;
use crate::{Fehlercode, Frage, Lage, Sortiergrund, Sortierstand, SuchAntwort, Suche, Weise};

/// The route of the LLM-Sortierung: a cloud route that may see up to `intern`.
const ROUTE: &str = "cloud-s";
/// The marker of customer data in every note of customer K.
const MARKE_K: &str = "MARKE-KUNDE-K";
/// The marker of every note above the class of the route.
const MARKE_V: &str = "MARKE-VERTRAULICH";

/// What the stand-in route does with a request.
enum Verhalten {
    /// Answers with this text as the content of the message.
    Text(&'static str),
    /// Answers with an error of the model path.
    Fehler,
    /// Waits, then answers with the text.
    Spaet(Duration, &'static str),
}

/// A route that records every request as JSON text.
struct AttrappeRoute {
    route: String,
    verhalten: Verhalten,
    mitschnitt: Mutex<Vec<String>>,
}

impl AttrappeRoute {
    fn neu(verhalten: Verhalten) -> Arc<Self> {
        Arc::new(Self {
            route: ROUTE.to_owned(),
            verhalten,
            mitschnitt: Mutex::new(Vec::new()),
        })
    }

    fn aufrufe(&self) -> usize {
        self.mitschnitt.lock().expect("lock").len()
    }

    fn alles(&self) -> String {
        self.mitschnitt.lock().expect("lock").join("\n")
    }
}

fn antwort(text: &str) -> Value {
    json!({"choices": [{"message": {"role": "assistant", "content": text}}]})
}

impl Modellweg for AttrappeRoute {
    fn route(&self) -> &str {
        &self.route
    }

    fn rufe(&self, anfrage: &Value) -> Result<Value, Fehlercode> {
        self.mitschnitt
            .lock()
            .expect("lock")
            .push(anfrage.to_string());
        match &self.verhalten {
            Verhalten::Text(t) => Ok(antwort(t)),
            Verhalten::Fehler => Err(Fehlercode::ModellFehler),
            Verhalten::Spaet(d, t) => {
                std::thread::sleep(*d);
                Ok(antwort(t))
            }
        }
    }
}

const PERSON: &str = "ps_00000000000000000000000000000a01";

/// The settings of the tests: the routes of the stand-in settings and the cloud route `cloud-s` with class `intern`; the
/// person may read everything; the option is on with depth 30 and deadline 2000 ms, or off for `None`.
fn lage_mit(wahl: Option<Sortierwahl>) -> Lage {
    let mut l = lage(&[(ROUTE, "modell-s"), ("lokal-l", "modell-l")]);
    let mut routen = crate::suche::testhilfe::routen();
    routen.push(Route {
        schluessel: ROUTE.to_owned(),
        art: Art::Cloud,
        klasse: Some("intern".to_owned()),
    });
    l.vorgabe = vorgabe(routen, kunden());
    l.personen = Personen::neu(
        &l.vorgabe,
        vec![Leseeintrag {
            ebene: PersonEbene::Nutzer,
            wer: PERSON.to_owned(),
            klasse: "kundendaten".to_owned(),
        }],
    )
    .expect("valid read classes");
    l.sortierung = wahl;
    l
}

fn wahl(tiefe: usize, frist_ms: u64) -> Sortierwahl {
    Sortierwahl {
        route: ROUTE.to_owned(),
        tiefe,
        frist: Duration::from_millis(frist_ms),
    }
}

/// Rights with the real rule R2 and R3 for the settings `l`: every unit of the rooms `r-eins` and `r-zwei` passes R1.
fn rechte_echt(l: &Lage) -> Arc<AttrappeRechte> {
    let l2 = l.clone();
    let person = sitzung().person;
    Arc::new(
        AttrappeRechte::frei(Some("kundendaten")).mit_regel(Box::new(move |e, w| {
            Ok(crate::rechte::urteil_person(&l2, &person, e, w))
        })),
    )
}

/// A note of the own stock (class `intern`, no customer) with its marker in the excerpt.
fn eigen(pfad: &str) -> Rohtreffer {
    let mut t = crate::suche::testhilfe::roh("r-eins", pfad, Some("intern"), None);
    t.auszug = format!("Auszug {pfad} MARKE-EIGEN");
    t
}

/// A note of customer K in a project room, class `intern`, with the marker of K.
fn von_k(pfad: &str) -> Rohtreffer {
    let mut t = crate::suche::testhilfe::roh("r-eins", pfad, Some("intern"), Some("k-eins"));
    t.titel = format!("Titel {pfad} {MARKE_K}");
    t.auszug = format!("Auszug {pfad} {MARKE_K}");
    t
}

/// A note above the class of the route.
fn vertraulich(pfad: &str) -> Rohtreffer {
    let mut t = crate::suche::testhilfe::roh("r-eins", pfad, Some("vertraulich"), None);
    t.auszug = format!("Auszug {pfad} {MARKE_V}");
    t
}

fn stufen(l: &Lage, treffer: Vec<Rohtreffer>, route: &Arc<AttrappeRoute>) -> Stufen {
    let p = Arc::new(AttrappeProzess::mit("kundendaten", treffer));
    let w: Arc<dyn Modellweg> = route.clone();
    Stufen {
        rechte: rechte_echt(l),
        prozesse: vec![Box::new(p) as Box<dyn Suchprozess>],
        sortierer: Sortierer::default(),
    }
    .mit_sortierer(Sortierer::neu(vec![w]))
}

fn suchen(l: &Lage, s: &Stufen, weise: &Weise) -> SuchAntwort {
    let f = Frage {
        q: "Wie heisst die Frage?".to_owned(),
        k: 10,
        raeume: Vec::new(),
    };
    s.suchen(l, &sitzung(), &f, weise).expect("a search")
}

fn pfade(a: &SuchAntwort) -> Vec<&str> {
    a.treffer.iter().map(|t| t.pfad.as_str()).collect()
}

fn ohne(grund: Sortiergrund) -> Sortierstand {
    Sortierstand {
        sortiert: false,
        grund: Some(grund),
    }
}

const SORTIERT: Option<Sortierstand> = Some(Sortierstand {
    sortiert: true,
    grund: None,
});

fn vier_eigene() -> Vec<Rohtreffer> {
    vec![
        eigen("a1.md"),
        eigen("a2.md"),
        eigen("a3.md"),
        eigen("a4.md"),
    ]
}

// --- case 1: the own stock ----------------------------------------------------------------------------------------------

#[test]
fn case_1_the_own_stock_goes_to_the_route_and_the_list_follows_its_answer() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("3, 1, 4, 2"));
    let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
    assert_eq!(pfade(&a), ["a3.md", "a1.md", "a4.md", "a2.md"]);
    assert_eq!(a.sortierung, SORTIERT);
    assert_eq!(route.aufrufe(), 1);
    let m = route.alles();
    for p in ["a1.md", "a2.md", "a3.md", "a4.md"] {
        assert!(m.contains(&format!("Titel {p}")), "the title of {p}");
    }
    assert!(m.contains("Wie heisst die Frage?"));
    assert!(
        m.contains("[1] Titel: Titel a1.md") && m.contains("[4] Titel: Titel a4.md"),
        "numbered from 1"
    );
    assert!(m.contains("Nummern 1-4 in neuer Reihenfolge"));
    // only numbers, titles and excerpts: no room, no class, no customer field
    for fremd in ["r-eins", "intern", "kunde", "klasse"] {
        assert!(!m.contains(fremd), "{fremd} in the request");
    }
}

#[test]
fn the_route_sees_only_the_first_candidates_of_the_depth() {
    let l = lage_mit(Some(wahl(2, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1"));
    let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
    assert_eq!(pfade(&a), ["a2.md", "a1.md", "a3.md", "a4.md"]);
    let m = route.alles();
    assert!(m.contains("Titel a2.md") && !m.contains("Titel a3.md"));
}

// --- case 2: a project of customer K ------------------------------------------------------------------------------------

#[test]
fn case_2_a_project_of_customer_k_makes_no_call_and_sends_no_marker() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1, 3"));
    let treffer = vec![von_k("k1.md"), von_k("k2.md"), von_k("k3.md")];
    let a = suchen(&l, &stufen(&l, treffer, &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 0, "no call");
    assert_eq!(route.alles().matches(MARKE_K).count(), 0, "no marker of K");
    assert_eq!(
        pfade(&a),
        ["k1.md", "k2.md", "k3.md"],
        "the order of the mix"
    );
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::TorKunde)));
}

#[test]
fn a_mixed_list_with_one_note_of_k_makes_no_call() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1, 3"));
    let treffer = vec![eigen("a1.md"), von_k("k1.md"), eigen("a2.md")];
    let a = suchen(&l, &stufen(&l, treffer, &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 0);
    assert_eq!(route.alles().matches(MARKE_K).count(), 0);
    assert_eq!(pfade(&a), ["a1.md", "k1.md", "a2.md"]);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::TorKunde)));
}

#[test]
fn a_note_of_the_highest_class_without_a_customer_makes_no_call() {
    // A class the settings do not know never reaches the gate: R blocks it for the person already.
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1, 3"));
    let mut hoch = eigen("h.md");
    hoch.klasse = Feldwert::Text("kundendaten".to_owned());
    hoch.auszug = format!("Auszug h.md {MARKE_K}");
    let treffer = vec![eigen("a1.md"), hoch, eigen("a2.md")];
    let a = suchen(&l, &stufen(&l, treffer, &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 0);
    assert_eq!(route.alles().matches(MARKE_K).count(), 0);
    assert_eq!(pfade(&a), ["a1.md", "h.md", "a2.md"]);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::TorKunde)));
}

#[test]
fn a_chat_of_a_customer_makes_no_call() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1"));
    let weise = Weise::Chat {
        route: "lokal-l".to_owned(),
        kunde: Some("k-eins".to_owned()),
    };
    // customer K has a local route, so its stage must run beside the own stage
    let mut s = stufen(&l, vec![eigen("a1.md"), eigen("a2.md")], &route);
    s.prozesse.push(Box::new(Arc::new(AttrappeProzess::mit(
        "kundendaten:k-eins",
        Vec::new(),
    ))));
    let a = suchen(&l, &s, &weise);
    assert_eq!(route.aufrufe(), 0);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::TorKunde)));
}

// --- case 3: a fresh installation ----------------------------------------------------------------------------------------

#[test]
fn case_3_after_a_fresh_installation_the_option_is_off() {
    let pfad = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/einstellungen/erststart.json");
    let e = einstellungen::lesen(&std::fs::read(pfad).expect("the first start profile"))
        .expect("a valid file");
    assert_eq!(Sortierwahl::aus_einstellungen(&e), None);
    let l = lage_mit(None);
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1, 4, 3"));
    let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 0);
    assert_eq!(a.sortierung, None, "no field when the option is off");
    assert_eq!(pfade(&a), ["a1.md", "a2.md", "a3.md", "a4.md"]);
}

#[test]
fn the_switch_an_false_is_off_and_true_is_on() {
    let datei = |an: bool| {
        let mut d: Value = serde_json::from_slice(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../spec/einstellungen/erststart.json"),
            )
            .expect("file"),
        )
        .expect("JSON");
        let route = d["routen"][0]["schluessel"].clone();
        d["fassung"] = json!(3);
        d["llm_sortierung"] = json!({"an": an, "route": route, "tiefe": 20, "frist_ms": 4000});
        einstellungen::lesen(d.to_string().as_bytes()).expect("valid")
    };
    assert_eq!(Sortierwahl::aus_einstellungen(&datei(false)), None);
    let an = Sortierwahl::aus_einstellungen(&datei(true)).expect("on");
    assert_eq!((an.tiefe, an.frist), (20, Duration::from_millis(4000)));
}

// --- the gate of the route -----------------------------------------------------------------------------------------------

/// A note whose front matter the search cannot read comes with the empty class and the empty customer, if it comes at all: it is
/// no hit, no candidate of the route and no successor, neither in the browser nor in a chat.
#[test]
fn a_note_with_the_empty_class_is_no_hit_no_candidate_and_no_successor() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let mut fremd = crate::suche::testhilfe::roh("r-eins", "a/MARKE-KOPF.md", Some(""), Some(""));
    fremd.titel = "Titel MARKE-KOPF".to_owned();
    fremd.auszug = "Auszug MARKE-KOPF".to_owned();
    let mut alt = eigen("a/eins.md");
    alt.abgeloest_durch = vec![crate::suche::einheit_von(&fremd)];
    let route = AttrappeRoute::neu(Verhalten::Text("2,1"));
    let s = stufen(&l, vec![alt, fremd, eigen("a/zwei.md")], &route);
    for weise in [
        Weise::Lesen,
        Weise::Chat {
            route: "lokal-l".to_owned(),
            kunde: None,
        },
    ] {
        let a = suchen(&l, &s, &weise);
        assert_eq!(a.treffer.len(), 2, "{weise:?}");
        assert!(!format!("{a:?}").contains("MARKE-KOPF"), "{weise:?}: {a:?}");
    }
    assert!(route.aufrufe() > 0, "the own notes go to the route");
    assert!(!route.alles().contains("MARKE-KOPF"));
}

#[test]
fn a_note_above_the_class_of_the_route_keeps_its_place_and_is_never_sent() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("3, 2, 1"));
    let treffer = vec![
        eigen("a1.md"),
        vertraulich("v1.md"),
        eigen("a2.md"),
        eigen("a3.md"),
    ];
    let a = suchen(&l, &stufen(&l, treffer, &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 1);
    assert_eq!(route.alles().matches(MARKE_V).count(), 0);
    assert_eq!(pfade(&a), ["a3.md", "v1.md", "a2.md", "a1.md"]);
    assert_eq!(
        a.sortierung,
        Some(Sortierstand {
            sortiert: true,
            grund: Some(Sortiergrund::TorRoute)
        })
    );
}

#[test]
fn the_class_of_the_route_holds_even_when_r_lets_a_note_pass() {
    // rights that allow everything: the class rule of the route is the only guard here
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1"));
    let weg: Arc<dyn Modellweg> = route.clone();
    let prozess = Arc::new(AttrappeProzess::mit(
        "kundendaten",
        vec![eigen("a1.md"), vertraulich("v1.md"), eigen("a2.md")],
    ));
    let s = Stufen {
        rechte: Arc::new(AttrappeRechte::frei(Some("kundendaten"))),
        prozesse: vec![Box::new(prozess) as Box<dyn Suchprozess>],
        sortierer: Sortierer::neu(vec![weg]),
    };
    let a = suchen(&l, &s, &Weise::Lesen);
    assert_eq!(route.alles().matches(MARKE_V).count(), 0);
    assert_eq!(pfade(&a), ["a2.md", "v1.md", "a1.md"]);
}

#[test]
fn a_route_without_a_class_or_one_the_settings_do_not_know_sees_nothing() {
    for r in ["lokal-n", "fehlt"] {
        let mut l = lage_mit(Some(wahl(30, 2000)));
        if let Some(w) = l.sortierung.as_mut() {
            r.clone_into(&mut w.route);
        }
        l.konfig.chat_routen.push((r.to_owned(), "m".to_owned()));
        let route = Arc::new(AttrappeRoute {
            route: r.to_owned(),
            verhalten: Verhalten::Text("2, 1"),
            mitschnitt: Mutex::new(Vec::new()),
        });
        let a = suchen(
            &l,
            &stufen(&l, vec![eigen("a1.md"), eigen("a2.md")], &route),
            &Weise::Lesen,
        );
        assert_eq!(route.aufrufe(), 0, "{r}");
        assert_eq!(a.sortierung, Some(ohne(Sortiergrund::TorRoute)), "{r}");
    }
}

#[test]
fn the_floor_of_the_cloud_holds_at_a_cloud_route_of_the_highest_class() {
    // cloud-k may see every class, but R3 never gives a cloud route a note of the highest class; the customer gate catches the
    // same notes first, so this case asks R alone through `route_sieht` and the rights.
    let l = lage_mit(Some(wahl(30, 2000)));
    let e = super::super::einheit_von(&eigen("a.md"));
    let w = Weise::Chat {
        route: "cloud-k".to_owned(),
        kunde: None,
    };
    let person = sitzung().person;
    assert_eq!(
        crate::rechte::urteil_person(&l, &person, &e, &w),
        crate::Urteil::Frei
    );
    let mut hoch = e.clone();
    hoch.klasse = Feldwert::Text("kundendaten".to_owned());
    assert_eq!(
        crate::rechte::urteil_person(&l, &person, &hoch, &w),
        crate::Urteil::Gesperrt
    );
}

#[test]
fn a_note_that_r_blocks_for_the_route_keeps_its_place() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1"));
    let l2 = l.clone();
    let person = sitzung().person;
    let rechte = Arc::new(
        AttrappeRechte::frei(Some("kundendaten")).mit_regel(Box::new(move |e, weise| {
            if e.pfad == "b.md" && matches!(weise, Weise::Chat { .. }) {
                return Ok(crate::Urteil::Gesperrt);
            }
            Ok(crate::rechte::urteil_person(&l2, &person, e, weise))
        })),
    );
    let weg: Arc<dyn Modellweg> = route.clone();
    let mut blockiert = eigen("b.md");
    blockiert.auszug = "MARKE-B".to_owned();
    let prozess = Arc::new(AttrappeProzess::mit(
        "kundendaten",
        vec![eigen("a1.md"), blockiert, eigen("a2.md")],
    ));
    let s = Stufen {
        rechte,
        prozesse: vec![Box::new(prozess) as Box<dyn Suchprozess>],
        sortierer: Sortierer::neu(vec![weg]),
    };
    let a = suchen(&l, &s, &Weise::Lesen);
    assert_eq!(pfade(&a), ["a2.md", "b.md", "a1.md"]);
    assert_eq!(route.alles().matches("MARKE-B").count(), 0);
}

#[test]
fn fewer_than_two_candidates_make_no_call() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("1"));
    let a = suchen(&l, &stufen(&l, vec![eigen("a1.md")], &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 0);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::ZuWenige)));
}

#[test]
fn a_route_without_a_model_path_or_outside_the_registry_makes_no_call() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let andere = Arc::new(AttrappeRoute {
        route: "lokal-l".to_owned(),
        verhalten: Verhalten::Text("2, 1"),
        mitschnitt: Mutex::new(Vec::new()),
    });
    let a = suchen(&l, &stufen(&l, vier_eigene(), &andere), &Weise::Lesen);
    assert_eq!(andere.aufrufe(), 0);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::RouteFehlt)));

    let mut l = lage_mit(Some(wahl(30, 2000)));
    l.konfig.chat_routen.retain(|(r, _)| r != ROUTE);
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1, 4, 3"));
    let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 0);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::RouteFehlt)));
}

// --- deadline, error and invalid answers ------------------------------------------------------------------------------------

#[test]
fn past_the_deadline_the_list_keeps_the_order_of_the_mix() {
    let l = lage_mit(Some(wahl(30, 50)));
    let route = AttrappeRoute::neu(Verhalten::Spaet(Duration::from_millis(600), "4, 3, 2, 1"));
    let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
    assert_eq!(pfade(&a), ["a1.md", "a2.md", "a3.md", "a4.md"]);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::Frist)));
}

#[test]
fn an_error_of_the_route_keeps_the_order_of_the_mix() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Fehler);
    let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
    assert_eq!(route.aufrufe(), 1);
    assert_eq!(pfade(&a), ["a1.md", "a2.md", "a3.md", "a4.md"]);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::Fehler)));
}

#[test]
fn an_invalid_answer_keeps_the_order_of_the_mix() {
    for text in [
        "4, 4, 2, 1",
        "4, 3, 2",
        "4, 3, 2, 1, 5",
        "4, 3, 2, 0",
        "Die Reihenfolge: 4, 3, 2, 1",
        "4, 3, x, 2, 1",
        "",
    ] {
        let l = lage_mit(Some(wahl(30, 2000)));
        let route = AttrappeRoute::neu(Verhalten::Text(text));
        let a = suchen(&l, &stufen(&l, vier_eigene(), &route), &Weise::Lesen);
        assert_eq!(pfade(&a), ["a1.md", "a2.md", "a3.md", "a4.md"], "{text:?}");
        assert_eq!(
            a.sortierung,
            Some(ohne(Sortiergrund::AntwortUngueltig)),
            "{text:?}"
        );
    }
}

#[test]
fn an_answer_without_text_content_is_invalid() {
    struct Leer;
    impl Modellweg for Leer {
        fn route(&self) -> &str {
            ROUTE
        }
        fn rufe(&self, _a: &Value) -> Result<Value, Fehlercode> {
            Ok(json!({"choices": [{"message": {"content": null}}]}))
        }
    }
    let l = lage_mit(Some(wahl(30, 2000)));
    let p = Arc::new(AttrappeProzess::mit("kundendaten", vier_eigene()));
    let s = Stufen {
        rechte: rechte_echt(&l),
        prozesse: vec![Box::new(p) as Box<dyn Suchprozess>],
        sortierer: Sortierer::neu(vec![Arc::new(Leer)]),
    };
    let a = suchen(&l, &s, &Weise::Lesen);
    assert_eq!(a.sortierung, Some(ohne(Sortiergrund::AntwortUngueltig)));
}

#[test]
fn the_form_of_an_order() {
    assert_eq!(reihenfolge("3, 1, 2", 3), Some(vec![2, 0, 1]));
    assert_eq!(reihenfolge(" [3,1,2]. ", 3), Some(vec![2, 0, 1]));
    assert_eq!(reihenfolge("3 1\n2", 3), Some(vec![2, 0, 1]));
    for falsch in [
        "3, 1",
        "3, 1, 1",
        "3, 1, 2, 4",
        "0, 1, 2",
        "-1, 1, 2",
        "3; 1; 2",
        "+3, 1, 2",
        "3, 1, 2 x",
    ] {
        assert_eq!(reihenfolge(falsch, 3), None, "{falsch:?}");
    }
}

#[test]
fn too_many_open_calls_make_no_further_call_and_ended_calls_free_their_place() {
    let l = lage_mit(Some(wahl(30, 10)));
    let route = AttrappeRoute::neu(Verhalten::Spaet(Duration::from_millis(400), "2, 1"));
    let s = stufen(&l, vec![eigen("a1.md"), eigen("a2.md")], &route);
    for runde in 1..=2 {
        for _ in 0..OFFEN_MAX {
            assert_eq!(
                suchen(&l, &s, &Weise::Lesen).sortierung,
                Some(ohne(Sortiergrund::Frist)),
                "{runde}"
            );
        }
        let a = suchen(&l, &s, &Weise::Lesen);
        assert_eq!(a.sortierung, Some(ohne(Sortiergrund::Belegt)), "{runde}");
        assert_eq!(route.aufrufe(), OFFEN_MAX * runde);
        // every open call ends after 400 ms and frees its place, also the place a refused call held for a moment
        std::thread::sleep(Duration::from_millis(1500));
    }
}

#[test]
fn finished_calls_free_their_place() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("2, 1"));
    let s = stufen(&l, vec![eigen("a1.md"), eigen("a2.md")], &route);
    for _ in 0..(OFFEN_MAX * 3) {
        assert_eq!(suchen(&l, &s, &Weise::Lesen).sortierung, SORTIERT);
    }
}

#[test]
fn valid_notes_stand_before_demoted_ones_after_the_order_of_the_route() {
    let l = lage_mit(Some(wahl(30, 2000)));
    let route = AttrappeRoute::neu(Verhalten::Text("3, 1, 2"));
    let mut alt = eigen("a3.md");
    alt.status = "superseded".to_owned();
    let treffer = vec![eigen("a1.md"), eigen("a2.md"), alt];
    let a = suchen(&l, &stufen(&l, treffer, &route), &Weise::Lesen);
    assert_eq!(pfade(&a), ["a1.md", "a2.md", "a3.md"]);
    assert_eq!(a.sortierung, SORTIERT);
}

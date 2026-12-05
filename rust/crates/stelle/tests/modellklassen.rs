//! Stage 16a at the point with the entries of `modellklassen` (contract 6, section 4, "Stufe 16a an der Stelle"): the admin
//! widens the safe default on the level `firma`, a person never widens it, an input that carries entries is refused, and a
//! source that cannot be read blocks every start with a customer. The shell reads the source; here the core gets the
//! entries through `Zustand::mit_modellklassen` and `stelle::modellklassen::der_firma`.

use regelebenen::Stand;
use regelebenen::vorgabe;
use serde_json::{Map, Value, json};
use start::Modelleintrag;
use stelle::modellklassen::{Eintraege, Unlesbar};
use stelle::{Aufrufer, Ereignis, PrueferH1, Vorgang, Zustand, entscheide, laden};

const ARBEITSORDNER: &str = if cfg!(windows) {
    "C:\\srv\\beispiel\\projekt"
} else {
    "/srv/beispiel/projekt"
};

const LADEN: i64 = 1_795_179_540_000;
const KLASSEN: [&str; 3] = ["oeffentlich", "intern", "kundendaten"];
const GESPERRT: Result<(), String> = Err(String::new());

/// Settings with a cloud route of the highest class that the customer `k-frei` may use, with a release of contract 3, and a
/// local route of the highest class that the customer `k-lokal` may use.
fn einstellungen() -> String {
    json!({
        "fassung": 2, "klassen": KLASSEN, "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-kd", "art": "cloud", "klasse": "kundendaten", "netzziele": []},
                   {"schluessel": "lokal-kd", "art": "lokal", "klasse": "kundendaten",
                    "ziel": "http://127.0.0.1:11434/v1", "netzziele": []}],
        "kunden": [{"schluessel": "k-frei", "erlaubt": ["cloud-kd"], "verboten": []},
                   {"schluessel": "k-lokal", "erlaubt": ["lokal-kd"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": [{"route": "cloud-kd", "kunde": "k-frei"}]}
    })
    .to_string()
}

fn start(harness: &str, modell: &str, route: &str, kunde: Option<&str>) -> Value {
    let s = json!({"fassung": 1, "sitzung": "s-1", "harness": harness, "modell": modell, "route": route,
                   "kunde": kunde, "arbeitsordner": ARBEITSORDNER});
    json!({"start": {"text": s.to_string()}})
}

fn cloud(kunde: Option<&str>) -> Value {
    start("copilot", "claude-sonnet-5.5", "cloud-kd", kunde)
}

fn lokal(kunde: Option<&str>) -> Value {
    start("pi", "qwen3:8b", "lokal-kd", kunde)
}

/// `Ok(())` for `gestartet`, otherwise the code; [`GESPERRT`] stands for `start.kunde_route_gesperrt`.
fn starten(eintraege: Eintraege, eingabe: Value) -> Result<(), String> {
    let z: Zustand = laden(
        einstellungen().as_bytes(),
        LADEN,
        Box::new(PrueferH1::neu([1; 32])),
    )
    .expect("settings")
    .mit_modellklassen(eintraege);
    let ereignis = Ereignis {
        aufrufer: Aufrufer::Kern,
        vorgang: Vorgang::aus_name("sitzung.starten", eingabe).expect("operation"),
    };
    let a = entscheide(&z, &ereignis, LADEN + 1).antwort.json();
    if a["ergebnis"] == "gestartet" {
        return Ok(());
    }
    match a["code"].as_str() {
        Some("start.kunde_route_gesperrt") => GESPERRT,
        Some(c) => Err(c.to_owned()),
        None => Err(format!("answer {a}")),
    }
}

/// The company default with `werte` (only the level `firma` comes from it).
fn firmenvorgabe(werte: &Value) -> vorgabe::Firmenvorgabe {
    let inhalt = json!({"admins": ["konto-admin"], "leseklassen": [], "werte": werte});
    vorgabe::laden(inhalt.to_string().as_bytes()).expect("company default")
}

fn der_firma(werte: &Value) -> Eintraege {
    stelle::modellklassen::der_firma(&firmenvorgabe(werte), &klassen())
}

fn klassen() -> Vec<String> {
    KLASSEN.iter().map(|k| (*k).to_owned()).collect()
}

fn alle() -> Value {
    json!({"modellklassen": [{"anbieter": "copilot", "klassen": KLASSEN}]})
}

fn tief() -> Value {
    json!({"modellklassen": [{"anbieter": "copilot", "klassen": ["oeffentlich", "intern"]}]})
}

/// The entries of the level of a person `wer` on top of the company: the list the service checks for that person.
fn fuer_person(firma: &Value, person: &Value) -> Eintraege {
    let mut stand: Stand = firmenvorgabe(firma)
        .stand(klassen(), Vec::new(), regelebenen::Werte::default(), |_| {
            None
        })
        .expect("state");
    let ebene: Map<String, Value> = person.as_object().expect("object").clone();
    stand
        .werte
        .nutzer
        .insert("ps_00000000000000000000000000000c01".to_owned(), ebene);
    let liste =
        regelebenen::modellklassen::wirksam(&stand, Some("ps_00000000000000000000000000000c01"))
            .map_err(|_| Unlesbar)?;
    Ok(liste
        .into_iter()
        .map(|m| Modelleintrag {
            anbieter: m.anbieter,
            modell: m.modell,
            klassen: m.klassen,
            sichere_vorgabe: m.sichere_vorgabe,
        })
        .collect())
}

// Case 1 of the decision: the admin widens on the level `firma`, the start is allowed. Control: without the entry, and with
// an entry without the highest class, the same start is blocked; a start without a customer never asks the gate.
#[test]
fn der_admin_lockert_auf_der_ebene_firma() {
    assert_eq!(starten(der_firma(&alle()), cloud(Some("k-frei"))), Ok(()));
    assert_eq!(starten(Ok(Vec::new()), cloud(Some("k-frei"))), GESPERRT);
    assert_eq!(
        starten(der_firma(&json!({})), cloud(Some("k-frei"))),
        GESPERRT
    );
    assert_eq!(starten(der_firma(&tief()), cloud(Some("k-frei"))), GESPERRT);
    assert_eq!(starten(Ok(Vec::new()), cloud(None)), Ok(()));
    // the list of the company carries the highest class, not as the safe default
    let liste = der_firma(&alle()).expect("entries");
    assert_eq!(
        liste,
        vec![Modelleintrag {
            anbieter: "copilot".to_owned(),
            modell: None,
            klassen: klassen(),
            sichere_vorgabe: false,
        }]
    );
}

// Case 2: a person tries to widen. The point takes the level `firma` alone, so a value of the person never reaches it; the
// list the service checks for the person is narrowed by the company, so it never widens either.
#[test]
fn eine_person_lockert_nicht() {
    // the company narrows, the person names the highest class: blocked for the person and at the point
    assert_eq!(
        starten(fuer_person(&tief(), &alle()), cloud(Some("k-frei"))),
        GESPERRT
    );
    assert_eq!(starten(der_firma(&tief()), cloud(Some("k-frei"))), GESPERRT);
    // the company has no entry, the person names one: the entry keeps the safe default and blocks
    let person = fuer_person(&json!({}), &alle()).expect("entries");
    assert!(person.iter().all(|e| e.sichere_vorgabe), "{person:?}");
    assert_eq!(starten(Ok(person), cloud(Some("k-frei"))), GESPERRT);
    // the company widens, the person narrows: the person is blocked, the point allows (the service checks the person before)
    assert_eq!(
        starten(fuer_person(&alle(), &tief()), cloud(Some("k-frei"))),
        GESPERRT
    );
    assert_eq!(starten(der_firma(&alle()), cloud(Some("k-frei"))), Ok(()));
}

// Case 3: a forged input with entries. The input of `sitzung.starten` is closed: a field `modellklassen` makes it invalid,
// whatever the field says, and the state keeps its own entries.
#[test]
fn eine_gefaelschte_nutzlast_lockert_nicht() {
    let mit = |eingabe: Value, feld: Value| {
        let mut e = eingabe;
        e["modellklassen"] = feld;
        e
    };
    let gefaelscht = json!([{"anbieter": "copilot", "klassen": KLASSEN, "sichere_vorgabe": false}]);
    assert_eq!(
        starten(
            Ok(Vec::new()),
            mit(cloud(Some("k-frei")), gefaelscht.clone())
        ),
        Err("stelle.eingabe_ungueltig".to_owned())
    );
    assert_eq!(
        starten(der_firma(&alle()), mit(cloud(Some("k-frei")), gefaelscht)),
        Err("stelle.eingabe_ungueltig".to_owned())
    );
    // the field inside the start file is an unknown key of contract 1
    let mut datei: Value = serde_json::from_str(
        cloud(Some("k-frei"))["start"]["text"]
            .as_str()
            .expect("text"),
    )
    .expect("start");
    datei["modellklassen"] = json!([{"anbieter": "copilot", "klassen": KLASSEN}]);
    assert_eq!(
        starten(
            Ok(Vec::new()),
            json!({"start": {"text": datei.to_string()}})
        ),
        Err("start.schluessel_unbekannt".to_owned())
    );
}

// Case 4: a source that cannot be read blocks every start with a customer, also a local one that the safe default allows;
// a start without a customer stays allowed.
#[test]
fn eine_unlesbare_quelle_sperrt() {
    assert_eq!(starten(Ok(Vec::new()), lokal(Some("k-lokal"))), Ok(()));
    assert_eq!(starten(Err(Unlesbar), lokal(Some("k-lokal"))), GESPERRT);
    assert_eq!(starten(Err(Unlesbar), cloud(Some("k-frei"))), GESPERRT);
    assert_eq!(starten(Err(Unlesbar), cloud(None)), Ok(()));
    assert_eq!(starten(Err(Unlesbar), lokal(None)), Ok(()));
}

// Every value of the company default that is no valid state or no valid value of `modellklassen` is `Err` (fail closed).
#[test]
fn ein_ungueltiger_wert_ist_keine_quelle() {
    for werte in [
        json!({"modellklassen": [{"anbieter": "copilot", "klassen": ["geheim"]}]}),
        json!({"modellklassen": [{"anbieter": "copilot"}]}),
        json!({"modellklassen": "alle"}),
    ] {
        assert_eq!(der_firma(&werte), Err(Unlesbar), "{werte}");
    }
    // a class of the file that the settings do not know gives no state
    assert_eq!(
        stelle::modellklassen::der_firma(&firmenvorgabe(&alle()), &["oeffentlich".to_owned()]),
        Err(Unlesbar)
    );
}

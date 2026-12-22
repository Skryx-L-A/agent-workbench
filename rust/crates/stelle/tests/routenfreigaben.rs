//! Stage 16b at the point (contract 6, section 4, "Stufe 16b an der Stelle"; contract `regelebenen`, section 15.24): the route
//! releases per account of the company default. The shell reads the company default and the file of the identity service;
//! here the core gets them through `Zustand::mit_routenfreigaben`. No line names an account.

use serde_json::{Value, json};
use stelle::modellklassen::Unlesbar;
use stelle::routenfreigaben::{Regeln, Stand};
use stelle::{Aufrufer, Ereignis, PrueferH1, Vorgang, Zustand, entscheide, laden};

const ARBEITSORDNER: &str = if cfg!(windows) {
    "C:\\srv\\beispiel\\projekt"
} else {
    "/srv/beispiel/projekt"
};

const LADEN: i64 = 1_795_179_540_000;

fn einstellungen() -> String {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-i", "art": "cloud", "klasse": "intern", "netzziele": []},
                   {"schluessel": "lokal-kd", "art": "lokal", "klasse": "kundendaten",
                    "ziel": "http://127.0.0.1:11434/v1", "netzziele": []}],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
    .to_string()
}

fn start(route: &str, konto: Option<(&str, &str)>) -> Value {
    let (harness, modell) = if route == "cloud-i" {
        ("copilot", "claude-sonnet-5.5")
    } else {
        ("pi", "qwen3:8b")
    };
    let s = json!({"fassung": 1, "sitzung": "s-1", "harness": harness, "modell": modell, "route": route,
                   "kunde": null, "arbeitsordner": ARBEITSORDNER});
    let mut e = json!({"start": {"text": s.to_string()}});
    if let Some((name, id)) = konto {
        e["konto"] = json!(name);
        e["konto_id"] = json!(id);
    }
    e
}

fn regeln(freigaben: &Value) -> Box<Regeln> {
    let inhalt =
        json!({"admins": ["konto-admin"], "leseklassen": [], "routenfreigaben": freigaben});
    Box::new(Regeln {
        vorgabe: regelebenen::vorgabe::laden(inhalt.to_string().as_bytes())
            .expect("company default"),
        identitaet: None,
    })
}

/// `Ok(lines)` for `gestartet`, otherwise the code.
fn starten(stand: Stand, eingabe: Value) -> Result<String, String> {
    let z: Zustand = laden(
        einstellungen().as_bytes(),
        LADEN,
        Box::new(PrueferH1::neu([1; 32])),
    )
    .expect("settings")
    .mit_routenfreigaben(stand);
    let ereignis = Ereignis {
        aufrufer: Aufrufer::Kern,
        vorgang: Vorgang::aus_name("sitzung.starten", eingabe).expect("operation"),
    };
    let s = entscheide(&z, &ereignis, LADEN + 1);
    let zeilen = format!("{:?}", s.zeilen);
    let a = s.antwort.json();
    if a["ergebnis"] == "gestartet" {
        return Ok(zeilen);
    }
    assert!(
        !zeilen.contains("konto-"),
        "a line names an account: {zeilen}"
    );
    Err(a["code"].as_str().unwrap_or_default().to_owned())
}

const P: (&str, &str) = ("konto-p", "uid-1001");
const Q: (&str, &str) = ("konto-q", "uid-1002");
const NEIN: &str = "stelle.route_nicht_freigegeben";

#[test]
fn ohne_feld_jede_route() {
    assert!(starten(Ok(None), start("cloud-i", None)).is_ok());
    assert!(starten(Ok(None), start("cloud-i", Some(P))).is_ok());
}

#[test]
fn allowlist_je_konto() {
    let f =
        json!([{"route": "lokal-kd", "alle": true}, {"route": "cloud-i", "konten": ["konto-p"]}]);
    let zeilen = starten(Ok(Some(regeln(&f))), start("cloud-i", Some(P))).expect("released");
    assert!(
        !zeilen.contains("konto-p"),
        "a line names the account: {zeilen}"
    );
    assert_eq!(
        starten(Ok(Some(regeln(&f))), start("cloud-i", Some(Q))),
        Err(NEIN.to_owned())
    );
    assert_eq!(
        starten(Ok(Some(regeln(&f))), start("cloud-i", None)),
        Err(NEIN.to_owned())
    );
    assert!(starten(Ok(Some(regeln(&f))), start("lokal-kd", None)).is_ok());
    assert!(starten(Ok(Some(regeln(&f))), start("lokal-kd", Some(Q))).is_ok());
    let leer = json!([]);
    assert_eq!(
        starten(Ok(Some(regeln(&leer))), start("lokal-kd", Some(P))),
        Err(NEIN.to_owned())
    );
}

#[test]
fn unlesbare_vorgabe_sperrt_jeden_start() {
    assert_eq!(
        starten(Err(Unlesbar), start("lokal-kd", Some(P))),
        Err(NEIN.to_owned())
    );
    assert_eq!(
        starten(Err(Unlesbar), start("lokal-kd", None)),
        Err(NEIN.to_owned())
    );
}

#[test]
fn konto_braucht_beide_felder_in_der_form() {
    let mut nur_name = start("lokal-kd", None);
    nur_name["konto"] = json!("konto-p");
    assert_eq!(
        starten(Ok(None), nur_name),
        Err("stelle.eingabe_ungueltig".to_owned())
    );
    let mut nur_id = start("lokal-kd", None);
    nur_id["konto_id"] = json!("uid-1001");
    assert_eq!(
        starten(Ok(None), nur_id),
        Err("stelle.eingabe_ungueltig".to_owned())
    );
    assert_eq!(
        starten(Ok(None), start("lokal-kd", Some(("Konto-P", "uid-1001")))),
        Err("stelle.eingabe_ungueltig".to_owned())
    );
    assert_eq!(
        starten(Ok(None), start("lokal-kd", Some(("konto-p", "1001")))),
        Err("stelle.eingabe_ungueltig".to_owned())
    );
}

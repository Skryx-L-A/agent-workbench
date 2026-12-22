//! Contract 6, section 20 (addendum 18.12.2026): the signed slip for the holder in the answer of `mcp.einloesen`. The slip of
//! the valid run is the slip of the case `a-mcp-schein-der-stelle` of the holder (contract `halter`, section 12), which the
//! holder accepts; the four cases `s2x-schein-der-stelle-*` show what it refuses.

use formate::kette::sha256_hex;
use serde_json::{Value, json};

use crate::{
    Aufrufer, Ereignis, Ergebnis, Nachweispruefer, Scheinschluessel, Vorgang, Zustand, entscheide,
    laden,
};

const ARBEITSORDNER: &str = if cfg!(windows) {
    "C:\\srv\\beispiel\\projekt"
} else {
    "/srv/beispiel/projekt"
};

const FALL: &str = include_str!("../../../../spec/halter/faelle/a-mcp-schein-der-stelle.json");

/// `JETZT` of the cases of the holder.
const JETZT: i64 = 1_795_000_000_000;
const LADEN: i64 = JETZT - 600_000;
const PERSON: &str = "ps_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";

struct Echo;

impl Nachweispruefer for Echo {
    fn pruefe(&self, _herausforderung: &[u8], nachweis: &str) -> Result<String, ()> {
        Ok(nachweis.to_owned())
    }
}

/// The seed of the cases of the holder: sha256 over `halter-vertrag-beispiel-stelle` (a test key).
fn samen() -> [u8; 32] {
    let hex = sha256_hex(b"halter-vertrag-beispiel-stelle");
    let mut aus = [0u8; 32];
    for (i, b) in aus.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    aus
}

fn argumente() -> Value {
    json!({"id": "t-1", "status": "erledigt"})
}

fn gestartet(mit_schluessel: bool) -> Zustand {
    let datei = json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern",
                    "netzziele": [{"host": "api.beispiel.invalid", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
                                   "pfade": [{"methode": "GET", "pfad": "/modelle/*"}]}]}],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "mcp": {"tickets": {"inventar_freigegeben": true, "lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000,
                            "einloesefrist_ms": 30000}}
    });
    let mut z = laden(datei.to_string().as_bytes(), LADEN, Box::new(Echo)).expect("load");
    if mit_schluessel {
        z = z.mit_schein(Scheinschluessel::neu(samen(), [7; 32]));
    }
    let start = json!({"fassung": 1, "sitzung": "s-1", "harness": "claude", "modell": "m", "route": "cloud-beispiel",
                       "kunde": null, "arbeitsordner": ARBEITSORDNER});
    let r = schritt(
        &z,
        Aufrufer::Kern,
        "sitzung.starten",
        json!({"start": {"text": start.to_string()}}),
        LADEN,
    );
    assert_eq!(r.antwort.json()["ergebnis"], "gestartet");
    r.zustand
}

fn schritt(z: &Zustand, aufrufer: Aufrufer, vorgang: &str, eingabe: Value, jetzt: i64) -> Ergebnis {
    let ereignis = Ereignis {
        aufrufer,
        vorgang: Vorgang::aus_name(vorgang, eingabe).expect("known operation"),
    };
    entscheide(z, &ereignis, jetzt)
}

/// The state after the release of request 1 (asked 20 s, released 10 s before `JETZT`) and its identifier.
fn erteilt(mit_schluessel: bool) -> (Zustand, String) {
    let z = gestartet(mit_schluessel);
    let vorschau = format!("tickets update {}", argumente());
    let r = schritt(
        &z,
        Aufrufer::Hub,
        "mcp.anfragen",
        json!({"argumente": argumente(), "frist_ms": 60000, "person": PERSON, "server": "tickets", "sitzung": "s-1",
               "vorschau": vorschau, "werkzeug": "update"}),
        JETZT - 20_000,
    );
    assert_eq!(r.antwort.json()["ergebnis"], "offen");
    let kennung = r.antwort.json()["anfrage"]
        .as_str()
        .expect("identifier")
        .to_owned();
    let e = schritt(
        &r.zustand,
        Aufrufer::Mensch,
        "mcp.entscheiden",
        json!({"anfrage": kennung, "entscheidung": "erteilen", "nachweis": format!("ps_{}", "b2".repeat(16))}),
        JETZT - 10_000,
    );
    assert_eq!(e.antwort.json()["einloesen_bis_ms"], JETZT + 20_000);
    (e.zustand, kennung)
}

fn einloesen(z: &Zustand, kennung: &str, argumente: &Value, jetzt: i64) -> Ergebnis {
    schritt(
        z,
        Aufrufer::Hub,
        "mcp.einloesen",
        json!({"anfrage": kennung, "argumente": argumente, "server": "tickets", "werkzeug": "update"}),
        jetzt,
    )
}

#[test]
fn der_schein_der_stelle_ist_der_fall_des_halters() {
    let fall: Value = serde_json::from_str(FALL).expect("case");
    let aufruf: Value = serde_json::from_str(fall["text"].as_str().expect("text")).expect("call");
    // the call of the case is the call that was released here
    assert_eq!(aufruf["argumente"], argumente());
    assert_eq!(aufruf["person"], PERSON);
    assert_eq!(aufruf["lauf"], "s-1");
    assert_eq!(
        aufruf["vorschau_sha256"],
        sha256_hex(format!("tickets update {}", argumente()).as_bytes())
    );
    let (z, kennung) = erteilt(true);
    assert_eq!(kennung, format!("mf-{LADEN}-1"));
    let r = einloesen(&z, &kennung, &argumente(), JETZT - 5_000);
    let antwort = r.antwort.json();
    assert_eq!(antwort["ergebnis"], "eingeloest");
    assert_eq!(antwort["schein"], aufruf["schein"], "the slip of the case");
    let schluessel = Scheinschluessel::neu(samen(), [0; 32]);
    assert_eq!(
        fall["lage"]["kids"][schluessel.kid()],
        schluessel.oeffentlich_b64(),
        "the holder knows the public key under this kid"
    );
    // the slip never stands in a line
    for zeile in &r.zeilen {
        assert!(!format!("{zeile:?}").contains("signatur"), "{zeile:?}");
    }
}

#[test]
fn genau_einmal_und_nur_fuer_genau_diesen_aufruf() {
    let (z, kennung) = erteilt(true);
    let erst = einloesen(&z, &kennung, &argumente(), JETZT - 5_000);
    assert!(erst.antwort.json().get("schein").is_some());
    let zweit = einloesen(&erst.zustand, &kennung, &argumente(), JETZT - 4_000);
    assert_eq!(
        zweit.antwort.json(),
        json!({"ok": false, "code": "stelle.bereits_eingeloest", "grund": zweit.antwort.json()["grund"]})
    );
    let anders = einloesen(
        &z,
        &kennung,
        &json!({"id": "t-2", "status": "erledigt"}),
        JETZT - 5_000,
    );
    assert_eq!(anders.antwort.json()["code"], "stelle.digest_abweichend");
    assert!(anders.antwort.json().get("schein").is_none());
    let spaet = einloesen(&z, &kennung, &argumente(), JETZT + 20_000);
    assert_eq!(spaet.antwort.json()["code"], "stelle.anfrage_abgelaufen");
    assert!(spaet.antwort.json().get("schein").is_none());
}

#[test]
fn ohne_schluessel_kein_schein_und_die_antwort_bleibt_byte_gleich() {
    let (z, kennung) = erteilt(false);
    let r = einloesen(&z, &kennung, &argumente(), JETZT - 5_000);
    let antwort = r.antwort.json();
    assert_eq!(
        antwort,
        json!({"ok": true, "ergebnis": "eingeloest", "anfrage": kennung, "digest": antwort["digest"]})
    );
}

#[test]
fn einmal_haengt_am_salz_des_starts() {
    let a = Scheinschluessel::neu(samen(), [1; 32]);
    let b = Scheinschluessel::neu(samen(), [2; 32]);
    let digest = "0".repeat(64);
    let einmal = |s: &Scheinschluessel, anfrage: &str| {
        s.ausstellen(anfrage, &digest, "s-1", 1, 2).expect("slip")["daten"]["einmal"].clone()
    };
    assert_ne!(einmal(&a, "mf-1-1"), einmal(&b, "mf-1-1"));
    assert_ne!(einmal(&a, "mf-1-1"), einmal(&a, "mf-1-2"));
    assert_eq!(einmal(&a, "mf-1-1").as_str().map(str::len), Some(32));
    assert_eq!(a.kid(), b.kid());
}

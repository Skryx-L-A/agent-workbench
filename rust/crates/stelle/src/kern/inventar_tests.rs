//! Contract 6, section 21 (addendum 18.12.2026, requirements of the company to the MCP gateway): no request of the hub reaches
//! a server without the release of its inventory, of any class; `unumkehrbar` always waits for a human, also with the option
//! `freigabe` off; `mcp.offene` names the class.

use serde_json::{Value, json};

use crate::{Aufrufer, Ereignis, Ergebnis, Nachweispruefer, Vorgang, Zustand, entscheide, laden};

const ARBEITSORDNER: &str = if cfg!(windows) {
    "C:\\srv\\beispiel\\projekt"
} else {
    "/srv/beispiel/projekt"
};

const LADEN: i64 = 1_795_179_540_000;
const T0: i64 = LADEN + 60_000;

struct Echo;

impl Nachweispruefer for Echo {
    fn pruefe(&self, _herausforderung: &[u8], nachweis: &str) -> Result<String, ()> {
        Ok(nachweis.to_owned())
    }
}

/// `frei` with the inventory released, `gesperrt` without the field (default `false`), `aus` released with the option off.
fn gestartet() -> Zustand {
    let datei = json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern",
                    "netzziele": [{"host": "api.beispiel.invalid", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
                                   "pfade": [{"methode": "GET", "pfad": "/modelle/*"}]}]}],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "mcp": {
            "frei": {"inventar_freigegeben": true, "lesen": ["get"], "schreiben": ["update"], "umkehrbar": ["neu"]},
            "gesperrt": {"lesen": ["get"], "schreiben": ["update"], "umkehrbar": ["neu"]},
            "aus": {"inventar_freigegeben": true, "lesen": ["get"], "schreiben": ["update"], "umkehrbar": ["neu"],
                    "freigabe": false}
        }
    });
    let z = laden(datei.to_string().as_bytes(), LADEN, Box::new(Echo)).expect("load");
    let start = json!({"fassung": 1, "sitzung": "s-1", "harness": "claude", "modell": "m", "route": "cloud-beispiel",
                       "kunde": null, "arbeitsordner": ARBEITSORDNER});
    let r = schritt(
        &z,
        Aufrufer::Kern,
        "sitzung.starten",
        json!({"start": {"text": start.to_string()}}),
    );
    assert_eq!(r.antwort.json()["ergebnis"], "gestartet");
    r.zustand
}

fn schritt(z: &Zustand, aufrufer: Aufrufer, vorgang: &str, eingabe: Value) -> Ergebnis {
    let ereignis = Ereignis {
        aufrufer,
        vorgang: Vorgang::aus_name(vorgang, eingabe).expect("known operation"),
    };
    entscheide(z, &ereignis, T0)
}

fn anfragen(z: &Zustand, server: &str, werkzeug: &str) -> Ergebnis {
    schritt(
        z,
        Aufrufer::Hub,
        "mcp.anfragen",
        json!({"argumente": {"id": 1}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
               "server": server, "sitzung": "s-1", "vorschau": null, "werkzeug": werkzeug}),
    )
}

fn ergebnis(r: &Ergebnis) -> Value {
    let a = r.antwort.json();
    a.get("ergebnis")
        .cloned()
        .unwrap_or_else(|| a["code"].clone())
}

#[test]
fn ohne_inventarfreigabe_erreicht_kein_aufruf_den_server() {
    let z = gestartet();
    for werkzeug in ["get", "neu", "update", "unbekannt"] {
        let r = anfragen(&z, "gesperrt", werkzeug);
        assert_eq!(ergebnis(&r), "stelle.inventar_fehlt", "{werkzeug}");
        assert_eq!(
            r.antwort.json()["grund"],
            "Inventar des Servers nicht freigegeben"
        );
        assert_eq!(
            r.zustand.abbild(),
            z.abbild(),
            "{werkzeug}: nothing changes"
        );
    }
    assert_eq!(ergebnis(&anfragen(&z, "frei", "get")), "lesend");
    assert_eq!(ergebnis(&anfragen(&z, "frei", "neu")), "ohne_freigabe");
    assert_eq!(ergebnis(&anfragen(&z, "frei", "update")), "offen");
}

#[test]
fn unumkehrbar_wartet_auch_mit_der_option_aus_auf_einen_menschen() {
    let z = gestartet();
    for werkzeug in ["update", "unbekannt"] {
        assert_eq!(
            ergebnis(&anfragen(&z, "aus", werkzeug)),
            "offen",
            "{werkzeug}"
        );
    }
    // `umkehrbar` and `lesen` stay as before
    assert_eq!(ergebnis(&anfragen(&z, "aus", "neu")), "ohne_freigabe");
    assert_eq!(ergebnis(&anfragen(&z, "aus", "get")), "lesend");
}

#[test]
fn die_offenen_anfragen_nennen_die_klasse() {
    let z = gestartet();
    let r = anfragen(&z, "aus", "update");
    assert_eq!(ergebnis(&r), "offen");
    let o = schritt(&r.zustand, Aufrufer::Mensch, "mcp.offene", json!({}));
    let offene = o.antwort.json()["offene"].clone();
    assert_eq!(offene.as_array().map(Vec::len), Some(1));
    assert_eq!(offene[0]["klasse"], "unumkehrbar");
    assert_eq!(offene[0]["server"], "aus");
}

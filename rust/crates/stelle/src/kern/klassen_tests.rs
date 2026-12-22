//! Contract 6, section 19 (addendum 18.12.2026): three tool classes and the review date of a server, against the real list
//! of `tools/list` of the gateway of the company (contract `mcp-hub`, section 8). Contract 2 does not know the two new fields
//! yet (section 19.3), so the tests set them on the loaded state directly.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::einstellungen::{Klasse, Server, sperre_ab_ms};
use crate::{Aufrufer, Ereignis, Ergebnis, Nachweispruefer, Vorgang, Zustand, entscheide, laden};

const ARBEITSORDNER: &str = if cfg!(windows) {
    "C:\\srv\\beispiel\\projekt"
} else {
    "/srv/beispiel/projekt"
};

const INVENTAR: &str = include_str!("../../../../spec/mcp-hub/faelle/inventar-gateway.json");

/// 2026-12-18T00:00:00Z.
const TAG: i64 = 20_805 * 86_400_000;
const LADEN: i64 = TAG + 3_600_000;

struct Echo;

impl Nachweispruefer for Echo {
    fn pruefe(&self, _herausforderung: &[u8], nachweis: &str) -> Result<String, ()> {
        Ok(nachweis.to_owned())
    }
}

fn liste(inventar: &Value, schluessel: &str) -> BTreeSet<String> {
    inventar[schluessel]
        .as_array()
        .expect("list")
        .iter()
        .map(|w| w.as_str().expect("name").to_owned())
        .collect()
}

/// A state with the server `gateway` of the inventory: freigabe on, and the given review date.
fn gestartet(review_by: Option<&str>) -> Zustand {
    let inventar: Value = serde_json::from_str(INVENTAR).expect("inventory");
    let datei = json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern",
                    "netzziele": [{"host": "api.beispiel.invalid", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
                                   "pfade": [{"methode": "GET", "pfad": "/modelle/*"}]}]}],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "mcp": {"gateway": {"inventar_freigegeben": true, "lesen": inventar["lesen"], "schreiben": inventar["unumkehrbar"], "freigabe": true,
                            "frist_ms": 60000, "einloesefrist_ms": 30000}}
    });
    let mut z = laden(datei.to_string().as_bytes(), LADEN, Box::new(Echo)).expect("load");
    let server: &mut Server = z.einstellungen.mcp.get_mut("gateway").expect("gateway");
    server.umkehrbar = liste(&inventar, "umkehrbar");
    server.gesperrt_ab_ms = review_by.map(|d| sperre_ab_ms(d).expect("date"));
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

fn anfrage(werkzeug: &str) -> Value {
    json!({"argumente": {"q": "x"}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)), "server": "gateway",
           "sitzung": "s-1", "vorschau": null, "werkzeug": werkzeug})
}

fn ergebnis(r: &Ergebnis) -> String {
    let j = r.antwort.json();
    j["ergebnis"].as_str().map_or_else(
        || j["code"].as_str().unwrap_or_default().to_owned(),
        str::to_owned,
    )
}

#[test]
fn the_fourteen_tools_of_the_gateway_get_their_class_from_the_inventory_only() {
    let inventar: Value = serde_json::from_str(INVENTAR).expect("inventory");
    let lesen = liste(&inventar, "lesen");
    assert_eq!(lesen.len(), 13);
    assert_eq!(liste(&inventar, "umkehrbar").len(), 1);
    let z = gestartet(None);
    let server = &z.einstellungen.mcp["gateway"];
    for w in &lesen {
        assert_eq!(server.klasse(w), Klasse::Lesen, "{w}");
        let r = schritt(&z, Aufrufer::Hub, "mcp.anfragen", anfrage(w), LADEN + 1);
        assert_eq!(ergebnis(&r), "lesend", "{w}");
        assert!(r.zeilen.is_empty(), "{w}: no line for a reading tool");
    }
    // `annotations` say readOnlyHint false; the inventory says `umkehrbar`: no human, although the option is on
    assert_eq!(
        server.klasse("fachwissen_new_conversation"),
        Klasse::Umkehrbar
    );
    let r = schritt(
        &z,
        Aufrufer::Hub,
        "mcp.anfragen",
        anfrage("fachwissen_new_conversation"),
        LADEN + 1,
    );
    assert_eq!(ergebnis(&r), "ohne_freigabe");
    assert_eq!(r.zustand.zaehler, 1, "the request takes an identifier");
    let zeilen = r.zeilen_texte(formate::kette::NULL_HASH).expect("lines");
    assert_eq!(zeilen.len(), 1);
    assert!(
        zeilen[0].contains("\"ergebnis\":\"ohne_freigabe\""),
        "{}",
        zeilen[0]
    );
}

#[test]
fn a_new_name_after_an_unlock_of_the_admin_is_irreversible_until_it_is_listed() {
    let z = gestartet(None);
    for w in [
        "firma_jira_jira_create_issue",
        "firma_wiki_update_page",
        "gwdienst_status2",
        "GWDIENST_STATUS",
    ] {
        assert_eq!(
            z.einstellungen.mcp["gateway"].klasse(w),
            Klasse::Unumkehrbar,
            "{w}"
        );
        let r = schritt(&z, Aufrufer::Hub, "mcp.anfragen", anfrage(w), LADEN + 1);
        assert_eq!(ergebnis(&r), "offen", "{w}");
    }
}

#[test]
fn a_passed_review_date_locks_the_server_for_every_class() {
    // valid through the whole day 2026-12-18 (UTC)
    let z = gestartet(Some("2026-12-18"));
    let letzte_ms = TAG + 86_400_000 - 1;
    for w in [
        "gwdienst_status",
        "fachwissen_new_conversation",
        "firma_jira_jira_create_issue",
    ] {
        let r = schritt(&z, Aufrufer::Hub, "mcp.anfragen", anfrage(w), letzte_ms);
        assert_ne!(ergebnis(&r), "stelle.pruefdatum_abgelaufen", "{w}");
    }
    for w in [
        "gwdienst_status",
        "fachwissen_new_conversation",
        "firma_jira_jira_create_issue",
    ] {
        let r = schritt(&z, Aufrufer::Hub, "mcp.anfragen", anfrage(w), letzte_ms + 1);
        assert_eq!(ergebnis(&r), "stelle.pruefdatum_abgelaufen", "{w}");
        assert_eq!(r.zustand.zaehler, 0, "{w}: no identifier");
        let zeilen = r.zeilen_texte(formate::kette::NULL_HASH).expect("lines");
        assert_eq!(zeilen.len(), 1, "{w}");
        assert!(
            zeilen[0].contains("\"aktionsname\":\"vorgang.abgelehnt\"")
                && zeilen[0].contains("\"grund\":\"stelle.pruefdatum_abgelaufen\""),
            "{w}: {}",
            zeilen[0]
        );
    }
    // an unknown server stays unknown: the lock comes after stage 1
    let mut fremd = anfrage("gwdienst_status");
    fremd["server"] = json!("anderer");
    let r = schritt(&z, Aufrufer::Hub, "mcp.anfragen", fremd, letzte_ms + 1);
    assert_eq!(ergebnis(&r), "stelle.server_unbekannt");
}

#[test]
fn a_release_cannot_be_redeemed_once_the_review_date_has_passed() {
    let z = gestartet(Some("2026-12-18"));
    let w = "firma_jira_jira_create_issue";
    let spaet = TAG + 86_400_000 - 10_000;
    let offen = schritt(&z, Aufrufer::Hub, "mcp.anfragen", anfrage(w), spaet);
    assert_eq!(ergebnis(&offen), "offen");
    let kennung = offen.antwort.json()["anfrage"]
        .as_str()
        .expect("identifier")
        .to_owned();
    let erteilt = schritt(
        &offen.zustand,
        Aufrufer::Mensch,
        "mcp.entscheiden",
        json!({"anfrage": kennung, "entscheidung": "erteilen", "nachweis": format!("ps_{}2", "0".repeat(31))}),
        spaet + 1,
    );
    assert_eq!(ergebnis(&erteilt), "erteilt");
    let einloesen = |jetzt| {
        schritt(
            &erteilt.zustand,
            Aufrufer::Hub,
            "mcp.einloesen",
            json!({"anfrage": kennung, "argumente": {"q": "x"}, "server": "gateway", "werkzeug": w}),
            jetzt,
        )
    };
    assert_eq!(ergebnis(&einloesen(spaet + 2)), "eingeloest");
    let r = einloesen(TAG + 86_400_000);
    assert_eq!(ergebnis(&r), "stelle.pruefdatum_abgelaufen");
    assert_eq!(
        r.zustand.abbild()["anfragen"],
        erteilt.zustand.abbild()["anfragen"],
        "the release stays `erteilt`"
    );
}

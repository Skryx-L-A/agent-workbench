//! The JSON forms of the results, as the cases of the contract write them.

use serde_json::{Map, Number, Value, json};

use crate::abgleich::{self, Abgleich};
use crate::bewertung::{Bewertung, Qualitaet};
use crate::dokument::{self, Dokument, Skalar};
use crate::einstufen::{self, Einheit, Einstufung};
use crate::grenzen;
use crate::lesestand::{self, Unvollstaendig};
use crate::quellen::{Fehler, Quellendatei};
use crate::treffer::{self, Angenommen, FELD_QUALITAET};
use crate::vault::{self, Gelesen};
use crate::verbindung::Verbindung;

/// The unit as JSON.
#[must_use]
pub fn einheit(e: &Einheit) -> Value {
    json!({"datenklasse": e.datenklasse, "kunde": e.kunde})
}

/// The output of the check of a source file: exit code and the object.
#[must_use]
pub fn anmeldung(ergebnis: &Result<Quellendatei, Fehler>) -> (u8, Value) {
    match ergebnis {
        Ok(_) => (
            0,
            json!({"exit": 0, "gueltig": true, "grund": null, "quellen": []}),
        ),
        Err(Fehler::Unlesbar) => (
            3,
            json!({"exit": 3, "gueltig": false, "grund": "unlesbar", "quellen": []}),
        ),
        Err(Fehler::Ungueltig { grund, quellen }) => (
            5,
            json!({"exit": 5, "gueltig": false, "grund": grund.code(), "quellen": quellen}),
        ),
    }
}

/// The states of the connection as JSON.
#[must_use]
pub fn verbindung(v: &Verbindung) -> Value {
    let quellen: Map<String, Value> = v
        .quellen
        .iter()
        .map(|(s, x)| {
            let mut o = json!({"status": x.status.code(), "schreiben": x.schreiben});
            if let Some(t) = v.doppelt_von.get(s) {
                o["doppelt_von"] = json!(t);
            }
            (s.clone(), o)
        })
        .collect();
    json!({"quellen": quellen, "bereit": v.bereit})
}

/// The grading of a piece as JSON.
#[must_use]
pub fn einstufung(e: &Result<Einstufung, einstufen::Grund>) -> Value {
    match e {
        Ok(x) => json!({
            "ok": true,
            "einheit": einheit(&x.einheit),
            "herkunft": x.herkunft.code(),
            "bereich": x.bereich,
            "befunde": x.befunde.iter().map(|b| b.code()).collect::<Vec<_>>(),
            "schreiben": x.schreiben,
        }),
        Err(g) => json!({"ok": false, "grund": g.code()}),
    }
}

fn skalar(s: &Skalar) -> Value {
    match s {
        Skalar::Null => Value::Null,
        Skalar::Bool(b) => Value::Bool(*b),
        Skalar::Ganz(n) => Value::Number((*n).into()),
        Skalar::Bruch(f) => Number::from_f64(*f).map_or(Value::Null, Value::Number),
        Skalar::Text(t) => Value::String(t.clone()),
    }
}

/// The check of a prepared document as JSON.
#[must_use]
pub fn dokument_ergebnis(d: &Result<Dokument, dokument::Grund>) -> Value {
    match d {
        Ok(x) => {
            let kopf: Map<String, Value> =
                x.kopf.iter().map(|(k, v)| (k.clone(), skalar(v))).collect();
            json!({
                "ok": true,
                "kopf": kopf,
                "roh_sha256": x.roh_sha256,
                "inhalt_sha256": x.inhalt_sha256,
            })
        }
        Err(g) => json!({"ok": false, "grund": g.code()}),
    }
}

/// The status of a rating as JSON.
#[must_use]
pub fn bewertung(b: &Bewertung) -> Value {
    json!({"status": b.status, "grund": b.grund})
}

/// The quality of a hit as JSON: the main class and all findings.
#[must_use]
pub fn qualitaet(q: &Qualitaet) -> Value {
    json!({"klasse": q.klasse, "befunde": q.befunde})
}

/// The check of a hit as JSON.
#[must_use]
pub fn treffer(t: &Result<Angenommen, treffer::Grund>) -> Value {
    match t {
        Ok(x) => {
            let mut o = Map::new();
            o.insert("ok".into(), Value::Bool(true));
            o.insert("einheit".into(), einheit(&x.einheit));
            o.insert(
                "herkunft".into(),
                json!({
                    "quelle": x.quelle,
                    "art": x.art.code(),
                    "bereich": x.bereich,
                    "fundstelle": x.fundstelle.als_json(),
                }),
            );
            o.insert(
                FELD_QUALITAET.into(),
                x.qualitaet.as_ref().map_or(Value::Null, qualitaet),
            );
            Value::Object(o)
        }
        Err(g) => json!({"ok": false, "grund": g.code()}),
    }
}

/// The notes of a vault as JSON.
#[must_use]
pub fn vault(v: &Result<Gelesen, vault::Grund>) -> Value {
    match v {
        Ok(g) => {
            let dokumente: Vec<Value> = g
                .dokumente
                .iter()
                .map(|d| {
                    let mut herkunft =
                        json!({"quelle": d.quelle, "repo": d.repo, "pfad": d.pfad, "commit": d.commit});
                    if let Some(n) = d.zeilen {
                        herkunft["zeilen"] = json!([1, n]);
                    }
                    json!({
                        "herkunft": herkunft,
                        "einheit": einheit(&d.einheit),
                        "datenklasse_herkunft": d.datenklasse_herkunft.code(),
                        "bereich": d.bereich,
                        "befunde": d.befunde.iter().map(|b| b.code()).collect::<Vec<_>>(),
                    })
                })
                .collect();
            json!({"ok": true, "dokumente": dokumente, "ausgelassen": g.ausgelassen})
        }
        Err(x) => json!({"ok": false, "grund": x.code()}),
    }
}

/// The check of the results of reading as JSON: the incomplete sources, or the reason.
#[must_use]
pub fn lesen(l: &Result<Vec<Unvollstaendig>, lesestand::Grund>) -> Value {
    match l {
        Ok(liste) => {
            let liste: Vec<Value> = liste
                .iter()
                .map(|u| json!({"quelle": u.quelle, "gelesen": u.gelesen, "grund": u.grund.code()}))
                .collect();
            json!({"ok": true, "unvollstaendig": liste})
        }
        Err(g) => json!({"ok": false, "grund": g.code()}),
    }
}

/// The comparison of the contents as JSON.
#[must_use]
pub fn abgleich(a: &Result<Abgleich, abgleich::Grund>) -> Value {
    match a {
        Ok(x) => x.als_json(),
        Err(g) => json!({"ok": false, "grund": g.code()}),
    }
}

/// The effective limit per file as JSON.
#[must_use]
pub fn grenze(g: &Result<u64, grenzen::Grund>) -> Value {
    match g {
        Ok(n) => json!({"ok": true, "datei_max": n}),
        Err(g) => json!({"ok": false, "grund": g.code()}),
    }
}

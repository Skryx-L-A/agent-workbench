//! The JSON forms of the outputs (schema `rust/spec/uebergang/uebergang.schema.json`), the report and the log line.
//!
//! Report and log line carry no note path, no title, no text, no customer key and no folder outside the class file
//! (section 7). The builders take only counts, hashes and the folders of the class file.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::eingabe::Klassendatei;
use crate::pruefung::Pruefung;
use crate::rechnung::{BefundArt, Herkunft, Ordnerzeile, Rechnung, Stempel, naechster, ordner_von};

/// The step of a report or log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schritt {
    /// `apply`.
    Apply,
    /// `rollback`.
    Rollback,
}

impl Schritt {
    /// The word in the output.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Schritt::Apply => "apply",
            Schritt::Rollback => "rollback",
        }
    }
}

/// The report of one run (`bericht` of the schema).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bericht {
    /// The run number.
    pub lauf: u32,
    /// The step.
    pub schritt: Schritt,
    /// sha256 of class file, settings and old state (`None` when not given).
    pub eingaben: [Option<String>; 3],
    /// sha256 of the rule file after the step.
    pub regeln_sha256: Option<String>,
    /// sha256 of the stamps after the step.
    pub stand_sha256: Option<String>,
    /// Number of units.
    pub einheiten: usize,
    /// Units per folder class.
    pub je_klasse: BTreeMap<String, usize>,
    /// Units per origin: `zuordnung`, `ist-stand`, `vorgabe`.
    pub je_herkunft: [usize; 3],
    /// Units with a head class above the folder class.
    pub mit_kopfklasse: usize,
    /// Units with at least one customer.
    pub mit_kunde: usize,
    /// Findings per kind.
    pub befunde: BTreeMap<&'static str, usize>,
    /// Per folder of the class file: path, class, number of units.
    pub ordner: Vec<(String, String, usize)>,
    /// Number of folders with units and without entry.
    pub ordner_ohne_eintrag: usize,
    /// After the way back: the vault equals the manifest; `None` for `apply`.
    pub vault_gleich: Option<bool>,
}

impl Bericht {
    /// The report of an `apply` from its calculation; only the folders of the class file are named.
    #[must_use]
    pub fn aus_rechnung(
        lauf: u32,
        kd: &Klassendatei,
        eingaben: [Option<String>; 3],
        r: &Rechnung,
    ) -> Self {
        let mut je_klasse: BTreeMap<String, usize> = BTreeMap::new();
        let mut je_herkunft = [0_usize; 3];
        let mut mit_kopfklasse = 0;
        let mut mit_kunde = 0;
        let mut zahl_je_ordner: BTreeMap<&str, usize> =
            kd.ordner.keys().map(|k| (k.as_str(), 0)).collect();
        for s in &r.klassenstand.einheiten {
            *je_klasse.entry(s.geerbt.clone()).or_insert(0) += 1;
            je_herkunft[match s.herkunft {
                Herkunft::Zuordnung => 0,
                Herkunft::IstStand => 1,
                Herkunft::Vorgabe => 2,
            }] += 1;
            if s.klasse.is_some() {
                mit_kopfklasse += 1;
            }
            if !s.kunden.is_empty() {
                mit_kunde += 1;
            }
            if let Some(schluessel) = naechster(&kd.ordner, ordner_von(&s.rel))
                && let Some(zahl) = zahl_je_ordner.get_mut(schluessel)
            {
                *zahl += 1;
            }
        }
        let mut befunde: BTreeMap<&'static str, usize> = BTreeMap::new();
        for b in &r.befunde {
            *befunde.entry(b.art.code()).or_insert(0) += 1;
        }
        let ordner_ohne_eintrag = r
            .befunde
            .iter()
            .filter(|b| b.art == BefundArt::OhneEintrag)
            .count();
        let ordner = kd
            .ordner
            .iter()
            .map(|(pfad, eintrag)| {
                let klasse = r
                    .regeldatei
                    .ordner
                    .get(pfad)
                    .map_or_else(|| eintrag.klasse.clone(), |regel| regel.klasse.clone());
                let zahl = zahl_je_ordner.get(pfad.as_str()).copied().unwrap_or(0);
                (pfad.clone(), klasse, zahl)
            })
            .collect();
        Bericht {
            lauf,
            schritt: Schritt::Apply,
            eingaben,
            regeln_sha256: Some(formate::kette::sha256_hex(&r.regeldatei.bytes())),
            stand_sha256: Some(formate::kette::sha256_hex(&r.klassenstand.bytes())),
            einheiten: r.klassenstand.einheiten.len(),
            je_klasse,
            je_herkunft,
            mit_kopfklasse,
            mit_kunde,
            befunde,
            ordner,
            ordner_ohne_eintrag,
            vault_gleich: None,
        }
    }

    /// The report as a JSON object.
    #[must_use]
    pub fn als_json(&self) -> Value {
        let ordner: Vec<Value> = self
            .ordner
            .iter()
            .map(|(rel, klasse, zahl)| json!({"rel": rel, "klasse": klasse, "einheiten": zahl}))
            .collect();
        json!({
            "fassung": 1,
            "lauf": self.lauf,
            "schritt": self.schritt.text(),
            "eingaben": {
                "klassen_sha256": self.eingaben[0],
                "vorgabe_sha256": self.eingaben[1],
                "ist_sha256": self.eingaben[2],
            },
            "regeln_sha256": self.regeln_sha256,
            "stand_sha256": self.stand_sha256,
            "einheiten": self.einheiten,
            "je_klasse": self.je_klasse,
            "je_herkunft": {
                "zuordnung": self.je_herkunft[0],
                "ist-stand": self.je_herkunft[1],
                "vorgabe": self.je_herkunft[2],
            },
            "mit_kopfklasse": self.mit_kopfklasse,
            "mit_kunde": self.mit_kunde,
            "befunde": self.befunde,
            "ordner": ordner,
            "ordner_ohne_eintrag": self.ordner_ohne_eintrag,
            "vault_gleich": self.vault_gleich,
        })
    }

    /// The bytes of the report file: RFC 8785, then `\n`.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        json_bytes(&self.als_json())
    }
}

/// The report of the way back: the report of the run it takes back with the step, the hashes after the step and
/// `vault_gleich` replaced. Without the report of that run (it was never finished) every count is zero.
#[must_use]
pub fn rueckweg_bericht(
    alt: Option<&Value>,
    lauf: u32,
    regeln_sha256: Option<&str>,
    stand_sha256: Option<&str>,
    vault_gleich: bool,
) -> Value {
    let mut wert = match alt {
        Some(w) if w.is_object() => w.clone(),
        _ => {
            let leer = Bericht {
                lauf,
                schritt: Schritt::Rollback,
                eingaben: [None, None, None],
                regeln_sha256: None,
                stand_sha256: None,
                einheiten: 0,
                je_klasse: BTreeMap::new(),
                je_herkunft: [0; 3],
                mit_kopfklasse: 0,
                mit_kunde: 0,
                befunde: BTreeMap::new(),
                ordner: Vec::new(),
                ordner_ohne_eintrag: 0,
                vault_gleich: None,
            };
            leer.als_json()
        }
    };
    wert["lauf"] = json!(lauf);
    wert["schritt"] = json!(Schritt::Rollback.text());
    wert["regeln_sha256"] = json!(regeln_sha256);
    wert["stand_sha256"] = json!(stand_sha256);
    wert["vault_gleich"] = json!(vault_gleich);
    wert
}

/// The number of units and the number of findings of a report object (for the log line).
#[must_use]
pub fn bericht_zahlen(bericht: &Value) -> (usize, usize) {
    let einheiten = bericht
        .get("einheiten")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0);
    let befunde = bericht
        .get("befunde")
        .and_then(Value::as_object)
        .map_or(0, |m| {
            m.values()
                .filter_map(Value::as_u64)
                .filter_map(|n| usize::try_from(n).ok())
                .sum()
        });
    (einheiten, befunde)
}

/// The log line of one step (`protokollzeile` of the schema); time and chain come from contract 5.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Protokollzeile {
    /// The step.
    pub schritt: Schritt,
    /// The run number.
    pub lauf: u32,
    /// sha256 of the class file.
    pub klassen_sha256: Option<String>,
    /// sha256 of the rule file after the step.
    pub regeln_sha256: Option<String>,
    /// sha256 of the stamps after the step.
    pub stand_sha256: Option<String>,
    /// sha256 of the report.
    pub bericht_sha256: String,
    /// Number of units.
    pub einheiten: usize,
    /// Number of findings.
    pub befunde: usize,
}

impl Protokollzeile {
    /// The line as a JSON object.
    #[must_use]
    pub fn als_json(&self) -> Value {
        json!({
            "art": "uebergang",
            "schritt": self.schritt.text(),
            "lauf": self.lauf,
            "klassen_sha256": self.klassen_sha256,
            "regeln_sha256": self.regeln_sha256,
            "stand_sha256": self.stand_sha256,
            "bericht_sha256": self.bericht_sha256,
            "einheiten": self.einheiten,
            "befunde": self.befunde,
        })
    }

    /// The bytes of the line: RFC 8785, then `\n`.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        json_bytes(&self.als_json())
    }
}

/// The bytes of a JSON value in the form of every file of the contract: RFC 8785, then `\n`.
#[must_use]
pub fn json_bytes(wert: &Value) -> Vec<u8> {
    let mut text = formate::kette::kanonisch(wert).unwrap_or_else(|_| wert.to_string());
    text.push('\n');
    text.into_bytes()
}

/// The word of an origin in the output.
fn herkunft_text(h: Herkunft) -> &'static str {
    match h {
        Herkunft::Zuordnung => "zuordnung",
        Herkunft::IstStand => "ist-stand",
        Herkunft::Vorgabe => "vorgabe",
    }
}

/// One folder line as JSON.
fn ordner_json(o: &Ordnerzeile) -> Value {
    json!({
        "rel": o.rel,
        "klasse": o.klasse,
        "kunden": o.kunden,
        "herkunft": herkunft_text(o.herkunft),
        "ist": o.ist,
    })
}

/// One stamp as JSON.
fn stempel_json(s: &Stempel) -> Value {
    json!({
        "rel": s.rel,
        "sha256": s.sha256,
        "geerbt": s.geerbt,
        "klasse": s.klasse,
        "kunden": s.kunden,
        "herkunft": herkunft_text(s.herkunft),
    })
}

/// One file of `plan` and `apply`: path as given, sha256 before (`None`: missing) and after.
pub type DateiZeile = (String, Option<String>, String);

/// The output of `plan` and `apply` (`plan_ausgabe`).
#[must_use]
pub fn plan_ausgabe(
    r: &Rechnung,
    geaendert: bool,
    angewendet: bool,
    dateien: &[DateiZeile],
) -> Value {
    let ordner: Vec<Value> = r.ordner.iter().map(ordner_json).collect();
    let einheiten: Vec<Value> = r.klassenstand.einheiten.iter().map(stempel_json).collect();
    let befunde: Vec<Value> = r
        .befunde
        .iter()
        .map(|b| json!({"art": b.art.code(), "rel": b.rel}))
        .collect();
    let dateien: Vec<Value> = dateien
        .iter()
        .map(|(pfad, vorher, nachher)| json!({"pfad": pfad, "vorher": vorher, "nachher": nachher}))
        .collect();
    json!({
        "geaendert": geaendert,
        "angewendet": angewendet,
        "regeln_sha256": formate::kette::sha256_hex(&r.regeldatei.bytes()),
        "stand_sha256": formate::kette::sha256_hex(&r.klassenstand.bytes()),
        "ordner": ordner,
        "einheiten": einheiten,
        "befunde": befunde,
        "dateien": dateien,
    })
}

/// The output of `check` (`check_ausgabe`).
#[must_use]
pub fn check_ausgabe(p: &Pruefung, journal: &str) -> Value {
    json!({
        "ok": p.gruen() && journal == "fertig",
        "stand_passt": p.stand_passt,
        "journal": journal,
        "fehlend": p.fehlend,
        "zusaetzlich": p.zusaetzlich,
        "geaendert": p.geaendert,
        "klasse_abweichend": p.klasse_abweichend,
        "unter_ist": p.unter_ist,
    })
}

/// The output of `rollback` (`rollback_ausgabe`).
#[must_use]
pub fn rollback_ausgabe(
    wiederhergestellt: &[(String, Option<String>)],
    vault_abweichend: &[String],
) -> Value {
    let liste: Vec<Value> = wiederhergestellt
        .iter()
        .map(|(pfad, nach)| json!({"pfad": pfad, "nach": nach}))
        .collect();
    json!({
        "geaendert": !wiederhergestellt.is_empty(),
        "wiederhergestellt": liste,
        "vault_gleich": vault_abweichend.is_empty(),
        "vault_abweichend": vault_abweichend,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protokollzeile_hat_genau_die_felder_des_schemas() {
        let z = Protokollzeile {
            schritt: Schritt::Apply,
            lauf: 3,
            klassen_sha256: Some("a".repeat(64)),
            regeln_sha256: None,
            stand_sha256: None,
            bericht_sha256: "b".repeat(64),
            einheiten: 4,
            befunde: 1,
        };
        let w = z.als_json();
        let schluessel: std::collections::BTreeSet<&str> = w
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        let soll: std::collections::BTreeSet<&str> = [
            "art",
            "schritt",
            "lauf",
            "klassen_sha256",
            "regeln_sha256",
            "stand_sha256",
            "bericht_sha256",
            "einheiten",
            "befunde",
        ]
        .into_iter()
        .collect();
        assert_eq!(schluessel, soll);
        assert!(z.bytes().ends_with(b"}\n"));
    }

    #[test]
    fn rueckweg_bericht_ohne_alten_bericht_zaehlt_null() {
        let w = rueckweg_bericht(None, 2, None, Some("c".repeat(64).as_str()), true);
        assert_eq!(w["schritt"], "rollback");
        assert_eq!(w["lauf"], 2);
        assert_eq!(w["vault_gleich"], true);
        assert_eq!(w["regeln_sha256"], Value::Null);
        assert_eq!(bericht_zahlen(&w), (0, 0));
    }

    #[test]
    fn rueckweg_bericht_nimmt_die_zahlen_des_alten_berichts() {
        let alt = json!({"einheiten": 7, "befunde": {"ohne-eintrag": 2, "kopf-niedriger": 1}, "schritt": "apply",
                         "vault_gleich": null, "lauf": 1, "regeln_sha256": null, "stand_sha256": null});
        let w = rueckweg_bericht(Some(&alt), 1, None, None, false);
        assert_eq!(bericht_zahlen(&w), (7, 3));
        assert_eq!(w["schritt"], "rollback");
        assert_eq!(w["vault_gleich"], false);
    }

    #[test]
    fn rollback_ausgabe_fasst_die_listen_zusammen() {
        let w = rollback_ausgabe(&[("r".to_owned(), None)], &["a.md".to_owned()]);
        assert_eq!(w["geaendert"], true);
        assert_eq!(w["vault_gleich"], false);
        assert_eq!(w["wiederhergestellt"][0]["nach"], Value::Null);
        let leer = rollback_ausgabe(&[], &[]);
        assert_eq!(leer["geaendert"], false);
        assert_eq!(leer["vault_gleich"], true);
    }
}

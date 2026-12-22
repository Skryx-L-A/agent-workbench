//! The visible cases of the contract `kosten-auswertung` (`rust/spec/kosten-auswertung/faelle/`), run against the pure
//! core with an environment built from each case (contract section 12).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use kosten::kern::{Budget, Einstellung, Kettenfehler, Umgebung, Ziel, lauf};
use serde_json::{Value, json};

/// Every case file of the folder; a new file must be named here, so none is skipped.
const DATEIEN: [&str; 34] = [
    "an-summen",
    "andere-zeilen",
    "anschluss-an",
    "anschluss-aus",
    "anschluss-fehlt",
    "anschluss-wert-ungueltig",
    "aufruf-fehler",
    "aufrufe-liste",
    "aus-vor-export",
    "aus-vorgabe",
    "budget-kunde",
    "budget-monat-gleich",
    "budget-monatswechsel",
    "budget-ohne-preise",
    "budget-projekt-genau-grenze",
    "budget-projekt-ueberschritten",
    "budget-startlast-zaehlt",
    "budget-status-kunde-monate",
    "budget-status-ueberschritten-luecke",
    "budget-status-unvollstaendig",
    "budget-status-vollstaendig",
    "budget-status-zaehler-getrennt",
    "budget-warnung-einmal",
    "einheit-angleichen",
    "einheit-grenze-angleichen",
    "export-betrag",
    "export-csv",
    "export-vorhanden",
    "kette-bruch",
    "protokoll-fehlt",
    "vorgabe-fehler",
    "waehrung-gemischt",
    "zeile-form",
    "zeitraum-filter",
];

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/kosten-auswertung/faelle")
}

fn lade(name: &str) -> Value {
    let text = fs::read_to_string(ordner().join(format!("{name}.json"))).expect("Falldatei lesbar");
    serde_json::from_str(&text).expect("Falldatei ist JSON")
}

fn text(v: &Value) -> String {
    v.as_str().expect("Text").to_owned()
}

/// The setting of a case, or the code of the loader in `vorgabe_fehler`. With `firmenvorgabe` the setting comes through the
/// connection itself: the content of the file through H4 (`regelebenen::vorgabe::laden`) and [`kosten::anschluss::abbilden`];
/// `null` is a missing file.
fn einstellung(fall: &Value) -> Result<Einstellung, String> {
    let e = &fall["einstellung"];
    if let Some(code) = e.get("vorgabe_fehler") {
        return Err(text(code));
    }
    if let Some(inhalt) = e.get("firmenvorgabe") {
        let gelesen = match inhalt {
            Value::Null => Ok(None),
            _ => regelebenen::vorgabe::laden(inhalt.to_string().as_bytes()).map(Some),
        };
        return kosten::anschluss::abbilden(gelesen);
    }
    let budgets = e["budgets"]
        .as_array()
        .expect("budgets")
        .iter()
        .map(|b| Budget {
            ziel: match (b.get("projekt"), b.get("kunde")) {
                (Some(p), None) => Ziel::Projekt(text(p)),
                (None, Some(k)) => Ziel::Kunde(text(k)),
                _ => panic!("Budget mit genau einem Ziel"),
            },
            grenze: b["grenze"].as_u64().expect("grenze"),
        })
        .collect();
    let kunden: BTreeMap<String, String> = e["kunden"]
        .as_object()
        .expect("kunden")
        .iter()
        .map(|(p, k)| (p.clone(), text(k)))
        .collect();
    Ok(Einstellung {
        an: e["an"].as_bool().expect("an"),
        budgets,
        kunden,
        waehrung: e["waehrung"].as_str().map(str::to_owned),
        einheit: e["einheit"]
            .as_u64()
            .map(|x| u32::try_from(x).expect("einheit")),
    })
}

/// The environment of one case.
struct Fall {
    einstellung: Result<Einstellung, String>,
    kette: Value,
    zeilen: Vec<(String, u64, Value)>,
    export_vorhanden: bool,
    geschrieben: Option<String>,
    kette_gelesen: bool,
}

impl Umgebung for Fall {
    fn einstellung(&mut self) -> Result<Einstellung, String> {
        self.einstellung.clone()
    }

    fn export_vorhanden(&mut self, pfad: &str) -> bool {
        assert_eq!(pfad, "@export");
        self.export_vorhanden
    }

    fn kette(
        &mut self,
        ordner: &str,
        sicht: &mut dyn FnMut(&str, u64, &Value),
    ) -> Result<(), Kettenfehler> {
        assert_eq!(ordner, "@@");
        self.kette_gelesen = true;
        if self.kette.get("protokoll_fehlt") == Some(&json!(true)) {
            return Err(Kettenfehler::OrdnerFehlt);
        }
        for (datei, nummer, wert) in &self.zeilen {
            sicht(datei, *nummer, wert);
        }
        if self.kette["ok"] == json!(true) {
            Ok(())
        } else {
            let b = &self.kette["bruch"];
            Err(Kettenfehler::Bruch {
                datei: text(&b["datei"]),
                grund: text(&b["grund"]),
                zeile: b["zeile"].as_u64(),
            })
        }
    }

    fn export_schreiben(&mut self, pfad: &str, inhalt: &str) -> bool {
        assert_eq!(pfad, "@export");
        assert!(!self.export_vorhanden, "Export ueber eine vorhandene Datei");
        self.geschrieben = Some(inhalt.to_owned());
        true
    }
}

fn zeilen(liste: &Value) -> Vec<(String, u64, Value)> {
    liste
        .as_array()
        .expect("zeilen")
        .iter()
        .map(|z| {
            (
                text(&z["datei"]),
                z["zeile"].as_u64().expect("zeile"),
                z["wert"].clone(),
            )
        })
        .collect()
}

fn args(aufruf: &Value) -> Vec<String> {
    aufruf
        .as_array()
        .expect("aufruf")
        .iter()
        .map(text)
        .collect()
}

/// Runs one case and compares exit, stdout, stderr and export.
fn pruefe(
    name: &str,
    fall: &Value,
    zeilen: Vec<(String, u64, Value)>,
    aufruf: &Value,
    erwartet: &Value,
) {
    let mut umgebung = Fall {
        einstellung: einstellung(fall),
        kette: fall["kette"].clone(),
        zeilen,
        export_vorhanden: fall["export_vorhanden"] == json!(true),
        geschrieben: None,
        kette_gelesen: false,
    };
    let aus = lauf(&args(aufruf), &mut umgebung);
    let exit = erwartet["exit"].as_u64().expect("exit");
    assert_eq!(
        u64::from(aus.exit),
        exit,
        "{name}: exit, stdout {}",
        aus.stdout
    );
    if exit == 64 {
        assert_eq!(aus.stderr, "ka.aufruf\n", "{name}");
    } else {
        assert_eq!(aus.stderr, "", "{name}");
    }
    if exit == 2 || exit == 64 || exit == 78 {
        assert!(!umgebung.kette_gelesen, "{name}: die Kette wurde gelesen");
    }
    if erwartet.get("stdout_leer") == Some(&json!(true)) {
        assert_eq!(aus.stdout, "", "{name}");
    }
    if let Some(soll) = erwartet.get("stdout_zeilen") {
        let ist: Vec<String> = aus.stdout.lines().map(str::to_owned).collect();
        let soll: Vec<String> = soll
            .as_array()
            .expect("stdout_zeilen")
            .iter()
            .map(|v| formate::kette::kanonisch(v).expect("kanonisch"))
            .collect();
        assert_eq!(ist, soll, "{name}");
        assert!(aus.stdout.ends_with('\n'), "{name}");
    }
    if let Some(soll) = erwartet.get("stdout") {
        assert!(
            aus.stdout.ends_with('\n') && aus.stdout.matches('\n').count() == 1,
            "{name}: eine Zeile"
        );
        let ist: Value = serde_json::from_str(&aus.stdout).expect("stdout ist JSON");
        assert_eq!(
            formate::kette::kanonisch(&ist).expect("kanonisch") + "\n",
            aus.stdout,
            "{name}: RFC 8785"
        );
        match erwartet.get("felder") {
            None => assert_eq!(&ist, soll, "{name}"),
            Some(felder) => {
                for feld in felder.as_array().expect("felder") {
                    let f = text(feld);
                    assert_eq!(ist.get(&f), soll.get(&f), "{name}: Feld {f}");
                }
            }
        }
    }
    match erwartet.get("export") {
        None | Some(Value::Null) => assert_eq!(umgebung.geschrieben, None, "{name}: Export"),
        Some(Value::String(t)) if t == "alt" => {
            assert_eq!(umgebung.geschrieben, None, "{name}: Export");
        }
        Some(Value::String(t)) => assert_eq!(
            umgebung.geschrieben.as_deref(),
            Some(t.as_str()),
            "{name}: Export"
        ),
        Some(_) => panic!("{name}: export"),
    }
}

#[test]
fn ordner_hat_genau_die_genannten_faelle() {
    let mut namen: Vec<String> = fs::read_dir(ordner())
        .expect("Ordner der Faelle")
        .map(|e| e.expect("Eintrag").file_name().into_string().expect("Name"))
        // the cases of the watch in operation (section 15.8) are named and run by tests/betrieb.rs
        .filter(|n| !n.starts_with("betrieb-"))
        .collect();
    namen.sort();
    let soll: Vec<String> = DATEIEN.iter().map(|n| format!("{n}.json")).collect();
    assert_eq!(namen, soll);
}

/// "No second calculation" (contract section 15.8, Gleichlauf): every case of the command with exit 0, a whole chain and
/// at least one budget runs also through the core of the watch, with the window of the call. The warnings are the same
/// in budget, month, file, line and time; `summe` and `grenze` of the watch are those of the command times 10^(9-E).
#[test]
fn gleichlauf_befehl_und_wache() {
    use kosten::kern::aufruf::Monat;
    use kosten::kern::betrieb::Wachkern;

    let mut verglichen = 0;
    let mut mit_warnung = 0;
    for name in DATEIEN {
        let fall = lade(name);
        if fall.get("varianten").is_some()
            || fall["erwartet"]["exit"] != json!(0)
            || fall["aufruf"][0] != json!("auswertung")
            || fall["kette"]["ok"] != json!(true)
        {
            continue;
        }
        let Ok(e) = einstellung(&fall) else {
            continue;
        };
        if e.budgets.is_empty() {
            continue;
        }
        let mut umgebung = Fall {
            einstellung: Ok(e.clone()),
            kette: fall["kette"].clone(),
            zeilen: zeilen(&fall["zeilen"]),
            export_vorhanden: false,
            geschrieben: None,
            kette_gelesen: false,
        };
        let aufruf = args(&fall["aufruf"]);
        let aus = lauf(&aufruf, &mut umgebung);
        assert_eq!(aus.exit, 0, "{name}");
        let befehl: Value = serde_json::from_str(&aus.stdout).expect("stdout ist JSON");
        let stelle = |schalter: &str| {
            let i = aufruf.iter().position(|a| a == schalter).expect("Schalter");
            Monat::lesen(&aufruf[i + 1]).expect("Monat")
        };
        let mut kern = Wachkern::neu(Ok(e), stelle("--von"), stelle("--bis"));
        for (datei, nummer, wert) in zeilen(&fall["zeilen"]) {
            kern.zeile("", &datei, nummer, &wert);
        }
        let wache = kern.meldung().expect("Meldung");
        assert_eq!(wache["stoerung"], Value::Null, "{name}");
        let e_befehl = u32::try_from(befehl["einheit"].as_u64().expect("einheit")).expect("E");
        let faktor = 10_u128.pow(9 - e_befehl);
        let soll = befehl["warnungen"].as_array().expect("warnungen");
        let ist = wache["warnungen"].as_array().expect("warnungen");
        assert_eq!(ist.len(), soll.len(), "{name}");
        for (i, s) in ist.iter().zip(soll) {
            for feld in [
                "code", "datei", "kunde", "monat", "projekt", "zeile", "zeit",
            ] {
                assert_eq!(i[feld], s[feld], "{name}: {feld}");
            }
            for feld in ["summe", "grenze"] {
                let zahl = |v: &Value| v.as_str().expect("Text").parse::<u128>().expect("Zahl");
                assert_eq!(zahl(&i[feld]), zahl(&s[feld]) * faktor, "{name}: {feld}");
            }
            assert_eq!(i["einheit"], json!(9), "{name}");
        }
        verglichen += 1;
        if !soll.is_empty() {
            mit_warnung += 1;
        }
    }
    assert_eq!(verglichen, 16);
    assert!(mit_warnung >= 8, "{mit_warnung}");
}

#[test]
fn alle_faelle() {
    let mut gelaufen = 0;
    for name in DATEIEN {
        let fall = lade(name);
        if let Some(varianten) = fall.get("varianten") {
            for v in varianten.as_array().expect("varianten") {
                let vname = format!("{name}/{}", text(&v["name"]));
                if let Some(aufruf) = v.get("aufruf") {
                    pruefe(
                        &vname,
                        &fall,
                        zeilen(&fall["zeilen"]),
                        aufruf,
                        &v["erwartet"],
                    );
                } else {
                    let mut erwartet = fall["erwartet_je_variante"].clone();
                    erwartet["stdout"]["feld"] = v["feld"].clone();
                    let zeile = vec![("gateway-2026-12.jsonl".to_owned(), 1, v["wert"].clone())];
                    pruefe(&vname, &fall, zeile, &fall["aufruf"], &erwartet);
                }
                gelaufen += 1;
            }
        } else {
            pruefe(
                name,
                &fall,
                zeilen(&fall["zeilen"]),
                &fall["aufruf"],
                &fall["erwartet"],
            );
            gelaufen += 1;
        }
    }
    // 32 cases with one run, 13 variants of aufruf-fehler, 13 of zeile-form
    assert_eq!(gelaufen, 32 + 13 + 13);
}

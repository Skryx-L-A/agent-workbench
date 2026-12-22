//! Runs every visible case of the contract `rust/spec/wissensquellen` through the library and compares the result with the
//! file in `erwartet/`. The cases and the expectations come from the Python reference; none is written by hand here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use datentor::{Kunde, Vorgabe};
use serde_json::{Value, json};
use uebergang::klassen::Klassen;
use wissensquellen::abgleich;
use wissensquellen::ausgabe;
use wissensquellen::bewertung;
use wissensquellen::dokument;
use wissensquellen::einstufen::{self, Anfrage, KopfFeld, RegelStand, Regeldateien};
use wissensquellen::form;
use wissensquellen::git_repo::{self, Messung};
use wissensquellen::grenzen::Grenzen;
use wissensquellen::lesestand;
use wissensquellen::quellen::Quellendatei;
use wissensquellen::treffer::{self, Treffer};
use wissensquellen::untergrenze::Untergrenzen;
use wissensquellen::vault::{self, Datei, Stand};
use wissensquellen::verbindung::{Lage, Probe, verbindung_lage};

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/wissensquellen")
}

fn lesen(pfad: &Path) -> Value {
    let text = fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

fn texte(wert: &Value) -> Vec<String> {
    wert.as_array()
        .expect("a list")
        .iter()
        .map(|x| x.as_str().expect("a text").to_owned())
        .collect()
}

fn vorgabe(wert: &Value) -> (Vorgabe, Klassen) {
    let kunden = wert["kunden"]
        .as_array()
        .expect("customers")
        .iter()
        .map(|k| Kunde {
            schluessel: k["schluessel"].as_str().expect("a key").to_owned(),
            erlaubt: Vec::new(),
            verboten: Vec::new(),
        })
        .collect();
    let stufe = wert
        .get("vorgabestufe")
        .map(|s| s.as_str().expect("a text").to_owned());
    let v = Vorgabe::neu(
        texte(&wert["klassen"]),
        stufe,
        Vec::new(),
        kunden,
        Vec::new(),
    )
    .expect("valid settings");
    let k = Klassen::aus_vorgabe(&v);
    (v, k)
}

fn quellendatei(fall: &Value, klassen: &Klassen) -> Quellendatei {
    let bytes = serde_json::to_vec(&fall["quellendatei"]).expect("bytes");
    Quellendatei::lesen(&bytes, klassen).expect("a valid source file")
}

fn regeldateien(fall: &Value, klassen: &Klassen) -> Regeldateien {
    fall["regeldateien"]
        .as_object()
        .expect("rule files")
        .iter()
        .map(|(s, w)| {
            let stand = if w.is_null() {
                RegelStand::Fehlt
            } else {
                let bytes = serde_json::to_vec(w).expect("bytes");
                RegelStand::aus_bytes(Some(&bytes), klassen)
            };
            (s.clone(), stand)
        })
        .collect()
}

fn untergrenzen(fall: &Value, klassen: &Klassen) -> Untergrenzen {
    Untergrenzen::aus_json(fall.get("untergrenzen"), klassen)
}

fn vault_fall(fall: &Value, klassen: &Klassen) -> Value {
    let qd = quellendatei(fall, klassen);
    let regeln = regeldateien(fall, klassen);
    let stand = &fall["stand"];
    let dateien = stand["dateien"]
        .as_array()
        .expect("files")
        .iter()
        .map(|d| Datei {
            rel: d["rel"].as_str().expect("rel").to_owned(),
            link: d.get("link") == Some(&Value::Bool(true)),
            committet: d.get("committet") != Some(&Value::Bool(false)),
            // A case gives the head either as a value or as the text of the note, which the adapter reads itself.
            kopf: match d.get("text") {
                Some(t) => vault::kopf_aus_bytes(t.as_str().expect("a text").as_bytes()),
                None => KopfFeld::aus_json(d.get("kopf")),
            },
        })
        .collect();
    let stand = Stand {
        commit: stand["commit"].as_str().expect("commit").to_owned(),
        dateien,
    };
    let quelle = fall["quelle"].as_str().expect("source");
    ausgabe::vault(&vault::lesen(
        klassen,
        &qd,
        &regeln,
        quelle,
        &stand,
        &untergrenzen(fall, klassen),
    ))
}

/// The adapter `git-repo` on measured files: the case lists the files with size, place of the first NUL byte and lines.
fn gitrepo_fall(fall: &Value, klassen: &Klassen) -> Value {
    let qd = quellendatei(fall, klassen);
    let quelle = fall["quelle"].as_str().expect("source");
    let commit = fall["stand"]["commit"].as_str().expect("commit");
    let dateien = fall["stand"]["dateien"].as_array().expect("files");
    let messungen: Vec<Messung> = dateien
        .iter()
        .map(|d| Messung {
            rel: d["rel"].as_str().expect("rel").to_owned(),
            groesse: d["groesse"].as_u64().expect("size"),
            link: d.get("link") == Some(&Value::Bool(true)),
            committet: d.get("committet") != Some(&Value::Bool(false)),
            nul: d["nul"].as_u64().and_then(|n| usize::try_from(n).ok()),
            zeilen: d["zeilen"].as_u64(),
        })
        .collect();
    let untergrenzen = untergrenzen(fall, klassen);
    let grenzen = Grenzen::aus_json(fall.get("grenzen"));
    let lesen = |m: &[Messung]| {
        git_repo::auswerten(klassen, &qd, quelle, commit, m, &untergrenzen, &grenzen)
    };
    // A file with a head is a wrong request, after the checks of the source.
    let ergebnis = match lesen(&[]) {
        Ok(_) if dateien.iter().any(|d| d.get("kopf").is_some()) => Err(vault::Grund::AnfrageForm),
        Ok(_) => lesen(&messungen),
        Err(g) => Err(g),
    };
    ausgabe::vault(&ergebnis)
}

fn verbindung_fall(fall: &Value, klassen: &Klassen) -> Value {
    let qd = quellendatei(fall, klassen);
    let hub: BTreeSet<String> = texte(&fall["hub_server"]).into_iter().collect();
    let gesperrt: BTreeSet<String> = fall
        .get("gesperrt")
        .map(|g| texte(g).into_iter().collect())
        .unwrap_or_default();
    let mut ursprung: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let proben: BTreeMap<String, Probe> = fall["proben"]
        .as_object()
        .expect("probes")
        .iter()
        .map(|(s, p)| {
            let wahr = |n: &str| p.get(n) == Some(&Value::Bool(true));
            // A list of texts is the set of root commits; anything else is not known.
            if let Some(Value::Array(u)) = p.get("ursprung")
                && let Some(menge) = u
                    .iter()
                    .map(|c| c.as_str().map(str::to_owned))
                    .collect::<Option<BTreeSet<String>>>()
            {
                ursprung.insert(s.clone(), menge);
            }
            (
                s.clone(),
                Probe {
                    erreichbar: wahr("erreichbar"),
                    lesbar: wahr("lesbar"),
                    schreibbar: wahr("schreibbar"),
                },
            )
        })
        .collect();
    ausgabe::verbindung(&verbindung_lage(
        &qd,
        &Lage {
            hub_server: &hub,
            gesperrt: &gesperrt,
            proben: &proben,
            ursprung: &ursprung,
        },
    ))
}

fn rechnen(fall: &Value) -> Value {
    let (_, klassen) = vorgabe(&fall["vorgabe"]);
    match fall["form"].as_str().expect("form") {
        "anmeldung" => {
            let bytes = match fall.get("text") {
                Some(t) => t.as_str().expect("a text").as_bytes().to_vec(),
                None => serde_json::to_vec(&fall["quellendatei"]).expect("bytes"),
            };
            let e = Quellendatei::lesen_mit_zustand(&bytes, &klassen, fall.get("zustand"));
            ausgabe::anmeldung(&e).1
        }
        "verbindung" => verbindung_fall(fall, &klassen),
        "lesen" => {
            let qd = quellendatei(fall, &klassen);
            ausgabe::lesen(&lesestand::pruefen(&qd, &fall["ergebnisse"]))
        }
        "abgleich" => {
            let qd = quellendatei(fall, &klassen);
            let regeln = regeldateien(fall, &klassen);
            ausgabe::abgleich(&abgleich::abgleichen(
                &klassen,
                &qd,
                &regeln,
                &untergrenzen(fall, &klassen),
                &fall["stuecke"],
            ))
        }
        "ueberschrift" => {
            let text = fall["text"].as_str().expect("a text");
            let pfad = fall["versatz"]
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .and_then(|v| form::ueberschriftenpfad(text, v));
            json!({"bereich": pfad})
        }
        "grenze" => {
            let qd = quellendatei(fall, &klassen);
            let grenzen = Grenzen::aus_json(fall.get("grenzen"));
            let quelle = fall["quelle"].as_str().expect("source");
            ausgabe::grenze(&match qd.quellen.get(quelle) {
                None => return json!({"ok": false, "grund": "quelle-unbekannt"}),
                Some(q) => grenzen.datei_max(q),
            })
        }
        "einstufen" => {
            let qd = quellendatei(fall, &klassen);
            let regeln = regeldateien(fall, &klassen);
            let e = einstufen::einstufen(
                &klassen,
                &qd,
                &regeln,
                fall["quelle"].as_str().expect("source"),
                &Anfrage::aus_json(&fall["anfrage"]),
                &untergrenzen(fall, &klassen),
            );
            ausgabe::einstufung(&e)
        }
        "dokument" => {
            let qd = quellendatei(fall, &klassen);
            let text = fall["text"].as_str().expect("a text");
            ausgabe::dokument_ergebnis(&dokument::pruefen(&qd, text))
        }
        "bewertung" => {
            let dateien: BTreeMap<String, Vec<u8>> = fall["dateien"]
                .as_object()
                .expect("files")
                .iter()
                .map(|(n, t)| (n.clone(), t.as_str().expect("a text").as_bytes().to_vec()))
                .collect();
            let name = fall["dokument_name"].as_str().expect("a name");
            ausgabe::bewertung(&bewertung::aus_dateien(name, &dateien).expect("a valid request"))
        }
        "treffer" => {
            let qd = quellendatei(fall, &klassen);
            let regeln = regeldateien(fall, &klassen);
            let e = match Treffer::aus_json(&fall["treffer"]) {
                Ok(t) => {
                    treffer::pruefen(&klassen, &qd, &regeln, &untergrenzen(fall, &klassen), &t)
                }
                Err(()) => Err(treffer::Grund::Form),
            };
            ausgabe::treffer(&e)
        }
        "vault" => vault_fall(fall, &klassen),
        "gitrepo" => gitrepo_fall(fall, &klassen),
        andere => panic!("unknown form {andere}"),
    }
}

#[test]
fn alle_sichtbaren_faelle() {
    let mut namen: Vec<String> = fs::read_dir(spec().join("faelle"))
        .expect("cases")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    namen.sort();
    assert_eq!(namen.len(), 332, "the number of visible cases");
    let mut fehler = Vec::new();
    let mut zahl: BTreeMap<String, usize> = BTreeMap::new();
    for n in &namen {
        let fall = lesen(&spec().join("faelle").join(n));
        let soll = lesen(&spec().join("erwartet").join(n));
        *zahl
            .entry(fall["form"].as_str().expect("form").to_owned())
            .or_default() += 1;
        let ist = rechnen(&fall);
        if ist != soll {
            fehler.push(format!("{n}:\n  ist  {ist}\n  soll {soll}"));
        }
    }
    assert_eq!(
        zahl,
        BTreeMap::from([
            ("abgleich".to_owned(), 10),
            ("anmeldung".to_owned(), 67),
            ("bewertung".to_owned(), 37),
            ("dokument".to_owned(), 18),
            ("einstufen".to_owned(), 61),
            ("gitrepo".to_owned(), 17),
            ("grenze".to_owned(), 15),
            ("lesen".to_owned(), 16),
            ("treffer".to_owned(), 25),
            ("ueberschrift".to_owned(), 35),
            ("vault".to_owned(), 19),
            ("verbindung".to_owned(), 12),
        ])
    );
    assert!(
        fehler.is_empty(),
        "{} cases differ:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

#[test]
fn lesen_voll_und_lesen_melden_denselben_status() {
    // `lesen` is made from `lesen_voll`: for every rating case both give the same status, and a full reading carries the
    // main class of the document as the status.
    let mut gesehen = 0;
    for eintrag in fs::read_dir(spec().join("faelle")).expect("cases") {
        let pfad = eintrag.expect("entry").path();
        let fall = lesen(&pfad);
        if fall["form"] != "bewertung" {
            continue;
        }
        gesehen += 1;
        let dateien: BTreeMap<String, Vec<u8>> = fall["dateien"]
            .as_object()
            .expect("files")
            .iter()
            .map(|(n, t)| (n.clone(), t.as_str().expect("a text").as_bytes().to_vec()))
            .collect();
        let name = fall["dokument_name"].as_str().expect("a name");
        let dokument = &dateien[name];
        let datei = bewertung::dateiname(name).and_then(|n| dateien.get(&n).map(Vec::as_slice));
        let kurz = bewertung::lesen(dokument, datei);
        match bewertung::lesen_voll(dokument, datei) {
            Ok(g) => {
                assert_eq!(g.dokument.klasse, kurz.status, "{}", pfad.display());
                assert_eq!(kurz.grund, None, "{}", pfad.display());
                assert!(g.dokument.befunde.contains(&g.dokument.klasse));
                assert!(bewertung::AKTIONEN.contains(&g.dokument.aktion));
            }
            Err(b) => assert_eq!(b, kurz, "{}", pfad.display()),
        }
    }
    assert_eq!(gesehen, 37);
}

#[test]
fn erwartung_ohne_regeln_bleibt_lesbar() {
    // The expectation of an unreadable source file is the same JSON as the output of the library.
    let (_, klassen) = vorgabe(&json!({"klassen": ["a", "b"], "kunden": []}));
    let e = Quellendatei::lesen(b"{", &klassen);
    assert_eq!(ausgabe::anmeldung(&e).0, 3);
}

#[test]
fn qualitaet_aendert_das_tor_nicht() {
    // The same hit with every quality (and none) gets the same decision of the gate on every route (section 7.5).
    let fall = lesen(&spec().join("faelle/qual-ok-kunde-bleibt.json"));
    let (vorgabe, klassen) = vorgabe(&fall["vorgabe"]);
    let qd = quellendatei(&fall, &klassen);
    let regeln = regeldateien(&fall, &klassen);
    let keine = Untergrenzen::keine();
    let mut antworten = Vec::new();
    for klasse in bewertung::QUALITAETSKLASSEN {
        let mut wert = fall["treffer"].clone();
        wert["qualitaet"] = json!({"klasse": klasse, "befunde": [klasse]});
        // `generiert` is a quality class like the others in a hit; the binding to `is_generated` belongs to a rating.
        let t = Treffer::aus_json(&wert).expect("a hit");
        let a = treffer::pruefen(&klassen, &qd, &regeln, &keine, &t).expect("a hit that passes");
        assert_eq!(a.einheit.datenklasse, "kundendaten");
        antworten.push([None, Some("lokal"), Some("cloud")].map(|r| a.darf(&vorgabe, r)));
    }
    let mut ohne = fall["treffer"].clone();
    ohne["qualitaet"] = Value::Null;
    let t = Treffer::aus_json(&ohne).expect("a hit");
    let a = treffer::pruefen(&klassen, &qd, &regeln, &keine, &t).expect("a hit that passes");
    antworten.push([None, Some("lokal"), Some("cloud")].map(|r| a.darf(&vorgabe, r)));
    assert!(antworten.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn zeilenumbruch_am_ende_ist_keine_form() {
    // README 4.3: an identifier with a line feed at the end has not the form (the reference writes `\Z`).
    let (_, klassen) = vorgabe(&json!({"klassen": ["a", "b"], "kunden": []}));
    for quellen in [
        json!({"fassung": 1, "quellen": {"wiki\n": {"art": "wiki", "ort": {"server": "wiki"}}}}),
        json!({"fassung": 1, "quellen": {"wiki": {"art": "wiki", "ort": {"server": "wiki\n"}}}}),
        json!({"fassung": 1, "quellen": {"code": {"art": "git-repo", "ort": {"repo": "/srv/r", "zweig": "main\n"}}}}),
    ] {
        let bytes = serde_json::to_vec(&quellen).expect("bytes");
        let e = Quellendatei::lesen(&bytes, &klassen);
        let (exit, wert) = ausgabe::anmeldung(&e);
        assert_eq!(exit, 5, "{wert}");
    }
}

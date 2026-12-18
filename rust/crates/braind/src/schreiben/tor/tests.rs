//! Tests of the real write gate. The judge is the contract `schreibtor`: every visible case of
//! `rust/spec/schreibtor/sichtbar/` goes through [`EchtesTor`] the way the write path calls it (three JSON objects and the
//! settings of the call), and the answer is compared with the expectation of the case. All data are invented.
#![allow(
    clippy::unwrap_used,
    clippy::too_many_lines,
    reason = "test helpers favour short, explicit code"
)]

use std::fs;
use std::path::{Path, PathBuf};

use datentor::{Art, Freigabe, Kunde, Route, Vorgabe};
use schreibtor::{Regel, Schreiben, Vorbelegung};
use serde_json::{Map, Value, json};

use super::{EchtesTor, GRUND_EINGABE, GRUND_INTERN, torantwort};
use crate::Lage;
use crate::rechte::tests::{PS1, lage};
use crate::schreiben::{Schreibtor, Torantwort};

// --- the cases of the contract ---------------------------------------------------------------------------------------------

fn sichtbar() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/schreibtor/sichtbar")
}

/// The names of all visible cases, sorted.
fn namen() -> Vec<String> {
    let mut namen: Vec<String> = fs::read_dir(sichtbar().join("faelle"))
        .expect("the case folder exists")
        .map(|e| {
            let name = e.expect("an entry").file_name();
            name.to_string_lossy()
                .strip_suffix(".json")
                .expect("a case file ends with .json")
                .to_owned()
        })
        .collect();
    namen.sort();
    namen
}

/// One entry of a case: context, request, situation.
struct Eintrag {
    kontext: Value,
    anfrage: Value,
    lage: Value,
}

/// A case as the settings and the write path hold it.
struct Fall {
    vorgabe: Vorgabe,
    schreiben: Schreiben,
    eintraege: Vec<Eintrag>,
}

fn texte(w: &Value) -> Option<Vec<String>> {
    w.as_array()?
        .iter()
        .map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn vorgabe_lesen(v: &Value) -> Option<Vorgabe> {
    let o = v.as_object()?;
    let stufe = match o.get("vorgabestufe") {
        None => None,
        Some(s) => Some(s.as_str()?.to_owned()),
    };
    let routen = o
        .get("routen")?
        .as_array()?
        .iter()
        .map(|r| {
            Some(Route {
                schluessel: r.get("schluessel")?.as_str()?.to_owned(),
                art: match r.get("art")?.as_str()? {
                    "cloud" => Art::Cloud,
                    "lokal" => Art::Lokal,
                    _ => return None,
                },
                klasse: r.get("klasse").and_then(Value::as_str).map(str::to_owned),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let kunden = o
        .get("kunden")?
        .as_array()?
        .iter()
        .map(|k| {
            Some(Kunde {
                schluessel: k.get("schluessel")?.as_str()?.to_owned(),
                erlaubt: k.get("erlaubt").map_or(Some(Vec::new()), texte)?,
                verboten: k.get("verboten").map_or(Some(Vec::new()), texte)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let freigaben = match o.get("kundendaten_an_cloud") {
        None => Vec::new(),
        Some(k) => match k.get("freigaben") {
            None => Vec::new(),
            Some(l) => l
                .as_array()?
                .iter()
                .map(|f| {
                    Some(Freigabe {
                        route: f.get("route")?.as_str()?.to_owned(),
                        kunde: f.get("kunde")?.as_str()?.to_owned(),
                    })
                })
                .collect::<Option<Vec<_>>>()?,
        },
    };
    Vorgabe::neu(texte(o.get("klassen")?)?, stufe, routen, kunden, freigaben).ok()
}

fn schreiben_lesen(v: &Value) -> Option<Schreiben> {
    let Some(b) = v.get("vorgabe").and_then(|v| v.get("schreiben")) else {
        return Some(Schreiben::default());
    };
    let vorbelegung_mensch = match b.get("vorbelegung_mensch").and_then(Value::as_str) {
        None | Some("auto") => Vorbelegung::Auto,
        Some("keine") => Vorbelegung::Keine,
        Some(_) => return None,
    };
    let regeln = match b.get("regeln") {
        None => Vec::new(),
        Some(l) => l
            .as_array()?
            .iter()
            .map(|r| {
                Some(Regel {
                    schluessel: r.get("schluessel")?.as_str()?.to_owned(),
                    ordner: r.get("ordner")?.as_str()?.to_owned(),
                    kennzeichen: r
                        .get("kennzeichen")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    klasse: r.get("klasse")?.as_str()?.to_owned(),
                })
            })
            .collect::<Option<Vec<_>>>()?,
    };
    Some(Schreiben {
        vorbelegung_mensch,
        regeln,
    })
}

/// The case read the way a loader of the settings and the write path hand it to the gate. `None`: the case never reaches the
/// gate (no JSON, no object, no readable settings).
fn fall_lesen(w: &Value) -> Option<Fall> {
    let o = w.as_object()?;
    let vorgabe = vorgabe_lesen(o.get("vorgabe")?)?;
    let eintraege = o
        .get("anfragen")?
        .as_array()?
        .iter()
        .map(|e| {
            Some(Eintrag {
                kontext: e.get("kontext")?.clone(),
                anfrage: e.get("anfrage")?.clone(),
                lage: e.get("lage")?.clone(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Fall {
        vorgabe,
        schreiben: schreiben_lesen(w)?,
        eintraege,
    })
}

/// The settings of the tests with the settings of the case in them.
fn stand_mit(vorgabe: Vorgabe) -> Lage {
    let mut l = lage();
    l.vorgabe = vorgabe;
    l
}

/// The answer a case expects, in the form of the write path.
fn erwartet_torantwort(e: &Value) -> Torantwort {
    let text = |name: &str| e[name].as_str().map(str::to_owned);
    match e["ergebnis"].as_str().unwrap() {
        "schreiben" => Torantwort::Schreiben {
            klasse: text("klasse").unwrap(),
            kunde: text("kunde"),
        },
        "freigabe-noetig" => Torantwort::FreigabeNoetig {
            klasse: text("klasse").unwrap(),
            kunde: text("kunde"),
            werkzeug: text("werkzeug").unwrap(),
        },
        "abgelehnt" => Torantwort::Abgelehnt(text("grund").unwrap()),
        andere => panic!("unknown result {andere}"),
    }
}

/// How the cases get a gate: from the block `schreiben` of the case.
type Bau = dyn Fn(Schreiben) -> Box<dyn Schreibtor>;

fn echtes_tor(schreiben: Schreiben) -> Box<dyn Schreibtor> {
    Box::new(EchtesTor::mit_schreiben(move |_| schreiben.clone()))
}

/// What a case that exits with 2 in the program asks of the gate: the settings are read by the loader and never reach the
/// gate wrong; an entry that breaks the form of section 3.2 or 3.3 reaches it and must be refused.
fn pruefe_ungueltigen_fall(roh: &[u8], bau: &Bau) -> Result<bool, String> {
    let Ok(wert) = serde_json::from_slice::<Value>(roh) else {
        return Ok(false);
    };
    let Some(fall) = fall_lesen(&wert) else {
        return Ok(false);
    };
    // Is the settings part of the case valid for the real reader of the contract? If not, no gate is ever called with it.
    let mut ohne_eintraege = wert.clone();
    ohne_eintraege["anfragen"] = json!([]);
    let ohne = serde_json::to_vec(&ohne_eintraege).unwrap();
    if schreibtor::json::lauf(&ohne).is_err() || fall.eintraege.is_empty() {
        return Ok(false);
    }
    let tor = bau(fall.schreiben.clone());
    let stand = stand_mit(fall.vorgabe);
    let abgelehnt = fall.eintraege.iter().any(|e| {
        tor.entscheide(&stand, &e.anfrage, &e.kontext, &e.lage)
            == Torantwort::Abgelehnt(GRUND_EINGABE.to_owned())
    });
    if abgelehnt {
        Ok(true)
    } else {
        Err("an entry that breaks the form is not refused".to_owned())
    }
}

/// The names of the cases that differ from their expectation, with the reason, and the number of cases that went through
/// the gate as an entry that breaks the form.
fn rote_faelle(bau: &Bau) -> (Vec<String>, usize) {
    let mut rot = Vec::new();
    let mut ungueltig_geprueft = 0;
    for name in namen() {
        let roh = fs::read(sichtbar().join("faelle").join(format!("{name}.json"))).unwrap();
        let erw: Value = serde_json::from_slice(
            &fs::read(sichtbar().join("erwartet").join(format!("{name}.json"))).unwrap(),
        )
        .unwrap();
        if erw["exit"] == 2 {
            match pruefe_ungueltigen_fall(&roh, bau) {
                Ok(true) => ungueltig_geprueft += 1,
                Ok(false) => {}
                Err(grund) => rot.push(format!("{name}: {grund}")),
            }
            continue;
        }
        let Some(fall) = serde_json::from_slice::<Value>(&roh)
            .ok()
            .as_ref()
            .and_then(fall_lesen)
        else {
            rot.push(format!("{name}: the case cannot be read"));
            continue;
        };
        let soll = erw["ausgabe"]["antworten"].as_array().unwrap();
        if soll.len() != fall.eintraege.len() {
            rot.push(format!("{name}: number of answers"));
            continue;
        }
        let tor = bau(fall.schreiben);
        let stand = stand_mit(fall.vorgabe);
        for (i, (e, s)) in fall.eintraege.iter().zip(soll).enumerate() {
            let ist = tor.entscheide(&stand, &e.anfrage, &e.kontext, &e.lage);
            let soll = erwartet_torantwort(s);
            if ist != soll {
                rot.push(format!("{name}[{i}]: {ist:?} instead of {soll:?}"));
            }
        }
    }
    (rot, ungueltig_geprueft)
}

#[test]
fn every_visible_case_of_the_contract_gets_the_expected_answer() {
    let (rot, ungueltig) = rote_faelle(&echtes_tor);
    assert!(rot.is_empty(), "red cases: {rot:#?}");
    // The entries that break the form were really asked: the run is not empty.
    assert!(
        ungueltig >= 10,
        "only {ungueltig} cases of the form checked"
    );
    assert!(namen().len() >= 50);
}

/// A gate that writes everything.
struct ImmerSchreiben;

impl Schreibtor for ImmerSchreiben {
    fn entscheide(
        &self,
        _stand: &Lage,
        _anfrage: &Value,
        _kontext: &Value,
        _lage: &Value,
    ) -> Torantwort {
        Torantwort::Schreiben {
            klasse: "intern".to_owned(),
            kunde: None,
        }
    }
}

#[test]
fn a_gate_that_always_writes_turns_cases_red() {
    let (rot, ungueltig) = rote_faelle(&|_| Box::new(ImmerSchreiben));
    assert!(rot.len() >= 10, "only {} red cases: {rot:#?}", rot.len());
    // A refusal the contract demands is missed, and so is a request for an approval.
    assert!(rot.iter().any(|r| r.contains("Abgelehnt")));
    assert!(rot.iter().any(|r| r.contains("FreigabeNoetig")));
    // And no entry that breaks the form is refused.
    assert_eq!(ungueltig, 0);
}

// --- the settings of the call ----------------------------------------------------------------------------------------------

fn kontext_mensch() -> Value {
    json!({
        "herkunft": "mensch", "sitzung": null, "route": null, "freigabe": null,
        "person": PS1, "entscheidend": null,
    })
}

fn lage_neu() -> Value {
    json!({
        "ziel": {"vorhanden": false}, "ort": null, "kennzeichen": [],
        "erkannt": {"klasse": null, "kunden": []}, "erbe": null,
    })
}

fn anfrage_klasse(klasse: &str) -> Value {
    json!({"art": "anlegen", "ziel": "a/b.md", "inhalt": "x", "klasse": klasse})
}

fn stand_mit_klassen(klassen: &[&str]) -> Lage {
    stand_mit(
        Vorgabe::neu(
            klassen.iter().map(|k| (*k).to_owned()).collect(),
            None,
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
        .unwrap(),
    )
}

/// A gate that keeps the settings of its start and ignores the ones handed in: the mistake this part must not make.
struct KopieVomStart {
    start: Lage,
    tor: EchtesTor,
}

impl Schreibtor for KopieVomStart {
    fn entscheide(
        &self,
        _stand: &Lage,
        anfrage: &Value,
        kontext: &Value,
        lage: &Value,
    ) -> Torantwort {
        self.tor.entscheide(&self.start, anfrage, kontext, lage)
    }
}

#[test]
fn after_a_change_of_the_settings_the_gate_decides_by_the_new_state() {
    let alt = stand_mit_klassen(&["offen", "zu"]);
    let neu = stand_mit_klassen(&["offen", "zu", "geheim"]);
    let tor = EchtesTor::neu();
    let a = anfrage_klasse("geheim");
    let (k, l) = (kontext_mensch(), lage_neu());
    let schreibt = Torantwort::Schreiben {
        klasse: "geheim".to_owned(),
        kunde: None,
    };
    let lehnt_ab = Torantwort::Abgelehnt("klasse-unbekannt".to_owned());

    assert_eq!(tor.entscheide(&alt, &a, &k, &l), lehnt_ab);
    assert_eq!(tor.entscheide(&neu, &a, &k, &l), schreibt);
    // and back: the gate holds nothing from the call before
    assert_eq!(tor.entscheide(&alt, &a, &k, &l), lehnt_ab);

    // The counter-proof: a gate with a copy of the start decides by the old state and fails the same check.
    let kopie = KopieVomStart {
        start: alt.clone(),
        tor: EchtesTor::neu(),
    };
    assert_eq!(kopie.entscheide(&neu, &a, &k, &l), lehnt_ab);
    assert_ne!(kopie.entscheide(&neu, &a, &k, &l), schreibt);
}

#[test]
fn the_block_schreiben_is_asked_again_with_the_settings_of_every_call() {
    // The source of the block reads the settings: with three classes the person must pick a class, with two she need not.
    let tor = EchtesTor::mit_schreiben(|stand: &Lage| Schreiben {
        vorbelegung_mensch: if stand.vorgabe.klassen().len() > 2 {
            Vorbelegung::Keine
        } else {
            Vorbelegung::Auto
        },
        regeln: Vec::new(),
    });
    let zwei = stand_mit_klassen(&["offen", "zu"]);
    let drei = stand_mit_klassen(&["offen", "zu", "geheim"]);
    let a = json!({"art": "anlegen", "ziel": "a/b.md", "inhalt": "x"});
    let (k, l) = (kontext_mensch(), lage_neu());
    assert!(matches!(
        tor.entscheide(&zwei, &a, &k, &l),
        Torantwort::Schreiben { .. }
    ));
    assert_eq!(
        tor.entscheide(&drei, &a, &k, &l),
        Torantwort::Abgelehnt("klasse-wahl-fehlt".to_owned())
    );
    // without a source of its own the block is the one that is missing
    assert!(matches!(
        EchtesTor::neu().entscheide(&drei, &a, &k, &l),
        Torantwort::Schreiben { .. }
    ));
}

// --- fail closed -----------------------------------------------------------------------------------------------------------

fn aendern(w: &Value, f: impl FnOnce(&mut Map<String, Value>)) -> Value {
    let mut w = w.clone();
    f(w.as_object_mut().unwrap());
    w
}

fn eingabe_abgelehnt() -> Torantwort {
    Torantwort::Abgelehnt(GRUND_EINGABE.to_owned())
}

#[test]
fn a_context_or_a_situation_that_breaks_the_form_is_refused_never_written() {
    let stand = stand_mit_klassen(&["offen", "intern", "zu"]);
    let tor = EchtesTor::neu();
    let a = anfrage_klasse("intern");
    // the control: the base objects are accepted
    assert!(matches!(
        tor.entscheide(&stand, &a, &kontext_mensch(), &lage_neu()),
        Torantwort::Schreiben { .. }
    ));
    let freigabe = json!({"klasse": "intern", "kunde": null, "werkzeug": "brain_schreiben", "zweite_person": false});
    let modell = aendern(&kontext_mensch(), |m| {
        m.insert("herkunft".to_owned(), json!("modell"));
        m.insert("sitzung".to_owned(), json!("s-1"));
    });
    let kaputte_kontexte = [
        aendern(&kontext_mensch(), |m| {
            m.insert("x".to_owned(), json!(1));
        }),
        aendern(&kontext_mensch(), |m| {
            m.remove("person");
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("herkunft".to_owned(), json!("robot"));
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("sitzung".to_owned(), json!("s-1"));
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("route".to_owned(), json!("r"));
        }),
        aendern(&modell, |m| {
            m.insert("sitzung".to_owned(), Value::Null);
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("person".to_owned(), json!("ps_zz"));
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("entscheidend".to_owned(), json!(PS1));
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("freigabe".to_owned(), freigabe.clone());
        }),
        aendern(&kontext_mensch(), |m| {
            m.insert("freigabe".to_owned(), json!({"klasse": "intern"}));
            m.insert("entscheidend".to_owned(), json!(PS1));
        }),
        aendern(&kontext_mensch(), |m| {
            let mut f = freigabe.clone();
            f["werkzeug"] = json!("brain_loeschen");
            m.insert("freigabe".to_owned(), f);
            m.insert("entscheidend".to_owned(), json!(PS1));
        }),
        aendern(&kontext_mensch(), |m| {
            let mut f = freigabe.clone();
            f["zweite_person"] = json!("ja");
            m.insert("freigabe".to_owned(), f);
            m.insert("entscheidend".to_owned(), json!(PS1));
        }),
        aendern(&kontext_mensch(), |m| {
            let mut f = freigabe.clone();
            f["klasse"] = json!("geheim");
            m.insert("freigabe".to_owned(), f);
            m.insert("entscheidend".to_owned(), json!(PS1));
        }),
        json!("kein Objekt"),
    ];
    for k in &kaputte_kontexte {
        assert_eq!(
            tor.entscheide(&stand, &a, k, &lage_neu()),
            eingabe_abgelehnt(),
            "{k}"
        );
    }
    let sha = "a".repeat(64);
    let vorhanden = json!({"vorhanden": true, "sha256": sha, "klasse": "intern", "kunde": null});
    let kaputte_lagen = [
        aendern(&lage_neu(), |m| {
            m.insert("x".to_owned(), json!(1));
        }),
        aendern(&lage_neu(), |m| {
            m.insert("ort".to_owned(), json!("unbekannt"));
        }),
        aendern(&lage_neu(), |m| {
            m.insert("ziel".to_owned(), json!({"vorhanden": true}));
        }),
        aendern(&lage_neu(), |m| {
            let mut z = vorhanden.clone();
            z["sha256"] = json!("zz");
            m.insert("ziel".to_owned(), z);
        }),
        aendern(&lage_neu(), |m| {
            m.insert("kennzeichen".to_owned(), json!(["Gross"]));
        }),
        aendern(&lage_neu(), |m| {
            m.insert(
                "erkannt".to_owned(),
                json!({"klasse": "geheim", "kunden": []}),
            );
        }),
        aendern(&lage_neu(), |m| {
            m.insert("erkannt".to_owned(), json!({"klasse": null}));
        }),
        aendern(&lage_neu(), |m| {
            m.insert("erbe".to_owned(), json!("irgendwas"));
        }),
        Value::Null,
    ];
    for l in &kaputte_lagen {
        assert_eq!(
            tor.entscheide(&stand, &a, &kontext_mensch(), l),
            eingabe_abgelehnt(),
            "{l}"
        );
    }
    // a model needs the inheritance: `null` is no valid state for it
    assert_eq!(
        tor.entscheide(&stand, &a, &modell, &lage_neu()),
        eingabe_abgelehnt()
    );
    // the readable forms are accepted: a note that exists, a model with an inheritance
    let ok_lage = aendern(&lage_neu(), |m| {
        m.insert("ziel".to_owned(), vorhanden.clone());
    });
    assert_ne!(
        tor.entscheide(
            &stand,
            &json!({"art": "anlegen", "ziel": "a/b.md", "inhalt": "x"}),
            &kontext_mensch(),
            &ok_lage
        ),
        eingabe_abgelehnt()
    );
    let ok_modell = aendern(&lage_neu(), |m| {
        m.insert("erbe".to_owned(), json!({"klasse": null, "kunden": []}));
    });
    assert_ne!(
        tor.entscheide(&stand, &a, &modell, &ok_modell),
        eingabe_abgelehnt()
    );
}

#[test]
fn a_request_that_breaks_the_form_is_refused_by_the_gate_itself() {
    let stand = stand_mit_klassen(&["offen", "zu"]);
    let tor = EchtesTor::neu();
    for a in [
        json!("text"),
        json!({"art": "anlegen", "ziel": "a/b.md", "inhalt": "x", "extra": 1}),
        json!({"art": "loeschen", "ziel": "a/b.md"}),
        json!({"art": "anlegen", "ziel": 5, "inhalt": "x"}),
    ] {
        assert!(
            matches!(
                tor.entscheide(&stand, &a, &kontext_mensch(), &lage_neu()),
                Torantwort::Abgelehnt(_)
            ),
            "{a}"
        );
    }
}

#[test]
fn an_answer_that_does_not_fit_the_contract_is_never_a_write() {
    use schreibtor::{Antwort, Ergebnis, Werkzeug};
    let antwort = |ergebnis, klasse: Option<&str>, werkzeug| Antwort {
        ergebnis,
        grund: None,
        klasse: klasse.map(str::to_owned),
        kunde: None,
        klasse_alt: None,
        werkzeug,
    };
    let intern = Torantwort::Abgelehnt(GRUND_INTERN.to_owned());
    assert_eq!(
        torantwort(&antwort(Ergebnis::Schreiben, None, None)),
        intern
    );
    assert_eq!(
        torantwort(&antwort(Ergebnis::FreigabeNoetig, Some("zu"), None)),
        intern
    );
    assert_eq!(
        torantwort(&antwort(
            Ergebnis::FreigabeNoetig,
            None,
            Some(Werkzeug::Senken)
        )),
        intern
    );
    assert_eq!(
        torantwort(&antwort(Ergebnis::Abgelehnt, None, None)),
        intern
    );
    // and the answers that fit
    assert_eq!(
        torantwort(&antwort(Ergebnis::Schreiben, Some("zu"), None)),
        Torantwort::Schreiben {
            klasse: "zu".to_owned(),
            kunde: None
        }
    );
    assert_eq!(
        torantwort(&antwort(
            Ergebnis::FreigabeNoetig,
            Some("offen"),
            Some(Werkzeug::Senken)
        )),
        Torantwort::FreigabeNoetig {
            klasse: "offen".to_owned(),
            kunde: None,
            werkzeug: "brain_senken".to_owned()
        }
    );
}

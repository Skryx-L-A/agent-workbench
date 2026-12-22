//! The outside test against the cases of the contract (`rust/spec/regelebenen/`).
//!
//! - `faelle-setzen/` with `erwartet-setzen/` (15.8): every step `setzen`, `sicht` and `fristen` (15.1.2), compared as a
//!   whole with the expectation, and every code of 15.4 in at least one case.
//! - `faelle-schreiben/` with `erwartet-schreiben/` (15.12.5), the parts of the library: H3 and H4 of the state of each
//!   case against the code of its first step; per step `schreiben` the stage 2 (`setzen` on a copy of the state that
//!   the service loaded) and its line; per step `nachricht` the view. The mapping of accounts to pseudonyms and the
//!   account in place of the pseudonym for an admin (15.13) are the work of the service; this test does them as the
//!   reference does (`lauf_schreiben` in `bau-faelle.py`).
//! - `faelle-vorgabe/` with `erwartet-vorgabe/` (15.12.6): `vorgabe::laden` and `Firmenvorgabe::stand` with the field
//!   `werte`; the code, the admins and `werte.firma` of the state as a whole, and the notices of the loading (OPEN 11), absent
//!   in the expectation when there are none.
//! - `faelle-gate/` with `erwartet-gate/` (15.15): `gate::regeldatei` for the state and the person of each case, the bytes as a whole
//!   and every code in at least one case; the rules of case G-14 of the contract `gate` from the case `gate-g14-git-push`.
//! - `faelle-kosten/` with `erwartet-kosten/` (15.16): `kosten::preis` for the state, the route and the model of each case, the bytes
//!   of the price as a whole; a price, no price and every code in at least one case.
//! - `faelle-auswertung/` with `erwartet-auswertung/` (15.18): `auswertung::kosten` for the state of each case, the result as a
//!   whole; a result with prices, one without and every code in at least one case.
//! - `faelle-modellklassen/` with `erwartet-modellklassen/` (15.20): `modellklassen::wirksam` for the state and the person of each
//!   case, the list as a whole; an empty list, a selection and every code in at least one case.
//! - `faelle-modellfreigabe/` with `erwartet-modellfreigabe/` (15.25): `modellfreigabe::wirksam` and, for the same state and
//!   person, `modellklassen::wirksam`, both lists as a whole; an empty list, a release and every code in at least one case.
//! - `faelle-pflichten/` with `erwartet-pflichten/` (15.19.2): `pflichten::datei` for the settings file and the state of each
//!   case, the bytes and the notices as a whole, and every code in at least one case.
//! - `faelle-inventar/` with `erwartet-inventar/` (15.19.3): `inventar::inventar`, inventory and export as a whole, and every code
//!   in at least one case.
//! - `faelle-identitaet/` with `erwartet-identitaet/` (15.23.6, A211): the company default with the field `identitaet`, the file
//!   of the identity service at the time of the case, the roles, the groups, the lines and every step `setzen` as a whole; every
//!   code in at least one case, and no account and no group name of the file in a line.
//! - `faelle-vorschau/` with `erwartet-vorschau/` (15.28, A216): `vorschau::vorschau` for the active state, the candidate, the asker,
//!   the area and the contexts of each case, the report or the error as a whole, with the check before applying where the case has
//!   `jetzt`; every code in at least one case.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regelebenen::inventar::{self, Inventarfehler};
use regelebenen::katalog::LESEKLASSEN;
use regelebenen::pflichten::{self, KUNDE_UNBEKANNT, Pflichtfehler};
use regelebenen::vorgabe::{self, Angabe, Art, Lage, Vorgabefehler, Vorgabehinweis};
use regelebenen::vorschau::{self, Bereich};
use regelebenen::{Code, Stand, Werte, frist, setzen, sicht};
use regelebenen::{auswertung, gate, identitaet, kosten, modellfreigabe, modellklassen};
use serde_json::{Value, json};

const HELFER_UID: u32 = 990;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/regelebenen")
}

fn lies(p: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(p).expect("read")).expect("json")
}

/// Every case of `ordner` with its expectation in `erwartet`, by name.
fn faelle(ordner: &str, erwartet: &str) -> Vec<(String, Value, Value)> {
    let mut namen: Vec<PathBuf> = std::fs::read_dir(spec().join(ordner))
        .expect("folder")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    namen
        .into_iter()
        .map(|p| {
            let name = p.file_name().expect("name").to_string_lossy().into_owned();
            let soll = lies(&spec().join(erwartet).join(&name));
            (name, lies(&p), soll)
        })
        .collect()
}

#[test]
fn faelle_setzen() {
    let alle = faelle("faelle-setzen", "erwartet-setzen");
    assert!(alle.len() >= 35, "{} cases", alle.len());
    let mut gesehen: BTreeSet<String> = BTreeSet::new();
    let mut fristen_gesehen = 0;
    for (name, fall, soll) in &alle {
        let mut stand = Stand::aus_wert(&fall["stand"]).expect("state");
        let schritte = fall["schritte"].as_array().expect("steps");
        let soll = soll["schritte"].as_array().expect("expected steps");
        assert_eq!(schritte.len(), soll.len(), "{name}");
        for (i, (s, e)) in schritte.iter().zip(soll).enumerate() {
            let ist = if let Some(a) = s.get("setzen") {
                let wer = a["wer"].as_str().expect("wer");
                let p = setzen(
                    &mut stand,
                    wer,
                    &a["bereich"],
                    &a["ebene"],
                    &a["schluessel"],
                    &a["wert"],
                );
                if let Some(c) = p.code {
                    gesehen.insert(c.text().to_owned());
                }
                p.als_wert()
            } else if let Some(a) = s.get("fristen") {
                fristen_gesehen += 1;
                fristen(&stand, a)
            } else {
                let wer = s["sicht"]["wer"].as_str().expect("wer");
                json!({"einstellungen": sicht(&stand, wer).als_wert()})
            };
            assert_eq!(&ist, e, "{name}, step {i}");
        }
    }
    let alle_codes: BTreeSet<String> = Code::ALLE.iter().map(|c| c.text().to_owned()).collect();
    assert_eq!(gesehen, alle_codes, "every code in at least one case");
    assert!(fristen_gesehen >= 4, "{fristen_gesehen} steps fristen");
}

/// A step `fristen` (15.1.2): the effective value of the key in the view of `wer` is the value of the catalogue; the
/// servers come from the case in their order.
fn fristen(stand: &Stand, a: &Value) -> Value {
    let schluessel = a["schluessel"].as_str().expect("key");
    let katalog = sicht(stand, a["wer"].as_str().expect("wer"))
        .eintrag(schluessel)
        .expect("key of the catalogue")
        .wert
        .as_i64()
        .expect("whole number");
    let server: Vec<(&str, Option<i64>)> = a["server"]
        .as_array()
        .expect("servers")
        .iter()
        .map(|x| (x["server"].as_str().expect("server"), x["wert"].as_i64()))
        .collect();
    json!({"fristen": frist::wirksam(katalog, &server).iter().map(frist::Wirksam::als_wert).collect::<Vec<_>>()})
}

fn art(t: &Value) -> Art {
    match t.as_str() {
        Some("datei") => Art::Datei,
        Some("ordner") => Art::Ordner,
        Some("verweis") => Art::Verweis,
        _ => Art::Andere,
    }
}

fn angabe(ort: &Value, konten: &BTreeMap<String, u32>) -> Angabe {
    let uid = match ort["eigentuemer"].as_str().expect("owner") {
        "root" => 0,
        "werkbank-vorgabe" => HELFER_UID,
        k => konten[k],
    };
    let modus = u32::from_str_radix(ort["modus"].as_str().expect("mode"), 8).expect("octal");
    Angabe {
        art: art(&ort["art"]),
        uid,
        modus,
    }
}

/// The state of a case as H3 sees it: `eltern` stands for every parent up to `/`.
fn lage(fall: &Value, konten: &BTreeMap<String, u32>) -> Lage {
    Lage {
        eltern: vec![Some(angabe(&fall["eltern"], konten)); 3],
        ordner: Some(angabe(&fall["ordner"], konten)),
        datei: Some(angabe(&fall["firmenvorgabe"], konten)),
        helfer_uid: HELFER_UID,
    }
}

/// The code of a step of the write way: of the service (`code`) or of the helper (`antwort.code`).
fn code_des_schritts(e: &Value) -> Option<&str> {
    e.get("code")
        .or_else(|| e.get("antwort").map(|a| &a["code"]))
        .and_then(Value::as_str)
}

/// Stage 0 of the service (15.12.3): every account at `ebene` `nutzer` to its pseudonym; an account without one and a
/// pseudonym become `wer: null`.
fn in_pseudonyme(wert: &Value, zu: &BTreeMap<String, String>) -> Value {
    let Some(liste) = wert.as_array() else {
        return wert.clone();
    };
    Value::Array(
        liste
            .iter()
            .map(|x| {
                let mut x = x.clone();
                if let Some(o) = x.as_object_mut()
                    && o.get("ebene").and_then(Value::as_str) == Some("nutzer")
                {
                    let p = o
                        .get("wer")
                        .and_then(Value::as_str)
                        .and_then(|k| zu.get(k))
                        .map_or(Value::Null, |p| Value::String(p.clone()));
                    o.insert("wer".to_owned(), p);
                }
                x
            })
            .collect(),
    )
}

fn stand_aus(fall: &Value, geladen: &Value, zu: &BTreeMap<String, String>) -> Stand {
    let bytes = serde_json::to_vec(geladen).expect("bytes");
    let v = vorgabe::laden(&bytes).expect("the loaded default is valid");
    let klassen: Vec<String> =
        serde_json::from_value(fall["firma"]["klassen"].clone()).expect("classes");
    let gruppen: Vec<(String, Vec<String>)> = fall["firma"]["gruppen"]
        .as_object()
        .expect("groups")
        .iter()
        .map(|(g, m)| {
            (
                g.clone(),
                serde_json::from_value(m.clone()).expect("members"),
            )
        })
        .collect();
    v.stand(klassen, gruppen, Werte::default(), |k| zu.get(k).cloned())
        .expect("state")
}

/// The message of the settings the service sends to `wer` with the content `geladen` loaded.
fn nachricht(fall: &Value, geladen: &Value, zu: &BTreeMap<String, String>, wer: &str) -> Value {
    let stand = stand_aus(fall, geladen, zu);
    let admin = stand.ist_admin(wer);
    let mut werte = sicht(&stand, wer).als_wert();
    if admin {
        // 15.13: for an admin the service puts the account in place of each pseudonym.
        let zurueck: BTreeMap<&String, &String> = zu.iter().map(|(k, p)| (p, k)).collect();
        for x in werte[LESEKLASSEN]["wert"].as_array_mut().expect("list") {
            if x["ebene"] == "nutzer"
                && let Some(k) = x["wer"].as_str().and_then(|p| zurueck.get(&p.to_owned()))
            {
                x["wer"] = Value::String((*k).clone());
            }
        }
    }
    json!({"einstellungen": {"art": "Einstellungen", "fassung": 2, "admin": admin, "werte": werte}})
}

/// The part of a case of the write way that the library decides.
fn schreibfall(name: &str, fall: &Value, soll: &Value) -> usize {
    let konten: BTreeMap<String, u32> =
        serde_json::from_value(fall["konten"].clone()).expect("accounts");
    let zu: BTreeMap<String, String> =
        serde_json::from_value(fall["zuordnung"].clone()).expect("mapping");
    let konto_von: BTreeMap<u32, &String> = konten.iter().map(|(k, u)| (*u, k)).collect();
    let schritte = fall["schritte"].as_array().expect("steps");
    let soll = soll["schritte"].as_array().expect("expected steps");
    assert_eq!(schritte.len(), soll.len(), "{name}");

    // H3 and H4 of the state of the case against the code of the first step.
    let geprueft = vorgabe::h3(&lage(fall, &konten)).and_then(|()| {
        vorgabe::laden(&serde_json::to_vec(&fall["firmenvorgabe"]["inhalt"]).expect("bytes"))
            .map(|_| ())
    });
    match code_des_schritts(&soll[0]) {
        Some("firmenvorgabe.partner_unbekannt" | "firmenvorgabe.partner_eingeschlossen") => {}
        Some("firmenvorgabe.datei_unsicher") => {
            assert_eq!(geprueft, Err(Vorgabefehler::DateiUnsicher), "{name}");
        }
        Some("firmenvorgabe.ladefehler") => {
            assert_eq!(vorgabe::h3(&lage(fall, &konten)), Ok(()), "{name}");
            assert_eq!(geprueft, Err(Vorgabefehler::Ladefehler), "{name}");
        }
        _ => assert_eq!(geprueft, Ok(()), "{name}"),
    }
    if geprueft.is_err() {
        return 0;
    }

    // The steps, with the content the service loaded last.
    let mut geladen = fall["firmenvorgabe"]["inhalt"].clone();
    let mut datei = geladen.clone();
    let mut gesperrt = false;
    let mut gelaufen = 0;
    for (i, (s, e)) in schritte.iter().zip(soll).enumerate() {
        if s.get("neuladen").is_some() {
            geladen = datei.clone();
            gesperrt = false;
        } else if let Some(n) = s.get("nachricht") {
            let uid = u32::try_from(n["partner"].as_u64().expect("uid")).expect("u32");
            let ist = nachricht(fall, &geladen, &zu, &zu[konto_von[&uid]]);
            assert_eq!(&ist, e, "{name}, step {i}");
            gelaufen += 1;
        } else if let Some(a) = s.get("schreiben") {
            let uid = u32::try_from(a["partner"].as_u64().expect("uid")).expect("u32");
            let wer = &zu[konto_von[&uid]];
            let mut stand = stand_aus(fall, &geladen, &zu);
            // without `schluessel` the step writes `leseklassen`, else a key of `werte` (15.12.6); only `leseklassen` carries accounts
            let schluessel = a
                .get("schluessel")
                .and_then(Value::as_str)
                .unwrap_or(LESEKLASSEN);
            let wert = if schluessel == LESEKLASSEN {
                in_pseudonyme(&a["wert"], &zu)
            } else {
                a["wert"].clone()
            };
            // stage 2a of the service (15.12.7): the library decides whether the change loosens, for `leseklassen` as well with
            // pseudonyms on both sides (Nachtrag 16.12.2026; alt: only a key of `werte`)
            let lockert = regelebenen::katalog::eintrag(schluessel).is_none_or(|k| {
                regelebenen::katalog::lockert_firma(
                    k,
                    stand.werte.firma.get(schluessel),
                    Some(&wert),
                )
            });
            let p = setzen(
                &mut stand,
                wer,
                &json!("admin"),
                &json!("firma"),
                &json!(schluessel),
                &wert,
            );
            let soll_code = e["code"].as_str();
            let lockerung = soll_code.is_some_and(|c| c.starts_with("ebenen.lockerung_"));
            if p.code.is_none() && !gesperrt {
                assert_eq!(lockert, lockerung, "{name}, step {i}: loosening");
            }
            let zeile = match soll_code {
                Some(c) if c.starts_with("firmenvorgabe.") || lockerung => {
                    assert!(
                        p.code.is_none() || gesperrt,
                        "{name}, step {i}: {:?}",
                        p.code
                    );
                    let c: &'static str = Box::leak(c.to_owned().into_boxed_str());
                    p.zeile.clone().mit_code(c)
                }
                _ => {
                    assert_eq!(p.code.map(Code::text), soll_code, "{name}, step {i}");
                    p.zeile.clone()
                }
            };
            assert_eq!(zeile.als_wert(), e["zeile"], "{name}, step {i}");
            if soll_code.is_none() {
                geladen = e["datei"]["inhalt"].clone();
            }
            gesperrt |= soll_code == Some("firmenvorgabe.zustand_unklar");
            gelaufen += 1;
        }
        if let Some(d) = e.get("datei") {
            datei = d["inhalt"].clone();
        }
    }
    gelaufen
}

#[test]
fn faelle_schreiben() {
    let alle = faelle("faelle-schreiben", "erwartet-schreiben");
    assert!(alle.len() >= 37, "{} cases", alle.len());
    let mut codes: BTreeSet<String> = BTreeSet::new();
    let mut schritte = 0;
    for (name, fall, soll) in &alle {
        schritte += schreibfall(name, fall, soll);
        if let Some(c) = code_des_schritts(&soll["schritte"][0]) {
            codes.insert(c.to_owned());
        }
    }
    for c in ["firmenvorgabe.datei_unsicher", "firmenvorgabe.ladefehler"] {
        assert!(codes.contains(c), "{c} in at least one case");
    }
    assert!(schritte >= 20, "{schritte} steps of the library");
}

/// The owner of the file for the reader (OPEN 27), on the state of the case `schreiben-datei-root-eigen`: root and the helper
/// user are accepted, a foreign account is `datei_unsicher`. The write helper keeps its rule (`h3`): the case stays as it was
/// (alt: the reader refused the file of root as the helper does).
#[test]
fn leser_nimmt_root_und_helfer_als_besitzer_der_datei() {
    let fall = lies(&spec().join("faelle-schreiben/schreiben-datei-root-eigen.json"));
    let konten: BTreeMap<String, u32> =
        serde_json::from_value(fall["konten"].clone()).expect("accounts");
    let mit = |eigentuemer: &str| {
        let mut f = fall.clone();
        f["firmenvorgabe"]["eigentuemer"] = json!(eigentuemer);
        lage(&f, &konten)
    };
    assert_eq!(vorgabe::h3_leser(&mit("root")), Ok(()), "root");
    assert_eq!(
        vorgabe::h3_leser(&mit("werkbank-vorgabe")),
        Ok(()),
        "helper user"
    );
    assert_eq!(
        vorgabe::h3_leser(&mit("konto-nutzer")),
        Err(Vorgabefehler::DateiUnsicher),
        "foreign account"
    );
    // the write helper: root stays unsafe
    assert_eq!(
        vorgabe::h3(&mit("root")),
        Err(Vorgabefehler::DateiUnsicher),
        "writer, root"
    );
    assert_eq!(vorgabe::h3(&mit("werkbank-vorgabe")), Ok(()), "writer");
}

/// Over every case of the write way the reader differs from the helper in one point only: a file of root that is otherwise safe.
#[test]
fn leser_und_helfer_unterscheiden_sich_nur_im_besitzer_root() {
    let alle = faelle("faelle-schreiben", "erwartet-schreiben");
    let mut anders = Vec::new();
    for (name, fall, _) in &alle {
        let konten: BTreeMap<String, u32> =
            serde_json::from_value(fall["konten"].clone()).expect("accounts");
        let l = lage(fall, &konten);
        if vorgabe::h3(&l) != vorgabe::h3_leser(&l) {
            assert_eq!(fall["firmenvorgabe"]["eigentuemer"], "root", "{name}");
            anders.push(name.clone());
        }
    }
    assert_eq!(anders, ["schreiben-datei-root-eigen.json"]);
}

#[test]
fn faelle_vorgabe() {
    let alle = faelle("faelle-vorgabe", "erwartet-vorgabe");
    assert!(alle.len() >= 12, "{} cases", alle.len());
    let mut codes: BTreeSet<Option<String>> = BTreeSet::new();
    let mut hinweise: BTreeSet<String> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        let zu: BTreeMap<String, String> =
            serde_json::from_value(fall["zuordnung"].clone()).expect("mapping");
        let klassen: Vec<String> =
            serde_json::from_value(fall["firma"]["klassen"].clone()).expect("classes");
        let gruppen: Vec<(String, Vec<String>)> = fall["firma"]["gruppen"]
            .as_object()
            .expect("groups")
            .iter()
            .map(|(g, m)| {
                (
                    g.clone(),
                    serde_json::from_value(m.clone()).expect("members"),
                )
            })
            .collect();
        let werte = Werte {
            firma: fall["werte_firma"]
                .as_object()
                .expect("stored values")
                .clone(),
            ..Werte::default()
        };
        let bytes = serde_json::to_vec(&fall["firmenvorgabe"]).expect("bytes");
        let ist = vorgabe::laden(&bytes).and_then(|v| {
            let h: Vec<&str> = v.hinweise.iter().map(|h| h.text()).collect();
            v.stand(klassen, gruppen, werte, |k| zu.get(k).cloned())
                .map(|s| (s, h))
        });
        let ist = match ist {
            Ok((s, h)) => {
                let mut ist = json!({"name": fall["name"], "code": null, "admins": s.admins, "werte_firma": s.werte.firma});
                if !h.is_empty() {
                    ist["hinweise"] = json!(h);
                }
                ist
            }
            Err(e) => {
                json!({"name": fall["name"], "code": e.text(), "admins": null, "werte_firma": null})
            }
        };
        assert_eq!(&ist, soll, "{name}");
        codes.insert(soll["code"].as_str().map(str::to_owned));
        for h in soll["hinweise"].as_array().into_iter().flatten() {
            hinweise.insert(h.as_str().expect("code").to_owned());
        }
    }
    assert_eq!(
        hinweise,
        BTreeSet::from([Vorgabehinweis::KontoUnterstrich.text().to_owned()]),
        "every notice in at least one case"
    );
    assert_eq!(
        codes,
        BTreeSet::from([None, Some(Vorgabefehler::Ladefehler.text().to_owned())]),
        "both outcomes in at least one case"
    );
}

/// The result of `gate::regeldatei` as in `erwartet-gate/`: `{"code", "regeldatei"}`, the file as a text.
fn regeldatei(fall: &Value) -> Value {
    let stand = Stand::aus_wert(&fall["stand"]).expect("state");
    match gate::regeldatei(&stand, fall["wer"].as_str()) {
        Ok(b) => json!({"code": null, "regeldatei": String::from_utf8(b).expect("utf-8")}),
        Err(f) => json!({"code": f.code(), "regeldatei": null}),
    }
}

#[test]
fn faelle_gate() {
    let alle = faelle("faelle-gate", "erwartet-gate");
    assert!(alle.len() >= 15, "{} cases", alle.len());
    let mut codes: BTreeSet<Option<String>> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        assert_eq!(&regeldatei(fall), soll, "{name}");
        codes.insert(soll["code"].as_str().map(str::to_owned));
    }
    let soll: BTreeSet<Option<String>> = [
        None,
        Some("ebenen.wert_ungueltig".to_owned()),
        Some("ebenen.gate_zu_gross".to_owned()),
    ]
    .into_iter()
    .collect();
    assert_eq!(codes, soll, "a file and every code in at least one case");
}

/// The text of the field `datei` of a case as bytes.
fn datei_von(fall: &Value) -> &[u8] {
    fall["datei"].as_str().expect("datei").as_bytes()
}

/// Every code of the cases in `codes` and the expected set: a result without a code and every code of the list.
fn alle_codes(codes: &BTreeSet<Option<String>>, soll: &[&str]) {
    let soll: BTreeSet<Option<String>> = std::iter::once(None)
        .chain(soll.iter().map(|c| Some((*c).to_owned())))
        .collect();
    assert_eq!(codes, &soll, "a result and every code in at least one case");
}

#[test]
fn faelle_pflichten() {
    let alle = faelle("faelle-pflichten", "erwartet-pflichten");
    assert!(alle.len() >= 10, "{} cases", alle.len());
    let mut codes: BTreeSet<Option<String>> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        let stand = Stand::aus_wert(&fall["stand"]).expect("state");
        let ist = match pflichten::datei(datei_von(fall), &stand) {
            Ok(p) => json!({
                "code": null, "schluessel": null, "einst": null,
                "pflichtendatei": String::from_utf8(p.datei).expect("utf-8"),
                "hinweise": p.kunde_unbekannt.iter().map(|i| json!({"code": KUNDE_UNBEKANNT, "index": i})).collect::<Vec<_>>(),
            }),
            Err(f) => json!({
                "code": f.code(),
                "schluessel": match f { Pflichtfehler::Wert(s) => Value::from(s), Pflichtfehler::Datei(_) => Value::Null },
                "einst": match f { Pflichtfehler::Datei(e) => Value::from(e), Pflichtfehler::Wert(_) => Value::Null },
                "pflichtendatei": null, "hinweise": [],
            }),
        };
        assert_eq!(&ist, soll, "{name}");
        codes.insert(soll["code"].as_str().map(str::to_owned));
    }
    alle_codes(
        &codes,
        &["ebenen.firmenwert_ungueltig", "ebenen.datei_ungueltig"],
    );
}

#[test]
fn faelle_inventar() {
    let alle = faelle("faelle-inventar", "erwartet-inventar");
    assert!(alle.len() >= 10, "{} cases", alle.len());
    let mut codes: BTreeSet<Option<String>> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        let stand = Stand::aus_wert(&fall["stand"]).expect("state");
        let ist = match inventar::inventar(datei_von(fall), &stand) {
            Ok(i) => json!({
                "code": null, "schluessel": null, "einst": null,
                "inventar": String::from_utf8(i.json()).expect("utf-8"),
                "export": String::from_utf8(i.export()).expect("utf-8"),
            }),
            Err(f) => json!({
                "code": f.code(),
                "schluessel": match f { Inventarfehler::Wert(s) => Value::from(s), _ => Value::Null },
                "einst": match f { Inventarfehler::Datei(e) => Value::from(e), _ => Value::Null },
                "inventar": null, "export": null,
            }),
        };
        assert_eq!(&ist, soll, "{name}");
        codes.insert(soll["code"].as_str().map(str::to_owned));
    }
    alle_codes(
        &codes,
        &[
            "ebenen.firmenwert_ungueltig",
            "ebenen.inventar_aus",
            "ebenen.datei_ungueltig",
        ],
    );
}

/// Case G-14 of the contract `gate` (`rust/spec/gate/faelle/g-14.json`, probe `eigene-liste-ersetzt-vorgabe-nicht`): the rule file of
/// the level `firma` with only `gate.sperrliste` with the one entry of the probe carries the same rules. The bytes differ only in the
/// order of the keys, so both are compared as JSON.
#[test]
fn regeldatei_traegt_die_regeln_von_g14() {
    let g14 = lies(&spec().join("../gate/faelle/g-14.json"));
    let probe = g14["proben"]
        .as_array()
        .expect("probes")
        .iter()
        .find(|p| p["name"] == "eigene-liste-ersetzt-vorgabe-nicht")
        .expect("probe");
    let roh = probe["regeln"]["text"].as_str().expect("text");
    let regeln: Value = serde_json::from_str(roh).expect("json");
    let fall = lies(&spec().join("faelle-gate/gate-g14-git-push.json"));
    let ist = regeldatei(&fall);
    let text = ist["regeldatei"].as_str().expect("file");
    assert!(text.ends_with('\n'), "{text:?}");
    let datei: Value = serde_json::from_str(text).expect("json");
    assert_eq!(datei, regeln);
    assert_eq!(datei["sperrliste"].as_array().map(Vec::len), Some(1));
    // the same rules, other bytes: the gate writes `sperrliste` before `mcp`, RFC 8785 sorts the keys
    assert_ne!(text.trim_end(), roh);
}

/// The result of `kosten::preis` as in `erwartet-kosten/`: `{"code", "preis"}`, the price as a text without a line feed.
fn preis(fall: &Value) -> Value {
    let stand = Stand::aus_wert(&fall["stand"]).expect("state");
    let route = fall["route"].as_str().expect("route");
    let modell = fall["modell"].as_str().expect("model");
    match kosten::preis(&stand, route, modell) {
        Ok(Some(p)) => {
            let text = String::from_utf8(p.bytes()).expect("utf-8");
            assert_eq!(
                serde_json::from_str::<Value>(&text).expect("json"),
                p.wert()
            );
            json!({"code": null, "preis": text})
        }
        Ok(None) => json!({"code": null, "preis": null}),
        Err(f) => json!({"code": f.code(), "preis": null}),
    }
}

#[test]
fn faelle_kosten() {
    let alle = faelle("faelle-kosten", "erwartet-kosten");
    assert!(alle.len() >= 10, "{} cases", alle.len());
    let mut arten: BTreeSet<String> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        assert_eq!(&preis(fall), soll, "{name}");
        arten.insert(match (soll["code"].as_str(), soll["preis"].is_null()) {
            (Some(c), _) => c.to_owned(),
            (None, true) => "kein Preis".to_owned(),
            (None, false) => "Preis".to_owned(),
        });
    }
    let soll: BTreeSet<String> = ["Preis", "kein Preis", "ebenen.wert_ungueltig"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        arten, soll,
        "a price, no price and every code in at least one case"
    );
}

/// The result of `auswertung::kosten` as in `erwartet-auswertung/`: `{"code", "kosten"}`.
fn auswertung_von(fall: &Value) -> Value {
    let stand = Stand::aus_wert(&fall["stand"]).expect("state");
    match auswertung::kosten(&stand) {
        Ok(k) => json!({"code": null, "kosten": k.als_wert()}),
        Err(f) => json!({"code": f.code(), "kosten": null}),
    }
}

#[test]
fn faelle_auswertung() {
    let alle = faelle("faelle-auswertung", "erwartet-auswertung");
    assert!(alle.len() >= 10, "{} cases", alle.len());
    let mut arten: BTreeSet<String> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        assert_eq!(&auswertung_von(fall), soll, "{name}");
        arten.insert(
            match (soll["code"].as_str(), soll["kosten"]["waehrung"].is_null()) {
                (Some(c), _) => c.to_owned(),
                (None, true) => "ohne Preise".to_owned(),
                (None, false) => "mit Preisen".to_owned(),
            },
        );
    }
    let soll: BTreeSet<String> = ["mit Preisen", "ohne Preise", "ebenen.wert_ungueltig"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        arten, soll,
        "a result with prices, one without and every code in at least one case"
    );
}

/// The result of `modellklassen::wirksam` as in `erwartet-modellklassen/`: `{"code", "modellklassen"}`.
fn modellklassen_von(fall: &Value) -> Value {
    let stand = Stand::aus_wert(&fall["stand"]).expect("state");
    match modellklassen::wirksam(&stand, fall["wer"].as_str()) {
        Ok(l) => {
            json!({"code": null, "modellklassen": l.iter().map(modellklassen::Modellklasse::als_wert).collect::<Vec<_>>()})
        }
        Err(f) => json!({"code": f.code(), "modellklassen": null}),
    }
}

#[test]
fn faelle_modellklassen() {
    let alle = faelle("faelle-modellklassen", "erwartet-modellklassen");
    assert!(alle.len() >= 13, "{} cases", alle.len());
    let mut arten: BTreeSet<String> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        assert_eq!(&modellklassen_von(fall), soll, "{name}");
        arten.insert(
            match (soll["code"].as_str(), soll["modellklassen"].as_array()) {
                (Some(c), _) => c.to_owned(),
                (None, Some(l)) if l.is_empty() => "leer".to_owned(),
                _ => "Auswahl".to_owned(),
            },
        );
    }
    let soll: BTreeSet<String> = ["leer", "Auswahl", "ebenen.wert_ungueltig"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        arten, soll,
        "an empty list, a selection and every code in at least one case"
    );
}

/// One case of `faelle-identitaet/` (15.23.6): the company default with the field `identitaet`, the file at the time `jetzt`, the last
/// valid file `zuvor`, then every step `setzen` on the state. On a code of the company default the steps run on a state without
/// admins, as the service does without a valid company default.
/// The outcome of rule 8 of 15.23.4 for each pseudonym of `freigaben` of the case: `null` or the code. Without a loaded company
/// default (`geladen` false) no release goes (decision of 18.12.2026, fail closed).
fn freigaben_von(
    fall: &Value,
    geladen: bool,
    abbildung: Option<&identitaet::Abbildung>,
    freigabe: &[String],
) -> Vec<Value> {
    fall["freigaben"]
        .as_array()
        .expect("releases")
        .iter()
        .map(|w| {
            let ergebnis = if geladen {
                identitaet::freigabe_pruefen(abbildung, freigabe, w.as_str().expect("pseudonym"))
            } else {
                Err(identitaet::VORGABE_UNGUELTIG)
            };
            ergebnis.err().map_or(Value::Null, |c| json!(c))
        })
        .collect()
}

/// The groups of the company file: key and members.
type Gruppenliste = Vec<(String, Vec<String>)>;

/// The classes, the groups and the values of the company file of a case of 15.23.6.
fn firma_von(fall: &Value) -> (Vec<String>, Gruppenliste, Werte) {
    let klassen: Vec<String> =
        serde_json::from_value(fall["firma"]["klassen"].clone()).expect("classes");
    let gruppen: Vec<(String, Vec<String>)> = fall["firma"]["gruppen"]
        .as_object()
        .expect("groups")
        .iter()
        .map(|(g, m)| {
            (
                g.clone(),
                serde_json::from_value(m.clone()).expect("members"),
            )
        })
        .collect();
    let werte: Werte = Stand::aus_wert(
        &json!({"klassen": [], "admins": [], "gruppen": {}, "werte": fall["werte"]}),
    )
    .expect("values")
    .werte;
    (klassen, gruppen, werte)
}

fn identitaet_von(fall: &Value) -> Value {
    let zu: BTreeMap<String, String> =
        serde_json::from_value(fall["zuordnung"].clone()).expect("mapping");
    // the platform id of each account as the system knows it; another id in the file maps to no pseudonym (15.23.2)
    let system: BTreeMap<String, String> =
        serde_json::from_value(fall["system"].clone()).expect("system");
    let mit_id = |k: &str, id: &str| {
        (system.get(k).map(String::as_str) == Some(id))
            .then(|| zu.get(k).cloned())
            .flatten()
    };
    let (klassen, gruppen, werte) = firma_von(fall);
    let leer = Stand {
        klassen: klassen.clone(),
        gruppen: gruppen.clone(),
        werte: werte.clone(),
        ..Stand::default()
    };
    let schritte = |mut stand: Stand| -> Vec<Value> {
        fall["schritte"]
            .as_array()
            .expect("steps")
            .iter()
            .map(|s| {
                let a = &s["setzen"];
                setzen(
                    &mut stand,
                    a["wer"].as_str().expect("wer"),
                    &a["bereich"],
                    &a["ebene"],
                    &a["schluessel"],
                    &a["wert"],
                )
                .als_wert()
            })
            .collect()
    };
    let fehler = |code: &str, zeilen: Vec<Value>| {
        let f = freigaben_von(fall, false, None, &[]);
        json!({"name": fall["name"], "code": code, "identitaet": null, "admins": null, "einsicht": null,
               "freigabe": null, "notfall": null, "gruppen": null, "zeilen": zeilen,
               "schritte": schritte(leer.clone()), "freigaben": f})
    };
    let bytes = serde_json::to_vec(&fall["firmenvorgabe"]).expect("bytes");
    let nach = |k: &str| zu.get(k).cloned();
    let Ok((fv, mut stand)) = vorgabe::laden(&bytes)
        .and_then(|fv| fv.stand(klassen, gruppen, werte, nach).map(|s| (fv, s)))
    else {
        return fehler(Vorgabefehler::Ladefehler.text(), Vec::new());
    };
    let mut code = None;
    let mut einsicht = Vec::new();
    let mut freigabe = Vec::new();
    let mut notfall = Vec::new();
    let mut zeilen = Vec::new();
    if let Some(abb) = &fv.identitaet {
        let jetzt = identitaet::zeit_ms(fall["jetzt"].as_str().expect("time")).expect("time");
        let datei = fall["datei"].as_str().map(str::as_bytes);
        let aktuell = identitaet::pruefen(datei, jetzt);
        let letzter = fall["zuvor"]
            .as_str()
            .map(|t| identitaet::laden(t.as_bytes()).expect("valid before"));
        let alt = identitaet::anwenden(&mut stand.clone(), abb, letzter.as_ref(), None, mit_id);
        match identitaet::anwenden(
            &mut stand,
            abb,
            aktuell.as_ref().ok(),
            letzter.as_ref(),
            mit_id,
        ) {
            Ok(neu) => {
                if let Err(f) = aktuell {
                    code = Some(f.text());
                    zeilen.push(f.zeile());
                }
                zeilen.extend(identitaet::wechsel(&alt.expect("as now"), &neu));
                einsicht = neu.einsicht;
                freigabe = neu.freigabe;
                notfall = neu.notfall;
            }
            Err(f) => return fehler(f.text(), vec![f.zeile()]),
        }
    }
    let gruppen: serde_json::Map<String, Value> = stand
        .gruppen
        .iter()
        .map(|(g, m)| (g.clone(), json!(m)))
        .collect();
    let f = freigaben_von(fall, true, fv.identitaet.as_deref(), &freigabe);
    json!({"name": fall["name"], "code": null, "identitaet": code, "admins": stand.admins, "einsicht": einsicht,
           "freigabe": freigabe, "notfall": notfall, "gruppen": gruppen, "zeilen": zeilen,
           "schritte": schritte(stand), "freigaben": f})
}

#[test]
fn faelle_identitaet() {
    let alle = faelle("faelle-identitaet", "erwartet-identitaet");
    assert!(alle.len() >= 32, "{} cases", alle.len());
    let mut codes: BTreeSet<String> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        let ist = identitaet_von(fall);
        assert_eq!(&ist, soll, "{name}");
        let freigaben = ist["freigaben"].as_array().expect("releases");
        for c in [&ist["code"], &ist["identitaet"]]
            .into_iter()
            .chain(freigaben)
        {
            if let Some(c) = c.as_str() {
                codes.insert(c.to_owned());
            }
        }
        // 15.23.4, rule 4: no account and no group name of the identity service in a line
        let mut zeilen: Vec<Value> = ist["zeilen"].as_array().expect("lines").clone();
        zeilen.extend(
            ist["schritte"]
                .as_array()
                .expect("steps")
                .iter()
                .map(|s| s["zeile"].clone()),
        );
        let text = serde_json::to_string(&zeilen).expect("text");
        // accounts, identifiers of persons and groups, group names and sources of the file and of the file before
        let dateien: Vec<Value> = [&fall["datei"], &fall["zuvor"]]
            .iter()
            .filter_map(|t| t.as_str().and_then(|t| serde_json::from_str(t).ok()))
            .collect();
        let mut verboten: Vec<String> = fall["zuordnung"]
            .as_object()
            .expect("mapping")
            .keys()
            .cloned()
            .collect();
        for k in dateien
            .iter()
            .flat_map(|d| d["konten"].as_array().into_iter().flatten())
        {
            let person = &k["person"];
            for t in [
                &k["konto"],
                &k["konto_id"],
                &person["aussteller"],
                &person["subjekt"],
            ] {
                verboten.push(t.as_str().expect("text").to_owned());
            }
            for g in k["gruppen"].as_array().expect("groups") {
                for t in [&g["quelle"], &g["kennung"], &g["name"]] {
                    verboten.extend(t.as_str().map(str::to_owned));
                }
            }
        }
        for v in &verboten {
            assert!(!text.contains(v.as_str()), "{name}: {v} stands in a line");
        }
    }
    let mut soll: BTreeSet<String> = identitaet::Identitaetsfehler::ALLE
        .iter()
        .map(|f| f.text().to_owned())
        .collect();
    soll.insert(Vorgabefehler::Ladefehler.text().to_owned());
    soll.insert(identitaet::FREIGABEROLLE_FEHLT.to_owned());
    soll.insert(identitaet::VORGABE_UNGUELTIG.to_owned());
    assert_eq!(codes, soll, "every code in at least one case");
}

/// The result of `modellfreigabe::wirksam` as in `erwartet-modellfreigabe/`: `{"code", "modellfreigabe", "modellklassen"}`, with
/// the classes of `modellklassen::wirksam` for the same state and person (A194; the case of the return shows both).
fn modellfreigabe_von(fall: &Value) -> Value {
    let stand = Stand::aus_wert(&fall["stand"]).expect("state");
    let wer = fall["wer"].as_str();
    let klassen: Vec<Value> = modellklassen::wirksam(&stand, wer)
        .expect("the classes of a case of the release are valid")
        .iter()
        .map(modellklassen::Modellklasse::als_wert)
        .collect();
    match modellfreigabe::wirksam(&stand, wer) {
        Ok(l) => json!({
            "code": null,
            "modellfreigabe": l.iter().map(modellfreigabe::Modellfreigabe::als_wert).collect::<Vec<_>>(),
            "modellklassen": klassen
        }),
        Err(f) => json!({"code": f.code(), "modellfreigabe": null, "modellklassen": klassen}),
    }
}

#[test]
fn faelle_modellfreigabe() {
    let alle = faelle("faelle-modellfreigabe", "erwartet-modellfreigabe");
    assert!(alle.len() >= 12, "{} cases", alle.len());
    let mut arten: BTreeSet<String> = BTreeSet::new();
    for (name, fall, soll) in &alle {
        assert_eq!(&modellfreigabe_von(fall), soll, "{name}");
        arten.insert(
            match (soll["code"].as_str(), soll["modellfreigabe"].as_array()) {
                (Some(c), _) => c.to_owned(),
                (None, Some(l)) if l.is_empty() => "leer".to_owned(),
                _ => "Freigabe".to_owned(),
            },
        );
    }
    let soll: BTreeSet<String> = ["leer", "Freigabe", "ebenen.wert_ungueltig"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        arten, soll,
        "an empty list, a release and every code in at least one case"
    );
}

/// The area of a case: the text `firma`, or an object with the list `teams`.
fn bereich_von(w: &Value) -> Bereich {
    if let Some(t) = w.get("teams").and_then(Value::as_array) {
        return Bereich::Teams(
            t.iter()
                .map(|x| x.as_str().expect("team").to_owned())
                .collect(),
        );
    }
    assert_eq!(w, "firma");
    Bereich::Firma
}

/// The result of `vorschau::vorschau` as in `erwartet-vorschau/`: `{"name", "bericht"}` with `anwenden` where the case has `jetzt`, or
/// `{"name", "fehler"}`. The stage of the asker comes before the contexts, as in the function.
fn vorschau_von(name: &str, fall: &Value) -> Value {
    let aktiv = Stand::aus_wert(&fall["aktiv"]).expect("state");
    let kandidat = Stand::aus_wert(&fall["kandidat"]).expect("candidate");
    let wer = fall["wer"].as_str().expect("wer");
    let kontexte = vorschau::kontexte_lesen(&fall["kontexte"]);
    let ergebnis = match &kontexte {
        Ok(k) => vorschau::vorschau(&aktiv, &kandidat, wer, &bereich_von(&fall["bereich"]), k),
        Err(_) if !aktiv.ist_admin(wer) => Err(vorschau::Vorschaufehler::NichtBefugt),
        Err(f) => Err(f.clone()),
    };
    match ergebnis {
        Ok(v) => {
            let mut aus = json!({"name": name, "bericht": v.als_wert()});
            if let Some(j) = fall.get("jetzt") {
                let jetzt_aktiv = Stand::aus_wert(&j["aktiv"]).expect("state");
                let jetzt_kandidat = Stand::aus_wert(&j["kandidat"]).expect("candidate");
                aus["anwenden"] =
                    match vorschau::anwenden_pruefen(&v, &jetzt_aktiv, &jetzt_kandidat) {
                        Ok(()) => Value::Null,
                        Err(f) => json!(f.code()),
                    };
            }
            aus
        }
        Err(f) => json!({"name": name, "fehler": f.als_wert()}),
    }
}

#[test]
fn faelle_vorschau() {
    let alle = faelle("faelle-vorschau", "erwartet-vorschau");
    assert!(alle.len() >= 30, "{} cases", alle.len());
    let mut codes: BTreeSet<String> = BTreeSet::new();
    for (datei, fall, soll) in &alle {
        let name = datei.trim_end_matches(".json");
        assert_eq!(&vorschau_von(name, fall), soll, "{name}");
        for c in [soll["fehler"]["code"].as_str(), soll["anwenden"].as_str()]
            .into_iter()
            .flatten()
        {
            codes.insert(c.to_owned());
        }
    }
    let soll: BTreeSet<String> = [
        "vorschau.nicht_befugt",
        "vorschau.anzahl",
        "vorschau.kontext_ungueltig",
        "vorschau.kandidat_ungueltig",
        "vorschau.veraltet",
        "vorschau.kandidat_anders",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(codes, soll, "every code in at least one case");
}

//! The release of models and the recognition (contract `modellwahl`, section 13, addendum A196) through [`crate::freigabe`]
//! and [`crate::erkennung`]: unit tests and the cases of `faelle-freigabe/` with `erwartet-freigabe/`.

use std::path::{Path, PathBuf};

use einstellungen::json::{Wert, feld};

use crate::erkennung::{
    Anlass, CODE_ENTFALLEN, TAKT_MS, TEXT_ENTFALLEN, Wegfall, entfallen, faellig,
};
use crate::freigabe::{Freigaben, nur_freigegebene};
use crate::{Eintrag, HOECHSTDAUER_MS, Lage, Liste, aus_wert, lage, wahl_der_werkbank};

const SPEC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/modellwahl");
const T: i64 = 1_000_000_000;

fn json(p: &Path) -> Wert {
    einstellungen::json::lesen(&std::fs::read(p).expect("read")).expect("json")
}

fn wert(text: &str) -> Wert {
    einstellungen::json::lesen(text.as_bytes()).expect("json")
}

fn objekt(w: &Wert) -> &[(String, Wert)] {
    match w {
        Wert::Objekt(o) => o,
        _ => panic!("no object"),
    }
}

fn f<'a>(w: &'a Wert, name: &str) -> &'a Wert {
    feld(objekt(w), name).unwrap_or_else(|| panic!("field {name}"))
}

fn text(w: &Wert) -> Option<&str> {
    match w {
        Wert::Text(t) => Some(t),
        _ => None,
    }
}

fn zahl(w: &Wert) -> Option<i64> {
    match w {
        Wert::Ganzzahl(z) => Some(z.parse().expect("integer")),
        _ => None,
    }
}

fn liste_von(w: &Wert) -> Liste {
    aus_wert(w).expect("valid list")
}

fn listen(w: &Wert) -> Vec<Liste> {
    match w {
        Wert::Liste(l) => l.iter().map(liste_von).collect(),
        _ => panic!("no list of lists"),
    }
}

fn o(felder: Vec<(&str, Wert)>) -> Wert {
    Wert::Objekt(felder.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// The word of a lage in the cases: the note without `modellwahl.`, `waehlbar` for lage 5.
fn wort(l: Lage) -> &'static str {
    l.hinweis()
        .and_then(|h| h.strip_prefix("modellwahl."))
        .unwrap_or("waehlbar")
}

fn hinweise(w: &[Wegfall]) -> Wert {
    Wert::Liste(w.iter().map(Wegfall::als_wert).collect())
}

/// A copilot list `gemessen` at `zeit` with every name `ja` and the efforts of the holder.
fn copilot(namen: &[&str], zeit: i64) -> Liste {
    let modelle: Vec<String> = namen
        .iter()
        .map(|n| {
            format!(
                r#"{{"modell": "{n}", "verfuegbar": "ja", "grund": null, "efforts": ["none", "low", "medium"]}}"#
            )
        })
        .collect();
    liste_von(&wert(&format!(
        r#"{{"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models", "stand": "gemessen",
            "grund": null, "gemessen_ms": {zeit}, "verworfen": 0, "abgeschnitten": false, "modelle": [{}]}}"#,
        modelle.join(", ")
    )))
}

fn freigaben(text: &str) -> Freigaben {
    Freigaben::aus_wert(&wert(text)).expect("valid release")
}

#[test]
fn without_an_entry_nothing_is_released() {
    let leer = Freigaben::default();
    assert!(!leer.freigegeben("copilot", "gpt-6-luna"));
    assert_eq!(freigaben("[]"), leer);
    let l = copilot(&["gpt-6-luna", "modell-b"], T);
    let frei = nur_freigegebene(&l, &leer);
    let keine: [Eintrag; 0] = [];
    assert_eq!(frei.modelle(), keine);
    assert_eq!(
        lage(Some(&frei), "copilot", Some("gpt-6-luna"), None, T + 1000),
        Lage::KeineWaehlbar
    );
    assert_eq!(
        lage(Some(&l), "copilot", Some("gpt-6-luna"), None, T + 1000),
        Lage::Waehlbar,
        "the list itself is waehlbar"
    );
}

#[test]
fn the_entry_of_the_model_beats_its_provider() {
    let f = freigaben(
        r#"[{"anbieter": "copilot", "neue_modelle": "sofort"},
            {"anbieter": "copilot", "modell": "gesperrt", "freigegeben": false},
            {"anbieter": "wb-lokal", "neue_modelle": "nach_freigabe"},
            {"anbieter": "wb-lokal", "modell": "frei", "freigegeben": true}]"#,
    );
    assert!(
        f.freigegeben("copilot", "neu"),
        "sofort releases a new model"
    );
    assert!(!f.freigegeben("copilot", "gesperrt"));
    assert!(f.freigegeben("wb-lokal", "frei"));
    assert!(!f.freigegeben("wb-lokal", "neu"));
    assert!(
        !f.freigegeben("anderer", "frei"),
        "the same model at another provider"
    );
    assert!(
        f.freigegeben("copilot", "GESPERRT"),
        "another name: the entry of the provider holds"
    );
    assert!(
        !f.freigegeben("wb-lokal", "FREI"),
        "names count byte for byte"
    );
    let e = Freigaben::aus_eintraegen([
        ("copilot".to_owned(), None, true),
        ("copilot".to_owned(), Some("gesperrt".to_owned()), false),
        ("wb-lokal".to_owned(), None, false),
        ("wb-lokal".to_owned(), Some("frei".to_owned()), true),
    ]);
    assert_eq!(e, f, "entries and JSON give the same release");
}

#[test]
fn the_form_of_the_release() {
    assert!(
        Freigaben::aus_wert(&wert(
            r#"[{"anbieter": "copilot", "neue_modelle": "sofort", "herkunft": "firma"},
                {"anbieter": "copilot", "modell": "m", "freigegeben": false, "herkunft": "gruppe g-eins"}]"#
        ))
        .is_some(),
        "the form of regelebenen::modellfreigabe::wirksam"
    );
    for schlecht in [
        "{}",
        "null",
        r#"["copilot"]"#,
        r#"[{"anbieter": "copilot"}]"#,
        r#"[{"anbieter": "copilot", "neue_modelle": "immer"}]"#,
        r#"[{"anbieter": "copilot", "neue_modelle": true}]"#,
        r#"[{"anbieter": "copilot", "neue_modelle": "sofort", "modell": "m"}]"#,
        r#"[{"anbieter": "copilot", "neue_modelle": "sofort", "herkunft": 1}]"#,
        r#"[{"anbieter": "copilot", "neue_modelle": "sofort", "route": "r"}]"#,
        r#"[{"anbieter": "copilot", "modell": "m"}]"#,
        r#"[{"anbieter": "copilot", "freigegeben": true}]"#,
        r#"[{"anbieter": "copilot", "modell": "m", "freigegeben": "ja"}]"#,
        r#"[{"anbieter": "copilot", "modell": null, "freigegeben": true}]"#,
        r#"[{"anbieter": "copilot", "modell": "", "freigegeben": true}]"#,
        r#"[{"anbieter": "copilot", "modell": "m n", "freigegeben": true}]"#,
        r#"[{"anbieter": "Copilot", "neue_modelle": "sofort"}]"#,
        r#"[{"anbieter": "", "neue_modelle": "sofort"}]"#,
        r#"[{"neue_modelle": "sofort"}]"#,
        r#"[{"anbieter": "copilot", "neue_modelle": "sofort"}, {"anbieter": "copilot", "neue_modelle": "nach_freigabe"}]"#,
        r#"[{"anbieter": "copilot", "modell": "m", "freigegeben": true}, {"anbieter": "copilot", "modell": "m", "freigegeben": true}]"#,
    ] {
        assert!(Freigaben::aus_wert(&wert(schlecht)).is_none(), "{schlecht}");
    }
    let lang = "m".repeat(129);
    assert!(
        Freigaben::aus_wert(&wert(&format!(
            r#"[{{"anbieter": "copilot", "modell": "{lang}", "freigegeben": true}}]"#
        )))
        .is_none()
    );
    let a = "a".repeat(64);
    assert!(
        Freigaben::aus_wert(&wert(&format!(
            r#"[{{"anbieter": "{a}", "neue_modelle": "sofort"}}]"#
        )))
        .is_some()
    );
    assert!(
        Freigaben::aus_wert(&wert(&format!(
            r#"[{{"anbieter": "{a}a", "neue_modelle": "sofort"}}]"#
        )))
        .is_none()
    );
}

#[test]
fn only_released_models_stay_and_the_list_keeps_its_fields() {
    let l = copilot(&["gpt-6-luna", "modell-neu", "modell-b"], T);
    let f = freigaben(
        r#"[{"anbieter": "copilot", "neue_modelle": "nach_freigabe"},
            {"anbieter": "copilot", "modell": "modell-b", "freigegeben": true}]"#,
    );
    let frei = nur_freigegebene(&l, &f);
    assert_eq!(
        frei.modelle()
            .iter()
            .map(Eintrag::modell)
            .collect::<Vec<_>>(),
        ["modell-b"]
    );
    assert_eq!(
        (frei.harness(), frei.anbieter(), frei.quelle(), frei.stand()),
        (l.harness(), l.anbieter(), l.quelle(), l.stand())
    );
    assert_eq!(
        (frei.gemessen_ms(), frei.verworfen(), frei.abgeschnitten()),
        (l.gemessen_ms(), l.verworfen(), l.abgeschnitten())
    );
    assert!(crate::regeln_gelten(&frei), "the list stays valid");
    assert_eq!(
        lage(Some(&frei), "copilot", Some("modell-neu"), None, T + 1000),
        Lage::ModellNichtWaehlbar
    );
    assert_eq!(
        lage(Some(&frei), "copilot", Some("modell-b"), None, T + 1000),
        Lage::Waehlbar
    );
    assert_eq!(
        wahl_der_werkbank(Some(&frei), "copilot", None, None, T + 1000),
        Some("modell-b")
    );
    assert_eq!(
        lage(
            Some(&frei),
            "copilot",
            Some("modell-b"),
            None,
            T + HOECHSTDAUER_MS + 1
        ),
        Lage::NichtGeprueft,
        "the release does not make an old list young"
    );
}

#[test]
fn the_rule_of_when_the_holder_measures() {
    for anlass in [Anlass::Start, Anlass::Anfrage] {
        assert!(faellig(anlass, Some(T), T));
        assert!(faellig(anlass, None, T));
    }
    assert!(faellig(Anlass::Takt, None, T));
    assert!(!faellig(Anlass::Takt, Some(T), T));
    assert!(!faellig(Anlass::Takt, Some(T), T + TAKT_MS - 1));
    assert!(faellig(Anlass::Takt, Some(T), T + TAKT_MS));
    assert!(faellig(Anlass::Takt, Some(T + 1), T), "the clock went back");
    assert!(faellig(Anlass::Takt, Some(i64::MIN), i64::MAX));
    const {
        assert!(
            TAKT_MS < HOECHSTDAUER_MS,
            "a daily list never ages out between two measurements"
        );
    }
    assert_eq!(
        ["start", "takt", "anfrage", "jetzt"].map(Anlass::aus_wort),
        [
            Some(Anlass::Start),
            Some(Anlass::Takt),
            Some(Anlass::Anfrage),
            None
        ]
    );
}

#[test]
fn a_model_that_is_gone_gives_one_note_per_provider() {
    let alt = copilot(&["z-modell", "a-modell", "b-modell", "modell-x"], T);
    let neu = copilot(&["modell-x"], T + 5000);
    let w = entfallen(std::slice::from_ref(&alt), std::slice::from_ref(&neu));
    assert_eq!(
        w,
        [Wegfall {
            anbieter: "copilot".to_owned(),
            modelle: vec![
                "a-modell".to_owned(),
                "b-modell".to_owned(),
                "z-modell".to_owned()
            ],
            gemessen_ms: T + 5000,
        }]
    );
    assert_eq!(
        w[0].als_wert(),
        o(vec![
            ("code", Wert::Text(CODE_ENTFALLEN.to_owned())),
            ("anbieter", Wert::Text("copilot".to_owned())),
            (
                "modelle",
                Wert::Liste(
                    ["a-modell", "b-modell", "z-modell"]
                        .map(|m| Wert::Text(m.to_owned()))
                        .to_vec()
                )
            ),
            ("gemessen_ms", Wert::Ganzzahl((T + 5000).to_string())),
            ("text", Wert::Text(TEXT_ENTFALLEN.to_owned())),
        ])
    );
    assert!(TEXT_ENTFALLEN.contains("nicht mehr wählbar"));
    let kein: [Wegfall; 0] = [];
    assert_eq!(
        entfallen(std::slice::from_ref(&neu), std::slice::from_ref(&alt)),
        kein
    );
    assert_eq!(entfallen(std::slice::from_ref(&alt), &[]), kein);
    assert_eq!(entfallen(&[], std::slice::from_ref(&neu)), kein);
    let mut abgeschnitten = neu.clone();
    abgeschnitten.abgeschnitten = true;
    assert_eq!(
        entfallen(std::slice::from_ref(&alt), &[abgeschnitten]),
        kein
    );
}

/// The result of one case in the words of `erwartet-freigabe/` (section 13).
fn urteil(fall: &Wert) -> Wert {
    let fr = |w: &Wert| Freigaben::aus_wert(w).unwrap_or_default();
    match text(f(fall, "art")) {
        Some("freigabe") => {
            let freigaben = fr(f(fall, "freigaben"));
            let liste = liste_von(f(fall, "liste"));
            let frei = nur_freigegebene(&liste, &freigaben);
            let harness = text(f(fall, "harness")).expect("harness");
            let modell = text(f(fall, "modell")).expect("model");
            let effort = text(f(fall, "effort"));
            let jetzt = zahl(f(fall, "jetzt_ms")).expect("now");
            let werkbank = wahl_der_werkbank(Some(&frei), harness, None, effort, jetzt);
            o(vec![
                (
                    "lage",
                    Wert::Text(
                        wort(lage(Some(&frei), harness, Some(modell), effort, jetzt)).to_owned(),
                    ),
                ),
                (
                    "freigegeben",
                    Wert::Bool(freigaben.freigegeben(liste.anbieter(), modell)),
                ),
                (
                    "werkbank",
                    werkbank.map_or(Wert::Null, |m| Wert::Text(m.to_owned())),
                ),
            ])
        }
        Some("wegfall") => o(vec![(
            "hinweise",
            hinweise(&entfallen(&listen(f(fall, "alt")), &listen(f(fall, "neu")))),
        )]),
        Some("wiederkehr") => {
            let freigaben = fr(f(fall, "freigaben"));
            let harness = text(f(fall, "harness")).expect("harness");
            let modell = text(f(fall, "modell")).expect("model");
            let effort = text(f(fall, "effort"));
            let mut vorher: Vec<Liste> = Vec::new();
            let mut schritte = Vec::new();
            for l in listen(f(fall, "messungen")) {
                let jetzt = l.gemessen_ms().expect("measured") + 1000;
                let frei = nur_freigegebene(&l, &freigaben);
                let stufe = lage(Some(&frei), harness, Some(modell), effort, jetzt);
                schritte.push(o(vec![
                    ("lage", Wert::Text(wort(stufe).to_owned())),
                    (
                        "hinweise",
                        hinweise(&entfallen(&vorher, std::slice::from_ref(&l))),
                    ),
                ]));
                vorher = vec![l];
            }
            o(vec![("schritte", Wert::Liste(schritte))])
        }
        Some("erkennung") => {
            let anlass = Anlass::aus_wort(text(f(fall, "anlass")).expect("occasion"))
                .expect("known occasion");
            let letzte = zahl(f(fall, "letzte_ms"));
            let jetzt = zahl(f(fall, "jetzt_ms")).expect("now");
            o(vec![(
                "faellig",
                Wert::Bool(faellig(anlass, letzte, jetzt)),
            )])
        }
        andere => panic!("kind {andere:?}"),
    }
}

#[test]
fn the_36_cases_of_release_and_recognition_run_through_the_reader() {
    let mut namen: Vec<PathBuf> = std::fs::read_dir(Path::new(SPEC).join("faelle-freigabe"))
        .expect("faelle-freigabe")
        .map(|e| e.expect("entry").path())
        .collect();
    namen.sort();
    let mut fehler = Vec::new();
    let mut arten = [0_usize; 4];
    for pfad in &namen {
        let name = pfad
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let fall = json(pfad);
        let art = ["freigabe", "wegfall", "wiederkehr", "erkennung"]
            .iter()
            .position(|a| text(f(&fall, "art")) == Some(a))
            .unwrap_or_else(|| panic!("{name}: kind"));
        arten[art] += 1;
        let soll = json(&Path::new(SPEC).join("erwartet-freigabe").join(&name));
        let ist = urteil(&fall);
        if ist != soll {
            fehler.push(format!("{name}: {ist:?} != {soll:?}"));
        }
    }
    assert!(fehler.is_empty(), "{fehler:#?}");
    assert_eq!((namen.len(), arten), (36, [17, 10, 3, 6]));
}

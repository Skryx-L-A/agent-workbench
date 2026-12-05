//! The cases of kind `paar` and the fixed table of the contract `modellwahl` (section 10, addendum A199) through
//! [`crate::paar`].

use std::path::{Path, PathBuf};

use einstellungen::json::{Wert, feld};

use crate::paar::{
    self, Belegt, CODE_PAAR_NICHT_ERLAUBT, CODE_PAAR_UNGUELTIG, FASSUNG_FAEHIGKEITEN, Faehigkeit,
    Paar, RAENGE, Sperre, TABELLE,
};

const SPEC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/modellwahl");

fn json(p: &Path) -> Wert {
    einstellungen::json::lesen(&std::fs::read(p).expect("read")).expect("json")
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

fn texte(w: &Wert) -> Vec<String> {
    match w {
        Wert::Liste(l) => l
            .iter()
            .map(|x| text(x).expect("text").to_owned())
            .collect(),
        _ => panic!("no list"),
    }
}

/// One recipient as (provider, model, role).
type Empfaenger = (String, String, String);

/// The result in the words of `erwartet-paar/`: a start with its recipients, or a block with code and reason.
#[derive(Debug, PartialEq, Eq)]
enum Ergebnis {
    Start(Vec<Empfaenger>),
    Gesperrt(String, String),
}

fn erwartet(w: &Wert) -> Ergebnis {
    match text(f(w, "ergebnis")) {
        Some("start") => {
            let Wert::Liste(l) = f(w, "empfaenger") else {
                panic!("recipients")
            };
            Ergebnis::Start(
                l.iter()
                    .map(|e| {
                        (
                            text(f(e, "anbieter")).expect("provider").to_owned(),
                            text(f(e, "modell")).expect("model").to_owned(),
                            text(f(e, "rolle")).expect("role").to_owned(),
                        )
                    })
                    .collect(),
            )
        }
        Some("gesperrt") => Ergebnis::Gesperrt(
            text(f(w, "code")).expect("code").to_owned(),
            text(f(w, "grund")).expect("reason").to_owned(),
        ),
        andere => panic!("result {andere:?}"),
    }
}

/// The question to the gate of stage 16a over the entries of `modellklassen` on a cloud route (the entry of the model
/// before the entry of the provider), as `pruefen.py` reckons it; the full rule is the one of contract `datentor`.
fn tor(fall: &Wert, empfaenger: &[Empfaenger]) -> bool {
    let Wert::Objekt(_) = f(fall, "kunde") else {
        return true;
    };
    let klasse = text(f(f(fall, "kunde"), "klasse")).expect("class");
    let Wert::Liste(eintraege) = f(fall, "modellklassen") else {
        panic!("modellklassen")
    };
    empfaenger.iter().all(|(an, m, _)| {
        let von = |mit_modell: bool| {
            eintraege.iter().find(|x| {
                text(f(x, "anbieter")) == Some(an.as_str())
                    && match feld(objekt(x), "modell") {
                        Some(w) => mit_modell && text(w) == Some(m.as_str()),
                        None => !mit_modell,
                    }
            })
        };
        von(true)
            .or_else(|| von(false))
            .is_some_and(|x| texte(f(x, "klassen")).iter().any(|k| k == klasse))
    })
}

fn urteil(fall: &Wert) -> Ergebnis {
    let harness = text(f(fall, "harness")).expect("harness");
    let anbieter = text(f(fall, "anbieter")).expect("provider");
    let modell = text(f(fall, "modell")).expect("model");
    let mut empfaenger = vec![(
        anbieter.to_owned(),
        modell.to_owned(),
        "arbeitet".to_owned(),
    )];
    if let Some(berater) = feld(objekt(fall), "berater").and_then(text) {
        let paare: Result<Vec<Paar>, ()> = match f(fall, "modellpaare") {
            Wert::Liste(l) => Ok(l
                .iter()
                .map(|p| Paar {
                    anbieter: text(f(p, "anbieter")).expect("provider").to_owned(),
                    arbeitet: text(f(p, "arbeitet")).expect("working").to_owned(),
                    beraet: text(f(p, "beraet")).expect("adviser").to_owned(),
                })
                .collect()),
            _ => Err(()),
        };
        if let Err(s) = paar::pruefen(
            harness,
            anbieter,
            modell,
            berater,
            paare.as_deref().ok().ok_or(()),
        ) {
            return Ergebnis::Gesperrt(s.code().to_owned(), s.grund().to_owned());
        }
        empfaenger.push((anbieter.to_owned(), berater.to_owned(), "beraet".to_owned()));
    }
    if tor(fall, &empfaenger) {
        Ergebnis::Start(empfaenger)
    } else {
        Ergebnis::Gesperrt(
            "start.kunde_route_gesperrt".to_owned(),
            "klasse-nicht-fuer-modell".to_owned(),
        )
    }
}

#[test]
fn the_18_cases_of_kind_paar_run_through_the_rule() {
    let mut namen: Vec<PathBuf> = std::fs::read_dir(Path::new(SPEC).join("faelle-paar"))
        .expect("faelle-paar")
        .map(|e| e.expect("entry").path())
        .collect();
    namen.sort();
    let mut fehler = Vec::new();
    let (mut start, mut ungueltig, mut nicht_erlaubt, mut tor) = (0, 0, 0, 0);
    for pfad in &namen {
        let name = pfad
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let fall = json(pfad);
        assert_eq!(text(f(&fall, "art")), Some("paar"), "{name}");
        let soll = erwartet(&json(&Path::new(SPEC).join("erwartet-paar").join(&name)));
        match &soll {
            Ergebnis::Start(_) => start += 1,
            Ergebnis::Gesperrt(c, _) if c == CODE_PAAR_UNGUELTIG => ungueltig += 1,
            Ergebnis::Gesperrt(c, _) if c == CODE_PAAR_NICHT_ERLAUBT => nicht_erlaubt += 1,
            Ergebnis::Gesperrt(..) => tor += 1,
        }
        let ist = urteil(&fall);
        if ist != soll {
            fehler.push(format!("{name}: {ist:?} != {soll:?}"));
        }
    }
    assert!(fehler.is_empty(), "{fehler:#?}");
    assert_eq!(
        (namen.len(), start, ungueltig, nicht_erlaubt, tor),
        (18, 7, 7, 3, 1)
    );
}

fn eigene(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| (*s).to_owned()).collect()
}

fn faehigkeit_gleich(name: &str, ist: &Faehigkeit, soll: &Wert) {
    assert_eq!(
        Some(ist.verfuegbar.wort()),
        text(f(soll, "verfuegbar")),
        "{name}"
    );
    assert_eq!(ist.weg, text(f(soll, "weg")), "{name}");
    match f(soll, "bedingung") {
        Wert::Null => {
            assert!(
                ist.anbieter.is_empty() && ist.modelle.is_empty() && !ist.experimentell,
                "{name}"
            );
        }
        b => {
            let liste = |k: &str| feld(objekt(b), k).map(texte).unwrap_or_default();
            assert_eq!(eigene(ist.anbieter), liste("anbieter"), "{name}");
            assert_eq!(eigene(ist.modelle), liste("modelle"), "{name}");
            assert_eq!(
                ist.experimentell,
                matches!(feld(objekt(b), "experimentell"), Some(Wert::Bool(true))),
                "{name}"
            );
        }
    }
}

#[test]
fn the_table_equals_the_file_of_the_contract() {
    let datei = json(&Path::new(SPEC).join("faehigkeiten.json"));
    assert_eq!(
        f(&datei, "fassung"),
        &Wert::Ganzzahl(FASSUNG_FAEHIGKEITEN.to_string())
    );
    let zeilen = objekt(f(&datei, "harnesses"));
    assert_eq!(zeilen.len(), TABELLE.len());
    for (harness, soll) in zeilen {
        let ist = paar::zeile(harness).unwrap_or_else(|| panic!("row {harness}"));
        assert_eq!(Some(ist.version), text(f(soll, "version")), "{harness}");
        for (spalte, faehigkeit) in [
            ("advisor", &ist.advisor),
            ("subagent_modell", &ist.subagent_modell),
            ("effort", &ist.effort),
            ("schnell", &ist.schnell),
            ("json_tokens", &ist.json_tokens),
        ] {
            faehigkeit_gleich(&format!("{harness}.{spalte}"), faehigkeit, f(soll, spalte));
        }
    }
    let raenge = objekt(f(&datei, "raenge"));
    assert_eq!(raenge.len(), RAENGE.len());
    for (modell, r) in raenge {
        assert_eq!(
            paar::rang(modell).map(|x| u8::to_string(&x)),
            match r {
                Wert::Ganzzahl(t) => Some(t.clone()),
                _ => None,
            },
            "{modell}"
        );
    }
}

#[test]
fn only_ja_is_selectable_and_each_reason_has_its_code() {
    assert_eq!(Belegt::Nein.wort(), "nein");
    assert_eq!(Belegt::NichtBelegt.wort(), "nicht_belegt");
    assert!(paar::zeile("anderer").is_none());
    assert_eq!(paar::rang("opus"), None);
    let alle = [
        (Sperre::Auto, CODE_PAAR_UNGUELTIG, "auto"),
        (
            Sperre::AdvisorNichtJa,
            CODE_PAAR_UNGUELTIG,
            "advisor_nicht_ja",
        ),
        (
            Sperre::AnbieterOhneAdvisor,
            CODE_PAAR_UNGUELTIG,
            "anbieter_ohne_advisor",
        ),
        (Sperre::RangUnbekannt, CODE_PAAR_UNGUELTIG, "rang_unbekannt"),
        (
            Sperre::BeraterNiedriger,
            CODE_PAAR_UNGUELTIG,
            "berater_niedriger",
        ),
        (
            Sperre::PaareNichtLesbar,
            CODE_PAAR_NICHT_ERLAUBT,
            "paare_nicht_lesbar",
        ),
        (Sperre::PaarFehlt, CODE_PAAR_NICHT_ERLAUBT, "paar_fehlt"),
    ];
    for (s, code, grund) in alle {
        assert_eq!((s.code(), s.grund()), (code, grund), "{s:?}");
    }
    // A pair of another provider with the same models is not the pair (the provider is part of the key).
    let paare = [Paar {
        anbieter: "anthropic-aws".to_owned(),
        arbeitet: "claude-haiku-5-5".to_owned(),
        beraet: "claude-opus-5-5".to_owned(),
    }];
    assert_eq!(
        paar::pruefen(
            "claude",
            "anthropic",
            "claude-haiku-5-5",
            "claude-opus-5-5",
            Ok(&paare)
        ),
        Err(Sperre::PaarFehlt)
    );
    assert_eq!(
        paar::pruefen(
            "claude",
            "anthropic-aws",
            "claude-haiku-5-5",
            "claude-opus-5-5",
            Ok(&paare)
        ),
        Ok(())
    );
    // The working model alone without a rank blocks too.
    assert_eq!(
        paar::pruefen(
            "claude",
            "anthropic",
            "haiku",
            "claude-opus-5-5",
            Ok(&paare)
        ),
        Err(Sperre::RangUnbekannt)
    );
}

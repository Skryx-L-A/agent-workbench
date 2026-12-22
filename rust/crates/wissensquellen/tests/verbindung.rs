//! The state of two git sources with the same origin (`verbindung_lage`, section 5 of the contract): the root commits are
//! compared only when they are known.
//!
//! What each test shows:
//!
//! - Two sources with the same full root commit: the second is `doppelter-ursprung`, the first stays ready
//!   (`gleicher_ursprung_mit_vollen_commits_ist_doppelt`).
//! - A root commit that is no full commit is not known: both sources stay ready
//!   (`unbekannter_ursprung_wird_nicht_verglichen`).
//! - An empty set of root commits is not known: both sources stay ready (`leerer_ursprung_wird_nicht_verglichen`).

use std::collections::{BTreeMap, BTreeSet};

use datentor::Vorgabe;
use serde_json::json;
use uebergang::klassen::Klassen;
use wissensquellen::Quellendatei;
use wissensquellen::verbindung::{Lage, Probe, Status, verbindung_lage};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn klassen() -> Klassen {
    let namen = ["oeffentlich", "intern", "vertraulich"]
        .map(str::to_owned)
        .to_vec();
    let v = Vorgabe::neu(namen, None, Vec::new(), Vec::new(), Vec::new()).expect("settings");
    Klassen::aus_vorgabe(&v)
}

/// Two git sources `a` and `b`: two copies of one history at two locations, which the file accepts (the same location twice
/// is refused as `doppelt`).
fn quellen() -> Quellendatei {
    let eintrag = |repo: &str| {
        json!({
            "art": "git-repo",
            "ort": {"repo": repo, "zweig": "main"},
            "datenklasse": "intern",
        })
    };
    let wert = json!({
        "fassung": 1,
        "quellen": {
            "a": eintrag("/srv/wissen.git"),
            "b": eintrag("/srv/spiegel.git"),
        },
    });
    let bytes = serde_json::to_vec(&wert).expect("bytes");
    Quellendatei::lesen(&bytes, &klassen()).expect("a valid source file")
}

fn lesbar() -> Probe {
    Probe {
        erreichbar: true,
        lesbar: true,
        schreibbar: false,
    }
}

/// The root commits of both sources are the given texts.
fn ursprung(werte: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    let menge: BTreeSet<String> = werte.iter().map(|w| (*w).to_owned()).collect();
    ["a", "b"]
        .into_iter()
        .map(|s| (s.to_owned(), menge.clone()))
        .collect()
}

/// The state of each source.
fn zustand(ursprung: &BTreeMap<String, BTreeSet<String>>) -> BTreeMap<String, Status> {
    let hub = BTreeSet::new();
    let gesperrt = BTreeSet::new();
    let proben: BTreeMap<String, Probe> = ["a", "b"]
        .into_iter()
        .map(|s| (s.to_owned(), lesbar()))
        .collect();
    let lage = Lage {
        hub_server: &hub,
        gesperrt: &gesperrt,
        proben: &proben,
        ursprung,
    };
    verbindung_lage(&quellen(), &lage)
        .quellen
        .into_iter()
        .map(|(s, v)| (s, v.status))
        .collect()
}

#[test]
fn gleicher_ursprung_mit_vollen_commits_ist_doppelt() {
    let status = zustand(&ursprung(&[COMMIT]));
    assert_eq!(status["a"], Status::Bereit);
    assert_eq!(status["b"], Status::DoppelterUrsprung);
}

#[test]
fn unbekannter_ursprung_wird_nicht_verglichen() {
    let status = zustand(&ursprung(&["kein-voller-commit"]));
    assert_eq!(status["a"], Status::Bereit);
    assert_eq!(status["b"], Status::Bereit);
}

#[test]
fn leerer_ursprung_wird_nicht_verglichen() {
    let status = zustand(&ursprung(&[]));
    assert_eq!(status["a"], Status::Bereit);
    assert_eq!(status["b"], Status::Bereit);
}

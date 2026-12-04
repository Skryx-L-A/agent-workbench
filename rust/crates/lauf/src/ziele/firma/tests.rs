//! The mapping of the answer of the reader onto the state of step 4b (contract 2, "Vergleich in Schritt 4b", point "Bezug" and
//! "Fehler beim Bezug und im Lader"; decision of the orchestrator, 04.12.2026), and the place of the company default per build.

use regelebenen::Stand;
use regelebenen::vorgabe::{self, Vorgabefehler};
use serde_json::{Value, json};

use super::*;
use crate::ziele::admin::Firmenstand;

fn klassen() -> Vec<String> {
    ["oeffentlich", "intern", "kundendaten"]
        .map(str::to_owned)
        .to_vec()
}

/// The answer of the reader for a file with this content (H4 of `regelebenen`, as the reader calls it).
fn geladen(inhalt: &Value) -> Result<Option<Firmenvorgabe>, Vorgabefehler> {
    vorgabe::laden(&serde_json::to_vec(inhalt).expect("bytes")).map(Some)
}

#[test]
fn a_loaded_file_is_the_state_with_its_values_of_the_firm() {
    let werte = json!({
        "optionen.copilot_ohne_rueckfrage": true,
        "effort.grenzen": [{"harness": "copilot", "klasse": "intern", "erlaubt": ["low"]}],
    });
    let stand = abbilden(
        geladen(&json!({"admins": [], "leseklassen": [], "werte": werte})),
        &klassen(),
    );
    let Firmenstand::Da(s) = stand else {
        panic!("loaded: {stand:?}");
    };
    assert_eq!(s.klassen, klassen());
    assert_eq!(s.admins, Vec::<String>::new());
    assert_eq!(s.gruppen, Vec::<(String, Vec<String>)>::new());
    assert_eq!(
        s.werte.firma.get("optionen.copilot_ohne_rueckfrage"),
        Some(&json!(true))
    );
    assert_eq!(
        s.werte.firma.get("effort.grenzen"),
        Some(&werte["effort.grenzen"])
    );
    // the list of the readers stays empty: this program needs no pseudonym
    assert_eq!(s.werte.firma.get("leseklassen"), Some(&json!([])));
    assert!(s.werte.gruppen.is_empty() && s.werte.nutzer.is_empty());
}

#[test]
fn admins_and_entries_of_persons_need_no_pseudonym() {
    // the service maps these accounts; here nobody is mapped, and the file is loaded all the same
    let inhalt = json!({
        "admins": ["konto-admin"],
        "leseklassen": [{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}],
        "werte": {"optionen.copilot_telemetrie": false},
    });
    let Firmenstand::Da(s) = abbilden(geladen(&inhalt), &klassen()) else {
        panic!("loaded");
    };
    assert_eq!(s.admins, Vec::<String>::new());
    assert_eq!(s.werte.firma.get("leseklassen"), Some(&json!([])));
    assert_eq!(
        s.werte.firma.get("optionen.copilot_telemetrie"),
        Some(&json!(false))
    );
}

#[test]
fn a_file_without_values_is_the_state_without_values() {
    let stand = abbilden(
        geladen(&json!({"admins": [], "leseklassen": []})),
        &klassen(),
    );
    let mut erwartet = Stand {
        klassen: klassen(),
        ..Stand::default()
    };
    erwartet
        .werte
        .firma
        .insert("leseklassen".to_owned(), json!([]));
    assert_eq!(stand, Firmenstand::Da(erwartet));
}

#[test]
fn a_value_outside_the_catalogue_is_invalid() {
    for werte in [
        json!({"optionen.copilot_telemetrie": "an"}),
        // a class the settings file does not name
        json!({"effort.grenzen": [{"harness": "copilot", "klasse": "geheim", "erlaubt": ["low"]}]}),
        // an effort the harness does not know
        json!({"effort.grenzen": [{"harness": "copilot", "erlaubt": ["off"]}]}),
    ] {
        let inhalt = json!({"admins": [], "leseklassen": [], "werte": werte});
        assert_eq!(
            abbilden(geladen(&inhalt), &klassen()),
            Firmenstand::Ungueltig,
            "{werte}"
        );
    }
    // the same limit with a class of the settings file is valid
    let gut = json!({"admins": [], "leseklassen": [], "werte":
        {"effort.grenzen": [{"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]}]}});
    assert!(matches!(
        abbilden(geladen(&gut), &klassen()),
        Firmenstand::Da(_)
    ));
}

#[test]
fn the_codes_of_the_reader_map_onto_unsafe_and_invalid() {
    assert_eq!(
        abbilden(Err(Vorgabefehler::DateiUnsicher), &klassen()),
        Firmenstand::Unsicher
    );
    assert_eq!(
        abbilden(Err(Vorgabefehler::Ladefehler), &klassen()),
        Firmenstand::Ungueltig
    );
    // a broken file gives the load error of H4
    assert_eq!(
        abbilden(vorgabe::laden(b"kein json").map(Some), &klassen()),
        Firmenstand::Ungueltig
    );
    // "fehlt" of the reader: no values of the firm
    assert_eq!(abbilden(Ok(None), &klassen()), Firmenstand::Fehlt);
}

#[test]
fn the_place_under_windows_is_the_file_in_admin() {
    assert_eq!(
        pfad_windows(r"C:\ProgramData\agent-workbench"),
        r"C:\ProgramData\agent-workbench\admin\firmenvorgabe.json"
    );
    // the level of this program and of the reader is the same
    assert_eq!(
        crate::konfig_form::EBENE_WINDOWS,
        vorgabe_leser::EBENE_WINDOWS
    );
}

#[cfg(unix)]
#[test]
fn the_place_of_each_build() {
    let (pfad, eigner) = ort().expect("a place");
    assert!(pfad.ends_with("/firmenvorgabe.json"), "{pfad}");
    if cfg!(feature = "pruefbau") {
        let programm = std::env::current_exe()
            .and_then(|p| p.canonicalize())
            .expect("program");
        let neben = programm
            .parent()
            .expect("folder")
            .join("firmenvorgabe.json");
        assert_eq!(pfad, neben.to_string_lossy());
        assert_eq!(
            eigner,
            vorgabe_leser::Eigner::pruefmodus(rustix::process::geteuid().as_raw())
        );
    } else {
        assert_eq!(pfad, FIRMENVORGABE_PFAD);
        assert_eq!(eigner, vorgabe_leser::Eigner::helfer());
    }
    assert_eq!(
        FIRMENVORGABE_PFAD,
        "/etc/werkbank/vorgabe/firmenvorgabe.json"
    );
}

#[cfg(unix)]
#[test]
fn reading_a_missing_file_has_no_values_of_the_firm() {
    // no file is next to the test program, and its folder is the own one: the reader answers "fehlt"
    if cfg!(feature = "pruefbau") {
        let (pfad, _) = ort().expect("a place");
        assert!(!std::path::Path::new(&pfad).exists(), "{pfad}");
        assert_eq!(lesen(&klassen()), Firmenstand::Fehlt);
    }
}

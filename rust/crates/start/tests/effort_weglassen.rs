//! Outside tests: the effort `weglassen` (contract 1, "Effort weglassen"; decision of the orchestrator, 28.11.2026).
//!
//! Only `copilot` with a model may leave out the effort. Then the effort passed on is none at all, not the fallback
//! `none` and not a default of the admins, and the line `lauf.harness` shows `weglassen`. Stage 18 takes the form where
//! the effort the CLI then sends (`medium`) would be valid. Every other harness refuses the value in stage 13a; without a
//! model it is stage 13b.

use einstellungen::lesen as lesen_einstellungen;
use start::{
    COPILOT_OHNE_OPTION, COPILOT_RUECKFALL, EFFORT_WEGLASSEN, Startform, effort, effort_angabe,
    pruefen, schreiben,
};

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_anfrage(bytes: &[u8]) -> Result<start::Startanfrage, start::Fehler> {
    start::lesen_anfrage_nach(bytes, start::Pfadform::Posix)
}

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_datei(bytes: &[u8]) -> Result<start::Startdatei, start::Fehler> {
    start::lesen_datei_nach(bytes, start::Pfadform::Posix)
}

const OHNE_BLOCK: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten",
"routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","modell":"gpt-6-luna","netzziele":[]},
{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],
"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],
"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// The settings with the given list of limits of the block `effort`.
fn mit_grenzen(grenzen: &str) -> einstellungen::Einstellungen {
    let text = OHNE_BLOCK.replacen(
        "\"kundendaten_an_cloud\"",
        &format!("\"effort\":{{\"grenzen\":[{grenzen}]}},\"kundendaten_an_cloud\""),
        1,
    );
    lesen_einstellungen(text.as_bytes()).expect("settings")
}

/// A start file of version 2 of `harness` with the given JSON text for the model and the effort.
fn datei(harness: &str, modell: &str, effort: &str) -> String {
    let (route, modell) = match harness {
        "pi" | "opencode" => ("lokal-beispiel", "\"qwen3:8b\""),
        _ => ("cloud-beispiel", modell),
    };
    format!(
        "{{\"fassung\":2,\"sitzung\":\"s-2\",\"harness\":\"{harness}\",\"modell\":{modell},\"route\":\"{route}\",\
         \"kunde\":null,\"arbeitsordner\":\"/heim/beispiel/projekt\",\"effort\":{effort},\"name\":null,\
         \"fortsetzung_von\":null}}"
    )
}

fn code(text: &str) -> &'static str {
    match posix_datei(text.as_bytes()) {
        Ok(_) => "gueltig",
        Err(f) => f.code(),
    }
}

fn weglassen() -> start::Startdatei {
    let text = datei("copilot", "\"gpt-6-luna\"", "\"weglassen\"");
    posix_datei(text.as_bytes()).unwrap_or_else(|f| panic!("{text}: {f}"))
}

#[test]
fn copilot_with_a_model_may_leave_out_the_effort() {
    assert_eq!(EFFORT_WEGLASSEN, "weglassen");
    let start = weglassen();
    assert_eq!(start.effort(), Some("weglassen"));
    assert_eq!(start.modell(), "gpt-6-luna");
    assert!(!start.modell_waehlt_cli());
    // no block: nothing can be chosen, the form is valid; no effort is passed on, not even the fallback
    let einst = lesen_einstellungen(OHNE_BLOCK.as_bytes()).expect("settings");
    assert_eq!(pruefen(&start, &einst), Ok(start::Routenart::Cloud));
    assert_eq!(effort(&start, &einst), None);
    assert_eq!(effort_angabe(&start, &einst), Some("weglassen"));
    // written back as a text, and read back unchanged
    let geschrieben = schreiben(&start);
    let zurueck = String::from_utf8(geschrieben.clone()).expect("UTF-8");
    assert!(zurueck.contains("\"effort\":\"weglassen\""), "{zurueck}");
    assert_eq!(posix_datei(&geschrieben), Ok(start));
    // the request of the view takes the same form
    let anfrage = posix_anfrage(
        br#"{"fassung":2,"harness":"copilot","modell":"gpt-6-luna","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p","effort":"weglassen","name":null}"#,
    )
    .expect("request");
    assert_eq!(anfrage.effort(), Some("weglassen"));
}

#[test]
fn without_the_form_everything_stays_as_it_was() {
    let einst = lesen_einstellungen(OHNE_BLOCK.as_bytes()).expect("settings");
    let start = posix_datei(datei("copilot", "\"gpt-6-luna\"", "null").as_bytes()).expect("start");
    assert_eq!(effort(&start, &einst), Some(COPILOT_RUECKFALL));
    assert_eq!(effort_angabe(&start, &einst), Some("none"));
    let low = posix_datei(datei("copilot", "\"gpt-6-luna\"", "\"low\"").as_bytes()).expect("start");
    let einst = mit_grenzen(r#"{"harness":"copilot","erlaubt":["none","low"]}"#);
    assert_eq!(effort(&low, &einst), Some("low"));
    assert_eq!(effort_angabe(&low, &einst), Some("low"));
    // without a model there is no effort, and the line has none either
    let ohne =
        posix_datei(datei("copilot", "null", "null").as_bytes()).expect("start without a model");
    assert_eq!(effort(&ohne, &einst), None);
    assert_eq!(effort_angabe(&ohne, &einst), None);
}

#[test]
fn the_form_is_checked_as_the_effort_the_cli_sends() {
    // measured with CLI 1.0.88: without `--reasoning-effort` the CLI sends `medium` itself
    assert_eq!(COPILOT_OHNE_OPTION, "medium");
    let start = weglassen();
    // nothing can be chosen, or the limit allows `medium`: valid, also with a default of the admins, which the form
    // leaves out
    for grenzen in [
        r#"{"harness":"copilot","erlaubt":["none","low","medium"]}"#,
        r#"{"harness":"copilot","erlaubt":["low","medium"]}"#,
        r#"{"harness":"copilot","modell":"gpt-6-luna","erlaubt":["medium"],"vorgabe":"medium"}"#,
        r#"{"harness":"copilot","modell":"gpt-6-luna","erlaubt":["none","low","medium"],"vorgabe":"low"}"#,
        // a limit of another harness or another model does not match: nothing can be chosen
        r#"{"harness":"pi","erlaubt":["off"]}"#,
        r#"{"harness":"copilot","modell":"gpt-4.1","erlaubt":["low"]}"#,
        // an empty intersection: nothing can be chosen
        r#"{"harness":"copilot","erlaubt":["low"]},{"harness":"copilot","klasse":"intern","erlaubt":["high"]}"#,
    ] {
        let einst = mit_grenzen(grenzen);
        assert!(pruefen(&start, &einst).is_ok(), "{grenzen}");
        assert_eq!(effort(&start, &einst), None, "{grenzen}");
        assert_eq!(
            effort_angabe(&start, &einst),
            Some("weglassen"),
            "{grenzen}"
        );
    }
    // a limit with efforts but without `medium` refuses the form, also when it allows `none` (decision of the orchestrator,
    // 28.11.2026): the limit checks what is sent
    for grenzen in [
        r#"{"harness":"copilot","erlaubt":["none","low"]}"#,
        r#"{"harness":"copilot","modell":"gpt-6-luna","erlaubt":["none"]}"#,
        r#"{"harness":"copilot","modell":"gpt-6-luna","erlaubt":["none","low"],"vorgabe":"low"}"#,
        r#"{"harness":"copilot","erlaubt":["low","high"]}"#,
    ] {
        let einst = mit_grenzen(grenzen);
        assert_eq!(
            pruefen(&start, &einst).map_err(|f| f.code()),
            Err("start.effort_grenze"),
            "{grenzen}"
        );
    }
}

#[test]
fn only_copilot_with_a_model_takes_the_form() {
    for harness in ["pi", "opencode", "claude"] {
        assert_eq!(
            code(&datei(harness, "\"claude-sonnet-5.5\"", "\"weglassen\"")),
            "start.effort_unbekannt",
            "{harness}"
        );
    }
    // without a model the start has no effort at all: stage 13b
    assert_eq!(
        code(&datei("copilot", "null", "\"weglassen\"")),
        "start.effort_ohne_modell"
    );
    // the form is a value of its own: other spellings stay unknown or of the wrong form
    assert_eq!(
        code(&datei("copilot", "\"gpt-6-luna\"", "\"weglasse\"")),
        "start.effort_unbekannt"
    );
    assert_eq!(
        code(&datei("copilot", "\"gpt-6-luna\"", "\"Weglassen\"")),
        "start.effort_form"
    );
    // version 1 does not know the key
    assert_eq!(
        code(
            r#"{"fassung":1,"sitzung":"s-2","harness":"copilot","modell":"gpt-6-luna","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p","effort":"weglassen"}"#
        ),
        "start.schluessel_unbekannt"
    );
}

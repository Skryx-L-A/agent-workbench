//! Outside tests: `copilot` without a model (contract 1, "copilot ohne Modell"; decision of the operator, 28.11.2026).
//!
//! Only `copilot` may leave out the model, and only without an effort. Then the start command carries neither `--model`
//! nor `--reasoning-effort`, not even the fallback `none`. Every other harness keeps the model as a required field.

use einstellungen::lesen as lesen_einstellungen;
use start::{Startform, copilot_argv, effort, pruefen, schreiben};

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_anfrage(bytes: &[u8]) -> Result<start::Startanfrage, start::Fehler> {
    start::lesen_anfrage_nach(bytes, start::Pfadform::Posix)
}

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_datei(bytes: &[u8]) -> Result<start::Startdatei, start::Fehler> {
    start::lesen_datei_nach(bytes, start::Pfadform::Posix)
}

const OHNE_BLOCK: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten",
"routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[]},
{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],
"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],
"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// A start file of version 2 of `harness` with the given JSON text for the model, or without the key for `None`.
fn datei(harness: &str, modell: Option<&str>, effort: &str) -> String {
    let route = if harness == "pi" || harness == "opencode" {
        "lokal-beispiel"
    } else {
        "cloud-beispiel"
    };
    let modell = modell.map_or_else(String::new, |m| format!("\"modell\":{m},"));
    format!(
        "{{\"fassung\":2,\"sitzung\":\"s-2\",\"harness\":\"{harness}\",{modell}\"route\":\"{route}\",\"kunde\":null,\
         \"arbeitsordner\":\"/heim/beispiel/projekt\",\"effort\":{effort},\"name\":null,\"fortsetzung_von\":null}}"
    )
}

fn code(text: &str) -> &'static str {
    match posix_datei(text.as_bytes()) {
        Ok(_) => "gueltig",
        Err(f) => f.code(),
    }
}

#[test]
fn copilot_without_a_model_and_without_an_effort_gets_neither_option() {
    let einst = lesen_einstellungen(OHNE_BLOCK.as_bytes()).expect("settings");
    for modell in [Some("null"), None] {
        let text = datei("copilot", modell, "null");
        let start = posix_datei(text.as_bytes()).unwrap_or_else(|f| panic!("{text}: {f}"));
        assert_eq!(start.modell(), "", "{text}");
        assert_eq!(effort(&start, &einst), None, "{text}");
        pruefen(&start, &einst).unwrap_or_else(|f| panic!("{text}: {f}"));
        let argv = copilot_argv(start.modell(), &[], "/heim/beispiel/.copilot/wb-mcp.json");
        assert_eq!(
            argv,
            [
                "copilot",
                "--disable-builtin-mcps",
                "--additional-mcp-config",
                "@/heim/beispiel/.copilot/wb-mcp.json"
            ]
        );
        assert!(
            argv.iter()
                .all(|a| !a.starts_with("--model") && !a.starts_with("--reasoning-effort")),
            "{argv:?}"
        );
        // written back with `null`, and read back unchanged
        let geschrieben = schreiben(&start);
        let zurueck = String::from_utf8(geschrieben.clone()).expect("UTF-8");
        assert!(zurueck.contains("\"modell\":null"), "{zurueck}");
        assert_eq!(posix_datei(&geschrieben), Ok(start));
    }
    // with a model the fallback `none` stays
    let text = datei("copilot", Some("\"gpt-6-luna\""), "null");
    let start = posix_datei(text.as_bytes()).expect("start");
    assert_eq!(effort(&start, &einst), Some("none"));
    assert_eq!(
        copilot_argv(start.modell(), &[], "/x")[..3],
        ["copilot", "--model", "gpt-6-luna"]
    );
}

#[test]
fn a_request_of_copilot_may_leave_out_the_model_in_both_versions() {
    for text in [
        r#"{"fassung":1,"harness":"copilot","modell":null,"route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p"}"#,
        r#"{"fassung":1,"harness":"copilot","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p"}"#,
        r#"{"fassung":2,"harness":"copilot","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p","effort":null,"name":null}"#,
    ] {
        let anfrage = posix_anfrage(text.as_bytes()).unwrap_or_else(|f| panic!("{text}: {f}"));
        assert_eq!(anfrage.modell(), "", "{text}");
    }
}

#[test]
fn only_copilot_may_leave_out_the_model_and_only_without_an_effort() {
    for effort in ["\"low\"", "\"none\"", "\"max\""] {
        assert_eq!(
            code(&datei("copilot", Some("null"), effort)),
            "start.effort_ohne_modell"
        );
        assert_eq!(
            code(&datei("copilot", None, effort)),
            "start.effort_ohne_modell"
        );
    }
    // stage 13a comes before 13b, 11b before both
    assert_eq!(
        code(&datei("copilot", None, "\"off\"")),
        "start.effort_unbekannt"
    );
    assert_eq!(
        code(&datei("copilot", None, "\"Low\"")),
        "start.effort_form"
    );
    assert_eq!(
        posix_datei(datei("copilot", None, "\"low\"").as_bytes()).map_err(|f| f.to_string()),
        Err("start.effort_ohne_modell: Effort ohne Modell".to_owned())
    );
    // every other harness keeps the model as a required field
    for harness in ["pi", "opencode", "claude"] {
        assert_eq!(
            code(&datei(harness, None, "null")),
            "start.schluessel_fehlt",
            "{harness}"
        );
        assert_eq!(
            code(&datei(harness, Some("null"), "null")),
            "start.typ_falsch",
            "{harness}"
        );
    }
    // an unknown harness without a model: the missing key is the lowest stage
    assert_eq!(
        code(&datei("Copilot", None, "null")),
        "start.schluessel_fehlt"
    );
    // a model as text stays as it was, also the empty text
    assert_eq!(
        code(&datei("copilot", Some("\"\""), "null")),
        "start.modell_form"
    );
    assert_eq!(
        code(&datei("copilot", Some("5"), "null")),
        "start.typ_falsch"
    );
}

#[test]
fn without_a_model_a_limit_that_makes_an_effort_choosable_refuses_the_start() {
    let mit_grenze = OHNE_BLOCK.replacen(
        "\"kundendaten_an_cloud\"",
        "\"effort\":{\"grenzen\":[{\"harness\":\"copilot\",\"erlaubt\":[\"none\",\"low\"]}]},\"kundendaten_an_cloud\"",
        1,
    );
    let einst = lesen_einstellungen(mit_grenze.as_bytes()).expect("settings");
    let start = posix_datei(datei("copilot", None, "null").as_bytes()).expect("start");
    assert_eq!(
        pruefen(&start, &einst).map_err(|f| f.code()),
        Err("start.effort_grenze")
    );
    // a limit of another model does not match a start without a model
    let fremd = mit_grenze.replacen(
        "\"harness\":\"copilot\",",
        "\"harness\":\"copilot\",\"modell\":\"gpt-6-luna\",",
        1,
    );
    let einst = lesen_einstellungen(fremd.as_bytes()).expect("settings");
    assert!(pruefen(&start, &einst).is_ok());
    // a route with a model does not suit a start without one
    let route_mit_modell = OHNE_BLOCK.replacen(
        "\"klasse\":\"intern\",",
        "\"klasse\":\"intern\",\"modell\":\"gpt-6-luna\",",
        1,
    );
    let einst = lesen_einstellungen(route_mit_modell.as_bytes()).expect("settings");
    assert_eq!(
        pruefen(&start, &einst).map_err(|f| f.code()),
        Err("start.modell_route")
    );
}

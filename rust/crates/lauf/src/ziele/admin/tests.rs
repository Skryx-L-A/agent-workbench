//! The cases of contract 2, "Vergleich in Schritt 4b", with the state of the company default fed in: cases 1 to 12 and 14 to 21
//! of its table by number. Case 13 (end to end through the service), case 22 (test build with the file next to the program)
//! and case 23 (Windows, block of the real MSI) need the reader and the program and are not cases of the rule.

use serde_json::{Value, json};

use super::*;

const INDIVIDUAL: &str = "telemetry.individual.githubcopilot.com";
const BUSINESS: &str = "telemetry.business.githubcopilot.com";
const KLASSEN: [&str; 4] = ["public", "internal", "confidential", "customer"];

fn ziel(host: &str, methode: &str, pfad: &str) -> Value {
    json!({"host": host, "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
        "pfade": [{"methode": methode, "pfad": pfad}]})
}

/// A settings file of version 2: the route `copilot` (class `internal`) with one target of the API and the targets of the
/// telemetry `telemetrie`, a second cloud route `zweite` (class `confidential`), the list without asking `liste` and, with
/// `effort`, the block `effort` with these limits.
fn datei(liste: &[&str], telemetrie: &[&str], effort: Option<Value>) -> Value {
    let mut ziele = vec![ziel("api.cloud.example", "GET", "/models")];
    ziele.extend(telemetrie.iter().map(|h| ziel(h, "POST", "/telemetry")));
    let mut d = json!({
        "fassung": 2,
        "klassen": KLASSEN,
        "vorgabestufe": "customer",
        "routen": [
            {"schluessel": "copilot", "art": "cloud", "klasse": "internal", "netzziele": ziele},
            {"schluessel": "zweite", "art": "cloud", "klasse": "confidential",
                "netzziele": [ziel("api.cloud.example", "GET", "/models")]}
        ],
        "kunden": [{"schluessel": "k-nord", "erlaubt": [], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "harness": {"copilot": {"werkzeuge_ohne_rueckfrage": liste}}
    });
    if let Some(grenzen) = effort {
        d["effort"] = json!({ "grenzen": grenzen });
    }
    d
}

fn bytes(d: &Value) -> Vec<u8> {
    serde_json::to_vec(d).expect("bytes")
}

fn lesen(d: &Value) -> Einstellungen {
    einstellungen::lesen(&bytes(d)).expect("contract 2")
}

/// `vorgabe.json`: a copy of the first start profile, with all three tools and both targets of the telemetry.
fn vorgabe() -> Einstellungen {
    lesen(&datei(
        &["shell", "write", "such-mcp"],
        &[INDIVIDUAL, BUSINESS],
        None,
    ))
}

/// The state with these values of the level `firma`.
fn firma(werte: Value) -> Firmenstand {
    let Value::Object(werte) = werte else {
        panic!("an object");
    };
    let mut s = Stand {
        klassen: KLASSEN.map(str::to_owned).to_vec(),
        ..Stand::default()
    };
    s.werte.firma = werte;
    Firmenstand::Da(s)
}

fn an() -> Firmenstand {
    firma(json!({
        "optionen.copilot_ohne_rueckfrage": true,
        "optionen.copilot_telemetrie": true,
    }))
}

const COPILOT: Tripel<'static> = Tripel {
    harness: "copilot",
    route: "copilot",
    modell: "claude-sonnet-5.5",
};

/// The comparison of the file `d` under the state `f` and the default `v`, for a start of copilot on the route `copilot`.
fn mit(d: &Value, f: &Firmenstand, v: &Einstellungen, start: Tripel<'_>) -> Result<(), Fehler> {
    let b = bytes(d);
    pruefen(
        Bezug {
            datei: &b,
            firma: f,
        },
        &lesen(d),
        v,
        start,
    )
}

fn pruef(d: &Value, f: &Firmenstand) -> Result<(), Fehler> {
    mit(d, f, &vorgabe(), COPILOT)
}

const ERWEITERT: Result<(), Fehler> = Err(Fehler::VorgabeAdminErweitert);

// ---- Part 1, the list without asking -----------------------------------------------------------------------------------

#[test]
fn fall_01_an_empty_list_without_a_company_default_runs() {
    assert_eq!(pruef(&datei(&[], &[], None), &Firmenstand::Fehlt), Ok(()));
}

#[test]
fn fall_02_shell_with_the_switch_on_and_shell_in_the_default_runs() {
    let f = firma(json!({"optionen.copilot_ohne_rueckfrage": true}));
    assert_eq!(pruef(&datei(&["shell"], &[], None), &f), Ok(()));
}

#[test]
fn fall_03_shell_with_the_switch_off_is_widened() {
    let f = firma(json!({"optionen.copilot_ohne_rueckfrage": false}));
    assert_eq!(pruef(&datei(&["shell"], &[], None), &f), ERWEITERT);
}

#[test]
fn fall_04_shell_without_the_switch_is_widened() {
    assert_eq!(
        pruef(&datei(&["shell"], &[], None), &firma(json!({}))),
        ERWEITERT
    );
}

/// A tool outside the three values of contract 2 (such as `fremd`) never reaches step 4b: step 3 refuses the file. The case
/// of the table therefore takes a valid tool that the list of `vorgabe.json` lacks (decision of the orchestrator, 03.12.2026).
#[test]
fn fall_05_a_tool_the_default_lacks_is_widened_with_the_switch_on() {
    let fremd = datei(&["shell", "fremd"], &[], None);
    assert!(einstellungen::lesen(&bytes(&fremd)).is_err());
    let f = firma(json!({"optionen.copilot_ohne_rueckfrage": true}));
    let nur_shell = lesen(&datei(&["shell"], &[INDIVIDUAL, BUSINESS], None));
    let d = datei(&["shell", "write"], &[], None);
    assert_eq!(mit(&d, &f, &nur_shell, COPILOT), ERWEITERT);
    // the same file against the default with both tools runs: the list of the default limits the content
    assert_eq!(mit(&d, &f, &vorgabe(), COPILOT), Ok(()));
}

#[test]
fn fall_06_shell_without_a_company_default_is_widened() {
    assert_eq!(
        pruef(&datei(&["shell"], &[], None), &Firmenstand::Fehlt),
        ERWEITERT
    );
}

// ---- Part 2, the block effort ------------------------------------------------------------------------------------------

fn grenzen_firma() -> Value {
    json!([{"harness": "copilot", "erlaubt": ["low", "medium", "high"]}])
}

fn effort_firma(grenzen: &Value) -> Firmenstand {
    firma(json!({ "effort.grenzen": grenzen }))
}

#[test]
fn fall_07_the_efforts_of_the_firm_run() {
    let g = grenzen_firma();
    assert_eq!(
        pruef(&datei(&[], &[], Some(g.clone())), &effort_firma(&g)),
        Ok(())
    );
}

#[test]
fn fall_08_one_effort_less_than_the_firm_runs() {
    let d = datei(
        &[],
        &[],
        Some(json!([{"harness": "copilot", "erlaubt": ["low", "medium"]}])),
    );
    assert_eq!(pruef(&d, &effort_firma(&grenzen_firma())), Ok(()));
}

#[test]
fn fall_09_one_effort_more_for_the_start_is_widened() {
    let d = datei(
        &[],
        &[],
        Some(json!([{"harness": "copilot", "erlaubt": ["low", "medium", "high", "xhigh"]}])),
    );
    assert_eq!(pruef(&d, &effort_firma(&grenzen_firma())), ERWEITERT);
}

#[test]
fn fall_10_a_struck_limit_that_widens_the_choice_is_widened() {
    let g = json!([
        {"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
        {"harness": "copilot", "klasse": "internal", "erlaubt": ["low"]}
    ]);
    // fewer entries than the firm, but the result for the start is wider: low, medium and high instead of low
    let d = datei(&[], &[], Some(grenzen_firma()));
    assert_eq!(pruef(&d, &effort_firma(&g)), ERWEITERT);
}

#[test]
fn fall_11_wider_only_for_another_harness_or_route_runs() {
    let g = json!([
        {"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
        {"harness": "copilot", "klasse": "confidential", "erlaubt": ["low"]}
    ]);
    // the limit of the class of the route `zweite` struck, and a limit for pi that the firm does not give
    let d = datei(
        &[],
        &[],
        Some(json!([
            {"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
            {"harness": "pi", "erlaubt": ["off", "max"]}
        ])),
    );
    let f = effort_firma(&g);
    assert_eq!(pruef(&d, &f), Ok(()));
    // the counter checks: the same file for a start on the route `zweite` or of pi is widened
    let zweite = Tripel {
        route: "zweite",
        ..COPILOT
    };
    assert_eq!(mit(&d, &f, &vorgabe(), zweite), ERWEITERT);
    let pi = Tripel {
        harness: "pi",
        ..COPILOT
    };
    assert_eq!(mit(&d, &f, &vorgabe(), pi), ERWEITERT);
}

#[test]
fn fall_12_a_firm_without_limits_and_an_effort_of_the_file_is_widened() {
    let d = datei(
        &[],
        &[],
        Some(json!([{"harness": "copilot", "erlaubt": ["low"]}])),
    );
    assert_eq!(pruef(&d, &firma(json!({}))), ERWEITERT);
    assert_eq!(pruef(&d, &Firmenstand::Fehlt), ERWEITERT);
    // an empty list of the level allows no effort either
    assert_eq!(pruef(&d, &effort_firma(&json!([]))), ERWEITERT);
}

// ---- Part 4, the targets of the telemetry ------------------------------------------------------------------------------

fn telemetrie(wert: bool) -> Firmenstand {
    firma(json!({ "optionen.copilot_telemetrie": wert }))
}

/// Whether the loader removes the target with `host` when the telemetry is off.
fn lader_entfernt(host: &str) -> bool {
    let Firmenstand::Da(stand) = telemetrie(false) else {
        panic!("a state");
    };
    let neu = schreiben(&bytes(&datei(&[], &[host], None)), &stand, None).expect("file");
    !lesen(&serde_json::from_slice(&neu).expect("JSON"))
        .route("copilot")
        .expect("route")
        .netzziele()
        .iter()
        .any(|z| z.host() == host)
}

#[test]
fn fall_14_the_individual_host_with_the_telemetry_off_is_widened() {
    let d = datei(&[], &[INDIVIDUAL], None);
    assert_eq!(pruef(&d, &telemetrie(false)), ERWEITERT);
    assert_eq!(pruef(&d, &firma(json!({}))), ERWEITERT);
    assert_eq!(pruef(&d, &Firmenstand::Fehlt), ERWEITERT);
}

/// The rule follows the loader: a target is widened when the loader removes it. That the loader removes the business host
/// too is the change of the loader to the closed list of both hosts; with it this case is widened, before it the target
/// stays in the Soll.
#[test]
fn fall_15_the_business_host_with_the_telemetry_off_follows_the_loader() {
    let d = datei(&[], &[BUSINESS], None);
    let soll = if lader_entfernt(BUSINESS) {
        ERWEITERT
    } else {
        Ok(())
    };
    assert_eq!(pruef(&d, &telemetrie(false)), soll);
}

#[test]
fn fall_16_both_hosts_with_the_telemetry_on_run() {
    let d = datei(&[], &[INDIVIDUAL, BUSINESS], None);
    assert_eq!(pruef(&d, &telemetrie(true)), Ok(()));
    assert_eq!(
        pruef(
            &datei(
                &["shell", "write", "such-mcp"],
                &[INDIVIDUAL, BUSINESS],
                None
            ),
            &an()
        ),
        Ok(())
    );
}

#[test]
fn fall_17_no_target_of_the_telemetry_with_the_telemetry_off_runs() {
    assert_eq!(pruef(&datei(&[], &[], None), &telemetrie(false)), Ok(()));
}

/// The loader removes the individual host with the telemetry off and keeps both with it on. The business host is the change
/// of the loader to the closed list; this case checks it only once the loader removes it.
#[test]
fn fall_18_the_loader_removes_the_telemetry_when_off_and_keeps_it_when_on() {
    assert!(lader_entfernt(INDIVIDUAL));
    let Firmenstand::Da(stand) = telemetrie(true) else {
        panic!("a state");
    };
    let d = datei(&[], &[INDIVIDUAL, BUSINESS], None);
    let neu = schreiben(&bytes(&d), &stand, None).expect("file");
    assert_eq!(
        lesen(&serde_json::from_slice(&neu).expect("JSON")),
        lesen(&d)
    );
}

// ---- Rights and reference ----------------------------------------------------------------------------------------------

#[test]
fn fall_19_an_unsafe_company_default_and_a_carried_value_is_unsafe() {
    let unsicher = Err(Fehler::VorgabeUnsicher);
    let f = Firmenstand::Unsicher;
    // a block effort with limits, also one that allows nothing for the start
    let effort = datei(&[], &[], Some(grenzen_firma()));
    assert_eq!(pruef(&effort, &f), unsicher);
    let fremd = datei(
        &[],
        &[],
        Some(json!([{"harness": "pi", "erlaubt": ["off"]}])),
    );
    assert_eq!(pruef(&fremd, &f), unsicher);
    // a list without asking that is not empty
    assert_eq!(pruef(&datei(&["shell"], &[], None), &f), unsicher);
    // a target of the telemetry
    assert_eq!(pruef(&datei(&[], &[INDIVIDUAL], None), &f), unsicher);
}

#[test]
fn fall_20_an_unsafe_company_default_without_those_values_runs() {
    let f = Firmenstand::Unsicher;
    assert_eq!(pruef(&datei(&[], &[], None), &f), Ok(()));
    // an empty block effort carries no limit
    assert_eq!(pruef(&datei(&[], &[], Some(json!([]))), &f), Ok(()));
}

#[test]
fn fall_21_a_missing_company_default_without_those_values_runs() {
    assert_eq!(pruef(&datei(&[], &[], None), &Firmenstand::Fehlt), Ok(()));
    let mut ohne = datei(&[], &[], None);
    ohne.as_object_mut().expect("object").remove("harness");
    assert_eq!(pruef(&ohne, &Firmenstand::Fehlt), Ok(()));
}

// ---- Further properties of the rule ------------------------------------------------------------------------------------

#[test]
fn the_order_is_list_then_effort_then_target_and_every_hit_has_one_code() {
    // all three widened: one code
    let d = datei(
        &["shell"],
        &[INDIVIDUAL],
        Some(json!([{"harness": "copilot", "erlaubt": ["max"]}])),
    );
    assert_eq!(pruef(&d, &Firmenstand::Fehlt), ERWEITERT);
    // each one alone, the others narrowed
    let f = firma(json!({
        "optionen.copilot_ohne_rueckfrage": true,
        "optionen.copilot_telemetrie": true,
        "effort.grenzen": grenzen_firma(),
    }));
    assert_eq!(
        pruef(&datei(&["shell"], &[INDIVIDUAL], Some(grenzen_firma())), &f),
        Ok(())
    );
    let ohne_liste = firma(json!({
        "optionen.copilot_telemetrie": true,
        "effort.grenzen": grenzen_firma(),
    }));
    assert_eq!(
        pruef(
            &datei(&["shell"], &[INDIVIDUAL], Some(grenzen_firma())),
            &ohne_liste
        ),
        ERWEITERT
    );
}

#[test]
fn a_file_of_version_1_carries_no_value_of_the_admins() {
    let d = json!({
        "fassung": 1,
        "klassen": KLASSEN,
        "vorgabestufe": "customer",
        "routen": [{"schluessel": "copilot", "art": "cloud", "klasse": "internal"}],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    });
    let v1 = lesen(&d);
    assert_eq!(v1.fassung(), 1);
    for f in [Firmenstand::Fehlt, Firmenstand::Unsicher, firma(json!({}))] {
        assert_eq!(pruef(&d, &f), Ok(()));
    }
}

#[test]
fn a_value_the_file_cannot_carry_ends_the_start() {
    // a limit of a class the file does not name: no Soll, fail closed
    let mut s = Stand {
        klassen: ["public", "internal", "geheim"].map(str::to_owned).to_vec(),
        ..Stand::default()
    };
    let Value::Object(w) =
        json!({"effort.grenzen": [{"harness": "copilot", "klasse": "geheim", "erlaubt": ["low"]}]})
    else {
        panic!("an object");
    };
    s.werte.firma = w;
    assert_eq!(
        pruef(&datei(&[], &[], None), &Firmenstand::Da(s)),
        ERWEITERT
    );
    // a value outside its line of the catalogue
    let falsch = firma(json!({"optionen.copilot_telemetrie": "an"}));
    assert_eq!(
        pruef(&datei(&[], &[], None), &falsch),
        Err(Fehler::VorgabeUnsicher)
    );
}

// ---- Contract 2, "Fehler beim Bezug und im Lader": an invalid company default ends every start ----------------------------

#[test]
fn bezug_ungueltig_a_file_without_those_values_is_unsafe() {
    assert_eq!(
        pruef(&datei(&[], &[], None), &Firmenstand::Ungueltig),
        Err(Fehler::VorgabeUnsicher)
    );
}

#[test]
fn bezug_ungueltig_a_file_with_those_values_is_unsafe() {
    let d = datei(&["shell"], &[INDIVIDUAL], Some(grenzen_firma()));
    assert_eq!(
        pruef(&d, &Firmenstand::Ungueltig),
        Err(Fehler::VorgabeUnsicher)
    );
}

#[test]
fn bezug_ungueltig_a_file_of_version_1_is_unsafe() {
    // checked before the version: the service refuses every start, `lauf` may not be wider
    let d = json!({
        "fassung": 1,
        "klassen": KLASSEN,
        "vorgabestufe": "customer",
        "routen": [{"schluessel": "copilot", "art": "cloud", "klasse": "internal"}],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    });
    assert_eq!(lesen(&d).fassung(), 1);
    assert_eq!(
        pruef(&d, &Firmenstand::Ungueltig),
        Err(Fehler::VorgabeUnsicher)
    );
}

#[test]
fn other_targets_than_the_telemetry_stay_as_the_route_table_has_them() {
    // a target the loader does not touch is never widened here; the route table checks it against vorgabe.json
    let mut d = datei(&[], &[], None);
    d["routen"][0]["netzziele"]
        .as_array_mut()
        .expect("targets")
        .push(ziel("neu.cloud.example", "GET", "/x"));
    assert_eq!(pruef(&d, &Firmenstand::Fehlt), Ok(()));
}

// ---- The place in step 4b: `route_pruefung::pruefen` with a state fed in --------------------------------------------------

fn konfig() -> crate::konfig_form::Konfig {
    let w = r"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench";
    let p = r"C:\\Programme\\Werkbank";
    let text = format!(
        concat!(
            r#"{{"fassung":1,"einstellungen":"{w}\\einstellungen.json","vault":"C:\\heim\\beispiel\\vault","#,
            r#""protokoll":"{w}\\protokoll","zustand":"{w}\\zustand","laufzeit":"{w}\\laufzeit","sitzungen":"{w}\\sitzungen","#,
            r#""gespraeche":"{w}\\gespraeche","heim":"C:\\heim\\beispiel","path":"C:\\Windows\\System32","#,
            r#""programme":{{"rangkern":"{p}\\rangkern.exe","modellweg":"{p}\\modellweg.exe","kind":"{p}\\kind.exe","#,
            r#""such_mcp":"{p}\\such-mcp.exe","weiter":"{p}\\weiter.exe"}},"harness":{{"copilot":"{p}\\copilot.exe"}},"#,
            r#""programmordner":["{p}"],"schluessel":{{}},"ca_zulassung":"offen"}}"#
        ),
        w = w,
        p = p
    );
    crate::konfig_form::lesen_text_windows(text.as_bytes()).expect("valid")
}

const START: &[u8] = br#"{"fassung":1,"sitzung":"s-1","harness":"copilot","modell":"claude-sonnet-5.5","route":"copilot","kunde":null,"arbeitsordner":"C:\\heim\\beispiel\\arbeit"}"#;

fn schritt_4b(d: &Value, admin: Option<Bezug<'_>>) -> Result<(), Fehler> {
    crate::route_pruefung::pruefen(
        START,
        start::Pfadform::Windows,
        &lesen(d),
        &konfig(),
        || Ok(vorgabe()),
        admin,
        None,
        || None,
    )
    .map(|_| ())
}

#[test]
fn step_4b_compares_the_values_of_the_admins_with_a_state_fed_in() {
    // the start has no effort, so copilot gets none (stage 18): the limits allow it
    let g = json!([{"harness": "copilot", "erlaubt": ["none", "low", "medium"]}]);
    let f = firma(json!({
        "optionen.copilot_ohne_rueckfrage": true,
        "effort.grenzen": g,
    }));
    // case 2: the list of the default with the switch on runs
    let gut = datei(&["shell"], &[], Some(g));
    let b = bytes(&gut);
    let bezug = Bezug {
        datei: &b,
        firma: &f,
    };
    assert_eq!(schritt_4b(&gut, Some(bezug)), Ok(()));
    // case 9: one effort more for the start
    let weit = datei(
        &["shell"],
        &[],
        Some(json!([{"harness": "copilot", "erlaubt": ["none", "low", "medium", "high"]}])),
    );
    let b = bytes(&weit);
    let bezug = Bezug {
        datei: &b,
        firma: &f,
    };
    assert_eq!(schritt_4b(&weit, Some(bezug)), ERWEITERT);
    // without a reader nothing is compared, as before
    assert_eq!(schritt_4b(&weit, None), Ok(()));
}

#[test]
fn step_4b_checks_the_route_table_before_the_values_of_the_admins() {
    // a route the default does not know and a widened list: the route table answers first
    let mut d = datei(&["shell"], &[], None);
    d["routen"][1]["schluessel"] = json!("fremd");
    let b = bytes(&d);
    let bezug = Bezug {
        datei: &b,
        firma: &Firmenstand::Fehlt,
    };
    assert_eq!(schritt_4b(&d, Some(bezug)), Err(Fehler::VorgabeRouteFremd));
}

#[test]
fn the_code_of_the_values_of_the_admins_ends_with_78() {
    let f = Fehler::VorgabeAdminErweitert;
    assert_eq!(
        (f.exitcode(), f.zeile().as_str()),
        (
            78,
            "lauf.vorgabe_admin_erweitert: Wert der Admins weiter als die Vorgabe der Firma\n"
        )
    );
}

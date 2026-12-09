//! The loader writes the values of the level `firma` into the settings file (contract `rust/spec/regelebenen/README.md`,
//! section 15.14; contract 2, OPEN 11 and 12, decision E4), and into a file of version 3 the effective value of
//! `optionen.herabstufen` for the person of the file (OPEN 17).
//!
//! A pure function: it takes the bytes of the settings file and the state of the levels and hands back the bytes of the
//! new file. It opens no file and asks no service. The check of contract 2 is the one of the crate `einstellungen`, on
//! the file it reads and on the file it writes; this module does not rebuild it.

use serde_json::{Map, Value};

use crate::Stand;
use crate::json::streng_lesen;
use crate::katalog;

/// The key of the limits of the effort (15.1); the loader writes it as the block `effort` of contract 2.
pub const EFFORT_GRENZEN: &str = "effort.grenzen";
/// The option that lets the list `harness.copilot.werkzeuge_ohne_rueckfrage` of the file count (15.1.1).
pub const OHNE_RUECKFRAGE: &str = "optionen.copilot_ohne_rueckfrage";
/// The option that admits the targets of the telemetry of the Copilot CLI (15.1.1).
pub const TELEMETRIE: &str = "optionen.copilot_telemetrie";
/// The hosts of the telemetry of Copilot: a closed list (contract 2, OPEN 12). A host counts only when it equals an entry byte
/// for byte; a host that is missing here is no telemetry for the loader.
pub const TELEMETRIE_HOSTS: [&str; 2] = [
    "telemetry.individual.githubcopilot.com",
    "telemetry.business.githubcopilot.com",
];
/// The option that lets the automatic lower a class (15.1.1); the loader writes its effective value as the field `herabstufen` of
/// version 3 of contract 2 (OPEN 17).
pub const HERABSTUFEN: &str = "optionen.herabstufen";
/// The options of the pilot without a field in contract 2 (OPEN 18, 20 and 21): the loader does not write them into this file;
/// their field follows with the build of their counterpart. alt: "(OPEN 17, 18, 20 and 21)" with `optionen.herabstufen` as the
/// first of four entries; since version 3 of contract 2 it has the field `herabstufen`.
pub const OHNE_FELD: [&str; 3] = [
    "optionen.lokale_ca",
    "optionen.copilot_eingeschraenktes_token",
    "optionen.herstellerzugang",
];

/// Why the loader writes no file. Every error is fail closed: the caller keeps the old file and writes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dateifehler {
    /// The file read fails the check of contract 2; the code of its lowest stage, such as `einst.fassung_unbekannt`.
    Eingabe(&'static str),
    /// The file read is valid, but of version 1, which has neither the block `effort` nor the block `harness`.
    /// alt: "of another version than 2"; a file of version 3 is taken since OPEN 17.
    Fassung(u8),
    /// A value of the level `firma` fails its line of the catalogue (stage 7 of 15.4), or is `null`; the key.
    Wert(&'static str),
    /// The new file fails the check of contract 2: a value the file cannot carry, such as a limit of a class the file does
    /// not name; the code of the lowest stage.
    NichtTragbar(&'static str),
}

impl Dateifehler {
    /// The fixed code of the error (15.14).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Dateifehler::Eingabe(_) => "ebenen.datei_ungueltig",
            Dateifehler::Fassung(_) => "ebenen.datei_fassung",
            Dateifehler::Wert(_) => "ebenen.firmenwert_ungueltig",
            Dateifehler::NichtTragbar(_) => "ebenen.datei_nicht_tragbar",
        }
    }
}

/// The value of `schluessel` on the level `firma`, `None` without one. A value outside its line of the catalogue is an error.
fn firmenwert<'a>(
    stand: &'a Stand,
    schluessel: &'static str,
) -> Result<Option<&'a Value>, Dateifehler> {
    let Some(wert) = stand.werte.firma.get(schluessel) else {
        return Ok(None);
    };
    let gut = katalog::eintrag(schluessel).is_some_and(|e| {
        !wert.is_null() && katalog::wert_gueltig(e, wert, &stand.klassen, &stand.gruppen)
    });
    if gut {
        Ok(Some(wert))
    } else {
        Err(Dateifehler::Wert(schluessel))
    }
}

/// The effective value of [`HERABSTUFEN`] for the person `wer` (a pseudonym, 15.2) after the direction `aus_strenger` over the
/// levels of `stand` (section 5.2): the value of the view [`crate::sicht`], `true` only when it is `true`. A level below the company
/// can only switch it off. Without a person (`None`) it is `false` (fail closed): the levels of an unknown person could switch it off.
/// A value of the level `firma` outside its line of the catalogue is an error, as for the other keys.
fn herabstufen_an(stand: &Stand, wer: Option<&str>) -> Result<bool, Dateifehler> {
    firmenwert(stand, HERABSTUFEN)?;
    let Some(wer) = wer else {
        return Ok(false);
    };
    Ok(crate::sicht(stand, wer)
        .eintrag(HERABSTUFEN)
        .is_some_and(|e| e.wert == Value::Bool(true)))
}

/// The new settings file from `datei` (version 2 or 3), the values of the level `firma` of `stand` and, for version 3, the
/// person `wer` of the file (15.14):
///
/// - `effort.grenzen` becomes the block `effort` (`{"grenzen": <wert>}`). Without a value on the level `firma` the block is
///   gone: no effort is selectable, as with a missing block (contract 2, block `effort`).
/// - `optionen.copilot_ohne_rueckfrage` „aus" (also without a value) sets `harness.copilot.werkzeuge_ohne_rueckfrage` to the
///   empty list; „an" keeps the list of the file. A file without the entry `copilot` stays without it.
/// - `optionen.copilot_telemetrie` „aus" (also without a value) removes every target with a host of
///   [`TELEMETRIE_HOSTS`] from `routen[].netzziele` of every route; „an" keeps what the file carries.
///
/// - Only in version 3: [`HERABSTUFEN`] becomes the field `herabstufen` (`{"an": <wert>}`), always, also with `an: false`; the
///   value is the effective one for `wer` (see [`herabstufen_an`]). A file of version 2 stays without the field and stays version
///   2 (contract 2, OPEN 19). A field `leseklassen` of the file stays as it is.
///
/// The loader only narrows what the file allows; it adds no target and no tool. The three options of [`OHNE_FELD`] stay out
/// (alt: "The four options"). The bytes are RFC 8785 with a line feed at the end.
///
/// # Errors
/// [`Dateifehler::Eingabe`] and [`Dateifehler::Fassung`] for the file read, [`Dateifehler::Wert`] for a value of the level
/// `firma`, [`Dateifehler::NichtTragbar`] when the new file fails contract 2. Every error leaves the file as it is.
pub fn schreiben(datei: &[u8], stand: &Stand, wer: Option<&str>) -> Result<Vec<u8>, Dateifehler> {
    let gelesen = einstellungen::lesen(datei).map_err(|f| Dateifehler::Eingabe(f.code()))?;
    let fassung = gelesen.fassung();
    if !matches!(fassung, 2 | 3) {
        return Err(Dateifehler::Fassung(fassung));
    }
    let Some(Value::Object(mut neu)) = streng_lesen(datei) else {
        return Err(Dateifehler::Eingabe("einst.json_ungueltig"));
    };
    let grenzen = firmenwert(stand, EFFORT_GRENZEN)?;
    let ohne_rueckfrage = firmenwert(stand, OHNE_RUECKFRAGE)? == Some(&Value::Bool(true));
    let telemetrie = firmenwert(stand, TELEMETRIE)? == Some(&Value::Bool(true));
    if fassung == 3 {
        let mut block = Map::new();
        block.insert("an".to_owned(), Value::Bool(herabstufen_an(stand, wer)?));
        neu.insert("herabstufen".to_owned(), Value::Object(block));
    }

    match grenzen {
        Some(g) => {
            let mut block = Map::new();
            block.insert("grenzen".to_owned(), g.clone());
            neu.insert("effort".to_owned(), Value::Object(block));
        }
        None => {
            neu.remove("effort");
        }
    }
    if !ohne_rueckfrage
        && let Some(Value::Object(copilot)) =
            neu.get_mut("harness").and_then(|h| h.get_mut("copilot"))
    {
        copilot.insert(
            "werkzeuge_ohne_rueckfrage".to_owned(),
            Value::Array(Vec::new()),
        );
    }
    if !telemetrie && let Some(Value::Array(routen)) = neu.get_mut("routen") {
        for route in routen {
            if let Some(Value::Array(ziele)) = route.get_mut("netzziele") {
                ziele.retain(|z| {
                    !z.get("host")
                        .and_then(Value::as_str)
                        .is_some_and(|h| TELEMETRIE_HOSTS.contains(&h))
                });
            }
        }
    }

    let mut text = formate::kette::kanonisch(&Value::Object(neu))
        .map_err(|_| Dateifehler::NichtTragbar("einst.json_ungueltig"))?;
    text.push('\n');
    let geschrieben =
        einstellungen::lesen(text.as_bytes()).map_err(|f| Dateifehler::NichtTragbar(f.code()))?;
    if geschrieben.fassung() != fassung {
        return Err(Dateifehler::NichtTragbar("einst.fassung_unbekannt"));
    }
    Ok(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{
        Dateifehler, EFFORT_GRENZEN, HERABSTUFEN, OHNE_FELD, OHNE_RUECKFRAGE, TELEMETRIE,
        TELEMETRIE_HOSTS, schreiben,
    };
    use crate::Stand;
    use crate::katalog;

    /// The demo file of contract 2 (version 2): three tools without asking, the target of the telemetry at the route
    /// `copilot`, no block `effort`.
    const VORFUEHRUNG: &str = include_str!("../../../spec/einstellungen/vorfuehrung.json");

    fn stand(firma: Value) -> Stand {
        let mut s = Stand {
            klassen: ["public", "internal", "confidential", "customer"]
                .map(str::to_owned)
                .to_vec(),
            ..Stand::default()
        };
        let Value::Object(firma) = firma else {
            panic!("an object");
        };
        s.werte.firma = firma;
        s
    }

    fn neu(firma: Value) -> Value {
        let bytes = schreiben(VORFUEHRUNG.as_bytes(), &stand(firma), None).expect("a new file");
        assert_eq!(bytes.last(), Some(&b'\n'));
        let gelesen = einstellungen::lesen(&bytes).expect("contract 2");
        assert_eq!(gelesen.fassung(), 2);
        serde_json::from_slice(&bytes).expect("JSON")
    }

    fn hosts(datei: &Value) -> Vec<String> {
        datei["routen"]
            .as_array()
            .expect("routes")
            .iter()
            .flat_map(|r| r["netzziele"].as_array().expect("targets").iter())
            .map(|z| z["host"].as_str().expect("host").to_owned())
            .collect()
    }

    fn alt() -> Value {
        serde_json::from_str(VORFUEHRUNG).expect("JSON")
    }

    #[test]
    fn no_option_narrows_the_file_to_asking_and_no_telemetry() {
        let datei = neu(json!({}));
        assert_eq!(
            datei["harness"]["copilot"]["werkzeuge_ohne_rueckfrage"],
            json!([])
        );
        assert!(
            !hosts(&datei)
                .iter()
                .any(|h| TELEMETRIE_HOSTS.contains(&h.as_str()))
        );
        assert_eq!(hosts(&datei).len(), hosts(&alt()).len() - 2);
        assert!(datei.get("effort").is_none());
        // Everything else stays as it was.
        let mut rest = datei.as_object().expect("object").clone();
        let mut vorher = alt().as_object().expect("object").clone();
        for m in [&mut rest, &mut vorher] {
            m.remove("harness");
            m.remove("routen");
        }
        assert_eq!(rest, vorher);
        // "aus" written down counts as no value.
        assert_eq!(
            neu(json!({OHNE_RUECKFRAGE: false, TELEMETRIE: false})),
            datei
        );
    }

    #[test]
    fn both_options_on_keep_what_the_file_allows() {
        let datei = neu(json!({OHNE_RUECKFRAGE: true, TELEMETRIE: true}));
        assert_eq!(
            datei["harness"]["copilot"]["werkzeuge_ohne_rueckfrage"],
            json!(["shell", "write", "such-mcp"])
        );
        assert_eq!(hosts(&datei), hosts(&alt()));
        assert_eq!(datei, alt());
        // The options only narrow: a file without the entry copilot stays without it.
        let mut ohne = alt();
        ohne.as_object_mut().expect("object").remove("harness");
        let text = serde_json::to_vec(&ohne).expect("bytes");
        let bytes = schreiben(&text, &stand(json!({OHNE_RUECKFRAGE: false})), None).expect("file");
        let datei: Value = serde_json::from_slice(&bytes).expect("JSON");
        assert!(datei.get("harness").is_none());
    }

    #[test]
    fn the_effort_comes_from_the_company_level() {
        let grenzen = json!([
            {"harness": "copilot", "erlaubt": ["low", "medium"]},
            {"harness": "pi", "klasse": "customer", "modell": "qwen3:8b", "erlaubt": ["off"]}
        ]);
        let datei = neu(json!({EFFORT_GRENZEN: grenzen}));
        assert_eq!(datei["effort"], json!({"grenzen": grenzen}));
        let gelesen =
            einstellungen::lesen(&serde_json::to_vec(&datei).expect("bytes")).expect("contract 2");
        assert_eq!(
            gelesen.efforts("copilot", "copilot", "gpt-6-luna"),
            ["low", "medium"]
        );
        // The empty list of the level is written; no effort is selectable.
        assert_eq!(
            neu(json!({EFFORT_GRENZEN: []}))["effort"],
            json!({"grenzen": []})
        );
        // A block of the file itself is replaced, and gone without a value of the level.
        let mut mit = alt();
        mit["effort"] = json!({"grenzen": [{"harness": "claude", "erlaubt": ["max"]}]});
        let text = serde_json::to_vec(&mit).expect("bytes");
        let ohne: Value =
            serde_json::from_slice(&schreiben(&text, &stand(json!({})), None).expect("file"))
                .expect("JSON");
        assert!(ohne.get("effort").is_none());
        let ersetzt: Value = serde_json::from_slice(
            &schreiben(&text, &stand(json!({EFFORT_GRENZEN: grenzen})), None).expect("file"),
        )
        .expect("JSON");
        assert_eq!(ersetzt["effort"], json!({"grenzen": grenzen}));
    }

    #[test]
    fn an_invalid_value_is_an_error() {
        for (firma, schluessel) in [
            (json!({OHNE_RUECKFRAGE: "an"}), OHNE_RUECKFRAGE),
            (json!({TELEMETRIE: null}), TELEMETRIE),
            (json!({TELEMETRIE: 1}), TELEMETRIE),
            (json!({EFFORT_GRENZEN: {"harness": "pi"}}), EFFORT_GRENZEN),
            (
                json!({EFFORT_GRENZEN: [{"harness": "codex", "erlaubt": ["low"]}]}),
                EFFORT_GRENZEN,
            ),
            (
                json!({EFFORT_GRENZEN: [{"harness": "pi", "klasse": "geheim", "erlaubt": ["low"]}]}),
                EFFORT_GRENZEN,
            ),
        ] {
            let r = schreiben(VORFUEHRUNG.as_bytes(), &stand(firma.clone()), None);
            assert_eq!(r, Err(Dateifehler::Wert(schluessel)), "{firma}");
            assert_eq!(r.expect_err("error").code(), "ebenen.firmenwert_ungueltig");
        }
    }

    #[test]
    fn a_value_the_file_cannot_carry_is_an_error() {
        // The state knows the class "geheim", the file does not: contract 2 refuses the limit, nothing is dropped.
        let mut s = stand(json!({
            EFFORT_GRENZEN: [{"harness": "pi", "klasse": "geheim", "erlaubt": ["low"]}]
        }));
        s.klassen.push("geheim".to_owned());
        let r = schreiben(VORFUEHRUNG.as_bytes(), &s, None);
        assert_eq!(r, Err(Dateifehler::NichtTragbar("einst.klasse_unbekannt")));
        assert_eq!(r.expect_err("error").code(), "ebenen.datei_nicht_tragbar");
    }

    #[test]
    fn a_file_of_version_1_is_an_error() {
        let fall: Value = serde_json::from_str(include_str!(
            "../../../spec/einstellungen/faelle/gueltig-fassung-1.json"
        ))
        .expect("case");
        let text = fall["text"].as_str().expect("text");
        assert_eq!(
            einstellungen::lesen(text.as_bytes())
                .expect("valid")
                .fassung(),
            1
        );
        let r = schreiben(text.as_bytes(), &stand(json!({})), None);
        assert_eq!(r, Err(Dateifehler::Fassung(1)));
        assert_eq!(r.expect_err("error").code(), "ebenen.datei_fassung");
    }

    #[test]
    fn a_file_that_fails_contract_2_is_an_error() {
        let mut fremd = alt();
        fremd["unbekannt"] = json!(1);
        let text = serde_json::to_vec(&fremd).expect("bytes");
        let r = schreiben(&text, &stand(json!({})), None);
        assert_eq!(r, Err(Dateifehler::Eingabe("einst.schluessel_unbekannt")));
        assert_eq!(r.expect_err("error").code(), "ebenen.datei_ungueltig");
        let mut drei = alt();
        drei["fassung"] = json!(3);
        let text = serde_json::to_vec(&drei).expect("bytes");
        // The crate `einstellungen` reads version 3, and the loader writes into it (OPEN 17); it never raises a file of version 2
        // (contract 2, OPEN 19). alt: `assert_eq!(r, Err(Dateifehler::Fassung(3)))` with the code `ebenen.datei_fassung`; before
        // that alt: "Version 3 is not built in the crate `einstellungen`: its fields are unknown keys there." with
        // `Err(Dateifehler::Eingabe(_))`.
        let r = schreiben(&text, &stand(json!({})), None);
        assert!(r.is_ok(), "{r:?}");
        let mut vier = alt();
        vier["fassung"] = json!(4);
        let text = serde_json::to_vec(&vier).expect("bytes");
        // a version the reader does not know is no file of contract 2
        assert_eq!(
            schreiben(&text, &stand(json!({})), None).map_err(Dateifehler::code),
            Err("ebenen.datei_ungueltig")
        );
        assert_eq!(
            schreiben(b"{}", &stand(json!({})), None).map_err(Dateifehler::code),
            Err("ebenen.datei_ungueltig")
        );
    }

    #[test]
    fn the_options_without_a_field_stay_out() {
        // In a file of version 2 `optionen.herabstufen` stays out as well (OPEN 17, 19).
        let firma = json!({
            HERABSTUFEN: true,
            "optionen.lokale_ca": true,
            "optionen.copilot_eingeschraenktes_token": true
        });
        assert_eq!(neu(firma), neu(json!({})));
        for k in OHNE_FELD {
            assert!(katalog::eintrag(k).is_some(), "{k}");
        }
        // alt: `optionen.herabstufen` was the first entry of `OHNE_FELD`; it has the field `herabstufen` in version 3.
        assert!(!OHNE_FELD.contains(&HERABSTUFEN));
        assert!(katalog::eintrag(HERABSTUFEN).is_some());
        // In a file of version 3 the other options stay out too: no field besides `herabstufen` comes in.
        let mut ohne = drei(alt());
        ohne.as_object_mut().expect("object").remove("harness");
        let datei = neu3(&ohne, &stand(firma_ohne_feld()), Some(U));
        let mut schluessel: Vec<&String> = datei.as_object().expect("object").keys().collect();
        schluessel.sort();
        let mut erwartet: Vec<&String> = ohne.as_object().expect("object").keys().collect();
        let feld = "herabstufen".to_owned();
        erwartet.push(&feld);
        erwartet.sort();
        assert_eq!(schluessel, erwartet);
    }

    fn firma_ohne_feld() -> Value {
        json!({
            "optionen.lokale_ca": true,
            "optionen.copilot_eingeschraenktes_token": true,
            "optionen.herstellerzugang": true
        })
    }

    /// A person of the group `g-eins` and a person without a group.
    const U: &str = "ps_00000000000000000000000000000c01";
    const ANDERE: &str = "ps_00000000000000000000000000000c02";

    /// `stand(firma)` with the group `g-eins` of `U`, the values `gruppe` of that group and `nutzer` of `U`.
    fn stand_mit(firma: Value, gruppe: Value, nutzer: Value) -> Stand {
        let mut s = stand(firma);
        s.gruppen = vec![("g-eins".to_owned(), vec![U.to_owned()])];
        let (Value::Object(g), Value::Object(n)) = (gruppe, nutzer) else {
            panic!("objects");
        };
        s.werte.gruppen.insert("g-eins".to_owned(), g);
        s.werte.nutzer.insert(U.to_owned(), n);
        s
    }

    /// `datei` as a file of version 3.
    fn drei(mut datei: Value) -> Value {
        datei["fassung"] = json!(3);
        datei
    }

    /// The loader on `datei` (version 3): checked against contract 2, still version 3, RFC 8785 with a line feed.
    fn neu3(datei: &Value, s: &Stand, wer: Option<&str>) -> Value {
        let bytes = schreiben(&serde_json::to_vec(datei).expect("bytes"), s, wer).expect("file");
        assert_eq!(bytes.last(), Some(&b'\n'));
        let gelesen = einstellungen::lesen(&bytes).expect("contract 2");
        assert_eq!(gelesen.fassung(), 3);
        let wert: Value = serde_json::from_slice(&bytes).expect("JSON");
        let mut kanon = formate::kette::kanonisch(&wert).expect("canonical");
        kanon.push('\n');
        assert_eq!(bytes, kanon.into_bytes());
        assert_eq!(
            gelesen.herabstufen_an(),
            wert["herabstufen"]["an"] == json!(true)
        );
        wert
    }

    /// The field `herabstufen` the loader writes into the demo file as version 3.
    fn herabstufen(s: &Stand, wer: Option<&str>) -> Value {
        neu3(&drei(alt()), s, wer)["herabstufen"].clone()
    }

    #[test]
    fn version_3_without_a_value_is_off() {
        for wer in [None, Some(U), Some(ANDERE)] {
            assert_eq!(
                herabstufen(&stand_mit(json!({}), json!({}), json!({})), wer),
                json!({"an": false}),
                "{wer:?}"
            );
        }
        // A field of the file is replaced; the file cannot switch it on.
        let mut an = drei(alt());
        an["herabstufen"] = json!({"an": true});
        assert_eq!(
            neu3(&an, &stand(json!({})), Some(U))["herabstufen"],
            json!({"an": false})
        );
        // The other mappings work in version 3 as in version 2; only `fassung` and `herabstufen` differ.
        let mut datei = neu3(&drei(alt()), &stand(json!({})), Some(U));
        let mut zwei = neu(json!({}));
        datei.as_object_mut().expect("object").remove("herabstufen");
        datei["fassung"] = json!(2);
        assert_eq!(datei, zwei);
        let grenzen = json!([{"harness": "copilot", "erlaubt": ["low"]}]);
        let firma = json!({EFFORT_GRENZEN: grenzen, OHNE_RUECKFRAGE: true, TELEMETRIE: true});
        let mut datei = neu3(&drei(alt()), &stand(firma.clone()), Some(U));
        zwei = neu(firma);
        datei.as_object_mut().expect("object").remove("herabstufen");
        datei["fassung"] = json!(2);
        assert_eq!(datei, zwei);
    }

    #[test]
    fn company_on_and_no_lower_level_off_is_on() {
        let firma = json!({HERABSTUFEN: true});
        for s in [
            stand_mit(firma.clone(), json!({}), json!({})),
            stand_mit(
                firma.clone(),
                json!({HERABSTUFEN: true}),
                json!({HERABSTUFEN: true}),
            ),
        ] {
            assert_eq!(herabstufen(&s, Some(U)), json!({"an": true}));
        }
        // A value off for another group or person does not count for `U`.
        let mut s = stand_mit(firma, json!({}), json!({}));
        s.werte.nutzer.insert(
            ANDERE.to_owned(),
            serde_json::from_value(json!({HERABSTUFEN: false})).expect("map"),
        );
        s.gruppen
            .push(("g-zwei".to_owned(), vec![ANDERE.to_owned()]));
        s.werte.gruppen.insert(
            "g-zwei".to_owned(),
            serde_json::from_value(json!({HERABSTUFEN: false})).expect("map"),
        );
        assert_eq!(herabstufen(&s, Some(U)), json!({"an": true}));
        assert_eq!(herabstufen(&s, Some(ANDERE)), json!({"an": false}));
        // Without a person the value is off (fail closed).
        assert_eq!(herabstufen(&s, None), json!({"an": false}));
    }

    #[test]
    fn company_on_and_a_lower_level_off_is_off() {
        let firma = json!({HERABSTUFEN: true});
        for (gruppe, nutzer) in [
            (json!({HERABSTUFEN: false}), json!({})),
            (json!({}), json!({HERABSTUFEN: false})),
            (json!({HERABSTUFEN: false}), json!({HERABSTUFEN: true})),
            (json!({HERABSTUFEN: true}), json!({HERABSTUFEN: false})),
        ] {
            let s = stand_mit(firma.clone(), gruppe.clone(), nutzer.clone());
            assert_eq!(
                herabstufen(&s, Some(U)),
                json!({"an": false}),
                "{gruppe} {nutzer}"
            );
            // A person outside the group of `U` keeps the value of the company.
            assert_eq!(herabstufen(&s, Some(ANDERE)), json!({"an": true}));
        }
    }

    #[test]
    fn company_off_and_a_lower_level_on_stays_off() {
        for firma in [json!({HERABSTUFEN: false}), json!({})] {
            for (gruppe, nutzer) in [
                (json!({HERABSTUFEN: true}), json!({})),
                (json!({}), json!({HERABSTUFEN: true})),
                (json!({HERABSTUFEN: true}), json!({HERABSTUFEN: true})),
            ] {
                let s = stand_mit(firma.clone(), gruppe.clone(), nutzer.clone());
                assert_eq!(
                    herabstufen(&s, Some(U)),
                    json!({"an": false}),
                    "{firma} {gruppe} {nutzer}"
                );
            }
        }
    }

    #[test]
    fn version_2_stays_without_the_field_and_byte_equal() {
        let s = stand_mit(json!({HERABSTUFEN: true}), json!({}), json!({}));
        // a file of version 2 the loader has already written: nothing else acts on it
        let a = schreiben(VORFUEHRUNG.as_bytes(), &stand(json!({})), None).expect("file");
        for wer in [None, Some(U)] {
            let b = schreiben(&a, &s, wer).expect("file");
            assert_eq!(a, b, "{wer:?}");
            let datei: Value = serde_json::from_slice(&b).expect("JSON");
            assert!(datei.get("herabstufen").is_none());
            assert_eq!(datei["fassung"], json!(2));
            assert!(
                !einstellungen::lesen(&b)
                    .expect("contract 2")
                    .herabstufen_an()
            );
        }
        // A value of the level `firma` for `optionen.herabstufen` does not act on version 2, not even an invalid one.
        assert_eq!(
            schreiben(&a, &stand(json!({HERABSTUFEN: "an"})), Some(U)),
            Ok(a)
        );
    }

    #[test]
    fn version_3_keeps_its_leseklassen() {
        let leseklassen = json!([
            {"ebene": "nutzer", "wer": "ps_0123456789abcdef0123456789abcdef", "klasse": "customer"},
            {"ebene": "gruppe", "wer": "g-a", "klasse": "public"}
        ]);
        let mut datei = drei(alt());
        datei["leseklassen"] = leseklassen.clone();
        let s = stand_mit(json!({HERABSTUFEN: true}), json!({}), json!({}));
        let neu = neu3(&datei, &s, Some(U));
        assert_eq!(neu["leseklassen"], leseklassen);
        assert_eq!(neu["herabstufen"], json!({"an": true}));
        // the same input gives the same bytes
        let text = serde_json::to_vec(&neu).expect("bytes");
        let a = schreiben(&text, &s, Some(U)).expect("file");
        assert_eq!(a, schreiben(&a, &s, Some(U)).expect("file"));
    }

    #[test]
    fn an_invalid_value_of_herabstufen_is_an_error_in_version_3() {
        let text = serde_json::to_vec(&drei(alt())).expect("bytes");
        for wert in [json!("an"), json!(null), json!(1), json!({"an": true})] {
            for wer in [None, Some(U)] {
                let r = schreiben(&text, &stand(json!({HERABSTUFEN: wert})), wer);
                assert_eq!(r, Err(Dateifehler::Wert(HERABSTUFEN)), "{wert} {wer:?}");
                assert_eq!(r.expect_err("error").code(), "ebenen.firmenwert_ungueltig");
            }
        }
    }

    #[test]
    fn a_file_of_version_1_is_an_error_also_with_a_person() {
        let fall: Value = serde_json::from_str(include_str!(
            "../../../spec/einstellungen/faelle/gueltig-fassung-1.json"
        ))
        .expect("case");
        let text = fall["text"].as_str().expect("text");
        let s = stand_mit(json!({HERABSTUFEN: true}), json!({}), json!({}));
        let r = schreiben(text.as_bytes(), &s, Some(U));
        assert_eq!(r, Err(Dateifehler::Fassung(1)));
        assert_eq!(r.expect_err("error").code(), "ebenen.datei_fassung");
    }

    #[test]
    fn the_target_of_the_telemetry_goes_from_every_route() {
        let mut datei = alt();
        let mut zweite = datei["routen"][0].clone();
        zweite["schluessel"] = json!("copilot-zwei");
        datei["routen"].as_array_mut().expect("routes").push(zweite);
        let text = serde_json::to_vec(&datei).expect("bytes");
        let zaehlen = |d: &Value, host: &str| hosts(d).iter().filter(|h| *h == host).count();
        for host in TELEMETRIE_HOSTS {
            assert_eq!(zaehlen(&datei, host), 2, "{host}");
        }
        let bytes = schreiben(&text, &stand(json!({})), None).expect("file");
        let neu: Value = serde_json::from_slice(&bytes).expect("JSON");
        for host in TELEMETRIE_HOSTS {
            assert_eq!(zaehlen(&neu, host), 0, "{host}");
        }
        assert_eq!(hosts(&neu).len(), hosts(&datei).len() - 4);
        // Every host of the closed list of contract 2, OPEN 12 goes; the target of the plan Business goes as well (alt: it
        // stayed as a target of the file).
        assert!(
            !hosts(&neu)
                .iter()
                .any(|h| h == "telemetry.business.githubcopilot.com")
        );
    }

    #[test]
    fn only_a_host_of_the_list_byte_for_byte_counts_as_telemetry() {
        let mut datei = alt();
        let vorlage = datei["routen"][0]["netzziele"]
            .as_array()
            .expect("targets")
            .iter()
            .find(|z| z["host"] == "telemetry.business.githubcopilot.com")
            .expect("target")
            .clone();
        let aehnlich = [
            "eu.telemetry.business.githubcopilot.com",
            "telemetry.business.githubcopilot.com.example",
            "telemetry.githubcopilot.com",
        ];
        for host in aehnlich {
            let mut ziel = vorlage.clone();
            ziel["host"] = json!(host);
            datei["routen"][0]["netzziele"]
                .as_array_mut()
                .expect("targets")
                .push(ziel);
        }
        let text = serde_json::to_vec(&datei).expect("bytes");
        let bytes = schreiben(&text, &stand(json!({})), None).expect("file");
        let neu: Value = serde_json::from_slice(&bytes).expect("JSON");
        for host in aehnlich {
            assert!(hosts(&neu).iter().any(|h| h == host), "{host}");
        }
        assert!(
            !hosts(&neu)
                .iter()
                .any(|h| TELEMETRIE_HOSTS.contains(&h.as_str()))
        );
    }

    #[test]
    fn the_bytes_are_canonical_and_the_same_for_the_same_input() {
        let s = stand(json!({TELEMETRIE: true}));
        let a = schreiben(VORFUEHRUNG.as_bytes(), &s, None).expect("file");
        let b = schreiben(&a, &s, None).expect("file");
        assert_eq!(a, b);
        let wert: Value = serde_json::from_slice(&a).expect("JSON");
        let mut kanon = formate::kette::kanonisch(&wert).expect("canonical");
        kanon.push('\n');
        assert_eq!(a, kanon.into_bytes());
    }

    /// 15.19.3: the five keys of the operator duties (A77, A78, A94) do not change the file of contract 2; empty and full maintenance
    /// lock nothing.
    #[test]
    fn the_keys_of_the_operator_duties_leave_the_file_byte_equal() {
        use crate::katalog::{
            ENTWURF_SPERRT, ENTWURFSMARKIERUNG, INVENTAR, INVENTAR_PFLEGE, KI_KENNZEICHNUNG,
        };
        let ohne = schreiben(VORFUEHRUNG.as_bytes(), &stand(json!({})), None).expect("a new file");
        let mit = schreiben(
            VORFUEHRUNG.as_bytes(),
            &stand(json!({
                KI_KENNZEICHNUNG: {"k-a": {"an": true, "text": "T", "orte": ["doku"]}},
                ENTWURFSMARKIERUNG: true,
                ENTWURF_SPERRT: false,
                INVENTAR: false,
                INVENTAR_PFLEGE: [{"art": "route", "name": "r", "status": "ausser_betrieb"}]
            })),
            None,
        )
        .expect("a new file");
        assert_eq!(ohne, mit);
    }
}

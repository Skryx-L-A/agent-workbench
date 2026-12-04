//! The loader writes the values of the level `firma` into the settings file (contract `rust/spec/regelebenen/README.md`,
//! section 15.14; contract 2, OPEN 11 and 12, decision E4).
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
/// The options of the pilot without a field in contract 2 (OPEN 17, 18, 20 and 21): the loader does not write them into this
/// file; their field follows with the build of their counterpart.
pub const OHNE_FELD: [&str; 4] = [
    "optionen.herabstufen",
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

/// The new settings file from `datei` (version 2) and the values of the level `firma` of `stand` (15.14):
///
/// - `effort.grenzen` becomes the block `effort` (`{"grenzen": <wert>}`). Without a value on the level `firma` the block is
///   gone: no effort is selectable, as with a missing block (contract 2, block `effort`).
/// - `optionen.copilot_ohne_rueckfrage` „aus" (also without a value) sets `harness.copilot.werkzeuge_ohne_rueckfrage` to the
///   empty list; „an" keeps the list of the file. A file without the entry `copilot` stays without it.
/// - `optionen.copilot_telemetrie` „aus" (also without a value) removes every target with a host of
///   [`TELEMETRIE_HOSTS`] from `routen[].netzziele` of every route; „an" keeps what the file carries.
///
/// The loader only narrows what the file allows; it adds no target and no tool. The four options of [`OHNE_FELD`] stay out.
/// The bytes are RFC 8785 with a line feed at the end.
///
/// # Errors
/// [`Dateifehler::Eingabe`] and [`Dateifehler::Fassung`] for the file read, [`Dateifehler::Wert`] for a value of the level
/// `firma`, [`Dateifehler::NichtTragbar`] when the new file fails contract 2. Every error leaves the file as it is.
pub fn schreiben(datei: &[u8], stand: &Stand) -> Result<Vec<u8>, Dateifehler> {
    let gelesen = einstellungen::lesen(datei).map_err(|f| Dateifehler::Eingabe(f.code()))?;
    if gelesen.fassung() != 2 {
        return Err(Dateifehler::Fassung(gelesen.fassung()));
    }
    let Some(Value::Object(mut neu)) = streng_lesen(datei) else {
        return Err(Dateifehler::Eingabe("einst.json_ungueltig"));
    };
    let grenzen = firmenwert(stand, EFFORT_GRENZEN)?;
    let ohne_rueckfrage = firmenwert(stand, OHNE_RUECKFRAGE)? == Some(&Value::Bool(true));
    let telemetrie = firmenwert(stand, TELEMETRIE)? == Some(&Value::Bool(true));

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
    if geschrieben.fassung() != 2 {
        return Err(Dateifehler::NichtTragbar("einst.fassung_unbekannt"));
    }
    Ok(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{
        Dateifehler, EFFORT_GRENZEN, OHNE_FELD, OHNE_RUECKFRAGE, TELEMETRIE, TELEMETRIE_HOSTS,
        schreiben,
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
        let bytes = schreiben(VORFUEHRUNG.as_bytes(), &stand(firma)).expect("a new file");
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
        let bytes = schreiben(&text, &stand(json!({OHNE_RUECKFRAGE: false}))).expect("file");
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
            serde_json::from_slice(&schreiben(&text, &stand(json!({}))).expect("file"))
                .expect("JSON");
        assert!(ohne.get("effort").is_none());
        let ersetzt: Value = serde_json::from_slice(
            &schreiben(&text, &stand(json!({EFFORT_GRENZEN: grenzen}))).expect("file"),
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
            let r = schreiben(VORFUEHRUNG.as_bytes(), &stand(firma.clone()));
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
        let r = schreiben(VORFUEHRUNG.as_bytes(), &s);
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
        let r = schreiben(text.as_bytes(), &stand(json!({})));
        assert_eq!(r, Err(Dateifehler::Fassung(1)));
        assert_eq!(r.expect_err("error").code(), "ebenen.datei_fassung");
    }

    #[test]
    fn a_file_that_fails_contract_2_is_an_error() {
        let mut fremd = alt();
        fremd["unbekannt"] = json!(1);
        let text = serde_json::to_vec(&fremd).expect("bytes");
        let r = schreiben(&text, &stand(json!({})));
        assert_eq!(r, Err(Dateifehler::Eingabe("einst.schluessel_unbekannt")));
        assert_eq!(r.expect_err("error").code(), "ebenen.datei_ungueltig");
        let mut drei = alt();
        drei["fassung"] = json!(3);
        let text = serde_json::to_vec(&drei).expect("bytes");
        // Version 3 is not built in the crate `einstellungen`: its fields are unknown keys there.
        assert!(matches!(
            schreiben(&text, &stand(json!({}))),
            Err(Dateifehler::Eingabe(_))
        ));
        assert_eq!(
            schreiben(b"{}", &stand(json!({}))).map_err(Dateifehler::code),
            Err("ebenen.datei_ungueltig")
        );
    }

    #[test]
    fn the_options_without_a_field_stay_out() {
        let firma = json!({
            "optionen.herabstufen": true,
            "optionen.lokale_ca": true,
            "optionen.copilot_eingeschraenktes_token": true
        });
        assert_eq!(neu(firma), neu(json!({})));
        for k in OHNE_FELD {
            assert!(katalog::eintrag(k).is_some(), "{k}");
        }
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
        let bytes = schreiben(&text, &stand(json!({}))).expect("file");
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
        let bytes = schreiben(&text, &stand(json!({}))).expect("file");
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
        let a = schreiben(VORFUEHRUNG.as_bytes(), &s).expect("file");
        let b = schreiben(&a, &s).expect("file");
        assert_eq!(a, b);
        let wert: Value = serde_json::from_slice(&a).expect("JSON");
        let mut kanon = formate::kette::kanonisch(&wert).expect("canonical");
        kanon.push('\n');
        assert_eq!(a, kanon.into_bytes());
    }
}

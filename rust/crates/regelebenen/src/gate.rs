//! The rule file of the gate (contract `rust/spec/regelebenen/README.md`, section 15.15; contract `gate`, section 5.4, "Regeldatei
//! Fassung 1"): the loader builds it from the levels `firma`, the groups of the person and the person itself. The gate reads only
//! this file.
//!
//! A pure function: it takes the state of the levels and the pseudonym of the person and hands back the bytes of the file. It opens
//! no file and asks no service. Where the service puts the file and how it binds it to a session is not part of this module.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::Stand;
use crate::katalog::{self, GATE_MCP, GATE_SPERRLISTE, SPERRLISTE_MAX};

/// The version of the rule file (gate 5.4).
pub const FASSUNG: i64 = 1;
/// Most bytes of the rule file that the gate reads (gate 5.4). The limits of the catalogue keep every file far below it (15.15).
pub const DATEI_MAX: usize = 1_048_576;

/// Why the loader writes no rule file. Every error is fail closed: the service does not start the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gatefehler {
    /// A value of `gate.sperrliste` or `gate.mcp` on a level that the file reads fails its line of the catalogue (stage 7 of 15.4)
    /// or is `null`; the key.
    Wert(&'static str),
    /// The union of `gate.sperrliste` has more than 256 entries; the loader never shortens it.
    ZuGross,
}

impl Gatefehler {
    /// The fixed code of the error (15.15).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Gatefehler::Wert(_) => "ebenen.wert_ungueltig",
            Gatefehler::ZuGross => "ebenen.gate_zu_gross",
        }
    }
}

/// The value of `schluessel` on the level `werte` as a list of texts; no value is the empty list. A value outside its line of the
/// catalogue is an error.
fn liste<'a>(
    stand: &Stand,
    werte: Option<&'a Map<String, Value>>,
    schluessel: &'static str,
) -> Result<Vec<&'a str>, Gatefehler> {
    let Some(wert) = werte.and_then(|w| w.get(schluessel)) else {
        return Ok(Vec::new());
    };
    let gut = katalog::eintrag(schluessel)
        .is_some_and(|e| katalog::wert_gueltig(e, wert, &stand.klassen, &stand.gruppen));
    if !gut {
        return Err(Gatefehler::Wert(schluessel));
    }
    Ok(wert
        .as_array()
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default())
}

/// The levels whose `gate.sperrliste` counts for `wer`: the company, every group that lists `wer` and the level of `wer`. Without a
/// person only the company.
fn ebenen<'s>(stand: &'s Stand, wer: Option<&str>) -> Vec<Option<&'s Map<String, Value>>> {
    let w = &stand.werte;
    let mut ebenen = vec![Some(&w.firma)];
    if let Some(wer) = wer {
        ebenen.extend(
            stand
                .gruppen
                .iter()
                .filter(|(_, m)| m.iter().any(|x| x == wer))
                .map(|(g, _)| w.gruppen.get(g)),
        );
        ebenen.push(w.nutzer.get(wer));
    }
    ebenen
}

/// The rule file of the gate for the person `wer` (a pseudonym, 15.2) or, without a person, for the level `firma` alone (15.15):
///
/// - `sperrliste` is the union of `gate.sperrliste` over the company, every group that lists `wer` and the level of `wer`
///   (direction `vereinigung`), without doubles byte for byte; `git push` and `git  push` stay two texts.
/// - `mcp` is `gate.mcp` of the company (direction `nur_firma`); a value on a group or a person does not count.
/// - The fixed default of the gate (`rm -rf /`, `rm -fr /`, `sudo`, `su`) is not in the file; the gate adds it itself.
///
/// The bytes are RFC 8785 with the keys `fassung`, `mcp` and `sperrliste`, both lists sorted byte for byte, and a line feed at the
/// end. Empty levels give `{"fassung":1,"mcp":[],"sperrliste":[]}`.
///
/// # Errors
/// [`Gatefehler::Wert`] for a value outside its line of the catalogue, [`Gatefehler::ZuGross`] for a union of more than 256
/// entries. The loader never shortens a list.
pub fn regeldatei(stand: &Stand, wer: Option<&str>) -> Result<Vec<u8>, Gatefehler> {
    let mut mcp = liste(stand, Some(&stand.werte.firma), GATE_MCP)?;
    let mut sperrliste: BTreeSet<&str> = BTreeSet::new();
    for werte in ebenen(stand, wer) {
        sperrliste.extend(liste(stand, werte, GATE_SPERRLISTE)?);
    }
    if sperrliste.len() > SPERRLISTE_MAX {
        return Err(Gatefehler::ZuGross);
    }
    mcp.sort_unstable();
    let mut datei = Map::new();
    datei.insert("fassung".to_owned(), Value::from(FASSUNG));
    datei.insert("mcp".to_owned(), Value::from(mcp));
    datei.insert(
        "sperrliste".to_owned(),
        Value::from(sperrliste.into_iter().collect::<Vec<_>>()),
    );
    // A JSON value of texts and one whole number holds no number that is not finite, so `kanonisch` cannot fail here; an empty
    // text would be no valid file, and the gate would refuse every call (gate 5.4, `gate.regeln`).
    let mut text = formate::kette::kanonisch(&Value::Object(datei)).unwrap_or_default();
    text.push('\n');
    Ok(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{DATEI_MAX, Gatefehler, regeldatei};
    use crate::Stand;
    use crate::katalog::{GATE_MCP, GATE_SPERRLISTE, SERVER_MAX, SPERREINTRAG_MAX, SPERRLISTE_MAX};

    const U: &str = "ps_00000000000000000000000000000c01";
    const V: &str = "ps_00000000000000000000000000000c02";

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value, gruppen: Value, nutzer: Value) -> Stand {
        Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern"], "admins": [],
            "gruppen": {"g-eins": [U], "g-zwei": [V]},
            "werte": {"firma": firma, "gruppen": gruppen, "nutzer": nutzer}
        }))
        .expect("state")
    }

    fn text(s: &Stand, wer: Option<&str>) -> String {
        String::from_utf8(regeldatei(s, wer).expect("file")).expect("utf-8")
    }

    fn sperr(l: &[&str]) -> Value {
        json!({ GATE_SPERRLISTE: l })
    }

    #[test]
    fn empty_levels_give_empty_lists() {
        let s = stand(json!({}), json!({}), json!({}));
        for wer in [None, Some(U), Some("ps_00000000000000000000000000000c09")] {
            assert_eq!(
                text(&s, wer),
                "{\"fassung\":1,\"mcp\":[],\"sperrliste\":[]}\n",
                "{wer:?}"
            );
        }
    }

    #[test]
    fn union_sorted_without_doubles_byte_for_byte() {
        let s = stand(
            sperr(&["sudo", "git push"]),
            json!({"g-eins": sperr(&["rm -rf /tmp", "git push"]), "g-zwei": sperr(&["curl"])}),
            json!({U: sperr(&["git  push", "a\tb", "a b", "rm -rf /tmp"]), V: sperr(&["wget"])}),
        );
        assert_eq!(
            text(&s, Some(U)),
            "{\"fassung\":1,\"mcp\":[],\"sperrliste\":[\"a\\tb\",\"a b\",\"git  push\",\"git push\",\"rm -rf /tmp\",\"sudo\"]}\n"
        );
        assert_eq!(
            text(&s, Some(V)),
            "{\"fassung\":1,\"mcp\":[],\"sperrliste\":[\"curl\",\"git push\",\"sudo\",\"wget\"]}\n"
        );
        // without a person only the company
        assert_eq!(
            text(&s, None),
            "{\"fassung\":1,\"mcp\":[],\"sperrliste\":[\"git push\",\"sudo\"]}\n"
        );
        // a person in two groups gets both (stricter); the same input gives the same bytes
        let mut zwei = s.clone();
        zwei.gruppen[1].1.push(U.to_owned());
        assert_eq!(
            text(&zwei, Some(U)),
            "{\"fassung\":1,\"mcp\":[],\"sperrliste\":[\"a\\tb\",\"a b\",\"curl\",\"git  push\",\"git push\",\"rm -rf /tmp\",\"sudo\"]}\n"
        );
        assert_eq!(regeldatei(&s, Some(U)), regeldatei(&s, Some(U)));
    }

    #[test]
    fn quote_and_backslash_are_escaped() {
        let s = stand(sperr(&["echo \"x\"", "c:\\x"]), json!({}), json!({}));
        assert_eq!(
            text(&s, None),
            "{\"fassung\":1,\"mcp\":[],\"sperrliste\":[\"c:\\\\x\",\"echo \\\"x\\\"\"]}\n"
        );
    }

    #[test]
    fn mcp_only_from_the_company_and_sorted() {
        let s = stand(
            json!({GATE_MCP: ["wiki", "tickets"]}),
            json!({"g-eins": {GATE_MCP: ["fremd"]}}),
            json!({U: {GATE_MCP: ["eigen"]}}),
        );
        for wer in [None, Some(U)] {
            assert_eq!(
                text(&s, wer),
                "{\"fassung\":1,\"mcp\":[\"tickets\",\"wiki\"],\"sperrliste\":[]}\n",
                "{wer:?}"
            );
        }
    }

    #[test]
    fn an_invalid_value_is_an_error() {
        for (firma, gruppen, nutzer, schluessel) in [
            (
                json!({GATE_MCP: ["Tickets"]}),
                json!({}),
                json!({}),
                GATE_MCP,
            ),
            (json!({GATE_MCP: null}), json!({}), json!({}), GATE_MCP),
            (
                sperr(&["sudo", "sudo"]),
                json!({}),
                json!({}),
                GATE_SPERRLISTE,
            ),
            (
                json!({GATE_SPERRLISTE: null}),
                json!({}),
                json!({}),
                GATE_SPERRLISTE,
            ),
            (
                json!({}),
                json!({"g-eins": {GATE_SPERRLISTE: "sudo"}}),
                json!({}),
                GATE_SPERRLISTE,
            ),
            (
                json!({}),
                json!({}),
                json!({U: sperr(&[" "])}),
                GATE_SPERRLISTE,
            ),
        ] {
            let s = stand(firma, gruppen, nutzer);
            let f = regeldatei(&s, Some(U)).expect_err("error");
            assert_eq!(f, Gatefehler::Wert(schluessel));
            assert_eq!(f.code(), "ebenen.wert_ungueltig");
        }
        // an invalid value of another group or person does not count, nor a value of gate.mcp below the company
        let s = stand(
            json!({}),
            json!({"g-zwei": {GATE_SPERRLISTE: "sudo"}, "g-eins": {GATE_MCP: "x"}}),
            json!({V: {GATE_SPERRLISTE: null}, U: {GATE_MCP: 1}}),
        );
        assert!(regeldatei(&s, Some(U)).is_ok());
        assert!(regeldatei(&s, None).is_ok());
        assert_eq!(
            regeldatei(&s, Some(V)),
            Err(Gatefehler::Wert(GATE_SPERRLISTE))
        );
    }

    fn eintraege(von: usize, bis: usize) -> Vec<String> {
        (von..bis).map(|i| format!("befehl {i:03}")).collect()
    }

    #[test]
    fn the_limit_of_256_entries_counts_the_union() {
        let l = |v: &[String]| json!({ GATE_SPERRLISTE: v });
        // 128 + 128 = 256: the limit exactly
        let s = stand(
            l(&eintraege(0, 128)),
            json!({}),
            json!({U: l(&eintraege(128, 256))}),
        );
        let datei: Value =
            serde_json::from_slice(&regeldatei(&s, Some(U)).expect("file")).expect("json");
        assert_eq!(datei["sperrliste"].as_array().map(Vec::len), Some(256));
        // a double counts once: 200 + 200 with 144 the same are 256
        let s = stand(
            l(&eintraege(0, 200)),
            json!({}),
            json!({U: l(&eintraege(56, 256))}),
        );
        assert!(regeldatei(&s, Some(U)).is_ok());
        // one more is an error, never a shortened list
        let s = stand(
            l(&eintraege(0, 129)),
            json!({}),
            json!({U: l(&eintraege(129, 257))}),
        );
        let f = regeldatei(&s, Some(U)).expect_err("too large");
        assert_eq!(f, Gatefehler::ZuGross);
        assert_eq!(f.code(), "ebenen.gate_zu_gross");
        // the same levels without the person are within the limit
        assert!(regeldatei(&s, None).is_ok());
    }

    #[test]
    fn one_mib_is_out_of_reach() {
        // the largest file: 256 distinct entries of 256 bytes that each need an escape (`"` becomes `\"`, `\` becomes `\\`),
        // and 64 servers of 64 bytes
        let gross: Vec<String> = (0..SPERRLISTE_MAX)
            .map(|i| {
                let kopf: String = (0..8)
                    .map(|bit| if (i >> bit) & 1 == 1 { '\\' } else { '"' })
                    .collect();
                format!("{kopf}{}", "\"".repeat(SPERREINTRAG_MAX - 8))
            })
            .collect();
        let server: Vec<String> = (0..SERVER_MAX)
            .map(|i| format!("{i:02}{}", "s".repeat(62)))
            .collect();
        let s = stand(
            json!({GATE_SPERRLISTE: gross, GATE_MCP: server}),
            json!({}),
            json!({}),
        );
        let datei = regeldatei(&s, None).expect("file");
        // 39 bytes of frame and end of line, 64 * 66 + 63 for mcp, 256 * (2 * 256 + 2) + 255 for the block list
        assert_eq!(datei.len(), 39 + 64 * 66 + 63 + 256 * 514 + 255);
        assert_eq!(datei.len(), 136_165);
        assert!(datei.len() < DATEI_MAX);
    }
}

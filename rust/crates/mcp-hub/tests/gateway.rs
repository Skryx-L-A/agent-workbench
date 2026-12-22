//! Contract `mcp-hub`, section 8: a sample answer of `tools/list` of a gateway (14 tools;
//! the vendor prefix written as `firma_`).

use mcp_hub::{Abgleich, abgleichen, ablegen, fingerabdruck, liste_lesen, name_trennen, sicht};
use serde_json::Value;

const LISTE: &str = include_str!("../../../spec/mcp-hub/faelle/gateway-tools-list.json");
const INVENTAR: &str = include_str!("../../../spec/mcp-hub/faelle/inventar-gateway.json");

fn antwort() -> Value {
    serde_json::from_str(LISTE).expect("tools/list")
}

#[test]
fn the_fourteen_tools_of_the_gateway_are_read_and_match_the_inventory() {
    let werkzeuge = liste_lesen(&antwort()).expect("list");
    assert_eq!(werkzeuge.len(), 14);
    let inventar: Value = serde_json::from_str(INVENTAR).expect("inventory");
    let mut eingeordnet: Vec<String> = ["lesen", "umkehrbar", "unumkehrbar"]
        .iter()
        .flat_map(|k| inventar[*k].as_array().expect("list").iter())
        .map(|n| n.as_str().expect("name").to_owned())
        .collect();
    eingeordnet.sort();
    let mut namen: Vec<String> = werkzeuge.iter().map(|w| w.name.clone()).collect();
    namen.sort();
    assert_eq!(
        namen, eingeordnet,
        "every tool of the list has exactly one class"
    );
    // the answer itself names no class the hub could use: `gwdienst_status` has no hints at all
    let status = werkzeuge
        .iter()
        .find(|w| w.name == "gwdienst_status")
        .expect("status");
    assert!(!status.roh.contains_key("annotations"));
}

#[test]
fn the_harness_sees_prefixed_names_without_hints() {
    let werkzeuge = liste_lesen(&antwort()).expect("list");
    let (sichtbar, zu_lang) = sicht("gateway", &werkzeuge);
    assert_eq!(zu_lang, Vec::<String>::new());
    assert_eq!(sichtbar.len(), 14);
    for v in &sichtbar {
        let o = v.as_object().expect("object");
        assert!(
            !o.contains_key("annotations")
                && !o.contains_key("_meta")
                && !o.contains_key("execution")
        );
        assert!(o.contains_key("inputSchema"));
        let name = o["name"].as_str().expect("name");
        let (server, werkzeug) = name_trennen(name).expect("split");
        assert_eq!(server, "gateway");
        assert!(werkzeuge.iter().any(|w| w.name == werkzeug), "{name}");
    }
}

#[test]
fn a_tool_unlocked_by_the_admin_changes_the_list_and_is_named() {
    let vorher_liste = liste_lesen(&antwort()).expect("list");
    let vorher = ablegen(&vorher_liste).expect("state");
    assert_eq!(abgleichen(None, &vorher), Abgleich::Erstmals);
    assert_eq!(abgleichen(Some(&vorher), &vorher), Abgleich::Gleich);

    // a new write tool after an unlock, one tool gone, one schema changed
    let mut a = antwort();
    let tools = a["result"]["tools"].as_array_mut().expect("tools");
    tools.retain(|t| t["name"] != "firma_wiki_get_attachments");
    tools.push(serde_json::json!({"name": "firma_jira_jira_create_issue",
        "inputSchema": {"type": "object", "properties": {"summary": {"type": "string"}}}}));
    for t in tools.iter_mut() {
        if t["name"] == "firma_jira_jira_search" {
            t["inputSchema"]["properties"]["limit"]["maximum"] = serde_json::json!(50);
        }
        if t["name"] == "gwdienst_status" {
            // a hint alone is no change (the description is: it is pinned)
            t["annotations"] = serde_json::json!({"readOnlyHint": false});
        }
    }
    let jetzt = ablegen(&liste_lesen(&a).expect("list")).expect("state");
    assert_eq!(
        abgleichen(Some(&vorher), &jetzt),
        Abgleich::Geaendert {
            neu: vec!["firma_jira_jira_create_issue".to_owned()],
            entfallen: vec!["firma_wiki_get_attachments".to_owned()],
            schema_geaendert: vec!["firma_jira_jira_search".to_owned()],
        }
    );
    assert_ne!(fingerabdruck(&vorher_liste), Ok(jetzt.fingerabdruck));
}

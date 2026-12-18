//! Every action and every actor goes through JSON and back unchanged.

use std::collections::BTreeSet;

use welt::{
    AbnahmeGrund, AgentZustand, Akteur, Handlung, Risiko, RisikoAbnahme, Stufe, Urteil,
    Weckbedingung, WeltZustand, Ziel,
};

use super::neu;
use crate::json::{akteur_aus, akteur_json, handlung_aus, handlung_json};

fn s(text: &str) -> String {
    text.to_owned()
}

fn alle_handlungen() -> Vec<Handlung> {
    let mut alle = ticket_handlungen();
    alle.extend(weitere_handlungen());
    alle
}

/// The actions on a ticket.
fn ticket_handlungen() -> Vec<Handlung> {
    let risiko: BTreeSet<Risiko> = [Risiko::Schnittstelle, Risiko::Zugangsdaten]
        .into_iter()
        .collect();
    vec![
        neu("t1", &["ada", "bob"], &[Risiko::Datenaufbau]),
        Handlung::Annehmen {
            ticket: s("t1"),
            adressaten: vec![s("ada")],
            team: Some(s("t1")),
        },
        Handlung::Uebernehmen { ticket: s("t1") },
        Handlung::Ergebnis {
            ticket: s("t1"),
            text: s("fertig"),
            commit: Some(s("abc")),
        },
        Handlung::Ergebnis {
            ticket: s("t1"),
            text: s("fertig"),
            commit: None,
        },
        Handlung::Parken {
            ticket: s("t1"),
            grund: s("g"),
            bedingung: Weckbedingung::Zeit(7),
        },
        Handlung::Parken {
            ticket: s("t1"),
            grund: s("g"),
            bedingung: Weckbedingung::Ticket(s("t2")),
        },
        Handlung::Wecken { jetzt: u64::MAX },
        Handlung::BrauchtDich {
            ticket: s("t1"),
            frage: s("f1"),
        },
        Handlung::PruefungAnfordern {
            ticket: s("t1"),
            pruefer: s("bob"),
        },
        Handlung::Pruefnotiz {
            ticket: s("t1"),
            urteil: Urteil::Maengel,
            notiz: s("n"),
        },
        Handlung::Pruefnotiz {
            ticket: s("t1"),
            urteil: Urteil::Bestanden,
            notiz: s("n"),
        },
        Handlung::Abnehmen {
            ticket: s("t1"),
            grund: AbnahmeGrund::Teilweise,
            bemerkung: Some(s("b")),
            dod_bestaetigt: true,
        },
        Handlung::Abnehmen {
            ticket: s("t1"),
            grund: AbnahmeGrund::Erledigt,
            bemerkung: None,
            dod_bestaetigt: false,
        },
        Handlung::Zurueckgeben {
            ticket: s("t1"),
            bemerkung: s("b"),
        },
        Handlung::WiederOeffnen {
            ticket: s("t1"),
            bemerkung: s("b"),
        },
        Handlung::Verwerfen {
            ticket: s("t1"),
            grund: s("g"),
        },
        Handlung::Umadressieren {
            ticket: s("t1"),
            adressaten: Vec::new(),
            team: None,
        },
        Handlung::RisikoSetzen {
            ticket: s("t1"),
            risiko,
        },
        Handlung::RisikoSetzen {
            ticket: s("t1"),
            risiko: BTreeSet::new(),
        },
    ]
}

/// The actions on agents, the world, the questions and the messages.
fn weitere_handlungen() -> Vec<Handlung> {
    vec![
        Handlung::Unterbrechen { ticket: s("t1") },
        Handlung::Fortsetzen { ticket: s("t1") },
        Handlung::AgentAnlegen {
            kennung: s("ada"),
            stufe: Stufe::Teamleiter,
            team: None,
        },
        Handlung::AgentAnlegen {
            kennung: s("bob"),
            stufe: Stufe::Mitglied,
            team: Some(s("t1")),
        },
        Handlung::AgentZustand {
            agent: s("ada"),
            zustand: AgentZustand::Archiviert,
        },
        Handlung::WeltZustand {
            zustand: WeltZustand::Pausiert,
        },
        Handlung::DodSetzen {
            punkte: vec![s("a"), s("b")],
        },
        Handlung::RisikoAbnahmeSetzen {
            wert: RisikoAbnahme::PrueferOderMensch,
        },
        Handlung::FrageStellen {
            kennung: s("f1"),
            text: s("?"),
        },
        Handlung::FrageBeantworten {
            frage: s("f1"),
            antwort: s("!"),
        },
        Handlung::FrageZuruecknehmen { frage: s("f1") },
        Handlung::Senden {
            ziel: Ziel::Kanal(vec![s("ada")]),
            text: s("hallo"),
        },
        Handlung::Senden {
            ziel: Ziel::Direkt(s("bob")),
            text: s("hi"),
        },
    ]
}

#[test]
fn every_action_goes_there_and_back() {
    let alle = alle_handlungen();
    let mut namen = BTreeSet::new();
    for h in alle {
        let wert = handlung_json(&h);
        namen.insert(wert["art"].as_str().expect("name").to_owned());
        assert_eq!(handlung_aus(&wert), Ok(h), "{wert}");
    }
    assert_eq!(namen.len(), 26, "one name per action of the core");
}

#[test]
fn every_actor_goes_there_and_back() {
    for a in [
        Akteur::Mensch(s("lena")),
        Akteur::Admin(s("betrieb")),
        Akteur::Agent(s("ada")),
        Akteur::System,
    ] {
        assert_eq!(akteur_aus(&akteur_json(&a)), Ok(a));
    }
}

#[test]
fn unknown_names_and_missing_fields_are_errors() {
    let unbekannt = serde_json::json!({"art": "zaubern", "ticket": "t1"});
    assert!(handlung_aus(&unbekannt).is_err());
    let ohne_ticket = serde_json::json!({"art": "uebernehmen"});
    assert!(handlung_aus(&ohne_ticket).is_err());
    let falsches_urteil =
        serde_json::json!({"art": "pruefnotiz", "ticket": "t1", "urteil": "gut", "notiz": "n"});
    assert!(handlung_aus(&falsches_urteil).is_err());
    let doppeltes_risiko = serde_json::json!({"art": "risiko_setzen", "ticket": "t1", "risiko": ["datenaufbau", "datenaufbau"]});
    assert!(handlung_aus(&doppeltes_risiko).is_err());
    assert!(akteur_aus(&serde_json::json!({"art": "mensch"})).is_err());
    assert!(akteur_aus(&serde_json::json!({"art": "gott", "kennung": "x"})).is_err());
}

//! Round trip of every file, restart after an interruption, refusals that write nothing.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;

use welt::{AbnahmeGrund, Akteur, Handlung, Stand};

use super::{Testordner, ablage_code, agent, mensch, neu, reiche_welt, tun, uebernehmen};
use crate::ablage::{self as form, VERLAUF};
use crate::json::{
    agent_aus, agent_json, frage_aus, frage_json, nachricht_aus, nachricht_json, ticket_aus,
    ticket_json,
};
use crate::{AblageCode, Fehler, Weltdienst};

#[test]
fn every_file_goes_there_and_back() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    reiche_welt(&mut d);
    let welt = d.welt().clone();
    // Every record of the world survives its own conversion.
    for a in welt.agenten() {
        assert_eq!(
            agent_aus(&agent_json(a)).as_ref(),
            Ok(a),
            "agent {}",
            a.kennung
        );
    }
    for tk in welt.tickets() {
        assert_eq!(
            ticket_aus(&ticket_json(tk)).as_ref(),
            Ok(tk),
            "ticket {}",
            tk.kennung
        );
    }
    for f in welt.fragen() {
        assert_eq!(
            frage_aus(&frage_json(f)).as_ref(),
            Ok(f),
            "question {}",
            f.kennung
        );
    }
    for n in welt.kanal() {
        assert_eq!(nachricht_aus(&nachricht_json(n)).as_ref(), Ok(n));
    }
    // Every file on disk is read strictly and gives the content of the world.
    let soll = form::dateien(&welt);
    let abbild = t.abbild();
    for (pfad, inhalt) in &soll {
        let roh = abbild
            .get(pfad)
            .unwrap_or_else(|| panic!("{pfad} is written"));
        let datei = form::datei_lesen(pfad, roh).expect("file is read strictly");
        assert_eq!(&datei.inhalt, inhalt, "{pfad}");
        let wieder = form::bytes(pfad, &datei).expect("file is written");
        assert_eq!(
            form::datei_lesen(pfad, &wieder).expect("again"),
            datei,
            "{pfad}"
        );
    }
    for pfad in [
        "welt.json",
        "kanal.json",
        "tickets/t1.json",
        "tickets/t1-rest.json",
        "tickets/t2.json",
        "tickets/t3.json",
        "fragen/f1.json",
        "direkt/ada+bob.json",
    ] {
        assert!(soll.contains_key(pfad), "{pfad} is a file of the store");
    }
    assert_eq!(
        abbild.len(),
        soll.len() + 1,
        "the files and the history, nothing else"
    );
    // Folders 0700, files 0600.
    for (pfad, modus) in [
        ("", 0o700),
        ("tickets", 0o700),
        ("fragen", 0o700),
        ("direkt", 0o700),
        ("welt.json", 0o600),
        ("tickets/t1.json", 0o600),
        (VERLAUF, 0o600),
    ] {
        let m = fs::metadata(t.welt().join(pfad)).expect("path exists");
        assert_eq!(m.permissions().mode() & 0o7777, modus, "mode of '{pfad}'");
    }
    // Opening again gives the same world.
    let nummer = d.nummer();
    drop(d);
    let wieder = t.oeffnen().expect("world opens");
    assert_eq!(*wieder.welt(), welt);
    assert_eq!(wieder.nummer(), nummer);
    assert_eq!(wieder.naechste_weckzeit(), Some(500));
    assert_eq!(t.abbild(), abbild, "opening a whole store writes nothing");
}

#[test]
fn the_history_is_only_appended() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    let vorher = fs::read(t.welt().join(VERLAUF)).expect("history");
    tun(&mut d, &mensch(), neu("t1", &["haupt"], &[]));
    let nachher = fs::read(t.welt().join(VERLAUF)).expect("history");
    assert!(nachher.starts_with(&vorher), "the old lines stay");
    // two lines: two line ends, so three parts
    assert_eq!(nachher.split(|b| *b == b'\n').count(), 3);
    assert_eq!(d.nummer(), 2);
}

/// Cuts the last line of the history: the state after an action that wrote its files but not its history line.
fn letzte_zeile_weg(t: &Testordner) {
    let pfad = t.welt().join(VERLAUF);
    let roh = fs::read(&pfad).expect("history");
    let ohne_ende = &roh[..roh.len() - 1];
    let laenge = ohne_ende
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |i| i + 1);
    let datei = OpenOptions::new()
        .write(true)
        .open(&pfad)
        .expect("history opens");
    datei
        .set_len(u64::try_from(laenge).expect("length fits"))
        .expect("history is cut");
}

#[test]
fn restart_after_an_interruption_between_files_and_history() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    reiche_welt(&mut d);
    let welt_vorher = d.welt().clone();
    let nummer_vorher = d.nummer();
    let abbild_vorher = t.abbild();
    // An action that creates a file, interrupted after its files.
    tun(&mut d, &mensch(), neu("t9", &["haupt"], &[]));
    drop(d);
    letzte_zeile_weg(&t);
    // A temporary file of a write that never reached its rename.
    fs::write(t.welt().join("tickets/.t9.json.tmp"), b"halb").expect("temporary file");
    let mut d = t.oeffnen().expect("world opens after the interruption");
    assert_eq!(*d.welt(), welt_vorher, "the unanswered action is gone");
    assert_eq!(d.nummer(), nummer_vorher);
    assert_eq!(
        t.abbild(),
        abbild_vorher,
        "the files of the interrupted action are removed"
    );
    // A changed file of an interrupted action is written back from the history.
    tun(&mut d, &agent("haupt"), neu("t8", &["haupt"], &[]));
    tun(&mut d, &agent("haupt"), uebernehmen("t8"));
    let welt_davor = d.welt().clone();
    let nummer_davor = d.nummer();
    let ergebnis = Handlung::Ergebnis {
        ticket: "t8".to_owned(),
        text: "fertig".to_owned(),
        commit: None,
    };
    tun(&mut d, &agent("haupt"), ergebnis);
    drop(d);
    letzte_zeile_weg(&t);
    let mut d = t.oeffnen().expect("world opens");
    assert_eq!(*d.welt(), welt_davor);
    assert_eq!(d.nummer(), nummer_davor);
    assert_eq!(
        d.welt().ticket("t8").map(|tk| tk.stand),
        Some(Stand::Laeuft)
    );
    // The world goes on; the next action gets the next number.
    let ergebnis = Handlung::Ergebnis {
        ticket: "t8".to_owned(),
        text: "fertig".to_owned(),
        commit: None,
    };
    tun(&mut d, &agent("haupt"), ergebnis);
    assert_eq!(d.nummer(), nummer_davor + 1);
    drop(d);
    assert_eq!(t.oeffnen().expect("world opens").nummer(), nummer_davor + 1);
}

#[test]
fn a_torn_last_line_is_cut() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    tun(&mut d, &mensch(), neu("t1", &["haupt"], &[]));
    drop(d);
    let pfad = t.welt().join(VERLAUF);
    let vorher = fs::read(&pfad).expect("history");
    let mut datei = OpenOptions::new()
        .append(true)
        .open(&pfad)
        .expect("history opens");
    datei.write_all(b"{\"nummer\":3,\"akt").expect("torn line");
    drop(datei);
    let d = t.oeffnen().expect("world opens");
    assert_eq!(d.nummer(), 2);
    assert_eq!(
        fs::read(&pfad).expect("history"),
        vorher,
        "the torn line is cut"
    );
}

#[test]
fn a_refusal_of_the_core_writes_nothing() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    reiche_welt(&mut d);
    let abbild = t.abbild();
    let welt = d.welt().clone();
    let nummer = d.nummer();
    // A member approves: refused by the core.
    let h = Handlung::Abnehmen {
        ticket: "t1-rest".to_owned(),
        grund: AbnahmeGrund::Erledigt,
        bemerkung: None,
        dod_bestaetigt: true,
    };
    let ergebnis = d.handeln(&agent("ada"), h, None);
    assert!(
        matches!(ergebnis, Err(Fehler::Abgelehnt(_))),
        "{ergebnis:?}"
    );
    // The system approves nothing either; a wrong expected version is refused.
    let h = Handlung::Verwerfen {
        ticket: "t2".to_owned(),
        grund: "weg".to_owned(),
    };
    assert!(matches!(
        d.handeln(&Akteur::System, h.clone(), None),
        Err(Fehler::Abgelehnt(_))
    ));
    assert!(matches!(
        d.handeln(&mensch(), h, Some(99)),
        Err(Fehler::Abgelehnt(_))
    ));
    assert_eq!(t.abbild(), abbild, "no file changes");
    assert_eq!(*d.welt(), welt);
    assert_eq!(d.nummer(), nummer);
}

#[test]
fn two_names_that_differ_in_case_are_refused_before_any_write() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    tun(&mut d, &mensch(), neu("t1", &["haupt"], &[]));
    let abbild = t.abbild();
    let welt = d.welt().clone();
    let code = ablage_code(d.handeln(&mensch(), neu("T1", &["haupt"], &[]), None));
    assert_eq!(code, AblageCode::Namenskollision);
    assert_eq!(t.abbild(), abbild);
    assert_eq!(*d.welt(), welt);
    // The service is not disturbed: the next action is accepted.
    tun(&mut d, &mensch(), neu("t2", &["haupt"], &[]));
}

#[test]
fn a_second_service_and_a_second_creation_are_refused() {
    let t = Testordner::neu();
    let d = t.anlegen();
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Belegt);
    let zweite = Weltdienst::anlegen(
        t.pfad(),
        &t.welt(),
        t.eigner(),
        "w2",
        "Zweite",
        "lena",
        "haupt",
    );
    assert_eq!(ablage_code(zweite), AblageCode::Vorhanden);
    drop(d);
    t.oeffnen()
        .expect("world opens once the first service is gone");
}

#[test]
fn the_core_refuses_bad_identifiers_at_creation() {
    let t = Testordner::neu();
    let ergebnis = Weltdienst::anlegen(
        t.pfad(),
        &t.welt(),
        t.eigner(),
        "w1",
        "Welt",
        "lena",
        "system",
    );
    assert!(matches!(ergebnis, Err(Fehler::Abgelehnt(_))));
    assert!(!t.welt().exists(), "a refused creation writes nothing");
}

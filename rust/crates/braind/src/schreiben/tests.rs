//! Tests of the write path (part b): the gate, the decision point and Forgejo are fakes; the rights are the real ones.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::{
    OhneOrte, Orte, Schreibtor, Stellenantwort, Torantwort, Torweg, glob, grund_pruefen, hex64,
    ist_geschuetzt, tor_fehler, trifft,
};
use crate::rechte::ForgejoRaeume;
use crate::rechte::tests::{
    FakeForgejo, FakeStelle, PS1, PS2, Takt, lage, lesen_recht, raeume_mit, repo, schreiben_recht,
    sitzung, sitzung_alt,
};
use crate::typen::{Schreibart, grenzen};
use crate::{
    Fehlercode, Freigabestand, Hochgeladen, Hochladen, Lage, SchreibAnfrage, Schreibergebnis,
    Schreibweg,
};

// --- fakes ---------------------------------------------------------------------------------------------------------------

/// The write gate as a fake: the answers come from a queue, every call is logged.
struct FakeTor {
    antworten: Mutex<VecDeque<Torantwort>>,
    log: Mutex<Vec<(Value, Value, Value)>>,
    /// The classes of the settings handed in with every call.
    staende: Mutex<Vec<Vec<String>>>,
}

impl FakeTor {
    fn neu(antworten: Vec<Torantwort>) -> Arc<Self> {
        Arc::new(Self {
            antworten: Mutex::new(antworten.into()),
            log: Mutex::new(Vec::new()),
            staende: Mutex::new(Vec::new()),
        })
    }

    fn aufrufe(&self) -> usize {
        self.log.lock().unwrap().len()
    }
}

impl Schreibtor for Arc<FakeTor> {
    fn entscheide(
        &self,
        stand: &Lage,
        anfrage: &Value,
        kontext: &Value,
        lage: &Value,
    ) -> Torantwort {
        self.staende
            .lock()
            .unwrap()
            .push(stand.vorgabe.klassen().to_vec());
        self.log
            .lock()
            .unwrap()
            .push((anfrage.clone(), kontext.clone(), lage.clone()));
        self.antworten
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Torantwort::Abgelehnt("keine-antwort".to_owned()))
    }
}

/// A place with a class.
struct Ort(Option<&'static str>);

impl Orte for Ort {
    fn ortsklasse(&self, _stand: &Lage, _raum: &str, _pfad: &str) -> Option<String> {
        self.0.map(str::to_owned)
    }
}

struct Aufbau {
    f: Arc<FakeForgejo>,
    s: Arc<FakeStelle>,
    tor: Arc<FakeTor>,
    takt: Arc<Takt>,
    weg: Torweg,
    lage: Lage,
}

fn schreiben_antwort(klasse: &str, kunde: Option<&str>) -> Torantwort {
    Torantwort::Schreiben {
        klasse: klasse.to_owned(),
        kunde: kunde.map(str::to_owned),
    }
}

fn senken_antwort(klasse: &str, kunde: Option<&str>) -> Torantwort {
    Torantwort::FreigabeNoetig {
        klasse: klasse.to_owned(),
        kunde: kunde.map(str::to_owned),
        werkzeug: "brain_senken".to_owned(),
    }
}

fn aufbau_mit(antworten: Vec<Torantwort>, orte: Box<dyn Orte>) -> Aufbau {
    let f = FakeForgejo::neu(vec![
        repo("brain/r-eins", &schreiben_recht()),
        repo("brain/r-lesen", &lesen_recht()),
    ]);
    let s = FakeStelle::neu();
    let takt = Takt::neu();
    let tor = FakeTor::neu(antworten);
    let rechte: Arc<ForgejoRaeume> = Arc::new(raeume_mit(&f, &s, &takt));
    let weg = Torweg::neu(
        Box::new(Arc::clone(&tor)),
        Arc::new(Arc::clone(&s)),
        rechte,
        orte,
    )
    .mit_uhr(takt.uhr());
    Aufbau {
        f,
        s,
        tor,
        takt,
        weg,
        lage: lage(),
    }
}

fn aufbau(antworten: Vec<Torantwort>) -> Aufbau {
    aufbau_mit(antworten, Box::new(OhneOrte))
}

fn sha(text: &str) -> String {
    formate::kette::sha256_hex(text.as_bytes())
}

const ALT: &str = "---\ntitle: Titel\ndatenklasse: \"vertraulich\"\n---\nText\n";

fn neu_anfrage(raum: &str, pfad: &str, inhalt: &str) -> SchreibAnfrage {
    SchreibAnfrage {
        art: Schreibart::Anlegen,
        raum: raum.to_owned(),
        pfad: pfad.to_owned(),
        inhalt: Some(inhalt.to_owned()),
        klasse: None,
        kunde: crate::Kundenwahl::Offen,
        grund: None,
        vorher_sha256: None,
    }
}

fn aender_anfrage(raum: &str, pfad: &str, inhalt: &str, vorher: &str) -> SchreibAnfrage {
    SchreibAnfrage {
        art: Schreibart::Aendern,
        vorher_sha256: Some(vorher.to_owned()),
        ..neu_anfrage(raum, pfad, inhalt)
    }
}

fn senk_anfrage(raum: &str, pfad: &str, klasse: &str, vorher: &str) -> SchreibAnfrage {
    SchreibAnfrage {
        art: Schreibart::Umklassieren,
        raum: raum.to_owned(),
        pfad: pfad.to_owned(),
        inhalt: None,
        klasse: Some(klasse.to_owned()),
        kunde: crate::Kundenwahl::Keiner,
        grund: Some("Die Klasse war zu hoch gewaehlt".to_owned()),
        vorher_sha256: Some(vorher.to_owned()),
    }
}

fn hoch_anfrage(raum: &str, pfad: &str) -> Hochladen {
    Hochladen {
        raum: raum.to_owned(),
        pfad: pfad.to_owned(),
        klasse: "auto".to_owned(),
        kunde: None,
        grund: None,
    }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nbytes";

fn geschrieben(klasse: &str, kunde: Option<&str>, pfad: &str, bytes: &str) -> Schreibergebnis {
    Schreibergebnis::Geschrieben {
        raum: "r-eins".to_owned(),
        pfad: pfad.to_owned(),
        klasse: klasse.to_owned(),
        kunde: kunde.map(str::to_owned),
        sha256: sha(bytes),
    }
}

// --- creating ------------------------------------------------------------------------------------------------------------

#[test]
fn a_new_note_is_written_with_the_class_of_the_gate_as_the_last_line() {
    let a = aufbau(vec![schreiben_antwort("intern", None)]);
    let r = a
        .weg
        .schreiben(
            &a.lage,
            &sitzung(PS1),
            &neu_anfrage("r-eins", "a/neu.md", "neu"),
        )
        .unwrap();
    let bytes = "---\ndatenklasse: \"intern\"\n---\nneu";
    assert_eq!(r, geschrieben("intern", None, "a/neu.md", bytes));
    // the same hash as the case files of the contract carry
    assert_eq!(
        sha(bytes),
        concat!(
            "5980c8fa576ead9e3c82ac95908be978",
            "cbc64a91d5ff6a0f9c0969291087c956"
        )
    );
    assert_eq!(a.f.lies("brain/r-eins", "a/neu.md").as_deref(), Some(bytes));
    let g = a.f.geschrieben.lock().unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].0, "brain/r-eins");
    assert_eq!(g[0].1.len(), 1);
    assert_eq!(g[0].1[0].vorher_sha256, None);
    assert_eq!(g[0].2, "anlegen a/neu.md");
}

#[test]
fn the_gate_gets_the_request_the_origin_human_and_the_state() {
    let a = aufbau_mit(
        vec![schreiben_antwort("intern", None)],
        Box::new(Ort(Some("intern"))),
    );
    a.weg
        .schreiben(
            &a.lage,
            &sitzung(PS1),
            &neu_anfrage("r-eins", "a/neu.md", "neu"),
        )
        .unwrap();
    let log = a.tor.log.lock().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(
        log[0].0,
        json!({"art": "anlegen", "ziel": "a/neu.md", "inhalt": "neu"})
    );
    assert_eq!(
        log[0].1,
        json!({
            "herkunft": "mensch",
            "sitzung": null,
            "route": null,
            "freigabe": null,
            "person": PS1,
            "entscheidend": null,
        })
    );
    assert_eq!(
        log[0].2,
        json!({
            "ziel": {"vorhanden": false},
            "ort": "intern",
            "kennzeichen": [],
            "erkannt": {"klasse": null, "kunden": []},
            "erbe": null,
        })
    );
}

#[test]
fn the_gate_gets_the_settings_of_the_call_not_a_copy_of_the_start() {
    let a = aufbau(vec![
        schreiben_antwort("intern", None),
        schreiben_antwort("intern", None),
        schreiben_antwort("intern", None),
    ]);
    let sitz = sitzung(PS1);
    let alt = a.lage.vorgabe.klassen().to_vec();
    a.weg
        .schreiben(&a.lage, &sitz, &neu_anfrage("r-eins", "a/eins.md", "eins"))
        .unwrap();
    // the file changed: the same write path is called with other settings (contract `braind`, 10.3)
    let mut neu_lage = a.lage.clone();
    neu_lage.vorgabe = datentor::Vorgabe::neu(
        vec!["offen".to_owned(), "zu".to_owned()],
        None,
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    a.weg
        .schreiben(
            &neu_lage,
            &sitz,
            &neu_anfrage("r-eins", "a/zwei.md", "zwei"),
        )
        .unwrap();
    a.weg
        .vorpruefen(
            &neu_lage,
            &sitz,
            &neu_anfrage("r-eins", "a/drei.md", "drei"),
        )
        .unwrap();
    let staende = a.tor.staende.lock().unwrap();
    assert_eq!(
        *staende,
        vec![
            alt,
            vec!["offen".to_owned(), "zu".to_owned()],
            vec!["offen".to_owned(), "zu".to_owned()],
        ]
    );
}

#[test]
fn a_chosen_class_a_customer_and_a_reason_go_to_the_gate_and_the_customer_into_the_note() {
    let a = aufbau(vec![schreiben_antwort("kundendaten", Some("k-eins"))]);
    let mut anfrage = neu_anfrage("r-eins", "a/kunde.md", "text");
    anfrage.klasse = Some("kundendaten".to_owned());
    anfrage.kunde = crate::Kundenwahl::Kunde("k-eins".to_owned());
    anfrage.grund = Some("fuer den Kunden angelegt".to_owned());
    let r = a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    let bytes = "---\ndatenklasse: \"kundendaten\"\nkunde: \"k-eins\"\n---\ntext";
    assert_eq!(
        r,
        geschrieben("kundendaten", Some("k-eins"), "a/kunde.md", bytes)
    );
    assert_eq!(
        a.f.lies("brain/r-eins", "a/kunde.md").as_deref(),
        Some(bytes)
    );
    let log = a.tor.log.lock().unwrap();
    assert_eq!(
        log[0].0,
        json!({
            "art": "anlegen", "ziel": "a/kunde.md", "inhalt": "text", "klasse": "kundendaten",
            "kunde": "k-eins", "grund": "fuer den Kunden angelegt"
        })
    );
}

#[test]
fn a_new_note_needs_a_room_a_write_role_a_free_path_and_an_unprotected_place() {
    let mut a = aufbau(Vec::new());
    let s = sitzung(PS1);
    let schreibe = |a: &Aufbau, raum: &str, pfad: &str| {
        a.weg.schreiben(&a.lage, &s, &neu_anfrage(raum, pfad, "x"))
    };
    assert_eq!(
        schreibe(&a, "gibt-es-nicht", "a.md"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        schreibe(&a, "r-lesen", "a.md"),
        Err(Fehlercode::SchreibrechtFehlt)
    );
    a.f.lege(
        "brain/r-eins",
        "a/da.md",
        "---\ndatenklasse: \"intern\"\n---\n",
    );
    assert_eq!(
        schreibe(&a, "r-eins", "a/da.md"),
        Err(Fehlercode::ZielVorhanden)
    );
    a.lage.konfig.geschuetzt = vec!["quellen".to_owned(), "*/sitzungen/*".to_owned()];
    assert_eq!(
        schreibe(&a, "r-eins", "quellen/x.md"),
        Err(Fehlercode::ZielGesperrt)
    );
    assert_eq!(
        schreibe(&a, "r-eins", "Quellen/x/y.md"),
        Err(Fehlercode::ZielGesperrt)
    );
    assert_eq!(
        schreibe(&a, "r-eins", "a/sitzungen/x.md"),
        Err(Fehlercode::ZielGesperrt)
    );
    // Forgejo mute is no free path
    *a.f.datei_fehler.lock().unwrap() = Some(Fehlercode::ForgejoStumm);
    assert_eq!(
        schreibe(&a, "r-eins", "b/neu.md"),
        Err(Fehlercode::ForgejoStumm)
    );
    // the gate was asked for none of these
    assert_eq!(a.tor.aufrufe(), 0);
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn a_note_in_the_form_of_a_companion_note_is_laid_only_by_the_upload() {
    let a = aufbau(Vec::new());
    let s = sitzung(PS1);
    // A file without its companion note has the default level; a note laid next to it would set its class without the
    // gate seeing a lowering. So `<file>.md` with an allowed ending of `<file>` is refused before the gate.
    a.f.lege("brain/r-eins", "a/vertrag.pdf", "%PDF-1.7");
    for pfad in [
        "a/vertrag.pdf.md",
        "a/neu.pdf.md",
        "a/bild.PNG.md",
        "x.docx.md",
    ] {
        assert_eq!(
            a.weg
                .schreiben(&a.lage, &s, &neu_anfrage("r-eins", pfad, "x")),
            Err(Fehlercode::ZielGesperrt),
            "{pfad}"
        );
    }
    assert_eq!(a.tor.aufrufe(), 0);
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn a_request_of_the_wrong_form_is_refused_before_anything_is_asked() {
    let a = aufbau(Vec::new());
    let s = sitzung(PS1);
    let gut = neu_anfrage("r-eins", "a/neu.md", "neu");
    let mut faelle: Vec<(&str, SchreibAnfrage)> = Vec::new();
    let mut f = gut.clone();
    f.pfad = "a/neu".to_owned();
    faelle.push(("path without .md", f));
    let mut f = gut.clone();
    f.pfad = "a/../neu.md".to_owned();
    faelle.push(("path with ..", f));
    let mut f = gut.clone();
    f.inhalt = None;
    faelle.push(("no text", f));
    let mut f = gut.clone();
    f.inhalt = Some("---\ndatenklasse: oeffentlich\n---\nx".to_owned());
    faelle.push(("text opens a block", f));
    let mut f = gut.clone();
    f.inhalt = Some("x".repeat(grenzen::NOTIZ + 1));
    faelle.push(("text too long", f));
    let mut f = gut.clone();
    f.vorher_sha256 = Some("0".repeat(64));
    faelle.push(("old state for a new note", f));
    let mut f = gut.clone();
    f.kunde = crate::Kundenwahl::Kunde("k-eins".to_owned());
    faelle.push(("customer without class", f));
    let mut f = gut.clone();
    f.grund = Some("ein langer Grund".to_owned());
    faelle.push(("reason without class", f));
    let mut f = gut.clone();
    f.klasse = Some(String::new());
    faelle.push(("empty class", f));
    let mut f = gut.clone();
    f.klasse = Some("intern".to_owned());
    f.grund = Some("kurz".to_owned());
    faelle.push(("reason too short", f));
    let mut f = gut.clone();
    f.klasse = Some("intern".to_owned());
    f.grund = Some(" mit Leerzeichen vorn".to_owned());
    faelle.push(("reason with a space first", f));
    let mut f = gut;
    f.klasse = Some("intern".to_owned());
    f.grund = Some("mit\nZeilenumbruch".to_owned());
    faelle.push(("reason with a control character", f));
    for (name, anfrage) in faelle {
        assert_eq!(
            a.weg.schreiben(&a.lage, &s, &anfrage),
            Err(Fehlercode::AnfrageUngueltig),
            "{name}"
        );
    }
    assert_eq!(a.tor.aufrufe(), 0);
    // a path that does not fit is a missing note for a change
    let mut f = aender_anfrage("r-eins", "a/neu", "x", &"0".repeat(64));
    assert_eq!(
        a.weg.schreiben(&a.lage, &s, &f),
        Err(Fehlercode::NichtGefunden)
    );
    // a change needs the state as 64 hex digits
    f.pfad = "a/neu.md".to_owned();
    f.vorher_sha256 = Some("ABC".to_owned());
    assert_eq!(
        a.weg.schreiben(&a.lage, &s, &f),
        Err(Fehlercode::AnfrageUngueltig)
    );
    f.vorher_sha256 = None;
    assert_eq!(
        a.weg.schreiben(&a.lage, &s, &f),
        Err(Fehlercode::AnfrageUngueltig)
    );
}

// --- changing ------------------------------------------------------------------------------------------------------------

#[test]
fn a_changed_note_keeps_its_other_lines_and_takes_the_class_of_the_gate() {
    let a = aufbau(vec![schreiben_antwort("vertraulich", None)]);
    a.f.lege("brain/r-eins", "a/alt.md", ALT);
    let r = a
        .weg
        .schreiben(
            &a.lage,
            &sitzung(PS1),
            &aender_anfrage("r-eins", "a/alt.md", "Neu\n", &sha(ALT)),
        )
        .unwrap();
    let bytes = "---\ntitle: Titel\ndatenklasse: \"vertraulich\"\n---\nNeu\n";
    assert_eq!(r, geschrieben("vertraulich", None, "a/alt.md", bytes));
    assert_eq!(a.f.lies("brain/r-eins", "a/alt.md").as_deref(), Some(bytes));
    let g = a.f.geschrieben.lock().unwrap();
    assert_eq!(g[0].1[0].vorher_sha256, Some(sha(ALT)));
    assert_eq!(g[0].2, "aendern a/alt.md");
    let log = a.tor.log.lock().unwrap();
    assert_eq!(
        log[0].2["ziel"],
        json!({"vorhanden": true, "sha256": sha(ALT), "klasse": "vertraulich", "kunde": null})
    );
}

#[test]
fn a_change_checks_the_note_the_right_to_read_the_role_the_place_and_the_state_in_this_order() {
    let mut a = aufbau(Vec::new());
    a.f.lege("brain/r-eins", "a/alt.md", ALT);
    a.f.lege("brain/r-lesen", "a/alt.md", ALT);
    a.f.lege(
        "brain/r-lesen",
        "a/offen.md",
        "---\ndatenklasse: \"intern\"\n---\n",
    );
    let stark = sitzung(PS1);
    // PS2 reads up to `intern` only: the note of the class `vertraulich` does not exist for it, with any role
    let schwach = sitzung(PS2);
    let aendern = |a: &Aufbau, s, raum: &str, pfad: &str, vorher: &str| {
        a.weg
            .schreiben(&a.lage, s, &aender_anfrage(raum, pfad, "x", vorher))
    };
    assert_eq!(
        aendern(&a, &stark, "r-eins", "a/fehlt.md", &sha(ALT)),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        aendern(&a, &stark, "gibt-es-nicht", "a/alt.md", &sha(ALT)),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        aendern(&a, &schwach, "r-eins", "a/alt.md", &sha(ALT)),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        aendern(&a, &schwach, "r-lesen", "a/alt.md", &sha(ALT)),
        Err(Fehlercode::NichtGefunden)
    );
    // a readable note in a room with the role to read only is forbidden, not missing
    assert_eq!(
        aendern(
            &a,
            &schwach,
            "r-lesen",
            "a/offen.md",
            &sha("---\ndatenklasse: \"intern\"\n---\n")
        ),
        Err(Fehlercode::SchreibrechtFehlt)
    );
    a.lage.konfig.geschuetzt = vec!["a/alt.md".to_owned()];
    assert_eq!(
        aendern(&a, &stark, "r-eins", "a/alt.md", &sha(ALT)),
        Err(Fehlercode::ZielGesperrt)
    );
    a.lage.konfig.geschuetzt = Vec::new();
    assert_eq!(
        aendern(&a, &stark, "r-eins", "a/alt.md", &"0".repeat(64)),
        Err(Fehlercode::StandVeraltet)
    );
    assert_eq!(a.tor.aufrufe(), 0);
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn a_person_with_the_role_to_read_gets_403_for_a_write_of_every_kind() {
    let a = aufbau(Vec::new());
    let s = sitzung(PS1);
    a.f.lege("brain/r-lesen", "a/alt.md", ALT);
    let schreibt = [
        neu_anfrage("r-lesen", "a/neu.md", "x"),
        aender_anfrage("r-lesen", "a/alt.md", "x", &sha(ALT)),
        senk_anfrage("r-lesen", "a/alt.md", "oeffentlich", &sha(ALT)),
    ];
    for anfrage in &schreibt {
        assert_eq!(
            a.weg.schreiben(&a.lage, &s, anfrage),
            Err(Fehlercode::SchreibrechtFehlt),
            "{:?}",
            anfrage.art
        );
    }
    assert_eq!(a.tor.aufrufe(), 0);
    assert!(a.s.anfragen_log.lock().unwrap().is_empty());
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn a_note_that_changed_between_the_check_and_the_write_is_not_overwritten() {
    let a = aufbau(vec![schreiben_antwort("vertraulich", None)]);
    a.f.lege("brain/r-eins", "a/alt.md", ALT);
    // the state of the person fits at the check; Forgejo has another one at the write (a race of two writers)
    *a.f.schreibe_fehler.lock().unwrap() = Some(Fehlercode::StandVeraltet);
    assert_eq!(
        a.weg.schreiben(
            &a.lage,
            &sitzung(PS1),
            &aender_anfrage("r-eins", "a/alt.md", "x", &sha(ALT))
        ),
        Err(Fehlercode::StandVeraltet)
    );
    assert_eq!(a.f.lies("brain/r-eins", "a/alt.md").as_deref(), Some(ALT));
}

#[test]
fn an_expired_token_is_refreshed_for_the_write() {
    let a = aufbau(vec![schreiben_antwort("intern", None)]);
    let r = a.weg.schreiben(
        &a.lage,
        &sitzung_alt(PS1),
        &neu_anfrage("r-eins", "a/neu.md", "neu"),
    );
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(*a.f.auffrischen_aufrufe.lock().unwrap(), 1);
}

#[test]
fn the_refusals_of_the_gate_become_the_errors_of_the_contract() {
    for (grund, fehler) in [
        ("anfrage-ungueltig", Fehlercode::AnfrageUngueltig),
        ("ziel-fehlt", Fehlercode::AnfrageUngueltig),
        ("ziel-ungueltig", Fehlercode::AnfrageUngueltig),
        ("klasse-unbekannt", Fehlercode::TorKlasseUnbekannt),
        ("kunde-unbekannt", Fehlercode::TorKlasseUnbekannt),
        ("grund-fehlt", Fehlercode::TorGrundFehlt),
        ("ziel-vorhanden", Fehlercode::ZielVorhanden),
        ("ziel-nicht-vorhanden", Fehlercode::NichtGefunden),
        ("stand-abweichend", Fehlercode::StandVeraltet),
        ("ziel-gesperrt", Fehlercode::ZielGesperrt),
        ("etwas-neues", Fehlercode::TorAbgelehnt),
        ("", Fehlercode::TorAbgelehnt),
    ] {
        assert_eq!(tor_fehler(grund), fehler, "{grund}");
        let a = aufbau(vec![Torantwort::Abgelehnt(grund.to_owned())]);
        assert_eq!(
            a.weg.schreiben(
                &a.lage,
                &sitzung(PS1),
                &neu_anfrage("r-eins", "a/neu.md", "x")
            ),
            Err(fehler),
            "{grund}"
        );
        assert!(a.f.geschrieben.lock().unwrap().is_empty());
    }
}

#[test]
fn a_gate_that_asks_for_an_approval_of_another_tool_is_refused_without_asking_the_decision_point() {
    let a = aufbau(vec![Torantwort::FreigabeNoetig {
        klasse: "intern".to_owned(),
        kunde: None,
        werkzeug: "brain_schreiben".to_owned(),
    }]);
    assert_eq!(
        a.weg.schreiben(
            &a.lage,
            &sitzung(PS1),
            &neu_anfrage("r-eins", "a/neu.md", "x")
        ),
        Err(Fehlercode::TorAbgelehnt)
    );
    assert!(a.s.anfragen_log.lock().unwrap().is_empty());
}

// --- lowering and the decision point -------------------------------------------------------------------------------------

fn senken_aufbau(antworten: Vec<Torantwort>) -> (Aufbau, SchreibAnfrage) {
    let a = aufbau(antworten);
    a.f.lege("brain/r-eins", "a/alt.md", ALT);
    let anfrage = senk_anfrage("r-eins", "a/alt.md", "oeffentlich", &sha(ALT));
    (a, anfrage)
}

#[test]
fn a_lowering_without_a_second_person_is_decided_by_the_person_and_the_gate_is_asked_twice() {
    let (a, anfrage) = senken_aufbau(vec![
        senken_antwort("oeffentlich", None),
        schreiben_antwort("oeffentlich", None),
    ]);
    *a.s.anfragen.lock().unwrap() = Ok(Stellenantwort::OhneFreigabe {
        entscheidend: PS1.to_owned(),
    });
    let r = a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    let bytes = "---\ntitle: Titel\ndatenklasse: \"oeffentlich\"\n---\nText\n";
    assert_eq!(r, geschrieben("oeffentlich", None, "a/alt.md", bytes));
    assert_eq!(a.f.lies("brain/r-eins", "a/alt.md").as_deref(), Some(bytes));
    // the decision point was asked once as the person, for the tool of the lowering
    let anfragen = a.s.anfragen_log.lock().unwrap();
    assert_eq!(anfragen.len(), 1);
    assert_eq!(anfragen[0].0, PS1);
    assert_eq!(anfragen[0].1, "brain_senken");
    assert_eq!(
        anfragen[0].2["ergebnis"],
        json!({"klasse": "oeffentlich", "kunde": null})
    );
    assert_eq!(anfragen[0].2["anfrage"]["art"], "umklassieren");
    assert_eq!(anfragen[0].2["anfrage"]["kunde"], Value::Null);
    assert_eq!(anfragen[0].2["anfrage"]["klasse"], "oeffentlich");
    // the second call of the gate carries the approval and the deciding person
    let log = a.tor.log.lock().unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].1["freigabe"], Value::Null);
    assert_eq!(
        log[1].1["freigabe"],
        json!({"klasse": "oeffentlich", "kunde": null, "werkzeug": "brain_senken", "zweite_person": false})
    );
    assert_eq!(log[1].1["entscheidend"], PS1);
    assert_eq!(log[1].1["herkunft"], "mensch");
    assert_eq!(log[1].1["route"], Value::Null);
}

#[test]
fn a_lowering_that_the_second_call_changes_or_asks_again_is_refused() {
    for zweite in [
        schreiben_antwort("intern", None),
        schreiben_antwort("oeffentlich", Some("k-eins")),
        senken_antwort("oeffentlich", None),
        Torantwort::Abgelehnt("ziel-gesperrt".to_owned()),
    ] {
        let (a, anfrage) = senken_aufbau(vec![senken_antwort("oeffentlich", None), zweite.clone()]);
        let r = a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage);
        let erwartet = if zweite == Torantwort::Abgelehnt("ziel-gesperrt".to_owned()) {
            Fehlercode::ZielGesperrt
        } else {
            Fehlercode::TorAbgelehnt
        };
        assert_eq!(r, Err(erwartet), "{zweite:?}");
        assert_eq!(a.f.lies("brain/r-eins", "a/alt.md").as_deref(), Some(ALT));
    }
}

#[test]
fn the_decision_point_can_refuse_fail_or_name_a_person_of_the_wrong_form() {
    let (a, anfrage) = senken_aufbau(vec![senken_antwort("oeffentlich", None)]);
    *a.s.anfragen.lock().unwrap() = Ok(Stellenantwort::Abgelehnt("zu-viele".to_owned()));
    assert_eq!(
        a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage),
        Err(Fehlercode::TorAbgelehnt)
    );
    let (a, anfrage) = senken_aufbau(vec![senken_antwort("oeffentlich", None)]);
    *a.s.anfragen.lock().unwrap() = Err(Fehlercode::StelleStumm);
    assert_eq!(
        a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage),
        Err(Fehlercode::StelleStumm)
    );
    let (a, anfrage) = senken_aufbau(vec![senken_antwort("oeffentlich", None)]);
    *a.s.anfragen.lock().unwrap() = Ok(Stellenantwort::OhneFreigabe {
        entscheidend: "anna".to_owned(),
    });
    assert_eq!(
        a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage),
        Err(Fehlercode::StelleStumm)
    );
    assert_eq!(a.tor.aufrufe(), 1);
    assert_eq!(a.f.lies("brain/r-eins", "a/alt.md").as_deref(), Some(ALT));
}

fn offen_aufbau() -> (Aufbau, SchreibAnfrage) {
    let (a, anfrage) = senken_aufbau(vec![
        senken_antwort("oeffentlich", None),
        schreiben_antwort("oeffentlich", None),
    ]);
    *a.s.anfragen.lock().unwrap() = Ok(Stellenantwort::Offen {
        kennung: "fr-1".to_owned(),
    });
    (a, anfrage)
}

#[test]
fn a_lowering_with_a_second_person_waits_and_nothing_is_written() {
    let (a, anfrage) = offen_aufbau();
    let r = a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    assert_eq!(
        r,
        Schreibergebnis::Offen {
            kennung: "fr-1".to_owned()
        }
    );
    assert_eq!(a.f.lies("brain/r-eins", "a/alt.md").as_deref(), Some(ALT));
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
    assert_eq!(a.tor.aufrufe(), 1);
}

#[test]
fn only_the_asking_person_sees_the_state_of_a_waiting_request() {
    let (a, anfrage) = offen_aufbau();
    a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    *a.s.stand.lock().unwrap() = Ok(Freigabestand::Erteilt);
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-1"),
        Ok(Freigabestand::Erteilt)
    );
    assert_eq!(*a.s.stand_aufrufe.lock().unwrap(), 1);
    // another person and an unknown key: not found, and the decision point is not asked
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS2), "fr-1"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-9"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(*a.s.stand_aufrufe.lock().unwrap(), 1);
    // an error of the decision point is passed on
    *a.s.stand.lock().unwrap() = Err(Fehlercode::StelleStumm);
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-1"),
        Err(Fehlercode::StelleStumm)
    );
}

#[test]
fn an_approved_request_is_redeemed_once_by_the_person_who_asked() {
    let (a, anfrage) = offen_aufbau();
    a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    *a.s.einloesen.lock().unwrap() = Ok((
        json!({"werkzeug": "brain_senken", "zweite_person": true}),
        PS2.to_owned(),
    ));
    // another person cannot redeem it, and the decision point is not asked for it
    assert_eq!(
        a.weg.freigabe_einloesen(&a.lage, &sitzung(PS2), "fr-1"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(*a.s.einloesen_aufrufe.lock().unwrap(), 0);
    let r = a
        .weg
        .freigabe_einloesen(&a.lage, &sitzung(PS1), "fr-1")
        .unwrap();
    let bytes = "---\ntitle: Titel\ndatenklasse: \"oeffentlich\"\n---\nText\n";
    assert_eq!(r, geschrieben("oeffentlich", None, "a/alt.md", bytes));
    let log = a.tor.log.lock().unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(
        log[1].1["freigabe"],
        json!({"klasse": "oeffentlich", "kunde": null, "werkzeug": "brain_senken", "zweite_person": true})
    );
    assert_eq!(log[1].1["entscheidend"], PS2);
    drop(log);
    // the approval is spent
    assert_eq!(
        a.weg.freigabe_einloesen(&a.lage, &sitzung(PS1), "fr-1"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-1"),
        Err(Fehlercode::NichtGefunden)
    );
}

#[test]
fn a_missing_second_person_in_the_answer_counts_as_a_second_person() {
    let (a, anfrage) = offen_aufbau();
    a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    *a.s.einloesen.lock().unwrap() = Ok((json!({}), PS2.to_owned()));
    a.weg
        .freigabe_einloesen(&a.lage, &sitzung(PS1), "fr-1")
        .unwrap();
    let log = a.tor.log.lock().unwrap();
    assert_eq!(log[1].1["freigabe"]["zweite_person"], true);
    assert_eq!(log[1].1["freigabe"]["werkzeug"], "brain_senken");
}

#[test]
fn a_request_the_decision_point_does_not_release_stays_and_a_bad_answer_is_an_error() {
    let (a, anfrage) = offen_aufbau();
    a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    *a.s.einloesen.lock().unwrap() = Err(Fehlercode::NichtGefunden);
    assert_eq!(
        a.weg.freigabe_einloesen(&a.lage, &sitzung(PS1), "fr-1"),
        Err(Fehlercode::NichtGefunden)
    );
    *a.s.einloesen.lock().unwrap() = Ok((json!({}), "anna".to_owned()));
    assert_eq!(
        a.weg.freigabe_einloesen(&a.lage, &sitzung(PS1), "fr-1"),
        Err(Fehlercode::StelleStumm)
    );
    // the request is still there for a later try
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-1"),
        Ok(Freigabestand::Offen)
    );
    assert_eq!(a.tor.aufrufe(), 1);
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn a_note_that_changed_while_the_request_waited_is_not_overwritten() {
    let (a, anfrage) = offen_aufbau();
    a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    a.f.lege(
        "brain/r-eins",
        "a/alt.md",
        "---\ndatenklasse: \"vertraulich\"\n---\nAnderer Text\n",
    );
    *a.s.einloesen.lock().unwrap() = Ok((json!({"zweite_person": true}), PS2.to_owned()));
    assert_eq!(
        a.weg.freigabe_einloesen(&a.lage, &sitzung(PS1), "fr-1"),
        Err(Fehlercode::StandVeraltet)
    );
    assert_eq!(
        a.f.lies("brain/r-eins", "a/alt.md").as_deref(),
        Some("---\ndatenklasse: \"vertraulich\"\n---\nAnderer Text\n")
    );
}

#[test]
fn a_waiting_request_is_dropped_after_24_hours() {
    let (a, anfrage) = offen_aufbau();
    a.weg.schreiben(&a.lage, &sitzung(PS1), &anfrage).unwrap();
    a.takt.vor(Duration::from_secs(24 * 3600 - 1));
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-1"),
        Ok(Freigabestand::Offen)
    );
    a.takt.vor(Duration::from_secs(1));
    assert_eq!(
        a.weg.freigabe_stand(&sitzung(PS1), "fr-1"),
        Err(Fehlercode::NichtGefunden)
    );
}

#[test]
fn the_number_of_waiting_requests_is_limited_and_the_oldest_goes_first() {
    let (a, anfrage) = senken_aufbau(Vec::new());
    let s = sitzung(PS1);
    // 4096 held requests; the clock moves so that the order is clear
    for i in 0..4096 {
        *a.s.anfragen.lock().unwrap() = Ok(Stellenantwort::Offen {
            kennung: format!("fr-{i}"),
        });
        a.tor
            .antworten
            .lock()
            .unwrap()
            .push_back(senken_antwort("oeffentlich", None));
        a.takt.vor(Duration::from_millis(1));
        assert!(matches!(
            a.weg.schreiben(&a.lage, &s, &anfrage),
            Ok(Schreibergebnis::Offen { .. })
        ));
    }
    assert_eq!(a.weg.freigabe_stand(&s, "fr-0"), Ok(Freigabestand::Offen));
    *a.s.anfragen.lock().unwrap() = Ok(Stellenantwort::Offen {
        kennung: "fr-neu".to_owned(),
    });
    a.tor
        .antworten
        .lock()
        .unwrap()
        .push_back(senken_antwort("oeffentlich", None));
    a.takt.vor(Duration::from_millis(1));
    a.weg.schreiben(&a.lage, &s, &anfrage).unwrap();
    assert_eq!(
        a.weg.freigabe_stand(&s, "fr-0"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(a.weg.freigabe_stand(&s, "fr-1"), Ok(Freigabestand::Offen));
    assert_eq!(a.weg.freigabe_stand(&s, "fr-neu"), Ok(Freigabestand::Offen));
}

// --- uploading -----------------------------------------------------------------------------------------------------------

#[test]
fn an_upload_writes_the_file_and_its_note_in_one_commit_and_calls_no_model() {
    let a = aufbau_mit(
        vec![schreiben_antwort("intern", None)],
        Box::new(Ort(Some("intern"))),
    );
    let r = a
        .weg
        .hochladen(
            &a.lage,
            &sitzung(PS1),
            &hoch_anfrage("r-eins", "a/bild.png"),
            PNG,
        )
        .unwrap();
    assert_eq!(
        r,
        Hochgeladen {
            raum: "r-eins".to_owned(),
            pfad: "a/bild.png".to_owned(),
            begleitnotiz: "a/bild.png.md".to_owned(),
            klasse: "intern".to_owned(),
            kunde: None,
        }
    );
    let g = a.f.geschrieben.lock().unwrap();
    assert_eq!(g.len(), 1, "one commit");
    assert_eq!(g[0].0, "brain/r-eins");
    assert_eq!(g[0].1.len(), 2);
    assert_eq!(g[0].1[0].pfad, "a/bild.png");
    assert_eq!(g[0].1[0].inhalt, PNG);
    assert_eq!(g[0].1[1].pfad, "a/bild.png.md");
    assert_eq!(g[0].1[1].inhalt, b"---\ndatenklasse: \"intern\"\n---\n");
    assert!(g[0].1.iter().all(|d| d.vorher_sha256.is_none()));
    assert_eq!(g[0].2, "hochladen a/bild.png");
    drop(g);
    // the gate was asked once, with nothing detected and the class of the place; the decision point was not asked
    let log = a.tor.log.lock().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(
        log[0].0,
        json!({"art": "anlegen", "ziel": "a/bild.png.md", "inhalt": ""})
    );
    assert_eq!(log[0].1["herkunft"], "mensch");
    assert_eq!(log[0].1["sitzung"], Value::Null);
    assert_eq!(log[0].1["route"], Value::Null);
    assert_eq!(log[0].2["erkannt"], json!({"klasse": null, "kunden": []}));
    assert_eq!(log[0].2["ort"], "intern");
    assert_eq!(log[0].2["ziel"], json!({"vorhanden": false}));
    assert!(a.s.anfragen_log.lock().unwrap().is_empty());
}

#[test]
fn a_chosen_class_a_customer_and_a_reason_of_an_upload_go_to_the_gate() {
    let a = aufbau(vec![schreiben_antwort("kundendaten", Some("k-eins"))]);
    let anfrage = Hochladen {
        klasse: "kundendaten".to_owned(),
        kunde: Some("k-eins".to_owned()),
        grund: Some("Scan des Vertrags".to_owned()),
        ..hoch_anfrage("r-eins", "a/vertrag.pdf")
    };
    let r = a
        .weg
        .hochladen(&a.lage, &sitzung(PS1), &anfrage, b"%PDF-1.7 rest")
        .unwrap();
    assert_eq!(r.klasse, "kundendaten");
    assert_eq!(r.kunde.as_deref(), Some("k-eins"));
    assert_eq!(
        a.f.lies("brain/r-eins", "a/vertrag.pdf.md").as_deref(),
        Some("---\ndatenklasse: \"kundendaten\"\nkunde: \"k-eins\"\n---\n")
    );
    let log = a.tor.log.lock().unwrap();
    assert_eq!(
        log[0].0,
        json!({
            "art": "anlegen", "ziel": "a/vertrag.pdf.md", "inhalt": "", "klasse": "kundendaten",
            "kunde": "k-eins", "grund": "Scan des Vertrags"
        })
    );
}

#[test]
fn an_upload_is_refused_for_the_room_the_role_the_type_the_size_and_the_place() {
    let mut a = aufbau(Vec::new());
    let s = sitzung(PS1);
    let hoch = |a: &Aufbau, raum: &str, pfad: &str, koerper: &[u8]| {
        a.weg
            .hochladen(&a.lage, &s, &hoch_anfrage(raum, pfad), koerper)
    };
    assert_eq!(
        hoch(&a, "gibt-es-nicht", "a/b.png", PNG),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        hoch(&a, "r-lesen", "a/b.png", PNG),
        Err(Fehlercode::SchreibrechtFehlt)
    );
    assert_eq!(
        hoch(&a, "r-eins", "a/b.svg", b"<svg"),
        Err(Fehlercode::Dateiart)
    );
    assert_eq!(
        hoch(&a, "r-eins", "a/b.png", b"%PDF-1.7"),
        Err(Fehlercode::Dateiart)
    );
    assert_eq!(hoch(&a, "r-eins", "a/b", PNG), Err(Fehlercode::Dateiart));
    assert_eq!(
        hoch(&a, "r-eins", "a/../b.png", PNG),
        Err(Fehlercode::Dateiart)
    );
    assert_eq!(
        hoch(&a, "r-eins", ".git/b.png", PNG),
        Err(Fehlercode::Dateiart)
    );
    let gross = vec![0u8; grenzen::KOERPER_HOCHLADEN + 1];
    assert_eq!(
        hoch(&a, "gibt-es-nicht", "a/b.png", &gross),
        Err(Fehlercode::KoerperZuGross)
    );
    a.lage.konfig.geschuetzt = vec!["quellen".to_owned()];
    assert_eq!(
        hoch(&a, "r-eins", "quellen/b.png", PNG),
        Err(Fehlercode::ZielGesperrt)
    );
    a.lage.konfig.geschuetzt = vec!["*.png.md".to_owned()];
    assert_eq!(
        hoch(&a, "r-eins", "a/b.png", PNG),
        Err(Fehlercode::ZielGesperrt)
    );
    a.lage.konfig.geschuetzt = Vec::new();
    // a reason of the wrong form
    let mut anfrage = hoch_anfrage("r-eins", "a/b.png");
    anfrage.grund = Some("kurz".to_owned());
    assert_eq!(
        a.weg.hochladen(&a.lage, &s, &anfrage, PNG),
        Err(Fehlercode::AnfrageUngueltig)
    );
    assert_eq!(a.tor.aufrufe(), 0);
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn an_upload_does_not_overwrite_a_note_or_a_file() {
    let a = aufbau(vec![
        schreiben_antwort("intern", None),
        schreiben_antwort("intern", None),
    ]);
    let s = sitzung(PS1);
    a.f.lege(
        "brain/r-eins",
        "a/b.png.md",
        "---\ndatenklasse: \"intern\"\n---\n",
    );
    assert_eq!(
        a.weg
            .hochladen(&a.lage, &s, &hoch_anfrage("r-eins", "a/b.png"), PNG),
        Err(Fehlercode::ZielVorhanden)
    );
    // the file exists but its note does not: Forgejo refuses it, and nothing is written
    a.f.lege("brain/r-eins", "a/c.png", "alt");
    assert_eq!(
        a.weg
            .hochladen(&a.lage, &s, &hoch_anfrage("r-eins", "a/c.png"), PNG),
        Err(Fehlercode::ZielVorhanden)
    );
    assert_eq!(a.f.lies("brain/r-eins", "a/c.png").as_deref(), Some("alt"));
    assert_eq!(a.f.lies("brain/r-eins", "a/c.png.md"), None);
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

#[test]
fn an_upload_has_no_way_to_an_approval_and_passes_the_refusals_of_the_gate_on() {
    let a = aufbau(vec![senken_antwort("oeffentlich", None)]);
    assert_eq!(
        a.weg.hochladen(
            &a.lage,
            &sitzung(PS1),
            &hoch_anfrage("r-eins", "a/b.png"),
            PNG
        ),
        Err(Fehlercode::TorAbgelehnt)
    );
    assert!(a.s.anfragen_log.lock().unwrap().is_empty());
    let a = aufbau(vec![Torantwort::Abgelehnt("klasse-unbekannt".to_owned())]);
    assert_eq!(
        a.weg.hochladen(
            &a.lage,
            &sitzung(PS1),
            &hoch_anfrage("r-eins", "a/b.png"),
            PNG
        ),
        Err(Fehlercode::TorKlasseUnbekannt)
    );
    assert!(a.f.geschrieben.lock().unwrap().is_empty());
}

// --- the helpers ---------------------------------------------------------------------------------------------------------

#[test]
fn a_pattern_names_a_path_a_folder_or_uses_stars() {
    assert!(trifft("quellen", "quellen"));
    assert!(trifft("quellen", "quellen/a/b.md"));
    assert!(trifft("quellen/", "quellen/a.md"));
    assert!(trifft("/quellen", "quellen/a.md"));
    assert!(trifft("QUELLEN", "Quellen/A.md"));
    assert!(!trifft("quellen", "quellenx/a.md"));
    assert!(!trifft("quellen", "a/quellen/b.md"));
    assert!(trifft("*/sitzungen/*", "a/sitzungen/b.md"));
    assert!(trifft("*.png.md", "a/b.png.md"));
    assert!(!trifft("*.png.md", "a/b.md"));
    assert!(trifft("a/*", "a/b/c.md"));
    assert!(!trifft("", "a.md"));
    assert!(!trifft("/", "a.md"));
}

#[test]
fn the_room_and_the_path_together_can_be_protected() {
    let mut l = lage();
    l.konfig.geschuetzt = vec!["r-eins/quellen".to_owned(), "r-zwei".to_owned()];
    assert!(ist_geschuetzt(&l, "r-eins", "quellen/a.md"));
    assert!(!ist_geschuetzt(&l, "r-eins", "a/quellen/a.md"));
    assert!(!ist_geschuetzt(&l, "r-drei", "quellen/a.md"));
    assert!(ist_geschuetzt(&l, "r-zwei", "egal/a.md"));
    l.konfig.geschuetzt = Vec::new();
    assert!(!ist_geschuetzt(&l, "r-eins", "quellen/a.md"));
}

#[test]
fn the_star_matches_any_run_and_nothing_else() {
    assert!(glob(b"a*c", b"abc"));
    assert!(glob(b"a*c", b"ac"));
    assert!(glob(b"a*c", b"abxxc"));
    assert!(!glob(b"a*c", b"abd"));
    assert!(!glob(b"a*c", b"acd"));
    assert!(glob(b"*", b""));
    assert!(glob(b"*", b"anything"));
    assert!(glob(b"a*b*c", b"a1b2b3c"));
    assert!(glob(b"**", b"x"));
    assert!(!glob(b"abc", b"ab"));
    assert!(!glob(b"ab", b"abc"));
    assert!(glob(b"", b""));
    assert!(!glob(b"", b"a"));
}

#[test]
fn the_form_of_a_reason() {
    assert!(grund_pruefen("achtmal x").is_ok());
    assert!(grund_pruefen("1234567").is_err());
    assert!(grund_pruefen("12345678").is_ok());
    assert!(grund_pruefen(&"x".repeat(500)).is_ok());
    assert!(grund_pruefen(&"x".repeat(501)).is_err());
    assert!(grund_pruefen("12345678 ").is_err());
    assert!(grund_pruefen(" 12345678").is_err());
    assert!(grund_pruefen("12345\t678").is_err());
    assert!(grund_pruefen("12345\u{7f}678").is_err());
    // characters are counted, not bytes
    assert!(grund_pruefen("äöüäöüäö").is_ok());
}

#[test]
fn a_hash_has_64_lower_hex_digits() {
    assert!(hex64(&"a".repeat(64)));
    assert!(hex64(&"0123456789abcdef".repeat(4)));
    assert!(!hex64(&"a".repeat(63)));
    assert!(!hex64(&"a".repeat(65)));
    assert!(!hex64(&"A".repeat(64)));
    assert!(!hex64(&"g".repeat(64)));
    assert!(!hex64(""));
}

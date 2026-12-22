//! The tests of the service mode (addendum "Anfrage des Dienstes" to contract 4): the rules as pure functions, then a session
//! with a vault of invented notes, then connections through a socket pair with the seams of the measurement.

use super::*;

use std::fs;
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::serve::{Line, Server};
use crate::sitzung::einst;
use crate::sitzung::kern::Sitzung;
use crate::sitzung::lauf::{Peerpruefung, verbindung_mit};
use crate::sitzung::tor::Tor;

/// The word every note of the tests carries, so that every note is a hit.
const WORT: &str = "Pegelquell";

/// Four classes, two routes; both customers allow the route `lokal`, so the gate alone would let the notes of both through.
const EINST: &str = r#"{"fassung":1,"klassen":["oeffentlich","intern","vertraulich","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud","art":"cloud","klasse":"intern"},{"schluessel":"lokal","art":"lokal","klasse":"kundendaten"}],"kunden":[{"schluessel":"k-a","erlaubt":["lokal"],"verboten":[]},{"schluessel":"k-b","erlaubt":["lokal"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

fn ordner(name: &str) -> PathBuf {
    let ordner = PathBuf::from(format!("/tmp/rkb-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&ordner);
    fs::create_dir_all(ordner.join("vault/.brain")).expect("vault");
    fs::create_dir_all(ordner.join("protokoll")).expect("log folder");
    fs::write(
        ordner.join("vault/.brain/spaces.lock"),
        r#"{"spaces":[{"mount":"kunden/a","space":"p-a"}]}"#,
    )
    .expect("spaces");
    ordner
}

/// A note with the front matter lines `felder` (already in YAML) and the word of the tests.
fn notiz(ordner: &Path, rel: &str, felder: &[&str]) {
    let pfad = ordner.join("vault").join(rel);
    fs::create_dir_all(pfad.parent().expect("parent")).expect("folder");
    let titel = Path::new(rel)
        .file_stem()
        .expect("stem")
        .to_string_lossy()
        .into_owned();
    let text = format!(
        "---\ntitle: \"{titel}\"\ntype: \"note\"\n{}\n---\n\n{titel}. Der {WORT} gilt hier. {WORT}.\n",
        felder.join("\n")
    );
    fs::write(pfad, text).expect("note");
}

/// A session on `route` below `ordner`, in the service mode when `dienst` is set.
fn sitzung(ordner: &Path, route: &str, dienst: Option<Dienst>) -> Sitzung {
    let datei = ordner.join("einst.json");
    fs::write(&datei, EINST).expect("settings");
    let einst = einst::lesen_datei(&datei).expect("settings are read");
    Sitzung {
        server: Mutex::new(Server::start(ordner.join("vault"), None)),
        tor: Tor::new(einst.vorgabe, route.to_owned()),
        route: route.to_owned(),
        kennung: "s-1".to_owned(),
        protokoll: ordner.join("protokoll"),
        zaehlung: None,
        peer: Peerpruefung::ohne_pruefung(),
        kunde: dienst.as_ref().and_then(|d| d.kunde.clone()),
        dienst,
    }
}

fn dienst(kunde: Option<&str>) -> Dienst {
    Dienst {
        kunde: kunde.map(str::to_owned),
        vorgabestufe: "kundendaten".to_owned(),
    }
}

fn suche(id: u32) -> String {
    format!("{{\"op\":\"search\",\"query\":\"{WORT}\",\"k\":50,\"id\":{id}}}")
}

/// The answer of the session to one search, as the peer `braind` (`braind`) or as any other peer.
fn antwort(sitzung: &Sitzung, braind: bool) -> Value {
    let zeile = Line {
        bytes: suche(1).into_bytes(),
        too_long: false,
    };
    let bytes = sitzung.antworten_fuer(&zeile, braind);
    serde_json::from_slice(&bytes).expect("one JSON line")
}

fn rels(antwort: &Value) -> Vec<String> {
    let mut rels: Vec<String> = antwort["hits"]
        .as_array()
        .expect("hits")
        .iter()
        .map(|hit| hit["rel"].as_str().expect("rel").to_owned())
        .collect();
    rels.sort();
    rels
}

fn treffer<'a>(antwort: &'a Value, rel: &str) -> &'a Value {
    antwort["hits"]
        .as_array()
        .expect("hits")
        .iter()
        .find(|hit| hit["rel"] == rel)
        .expect("the hit is there")
}

/// The log lines of the log folder.
fn zeilen(ordner: &Path) -> usize {
    fs::read_dir(ordner.join("protokoll"))
        .expect("log folder")
        .map(|eintrag| {
            fs::read_to_string(eintrag.expect("entry").path())
                .expect("log")
                .lines()
                .count()
        })
        .sum()
}

#[test]
fn the_corpus_of_a_customer_holds_its_notes_and_those_without_a_customer() {
    let text = |t: &str| Raw::Text(t.to_owned());
    for kunde in [Raw::Missing, Raw::Null] {
        assert!(im_korpus(None, &kunde));
        assert!(im_korpus(Some("k-a"), &kunde));
    }
    assert!(im_korpus(Some("k-a"), &text("k-a")));
    for fremd in [text("k-b"), text(""), text("K-A"), text("k-a "), Raw::Other] {
        assert!(!im_korpus(Some("k-a"), &fremd), "{fremd:?}");
        assert!(!im_korpus(None, &fremd), "{fremd:?} without a customer");
    }
    assert!(!im_korpus(None, &text("k-a")));
}

#[test]
fn the_peer_is_braind_only_as_the_parent_with_the_own_euid() {
    assert!(ist_braind(Some((4711, 501)), Some(4711), 501));
    // The pid of the peer is not the parent pid: a child of braind, or anybody else.
    assert!(!ist_braind(Some((4712, 501)), Some(4711), 501));
    // Another (e)uid.
    assert!(!ist_braind(Some((4711, 502)), Some(4711), 501));
    // The parent ended: the process belongs to pid 1 now, also when the peer is pid 1.
    assert!(!ist_braind(Some((1, 501)), Some(1), 501));
    // The measurement failed, or there is no parent pid.
    assert!(!ist_braind(None, Some(4711), 501));
    assert!(!ist_braind(Some((4711, 501)), None, 501));
}

/// Counter-test of the corpus: with `--kunde k-a` the note of `k-b` is missing, although the route `lokal` allows both
/// customers; it does not count in `gesperrt` and gets no line. The same note is there without the service mode.
#[test]
fn a_note_of_another_customer_is_missing_although_the_route_allows_both() {
    let ordner = ordner("kunde-fremd");
    notiz(
        &ordner,
        "allgemein/aushang.md",
        &["datenklasse: \"oeffentlich\""],
    );
    notiz(
        &ordner,
        "kunden/a/termin.md",
        &["datenklasse: \"kundendaten\"", "kunde: \"k-a\""],
    );
    notiz(
        &ordner,
        "kunden/b/qkx61-abnahme.md",
        &["datenklasse: \"kundendaten\"", "kunde: \"k-b\""],
    );
    notiz(
        &ordner,
        "kunden/qkx62-leer.md",
        &["datenklasse: \"intern\"", "kunde: \"\""],
    );
    notiz(
        &ordner,
        "kunden/qkx63-zahl.md",
        &["datenklasse: \"intern\"", "kunde: 7"],
    );
    // The gate lets the note of k-b through on `lokal`: a session for k-b without the service mode finds it, so the corpus
    // alone takes it out below (before stage 3a: a session without any customer found it).
    let mut fuer_b = sitzung(&ordner, "lokal", None);
    fuer_b.kunde = Some("k-b".to_owned());
    let ohne = antwort(&fuer_b, false);
    assert!(rels(&ohne).contains(&"kunden/b/qkx61-abnahme.md".to_owned()));
    let vorher = zeilen(&ordner);
    for braind in [true, false] {
        let mit = antwort(
            &sitzung(&ordner, "lokal", Some(dienst(Some("k-a")))),
            braind,
        );
        assert_eq!(
            rels(&mit),
            ["allgemein/aushang.md", "kunden/a/termin.md"],
            "braind {braind}"
        );
        assert_eq!(mit["gesperrt"], 0, "nothing of it counts as blocked");
        let text = serde_json::to_string(&mit).expect("text");
        assert!(!text.contains("qkx6"), "no trace of a foreign note: {text}");
    }
    assert_eq!(
        zeilen(&ordner),
        vorher,
        "no log line for a note outside the corpus"
    );
    // Without `--kunde` no note with a customer is in the corpus.
    let ohne_kunde = antwort(&sitzung(&ordner, "lokal", Some(dienst(None))), true);
    assert_eq!(rels(&ohne_kunde), ["allgemein/aushang.md"]);
    let _ = fs::remove_dir_all(&ordner);
}

/// A note of `k-a` whose front matter starts behind byte order marks or cannot be read, in the stage of `k-b`, without a
/// customer and in a plain session of `k-b`: no title, no path, no excerpt, no successor, no count and no log line. The
/// `vorgabestufe` is `intern`, so a note that lost its front matter would pass the gate.
#[test]
fn a_note_with_a_front_matter_that_is_hard_to_read_is_in_no_foreign_corpus() {
    let ordner = ordner("kopf");
    let felder = "title: \"qkx66\"\ndatenklasse: \"intern\"\nkunde: \"k-a\"";
    let koerper = format!("qkx66. Der {WORT} gilt hier. {WORT}.");
    let formen = [
        (
            "qkx66-bom",
            format!("\u{feff}---\n{felder}\n---\n\n{koerper}\n"),
        ),
        (
            "qkx66-bom-mehrfach",
            format!("\u{feff}\u{feff}\n\n---\n{felder}\n---\n\n{koerper}\n"),
        ),
        (
            "qkx66-bom-nach-leerzeile",
            format!("\n\u{feff}---\n{felder}\n---\n\n{koerper}\n"),
        ),
        ("qkx66-offen", format!("---\n{felder}\n{koerper}\n")),
        (
            "qkx66-ohne-feldzeile",
            format!("---\n{koerper}\n{felder}\n---\n\n{koerper}\n"),
        ),
    ];
    for (name, text) in &formen {
        let pfad = ordner.join(format!("vault/kunden/a/{name}.md"));
        fs::create_dir_all(pfad.parent().expect("parent")).expect("folder");
        fs::write(pfad, text).expect("note");
    }
    let nachfolger: Vec<String> = formen
        .iter()
        .map(|(name, _)| format!("\"[[{name}]]\""))
        .collect();
    notiz(
        &ordner,
        "allgemein/aushang.md",
        &[
            "datenklasse: \"intern\"",
            "status: \"superseded\"",
            &format!("superseded-by: [{}]", nachfolger.join(", ")),
        ],
    );
    let mit_stufe_intern = |kunde: Option<&str>, als_dienst: bool| {
        let mut s = sitzung(&ordner, "lokal", None);
        let datei = ordner.join("einst-intern.json");
        let text = EINST.replace(
            "\"vorgabestufe\":\"kundendaten\"",
            "\"vorgabestufe\":\"intern\"",
        );
        fs::write(&datei, text).expect("settings");
        let einst = einst::lesen_datei(&datei).expect("settings are read");
        s.tor = Tor::new(einst.vorgabe, "lokal".to_owned());
        s.kunde = kunde.map(str::to_owned);
        s.dienst = als_dienst.then(|| Dienst {
            kunde: kunde.map(str::to_owned),
            vorgabestufe: "intern".to_owned(),
        });
        s
    };
    for (kunde, als_dienst) in [
        (Some("k-b"), true),
        (None, true),
        (Some("k-b"), false),
        (None, false),
    ] {
        let a = antwort(&mit_stufe_intern(kunde, als_dienst), als_dienst);
        let wo = format!("customer {kunde:?}, service {als_dienst}: {a}");
        assert!(!a.to_string().contains("qkx66"), "{wo}");
        assert_eq!(rels(&a), ["allgemein/aushang.md"], "{wo}");
        assert_eq!(a["gesperrt"], 0, "{wo}");
    }
    assert_eq!(zeilen(&ordner), 0, "no log line");
    // The own customer finds the note behind the byte order marks, with its class and its customer.
    let eigen = antwort(&mit_stufe_intern(Some("k-a"), true), true);
    let bom = treffer(&eigen, "kunden/a/qkx66-bom.md");
    assert_eq!(
        (&bom["klasse"], &bom["kunde"]),
        (&json!("intern"), &json!("k-a"))
    );
    assert!(
        !rels(&eigen)
            .iter()
            .any(|r| r.contains("offen") || r.contains("feldzeile"))
    );
    let _ = fs::remove_dir_all(&ordner);
}

/// The fields for the peer `braind`: `klasse` (without a value the `vorgabestufe`), `kunde` and `space`, also `kern`.
#[test]
fn every_hit_for_braind_carries_klasse_kunde_and_space_also_kern() {
    let ordner = ordner("felder");
    notiz(
        &ordner,
        "allgemein/aushang.md",
        &["datenklasse: \"oeffentlich\""],
    );
    notiz(&ordner, "kunden/a/ohne-klasse.md", &["kunde: \"k-a\""]);
    let mit = antwort(&sitzung(&ordner, "lokal", Some(dienst(Some("k-a")))), true);
    let kern = treffer(&mit, "allgemein/aushang.md");
    assert_eq!(kern["space"], "kern", "space stands also for kern: {kern}");
    assert_eq!(kern["klasse"], "oeffentlich");
    assert_eq!(kern["kunde"], Value::Null);
    let kunde = treffer(&mit, "kunden/a/ohne-klasse.md");
    assert_eq!(kunde["space"], "p-a");
    assert_eq!(kunde["klasse"], "kundendaten", "no class: the vorgabestufe");
    assert_eq!(kunde["kunde"], "k-a");
    // Any other peer: no `klasse`, no `kunde`, and `space` only as contract 4 has it (never `kern`).
    let fremd = antwort(&sitzung(&ordner, "lokal", Some(dienst(Some("k-a")))), false);
    for hit in fremd["hits"].as_array().expect("hits") {
        assert!(
            hit.get("klasse").is_none() && hit.get("kunde").is_none(),
            "{hit}"
        );
        assert_ne!(hit.get("space"), Some(&json!("kern")), "{hit}");
    }
    let _ = fs::remove_dir_all(&ordner);
}

/// `abgeloest_durch` for `braind`: objects with exactly `rel`, `klasse`, `kunde` and `space`; a blocked successor and one
/// of another customer are missing. Any other peer gets the texts of contract 4.
#[test]
fn the_successors_for_braind_are_objects_and_only_allowed_ones_of_the_corpus() {
    let ordner = ordner("nachfolger");
    notiz(
        &ordner,
        "kunden/a/angebot-alt.md",
        &[
            "datenklasse: \"kundendaten\"",
            "kunde: \"k-a\"",
            "status: \"superseded\"",
            "superseded-by: [\"[[qkx64-angebot-b]]\", \"[[angebot-neu]]\"]",
        ],
    );
    notiz(
        &ordner,
        "kunden/a/angebot-neu.md",
        &["datenklasse: \"kundendaten\"", "kunde: \"k-a\""],
    );
    notiz(
        &ordner,
        "kunden/b/qkx64-angebot-b.md",
        &["datenklasse: \"kundendaten\"", "kunde: \"k-b\""],
    );
    let mit = antwort(&sitzung(&ordner, "lokal", Some(dienst(Some("k-a")))), true);
    let alt = treffer(&mit, "kunden/a/angebot-alt.md");
    assert_eq!(
        alt["abgeloest_durch"],
        json!([{
            "klasse": "kundendaten",
            "kunde": "k-a",
            "rel": "kunden/a/angebot-neu.md",
            "space": "p-a"
        }])
    );
    assert_eq!(alt["status"], "superseded");
    let fremd = antwort(&sitzung(&ordner, "lokal", Some(dienst(Some("k-a")))), false);
    assert_eq!(
        treffer(&fremd, "kunden/a/angebot-alt.md")["abgeloest_durch"],
        json!(["kunden/a/angebot-neu.md"])
    );
    let _ = fs::remove_dir_all(&ordner);
}

/// The gate of contract 4 stays in the service mode: a note above the stage is blocked, counted and logged.
#[test]
fn the_gate_still_blocks_a_note_above_the_stage_with_a_line() {
    let ordner = ordner("tor");
    notiz(
        &ordner,
        "allgemein/aushang.md",
        &["datenklasse: \"oeffentlich\""],
    );
    notiz(
        &ordner,
        "betrieb/qkx65-budget.md",
        &["datenklasse: \"vertraulich\""],
    );
    let mit = antwort(&sitzung(&ordner, "cloud", Some(dienst(None))), true);
    assert_eq!(rels(&mit), ["allgemein/aushang.md"]);
    assert_eq!(mit["gesperrt"], 1);
    assert_eq!(zeilen(&ordner), 1, "one line ausgabe.gesperrt");
    let _ = fs::remove_dir_all(&ordner);
}

/// One connection of a client through a socket pair: it sends `anfragen` and its end, and reads all answers.
fn verbinden(sitzung: &Sitzung, anfragen: &str, messung: &Peermessung) -> Vec<u8> {
    let (server, mut client) = UnixStream::pair().expect("pair");
    client.write_all(anfragen.as_bytes()).expect("request");
    client
        .shutdown(Shutdown::Write)
        .expect("end of the request");
    verbindung_mit(server, sitzung, Duration::from_secs(5), messung);
    let mut antwort = Vec::new();
    client.read_to_end(&mut antwort).expect("answer");
    antwort
}

/// A measurement that finds the parent with the own euid.
#[allow(clippy::unnecessary_wraps)] // the type of the measurement is fixed by the check
fn messen_braind(_: &UnixStream) -> std::io::Result<(i32, u32)> {
    Ok((4711, rustix::process::geteuid().as_raw()))
}

/// The calls of [`messen_gezaehlt`]; only one test uses it, so no other test changes the count.
static MESSUNGEN: AtomicUsize = AtomicUsize::new(0);

/// [`messen_braind`] that counts its calls.
fn messen_gezaehlt(strom: &UnixStream) -> std::io::Result<(i32, u32)> {
    MESSUNGEN.fetch_add(1, Ordering::SeqCst);
    messen_braind(strom)
}

#[allow(clippy::unnecessary_wraps)] // the type of the measurement is fixed by the check
fn messen_kind(_: &UnixStream) -> std::io::Result<(i32, u32)> {
    Ok((4712, rustix::process::geteuid().as_raw()))
}

fn messen_scheitert(_: &UnixStream) -> std::io::Result<(i32, u32)> {
    Err(std::io::Error::from(std::io::ErrorKind::InvalidInput))
}

#[allow(clippy::unnecessary_wraps)] // the type of the parent pid is fixed by the check
fn eltern_4711() -> Option<i32> {
    Some(4711)
}

fn messung(messen: fn(&UnixStream) -> std::io::Result<(i32, u32)>) -> Peermessung {
    Peermessung {
        messen,
        eltern: eltern_4711,
        euid: rustix::process::geteuid().as_raw(),
    }
}

/// Counter-test of the peer: a foreign peer, a peer whose measurement fails and the peer of a socket pair of this process
/// (the real measurement: its pid is the own one, never the parent) get the bytes of contract 4, the same bytes as a process
/// without `--dienst`. Only the parent gets the fields.
#[test]
fn a_foreign_peer_gets_the_bytes_of_contract_4() {
    let ordner = ordner("peer-fremd");
    notiz(
        &ordner,
        "allgemein/aushang.md",
        &["datenklasse: \"oeffentlich\""],
    );
    notiz(
        &ordner,
        "projekte/regel-alt.md",
        &[
            "datenklasse: \"intern\"",
            "status: \"superseded\"",
            "superseded-by: [\"[[regel-neu]]\"]",
        ],
    );
    notiz(
        &ordner,
        "projekte/regel-neu.md",
        &["datenklasse: \"oeffentlich\""],
    );
    let anfrage = format!("{}\n", suche(1));
    let vier = verbinden(
        &sitzung(&ordner, "cloud", None),
        &anfrage,
        &messung(messen_braind),
    );
    assert_ne!(vier, [] as [u8; 0]);
    let dienst_sitzung = sitzung(&ordner, "cloud", Some(dienst(None)));
    for messen in [messen_kind, messen_scheitert] {
        assert_eq!(verbinden(&dienst_sitzung, &anfrage, &messung(messen)), vier);
    }
    assert_eq!(
        verbinden(&dienst_sitzung, &anfrage, &Peermessung::eigene()),
        vier,
        "the real measurement of a socket pair of this process"
    );
    let braind = verbinden(&dienst_sitzung, &anfrage, &messung(messen_braind));
    assert_ne!(braind, vier);
    let wert: Value = serde_json::from_slice(&braind).expect("JSON");
    assert_eq!(
        treffer(&wert, "allgemein/aushang.md")["klasse"],
        "oeffentlich"
    );
    let _ = fs::remove_dir_all(&ordner);
}

/// The measurement holds for the whole connection: it is taken once, before the first byte, for three requests.
#[test]
fn the_peer_is_measured_once_per_connection() {
    let ordner = ordner("peer-einmal");
    notiz(
        &ordner,
        "allgemein/aushang.md",
        &["datenklasse: \"oeffentlich\""],
    );
    let dienst_sitzung = sitzung(&ordner, "cloud", Some(dienst(None)));
    let anfragen = format!("{}\n{}\n{}\n", suche(1), suche(2), suche(3));
    let vorher = MESSUNGEN.load(Ordering::SeqCst);
    let antworten = verbinden(&dienst_sitzung, &anfragen, &messung(messen_gezaehlt));
    assert_eq!(MESSUNGEN.load(Ordering::SeqCst) - vorher, 1);
    let zeilen: Vec<Value> = antworten
        .split(|b| *b == b'\n')
        .filter(|z| !z.is_empty())
        .map(|z| serde_json::from_slice(z).expect("JSON"))
        .collect();
    assert_eq!(zeilen.len(), 3);
    for zeile in &zeilen {
        assert_eq!(treffer(zeile, "allgemein/aushang.md")["space"], "kern");
    }
    // In the mode of one session nothing is measured at all.
    let vorher = MESSUNGEN.load(Ordering::SeqCst);
    let _ = verbinden(
        &sitzung(&ordner, "cloud", None),
        &anfragen,
        &messung(messen_gezaehlt),
    );
    assert_eq!(MESSUNGEN.load(Ordering::SeqCst), vorher);
    let _ = fs::remove_dir_all(&ordner);
}

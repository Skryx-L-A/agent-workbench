//! Tests of the start arguments, the line protocol and the child handling of the search process.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::{
    SocketProzess, Startplan, anfrage_schreiben, antwort_lesen, ist_schluessel, klassenroute,
    korpus_ordner, kundenroute, stufennamen,
};
use crate::Fehlercode;
use crate::suche::Suchprozess;
use crate::suche::testhilfe::{lage, vorgabe};
use crate::typen::Feldwert;

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A fresh folder in the temporary folder, short enough for a socket path.
fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("bd{}-{n}", std::process::id()));
    std::fs::create_dir_all(&p).expect("folder");
    p
}

fn plan(programm: &Path, socket: &Path) -> Startplan {
    Startplan {
        programm: programm.to_path_buf(),
        korpus: "/korpus/intern".into(),
        socket: socket.to_path_buf(),
        route: "lokal-l".into(),
        sitzung: "braind-intern".into(),
        einstellungen: "/etc/einstellungen.json".into(),
        protokoll: "/var/protokoll".into(),
        kunde: None,
    }
}

fn skript(ordner: &Path, inhalt: &str) -> PathBuf {
    let p = ordner.join("rangkern");
    std::fs::write(&p, format!("#!/bin/sh\n{inhalt}\n")).expect("script");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
    p
}

#[test]
fn the_arguments_follow_the_contract_of_the_search_process() {
    let a: Vec<String> = plan(Path::new("/p/rangkern"), Path::new("/s/such.sock"))
        .argumente()
        .into_iter()
        .map(|x| x.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        a,
        vec![
            "sitzung",
            "/korpus/intern",
            "--socket",
            "/s/such.sock",
            "--route",
            "lokal-l",
            "--sitzung",
            "braind-intern",
            "--einstellungen",
            "/etc/einstellungen.json",
            "--protokoll",
            "/var/protokoll",
            "--dienst",
            "braind",
        ]
    );
}

#[test]
fn a_stage_of_a_customer_gets_the_option_kunde_and_every_option_stands_once() {
    let mut p = plan(Path::new("/p/rangkern"), Path::new("/s/such.sock"));
    p.kunde = Some("k-eins".into());
    let a: Vec<String> = p
        .argumente()
        .into_iter()
        .map(|x| x.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        &a[a.len() - 4..],
        ["--dienst", "braind", "--kunde", "k-eins"]
    );
    for name in [
        "--socket",
        "--route",
        "--sitzung",
        "--einstellungen",
        "--protokoll",
        "--dienst",
        "--kunde",
    ] {
        assert_eq!(a.iter().filter(|x| *x == name).count(), 1, "{name}");
    }
    let ohne = plan(Path::new("/p/rangkern"), Path::new("/s/such.sock")).argumente();
    assert!(
        !ohne.iter().any(|x| x == "--kunde"),
        "a class stage has no customer"
    );
    assert!(
        !a.iter()
            .any(|x| x.starts_with("--socket-rechte") || x == "--probelauf")
    );
}

fn kunde(schluessel: &str, erlaubt: &[&str], verboten: &[&str]) -> datentor::Kunde {
    datentor::Kunde {
        schluessel: schluessel.to_owned(),
        erlaubt: erlaubt.iter().map(|s| (*s).to_owned()).collect(),
        verboten: verboten.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn route(schluessel: &str, art: datentor::Art, klasse: Option<&str>) -> datentor::Route {
    datentor::Route {
        schluessel: schluessel.to_owned(),
        art,
        klasse: klasse.map(str::to_owned),
    }
}

#[test]
fn a_customer_stage_takes_a_local_route_the_customer_allows() {
    use datentor::Art::{Cloud, Lokal};
    let v = vorgabe(
        vec![
            route("cloud-k", Cloud, Some("kundendaten")),
            route("lokal-m", Lokal, Some("vertraulich")),
            route("lokal-l", Lokal, Some("kundendaten")),
            route("lokal-n", Lokal, None),
            route("lokal-v", Lokal, Some("kundendaten")),
        ],
        vec![
            kunde("k-a", &["cloud-k", "lokal-m", "lokal-l"], &[]),
            kunde("k-b", &["cloud-k"], &[]),
            kunde("k-c", &[], &[]),
            kunde("k-d", &["lokal-m"], &[]),
            kunde("k-e", &["lokal-v", "lokal-l"], &["lokal-v"]),
            kunde("k-f", &["lokal-n"], &[]),
        ],
    );
    assert_eq!(
        kundenroute(&v, "k-a").as_deref(),
        Some("lokal-l"),
        "the highest class first"
    );
    assert_eq!(
        kundenroute(&v, "k-b"),
        None,
        "a cloud route never carries a customer stage"
    );
    assert_eq!(kundenroute(&v, "k-c"), None, "no allowed route, no stage");
    assert_eq!(
        kundenroute(&v, "k-d").as_deref(),
        Some("lokal-m"),
        "else the first local route"
    );
    assert_eq!(
        kundenroute(&v, "k-e").as_deref(),
        Some("lokal-l"),
        "forbidden goes before allowed"
    );
    assert_eq!(kundenroute(&v, "k-f").as_deref(), Some("lokal-n"));
    assert_eq!(kundenroute(&v, "k-gibt-es-nicht"), None);
}

#[test]
fn a_class_stage_takes_a_local_route_of_its_class_else_any() {
    use datentor::Art::{Cloud, Lokal};
    let v = vorgabe(
        vec![
            route("cloud-o", Cloud, Some("oeffentlich")),
            route("lokal-o", Lokal, Some("oeffentlich")),
            route("cloud-i", Cloud, Some("intern")),
            route("lokal-n", Lokal, None),
        ],
        Vec::new(),
    );
    assert_eq!(klassenroute(&v, "oeffentlich").as_deref(), Some("lokal-o"));
    assert_eq!(klassenroute(&v, "intern").as_deref(), Some("cloud-i"));
    assert_eq!(klassenroute(&v, "vertraulich"), None);
}

#[test]
fn the_stages_are_the_classes_and_one_stage_per_customer_of_the_highest_class() {
    let l = lage(&[]);
    assert_eq!(
        stufennamen(&l.vorgabe),
        vec![
            "oeffentlich",
            "intern",
            "vertraulich",
            "kundendaten",
            "kundendaten:k-eins",
            "kundendaten:k-zwei"
        ]
    );
}

#[test]
fn the_plan_of_a_stage_comes_from_the_configuration() {
    let mut l = lage(&[]);
    l.konfig.rangkern = "/opt/rangkern".into();
    l.konfig.stufen_ordner = "/var/stufen".into();
    l.konfig.socket_ordner = "/run/braind".into();
    l.konfig.einstellungen = "/etc/einstellungen.json".into();
    l.konfig.protokoll_ordner = "/var/protokoll".into();
    let p = Startplan::fuer_stufe(&l, "kundendaten:k-eins", 4).expect("a plan");
    assert_eq!(p.programm, PathBuf::from("/opt/rangkern"));
    assert_eq!(p.korpus, PathBuf::from("/var/stufen/kundendaten/k-eins"));
    assert_eq!(p.socket, PathBuf::from("/run/braind/s4.sock"));
    assert_eq!(
        (p.route.as_str(), p.sitzung.as_str()),
        ("lokal-l", "braind-s4")
    );
    assert_eq!(p.kunde.as_deref(), Some("k-eins"));
    assert_eq!(p.einstellungen, PathBuf::from("/etc/einstellungen.json"));
    assert_eq!(p.protokoll, PathBuf::from("/var/protokoll"));
    let k = Startplan::fuer_stufe(&l, "oeffentlich", 0).expect("a plan");
    assert_eq!(k.korpus, PathBuf::from("/var/stufen/oeffentlich"));
    assert_eq!(
        k.route,
        "cloud-o".to_owned(),
        "no local route of the class: the route of the class"
    );
    assert_eq!(k.kunde, None);
    assert!(
        Startplan::fuer_stufe(&l, "kundendaten:k-zwei", 5).is_none(),
        "no local route allowed"
    );
    assert!(
        Startplan::fuer_stufe(&l, "intern", 1).is_none(),
        "no route carries the class"
    );
    assert!(Startplan::fuer_stufe(&l, "../x", 1).is_none());
}

#[test]
fn the_corpus_folder_of_a_stage_never_leaves_the_folder() {
    let w = Path::new("/stufen");
    assert_eq!(
        korpus_ordner(w, "intern"),
        Some(PathBuf::from("/stufen/intern"))
    );
    assert_eq!(
        korpus_ordner(w, "kundendaten:k-eins"),
        Some(PathBuf::from("/stufen/kundendaten/k-eins"))
    );
    for schlecht in [
        "", "..", "a:..", "a/b", "a:b:c", ":a", "a:", "A", "-a", "a b",
    ] {
        assert_eq!(korpus_ordner(w, schlecht), None, "{schlecht}");
    }
}

#[test]
fn the_form_of_a_key() {
    assert!(ist_schluessel("a"));
    assert!(ist_schluessel("0a._-"));
    assert!(ist_schluessel(&"a".repeat(64)));
    assert!(!ist_schluessel(&"a".repeat(65)));
    assert!(!ist_schluessel("_a"));
    assert!(!ist_schluessel("a:b"));
}

#[test]
fn the_request_is_one_line_with_a_room_only_for_a_single_room() {
    let z = anfrage_schreiben("frage \"x\"", 7, &["r-eins".to_owned()]);
    assert!(z.ends_with('\n') && z.matches('\n').count() == 1);
    let v: serde_json::Value = serde_json::from_str(&z).expect("json");
    assert_eq!(v["op"], "search");
    assert_eq!(v["query"], "frage \"x\"");
    assert_eq!(v["k"], 7);
    assert_eq!(v["space"], "r-eins");
    let v: serde_json::Value =
        serde_json::from_str(&anfrage_schreiben("x", 500, &["a".into(), "b".into()]))
            .expect("json");
    assert_eq!(v["k"], 50, "k stays within the limit of the contract");
    assert!(v.get("space").is_none());
    let v: serde_json::Value = serde_json::from_str(&anfrage_schreiben("x", 0, &[])).expect("json");
    assert_eq!(v["k"], 1);
}

#[test]
fn an_answer_with_hits_and_successors_is_read_with_the_raw_fields() {
    let a = antwort_lesen(
        r#"{"fallback":true,"gesperrt":0,"hits":[
            {"rel":"a.md","space":"r-eins","title":"T","snippet":"S","klasse":"intern","kunde":null,
             "status":"superseded",
             "abgeloest_durch":[{"rel":"b.md","space":"r-eins","klasse":"oeffentlich","kunde":"k-eins"},"c.md"]},
            {"rel":"d.md","space":"r-zwei","klasse":7,"kunde":""}]}"#,
    )
    .expect("answer");
    assert!(a.rueckfall);
    assert_eq!(a.treffer.len(), 2);
    let t = &a.treffer[0];
    assert_eq!((t.raum.as_str(), t.pfad.as_str()), ("r-eins", "a.md"));
    assert_eq!((t.titel.as_str(), t.auszug.as_str()), ("T", "S"));
    assert_eq!(t.klasse, Feldwert::Text("intern".into()));
    assert_eq!(t.kunde, Feldwert::Fehlt);
    assert_eq!(t.status, "superseded");
    assert_eq!(t.abgeloest_durch[0].pfad, "b.md");
    assert_eq!(t.abgeloest_durch[0].kunde, Feldwert::Text("k-eins".into()));
    assert_eq!(
        t.abgeloest_durch[1].klasse,
        Feldwert::KeinText,
        "a bare path carries no class"
    );
    assert_eq!(t.abgeloest_durch[1].kunde, Feldwert::KeinText);
    let u = &a.treffer[1];
    assert_eq!(u.klasse, Feldwert::KeinText);
    assert_eq!(u.kunde, Feldwert::Text(String::new()));
    assert_eq!(u.status, "aktiv");
}

#[test]
fn an_answer_without_fallback_is_no_fallback_and_a_mistyped_one_is_invalid() {
    assert!(!antwort_lesen(r#"{"hits":[]}"#).expect("answer").rueckfall);
    for schlecht in [
        r#"{"fallback":"ja","hits":[]}"#,
        r#"{"fallback":false}"#,
        r#"{"fallback":false,"hits":{}}"#,
        r#"{"error":"unreadable"}"#,
        r#"{"error":"protokoll","hits":[]}"#,
        r"[]",
        r"nicht json",
        r#"{"hits":[{"rel":"a.md"}]}"#,
        r#"{"hits":[{"space":"r"}]}"#,
        r#"{"hits":[{"rel":"a.md","space":"r"},{"rel":1,"space":"r"}]}"#,
    ] {
        assert_eq!(
            antwort_lesen(schlecht).expect_err("an error"),
            Fehlercode::SucheStumm,
            "{schlecht}"
        );
    }
}

#[test]
fn a_search_over_a_socket_sends_one_line_and_reads_one_line() {
    let w = ordner();
    let socket = w.join("s.sock");
    let hoerer = UnixListener::bind(&socket).expect("bind");
    let faden = std::thread::spawn(move || {
        let mut gelesen = Vec::new();
        for strom in hoerer.incoming().take(2) {
            let mut strom = strom.expect("accept");
            let mut zeile = String::new();
            BufReader::new(&strom).read_line(&mut zeile).expect("line");
            gelesen.push(zeile);
            let antwort = if gelesen.len() == 1 {
                "{\"fallback\":true,\"hits\":[{\"rel\":\"a.md\",\"space\":\"r-eins\"}]}\n"
            } else {
                "{\"error\":\"unreadable\"}\n"
            };
            strom.write_all(antwort.as_bytes()).expect("write");
        }
        gelesen
    });
    let p = SocketProzess::verbunden("intern", socket);
    assert_eq!(p.stufe(), "intern");
    let a = p
        .suchen("hallo", 5, &["r-eins".to_owned()])
        .expect("answer");
    assert_eq!(a.treffer.len(), 1);
    assert!(p.erreichbar());
    assert_eq!(p.rueckfaelle(), 1);
    assert_eq!(
        p.suchen("x", 5, &[]).expect_err("an error"),
        Fehlercode::SucheStumm
    );
    assert!(
        !p.erreichbar(),
        "an error answer marks the stage as not reachable"
    );
    assert_eq!(p.rueckfaelle(), 1, "only an answer with fallback counts");
    let gelesen = faden.join().expect("thread");
    assert!(
        gelesen[0].contains("\"query\":\"hallo\"") && gelesen[0].contains("\"space\":\"r-eins\"")
    );
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_socket_nobody_listens_on_is_silent_and_not_reachable() {
    let w = ordner();
    let p = SocketProzess::verbunden("intern", w.join("nirgends.sock"));
    assert_eq!(
        p.suchen("x", 5, &[]).expect_err("an error"),
        Fehlercode::SucheStumm
    );
    assert!(!p.erreichbar());
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_truncated_answer_without_a_line_feed_is_silent() {
    let w = ordner();
    let socket = w.join("s.sock");
    let hoerer = UnixListener::bind(&socket).expect("bind");
    let faden = std::thread::spawn(move || {
        let (mut strom, _) = hoerer.accept().expect("accept");
        let mut zeile = String::new();
        BufReader::new(&strom).read_line(&mut zeile).expect("line");
        strom.write_all(b"{\"hits\":[]}").expect("write");
    });
    let p = SocketProzess::verbunden("intern", socket);
    assert_eq!(
        p.suchen("x", 5, &[]).expect_err("an error"),
        Fehlercode::SucheStumm
    );
    faden.join().expect("thread");
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_process_that_reports_readiness_is_started_and_ended_by_beenden() {
    let w = ordner();
    let prog = skript(&w, "echo '{\"bereit\":true}'\nexec sleep 30");
    let p = SocketProzess::starten(&plan(&prog, &w.join("s.sock")), "intern").expect("start");
    let pid = p
        .kind
        .lock()
        .expect("lock")
        .as_ref()
        .map(std::process::Child::id)
        .expect("child");
    p.beenden();
    assert!(p.kind.lock().expect("lock").is_none());
    let lebt = std::process::Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("kill")
        .success();
    assert!(!lebt, "the child is gone after beenden");
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_process_that_stays_silent_or_says_something_else_is_not_started() {
    let w = ordner();
    let stumm = skript(&w, "exec sleep 30");
    let r = SocketProzess::starten_mit_frist(
        &plan(&stumm, &w.join("s.sock")),
        "intern",
        Duration::from_millis(300),
    );
    assert_eq!(r.err(), Some(Fehlercode::SucheStumm));
    let falsch = skript(&w, "echo '{\"bereit\":false}'\nexec sleep 30");
    let r = SocketProzess::starten_mit_frist(
        &plan(&falsch, &w.join("s.sock")),
        "intern",
        Duration::from_secs(5),
    );
    assert_eq!(r.err(), Some(Fehlercode::SucheStumm));
    let fehlt =
        SocketProzess::starten(&plan(&w.join("gibt-es-nicht"), &w.join("s.sock")), "intern");
    assert_eq!(fehlt.err(), Some(Fehlercode::SucheStumm));
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn the_child_gets_an_empty_environment() {
    let w = ordner();
    let aus = w.join("env.txt");
    let prog = skript(
        &w,
        &format!(
            "env > '{}'\necho '{{\"bereit\":true}}'\nexec sleep 30",
            aus.display()
        ),
    );
    let p = SocketProzess::starten(&plan(&prog, &w.join("s.sock")), "intern").expect("start");
    p.beenden();
    let env = std::fs::read_to_string(&aus).expect("env");
    assert!(!env.contains("HOME=") && !env.contains("USER="), "{env}");
    std::fs::remove_dir_all(&w).expect("remove");
}

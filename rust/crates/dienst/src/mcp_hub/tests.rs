//! Nachtrag "MCP-Hub je Sitzung" (DI-H): when the service starts a hub, what it writes, fail closed, and the end.

use super::*;
#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(target_os = "linux")]
use serde_json::{Value, json};

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

/// A throw-away folder below the temporary folder, removed at the end.
struct Probe(PathBuf);

impl Probe {
    fn neu() -> Self {
        let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("hub-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("dir");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("mode");
        Self(p)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The stand-in of `systemctl`: records every call; `scheitern` makes `starten` fail.
#[derive(Default)]
struct Attrappe {
    rufe: Mutex<Vec<String>>,
    scheitern: bool,
}

impl Einheit for Attrappe {
    fn starten(&self, _ordner: &Path, sitzung: &str) -> bool {
        self.rufe
            .lock()
            .expect("lock")
            .push(format!("start {sitzung}"));
        !self.scheitern
    }

    fn stoppen(&self, _ordner: &Path, sitzung: &str) -> bool {
        self.rufe
            .lock()
            .expect("lock")
            .push(format!("stop {sitzung}"));
        true
    }
}

const PERSON: &str = "ps_0123456789abcdef0123456789abcdef";

struct Welt {
    probe: Probe,
    ort: HubOrt,
    attrappe: Arc<Attrappe>,
    einheit: Arc<dyn Einheit>,
}

fn welt_mit(scheitern: bool, halter: &str) -> Welt {
    let probe = Probe::neu();
    let ort = HubOrt {
        ordner: probe.0.join("hub"),
        stand: probe.0.join("stand"),
        halter: probe.0.join("halter.json"),
    };
    std::fs::write(&ort.halter, halter).expect("halter");
    let attrappe = Arc::new(Attrappe {
        rufe: Mutex::new(Vec::new()),
        scheitern,
    });
    let einheit: Arc<dyn Einheit> = attrappe.clone();
    Welt {
        probe,
        ort,
        attrappe,
        einheit,
    }
}

fn welt() -> Welt {
    welt_mit(
        false,
        r#"{"server":{"gateway":{"host":"mcp.firma.invalid"},"wiki":{}},"rollen":{}}"#,
    )
}

fn anlass(mcp: &[&str]) -> Anlass<'static> {
    Anlass {
        sitzung: "s-7",
        mcp: mcp.iter().map(|s| (*s).to_owned()).collect(),
        stelle: Some((PathBuf::from("/run/werkbank-stelle"), 991)),
    }
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "the form of the way to the pseudonym that `starten` takes"
)]
fn person() -> Option<String> {
    Some(PERSON.to_owned())
}

fn rufe(w: &Welt) -> Vec<String> {
    w.attrappe.rufe.lock().expect("lock").clone()
}

/// Point 3: the start file is RFC 8785 with exactly the fields of contract `mcp-hub`, section 2; folder 0700, file 0600; the unit
/// starts; at the end the units stop and the folder goes, `stand` stays.
// the hub starts only under Linux (point 2); elsewhere `starten` gives `Ok(None)`, see below
#[cfg(target_os = "linux")]
#[test]
fn der_dienst_schreibt_die_startdatei_und_startet_die_einheit() {
    let w = welt();
    let hub = starten(
        Some(&w.ort),
        &anlass(&["andere", "wiki", "gateway"]),
        &person,
        &w.einheit,
    )
    .expect("ok")
    .expect("hub");
    let eigen = w.ort.ordner.join("s-7");
    assert_eq!(hub.socket(), eigen.join("mcp.sock"));
    let bytes = std::fs::read(eigen.join("start.json")).expect("start.json");
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(
        formate::kette::kanonisch(&v).expect("canonical").as_bytes(),
        bytes.as_slice()
    );
    assert_eq!(
        v,
        json!({"fassung": 1, "sitzung": "s-7", "lauf": "s-7", "person": PERSON, "server": ["wiki", "gateway"],
            "stand": w.ort.stand.to_str().expect("utf-8"),
            "stelle": {"ordner": "/run/werkbank-stelle", "uid": 991}})
    );
    let modus = |p: &Path| std::fs::symlink_metadata(p).expect("meta").mode() & 0o7777;
    assert_eq!(modus(&eigen), 0o700);
    assert_eq!(modus(&eigen.join("start.json")), 0o600);
    assert_eq!(modus(&w.ort.stand), 0o700);
    assert_eq!(rufe(&w), ["start s-7"]);
    // the socket the unit made goes with the folder
    std::os::unix::net::UnixListener::bind(eigen.join("mcp.sock")).expect("bind");
    drop(hub);
    assert_eq!(rufe(&w), ["start s-7", "stop s-7"]);
    assert!(std::fs::symlink_metadata(&eigen).is_err(), "folder removed");
    assert!(w.ort.stand.is_dir(), "stand stays");
}

/// Point 2: outside Linux there is no hub even with `lauf.mcp_hub` and a server in both lists: no code, no folder, no call
/// of the unit.
#[cfg(not(target_os = "linux"))]
#[test]
fn ausserhalb_von_linux_kein_hub() {
    let w = welt();
    let a = anlass(&["andere", "wiki", "gateway"]);
    assert!(
        starten(Some(&w.ort), &a, &person, &w.einheit)
            .expect("ok")
            .is_none()
    );
    assert_eq!(rufe(&w), Vec::<String>::new());
    assert!(!w.ort.ordner.exists() && !w.ort.stand.exists());
    assert!(w.probe.0.is_dir(), "the folder of the test stays as it was");
}

/// Point 2 and 7: without `lauf.mcp_hub`, without a server in `mcp` or without a server in both lists there is no hub, no code, no
/// folder and no call of the unit (so `lauf` gets no pair `--mcp-hub`).
#[test]
fn ohne_hub_kein_paar_und_kein_ordner() {
    let w = welt();
    for (ort, mcp) in [
        (None, vec!["gateway"]),
        (Some(&w.ort), vec![]),
        (Some(&w.ort), vec!["andere", "dritte"]),
    ] {
        let a = anlass(&mcp);
        assert!(starten(ort, &a, &person, &w.einheit).expect("ok").is_none());
    }
    assert_eq!(rufe(&w), Vec::<String>::new());
    assert!(!w.ort.ordner.exists() && !w.ort.stand.exists());
    // without `mcp` the service does not even read `halter.json`
    std::fs::remove_file(&w.ort.halter).expect("rm");
    assert!(
        starten(Some(&w.ort), &anlass(&[]), &person, &w.einheit)
            .expect("ok")
            .is_none()
    );
}

/// Point 3.5: an existing entry `<ordner>/<sitzung>` (folder or link) is never used and stays; the unit is not called.
// the hub starts only under Linux (point 2); elsewhere `starten` gives `Ok(None)`, see below
#[cfg(target_os = "linux")]
#[test]
fn ein_vorhandener_hubordner_wird_nicht_benutzt() {
    let w = welt();
    std::fs::create_dir_all(w.ort.ordner.join("s-7")).expect("dir");
    std::fs::write(w.ort.ordner.join("s-7").join("fremd"), b"x").expect("file");
    let a = anlass(&["gateway"]);
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("exists"),
        code::ORDNER
    );
    assert!(w.ort.ordner.join("s-7").join("fremd").exists());
    std::fs::remove_dir_all(w.ort.ordner.join("s-7")).expect("rm");
    let ziel = w.probe.0.join("ziel");
    std::fs::create_dir(&ziel).expect("dir");
    std::os::unix::fs::symlink(&ziel, w.ort.ordner.join("s-7")).expect("link");
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("link"),
        code::ORDNER
    );
    assert!(
        std::fs::read_dir(&ziel).expect("dir").next().is_none(),
        "nothing written through the link"
    );
    assert_eq!(rufe(&w), Vec::<String>::new());
}

/// Point 4: each failing step has its code; nothing of the start stays, and only a failed start of the unit stops it again.
// the hub starts only under Linux (point 2); elsewhere `starten` gives `Ok(None)`, see below
#[cfg(target_os = "linux")]
#[test]
fn jeder_fehler_hat_seinen_code_und_nichts_bleibt() {
    let a = anlass(&["gateway"]);
    for halter in ["", "[]", r#"{"server":[]}"#, r#"{"rollen":{}}"#, "{"] {
        let w = welt_mit(false, halter);
        assert_eq!(
            starten(Some(&w.ort), &a, &person, &w.einheit).expect_err(halter),
            code::HALTER
        );
    }
    // halter.json as a link or missing
    let w = welt();
    let echt = w.probe.0.join("echt.json");
    std::fs::rename(&w.ort.halter, &echt).expect("mv");
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("missing"),
        code::HALTER
    );
    std::os::unix::fs::symlink(&echt, &w.ort.halter).expect("link");
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("link"),
        code::HALTER
    );
    // a server with `__`, and more than 16
    let w = welt_mit(false, r#"{"server":{"a__b":{}}}"#);
    assert_eq!(
        starten(Some(&w.ort), &anlass(&["a__b"]), &person, &w.einheit).expect_err("__"),
        code::SERVER
    );
    let viele: Vec<String> = (0..17).map(|i| format!("s{i}")).collect();
    let halter = json!({"server": viele.iter().map(|s| (s.clone(), json!({}))).collect::<serde_json::Map<_, _>>()});
    let w = welt_mit(false, &halter.to_string());
    let namen: Vec<&str> = viele.iter().map(String::as_str).collect();
    assert_eq!(
        starten(Some(&w.ort), &anlass(&namen), &person, &w.einheit).expect_err("17"),
        code::SERVER
    );
    assert!(
        starten(Some(&w.ort), &anlass(&namen[..16]), &person, &w.einheit)
            .is_ok_and(|h| h.is_some())
    );
    // no point, no pseudonym
    let w = welt();
    let mut ohne_stelle = anlass(&["gateway"]);
    ohne_stelle.stelle = None;
    assert_eq!(
        starten(Some(&w.ort), &ohne_stelle, &person, &w.einheit).expect_err("stelle"),
        code::PERSON
    );
    assert_eq!(
        starten(Some(&w.ort), &a, &|| None, &w.einheit).expect_err("person"),
        code::PERSON
    );
    // `stand` with another mode, or a link
    std::fs::create_dir(&w.ort.stand).expect("dir");
    std::fs::set_permissions(&w.ort.stand, std::fs::Permissions::from_mode(0o750)).expect("mode");
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("mode"),
        code::STAND
    );
    std::fs::remove_dir(&w.ort.stand).expect("rm");
    std::os::unix::fs::symlink(&w.probe.0, &w.ort.stand).expect("link");
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("link"),
        code::STAND
    );
    assert_eq!(rufe(&w), Vec::<String>::new());
    assert!(!w.ort.ordner.join("s-7").exists());
    // the unit does not start: it is stopped again and the folder goes
    let w = welt_mit(true, r#"{"server":{"gateway":{}}}"#);
    assert_eq!(
        starten(Some(&w.ort), &a, &person, &w.einheit).expect_err("unit"),
        code::EINHEIT
    );
    assert_eq!(rufe(&w), ["start s-7", "stop s-7"]);
    assert!(!w.ort.ordner.join("s-7").exists());
}

/// Point 5: the clean-up removes only `start.json` and `mcp.sock`; another entry keeps the folder, and a refused name does nothing.
#[test]
fn das_raeumen_nimmt_nur_die_eigenen_eintraege() {
    let p = Probe::neu();
    let eigen = p.0.join("s-2");
    std::fs::create_dir(&eigen).expect("dir");
    std::fs::write(eigen.join("start.json"), b"{}").expect("file");
    std::fs::write(eigen.join("anderes"), b"x").expect("file");
    raeumen(&p.0, "s-2");
    assert!(!eigen.join("start.json").exists() && eigen.join("anderes").exists());
    for name in ["..", ".", "a/b", ""] {
        raeumen(&p.0, name);
    }
    assert!(eigen.join("anderes").exists());
}

/// Point 2: the servers are the intersection in the order of `mcp`.
#[test]
fn die_server_sind_die_schnittmenge_in_der_folge_von_mcp() {
    let v = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        server_waehlen(&v(&["c", "a", "x"]), &v(&["a", "b", "c"])),
        Ok(v(&["c", "a"]))
    );
    assert_eq!(server_waehlen(&v(&["x"]), &v(&["a"])), Ok(vec![]));
    assert_eq!(
        server_waehlen(&v(&["Gross"]), &v(&["Gross"])),
        Err(code::SERVER)
    );
}

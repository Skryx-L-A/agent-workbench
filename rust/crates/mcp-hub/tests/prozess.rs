//! The process `werkbank-mcp-hub` against a stand-in of the key holder on its own socket (test seam `WB_HUB_HALTER_ORDNER`,
//! feature `pruefbau`): start file, stdio, the pinned list at the harness, and a call that never reaches the holder when
//! the decision point is not there (fail closed).
#![cfg(all(unix, feature = "pruefbau"))]

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use formate::kette::kanonisch;
use serde_json::{Value, json};

const LISTE: &str = include_str!("../../../spec/mcp-hub/faelle/gateway-tools-list.json");
const PROGRAMM: &str = env!("CARGO_BIN_EXE_werkbank-mcp-hub");

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// The folders `ordner` made in the thread of one test.
    static ANGELEGT: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// Removes, when the test ends, every folder that `ordner` made in its thread.
struct Aufraeumen;

impl Drop for Aufraeumen {
    fn drop(&mut self) {
        ANGELEGT.with(|a| {
            for p in a.borrow_mut().drain(..) {
                let _ = std::fs::remove_dir_all(p);
            }
        });
    }
}

/// A folder below `/tmp`: a socket path under macOS has at most 104 bytes (`SUN_LEN`), and the target folder of a long
/// checkout is longer than that.
fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let p = Path::new("/tmp").join(format!("wbhp-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    ANGELEGT.with(|a| a.borrow_mut().push(p.clone()));
    std::fs::create_dir_all(&p).expect("folder");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("mode");
    p
}

/// The stand-in holder: answers `mcp.liste` with the list of the gateway and records every op.
fn halter() -> (PathBuf, Arc<Mutex<Vec<String>>>) {
    let wurzel = ordner();
    let sock = wurzel.join("halter.sock");
    let hoerer = UnixListener::bind(&sock).expect("bind");
    std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let ops = Arc::new(Mutex::new(Vec::new()));
    let o2 = Arc::clone(&ops);
    std::thread::spawn(move || {
        for kanal in hoerer.incoming() {
            let Ok(kanal) = kanal else { return };
            let mut leser = BufReader::new(kanal);
            let mut zeile = String::new();
            if leser.read_line(&mut zeile).is_err() {
                continue;
            }
            let v: Value = serde_json::from_str(&zeile).unwrap_or(Value::Null);
            o2.lock()
                .expect("lock")
                .push(v["op"].as_str().unwrap_or("").to_owned());
            let liste: Value = serde_json::from_str(LISTE).expect("list");
            let a = json!({"art": "antwort", "fassung": 1, "id": v["id"], "ok": true,
                "werkzeuge": liste["result"]["tools"]});
            let mut kanal = leser.into_inner();
            let _ = kanal.write_all(format!("{}\n", kanonisch(&a).expect("canonical")).as_bytes());
        }
    });
    (wurzel, ops)
}

fn startdatei(stand: &Path, stelle: &Path) -> PathBuf {
    let s = json!({"fassung": 1, "lauf": "l-1", "person": format!("ps_{}", "a1".repeat(16)), "server": ["gateway"],
        "sitzung": "s-1", "stand": stand, "stelle": {"ordner": stelle, "uid": 0}});
    let p = ordner().join("start.json");
    std::fs::write(&p, kanonisch(&s).expect("canonical")).expect("start");
    p
}

#[test]
fn a_start_file_outside_the_form_ends_with_78() {
    let _weg = Aufraeumen;
    let p = ordner().join("start.json");
    std::fs::write(&p, b"{\"fassung\": 1}").expect("start");
    let aus = Command::new(PROGRAMM)
        .args(["--start", p.to_str().expect("path")])
        .stdin(Stdio::null())
        .output()
        .expect("run");
    assert_eq!(aus.status.code(), Some(78));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    assert!(String::from_utf8_lossy(&aus.stderr).contains("hub.start_ungueltig"));
    // a folder `stand` that is open for others is refused too
    let stand = ordner();
    std::fs::set_permissions(&stand, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let p = startdatei(&stand, &ordner());
    let aus = Command::new(PROGRAMM)
        .args(["--start", p.to_str().expect("path")])
        .stdin(Stdio::null())
        .output()
        .expect("run");
    assert_eq!(aus.status.code(), Some(78));
}

#[test]
fn the_hub_speaks_mcp_on_stdio_and_a_call_without_the_point_never_reaches_the_holder() {
    let _weg = Aufraeumen;
    let (halter_ordner, ops) = halter();
    let stand = ordner();
    // the folder of the point holds no socket: the point is not there
    let p = startdatei(&stand, &ordner());
    let mut kind = Command::new(PROGRAMM)
        .args(["--start", p.to_str().expect("path")])
        .env("WB_TESTUMGEBUNG", "1")
        .env("WB_HUB_HALTER_ORDNER", &halter_ordner)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let zeilen = [
        json!({"id": 1, "jsonrpc": "2.0", "method": "initialize", "params": {"capabilities": {},
            "clientInfo": {"name": "t", "version": "1"}, "protocolVersion": "2025-06-18"}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"id": 2, "jsonrpc": "2.0", "method": "tools/list"}),
        json!({"id": 3, "jsonrpc": "2.0", "method": "ping"}),
        json!({"id": 4, "jsonrpc": "2.0", "method": "tools/call",
            "params": {"arguments": {}, "name": "gateway__gwdienst_status"}}),
        json!({"id": 5, "jsonrpc": "2.0", "method": "tools/call",
            "params": {"arguments": {}, "name": "gateway__fremd"}}),
    ];
    {
        let mut ein = kind.stdin.take().expect("stdin");
        for z in &zeilen {
            ein.write_all(format!("{z}\n").as_bytes()).expect("write");
        }
    }
    let aus = kind.wait_with_output().expect("wait");
    assert_eq!(aus.status.code(), Some(0));
    let antworten: Vec<Value> = String::from_utf8(aus.stdout)
        .expect("utf-8")
        .lines()
        .map(|z| serde_json::from_str(z).expect("json"))
        .collect();
    let von = |id: i64| {
        antworten
            .iter()
            .find(|a| a["id"] == id)
            .unwrap_or_else(|| panic!("answer {id}: {antworten:?}"))
    };
    assert_eq!(antworten.len(), 5, "{antworten:?}");
    assert_eq!(
        von(1)["result"]["capabilities"]["tools"]["listChanged"],
        true
    );
    let tools = von(2)["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 14);
    assert!(tools.iter().all(|t| t.get("annotations").is_none()));
    assert_eq!(von(3)["result"], json!({}));
    assert_eq!(
        von(4)["result"],
        json!({"content": [{"text": "hub.stelle_fehler", "type": "text"}], "isError": true})
    );
    assert_eq!(
        von(5)["result"]["content"][0]["text"],
        "hub.werkzeug_unbekannt"
    );
    assert_eq!(*ops.lock().expect("lock"), ["mcp.liste"]);
    assert!(stand.join("gateway.liste.json").exists());
    // no key, no argument and no description in the protocol
    let fehler = String::from_utf8_lossy(&aus.stderr);
    assert!(!fehler.contains("inputSchema"), "{fehler}");
}

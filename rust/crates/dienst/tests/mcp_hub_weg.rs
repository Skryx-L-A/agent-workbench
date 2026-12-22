//! The way core -> socket -> shim (contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 8): the writer of the service
//! makes the folder and `start.json` of the hub; a stand-in of the units binds `mcp.sock` like the socket unit and starts the real
//! `werkbank-mcp-hub` (test build) with the listening socket as stdin and stdout, like the service unit with `Accept=no` and
//! `StandardInput=socket`; the real `werkbank-mcp-shim` joins the stdio of the "harness" with that socket. The holder is a stand-in on
//! its own socket (seam `WB_HUB_HALTER_ORDNER` of the hub). Both programs are built once by this test into its own target folder.
#![cfg(all(target_os = "linux", feature = "pruefbau"))]

use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use dienst::pruefmittel::{Anlass, Einheit, HubOrt, hub_starten};
use serde_json::{Value, json};

const LISTE: &str = include_str!("../../../spec/mcp-hub/faelle/gateway-tools-list.json");
const PERSON: &str = "ps_0123456789abcdef0123456789abcdef";

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let p =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hubweg-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("mode");
    p
}

/// `werkbank-mcp-hub` (feature `pruefbau`) and `werkbank-mcp-shim`, built once with the lock file of the workspace into a target
/// folder of this test (so the build never waits for the lock of the outer one).
fn programme() -> &'static (PathBuf, PathBuf) {
    static P: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    P.get_or_init(|| {
        let ziel = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hubbau");
        let werkraum = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let status = Command::new(env!("CARGO"))
            .current_dir(&werkraum)
            .args([
                "build",
                "--locked",
                "--offline",
                "-p",
                "mcp-hub",
                "--features",
                "pruefbau",
                "--bins",
                "--target-dir",
            ])
            .arg(&ziel)
            .env_remove("CARGO_BUILD_TARGET")
            .status()
            .expect("cargo");
        assert!(status.success(), "the build of mcp-hub failed");
        (
            ziel.join("debug/werkbank-mcp-hub"),
            ziel.join("debug/werkbank-mcp-shim"),
        )
    })
}

/// The stand-in holder: answers `mcp.liste` with the list of the gateway of the company and records every op.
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
            let a = json!({"art": "antwort", "fassung": 1, "id": v["id"], "ok": true, "werkzeuge": liste["result"]["tools"]});
            let mut kanal = leser.into_inner();
            let _ = kanal.write_all(
                format!("{}\n", formate::kette::kanonisch(&a).expect("canonical")).as_bytes(),
            );
        }
    });
    (wurzel, ops)
}

/// The stand-in of the two units: `starten` binds `<ordner>/<sitzung>/mcp.sock` (0600) and starts the hub with the listening socket
/// as stdin and stdout and `--start <ordner>/<sitzung>/start.json`, like `werkbank-mcp-hub@.socket` and `@.service`; `stoppen` ends
/// the hub and records its exit code.
struct Einheiten {
    halter: PathBuf,
    protokoll: PathBuf,
    kind: Mutex<Option<Child>>,
    rufe: Mutex<Vec<String>>,
    ende: Mutex<Option<i32>>,
}

impl Einheit for Einheiten {
    fn starten(&self, ordner: &Path, sitzung: &str) -> bool {
        self.rufe
            .lock()
            .expect("lock")
            .push(format!("start {sitzung}"));
        let eigen = ordner.join(sitzung);
        let kind = || -> std::io::Result<Child> {
            let hoerer = UnixListener::bind(eigen.join("mcp.sock"))?;
            std::fs::set_permissions(
                eigen.join("mcp.sock"),
                std::fs::Permissions::from_mode(0o600),
            )?;
            let fd = OwnedFd::from(hoerer);
            let fd2 = fd.try_clone()?;
            let fehler = std::fs::File::create(&self.protokoll)?;
            Command::new(&programme().0)
                .arg("--start")
                .arg(eigen.join("start.json"))
                .env_clear()
                .env("WB_TESTUMGEBUNG", "1")
                .env("WB_HUB_HALTER_ORDNER", &self.halter)
                .stdin(Stdio::from(fd))
                .stdout(Stdio::from(fd2))
                .stderr(Stdio::from(fehler))
                .spawn()
        };
        let Ok(kind) = kind() else {
            return false;
        };
        *self.kind.lock().expect("lock") = Some(kind);
        true
    }

    fn stoppen(&self, _ordner: &Path, sitzung: &str) -> bool {
        self.rufe
            .lock()
            .expect("lock")
            .push(format!("stop {sitzung}"));
        if let Some(mut kind) = self.kind.lock().expect("lock").take() {
            // the hub ends by itself at the end of its connection; a hub that still runs is killed
            let bis = Instant::now() + Duration::from_secs(10);
            let code = loop {
                match kind.try_wait() {
                    Ok(Some(s)) => break s.code(),
                    Ok(None) if Instant::now() < bis => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    _ => {
                        let _ = kind.kill();
                        let _ = kind.wait();
                        break None;
                    }
                }
            };
            *self.ende.lock().expect("lock") = code;
        }
        true
    }
}

/// The "harness": `initialize`, `notifications/initialized`, `tools/list` and `ping` through the shim at `socket`, then the end of
/// stdin. The output of the shim (its exit code 0 is checked) and the log of the hub.
fn shim_sprechen(shim: &Path, socket: &Path, protokoll: &Path) -> (std::process::Output, String) {
    let mut kind = Command::new(shim)
        .arg("--socket")
        .arg(socket)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("shim");
    let zeilen = [
        json!({"id": 1, "jsonrpc": "2.0", "method": "initialize", "params": {"capabilities": {},
            "clientInfo": {"name": "t", "version": "1"}, "protocolVersion": "2025-06-18"}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"id": 2, "jsonrpc": "2.0", "method": "tools/list"}),
        json!({"id": 3, "jsonrpc": "2.0", "method": "ping"}),
    ];
    {
        let mut ein = kind.stdin.take().expect("stdin");
        for z in &zeilen {
            ein.write_all(format!("{z}\n").as_bytes()).expect("write");
        }
    }
    let aus = kind.wait_with_output().expect("wait");
    let hub_text = std::fs::read_to_string(protokoll).unwrap_or_default();
    assert_eq!(
        aus.status.code(),
        Some(0),
        "shim: {}; hub: {hub_text}",
        String::from_utf8_lossy(&aus.stderr)
    );
    (aus, hub_text)
}

/// The whole way: the service writes, the unit starts the real hub, the shim carries `initialize`, `tools/list` and `ping` and their
/// answers; at the end of stdin the hub and the shim end with 0, and the end of the session stops the units and removes the folder.
#[test]
fn der_weg_vom_kern_ueber_den_socket_zum_shim_traegt_mcp() {
    let (hub, shim) = programme();
    let (halter_ordner, ops) = halter();
    let w = ordner();
    let ort = HubOrt {
        ordner: w.join("hub"),
        stand: w.join("stand"),
        halter: w.join("halter.json"),
    };
    std::fs::write(
        &ort.halter,
        r#"{"server":{"gateway":{"host":"mcp.firma.invalid"}}}"#,
    )
    .expect("halter");
    let protokoll = w.join("hub.stderr");
    let einheiten = Arc::new(Einheiten {
        halter: halter_ordner,
        protokoll: protokoll.clone(),
        kind: Mutex::new(None),
        rufe: Mutex::new(Vec::new()),
        ende: Mutex::new(None),
    });
    let einheit: Arc<dyn Einheit> = einheiten.clone();
    let anlass = Anlass {
        sitzung: "s-1",
        mcp: vec!["gateway".to_owned(), "nur-in-den-einstellungen".to_owned()],
        stelle: Some((w.join("stelle"), 0)),
    };
    let person = || Some(PERSON.to_owned());
    let laeuft = hub_starten(Some(&ort), &anlass, &person, &einheit)
        .expect("started")
        .expect("a hub");
    let socket = laeuft.socket();
    assert_eq!(socket, ort.ordner.join("s-1").join("mcp.sock"));
    assert!(hub.exists());

    let (aus, hub_text) = shim_sprechen(shim, &socket, &protokoll);
    let antworten: Vec<Value> = String::from_utf8(aus.stdout)
        .expect("utf-8")
        .lines()
        .map(|z| serde_json::from_str(z).expect("json"))
        .collect();
    let von = |id: i64| {
        antworten
            .iter()
            .find(|a| a["id"] == id)
            .unwrap_or_else(|| panic!("answer {id}: {antworten:?}; hub: {hub_text}"))
    };
    assert_eq!(antworten.len(), 3, "{antworten:?}");
    assert_eq!(
        von(1)["result"]["capabilities"]["tools"]["listChanged"],
        true
    );
    let tools = von(2)["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 14);
    assert!(tools.iter().all(|t| {
        t["name"]
            .as_str()
            .is_some_and(|n| n.starts_with("gateway__"))
    }));
    assert_eq!(von(3)["result"], json!({}));
    // only the server in both lists reached the holder; the pin lies in `stand`
    assert_eq!(*ops.lock().expect("lock"), ["mcp.liste"]);
    assert!(ort.stand.join("gateway.liste.json").exists());

    drop(laeuft);
    assert_eq!(
        *einheiten.rufe.lock().expect("lock"),
        ["start s-1", "stop s-1"]
    );
    assert_eq!(
        *einheiten.ende.lock().expect("lock"),
        Some(0),
        "hub: {hub_text}"
    );
    assert!(
        std::fs::symlink_metadata(ort.ordner.join("s-1")).is_err(),
        "folder removed"
    );
    assert!(ort.stand.join("gateway.liste.json").exists(), "stand stays");
}

/// Without a hub there is nothing to reach: the shim against a missing socket ends with 69 and writes nothing to stdout.
#[test]
fn ohne_hub_erreicht_der_shim_nichts() {
    let (_, shim) = programme();
    let w = ordner();
    let aus = Command::new(shim)
        .arg("--socket")
        .arg(w.join("fehlt.sock"))
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .expect("shim");
    assert_eq!(aus.status.code(), Some(69));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    assert!(String::from_utf8_lossy(&aus.stderr).contains("shim.hub_fehlt"));
    // a call with an argument the shim does not know is refused before any connection
    let aus = Command::new(shim)
        .arg(w.join("x.sock"))
        .stdin(Stdio::null())
        .output()
        .expect("shim");
    assert_eq!(aus.status.code(), Some(2));
}

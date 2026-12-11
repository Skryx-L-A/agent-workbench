//! Tests of the report channel of the gate (contract `dienst`, section 22; Linux and macOS): with `lauf.gate_kanal` `true` the program
//! `wb-dienst` makes the socket `gate.sock` in the folder of every session of `Starten`, gives `lauf` the pair `--gate-kanal <pfad>` right
//! before the start file and counts the lines of the form of contract `gate`, section 15.1, per session in `Zustand`.
//!
//! The program of a session is a Python script (`lauf.programm`) that plays `lauf` and the gate: it writes its argv, then sends each line
//! of the file `zeilen` (hex) over its own connection to the path after `--gate-kanal`, then `flut` more connections with the line
//! `gate.nach`. It says `gesendet` and waits for `weiter`.

#![cfg(any(target_os = "linux", target_os = "macos"))]

mod gemeinsam;

use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

const LAUF: &str = r#"#!/usr/bin/python3 -I
import os, socket, sys, time
d = os.environ["M_ORDNER"]
def warte(n):
    ende = time.time() + 30
    while not os.path.exists(d + "/" + n) and time.time() < ende:
        time.sleep(0.01)
def datei(n):
    return open(d + "/" + n).read().strip()
def melden(ort, roh):
    ende = time.time() + 20
    while True:
        try:
            s = socket.socket(socket.AF_UNIX)
            s.connect(ort)
            break
        except OSError:
            s.close()
            if time.time() > ende:
                raise
            time.sleep(0.002)
    try:
        s.sendall(roh)
    except OSError:
        pass
    s.close()
tmp = d + "/argv.tmp"
open(tmp, "w").write("\n".join(sys.argv))
os.rename(tmp, d + "/argv.txt")
if "--gate-kanal" in sys.argv:
    ort = sys.argv[sys.argv.index("--gate-kanal") + 1]
    for zeile in datei("zeilen").splitlines():
        melden(ort, bytes.fromhex(zeile))
    nach = bytes.fromhex(datei("nach"))
    for _ in range(int(datei("flut"))):
        melden(ort, nach)
open(d + "/gesendet", "w").close()
warte("weiter")
sys.exit(int(datei("exit")))
"#;

const NACH: &str = r#"{"aktionsname":"gate.nach","ergebnis":"gesehen","fassung":1,"grund":null,"harness":"pi","werkzeug":null,"werkzeugklasse":null}"#;
const AUSSERHALB: &str = r#"{"aktionsname":"gate.vor","ergebnis":"abgelehnt","fassung":1,"grund":"gate.pfad_ausserhalb","harness":"pi","werkzeug":"write","werkzeugklasse":"schreiben"}"#;
const LESEN: &str = r#"{"aktionsname":"gate.vor","ergebnis":"erlaubt","fassung":1,"grund":null,"harness":"pi","werkzeug":"read","werkzeugklasse":"lesen"}"#;
const FEHLER: &str = r#"{"aktionsname":"gate.vor","ergebnis":"fehler","fassung":1,"grund":"gate.eingabe","harness":null,"werkzeug":null,"werkzeugklasse":null}"#;
const COPILOT: &str = r#"{"aktionsname":"gate.vor","ergebnis":"erlaubt","fassung":1,"grund":null,"harness":"copilot","werkzeug":"view","werkzeugklasse":"lesen"}"#;

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut aus, b| {
        let _ = write!(aus, "{b:02x}");
        aus
    })
}

fn mit_lf(zeile: &str) -> Vec<u8> {
    let mut b = zeile.as_bytes().to_vec();
    b.push(b'\n');
    b
}

/// A start file with `lauf` (and `gate_kanal` when given) and no first session; the program of the sessions plays `lauf`.
fn lauf_start(ort: &Wegwerf, gate_kanal: Option<Value>) -> Value {
    let programm = ort.0.join("lauf.py");
    std::fs::write(&programm, LAUF).expect("script");
    std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let einst = ort.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(ort, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm.to_string_lossy(),
        "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8", "M_ORDNER": ort.0.to_string_lossy()},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
    });
    if let Some(w) = gate_kanal {
        start["lauf"]["gate_kanal"] = w;
    }
    start
}

/// What the next session plays: the lines, the number of `gate.nach` connections after them and the exit code.
fn spielen(ort: &Wegwerf, zeilen: &[Vec<u8>], flut: usize, code: i32) {
    for n in ["argv.txt", "gesendet", "weiter"] {
        let _ = std::fs::remove_file(ort.0.join(n));
    }
    let text: Vec<String> = zeilen.iter().map(|z| hex(z)).collect();
    std::fs::write(ort.0.join("zeilen"), text.join("\n")).expect("zeilen");
    std::fs::write(ort.0.join("nach"), hex(&mit_lf(NACH))).expect("nach");
    std::fs::write(ort.0.join("flut"), flut.to_string()).expect("flut");
    std::fs::write(ort.0.join("exit"), code.to_string()).expect("exit");
}

fn warte_datei(ort: &Wegwerf, name: &str) {
    let ende = Instant::now() + Duration::from_secs(30);
    while !ort.0.join(name).exists() {
        assert!(Instant::now() < ende, "{name} did not appear");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn starten(proz: &mut Probe) -> String {
    let n = proz.nachrichten.len();
    proz.ereignis(&json!({"art": "Starten", "kennung": gemeinsam::start_kennung(),
        "start": {"fassung": 1, "harness": "pi", "modell": "m", "route": "lokal-beispiel", "kunde": "k-beispiel", "arbeitsordner": "/tmp"}}));
    assert!(
        proz.warte(Duration::from_secs(10), |proz| proz.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "no Gestartet: {:?}",
        proz.ablehnungen
    );
    proz.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("id")
        .to_owned()
}

/// The entry of the session `id` in the last list, after a barrier.
fn eintrag(proz: &mut Probe, id: &str) -> Option<Value> {
    let zust = proz.zustand();
    assert!(zust.is_object());
    proz.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Sitzungsliste")
        .and_then(|m| m["sitzungen"].as_array().cloned())
        .and_then(|l| l.into_iter().find(|s| s["id"] == id))
}

fn warte_beendet(proz: &mut Probe, id: &str) -> Value {
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(s) = eintrag(proz, id)
            && s["zustand"] == "beendet"
        {
            return s;
        }
        assert!(Instant::now() < ende, "{id} did not end");
        proz.lesen(Duration::from_millis(20));
    }
}

/// The sum of every number of `dienst.gate.<id>`, `None` without the entry.
fn summe(z: &Value, id: &str) -> Option<u64> {
    let g = z["dienst"].get("gate")?.get(id)?;
    let zahlen = |v: &Value| {
        v.as_object()
            .map_or(0, |o| o.values().filter_map(Value::as_u64).sum::<u64>())
    };
    Some(zahlen(&g["zaehler"]) + zahlen(&g["verworfen"]))
}

fn argv(ort: &Wegwerf) -> Vec<String> {
    std::fs::read_to_string(ort.0.join("argv.txt"))
        .expect("argv")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn beenden(mut proz: Prozess) {
    proz.signal("TERM");
    assert_eq!(proz.warte_ende(Duration::from_secs(15)), Some(0));
}

#[test]
fn mit_schalter_sechs_argumente_0600_und_die_zaehler_in_zustand() {
    let ort = Wegwerf::neu("gate-mit");
    let proz = Prozess::starten(&ort, &lauf_start(&ort, Some(json!(true))));
    let mut ans = Probe::neu(&ort.socket(), false);
    let mut mit_rest = mit_lf(LESEN);
    mit_rest.extend_from_slice(b"rest nach dem Zeilenende");
    let zeilen = vec![
        mit_lf(AUSSERHALB),
        mit_lf(LESEN),
        mit_lf(FEHLER),
        mit_lf(NACH),
        // the harness of another session
        mit_lf(COPILOT),
        // the lines of the report of `lauf` (section 18) on this socket: no meaning here
        b"laeuft\n".to_vec(),
        b"69 lauf.harness_fehlt\n".to_vec(),
        // white space: not the canonical spelling
        mit_lf(&LESEN.replace(",\"grund\"", ", \"grund\"")),
        // a rest after the line end in the same write: the line counts (point 6)
        mit_rest,
    ];
    // 9 lines and 100 more: 100 are read in the window of the clock, which stands still in test mode; 9 are a flood
    spielen(&ort, &zeilen, 100, 3);
    let id = starten(&mut ans);
    warte_datei(&ort, "argv.txt");
    let ordner = ort.ordner().join(&id);
    let gate = ordner.join("gate.sock");
    let a = argv(&ort);
    assert_eq!(
        a[1..],
        [
            "--meldung".to_owned(),
            ordner.join("meldung.sock").to_string_lossy().into_owned(),
            "--gate-kanal".to_owned(),
            gate.to_string_lossy().into_owned(),
            ordner.join("start.json").to_string_lossy().into_owned()
        ],
        "{a:?}"
    );
    assert_eq!(a.len(), 6);
    let meta = std::fs::symlink_metadata(&gate).expect("the socket exists while the session runs");
    assert!(meta.file_type().is_socket());
    assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
    warte_datei(&ort, "gesendet");
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let z = ans.zustand();
        if summe(&z, &id) == Some(109) {
            break;
        }
        assert!(Instant::now() < ende, "not all counted: {}", z["dienst"]);
        ans.lesen(Duration::from_millis(20));
    }
    let z = ans.zustand();
    assert_eq!(
        z["dienst"]["gate"],
        json!({&id: {
            "zaehler": {
                "gate.nach gesehen - -": 92,
                "gate.vor abgelehnt gate.pfad_ausserhalb schreiben": 1,
                "gate.vor erlaubt - lesen": 2,
                "gate.vor fehler gate.eingabe -": 1,
            },
            "verworfen": {"flut": 9, "form": 4, "frist": 0, "fremd": 0},
            "zuletzt": 0,
        }})
    );
    // the session runs as before: no code, no reason, the same state
    let laufend = eintrag(&mut ans, &id).expect("entry");
    assert_eq!(laufend["zustand"], json!("laeuft"), "{laufend}");
    assert!(laufend.get("grund").is_none(), "{laufend}");
    assert!(laufend["code"].is_null(), "{laufend}");
    std::fs::write(ort.0.join("weiter"), "").expect("weiter");
    let res = warte_beendet(&mut ans, &id);
    // the code of the child, not 69 of the code line on the gate socket and not 70 of an invalid report
    assert_eq!(res["code"], json!(3), "{res}");
    assert!(res.get("grund").is_none(), "{res}");
    assert!(
        !ordner.exists(),
        "the folder with both sockets is removed at the end"
    );
    // the counters stay with the ended session
    let z = ans.zustand();
    assert_eq!(summe(&z, &id), Some(109), "{}", z["dienst"]);
    assert_eq!(z["dienst"]["kind"][&id]["code"], json!(3));
    beenden(proz);
}

#[test]
fn am_ende_der_sitzung_genau_eine_zeile_auf_stderr() {
    let ort = Wegwerf::neu("gate-ende");
    let proz = Prozess::starten(&ort, &lauf_start(&ort, Some(json!(true))));
    let mut ans = Probe::neu(&ort.socket(), false);
    spielen(&ort, &[mit_lf(NACH), b"x\n".to_vec()], 0, 0);
    let id = starten(&mut ans);
    warte_datei(&ort, "gesendet");
    let ende = Instant::now() + Duration::from_secs(20);
    while summe(&ans.zustand(), &id) != Some(2) {
        assert!(Instant::now() < ende, "not counted");
        ans.lesen(Duration::from_millis(20));
    }
    std::fs::write(ort.0.join("weiter"), "").expect("weiter");
    let res = warte_beendet(&mut ans, &id);
    assert_eq!(res["code"], json!(0), "{res}");
    // a second session with nothing on the channel
    spielen(&ort, &[], 0, 0);
    let zweite = starten(&mut ans);
    warte_datei(&ort, "gesendet");
    std::fs::write(ort.0.join("weiter"), "").expect("weiter");
    warte_beendet(&mut ans, &zweite);
    let zeilen: Vec<String> = proz
        .stderr_zeilen()
        .into_iter()
        .filter(|z| z.contains("gate"))
        .collect();
    assert_eq!(
        zeilen,
        [
            format!("wb-dienst: gate {id} angenommen 1 verworfen 1"),
            format!("wb-dienst: gate {zweite} angenommen 0 verworfen 0"),
        ]
    );
    beenden(proz);
}

#[test]
fn ohne_schalter_kein_socket_vier_argumente_kein_feld_keine_zeile() {
    for wert in [None, Some(json!(false))] {
        let ort = Wegwerf::neu("gate-ohne");
        let proz = Prozess::starten(&ort, &lauf_start(&ort, wert.clone()));
        let mut ans = Probe::neu(&ort.socket(), false);
        spielen(&ort, &[], 0, 0);
        let id = starten(&mut ans);
        warte_datei(&ort, "gesendet");
        let ordner = ort.ordner().join(&id);
        let a = argv(&ort);
        assert_eq!(a.len(), 4, "{wert:?}: {a:?}");
        assert_eq!(a[1], "--meldung");
        assert!(ordner.join("meldung.sock").exists());
        assert!(
            std::fs::symlink_metadata(ordner.join("gate.sock")).is_err(),
            "{wert:?}: no gate.sock"
        );
        let z = ans.zustand();
        assert!(
            z["dienst"].get("gate").is_none(),
            "{wert:?}: {}",
            z["dienst"]
        );
        std::fs::write(ort.0.join("weiter"), "").expect("weiter");
        warte_beendet(&mut ans, &id);
        let z = ans.zustand();
        assert!(z["dienst"].get("gate").is_none(), "{wert:?}");
        let stderr = proz.stderr_zeilen();
        assert!(
            !stderr.iter().any(|z| z.contains("gate")),
            "{wert:?}: {stderr:?}"
        );
        beenden(proz);
    }
}

#[test]
fn ein_anderer_wert_als_true_oder_false_ist_exitcode_2() {
    for wert in [json!(1), json!("true"), json!(null)] {
        let ort = Wegwerf::neu("gate-wert");
        let datei = gemeinsam::datei_schreiben(&ort, &lauf_start(&ort, Some(wert.clone())));
        let aus = Command::new(DIENST)
            .arg(&datei)
            .stdin(Stdio::null())
            .output()
            .expect("runs");
        assert_eq!(aus.status.code(), Some(2), "{wert}");
        let fehler = String::from_utf8_lossy(&aus.stderr);
        assert!(
            fehler.contains("lauf.gate_kanal muss true oder false sein"),
            "{wert}: {fehler}"
        );
        assert!(!ort.socket().exists(), "{wert}");
    }
}

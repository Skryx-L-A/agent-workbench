//! The visible cases of the contract (`rust/spec/gate/faelle/`): every probe of every case that runs without an account and
//! without a VM, against the built program. The cases are the source; this file holds no second list of expectations.
//!
//! Each probe checks the exit code, stdout and stderr byte for byte (or the pattern, or one of the exit codes) and the time
//! where the case names one. For every probe of every case the rule of G-16 holds as well: each line is ASCII, at most
//! 200 bytes and ends with `\n`, and no text of more than three characters from `cwd`, `toolArgs`, `tool_input` or
//! `eingabe` appears on stdout or stderr.
//!
//! Not run here, with the reason: probes with `plattform` `ubuntu-vm` or `windows-vm` (G-19, a fresh installation), the
//! cases of the shells (`huelle`: G-21, G-22; the shells come with their own build step) and G-20 (no file; copilot with an
//! account). G-23 is the run of this file on Linux and on Windows. `posix` probes run only outside Windows.
//!
//! `GATE_FAELLE` and `GATE_PROGRAMM` may name the case folder and the program, for a run of the built test on another
//! machine (the Windows VM of G-23); without them the folder of the workspace and the program of this build are used.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

/// The guard of a probe: a program that does not end by then is killed and the probe fails (no test hangs).
const WACHE: Duration = Duration::from_secs(20);

/// Held while a test of this file starts a child, and in a probe with `stderr_ohne_leser` until its read end of stderr is
/// closed. A child started by another test in between may hold a copy of that read end (on macOS for its whole run, on
/// Linux until its exec), and then the log line meets a reader after all. The same lock as in `programm.rs`.
static START: Mutex<()> = Mutex::new(());

fn ordner() -> PathBuf {
    std::env::var_os("GATE_FAELLE").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/gate/faelle"),
        PathBuf::from,
    )
}

fn programm() -> PathBuf {
    std::env::var_os("GATE_PROGRAMM").map_or_else(
        || PathBuf::from(env!("CARGO_BIN_EXE_wb-gate")),
        PathBuf::from,
    )
}

fn fall(name: &str) -> Value {
    let text =
        fs::read_to_string(ordner().join(format!("{name}.json"))).expect("case file is readable");
    serde_json::from_str(&text).expect("case file is JSON")
}

/// A fresh folder of this test run below the temporary folder of cargo.
fn arbeitsordner(name: &str) -> PathBuf {
    static NR: AtomicUsize = AtomicUsize::new(0);
    let basis = std::env::var_os("GATE_ARBEIT")
        .map_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")), PathBuf::from);
    let d = basis.join(format!(
        "gate-faelle-{}-{}-{name}",
        std::process::id(),
        NR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("work folder");
    d
}

/// The text of a path inside a JSON string (without the quotes).
fn json_text(p: &Path) -> String {
    let s = serde_json::to_string(&p.to_string_lossy()).expect("json");
    s[1..s.len() - 1].to_owned()
}

/// The bytes of `stdin` of a probe and whether stdin stays open.
fn eingabe(stdin: &Value) -> (Vec<u8>, bool) {
    if let Some(t) = stdin.get("text") {
        return (t.as_str().expect("text").as_bytes().to_vec(), false);
    }
    if let Some(h) = stdin.get("hex") {
        let h = h.as_str().expect("hex");
        let b = (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
            .collect();
        return (b, false);
    }
    if stdin.get("art").and_then(Value::as_str) == Some("offen") {
        return (
            stdin["vorne"].as_str().expect("vorne").as_bytes().to_vec(),
            true,
        );
    }
    let vorne = stdin["vorne"].as_str().expect("vorne").as_bytes();
    let fuell = stdin["fuell"].as_str().expect("fuell").as_bytes();
    let hinten = stdin["hinten"].as_str().expect("hinten").as_bytes();
    let laenge = usize::try_from(stdin["laenge"].as_u64().expect("laenge")).expect("length");
    let mut b = vorne.to_vec();
    while b.len() + hinten.len() < laenge {
        b.extend_from_slice(fuell);
    }
    b.truncate(laenge - hinten.len());
    b.extend_from_slice(hinten);
    assert_eq!(b.len(), laenge);
    (b, false)
}

/// The rules file of a probe: `None` without `--regeln`, otherwise its path, prepared as the case says.
fn regeln(r: &Value, arbeit: &Path) -> Option<PathBuf> {
    if r.is_null() {
        return None;
    }
    let pfad = arbeit.join("regeln.json");
    if let Some(t) = r.get("text") {
        fs::write(&pfad, t.as_str().expect("text")).expect("rules file");
        return Some(pfad);
    }
    match r["art"].as_str().expect("art") {
        "fehlt" => {}
        "ordner" => fs::create_dir(&pfad).expect("folder"),
        "fifo" => {
            let ok = {
                let _start = START.lock().unwrap_or_else(PoisonError::into_inner);
                Command::new("mkfifo")
                    .arg(&pfad)
                    .status()
                    .expect("mkfifo starts")
                    .success()
            };
            assert!(ok, "mkfifo");
        }
        andere => panic!("unknown kind of rules {andere}"),
    }
    Some(pfad)
}

/// The folder of a probe of `pruefen`: `null` is a folder that does not exist.
fn pruefordner(o: Option<&Value>, arbeit: &Path) -> PathBuf {
    let d = arbeit.join("ordner");
    let Some(o) = o else {
        return d;
    };
    if o.is_null() {
        return d;
    }
    fs::create_dir(&d).expect("folder");
    let gate = json_text(&programm());
    let fehlt = json_text(&arbeit.join("fehlt").join("wb-gate"));
    for (name, inhalt) in o.as_object().expect("files") {
        let inhalt = inhalt
            .as_str()
            .expect("content")
            .replace("{gate}", &gate)
            .replace("{fehlt}", &fehlt);
        fs::write(d.join(name), inhalt).expect("file");
    }
    d
}

struct Lauf {
    rc: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    dauer: Duration,
}

/// Runs the program. With `ohne_leser` the read end of stderr is closed before stdin is written, so the log line meets a
/// pipe without a reader (field `stderr_ohne_leser` of a probe, G-31).
fn starten(aufruf: &[String], stdin: Vec<u8>, offen: bool, ohne_leser: bool) -> Lauf {
    let start = Instant::now();
    let start_sperre = START.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kind = Command::new(programm())
        .args(aufruf)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("program starts");
    let mut ein = kind.stdin.take().expect("stdin");
    let (mut aus, fehler) = (
        kind.stdout.take().expect("stdout"),
        kind.stderr.take().expect("stderr"),
    );
    let fehler = if ohne_leser {
        drop(fehler);
        None
    } else {
        Some(fehler)
    };
    drop(start_sperre);
    let (tx, rx) = mpsc::channel();
    let schreiber = thread::spawn(move || {
        // The program may end before it read everything (too large): a broken pipe is no fault of the probe.
        let _ = ein.write_all(&stdin);
        if offen {
            let _ = rx.recv();
        }
        drop(ein);
    });
    let leser = thread::spawn(move || {
        let mut v = Vec::new();
        aus.read_to_end(&mut v).expect("stdout");
        v
    });
    let fehler_leser = thread::spawn(move || {
        let mut v = Vec::new();
        if let Some(mut f) = fehler {
            f.read_to_end(&mut v).expect("stderr");
        }
        v
    });
    let status = loop {
        if let Some(s) = kind.try_wait().expect("wait") {
            break Some(s);
        }
        if start.elapsed() > WACHE {
            let _ = kind.kill();
            let _ = kind.wait();
            break None;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let dauer = start.elapsed();
    let _ = tx.send(());
    schreiber.join().expect("writer");
    Lauf {
        rc: status.and_then(|s| s.code()),
        stdout: leser.join().expect("reader"),
        stderr: fehler_leser.join().expect("reader"),
        dauer,
    }
}

/// Every text of more than three characters in `w`, keys excluded (G-16).
fn texte(w: &Value, aus: &mut Vec<String>) {
    match w {
        Value::String(s) => {
            if s.chars().count() > 3 {
                aus.push(s.clone());
            }
        }
        Value::Array(a) => a.iter().for_each(|x| texte(x, aus)),
        Value::Object(o) => o.values().for_each(|x| texte(x, aus)),
        _ => {}
    }
}

/// The rule of G-16 for one probe: the lines and the texts of the input that must not appear. `hoechstens` is the bound of a
/// line: 200 bytes, or the field `zeile_hoechstens` of a case of `einrichtung` (section 13a.3, a line of fixed texts only).
fn g16(name: &str, stdin: &[u8], lauf: &Lauf, hoechstens: usize) {
    for (strom, bytes) in [("stdout", &lauf.stdout), ("stderr", &lauf.stderr)] {
        assert!(bytes.is_ascii(), "{name}: {strom} is ASCII");
        if !bytes.is_empty() {
            assert!(
                bytes.ends_with(b"\n"),
                "{name}: {strom} ends with a newline"
            );
        }
        for zeile in bytes.split_inclusive(|b| *b == b'\n') {
            assert!(
                zeile.len() <= hoechstens,
                "{name}: a line of {strom} has at most {hoechstens} bytes"
            );
        }
    }
    let Ok(Value::Object(o)) = serde_json::from_slice::<Value>(stdin) else {
        return;
    };
    let mut verboten = Vec::new();
    for feld in ["cwd", "toolArgs", "tool_input", "eingabe"] {
        if let Some(w) = o.get(feld) {
            texte(w, &mut verboten);
        }
    }
    let aus = format!(
        "{}{}",
        String::from_utf8_lossy(&lauf.stdout),
        String::from_utf8_lossy(&lauf.stderr)
    );
    for t in verboten {
        assert!(
            !aus.contains(&t),
            "{name}: the output holds a text of the input"
        );
    }
}

/// Runs every probe of the case `name` that runs here; returns the number of probes run.
fn laufen(name: &str) -> usize {
    let f = fall(name);
    assert!(f.get("huelle").is_none(), "{name} is a case of a shell");
    let hoechstens = f.get("zeile_hoechstens").map_or(200, |w| {
        usize::try_from(w.as_u64().expect("zeile_hoechstens")).expect("bound")
    });
    let mut gelaufen = 0;
    for p in f["proben"].as_array().expect("probes") {
        let pname = format!("{name}/{}", p["name"].as_str().expect("name"));
        match p["plattform"].as_str().expect("platform") {
            "beide" => {}
            "posix" if cfg!(unix) => {}
            "posix" | "ubuntu-vm" | "windows-vm" => continue,
            andere => panic!("{pname}: unknown platform {andere}"),
        }
        let arbeit = arbeitsordner(name);
        let regeln = regeln(&p["regeln"], &arbeit);
        let ordner = pruefordner(p.get("ordner"), &arbeit);
        let aufruf: Vec<String> = p["aufruf"]
            .as_array()
            .expect("call")
            .iter()
            .map(|a| {
                let a = a.as_str().expect("argument");
                match a {
                    "{regeln}" => regeln
                        .as_ref()
                        .expect("a rules file")
                        .to_string_lossy()
                        .into_owned(),
                    "{ordner}" => ordner.to_string_lossy().into_owned(),
                    _ => a.to_owned(),
                }
            })
            .collect();
        let (stdin, offen) = eingabe(&p["stdin"]);
        let ohne_leser = p
            .get("stderr_ohne_leser")
            .is_some_and(|w| w.as_bool().expect("stderr_ohne_leser"));
        let lauf = starten(&aufruf, stdin.clone(), offen, ohne_leser);
        let e = &p["erwartet"];
        match e.get("rc_eins_von") {
            Some(liste) => {
                let erlaubt: Vec<i64> = liste
                    .as_array()
                    .expect("list")
                    .iter()
                    .map(|x| x.as_i64().expect("rc"))
                    .collect();
                assert!(
                    lauf.rc.is_some_and(|rc| erlaubt.contains(&i64::from(rc))),
                    "{pname}: rc {:?}",
                    lauf.rc
                );
            }
            None => assert_eq!(lauf.rc.map(i64::from), e["rc"].as_i64(), "{pname}: rc"),
        }
        let stdout = String::from_utf8_lossy(&lauf.stdout);
        if let Some(s) = e.get("stdout") {
            assert_eq!(stdout, s.as_str().expect("stdout"), "{pname}: stdout");
        }
        if let Some(m) = e.get("stdout_muster") {
            let re = regex::Regex::new(m.as_str().expect("pattern")).expect("pattern");
            assert!(re.is_match(&stdout), "{pname}: stdout {stdout:?}");
        }
        if let Some(s) = e.get("stderr") {
            assert_eq!(
                String::from_utf8_lossy(&lauf.stderr),
                s.as_str().expect("stderr"),
                "{pname}: stderr"
            );
        }
        if let Some(ms) = p.get("hoechstens_ms") {
            let ms = ms.as_u64().expect("ms");
            assert!(
                lauf.dauer <= Duration::from_millis(ms),
                "{pname}: {:?} > {ms} ms",
                lauf.dauer
            );
        }
        g16(&pname, &stdin, &lauf, hoechstens);
        let _ = fs::remove_dir_all(&arbeit);
        gelaufen += 1;
    }
    gelaufen
}

macro_rules! faelle {
    ($($test:ident => $name:literal,)*) => {
        $(
            #[test]
            fn $test() {
                assert!(laufen($name) > 0, "{} ran no probe", $name);
            }
        )*

        /// Every case file is run by a test above, is a case of a shell or holds only VM probes: a new case file
        /// cannot stay unseen.
        #[test]
        fn jeder_fall_hat_einen_test() {
            let hier: BTreeSet<&str> = [$($name),*].into_iter().collect();
            for e in fs::read_dir(ordner()).expect("case folder") {
                let p = e.expect("entry").path();
                let name = p.file_stem().expect("name").to_string_lossy().into_owned();
                if hier.contains(name.as_str()) {
                    continue;
                }
                let f = fall(&name);
                let nur_vm = f["proben"].as_array().expect("probes").iter().all(|p| {
                    matches!(p["plattform"].as_str(), Some("ubuntu-vm" | "windows-vm"))
                });
                assert!(f.get("huelle").is_some() || nur_vm, "{name} has no test");
            }
        }
    };
}

faelle! {
    g34_einrichtung_je_stufe => "g-34",
    g35_gleich_auf_jeder_stufe => "g-35",
    g36_stufe_aus => "g-36",
    g37_unbekannte_stufe => "g-37",
    g38_unbekannter_harness => "g-38",
    g39_aufruf_einrichtung => "g-39",
    g40_feste_ziele => "g-40",
    g01_fassung_und_aufruf => "g-01",
    g02_copilot_erlaubt => "g-02",
    g03_copilot_pfad_ausserhalb => "g-03",
    g04_punkte => "g-04",
    g05_toolargs_als_text => "g-05",
    g06_namen_von_claude_code => "g-06",
    g07_unbekanntes_werkzeug => "g-07",
    g08_mcp => "g-08",
    g09_sperrliste => "g-09",
    g10_ungueltige_eingabe => "g-10",
    g11_groesse => "g-11",
    g12_regeln_kaputt => "g-12",
    g13_frist => "g-13",
    g14_nur_verschaerfen => "g-14",
    g15_format_wb => "g-15",
    g16_keine_pfade_und_inhalte => "g-16",
    g17_pruefbefehl_vollstaendig => "g-17",
    g18_pruefbefehl_unvollstaendig => "g-18",
    g24_zeile_copilot_erlaubt => "g-24",
    g25_zeile_copilot_abgelehnt => "g-25",
    g26_zeile_pi_abgelehnt => "g-26",
    g27_zeile_unbekanntes_werkzeug => "g-27",
    g28_zeile_mcp => "g-28",
    g29_zeile_fehler_wb => "g-29",
    g30_zeile_frist => "g-30",
    g31_zeile_stderr_ohne_leser => "g-31",
    g48_push_stufe => "g-48",
    g49_eigener_server => "g-49",
    g50_startoptionen_und_datenziele => "g-50",
}

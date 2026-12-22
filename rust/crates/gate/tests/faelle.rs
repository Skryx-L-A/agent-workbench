//! The visible cases of the contract (`rust/spec/gate/faelle/`): every probe of every case that runs without an account and
//! without a VM, against the built program. The cases are the source; this file holds no second list of expectations.
//!
//! Each probe checks the exit code, stdout and stderr byte for byte (or the pattern, or one of the exit codes) and the time
//! where the case names one. For every probe of every case the rule of G-16 holds as well: each line is ASCII, at most
//! 200 bytes and ends with `\n`, and no text of more than three characters from `cwd`, `toolArgs`, `tool_input` or
//! `eingabe` appears on stdout or stderr, nor in the bytes the stand-in of the report channel received.
//!
//! The report channel (contract, section 15.4.1): a probe with `kanal` gets a place below a short fresh folder of `/tmp` (the
//! bound of `sun_path`), prepared as the kind says. A socket that reads (`liest`) records the bytes of every connection; they
//! are compared with `erwartet.kanal`. The kind `rueckstau_voll` needs a listen backlog the standard library does not set: a
//! small `python3` script binds the socket with a backlog of 1 and fills it. With `mehr_als_ohne_hoechstens_ms` the same probe
//! runs once more without the pair `--melden <ort>`, and the probe with it may take at most that much longer. With
//! `erwartet.ort_unberuehrt` the place is checked after the probe: it is still as the test made it (G-54).
//!
//! The probes of the check command for pi and opencode (G-55, G-56) lay out an installation below their work folder (field
//! `einrichtung`): the real shell of `rust/huellen/`, changed only by `ersetze`, and a copy of the built program.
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

#[cfg(unix)]
use std::io::{BufRead, BufReader, ErrorKind};
#[cfg(unix)]
use std::os::unix::net::UnixListener;
#[cfg(unix)]
use std::process::Child;
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::sync::atomic::AtomicBool;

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

/// The places of a probe with `einrichtung` (section 7a): the shell and the configuration of opencode.
struct Orte {
    huelle: PathBuf,
    konfig: PathBuf,
}

/// The real shell of `harness` from `rust/huellen/`, next to the case folder.
fn echte_huelle(harness: &str) -> String {
    let pfad = ordner()
        .join("../../../huellen")
        .join(harness)
        .join("wb-gate.js");
    fs::read_to_string(pfad).expect("the shell is readable")
}

/// Lays out the installation of a probe with `einrichtung` below `arbeit`: the shell at its place, the gate two parts above
/// its folder (Unix) or in `bin` (Windows), and the configuration of opencode.
fn einrichtung(e: &Value, arbeit: &Path) -> Orte {
    let harness = e["harness"].as_str().expect("harness");
    let (huelle, gate) = if cfg!(windows) {
        (
            arbeit
                .join("lib")
                .join("gate")
                .join(harness)
                .join("wb-gate.js"),
            arbeit.join("bin").join("wb-gate.exe"),
        )
    } else {
        let lib = arbeit.join("usr").join("lib").join("werkbank");
        (
            lib.join("gate").join(harness).join("wb-gate.js"),
            lib.join("werkbank-gate"),
        )
    };
    fs::create_dir_all(huelle.parent().expect("folder of the shell")).expect("folder");
    fs::create_dir_all(gate.parent().expect("folder of the gate")).expect("folder");
    let h = &e["huelle"];
    if let Some(aus) = h.get("aus") {
        let mut text = echte_huelle(aus.as_str().expect("harness of the shell"));
        for paar in h
            .get("ersetze")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let alt = paar[0].as_str().expect("old");
            let neu = paar[1].as_str().expect("new");
            assert_eq!(text.matches(alt).count(), 1, "{alt} once in the shell");
            text = text.replace(alt, neu);
        }
        fs::write(&huelle, text).expect("shell");
    } else if !h.is_null() {
        match h["art"].as_str().expect("art") {
            "ordner" => fs::create_dir(&huelle).expect("folder"),
            "verweis" => {
                let echt = arbeit.join("echt.js");
                fs::write(&echt, echte_huelle(harness)).expect("shell");
                verweis(&echt, &huelle);
            }
            andere => panic!("unknown kind of shell {andere}"),
        }
    }
    match e["gate"].as_str().expect("gate") {
        "programm" => {
            // under the lock: a child forked meanwhile would hold the file open for writing, and its start would fail
            let _start = START.lock().unwrap_or_else(PoisonError::into_inner);
            fs::copy(programm(), &gate).expect("copy of the program");
        }
        "fehlt" => {}
        "ordner" => fs::create_dir(&gate).expect("folder"),
        "verweis" => verweis(&programm(), &gate),
        andere => panic!("unknown kind of gate {andere}"),
    }
    let konfig = arbeit.join("etc").join("opencode").join("opencode.json");
    let k = &e["konfig"];
    if !k.is_null() {
        fs::create_dir_all(konfig.parent().expect("folder")).expect("folder");
        let url = json_text(Path::new(&format!("file://{}", huelle.to_string_lossy())));
        let text = |k: &Value| {
            k["text"]
                .as_str()
                .expect("text")
                .replace("{huelle_url}", &url)
        };
        match k.get("art").and_then(Value::as_str) {
            None => fs::write(&konfig, text(k)).expect("configuration"),
            Some("verweis") => {
                let echt = arbeit.join("echt.json");
                fs::write(&echt, text(k)).expect("configuration");
                verweis(&echt, &konfig);
            }
            Some(andere) => panic!("unknown kind of configuration {andere}"),
        }
    }
    Orte { huelle, konfig }
}

/// A link at `ort` to `ziel` (Unix only; the probes with a link are `posix`).
fn verweis(ziel: &Path, ort: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(ziel, ort).expect("link");
    #[cfg(not(unix))]
    panic!(
        "a link in a probe that is not posix: {} {}",
        ziel.display(),
        ort.display()
    );
}

/// The folder of a probe of `pruefen`: `null` is a folder that does not exist. `kanal` replaces `{kanal}` in its files.
fn pruefordner(o: Option<&Value>, arbeit: &Path, kanal: &str) -> PathBuf {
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
    let kanal = json_text(Path::new(kanal));
    for (name, inhalt) in o.as_object().expect("files") {
        let inhalt = inhalt
            .as_str()
            .expect("content")
            .replace("{gate}", &gate)
            .replace("{fehlt}", &fehlt)
            .replace("{kanal}", &kanal);
        fs::write(d.join(name), inhalt).expect("file");
    }
    d
}

/// The place of the report channel of a probe and what stands there (field `kanal`, section 15.4.1).
struct Kanal {
    /// The value of `{kanal}`.
    ort: String,
    /// The short folder below `/tmp` that holds the place; removed at the end.
    #[cfg(unix)]
    ordner: Option<PathBuf>,
    /// The listening stand-in of the kinds `liest` and `liest_nie`.
    #[cfg(unix)]
    hoerer: Option<Hoerer>,
    /// The `python3` script that holds the full backlog (`rueckstau_voll`).
    #[cfg(unix)]
    rueckstau: Option<Child>,
}

/// A thread that accepts every connection; with `lesen` it reads each to its end and keeps the bytes, otherwise it holds the
/// connection open and never reads.
#[cfg(unix)]
struct Hoerer {
    halt: Arc<AtomicBool>,
    faden: thread::JoinHandle<Vec<Vec<u8>>>,
}

#[cfg(unix)]
impl Hoerer {
    fn starten(ort: &Path, lesen: bool) -> Hoerer {
        let hoerer = UnixListener::bind(ort).expect("socket of the stand-in");
        hoerer.set_nonblocking(true).expect("non-blocking");
        let halt = Arc::new(AtomicBool::new(false));
        let h = Arc::clone(&halt);
        let faden = thread::spawn(move || {
            let mut empfangen = Vec::new();
            let mut offen = Vec::new();
            loop {
                match hoerer.accept() {
                    Ok((mut s, _)) => {
                        s.set_nonblocking(false).expect("blocking");
                        if lesen {
                            // macOS refuses the option on a socket whose peer has already closed; the read then ends at once.
                            let _ = s.set_read_timeout(Some(WACHE));
                            let mut v = Vec::new();
                            s.read_to_end(&mut v).expect("bytes of the channel");
                            empfangen.push(v);
                        } else {
                            offen.push(s);
                        }
                    }
                    // Only an empty queue ends the thread after the program ended: a connection made before is still read.
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        if h.load(Ordering::SeqCst) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(1));
                    }
                    Err(e) => panic!("accept: {e}"),
                }
            }
            drop(offen);
            empfangen
        });
        Hoerer { halt, faden }
    }

    fn ende(self) -> Vec<Vec<u8>> {
        self.halt.store(true, Ordering::SeqCst);
        self.faden.join().expect("stand-in")
    }
}

/// Binds a socket with a backlog of 1 and connects until the backlog is full, then holds it until stdin ends.
#[cfg(unix)]
const RUECKSTAU: &str = concat!(
    "import socket, sys\n",
    "s = socket.socket(socket.AF_UNIX)\n",
    "s.bind(sys.argv[1])\n",
    "s.listen(1)\n",
    "k = []\n",
    "for _ in range(64):\n",
    "    c = socket.socket(socket.AF_UNIX)\n",
    "    c.setblocking(False)\n",
    "    try:\n",
    "        c.connect(sys.argv[1])\n",
    "    except OSError:\n",
    "        c.close()\n",
    "        break\n",
    "    k.append(c)\n",
    "print(\"voll\" if k else \"leer\", flush=True)\n",
    "sys.stdin.read()\n",
);

/// Prepares the place of `art` for a probe.
fn kanal(art: Option<&str>, arbeit: &Path) -> Option<Kanal> {
    let art = art?;
    #[cfg(not(unix))]
    {
        let _ = arbeit;
        assert_eq!(art, "fehlt", "only the kind fehlt runs outside Unix");
        Some(Kanal {
            ort: "/wb-gate-probe/fehlt/gate.sock".to_owned(),
        })
    }
    #[cfg(unix)]
    {
        static NR: AtomicUsize = AtomicUsize::new(0);
        let ordner = PathBuf::from(format!(
            "/tmp/wbg-{}-{}",
            std::process::id(),
            NR.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&ordner);
        fs::create_dir(&ordner).expect("folder of the channel");
        let ort = ordner.join("gate.sock");
        let text = ort.to_string_lossy().into_owned();
        assert!(text.len() <= 100, "the place has at most 100 bytes");
        let mut k = Kanal {
            ort: text,
            ordner: Some(ordner),
            hoerer: None,
            rueckstau: None,
        };
        match art {
            "fehlt" => {}
            "datei" => fs::write(&ort, "").expect("file"),
            "ordner" => fs::create_dir(&ort).expect("folder"),
            "fifo" => {
                let ok = Command::new("mkfifo")
                    .arg(&ort)
                    .status()
                    .expect("mkfifo starts")
                    .success();
                assert!(ok, "mkfifo");
            }
            "verweis_tot" => {
                std::os::unix::fs::symlink(arbeit.join("nirgends"), &ort).expect("symlink");
            }
            "ohne_hoerer" => drop(UnixListener::bind(&ort).expect("socket")),
            "rueckstau_voll" => {
                let mut c = Command::new("python3")
                    .args(["-I", "-c", RUECKSTAU])
                    .arg(&ort)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .expect("python3 starts");
                let mut zeile = String::new();
                BufReader::new(c.stdout.take().expect("stdout"))
                    .read_line(&mut zeile)
                    .expect("line of python3");
                assert_eq!(zeile, "voll\n", "the backlog is full");
                k.rueckstau = Some(c);
            }
            "liest_nie" => k.hoerer = Some(Hoerer::starten(&ort, false)),
            "liest" => k.hoerer = Some(Hoerer::starten(&ort, true)),
            andere => panic!("unknown kind of channel {andere}"),
        }
        Some(k)
    }
}

impl Kanal {
    /// Ends the stand-in and removes the place; returns the bytes of every connection of a stand-in that reads.
    #[cfg_attr(not(unix), allow(unused_mut))]
    fn ende(mut self) -> Vec<Vec<u8>> {
        #[cfg(unix)]
        let empfangen = self.hoerer.take().map(Hoerer::ende).unwrap_or_default();
        #[cfg(not(unix))]
        let empfangen = Vec::new();
        drop(self);
        empfangen
    }
}

/// The place goes away also when a probe fails before its end: no folder stays below `/tmp`.
impl Drop for Kanal {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            if let Some(mut c) = self.rueckstau.take() {
                drop(c.stdin.take());
                let _ = c.wait();
            }
            if let Some(o) = self.ordner.take() {
                let _ = fs::remove_dir_all(o);
            }
        }
    }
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
fn g16(name: &str, stdin: &[u8], lauf: &Lauf, kanal: &[Vec<u8>], hoechstens: usize) {
    let stroeme = [("stdout", &lauf.stdout), ("stderr", &lauf.stderr)]
        .into_iter()
        .chain(kanal.iter().map(|k| ("kanal", k)));
    for (strom, bytes) in stroeme {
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
    let mut aus = format!(
        "{}{}",
        String::from_utf8_lossy(&lauf.stdout),
        String::from_utf8_lossy(&lauf.stderr)
    );
    for k in kanal {
        aus.push_str(&String::from_utf8_lossy(k));
    }
    for t in verboten {
        assert!(
            !aus.contains(&t),
            "{name}: the output holds a text of the input"
        );
    }
}

/// `erwartet.ort_unberuehrt` (section 15.4.1): after the probe the place is as the test made it. A file keeps 0 bytes, a folder
/// stays empty, the target of a dead link is still missing, and a FIFO gives 0 bytes to a read that does not block. A program
/// that wrote to the place with `open` instead of `connect` fails here, though its exit code and output stay the same.
fn ort_unberuehrt(pname: &str, p: &Value, kanal: Option<&Kanal>, arbeit: &Path) {
    let Some(wert) = p["erwartet"].get("ort_unberuehrt") else {
        return;
    };
    assert_eq!(
        wert.as_bool(),
        Some(true),
        "{pname}: ort_unberuehrt is only true"
    );
    let art = p["kanal"].as_str().expect("kanal");
    let platz = kanal.expect("a place");
    #[cfg(not(unix))]
    panic!(
        "{pname}: ort_unberuehrt with {art} at {} and {} only on Unix",
        platz.ort,
        arbeit.display()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
        // O_NONBLOCK of the system: the standard library names no constant for it
        #[cfg(target_os = "linux")]
        const NICHT_BLOCKIEREND: i32 = 0o4000;
        #[cfg(not(target_os = "linux"))]
        const NICHT_BLOCKIEREND: i32 = 0x0004;
        let ort = Path::new(&platz.ort);
        match art {
            "datei" => {
                let meta = fs::symlink_metadata(ort).expect("the file");
                assert!(
                    meta.is_file() && meta.len() == 0,
                    "{pname}: the file has {} bytes",
                    meta.len()
                );
            }
            "ordner" => {
                let mut eintraege = fs::read_dir(ort).expect("the folder");
                assert!(
                    eintraege.next().is_none(),
                    "{pname}: the folder is not empty"
                );
            }
            "verweis_tot" => {
                let meta = fs::symlink_metadata(ort).expect("the link");
                assert!(meta.file_type().is_symlink(), "{pname}: the link is gone");
                assert!(
                    fs::symlink_metadata(arbeit.join("nirgends")).is_err(),
                    "{pname}: the target of the dead link exists"
                );
            }
            "fifo" => {
                let meta = fs::symlink_metadata(ort).expect("the fifo");
                assert!(meta.file_type().is_fifo(), "{pname}: the fifo is gone");
                let mut lesen = fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(NICHT_BLOCKIEREND)
                    .open(ort)
                    .expect("the read end of the fifo");
                let mut bytes = Vec::new();
                match lesen.read_to_end(&mut bytes) {
                    Ok(_) => {}
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                    Err(e) => panic!("{pname}: read of the fifo: {e}"),
                }
                assert!(
                    bytes.is_empty(),
                    "{pname}: the fifo gave {} bytes",
                    bytes.len()
                );
            }
            andere => panic!("{pname}: ort_unberuehrt with the kind {andere}"),
        }
    }
}

/// The bytes the stand-in received (`erwartet.kanal`), only and always with the kind `liest`.
fn kanal_erwartet(pname: &str, p: &Value, empfangen: &[Vec<u8>]) {
    let liest = p.get("kanal").and_then(Value::as_str) == Some("liest");
    let Some(soll) = p["erwartet"].get("kanal") else {
        assert!(!liest, "{pname}: kanal liest without erwartet.kanal");
        return;
    };
    assert!(liest, "{pname}: erwartet.kanal only with kanal liest");
    let soll: Vec<&[u8]> = soll
        .as_array()
        .expect("list")
        .iter()
        .map(|s| s.as_str().expect("text").as_bytes())
        .collect();
    let ist: Vec<&[u8]> = empfangen.iter().map(Vec::as_slice).collect();
    assert_eq!(ist, soll, "{pname}: kanal");
}

/// `mehr_als_ohne_hoechstens_ms`: the same exit code, and the run with the pair at most `ms` longer than the one without.
fn mehr_als_ohne(pname: &str, ms: u64, mit: &Lauf, ohne: &Lauf) {
    assert_eq!(ohne.rc, mit.rc, "{pname}: rc without the pair");
    assert!(
        mit.dauer <= ohne.dauer + Duration::from_millis(ms),
        "{pname}: {:?} with, {:?} without the pair",
        mit.dauer,
        ohne.dauer
    );
}

/// The call without the pair `--melden <ort>`.
fn ohne_paar(aufruf: &[String]) -> Vec<String> {
    let mut v = Vec::new();
    let mut i = aufruf.iter();
    while let Some(a) = i.next() {
        if a == "--melden" {
            i.next();
        } else {
            v.push(a.clone());
        }
    }
    v
}

/// The places a probe names in its call: the rules file, the folder, the installation (field `einrichtung`) and the place of
/// the report channel.
struct Stellen<'a> {
    regeln: Option<&'a Path>,
    ordner: &'a Path,
    orte: Option<&'a Orte>,
    kanal: Option<&'a str>,
}

impl Stellen<'_> {
    /// The argument `a` of the probe `pname` with its placeholder replaced: `{regeln}`, `{ordner}`, `{huelle}`, `{konfig}`
    /// and `{kanal}`; every other argument as it is.
    fn argument(&self, a: &str, pname: &str) -> String {
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let orte = || self.orte.expect("a probe with einrichtung");
        match a {
            "{regeln}" => text(self.regeln.expect("a rules file")),
            "{ordner}" => text(self.ordner),
            "{huelle}" => text(&orte().huelle),
            "{konfig}" => text(&orte().konfig),
            "{kanal}" => {
                let Some(ort) = self.kanal else {
                    panic!("{pname}: {{kanal}} without kanal");
                };
                ort.to_owned()
            }
            _ => a.to_owned(),
        }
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
        let kanal = kanal(p.get("kanal").map(|k| k.as_str().expect("kanal")), &arbeit);
        let ort = kanal.as_ref().map_or_else(String::new, |k| k.ort.clone());
        let ordner = pruefordner(p.get("ordner"), &arbeit, &ort);
        let orte = p.get("einrichtung").map(|e| einrichtung(e, &arbeit));
        let stellen = Stellen {
            regeln: regeln.as_deref(),
            ordner: &ordner,
            orte: orte.as_ref(),
            kanal: kanal.as_ref().map(|_| ort.as_str()),
        };
        let aufruf: Vec<String> = p["aufruf"]
            .as_array()
            .expect("call")
            .iter()
            .map(|a| stellen.argument(a.as_str().expect("argument"), &pname))
            .collect();
        let (stdin, offen) = eingabe(&p["stdin"]);
        let ohne_leser = p
            .get("stderr_ohne_leser")
            .is_some_and(|w| w.as_bool().expect("stderr_ohne_leser"));
        let lauf = starten(&aufruf, stdin.clone(), offen, ohne_leser);
        ort_unberuehrt(&pname, p, kanal.as_ref(), &arbeit);
        let empfangen = kanal.map(Kanal::ende).unwrap_or_default();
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
        // stdout is compared first; its message carries stderr, which names the result and time of each probe of a red
        // check (contract section 7, point 7), so an unexpected `gate.hook_wirkt_nicht` shows why the probe failed.
        let stderr = String::from_utf8_lossy(&lauf.stderr);
        if let Some(s) = e.get("stdout") {
            assert_eq!(
                stdout,
                s.as_str().expect("stdout"),
                "{pname}: stdout; stderr {stderr:?}"
            );
        }
        if let Some(m) = e.get("stdout_muster") {
            let re = regex::Regex::new(m.as_str().expect("pattern")).expect("pattern");
            assert!(
                re.is_match(&stdout),
                "{pname}: stdout {stdout:?}; stderr {stderr:?}"
            );
        }
        if let Some(s) = e.get("stderr") {
            assert_eq!(stderr, s.as_str().expect("stderr"), "{pname}: stderr");
        }
        if let Some(m) = e.get("stderr_muster") {
            let re = regex::Regex::new(m.as_str().expect("pattern")).expect("pattern");
            assert!(re.is_match(&stderr), "{pname}: stderr {stderr:?}");
        }
        if let Some(ms) = p.get("hoechstens_ms") {
            let ms = ms.as_u64().expect("ms");
            assert!(
                lauf.dauer <= Duration::from_millis(ms),
                "{pname}: {:?} > {ms} ms",
                lauf.dauer
            );
        }
        kanal_erwartet(&pname, p, &empfangen);
        if let Some(ms) = p.get("mehr_als_ohne_hoechstens_ms") {
            let ohne = ohne_paar(&aufruf);
            assert_ne!(ohne.len(), aufruf.len(), "{pname}: no pair --melden");
            let vergleich = starten(&ohne, stdin.clone(), offen, ohne_leser);
            mehr_als_ohne(&pname, ms.as_u64().expect("ms"), &lauf, &vergleich);
        }
        g16(&pname, &stdin, &lauf, &empfangen, hoechstens);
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
    g32_kanal_nimmt_nicht_an => "g-32",
    g33_kanal_erhaelt_die_zeile => "g-33",
    g48_push_stufe => "g-48",
    g49_eigener_server => "g-49",
    g50_startoptionen_und_datenziele => "g-50",
    g51_kanal_form_der_option => "g-51",
    g52_kanal_pruefbefehl => "g-52",
    g53_kanal_start => "g-53",
    g54_kanal_kein_socket => "g-54",
    g55_pruefbefehl_pi => "g-55",
    g56_pruefbefehl_opencode => "g-56",
}

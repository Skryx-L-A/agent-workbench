//! The cross test under Windows (contract 1, "Meldung an den Dienst", receipt; contract `dienst`, section 18): the real service
//! `wb-dienst.exe` runs as its own process and starts the real `werkbank-lauf.exe` with `--meldung` through its starter. `lauf`
//! fails before the starter, because the test makes none of the own files of the person below
//! `%ProgramData%\agent-workbench\lauf`; the case passes when the list of sessions of the service shows the code and the reason of
//! the line of `lauf`.
//!
//! Under Windows the service accepts the report connection only while the process lives. A `lauf` that ends at once after its
//! line can lose it; the receipt keeps `lauf` alive until the service has read the line. So this case is the counterpart on the
//! side of `lauf`: with the wait it passes, without the wait the reason is missing.
//!
//! Both programs lie next to this test program (copies in the VM). The case runs only with `--ignored`. `KREUZ_WIN_TMP` names a
//! short folder for the throw-away files (the path of a socket has at most 108 bytes); otherwise the folder of temporary files.
//! With `KREUZ_WIN_BEHALTEN` the throw-away folder stays, also when the case panics; its path goes to standard error.
//!
//! The service checks the work folder of `Starten` with the path rule of its system: under Windows a Windows path
//! (`start::Pfadform::Windows`); a POSIX path is refused as `start_pruefung`. So the work folder is a folder `projekt` in the
//! throw-away folder of the run.
//!
//! The environment of `lauf` is exactly `lauf.env` (contract `dienst`, section 21g): under Windows it must name the `SystemRoot` of
//! the system, else the service refuses every `Starten` with `dienst.systemroot`, and without it Winsock in `lauf` cannot load its
//! provider (10106). So `lauf.env` takes `SystemRoot` from the own environment of the test, as the check client does, and nothing
//! else of it. A second case starts without it and expects the refusal.

#![cfg(windows)]
#![allow(clippy::print_stderr)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The time limit of one read and of each wait of the case.
const FRIST: Duration = Duration::from_secs(30);

/// A program that lies next to this test program.
fn daneben(name: &str) -> PathBuf {
    let p = std::env::current_exe()
        .ok()
        .and_then(|t| t.parent().map(|o| o.join(name)));
    match p {
        Some(p) if p.is_file() => p,
        _ => panic!("NICHT GEMESSEN: {name} liegt nicht neben dem Testprogramm"),
    }
}

/// A path in the form of the start file of the service under Windows: without the drive, with `/` (as `win.unix_pfad` of the
/// outside tests of the service).
fn startform(p: &Path) -> String {
    let t = p.to_str().expect("path in UTF-8");
    let ohne = t.split_once(':').map_or(t, |(_, rest)| rest);
    ohne.replace('\\', "/")
}

/// The settings of the test world of `lauf` (as `tests/gemeinsam`, `EINST`).
const EINST: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{"host":"api.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":true,"pfade":[{"methode":"GET","pfad":"/copilot_internal/*"}]},{"host":"telemetry.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{"methode":"POST","pfad":"/telemetry"}]}]},{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// An own file (owner the own user, a protected list like mode 0600) with `inhalt`.
fn eigene_datei(pfad: &Path, inhalt: &[u8]) {
    let mut f = winsys::eigen_anlegen(pfad, winsys::Art::Datei)
        .unwrap_or_else(|e| panic!("{}: {e:?}", pfad.display()));
    std::io::Write::write_all(&mut f, inhalt).expect("write");
}

/// An own folder (like mode 0700).
fn eigener_ordner(pfad: &Path) {
    drop(
        winsys::eigen_anlegen(pfad, winsys::Art::Ordner)
            .unwrap_or_else(|e| panic!("{}: {e:?}", pfad.display())),
    );
}

/// `lauf.env` of the start file: the fixed names of the test world, with `mit_systemroot` also `SystemRoot` from the own
/// environment of the test (contract `dienst`, section 21g; as the check client), nothing else of that environment.
fn lauf_env(mit_systemroot: bool) -> Value {
    let mut env = json!({"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"});
    if mit_systemroot {
        let wert = std::env::var("SystemRoot").unwrap_or_else(|_| {
            panic!("NICHT GEMESSEN: SystemRoot fehlt in der Umgebung des Tests")
        });
        env["SystemRoot"] = Value::String(wert);
    }
    env
}

/// The throw-away folder of one run; removed with its content at the end.
struct Wegwerf(PathBuf);

impl Wegwerf {
    fn neu() -> Wegwerf {
        let basis =
            std::env::var_os("KREUZ_WIN_TMP").map_or_else(std::env::temp_dir, PathBuf::from);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let w = basis.join(format!("kw{}-{stempel:x}", std::process::id()));
        eigener_ordner(&w);
        Wegwerf(w)
    }
}

impl Drop for Wegwerf {
    // also on a panic: with `KREUZ_WIN_BEHALTEN` the folder stays for the trace, otherwise it is removed
    fn drop(&mut self) {
        if std::env::var_os("KREUZ_WIN_BEHALTEN").is_some() {
            eprintln!("kreuz_win: behalten {}", self.0.display());
        } else {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// The service as a process of its own; it ends with the case.
struct Dienst(Child);

impl Drop for Dienst {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A viewer that speaks the frames of the service (4 bytes of length, the kind, JSON; as in `tests/kreuz.rs`). It reads only
/// after a request that the service answers, because a time limit makes the stream of `winsys::UnixKlient` unusable.
struct Betrachter {
    strom: winsys::UnixKlient,
    puffer: Vec<u8>,
    nachrichten: Vec<Value>,
    ablehnungen: Vec<String>,
    zustaende: usize,
}

impl Betrachter {
    fn neu(socket: &Path) -> Betrachter {
        let ende = Instant::now() + FRIST;
        let strom = loop {
            match winsys::UnixKlient::verbinden(socket) {
                Ok(s) => break s,
                Err(e) => {
                    assert!(Instant::now() < ende, "connect: {e:?}");
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        };
        Betrachter {
            strom,
            puffer: Vec::new(),
            nachrichten: Vec::new(),
            ablehnungen: Vec::new(),
            zustaende: 0,
        }
    }

    fn rahmen(&mut self, art: u8, nutzlast: &[u8]) {
        let n = u32::try_from(nutzlast.len() + 1).expect("size");
        let mut r = n.to_be_bytes().to_vec();
        r.push(art);
        r.extend_from_slice(nutzlast);
        self.strom.schreiben(&r, FRIST).expect("write");
    }

    /// Reads once and takes every whole frame from the buffer.
    fn einmal_lesen(&mut self) {
        let mut stueck = vec![0_u8; 65536];
        let n = self.strom.lesen(&mut stueck, FRIST).expect("read");
        assert!(n > 0, "the service closed the connection");
        self.puffer.extend_from_slice(&stueck[..n]);
        while self.puffer.len() >= 5 {
            let n = u32::from_be_bytes([
                self.puffer[0],
                self.puffer[1],
                self.puffer[2],
                self.puffer[3],
            ]) as usize;
            if self.puffer.len() < 4 + n {
                break;
            }
            let art = self.puffer[4];
            let wert: Value = serde_json::from_slice(&self.puffer[5..4 + n]).unwrap_or(Value::Null);
            self.puffer.drain(..4 + n);
            match art {
                0x06 => self.nachrichten.push(wert),
                // a refusal with its reason and code (for `start_pruefung` the code of the stage of contract 1)
                0x07 => self.ablehnungen.push(format!(
                    "grund={} code={} text={}",
                    wert["grund"], wert["code"], wert["text"]
                )),
                0x12 => self.zustaende += 1,
                _ => {}
            }
        }
    }

    /// `Starten` of a cloud start without a customer (as `starten_cloud` in `tests/kreuz.rs`); the identifier of `Gestartet`.
    fn starten(&mut self, arbeit: &str) -> String {
        match self.starten_antwort(arbeit) {
            Ok(id) => id,
            Err(a) => panic!("NICHT GEMESSEN: Starten abgelehnt: {a}"),
        }
    }

    /// `Starten` as in [`Betrachter::starten`]: the identifier of `Gestartet`, or the first refusal that answers it.
    fn starten_antwort(&mut self, arbeit: &str) -> Result<String, String> {
        let (n, a) = (self.nachrichten.len(), self.ablehnungen.len());
        // a start identifier of its own (contract `dienst`, Nachtrag "Die Start-Kennung ist Pflicht"): 32 lower-case hex characters
        let kennung = format!("{:016x}{:016x}", std::process::id(), 1_u32);
        let e = json!({"art": "Starten", "kennung": kennung, "start": {
            "fassung": 1, "harness": "copilot", "modell": "claude-sonnet-5.5", "route": "cloud-beispiel",
            "kunde": null, "arbeitsordner": arbeit}});
        self.rahmen(0x01, e.to_string().as_bytes());
        loop {
            if let Some(id) = self.nachrichten[n..]
                .iter()
                .find(|m| m["art"] == "Gestartet")
                .and_then(|m| m["sitzung"].as_str())
            {
                return Ok(id.to_owned());
            }
            if let Some(ablehnung) = self.ablehnungen.get(a) {
                return Err(ablehnung.clone());
            }
            self.einmal_lesen();
        }
    }

    /// The entry of the session `id` in the last list, after a barrier: everything the service sent before its answer to
    /// `Zustand` is read.
    fn eintrag(&mut self, id: &str) -> Option<Value> {
        let vorher = self.zustaende;
        self.rahmen(0x12, b"");
        while self.zustaende <= vorher {
            self.einmal_lesen();
        }
        self.nachrichten
            .iter()
            .rev()
            .find(|m| m["art"] == "Sitzungsliste")
            .and_then(|m| m["sitzungen"].as_array())
            .and_then(|l| l.iter().find(|s| s["id"] == id).cloned())
    }
}

/// The service next to the test with the start file of the test world and `lauf.env` `env`, in the throw-away folder `w`: the
/// service, a viewer connected to its socket and the work folder in the form of a Windows path.
fn dienst_starten(
    w: &Wegwerf,
    dienst_exe: &Path,
    lauf_exe: &Path,
    env: &Value,
) -> (Dienst, Betrachter, String) {
    let ordner = w.0.join("o");
    eigener_ordner(&ordner);
    let socket = ordner.join("dienst.sock");
    assert!(
        socket.as_os_str().len() < 100,
        "NICHT GEMESSEN: der Pfad {} ist zu lang fuer einen Socket; KREUZ_WIN_TMP auf einen kurzen Ordner setzen",
        socket.display()
    );
    let einst = w.0.join("einst.json");
    eigene_datei(&einst, EINST.as_bytes());
    let start = json!({
        "socket": {"ordner": startform(&ordner)},
        "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
        "deflate": false,
        "pruefmodus": true,
        "anfang": {
            "personen": {"anna": {"art": "mensch", "rolle": "nutzer"}},
            "sitzungen": []
        },
        "lauf": {
            "programm": startform(lauf_exe),
            "env": env,
            "groesse": [40, 10],
            "einstellungen": startform(&einst),
        }
    });
    let startdatei = w.0.join("dienst.json");
    eigene_datei(&startdatei, start.to_string().as_bytes());
    let aus = std::fs::File::create(w.0.join("dienst.out")).expect("stdout of the service");
    let fehler = std::fs::File::create(w.0.join("dienst.err")).expect("stderr of the service");
    let d = Dienst(
        Command::new(dienst_exe)
            .arg(&startdatei)
            .current_dir(&w.0)
            .stdin(Stdio::null())
            .stdout(aus)
            .stderr(fehler)
            .spawn()
            .expect("the service starts"),
    );

    // the work folder in the form of a Windows path, in the own throw-away folder
    let arbeit = w.0.join("projekt");
    eigener_ordner(&arbeit);
    let arbeit = arbeit.to_str().expect("path in UTF-8").to_owned();
    assert!(
        winpfad::ist_windows_pfad(&arbeit),
        "NICHT GEMESSEN: der Arbeitsordner {arbeit} hat nicht die Form eines Windows-Pfads; KREUZ_WIN_TMP auf einen kurzen Ordner setzen"
    );

    let b = Betrachter::neu(&socket);
    (d, b, arbeit)
}

#[test]
#[ignore = "a case for the Windows VM with the real service next to the program; the block runs it with --ignored"]
fn vm_kreuz_fehlerzeile_kommt_mit_grund_an() {
    let dienst_exe = daneben("wb-dienst.exe");
    let lauf_exe = daneben("werkbank-lauf.exe");
    // the own files of the person must be missing, so that `lauf` ends in step 3; the test never removes them
    let ebene = winsys::programmdaten()
        .expect("ProgramData")
        .join("agent-workbench")
        .join("lauf");
    let belegt = std::fs::read_dir(&ebene).is_ok_and(|mut d| d.next().is_some());
    assert!(
        !belegt,
        "NICHT GEMESSEN: {} hat schon Eintraege",
        ebene.display()
    );

    let w = Wegwerf::neu();
    let (d, mut b, arbeit) = dienst_starten(&w, &dienst_exe, &lauf_exe, &lauf_env(true));
    let id = b.starten(&arbeit);
    let gestartet = Instant::now();
    let e = loop {
        if let Some(e) = b.eintrag(&id)
            && e["zustand"] == "beendet"
        {
            break e;
        }
        assert!(
            gestartet.elapsed() < FRIST * 2,
            "{id} did not end: {:?}",
            b.eintrag(&id)
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let dauer = gestartet.elapsed();
    eprintln!(
        "kreuz_win: code={} grund={} dauer_ms={}",
        e["code"],
        e["grund"],
        dauer.as_millis()
    );
    drop(b);
    drop(d);
    drop(w);

    let code = e["code"].as_u64().expect("the entry has a code");
    assert!((1..=255).contains(&code), "{e}");
    let grund = e["grund"].as_str();
    assert!(
        grund.is_some_and(|g| g.starts_with("lauf.") && g != "lauf.meldung_ungueltig"),
        "the line of lauf did not arrive: {e}"
    );
    // the line of a fault before the starter has its code from the table of `lauf` (`src/fehler.rs`)
    if grund == Some("lauf.konfig_fehlt") {
        assert_eq!(code, 78, "{e}");
    }
}

/// Red case of section 21g: without `SystemRoot` in `lauf.env` the service refuses `Starten` with `dienst.systemroot`, before the
/// child, its number and its folder; no session starts.
#[test]
#[ignore = "a case for the Windows VM with the real service next to the program; the block runs it with --ignored"]
fn vm_kreuz_ohne_systemroot_lehnt_der_dienst_ab() {
    let dienst_exe = daneben("wb-dienst.exe");
    let lauf_exe = daneben("werkbank-lauf.exe");
    let w = Wegwerf::neu();
    let (d, mut b, arbeit) = dienst_starten(&w, &dienst_exe, &lauf_exe, &lauf_env(false));
    let antwort = b.starten_antwort(&arbeit);
    eprintln!("kreuz_win: ohne_systemroot={antwort:?}");
    drop(b);
    drop(d);
    drop(w);
    assert_eq!(
        antwort,
        Err(r#"grund="dienst.systemroot" code="dienst.systemroot" text="SystemRoot fehlt oder weicht ab""#.to_owned()),
    );
}

//! The report channel of the gate inside a real enclosure (contract 1, "Meldekanal des Gate", point 6; contract `gate`, section
//! 15.3; contract `dienst`, section 22): the test plays the service with two listening sockets, `meldung.sock` and `gate.sock`,
//! in one folder, and runs the real `werkbank-lauf` with the real `bwrap` and the real `wb-gate`.
//!
//! - With `--gate-kanal`, a program inside the enclosure calls `wb-gate pruefe --format copilot --ereignis start --melden
//!   /run/brain/gate.sock`, and the service gets exactly the line `gate.start`.
//! - Without the option there is no `/run/brain/gate.sock`.
//! - In both cases neither `meldung.sock` nor its folder is visible inside.
//! - The generated policy of copilot passes `wb-gate pruefen --harness copilot --ordner <ordner> --melden
//!   /run/brain/gate.sock` with rc 0, and not without `--melden`.
//!
//! - End to end: the real `wb-dienst` with `lauf.gate_kanal` `true` makes `gate.sock` (0600) in the folder of the session and
//!   starts the real `werkbank-lauf` with `--gate-kanal`; inside, the real gate reports the line of an allowed `read` of
//!   `pi` (the input of G-15; the session runs `pi`, the service counts only lines of the harness of the session, and
//!   `--ereignis start` exists only in the format `copilot`), and the service counts it in `Zustand`. With the switch `false` there is no `gate.sock`, no `/run/brain/gate.sock` and no counter.
//!
//! The program inside is the harness `pi` of the test world, replaced by a shell script: it answers the pre-run of `pi`
//! with the mark of the shell and runs the probes otherwise. `cargo test -p lauf` builds no program of the packages `gate`
//! and `dienst`; the test takes `wb-gate` (`wb-dienst`) next to the test program, else where `LAUF_TEST_GATE`
//! (`LAUF_TEST_DIENST`) names it, else it builds it once in an own target folder (as `vorbau` does for
//! `einschluss-weiter`). A failed build ends the test red; nothing is skipped.

#![cfg(all(feature = "pruefbau", target_os = "linux"))]
#![allow(clippy::print_stderr)]

mod gemeinsam;
mod vorbau;

use std::io::{Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gemeinsam::{Gesperrt, Welt, datei, kopie};
use serde_json::{Value, json};

/// How long the service of the test waits for a connection or the end of one: a guard against a hang, not an expected
/// time (see `tests/meldung.rs`: the disk of a busy build machine set 16.6 s before).
const FRIST: Duration = Duration::from_secs(60);

/// The line of `gate.start` on the channel (contract `gate`, section 15.1 and 15.3, case G-53).
const GATE_START: &str = "{\"aktionsname\":\"gate.start\",\"ergebnis\":\"gesehen\",\"fassung\":1,\"grund\":null,\"harness\":\"copilot\",\"werkzeug\":null,\"werkzeugklasse\":null}\n";

/// The program `wb-gate` of this build (see the head of the file).
fn gate_programm() -> PathBuf {
    static GEBAUT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    programm("gate", "wb-gate", "LAUF_TEST_GATE", &GEBAUT)
}

/// The program `wb-dienst` of this build (see the head of the file).
fn dienst_programm() -> PathBuf {
    static GEBAUT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    programm("dienst", "wb-dienst", "LAUF_TEST_DIENST", &GEBAUT)
}

/// The program `name` of the package `paket`: next to the test program, else where `umgebung` names it, else built once.
fn programm(
    paket: &str,
    name: &str,
    umgebung: &str,
    gebaut: &OnceLock<Result<PathBuf, String>>,
) -> PathBuf {
    let ziel = Path::new(gemeinsam::LAUF).parent().expect("target");
    let neben = ziel.join(name);
    if neben.is_file() {
        return neben;
    }
    if let Some(p) = std::env::var_os(umgebung) {
        let p = PathBuf::from(p);
        assert!(p.is_file(), "build {name} first: {}", p.display());
        return p;
    }
    match gebaut.get_or_init(|| bauen(ziel, paket, name)) {
        Ok(p) => p.clone(),
        Err(grund) => panic!("build {name}: {grund}"),
    }
}

/// Builds `name` of `paket` in `<target>/vorbau-<paket>`, next to the folder of the profile in `ziel`, `--locked` and
/// `--offline`.
fn bauen(ziel: &Path, paket: &str, name: &str) -> Result<PathBuf, String> {
    let eigenes = ziel
        .parent()
        .ok_or_else(|| format!("no target folder above {}", ziel.display()))?
        .join(format!("vorbau-{paket}"));
    let kiste = std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
    let manifest = kiste.join("../../Cargo.toml");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let aus = Command::new(cargo)
        .args([
            "build",
            "--locked",
            "--offline",
            "-p",
            paket,
            "--bin",
            name,
            "--manifest-path",
        ])
        .arg(&manifest)
        .env("CARGO_TARGET_DIR", &eigenes)
        .output()
        .map_err(|e| format!("cargo does not start: {e}"))?;
    if !aus.status.success() {
        return Err(format!(
            "cargo build ended with {}: {}",
            aus.status,
            String::from_utf8_lossy(&aus.stderr)
        ));
    }
    let p = eigenes.join("debug").join(name);
    if p.is_file() {
        Ok(p)
    } else {
        Err(format!("cargo build left no program at {}", p.display()))
    }
}

/// Whether `bwrap` may make a user namespace on this host; without it the case is red, never skipped.
fn bwrap_geht() -> bool {
    Command::new("/usr/bin/bwrap")
        .args([
            "--unshare-user",
            "--unshare-net",
            "--ro-bind",
            "/",
            "/",
            "--",
            "/usr/bin/true",
        ])
        .env_clear()
        .gesperrt_status()
        .is_ok_and(|s| s.success())
}

/// One listening socket of the service of the test, read on its own thread: every connection until the first end of the
/// guard, the bytes of all of them in order.
struct Hoerer {
    pfad: PathBuf,
    faden: std::thread::JoinHandle<Vec<u8>>,
}

impl Hoerer {
    fn neu(pfad: PathBuf, verbindungen: usize) -> Hoerer {
        let hoerer = UnixListener::bind(&pfad).expect("bind");
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600)).expect("mode");
        hoerer.set_nonblocking(true).expect("non-blocking");
        let faden = std::thread::spawn(move || {
            let ende = Instant::now() + FRIST;
            let mut alles = Vec::new();
            let mut gezaehlt = 0;
            while gezaehlt < verbindungen && Instant::now() < ende {
                match hoerer.accept() {
                    Ok((mut s, _)) => {
                        gezaehlt += 1;
                        s.set_nonblocking(false).expect("blocking");
                        s.set_read_timeout(Some(FRIST)).expect("limit");
                        let _ = s.read_to_end(&mut alles);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Err(e) => panic!("accept: {e}"),
                }
            }
            alles
        });
        Hoerer { pfad, faden }
    }

    fn text(&self) -> String {
        self.pfad.to_string_lossy().into_owned()
    }
}

/// The harness `pi` of the world as a shell script: the pre-run gets the mark of the shell; the start reports what it sees
/// and, when the channel is there, runs the real gate with `--melden`.
fn harness_schreiben(w: &Welt, gate: &Path, dienst: &Path, meldung: &Path) {
    let skript = format!(
        "#!/bin/sh\n\
         case \" $* \" in *' --list-models '*) echo \"wb-gate: geladen $(head -c 32 /dev/fd/8)\" >&2; exit 0;; esac\n\
         if [ -S /run/brain/gate.sock ]; then echo 'gast gate.sock da'; else echo 'gast gate.sock fehlt'; fi\n\
         for p in /run/brain/meldung.sock '{m}' '{d}'; do if [ -e \"$p\" ]; then echo \"sichtbar $p\"; fi; done\n\
         ls -A /run/brain | sed 's/^/eintrag /'\n\
         if [ -S /run/brain/gate.sock ]; then\n\
           echo '{{}}' | '{g}' pruefe --format copilot --ereignis start --melden /run/brain/gate.sock > /dev/null 2>&1\n\
           echo \"gate rc $?\"\n\
         fi\n\
         exit 0\n",
        m = meldung.display(),
        d = dienst.display(),
        g = gate.display(),
    );
    datei(&w.bin.join("pi"), skript.as_bytes(), 0o755);
}

/// A world with the real `bwrap`, the real forwarder and the real gate program in the program folder; returns the world,
/// the folder of the service and the copy of the gate.
fn welt() -> (Welt, PathBuf, PathBuf) {
    assert!(
        bwrap_geht(),
        "bwrap cannot make a user namespace on this host"
    );
    let mut w = Welt::neu();
    w.bwrap = None;
    kopie(
        &vorbau::weiter(gemeinsam::LAUF).to_string_lossy(),
        &w.bin.join("einschluss-weiter"),
    );
    let gate = w.bin.join("wb-gate-echt");
    kopie(&gate_programm().to_string_lossy(), &gate);
    let dienst = w.wurzel.join("d");
    std::fs::create_dir(&dienst).expect("folder");
    std::fs::set_permissions(&dienst, std::fs::Permissions::from_mode(0o700)).expect("mode");
    (w, dienst, gate)
}

#[test]
fn inside_the_enclosure_the_gate_reports_gate_start_to_the_channel_and_only_with_the_option() {
    // with the channel
    let (w, dienst, gate) = welt();
    let meldung = Hoerer::neu(dienst.join("meldung.sock"), 1);
    let kanal = Hoerer::neu(dienst.join("gate.sock"), 1);
    let mut args = vec![
        "--meldung".to_owned(),
        meldung.text(),
        "--gate-kanal".to_owned(),
        kanal.text(),
    ];
    args.extend(w.lokal());
    harness_schreiben(&w, &gate, &dienst, &meldung.pfad);
    let lauf = w.lauf(&args, &[]);
    assert_eq!(lauf.exit(), Some(0), "stderr {}", lauf.stderr());
    let aus = lauf.stdout();
    assert!(aus.contains("gast gate.sock da\n"), "{aus}");
    assert!(aus.contains("eintrag gate.sock\n"), "{aus}");
    assert!(aus.contains("gate rc 0\n"), "{aus}");
    assert!(!aus.contains("sichtbar"), "{aus}");
    assert!(!aus.contains("eintrag meldung.sock"), "{aus}");
    let empfangen = kanal.faden.join().expect("channel thread");
    assert_eq!(String::from_utf8_lossy(&empfangen), GATE_START);
    let _ = meldung.faden.join();

    // without the channel: the same start with the report only
    let (w, dienst, gate) = welt();
    let meldung = Hoerer::neu(dienst.join("meldung.sock"), 1);
    // a socket at the place of the channel that nobody names: nothing may connect to it
    let still = UnixListener::bind(dienst.join("gate.sock")).expect("bind");
    still.set_nonblocking(true).expect("non-blocking");
    let mut args = vec!["--meldung".to_owned(), meldung.text()];
    args.extend(w.lokal());
    harness_schreiben(&w, &gate, &dienst, &meldung.pfad);
    let lauf = w.lauf(&args, &[]);
    assert_eq!(lauf.exit(), Some(0), "stderr {}", lauf.stderr());
    let aus = lauf.stdout();
    assert!(aus.contains("gast gate.sock fehlt\n"), "{aus}");
    assert!(!aus.contains("eintrag gate.sock"), "{aus}");
    assert!(!aus.contains("gate rc"), "{aus}");
    assert!(!aus.contains("sichtbar"), "{aus}");
    assert!(matches!(still.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock));
    let _ = meldung.faden.join();
}

/// The check command of the gate (contract `gate`, section 7 with `--melden`) on a folder that holds only `policy`; its
/// exit code and standard output.
fn pruefen(policy: &str, melden: Option<&str>) -> (Option<i32>, String) {
    let w = Welt::neu();
    let ordner = w.wurzel.join("policy.d");
    std::fs::create_dir(&ordner).expect("folder");
    datei(&ordner.join("wb-gate.json"), policy.as_bytes(), 0o644);
    let mut c = Command::new(gate_programm());
    c.args(["pruefen", "--harness", "copilot", "--ordner"])
        .arg(&ordner)
        .env_clear();
    if let Some(ort) = melden {
        c.args(["--melden", ort]);
    }
    let aus = c.gesperrt_output().expect("wb-gate");
    (
        aus.status.code(),
        String::from_utf8_lossy(&aus.stdout).into_owned(),
    )
}

/// Contract 1, "Meldekanal des Gate", point 6: the generated policy of copilot passes the check command with `--melden
/// /run/brain/gate.sock` and fails without it; the template passes only without it. The probes of the check command start
/// `exec` of the entries; the program of the installation (`/usr/lib/werkbank/werkbank-gate`) is not on a test host, so
/// both texts name the program of this build there and are otherwise byte for byte those of `lauf::gate`.
#[test]
fn the_generated_policy_passes_the_check_of_the_gate_only_with_melden() {
    let programm = gate_programm().to_string_lossy().into_owned();
    let echt = |text: &str| text.replace(lauf::gate::PROGRAMM, &programm);
    let mit = echt(&lauf::gate::copilot_policy_mit_kanal());
    let vorlage = echt(lauf::gate::COPILOT_POLICY_VORLAGE);
    assert_eq!(mit.matches(&programm).count(), 3);
    let gut = "vollstaendig: sessionStart, preToolUse, postToolUse\n";
    let ort = einschluss::GAST_GATE_SOCKET;
    assert_eq!(pruefen(&mit, Some(ort)), (Some(0), gut.to_owned()));
    let (rc, aus) = pruefen(&mit, None);
    assert_eq!(rc, Some(1), "{aus}");
    assert!(aus.contains("gate.hook_fehlt"), "{aus}");
    // another place than the one of the entries is no pass either
    let (rc, aus) = pruefen(&mit, Some("/run/brain/anders.sock"));
    assert_eq!(rc, Some(1), "{aus}");
    // the template of the installation, the counter probe: it passes without --melden and not with it
    assert_eq!(pruefen(&vorlage, None), (Some(0), gut.to_owned()));
    let (rc, aus) = pruefen(&vorlage, Some(ort));
    assert_eq!(rc, Some(1), "{aus}");
}

/// A viewer of the service (frames as in `tests/kreuz.rs`): it sends events and reads lists, refusals and states.
struct Betrachter {
    strom: UnixStream,
    puffer: Vec<u8>,
    nachrichten: Vec<Value>,
    ablehnungen: Vec<String>,
    zustaende: Vec<Value>,
}

impl Betrachter {
    fn neu(socket: &Path) -> Betrachter {
        let ende = Instant::now() + FRIST;
        let strom = loop {
            match UnixStream::connect(socket) {
                Ok(s) => break s,
                Err(e) => {
                    assert!(Instant::now() < ende, "connect {}: {e}", socket.display());
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        };
        strom
            .set_read_timeout(Some(Duration::from_millis(20)))
            .expect("timeout");
        Betrachter {
            strom,
            puffer: Vec::new(),
            nachrichten: Vec::new(),
            ablehnungen: Vec::new(),
            zustaende: Vec::new(),
        }
    }

    fn rahmen(&mut self, art: u8, nutzlast: &[u8]) {
        let n = u32::try_from(nutzlast.len() + 1).expect("size");
        let mut r = n.to_be_bytes().to_vec();
        r.push(art);
        r.extend_from_slice(nutzlast);
        self.strom.write_all(&r).expect("write");
    }

    fn lesen(&mut self, dauer: Duration) {
        let ende = Instant::now() + dauer;
        let mut stueck = vec![0_u8; 65536];
        while Instant::now() < ende {
            match self.strom.read(&mut stueck) {
                Ok(0) => return,
                Ok(n) => self.puffer.extend_from_slice(&stueck[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return,
            }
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
                let wert: Value =
                    serde_json::from_slice(&self.puffer[5..4 + n]).unwrap_or(Value::Null);
                self.puffer.drain(..4 + n);
                match art {
                    0x06 => self.nachrichten.push(wert),
                    0x07 => self
                        .ablehnungen
                        .push(wert["grund"].as_str().unwrap_or("").to_owned()),
                    0x12 => self.zustaende.push(wert),
                    _ => {}
                }
            }
        }
    }

    /// `Zustand`: a barrier and the state of the service.
    fn zustand(&mut self) -> Value {
        let vorher = self.zustaende.len();
        self.rahmen(0x12, b"");
        let ende = Instant::now() + FRIST;
        while self.zustaende.len() <= vorher {
            assert!(Instant::now() < ende, "no answer to Zustand");
            self.lesen(Duration::from_millis(20));
        }
        self.zustaende.last().cloned().unwrap_or(Value::Null)
    }

    /// The entry of the session `id` in the last list, after a barrier.
    fn eintrag(&mut self, id: &str) -> Option<Value> {
        self.zustand();
        self.nachrichten
            .iter()
            .rev()
            .find(|m| m["art"] == "Sitzungsliste")
            .and_then(|m| m["sitzungen"].as_array().cloned())
            .and_then(|l| l.into_iter().find(|s| s["id"] == id))
    }

    /// `Starten` with the local start of the world (`pi` on `lokal-beispiel`); the identifier of `Gestartet`.
    fn starten(&mut self, w: &Welt) -> String {
        let arbeit = w.wurzel.join("home/beispiel/projekt");
        let n = self.nachrichten.len();
        let kennung = format!("{:016x}{:016x}", std::process::id(), n);
        let e = json!({"art": "Starten", "kennung": kennung, "start": {
            "fassung": 1, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-beispiel",
            "kunde": "k-beispiel", "arbeitsordner": arbeit.to_string_lossy()}});
        self.rahmen(0x01, e.to_string().as_bytes());
        let ende = Instant::now() + FRIST;
        loop {
            if let Some(id) = self.nachrichten[n..]
                .iter()
                .find(|m| m["art"] == "Gestartet")
                .and_then(|m| m["sitzung"].as_str())
            {
                return id.to_owned();
            }
            assert!(
                Instant::now() < ende,
                "no Gestartet: {:?}",
                self.ablehnungen
            );
            self.lesen(Duration::from_millis(20));
        }
    }

    /// Waits until the session `id` has ended; its entry.
    fn beendet(&mut self, id: &str) -> Value {
        let ende = Instant::now() + FRIST;
        loop {
            if let Some(e) = self.eintrag(id)
                && e["zustand"] == "beendet"
            {
                return e;
            }
            assert!(Instant::now() < ende, "{id} did not end");
            self.lesen(Duration::from_millis(50));
        }
    }
}

/// The harness `pi` for the service case: it writes what it sees into `bericht` in the working folder (the one folder the
/// enclosure lets it write and the test read), runs the real gate when the channel is there, and waits for `weiter`.
fn harness_mit_warten(w: &Welt, gate: &Path) -> PathBuf {
    let arbeit = w.wurzel.join("home/beispiel/projekt");
    std::fs::create_dir_all(&arbeit).expect("folder");
    let skript = format!(
        "#!/bin/sh\n\
         case \" $* \" in *' --list-models '*) echo \"wb-gate: geladen $(head -c 32 /dev/fd/8)\" >&2; exit 0;; esac\n\
         a='{a}'\n\
         {{\n\
           if [ -S /run/brain/gate.sock ]; then echo 'gast gate.sock da'; else echo 'gast gate.sock fehlt'; fi\n\
           ls -A /run/brain | sed 's/^/eintrag /'\n\
           if [ -S /run/brain/gate.sock ]; then\n\
             echo '{{\"fassung\":1,\"harness\":\"pi\",\"werkzeug\":\"read\",\"eingabe\":{{\"path\":\"/home/beispiel/projekt/a.txt\"}},\"cwd\":\"/home/beispiel/projekt\"}}' | '{g}' pruefe --format wb --ereignis vor --melden /run/brain/gate.sock > /dev/null 2>&1\n\
             echo \"gate rc $?\"\n\
           fi\n\
         }} > \"$a/bericht.neu\"\n\
         mv \"$a/bericht.neu\" \"$a/bericht\"\n\
         i=0; while [ ! -e \"$a/weiter\" ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done\n\
         exit 0\n",
        a = arbeit.display(),
        g = gate.display(),
    );
    datei(&w.bin.join("pi"), skript.as_bytes(), 0o755);
    arbeit
}

/// The process of the real service. Its drop ends it also when the test is red before `dienst_beenden`: `Welt::drop`
/// does not see it, because neither its program nor its first argument lies under `bin` of the world (as `Dienst` in
/// `kreuz.rs`, there a thread of the test process).
struct DienstKind(Option<std::process::Child>);

impl DienstKind {
    /// Ends the service with SIGTERM and waits for it; after `FRIST` with SIGKILL. A second call does nothing.
    fn beenden(&mut self) {
        let Some(mut kind) = self.0.take() else {
            return;
        };
        if let Some(pid) = rustix::process::Pid::from_raw(i32::try_from(kind.id()).unwrap_or(0)) {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        }
        let ende = Instant::now() + FRIST;
        while !matches!(kind.try_wait(), Ok(Some(_))) && Instant::now() < ende {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = kind.kill();
        let _ = kind.wait();
    }
}

impl Drop for DienstKind {
    fn drop(&mut self) {
        self.beenden();
    }
}

/// The real service, its program the `werkbank-lauf` of the world; the process and the folder of its sockets. The
/// caller binds the process after the world, so that it drops first.
fn dienst_starten(w: &Welt, gate_kanal: bool) -> (DienstKind, PathBuf) {
    let ordner = w.wurzel.join("o");
    std::fs::create_dir(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let start = json!({
        "socket": {"ordner": ordner.to_string_lossy()},
        "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
        "deflate": false,
        "pruefmodus": true,
        "anfang": {
            "personen": {"anna": {"art": "mensch", "rolle": "nutzer"}},
            "sitzungen": []
        },
        "lauf": {
            "programm": w.bin.join("werkbank-lauf").to_string_lossy(),
            "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"},
            "groesse": [40, 10],
            "einstellungen": w.einstellungen.to_string_lossy(),
            "gate_kanal": gate_kanal,
        }
    });
    let pfad = w.wurzel.join("dienst-start.json");
    datei(&pfad, start.to_string().as_bytes(), 0o600);
    let stderr = std::fs::File::create(w.wurzel.join("dienst.stderr")).expect("stderr file");
    let kind = gemeinsam::ohne_fremde_deskriptoren(&dienst_programm())
        .arg(&pfad)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr)
        .gesperrt_spawn()
        .expect("wb-dienst starts");
    (DienstKind(Some(kind)), ordner)
}

/// Ends the service with SIGTERM and waits for it; then every process of the world.
fn dienst_beenden(w: &Welt, mut kind: DienstKind) {
    kind.beenden();
    gemeinsam::prozesse_unter_beenden(&w.wurzel);
}

fn warte_datei(pfad: &Path, w: &Welt) {
    let ende = Instant::now() + FRIST;
    while !pfad.exists() {
        assert!(
            Instant::now() < ende,
            "{} did not appear; service: {}",
            pfad.display(),
            std::fs::read_to_string(w.wurzel.join("dienst.stderr")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Block C end to end (contract `dienst`, section 22; contract 1, "Meldekanal des Gate"; contract `gate`, section 15.3):
/// the real service, the real `werkbank-lauf`, the real `bwrap` and the real gate. With `lauf.gate_kanal` the service makes
/// `gate.sock` with mode 0600 in the folder of the session, the enclosure shows it read-only at `/run/brain/gate.sock`, the
/// gate reports an allowed `read` of `pi` there (format `wb`, input of G-15), and the service counts the line in
/// `Zustand`. With the switch `false` (the counter probe) there is no `gate.sock`, nothing at `/run/brain/gate.sock`, and
/// no counter.
#[test]
fn end_to_end_the_service_counts_a_gate_line_from_the_enclosure_only_with_the_switch() {
    // with the switch
    let (w, _dienst, gate) = welt();
    // the settings, the default and the configuration of a valid local start (as in `kreuz.rs`); the harness comes after
    let _ = w.lokal();
    let arbeit = harness_mit_warten(&w, &gate);
    let (kind, ordner) = dienst_starten(&w, true);
    let mut b = Betrachter::neu(&ordner.join("dienst.sock"));
    let id = b.starten(&w);
    warte_datei(&arbeit.join("bericht"), &w);
    let sock = ordner.join(&id).join("gate.sock");
    let meta = std::fs::symlink_metadata(&sock).expect("gate.sock exists while the session runs");
    assert!(meta.file_type().is_socket());
    assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
    let bericht = std::fs::read_to_string(arbeit.join("bericht")).expect("report");
    assert!(bericht.contains("gast gate.sock da\n"), "{bericht}");
    assert!(bericht.contains("eintrag gate.sock\n"), "{bericht}");
    assert!(bericht.contains("gate rc 0\n"), "{bericht}");
    assert!(!bericht.contains("eintrag meldung.sock"), "{bericht}");
    let ende = Instant::now() + FRIST;
    let gezaehlt = loop {
        let z = b.zustand();
        let g = z["dienst"]["gate"][&id].clone();
        if g["zaehler"].as_object().is_some_and(|o| !o.is_empty()) {
            break g;
        }
        assert!(Instant::now() < ende, "not counted: {}", z["dienst"]);
        b.lesen(Duration::from_millis(20));
    };
    assert_eq!(
        gezaehlt["zaehler"],
        json!({"gate.vor erlaubt - lesen": 1}),
        "{gezaehlt}"
    );
    assert_eq!(
        gezaehlt["verworfen"],
        json!({"flut": 0, "form": 0, "frist": 0, "fremd": 0}),
        "{gezaehlt}"
    );
    datei(&arbeit.join("weiter"), b"", 0o644);
    let res = b.beendet(&id);
    assert_eq!(res["code"], json!(0), "{res}");
    dienst_beenden(&w, kind);

    // without the switch: the same start
    let (w, _dienst, gate) = welt();
    // the settings, the default and the configuration of a valid local start (as in `kreuz.rs`); the harness comes after
    let _ = w.lokal();
    let arbeit = harness_mit_warten(&w, &gate);
    let (kind, ordner) = dienst_starten(&w, false);
    let mut b = Betrachter::neu(&ordner.join("dienst.sock"));
    let id = b.starten(&w);
    warte_datei(&arbeit.join("bericht"), &w);
    assert!(
        std::fs::symlink_metadata(ordner.join(&id).join("gate.sock")).is_err(),
        "no gate.sock without the switch"
    );
    let bericht = std::fs::read_to_string(arbeit.join("bericht")).expect("report");
    assert!(bericht.contains("gast gate.sock fehlt\n"), "{bericht}");
    assert!(!bericht.contains("eintrag gate.sock"), "{bericht}");
    assert!(!bericht.contains("gate rc"), "{bericht}");
    let z = b.zustand();
    assert!(z["dienst"].get("gate").is_none(), "{}", z["dienst"]);
    datei(&arbeit.join("weiter"), b"", 0o644);
    let res = b.beendet(&id);
    assert_eq!(res["code"], json!(0), "{res}");
    let z = b.zustand();
    assert!(z["dienst"].get("gate").is_none(), "{}", z["dienst"]);
    dienst_beenden(&w, kind);
}

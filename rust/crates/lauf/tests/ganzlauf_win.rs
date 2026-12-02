//! The run of the whole program under Windows (point 24 of the test list of steps 5 to 6b): the built `werkbank-lauf` with an own
//! start file and the three files of the person below `%ProgramData%\agent-workbench\lauf\<own SID>` (`lauf.json`, `vorgabe.json`,
//! `einschluss.json`, owner the administrators, the person the one reader), the working folder below a project root. A valid start
//! ends with 69 `lauf.einschluss_fehlt` only after step 6b, in all four variants: without flags, with `--meldung`, with `--worker`
//! and a list (a local model server of the test on `127.0.0.1`), with both. Evidence: the list of marks names the final path of
//! the working folder (5b ran), with `--meldung` exactly the line `69 lauf.einschluss_fehlt` arrives, no PID file and no child.
//! Counter probes: a missing working folder ends with 65 (steps 0 to 4b passed), a missing enclosure file and a working folder
//! outside the roots end with 69.
//!
//! The files of the person need an elevated token (the program then runs elevated as well, with the same user SID). Without one,
//! or when one of the three files is there already (the test never writes over them), the test says `NICHT GEMESSEN` on stderr.

#![cfg(windows)]
#![allow(clippy::print_stderr)]

use std::io::{BufRead, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_werkbank-lauf");

/// The program under test: `werkbank-lauf.exe` next to this test program when it lies there (a copy of the build in the VM,
/// where the folder of the build does not exist), otherwise the program of the build.
fn programm() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|t| t.parent().map(|o| o.join("werkbank-lauf.exe")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(BIN))
}

/// The time limit of one run of the program and of the listener of the report.
const FRIST: Duration = Duration::from_secs(60);

fn text(p: &Path) -> &str {
    p.to_str().expect("path in UTF-8")
}

/// A path as a JSON text, without the quotes.
fn json(p: &Path) -> String {
    text(p).replace('\\', "\\\\")
}

fn erhoeht() -> bool {
    Command::new("whoami")
        .arg("/groups")
        .output()
        .ok()
        .and_then(|a| String::from_utf8(a.stdout).ok())
        .is_some_and(|t| t.contains("S-1-16-12288") || t.contains("S-1-16-16384"))
}

fn icacls(pfad: &Path, args: &[&str]) {
    let st = Command::new("icacls")
        .arg(pfad)
        .args(args)
        .stdout(Stdio::null())
        .status()
        .expect("icacls");
    assert!(st.success(), "icacls {args:?}");
}

/// Owner `BUILTIN\Administrators`, a protected list: full access for the administrators and `SYSTEM`, read for `sid`.
fn verwaltet_schreiben(pfad: &Path, inhalt: &str, sid: &str) {
    std::fs::write(pfad, inhalt).expect("file of the person");
    icacls(pfad, &["/setowner", "*S-1-5-32-544"]);
    let leser = format!("*{sid}:R");
    icacls(
        pfad,
        &[
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:F",
            "*S-1-5-18:F",
            &leser,
        ],
    );
}

/// The folder of the person `lauf\<SID>` as the program expects it (`winsys::verwaltet_oeffnen` with `Art::Ordner`): owner
/// `BUILTIN\Administrators`, a protected list without the entries handed down from `%ProgramData%`, full access for the
/// administrators and `SYSTEM`, read and traverse for `sid`.
fn verwaltet_ordner(pfad: &Path, sid: &str) {
    icacls(pfad, &["/setowner", "*S-1-5-32-544"]);
    let leser = format!("*{sid}:(RX)");
    icacls(
        pfad,
        &[
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(F)",
            "*S-1-5-18:(F)",
            &leser,
        ],
    );
}

/// When the code `code` of the run `name` is not `soll`: the answers of `winsys::verwaltet_oeffnen` for the folder of the person
/// and for `lauf.json` on stderr with `GEMESSEN`, as the program opens them in step 3, so a wrong code shows its cause.
fn bei_abweichung(name: &str, code: Option<i32>, soll: i32, ordner: &Path, sid: &str) {
    if code == Some(soll) {
        return;
    }
    let leser = winsys::Sid::aus_text(sid).expect("own SID");
    eprintln!(
        "ganzlauf {name}: GEMESSEN rc={code:?} statt {soll}; verwaltet_oeffnen(Ordner {}) = {:?}; verwaltet_oeffnen(lauf.json) = {:?}",
        ordner.display(),
        winsys::verwaltet_oeffnen(ordner, winsys::Art::Ordner, &leser).map(drop),
        winsys::verwaltet_oeffnen(&ordner.join("lauf.json"), winsys::Art::Datei, &leser).map(drop)
    );
}

/// The throw-away folder of the test below the folder of temporary files by its long final path, removed at the end.
struct Wegwerf(PathBuf);

impl Wegwerf {
    fn neu() -> Wegwerf {
        let tmp = std::env::temp_dir();
        let tmp = text(&tmp).trim_end_matches('\\').to_owned();
        let griff = winsys::ordner_oeffnen(Path::new(&tmp)).expect("temp folder");
        let lang = winsys::kanonisch(&griff).expect("final path");
        let lang = lang.strip_prefix(r"\\?\").expect("prefix");
        let p = PathBuf::from(lang).join(format!("lauf-ganzlauf-{}", std::process::id()));
        drop(winsys::eigen_anlegen(&p, winsys::Art::Ordner).expect("own folder"));
        Wegwerf(p)
    }

    fn ordner(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::create_dir_all(&p).expect("folder");
        p
    }

    fn eigen(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        drop(winsys::eigen_anlegen(&p, winsys::Art::Ordner).expect("own folder"));
        p
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the test made below `%ProgramData%`: folders (deepest last) and files, removed again at the end.
#[derive(Default)]
struct Gemacht {
    ordner: Vec<PathBuf>,
    dateien: Vec<PathBuf>,
}

impl Drop for Gemacht {
    fn drop(&mut self) {
        for d in &self.dateien {
            let _ = std::fs::remove_file(d);
        }
        for o in self.ordner.iter().rev() {
            let _ = std::fs::remove_dir(o);
        }
    }
}

/// A local model server of the test on `127.0.0.1`: `GET /v1/models` names `qwen3:8b`, `GET /api/tags` gives it `completion`.
/// Its thread ends with the test program.
fn modellserver() -> u16 {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("model server");
    let port = hoerer.local_addr().expect("port").port();
    std::thread::spawn(move || {
        for verbindung in hoerer.incoming() {
            let Ok(mut v) = verbindung else { continue };
            let _ = v.set_read_timeout(Some(Duration::from_secs(5)));
            let mut kopf = Vec::new();
            let mut b = [0u8; 1];
            while !kopf.ends_with(b"\r\n\r\n") && kopf.len() < 8192 {
                match v.read(&mut b) {
                    Ok(1) => kopf.push(b[0]),
                    _ => break,
                }
            }
            let kopf = String::from_utf8_lossy(&kopf);
            let koerper = if kopf.starts_with("GET /v1/models ") {
                r#"{"object":"list","data":[{"id":"qwen3:8b","object":"model"}]}"#
            } else if kopf.starts_with("GET /api/tags ") {
                r#"{"models":[{"name":"qwen3:8b","capabilities":["completion"]}]}"#
            } else {
                "{}"
            };
            let _ = write!(
                v,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{koerper}",
                koerper.len()
            );
        }
    });
    port
}

/// The listener of the report, a PowerShell of the test: an `AF_UNIX` socket through `System.Net.Sockets` with an end point of its
/// own (Windows PowerShell 5.1 has no `UnixDomainSocketEndPoint`). It binds `-Sockel`, writes `bereit`, takes one connection,
/// reads it to its end and writes the bytes to `-Aus`.
const MELDE_PS1: &str = r"param([string]$Sockel, [string]$Aus)
$ErrorActionPreference = 'Stop'
$cs = 'using System;
using System.Net;
using System.Net.Sockets;
using System.Text;
public class UnixEndpunkt : EndPoint {
    private readonly string pfad;
    public UnixEndpunkt(string p) { pfad = p; }
    public override AddressFamily AddressFamily { get { return (AddressFamily)1; } }
    public override SocketAddress Serialize() {
        byte[] b = Encoding.UTF8.GetBytes(pfad);
        SocketAddress a = new SocketAddress((AddressFamily)1, 110);
        for (int i = 0; i < b.Length; i++) { a[2 + i] = b[i]; }
        return a;
    }
    public override EndPoint Create(SocketAddress a) { return new UnixEndpunkt(pfad); }
}'
Add-Type -TypeDefinition $cs
$s = New-Object System.Net.Sockets.Socket([System.Net.Sockets.AddressFamily]1, [System.Net.Sockets.SocketType]::Stream, [System.Net.Sockets.ProtocolType]::Unspecified)
$s.Bind((New-Object UnixEndpunkt($Sockel)))
$s.Listen(1)
[Console]::Out.WriteLine('bereit')
[Console]::Out.Flush()
if (-not $s.Poll(60000000, [System.Net.Sockets.SelectMode]::SelectRead)) { [Console]::Out.WriteLine('frist'); exit 2 }
$c = $s.Accept()
$c.ReceiveTimeout = 30000
$puffer = New-Object byte[] 256
$daten = New-Object System.IO.MemoryStream
while ($true) { $n = $c.Receive($puffer); if ($n -le 0) { break }; $daten.Write($puffer, 0, $n) }
[System.IO.File]::WriteAllBytes($Aus, $daten.ToArray())
$c.Close()
$s.Close()
exit 0
";

/// Starts the listener of the report at `sockel` and waits for `bereit`.
fn melde_hoerer(w: &Wegwerf, sockel: &Path, aus: &Path) -> std::process::Child {
    let skript = w.0.join("melde.ps1");
    std::fs::write(&skript, MELDE_PS1).expect("script of the listener");
    let mut kind = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&skript)
        .arg("-Sockel")
        .arg(sockel)
        .arg("-Aus")
        .arg(aus)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("powershell");
    let mut zeilen = std::io::BufReader::new(kind.stdout.take().expect("stdout")).lines();
    let bereit = zeilen
        .by_ref()
        .map_while(Result::ok)
        .any(|z| z.trim() == "bereit");
    if !bereit {
        let mut fehler = String::new();
        if let Some(mut e) = kind.stderr.take() {
            let _ = e.read_to_string(&mut fehler);
        }
        panic!("the listener of the report did not start: {fehler}");
    }
    kind
}

/// Waits for `kind` at most [`FRIST`] and ends it after that (an own child of the test).
fn warten(kind: &mut std::process::Child) -> std::process::ExitStatus {
    let ende = Instant::now() + FRIST;
    loop {
        if let Some(st) = kind.try_wait().expect("wait") {
            return st;
        }
        if Instant::now() >= ende {
            let _ = kind.kill();
            panic!("no end within {FRIST:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// One run of `werkbank-lauf` with `args` and the start file `start`, with an environment without TLS variables (step 0).
fn starten(args: &[&str], start: &Path) -> (Option<i32>, String) {
    let mut kind = Command::new(programm())
        .args(args)
        .arg(start)
        .env_clear()
        .env(
            "SystemRoot",
            std::env::var_os("SystemRoot").unwrap_or_default(),
        )
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("werkbank-lauf");
    let mut fehler = String::new();
    kind.stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut fehler)
        .expect("stderr in UTF-8");
    let st = warten(&mut kind);
    (st.code(), fehler)
}

/// Valid settings of contract 2 whose local route `lokal-beispiel` has the model server of the test as its target.
fn einstellungen(port: u16) -> String {
    format!(
        concat!(
            r#"{{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":["#,
            r#"{{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:{port}/v1","#,
            r#""modell":"qwen3:8b","netzziele":[]}}],"#,
            r#""kunden":[{{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}}],"#,
            r#""kundendaten_an_cloud":{{"vorgabe":"nie","freigaben":[]}}}}"#
        ),
        port = port
    )
}

/// The own configuration of the person with every folder below the folder of the test `w`.
fn konfig(w: &Path, einst: &Path, zustand: &Path, programm: &Path) -> String {
    let d = json(&w.join("daten"));
    let p = json(programm);
    format!(
        concat!(
            r#"{{"fassung":1,"einstellungen":"{e}","vault":"{d}\\vault","#,
            r#""protokoll":"{d}\\protokoll","zustand":"{z}","laufzeit":"{d}\\laufzeit","sitzungen":"{d}\\sitzungen","#,
            r#""gespraeche":"{d}\\gespraeche","heim":"{h}","path":"C:\\Windows\\System32","#,
            r#""programme":{{"rangkern":"{p}\\rangkern.exe","modellweg":"{p}\\modellweg.exe","kind":"{p}\\kind.exe","#,
            r#""such_mcp":"{p}\\such-mcp.exe","weiter":"{p}\\weiter.exe"}},"harness":{{"pi":"{p}\\pi\\cli.js"}},"#,
            r#""programmordner":["{p}"],"schluessel":{{"lokal-beispiel":"{d}\\k\\lokal"}},"ca_zulassung":"offen"}}"#
        ),
        e = json(einst),
        d = d,
        z = json(zustand),
        h = json(w),
        p = p
    )
}

fn einschluss(wurzel: &Path, programm: &Path) -> String {
    format!(
        r#"{{"fassung":1,"projektwurzeln":["{}"],"programmordner":["{}"],"shell":"powershell"}}"#,
        json(wurzel),
        json(programm)
    )
}

/// An own start file `name` in the folder `ordner` for the working folder `arbeit`.
fn startdatei(ordner: &Path, name: &str, arbeit: &Path) -> PathBuf {
    let p = ordner.join(name);
    let mut d = winsys::eigen_anlegen(&p, winsys::Art::Datei).expect("own start file");
    write!(
        d,
        r#"{{"fassung":1,"sitzung":"s-1","harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"{}"}}"#,
        json(arbeit)
    )
    .expect("write the start file");
    p
}

#[test]
#[allow(clippy::too_many_lines)]
fn ein_gueltiger_start_endet_erst_nach_6b_mit_69() {
    let sid = winsys::eigene_sid().expect("own SID").text();
    let programmdaten = winsys::programmdaten().expect("ProgramData");
    let ordner = programmdaten
        .join("agent-workbench")
        .join("lauf")
        .join(&sid);
    let dateien = ["lauf.json", "vorgabe.json", "einschluss.json"].map(|n| ordner.join(n));
    if !erhoeht() {
        eprintln!(
            "ganzlauf: NICHT GEMESSEN, das Token ist nicht erhoeht; die drei Dateien unter %ProgramData% braucht ein Lauf als \
             erhoehter Administrator"
        );
        return;
    }
    if let Some(d) = dateien
        .iter()
        .find(|d| std::fs::symlink_metadata(d).is_ok())
    {
        eprintln!(
            "ganzlauf: NICHT GEMESSEN, {} besteht schon; der Test schreibt nicht darueber",
            d.display()
        );
        return;
    }
    let mut gemacht = Gemacht::default();
    for p in [
        programmdaten.join("agent-workbench"),
        programmdaten.join("agent-workbench").join("lauf"),
        ordner.clone(),
    ] {
        if std::fs::symlink_metadata(&p).is_err() {
            std::fs::create_dir(&p).expect("folder of the person");
            gemacht.ordner.push(p);
        }
    }
    // the folder of the person with the list the program checks, only when the test made it
    if gemacht.ordner.last() == Some(&ordner) {
        verwaltet_ordner(&ordner, &sid);
    }
    let w = Wegwerf::neu();
    let wurzel = w.ordner("wurzel");
    let arbeit = w.ordner(r"wurzel\arbeit");
    let aussen = w.ordner("aussen");
    let programm = w.ordner("programm");
    let zustand = w.eigen("zustand");
    let start = w.ordner("start");
    let sock = w.eigen("sock");
    let einst = w.ordner("daten").join("einstellungen.json");
    let port = modellserver();
    std::fs::write(&einst, einstellungen(port)).expect("settings");
    gemacht.dateien.extend(dateien.iter().cloned());
    verwaltet_schreiben(
        &dateien[0],
        &konfig(&w.0, &einst, &zustand, &programm),
        &sid,
    );
    verwaltet_schreiben(&dateien[1], &einstellungen(port), &sid);
    verwaltet_schreiben(&dateien[2], &einschluss(&wurzel, &programm), &sid);

    let soll = "69 lauf.einschluss_fehlt\n";
    let zeile = lauf::fehler::Fehler::EinschlussFehlt.zeile();
    let sockel = sock.join("m.sock");
    let sockel_text = text(&sockel).to_owned();
    for (n, (name, args)) in [
        ("ohne", vec![]),
        ("meldung", vec!["--meldung", sockel_text.as_str()]),
        ("worker", vec!["--worker"]),
        (
            "meldung-worker",
            vec!["--meldung", sockel_text.as_str(), "--worker"],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let s = startdatei(&start, &format!("{n}-{name}.json"), &arbeit);
        let mit_meldung = args.contains(&"--meldung");
        let aus = w.0.join(format!("{n}-meldung.txt"));
        let mut hoerer = mit_meldung.then(|| melde_hoerer(&w, &sockel, &aus));
        let (code, fehler) = starten(&args, &s);
        eprintln!("ganzlauf {name}: GEMESSEN rc={code:?} stderr={fehler:?}");
        bei_abweichung(name, code, 69, &ordner, &sid);
        assert_eq!(code, Some(69), "{name}: {fehler}");
        assert_eq!(fehler, zeile, "{name}");
        if let Some(h) = hoerer.as_mut() {
            assert!(warten(h).success(), "{name}: the listener");
            let angekommen = std::fs::read_to_string(&aus).expect("the line of the report");
            eprintln!("ganzlauf {name}: GEMESSEN Meldung {angekommen:?}");
            assert_eq!(angekommen, soll, "{name}");
            let _ = std::fs::remove_file(&sockel);
        }
        // 5b ran: the list names the final path of the working folder
        let marken =
            std::fs::read_to_string(zustand.join("ordnermarken.json")).expect("the list of marks");
        assert!(marken.contains(&json(&arbeit)), "{name}: {marken}");
        // no child: no PID file next to the start file
        for pid in ["suche.pid", "modellweg.pid"] {
            assert!(
                std::fs::symlink_metadata(start.join(pid)).is_err(),
                "{name}: {pid}"
            );
        }
    }

    // counter probes
    let fehlt = startdatei(&start, "fehlt.json", &w.0.join(r"wurzel\fehlt"));
    let (code, fehler) = starten(&[], &fehlt);
    eprintln!("ganzlauf gegenprobe-ordner-fehlt: GEMESSEN rc={code:?} stderr={fehler:?}");
    bei_abweichung("gegenprobe-ordner-fehlt", code, 65, &ordner, &sid);
    assert_eq!(code, Some(65), "{fehler}");
    assert_eq!(fehler, lauf::fehler::Fehler::OrdnerFehlt.zeile());
    let draussen = startdatei(&start, "aussen.json", &aussen);
    let (code, fehler) = starten(&[], &draussen);
    eprintln!("ganzlauf gegenprobe-ausserhalb: GEMESSEN rc={code:?} stderr={fehler:?}");
    bei_abweichung("gegenprobe-ausserhalb", code, 69, &ordner, &sid);
    assert_eq!(code, Some(69), "{fehler}");
    assert_eq!(fehler, zeile);
    std::fs::remove_file(&dateien[2]).expect("remove the enclosure file");
    let ohne = startdatei(&start, "ohne-einschluss.json", &arbeit);
    let (code, fehler) = starten(&[], &ohne);
    eprintln!("ganzlauf gegenprobe-ohne-einschluss: GEMESSEN rc={code:?} stderr={fehler:?}");
    bei_abweichung("gegenprobe-ohne-einschluss", code, 69, &ordner, &sid);
    assert_eq!(code, Some(69), "{fehler}");
    assert_eq!(fehler, zeile);
    drop(gemacht);
    eprintln!("ganzlauf: GEMESSEN vier Varianten und drei Gegenproben");
}

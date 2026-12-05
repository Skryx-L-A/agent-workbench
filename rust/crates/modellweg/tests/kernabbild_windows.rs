//! Step 1 of `modellweg.exe` under Windows (contract 8, section 17a.2; contract windows-einschluss, point "Kernabbild unter
//! Windows"; decision of the orchestrator, 01.12.2026, E5). Case: without the key `LocalDumps\modellweg.exe` the start ends with
//! exit 5 and the reason `kernabbild.localdumps_fehlt`, before the call, the key file and the port. Counter probes: `DumpCount` 1
//! ends with `kernabbild.localdumps_wert`, `DumpCount` as `REG_SZ` with `kernabbild.localdumps_typ`; `DumpCount` 0 as
//! `REG_DWORD` lets the same call reach the ready line with its port.
//!
//! The test writes the key below `HKEY_LOCAL_MACHINE` and needs an elevated account; it runs in the Windows VM only, never on a
//! machine of a person. It first measures the account (`whoami /groups`, the label of the integrity level): in an account that is
//! measurably not elevated it touches no key, writes `NICHT GEMESSEN, braucht ein erhoehtes Konto` to stderr and ends without red;
//! when the account cannot be measured it is red. In an elevated account it always runs in full and a missing right later is red.
//! At the end the key is set back to the state found before.

#![cfg(windows)]
// the measured lines of the VM block go to stderr of the test
#![allow(clippy::print_stderr)]

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The key of the program below `HKLM`, in the form of `reg.exe`.
fn schluessel() -> String {
    format!(r"HKLM\{}", winsys::localdumps_schluessel("modellweg.exe"))
}

/// `reg.exe` with `args`; whether it succeeded.
fn reg(args: &[&str]) -> bool {
    Command::new("reg")
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The value `DumpCount` as `reg query` prints it, or `None` when the key or value is missing.
fn vorher() -> Option<(String, String)> {
    let aus = Command::new("reg")
        .args(["query", &schluessel(), "/v", winsys::DUMPCOUNT])
        .output()
        .ok()?;
    if !aus.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&aus.stdout).into_owned();
    let zeile = text
        .lines()
        .find(|z| z.trim_start().starts_with(winsys::DUMPCOUNT))?;
    let mut teile = zeile.split_whitespace().skip(1);
    let typ = teile.next()?.to_owned();
    let wert = teile.next().unwrap_or("").to_owned();
    // `reg query` prints a DWORD as 0x..; `reg add` takes the number
    let wert = wert
        .strip_prefix("0x")
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .map_or(wert.clone(), |n| n.to_string());
    Some((typ, wert))
}

/// Sets `DumpCount` to `typ` and `wert`, or removes the key with `None`.
fn setzen(wert: Option<(&str, &str)>) {
    let k = schluessel();
    let _ = reg(&["delete", &k, "/f"]);
    if let Some((typ, w)) = wert {
        assert!(
            reg(&["add", &k, "/v", winsys::DUMPCOUNT, "/t", typ, "/d", w, "/f"]),
            "the key below HKLM needs an elevated account (VM only)"
        );
    } else {
        assert!(
            !reg(&["query", &k]),
            "the key below HKLM could not be removed; this needs an elevated account (VM only)"
        );
    }
}

/// The long path of the folder of temporary files (the key file must not be reached over a short name).
fn temp_lang() -> PathBuf {
    // FILE_FLAG_BACKUP_SEMANTICS: open a folder
    let griff = OpenOptions::new()
        .read(true)
        .custom_flags(0x0200_0000)
        .open(std::env::temp_dir())
        .expect("temp folder");
    let lang = winsys::kanonisch(&griff).expect("canonical temp folder");
    PathBuf::from(lang.strip_prefix(r"\\?\").expect("prefix"))
}

/// An own folder with an own key file and an own protocol folder (the lists of contract 8, section 17a.7).
struct Ordner {
    wurzel: PathBuf,
    schluessel: PathBuf,
    protokoll: PathBuf,
}

impl Ordner {
    fn neu() -> Self {
        let wurzel = temp_lang().join(format!("mw-kernabbild-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        drop(winsys::eigen_anlegen(&wurzel, winsys::Art::Ordner).expect("own folder"));
        let schluessel = wurzel.join("schluessel");
        let mut datei =
            winsys::eigen_anlegen(&schluessel, winsys::Art::Datei).expect("own key file");
        datei
            .write_all(b"mw-testschluessel-7f3a9c0e5b2d4618\n")
            .expect("write the test key");
        drop(datei);
        let protokoll = wurzel.join("protokoll");
        drop(winsys::eigen_anlegen(&protokoll, winsys::Art::Ordner).expect("own protocol folder"));
        Self {
            wurzel,
            schluessel,
            protokoll,
        }
    }

    /// The entries of the protocol folder (step 4 and later write there; step 1 never does).
    fn protokoll_leer(&self) -> bool {
        std::fs::read_dir(&self.protokoll)
            .expect("protocol folder")
            .next()
            .is_none()
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.wurzel);
    }
}

/// A valid call of mode 1; the target is never reached before readiness.
fn argv(o: &Ordner) -> Vec<OsString> {
    let p = |x: &Path| x.to_str().expect("utf8").to_owned();
    [
        "--ziel".to_owned(),
        "http://127.0.0.1:9/v1".to_owned(),
        "--modell".to_owned(),
        "lokal-beispiel/modell-a".to_owned(),
        "--schluessel-datei".to_owned(),
        p(&o.schluessel),
        "--sitzung".to_owned(),
        "s-2".to_owned(),
        "--route".to_owned(),
        "lokal-beispiel".to_owned(),
        "--protokoll".to_owned(),
        p(&o.protokoll),
    ]
    .into_iter()
    .map(OsString::from)
    .collect()
}

/// One start of `modellweg.exe`: the exit code (`None` when it became ready and was ended), the first line of stdout and stderr.
fn start(o: &Ordner, fall: &str) -> (Option<i32>, String, String) {
    let mut kind = Command::new(env!("CARGO_BIN_EXE_modellweg"))
        .args(argv(o))
        .env_remove("SSL_CERT_FILE")
        .env_remove("SSL_CERT_DIR")
        .env_remove("OPENSSL_CONF")
        // the certificate of the run from the starter (contract 8, section 17a.3); without it the start ends in stage 0
        .env(
            modellweg::schein::UMGEBUNG,
            "wbs_scheinscheinscheinscheinscheinscheinscheins",
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("modellweg.exe starts");
    let stdout = kind.stdout.take().expect("stdout");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut zeile = String::new();
        let _ = BufReader::new(stdout).read_line(&mut zeile);
        let _ = tx.send(zeile);
    });
    // the line, or an empty one at the end of stdout; no answer within 10 s ends the process (it counts as not ready)
    let gelesen = rx.recv_timeout(Duration::from_secs(10));
    let zeile = gelesen.clone().unwrap_or_default();
    let code = if zeile.is_empty() && gelesen.is_ok() {
        kind.wait().expect("wait").code()
    } else {
        let _ = kind.kill();
        let _ = kind.wait();
        None
    };
    let mut fehler = String::new();
    if let Some(mut e) = kind.stderr.take() {
        let _ = e.read_to_string(&mut fehler);
    }
    eprintln!(
        "kernabbild_windows: GEMESSEN fall={fall} exit={code:?} stdout={:?} stderr={:?}",
        zeile.trim_end(),
        fehler
    );
    (code, zeile, fehler)
}

/// Whether this process has an elevated token: `whoami /groups` names the label of the high (`S-1-16-12288`) or the system
/// (`S-1-16-16384`) integrity level. A `whoami` that does not answer is red, so an elevated run never passes without measuring.
fn erhoeht() -> bool {
    let aus = Command::new("whoami")
        .arg("/groups")
        .output()
        .expect("whoami starts");
    assert!(aus.status.success(), "whoami /groups failed: {aus:?}");
    let text = String::from_utf8_lossy(&aus.stdout);
    assert!(
        text.contains("S-1-16-"),
        "whoami /groups names no integrity level: {text}"
    );
    text.contains("S-1-16-12288") || text.contains("S-1-16-16384")
}

#[test]
fn ohne_schluessel_endet_der_start_mit_5_und_mit_schluessel_ist_er_bereit() {
    // a standard account cannot write below HKLM: say it at once, past the capture of the test harness, and end without red
    if !erhoeht() {
        let _ = std::io::stderr().write_all(
            b"kernabbild_windows: NICHT GEMESSEN, braucht ein erhoehtes Konto (Schluessel unter HKLM; whoami /groups ohne S-1-16-12288)\n",
        );
        return;
    }
    let alt = vorher();
    let o = Ordner::neu();
    let mut befunde = Vec::new();

    // case: no key
    setzen(None);
    let (c, z, f) = start(&o, "fehlt");
    befunde.push((
        "fehlt",
        c == Some(5)
            && z.is_empty()
            && f == "mw.kernabbild: Kernabbild nicht abschirmbar\nmw.kernabbild_grund: kernabbild.localdumps_fehlt\n"
            && o.protokoll_leer(),
    ));

    // counter probes: another value, another type
    for (fall, typ, wert, grund) in [
        ("wert-1", "REG_DWORD", "1", "kernabbild.localdumps_wert"),
        ("typ-sz", "REG_SZ", "0", "kernabbild.localdumps_typ"),
    ] {
        setzen(Some((typ, wert)));
        let (c, z, f) = start(&o, fall);
        befunde.push((
            fall,
            c == Some(5)
                && z.is_empty()
                && f == format!(
                    "mw.kernabbild: Kernabbild nicht abschirmbar\nmw.kernabbild_grund: {grund}\n"
                )
                && o.protokoll_leer(),
        ));
    }

    // counter probe: DumpCount 0 as REG_DWORD, the same call becomes ready
    setzen(Some(("REG_DWORD", "0")));
    let (c, z, f) = start(&o, "gut-0");
    befunde.push((
        "gut-0",
        c.is_none() && z.starts_with("{\"bereit\":true,\"port\":") && !f.contains("kernabbild"),
    ));

    // back to the state found before
    setzen(alt.as_ref().map(|(t, w)| (t.as_str(), w.as_str())));
    eprintln!("kernabbild_windows: GEMESSEN befunde={befunde:?}");
    assert!(befunde.iter().all(|(_, g)| *g), "{befunde:?}");
}

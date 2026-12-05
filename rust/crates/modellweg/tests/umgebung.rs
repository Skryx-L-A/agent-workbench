//! Stage 0 of the start (contract 8, sections 3 and 4, F1): every case of `faelle/umgebung.json` as a real start of the
//! program with exactly the environment of the case. A refused start writes the fixed line, nothing on stdout, and
//! touches no file; a passing stage 0 goes on to step 1 (here the incomplete call, `mw.aufruf`).
//!
//! The tests run on both systems (OPEN 41). Under Windows step 1 is the core image step of `winsys` (section 17a.2): where
//! the key `LocalDumps\modellweg.exe` is missing, every start that passes stage 0 ends there with exit 5 (OPEN 44), so a
//! passing stage 0 gives exactly the exit of the value `DumpCount` on this machine, read only with `reg query` and mapped by a
//! fixed table ([`nach_stufe_0`], OPEN 44a). The mark of argv\[0\] is
//! set only under Unix (std has no `arg0` under Windows); duty 3 holds under Linux only, and every case with a mark says
//! in `erwartet` what it expects elsewhere.

mod gemeinsam;

use std::ffi::OsString;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use gemeinsam::{SCHEIN, SCHLUESSEL, Wegwerf, fall_datei, programm, text};
use modellweg::schein::UMGEBUNG;
use serde_json::Value;

/// Runs the program with an empty environment plus `umgebung`; returns exit code, stdout and stderr. Under Windows the
/// environment also holds the certificate of the run (`WB_MODELLWEG_SCHEIN` with [`SCHEIN`], contract 8, section 17a.3), as
/// the starter sets it; [`lauf_roh`] leaves it out.
fn lauf(args: &[OsString], umgebung: &[(String, String)]) -> (i32, Vec<u8>, Vec<u8>) {
    lauf_als(None, args, umgebung)
}

/// [`lauf`] with `name` as argv\[0\] where it is given (section 3a, duty 3: the mark of the image after the emptying).
fn lauf_als(
    name: Option<&str>,
    args: &[OsString],
    umgebung: &[(String, String)],
) -> (i32, Vec<u8>, Vec<u8>) {
    let mut alle = Vec::new();
    if cfg!(windows) {
        alle.push((UMGEBUNG.to_owned(), SCHEIN.to_owned()));
    }
    alle.extend_from_slice(umgebung);
    lauf_roh(name, args, &alle)
}

/// The program with an empty environment plus exactly `umgebung` (under Windows without the certificate unless `umgebung`
/// holds it).
fn lauf_roh(
    name: Option<&str>,
    args: &[OsString],
    umgebung: &[(String, String)],
) -> (i32, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(programm());
    #[cfg(unix)]
    if let Some(n) = name {
        cmd.arg0(n);
    }
    #[cfg(not(unix))]
    let _ = name;
    cmd.args(args).env_clear().stdin(Stdio::null());
    for (k, v) in umgebung {
        cmd.env(k, v);
    }
    let aus = cmd.output().expect("start the program");
    (
        aus.status.code().expect("exit code"),
        aus.stdout,
        aus.stderr,
    )
}

fn umgebung(fall: &Value) -> Vec<(String, String)> {
    fall["umgebung"]
        .as_object()
        .expect("environment")
        .iter()
        .map(|(k, v)| (k.clone(), text(v).to_owned()))
        .collect()
}

/// The line of step 1 when stage 0 passes and the call holds only `--betriebsart <art>`. Mode 2 is built under Linux and
/// `x86_64-pc-windows-gnu` (contract 8, section 17a.10, point 9).
fn schritt_1(art: &str) -> &'static [u8] {
    let gebaut = cfg!(any(target_os = "linux", all(windows, target_env = "gnu")));
    if art == "kopf-einsetzen" && !gebaut {
        b"mw.betriebsart_unbekannt: Betriebsart unbekannt oder nicht gebaut\n"
    } else {
        b"mw.aufruf: Aufruf ungueltig\n"
    }
}

/// Exit code and stderr of a start whose stage 0 passes and whose call holds only `--betriebsart <art>`: the line of step
/// 1 with exit 64, or under Windows the refusal of the core image step where it refuses ([`kernabbild_verweigert`]).
fn nach_stufe_0(art: &str) -> (i32, Vec<u8>) {
    #[cfg(windows)]
    if let Some(verweigert) = kernabbild_verweigert() {
        return verweigert;
    }
    (64, schritt_1(art).to_vec())
}

/// The parent of the key of the core image step under `HKLM` (section 17a.2), written out here and compared with `winsys`.
#[cfg(windows)]
const WER: &str = r"HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting";

/// The value `DumpCount` of `LocalDumps\modellweg.exe` as `reg query` shows it.
#[cfg(windows)]
#[derive(Debug)]
enum DumpCount {
    /// The key `LocalDumps`, the key `modellweg.exe` or the value is missing.
    Fehlt,
    /// `REG_DWORD` with this number.
    Dword(u32),
    /// Another type.
    Typ,
}

/// `reg query <schluessel>`, read only: the names of the subkeys and the values (name, type, data) of the key. A failed query
/// or a line of another form panics: a key that cannot be read or an unknown output is red, never skipped (decision of the
/// orchestrator, 03.12.2026).
#[cfg(windows)]
fn reg_liste(schluessel: &str) -> (Vec<String>, Vec<(String, String, String)>) {
    let aus = Command::new("reg")
        .args(["query", schluessel])
        .stdin(Stdio::null())
        .output()
        .expect("start reg");
    assert!(
        aus.status.success(),
        "reg query {schluessel}: exit {:?}, {}",
        aus.status.code(),
        String::from_utf8_lossy(&aus.stderr)
    );
    let text = String::from_utf8_lossy(&aus.stdout);
    let kopf = schluessel
        .replacen(r"HKLM\", r"HKEY_LOCAL_MACHINE\", 1)
        .to_ascii_lowercase();
    let (mut unter, mut werte) = (Vec::new(), Vec::new());
    for z in text.lines() {
        let klein = z.to_ascii_lowercase();
        if z.trim().is_empty() || klein == kopf {
            continue;
        }
        if let Some(name) = klein.strip_prefix(&format!(r"{kopf}\")) {
            unter.push(name.to_owned());
        } else if let Some(wert) = z.strip_prefix("    ") {
            let teile: Vec<&str> = wert.split("    ").collect();
            assert!(
                teile.len() >= 2 && teile[1].starts_with("REG_"),
                "reg query {schluessel}: value line {z:?}"
            );
            werte.push((
                teile[0].to_owned(),
                teile[1].to_owned(),
                teile[2..].join("    "),
            ));
        } else {
            panic!("reg query {schluessel}: line of another form {z:?}");
        }
    }
    (unter, werte)
}

/// The value `DumpCount` of `HKLM\...\LocalDumps\modellweg.exe`, read only, step by step from the key of Windows Error Reporting
/// down, so that "missing" never stands for "not readable": every step reads a key that exists.
#[cfg(windows)]
fn dumpcount() -> DumpCount {
    let schluessel = format!(r"{WER}\LocalDumps\modellweg.exe");
    assert_eq!(
        schluessel,
        format!(r"HKLM\{}", winsys::localdumps_schluessel("modellweg.exe"))
    );
    assert_eq!(winsys::DUMPCOUNT, "DumpCount");
    for (oben, name) in [
        (WER.to_owned(), "localdumps"),
        (format!(r"{WER}\LocalDumps"), "modellweg.exe"),
    ] {
        if !reg_liste(&oben).0.iter().any(|u| u == name) {
            return DumpCount::Fehlt;
        }
    }
    let werte = reg_liste(&schluessel).1;
    let Some((_, typ, daten)) = werte
        .iter()
        .find(|(n, _, _)| n.eq_ignore_ascii_case("DumpCount"))
    else {
        return DumpCount::Fehlt;
    };
    if typ == "REG_DWORD" {
        let n = daten
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .unwrap_or_else(|| panic!("reg query {schluessel}: DumpCount {daten:?}"));
        DumpCount::Dword(n)
    } else {
        DumpCount::Typ
    }
}

/// Under Windows: exit code and stderr of the core image step on this machine, from the value `DumpCount` (read once) and the
/// fixed table of the decision of the orchestrator (03.12.2026, OPEN 44a), written out here and not taken from
/// `winsys::dumpcount_urteil`: missing -> exit 5 `kernabbild.localdumps_fehlt`; `REG_DWORD` 0 -> `None` (step 1 passes, the
/// start reaches the call, exit 64); another type -> exit 5 `kernabbild.localdumps_typ`; another number -> exit 5
/// `kernabbild.localdumps_wert`. Every start whose stage 0 passes must give exactly this; a refusal of Windows Error
/// Reporting (`kernabbild.wer_ausschluss`) is red.
#[cfg(windows)]
fn kernabbild_verweigert() -> Option<(i32, Vec<u8>)> {
    static ERWARTET: std::sync::OnceLock<Option<(i32, Vec<u8>)>> = std::sync::OnceLock::new();
    ERWARTET
        .get_or_init(|| {
            let grund = match dumpcount() {
                DumpCount::Dword(0) => return None,
                DumpCount::Fehlt => "kernabbild.localdumps_fehlt",
                DumpCount::Typ => "kernabbild.localdumps_typ",
                DumpCount::Dword(_) => "kernabbild.localdumps_wert",
            };
            Some((
                5,
                format!(
                    "mw.kernabbild: Kernabbild nicht abschirmbar\nmw.kernabbild_grund: {grund}\n"
                )
                .into_bytes(),
            ))
        })
        .clone()
}

#[test]
fn umgebung_cases() {
    let f = fall_datei("umgebung.json");
    let faelle = f["faelle"].as_array().expect("cases");
    assert_eq!(faelle.len(), 34);
    let mit_marke = faelle.iter().filter(|f| f.get("argv0").is_some()).count();
    assert_eq!(mit_marke, 10);
    for fall in faelle {
        let name = text(&fall["name"]);
        let art = text(&fall["betriebsart"]);
        let args: Vec<OsString> = match fall["argv"].as_array() {
            Some(a) => a.iter().map(|x| OsString::from(text(x))).collect(),
            None => vec!["--betriebsart".into(), art.into()],
        };
        let env = umgebung(fall);
        let name0 = fall
            .get("argv0")
            .map(|n| text(n).replace("<ELTERN>", &std::process::id().to_string()));
        let (exit, out, err) = lauf_als(name0.as_deref(), &args, &env);
        // duty 3 of section 3a holds under Linux only; a case with argv0 says what it expects there
        let e = match fall.get("erwartet_linux") {
            Some(linux) if cfg!(target_os = "linux") => linux,
            _ => &fall["erwartet"],
        };
        if e["bis_schritt"] == "umgebung_gut" {
            let (soll_exit, soll_err) = nach_stufe_0(art);
            assert_eq!(exit, soll_exit, "{name}");
            assert_eq!(err, soll_err, "{name}");
            continue;
        }
        assert_eq!(i64::from(exit), e["exit"].as_i64().expect("exit"), "{name}");
        assert_eq!(err, text(&e["stderr"]).as_bytes(), "{name}");
        assert_eq!(out, text(&e["stdout"]).as_bytes(), "{name}");
        for (k, v) in &env {
            assert!(
                !gemeinsam::enthaelt(&err, k.as_bytes()),
                "{name}: name in stderr"
            );
            assert!(
                v.is_empty() || !gemeinsam::enthaelt(&err, v.as_bytes()),
                "{name}: value in stderr"
            );
        }
    }
}

/// A key file the start refuses: mode 0644.
#[cfg(unix)]
fn fremder_schluessel(w: &Wegwerf) -> std::path::PathBuf {
    let schluessel = w.schluessel(format!("{SCHLUESSEL}\n").as_bytes());
    fs::set_permissions(&schluessel, fs::Permissions::from_mode(0o644)).expect("chmod");
    schluessel
}

/// A key file the start refuses under Windows: written plainly into the own folder, so its list is inherited and not
/// protected (section 17a.7).
#[cfg(windows)]
fn fremder_schluessel(w: &Wegwerf) -> std::path::PathBuf {
    let schluessel = w.pfad("schluessel");
    fs::write(&schluessel, format!("{SCHLUESSEL}\n")).expect("write the key file");
    schluessel
}

/// The call of the test: under Unix with the socket `m.sock` of `w`.
#[cfg(unix)]
fn aufruf(w: &Wegwerf, schluessel: &std::path::Path) -> Vec<OsString> {
    gemeinsam::argv(
        &w.pfad("m.sock"),
        "http://127.0.0.1:9/v1",
        schluessel,
        &w.protokoll(),
    )
}

/// The call of the test under Windows: no socket, the process binds its own port.
#[cfg(windows)]
fn aufruf(w: &Wegwerf, schluessel: &std::path::Path) -> Vec<OsString> {
    gemeinsam::argv_ohne_socket("http://127.0.0.1:9/v1", schluessel, &w.protokoll())
}

/// Stage 0 comes before every file: with a valid call and the variable set, the key file is not read (it would be
/// refused), the protocol folder stays empty and no socket appears (under Windows: no ready line, so no port). Without the
/// variable the start goes on to the key file; under Windows it stops before it where the core image step refuses.
#[test]
fn stage_0_comes_before_every_file_and_the_socket() {
    for n in ["SSL_CERT_FILE", "SSL_CERT_DIR", "OPENSSL_CONF"] {
        let w = Wegwerf::neu("umgebung");
        let schluessel = fremder_schluessel(&w);
        let socket = w.pfad("m.sock");
        let a = aufruf(&w, &schluessel);
        let (exit, out, err) = lauf(&a, &[(n.to_owned(), String::new())]);
        assert_eq!(
            (exit, out.as_slice(), err.as_slice()),
            (
                78,
                &b""[..],
                &b"mw.umgebung_unsicher: Umgebung unsicher\n"[..]
            ),
            "{n}"
        );
        assert!(!socket.exists(), "{n}");
        assert_eq!(
            fs::read_dir(w.protokoll()).expect("folder").count(),
            0,
            "{n}"
        );
        let (exit, _, err) = lauf(&a, &[]);
        #[cfg(windows)]
        if let Some(verweigert) = kernabbild_verweigert() {
            assert_eq!((exit, err), verweigert, "{n}: step 1 under Windows");
            continue;
        }
        assert_eq!(
            (exit, err.as_slice()),
            (
                78,
                &b"mw.schluessel_datei: Schluesseldatei nicht eigen, nicht 0600 oder keine Datei\n"
                    [..]
            ),
            "{n}: without the variable the start reaches the key file"
        );
    }
}

/// The certificate of the run in stage 0 (contract 8, section 17a.3, point "Schein je Anfrage"), with a valid call whose key
/// file the start would refuse. Under Windows a missing certificate and one of another form end the start with exit 64
/// `mw.aufruf` before step 1 and before every file: no ready line, the protocol folder stays empty, and the value never
/// stands on stderr. With the certificate the start goes on as in [`stage_0_comes_before_every_file_and_the_socket`]. Under
/// Linux and macOS the variable has no effect: any value, also one of another form, leads to the same key file refusal.
#[test]
fn the_certificate_of_the_run_in_stage_0() {
    let schlecht = "wbs_nicht-in-der-form";
    for (fall, umgebung) in [
        ("ohne", vec![]),
        ("form", vec![(UMGEBUNG.to_owned(), schlecht.to_owned())]),
        ("leer", vec![(UMGEBUNG.to_owned(), String::new())]),
        ("gut", vec![(UMGEBUNG.to_owned(), SCHEIN.to_owned())]),
    ] {
        let w = Wegwerf::neu("schein");
        let schluessel = fremder_schluessel(&w);
        let a = aufruf(&w, &schluessel);
        let (exit, out, err) = lauf_roh(None, &a, &umgebung);
        assert!(out.is_empty(), "{fall}");
        assert!(!gemeinsam::enthaelt(&err, schlecht.as_bytes()), "{fall}");
        assert!(!gemeinsam::enthaelt(&err, SCHEIN.as_bytes()), "{fall}");
        assert_eq!(
            fs::read_dir(w.protokoll()).expect("folder").count(),
            0,
            "{fall}"
        );
        if cfg!(windows) && fall != "gut" {
            assert_eq!(
                (exit, err.as_slice()),
                (64, &b"mw.aufruf: Aufruf ungueltig\n"[..]),
                "{fall}: under Windows the start needs the certificate"
            );
            continue;
        }
        #[cfg(windows)]
        if let Some(verweigert) = kernabbild_verweigert() {
            assert_eq!((exit, err), verweigert, "{fall}: step 1 under Windows");
            continue;
        }
        assert_eq!(
            (exit, err.as_slice()),
            (
                78,
                &b"mw.schluessel_datei: Schluesseldatei nicht eigen, nicht 0600 oder keine Datei\n"
                    [..]
            ),
            "{fall}: the start reaches the key file"
        );
    }
}

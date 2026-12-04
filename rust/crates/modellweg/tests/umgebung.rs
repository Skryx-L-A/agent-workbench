//! Stage 0 of the start (contract 8, sections 3 and 4, F1): every case of `faelle/umgebung.json` as a real start of the
//! program with exactly the environment of the case. A refused start writes the fixed line, nothing on stdout, and
//! touches no file; a passing stage 0 goes on to step 1 (here the incomplete call, `mw.aufruf`).
//!
//! Both tests run on both systems (OPEN 41). Under Windows step 1 is the core image step of `winsys` (section 17a.2): where
//! the key `LocalDumps\modellweg.exe` is missing, every start that passes stage 0 ends there with exit 5 (OPEN 44), so a
//! passing stage 0 is the behaviour of a start with an empty environment ([`nach_stufe_0`]). The mark of argv\[0\] is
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

use gemeinsam::{SCHLUESSEL, Wegwerf, fall_datei, programm, text};
use serde_json::Value;

/// Runs the program with an empty environment plus `umgebung`; returns exit code, stdout and stderr.
fn lauf(args: &[OsString], umgebung: &[(String, String)]) -> (i32, Vec<u8>, Vec<u8>) {
    lauf_als(None, args, umgebung)
}

/// [`lauf`] with `name` as argv\[0\] where it is given (section 3a, duty 3: the mark of the image after the emptying).
fn lauf_als(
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

/// The line of step 1 when stage 0 passes and the call holds only `--betriebsart <art>`.
fn schritt_1(art: &str) -> &'static [u8] {
    if art == "kopf-einsetzen" && !cfg!(target_os = "linux") {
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

/// Under Windows: exit code and stderr of the core image step when it refuses on this machine, measured once with an empty
/// environment and the incomplete call. Either the start reaches the call (`mw.aufruf`, exit 64, `None`), or step 1 ends it
/// with exit 5, the line `mw.kernabbild` and the line of its reason; nothing else is a passing stage 0.
#[cfg(windows)]
fn kernabbild_verweigert() -> Option<(i32, Vec<u8>)> {
    static MESSUNG: std::sync::OnceLock<Option<(i32, Vec<u8>)>> = std::sync::OnceLock::new();
    MESSUNG
        .get_or_init(|| {
            let aufruf = [
                OsString::from("--betriebsart"),
                OsString::from("openai-lokal"),
            ];
            let (exit, out, err) = lauf(&aufruf, &[]);
            assert!(out.is_empty(), "stdout of step 1");
            if exit == 64 {
                assert_eq!(err, b"mw.aufruf: Aufruf ungueltig\n");
                return None;
            }
            let zeilen = String::from_utf8(err.clone()).expect("stderr of step 1");
            let grund = zeilen
                .strip_prefix("mw.kernabbild: Kernabbild nicht abschirmbar\nmw.kernabbild_grund: ")
                .unwrap_or_else(|| panic!("step 1: exit {exit}, {zeilen:?}"));
            assert_eq!(exit, 5, "{zeilen:?}");
            assert!(
                grund.ends_with('\n') && grund.lines().count() == 1,
                "{zeilen:?}"
            );
            Some((exit, err))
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

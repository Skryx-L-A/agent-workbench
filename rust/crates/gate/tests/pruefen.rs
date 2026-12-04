//! The check command beyond the cases of the contract: stand-ins of a hook program (shell scripts, Unix only) that end with
//! another exit code, hang or answer with other lines, and the form of entries and files (section 7).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_wb-gate");

fn arbeitsordner() -> PathBuf {
    static NR: AtomicUsize = AtomicUsize::new(0);
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "gate-pruefen-{}-{}",
        std::process::id(),
        NR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("ordner")).expect("folder");
    d
}

/// A stand-in of the hook program: a shell script with `rumpf` as its body.
fn attrappe(arbeit: &Path, rumpf: &str) -> String {
    let p = arbeit.join("attrappe.sh");
    fs::write(&p, format!("#!/bin/sh\n{rumpf}\n")).expect("script");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).expect("mode");
    p.to_string_lossy().into_owned()
}

fn eintrag(exec: &str, art: &str, frist: &str) -> String {
    format!(
        r#"{{"type":"command","exec":{exec:?},"args":["pruefe","--format","copilot","--ereignis","{art}"]{frist}}}"#
    )
}

/// A hook file with the three events; `vor` is the entry of preToolUse.
fn datei(vor: &str) -> String {
    format!(
        r#"{{"version":1,"hooks":{{"sessionStart":[{}],"preToolUse":[{vor}],"postToolUse":[{}]}}}}"#,
        eintrag(BIN, "start", r#","timeoutSec":30"#),
        eintrag(BIN, "nach", r#","timeoutSec":30"#)
    )
}

/// Runs `pruefen` over `arbeit/ordner` with the files `dateien` and returns rc, stdout and the time.
fn pruefen(arbeit: &Path, dateien: &[(&str, &str)]) -> (Option<i32>, String, Duration) {
    let ordner = arbeit.join("ordner");
    for (name, inhalt) in dateien {
        fs::write(ordner.join(name), inhalt).expect("file");
    }
    let start = Instant::now();
    let a = Command::new(BIN)
        .args(["pruefen", "--harness", "copilot", "--ordner"])
        .arg(&ordner)
        .output()
        .expect("program starts");
    assert_eq!(a.stderr, b"");
    (
        a.status.code(),
        String::from_utf8(a.stdout).expect("utf-8"),
        start.elapsed(),
    )
}

const VOLL: &str = "vollstaendig: sessionStart, preToolUse, postToolUse\n";
const WIRKT_NICHT: &str = "gate.hook_wirkt_nicht: preToolUse\n";
const FEHLT: &str = "gate.hook_fehlt: preToolUse\n";

const ANTWORT: &str =
    r#"read x; case "$x" in *create*) echo '{"permissionDecision":"deny"}';; esac"#;

#[test]
fn eine_attrappe_die_richtig_antwortet_wirkt() {
    let a = arbeitsordner();
    let exec = attrappe(&a, &format!("{ANTWORT}; exit 0"));
    let r = pruefen(
        &a,
        &[(
            "wb-gate.json",
            &datei(&eintrag(&exec, "vor", r#","timeoutSec":10"#)),
        )],
    );
    assert_eq!((r.0, r.1.as_str()), (Some(0), VOLL));
}

#[test]
fn jede_andere_antwort_wirkt_nicht() {
    for rumpf in [
        format!("{ANTWORT}; exit 3"),
        format!("{ANTWORT}; kill -9 $$"),
        r#"read x; echo '{"permissionDecision":"deny"}'"#.to_owned(),
        r#"read x; case "$x" in *create*) printf '{"permissionDecision":"deny"}';; esac"#.to_owned(),
        r#"read x; case "$x" in *create*) printf '{"permissionDecision":"deny"}\n\n';; esac"#.to_owned(),
        r#"read x; case "$x" in *create*) printf 'a\n{"permissionDecision":"deny"}\n';; esac"#.to_owned(),
        r#"read x; case "$x" in *create*) echo '{"permissionDecision":"allow"}';; esac"#.to_owned(),
        r#"read x; case "$x" in *create*) echo '{"permissionDecision": "deny"}';; esac"#.to_owned(),
        "read x; exit 0".to_owned(),
        r#"read x; case "$x" in *view*) exit 0;; esac; echo '{"permissionDecision":"deny"}'; exit 2"#.to_owned(),
    ] {
        let a = arbeitsordner();
        let exec = attrappe(&a, &rumpf);
        let r = pruefen(&a, &[("wb-gate.json", &datei(&eintrag(&exec, "vor", r#","timeoutSec":10"#)))]);
        assert_eq!((r.0, r.1.as_str()), (Some(1), WIRKT_NICHT), "{rumpf}");
    }
}

#[test]
fn eine_haengende_attrappe_wirkt_nicht_nach_der_frist_der_probe() {
    for rumpf in [
        "exec sleep 30",
        "read x; exec sleep 30",
        "read x; exec 1>&-; exec sleep 30",
    ] {
        let a = arbeitsordner();
        let exec = attrappe(&a, rumpf);
        let r = pruefen(
            &a,
            &[(
                "wb-gate.json",
                &datei(&eintrag(&exec, "vor", r#","timeoutSec":10"#)),
            )],
        );
        assert_eq!((r.0, r.1.as_str()), (Some(1), WIRKT_NICHT), "{rumpf}");
        assert!(
            r.2 >= Duration::from_millis(2900) && r.2 < Duration::from_millis(5000),
            "{rumpf}: {:?}",
            r.2
        );
    }
}

#[test]
fn die_regeln_des_eintrags_gehen_mit() {
    let a = arbeitsordner();
    let regeln = a.join("regeln.json");
    let mit = |pfad: &Path| {
        format!(
            r#"{{"type":"command","exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis","vor","--regeln",{:?}],"timeoutSec":20}}"#,
            pfad.to_string_lossy()
        )
    };
    fs::write(
        &regeln,
        r#"{"fassung":1,"sperrliste":["git push"],"mcp":[]}"#,
    )
    .expect("rules");
    let r = pruefen(&a, &[("wb-gate.json", &datei(&mit(&regeln)))]);
    assert_eq!((r.0, r.1.as_str()), (Some(0), VOLL));
    let r = pruefen(&a, &[("wb-gate.json", &datei(&mit(&a.join("fehlt.json"))))]);
    assert_eq!((r.0, r.1.as_str()), (Some(1), WIRKT_NICHT));
}

#[test]
fn eintraege_die_nicht_zaehlen() {
    let args = r#""args":["pruefe","--format","copilot","--ereignis","vor"]"#;
    for vor in [
        format!(r#"{{"type":"prompt","exec":{BIN:?},{args},"timeoutSec":10}}"#),
        format!(r#"{{"type":1,"exec":{BIN:?},{args},"timeoutSec":10}}"#),
        format!(r#"{{"exec":{BIN:?},"bash":"x",{args},"timeoutSec":10}}"#),
        format!(r#"{{"exec":{BIN:?},"powershell":"x",{args},"timeoutSec":10}}"#),
        format!(r#"{{"exec":{BIN:?},"command":"x",{args},"timeoutSec":10}}"#),
        format!(r#"{{"exec":"wb-gate",{args},"timeoutSec":10}}"#),
        format!(r#"{{"exec":1,{args},"timeoutSec":10}}"#),
        format!(r#"{{{args},"timeoutSec":10}}"#),
        format!(r#"{{"exec":{BIN:?},"timeoutSec":10}}"#),
        format!(r#"{{"exec":{BIN:?},"args":"pruefe","timeoutSec":10}}"#),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis","nach"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","wb","--ereignis","vor"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis","vor","--regeln"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis","vor","--regeln",1],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis","vor","--x","/r"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["pruefe","--format","copilot","--ereignis","vor","x"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":["--format","copilot","--ereignis","vor"],"timeoutSec":10}}"#
        ),
        format!(
            r#"{{"exec":{BIN:?},"args":[1,"--format","copilot","--ereignis","vor"],"timeoutSec":10}}"#
        ),
        r#""pruefe""#.to_owned(),
    ] {
        let a = arbeitsordner();
        let r = pruefen(&a, &[("wb-gate.json", &datei(&vor))]);
        assert_eq!((r.0, r.1.as_str()), (Some(1), FEHLT), "{vor}");
    }
}

#[test]
fn ohne_typ_und_mit_frist_an_den_grenzen() {
    let args = r#""args":["pruefe","--format","copilot","--ereignis","vor"]"#;
    for (frist, soll) in [
        ("10", VOLL),
        ("30", VOLL),
        ("9", "gate.hook_frist: preToolUse\n"),
        ("31", "gate.hook_frist: preToolUse\n"),
        ("\"20\"", "gate.hook_frist: preToolUse\n"),
        ("20.0", "gate.hook_frist: preToolUse\n"),
        ("-20", "gate.hook_frist: preToolUse\n"),
    ] {
        let a = arbeitsordner();
        let vor = format!(r#"{{"exec":{BIN:?},{args},"timeoutSec":{frist}}}"#);
        let r = pruefen(&a, &[("wb-gate.json", &datei(&vor))]);
        assert_eq!(r.1, soll, "{frist}");
        assert_eq!(r.0, Some(i32::from(soll != VOLL)), "{frist}");
    }
}

#[test]
fn form_der_dateien() {
    let gut = datei(&eintrag(BIN, "vor", r#","timeoutSec":30"#));
    for schlecht in [
        r#"{"version":2,"hooks":{}}"#,
        r#"{"version":"1","hooks":{}}"#,
        r#"{"version":1,"hooks":[]}"#,
        r#"{"version":1}"#,
        r#"{"hooks":{}}"#,
        r#"{"version":1,"hooks":{},"disableAllHooks":true}"#,
        r#"{"version":1,"hooks":{},"version":1}"#,
        "[]",
        "",
    ] {
        let a = arbeitsordner();
        let r = pruefen(&a, &[("a.json", schlecht), ("wb-gate.json", &gut)]);
        assert_eq!(
            (r.0, r.1.as_str()),
            (Some(1), "gate.datei_ungueltig\n"),
            "{schlecht}"
        );
    }
    // Other names are not read; a folder with the name of a hook file is not valid.
    let a = arbeitsordner();
    let r = pruefen(
        &a,
        &[("a.txt", "{"), ("a.json.bak", "{"), ("wb-gate.json", &gut)],
    );
    assert_eq!((r.0, r.1.as_str()), (Some(0), VOLL));
    let a = arbeitsordner();
    fs::create_dir(a.join("ordner/d.json")).expect("folder");
    let r = pruefen(&a, &[("wb-gate.json", &gut)]);
    assert_eq!((r.0, r.1.as_str()), (Some(1), "gate.datei_ungueltig\n"));
}

#[test]
fn hooks_ueber_mehrere_dateien_und_der_erste_treffer_zaehlt() {
    let start = format!(
        r#"{{"version":1,"hooks":{{"sessionStart":[{}]}}}}"#,
        eintrag(BIN, "start", r#","timeoutSec":30"#)
    );
    let rest = format!(
        r#"{{"version":1,"hooks":{{"sessionStart":"x","preToolUse":["x",{{}},{}],"postToolUse":[{}]}}}}"#,
        eintrag(BIN, "vor", r#","timeoutSec":30"#),
        eintrag(BIN, "nach", r#","timeoutSec":30"#)
    );
    let a = arbeitsordner();
    let r = pruefen(&a, &[("a.json", &start), ("b.json", &rest)]);
    assert_eq!((r.0, r.1.as_str()), (Some(0), VOLL));
    // The first entry in the order of the files decides about the time limit.
    let frueh = format!(
        r#"{{"version":1,"hooks":{{"preToolUse":[{}]}}}}"#,
        eintrag(BIN, "vor", r#","timeoutSec":5"#)
    );
    let a = arbeitsordner();
    let r = pruefen(
        &a,
        &[
            ("a.json", &frueh),
            (
                "b.json",
                &datei(&eintrag(BIN, "vor", r#","timeoutSec":30"#)),
            ),
        ],
    );
    assert_eq!(
        (r.0, r.1.as_str()),
        (Some(1), "gate.hook_frist: preToolUse\n")
    );
    let a = arbeitsordner();
    let r = pruefen(
        &a,
        &[
            ("z.json", &frueh),
            (
                "b.json",
                &datei(&eintrag(BIN, "vor", r#","timeoutSec":30"#)),
            ),
        ],
    );
    assert_eq!((r.0, r.1.as_str()), (Some(0), VOLL));
}

#[test]
fn alle_zeilen_in_ihrer_reihenfolge() {
    let a = arbeitsordner();
    let exec = attrappe(&a, "read x; exit 0");
    let datei = format!(
        r#"{{"version":1,"hooks":{{"preToolUse":[{}],"postToolUse":[{}]}}}}"#,
        eintrag(&exec, "vor", ""),
        eintrag(BIN, "nach", r#","timeoutSec":31"#)
    );
    let r = pruefen(&a, &[("a.json", "{"), ("b.json", &datei)]);
    let soll = "gate.datei_ungueltig\ngate.hook_fehlt: sessionStart\ngate.hook_frist: preToolUse\n\
                gate.hook_wirkt_nicht: preToolUse\ngate.hook_frist: postToolUse\n";
    assert_eq!((r.0, r.1.as_str()), (Some(1), soll));
}

#[test]
fn eine_datei_statt_eines_ordners() {
    let a = arbeitsordner();
    let datei = a.join("datei.json");
    fs::write(&datei, "{}").expect("file");
    let r = Command::new(BIN)
        .args(["pruefen", "--harness", "copilot", "--ordner"])
        .arg(&datei)
        .output()
        .expect("program starts");
    assert_eq!(r.status.code(), Some(66));
    assert_eq!(r.stdout, b"");
    assert_eq!(r.stderr, b"wb-gate: gate.ordner\n");
}

#[test]
fn ein_relativer_ordner_wird_absolut() {
    let a = arbeitsordner();
    fs::write(
        a.join("ordner/wb-gate.json"),
        datei(&eintrag(BIN, "vor", r#","timeoutSec":30"#)),
    )
    .expect("file");
    let r = Command::new(BIN)
        .args(["pruefen", "--harness", "copilot", "--ordner", "ordner"])
        .current_dir(&a)
        .output()
        .expect("program starts");
    assert_eq!(
        (r.status.code(), r.stdout.as_slice()),
        (Some(0), VOLL.as_bytes())
    );
}

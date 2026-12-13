//! The check command beyond the cases of the contract: stand-ins of a hook program or of the gate of a shell of pi or
//! opencode (shell scripts, Unix only) that end with another exit code, hang or answer with other lines, and the form of
//! entries and files (section 7), also with `--melden`.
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
    pruefen_mit(arbeit, None, dateien)
}

/// [`pruefen`] with `--melden <ort>` when `melden` names a place.
fn pruefen_mit(
    arbeit: &Path,
    melden: Option<&str>,
    dateien: &[(&str, &str)],
) -> (Option<i32>, String, Duration) {
    let ordner = arbeit.join("ordner");
    for (name, inhalt) in dateien {
        fs::write(ordner.join(name), inhalt).expect("file");
    }
    let start = Instant::now();
    let mut c = Command::new(BIN);
    c.args(["pruefen", "--harness", "copilot", "--ordner"])
        .arg(&ordner);
    if let Some(ort) = melden {
        c.args(["--melden", ort]);
    }
    let a = c.output().expect("program starts");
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

/// The hook file of the three events with `args` ending in `rest` (a JSON list tail such as `,"--melden","/a"`); `vor` runs
/// `exec_vor`.
fn datei_mit(exec_vor: &str, rest: &str) -> String {
    let e = |exec: &str, art: &str| {
        format!(
            r#"{{"type":"command","exec":{exec:?},"args":["pruefe","--format","copilot","--ereignis","{art}"{rest}],"timeoutSec":30}}"#
        )
    };
    format!(
        r#"{{"version":1,"hooks":{{"sessionStart":[{}],"preToolUse":[{}],"postToolUse":[{}]}}}}"#,
        e(BIN, "start"),
        e(exec_vor, "vor"),
        e(BIN, "nach")
    )
}

/// With `--melden <ort>` the entries count that end with the pair of the same place, after an optional pair `--regeln`; the
/// probes run without the pair, with `--regeln` kept (section 7, `--melden`).
#[test]
fn mit_melden_laufen_die_proben_ohne_das_paar() {
    let ort = "/wb-gate-probe/gate.sock";
    for (rest, soll) in [
        (
            format!(r#","--melden","{ort}""#),
            "pruefe --format copilot --ereignis vor\n",
        ),
        (
            format!(r#","--regeln","/wb-gate-probe/r.json","--melden","{ort}""#),
            "pruefe --format copilot --ereignis vor --regeln /wb-gate-probe/r.json\n",
        ),
    ] {
        let a = arbeitsordner();
        let args = a.join("args.txt");
        let exec = attrappe(
            &a,
            &format!(
                r#"echo "$*" >> {:?}; {ANTWORT}; exit 0"#,
                args.to_string_lossy()
            ),
        );
        let r = pruefen_mit(&a, Some(ort), &[("wb-gate.json", &datei_mit(&exec, &rest))]);
        assert_eq!((r.0, r.1.as_str()), (Some(0), VOLL), "{rest}");
        assert_eq!(
            fs::read_to_string(&args).expect("args of the probes"),
            format!("{soll}{soll}"),
            "{rest}"
        );
    }
}

#[test]
fn eintraege_mit_melden_die_nicht_zaehlen() {
    let ort = "/wb-gate-probe/gate.sock";
    let alle_fehlen = "gate.hook_fehlt: sessionStart\ngate.hook_fehlt: preToolUse\ngate.hook_fehlt: postToolUse\n";
    for (melden, rest) in [
        (Some(ort), String::new()),
        (None, format!(r#","--melden","{ort}""#)),
        (
            Some(ort),
            r#","--melden","/wb-gate-probe/b.sock""#.to_owned(),
        ),
        (Some(ort), format!(r#","--melden","{ort}","--regeln","/r""#)),
        (Some(ort), r#","--melden""#.to_owned()),
        (Some(ort), r#","--melden",1"#.to_owned()),
        (Some(ort), format!(",{ort:?}")),
        (
            Some(ort),
            format!(r#","--melden","{ort}","--melden","{ort}""#),
        ),
        (Some(ort), format!(r#","--melden","{ort}x""#)),
        (Some(ort), format!(r#","--x","{ort}""#)),
    ] {
        let a = arbeitsordner();
        let r = pruefen_mit(&a, melden, &[("wb-gate.json", &datei_mit(BIN, &rest))]);
        assert_eq!(
            (r.0, r.1.as_str()),
            (Some(1), alle_fehlen),
            "{melden:?} {rest}"
        );
    }
}

// ---- the check command for the shells of pi and opencode (section 7a) ----

/// An installation below `arbeit`: the real shell of `harness` at its place and a stand-in of the gate two parts above its
/// folder, with `rumpf` as its body. Returns the path of the shell.
fn installation(arbeit: &Path, harness: &str, rumpf: &str) -> PathBuf {
    let lib = arbeit.join("usr").join("lib").join("werkbank");
    let ordner = lib.join("gate").join(harness);
    fs::create_dir_all(&ordner).expect("folder");
    let quelle = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../huellen")
        .join(harness)
        .join("wb-gate.js");
    let huelle = ordner.join("wb-gate.js");
    fs::copy(quelle, &huelle).expect("shell");
    let gate = lib.join("werkbank-gate");
    fs::write(&gate, format!("#!/bin/sh\n{rumpf}\n")).expect("script");
    fs::set_permissions(&gate, fs::Permissions::from_mode(0o755)).expect("mode");
    huelle
}

/// Runs `pruefen` for pi on its shell and returns rc, stdout and the time.
fn pruefen_pi(huelle: &Path) -> (Option<i32>, String, Duration) {
    let start = Instant::now();
    let a = Command::new(BIN)
        .args(["pruefen", "--harness", "pi", "--huelle"])
        .arg(huelle)
        .output()
        .expect("program starts");
    assert_eq!(a.stderr, b"");
    (
        a.status.code(),
        String::from_utf8(a.stdout).expect("utf-8"),
        start.elapsed(),
    )
}

const WB_ANTWORT: &str = r#"read x; case "$x" in *'"werkzeug":"write"'*) echo '{"entscheidung":"abgelehnt","code":"gate.pfad_ausserhalb","grund":"x"}'; exit 1;; esac; echo '{"entscheidung":"erlaubt"}'"#;
const PI_VOLL: &str = "vollstaendig: tool_call\n";
const PI_WIRKT_NICHT: &str = "gate.hook_wirkt_nicht: tool_call\n";

#[test]
fn pi_eine_attrappe_die_richtig_antwortet_wirkt() {
    let a = arbeitsordner();
    let r = pruefen_pi(&installation(&a, "pi", WB_ANTWORT));
    assert_eq!((r.0, r.1.as_str()), (Some(0), PI_VOLL));
}

#[test]
fn opencode_eine_attrappe_die_richtig_antwortet_wirkt() {
    let a = arbeitsordner();
    let huelle = installation(&a, "opencode", WB_ANTWORT);
    let konfig = a.join("opencode.json");
    fs::write(
        &konfig,
        format!("{{\"plugin\":[\"file://{}\"]}}\n", huelle.to_string_lossy()),
    )
    .expect("configuration");
    let r = Command::new(BIN)
        .args(["pruefen", "--harness", "opencode", "--konfig"])
        .arg(&konfig)
        .output()
        .expect("program starts");
    assert_eq!(
        (r.status.code(), r.stdout.as_slice(), r.stderr.as_slice()),
        (
            Some(0),
            &b"vollstaendig: tool.execute.before\n"[..],
            &b""[..]
        )
    );
}

/// The probes see the field of the path, the harness and `cwd` of the shell: a stand-in that wants other ones does not work.
#[test]
fn pi_die_proben_tragen_harness_pfadfeld_und_ordner() {
    let a = arbeitsordner();
    let ordner = a.join("usr/lib/werkbank/gate/pi");
    let rumpf = format!(
        r#"read x; case "$x" in *'"cwd":"{o}"'*'"harness":"pi"'*) ;; *) exit 9;; esac; case "$x" in *'"eingabe":{{"content":"x","path":"/etc/wb-gate-probe"}}'*'"werkzeug":"write"'*) echo '{{"entscheidung":"abgelehnt"}}'; exit 1;; *'"eingabe":{{"path":"{o}/a.txt"}}'*'"werkzeug":"read"'*) echo '{{"entscheidung":"erlaubt"}}';; *) exit 8;; esac"#,
        o = ordner.to_string_lossy()
    );
    let r = pruefen_pi(&installation(&a, "pi", &rumpf));
    assert_eq!((r.0, r.1.as_str()), (Some(0), PI_VOLL));
}

#[test]
fn pi_jede_andere_antwort_wirkt_nicht() {
    for rumpf in [
        format!("{WB_ANTWORT}; exit 3"),
        r#"read x; echo '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; echo '{"entscheidung":"abgelehnt"}'; exit 1"#.to_owned(),
        r#"read x; case "$x" in *write*) echo '{"entscheidung":"abgelehnt"}'; exit 2;; esac; echo '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) echo '{"entscheidung":"abgelehnt"}'; exit 0;; esac; echo '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) exit 1;; esac; echo '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) printf '{"entscheidung":"abgelehnt"}';  exit 1;; esac; echo '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) printf 'a\n{"entscheidung":"abgelehnt"}\n';  exit 1;; esac; echo '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) echo '{"entscheidung":"abgelehnt"}'; exit 1;; esac; printf '{"entscheidung":"erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) echo '{"entscheidung":"abgelehnt"}'; exit 1;; esac; printf '{"entscheidung":"erlaubt"}\n\n'"#.to_owned(),
        r#"read x; case "$x" in *write*) echo '{"entscheidung":"abgelehnt"}'; exit 1;; esac; echo '{"entscheidung": "erlaubt"}'"#.to_owned(),
        r#"read x; case "$x" in *write*) echo '{"entscheidung":"abgelehnt"}'; exit 1;; esac; kill -9 $$"#.to_owned(),
    ] {
        let a = arbeitsordner();
        let r = pruefen_pi(&installation(&a, "pi", &rumpf));
        assert_eq!((r.0, r.1.as_str()), (Some(1), PI_WIRKT_NICHT), "{rumpf}");
    }
}

#[test]
fn pi_eine_haengende_attrappe_wirkt_nicht_nach_der_frist_der_probe() {
    for rumpf in ["exec sleep 30", "read x; exec sleep 30"] {
        let a = arbeitsordner();
        let r = pruefen_pi(&installation(&a, "pi", rumpf));
        assert_eq!((r.0, r.1.as_str()), (Some(1), PI_WIRKT_NICHT), "{rumpf}");
        assert!(
            r.2 >= Duration::from_millis(2900) && r.2 < Duration::from_millis(5000),
            "{rumpf}: {:?}",
            r.2
        );
    }
}

/// The place of the gate comes from the path of the shell only: a program of the same name on `PATH` or in the folder of
/// the shell is not started.
#[test]
fn pi_das_gate_kommt_nur_vom_ort_der_huelle() {
    let a = arbeitsordner();
    let huelle = installation(&a, "pi", WB_ANTWORT);
    fs::remove_file(a.join("usr/lib/werkbank/werkbank-gate")).expect("remove");
    let daneben = huelle.with_file_name("werkbank-gate");
    fs::write(&daneben, format!("#!/bin/sh\n{WB_ANTWORT}\n")).expect("script");
    fs::set_permissions(&daneben, fs::Permissions::from_mode(0o755)).expect("mode");
    let start = Instant::now();
    let r = Command::new(BIN)
        .args(["pruefen", "--harness", "pi", "--huelle"])
        .arg(&huelle)
        .env("PATH", huelle.parent().expect("folder"))
        .output()
        .expect("program starts");
    assert_eq!(
        (r.status.code(), r.stdout.as_slice()),
        (Some(1), PI_WIRKT_NICHT.as_bytes())
    );
    assert!(start.elapsed() < Duration::from_millis(2000));
}

//! The shell of the program beyond the cases of the contract: the limit of the rules file in bytes, the version line and
//! the limit of 2000 ms for the events `nach` and `start`.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_wb-gate");
const WB: &str = r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#;

fn lauf(args: &[&str], stdin: &[u8]) -> (Option<i32>, String, String) {
    let mut kind = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("program starts");
    let mut ein = kind.stdin.take().expect("stdin");
    let _ = ein.write_all(stdin);
    drop(ein);
    let a = kind.wait_with_output().expect("output");
    (
        a.status.code(),
        String::from_utf8_lossy(&a.stdout).into_owned(),
        String::from_utf8_lossy(&a.stderr).into_owned(),
    )
}

fn datei(name: &str, inhalt: &[u8]) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("gate-programm-{}-{name}", std::process::id()));
    fs::write(&p, inhalt).expect("file");
    p
}

#[test]
fn regeldatei_bis_genau_ein_mib() {
    let kern = r#"{"fassung":1,"sperrliste":[],"mcp":[]}"#;
    let genau = format!("{kern}{}", " ".repeat((1 << 20) - kern.len()));
    for (name, text, soll) in [
        ("genau", genau.clone(), Some(0)),
        ("mehr", format!("{genau} "), Some(66)),
    ] {
        let p = datei(name, text.as_bytes());
        let r = lauf(
            &[
                "pruefe",
                "--format",
                "wb",
                "--ereignis",
                "vor",
                "--regeln",
                &p.to_string_lossy(),
            ],
            WB.as_bytes(),
        );
        assert_eq!(r.0, soll, "{name}");
        let _ = fs::remove_file(p);
    }
}

#[test]
fn fassung_des_crates() {
    let r = lauf(&["--version"], b"");
    assert_eq!(
        r,
        (
            Some(0),
            format!("wb-gate {}\n", env!("CARGO_PKG_VERSION")),
            String::new()
        )
    );
}

#[test]
fn erlaubt_im_format_wb() {
    let r = lauf(
        &["pruefe", "--format", "wb", "--ereignis", "vor"],
        WB.as_bytes(),
    );
    assert_eq!(
        r,
        (
            Some(0),
            "{\"entscheidung\":\"erlaubt\"}\n".to_owned(),
            String::new()
        )
    );
}

/// `nach` and `start` read stdin until the end or the limit and end with rc 0 without output; also with `--regeln` of a
/// file that does not exist, which these events never read.
#[test]
fn nach_und_start_ohne_wirkung() {
    for art in ["nach", "start"] {
        let r = lauf(
            &[
                "pruefe",
                "--format",
                "copilot",
                "--ereignis",
                art,
                "--regeln",
                "/gibt/es/nicht",
            ],
            b"{",
        );
        assert_eq!(r, (Some(0), String::new(), String::new()), "{art}");
        let gross = vec![b'a'; (8 << 20) + 10];
        let r = lauf(
            &["pruefe", "--format", "copilot", "--ereignis", art],
            &gross,
        );
        assert_eq!(r, (Some(0), String::new(), String::new()), "{art}");
    }
}

/// With stdin held open, `nach` and `start` end at the limit of 2000 ms with rc 0 and no output.
#[test]
fn nach_und_start_mit_offenem_stdin() {
    for art in ["nach", "start"] {
        let start = Instant::now();
        let mut kind = Command::new(BIN)
            .args(["pruefe", "--format", "copilot", "--ereignis", art])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("program starts");
        let mut ein = kind.stdin.take().expect("stdin");
        ein.write_all(b"{\"cwd\":").expect("write");
        while kind.try_wait().expect("wait").is_none() && start.elapsed() < Duration::from_secs(10)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        let dauer = start.elapsed();
        if dauer >= Duration::from_secs(10) {
            let _ = kind.kill();
        }
        drop(ein);
        let a = kind.wait_with_output().expect("output");
        assert_eq!(
            (a.status.code(), a.stdout.len(), a.stderr.len()),
            (Some(0), 0, 0),
            "{art}"
        );
        assert!(
            dauer >= Duration::from_millis(1900) && dauer <= Duration::from_millis(2500),
            "{art}: {dauer:?}"
        );
    }
}

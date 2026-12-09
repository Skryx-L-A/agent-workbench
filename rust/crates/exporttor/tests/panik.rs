//! The panic case against the built program (feature `pruefbau`, which the package never sets): a panic of the main thread after
//! the input was read, answered by the panic hook with rc 70, `et.intern` and no part of the panic.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const OPTIONEN: &str = r#"{"push_tor":{"zielrepos":["git.example.invalid/team/produkt"]}}"#;
const ANTWORT: &str = "{\"entscheidung\":\"abgelehnt\",\"code\":\"et.intern\",\"grund\":\"Interner Fehler\",\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}\n";

fn eingabe() -> String {
    format!(
        r#"{{"fassung":1,"seite":"push","projekt":"p1","kunde":null,"ziel":{{"url":"https://git.example.invalid/team/produkt.git","zweig":"feature/x","hauptzweig":"main"}},"commits":[{{"hash":"{}","nachricht":"PRJ-1 Text","autor":{{"name":"Mira Muster","mail":"mira.muster@example.invalid"}},"committer":{{"name":"Mira Muster","mail":"mira.muster@example.invalid"}}}}],"aenderungen":[],"freigabe":null}}"#,
        "1".repeat(40)
    )
}

fn lauf(panik: bool, name: &str) -> (Option<i32>, String, String) {
    let ordner: PathBuf =
        std::env::temp_dir().join(format!("wb-exporttor-panik-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("test folder");
    let optionen = ordner.join("optionen.json");
    std::fs::write(&optionen, OPTIONEN).expect("options file");
    let pflichten = ordner.join("pflichten.json");
    std::fs::write(
        &pflichten,
        r#"{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}"#,
    )
    .expect("duty file");
    let mut c = Command::new(env!("CARGO_BIN_EXE_wb-export-tor"));
    c.args(["pruefe", "--seite", "push", "--optionen"])
        .arg(&optionen)
        .arg("--pflichten")
        .arg(&pflichten)
        .env_remove("WB_EXPORT_TOR_TESTPANIK")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if panik {
        c.env("WB_EXPORT_TOR_TESTPANIK", "1");
    }
    let mut kind = c.spawn().expect("program starts");
    let mut ein = kind.stdin.take().expect("stdin");
    let _ = ein.write_all(eingabe().as_bytes());
    drop(ein);
    let a = kind.wait_with_output().expect("output");
    let _ = std::fs::remove_dir_all(&ordner);
    (
        a.status.code(),
        String::from_utf8_lossy(&a.stdout).into_owned(),
        String::from_utf8_lossy(&a.stderr).into_owned(),
    )
}

#[test]
fn panik_im_hauptfaden() {
    let r = lauf(true, "mit");
    assert_eq!(
        r,
        (
            Some(70),
            ANTWORT.to_owned(),
            "wb-export-tor: et.intern\n".to_owned()
        )
    );
}

#[test]
fn ohne_panik_keine_panikantwort() {
    let r = lauf(false, "ohne");
    assert_eq!(r.0, Some(0), "{r:?}");
    assert!(r.1.starts_with("{\"entscheidung\":\"erlaubt\""), "{r:?}");
    assert_eq!(r.2, "");
}

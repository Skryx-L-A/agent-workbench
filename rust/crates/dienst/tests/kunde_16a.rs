//! The converter `tests/werkzeug/kunde_16a.py` (stage 16a of contract 1; decision of the orchestrator, 04.12.2026) runs without the
//! repository: the test copies it and the cases into an empty temporary folder outside the repository, adds one case it must switch,
//! and checks the one line on standard output, the result, that the source stays as it is with `--ziel`, and that a second run
//! changes nothing. The cases of the repository are already switched: none is left. The test needs `python3`; without it it is red,
//! not skipped.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

struct Ordner(PathBuf);

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kopieren(von: &Path, nach: &Path) {
    std::fs::create_dir_all(nach).expect("folder");
    for e in std::fs::read_dir(von).expect("read_dir") {
        let e = e.expect("entry");
        std::fs::copy(e.path(), nach.join(e.file_name())).expect("copy");
    }
}

fn lauf(ort: &Path, args: &[&Path]) -> Output {
    Command::new("python3")
        .arg("-I")
        .arg(ort.join("kunde_16a.py"))
        .args(args)
        .current_dir(ort)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("python3")
}

fn zeile(o: &Output) -> String {
    assert!(
        o.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn lesen(p: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(p).expect("read")).expect("json")
}

#[test]
fn the_converter_runs_outside_the_repository() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let t = Ordner(std::env::temp_dir().join(format!("dienst-kunde16a-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&t.0);
    let (quelle, ziel) = (t.0.join("quelle"), t.0.join("ziel"));
    kopieren(&tests.join("faelle"), &quelle.join("faelle"));
    kopieren(&tests.join("erwartet"), &quelle.join("erwartet"));
    std::fs::copy(
        tests.join("werkzeug/kunde_16a.py"),
        t.0.join("kunde_16a.py"),
    )
    .expect("script");
    // the cases of the repository: nothing left to switch
    let o = lauf(&t.0, &[&quelle, Path::new("--pruefen")]);
    assert_eq!(
        (o.status.code(), zeile(&o)),
        (Some(0), "umgestellt: 0\n".to_owned())
    );
    // one case with a cloud start of a customer, and its expectation that names the customer
    let start = json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": "k-beispiel",
                       "arbeitsordner": "/tmp", "effort": null, "name": null});
    let fall = json!({"beschreibung": "x", "name": "neu_cloud_kunde", "schritte": [
        {"art": "Ereignis", "betrachter": "c1", "ereignis": {"art": "Starten", "kennung": "k", "start": start}}]});
    // the list of the sessions and the Bestand carry the customer as a text: without one they show "", never null; a row of
    // the screen that shows the start file follows the start
    let eintrag = json!({"id": "s-1", "kunde": "k-beispiel", "start": start});
    // (the last row is the widest, so the row with the start is not a full row that goes on in the next one)
    let startzeile =
        |kunde: &str| format!("START={{\"kunde\":{kunde},\"route\":\"cloud-beispiel\"}}");
    let breit = "E".repeat(80);
    let erwartet = json!({"ausgabe": {"liste": [{"id": "s-1", "kunde": "k-beispiel", "route": "cloud-beispiel"}],
        "nachrichten": [{"art": "Sitzungsliste", "sitzungen": [eintrag]}], "bestand": {"gestartet": 1, "sitzungen": [eintrag]},
        "zeilen": ["BEREIT", startzeile("\"k-beispiel\""), "ENDE", breit]}});
    let fall_datei = quelle.join("faelle/neu_cloud_kunde.json");
    let erw_datei = quelle.join("erwartet/neu_cloud_kunde.json");
    std::fs::write(&fall_datei, fall.to_string()).expect("case");
    std::fs::write(&erw_datei, erwartet.to_string()).expect("expectation");
    let o = lauf(&t.0, &[&quelle, Path::new("--pruefen")]);
    assert_eq!(
        (o.status.code(), zeile(&o)),
        (Some(1), "umgestellt: 1\n".to_owned())
    );
    let o = lauf(&t.0, &[&quelle, Path::new("--ziel"), &ziel]);
    assert_eq!(
        (o.status.code(), zeile(&o)),
        (Some(0), "umgestellt: 1\n".to_owned())
    );
    // the source stays as it is; the target holds every case and the switched one
    assert_eq!(lesen(&fall_datei), fall);
    assert_eq!(lesen(&erw_datei), erwartet);
    let anzahl = |p: &Path| std::fs::read_dir(p).expect("read_dir").count();
    assert_eq!(anzahl(&ziel.join("faelle")), anzahl(&quelle.join("faelle")));
    let neu = lesen(&ziel.join("faelle/neu_cloud_kunde.json"));
    assert_eq!(
        neu["schritte"][0]["ereignis"]["start"]["kunde"],
        Value::Null
    );
    assert_eq!(
        neu["schritte"][0]["ereignis"]["start"]["route"],
        json!("cloud-beispiel")
    );
    let neu_erw = lesen(&ziel.join("erwartet/neu_cloud_kunde.json"));
    let mut start_ohne = start.clone();
    start_ohne["kunde"] = Value::Null;
    let eintrag_ohne = json!({"id": "s-1", "kunde": "", "start": start_ohne});
    assert_eq!(
        neu_erw,
        json!({"ausgabe": {"liste": [{"id": "s-1", "kunde": null, "route": "cloud-beispiel"}],
            "nachrichten": [{"art": "Sitzungsliste", "sitzungen": [eintrag_ohne]}], "bestand": {"gestartet": 1, "sitzungen": [eintrag_ohne]},
            "zeilen": ["BEREIT", startzeile("null"), "ENDE", breit]}})
    );
    // a second run changes nothing
    let o = lauf(&t.0, &[&ziel, Path::new("--pruefen")]);
    assert_eq!(
        (o.status.code(), zeile(&o)),
        (Some(0), "umgestellt: 0\n".to_owned())
    );
    let o = lauf(&t.0, &[&ziel]);
    assert_eq!(
        (o.status.code(), zeile(&o)),
        (Some(0), "umgestellt: 0\n".to_owned())
    );
    assert_eq!(lesen(&ziel.join("faelle/neu_cloud_kunde.json")), neu);
}

//! The deadline of a step `Warte` judges progress, not the total time (contract `traeger`, Nachtrag "Frist nach Fortschritt"):
//! the start of a child before its first byte counts as progress, a child that wrote and then stands still ends after the
//! deadline, and every step ends at the upper limit of six deadlines, also when the child writes without end. The children are
//! small shell scripts in the place of the program `tr` (the case starts `<exe> --kind <name>`; the script ignores both).
//!
//! The times hold on a loaded machine (a whole workspace test run beside them): the deadline is 1 s, so a slow fork of
//! `sleep` between two lines does not tear it; each time is measured from the event it is about (the standstill from the
//! last byte, which the child marks in a file); the upper limit is checked only as an upper bound with a wide margin. A child
//! that hangs still fails every test that is about it.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

/// The deadline of the steps in these tests; the upper limit is six of them.
const FRIST: Duration = Duration::from_secs(1);
const OBERGRENZE: Duration = Duration::from_secs(6);
/// How long the test waits for a case at all: far beyond the upper limit, so only a step that never ends hits it.
const WARTEN_HOECHSTENS: Duration = Duration::from_secs(30);

/// A throw-away script below the temporary folder, removed at the end.
struct Skript(PathBuf);

impl Skript {
    fn neu(name: &str, rumpf: &str) -> Self {
        let ordner = std::env::temp_dir().join(format!("trfrist-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&ordner).expect("folder");
        let pfad = ordner.join("kind.sh");
        std::fs::write(&pfad, format!("#!/bin/sh\n{rumpf}\n")).expect("script");
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
        Self(pfad)
    }

    /// The file the script touches with `: > "${0%/*}/marke"` just before it writes its last byte.
    fn marke(&self) -> SystemTime {
        let pfad = self.0.with_file_name("marke");
        std::fs::metadata(&pfad)
            .and_then(|m| m.modified())
            .expect("the child wrote its mark")
    }
}

impl Drop for Skript {
    fn drop(&mut self) {
        if let Some(ordner) = self.0.parent() {
            let _ = std::fs::remove_dir_all(ordner);
        }
    }
}

/// The result of a case with one step `Warte`.
struct Lauf {
    schritt: Value,
    /// From the start of the case to its result.
    dauer: Duration,
    /// When the case returned its result.
    ende: SystemTime,
}

/// Runs a case with one step `Warte` for `text` against the script, on a thread of its own (a step that never ends fails the
/// test after [`WARTEN_HOECHSTENS`] instead of holding it).
fn warte_auf(skript: &Skript, text: &str) -> Lauf {
    let fall = json!({
        "art": "kind",
        "groesse": [30, 8],
        "start": {"kind": "x", "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}},
        "schritte": [{"art": "Warte", "bis": {"text": text}}],
    });
    let daten = serde_json::to_vec(&fall).expect("JSON");
    let exe = skript.0.clone();
    let (sender, empfaenger) = channel();
    std::thread::spawn(move || {
        let anfang = Instant::now();
        let ist = traeger::laufen_mit_frist(&daten, &exe, FRIST).expect("valid case");
        let _ = sender.send(Lauf {
            schritt: ist["ergebnisse"][0].clone(),
            dauer: anfang.elapsed(),
            ende: SystemTime::now(),
        });
    });
    empfaenger
        .recv_timeout(WARTEN_HOECHSTENS)
        .expect("the step ends within the time of the test")
}

/// The case of the Mac (29.11.2026): the child writes its first byte only after two deadlines. Its start is progress, so the
/// step reaches the goal. The old rule ended it after one deadline with `zeit`.
#[test]
fn der_start_vor_dem_ersten_byte_zaehlt_als_fortschritt() {
    let s = Skript::neu("start", "sleep 2\nprintf 'DA\\r\\n'\nexec sleep 30");
    let lauf = warte_auf(&s, "DA");
    assert_eq!(lauf.schritt["ok"], json!(true), "{}", lauf.schritt);
    assert!(lauf.dauer >= FRIST * 2, "{:?}", lauf.dauer);
}

/// Output is progress: a child that writes a line every 200 ms reaches its goal after more than two deadlines.
#[test]
fn jede_ausgabe_beginnt_die_frist_neu() {
    let s = Skript::neu(
        "ausgabe",
        "i=0\nwhile [ $i -lt 12 ]; do printf 'x\\r\\n'; sleep 0.2; i=$((i+1)); done\nprintf 'DA\\r\\n'\nexec sleep 30",
    );
    let lauf = warte_auf(&s, "DA");
    assert_eq!(lauf.schritt["ok"], json!(true), "{}", lauf.schritt);
    assert!(lauf.dauer >= FRIST * 2, "{:?}", lauf.dauer);
}

/// Gegenprobe `stillstand_gruen`: a child that wrote and then stands still ends with `zeit` one deadline after its last byte,
/// long before the upper limit. The time counts from the mark the child set just before that byte, not from the start of
/// the case, so a slow start does not count.
#[test]
fn nach_dem_ersten_byte_endet_ein_stillstand_nach_der_frist() {
    let s = Skript::neu(
        "stillstand",
        ": > \"${0%/*}/marke\"\nprintf 'x\\r\\n'\nexec sleep 30",
    );
    let lauf = warte_auf(&s, "NIE");
    assert_eq!(lauf.schritt["fehler"], json!("zeit"), "{}", lauf.schritt);
    let stillstand = lauf
        .ende
        .duration_since(s.marke())
        .expect("the mark lies before the end");
    assert!(stillstand >= FRIST, "{stillstand:?}");
    assert!(
        stillstand < FRIST * 3,
        "a standstill ends one deadline after the last byte: {stillstand:?}"
    );
}

/// Gegenprobe `obergrenze_fehlt`: a child that writes without end and never reaches the goal ends with `zeit` at the upper
/// limit.
#[test]
fn endlose_ausgabe_ohne_ziel_endet_an_der_obergrenze() {
    let s = Skript::neu("endlos", "while :; do printf 'x\\r\\n'; sleep 0.05; done");
    let lauf = warte_auf(&s, "NIE");
    assert_eq!(lauf.schritt["fehler"], json!("zeit"), "{}", lauf.schritt);
    assert!(lauf.dauer >= OBERGRENZE, "{:?}", lauf.dauer);
    assert!(lauf.dauer < OBERGRENZE + FRIST * 3, "{:?}", lauf.dauer);
}

/// A child that never writes a byte stays in its start; it ends with `zeit` at the upper limit, red as before.
#[test]
fn ein_kind_das_nie_schreibt_endet_an_der_obergrenze() {
    let s = Skript::neu("nie", "exec sleep 30");
    let lauf = warte_auf(&s, "NIE");
    assert_eq!(lauf.schritt["fehler"], json!("zeit"), "{}", lauf.schritt);
    assert!(lauf.dauer >= OBERGRENZE, "{:?}", lauf.dauer);
    assert!(lauf.dauer < OBERGRENZE + FRIST * 3, "{:?}", lauf.dauer);
}

//! DI12 point 15b (decision of the orchestrator, 03.12.2026): the socket folder `<lauf.laufzeit>/s-<n>` of a session whose watcher was
//! ended with SIGKILL. Nobody removes it; after a restart the service counts from `s-1` again. Without point 15b the folder kept its
//! number taken for good (with `lauf.laufzeit`) or the start of `werkbank-lauf` met it and ended with 69 `lauf.suche_fehlt` (without the
//! key). The child here does what step 7 of `werkbank-lauf` does with the folder: it makes it exclusively (`mkdir`, else 69) and binds a
//! socket in it, which stays as a file when the child ends without cleaning up.
#![cfg(unix)] // Unix only; under Windows `werkbank-lauf` makes no socket folder (contract section 21)
#![cfg(feature = "pruefbau")] // the fixed child program `--kind lauf` exists in the test build only

mod gemeinsam;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

/// The folder `lauf.laufzeit` of the case (0700, own user).
fn laufzeit(w: &Wegwerf) -> PathBuf {
    let lz = w.0.join("l");
    std::fs::create_dir(&lz).expect("laufzeit");
    std::fs::set_permissions(&lz, std::fs::Permissions::from_mode(0o700)).expect("mode");
    lz
}

/// The program of the sessions: makes `<lz>/<sitzung>` exclusively (exit 69 when it exists, as `lauf.suche_fehlt`), binds `such.sock`
/// in it and leaves both behind (the watcher that would remove them is gone), then runs the fixed child `lauf`.
fn programm(w: &Wegwerf, lz: &Path) -> String {
    let pfad = w.0.join("laufkind-sockel.sh");
    std::fs::write(
        &pfad,
        format!(
            "#!/bin/sh\nfor f; do :; done\nsid=$(basename \"$(dirname \"$f\")\")\nmkdir -m 700 \"{lz}/$sid\" || exit 69\ncd \"{lz}/$sid\" || exit 70\n/usr/bin/python3 -I -c 'import socket; socket.socket(socket.AF_UNIX).bind(\"such.sock\")' || exit 70\ncd / || exit 70\nexec {DIENST} --kind lauf \"$0\" \"$@\"\n",
            lz = lz.display()
        ),
    )
    .expect("script");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// A start file with `lauf`, no first session, the program above and `lauf.laufzeit` when `mit_schluessel`.
fn lauf_start(w: &Wegwerf, lz: &Path, mit_schluessel: bool) -> Value {
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    // Nachtrag "Arbeitskopie nach E4" point 4: the service writes the settings file only with the mode 0600
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm(w, lz),
        "env": {"KIND_PLAN": json!({"*": {"modus": "ende", "code": 0}}).to_string(), "LC_ALL": "C.UTF-8"},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
    });
    if mit_schluessel {
        start["lauf"]["laufzeit"] = json!(lz.to_string_lossy());
    }
    start
}

/// Sends `Starten` and returns the identifier of `Gestartet` or the refusal.
fn starten(p: &mut Probe) -> Result<String, Value> {
    let (n_nachrichten, n_ablehnungen) = (p.nachrichten.len(), p.ablehnungen.len());
    let start = json!({"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": "k-beispiel", "arbeitsordner": "/tmp"});
    p.ereignis(&json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": start}));
    let fertig = p.warte(Duration::from_secs(10), |p| {
        p.ablehnungen.len() > n_ablehnungen
            || p.nachrichten[n_nachrichten..]
                .iter()
                .any(|m| m["art"] == "Gestartet")
    });
    assert!(fertig, "no answer to Starten");
    if let Some(g) = p.nachrichten[n_nachrichten..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
    {
        return Ok(g["sitzung"].as_str().expect("id").to_owned());
    }
    Err(json!(p.ablehnungen.last()))
}

/// The entry of `id` in the last list of sessions, once its `zustand` is `beendet`.
fn warte_beendet(p: &mut Probe, id: &str) -> Value {
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        let _ = p.zustand();
        let liste = p
            .nachrichten
            .iter()
            .rev()
            .find(|m| m["art"] == "Sitzungsliste")
            .and_then(|m| m["sitzungen"].as_array().cloned())
            .unwrap_or_default();
        if let Some(s) = liste.iter().find(|s| s["id"] == id)
            && s["zustand"] == "beendet"
        {
            return s.clone();
        }
        assert!(Instant::now() < ende, "{id} did not end: {liste:?}");
        p.lesen(Duration::from_millis(50));
    }
}

/// Runs the session `s-<n>` to its end: subscribe, wait for `BEREIT`, send the start byte. Returns the entry of the list.
fn bis_zum_ende(p: &mut Probe, id: &str) -> Value {
    p.ereignis(&json!({"art": "Abo", "sitzung": id, "an": true, "spalten": 40, "zeilen": 10}));
    let ende = Instant::now() + Duration::from_secs(15);
    let mut t = 0;
    loop {
        let z = p.zustand();
        if z["dienst"]["traeger_zeilen"][id][0] == "BEREIT" {
            break;
        }
        assert!(Instant::now() < ende, "{id} shows no BEREIT: {z}");
        t += 100;
        p.uhr(t);
        p.lesen(Duration::from_millis(50));
    }
    p.ereignis(&json!({"art": "Text", "sitzung": id, "text": "g"}));
    warte_beendet(p, id)
}

/// The names in a folder, sorted.
fn namen_in(ordner: &Path) -> Vec<String> {
    let mut namen: Vec<String> = std::fs::read_dir(ordner)
        .expect("dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    namen.sort();
    namen
}

/// The finding: the first run leaves `<lz>/s-1` with a dead socket (the watcher was killed). After the restart the service hands out
/// `s-1` again, removes the orphaned folder first, and the child makes its folder anew (code 0, not 69). Before point 15b the service
/// skipped to `s-2` and the folder of `s-1` stayed for good.
#[test]
fn nach_dem_neustart_raeumt_der_dienst_den_verwaisten_socketordner_der_nummer() {
    let w = Wegwerf::neu("sockel-neustart");
    let lz = laufzeit(&w);
    let start = lauf_start(&w, &lz, true);
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    assert_eq!(starten(&mut v).as_deref(), Ok("s-1"));
    assert_eq!(bis_zum_ende(&mut v, "s-1")["code"], json!(0));
    drop(v);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    drop(p);
    // nobody removed the folder: it holds the dead socket
    assert_eq!(namen_in(&lz.join("s-1")), ["such.sock"]);
    let alt = std::fs::metadata(lz.join("s-1")).expect("folder");
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    assert_eq!(
        starten(&mut v).as_deref(),
        Ok("s-1"),
        "the orphaned folder does not keep s-1"
    );
    assert_eq!(
        bis_zum_ende(&mut v, "s-1")["code"],
        json!(0),
        "no code 69: the old folder was gone before the child made its own"
    );
    drop(v);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    let neu = std::fs::metadata(lz.join("s-1")).expect("folder of the second run");
    assert_ne!(
        std::os::unix::fs::MetadataExt::ino(&neu),
        std::os::unix::fs::MetadataExt::ino(&alt),
        "a new folder"
    );
    assert_eq!(namen_in(&lz), ["s-1"]);
}

/// The boundary of the finding: without `lauf.laufzeit` the service does not know the folder, hands out `s-1`, and the child meets the
/// old folder and ends with 69 (`lauf.suche_fehlt` in `werkbank-lauf`). The folder stays; the package always writes the key.
#[test]
fn ohne_den_schluessel_endet_der_start_am_alten_ordner_mit_69() {
    let w = Wegwerf::neu("sockel-ohne");
    let lz = laufzeit(&w);
    let alt = lz.join("s-1");
    std::fs::create_dir(&alt).expect("dir");
    std::fs::set_permissions(&alt, std::fs::Permissions::from_mode(0o700)).expect("mode");
    drop(std::os::unix::net::UnixListener::bind(alt.join("such.sock")).expect("bind"));
    let mut p = Prozess::starten(&w, &lauf_start(&w, &lz, false));
    let mut v = Probe::neu(&w.socket(), false);
    assert_eq!(starten(&mut v).as_deref(), Ok("s-1"));
    assert_eq!(warte_beendet(&mut v, "s-1")["code"], json!(69));
    drop(v);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    assert_eq!(namen_in(&alt), ["such.sock"]);
}

/// A search that outlived its watcher still listens in `<lz>/s-1`: the folder has an owner, stays untouched, and `s-1` stays taken.
#[test]
fn ein_lebender_hoerer_haelt_seinen_ordner_und_seine_nummer() {
    let w = Wegwerf::neu("sockel-lebt");
    let lz = laufzeit(&w);
    let alt = lz.join("s-1");
    std::fs::create_dir(&alt).expect("dir");
    std::fs::set_permissions(&alt, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let hoerer = std::os::unix::net::UnixListener::bind(alt.join("such.sock")).expect("bind");
    let mut p = Prozess::starten(&w, &lauf_start(&w, &lz, true));
    let mut v = Probe::neu(&w.socket(), false);
    assert_eq!(starten(&mut v).as_deref(), Ok("s-2"));
    assert_eq!(bis_zum_ende(&mut v, "s-2")["code"], json!(0));
    drop(v);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    assert_eq!(namen_in(&alt), ["such.sock"]);
    assert!(hoerer.local_addr().is_ok(), "the listener still holds it");
    assert_eq!(namen_in(&lz), ["s-1", "s-2"]);
}

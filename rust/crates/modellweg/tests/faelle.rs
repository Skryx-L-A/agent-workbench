//! The visible cases of contract 8 (`rust/spec/modellweg/faelle/`): every case of the four files runs here.
//! Requests and answers run through the library against a scripted target (no network); the call and the key file also
//! run through the program itself.
//!
//! The call and the key file have a form for each system. Under Unix they run the cases of `aufruf.json` (also through the
//! program). Under Windows they run the cases of `aufruf-windows.json` through the library, without a process (section
//! 17a.7): a path without the form of the system (stream, UNC, device path) ends the call with exit 64. The list of the key
//! file (VM-S1 to VM-S15) stays with the cases of the VM block. Every other test runs on both systems, and so does the check
//! of the Windows paths against the rule of the library.
#![allow(
    clippy::many_single_char_names,
    reason = "short names for case, answer, line and process keep the tables of the tests readable"
)]

mod gemeinsam;

use std::ffi::OsString;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use formate::kette::{NULL_HASH, pruefe, sha256_hex};
use gemeinsam::{
    Antwort, FRIST, Skript, Wegwerf, anfrage, dienst, dienst_pfad_voll, fall_datei, latin1, text,
    zeilen,
};
#[cfg(unix)]
use gemeinsam::{Prozess, argv, lauf_bis_ende};
use modellweg::aufruf::{self, Aufruffehler};
use modellweg::betriebsart::openai_lokal::Optionen;
use modellweg::dienst::{Dienst, Lage};
use modellweg::kosten::{Kosten, Preis};
use modellweg::pfad::{pfad_feld, pfad_feld_ok};
use modellweg::protokoll::{Modellweg, anhaengen_modellweg, zeile_modellweg};
use modellweg::schluessel::{self, Schluesselfehler};
use modellweg::ziel::{Verbinder, Verbindung, Ziel, Zielfehler};
use serde_json::Value;

fn args(v: &Value) -> Vec<OsString> {
    v.as_array()
        .expect("argv")
        .iter()
        .map(|a| OsString::from(text(a)))
        .collect()
}

#[test]
#[cfg(unix)]
fn aufruf_cases() {
    let f = fall_datei("aufruf.json");
    let faelle = f["aufruf"].as_array().expect("cases");
    assert!(faelle.len() >= 26, "{}", faelle.len());
    let p = fall_datei("probelauf.json");
    let probelauf = p["aufruf"].as_array().expect("cases");
    assert_eq!(probelauf.len(), 16);
    for fall in faelle.iter().chain(probelauf) {
        let name = text(&fall["name"]);
        let argv = args(&fall["argv"]);
        // Where mode 2 is built (Linux), a case with `erwartet_gebaut` expects that (contract 8, sections 2 and 13.5).
        let e = match fall.get("erwartet_gebaut") {
            Some(gebaut) if cfg!(target_os = "linux") => gebaut,
            _ => &fall["erwartet"],
        };
        let ist = aufruf::lies(&argv);
        if e["bis_schritt"] == "aufruf_gut" {
            assert!(ist.is_ok(), "{name}: {ist:?}");
            continue;
        }
        let code = text(&e["stderr"])
            .split(':')
            .next()
            .expect("code")
            .to_owned();
        let soll = match code.as_str() {
            "mw.aufruf" => Aufruffehler::Aufruf,
            "mw.betriebsart_unbekannt" => Aufruffehler::BetriebsartUnbekannt,
            "mw.probelauf_aufruf" => Aufruffehler::ProbelaufAufruf,
            anders => panic!("{name}: code {anders}"),
        };
        assert_eq!(ist.err(), Some(soll), "{name}");
        let (exit, out, err) = lauf_bis_ende(&argv);
        assert_eq!(i64::from(exit), e["exit"].as_i64().expect("exit"), "{name}");
        assert_eq!(out, latin1(text(&e["stdout"])), "{name}");
        assert_eq!(err, latin1(text(&e["stderr"])), "{name}");
    }
}

/// Makes the key file of a case at `pfad` and returns the uid it must belong to.
#[cfg(unix)]
fn schluesseldatei(w: &Wegwerf, pfad: &std::path::Path, d: &Value) -> u32 {
    let eigene = rustix::process::getuid().as_raw();
    let modus = |p: &std::path::Path| {
        let m = u32::from_str_radix(text(&d["modus"]), 8).expect("mode");
        fs::set_permissions(p, fs::Permissions::from_mode(m)).expect("chmod");
    };
    match text(&d["art"]) {
        "datei" => {
            fs::write(pfad, latin1(text(&d["inhalt"]))).expect("write");
            modus(pfad);
        }
        "link" => {
            let ziel = w.pfad("linkziel");
            fs::write(&ziel, latin1(text(&d["inhalt"]))).expect("write");
            modus(&ziel);
            std::os::unix::fs::symlink(&ziel, pfad).expect("symlink");
        }
        "ordner" => {
            fs::create_dir(pfad).expect("folder");
            modus(pfad);
        }
        "fehlt" => {}
        anders => panic!("art {anders}"),
    }
    if d["eigen"] == false {
        eigene + 1
    } else {
        eigene
    }
}

#[test]
#[cfg(unix)]
fn schluesseldatei_cases() {
    let f = fall_datei("aufruf.json");
    for fall in f["schluesseldatei"].as_array().expect("cases") {
        let name = text(&fall["name"]);
        let e = &fall["erwartet"];
        let w = Wegwerf::neu("sd");
        let pfad = w.pfad("modellweg.schluessel");
        let uid = schluesseldatei(&w, &pfad, &fall["datei"]);
        let ist = schluessel::lies(&pfad, uid);
        if e["gueltig"] == true {
            let k = ist.unwrap_or_else(|f| panic!("{name}: {f:?}"));
            assert_eq!(k.bytes(), gemeinsam::SCHLUESSEL.as_bytes(), "{name}");
        } else {
            let soll = match text(&e["stderr"]).split(':').next() {
                Some("mw.schluessel_datei") => Schluesselfehler::Datei,
                Some("mw.schluessel_form") => Schluesselfehler::Form,
                anders => panic!("{name}: {anders:?}"),
            };
            assert_eq!(ist.err(), Some(soll), "{name}");
        }
        if fall["datei"]["eigen"] == false {
            continue;
        }
        let socket = w.pfad("s.sock");
        let a = argv(&socket, "http://127.0.0.1:9/v1", &pfad, &w.protokoll());
        if e["gueltig"] == true {
            let (mut p, erste) = Prozess::start(&a, &[]);
            assert_eq!(erste, "{\"bereit\":true}", "{name}");
            assert_eq!(p.beende(), Some(0), "{name}");
        } else {
            let (exit, out, err) = lauf_bis_ende(&a);
            assert_eq!(i64::from(exit), e["exit"].as_i64().expect("exit"), "{name}");
            assert_eq!(out, latin1(text(&e["stdout"])), "{name}");
            assert_eq!(err, latin1(text(&e["stderr"])), "{name}");
            assert!(!socket.exists(), "{name}");
        }
    }
}

/// Mode 2 is built where `openssl` is: Linux and `x86_64-pc-windows-gnu` (contract 8, section 17a.10, point 9). Everywhere
/// else, also under `x86_64-pc-windows-msvc`, the call refuses it as not built (`mw.betriebsart_unbekannt`, 64); where it is
/// built, the call without its options is `mw.aufruf`.
#[test]
fn mode_2_only_where_it_is_built() {
    let gebaut = cfg!(any(target_os = "linux", all(windows, target_env = "gnu")));
    let ist = aufruf::lies(&[
        OsString::from("--betriebsart"),
        OsString::from("kopf-einsetzen"),
    ]);
    let soll = if gebaut {
        Aufruffehler::Aufruf
    } else {
        Aufruffehler::BetriebsartUnbekannt
    };
    assert_eq!(ist.err(), Some(soll));
}

/// The call under Windows (contract 8, sections 17a.3 and 17a.7): every case of `aufruf-windows.json` through the library,
/// without a process. The valid call passes; a key file with a stream, a UNC path or a device path ends it with
/// `mw.aufruf` (VM-S11a, VM-S11b, VM-S12b), before step 3, so the file is never opened.
#[test]
#[cfg(windows)]
fn aufruf_cases() {
    let f = fall_datei("aufruf-windows.json");
    let faelle = f["aufruf"].as_array().expect("cases");
    assert_eq!(faelle.len(), 4);
    for fall in faelle {
        let name = text(&fall["name"]);
        let e = &fall["erwartet"];
        let ist = aufruf::lies(&args(&fall["argv"]));
        if e["bis_schritt"] == "aufruf_gut" {
            assert!(ist.is_ok(), "{name}: {ist:?}");
            continue;
        }
        let soll = match text(&e["stderr"]).split(':').next() {
            Some("mw.aufruf") => Aufruffehler::Aufruf,
            anders => panic!("{name}: code {anders:?}"),
        };
        assert_eq!(e["exit"], 64, "{name}");
        assert_eq!(ist.err(), Some(soll), "{name}");
    }
}

/// The key file under Windows without a list (contract 8, section 17a.7): a path without the form of the system reaches no
/// call of the system in `schluessel::lies` either (the second barrier, `Form` of `winsys`), and the refusal is
/// `mw.schluessel_datei`. The cases with a list (VM-S1 to VM-S15) run in the VM block.
#[test]
#[cfg(windows)]
fn schluesseldatei_cases() {
    let f = fall_datei("aufruf-windows.json");
    let faelle = f["schluesseldatei"].as_array().expect("cases");
    assert_eq!(faelle.len(), 3);
    for fall in faelle {
        let name = text(&fall["name"]);
        let e = &fall["erwartet"];
        assert_eq!(
            text(&e["stderr"]).split(':').next(),
            Some("mw.schluessel_datei"),
            "{name}"
        );
        let ist = schluessel::lies(std::path::Path::new(text(&fall["pfad"])));
        assert_eq!(ist.err(), Some(Schluesselfehler::Datei), "{name}");
    }
}

/// The paths of `aufruf-windows.json` against the rule of the call under Windows (`aufruf::pfad_ok_windows`), on every
/// system: the paths of the valid call have the form, the path of each refused case has none.
#[test]
fn windows_call_paths_have_the_form_of_the_system() {
    let f = fall_datei("aufruf-windows.json");
    let wert = |argv: &Value, option: &str| -> String {
        let a = argv.as_array().expect("argv");
        let i = a.iter().position(|x| x == option).expect("option");
        text(&a[i + 1]).to_owned()
    };
    for fall in f["aufruf"].as_array().expect("cases") {
        let name = text(&fall["name"]);
        let gut = fall["erwartet"]["bis_schritt"] == "aufruf_gut";
        let schluessel = wert(&fall["argv"], "--schluessel-datei");
        let protokoll = wert(&fall["argv"], "--protokoll");
        assert!(
            aufruf::pfad_ok_windows(&protokoll, aufruf::PFAD_MAX),
            "{name}"
        );
        assert_eq!(
            aufruf::pfad_ok_windows(&schluessel, aufruf::PFAD_MAX),
            gut,
            "{name}"
        );
    }
    for fall in f["schluesseldatei"].as_array().expect("cases") {
        let name = text(&fall["name"]);
        assert!(
            !aufruf::pfad_ok_windows(text(&fall["pfad"]), aufruf::PFAD_MAX),
            "{name}"
        );
    }
}

/// The case `ausgelastet`: eight requests wait at a closed target, the ninth gets 429 without touching it.
fn ausgelastet(w: &Wegwerf, lage: &Value, roh: &[u8]) -> (Vec<u8>, usize) {
    let tor = Arc::new((Mutex::new(false), Condvar::new()));
    let skript = Skript {
        tor: Some(Arc::clone(&tor)),
        ..Skript::ok()
    };
    let d = dienst(
        w,
        text(&lage["ziel"]),
        text(&lage["modell"]),
        text(&lage["schluessel"]),
        Box::new(skript.clone()),
    );
    let laufend = usize::try_from(lage["laufend"].as_u64().expect("laufend")).expect("small");
    let faeden: Vec<_> = (0..laufend)
        .map(|_| {
            let d = Arc::clone(&d);
            let roh = roh.to_vec();
            std::thread::spawn(move || anfrage(&d, &roh))
        })
        .collect();
    let ende = Instant::now() + FRIST;
    while skript.verbunden.load(Ordering::SeqCst) < laufend {
        assert!(
            Instant::now() < ende,
            "the requests did not reach the target"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let antwort = anfrage(&d, roh);
    let beruehrt = skript.verbunden.load(Ordering::SeqCst) - laufend;
    skript.oeffnen();
    for f in faeden {
        let a = Antwort::lies(&f.join().expect("thread"));
        assert_eq!(a.status, 200);
    }
    (antwort, beruehrt)
}

#[test]
fn anfragen_cases() {
    let f = fall_datei("anfragen.json");
    let faelle = f["faelle"].as_array().expect("cases");
    assert_eq!(faelle.len(), 27);
    for fall in faelle {
        let name = text(&fall["name"]);
        let lage = &fall["lage"];
        let e = &fall["erwartet"];
        assert_eq!(lage["betriebsart"], "openai-lokal", "{name}");
        let roh = latin1(text(&fall["anfrage"]));
        let w = Wegwerf::neu("an");
        let (antwort, beruehrt, skript) = if lage["laufend"].as_u64() > Some(0) {
            let (a, b) = ausgelastet(&w, lage, &roh);
            (a, b, None)
        } else {
            let skript = Skript::ok();
            let d = dienst(
                &w,
                text(&lage["ziel"]),
                text(&lage["modell"]),
                text(&lage["schluessel"]),
                Box::new(skript.clone()),
            );
            if lage["protokoll_ok"] == false {
                fs::remove_dir_all(w.protokoll()).expect("remove the protocol folder");
                let erste = Antwort::lies(&anfrage(&d, b"GET /x HTTP/1.1\r\n\r\n"));
                assert_eq!(erste.status, 404, "{name}");
                w.protokoll();
            }
            let a = anfrage(&d, &roh);
            let b = skript.verbunden.load(Ordering::SeqCst);
            (a, b, Some(skript))
        };
        let antwort = Antwort::lies(&antwort);
        let alle = zeilen(&w.protokoll());
        if e["ziel_beruehrt"] == true {
            let skript = skript.expect("script");
            assert_eq!(
                skript.gesehen(),
                vec![latin1(text(&e["an_ziel"]))],
                "{name}"
            );
            assert_eq!(
                (antwort.status, antwort.koerper.as_slice()),
                (200, &b"{}"[..]),
                "{name}"
            );
            assert_eq!(alle.len(), 1, "{name}");
            assert_eq!(alle[0]["ergebnis"], "weitergereicht", "{name}");
            continue;
        }
        assert_eq!(beruehrt, 0, "{name}: the target was touched");
        assert_eq!(
            i64::from(antwort.status),
            e["status"].as_i64().expect("status"),
            "{name}"
        );
        assert_eq!(antwort.koerper, latin1(text(&e["koerper"])), "{name}");
        assert_eq!(
            antwort.ohne_rahmung(),
            vec![("content-type".to_owned(), "application/json".to_owned())],
            "{name}"
        );
        if e["zeile"].is_null() {
            assert!(alle.is_empty(), "{name}: {alle:?}");
            continue;
        }
        let z = &alle[0];
        for feld in [
            "ergebnis",
            "grund",
            "status",
            "pfad",
            "host",
            "projekt",
            "startlast",
            "kosten",
            "waehrung",
            "einheit",
        ] {
            assert_eq!(z[feld], e["zeile"][feld], "{name}: {feld}");
        }
        assert_eq!(z["modell"], lage["modell"], "{name}");
        assert_eq!(
            (z["token_ein"].is_null(), z["token_aus"].is_null()),
            (true, true),
            "{name}"
        );
        assert_eq!(z["betriebsart"], "openai-lokal", "{name}");
        assert_eq!(z["zeit"], "2026-11-20T15:00:00.000Z", "{name}");
    }
}

#[test]
fn antworten_cases() {
    let f = fall_datei("antworten.json");
    let schluessel = text(&f["schluessel"]);
    let faelle = f["faelle"].as_array().expect("cases");
    // 11 cases and 10 for the forms of the key (section 7, amendment of 01.12.2026)
    assert_eq!(faelle.len(), 21);
    for fall in faelle {
        let name = text(&fall["name"]);
        let ziel = &fall["ziel"];
        let mut kopf = format!("HTTP/1.1 {} X\r\n", ziel["status"]);
        for k in ziel["kopf"].as_array().expect("head") {
            kopf.push_str(text(&k[0]));
            kopf.push_str(": ");
            kopf.push_str(text(&k[1]));
            kopf.push_str("\r\n");
        }
        kopf.push_str("\r\n");
        let mut teile = vec![latin1(&kopf)];
        teile.extend(
            ziel["teile"]
                .as_array()
                .expect("parts")
                .iter()
                .map(|t| latin1(text(t))),
        );
        let w = Wegwerf::neu("aw");
        let skript = Skript::antwortet(teile);
        let d = dienst(
            &w,
            "https://modelle.firma.beispiel.invalid/v1",
            gemeinsam::MODELL,
            schluessel,
            Box::new(skript),
        );
        let roh = anfrage(&d, &gemeinsam::post(&koerper_mit_werkzeugen(), ""));
        let e = &fall["erwartet"];
        let h = &e["an_harness"];
        let a = Antwort::lies(&roh);
        assert_eq!(
            i64::from(a.status),
            h["status"].as_i64().expect("status"),
            "{name}"
        );
        let kopf_soll: Vec<(String, String)> = h["kopf"]
            .as_array()
            .expect("head")
            .iter()
            .map(|k| (text(&k[0]).to_owned(), text(&k[1]).to_owned()))
            .collect();
        assert_eq!(a.ohne_rahmung(), kopf_soll, "{name}");
        let koerper_soll = match text(&h["art"]) {
            "abgerissen" => &h["gesendet"],
            _ => &h["koerper"],
        };
        assert_eq!(
            String::from_utf8_lossy(&a.koerper),
            String::from_utf8_lossy(&latin1(text(koerper_soll))),
            "{name}"
        );
        // a torn-down answer must not look complete to the harness: it ends without the last chunk
        assert_eq!(
            a.abgeschlossen,
            text(&h["art"]) != "abgerissen",
            "{name}: last chunk"
        );
        assert!(!gemeinsam::enthaelt(&roh, schluessel.as_bytes()), "{name}");
        let alle = zeilen(&w.protokoll());
        assert_eq!(alle.len(), 1, "{name}");
        for feld in [
            "ergebnis",
            "grund",
            "status",
            "token_ein",
            "token_aus",
            "pfad",
            "host",
            "projekt",
            "startlast",
            "kosten",
            "waehrung",
            "einheit",
        ] {
            assert_eq!(alle[0][feld], e["zeile"][feld], "{name}: {feld}");
        }
    }
}

/// The answer of a target whose body has `laenge` bytes after its head, of which only `koerper` comes before it closes.
fn antwort_mit_laenge(laenge: usize, koerper: &str) -> Antwort {
    Antwort::lies(&roh_vom_ziel(&format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {laenge}\r\n\r\n{koerper}"
    )))
}

/// The raw bytes to the harness when the target sends `ziel`.
fn roh_vom_ziel(ziel: &str) -> Vec<u8> {
    let f = fall_datei("antworten.json");
    let schluessel = text(&f["schluessel"]);
    let w = Wegwerf::neu("rl");
    let d = dienst(
        &w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        schluessel,
        Box::new(Skript::antwortet(vec![ziel.as_bytes().to_vec()])),
    );
    anfrage(&d, &gemeinsam::post(&gemeinsam::koerper("Hallo"), ""))
}

/// The line of a harness that broke off: `abgelehnt` with `mw.harness_abriss`, the status of the target, no tokens.
#[cfg(unix)]
fn harness_abriss_zeile(w: &Wegwerf) {
    let alle = zeilen(&w.protokoll());
    assert_eq!(alle.len(), 1, "{alle:?}");
    assert_eq!(alle[0]["ergebnis"], "abgelehnt");
    assert_eq!(alle[0]["grund"], "mw.harness_abriss");
    assert_eq!(alle[0]["status"], 200);
    assert_eq!(alle[0]["token_ein"], Value::Null);
    assert_eq!(alle[0]["token_aus"], Value::Null);
}

/// The service with a target that answers 200 with `koerper`.
#[cfg(unix)]
fn dienst_mit_koerper(w: &Wegwerf, koerper: &str) -> Arc<Dienst> {
    let f = fall_datei("antworten.json");
    let ziel = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{koerper}",
        koerper.len()
    );
    dienst(
        w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        text(&f["schluessel"]),
        Box::new(Skript::antwortet(vec![ziel.into_bytes()])),
    )
}

/// A short body stays held by the leak lock up to the end of the target, so the head, the rest and the last chunk go
/// out together at the end. A harness that is gone by then gets the line of a harness abort, not `weitergereicht`.
#[cfg(unix)]
#[test]
fn a_write_error_at_the_end_of_the_body_has_the_line_of_a_harness_abort() {
    let w = Wegwerf::neu("he");
    let d = dienst_mit_koerper(&w, "{\"text\":\"ok\"}");
    let (mut harness, modellweg) = gemeinsam::paar();
    let roh = gemeinsam::post(&gemeinsam::koerper("Hallo"), "");
    std::io::Write::write_all(&mut harness, &roh).expect("request");
    drop(harness);
    d.bediene(modellweg);
    harness_abriss_zeile(&w);
}

/// The harness reads the head and then goes away; the body is far larger than the buffer of the socket, so a later
/// chunk cannot be written and the line is that of a harness abort.
#[cfg(unix)]
#[test]
fn a_write_error_at_a_chunk_after_the_head_has_the_line_of_a_harness_abort() {
    let w = Wegwerf::neu("hs");
    let d = dienst_mit_koerper(&w, &format!("{{\"text\":\"{}\"}}", "x".repeat(4 << 20)));
    let (mut harness, modellweg) = gemeinsam::paar();
    let roh = gemeinsam::post(&gemeinsam::koerper("Hallo"), "");
    std::io::Write::write_all(&mut harness, &roh).expect("request");
    let leser = std::thread::spawn(move || {
        let mut gelesen = Vec::new();
        let mut block = [0u8; 4096];
        while !gelesen.windows(4).any(|f| f == b"\r\n\r\n") {
            let n = std::io::Read::read(&mut harness, &mut block).expect("read");
            assert!(n > 0, "the head did not come");
            gelesen.extend_from_slice(&block[..n]);
        }
        gelesen
    });
    d.bediene(modellweg);
    let gelesen = leser.join().expect("harness thread");
    assert!(gelesen.starts_with(b"HTTP/1.1 200 \r\n"));
    harness_abriss_zeile(&w);
}

/// A harness that is gone before the answer: writing to it fails, and the line is no longer `weitergereicht` but
/// `abgelehnt` with `mw.harness_abriss`, the status of the target and no tokens.
#[cfg(unix)]
#[test]
fn a_write_error_towards_the_harness_has_its_own_line() {
    let f = fall_datei("antworten.json");
    let koerper = format!("{{\"text\":\"{}\"}}", "lang ".repeat(300));
    let ziel = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{koerper}",
        koerper.len()
    );
    let w = Wegwerf::neu("ha");
    let d = dienst(
        &w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        text(&f["schluessel"]),
        Box::new(Skript::antwortet(vec![ziel.into_bytes()])),
    );
    let (mut harness, modellweg) = gemeinsam::paar();
    let roh = gemeinsam::post(&gemeinsam::koerper("Hallo"), "");
    std::io::Write::write_all(&mut harness, &roh).expect("request");
    drop(harness);
    d.bediene(modellweg);
    let alle = zeilen(&w.protokoll());
    assert_eq!(alle.len(), 1, "{alle:?}");
    assert_eq!(alle[0]["ergebnis"], "abgelehnt");
    assert_eq!(alle[0]["grund"], "mw.harness_abriss");
    assert_eq!(alle[0]["status"], 200);
    assert_eq!(alle[0]["token_ein"], Value::Null);
    assert_eq!(alle[0]["token_aus"], Value::Null);
}

/// The own end (as on SIGTERM) tears a running answer down while a chunk waits to be written: that is no harness abort.
/// The line stays `weitergereicht` with the status of the target and keeps the tokens counted so far.
#[cfg(unix)]
#[test]
fn the_own_end_during_a_running_answer_stays_weitergereicht_with_its_tokens() {
    let f = fall_datei("antworten.json");
    let koerper = format!(
        "data: {{\"usage\":{{\"prompt_tokens\":5,\"completion_tokens\":4}}}}\n\ndata: {{\"x\":\"{}\"}}\n\n",
        "x".repeat(4 << 20)
    );
    let ziel = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{koerper}",
        koerper.len()
    );
    let w = Wegwerf::neu("ee");
    let d = dienst(
        &w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        text(&f["schluessel"]),
        Box::new(Skript::antwortet(vec![ziel.into_bytes()])),
    );
    let (mut harness, modellweg) = gemeinsam::paar();
    let roh = gemeinsam::post(&gemeinsam::koerper("Hallo"), "");
    std::io::Write::write_all(&mut harness, &roh).expect("request");
    let bedient = {
        let d = Arc::clone(&d);
        std::thread::spawn(move || d.bediene(modellweg))
    };
    // the head came, and the body is far larger than the buffer of the socket: the service waits in a write
    let mut erstes = [0u8; 64];
    let n = std::io::Read::read(&mut harness, &mut erstes).expect("first bytes");
    assert!(erstes[..n].starts_with(b"HTTP/1.1 200 "));
    modellweg::betrieb::Server::betrieb(&*d).abreissen_alle();
    bedient.join().expect("service thread");
    let alle = zeilen(&w.protokoll());
    assert_eq!(alle.len(), 1, "{alle:?}");
    assert_eq!(alle[0]["ergebnis"], "weitergereicht");
    assert_eq!(alle[0]["grund"], Value::Null);
    assert_eq!(alle[0]["status"], 200);
    assert_eq!(alle[0]["token_ein"], 5);
    assert_eq!(alle[0]["token_aus"], 4);
    drop(harness);
}

/// An answer without a body (204) has no framing of a body: no `transfer-encoding` and no last chunk after the head.
#[test]
fn an_answer_without_a_body_gets_no_last_chunk() {
    let roh = roh_vom_ziel("HTTP/1.1 204 No Content\r\n\r\n");
    assert_eq!(
        String::from_utf8_lossy(&roh),
        "HTTP/1.1 204 \r\nConnection: close\r\n\r\n"
    );
}

/// The answer to the harness is `chunked`: a complete body of the target ends with the last chunk.
#[test]
fn a_complete_answer_of_the_target_ends_with_the_last_chunk() {
    let a = antwort_mit_laenge(13, "{\"text\":\"ok\"}");
    assert_eq!(a.status, 200);
    assert_eq!(a.koerper, b"{\"text\":\"ok\"}");
    assert!(
        a.kopf
            .iter()
            .any(|(n, w)| n == "transfer-encoding" && w == "chunked"),
        "{:?}",
        a.kopf
    );
    assert!(a.abgeschlossen, "the complete answer has the last chunk");
}

/// A target that closes inside its body: the harness gets the bytes that passed the leak lock (it holds the last ones
/// back), but no last chunk, so it cannot take the cut answer for a complete one.
#[test]
fn a_target_that_breaks_off_inside_the_body_leaves_the_answer_without_the_last_chunk() {
    let gesendet = format!("{{\"text\":\"{}", "abgeschnitten ".repeat(100));
    let a = antwort_mit_laenge(gesendet.len() + 20, &gesendet);
    assert_eq!(a.status, 200);
    assert!(
        !a.koerper.is_empty() && gesendet.as_bytes().starts_with(&a.koerper),
        "{:?}",
        String::from_utf8_lossy(&a.koerper)
    );
    assert!(
        !a.abgeschlossen,
        "the harness sees a cut answer as complete: {:?}",
        a.kopf
    );
}

fn modellweg_aus(a: &Value) -> Modellweg {
    let tok = |v: &Value| v.as_u64();
    Modellweg {
        zeit_ms: a["zeit_ms"].as_i64().expect("zeit_ms"),
        betriebsart: text(&a["betriebsart"]).to_owned(),
        sitzung: text(&a["sitzung"]).to_owned(),
        route: text(&a["route"]).to_owned(),
        modell: text(&a["modell"]).to_owned(),
        ergebnis: text(&a["ergebnis"]).to_owned(),
        grund: a["grund"].as_str().map(str::to_owned),
        status: u32::try_from(a["status"].as_u64().expect("status")).expect("u32"),
        token_ein: tok(&a["token_ein"]),
        token_aus: tok(&a["token_aus"]),
        pfad: a["pfad"].as_str().map(str::to_owned),
        host: a["host"].as_str().map(str::to_owned),
        projekt: a["projekt"].as_str().map(str::to_owned),
        startlast: a["startlast"].as_bool().expect("startlast"),
        preis: preis_aus(&a["preis"]),
    }
}

/// The price of a case (contract 8, section 8a), or `None` for `null`.
fn preis_aus(p: &Value) -> Option<Preis> {
    if p.is_null() {
        return None;
    }
    let zahl = |k: &str| p[k].as_u64().expect("number");
    Some(Preis {
        preis_ein: zahl("preis_ein"),
        preis_aus: zahl("preis_aus"),
        waehrung: text(&p["waehrung"]).to_owned(),
        einheit: zahl("einheit"),
    })
}

#[test]
fn zeile_cases() {
    let f = fall_datei("zeile.json");
    let faelle = f["zeilen"].as_array().expect("cases");
    assert!(faelle.len() >= 25, "{}", faelle.len());
    for fall in faelle {
        let name = text(&fall["name"]);
        let m = modellweg_aus(&fall["aufruf"]);
        let ist = zeile_modellweg(&m, text(&fall["vorher"]));
        let e = &fall["erwartet"];
        if let Some(code) = e["code"].as_str() {
            assert_eq!(ist.map_err(|f| f.code()), Err(code.to_owned()), "{name}");
        } else {
            let z = ist.unwrap_or_else(|f| panic!("{name}: {}", f.code()));
            assert_eq!(z, text(&e["zeile"]), "{name}");
            assert_eq!(sha256_hex(z.as_bytes()), text(&e["sha256"]), "{name}");
        }
    }
}

/// The cases of the field `pfad` (contract 8, section 8) against the function of the library; they stand in
/// `kopf-zeile.json`, but the field is the same in both modes, and the check needs no mode.
#[test]
fn pfad_cases() {
    let f = fall_datei("kopf-zeile.json");
    let faelle = f["pfade"].as_array().expect("cases");
    assert!(faelle.len() >= 27, "{}", faelle.len());
    for fall in faelle {
        let name = text(&fall["name"]);
        let voll = fall["voll"].as_bool().expect("voll");
        let ist = pfad_feld(text(&fall["ziel"]), voll);
        assert_eq!(ist, text(&fall["erwartet"]), "{name}");
        assert!(pfad_feld_ok(&ist), "{name}: {ist}");
        assert!(!ist.contains(['?', '#']), "{name}: {ist}");
    }
}

/// The line of a rejected request carries the limited path; a request that is handed through carries none
/// (contract 8, section 8). With the admin switch the whole path stands there.
#[test]
fn eine_abgelehnte_anfrage_traegt_den_begrenzten_pfad() {
    let w = Wegwerf::neu("pf");
    let skript = Skript::ok();
    let d = dienst(
        &w,
        "https://ziel.beispiel.invalid/v1",
        "m",
        "mw-testschluessel-1",
        Box::new(skript.clone()),
    );
    let a = Antwort::lies(&anfrage(
        &d,
        b"GET /models/session/x?a=b HTTP/1.1\r\nHost: x\r\n\r\n",
    ));
    assert_eq!(a.status, 404);
    let z = zeilen(&w.protokoll());
    assert_eq!(z.len(), 1);
    assert_eq!(z[0]["ergebnis"], "abgelehnt");
    assert_eq!(z[0]["grund"], "mw.pfad_unbekannt");
    assert_eq!(z[0]["pfad"], "/models/session");
    assert!(z[0]["host"].is_null());
    assert_eq!(skript.verbunden.load(Ordering::SeqCst), 0);

    let w2 = Wegwerf::neu("pv");
    let d2 = dienst_pfad_voll(
        &w2,
        "https://ziel.beispiel.invalid/v1",
        "m",
        "mw-testschluessel-1",
        Box::new(Skript::ok()),
    );
    let a2 = Antwort::lies(&anfrage(
        &d2,
        b"GET /models/session/x?a=b HTTP/1.1\r\nHost: x\r\n\r\n",
    ));
    assert_eq!(a2.status, 404);
    let z2 = zeilen(&w2.protokoll());
    assert_eq!(z2[0]["pfad"], "/models/session/x");
}

#[test]
fn zeile_chains() {
    let f = fall_datei("zeile.json");
    for kette in f["ketten"].as_array().expect("chains") {
        let name = text(&kette["name"]);
        let w = Wegwerf::neu("kt");
        let datei = w.pfad(text(&kette["datei"]));
        fs::write(&datei, latin1(text(&kette["anfang"]))).expect("write");
        let rueckgaben: Vec<Value> = kette["aufrufe"]
            .as_array()
            .expect("calls")
            .iter()
            .map(|a| {
                Value::from(anhaengen_modellweg(w.ordner(), &modellweg_aus(a)).expect("append"))
            })
            .collect();
        let e = &kette["erwartet"];
        assert_eq!(&Value::from(rueckgaben), &e["rueckgaben"], "{name}");
        assert_eq!(
            fs::read(&datei).expect("read"),
            latin1(text(&e["inhalt"])),
            "{name}"
        );
        let pruefung: Value =
            serde_json::from_str(&pruefe(&[&datei], NULL_HASH, None).ausgabe()).expect("JSON");
        assert_eq!(pruefung, e["pruefe"], "{name}");
    }
}

#[test]
fn a_refused_line_writes_nothing() {
    let w = Wegwerf::neu("zn");
    let mut m = modellweg_aus(&fall_datei("zeile.json")["zeilen"][0]["aufruf"]);
    m.route = "Lokal".to_owned();
    assert_eq!(
        anhaengen_modellweg(w.ordner(), &m).map_err(|f| f.code()),
        Err("feld_ungueltig:route".to_owned())
    );
    assert_eq!(fs::read_dir(w.ordner()).expect("dir").count(), 0);
    m.route = "lokal-beispiel".to_owned();
    m.zeit_ms = -1;
    assert_eq!(
        anhaengen_modellweg(w.ordner(), &m).map_err(|f| f.code()),
        Err("zeit_ungueltig".to_owned())
    );
}

/// The call with the cost options (contract 8, section 8a): `kosten.json`, through the library and the program.
#[test]
#[cfg(unix)]
fn kosten_aufruf_cases() {
    let f = fall_datei("kosten.json");
    let faelle = f["aufruf"].as_array().expect("cases");
    assert_eq!(faelle.len(), 34);
    for fall in faelle {
        let name = text(&fall["name"]);
        let argv = args(&fall["argv"]);
        let e = match fall.get("erwartet_gebaut") {
            Some(gebaut) if cfg!(target_os = "linux") => gebaut,
            _ => &fall["erwartet"],
        };
        let ist = aufruf::lies(&argv);
        if e["bis_schritt"] == "aufruf_gut" {
            let a = ist.unwrap_or_else(|f| panic!("{name}: {f:?}"));
            if let Some(p) = fall.get("erwartet_preis") {
                assert_eq!(a.kosten.preis, preis_aus(p), "{name}");
            }
            continue;
        }
        let soll = match text(&e["stderr"]).split(':').next().expect("code") {
            "mw.aufruf" => Aufruffehler::Aufruf,
            "mw.betriebsart_unbekannt" => Aufruffehler::BetriebsartUnbekannt,
            anders => panic!("{name}: code {anders}"),
        };
        assert_eq!(ist.err(), Some(soll), "{name}");
        let (exit, out, err) = lauf_bis_ende(&argv);
        assert_eq!(i64::from(exit), e["exit"].as_i64().expect("exit"), "{name}");
        assert_eq!(out, latin1(text(&e["stdout"])), "{name}");
        assert_eq!(err, latin1(text(&e["stderr"])), "{name}");
    }
}

/// The call under Windows (and every system) through the library: the cost options of mode 1 (section 8a).
#[test]
fn kosten_aufruf_library() {
    let f = fall_datei("kosten.json");
    let gut = &f["aufruf"][0];
    assert_eq!(text(&gut["name"]), "kosten_gueltig");
    let a = aufruf::lies(&args(&gut["argv"])).expect("call");
    assert_eq!(a.kosten.preis, preis_aus(&gut["erwartet_preis"]));
    assert_eq!(a.kosten.projekt, None);
}

/// The lines of `kosten.json`: the bound line byte for byte and the invalid lines with their code (section 8a).
#[test]
fn kosten_zeilen_cases() {
    let f = fall_datei("kosten.json");
    for fall in f["zeilen"].as_array().expect("lines") {
        let name = text(&fall["name"]);
        let z = zeile_modellweg(&modellweg_aus(&fall["aufruf"]), text(&fall["vorher"]))
            .unwrap_or_else(|f| panic!("{name}: {}", f.code()));
        assert_eq!(z, text(&fall["erwartet"]["zeile"]), "{name}");
        assert_eq!(
            sha256_hex(z.as_bytes()),
            text(&fall["erwartet"]["sha256"]),
            "{name}"
        );
    }
    let ungueltig = f["ungueltig"].as_array().expect("invalid");
    assert_eq!(ungueltig.len(), 7);
    for fall in ungueltig {
        let name = text(&fall["name"]);
        // `startlast` is a `bool` in the library: a value that is not a truth value cannot reach the writer; the case is
        // for other writers of the line, and its code is the one of the field.
        if !fall["aufruf"]["startlast"].is_boolean() {
            assert_eq!(
                text(&fall["erwartet"]["fehler"]),
                "feld_ungueltig:startlast",
                "{name}"
            );
            continue;
        }
        let ist = zeile_modellweg(&modellweg_aus(&fall["aufruf"]), text(&fall["vorher"]));
        assert_eq!(
            ist.map_err(|f| f.code()),
            Err(text(&fall["erwartet"]["fehler"]).to_owned()),
            "{name}"
        );
    }
}

/// The chains of `kosten.json` through the library: return values, bytes and `kette pruefe` (sections 8 and 8a).
#[test]
fn kosten_ketten_library() {
    let f = fall_datei("kosten.json");
    let ketten = f["ketten"].as_array().expect("chains");
    assert_eq!(ketten.len(), 9);
    for kette in ketten {
        let name = text(&kette["name"]);
        let w = Wegwerf::neu("kk");
        let datei = w.pfad(text(&kette["datei"]));
        let rueckgaben: Vec<Value> = kette["aufrufe"]
            .as_array()
            .expect("calls")
            .iter()
            .map(|a| {
                Value::from(anhaengen_modellweg(w.ordner(), &modellweg_aus(a)).expect("append"))
            })
            .collect();
        let e = &kette["erwartet"];
        assert_eq!(&Value::from(rueckgaben), &e["rueckgaben"], "{name}");
        assert_eq!(
            fs::read(&datei).expect("read"),
            latin1(text(&e["inhalt"])),
            "{name}"
        );
        let pruefung: Value =
            serde_json::from_str(&pruefe(&[&datei], NULL_HASH, None).ausgabe()).expect("JSON");
        assert_eq!(pruefung, e["pruefe"], "{name}");
    }
}

/// One connection after the other of a list of scripted targets: the n-th request gets the n-th answer.
struct Folge {
    skripte: Vec<Skript>,
    naechste: std::sync::atomic::AtomicUsize,
}

impl Verbinder for Folge {
    fn verbinde(&self) -> Result<Verbindung, Zielfehler> {
        let n = self.naechste.fetch_add(1, Ordering::SeqCst);
        self.skripte
            .get(n)
            .ok_or(Zielfehler::NichtErreichbar)?
            .verbinde()
    }
}

/// The answer of the target for one call of a chain: its status and, with tokens, a body with `usage`.
fn ziel_antwort(a: &Value) -> Vec<u8> {
    let status = a["status"].as_u64().expect("status");
    let koerper = match (a["token_ein"].as_u64(), a["token_aus"].as_u64()) {
        (Some(ein), Some(aus)) => format!(
            r#"{{"choices":[],"usage":{{"prompt_tokens":{ein},"completion_tokens":{aus}}}}}"#
        ),
        _ => "{}".to_owned(),
    };
    format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\r\n{koerper}").into_bytes()
}

/// A request body with a non-empty list `tools` (section 8a, item 4); only the feature counts, not the content.
fn koerper_mit_werkzeugen() -> String {
    let ohne = gemeinsam::koerper("Hallo");
    let ende = ohne.rfind('}').expect("object");
    format!(
        r#"{},"tools":[{{"type":"function","function":{{"name":"f"}}}}]}}"#,
        &ohne[..ende]
    )
}

/// The chains of `kosten.json` through the service (section 8a, items 1 and 4): one service per session with the cost
/// options of the chain, the target answers each call with its tokens, a rejected call is a `GET /v1/models`. The
/// service sets `startlast` itself, so the bytes of the chain show the rule of the start load end to end.
#[test]
fn kosten_ketten_dienst() {
    let f = fall_datei("kosten.json");
    for kette in f["ketten"].as_array().expect("chains") {
        let name = text(&kette["name"]);
        let w = Wegwerf::neu("kd");
        let aufrufe = kette["aufrufe"].as_array().expect("calls");
        let mut sitzungen: Vec<&str> = aufrufe.iter().map(|a| text(&a["sitzung"])).collect();
        sitzungen.dedup();
        sitzungen.sort_unstable();
        sitzungen.dedup();
        let uhr = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let zeiten: Arc<Vec<i64>> = Arc::new(
            aufrufe
                .iter()
                .map(|a| a["zeit_ms"].as_i64().expect("time"))
                .collect(),
        );
        let datei = w.schluessel(b"mw-testschluessel-1\n");
        let dienste: Vec<(&str, Arc<Dienst>)> = sitzungen
            .iter()
            .map(|s| {
                let eigene: Vec<&Value> = aufrufe
                    .iter()
                    .filter(|a| text(&a["sitzung"]) == *s)
                    .collect();
                // a rejected call never reaches the target, so it takes no answer of the list
                let skripte = eigene
                    .iter()
                    .filter(|a| a["ergebnis"] != "abgelehnt")
                    .map(|a| Skript::antwortet(vec![ziel_antwort(a)]))
                    .collect();
                #[cfg(unix)]
                let schluessel =
                    schluessel::lies(&datei, rustix::process::getuid().as_raw()).expect("key file");
                #[cfg(windows)]
                let schluessel = schluessel::lies(&datei).expect("key file");
                let lage = Lage {
                    art: Optionen {
                        ziel: Ziel::lies("https://modelle.firma.beispiel.invalid/v1")
                            .expect("target"),
                        modell: gemeinsam::MODELL.to_owned(),
                        schluessel_datei: Some(datei.clone()),
                        halter_ziel: None,
                    },
                    sitzung: (*s).to_owned(),
                    route: "lokal-beispiel".to_owned(),
                    protokoll: w.protokoll(),
                    schluessel: Some(schluessel),
                    halter: None,
                    probelauf: None,
                    pfad_voll: false,
                    schein: None,
                };
                let (uhr, zeiten) = (Arc::clone(&uhr), Arc::clone(&zeiten));
                let verbinder = Folge {
                    skripte,
                    naechste: std::sync::atomic::AtomicUsize::new(0),
                };
                let d = Dienst::neu(
                    lage,
                    Box::new(verbinder),
                    Box::new(move || zeiten[uhr.fetch_add(1, Ordering::SeqCst)]),
                )
                .mit_kosten(Kosten {
                    preis: preis_aus(&eigene[0]["preis"]),
                    projekt: eigene[0]["projekt"].as_str().map(str::to_owned),
                });
                (*s, Arc::new(d))
            })
            .collect();
        for a in aufrufe {
            let d = &dienste
                .iter()
                .find(|(s, _)| *s == text(&a["sitzung"]))
                .expect("service")
                .1;
            let roh = if a["ergebnis"] == "abgelehnt" {
                b"GET /v1/models HTTP/1.1\r\nHost: x\r\n\r\n".to_vec()
            } else if a["mit_werkzeugen"].as_bool().expect("mit_werkzeugen") {
                gemeinsam::post(&koerper_mit_werkzeugen(), "")
            } else {
                gemeinsam::post(&gemeinsam::koerper("Hallo"), "")
            };
            let antwort = Antwort::lies(&anfrage(d, &roh));
            assert_eq!(
                u64::from(antwort.status),
                a["status"].as_u64().expect("status"),
                "{name}"
            );
        }
        let e = &kette["erwartet"];
        let protokoll = w.protokoll().join(text(&kette["datei"]));
        assert_eq!(
            String::from_utf8_lossy(&fs::read(&protokoll).expect("read")),
            text(&e["inhalt"]),
            "{name}"
        );
        let pruefung: Value =
            serde_json::from_str(&pruefe(&[&protokoll], NULL_HASH, None).ausgabe()).expect("JSON");
        assert_eq!(pruefung, e["pruefe"], "{name}");
    }
}

/// Without cost options (no price for the route and model, or `kosten.mitschreiben` false) the line keeps its 20 fields,
/// the tokens stand as before, and `kosten`, `waehrung` and `einheit` are `null`; only the first success of the
/// process is the start load (section 8a, items 1, 2 and 4).
#[test]
fn kosten_ohne_preis_bleiben_null_und_der_schalter_aus_schreibt_keine_kosten() {
    let w = Wegwerf::neu("ka");
    let d = dienst(
        &w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        "mw-testschluessel-1",
        Box::new(Skript::antwortet(vec![ziel_antwort(&serde_json::json!({
            "status": 200, "token_ein": 100_000, "token_aus": 0
        }))])),
    );
    let _ = anfrage(&d, &gemeinsam::post(&koerper_mit_werkzeugen(), ""));
    let _ = anfrage(&d, &gemeinsam::post(&koerper_mit_werkzeugen(), ""));
    let z = zeilen(&w.protokoll());
    assert_eq!(z.len(), 2);
    for (i, zeile) in z.iter().enumerate() {
        assert_eq!(zeile.as_object().expect("object").len(), 20);
        assert_eq!(zeile["token_ein"], 100_000);
        assert!(
            zeile["kosten"].is_null() && zeile["waehrung"].is_null() && zeile["einheit"].is_null()
        );
        assert!(zeile["projekt"].is_null());
        assert_eq!(zeile["startlast"], i == 0, "{i}");
    }
}

/// The start load needs a request with a non-empty list `tools` (section 8a, item 4): a request without `tools`, with an
/// empty list or with a `tools` that is no list never carries it, and the next request with tools does; the rule is
/// the same for a request without tokens in the answer.
#[test]
fn die_startlast_verlangt_werkzeuge_in_der_anfrage() {
    let w = Wegwerf::neu("kw");
    let antwort = || {
        ziel_antwort(&serde_json::json!({
            "status": 200, "token_ein": 617, "token_aus": 5
        }))
    };
    let d = dienst(
        &w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        "mw-testschluessel-1",
        Box::new(Skript::antwortet(vec![
            antwort(),
            antwort(),
            antwort(),
            antwort(),
            antwort(),
        ])),
    );
    let ohne = gemeinsam::koerper("Hallo");
    let ende = ohne.rfind('}').expect("object");
    let leer = format!(r#"{},"tools":[]}}"#, &ohne[..ende]);
    let kein_feld = format!(r#"{},"tools":{{"a":1}}}}"#, &ohne[..ende]);
    for koerper in [
        ohne.clone(),
        leer,
        kein_feld,
        koerper_mit_werkzeugen(),
        koerper_mit_werkzeugen(),
    ] {
        let _ = anfrage(&d, &gemeinsam::post(&koerper, ""));
    }
    let z = zeilen(&w.protokoll());
    let startlast: Vec<bool> = z
        .iter()
        .map(|zeile| zeile["startlast"].as_bool().expect("bool"))
        .collect();
    assert_eq!(startlast, [false, false, false, true, false]);
    // No content of the request is kept: the line has the same 20 fields as before.
    for zeile in &z {
        assert_eq!(zeile.as_object().expect("object").len(), 20);
    }
}

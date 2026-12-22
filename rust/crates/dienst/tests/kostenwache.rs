//! The cost watch in the real service (contract `dienst`, Nachtrag "Kostenwache", DI-K1 point 2): the watch runs in its own thread, so a
//! watch that hangs never holds the loop. The cases of the contract have no admin and cannot lengthen the watch, so here the real
//! program runs with a stand-in of the decision point that gives the account of this test process a pseudonym, a Firmenvorgabe that
//! names that account as admin and carries a budget, and, in the test build (feature `pruefbau`), the switch `WB_PRUEF_KOSTENWACHE_HAENGT_MS`
//! that lengthens each beat of the watch before it computes. The switch switches no check off. The delivered build reads no variable for
//! it; the second case shows that it then ignores the variable.
//!
//! Counter-check of the first case (what it must catch): if the watch ran in the thread of the loop, `Zustand` would wait for the hang
//! and the limit of 1 s would break. The unit test `eine_wache_im_faden_der_schleife_hielte_die_schleife` in `src/kostenwache.rs` runs
//! that counter-check: the same hanging watch, called in the thread of the loop, holds that thread for the whole hang. The same by
//! hand for the whole program: let the loop call the beat of the watch itself (one call of `Schritt::schritt` of the `Echt` in
//! `post_abholen` in `src/dienst.rs`, for every turn) and start no thread in `kostenwache_starten`; then the loop stands for the 10 s
//! of the switch, the answers of this case come only after them, and the case is red.
#![cfg(unix)] // Unix only; under Windows see `rust/spec/dienst/windows/` (contract section 21d)

mod gemeinsam;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Prozess, Wegwerf, datei_schreiben, startdatei};
use peerkanal::{Annahme, Erlaubnis, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};
use serde_json::{Value, json};

/// The pseudonym the stand-in gives the account of this test process.
const PS: &str = "ps_0123456789abcdef0123456789abcdef";

/// The variable of the switch in the test build (`src/kostenwache.rs`).
const SCHALTER: &str = "WB_PRUEF_KOSTENWACHE_HAENGT_MS";

/// The name of the account of this test process.
fn ich() -> String {
    let aus = Command::new("id").arg("-un").output().expect("id");
    String::from_utf8(aus.stdout)
        .expect("UTF-8")
        .trim()
        .to_owned()
}

/// The stand-in of the decision point on `stelle-kern`: `person.pseudonym` for the identifier `uid-<own uid>` gives [`PS`] the first
/// `n` times and then an error; `sitzung.starten` gets `gestartet`.
fn stelle(ordner: &Path, n: usize) {
    let uid = std::fs::metadata(ordner).expect("folder").uid();
    let mut v = ServerVorgabe::neu(
        Kennung::neu("stelle-kern").expect("name"),
        vec![Erlaubnis::Unix { uid, gid: None }],
        4,
    );
    v.unix = Some(UnixOrt {
        ordner: ordner.to_path_buf(),
        modus: SocketModus::M0600,
    });
    let server = Server::anlegen(v).expect("server");
    let gefragt = Arc::new(AtomicUsize::new(0));
    // the thread ends with the test program
    std::thread::spawn(move || {
        loop {
            let Ok(Annahme::Vorlaeufig(vl)) = server.annehmen() else {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            };
            let Ok(v) = vl.bestaetigen() else { continue };
            let mut leser = BufReader::new(v);
            let mut zeile = Vec::new();
            if leser.read_until(b'\n', &mut zeile).unwrap_or(0) == 0 {
                continue;
            }
            let rahmen: Value = serde_json::from_slice(&zeile).expect("frame");
            if rahmen["vorgang"] == "sitzung.starten" {
                let start: Value =
                    serde_json::from_str(rahmen["eingabe"]["start"]["text"].as_str().unwrap_or(""))
                        .unwrap_or_default();
                let antwort = json!({"ok": true, "ergebnis": "gestartet", "sitzung": start["sitzung"],
                                     "route": start["route"], "route_art": "cloud"});
                let _ = leser.get_mut().write_all(format!("{antwort}\n").as_bytes());
                continue;
            }
            if rahmen["vorgang"] != "person.pseudonym" {
                continue;
            }
            let k = gefragt.fetch_add(1, Ordering::SeqCst);
            let antwort = if k < n && rahmen["eingabe"]["kennung"] == format!("uid-{uid}") {
                json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": PS})
            } else {
                json!({"ok": false, "fehler": "unbekannt"})
            };
            let _ = leser.get_mut().write_all(format!("{antwort}\n").as_bytes());
        }
    });
}

/// A viewer of the local way: the hello of `peerkanal`, then the frames of the protocol.
struct Lokal {
    strom: UnixStream,
    puffer: Vec<u8>,
    nachrichten: Vec<Value>,
    zustaende: Vec<Value>,
}

impl Lokal {
    fn neu(pfad: &Path) -> Self {
        let mut strom = UnixStream::connect(pfad).expect("connect");
        strom
            .set_read_timeout(Some(Duration::from_millis(20)))
            .expect("timeout");
        strom.write_all(b"pk1\n").expect("hello");
        let mut l = Self {
            strom,
            puffer: Vec::new(),
            nachrichten: Vec::new(),
            zustaende: Vec::new(),
        };
        let ende = Instant::now() + Duration::from_secs(5);
        while l.puffer.len() < 4 && Instant::now() < ende {
            l.einlesen();
        }
        assert_eq!(l.puffer.drain(..4).collect::<Vec<_>>(), b"pk1\n");
        l
    }

    fn einlesen(&mut self) {
        let mut p = vec![0_u8; 65536];
        if let Ok(n) = self.strom.read(&mut p) {
            self.puffer.extend_from_slice(&p[..n]);
        }
    }

    fn zerlegen(&mut self) {
        while self.puffer.len() >= 5 {
            let n = u32::from_be_bytes(self.puffer[..4].try_into().expect("4 bytes")) as usize;
            if self.puffer.len() < 4 + n {
                return;
            }
            let art = self.puffer[4];
            let nutz: Vec<u8> = self.puffer[5..4 + n].to_vec();
            self.puffer.drain(..4 + n);
            let Ok(v) = serde_json::from_slice::<Value>(&nutz) else {
                continue;
            };
            match art {
                0x06 => self.nachrichten.push(v),
                0x12 => self.zustaende.push(v),
                _ => {}
            }
        }
    }

    fn rahmen(&mut self, art: u8, nutzlast: &[u8]) {
        let n = u32::try_from(nutzlast.len() + 1).expect("size");
        let mut r = n.to_be_bytes().to_vec();
        r.push(art);
        r.extend_from_slice(nutzlast);
        self.strom.write_all(&r).expect("write");
    }

    fn warte(&mut self, frist: Duration, bis: impl Fn(&Self) -> bool) -> bool {
        let ende = Instant::now() + frist;
        loop {
            self.zerlegen();
            if bis(self) {
                return true;
            }
            if Instant::now() >= ende {
                return false;
            }
            self.einlesen();
        }
    }

    /// Asks for `Zustand` and waits for the answer.
    fn zustand(&mut self) -> Value {
        let n = self.zustaende.len();
        self.rahmen(0x12, b"");
        assert!(
            self.warte(Duration::from_secs(20), |l| l.zustaende.len() > n),
            "no Zustand"
        );
        self.zustaende[n].clone()
    }

    /// The messages of the kind `art` so far.
    fn arten(&self, art: &str) -> Vec<Value> {
        self.nachrichten
            .iter()
            .filter(|m| m["art"] == art)
            .cloned()
            .collect()
    }
}

/// The start file of a run: `lauf.programm` is never called (no session starts), the Firmenvorgabe names the own account as admin and
/// carries one budget of a project with the price (`kosten.auswertung` on), so the watch starts; the decision point is the stand-in.
fn start(w: &Wegwerf) -> Value {
    let programm = w.0.join("lauf.sh");
    std::fs::write(&programm, "#!/bin/sh\nexit 42\n").expect("script");
    std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        r#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern",
             "netzziele": [{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"}]},
            {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11434/v1",
             "modell": "qwen3:8b", "netzziele": []}],
 "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}}"#,
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let fv = w.0.join("fv");
    std::fs::create_dir(&fv).expect("folder");
    std::fs::set_permissions(&fv, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let datei = fv.join("firmenvorgabe.json");
    std::fs::write(
        &datei,
        json!({"admins": [ich()], "leseklassen": [],
            "werte": {"kosten.auswertung": true,
                "kosten.budgets": [{"projekt": "p-beispiel", "grenze": 100}],
                "kosten.preise": {"waehrung": "EUR", "einheit": 2, "routen": {}}}})
        .to_string(),
    )
    .expect("file");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o644)).expect("mode");
    let st = w.0.join("st");
    std::fs::create_dir(&st).expect("folder");
    std::fs::set_permissions(&st, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let uid = std::fs::metadata(&st).expect("folder").uid();
    let protokoll = w.0.join("protokoll");
    std::fs::create_dir_all(&protokoll).expect("folder");
    std::fs::set_permissions(&protokoll, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let mut s = startdatei(w, &[DIENST], &json!({}));
    let o = s.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    s["anfang"]["sitzungen"] = json!([]);
    s["pruefmodus"] = json!(true);
    s["lokal"] = json!({"kanal": "fenster"});
    s["lauf"] = json!({
        "programm": programm.to_string_lossy(),
        "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
        "stelle": {"ordner": st.to_string_lossy(), "erwartet": {"uid": uid}},
        "firmenvorgabe": datei.to_string_lossy(),
        "protokoll": protokoll.to_string_lossy(),
        "einschluss_probelauf": "2026-11-27",
        "firmendatei": einst.to_string_lossy(),
    });
    s
}

/// Starts the program with the start file; `haengt_ms` is the value of the switch (without it the variable is removed from the
/// environment of the program). Returns when the socket exists.
fn starten(w: &Wegwerf, start: &Value, haengt_ms: Option<&str>) -> Prozess {
    let datei = datei_schreiben(w, start);
    let stderr = w.0.join("stderr.txt");
    let mut befehl = Command::new(DIENST);
    befehl
        .arg(&datei)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&stderr).expect("stderr file"));
    match haengt_ms {
        Some(ms) => befehl.env(SCHALTER, ms),
        None => befehl.env_remove(SCHALTER),
    };
    let kind = befehl.spawn().expect("wb-dienst starts");
    let p = Prozess { kind, stderr };
    let frist = Instant::now() + Duration::from_secs(10);
    while !w.socket().exists() {
        assert!(Instant::now() < frist, "the socket did not appear");
        std::thread::sleep(Duration::from_millis(10));
    }
    p
}

/// Connects the viewer of the local way and waits until the service has judged it admin (its `Einstellungen` say `admin: true`).
fn admin_verbinden(w: &Wegwerf) -> Lokal {
    let mut c = Lokal::neu(&w.ordner().join("fenster.sock"));
    assert!(
        c.warte(Duration::from_secs(8), |l| l
            .arten("Einstellungen")
            .iter()
            .any(|m| m["admin"] == true)),
        "the admin gets its view: {:?}",
        c.nachrichten
    );
    c
}

/// DI-K1 point 2, outer case: while the watch hangs for 10 s, the real service answers `Zustand` in under 1 s, and the admin gets
/// `Budgetwarnungen` only after the hang (so the watch did hang, in its own thread, all that time).
#[cfg(feature = "pruefbau")]
#[test]
fn haengt_die_kostenwache_10_s_antwortet_der_dienst_zustand_in_unter_einer_sekunde() {
    let w = Wegwerf::neu("kostenwache-haengt");
    let s = start(&w);
    stelle(&w.0.join("st"), 3);
    let start_zeit = Instant::now();
    let dienst = starten(&w, &s, Some("10000"));
    let mut c = admin_verbinden(&w);
    // the watch hangs now: no message of the budget yet
    assert!(
        c.arten("Budgetwarnungen").is_empty(),
        "the message came before the hang ended: {:?}",
        c.arten("Budgetwarnungen")
    );
    assert!(
        start_zeit.elapsed() < Duration::from_secs(8),
        "the check started too late to fall into the hang: {:?}",
        start_zeit.elapsed()
    );
    for _ in 0..3 {
        let t0 = Instant::now();
        let z = c.zustand();
        let dauer = t0.elapsed();
        assert!(z.is_object());
        assert!(
            dauer < Duration::from_secs(1),
            "the loop answers while the watch hangs: {dauer:?}"
        );
    }
    assert!(
        c.arten("Budgetwarnungen").is_empty(),
        "the watch is still in its hang"
    );
    // the hang ends: the first beat computes and the admin gets the message, not earlier than 10 s after the start of the service
    assert!(
        c.warte(Duration::from_secs(20), |l| !l
            .arten("Budgetwarnungen")
            .is_empty()),
        "no Budgetwarnungen after the hang; standard error of the service: {:?}",
        dienst.stderr_zeilen()
    );
    assert!(
        start_zeit.elapsed() >= Duration::from_secs(10),
        "the message came before the hang could end: {:?}",
        start_zeit.elapsed()
    );
    let alle = c.arten("Budgetwarnungen");
    let m = &alle[0];
    assert_eq!(m["warnungen"], json!([]));
    assert!(m["t"].is_u64() || m["t"].is_i64(), "{m}");
    assert!(
        m.get("sitzung").is_none() && m.get("pseudonym").is_none(),
        "{m}"
    );
}

/// The delivered build reads no variable for the switch: the same program with the variable set gives the message at once.
#[cfg(not(feature = "pruefbau"))]
#[test]
fn ohne_pruefbau_liest_der_dienst_den_schalter_nicht() {
    let w = Wegwerf::neu("kostenwache-ohne-schalter");
    let s = start(&w);
    stelle(&w.0.join("st"), 3);
    let start_zeit = Instant::now();
    let dienst = starten(&w, &s, Some("10000"));
    let mut c = admin_verbinden(&w);
    assert!(
        c.warte(Duration::from_secs(8), |l| !l
            .arten("Budgetwarnungen")
            .is_empty()),
        "no Budgetwarnungen within 8 s although the build has no switch; standard error: {:?}",
        dienst.stderr_zeilen()
    );
    assert!(
        start_zeit.elapsed() < Duration::from_secs(9),
        "{:?}",
        start_zeit.elapsed()
    );
    // section 15.5 of the contract `kosten-auswertung`: every message carries the list `budgets` (section 7a)
    assert!(
        c.arten("Budgetwarnungen")
            .iter()
            .all(|m| m["budgets"].is_array()),
        "a Budgetwarnungen without the list budgets: {:?}",
        c.arten("Budgetwarnungen")
    );
    let _ = c.zustand();
}

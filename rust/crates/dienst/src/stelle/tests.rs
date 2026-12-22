//! The tests of the channel to the point. The pure parts (forms, answers, the report line, `lauf.stelle`) run on every system;
//! the stand-in of the point is a Unix socket under Unix and a named pipe under Windows (`standort.rs`, one form each).

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use peerkanal::Annahme;

use super::standort::{Ordner, fremd, ich, ort, server_anlegen};
use super::*;

/// The bound of the wait for the end of the stand-in after the last client call. Each call has ended by then, so the stand-in
/// has nothing left to wait for; a stand-in that still waits makes the test fail instead of hanging.
const ATTRAPPE_FRIST: Duration = Duration::from_secs(20);
/// The bound of the wait for the end of the stand-in after it was woken ([`Attrappe::wecken`]).
const WECK_FRIST: Duration = Duration::from_secs(5);

/// The thread of the stand-in. It ends only through [`Attrappe::beenden`] or [`Attrappe::abbrechen`], both within a bound.
struct Attrappe {
    faden: std::thread::JoinHandle<()>,
    /// Disconnected when the thread has ended: its sender goes with it, also on a panic.
    fertig: mpsc::Receiver<()>,
    halt: Arc<AtomicBool>,
    kanal: String,
}

impl Attrappe {
    /// The stand-in served all its answers: waits for its end within [`ATTRAPPE_FRIST`]. A stand-in that still waits for a
    /// connection is woken and the test fails.
    fn beenden(self, o: &Ordner) {
        if !self.zu_ende(ATTRAPPE_FRIST) {
            self.wecken(o);
            let geweckt = self.zu_ende(WECK_FRIST);
            panic!(
                "the stand-in still waited for a connection after {ATTRAPPE_FRIST:?} (ended when woken: {geweckt})"
            );
        }
        self.faden.join().expect("stand-in");
    }

    /// Ends the stand-in whether a connection reached it or not: for a client that may never reach it. Under Windows a client
    /// that checks the owner of the pipe and leaves before `ConnectNamedPipe` returned never reaches the stand-in; under Unix
    /// the stand-in takes the connection and turns it away.
    fn abbrechen(self, o: &Ordner) {
        self.wecken(o);
        assert!(
            self.zu_ende(WECK_FRIST),
            "the stand-in did not end within {WECK_FRIST:?} after it was woken"
        );
        self.faden.join().expect("stand-in");
    }

    fn zu_ende(&self, frist: Duration) -> bool {
        matches!(
            self.fertig.recv_timeout(frist),
            Err(mpsc::RecvTimeoutError::Disconnected)
        )
    }

    /// A connection of the own account that releases a stand-in waiting in `annehmen`; the stand-in ends on it and reads no
    /// byte of it. A stand-in that has already ended has taken its server along, so the connection fails then.
    fn wecken(&self, o: &Ordner) {
        self.halt.store(true, Ordering::SeqCst);
        let selbst = ort(o, ich());
        let v = ClientVorgabe {
            name: Kennung::neu(&self.kanal).expect("name"),
            erwartet: selbst.erwartet,
            frist: Duration::from_secs(2),
            unix_ordner: selbst.ordner,
        };
        drop(peerkanal::verbinden(&v));
    }
}

/// The stand-in of the point: one channel, answers each connection with the next line of `antworten` (an empty line closes
/// without an answer) and records every frame it got.
fn attrappe(o: &Ordner, kanal: &str, antworten: Vec<String>) -> (Arc<Mutex<Vec<Value>>>, Attrappe) {
    let roh = antworten
        .into_iter()
        .map(|a| {
            if a.is_empty() {
                Vec::new()
            } else {
                format!("{a}\n").into_bytes()
            }
        })
        .collect();
    attrappe_roh(o, kanal, roh)
}

/// [`attrappe`] with the bytes of each answer as they are (no LF added). An answer longer than the bound meets a client that
/// has stopped reading; the write fails then.
fn attrappe_roh(
    o: &Ordner,
    kanal: &str,
    antworten: Vec<Vec<u8>>,
) -> (Arc<Mutex<Vec<Value>>>, Attrappe) {
    let server = server_anlegen(o, kanal);
    let gesehen = Arc::new(Mutex::new(Vec::new()));
    let g = Arc::clone(&gesehen);
    let halt = Arc::new(AtomicBool::new(false));
    let h = Arc::clone(&halt);
    let (melder, fertig) = mpsc::channel::<()>();
    let faden = std::thread::spawn(move || {
        let _melder = melder;
        for antwort in antworten {
            let angenommen = server.annehmen();
            if h.load(Ordering::SeqCst) {
                return;
            }
            let Ok(Annahme::Vorlaeufig(vl)) = angenommen else {
                continue;
            };
            let Ok(v) = vl.bestaetigen() else { continue };
            let mut leser = BufReader::new(v);
            let mut zeile = Vec::new();
            if leser.read_until(b'\n', &mut zeile).unwrap_or(0) > 0 {
                g.lock()
                    .expect("lock")
                    .push(serde_json::from_slice(&zeile).expect("frame"));
            }
            if !antwort.is_empty() {
                let _ = leser.get_mut().write_all(&antwort);
            }
        }
    });
    let a = Attrappe {
        faden,
        fertig,
        halt,
        kanal: kanal.to_owned(),
    };
    (gesehen, a)
}

const MF: &str = "mf-1795179540000-1";
/// A promise of `worker.anfordern` in its form (contract `stelle` section 15.3).
const ZS: &str = "zs-1795179540000-1";
/// A digest of the point (64 hex digits).
const D: &str = "d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0";

#[test]
fn die_freigabe_geht_mit_genau_drei_werten_und_die_antwort_ist_fest() {
    let o = Ordner::neu("ent");
    let erteilt = json!({"ok": true, "ergebnis": "erteilt", "anfrage": MF, "einloesen_bis_ms": 7})
        .to_string();
    let abgelehnt = json!({"ok": true, "ergebnis": "abgelehnt", "anfrage": MF}).to_string();
    let (gesehen, f) = attrappe(&o, KANAL_MENSCH, vec![erteilt, abgelehnt]);
    let ort = ort(&o, ich());
    assert_eq!(
        entscheiden(&ort, MF, "erteilen", "h1:x"),
        Ok(Entschieden::Erteilt)
    );
    assert_eq!(
        entscheiden(&ort, MF, "ablehnen", "h1:y"),
        Ok(Entschieden::Abgelehnt)
    );
    f.beenden(&o);
    let g = gesehen.lock().expect("lock");
    assert_eq!(
        g[0],
        json!({"vorgang": "mcp.entscheiden", "eingabe": {"anfrage": MF, "entscheidung": "erteilen", "nachweis": "h1:x"}})
    );
    assert_eq!(
        g[1]["eingabe"].as_object().map(Map::len),
        Some(3),
        "no reason goes to the point"
    );
}

#[test]
fn jeder_ausfall_ist_keine_freigabe() {
    let o = Ordner::neu("aus");
    let ort_ = ort(&o, ich());
    // no point at all
    assert_eq!(
        entscheiden(&ort_, MF, "erteilen", "h1:x"),
        Err(Fehlschlag::Dienst(NICHT_ERREICHBAR))
    );
    let antworten = vec![
        String::new(),
        "kein json".to_owned(),
        json!({"ok": true, "ergebnis": "erteilt", "anfrage": "mf-1795179540000-2", "einloesen_bis_ms": 7}).to_string(),
        json!({"ok": true, "ergebnis": "erteilt", "anfrage": MF}).to_string(),
        json!({"ok": true, "ergebnis": "erteilt", "anfrage": MF, "einloesen_bis_ms": 7, "x": 1}).to_string(),
        json!({"ok": true, "ergebnis": "eingeloest", "anfrage": MF}).to_string(),
        json!({"ok": false, "code": "stelle.nachweis_ungueltig", "grund": "Nachweis ungueltig"}).to_string(),
        json!({"ok": false, "code": "dienst.x", "grund": "x"}).to_string(),
    ];
    let (_, f) = attrappe(&o, KANAL_MENSCH, antworten);
    let erwartet = [
        Err(Fehlschlag::Dienst(NICHT_ERREICHBAR)),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
        Err(Fehlschlag::Stelle("stelle.nachweis_ungueltig".to_owned())),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
    ];
    for (n, e) in erwartet.into_iter().enumerate() {
        assert_eq!(entscheiden(&ort_, MF, "erteilen", "h1:x"), e, "answer {n}");
    }
    f.beenden(&o);
}

#[test]
fn ein_server_mit_fremder_kennung_bekommt_kein_byte() {
    let o = Ordner::neu("fremd");
    let (gesehen, f) = attrappe(&o, KANAL_MENSCH, vec![String::new()]);
    assert_eq!(
        entscheiden(&ort(&o, fremd()), MF, "erteilen", "h1:x"),
        Err(Fehlschlag::Dienst(NICHT_ERREICHBAR))
    );
    // the client may leave before the stand-in takes the connection (Windows), so the stand-in is ended, not waited for
    f.abbrechen(&o);
    assert!(gesehen.lock().expect("lock").is_empty());
}

#[test]
fn offene_pseudonym_und_worker_folgen_ihrer_form() {
    let o = Ordner::neu("form");
    let offen = json!({"ok": true, "ergebnis": "offene", "offene": [
        {"anfrage": MF, "server": "tickets", "sitzung": "s-1", "werkzeug": "update", "vorschau": null,
         "vorschau_sha256": null, "digest": D, "frist_bis_ms": 9}]});
    let mut ohne_sitzung = offen.clone();
    ohne_sitzung["offene"][0]
        .as_object_mut()
        .expect("entry")
        .remove("sitzung");
    let (_, f) = attrappe(
        &o,
        KANAL_MENSCH,
        vec![offen.to_string(), ohne_sitzung.to_string()],
    );
    let ort_ = ort(&o, ich());
    let liste = offene(&ort_).expect("open");
    assert_eq!(
        (
            liste[0].sitzung.as_str(),
            liste[0].frist_bis_ms,
            liste[0].vorschau.clone()
        ),
        ("s-1", 9, None)
    );
    assert_eq!(offene(&ort_), Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG)));
    f.beenden(&o);
    let ps = "ps_0123456789abcdef0123456789abcdef";
    let antworten = vec![
        json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": ps}).to_string(),
        json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": "uid-501"}).to_string(),
        json!({"ok": true, "ergebnis": "frei", "sitzung": "s-1", "zusage": ZS, "zusage_bis_ms": 9})
            .to_string(),
        json!({"ok": true, "ergebnis": "frei", "sitzung": "s-2", "zusage": ZS, "zusage_bis_ms": 9})
            .to_string(),
        json!({"ok": false, "code": "stelle.worker_hoechstzahl", "grund": "x"}).to_string(),
    ];
    let (gesehen, f) = attrappe(&o, KANAL_KERN, antworten);
    assert_eq!(pseudonym(&ort_, "uid-501").as_deref(), Some(ps));
    assert_eq!(pseudonym(&ort_, "uid-501"), None);
    let a = meldezeile_lesen(b"anfordern pruefer claude m-1 mittel\n").expect("line");
    let fuer = |laufend: u64| Fuer {
        sitzung: "s-1".to_owned(),
        laufend,
        route: "cloud-beispiel".to_owned(),
        kunde: None,
    };
    assert_eq!(worker_anfordern(&ort_, &fuer(0), &a), Ok(ZS.to_owned()));
    assert_eq!(
        worker_anfordern(&ort_, &fuer(0), &a),
        Err(Fehlschlag::Dienst(ANTWORT_UNGUELTIG))
    );
    let hoch = worker_anfordern(&ort_, &fuer(2), &a).map(|_| ());
    assert_eq!(
        hoch,
        Err(Fehlschlag::Stelle("stelle.worker_hoechstzahl".to_owned()))
    );
    assert_eq!(
        meldeantwort(&hoch, "s-1"),
        b"abgelehnt stelle.worker_hoechstzahl\n"
    );
    assert_eq!(meldeantwort(&Ok(()), "s-1"), b"frei s-1\n");
    assert_eq!(
        meldeantwort(&Err(Fehlschlag::Dienst(NICHT_ERREICHBAR)), "s-1"),
        b"abgelehnt stelle_nicht_erreichbar\n"
    );
    f.beenden(&o);
    let g = gesehen.lock().expect("lock");
    assert_eq!(g[0]["eingabe"], json!({"kennung": "uid-501"}));
    assert_eq!(
        g[2]["eingabe"],
        json!({"sitzung": "s-1", "rolle": "pruefer", "harness": "claude", "modell": "m-1", "effort": "mittel",
               "laufend": 0, "route": "cloud-beispiel", "kunde": null})
    );
}

#[test]
fn die_meldezeile_hat_eine_feste_grammatik() {
    assert!(meldezeile_lesen(b"anfordern pruefer claude m-1 mittel\n").is_some());
    // `modell` in the form of contract 1 (contract `stelle` section 15.3): real model names are no identifiers
    for modell in ["qwen3:8b", "claude-sonnet-5.5", "m/1", "Org/Modell@v2+x"] {
        let zeile = format!("anfordern pruefer pi {modell} low\n");
        let a = meldezeile_lesen(zeile.as_bytes()).expect(modell);
        assert_eq!(
            (
                a.rolle.as_str(),
                a.harness.as_str(),
                a.modell.as_str(),
                a.effort.as_str()
            ),
            ("pruefer", "pi", modell, "low")
        );
    }
    let lang = format!("anfordern {} claude m-1 mittel\n", "r".repeat(64));
    assert!(meldezeile_lesen(lang.as_bytes()).is_some());
    for falsch in [
        &b"anfordern pruefer claude m-1 mittel"[..],
        b"anfordern pruefer claude m-1\n",
        b"anfordern pruefer claude m-1 mittel extra\n",
        b"anfordern  pruefer claude m-1 mittel\n",
        b"anfordern Pruefer claude m-1 mittel\n",
        b"anfordern pruefer claude m-1 mittel\n\n",
        b"starten pruefer claude m-1 mittel\n",
        b"anfordern s-1 claude m-1 mittel\r\n",
        b"anfordern pruefer claude m 1 mittel\n",
        b"anfordern pruefer claude m\\1 mittel\n",
    ] {
        assert!(
            meldezeile_lesen(falsch).is_none(),
            "{}",
            String::from_utf8_lossy(falsch)
        );
    }
    let zu_lang = format!(
        "anfordern {} {} {} mittel\n",
        "r".repeat(64),
        "h".repeat(64),
        "m".repeat(64)
    );
    assert!(zu_lang.len() <= MELDEZEILE_MAX);
    let genau = format!(
        "anfordern {} {} {} {}\n",
        "r".repeat(64),
        "h".repeat(64),
        "m".repeat(64),
        "e".repeat(50)
    );
    assert_eq!(genau.len(), MELDEZEILE_MAX);
    assert!(meldezeile_lesen(genau.as_bytes()).is_some());
    let ueber = format!(
        "anfordern {} {} {} {}\n",
        "r".repeat(64),
        "h".repeat(64),
        "m".repeat(64),
        "e".repeat(64)
    );
    assert!(ueber.len() > MELDEZEILE_MAX);
    assert!(meldezeile_lesen(ueber.as_bytes()).is_none());
}

#[test]
fn lauf_stelle_braucht_die_erwartete_kennung() {
    let gut = json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}});
    assert_eq!(
        ort_lesen_fuer(&gut, false),
        Some(Ort {
            ordner: Some(PathBuf::from("/srv/beispiel/stelle")),
            erwartet: Erwartet::Unix { uid: 501 },
            nachweis: None
        })
    );
    for falsch in [
        json!({"ordner": "/srv/beispiel/stelle"}),
        json!({"ordner": "/srv/beispiel/stelle", "uid": 501}),
        json!({"ordner": "/srv/beispiel/stelle", "kanal": "stelle"}),
        json!({"ordner": "/srv/beispiel/stelle", "erwartet": {}}),
        json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501, "gid": 1}}),
        json!({"ordner": "relativ", "erwartet": {"uid": 501}}),
        json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": -1}}),
        json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}, "kanal": "stelle"}),
        json!({"erwartet": {"sid": "S-1-5-18"}}),
        json!("stelle"),
    ] {
        assert_eq!(ort_lesen_fuer(&falsch, false), None, "{falsch}");
    }
}

/// `ort_lesen` takes the form of the system it runs on and no other.
#[test]
fn lauf_stelle_nimmt_die_form_des_eigenen_systems() {
    let unix = json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}});
    let windows = json!({"erwartet": {"sid": DIENST_SID_BEISPIEL}});
    let (gut, falsch) = if peerkanal::System::aktuell().ist_windows() {
        (windows, unix)
    } else {
        (unix, windows)
    };
    assert!(ort_lesen(&gut).is_some());
    assert_eq!(ort_lesen(&falsch), None);
}

/// The SID of the service account of the point, the only kind of identity `lauf.stelle` accepts under Windows.
const DIENST_SID_BEISPIEL: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

#[test]
fn der_faden_weckt_die_schleife_und_blockiert_sie_nie() {
    let o = Ordner::neu("faden");
    let offen = json!({"ok": true, "ergebnis": "offene", "offene": []}).to_string();
    let (_, f) = attrappe(&o, KANAL_MENSCH, vec![offen]);
    let geweckt = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&geweckt);
    let faden = Faden::starten(
        ort(&o, ich()),
        Box::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }),
    );
    assert!(faden.auftrag(Auftrag::Offene));
    let ende = std::time::Instant::now() + Duration::from_secs(5);
    let mut da = Vec::new();
    while da.is_empty() && std::time::Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(10));
        da = faden.abholen();
    }
    assert_eq!(da, vec![Rueckmeldung::Offene(Ok(Vec::new()))]);
    assert_eq!(geweckt.load(Ordering::SeqCst), 1);
    f.beenden(&o);
    // a release while the point is gone: an answer comes, and it is no release
    assert!(faden.auftrag(Auftrag::Entscheiden {
        nr: 3,
        anfrage: MF.to_owned(),
        entscheidung: "erteilen".to_owned(),
        nachweis: "h1:x".to_owned(),
    }));
    let mut da = Vec::new();
    while da.is_empty() && std::time::Instant::now() < ende + Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
        da = faden.abholen();
    }
    assert_eq!(
        da,
        vec![Rueckmeldung::Entschieden {
            nr: 3,
            anfrage: MF.to_owned(),
            ergebnis: Err(Fehlschlag::Dienst(NICHT_ERREICHBAR))
        }]
    );
}

#[test]
fn die_ablehnungen_haben_feste_formen() {
    assert_eq!(
        ablehnung(&Fehlschlag::Dienst(NICHT_ERREICHBAR)),
        json!({"grund": NICHT_ERREICHBAR, "code": NICHT_ERREICHBAR, "text": "Stelle nicht erreichbar"})
    );
    assert_eq!(
        ablehnung(&Fehlschlag::Dienst(ANTWORT_UNGUELTIG)),
        json!({"grund": "stelle_antwort_ungueltig", "code": "stelle_antwort_ungueltig", "text": "Antwort der Stelle ungueltig"})
    );
    assert_eq!(
        ablehnung(&Fehlschlag::Stelle("stelle.nachweis_ungueltig".to_owned())),
        json!({"grund": "stelle_abgelehnt", "code": "stelle.nachweis_ungueltig"})
    );
    assert_eq!(zweite_anforderung(), b"abgelehnt anfordern_offen\n");
}

#[test]
fn die_wanduhr_ist_die_zeit_des_systems() {
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    let jetzt = i64::try_from(jetzt).expect("ms");
    assert!((wanduhr_ms() - jetzt).abs() < 60_000);
}

#[test]
fn lauf_stelle_unter_windows_nennt_nur_die_sid() {
    let stelle = peerkanal::Sid::dienst("wb-stelle").expect("sid");
    let sid = stelle.als_str();
    assert_eq!(
        ort_lesen_fuer(&json!({"erwartet": {"sid": sid}}), true),
        Some(Ort {
            ordner: None,
            erwartet: Erwartet::Windows {
                sid: stelle.clone()
            },
            nachweis: None
        })
    );
    for falsch in [
        json!({"erwartet": {"sid": sid}, "ordner": "/srv/beispiel/stelle"}),
        json!({"erwartet": {"uid": 501}}),
        json!({"erwartet": {"sid": "x"}}),
        json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}}),
        json!({"erwartet": {"sid": sid, "uid": 501}}),
        json!({"erwartet": {"sid": 5}}),
    ] {
        assert_eq!(ort_lesen_fuer(&falsch, true), None, "{falsch}");
    }
    assert_eq!(
        ort_lesen_fuer(&json!({"erwartet": {"sid": sid}}), false),
        None
    );
}

/// Contract `stelle` section 16.11: under Windows `erwartet.sid` is the SID of a virtual service account, never one of a person
/// or of `SYSTEM`. A person as the owner of the pipe would prove only "a process of the person", a squatter of the name too.
#[test]
fn unter_windows_gilt_als_erwartet_nur_ein_dienstkonto() {
    let gut = |sid: &str| ort_lesen_fuer(&json!({"erwartet": {"sid": sid}}), true);
    let stelle = peerkanal::Sid::dienst("wb-stelle").expect("sid");
    assert!(gut(stelle.als_str()).is_some());
    // another service account has the same form; the exact SID of the point is the matter of the installation
    assert!(gut(DIENST_SID_BEISPIEL).is_some());
    assert!(gut(peerkanal::Sid::dienst("wb-halter").expect("sid").als_str()).is_some());
    for person in [
        // a local or domain account, an Entra ID account, `SYSTEM`
        "S-1-5-21-1000000001-1000000002-1000000003-1001",
        "S-1-12-1-1000000001-1000000002-1000000003-1000000004",
        "S-1-5-18",
        // the prefix of a service account with too few or too many numbers, and none
        "S-1-5-80-1-2-3-4",
        "S-1-5-80-1-2-3-4-5-6",
        "S-1-5-80-",
        "S-1-5-80",
        // the form of a package SID
        "S-1-15-2-1-2-3-4-5-6-7",
        "",
    ] {
        assert!(gut(person).is_none(), "{person}");
    }
}

/// A line of exactly `n` bytes with its LF: the object `{"x": "aaa..."}`.
fn antwort_der_laenge(n: usize) -> String {
    let leer = json!({"x": ""}).to_string().len() + 1;
    json!({"x": "a".repeat(n - leer)}).to_string()
}

#[test]
fn rahmen_und_antwort_haben_mit_lf_hoechstens_die_grenze() {
    let o = Ordner::neu("grenze");
    let ort_ = ort(&o, ich());
    let (gesehen, f) = attrappe(
        &o,
        KANAL_MENSCH,
        vec![
            antwort_der_laenge(RAHMEN_MAX),
            antwort_der_laenge(RAHMEN_MAX + 1),
            String::new(),
        ],
    );
    // the frame `{"eingabe":{"a":"..."},"vorgang":"v"}` with its LF of exactly n bytes
    let eingabe = |n: usize| {
        let leer = json!({"vorgang": "v", "eingabe": {"a": ""}})
            .to_string()
            .len()
            + 1;
        json!({"a": "a".repeat(n - leer)})
    };
    let erste = fragen(&ort_, KANAL_MENSCH, "v", &eingabe(RAHMEN_MAX)).expect("at the bound");
    assert_eq!(erste.len(), 1);
    assert_eq!(
        fragen(&ort_, KANAL_MENSCH, "v", &json!({})),
        Err(NICHT_ERREICHBAR),
        "an answer above the bound"
    );
    assert_eq!(
        fragen(&ort_, KANAL_MENSCH, "v", &eingabe(RAHMEN_MAX + 1)),
        Err(NICHT_ERREICHBAR),
        "a frame above the bound"
    );
    f.beenden(&o);
    let g = gesehen.lock().expect("lock");
    assert_eq!(g.len(), 2, "the frame above the bound sends no byte");
    assert_eq!(g[1], json!({"vorgang": "v", "eingabe": {}}));
}

#[test]
fn eine_antwort_ohne_lf_ist_keine_antwort() {
    let o = Ordner::neu("ohnelf");
    let (_, f) = attrappe_roh(&o, KANAL_MENSCH, vec![b"{\"ok\":true}".to_vec()]);
    assert_eq!(
        fragen(&ort(&o, ich()), KANAL_MENSCH, "v", &json!({})),
        Err(NICHT_ERREICHBAR)
    );
    f.beenden(&o);
}

fn objekt(x: &Value) -> Map<String, Value> {
    x.as_object().expect("object").clone()
}

#[test]
fn die_antworten_haben_genau_ihre_schluessel() {
    let ent = |x: Value| entscheidung_lesen(&objekt(&x), MF);
    assert_eq!(
        ent(json!({"ok": true, "ergebnis": "abgelehnt", "anfrage": MF})),
        Some(Entschieden::Abgelehnt)
    );
    for falsch in [
        json!({"ok": true, "ergebnis": "abgelehnt", "anfrage": MF, "x": 1}),
        json!({"ok": true, "ergebnis": "abgelehnt", "anfrage": "mf-1795179540000-2"}),
        json!({"ok": false, "ergebnis": "abgelehnt", "anfrage": MF}),
        json!({"ok": true, "ergebnis": "erteilt", "anfrage": "mf-1795179540000-2", "einloesen_bis_ms": 7}),
        json!({"ok": true, "ergebnis": "erteilt", "anfrage": MF, "einloesen_bis_ms": "7"}),
    ] {
        assert_eq!(ent(falsch.clone()), None, "{falsch}");
    }
    let eintrag = json!({"anfrage": MF, "server": "tickets", "sitzung": "s-1", "werkzeug": "update", "vorschau": "v",
                         "vorschau_sha256": null, "digest": D, "frist_bis_ms": 9});
    let gut = json!({"ok": true, "ergebnis": "offene", "offene": [eintrag]});
    let liste = offene_lesen(&objekt(&gut)).expect("open");
    assert_eq!(liste[0].vorschau.as_deref(), Some("v"));
    let mut falsch = Vec::new();
    for (k, v) in [
        ("ok", json!(false)),
        ("ergebnis", json!("andere")),
        ("x", json!(1)),
    ] {
        let mut f = gut.clone();
        f[k] = v;
        falsch.push(f);
    }
    let mut zahl = gut.clone();
    zahl["offene"][0]["vorschau"] = json!(3);
    falsch.push(zahl);
    for f in falsch {
        assert_eq!(offene_lesen(&objekt(&f)), None, "{f}");
    }
    let hex = "0123456789abcdef0123456789abcdef";
    let ps = |p: &str| json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": p});
    assert_eq!(
        pseudonym_lesen(&objekt(&ps(&format!("ps_{hex}")))),
        Some(format!("ps_{hex}"))
    );
    for falsch in [
        ps(&format!("ps_{hex}0")),
        ps(&format!("px_{hex}")),
        ps(&format!("ps_{}", hex.to_uppercase())),
        json!({"ok": true, "ergebnis": "anders", "pseudonym": format!("ps_{hex}")}),
        json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": format!("ps_{hex}"), "x": 1}),
    ] {
        assert_eq!(pseudonym_lesen(&objekt(&falsch)), None, "{falsch}");
    }
}

#[test]
fn ein_faden_nur_mit_lauf_stelle() {
    assert!(Faden::aus_lauf(None).is_none());
    let o = Ordner::neu("auslauf");
    assert!(Faden::aus_lauf(Some(ort(&o, ich()))).is_some());
}

#[test]
fn die_form_der_freigabe_folgt_r_l6_dann_die_anzahl() {
    let f = |x: Value| freigabe_form(&objekt(&x));
    assert_eq!(
        f(json!({"art": "Freigabe", "anfragen": [MF]})),
        Ok(Freigabe {
            anfrage: MF.to_owned(),
            entscheidung: "erteilen",
            begruendung: None
        })
    );
    assert_eq!(
        f(
            json!({"art": "Freigabe", "anfragen": [MF], "entscheidung": "ablehnen", "begruendung": "b".repeat(500)})
        ),
        Ok(Freigabe {
            anfrage: MF.to_owned(),
            entscheidung: "ablehnen",
            begruendung: Some("b".repeat(500))
        })
    );
    assert_eq!(
        f(json!({"art": "Freigabe", "anfragen": [MF], "entscheidung": "erteilen"}))
            .map(|g| g.entscheidung),
        Ok("erteilen")
    );
    let ab = |b: Value| json!({"art": "Freigabe", "anfragen": [MF], "entscheidung": "ablehnen", "begruendung": b});
    for (x, grund) in [
        (
            json!({"art": "Freigabe", "anfragen": [MF], "sitzung": "s-1"}),
            "ereignis_ungueltig",
        ),
        (
            json!({"art": "Freigabe", "anfragen": MF}),
            "ereignis_ungueltig",
        ),
        (json!({"art": "Freigabe"}), "ereignis_ungueltig"),
        (
            json!({"art": "Freigabe", "anfragen": [MF, 3]}),
            "ereignis_ungueltig",
        ),
        (
            json!({"art": "Freigabe", "anfragen": [MF], "entscheidung": "vielleicht"}),
            "ereignis_ungueltig",
        ),
        (
            json!({"art": "Freigabe", "anfragen": [MF], "entscheidung": 1}),
            "ereignis_ungueltig",
        ),
        (ab(json!(null)), "ereignis_ungueltig"),
        (
            json!({"art": "Freigabe", "anfragen": [MF], "begruendung": "b"}),
            "begruendung_nur_bei_ablehnen",
        ),
        (ab(json!("")), "begruendung_ungueltig"),
        (ab(json!("b".repeat(501))), "begruendung_ungueltig"),
        (ab(json!("a\nb")), "begruendung_ungueltig"),
        (ab(json!("a\u{7f}")), "begruendung_ungueltig"),
        (ab(json!("a\u{9f}")), "begruendung_ungueltig"),
        (
            json!({"art": "Freigabe", "anfragen": [MF, "mf-2"]}),
            "sammelfreigabe",
        ),
        (json!({"art": "Freigabe", "anfragen": []}), "sammelfreigabe"),
        // the form comes before the count
        (
            json!({"art": "Freigabe", "anfragen": [MF, "mf-2"], "entscheidung": "x"}),
            "ereignis_ungueltig",
        ),
    ] {
        assert_eq!(f(x.clone()), Err(grund), "{x}");
    }
    // the characters at the edges of the forbidden ranges are allowed
    assert!(f(ab(json!("a\u{20}\u{7e}\u{a0}"))).is_ok());
    assert_eq!(
        VERBOTEN,
        ["nachweis", "wer", "konto", "person", "uid", "sid"]
    );
}

#[test]
fn die_lage_der_anfrage_in_ihrer_reihenfolge() {
    assert_eq!(freigabe_lage(true, true, Some("offen"), false), Ok(()));
    for (bekannt, raum, zustand, wartet, grund) in [
        (false, true, Some("offen"), false, "anfrage_unbekannt"),
        (false, false, None, false, "anfrage_unbekannt"),
        (true, false, Some("offen"), false, "fremder_kundenraum"),
        (true, true, Some("abgelaufen"), false, "abgelaufen"),
        (true, true, Some("erteilt"), false, "nicht_offen"),
        (true, true, Some("offen"), true, "nicht_offen"),
        (true, true, None, false, "anfrage_unbekannt"),
    ] {
        assert_eq!(
            freigabe_lage(bekannt, raum, zustand, wartet),
            Err(grund),
            "{bekannt} {raum} {zustand:?} {wartet}"
        );
    }
}

const PS: &str = "ps_0123456789abcdef0123456789abcdef";

#[cfg(unix)]
fn offen_mit(vorschau_sha256: Option<&str>) -> Offen {
    Offen {
        anfrage: MF.to_owned(),
        sitzung: "s-1".to_owned(),
        werkzeug: "update".to_owned(),
        vorschau: None,
        frist_bis_ms: 9,
        digest: D.to_owned(),
        vorschau_sha256: vorschau_sha256.map(str::to_owned),
    }
}

#[cfg(unix)]
#[test]
fn den_nachweis_bildet_der_dienst_und_die_stelle_nimmt_ihn_an() {
    use stelle::Nachweispruefer;
    let o = Ordner::neu("nachweis");
    let pfad = o.0.join("schluessel");
    let schluessel = [9u8; 32];
    fs::write(&pfad, schluessel).expect("key");
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o600)).expect("chmod");
    let ort = Nachweisort {
        schluessel: pfad.clone(),
        konten: [("uid-501".to_owned(), PS.to_owned())]
            .into_iter()
            .collect(),
        eigenes: false,
    };
    let pruefer = stelle::PrueferH1::neu(schluessel);
    let h = "e1".repeat(32);
    for (entscheidung, vorschau) in [("erteilen", None), ("ablehnen", Some(h.as_str()))] {
        let offen = offen_mit(vorschau);
        let n = nachweis_bilden(Some(&ort), "uid-501", &offen, entscheidung).expect("proof");
        let herausforderung = stelle::herausforderung(MF, D, entscheidung, vorschau);
        assert_eq!(
            pruefer.pruefe(&herausforderung, &n),
            Ok(PS.to_owned()),
            "{entscheidung}"
        );
        // the binding of the request: another digest or preview, or the other decision, does not hold
        let andere = if entscheidung == "erteilen" {
            "ablehnen"
        } else {
            "erteilen"
        };
        assert!(
            pruefer
                .pruefe(&stelle::herausforderung(MF, D, andere, vorschau), &n)
                .is_err()
        );
        assert!(
            pruefer
                .pruefe(&stelle::herausforderung(MF, &h, entscheidung, vorschau), &n)
                .is_err()
        );
        assert!(!n.contains(&format!("{schluessel:?}")));
    }
    let offen = offen_mit(None);
    // no account of this name, no configuration
    assert_eq!(
        nachweis_bilden(Some(&ort), "uid-502", &offen, "erteilen"),
        Err(KONTO_OHNE_PERSON)
    );
    assert_eq!(
        nachweis_bilden(None, "uid-501", &offen, "erteilen"),
        Err(KONTO_OHNE_PERSON)
    );
    // the key file: not 0600, missing, a link
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o640)).expect("chmod");
    assert_eq!(
        nachweis_bilden(Some(&ort), "uid-501", &offen, "erteilen"),
        Err(SCHLUESSEL_FEHLT)
    );
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o600)).expect("chmod");
    let link = o.0.join("link");
    std::os::unix::fs::symlink(&pfad, &link).expect("link");
    let mut ueber_link = ort.clone();
    ueber_link.schluessel = link;
    assert_eq!(
        nachweis_bilden(Some(&ueber_link), "uid-501", &offen, "erteilen"),
        Err(SCHLUESSEL_FEHLT)
    );
    fs::remove_file(&pfad).expect("remove");
    assert_eq!(
        nachweis_bilden(Some(&ort), "uid-501", &offen, "erteilen"),
        Err(SCHLUESSEL_FEHLT)
    );
}

#[test]
fn lauf_stelle_nennt_den_nachweis_streng() {
    let n = json!({"schluessel": "/srv/beispiel/h1.key", "konten": {"uid-501": PS}});
    let ort = ort_lesen_fuer(
        &json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}, "nachweis": n}),
        false,
    )
    .expect("ort");
    assert_eq!(
        ort.nachweis,
        Some(Nachweisort {
            schluessel: PathBuf::from("/srv/beispiel/h1.key"),
            konten: [("uid-501".to_owned(), PS.to_owned())]
                .into_iter()
                .collect(),
            eigenes: false,
        })
    );
    assert!(
        ort_lesen_fuer(
            &json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501},
                    "nachweis": {"schluessel": "/k", "konten": {}}}),
            false
        )
        .is_some()
    );
    let mut viele = Map::new();
    for u in 0..=KONTEN_MAX {
        viele.insert(format!("uid-{u}"), json!(PS));
    }
    for falsch in [
        json!({"schluessel": "relativ.key", "konten": {"uid-501": PS}}),
        json!({"schluessel": "/k", "konten": {"uid-0501": PS}}),
        json!({"schluessel": "/k", "konten": {"uid-x": PS}}),
        json!({"schluessel": "/k", "konten": {"sid-S-1-5-18": PS}}),
        json!({"schluessel": "/k", "konten": {"uid-501": "ps_x"}}),
        json!({"schluessel": "/k", "konten": {"uid-501": PS}, "x": 1}),
        json!({"schluessel": "/k"}),
        json!({"schluessel": "/k", "konten": Value::Object(viele)}),
        json!("/k"),
    ] {
        let wert =
            json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}, "nachweis": falsch});
        assert_eq!(ort_lesen_fuer(&wert, false), None, "{wert}");
    }
    // under Windows the accounts are SIDs
    let dienst = DIENST_SID_BEISPIEL;
    let w = json!({"erwartet": {"sid": dienst}, "nachweis": {"schluessel": "C:\\ProgramData\\beispiel\\h1", "konten": {"sid-s-1-5-18": PS}}});
    let w_ort = ort_lesen_fuer(&w, true).expect("windows");
    assert!(
        w_ort
            .nachweis
            .is_some_and(|n| n.konten.contains_key("sid-s-1-5-18"))
    );
    // the keys are small (DI-L11 point 4): the upper form and a mixed form are no account
    for gross in [
        "sid-S-1-5-18",
        "sid-S-1-5-21-1-2-3-1001",
        "sid-s-1-5-21-1-2-3-1001X",
    ] {
        let w = json!({"erwartet": {"sid": dienst}, "nachweis": {"schluessel": "C:\\k", "konten": {gross: PS}}});
        assert_eq!(ort_lesen_fuer(&w, true), None, "{gross}");
    }
    assert!(konto_form("sid-s-1-5-21-1-2-3-1001", true));
    assert!(konto_form("sid-s-1-12-1-1-2-3-4", true));
    assert!(!konto_form("sid-S-1-5-21-1-2-3-1001", true));
    assert!(!konto_form("sid-s-1-5-21-1-2-3", true), "three groups");
    assert!(!konto_form("sid-", true) && !konto_form("uid-1", true));
    let w_uid = json!({"erwartet": {"sid": dienst}, "nachweis": {"schluessel": "C:\\k", "konten": {"uid-1": PS}}});
    assert_eq!(ort_lesen_fuer(&w_uid, true), None);
    // under Windows the key file has the form of a drive path, whatever system the service runs on: no path from the root, no
    // relative path, no UNC path, no device path
    for pfad in [
        "/k",
        "k",
        "C:k",
        "\\\\server\\freigabe\\k",
        "\\\\.\\pipe\\k",
        "C:\\",
    ] {
        let w =
            json!({"erwartet": {"sid": dienst}, "nachweis": {"schluessel": pfad, "konten": {}}});
        assert_eq!(ort_lesen_fuer(&w, true), None, "{pfad}");
    }
    // and under Unix a path from the root, whatever system it runs on
    let u = json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501}, "nachweis": {"schluessel": "C:\\k", "konten": {}}});
    assert_eq!(ort_lesen_fuer(&u, false), None);
    assert!(konto_form("uid-0", false) && konto_form("uid-4294967295", false));
    assert!(!konto_form("uid-4294967296", false) && !konto_form("uid-", false));
}

#[test]
fn offene_nennen_digest_und_vorschau_als_sha256() {
    let eintrag = |digest: Value, vs: Value| {
        json!({"ok": true, "ergebnis": "offene", "offene": [{"anfrage": MF, "server": "tickets", "sitzung": "s-1",
            "werkzeug": "update", "vorschau": "v", "vorschau_sha256": vs, "digest": digest, "frist_bis_ms": 9}]})
    };
    let liste = offene_lesen(&objekt(&eintrag(json!(D), json!(D)))).expect("open");
    assert_eq!(
        (
            liste[0].digest.as_str(),
            liste[0].vorschau_sha256.as_deref()
        ),
        (D, Some(D))
    );
    for (digest, vs) in [
        (json!("d"), json!(null)),
        (json!(D.to_uppercase()), json!(null)),
        (json!(null), json!(null)),
        (json!(D), json!("v")),
        (json!(D), json!(3)),
    ] {
        assert_eq!(
            offene_lesen(&objekt(&eintrag(digest.clone(), vs.clone()))),
            None,
            "{digest} {vs}"
        );
    }
}

#[test]
fn eine_anfrage_ohne_sitzung_fehlt_einzeln_und_jede_andere_form_bleibt_ein_fehler() {
    let eintrag = |anfrage: &str, sitzung: Value| {
        json!({"anfrage": anfrage, "server": "brain", "sitzung": sitzung, "werkzeug": "brain_senken", "vorschau": "v",
               "vorschau_sha256": null, "digest": D, "frist_bis_ms": 9})
    };
    let antwort =
        |eintraege: Vec<Value>| json!({"ok": true, "ergebnis": "offene", "offene": eintraege});
    // `null` next to a normal entry: the list is read, only the entry without a session is left out
    let liste = offene_lesen(&objekt(&antwort(vec![
        eintrag("mf-1795179540000-2", json!(null)),
        eintrag(MF, json!("s-1")),
    ])))
    .expect("open");
    assert_eq!(liste.len(), 1);
    assert_eq!(
        (liste[0].anfrage.as_str(), liste[0].sitzung.as_str()),
        (MF, "s-1")
    );
    // only `null` in the list: an empty list, not an invalid answer
    assert_eq!(
        offene_lesen(&objekt(&antwort(vec![eintrag(MF, json!(null))]))),
        Some(Vec::new())
    );
    // every other form of `sitzung` stays an error for the whole answer, also next to a good entry
    for sitzung in [
        json!(5),
        json!(""),
        json!("S 1"),
        json!(true),
        json!([]),
        json!({}),
    ] {
        assert_eq!(
            offene_lesen(&objekt(&antwort(vec![
                eintrag(MF, json!("s-1")),
                eintrag("mf-1795179540000-2", sitzung.clone()),
            ]))),
            None,
            "{sitzung}"
        );
    }
    // the field missing: an error as before
    let mut ohne = eintrag(MF, json!("s-1"));
    ohne.as_object_mut().expect("object").remove("sitzung");
    assert_eq!(offene_lesen(&objekt(&antwort(vec![ohne]))), None);
    // the entry without a session is read in full form: another field out of form still invalidates the answer
    for (feld, wert) in [
        ("vorschau", json!(3)),
        ("digest", json!("d")),
        ("frist_bis_ms", json!("9")),
        ("werkzeug", json!(null)),
    ] {
        let mut e = eintrag(MF, json!(null));
        e[feld] = wert.clone();
        assert_eq!(
            offene_lesen(&objekt(&antwort(vec![e]))),
            None,
            "{feld} {wert}"
        );
    }
}

#[test]
fn das_konto_kommt_nur_aus_der_messung_des_lokalen_wegs() {
    let sid = "S-1-5-21-1000000001-1000000002-1000000003-1001";
    assert_eq!(
        konto_aus(&json!({"system": "linux", "uid": 501, "sid": null, "name": "anna"})),
        Some("uid-501".to_owned())
    );
    assert_eq!(
        konto_aus(&json!({"system": "macos", "uid": 0, "sid": null, "name": "root"})),
        Some("uid-0".to_owned())
    );
    assert_eq!(
        konto_aus(&json!({"system": "linux", "uid": u32::MAX, "sid": null, "name": "x"})),
        Some(format!("uid-{}", u32::MAX))
    );
    assert_eq!(
        konto_aus(&json!({"system": "windows", "uid": null, "sid": sid, "name": "D\\anna"})),
        Some("sid-s-1-5-21-1000000001-1000000002-1000000003-1001".to_owned())
    );
    // decision of the orchestrator, 16.12.2026: `sid-` and the whole SID in lower case
    assert_eq!(
        konto_aus(
            &json!({"system": "windows", "uid": null, "sid": "S-1-5-21-1-2-3-1001", "name": "D\\a"})
        ),
        Some("sid-s-1-5-21-1-2-3-1001".to_owned())
    );
    assert_eq!(
        sid_kennung("S-1-5-21-1-2-3-1001"),
        "sid-s-1-5-21-1-2-3-1001"
    );
    assert!(konto_form(&sid_kennung(sid), true));
    for falsch in [
        json!({"system": "linux", "uid": null, "sid": null, "name": "anna"}),
        json!({"system": "linux", "name": "anna"}),
        json!({"system": "linux", "uid": 501, "sid": sid, "name": "anna"}),
        json!({"system": "linux", "uid": u64::from(u32::MAX) + 1, "sid": null, "name": "x"}),
        json!({"system": "linux", "uid": -1, "sid": null, "name": "x"}),
        json!({"system": "linux", "uid": "501", "sid": null, "name": "x"}),
        json!({"system": "windows", "uid": null, "sid": "S-x", "name": "x"}),
        json!({"system": "windows", "uid": null, "sid": 5, "name": "x"}),
        json!(null),
    ] {
        assert_eq!(konto_aus(&falsch), None, "{falsch}");
    }
}

#[test]
fn die_zusage_und_die_antworten_von_stufe_2_haben_ihre_form() {
    for gut in [ZS, "zs-0-1", "zs-123456789012345-9999999999"] {
        assert!(zusage_form(gut), "{gut}");
    }
    for falsch in [
        "zs-1-0",
        "zs-1-01",
        "zs--1",
        "zs-1-",
        "zs-1234567890123456-1",
        "zs-1-12345678901",
        "zt-1-1",
        "zs-1-1-1",
        "zs-a-1",
        "ZS-1-1",
    ] {
        assert!(!zusage_form(falsch), "{falsch}");
    }
    let frei =
        json!({"ok": true, "ergebnis": "frei", "sitzung": "s-1", "zusage": ZS, "zusage_bis_ms": 9});
    assert_eq!(frei_lesen(&objekt(&frei), "s-1"), Some(ZS.to_owned()));
    assert_eq!(frei_lesen(&objekt(&frei), "s-2"), None);
    let mut falsch = Vec::new();
    for (k, v) in [
        ("ok", json!(false)),
        ("ergebnis", json!("gestartet")),
        ("zusage", json!("zs-1-0")),
        ("zusage", json!(1)),
        ("zusage_bis_ms", json!("9")),
        ("zusage_bis_ms", json!(9.5)),
        ("x", json!(1)),
    ] {
        let mut f = frei.clone();
        f[k] = v;
        falsch.push(f);
    }
    for k in ["zusage", "zusage_bis_ms", "sitzung"] {
        let mut f = frei.clone();
        f.as_object_mut().expect("object").remove(k);
        falsch.push(f);
    }
    for f in falsch {
        assert_eq!(frei_lesen(&objekt(&f), "s-1"), None, "{f}");
    }
    let gestartet = json!({"ok": true, "ergebnis": "gestartet", "sitzung": "s-2", "route": "cloud-beispiel", "route_art": "cloud"});
    assert_eq!(gestartet_lesen(&objekt(&gestartet), "s-2"), Some(()));
    let mut lokal = gestartet.clone();
    lokal["route_art"] = json!("lokal");
    assert_eq!(gestartet_lesen(&objekt(&lokal), "s-2"), Some(()));
    assert_eq!(gestartet_lesen(&objekt(&gestartet), "s-1"), None);
    for (k, v) in [
        ("ok", json!(false)),
        ("ergebnis", json!("frei")),
        ("route", json!(null)),
        ("route_art", json!("andere")),
        ("x", json!(1)),
    ] {
        let mut f = gestartet.clone();
        f[k] = v;
        assert_eq!(gestartet_lesen(&objekt(&f), "s-2"), None, "{f}");
    }
}

#[test]
fn sitzung_starten_traegt_die_bytes_der_startdatei_und_beim_worker_orchestrator_und_zusage() {
    let inhalt = br#"{"fassung":2,"sitzung":"s-2","name":"\u00e4"}"#;
    let e = starten_eingabe(inhalt, None, None).expect("text");
    assert_eq!(
        e,
        json!({"start": {"text": String::from_utf8_lossy(inhalt)}})
    );
    assert_eq!(
        e["start"]["text"].as_str().expect("text").as_bytes(),
        inhalt,
        "exactly the bytes"
    );
    assert_eq!(
        starten_eingabe(inhalt, Some("s-1"), Some(ZS)).expect("worker"),
        json!({"start": {"text": String::from_utf8_lossy(inhalt)}, "orchestrator": "s-1", "zusage": ZS})
    );
    // a worker started without a promise names its orchestrator: the authority refuses it (`stelle.zusage_ungueltig`)
    assert_eq!(
        starten_eingabe(inhalt, Some("s-1"), None).expect("worker"),
        json!({"start": {"text": String::from_utf8_lossy(inhalt)}, "orchestrator": "s-1"})
    );
    // a promise without an orchestrator never goes
    assert_eq!(
        starten_eingabe(inhalt, None, Some(ZS)).expect("no worker"),
        json!({"start": {"text": String::from_utf8_lossy(inhalt)}})
    );
    assert_eq!(starten_eingabe(b"\xff", None, None), None);
}

/// `nachweis_fuer` (Nachtrag 19.12.2026): with `eigenes` only the own account gets the pseudonym of the point, and the point is asked
/// only for it; without `eigenes` the list stays as it is.
#[test]
fn eigenes_gibt_nur_dem_eigenen_konto_eine_person() {
    let eigen = Nachweisort {
        schluessel: PathBuf::from("/k"),
        konten: std::collections::BTreeMap::new(),
        eigenes: true,
    };
    let mit = |ps: &str| Nachweisort {
        schluessel: PathBuf::from("/k"),
        konten: [("uid-501".to_owned(), ps.to_owned())]
            .into_iter()
            .collect(),
        eigenes: false,
    };
    assert_eq!(
        nachweis_fuer(Some(&eigen), "uid-501", Some("uid-501"), || Some(
            PS.to_owned()
        )),
        Some(mit(PS))
    );
    let leer = Nachweisort {
        schluessel: PathBuf::from("/k"),
        konten: std::collections::BTreeMap::new(),
        eigenes: false,
    };
    let gefragt = std::cell::Cell::new(false);
    let frage = || {
        gefragt.set(true);
        Some(PS.to_owned())
    };
    assert_eq!(
        nachweis_fuer(Some(&eigen), "uid-502", Some("uid-501"), frage),
        Some(leer.clone())
    );
    assert!(!gefragt.get(), "the point is not asked for another account");
    assert_eq!(
        nachweis_fuer(Some(&eigen), "uid-501", None, || Some(PS.to_owned())),
        Some(leer.clone())
    );
    assert_eq!(
        nachweis_fuer(Some(&eigen), "uid-501", Some("uid-501"), || None),
        Some(leer)
    );
    let liste = mit(PS);
    assert_eq!(
        nachweis_fuer(Some(&liste), "uid-502", Some("uid-502"), || Some(
            PS.to_owned()
        )),
        Some(mit(PS))
    );
    assert_eq!(
        nachweis_fuer(None, "uid-501", Some("uid-501"), || Some(PS.to_owned())),
        None
    );
}

/// `"konten": "eigenes"` (Nachtrag 19.12.2026): only under Unix, only this text.
#[test]
fn lauf_stelle_nennt_eigenes_nur_unter_unix() {
    let eigen = ort_lesen_fuer(
        &json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501},
                "nachweis": {"schluessel": "/k", "konten": "eigenes"}}),
        false,
    )
    .expect("ort");
    assert_eq!(
        eigen.nachweis,
        Some(Nachweisort {
            schluessel: PathBuf::from("/k"),
            konten: std::collections::BTreeMap::new(),
            eigenes: true,
        })
    );
    for falsch in [
        json!("Eigenes"),
        json!("eigen"),
        json!(["eigenes"]),
        json!(null),
    ] {
        let wert = json!({"ordner": "/srv/beispiel/stelle", "erwartet": {"uid": 501},
                          "nachweis": {"schluessel": "/k", "konten": falsch}});
        assert_eq!(ort_lesen_fuer(&wert, false), None, "{wert}");
    }
    assert_eq!(
        ort_lesen_fuer(
            &json!({"erwartet": {"sid": DIENST_SID_BEISPIEL},
                    "nachweis": {"schluessel": "C:\\k", "konten": "eigenes"}}),
            true
        ),
        None
    );
}

#[test]
fn sitzung_starten_traegt_das_gemessene_konto_nur_in_der_form_der_adminliste() {
    let mut e = json!({"start": {"text": "{}"}});
    konto_einsetzen(
        &mut e,
        &crate::lokal::Wer::windows("S-1-5-21-1-2-3-1001".to_owned(), "PC\\anna".to_owned()),
    );
    assert_eq!(
        e,
        json!({"start": {"text": "{}"}}),
        "a name outside the form goes without account"
    );
    #[cfg(unix)]
    {
        konto_einsetzen(
            &mut e,
            &crate::lokal::Wer::unix("linux", 1001, "anna".to_owned()),
        );
        assert_eq!(
            e,
            json!({"start": {"text": "{}"}, "konto": "anna", "konto_id": "uid-1001"})
        );
    }
}

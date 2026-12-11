//! The draft marking in operation (A78; contract `dienst`, "Nachtrag 08.12.2026: Entwurfsmarkierung"): with `lauf.pflichten` and
//! the duty `entwurfsmarkierung`, every file of doku or quelltext that is new or changed in the working folder carries the marking
//! after the end of the child; without `lauf.pflichten` nothing is marked. `Abnahme` on the local way goes to a stand-in of the
//! point with the proof of the service; only after `abgenommen` the marking goes, and only while the file has the sha256 the human
//! saw. Over `dienst.sock` every acceptance is refused like a release.
#![cfg(unix)]
// Unix only; under Windows the service has no marking yet (contract `dienst`, OPEN of the Nachtrag)
#![cfg(feature = "pruefbau")] // the fixed child programs `--kind` exist in the test build only

mod gemeinsam;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ::stelle::Nachweispruefer;
use formate::kette::sha256_hex;
use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use peerkanal::{Annahme, Erlaubnis, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};
use serde_json::{Value, json};

/// Every input of `entwurf.abnehmen` the stand-in got.
type Gesehen = Arc<Mutex<Vec<Value>>>;

/// The pseudonym that `lauf.stelle.nachweis` gives the own account.
const PS: &str = "ps_0123456789abcdef0123456789abcdef";
/// The key of the proof in the file `lauf.stelle.nachweis.schluessel`.
const SCHLUESSEL: [u8; 32] = [7; 32];
/// The marking of A78.
const MARKE: &str = "Entwurf, KI-unterstützt";

/// The program of the started sessions: a script that runs the fixed child `lauf` of `wb-dienst` with its two arguments.
fn programm(w: &Wegwerf) -> String {
    let pfad = w.0.join("laufkind.sh");
    std::fs::write(
        &pfad,
        format!("#!/bin/sh\nexec {DIENST} --kind lauf \"$0\" \"$@\"\n"),
    )
    .expect("script");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// The stand-in of the point: on `stelle-kern` it answers `sitzung.starten` with `gestartet`, on `stelle-mensch` `mcp.offene`
/// with no open request and `entwurf.abnehmen` with `abgenommen` when the proof holds for [`PS`] (otherwise, or while `nein` is
/// set, with the refusal `stelle.nachweis_ungueltig`).
fn attrappe(ordner: &Path, nein: &Arc<AtomicBool>) -> Gesehen {
    let gesehen = Arc::new(Mutex::new(Vec::new()));
    for kanal in ["stelle-mensch", "stelle-kern"] {
        attrappe_auf(ordner, kanal, &gesehen, Arc::clone(nein));
    }
    gesehen
}

fn attrappe_auf(ordner: &Path, kanal: &str, gesehen: &Gesehen, nein: Arc<AtomicBool>) {
    let uid = std::fs::metadata(ordner).expect("folder").uid();
    let mut v = ServerVorgabe::neu(
        Kennung::neu(kanal).expect("name"),
        vec![Erlaubnis::Unix { uid, gid: None }],
        4,
    );
    v.unix = Some(UnixOrt {
        ordner: ordner.to_path_buf(),
        modus: SocketModus::M0600,
    });
    let server = Server::anlegen(v).expect("server");
    let g = Arc::clone(gesehen);
    let kern = kanal == "stelle-kern";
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
            let eingabe = &rahmen["eingabe"];
            let antwort = match rahmen["vorgang"].as_str() {
                Some("sitzung.starten") if kern => {
                    let start: Value =
                        serde_json::from_str(eingabe["start"]["text"].as_str().unwrap_or(""))
                            .unwrap_or_default();
                    json!({"ok": true, "ergebnis": "gestartet", "sitzung": start["sitzung"], "route": start["route"],
                           "route_art": "cloud"})
                }
                _ if kern => continue,
                Some("mcp.offene") => json!({"ok": true, "ergebnis": "offene", "offene": []}),
                Some("entwurf.abnehmen") => {
                    g.lock().expect("lock").push(eingabe.clone());
                    let inhalt = eingabe["inhalt"].as_str().unwrap_or("");
                    let gut = ::stelle::PrueferH1::neu(SCHLUESSEL).pruefe(
                        &::stelle::herausforderung_abnahme(inhalt),
                        eingabe["nachweis"].as_str().unwrap_or(""),
                    ) == Ok(PS.to_owned());
                    if gut && !nein.load(Ordering::SeqCst) {
                        json!({"ok": true, "ergebnis": "abgenommen", "inhalt": inhalt})
                    } else {
                        json!({"ok": false, "code": "stelle.nachweis_ungueltig", "grund": "Nachweis ungueltig"})
                    }
                }
                _ => continue,
            };
            let _ = leser.get_mut().write_all(format!("{antwort}\n").as_bytes());
        }
    });
}

/// A run with `lauf.stelle`, the local way and the stand-in; `pflichten` is the duty file of `lauf.pflichten`, if any. The
/// working folder `arbeit` holds `alt.md` before the start.
struct Aufbau {
    prozess: Prozess,
    probe: Probe,
    gesehen: Gesehen,
    nein: Arc<AtomicBool>,
    arbeit: PathBuf,
}

/// The duty file with the marking `an`, in its canonical form.
fn pflichten(an: bool) -> String {
    format!(
        "{{\"entwurf_sperrt\":false,\"entwurfsmarkierung\":{an},\"fassung\":1,\"ki_kennzeichnung\":{{}}}}"
    )
}

fn aufbau(w: &Wegwerf, pflichten: Option<String>) -> Aufbau {
    let ordner = w.0.join("st");
    std::fs::create_dir(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let nein = Arc::new(AtomicBool::new(false));
    let gesehen = attrappe(&ordner, &nein);
    let uid = std::fs::metadata(&ordner).expect("folder").uid();
    let schluessel = w.0.join("h1.key");
    std::fs::write(&schluessel, SCHLUESSEL).expect("key");
    std::fs::set_permissions(&schluessel, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let arbeit = std::fs::canonicalize(&w.0).expect("path").join("arbeit");
    std::fs::create_dir(&arbeit).expect("folder");
    std::fs::write(arbeit.join("alt.md"), "Alt.\n").expect("write");
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm(w),
        "env": {"KIND_PLAN": json!({"*": {"modus": "marke", "sek": 40, "text": "EINS"}}).to_string(), "LC_ALL": "C.UTF-8"},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
        "stelle": {"ordner": ordner.to_string_lossy(), "erwartet": {"uid": uid},
                   "nachweis": {"schluessel": schluessel.to_string_lossy(), "konten": {format!("uid-{uid}"): PS}}},
    });
    if let Some(text) = pflichten {
        let datei = w.0.join("pflichten.json");
        std::fs::write(&datei, text).expect("duty file");
        start["lauf"]["pflichten"] = json!(datei.to_string_lossy());
    }
    start["lokal"] = json!({"kanal": "fenster"});
    let prozess = Prozess::starten(w, &start);
    let mut p = Probe::neu(&w.socket(), false);
    let n = p.nachrichten.len();
    p.ereignis(&json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": {"fassung": 1, "harness": "claude",
        "modell": "m", "route": "cloud-beispiel", "kunde": null, "arbeitsordner": arbeit.to_string_lossy()}}));
    assert!(
        p.warte(Duration::from_secs(10), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet" && m["sitzung"] == "s-1")),
        "s-1 starts: {:?}",
        p.ablehnungen
    );
    Aufbau {
        prozess,
        probe: p,
        gesehen,
        nein,
        arbeit,
    }
}

/// Waits until the session `id` has the state `zustand` in the list (at most 15 s).
fn warte_zustand(v: &mut Probe, id: &str, zustand: &str) {
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        v.zustand();
        let liste = v
            .nachrichten
            .iter()
            .rev()
            .find(|m| m["art"] == "Sitzungsliste")
            .and_then(|m| m["sitzungen"].as_array().cloned())
            .unwrap_or_default();
        if liste
            .iter()
            .any(|s| s["id"] == id && s["zustand"] == zustand)
        {
            return;
        }
        assert!(
            Instant::now() < ende,
            "session {id} is not {zustand}: {liste:?}"
        );
        v.lesen(Duration::from_millis(50));
    }
}

/// The agent writes `neu.md` and `bild.png` and changes nothing else; then the session ends with `Beenden`.
fn arbeiten_und_beenden(a: &mut Aufbau) {
    std::fs::write(a.arbeit.join("neu.md"), "Ergebnis des Laufs.\n").expect("write");
    std::fs::write(a.arbeit.join("bild.png"), "kein Text der Art\n").expect("write");
    a.probe
        .ereignis(&json!({"art": "Beenden", "sitzung": "s-1"}));
    warte_zustand(&mut a.probe, "s-1", "beendet");
}

fn lies(p: &Path) -> String {
    std::fs::read_to_string(p).expect("read")
}

/// A client of the local way (DI-L11): the hello of `peerkanal`, then the frames of the protocol.
struct Lokal {
    strom: UnixStream,
    puffer: Vec<u8>,
}

impl Lokal {
    /// Connects to `<ordner>/fenster.sock` and waits for the first message (the list of events).
    fn verbinden(w: &Wegwerf) -> (Self, Value) {
        let mut strom = UnixStream::connect(w.ordner().join("fenster.sock")).expect("connect");
        strom
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        strom.write_all(b"pk1\n").expect("hello");
        let mut antwort = [0_u8; 4];
        strom.read_exact(&mut antwort).expect("answer to the hello");
        assert_eq!(&antwort, b"pk1\n");
        let mut l = Self {
            strom,
            puffer: Vec::new(),
        };
        let erste = l.warte(|a, _| a == 0x06).expect("first message").1;
        (l, erste)
    }

    fn ereignis(&mut self, e: &Value) {
        let nutzlast = e.to_string().into_bytes();
        let n = u32::try_from(nutzlast.len() + 1).expect("size");
        let mut r = n.to_be_bytes().to_vec();
        r.push(0x01);
        r.extend_from_slice(&nutzlast);
        self.strom.write_all(&r).expect("write");
    }

    /// Reads frames until one passes `bis` (kind and JSON payload); `None` at the end of the connection or after 10 s.
    fn warte(&mut self, bis: impl Fn(u8, &Value) -> bool) -> Option<(u8, Value)> {
        let ende = Instant::now() + Duration::from_secs(10);
        let mut p = vec![0_u8; 65536];
        while Instant::now() < ende {
            while self.puffer.len() >= 5 {
                let n = u32::from_be_bytes(self.puffer[..4].try_into().expect("4 bytes")) as usize;
                if self.puffer.len() < 4 + n {
                    break;
                }
                let a = self.puffer[4];
                let nutz = self.puffer[5..4 + n].to_vec();
                self.puffer.drain(..4 + n);
                if let Ok(wert) = serde_json::from_slice::<Value>(&nutz)
                    && bis(a, &wert)
                {
                    return Some((a, wert));
                }
            }
            // through `frist` until `ende`: `EINTR` is no end of the connection
            match frist::Strom::neu(&self.strom, ende).read(&mut p) {
                Ok(0) => return None,
                Ok(n) => self.puffer.extend_from_slice(&p[..n]),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => return None,
            }
        }
        None
    }

    /// Sends `e` and waits for the message `Abgenommen` or the refusal (`0x07`): the message, or the payload of the refusal.
    fn abnahme(&mut self, e: &Value) -> Result<Value, Value> {
        self.ereignis(e);
        let (a, wert) = self
            .warte(|a, w| a == 0x07 || a == 0x08 || (a == 0x06 && w["art"] == "Abgenommen"))
            .unwrap_or_else(|| panic!("no answer to {e}"));
        assert_ne!(a, 0x08, "no error of the connection: {wert}");
        if a == 0x06 { Ok(wert) } else { Err(wert) }
    }
}

fn abnahme(pfad: &str, inhalt: &str) -> Value {
    json!({"art": "Abnahme", "sitzung": "s-1", "pfad": pfad, "inhalt": inhalt})
}

#[test]
fn mit_der_pflicht_traegt_jedes_neue_ergebnis_die_marke() {
    let w = Wegwerf::neu("entwurf-an");
    let mut a = aufbau(&w, Some(pflichten(true)));
    arbeiten_und_beenden(&mut a);
    assert_eq!(
        lies(&a.arbeit.join("neu.md")),
        format!("{MARKE}\nErgebnis des Laufs.\n")
    );
    assert_eq!(
        lies(&a.arbeit.join("alt.md")),
        "Alt.\n",
        "unchanged since the start"
    );
    assert_eq!(lies(&a.arbeit.join("bild.png")), "kein Text der Art\n");
}

/// Fail closed: a duty file that is named but not valid switches the marking on, with the fixed line on stderr.
#[test]
fn eine_ungueltige_pflichtendatei_schaltet_die_marke_ein() {
    let w = Wegwerf::neu("entwurf-ungueltig");
    let mut a = aufbau(&w, Some("{}".to_owned()));
    arbeiten_und_beenden(&mut a);
    assert_eq!(
        lies(&a.arbeit.join("neu.md")),
        format!("{MARKE}\nErgebnis des Laufs.\n")
    );
    let zeilen = a.prozess.stderr_zeilen();
    assert!(
        zeilen
            .iter()
            .any(|z| z == "wb-dienst: entwurf pflichten ungueltig"),
        "{zeilen:?}"
    );
}

#[test]
fn ohne_pflichtendatei_und_mit_der_pflicht_aus_bleibt_alles_unmarkiert() {
    for (name, pflichten) in [
        ("entwurf-ohne", None),
        ("entwurf-aus", Some(pflichten(false))),
    ] {
        let w = Wegwerf::neu(name);
        let mut a = aufbau(&w, pflichten);
        assert!(
            !a.prozess
                .stderr_zeilen()
                .iter()
                .any(|z| z.starts_with("wb-dienst: entwurf")),
            "{name}"
        );
        arbeiten_und_beenden(&mut a);
        assert_eq!(
            lies(&a.arbeit.join("neu.md")),
            "Ergebnis des Laufs.\n",
            "{name}"
        );
        assert_eq!(lies(&a.arbeit.join("alt.md")), "Alt.\n", "{name}");
    }
}

#[test]
fn die_abnahme_des_menschen_nimmt_die_marke_mit_dem_nachweis_des_dienstes() {
    let w = Wegwerf::neu("entwurf-ab");
    let mut a = aufbau(&w, Some(pflichten(true)));
    arbeiten_und_beenden(&mut a);
    let (mut l, erste) = Lokal::verbinden(&w);
    assert!(
        erste["ereignisse"]
            .as_array()
            .expect("list")
            .contains(&json!("Abnahme")),
        "{erste}"
    );
    let markiert = format!("{MARKE}\nErgebnis des Laufs.\n");
    let inhalt = sha256_hex(markiert.as_bytes());
    let m = l.abnahme(&abnahme("neu.md", &inhalt)).expect("accepted");
    assert_eq!(
        (&m["art"], &m["sitzung"], &m["pfad"], &m["inhalt"]),
        (
            &json!("Abgenommen"),
            &json!("s-1"),
            &json!("neu.md"),
            &json!(inhalt)
        )
    );
    assert_eq!(lies(&a.arbeit.join("neu.md")), "Ergebnis des Laufs.\n");
    // the point got exactly the content and the proof of the service for the pseudonym of the own account
    let gefragt = a.gesehen.lock().expect("lock").clone();
    assert_eq!(gefragt.len(), 1);
    let felder: Vec<&String> = gefragt[0].as_object().expect("input").keys().collect();
    assert_eq!(felder, ["inhalt", "nachweis"]);
    assert_eq!(gefragt[0]["inhalt"], inhalt);
    assert_eq!(
        ::stelle::PrueferH1::neu(SCHLUESSEL).pruefe(
            &::stelle::herausforderung_abnahme(&inhalt),
            gefragt[0]["nachweis"].as_str().expect("proof")
        ),
        Ok(PS.to_owned())
    );
    // the same content again: the file no longer has it
    let nochmal = l.abnahme(&abnahme("neu.md", &inhalt)).expect_err("refused");
    assert_eq!(nochmal["grund"], "inhalt_geaendert");
    assert_eq!(a.gesehen.lock().expect("lock").len(), 1);
}

#[test]
fn eine_abnahme_ohne_passenden_inhalt_ohne_sitzung_oder_mit_ablehnung_der_stelle_bleibt_markiert() {
    let w = Wegwerf::neu("entwurf-nein");
    let mut a = aufbau(&w, Some(pflichten(true)));
    arbeiten_und_beenden(&mut a);
    let markiert = format!("{MARKE}\nErgebnis des Laufs.\n");
    let inhalt = sha256_hex(markiert.as_bytes());
    // over dienst.sock: the fixed refusal of the switch, never a question to the point
    let n = a.probe.ablehnungen.len();
    a.probe.ereignis(&abnahme("neu.md", &inhalt));
    assert!(
        a.probe
            .warte(Duration::from_secs(10), |p| p.ablehnungen.len() > n),
        "a refusal over dienst.sock"
    );
    assert_eq!(a.probe.ablehnungen[n], "freigabe_nur_lokal");
    let (mut l, _) = Lokal::verbinden(&w);
    let grund = |l: &mut Lokal, e: &Value| {
        l.abnahme(e).expect_err("refused")["grund"]
            .as_str()
            .expect("reason")
            .to_owned()
    };
    let anders = sha256_hex(b"Ergebnis des Laufs.\n");
    assert_eq!(
        grund(&mut l, &abnahme("neu.md", &anders)),
        "inhalt_geaendert"
    );
    let mut fremd = abnahme("neu.md", &inhalt);
    fremd["sitzung"] = json!("s-9");
    assert_eq!(grund(&mut l, &fremd), "sitzung_unbekannt");
    assert_eq!(
        grund(&mut l, &abnahme("bild.png", &inhalt)),
        "pfad_ungueltig"
    );
    assert_eq!(
        grund(&mut l, &abnahme("../neu.md", &inhalt)),
        "pfad_ungueltig"
    );
    assert_eq!(grund(&mut l, &abnahme("fehlt.md", &inhalt)), "nicht_lesbar");
    let mut gross = abnahme("neu.md", &inhalt);
    gross["inhalt"] = json!(inhalt.to_uppercase());
    assert_eq!(grund(&mut l, &gross), "ereignis_ungueltig");
    assert!(
        a.gesehen.lock().expect("lock").is_empty(),
        "no question to the point"
    );
    // the point refuses: the refusal with its code, the marking stays
    a.nein.store(true, Ordering::SeqCst);
    let nein = l.abnahme(&abnahme("neu.md", &inhalt)).expect_err("refused");
    assert_eq!(
        (&nein["grund"], &nein["code"]),
        (
            &json!("stelle_abgelehnt"),
            &json!("stelle.nachweis_ungueltig")
        )
    );
    assert_eq!(a.gesehen.lock().expect("lock").len(), 1);
    assert_eq!(lies(&a.arbeit.join("neu.md")), markiert);
}

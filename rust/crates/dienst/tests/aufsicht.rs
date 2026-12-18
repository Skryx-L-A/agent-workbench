//! The levels of settings, `Schutzstand` and `Fristen` in a run, as a program in both builds (contract `dienst`, "L4 und L10 im Dienst"
//! with DI-E1 and DI-E2, and the addendum "Seite Aufsicht: Schutzstand und Fristen"). The cases of the contract have no admin, because
//! a case cannot give a viewer a pseudonym; here a stand-in of the decision point (`stelle-kern`) gives the account of this test process
//! a pseudonym, the Firmenvorgabe names that account as admin (test mode: file and folder of the own user), and a stand-in of the write
//! helper answers on its socket. The viewer of the local way is then an admin; a viewer of `dienst.sock` has no pseudonym.
#![cfg(unix)] // Unix only; under Windows see `rust/spec/dienst/windows/` (contract section 21d)

mod gemeinsam;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use peerkanal::{Annahme, Erlaubnis, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};
use serde_json::{Value, json};

/// The requests the stand-in of the helper got, in order.
type Gesehen = Arc<Mutex<Vec<Value>>>;

/// The pseudonym the stand-in gives the account of this test process.
const PS: &str = "ps_0123456789abcdef0123456789abcdef";
const FREIGABE: &str = "aufsicht.freigabefrist_ms";

/// The name of the account of this test process.
fn ich() -> String {
    let aus = std::process::Command::new("id")
        .arg("-un")
        .output()
        .expect("id");
    String::from_utf8(aus.stdout)
        .expect("UTF-8")
        .trim()
        .to_owned()
}

/// A settings file of contract 2 with block `mcp`: `tickets` with own values (`frist_ms` equal to the catalogue, `einloesefrist_ms`
/// smaller), `notizen` without; one network target on the cloud route.
const EINST: &str = r#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern",
             "netzziele": [{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"}]},
            {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11434/v1",
             "modell": "qwen3:8b", "netzziele": []}],
 "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
 "mcp": {"tickets": {"lesen": ["get"], "schreiben": ["update"], "frist_ms": 60000, "einloesefrist_ms": 30000},
         "notizen": {"lesen": [], "schreiben": ["anlegen"], "freigabe": false}}}"#;

/// The play of `lauf` for `letzter_start`: `zeile` connects to the report socket and sends `hex`, `halten` does the same, says
/// `verbunden` and waits for `weiter`, `nie` sends nothing; the exit code is in `exit`.
const LAUF: &str = r#"#!/usr/bin/python3 -I
import os, socket, sys, time
d = os.environ["M_ORDNER"]
def datei(n):
    return open(d + "/" + n).read().strip()
modus = datei("modus")
code = int(datei("exit"))
if modus != "nie":
    strom = socket.socket(socket.AF_UNIX)
    strom.connect(sys.argv[2])
    strom.sendall(bytes.fromhex(datei("hex")))
    if modus == "halten":
        open(d + "/verbunden", "w").close()
        ende = time.time() + 30
        while not os.path.exists(d + "/weiter") and time.time() < ende:
            time.sleep(0.01)
sys.exit(code)
"#;

/// The stand-in of the decision point on `stelle-kern`: `person.pseudonym` for the identifier `uid-<own uid>` gives [`PS`] the first
/// `n` times and then an error; every such question is counted. `sitzung.starten` gets `gestartet`.
fn stelle(ordner: &Path, n: usize) -> Arc<AtomicUsize> {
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
    let g = Arc::clone(&gefragt);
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
                // every start with `lauf.stelle` waits for this answer (stage 2); it is not counted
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
            let k = g.fetch_add(1, Ordering::SeqCst);
            let antwort = if k < n && rahmen["eingabe"]["kennung"] == format!("uid-{uid}") {
                json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": PS})
            } else {
                json!({"ok": false, "fehler": "unbekannt"})
            };
            let _ = leser.get_mut().write_all(format!("{antwort}\n").as_bytes());
        }
    });
    gefragt
}

/// One answer of the stand-in of the write helper.
enum Antwort {
    /// Writes `inhalt` of the request into the Firmenvorgabe of the test as the helper writes it (sorted keys, indent 1, one line
    /// end; contract `regelebenen` 15.12.2) and answers without a code with the sha256 of the written bytes. It checks nothing.
    Ersetzt,
    /// Answers with these bytes and writes nothing.
    Roh(Vec<u8>),
}

/// The bytes the helper writes for `inhalt`: sorted keys, indent 1, one line end (contract `regelebenen` 15.12.2).
fn bytes_der(inhalt: &Value) -> Vec<u8> {
    fn schreiben(v: &Value, tiefe: usize, aus: &mut String) {
        let einzug = |t: usize| format!("\n{}", " ".repeat(t));
        match v {
            Value::Array(a) if !a.is_empty() => {
                aus.push('[');
                for (i, x) in a.iter().enumerate() {
                    aus.push_str(if i == 0 { "" } else { "," });
                    aus.push_str(&einzug(tiefe + 1));
                    schreiben(x, tiefe + 1, aus);
                }
                aus.push_str(&einzug(tiefe));
                aus.push(']');
            }
            Value::Object(o) if !o.is_empty() => {
                aus.push('{');
                let mut k: Vec<&String> = o.keys().collect();
                k.sort();
                for (i, name) in k.into_iter().enumerate() {
                    aus.push_str(if i == 0 { "" } else { "," });
                    aus.push_str(&einzug(tiefe + 1));
                    aus.push_str(&Value::String(name.clone()).to_string());
                    aus.push_str(": ");
                    schreiben(&o[name], tiefe + 1, aus);
                }
                aus.push_str(&einzug(tiefe));
                aus.push('}');
            }
            x => aus.push_str(&x.to_string()),
        }
    }
    let mut aus = String::new();
    schreiben(inhalt, 0, &mut aus);
    aus.push('\n');
    aus.into_bytes()
}

/// The stand-in of the write helper: each connection reads the whole request and gets the next answer of `antworten`; an answer
/// [`Antwort::Ersetzt`] writes the file `datei` first.
fn helfer(pfad: &Path, datei: std::path::PathBuf, antworten: Vec<Antwort>) -> Gesehen {
    let l = UnixListener::bind(pfad).expect("bind");
    let gesehen = Arc::new(Mutex::new(Vec::new()));
    let g = Arc::clone(&gesehen);
    std::thread::spawn(move || {
        for antwort in antworten {
            let Ok((mut s, _)) = l.accept() else { return };
            let mut roh = Vec::new();
            let _ = s.read_to_end(&mut roh);
            let anfrage: Value = serde_json::from_slice(&roh).unwrap_or(Value::Null);
            let zurueck = match antwort {
                Antwort::Ersetzt => {
                    let bytes = bytes_der(&anfrage["inhalt"]);
                    std::fs::write(&datei, &bytes).expect("the file of the stand-in");
                    format!(
                        "{{\"code\": null, \"sha256\": \"{}\"}}\n",
                        formate::kette::sha256_hex(&bytes)
                    )
                    .into_bytes()
                }
                Antwort::Roh(b) => b,
            };
            g.lock().expect("lock").push(anfrage);
            let _ = s.write_all(&zurueck);
        }
    });
    gesehen
}

/// The sha256 of the bytes of the Firmenvorgabe of the test as they are now.
fn sha_der_datei(datei: &Path) -> String {
    formate::kette::sha256_hex(&std::fs::read(datei).expect("the file"))
}

/// A viewer of the local way: the hello of `peerkanal`, then the frames of the protocol.
struct Lokal {
    strom: UnixStream,
    puffer: Vec<u8>,
    nachrichten: Vec<Value>,
    ablehnungen: Vec<String>,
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
            ablehnungen: Vec::new(),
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
                0x07 => self
                    .ablehnungen
                    .push(v["grund"].as_str().unwrap_or_default().to_owned()),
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

    fn ereignis(&mut self, e: &Value) {
        self.rahmen(0x01, e.to_string().as_bytes());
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

    /// Asks for `Zustand` and waits for the answer: every frame sent before it has been read.
    fn zustand(&mut self) -> Value {
        let n = self.zustaende.len();
        self.rahmen(0x12, b"");
        assert!(
            self.warte(Duration::from_secs(10), |l| l.zustaende.len() > n),
            "no Zustand"
        );
        self.zustaende[n].clone()
    }
}

fn arten(n: &[Value], art: &str) -> Vec<Value> {
    n.iter().filter(|m| m["art"] == art).cloned().collect()
}

/// The entries of the last `Fristen` in `n` as `(schluessel, server, wert, herkunft)`.
fn fristen(n: &[Value]) -> Vec<(String, String, i64, String)> {
    let f = arten(n, "Fristen");
    let letzte = f.last().expect("a message Fristen");
    letzte["fristen"]
        .as_array()
        .expect("list")
        .iter()
        .map(|x| {
            (
                x["schluessel"].as_str().expect("key").to_owned(),
                x["server"].as_str().expect("server").to_owned(),
                x["wert"].as_i64().expect("value"),
                x["herkunft"].as_str().expect("origin").to_owned(),
            )
        })
        .collect()
}

fn f(s: &str, server: &str, wert: i64, herkunft: &str) -> (String, String, i64, String) {
    (s.to_owned(), server.to_owned(), wert, herkunft.to_owned())
}

/// The start file of a run: `lauf.programm` plays `lauf`, the settings file [`EINST`] is also the company file (when `firma`), the
/// Firmenvorgabe names the own account as admin, the decision point and the helper are the stand-ins.
fn start(w: &Wegwerf, firma: bool) -> Value {
    let programm = w.0.join("lauf.py");
    std::fs::write(&programm, LAUF).expect("script");
    std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let einst = w.0.join("einst.json");
    std::fs::write(&einst, EINST).expect("settings");
    // Nachtrag "Arbeitskopie nach E4" point 4: the service writes the settings file only with the mode 0600
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let fv = w.0.join("fv");
    std::fs::create_dir(&fv).expect("folder");
    std::fs::set_permissions(&fv, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let datei = fv.join("firmenvorgabe.json");
    std::fs::write(
        &datei,
        json!({"admins": [ich()], "leseklassen": []}).to_string(),
    )
    .expect("file");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o644)).expect("mode");
    let st = w.0.join("st");
    std::fs::create_dir(&st).expect("folder");
    std::fs::set_permissions(&st, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let uid = std::fs::metadata(&st).expect("folder").uid();
    let mut s = startdatei(w, &[DIENST], &json!({}));
    let o = s.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    s["anfang"]["sitzungen"] = json!([]);
    s["pruefmodus"] = json!(true);
    s["lokal"] = json!({"kanal": "fenster"});
    s["lauf"] = json!({
        "programm": programm.to_string_lossy(),
        "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8", "M_ORDNER": w.0.to_string_lossy()},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
        "stelle": {"ordner": st.to_string_lossy(), "erwartet": {"uid": uid}},
        "firmenvorgabe": datei.to_string_lossy(),
        "vorgabe_helfer": w.0.join("helfer.sock").to_string_lossy(),
        "protokoll": protokoll(w),
        "einschluss_probelauf": "2026-11-27",
    });
    if firma {
        s["lauf"]["firmendatei"] = json!(einst.to_string_lossy());
    } else {
        s["lauf"]["firmendatei"] = json!(w.0.join("keine.json").to_string_lossy());
    }
    s
}

fn setzen(schluessel: &str, wert: &Value) -> Value {
    json!({"art": "EinstellungSetzen", "bereich": "admin", "ebene": "firma", "schluessel": schluessel, "wert": wert})
}

/// The value of `schluessel` in the last `Einstellungen` of `n`.
fn wert(n: &[Value], schluessel: &str) -> Value {
    let e = arten(n, "Einstellungen");
    e.last().expect("Einstellungen")["werte"][schluessel]["wert"].clone()
}

fn beenden(mut p: Prozess) {
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// The viewer of dienst.sock: no pseudonym, no admin; the connect set carries Schutzstand and Fristen before Startwahl, and only the
/// settings of the levels (version 2), never those of the room core.
fn verbindungssatz(c2: &mut Probe) {
    assert!(
        c2.warte(Duration::from_secs(10), |p| p
            .nachrichten
            .iter()
            .any(|m| m["art"] == "Startwahl")),
        "connect set: {:?}",
        c2.arten()
    );
    let arten_c2 = c2.arten();
    let pos = |a: &str| arten_c2.iter().position(|x| x == a).expect(a);
    assert!(pos("Schutzstand") < pos("Fristen") && pos("Fristen") < pos("Startwahl"));
    let einst = arten(&c2.nachrichten, "Einstellungen");
    assert_ne!(einst, Vec::<Value>::new());
    assert!(
        einst
            .iter()
            .all(|m| m["fassung"] == 2 && m["admin"] == false),
        "{einst:?}"
    );
    let schutz = arten(&c2.nachrichten, "Schutzstand");
    assert_eq!(schutz[0]["einschluss"], json!({"probelauf": "2026-11-27"}));
    assert_eq!(schutz[0]["halter"], json!({"eingerichtet": null}));
    assert_eq!(schutz[0]["letzter_start"], Value::Null);
    assert_eq!(
        schutz[0]["netzziele"],
        json!([{"herkunft": "firma", "anzahl": 1}, {"herkunft": "nutzer", "anzahl": 1}])
    );
    assert_eq!(
        fristen(&c2.nachrichten),
        vec![
            f("aufsicht.einloesefrist_ms", "notizen", 300_000, "katalog"),
            f("aufsicht.einloesefrist_ms", "tickets", 30000, "firmendatei"),
            f(FREIGABE, "notizen", 60000, "katalog"),
            f(FREIGABE, "tickets", 60000, "firmendatei"),
        ]
    );
}

/// A change of a viewer without a pseudonym and one of the wrong form change nothing; the admin shortens the deadline of a release,
/// the helper writes it into the file, and the service shows what it read again from the file (DI-E1, DI-E2 point 3).
fn frist_kuerzen(c1: &mut Lokal, c2: &mut Probe, gesehen: &Gesehen, datei: &Path) {
    // a well-formed change of a viewer without a pseudonym changes nothing
    let zahl = c2.ablehnungen.len();
    c2.ereignis(&setzen(FREIGABE, &json!(30000)));
    assert!(c2.warte(Duration::from_secs(10), |p| p.ablehnungen.len() > zahl));
    assert_eq!(c2.ablehnungen[zahl], "ebenen.nicht_befugt");
    // a field more is the wrong form
    let mut falsch = setzen(FREIGABE, &json!(30000));
    falsch["x"] = json!(1);
    c1.ereignis(&falsch);
    assert!(c1.warte(Duration::from_secs(10), |l| !l.ablehnungen.is_empty()));
    assert_eq!(c1.ablehnungen, vec!["ereignis_ungueltig".to_owned()]);

    // the admin shortens the deadline of a release: one request to the helper, then a new Einstellungen and a new Fristen to every
    // viewer (alt: "no question to the helper"; the value lived in the service only)
    let (e1, e2) = (c1.nachrichten.len(), c2.nachrichten.len());
    c1.ereignis(&setzen(FREIGABE, &json!(30000)));
    assert!(
        c1.warte(Duration::from_secs(10), |l| arten(
            &l.nachrichten[e1..],
            "Fristen"
        )
        .len()
            == 1),
        "Fristen to the admin: {:?}",
        &c1.nachrichten[e1..]
    );
    assert!(
        c2.warte(Duration::from_secs(10), |p| arten(
            &p.nachrichten[e2..],
            "Fristen"
        )
        .len()
            == 1),
        "Fristen to the other viewer: {:?}",
        c2.arten()
    );
    for n in [&c1.nachrichten[e1..], &c2.nachrichten[e2..]] {
        assert_eq!(wert(n, FREIGABE), json!(30000));
        assert_eq!(
            fristen(n),
            vec![
                f("aufsicht.einloesefrist_ms", "notizen", 300_000, "katalog"),
                f("aufsicht.einloesefrist_ms", "tickets", 30000, "firmendatei"),
                f(FREIGABE, "notizen", 30000, "katalog"),
                f(FREIGABE, "tickets", 30000, "katalog"),
            ]
        );
    }
    {
        let g = gesehen.lock().expect("lock");
        assert_eq!(g.len(), 1, "a value of werte goes to the helper");
        assert_eq!(g[0]["art"], "Ersetzen");
        assert_eq!(
            g[0]["inhalt"]["werte"],
            json!({"aufsicht.freigabefrist_ms": 30000})
        );
        assert_eq!(g[0]["inhalt"]["admins"], json!([ich()]), "admins stay");
        assert_eq!(g[0]["inhalt"]["leseklassen"], eigene_leseklasse());
    }
    // the value comes from the file: the file carries it, and the basis of the service is the sha256 of the file read again
    let gelesen: Value =
        serde_json::from_slice(&std::fs::read(datei).expect("file")).expect("json");
    assert_eq!(gelesen["werte"][FREIGABE], json!(30000));
    let z = c1.zustand();
    assert_eq!(
        z["dienst"]["firmenvorgabe"]["sha256"],
        json!(sha_der_datei(datei))
    );
    assert_eq!(z["dienst"]["firmenvorgabe"]["gesperrt"], json!(false));

    // a value of the admin's own user level changes only its view: the other viewer gets neither Einstellungen nor Fristen
    let (e1, e2) = (c1.nachrichten.len(), c2.nachrichten.len());
    c1.ereignis(
        &json!({"art": "EinstellungSetzen", "bereich": "nutzer", "ebene": "nutzer",
        "schluessel": "terminal.schriftgroesse", "wert": 20}),
    );
    assert!(
        c1.warte(Duration::from_secs(10), |l| !arten(
            &l.nachrichten[e1..],
            "Einstellungen"
        )
        .is_empty()),
        "a new view of the admin: {:?}",
        c1.ablehnungen
    );
    assert_eq!(
        wert(&c1.nachrichten[e1..], "terminal.schriftgroesse"),
        json!(20)
    );
    let _ = c1.zustand();
    let _ = c2.zustand();
    let neu = &c2.nachrichten[e2..];
    assert!(
        arten(neu, "Einstellungen").is_empty() && arten(neu, "Fristen").is_empty(),
        "{neu:?}"
    );
    assert!(
        arten(&c1.nachrichten[e1..], "Fristen").is_empty(),
        "the list of Fristen did not change"
    );
}

/// The entry of the own account in `leseklassen` that the file of the test of the admin carries from the start.
fn eigene_leseklasse() -> Value {
    json!([{"ebene": "nutzer", "wer": ich(), "klasse": "intern"}])
}

/// `leseklassen` goes to the helper with the account; an answer of another form locks the writing way. Since stage 2a holds for
/// `leseklassen` (Nachtrag 16.12.2026) a new reader is a loosening; so the file carries the entry from the start, the first change
/// writes the same list (no loosening, the account still goes through stage 0) and the second the empty list (a narrowing). The first
/// change goes to the helper and the file is read again, but no view changes, so nobody gets a new `Einstellungen` (DI-E1 point 5:
/// only a viewer whose `sicht` changes gets one). alt: the file started with `[]`, the first change added the entry, and the test
/// waited for a new `Einstellungen` of the admin.
fn leseklassen_und_sperre(c1: &mut Lokal, gesehen: &Gesehen, datei: &Path, gefragt: &AtomicUsize) {
    // leseklassen goes to the helper with the account; its answer makes it the new state
    let e1 = c1.nachrichten.len();
    let le = eigene_leseklasse();
    c1.ereignis(&setzen("leseklassen", &le));
    // the state follows the file: once the service reports the sha256 of the file as it is now, it has handled the answer and every
    // message it owed has been sent before that report
    let ende = Instant::now() + Duration::from_secs(10);
    let z = loop {
        let z = c1.zustand();
        if z["dienst"]["firmenvorgabe"]["sha256"] == json!(sha_der_datei(datei))
            && gesehen.lock().expect("lock").len() == 2
        {
            break z;
        }
        assert!(Instant::now() < ende, "the helper's answer: {z}");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        arten(&c1.nachrichten[e1..], "Einstellungen").is_empty(),
        "the list is the same, so the view of the admin is the same: {:?}",
        &c1.nachrichten[e1..]
    );
    assert_eq!(c1.ablehnungen.len(), 1, "{:?}", c1.ablehnungen);
    {
        let g = gesehen.lock().expect("lock");
        assert_eq!(g.len(), 2);
        assert_eq!(g[1]["art"], "Ersetzen");
        assert_eq!(g[1]["inhalt"]["leseklassen"], le);
        assert_eq!(g[1]["inhalt"]["admins"], json!([ich()]));
        assert_eq!(
            g[1]["inhalt"]["werte"],
            json!({"aufsicht.freigabefrist_ms": 30000}),
            "the value of before stays in the file"
        );
    }
    assert_eq!(z["dienst"]["firmenvorgabe"]["gesperrt"], json!(false));

    // an answer of another form locks the writing way; the next change does not reach the helper
    c1.ereignis(&setzen("leseklassen", &json!([])));
    assert!(c1.warte(Duration::from_secs(15), |l| l.ablehnungen.len() > 1));
    assert_eq!(c1.ablehnungen[1], "firmenvorgabe.zustand_unklar");
    // after the lock no account of the value is mapped: no question to the decision point
    let vorher = gefragt.load(Ordering::SeqCst);
    c1.ereignis(&setzen("leseklassen", &le));
    assert!(c1.warte(Duration::from_secs(10), |l| l.ablehnungen.len() > 2));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        gefragt.load(Ordering::SeqCst),
        vorher,
        "no mapping after the lock"
    );
    assert_eq!(c1.ablehnungen[2], "firmenvorgabe.zustand_unklar");
    assert_eq!(gesehen.lock().expect("lock").len(), 3);
    assert_eq!(
        c1.zustand()["dienst"]["firmenvorgabe"]["gesperrt"],
        json!(true)
    );
}

#[test]
fn ein_admin_aendert_eine_frist_und_leseklassen_jeder_betrachter_sieht_es() {
    let ort = Wegwerf::neu("aufsicht-admin");
    let start_wert = start(&ort, true);
    let gefragt = stelle(&ort.0.join("st"), 3);
    let datei = ort.0.join("fv").join("firmenvorgabe.json");
    // the own account reads from the start (see `leseklassen_und_sperre`); one account in the file, so still one question at the start
    std::fs::write(
        &datei,
        json!({"admins": [ich()], "leseklassen": eigene_leseklasse()}).to_string(),
    )
    .expect("file");
    let gesehen = helfer(
        &ort.0.join("helfer.sock"),
        datei.clone(),
        vec![
            Antwort::Ersetzt,
            Antwort::Ersetzt,
            Antwort::Roh(b"kein json\n".to_vec()),
        ],
    );
    let dienst = Prozess::starten(&ort, &start_wert);
    let mut c2 = Probe::neu(&ort.socket(), false);
    verbindungssatz(&mut c2);

    // the viewer of the local way gets the pseudonym of the stand-in and a new Einstellungen: it is admin
    let mut c1 = Lokal::neu(&ort.ordner().join("fenster.sock"));
    assert!(
        c1.warte(Duration::from_secs(10), |l| arten(
            &l.nachrichten,
            "Einstellungen"
        )
        .iter()
        .any(|m| m["admin"] == true)),
        "the admin gets its view: {:?}",
        c1.nachrichten
    );
    assert_eq!(
        gefragt.load(Ordering::SeqCst),
        2,
        "the admin at the start and the viewer"
    );

    frist_kuerzen(&mut c1, &mut c2, &gesehen, &datei);
    leseklassen_und_sperre(&mut c1, &gesehen, &datei, &gefragt);
    assert!(
        dienst
            .stderr_zeilen()
            .iter()
            .any(|z| z.starts_with("wb-dienst: regel ")),
        "{:?}",
        dienst.stderr_zeilen()
    );

    // a second viewer of the local way gets no pseudonym (the stand-in refuses every question after the third: the admin at the start,
    // the viewer, stage 0 of leseklassen): its view does not change, so no Einstellungen beyond the connect set
    let vorher = gefragt.load(Ordering::SeqCst);
    assert!(vorher >= 3, "{vorher}");
    let mut c3 = Lokal::neu(&ort.ordner().join("fenster.sock"));
    let ende = Instant::now() + Duration::from_secs(10);
    while gefragt.load(Ordering::SeqCst) <= vorher {
        assert!(Instant::now() < ende, "the third question");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
    let _ = c3.zustand();
    assert_eq!(
        arten(&c3.nachrichten, "Einstellungen").len(),
        1,
        "{:?}",
        c3.nachrichten
    );
    beenden(dienst);
}

/// What the next session of `Starten` plays.
fn spielen(w: &Wegwerf, modus: &str, zeile: &[u8], code: i32) {
    for n in ["verbunden", "weiter"] {
        let _ = std::fs::remove_file(w.0.join(n));
    }
    let hex = zeile.iter().fold(String::new(), |mut t, b| {
        use std::fmt::Write as _;
        let _ = write!(t, "{b:02x}");
        t
    });
    std::fs::write(w.0.join("modus"), modus).expect("modus");
    std::fs::write(w.0.join("hex"), hex).expect("hex");
    std::fs::write(w.0.join("exit"), code.to_string()).expect("exit");
}

fn starten(c: &mut Probe) -> String {
    let n = c.nachrichten.len();
    c.ereignis(
        &json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": {"fassung": 1, "harness": "claude", "modell": "m",
        "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "/tmp"}}),
    );
    assert!(
        c.warte(Duration::from_secs(10), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "no Gestartet: {:?}",
        c.ablehnungen
    );
    c.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("id")
        .to_owned()
}

fn warte_beendet(c: &mut Probe, id: &str) {
    assert!(
        c.warte(Duration::from_secs(20), |p| p
            .nachrichten
            .iter()
            .rev()
            .find(|m| m["art"] == "Sitzungsliste")
            .and_then(|m| m["sitzungen"].as_array())
            .is_some_and(|l| l
                .iter()
                .any(|s| s["id"] == id && s["zustand"] == "beendet"))),
        "{id} ends"
    );
}

fn warte_datei(w: &Wegwerf, name: &str) {
    let ende = Instant::now() + Duration::from_secs(20);
    while !w.0.join(name).exists() {
        assert!(Instant::now() < ende, "{name}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn der_letzte_start_und_eine_unlesbare_firmendatei() {
    let w = Wegwerf::neu("aufsicht-start");
    let s = start(&w, false);
    let _gefragt = stelle(&w.0.join("st"), 0);
    let p = Prozess::starten(&w, &s);
    let mut c = Probe::neu(&w.socket(), false);
    assert!(c.warte(Duration::from_secs(10), |p| {
        p.nachrichten.iter().any(|m| m["art"] == "Startwahl")
    }));
    // an unreadable company file: no Fristen at all, and no count of the origin firma
    assert!(
        arten(&c.nachrichten, "Fristen").is_empty(),
        "{:?}",
        c.arten()
    );
    let schutz = arten(&c.nachrichten, "Schutzstand");
    assert_eq!(schutz.len(), 1);
    assert_eq!(
        schutz[0]["netzziele"],
        json!([{"herkunft": "nutzer", "anzahl": 1}])
    );

    // s-1 sends its line and waits; s-2 is started later and ends with its line: that is the last start
    spielen(&w, "halten", b"65 lauf.fortsetzung_kaputt\n", 65);
    let s1 = starten(&mut c);
    warte_datei(&w, "verbunden");
    spielen(&w, "zeile", b"66 lauf.fortsetzung_fehlt\n", 66);
    let s2 = starten(&mut c);
    warte_beendet(&mut c, &s2);
    assert!(c.warte(
        Duration::from_secs(10),
        |p| arten(&p.nachrichten, "Schutzstand").len() == 2
    ));
    let letzter = |c: &Probe| {
        arten(&c.nachrichten, "Schutzstand")
            .last()
            .expect("Schutzstand")["letzter_start"]
            .clone()
    };
    assert_eq!(letzter(&c)["ergebnis"], json!("lauf.fortsetzung_fehlt"));
    assert!(letzter(&c)["zeit"].is_i64());
    // the end of s-1 (started before) and an end without a line change nothing
    std::fs::write(w.0.join("weiter"), "").expect("file");
    warte_beendet(&mut c, &s1);
    spielen(&w, "nie", b"", 0);
    let s3 = starten(&mut c);
    warte_beendet(&mut c, &s3);
    let _ = c.zustand();
    assert_eq!(
        arten(&c.nachrichten, "Schutzstand").len(),
        2,
        "{:?}",
        c.arten()
    );
    assert_eq!(letzter(&c)["ergebnis"], json!("lauf.fortsetzung_fehlt"));
    beenden(p);
}

/// `letzter_start` is `gestartet` once `lauf` has sent the line `laeuft`, not at `Gestartet` of the view, and the end of that
/// session (no code line after `laeuft`) does not change it. A viewer that connects later gets the same value.
#[test]
fn der_letzte_start_ist_gestartet_sobald_lauf_laeuft_schickt() {
    let w = Wegwerf::neu("aufsicht-gestartet");
    let s = start(&w, false);
    let _gefragt = stelle(&w.0.join("st"), 0);
    let p = Prozess::starten(&w, &s);
    let mut c = Probe::neu(&w.socket(), false);
    assert!(c.warte(Duration::from_secs(10), |p| {
        p.nachrichten.iter().any(|m| m["art"] == "Startwahl")
    }));
    let letzter = |c: &Probe| {
        arten(&c.nachrichten, "Schutzstand")
            .last()
            .expect("Schutzstand")["letzter_start"]
            .clone()
    };
    assert_eq!(letzter(&c), Value::Null);

    // a session that has been started and has not sent `laeuft` is no start yet: `Gestartet` of the view changes nothing
    spielen(&w, "halten", b"65 lauf.fortsetzung_kaputt\n", 65);
    let s1 = starten(&mut c);
    warte_datei(&w, "verbunden");
    let _ = c.zustand();
    assert_eq!(
        arten(&c.nachrichten, "Schutzstand").len(),
        1,
        "{:?}",
        c.arten()
    );
    assert_eq!(letzter(&c), Value::Null);
    std::fs::write(w.0.join("weiter"), "").expect("file");
    warte_beendet(&mut c, &s1);
    assert!(c.warte(
        Duration::from_secs(10),
        |p| arten(&p.nachrichten, "Schutzstand").len() == 2
    ));
    assert_eq!(letzter(&c)["ergebnis"], json!("lauf.fortsetzung_kaputt"));

    // `laeuft` and a held connection: the session is started, while it still runs
    spielen(&w, "halten", b"laeuft\n", 0);
    let s2 = starten(&mut c);
    warte_datei(&w, "verbunden");
    assert!(
        c.warte(Duration::from_secs(10), |p| arten(
            &p.nachrichten,
            "Schutzstand"
        )
        .len()
            == 3),
        "{:?}",
        c.arten()
    );
    assert_eq!(letzter(&c)["ergebnis"], json!("gestartet"));
    let zeit = letzter(&c)["zeit"].clone();
    assert!(zeit.is_i64(), "{zeit}");
    // a viewer that connects later gets the same value
    let mut c2 = Probe::neu(&w.socket(), false);
    assert!(c2.warte(Duration::from_secs(10), |p| {
        p.nachrichten.iter().any(|m| m["art"] == "Startwahl")
    }));
    assert_eq!(letzter(&c2), json!({"zeit": zeit, "ergebnis": "gestartet"}));

    // the end of that session brings no code line: nothing changes
    std::fs::write(w.0.join("weiter"), "").expect("file");
    warte_beendet(&mut c, &s2);
    let _ = c.zustand();
    assert_eq!(
        arten(&c.nachrichten, "Schutzstand").len(),
        3,
        "{:?}",
        c.arten()
    );
    assert_eq!(letzter(&c), json!({"zeit": zeit, "ergebnis": "gestartet"}));

    // `laeuft` and an exit at once: the start counts whether the service saw the line while the child ran or at its end
    spielen(&w, "zeile", b"laeuft\n", 0);
    let s3 = starten(&mut c);
    warte_beendet(&mut c, &s3);
    assert!(
        c.warte(Duration::from_secs(10), |p| arten(
            &p.nachrichten,
            "Schutzstand"
        )
        .len()
            == 4),
        "{:?}",
        c.arten()
    );
    assert_eq!(letzter(&c)["ergebnis"], json!("gestartet"));
    beenden(p);
}

/// The folder of the chain `<w>/protokoll` with the mode 0700, for `lauf.protokoll` next to every `lauf.firmenvorgabe` (contract, Nachtrag
/// 04.12.2026, DI-P3: without it the Firmenvorgabe does not count).
fn protokoll(w: &Wegwerf) -> String {
    let ordner = w.0.join("protokoll");
    std::fs::create_dir_all(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    ordner.to_string_lossy().into_owned()
}

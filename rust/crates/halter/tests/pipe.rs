//! The server over the pipe of Windows (section 2.2, plan "Halter unter Windows", step H-W4) on every Unix system, through its
//! seams: the connections come from a channel of sockets that wait like a pipe ([`Takt`]), the measurement of the peer is given
//! as the SIDs Windows would give, the disk is a stand-in in memory with one folder per account. What only Windows shows (the
//! pipe itself, the SIDs from the token, the lists of the files) runs in the Windows VM.
//!
//! Covered here: the role from the SID and the deputy of the role `bruecke` (W1), the limit of 16 connections per person with two
//! persons (W12 in the build), `anmeldung.uebergeben` with its chain line, a model call and an open stream over the way of the
//! pipe, and the stop through the signal.
#![cfg(unix)]
#![allow(
    clippy::many_single_char_names,
    reason = "a, c, d, z: stand-in, client, server, lines in every test"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halter::b64;
use halter::dienst::Dienst;
use halter::geheim::Geheim;
use halter::konfig::{self, Plattform};
use halter::pipe::{self, Angenommen, Annehmer, Gemessen, Haltesignal, SidRollen, Wartefehler};
use halter::pruefung::Rolle;
use halter::speicher::{Abgelehnt, Gehalten, Speicher};
use halter::strom::Takt;
use serde_json::{Value, json};

const SID_A: &str = "S-1-5-21-1000-1000-1000-1001";
const SID_B: &str = "S-1-5-21-1000-1000-1000-1002";
const HUB: &str = "S-1-5-80-1000-1000-1000-1000-1001";
const BRUECKE: &str = "S-1-5-80-1000-1000-1000-1000-1002";
const JETZT: i64 = 1_795_000_000_000;
const START: i64 = 1_794_996_400_000;
/// The longest wait of a test for one line.
const WARTE: Duration = Duration::from_secs(20);

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

fn uhr() -> i64 {
    JETZT
}

/// A throw-away folder of this test process.
fn ordner() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "halter-pipe-{}-{}",
        std::process::id(),
        ZAEHLER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    p
}

/// One secret of the stand-in: name, account, value.
type Eintrag = (String, Option<String>, Vec<u8>);

/// The disk in memory: the secrets per account, the files of the model list per account.
#[derive(Default)]
struct Gedaechtnis {
    geheim: Mutex<Vec<Eintrag>>,
    listen: Mutex<BTreeMap<(String, String), Vec<u8>>>,
    vorbereitet: AtomicUsize,
}

impl Speicher for Gedaechtnis {
    fn alle(&self) -> Vec<Gehalten> {
        self.geheim
            .lock()
            .expect("lock")
            .iter()
            .map(|(n, k, w)| Gehalten {
                name: n.clone(),
                konto: k.clone(),
                wert: Geheim::neu(w.clone()),
            })
            .collect()
    }
    fn je_konto(&self) -> bool {
        true
    }
    fn nimmt_uebergabe(&self) -> bool {
        true
    }
    fn uebergeben(&self, konto: &str, name: &str, wert: &[u8]) -> Result<(), Abgelehnt> {
        let mut g = self.geheim.lock().expect("lock");
        g.retain(|(n, k, _)| !(n == name && k.as_deref() == Some(konto)));
        g.push((name.to_owned(), Some(konto.to_owned()), wert.to_vec()));
        Ok(())
    }
    fn kette_vorbereiten(&self, _ordner: &Path, _zeit_ms: i64) {
        self.vorbereitet.fetch_add(1, Ordering::SeqCst);
    }
    fn liste_ordner(&self) -> Option<PathBuf> {
        None
    }
    fn liste_schreiben(
        &self,
        konto: Option<&str>,
        name: &str,
        inhalt: &[u8],
    ) -> Result<(), &'static str> {
        let konto = konto.ok_or("ordner")?;
        self.listen
            .lock()
            .expect("lock")
            .insert((konto.to_owned(), name.to_owned()), inhalt.to_vec());
        Ok(())
    }
    fn liste_lesen(&self, konto: Option<&str>, name: &str) -> Option<Vec<u8>> {
        self.listen
            .lock()
            .expect("lock")
            .get(&(konto?.to_owned(), name.to_owned()))
            .cloned()
    }
    fn liste_entfernen(&self, konto: Option<&str>, name: &str) -> bool {
        if let Some(k) = konto {
            self.listen
                .lock()
                .expect("lock")
                .remove(&(k.to_owned(), name.to_owned()));
        }
        true
    }
}

/// The connections of the pipe from a channel.
struct Kanal(Mutex<Receiver<Angenommen<Takt<UnixStream>>>>);

impl Annehmer for Kanal {
    type Strom = Takt<UnixStream>;

    fn annehmen(&self) -> Result<Option<Angenommen<Takt<UnixStream>>>, Wartefehler> {
        let r = self.0.lock().map_err(|_| Wartefehler)?;
        match r.recv_timeout(Duration::from_millis(200)) {
            Ok(a) => Ok(Some(a)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(Wartefehler),
        }
    }
}

/// A server over the seams with the stand-in `speicher`, the target at `port` and the chain in `kette`.
struct Server {
    tx: Sender<Angenommen<Takt<UnixStream>>>,
    halt: Arc<AtomicBool>,
    ende: std::thread::JoinHandle<()>,
    dienst: Arc<Dienst>,
}

fn server(port: u16, speicher: Arc<Gedaechtnis>, kette: &Path) -> Server {
    let k = json!({
        "fassung": 1,
        "konten": {SID_A: {"person": null}, SID_B: {"person": null}},
        "rollen": {"hub": "NT SERVICE\\wb-hub", "bruecke": "NT SERVICE\\wb-modellweg"},
        "ziele": {"copilot": {"host": "127.0.0.1", "port": port, "tls": false, "praefix": "", "kopf": "authorization",
            "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot",
            "pfade": ["GET /models", "GET /responses", "POST /chat/completions"]}},
        "server": {},
        "kids": {},
    });
    let konfig = konfig::lesen_als(k.to_string().as_bytes(), Plattform::Windows).expect("konfig");
    let konten: BTreeSet<String> = konfig.konten.keys().cloned().collect();
    let d = Arc::new(Dienst::mit_speicher(
        konfig,
        Box::new(Teilen(speicher)),
        START,
        kette.to_path_buf(),
        uhr,
    ));
    let rollen = Arc::new(SidRollen::neu(
        konten,
        BTreeMap::from([
            (HUB.to_owned(), Rolle::Hub),
            (BRUECKE.to_owned(), Rolle::Bruecke),
        ]),
    ));
    let (tx, rx) = channel();
    let kanal = Arc::new(Kanal(Mutex::new(rx)));
    let halt = Arc::new(AtomicBool::new(false));
    let signal: Arc<dyn Haltesignal> = halt.clone();
    let d2 = Arc::clone(&d);
    let ende = std::thread::spawn(move || {
        pipe::annehmen_pipe(&d2, &kanal, &rollen, &signal, 64);
    });
    Server {
        tx,
        halt,
        ende,
        dienst: d,
    }
}

/// The stand-in shared between the test and the server.
struct Teilen(Arc<Gedaechtnis>);

impl Speicher for Teilen {
    fn alle(&self) -> Vec<Gehalten> {
        self.0.alle()
    }
    fn je_konto(&self) -> bool {
        self.0.je_konto()
    }
    fn nimmt_uebergabe(&self) -> bool {
        self.0.nimmt_uebergabe()
    }
    fn uebergeben(&self, konto: &str, name: &str, wert: &[u8]) -> Result<(), Abgelehnt> {
        self.0.uebergeben(konto, name, wert)
    }
    fn kette_vorbereiten(&self, ordner: &Path, zeit_ms: i64) {
        self.0.kette_vorbereiten(ordner, zeit_ms);
    }
    fn liste_ordner(&self) -> Option<PathBuf> {
        self.0.liste_ordner()
    }
    fn liste_schreiben(
        &self,
        konto: Option<&str>,
        name: &str,
        inhalt: &[u8],
    ) -> Result<(), &'static str> {
        self.0.liste_schreiben(konto, name, inhalt)
    }
    fn liste_lesen(&self, konto: Option<&str>, name: &str) -> Option<Vec<u8>> {
        self.0.liste_lesen(konto, name)
    }
    fn liste_entfernen(&self, konto: Option<&str>, name: &str) -> bool {
        self.0.liste_entfernen(konto, name)
    }
}

/// One client of the SID `sid`.
struct Client {
    lesen: BufReader<UnixStream>,
    schreiben: UnixStream,
}

impl Client {
    /// Sends one line. A write error is no failure here: a connection the server closed before the line (`halter.zu_viele`,
    /// the stop) gives `EPIPE` under Linux, and the test reads what came back.
    fn senden(&mut self, v: &Value) {
        let mut z = halter::json::kanonisch(v).expect("canonical").into_bytes();
        z.push(b'\n');
        let _ = self.schreiben.write_all(&z);
    }

    /// The next line, `None` at the end of the connection.
    fn eine(&mut self) -> Option<Value> {
        let mut z = String::new();
        match self.lesen.read_line(&mut z) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(&z).expect("line")),
        }
    }
}

fn verbinden(s: &Server, sid: &str) -> Client {
    let (innen, aussen) = UnixStream::pair().expect("pair");
    aussen.set_read_timeout(Some(WARTE)).expect("limit");
    // a server that stopped has no receiver any more: the connection is dropped, and the client sees its end
    let _ = s.tx.send(Angenommen {
        gemessen: Gemessen {
            sid: Some(sid.to_owned()),
            appcontainer_sid: None,
            eingeschraenkt: Some(false),
        },
        strom: Takt(innen),
    });
    Client {
        lesen: BufReader::new(aussen.try_clone().expect("clone")),
        schreiben: aussen,
    }
}

fn vorhanden(id: u64, name: &str) -> Value {
    json!({"fassung": 1, "id": id, "name": name, "op": "schluessel.vorhanden"})
}

fn stoppen(s: Server) {
    s.halt.store(true, Ordering::SeqCst);
    let t = Instant::now();
    s.ende.join().expect("server");
    assert!(t.elapsed() < Duration::from_secs(12), "{:?}", t.elapsed());
}

/// A stand-in of the target: answers each connection with the bytes of `teile`, keeps the requests and what came after.
struct Attrappe {
    port: u16,
    anfragen: Arc<Mutex<Vec<Vec<u8>>>>,
    danach: Arc<Mutex<Vec<Vec<u8>>>>,
}

fn attrappe(antworten: Vec<Vec<Vec<u8>>>, schliessen: bool) -> Attrappe {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let anfragen = Arc::new(Mutex::new(Vec::new()));
    let danach = Arc::new(Mutex::new(Vec::new()));
    let (a2, d2) = (Arc::clone(&anfragen), Arc::clone(&danach));
    std::thread::spawn(move || {
        for teile in antworten {
            let Ok((mut s, _)) = l.accept() else { return };
            s.set_read_timeout(Some(Duration::from_secs(5)))
                .expect("limit");
            a2.lock().expect("lock").push(kopf_lesen(&mut s));
            for t in teile {
                if s.write_all(&t).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            if schliessen {
                let _ = s.shutdown(std::net::Shutdown::Write);
            }
            s.set_read_timeout(Some(WARTE)).expect("limit");
            let mut rest = Vec::new();
            let _ = s.read_to_end(&mut rest);
            d2.lock().expect("lock").push(rest);
        }
    });
    Attrappe {
        port,
        anfragen,
        danach,
    }
}

/// The head of a request (the tests send no body to the stand-in).
fn kopf_lesen(s: &mut TcpStream) -> Vec<u8> {
    let mut b = Vec::new();
    let mut eins = [0u8; 1];
    while !b.ends_with(b"\r\n\r\n") {
        match s.read(&mut eins) {
            Ok(1) => b.push(eins[0]),
            _ => break,
        }
    }
    b
}

fn http(status: &str, koerper: &[u8]) -> Vec<u8> {
    let mut b = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n",
        koerper.len()
    )
    .into_bytes();
    b.extend_from_slice(koerper);
    b
}

/// W12 in the build: P1 holds 16 connections; of 17 exactly one gets `halter.zu_viele` with `id` `null` and its end; a
/// connection of P2, of the bridge and of the hub is taken next to them; when P1 closes one, a new one of P1 is taken again.
#[test]
fn zwei_personen_und_die_grenze() {
    let kette = ordner();
    let s = server(9, Arc::new(Gedaechtnis::default()), &kette);
    let mut p1: Vec<Client> = (0..17).map(|_| verbinden(&s, SID_A)).collect();
    let mut abgewiesen = Vec::new();
    for (i, c) in p1.iter_mut().enumerate() {
        c.senden(&vorhanden(
            u64::try_from(i).expect("id"),
            "anmeldung.copilot",
        ));
    }
    for (i, c) in p1.iter_mut().enumerate() {
        let z = c.eine().expect("a line");
        if z["code"] == "halter.zu_viele" {
            assert_eq!(z["id"], Value::Null);
            assert_eq!(c.eine(), None, "closed after halter.zu_viele");
            abgewiesen.push(i);
        } else {
            assert_eq!(z["vorhanden"], json!(false), "{z}");
        }
    }
    assert_eq!(abgewiesen.len(), 1, "exactly the 17th is refused");
    p1.remove(abgewiesen[0]);
    for sid in [SID_B, BRUECKE, HUB] {
        let mut c = verbinden(&s, sid);
        let anfrage = if sid == BRUECKE {
            json!({"fassung": 1, "id": 1, "konto": SID_A, "name": "anmeldung.copilot", "op": "schluessel.vorhanden"})
        } else {
            vorhanden(1, "anmeldung.copilot")
        };
        c.senden(&anfrage);
        assert_eq!(
            c.eine().expect("answer")["vorhanden"],
            json!(false),
            "{sid}"
        );
    }
    // P1 closes one; then a new one of P1 is taken (the place comes free when the server saw the end)
    drop(p1.pop());
    let ende = Instant::now() + WARTE;
    loop {
        let mut c = verbinden(&s, SID_A);
        c.senden(&vorhanden(2, "anmeldung.copilot"));
        let z = c.eine().expect("a line");
        if z.get("vorhanden").is_some() {
            break;
        }
        assert_eq!(z["code"], "halter.zu_viele");
        assert!(Instant::now() < ende, "the place never came free");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(p1);
    stoppen(s);
    let _ = std::fs::remove_dir_all(kette);
}

/// W2 and W1: the person hands its login over (the chain line first, with its SID), the bridge as deputy finds it only for the
/// account it names, needs `konto`, and the other person and the hub cannot hand over or see it.
#[test]
fn uebergabe_und_vertreter() {
    let kette = ordner();
    let speicher = Arc::new(Gedaechtnis::default());
    let s = server(9, Arc::clone(&speicher), &kette);
    let mut a = verbinden(&s, SID_A);
    a.senden(&json!({"fassung": 1, "id": "g-1", "name": "anmeldung.copilot", "op": "anmeldung.uebergeben",
        "wert_b64": b64::kodieren(b"token-von-a")}));
    let z = a.eine().expect("answer");
    assert_eq!(z["ok"], json!(true), "{z}");
    assert_eq!(
        z.as_object().expect("object").len(),
        4,
        "ok without a further field: {z}"
    );
    assert_eq!(
        speicher.geheim.lock().expect("lock").clone(),
        vec![(
            "anmeldung.copilot".to_owned(),
            Some(SID_A.to_owned()),
            b"token-von-a".to_vec()
        )]
    );
    assert!(speicher.vorbereitet.load(Ordering::SeqCst) >= 1);
    let text = std::fs::read_to_string(kette.join("halter-2026-11.jsonl")).expect("chain");
    let zeile: Value = serde_json::from_str(text.trim_end()).expect("line");
    assert_eq!(zeile["aktionsname"], "halter.anmeldung_uebergeben");
    assert_eq!(zeile["konto"], SID_A);
    assert!(!text.contains("token-von-a"));
    a.senden(&vorhanden(2, "anmeldung.copilot"));
    assert_eq!(a.eine().expect("answer")["vorhanden"], json!(true));
    let mut b = verbinden(&s, SID_B);
    b.senden(&vorhanden(3, "anmeldung.copilot"));
    assert_eq!(b.eine().expect("answer")["vorhanden"], json!(false));
    let mut v = verbinden(&s, BRUECKE);
    for (konto, da) in [(SID_A, true), (SID_B, false)] {
        v.senden(&json!({"fassung": 1, "id": 4, "konto": konto, "op": "schluessel.vorhanden", "ziel": "copilot"}));
        assert_eq!(v.eine().expect("answer")["vorhanden"], json!(da), "{konto}");
    }
    v.senden(&json!({"fassung": 1, "id": 5, "op": "schluessel.vorhanden", "ziel": "copilot"}));
    assert_eq!(v.eine().expect("answer")["code"], "halter.vertreter");
    v.senden(
        &json!({"fassung": 1, "id": 6, "name": "anmeldung.copilot", "op": "anmeldung.uebergeben",
        "wert_b64": b64::kodieren(b"x")}),
    );
    assert_eq!(v.eine().expect("answer")["code"], "halter.rolle");
    let mut h = verbinden(&s, HUB);
    h.senden(&json!({"fassung": 1, "id": 7, "konto": SID_A, "name": "anmeldung.copilot", "op": "schluessel.vorhanden"}));
    assert_eq!(h.eine().expect("answer")["code"], "halter.rolle");
    // another SID than those of the list: no role
    let mut f = verbinden(&s, "S-1-5-21-1000-1000-1000-1003");
    f.senden(&vorhanden(8, "anmeldung.copilot"));
    assert_eq!(f.eine().expect("answer")["code"], "halter.peer");
    assert_eq!(speicher.geheim.lock().expect("lock").len(), 1);
    stoppen(s);
    let _ = std::fs::remove_dir_all(kette);
}

/// A chain that cannot be continued: nothing is laid down, the answer is `halter.intern`, and the journal line
/// `halter.kette_fehler` names the kind of the lost line.
#[test]
fn uebergabe_ohne_kette_legt_nichts_ab() {
    let speicher = Arc::new(Gedaechtnis::default());
    let fehlt = std::env::temp_dir().join(format!("halter-pipe-fehlt-{}", std::process::id()));
    let s = server(9, Arc::clone(&speicher), &fehlt);
    let mut a = verbinden(&s, SID_A);
    a.senden(&json!({"fassung": 1, "id": "g-1", "name": "anmeldung.copilot", "op": "anmeldung.uebergeben",
        "wert_b64": b64::kodieren(b"token-von-a")}));
    assert_eq!(a.eine().expect("answer")["code"], "halter.intern");
    assert!(speicher.geheim.lock().expect("lock").is_empty());
    assert_eq!(s.dienst.kette_fehler_zahl(), 1);
    assert_eq!(
        s.dienst.kette_fehler_letzte().as_deref(),
        Some(
            "halter.kette_fehler: {\"art\":\"halter.anmeldung_uebergeben\",\"klasse\":\"ein_ausgabe\"}\n"
        )
    );
    stoppen(s);
}

/// W1 with a model call: the bridge as deputy calls with the token of the account it names, never with that of another
/// account, and the measured list of `GET /models` lies under that account.
#[test]
fn modell_mit_dem_token_des_genannten_kontos() {
    let kette = ordner();
    let koerper = br#"{"data":[{"id":"modell-a"}]}"#;
    let a = attrappe(vec![vec![http("200 OK", koerper)]], true);
    let speicher = Arc::new(Gedaechtnis::default());
    speicher
        .uebergeben(SID_A, "anmeldung.copilot", b"token-a")
        .expect("a");
    speicher
        .uebergeben(SID_B, "anmeldung.copilot", b"token-b")
        .expect("b");
    let s = server(a.port, Arc::clone(&speicher), &kette);
    let mut v = verbinden(&s, BRUECKE);
    v.senden(&json!({"abfrage": null, "fassung": 1, "id": "m-1", "koerper_b64": "", "konto": SID_B,
        "kopf": {"accept": "application/json"}, "methode": "GET", "op": "modell.aufruf", "pfad": "/models",
        "ziel": "copilot"}));
    let beginn = v.eine().expect("beginn");
    assert_eq!(beginn["status"], 200, "{beginn}");
    let mut teile = Vec::new();
    loop {
        let z = v.eine().expect("line");
        if z["art"] == "teil" {
            teile.extend(b64::dekodieren(z["daten_b64"].as_str().expect("data")).expect("b64"));
        } else {
            assert_eq!(z["ok"], json!(true), "{z}");
            break;
        }
    }
    assert_eq!(teile, koerper);
    let anfrage = String::from_utf8(a.anfragen.lock().expect("lock")[0].clone()).expect("text");
    assert!(anfrage.contains("Bearer token-b"), "{anfrage}");
    assert!(!anfrage.contains("token-a"));
    let listen = speicher.listen.lock().expect("lock").clone();
    let liste = listen
        .get(&(SID_B.to_owned(), "copilot-copilot.json".to_owned()))
        .expect("list of account B");
    assert!(String::from_utf8_lossy(liste).contains("modell-a"));
    assert!(!listen.keys().any(|(k, _)| k == SID_A));
    stoppen(s);
    let _ = std::fs::remove_dir_all(kette);
}

/// The open stream over the way of the pipe (both sides read with the short limit): the 101, a frame of the target, a frame of
/// the harness to the target, the end, then requests again on the same connection.
#[test]
fn offener_strom_ueber_die_pipe() {
    let kette = ordner();
    let a = attrappe(
        vec![vec![
            b"HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n".to_vec(),
            vec![0x81, 5, b'h', b'a', b'l', b'l', b'o'],
        ]],
        false,
    );
    let speicher = Arc::new(Gedaechtnis::default());
    speicher
        .uebergeben(SID_A, "anmeldung.copilot", b"token-a")
        .expect("a");
    let s = server(a.port, Arc::clone(&speicher), &kette);
    let mut v = verbinden(&s, BRUECKE);
    v.senden(
        &json!({"abfrage": null, "fassung": 1, "id": "m-2", "konto": SID_A,
        "kopf": {"sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==", "sec-websocket-version": "13"},
        "op": "modell.strom", "pfad": "/responses", "ziel": "copilot"}),
    );
    let b = v.eine().expect("beginn");
    assert_eq!(b["status"], 101, "{b}");
    let t = v.eine().expect("teil");
    assert_eq!(t["art"], "teil", "{t}");
    v.senden(&vorhanden(9, "anmeldung.copilot"));
    assert_eq!(v.eine().expect("refusal")["code"], "halter.strom");
    let harness = [
        0x81u8,
        0x85,
        1,
        2,
        3,
        4,
        b'a' ^ 1,
        b'b' ^ 2,
        b'c' ^ 3,
        b'd' ^ 4,
        b'e' ^ 1,
    ];
    v.senden(&json!({"daten_b64": b64::kodieren(&harness), "fassung": 1, "id": "m-2", "op": "strom.teil"}));
    v.senden(&json!({"fassung": 1, "id": "m-2", "op": "strom.ende"}));
    loop {
        let z = v.eine().expect("line");
        if z["art"] != "teil" {
            assert_eq!(z["ok"], json!(true), "{z}");
            break;
        }
    }
    v.senden(&json!({"fassung": 1, "id": "q-2", "konto": SID_A, "op": "schluessel.vorhanden", "ziel": "copilot"}));
    assert_eq!(v.eine().expect("answer")["vorhanden"], json!(true));
    drop(v);
    let ende = Instant::now() + WARTE;
    while a.danach.lock().expect("lock").is_empty() && Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        a.danach.lock().expect("lock")[0],
        harness,
        "the bytes of the harness arrive unchanged"
    );
    stoppen(s);
    let _ = std::fs::remove_dir_all(kette);
}

/// The stop: once the signal is set, the server takes no new connection (it is closed unanswered) and returns.
#[test]
fn das_haltesignal_beendet_den_server() {
    let kette = ordner();
    let s = server(9, Arc::new(Gedaechtnis::default()), &kette);
    let mut c = verbinden(&s, SID_A);
    c.senden(&vorhanden(1, "anmeldung.copilot"));
    assert_eq!(c.eine().expect("answer")["vorhanden"], json!(false));
    drop(c);
    s.halt.store(true, Ordering::SeqCst);
    std::thread::sleep(pipe::HALT_TAKT * 3);
    let mut spaet = verbinden(&s, SID_A);
    spaet.senden(&vorhanden(2, "anmeldung.copilot"));
    assert_eq!(spaet.eine(), None, "closed unanswered after the stop");
    stoppen(s);
    let _ = std::fs::remove_dir_all(kette);
}

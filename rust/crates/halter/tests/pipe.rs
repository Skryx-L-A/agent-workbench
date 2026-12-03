//! The server over the pipe of Windows (section 2.2, plan "Halter unter Windows", step H-W4) on every Unix system, through its
//! seams: the connections come from a channel of sockets that wait like a pipe ([`Takt`]), the measurement of the peer is given
//! as the SIDs Windows would give, the disk is a stand-in in memory with one folder per account. What only Windows shows (the
//! pipe itself, the SIDs from the token, the lists of the files) runs in the Windows VM.
//!
//! Covered here: the role from the SID and the deputy of the role `bruecke` (W1), the limit of 16 connections per person with two
//! persons (W12 in the build), the same limit for connections without a role (per measured SID, one shared place without a SID),
//! `anmeldung.uebergeben` with its chain line, a model call and an open stream over the way of the pipe, and the stop through the
//! signal.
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
use halter::pipe::{
    self, Angenommen, Annehmer, Gemessen, Grenze, Haltesignal, JE_PERSON, OHNE_SID, Panikende,
    Prozessende, SidRollen, Wartefehler,
};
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

/// The service with the stand-in `speicher`, the target at `port` and the chain in `kette`, and its roles from the SID.
fn dienst(port: u16, speicher: Arc<Gedaechtnis>, kette: &Path) -> (Arc<Dienst>, Arc<SidRollen>) {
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
    (d, rollen)
}

fn server(port: u16, speicher: Arc<Gedaechtnis>, kette: &Path) -> Server {
    let (d, rollen) = dienst(port, speicher, kette);
    let (tx, rx) = channel();
    let kanal = Arc::new(Kanal(Mutex::new(rx)));
    let halt = Arc::new(AtomicBool::new(false));
    let signal: Arc<dyn Haltesignal> = halt.clone();
    // a panic of a thread ends the test program with 70, as the service
    let panikende: Arc<dyn Panikende> = Arc::new(Prozessende);
    let d2 = Arc::clone(&d);
    let ende = std::thread::spawn(move || {
        pipe::annehmen_pipe(&d2, &kanal, &rollen, &signal, &panikende, 64);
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

/// The measurement of a process of `sid`; `eingeschraenkt` for a token with restricting SIDs (no role).
fn messung(sid: Option<&str>, eingeschraenkt: bool) -> Gemessen {
    Gemessen {
        sid: sid.map(str::to_owned),
        appcontainer_sid: None,
        eingeschraenkt: Some(eingeschraenkt),
    }
}

fn verbinden(s: &Server, sid: &str) -> Client {
    verbinden_als(s, messung(Some(sid), false))
}

fn verbinden_als(s: &Server, gemessen: Gemessen) -> Client {
    let (innen, aussen) = UnixStream::pair().expect("pair");
    aussen.set_read_timeout(Some(WARTE)).expect("limit");
    // a server that stopped has no receiver any more: the connection is dropped, and the client sees its end
    let _ = s.tx.send(Angenommen {
        gemessen,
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

/// A SID outside `konten` and the roles: a process of it has no role.
const FREMD: &str = "S-1-5-21-1000-1000-1000-1003";

/// A client over a fresh pair of sockets; the server side is `innen`.
fn paar() -> (Takt<UnixStream>, Client) {
    let (innen, aussen) = UnixStream::pair().expect("pair");
    aussen.set_read_timeout(Some(WARTE)).expect("limit");
    let c = Client {
        lesen: BufReader::new(aussen.try_clone().expect("clone")),
        schreiben: aussen,
    };
    (Takt(innen), c)
}

/// One connection of `gemessen`, served by `Dienst::pipe_verbindung` on its own thread; the client sends nothing yet.
fn halten(
    d: &Arc<Dienst>,
    rollen: &SidRollen,
    g: &Arc<Grenze>,
    gemessen: &Gemessen,
) -> (Client, std::thread::JoinHandle<()>) {
    let (innen, c) = paar();
    let aufrufer = rollen.aufrufer(gemessen);
    let (d, g) = (Arc::clone(d), Arc::clone(g));
    let t = std::thread::spawn(move || d.pipe_verbindung(innen, &aufrufer, &g));
    (c, t)
}

/// Waits until `g` holds `n` open connections of `schluessel`.
fn warten_auf(g: &Grenze, schluessel: &str, n: usize) {
    let ende = Instant::now() + WARTE;
    while g.offen(schluessel) != n {
        assert!(
            Instant::now() < ende,
            "{schluessel}: {} of {n}",
            g.offen(schluessel)
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The connection of `gemessen` once its place is full: `halter.zu_viele` with `id` `null` before any line is read (the
/// client sends nothing, and the answer comes long before the first limit of 10 s for a line), then its end.
fn abgewiesen(d: &Dienst, rollen: &SidRollen, g: &Grenze, gemessen: &Gemessen) {
    let (innen, mut c) = paar();
    let t = Instant::now();
    d.pipe_verbindung(innen, &rollen.aufrufer(gemessen), g);
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    let z = c.eine().expect("a line");
    assert_eq!(z["code"], "halter.zu_viele", "{z}");
    assert_eq!(z["id"], Value::Null);
    assert_eq!(c.eine(), None, "closed after halter.zu_viele");
}

/// Ends held connections without a role on the way of an error: each sends a line, gets `halter.peer`, and is closed.
fn mit_peer_beenden(gehalten: Vec<(Client, std::thread::JoinHandle<()>)>) {
    for (mut c, t) in gehalten {
        c.senden(&vorhanden(1, "anmeldung.copilot"));
        assert_eq!(c.eine().expect("answer")["code"], "halter.peer");
        assert_eq!(c.eine(), None);
        t.join().expect("thread");
    }
}

/// Stage 2a for connections without a role (decision of the orchestrator, 01.12.2026): 16 of a SID (restricted token) hold the
/// places of that SID; the 17th without a role and a 17th of the role `oberflaeche` of the same SID get `halter.zu_viele` before
/// any line; 16 without a role of another SID are all taken; hub and bridge are served after 16 without a role under their own
/// SIDs; a place is free again when its connection ends.
#[test]
fn ohne_rolle_die_17_derselben_sid() {
    let kette = ordner();
    let (d, rollen) = dienst(9, Arc::new(Gedaechtnis::default()), &kette);
    let g = Arc::new(Grenze::neu(JE_PERSON));
    let agent = messung(Some(SID_A), true);
    let a: Vec<_> = (0..JE_PERSON)
        .map(|_| halten(&d, &rollen, &g, &agent))
        .collect();
    warten_auf(&g, SID_A, 16);
    abgewiesen(&d, &rollen, &g, &agent);
    abgewiesen(&d, &rollen, &g, &messung(Some(SID_A), false));
    // the counter-check: another SID with 16 without a role, none refused
    let b: Vec<_> = (0..JE_PERSON)
        .map(|_| halten(&d, &rollen, &g, &messung(Some(SID_B), true)))
        .collect();
    warten_auf(&g, SID_B, 16);
    // restricted processes under the SIDs of the services fill their places; the services themselves have no limit
    let dienste: Vec<_> = [HUB, BRUECKE]
        .iter()
        .flat_map(|sid| (0..JE_PERSON).map(|_| halten(&d, &rollen, &g, &messung(Some(sid), true))))
        .collect();
    warten_auf(&g, HUB, 16);
    warten_auf(&g, BRUECKE, 16);
    for sid in [HUB, BRUECKE] {
        let (mut c, t) = halten(&d, &rollen, &g, &messung(Some(sid), false));
        let anfrage = if sid == BRUECKE {
            json!({"fassung": 1, "id": 1, "konto": SID_A, "op": "schluessel.vorhanden", "ziel": "copilot"})
        } else {
            vorhanden(1, "anmeldung.copilot")
        };
        c.senden(&anfrage);
        assert_eq!(
            c.eine().expect("answer")["vorhanden"],
            json!(false),
            "{sid}"
        );
        drop(c);
        t.join().expect("thread");
    }
    mit_peer_beenden(a);
    assert_eq!(
        g.offen(SID_A),
        0,
        "free after the end on the way of an error"
    );
    let (c, t) = halten(&d, &rollen, &g, &agent);
    warten_auf(&g, SID_A, 1);
    drop(c);
    t.join().expect("thread");
    assert_eq!(g.offen(SID_A), 0, "free after the end of the client");
    mit_peer_beenden(b);
    mit_peer_beenden(dienste);
    assert_eq!((g.offen(SID_B), g.offen(HUB), g.offen(BRUECKE)), (0, 0, 0));
    let _ = std::fs::remove_dir_all(kette);
}

/// Without a measured SID all connections share one place of 16: the 17th gets `halter.zu_viele` before any line; a connection
/// without a role of another SID and a person are taken next to them.
#[test]
fn ohne_sid_ein_gemeinsamer_platz() {
    let kette = ordner();
    let (d, rollen) = dienst(9, Arc::new(Gedaechtnis::default()), &kette);
    let g = Arc::new(Grenze::neu(JE_PERSON));
    let ohne = messung(None, false);
    let gehalten: Vec<_> = (0..JE_PERSON)
        .map(|_| halten(&d, &rollen, &g, &ohne))
        .collect();
    warten_auf(&g, OHNE_SID, 16);
    abgewiesen(&d, &rollen, &g, &ohne);
    abgewiesen(&d, &rollen, &g, &messung(None, true));
    let fremd = halten(&d, &rollen, &g, &messung(Some(FREMD), false));
    warten_auf(&g, FREMD, 1);
    let (mut p, t) = halten(&d, &rollen, &g, &messung(Some(SID_A), false));
    p.senden(&vorhanden(1, "anmeldung.copilot"));
    assert_eq!(p.eine().expect("answer")["vorhanden"], json!(false));
    drop(p);
    t.join().expect("thread");
    mit_peer_beenden(vec![fremd]);
    // the end of the clients frees the shared place
    for (c, t) in gehalten {
        drop(c);
        t.join().expect("thread");
    }
    assert_eq!(g.offen(OHNE_SID), 0);
    let _ = std::fs::remove_dir_all(kette);
}

/// The limit for the first line (10 s) ends a connection without a role that sends nothing, and its place is free again.
#[test]
fn platz_nach_der_frist_frei() {
    let kette = ordner();
    let (d, rollen) = dienst(9, Arc::new(Gedaechtnis::default()), &kette);
    let g = Arc::new(Grenze::neu(JE_PERSON));
    let (mut c, t) = halten(&d, &rollen, &g, &messung(Some(FREMD), false));
    warten_auf(&g, FREMD, 1);
    t.join().expect("thread");
    assert_eq!(g.offen(FREMD), 0);
    assert_eq!(c.eine(), None, "closed after the limit");
    let _ = std::fs::remove_dir_all(kette);
}

/// The same over the server and its 64 threads: of 17 connections without a role of one SID that send nothing, exactly one gets
/// `halter.zu_viele` with `id` `null`; the 16 others are served (each gets `halter.peer` for its line).
#[test]
fn ohne_rolle_ueber_den_server() {
    let kette = ordner();
    let s = server(9, Arc::new(Gedaechtnis::default()), &kette);
    let mut c: Vec<Client> = (0..17)
        .map(|_| verbinden_als(&s, messung(Some(FREMD), false)))
        .collect();
    for x in &c {
        x.lesen
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(20)))
            .expect("limit");
    }
    // well before the limit of 10 s for the first line
    let ende = Instant::now() + Duration::from_secs(5);
    let mut zu = None;
    while zu.is_none() {
        assert!(Instant::now() < ende, "no connection refused");
        for (i, x) in c.iter_mut().enumerate() {
            let mut z = String::new();
            if let Ok(n) = x.lesen.read_line(&mut z)
                && n > 0
            {
                let v: Value = serde_json::from_str(&z).expect("line");
                assert_eq!(v["code"], "halter.zu_viele", "{v}");
                assert_eq!(v["id"], Value::Null);
                zu = Some(i);
                break;
            }
        }
    }
    let mut weg = c.remove(zu.expect("refused"));
    // the server closed this one already: macOS refuses a new limit on it, and it needs none
    let _ = weg.lesen.get_ref().set_read_timeout(Some(WARTE));
    assert_eq!(weg.eine(), None, "closed after halter.zu_viele");
    for x in &mut c {
        x.lesen
            .get_ref()
            .set_read_timeout(Some(WARTE))
            .expect("limit");
        x.senden(&vorhanden(1, "anmeldung.copilot"));
        assert_eq!(x.eine().expect("answer")["code"], "halter.peer");
    }
    drop(c);
    stoppen(s);
    let _ = std::fs::remove_dir_all(kette);
}

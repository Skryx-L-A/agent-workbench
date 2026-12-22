//! A signal never ends a wait of the tunnel (mode 2). The process stops once and goes on while the tunnel waits for
//! the harness (`frist::testhilfe::anhalten_und_fortsetzen`): under Linux every blocked read on a socket with a time
//! limit then ends with `EINTR` (signal(7)). The tunnel must wait on until the harness sends.
//!
//! This file is its own test program, so the stop reaches no reader of another test; its tests run one after the
//! other (the lock of the test help). The harness side never reads while the process stops.
#![cfg(target_os = "linux")]

mod gemeinsam;

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use frist::testhilfe::{anhalten_und_fortsetzen, sperre};
use gemeinsam::{Halterattrappe, Wegwerf, fall_datei, text};
use modellweg::betrieb::{Betrieb, Server};
use modellweg::betriebsart::zielliste;
use modellweg::ca::Ca;
use modellweg::tunnel::Tunnel;
use modellweg::ziel::Verbinder;
use openssl::asn1::Asn1Time;
use openssl::bn::BigNum;
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::ssl::{SslConnector, SslMethod, SslStream};
use openssl::x509::extension::{BasicConstraints, SubjectKeyIdentifier};
use openssl::x509::{X509, X509Extension, X509NameBuilder};
use serde_json::Value;

/// Time for the tunnel to block in its read before the stop, and after it.
const WARTEN: Duration = Duration::from_millis(300);

/// Stops of the process while the bridge polls.
const STOPPS: usize = 10;

/// A throw-away CA for `hosts` with name constraints, valid for a day (as in `tests/kopf.rs`).
#[allow(
    deprecated,
    reason = "X509Extension::new_nid is the way the openssl crate writes name constraints"
)]
fn ca_bauen(hosts: &[&str]) -> (PKey<Private>, X509) {
    let gruppe = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
    let k = PKey::from_ec_key(EcKey::generate(&gruppe).expect("key")).expect("pkey");
    let mut n = X509NameBuilder::new().expect("name");
    n.append_entry_by_text("CN", "mw-test-ca").expect("cn");
    let n = n.build();
    let mut b = X509::builder().expect("builder");
    b.set_version(2).expect("version");
    b.set_serial_number(
        &BigNum::from_u32(1)
            .expect("bn")
            .to_asn1_integer()
            .expect("serial"),
    )
    .expect("serial");
    b.set_subject_name(&n).expect("subject");
    b.set_issuer_name(&n).expect("issuer");
    b.set_pubkey(&k).expect("pubkey");
    let beginn = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_secs(),
    )
    .expect("secs")
        - 60;
    b.set_not_before(&Asn1Time::from_unix(beginn).expect("time"))
        .expect("before");
    b.set_not_after(&Asn1Time::from_unix(beginn + 24 * 3600).expect("time"))
        .expect("after");
    b.append_extension(
        BasicConstraints::new()
            .critical()
            .ca()
            .pathlen(0)
            .build()
            .expect("bc"),
    )
    .expect("ext");
    // the subject key identifier the leaves name as their authority key identifier (section 13.5)
    let ski = SubjectKeyIdentifier::new()
        .build(&b.x509v3_context(None, None))
        .expect("ski");
    b.append_extension(ski).expect("ext");
    let mut wert = String::from("critical");
    for h in hosts {
        wert.push_str(",permitted;DNS:");
        wert.push_str(h);
    }
    wert.push_str(",excluded;IP:0.0.0.0/0.0.0.0,excluded;IP:::/::");
    let ext = X509Extension::new_nid(
        None,
        Some(&b.x509v3_context(None, None)),
        Nid::NAME_CONSTRAINTS,
        &wert,
    )
    .expect("nc");
    b.append_extension(ext).expect("ext");
    b.sign(&k, MessageDigest::sha256()).expect("sign");
    (k, b.build())
}

fn datei_0600(w: &Wegwerf, name: &str, inhalt: &[u8]) -> PathBuf {
    let p = w.pfad(name);
    fs::write(&p, inhalt).expect("write");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).expect("chmod");
    p
}

/// A tunnel for the demonstration list; every bound target goes to a stand-in holder that answers `halter_zeilen`.
struct Aufbau {
    _w: Wegwerf,
    dienst: Arc<dyn Server>,
    ca: X509,
    plan: String,
    halter: Halterattrappe,
}

fn aufbau(halter_zeilen: Vec<String>) -> Aufbau {
    let w = Wegwerf::neu("eintr-tunnel");
    let f = fall_datei("kopf-ziele.json");
    let liste = zielliste::lies(text(&f["faelle"][0]["text"]).as_bytes()).expect("valid list");
    let hosts: Vec<&str> = liste.ziele.iter().map(|z| z.host.as_str()).collect();
    let (k, z) = ca_bauen(&hosts);
    let kp = datei_0600(&w, "ca.key", &k.private_key_to_pem_pkcs8().expect("pem"));
    let zp = datei_0600(&w, "ca.crt", &z.to_pem().expect("pem"));
    let uid = rustix::process::getuid().as_raw();
    let ca = Ca::pruefe(&kp, &zp, uid, &hosts).expect("the CA passes the start check");
    let plan = liste
        .ziele
        .iter()
        .find(|z| z.name == "copilot-plan")
        .expect("plan")
        .host
        .clone();
    let verbinder: Vec<Option<Box<dyn Verbinder>>> = liste.ziele.iter().map(|_| None).collect();
    let halter = Halterattrappe::neu(&w, halter_zeilen);
    let tunnel = Tunnel::neu(
        liste,
        ca,
        verbinder,
        "s-1".to_owned(),
        "cloud-beispiel".to_owned(),
        w.protokoll(),
        None,
        false,
        uid,
        halter.pfad(),
        Betrieb::neu(Box::new(|| gemeinsam::ZEIT)),
    );
    Aufbau {
        _w: w,
        dienst: Arc::new(tunnel),
        ca: z,
        plan,
        halter,
    }
}

impl Aufbau {
    /// One connection of the harness; its end and the thread of the service.
    fn verbinden(&self) -> (UnixStream, thread::JoinHandle<()>) {
        let (harness, modellweg) = UnixStream::pair().expect("pair");
        harness
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let d = Arc::clone(&self.dienst);
        (harness, thread::spawn(move || d.bediene(modellweg)))
    }

    /// The TLS client of the harness for the plan target.
    fn tls(&self, h: UnixStream) -> SslStream<UnixStream> {
        let mut b = SslConnector::builder(SslMethod::tls_client()).expect("connector");
        b.cert_store_mut()
            .add_cert(self.ca.clone())
            .expect("trust the CA");
        b.set_alpn_protos(b"\x08http/1.1").expect("alpn");
        b.build().connect(&self.plan, h).expect("tls")
    }
}

/// The answer up to the empty line.
fn lies_kopf<R: Read>(r: &mut R) -> Vec<u8> {
    let mut kopf = Vec::new();
    let mut b = [0u8; 1];
    while !kopf.ends_with(b"\r\n\r\n") {
        match r.read(&mut b) {
            Ok(1) => kopf.push(b[0]),
            _ => break,
        }
    }
    kopf
}

/// The CONNECT (`tunnel.rs`, the limit of the harness): its head comes in two parts, the stop between them. The tunnel
/// answers `200 Connection Established`, not `mw.anfrage_unlesbar`.
#[test]
fn ein_signal_beendet_das_lesen_des_connect_nicht() {
    let gesperrt = sperre();
    let a = aufbau(Vec::new());
    let (mut h, faden) = a.verbinden();
    let connect = format!("CONNECT {}:443 HTTP/1.1\r\n\r\n", a.plan);
    h.write_all(&connect.as_bytes()[..8]).expect("first part");
    thread::sleep(WARTEN);
    anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    h.write_all(&connect.as_bytes()[8..]).expect("second part");
    let antwort = lies_kopf(&mut h);
    drop(h);
    faden.join().expect("service");
    assert!(
        antwort.starts_with(b"HTTP/1.1 200 "),
        "a signal ended the read of the CONNECT: {}",
        String::from_utf8_lossy(&antwort)
    );
}

/// The bridge of a switched connection over the holder (`tunnel.rs`, the round of the bridge): after the 101 the
/// tunnel polls the harness; the stop comes while it waits, the bytes of the harness after it. They reach the holder
/// as `strom.teil`, and the stream is not ended with `strom.ende` before them.
#[test]
fn ein_signal_beendet_die_bruecke_zum_halter_nicht() {
    let gesperrt = sperre();
    let a = aufbau(vec![
        r#"{"art":"beginn","fassung":1,"id":<ID>,"kopf":{"sec-websocket-accept":"s3pPLMBiTxaQ9kYGzzhZRbK+xOo="},"status":101}"#
            .to_owned(),
    ]);
    let (mut h, faden) = a.verbinden();
    let connect = format!("CONNECT {}:443 HTTP/1.1\r\n\r\n", a.plan);
    h.write_all(connect.as_bytes()).expect("connect");
    assert!(lies_kopf(&mut h).starts_with(b"HTTP/1.1 200 "));
    let mut t = a.tls(h);
    let upgrade = format!(
        "GET /responses HTTP/1.1\r\nHost: {}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n",
        a.plan
    );
    t.write_all(upgrade.as_bytes()).expect("upgrade");
    assert!(lies_kopf(&mut t).starts_with(b"HTTP/1.1 101 "));
    thread::sleep(WARTEN);
    // Each round of the bridge waits on the harness and then on the holder, so one stop finds the read of the harness
    // about every second time; ten stops miss it with a chance of about 1 in 1000.
    for _ in 0..STOPPS {
        anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        thread::sleep(Duration::from_millis(30));
    }
    thread::sleep(WARTEN);
    // a bridge that a signal ended has closed the harness; the write may fail then, and the check below shows it
    let _ = t.write_all(b"nach-dem-signal").and_then(|()| t.flush());
    let ende = Instant::now() + Duration::from_secs(5);
    let gesehen = loop {
        let zeilen = a.halter.empfangen();
        let teile: Vec<u8> = zeilen
            .iter()
            .filter_map(|z| serde_json::from_str::<Value>(z).ok())
            .filter(|v| v["op"] == "strom.teil")
            .flat_map(|v| modellweg::b64::dekodieren(text(&v["daten_b64"])).expect("base64"))
            .collect();
        if teile.len() >= b"nach-dem-signal".len() || Instant::now() > ende {
            break (zeilen, teile);
        }
        thread::sleep(Duration::from_millis(5));
    };
    drop(t);
    faden.join().expect("service");
    let (zeilen, teile) = gesehen;
    assert_eq!(
        teile,
        b"nach-dem-signal".to_vec(),
        "a signal ended the bridge: {zeilen:?}"
    );
}

/// The limit of each read of the harness (`HARNESS_FRIST` in `tunnel.rs`).
const HARNESS_FRIST: Duration = Duration::from_secs(60);

/// A silent harness still ends with the limit of the harness, with stops while the tunnel waits: one harness goes silent
/// after the `200` of its CONNECT (the TLS handshake waits), another after the handshake (the head of the request waits).
/// The stops come at the start of the wait and around its end, where a signal finds the limit over. Each connection
/// ends no earlier than its limit (a signal never ends the wait) and not 15 s after it (a passed limit never makes the
/// tunnel wait on).
#[test]
fn ein_stummer_harness_endet_mit_der_frist_auch_mit_signalen() {
    let gesperrt = sperre();
    let a = aufbau(Vec::new());
    let connect = format!("CONNECT {}:443 HTTP/1.1\r\n\r\n", a.plan);
    // silent in the handshake
    let (mut h1, faden1) = a.verbinden();
    h1.write_all(connect.as_bytes()).expect("connect");
    assert!(lies_kopf(&mut h1).starts_with(b"HTTP/1.1 200 "));
    let still1 = Instant::now();
    // silent in the head of the request
    let (mut h2, faden2) = a.verbinden();
    h2.write_all(connect.as_bytes()).expect("connect");
    assert!(lies_kopf(&mut h2).starts_with(b"HTTP/1.1 200 "));
    let t2 = a.tls(h2);
    let still2 = Instant::now();
    thread::sleep(WARTEN);
    for _ in 0..STOPPS {
        anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        thread::sleep(Duration::from_millis(30));
    }
    let mut faeden = [(still1, faden1, None), (still2, faden2, None)];
    let grenze = still1 + HARNESS_FRIST + Duration::from_secs(30);
    // stops around the end of the limit until both have ended, at most until `grenze`
    let ab = still1 + HARNESS_FRIST.saturating_sub(Duration::from_millis(1500));
    while faeden.iter().any(|(_, _, e)| e.is_none()) && Instant::now() < grenze {
        for (_, f, e) in &mut faeden {
            if e.is_none() && f.is_finished() {
                *e = Some(Instant::now());
            }
        }
        if Instant::now() >= ab {
            anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        }
        thread::sleep(Duration::from_millis(20));
    }
    for (i, (still, f, e)) in faeden.into_iter().enumerate() {
        let ende =
            e.unwrap_or_else(|| panic!("connection {i}: the tunnel still waits after {grenze:?}"));
        f.join().expect("service");
        let dauer = ende - still;
        assert!(
            dauer >= HARNESS_FRIST.saturating_sub(Duration::from_secs(1)),
            "connection {i}: a signal ended the wait early after {dauer:?}"
        );
        assert!(
            dauer < HARNESS_FRIST + Duration::from_secs(15),
            "connection {i}: the tunnel waited on after its limit: {dauer:?}"
        );
    }
    drop((h1, t2));
}

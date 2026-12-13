//! The limit of requests at once (contract 8; `PARALLEL_MAX` and `TUNNEL_MAX` in `src/betrieb.rs`): in mode 1 at most 8
//! requests are in work, in mode 2 at most 32 tunnels are open. The next one is refused at once with 429 `mw.ausgelastet`
//! and never reaches the target; a freed place takes a new one. Before these tests only the unit test of the counter in
//! `src/betrieb.rs` covered the limit.
//!
//! Both tests run in the library (no process, so no orphan): mode 1 against a scripted target that holds each request
//! after the first part of its answer until the test opens its gate, mode 2 through real tunnels (TLS with a throw-away
//! CA, as in `tests/kopf.rs`) to a bound target behind the stand-in of the holder. No test sleeps; every wait has a
//! deadline of its own as a constant.
#![cfg(target_os = "linux")]

mod gemeinsam;

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use gemeinsam::{
    Antwort, Halterattrappe, MODELL, SCHLUESSEL, Skript, Wegwerf, anfrage, dienst, enthaelt,
    fall_datei, koerper, latin1, paar, post, text, zeilen,
};
use modellweg::betrieb::{Betrieb, Server};
use modellweg::betriebsart::zielliste;
use modellweg::ca::Ca;
use modellweg::dienst::{Dienst, PARALLEL_MAX, TUNNEL_MAX};
use modellweg::tunnel::Tunnel;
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

/// Deadline of the harness for the head of an answer (a held request sends its head at once, a refusal its whole answer).
const KOPF_FRIST: Duration = Duration::from_secs(10);
/// Deadline for the end of the service of one connection after its gate opened or its harness closed.
const ENDE_FRIST: Duration = Duration::from_secs(10);
/// Deadline of a TLS handshake and of an answer in a tunnel.
const TUNNEL_FRIST: Duration = Duration::from_secs(10);
/// The time of every line written in these tests (2026-11-20T15:00:00.000Z).
const ZEIT: i64 = 1_795_186_800_000;

/// The first and only part of the answer of the held target: a head and a body longer than the leak lock holds back
/// (3 x 2 x the length of the key - 1 bytes), so that the head reaches the harness while the request stays in work.
fn haltende_antwort() -> Vec<u8> {
    let mut teil = b"HTTP/1.1 200 X\r\nContent-Type: text/plain\r\n\r\n".to_vec();
    teil.resize(teil.len() + 400, b'x');
    teil
}

/// One request of the harness to `d` in a thread of its own; returns the harness after the head of the answer came, so
/// the request is in work and holds its place. The thread sends `nr` on `fertig` when the service of the connection ends.
fn gehalten(d: &Arc<Dienst>, nr: usize, fertig: &mpsc::Sender<usize>) -> UnixStream {
    let (mut harness, modellweg) = paar();
    harness.set_read_timeout(Some(KOPF_FRIST)).expect("timeout");
    let (d, fertig) = (Arc::clone(d), fertig.clone());
    std::thread::spawn(move || {
        d.bediene(modellweg);
        let _ = fertig.send(nr);
    });
    harness.write_all(&post(&koerper("x"), "")).expect("send");
    let kopf = kopf_lesen(&mut harness);
    assert!(
        kopf.starts_with(b"HTTP/1.1 200 "),
        "request {nr}: {:?}",
        String::from_utf8_lossy(&kopf)
    );
    harness
}

/// The head of an answer up to the empty line, byte by byte (the read deadline of the stream ends a silent one).
fn kopf_lesen<R: Read>(r: &mut R) -> Vec<u8> {
    let mut kopf = Vec::new();
    let mut b = [0u8; 1];
    while !kopf.ends_with(b"\r\n\r\n") {
        match r.read(&mut b) {
            Ok(1) => kopf.push(b[0]),
            _ => panic!("no head of an answer: {:?}", String::from_utf8_lossy(&kopf)),
        }
    }
    kopf
}

/// A request beyond the limit, sent from a thread of its own. Its answer must come within [`KOPF_FRIST`]: a refusal comes at
/// once, while a request that wrongly got a place waits at the held target, so the test fails instead of hanging.
fn ueber_der_grenze(d: &Arc<Dienst>) -> Antwort {
    let (antwort, kommt) = mpsc::channel();
    let d = Arc::clone(d);
    std::thread::spawn(move || {
        let _ = antwort.send(anfrage(&d, &post(&koerper("x"), "")));
    });
    Antwort::lies(
        &kommt
            .recv_timeout(KOPF_FRIST)
            .expect("a request beyond the limit is refused at once"),
    )
}

/// The lines of the protocol with the reason `mw.ausgelastet`.
fn ausgelastet(w: &Wegwerf) -> Vec<Value> {
    zeilen(&w.protokoll())
        .into_iter()
        .filter(|z| z["grund"] == "mw.ausgelastet")
        .collect()
}

/// Mode 1: eight requests are held at the target; the ninth gets 429 `mw.ausgelastet` at once and the target counts
/// exactly eight connections. When one held request ends, a new one reaches the target, and the place after it is
/// refused again.
#[test]
fn mode_1_serves_at_most_8_requests_at_once() {
    assert_eq!(PARALLEL_MAX, 8);
    let skript = Skript {
        haengen: true,
        ..Skript::antwortet(vec![haltende_antwort()])
    };
    let w = Wegwerf::neu("grenze-1");
    let d = dienst(
        &w,
        "http://127.0.0.1:9/v1",
        MODELL,
        SCHLUESSEL,
        Box::new(skript.clone()),
    );
    let (fertig, enden) = mpsc::channel();
    let mut harnesse: Vec<UnixStream> = (0..PARALLEL_MAX)
        .map(|nr| gehalten(&d, nr, &fertig))
        .collect();
    assert_eq!(skript.verbunden.load(Ordering::SeqCst), 8);

    let neunte = ueber_der_grenze(&d);
    assert_eq!(neunte.status, 429);
    assert!(enthaelt(&neunte.koerper, b"mw.ausgelastet"), "{neunte:?}");
    assert_eq!(
        skript.verbunden.load(Ordering::SeqCst),
        8,
        "the ninth request reached the target"
    );
    assert_eq!(ausgelastet(&w).len(), 1);

    // the gate of one held request opens: its answer breaks off, its place is free
    let tor = Arc::clone(&skript.haenger.lock().expect("lock")[0]);
    *tor.0.lock().expect("lock") = true;
    tor.1.notify_all();
    enden
        .recv_timeout(ENDE_FRIST)
        .expect("the released request ends");
    harnesse.push(gehalten(&d, PARALLEL_MAX, &fertig));
    assert_eq!(
        skript.verbunden.load(Ordering::SeqCst),
        9,
        "a freed place takes a new request"
    );
    let wieder = ueber_der_grenze(&d);
    assert_eq!(wieder.status, 429, "eight are in work again");
    assert_eq!(skript.verbunden.load(Ordering::SeqCst), 9);
    assert_eq!(ausgelastet(&w).len(), 2);

    skript.alle_freigeben();
    for _ in 0..PARALLEL_MAX {
        enden
            .recv_timeout(ENDE_FRIST)
            .expect("every held request ends");
    }
    drop(harnesse);
    assert_eq!(zeilen(&w.protokoll()).len(), 9 + 2);
}

/// A throw-away key of a CA.
fn schluessel_ec() -> PKey<Private> {
    let gruppe = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
    PKey::from_ec_key(EcKey::generate(&gruppe).expect("key")).expect("pkey")
}

/// A throw-away CA for `hosts` with the properties of section 12 (a copy of `ca_bauen` in `tests/kopf.rs` for the form
/// that passes the start check: path length 0, 24 hours, name constraints).
#[allow(
    deprecated,
    reason = "X509Extension::new_nid is the way the openssl crate writes name constraints"
)]
fn ca_bauen(hosts: &[&str]) -> (PKey<Private>, X509) {
    let k = schluessel_ec();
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
    // one reading of the clock for both ends (see `ca_bauen` in `tests/kopf.rs`)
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

/// The tunnel service of mode 2 with the target list of the cases (`faelle/kopf-ziele.json`, case `vorfuehrung`), the
/// stand-in of the holder answering every request with 200 and `{}`, and the request of the case `github_user` of
/// `faelle/kopf-anfragen.json` (a bound target: the request goes to the holder as one line).
struct Tunnelbau {
    w: Wegwerf,
    dienst: Arc<dyn Server>,
    ca: X509,
    host: String,
    port: u16,
    anfrage: Vec<u8>,
    halter: Halterattrappe,
}

/// One open tunnel: the TLS stream of the harness and the end of the thread of its service.
struct Offen {
    tls: SslStream<UnixStream>,
    ende: mpsc::Receiver<()>,
}

impl Tunnelbau {
    fn neu() -> Self {
        let w = Wegwerf::neu("grenze-2");
        let liste_text = text(&fall_datei("kopf-ziele.json")["faelle"][0]["text"]).to_owned();
        let liste = zielliste::lies(liste_text.as_bytes()).expect("valid list");
        let fall = fall_datei("kopf-anfragen.json")["faelle"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|f| f["name"] == "github_user")
            .expect("case github_user")
            .clone();
        let ziel = liste
            .ziele
            .iter()
            .find(|z| z.name == text(&fall["ziel"]))
            .expect("target of the case");
        assert!(ziel.gebunden(), "the case goes to the holder");
        let (host, port) = (ziel.host.clone(), ziel.port);
        let hosts: Vec<&str> = liste.ziele.iter().map(|z| z.host.as_str()).collect();
        let (k, z) = ca_bauen(&hosts);
        let kp = datei_0600(&w, "ca.key", &k.private_key_to_pem_pkcs8().expect("pem"));
        let zp = datei_0600(&w, "ca.crt", &z.to_pem().expect("pem"));
        let uid = rustix::process::getuid().as_raw();
        let ca = Ca::pruefe(&kp, &zp, uid, &hosts).expect("the CA passes the start check");
        let verbinder = liste
            .ziele
            .iter()
            .map(|_| Some(Box::new(Skript::ok()) as Box<dyn modellweg::ziel::Verbinder>))
            .collect();
        let halter = Halterattrappe::neu(
            &w,
            vec![
                r#"{"art":"beginn","fassung":1,"id":<ID>,"kopf":{"content-type":"application/json"},"status":200}"#.to_owned(),
                format!(
                    r#"{{"art":"teil","daten_b64":"{}","fassung":1,"id":<ID>}}"#,
                    modellweg::b64::kodieren(b"{}")
                ),
                r#"{"art":"ende","fassung":1,"id":<ID>,"ok":true}"#.to_owned(),
            ],
        );
        let tunnel = Tunnel::neu(
            liste.clone(),
            ca,
            verbinder,
            "s-1".to_owned(),
            "cloud-beispiel".to_owned(),
            w.protokoll(),
            None,
            false,
            uid,
            halter.pfad(),
            Betrieb::neu(Box::new(|| ZEIT)),
        );
        Self {
            dienst: Arc::new(tunnel),
            ca: z,
            host,
            port,
            anfrage: latin1(text(&fall["anfrage"])),
            halter,
            w,
        }
    }

    /// A connection of the harness with its CONNECT; returns the stream, the answer to the CONNECT (up to its empty line,
    /// or whole for a refusal) and the end of the thread of the service.
    fn connect(&self) -> (UnixStream, Vec<u8>, mpsc::Receiver<()>) {
        let (mut h, modellweg) = UnixStream::pair().expect("pair");
        h.set_read_timeout(Some(KOPF_FRIST)).expect("timeout");
        let (d, (fertig, ende)) = (Arc::clone(&self.dienst), mpsc::channel());
        std::thread::spawn(move || {
            d.bediene(modellweg);
            let _ = fertig.send(());
        });
        h.write_all(format!("CONNECT {}:{} HTTP/1.1\r\n\r\n", self.host, self.port).as_bytes())
            .expect("send");
        let mut antwort = kopf_lesen(&mut h);
        if !antwort.starts_with(b"HTTP/1.1 200 ") {
            let _ = h.read_to_end(&mut antwort);
        }
        (h, antwort, ende)
    }

    /// A tunnel with one answered request in it; it stays open (and holds its place) until the stream is dropped.
    fn offen(&self, nr: usize) -> Offen {
        let (h, antwort, ende) = self.connect();
        assert!(
            antwort.starts_with(b"HTTP/1.1 200 "),
            "tunnel {nr}: {:?}",
            String::from_utf8_lossy(&antwort)
        );
        h.set_read_timeout(Some(TUNNEL_FRIST)).expect("timeout");
        let mut b = SslConnector::builder(SslMethod::tls_client()).expect("connector");
        b.cert_store_mut()
            .add_cert(self.ca.clone())
            .expect("trust the CA");
        b.set_alpn_protos(b"\x08http/1.1").expect("alpn");
        let mut tls = b
            .build()
            .connect(&self.host, h)
            .unwrap_or_else(|e| panic!("tunnel {nr}: tls {e}"));
        tls.write_all(&self.anfrage).expect("send");
        let kopf = kopf_lesen(&mut tls);
        assert!(
            kopf.starts_with(b"HTTP/1.1 200 "),
            "tunnel {nr}: {:?}",
            String::from_utf8_lossy(&kopf)
        );
        koerper_lesen(&mut tls, &kopf);
        Offen { tls, ende }
    }

    /// The requests the stand-in of the holder got (one line `modell.aufruf` per request).
    fn am_halter(&self) -> usize {
        self.halter
            .empfangen()
            .iter()
            .filter(|z| z.contains("\"op\":\"modell.aufruf\""))
            .count()
    }
}

/// The body of an answer in the tunnel by its framing (`content-length` or chunked), without reading past it: the tunnel
/// stays open after it.
fn koerper_lesen<R: Read>(r: &mut R, kopf: &[u8]) {
    let kopf = String::from_utf8_lossy(kopf).to_ascii_lowercase();
    let mut b = [0u8; 1];
    if let Some(n) = kopf
        .lines()
        .find_map(|z| z.strip_prefix("content-length: "))
    {
        let n: usize = n.trim().parse().expect("length");
        let mut koerper = vec![0u8; n];
        r.read_exact(&mut koerper).expect("body");
    } else {
        assert!(
            kopf.contains("transfer-encoding: chunked"),
            "an answer without framing: {kopf:?}"
        );
        let mut roh = Vec::new();
        while !roh.ends_with(b"0\r\n\r\n") {
            r.read_exact(&mut b).expect("chunked body");
            roh.push(b[0]);
        }
    }
}

/// Mode 2: 32 tunnels are open, each with one answered request at the holder; the 33rd CONNECT gets 429 `mw.ausgelastet`
/// at once and nothing reaches the holder. When one tunnel closes, a new one opens and its request reaches the holder.
#[test]
fn mode_2_holds_at_most_32_tunnels_open() {
    assert_eq!(TUNNEL_MAX, 32);
    let a = Tunnelbau::neu();
    let mut offen: Vec<Offen> = (0..TUNNEL_MAX).map(|nr| a.offen(nr)).collect();
    assert_eq!(a.am_halter(), 32);

    let (h, antwort, ende) = a.connect();
    let roh = String::from_utf8_lossy(&antwort).into_owned();
    assert!(roh.starts_with("HTTP/1.1 429 "), "{roh:?}");
    assert!(roh.contains("\"code\":\"mw.ausgelastet\""), "{roh:?}");
    drop(h);
    ende.recv_timeout(ENDE_FRIST)
        .expect("the refused CONNECT ends");
    assert_eq!(a.am_halter(), 32, "the 33rd tunnel reached the holder");
    let abgelehnt: Vec<Value> = zeilen(&a.w.protokoll())
        .into_iter()
        .filter(|z| z["grund"] == "mw.ausgelastet")
        .collect();
    assert_eq!(abgelehnt.len(), 1);

    let erster = offen.remove(0);
    drop(erster.tls);
    erster
        .ende
        .recv_timeout(ENDE_FRIST)
        .expect("a closed tunnel ends");
    offen.push(a.offen(TUNNEL_MAX));
    assert_eq!(a.am_halter(), 33, "a freed place takes a new tunnel");

    for o in offen {
        drop(o.tls);
        o.ende.recv_timeout(ENDE_FRIST).expect("every tunnel ends");
    }
}

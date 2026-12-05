//! The exit of mode 2 under Windows (contract 8, section 17a.10), run under Linux: the real tunnel with the certificate of the
//! run at `CONNECT` and the way over the service part, against a stand-in of the service part on the Unix socket of `peerkanal`
//! (the same client code as on the pipe, only the place differs). The harness side is a TLS client over a socket pair; the
//! throw-away CA exists only in this test. Also every row of the table "Was der Ausgang daraus macht" of
//! `faelle/dienstteil.json` and step 3 of the start (`schluessel.vorhanden` over the service part).
//!
//! Only the connection to `\\.\pipe\wb-modellweg` with the owner SID, the reading of the files with `winsys` and the session
//! port are Windows; they run in the VM block.
#![cfg(target_os = "linux")]

mod gemeinsam;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gemeinsam::{SCHEIN, Wegwerf, fall_datei, paar, schein, text, zeilen};
use modellweg::anlauf::Startfehler;
use modellweg::betrieb::{Betrieb, Server};
use modellweg::betriebsart::kopf_einsetzen::weg::{
    self, Ausgang, Halterweg, Leitung, Pipeweg, Sitzungsangaben, Verbinden,
};
use modellweg::betriebsart::kopf_einsetzen::{self, ablehnung};
use modellweg::betriebsart::zielliste;
use modellweg::ca::Ca;
use modellweg::dienstteil::client::{self, Lage};
use modellweg::tunnel::{Sitzungsdaten, Tunnel};
use openssl::asn1::Asn1Time;
use openssl::bn::BigNum;
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::ssl::{SslConnector, SslMethod, SslStream};
use openssl::x509::extension::BasicConstraints;
use openssl::x509::{X509, X509Extension, X509NameBuilder};
use peerkanal::{
    Annahme, ClientVorgabe, Erlaubnis, Erwartet, Kennung, Server as PkServer, ServerVorgabe,
    SocketModus, UnixOrt,
};
use serde_json::{Value, json};

const ZEIT: i64 = 1_795_190_400_000;
const LESEFRIST: Duration = Duration::from_secs(5);
const OK_SITZUNG: &str = r#"{"art":"antwort","fassung":1,"id":0,"ok":true}"#;

// --- the throw-away CA -----------------------------------------------------------------------------------------------------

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

// --- the stand-in of the service part --------------------------------------------------------------------------------------

/// What the stand-in does on one connection.
#[derive(Clone)]
enum Plan {
    /// After the hello it closes without a byte (the limit per person).
    ZuOhneByte,
    /// It answers the session line with this line; after the ok it reads one request and answers these lines (`<ID>` is the
    /// `id` of the request), then it closes.
    Sitzung(String, Vec<String>),
    /// It answers the session line with ok and then sends nothing.
    Stumm,
    /// A course of its own on the accepted connection.
    Roh(Arc<dyn Fn(&mut peerkanal::Verbindung) + Send + Sync>),
}

/// A stand-in of the service part: a server of `peerkanal` in its own folder (0700), one plan per connection in order; it
/// keeps every line it read.
struct Dienstteil {
    ordner: PathBuf,
    empfangen: Arc<Mutex<Vec<String>>>,
    _faden: std::thread::JoinHandle<()>,
}

fn uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn eigener_ordner(name: &str) -> PathBuf {
    let ordner = std::env::temp_dir().join(format!("mw-aus-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("0700");
    ordner
}

fn zeile_lesen(c: &mut peerkanal::Verbindung) -> Option<String> {
    let mut z = Vec::new();
    let mut b = [0_u8; 1];
    loop {
        match c.read(&mut b) {
            Ok(1) if b[0] == b'\n' => return String::from_utf8(z).ok(),
            Ok(1) => z.push(b[0]),
            _ => return None,
        }
    }
}

impl Dienstteil {
    fn neu(name: &str, plaene: Vec<Plan>) -> Self {
        let ordner = eigener_ordner(name);
        let mut v = ServerVorgabe::neu(
            Kennung::neu("wb-modellweg").expect("name"),
            vec![Erlaubnis::Unix {
                uid: uid(),
                gid: None,
            }],
            4,
        );
        v.unix = Some(UnixOrt {
            ordner: ordner.clone(),
            modus: SocketModus::M0600,
        });
        let server = PkServer::anlegen(v).expect("server");
        let empfangen = Arc::new(Mutex::new(Vec::new()));
        let e = Arc::clone(&empfangen);
        let faden = std::thread::spawn(move || {
            for plan in plaene {
                let v = loop {
                    if let Ok(Annahme::Vorlaeufig(v)) = server.annehmen() {
                        break v;
                    }
                };
                let Ok(mut c) = v.bestaetigen() else { continue };
                let merke = |z: &str| {
                    e.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(z.to_owned());
                };
                match plan {
                    Plan::ZuOhneByte => drop(c),
                    Plan::Roh(ablauf) => ablauf(&mut c),
                    Plan::Stumm => {
                        if let Some(z) = zeile_lesen(&mut c) {
                            merke(&z);
                        }
                        let _ = c.write_all(format!("{OK_SITZUNG}\n").as_bytes());
                        if let Some(z) = zeile_lesen(&mut c) {
                            merke(&z);
                        }
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                    Plan::Sitzung(antwort, zeilen) => {
                        let Some(z) = zeile_lesen(&mut c) else {
                            continue;
                        };
                        merke(&z);
                        let _ = c.write_all(format!("{antwort}\n").as_bytes());
                        if antwort != OK_SITZUNG {
                            continue;
                        }
                        let Some(anfrage) = zeile_lesen(&mut c) else {
                            continue;
                        };
                        merke(&anfrage);
                        let id = serde_json::from_str::<Value>(&anfrage)
                            .map(|v| v["id"].to_string())
                            .unwrap_or_default();
                        for z in zeilen {
                            let _ = c.write_all(format!("{}\n", z.replace("<ID>", &id)).as_bytes());
                        }
                    }
                }
            }
        });
        Self {
            ordner,
            empfangen,
            _faden: faden,
        }
    }

    fn verbinden(&self) -> Verbinden {
        verbinden_nach(self.ordner.clone(), uid())
    }

    fn empfangen(&self) -> Vec<String> {
        self.empfangen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The connection of the exit to a folder with the expected owner `uid`.
fn verbinden_nach(ordner: PathBuf, uid: u32) -> Verbinden {
    let vorgabe = ClientVorgabe {
        name: Kennung::neu("wb-modellweg").expect("name"),
        erwartet: Erwartet::Unix { uid },
        frist: Duration::from_secs(2),
        unix_ordner: Some(ordner),
    };
    Box::new(move || client::verbinden_mit(&vorgabe))
}

// --- the exit ----------------------------------------------------------------------------------------------------------------

fn vorfuehrung() -> String {
    let f = fall_datei("kopf-ziele.json");
    text(&f["faelle"][0]["text"]).to_owned()
}

fn angaben(w: &Wegwerf, liste: &zielliste::Zielliste) -> Sitzungsangaben {
    Sitzungsangaben {
        pfad_voll: false,
        protokoll: w.protokoll().to_string_lossy().into_owned(),
        route: "cloud-beispiel".to_owned(),
        sitzung: "s-1".to_owned(),
        ziele: liste
            .ziele
            .iter()
            .filter_map(|z| z.halter_ziel.clone().map(|h| (h, z.name.clone())))
            .collect::<BTreeMap<_, _>>(),
    }
}

struct Ausgangsaufbau {
    w: Wegwerf,
    tunnel: Arc<Tunnel>,
    ca: X509,
}

fn ausgang(name: &str, verbinden: Verbinden) -> Ausgangsaufbau {
    let w = Wegwerf::neu(name);
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    let hosts: Vec<&str> = liste.ziele.iter().map(|z| z.host.as_str()).collect();
    let (k, z) = ca_bauen(&hosts);
    let ca = Ca::aus_inhalt(
        &k.private_key_to_pem_pkcs8().expect("pem"),
        &z.to_pem().expect("pem"),
        &hosts,
    )
    .expect("the CA passes the check");
    let weg = Pipeweg::neu(verbinden, &angaben(&w, &liste)).expect("way");
    let ohne_direkt = liste.ziele.iter().map(|_| None).collect();
    let tunnel = Tunnel::mit_weg(
        liste,
        ca,
        ohne_direkt,
        Sitzungsdaten {
            sitzung: "s-1".to_owned(),
            route: "cloud-beispiel".to_owned(),
            protokoll: w.protokoll(),
            probelauf: None,
            pfad_voll: false,
        },
        Box::new(weg),
        Some(schein()),
        Betrieb::neu(Box::new(|| ZEIT)),
    );
    Ausgangsaufbau {
        w,
        tunnel: Arc::new(tunnel),
        ca: z,
    }
}

fn b64(b: &[u8]) -> String {
    const Z: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::new();
    for g in b.chunks(3) {
        let n = (u32::from(g[0]) << 16)
            | (u32::from(*g.get(1).unwrap_or(&0)) << 8)
            | u32::from(*g.get(2).unwrap_or(&0));
        for i in 0..4_u32 {
            if usize::try_from(i).expect("small") <= g.len() {
                let stelle = usize::try_from((n >> (18 - 6 * i)) & 63).expect("small");
                aus.push(char::from(Z[stelle]));
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

fn connect_mit(host: &str, schein: Option<&str>) -> Vec<u8> {
    let anmeldung = schein
        .map(|s| {
            format!(
                "Proxy-Authorization: Basic {}\r\n",
                b64(format!("wb:{s}").as_bytes())
            )
        })
        .unwrap_or_default();
    format!("CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n{anmeldung}\r\n").into_bytes()
}

impl Ausgangsaufbau {
    fn verbinden(&self) -> (UnixStream, std::thread::JoinHandle<()>) {
        let (harness, modellweg) = paar();
        harness.set_read_timeout(Some(LESEFRIST)).expect("timeout");
        let d = Arc::clone(&self.tunnel);
        let faden = std::thread::spawn(move || d.bediene(modellweg));
        (harness, faden)
    }

    fn connect(h: &mut UnixStream, roh: &[u8]) -> Vec<u8> {
        h.write_all(roh).expect("send");
        let mut antwort = Vec::new();
        let mut b = [0u8; 1];
        while !antwort.ends_with(b"\r\n\r\n") {
            match h.read(&mut b) {
                Ok(1) => antwort.push(b[0]),
                _ => break,
            }
        }
        if !antwort.starts_with(b"HTTP/1.1 200 ") {
            let _ = h.read_to_end(&mut antwort);
        }
        antwort
    }

    fn tls(&self, h: UnixStream, host: &str) -> SslStream<UnixStream> {
        let mut b = SslConnector::builder(SslMethod::tls_client()).expect("connector");
        b.cert_store_mut()
            .add_cert(self.ca.clone())
            .expect("trust the CA");
        b.set_alpn_protos(b"\x08http/1.1").expect("alpn");
        b.build().connect(host, h).expect("handshake")
    }

    /// One `GET /copilot_internal/user` to the bound target `api.github.com`; returns the whole answer of the exit.
    fn anfrage(&self) -> Vec<u8> {
        let (mut h, faden) = self.verbinden();
        let a = Self::connect(&mut h, &connect_mit("api.github.com", Some(SCHEIN)));
        assert!(
            a.starts_with(b"HTTP/1.1 200 "),
            "{}",
            String::from_utf8_lossy(&a)
        );
        let mut tls = self.tls(h, "api.github.com");
        tls.write_all(
            b"GET /copilot_internal/user HTTP/1.1\r\nHost: api.github.com\r\nUser-Agent: t\r\n\r\n",
        )
        .expect("request");
        // up to the end of a chunked body, or to the end of the connection after a refusal
        let mut aus = Vec::new();
        let mut b = [0_u8; 4096];
        while !aus.ends_with(b"\r\n0\r\n\r\n") {
            match tls.read(&mut b) {
                Ok(0) | Err(_) => break,
                Ok(n) => aus.extend_from_slice(&b[..n]),
            }
        }
        drop(tls);
        faden.join().expect("service");
        aus
    }

    fn zeilen(&self) -> Vec<Value> {
        zeilen(&self.w.protokoll())
    }
}

fn status(antwort: &[u8]) -> u16 {
    std::str::from_utf8(&antwort[9..12])
        .expect("status")
        .parse()
        .expect("status")
}

fn feste_antwort(code: &str) -> Vec<u8> {
    kopf_einsetzen::antwort(code)
}

// --- the certificate at CONNECT ----------------------------------------------------------------------------------------------

/// Without the certificate, with another one or in another form: 403 with the fixed body of `mw.schein_falsch`, then the
/// connection closes; one line `abgelehnt` with `ziel`, `host` and `pfad` null; the service part is never asked, and the
/// certificate stands in no line.
#[test]
fn connect_without_the_certificate_is_403_and_one_line() {
    let d = Dienstteil::neu("schein", Vec::new());
    let a = ausgang("schein", d.verbinden());
    let falsch = "wbs_scheinscheinscheinscheinscheinscheinschein0";
    for roh in [
        connect_mit("api.github.com", None),
        connect_mit("api.github.com", Some(falsch)),
        b"CONNECT api.github.com:443 HTTP/1.1\r\nProxy-Authorization: Bearer x\r\n\r\n".to_vec(),
    ] {
        let (mut h, faden) = a.verbinden();
        let antwort = Ausgangsaufbau::connect(&mut h, &roh);
        assert_eq!(antwort, feste_antwort("mw.schein_falsch"));
        faden.join().expect("service");
    }
    let z = a.zeilen();
    assert_eq!(z.len(), 3);
    for l in &z {
        assert_eq!(
            (
                &l["ergebnis"],
                &l["grund"],
                &l["status"],
                &l["pfad"],
                &l["ziel"],
                &l["host"]
            ),
            (
                &json!("abgelehnt"),
                &json!("mw.schein_falsch"),
                &json!(403),
                &Value::Null,
                &Value::Null,
                &Value::Null
            )
        );
        assert!(!l.to_string().contains("scheinschein"));
    }
    assert_eq!(d.empfangen(), Vec::<String>::new());
    assert_eq!(ablehnung("mw.schein_falsch"), Some((403, "Schein falsch")));
}

/// With the certificate: the tunnel opens, the request goes to the service part as the session line and then
/// `modell.aufruf` without `konto`; the answer of the holder goes to the harness, and the exit writes one line. Neither the
/// certificate nor `Proxy-Authorization` reaches the service part.
#[test]
fn with_the_certificate_the_request_goes_over_the_service_part() {
    mit_frist(
        "with_the_certificate_the_request_goes_over_the_service_part",
        ueber_den_dienstteil,
    );
}

/// The time a test of the way may take; the whole file of tests takes about 2 s. A way that stops sending (a line never
/// sent) fails at this limit instead of waiting for the limit of the head of 600 s.
const TESTFRIST: Duration = Duration::from_secs(15);

/// Runs `ablauf` in a thread of its own and waits at most [`TESTFRIST`] for its end. A panic of `ablauf` comes back as it is;
/// no end within the limit fails the test with its name.
fn mit_frist(name: &str, ablauf: fn()) {
    let (fertig, ende) = std::sync::mpsc::channel::<()>();
    let faden = std::thread::spawn(move || {
        ablauf();
        let _ = fertig.send(());
    });
    match ende.recv_timeout(TESTFRIST) {
        Ok(()) => {
            faden.join().expect("thread of the test");
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            if let Err(grund) = faden.join() {
                std::panic::resume_unwind(grund);
            }
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("{name}: no end within {TESTFRIST:?}");
        }
    }
}

fn ueber_den_dienstteil() {
    let d = Dienstteil::neu(
        "gut",
        vec![Plan::Sitzung(
            OK_SITZUNG.to_owned(),
            vec![
                r#"{"art":"beginn","fassung":1,"id":<ID>,"kopf":{"content-type":"application/json"},"status":200}"#.to_owned(),
                r#"{"art":"teil","daten_b64":"e30=","fassung":1,"id":<ID>}"#.to_owned(),
                r#"{"art":"ende","fassung":1,"id":<ID>,"ok":true}"#.to_owned(),
            ],
        )],
    );
    let a = ausgang("gut", d.verbinden());
    let antwort = a.anfrage();
    assert_eq!(
        status(&antwort),
        200,
        "{}",
        String::from_utf8_lossy(&antwort)
    );
    assert!(antwort.ends_with(b"2\r\n{}\r\n0\r\n\r\n"));
    let e = d.empfangen();
    assert_eq!(e.len(), 2, "{e:?}");
    // The session line in its closed form. The reader of the service part takes only a Windows path for `protokoll`; the
    // byte form with such a path is pinned in the unit tests of `weg`, here the folder of the test stands in it.
    let sitz: Value = serde_json::from_str(&e[0]).expect("session line");
    let schluessel: Vec<&str> = sitz
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        schluessel,
        [
            "fassung",
            "id",
            "op",
            "pfad_voll",
            "protokoll",
            "route",
            "sitzung",
            "ziele"
        ]
    );
    assert_eq!(
        (
            &sitz["op"],
            &sitz["fassung"],
            &sitz["id"],
            &sitz["sitzung"],
            &sitz["route"]
        ),
        (
            &json!("dienstteil.sitzung"),
            &json!(1),
            &json!(0),
            &json!("s-1"),
            &json!("cloud-beispiel")
        )
    );
    assert_eq!(sitz["ziele"]["api.github.com"], json!("github-api"));
    let aufruf: Value = serde_json::from_str(&e[1]).expect("request");
    assert_eq!(
        (
            &aufruf["op"],
            &aufruf["ziel"],
            &aufruf["pfad"],
            &aufruf["methode"]
        ),
        (
            &json!("modell.aufruf"),
            &json!("api.github.com"),
            &json!("/copilot_internal/user"),
            &json!("GET")
        )
    );
    assert!(aufruf.get("konto").is_none());
    for z in &e {
        assert!(
            !z.contains("scheinschein") && !z.to_ascii_lowercase().contains("proxy-authorization")
        );
    }
    let z = a.zeilen();
    assert_eq!(z.len(), 1);
    assert_eq!(
        (
            &z[0]["ergebnis"],
            &z[0]["status"],
            &z[0]["ziel"],
            &z[0]["kopf"]
        ),
        (
            &json!("weitergereicht"),
            &json!(200),
            &json!("github-api"),
            &json!("halter")
        )
    );
}

/// The outcomes of the way in operation (17a.10, point 5): status and fixed body to the harness, and a line only where the
/// exit writes it.
#[test]
fn every_outcome_of_the_way_in_operation() {
    mit_frist("every_outcome_of_the_way_in_operation", jeder_ausgang);
}

fn jeder_ausgang() {
    let fehler = |c: &str, id: &str| {
        format!(r#"{{"art":"antwort","code":"{c}","fassung":1,"grund":"x","id":{id},"ok":false}}"#)
    };
    // (name, plan, code to the harness, does the exit write a line)
    let faelle: Vec<(&str, Option<Plan>, &str, bool)> = vec![
        ("zu", Some(Plan::ZuOhneByte), "mw.ausgelastet", true),
        ("fehlt", None, "mw.dienstteil_fehler", true),
        (
            "sitzung",
            Some(Plan::Sitzung(fehler("mw.teile_weichen_ab", "0"), vec![])),
            "mw.teile_weichen_ab",
            true,
        ),
        (
            "fremd",
            Some(Plan::Sitzung(fehler("mw.protokoll_fremd", "0"), vec![])),
            "mw.protokoll_fremd",
            true,
        ),
        (
            "intern",
            Some(Plan::Sitzung(fehler("mw.intern", "null"), vec![])),
            "mw.dienstteil_fehler",
            true,
        ),
        (
            "b2",
            Some(Plan::Sitzung(OK_SITZUNG.to_owned(), vec![fehler("mw.teile_weichen_ab", "<ID>")])),
            "mw.teile_weichen_ab",
            false,
        ),
        (
            "kette",
            Some(Plan::Sitzung(OK_SITZUNG.to_owned(), vec![fehler("mw.protokoll_fehlt", "<ID>")])),
            "mw.protokoll_fehlt",
            false,
        ),
        (
            "halterfehler",
            Some(Plan::Sitzung(OK_SITZUNG.to_owned(), vec![fehler("mw.halter_fehler", "<ID>")])),
            "mw.halter_fehler",
            false,
        ),
        (
            "halterfrist",
            Some(Plan::Sitzung(OK_SITZUNG.to_owned(), vec![fehler("mw.halter_frist", "<ID>")])),
            "mw.halter_frist",
            false,
        ),
        (
            "halterkein",
            Some(Plan::Sitzung(
                OK_SITZUNG.to_owned(),
                vec![r#"{"art":"antwort","code":"halter.kein_schluessel","fassung":1,"id":<ID>,"ok":false}"#.to_owned()],
            )),
            "mw.halter_kein_schluessel",
            false,
        ),
        (
            "kaputt",
            Some(Plan::Sitzung(OK_SITZUNG.to_owned(), vec!["kaputt".to_owned()])),
            "mw.dienstteil_fehler",
            true,
        ),
        (
            "abriss",
            Some(Plan::Sitzung(OK_SITZUNG.to_owned(), vec![])),
            "mw.dienstteil_fehler",
            true,
        ),
    ];
    for (name, plan, code, zeile) in faelle {
        let d = Dienstteil::neu(name, plan.into_iter().collect());
        let verbinden = if name == "fehlt" {
            verbinden_nach(eigener_ordner("leer"), uid())
        } else {
            d.verbinden()
        };
        let a = ausgang(name, verbinden);
        let antwort = a.anfrage();
        let soll = feste_antwort(code);
        assert_eq!(
            String::from_utf8_lossy(&antwort),
            String::from_utf8_lossy(&soll),
            "{name}"
        );
        let z = a.zeilen();
        if zeile {
            assert_eq!(z.len(), 1, "{name}");
            assert_eq!(
                (&z[0]["grund"], &z[0]["status"], &z[0]["ziel"]),
                (&json!(code), &json!(status(&soll)), &json!("github-api")),
                "{name}"
            );
        } else {
            assert!(z.is_empty(), "{name}: {z:?}");
        }
    }
}

/// A wrong owner of the pipe: 502 `mw.dienstteil_fehler`, the exit writes the line, and no byte went to the stand-in.
#[test]
fn a_wrong_owner_is_refused_before_a_byte() {
    let d = Dienstteil::neu("besitzer", vec![Plan::ZuOhneByte]);
    let a = ausgang(
        "besitzer",
        verbinden_nach(d.ordner.clone(), uid().wrapping_add(1)),
    );
    assert_eq!(a.anfrage(), feste_antwort("mw.dienstteil_fehler"));
    assert_eq!(d.empfangen(), Vec::<String>::new());
    assert_eq!(a.zeilen().len(), 1);
}

/// A refusal of the peer at the entrance: one line `abgelehnt` 403 with the code; any other code writes nothing.
#[test]
fn a_refusal_of_the_peer_writes_one_line() {
    let d = Dienstteil::neu("peer", Vec::new());
    let a = ausgang("peer", d.verbinden());
    for c in ["mw.peer_fremde_sitzung", "mw.peer_frist", "mw.peer_fehler"] {
        a.tunnel.abweisen_eingang(c);
    }
    a.tunnel.abweisen_eingang("mw.schein_falsch");
    a.tunnel.abweisen_eingang("mw.ausgelastet");
    let z = a.zeilen();
    assert_eq!(z.len(), 3);
    for (l, c) in z
        .iter()
        .zip(["mw.peer_fremde_sitzung", "mw.peer_frist", "mw.peer_fehler"])
    {
        assert_eq!(
            (
                &l["ergebnis"],
                &l["grund"],
                &l["status"],
                &l["ziel"],
                &l["pfad"]
            ),
            (
                &json!("abgelehnt"),
                &json!(c),
                &json!(403),
                &Value::Null,
                &Value::Null
            )
        );
    }
}

// --- step 3 of the start ---------------------------------------------------------------------------------------------------

/// Step 3 over the service part: per bound target its own connection with the session line and `schluessel.vorhanden`; only
/// `true` for every target lets the start go on, every other answer ends it with the exit and code of 17a.10, point 2.
#[test]
fn step_3_over_the_service_part() {
    let ja = r#"{"art":"antwort","fassung":1,"id":<ID>,"ok":true,"vorhanden":true}"#.to_owned();
    let nein = r#"{"art":"antwort","fassung":1,"id":<ID>,"ok":true,"vorhanden":false}"#.to_owned();
    let vertreter =
        r#"{"art":"antwort","code":"halter.vertreter","fassung":1,"id":<ID>,"ok":false}"#
            .to_owned();
    let w = Wegwerf::neu("schritt3");
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    let ang = angaben(&w, &liste);
    let ziele: Vec<&str> = ang.ziele.keys().map(String::as_str).collect();
    assert_eq!(ziele.len(), 3);
    let bis = || Instant::now() + Duration::from_secs(5);
    let sitzung = |zeilen: Vec<String>| Plan::Sitzung(OK_SITZUNG.to_owned(), zeilen);

    let d = Dienstteil::neu("s3-gut", vec![sitzung(vec![ja.clone()]); 3]);
    let weg = Pipeweg::neu(d.verbinden(), &ang).expect("way");
    assert_eq!(weg::schluessel_da(&weg, &ziele, bis()), Ok(()));
    let e = d.empfangen();
    assert_eq!(e.len(), 6);
    for (i, ziel) in ziele.iter().enumerate() {
        let r: Value = serde_json::from_str(&e[2 * i + 1]).expect("line");
        assert_eq!(
            r,
            json!({"fassung": 1, "id": 1, "op": "schluessel.vorhanden", "ziel": ziel})
        );
    }

    let ende = |plaene: Vec<Plan>, name: &str| {
        let d = Dienstteil::neu(name, plaene);
        let weg = Pipeweg::neu(d.verbinden(), &ang).expect("way");
        let a = weg::schluessel_da(&weg, &ziele, bis()).expect_err(name);
        (a.exit, a.code, a.halter_code)
    };
    assert_eq!(
        ende(
            vec![sitzung(vec![ja.clone()]), sitzung(vec![nein])],
            "s3-nein"
        ),
        (78, "mw.halter_kein_schluessel", None)
    );
    assert_eq!(
        ende(vec![sitzung(vec![vertreter])], "s3-vertreter"),
        (
            78,
            "mw.halter_kein_schluessel",
            Some("halter.vertreter".to_owned())
        )
    );
    assert_eq!(
        ende(vec![Plan::ZuOhneByte], "s3-zu"),
        (75, "mw.dienstteil_fehlt", None)
    );
    assert_eq!(
        ende(
            vec![Plan::Sitzung(
                r#"{"art":"antwort","code":"mw.protokoll_fremd","fassung":1,"grund":"x","id":0,"ok":false}"#.to_owned(),
                vec![]
            )],
            "s3-fremd"
        ),
        (78, "mw.protokoll_fremd", None)
    );
    // no answer within the time of step 3: 75 `mw.halter_frist`
    let d = Dienstteil::neu("s3-stumm", vec![Plan::Stumm]);
    let weg = Pipeweg::neu(d.verbinden(), &ang).expect("way");
    let a = weg::schluessel_da(&weg, &ziele, Instant::now() + Duration::from_millis(400))
        .expect_err("silent");
    assert_eq!((a.exit, a.code), (75, "mw.halter_frist"));
    // no service part
    let weg = Pipeweg::neu(verbinden_nach(eigener_ordner("s3-leer"), uid()), &ang).expect("way");
    let a = weg::schluessel_da(&weg, &ziele, bis()).expect_err("missing");
    assert_eq!((a.exit, a.code), (75, "mw.dienstteil_fehlt"));
    // a passed time ends before any connection
    let a = weg::schluessel_da(&weg, &ziele, Instant::now()).expect_err("passed");
    assert_eq!((a.exit, a.code), (75, "mw.halter_frist"));
    // no bound target: nothing to ask
    assert_eq!(weg::schluessel_da(&weg, &[], Instant::now()), Ok(()));
}

// --- the table of faelle/dienstteil.json -------------------------------------------------------------------------------------

fn lage(name: &str) -> Lage {
    match name {
        "geschlossen_ohne_byte" => Lage::GeschlossenOhneByte,
        "pipe_besetzt" => Lage::PipeBesetzt,
        "pipe_fehlt" => Lage::PipeFehlt,
        "besitzer_falsch" => Lage::BesitzerFalsch,
        "sitzung_abgelehnt" => Lage::SitzungAbgelehnt,
        "protokoll_fremd" => Lage::ProtokollFremd,
        "anfrage_abgelehnt" => Lage::AnfrageAbgelehnt,
        "protokoll_fehlt" => Lage::ProtokollFehlt,
        "halter_code_vor_beginn" => Lage::HalterCodeVorBeginn,
        "halter_code_nach_beginn" => Lage::HalterCodeNachBeginn,
        "halter_fehlt" => Lage::HalterFehlt,
        "halter_unecht" => Lage::HalterUnecht,
        "halter_fehler" => Lage::HalterFehler,
        "halter_frist" => Lage::HalterFrist,
        "frist_ausgang" => Lage::FristAusgang,
        "intern" => Lage::Intern,
        "abriss" => Lage::Abriss,
        n => panic!("unknown row {n}"),
    }
}

/// Every row of `abbildung` as the exit applies it: the exit and code of the start, the status and fixed body to the harness
/// (from the own table of answers) and who writes the line. A row with status 0 goes after section 5.1 for a code of the
/// holder: `halter.kein_schluessel` gives 503, any other 502; before `beginn` the service part writes the line.
#[test]
fn every_row_of_the_mapping_of_the_service_part() {
    let fall = fall_datei("dienstteil.json");
    let zeilen = fall["abbildung"].as_array().expect("abbildung");
    assert_eq!(zeilen.len(), 17);
    let d = Dienstteil::neu("abbildung", Vec::new());
    let wegwerf = Wegwerf::neu("abbildung");
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    let weg = Pipeweg::neu(d.verbinden(), &angaben(&wegwerf, &liste)).expect("way");
    for z in zeilen {
        let name = text(&z["name"]);
        let l = lage(name);
        if let Some(s) = z["start"].as_object() {
            let (exit, code) = weg::beim_start(l);
            assert_eq!(Some(i64::from(exit)), s["exit"].as_i64(), "{name}");
            if text(&s["code"]).starts_with("mw.") {
                assert_eq!(code, text(&s["code"]), "{name}");
            }
        }
        let Some(b) = z["betrieb"].as_object() else {
            continue;
        };
        let soll_zeile = text(&b["zeile"]) == "ausgang";
        if b["status"] == json!(0) {
            for (halter, code, st) in [
                ("halter.kein_schluessel", "mw.halter_kein_schluessel", 503),
                ("halter.ziel_komprimiert", "mw.antwort_komprimiert", 502),
                ("halter.peer", "mw.halter_fehler", 502),
            ] {
                if name == "halter_code_vor_beginn" {
                    let a = weg.vor_beginn(halter);
                    assert_eq!(
                        a,
                        Ausgang {
                            code,
                            zeile: soll_zeile
                        },
                        "{name} {halter}"
                    );
                    assert_eq!(ablehnung(code).map(|x| x.0), Some(st), "{name} {halter}");
                }
            }
            continue;
        }
        let a = weg::im_betrieb(l);
        assert_eq!(a.code, text(&b["code"]), "{name}");
        assert_eq!(a.zeile, soll_zeile, "{name}");
        assert_eq!(
            ablehnung(a.code).map(|x| i64::from(x.0)),
            b["status"].as_i64(),
            "{name}"
        );
    }
    // an own code of the service part before `beginn` goes after its row
    assert_eq!(
        weg.vor_beginn("mw.teile_weichen_ab"),
        Ausgang {
            code: "mw.teile_weichen_ab",
            zeile: false
        }
    );
    assert_eq!(
        weg.vor_beginn("mw.irgendwas"),
        Ausgang::eigen("mw.dienstteil_fehler")
    );
}

// --- the connection to the service part ------------------------------------------------------------------------------------

/// The way of a test: the session line of the demonstration list to the stand-in `d`.
fn pipeweg(d: &Dienstteil, w: &Wegwerf) -> Pipeweg {
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    Pipeweg::neu(d.verbinden(), &angaben(w, &liste)).expect("way")
}

/// The answer to the session line (17a.10, point 5): a close without a byte is the limit per person, a close after a part of
/// a line is a break. A close while the session line still waits unread is a close without a byte as well: the system may
/// then report a reset instead of the end of the stream.
#[test]
fn the_session_ends_without_a_byte_or_after_a_part_of_a_line() {
    let d = Dienstteil::neu(
        "teil",
        vec![
            Plan::Roh(Arc::new(|c: &mut peerkanal::Verbindung| {
                let _ = zeile_lesen(c);
            })),
            Plan::Roh(Arc::new(|_: &mut peerkanal::Verbindung| {
                std::thread::sleep(Duration::from_millis(300));
            })),
            Plan::Roh(Arc::new(|c: &mut peerkanal::Verbindung| {
                let _ = zeile_lesen(c);
                let _ = c.write_all(br#"{"art":"#);
            })),
        ],
    );
    let w = Wegwerf::neu("teil");
    let weg = pipeweg(&d, &w);
    let frist = Duration::from_secs(2);
    assert_eq!(weg.sitzung(frist).err(), Some(Lage::GeschlossenOhneByte));
    assert_eq!(weg.sitzung(frist).err(), Some(Lage::GeschlossenOhneByte));
    assert_eq!(weg.sitzung(frist).err(), Some(Lage::Abriss));
}

/// A line above `halter::ZEILE_MAX` ends the read at once as a break; a line of exactly that length still waits for its end
/// (here until the limit).
#[test]
fn a_line_above_the_limit_ends_the_read_at_once() {
    let max = modellweg::halter::ZEILE_MAX;
    let d = Dienstteil::neu(
        "lang",
        vec![
            Plan::Roh(Arc::new(move |c: &mut peerkanal::Verbindung| {
                let _ = zeile_lesen(c);
                let _ = c.write_all(&vec![b'a'; max + 1]);
                std::thread::sleep(Duration::from_millis(1500));
            })),
            Plan::Roh(Arc::new(move |c: &mut peerkanal::Verbindung| {
                let _ = zeile_lesen(c);
                let _ = c.write_all(&vec![b'a'; max]);
                std::thread::sleep(Duration::from_millis(1500));
            })),
        ],
    );
    let w = Wegwerf::neu("lang");
    let weg = pipeweg(&d, &w);
    let frist = Duration::from_millis(500);
    assert_eq!(weg.sitzung(frist).err(), Some(Lage::Abriss));
    assert_eq!(weg.sitzung(frist).err(), Some(Lage::FristAusgang));
}

/// After the session line the ids of the requests count up from 1, and each sent line reaches the service part (its echo
/// comes back within the limit).
#[test]
fn the_way_counts_its_requests_and_sends_each_line() {
    let d = Dienstteil::neu(
        "folge",
        vec![Plan::Roh(Arc::new(|c: &mut peerkanal::Verbindung| {
            let _ = zeile_lesen(c);
            let _ = c.write_all(format!("{OK_SITZUNG}\n").as_bytes());
            if let Some(z) = zeile_lesen(c) {
                let _ = c.write_all(format!("{z}\n").as_bytes());
            }
            std::thread::sleep(Duration::from_millis(500));
        }))],
    );
    let w = Wegwerf::neu("folge");
    let weg = pipeweg(&d, &w);
    let mut l = weg.sitzung(Duration::from_secs(2)).expect("session");
    assert_eq!((l.naechste_id(), l.naechste_id()), (1, 2));
    l.senden(r#"{"art":"ende","fassung":1,"id":1,"ok":true}"#)
        .expect("send");
    l.frist(Some(Duration::from_secs(2))).expect("limit");
    assert!(matches!(l.zeile_oder_nichts(), Ok(Some(_))));
}

// --- the steps of the start that every system shares -----------------------------------------------------------------------

/// The three session files of a test, by name: `ziele`, `schluessel` and `zertifikat`; a missing one is unreadable.
fn dateien(
    ziele: Option<&str>,
    schluessel: Option<Vec<u8>>,
    zertifikat: Option<Vec<u8>>,
) -> impl Fn(&Path) -> Option<Vec<u8>> {
    move |p: &Path| match p.to_str() {
        Some("ziele") => ziele.map(|t| t.as_bytes().to_vec()),
        Some("schluessel") => schluessel.clone(),
        Some("zertifikat") => zertifikat.clone(),
        _ => None,
    }
}

/// The PEM of key and certificate of a throw-away CA for `hosts`.
fn ca_pem(hosts: &[&str]) -> (Vec<u8>, Vec<u8>) {
    let (k, z) = ca_bauen(hosts);
    (
        k.private_key_to_pem_pkcs8().expect("pem"),
        z.to_pem().expect("pem"),
    )
}

/// Step 2 of the exit with every case of `faelle/kopf-ziele.json` that has its text: the exit and the line of the start, or
/// the list and the CA of a valid one.
#[test]
fn step_2_gives_the_code_of_every_case_of_the_list() {
    let faelle = fall_datei("kopf-ziele.json");
    let mut gelesen = 0;
    for fall in faelle["faelle"].as_array().expect("cases") {
        let Some(liste_text) = fall["text"].as_str() else {
            continue;
        };
        let name = text(&fall["name"]);
        let start = &fall["erwartet"]["start"];
        let hosts: Vec<&str> = fall["erwartet"]["ca_erlaubte_namen"]
            .as_array()
            .map(|namen| namen.iter().map(text).collect())
            .unwrap_or_default();
        let (schluessel, zertifikat) = ca_pem(if hosts.is_empty() {
            &["api.github.com"][..]
        } else {
            &hosts[..]
        });
        let ergebnis = kopf_einsetzen::ausgang::liste_und_ca(
            dateien(Some(liste_text), Some(schluessel), Some(zertifikat)),
            Path::new("ziele"),
            Path::new("schluessel"),
            Path::new("zertifikat"),
        );
        if let Some(exit) = start["exit"].as_u64() {
            let fehler = ergebnis
                .err()
                .unwrap_or_else(|| panic!("{name}: start refused"));
            assert_eq!(u64::from(fehler.exit()), exit, "{name}");
            assert_eq!(fehler.zeile(), text(&start["stderr"]), "{name}");
        } else {
            let (liste, _) = ergebnis.unwrap_or_else(|fehler| panic!("{name}: {fehler:?}"));
            assert_eq!(
                liste,
                zielliste::lies(liste_text.as_bytes()).expect("list"),
                "{name}"
            );
        }
        gelesen += 1;
    }
    assert!(gelesen > 30, "{gelesen} cases");
}

/// Step 2 of the exit with unreadable files or a CA for other hosts.
#[test]
fn step_2_refuses_an_unreadable_file_and_a_ca_for_other_hosts() {
    let t = vorfuehrung();
    let liste = zielliste::lies(t.as_bytes()).expect("list");
    let hosts: Vec<&str> = liste.ziele.iter().map(|z| z.host.as_str()).collect();
    let (k, z) = ca_pem(&hosts);
    let lauf = |l: &dyn Fn(&Path) -> Option<Vec<u8>>| {
        kopf_einsetzen::ausgang::liste_und_ca(
            l,
            Path::new("ziele"),
            Path::new("schluessel"),
            Path::new("zertifikat"),
        )
        .map(|(l, _)| l)
    };
    assert_eq!(
        lauf(&dateien(Some(&t), Some(k.clone()), Some(z.clone()))),
        Ok(liste)
    );
    assert_eq!(
        lauf(&dateien(None, Some(k.clone()), Some(z.clone()))),
        Err(Startfehler::ZieleUngueltig)
    );
    assert_eq!(
        lauf(&dateien(Some(&t), None, Some(z.clone()))),
        Err(Startfehler::CaUngueltig)
    );
    assert_eq!(
        lauf(&dateien(Some(&t), Some(k.clone()), None)),
        Err(Startfehler::CaUngueltig)
    );
    let (k2, z2) = ca_pem(&["anderer.example"]);
    assert_eq!(
        lauf(&dateien(Some(&t), Some(k2), Some(z2.clone()))),
        Err(Startfehler::CaUngueltig)
    );
    assert_eq!(
        lauf(&dateien(Some(&t), Some(k), Some(z2))),
        Err(Startfehler::CaUngueltig)
    );
}

/// Step 6 of the exit: no way for a bound target, a connector with its own TLS for each unbound one, in the order of the list;
/// no TLS is `mw.intern`.
#[test]
fn step_6_gives_a_way_only_to_an_unbound_target() {
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    let aufloeser = Arc::new(modellweg::ziel::system_aufloeser) as Arc<modellweg::ziel::Aufloeser>;
    let fristen = modellweg::ziel::FRISTEN;
    let tls_gebaut = std::sync::atomic::AtomicUsize::new(0);
    let wege = kopf_einsetzen::ausgang::ziel_wege(&liste, &aufloeser, fristen, || {
        tls_gebaut.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        modellweg::tls::SystemTls::neu()
            .ok()
            .map(|t| Box::new(t) as Box<dyn modellweg::tls::Tls>)
    })
    .unwrap_or_else(|e| panic!("{e:?}"));
    let art: Vec<bool> = wege.iter().map(Option::is_some).collect();
    assert_eq!(art, [false, false, false, true, true]);
    assert_eq!(tls_gebaut.into_inner(), 2);
    let ohne = kopf_einsetzen::ausgang::ziel_wege(&liste, &aufloeser, fristen, || None);
    assert_eq!(ohne.err(), Some(Startfehler::Intern));
}

/// The session line names each bound target with the name of its target, and only those.
#[test]
fn the_session_line_names_the_bound_targets() {
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    let ziele = kopf_einsetzen::ausgang::gebundene_ziele(&liste);
    let erwartet: BTreeMap<String, String> = [
        ("api.github.com", "github-api"),
        ("api.githubcopilot.com", "copilot-api"),
        ("api.individual.githubcopilot.com", "copilot-plan"),
    ]
    .into_iter()
    .map(|(h, n)| (h.to_owned(), n.to_owned()))
    .collect();
    assert_eq!(ziele, erwartet);
}

/// Step 3 asks the service part for each bound target within 5 s from now; a list without a bound target asks nothing.
#[test]
fn step_3_asks_only_for_bound_targets_within_its_time() {
    let ja = r#"{"art":"antwort","fassung":1,"id":<ID>,"ok":true,"vorhanden":true}"#.to_owned();
    let nein = r#"{"art":"antwort","fassung":1,"id":<ID>,"ok":true,"vorhanden":false}"#.to_owned();
    let sitzung = |zeilen: Vec<String>| Plan::Sitzung(OK_SITZUNG.to_owned(), zeilen);
    let w = Wegwerf::neu("schritt3-start");
    let liste = zielliste::lies(vorfuehrung().as_bytes()).expect("list");
    let ang = angaben(&w, &liste);

    let d = Dienstteil::neu("s3s-gut", vec![sitzung(vec![ja.clone()]); 3]);
    let weg = Pipeweg::neu(d.verbinden(), &ang).expect("way");
    assert_eq!(weg::schritt_3(&weg, &ang, Instant::now()), Ok(()));
    assert_eq!(d.empfangen().len(), 6);

    let d = Dienstteil::neu("s3s-nein", vec![sitzung(vec![nein])]);
    let weg = Pipeweg::neu(d.verbinden(), &ang).expect("way");
    let a = weg::schritt_3(&weg, &ang, Instant::now()).expect_err("no key");
    assert_eq!((a.exit, a.code), (78, "mw.halter_kein_schluessel"));

    let ohne = Sitzungsangaben {
        ziele: BTreeMap::new(),
        ..angaben(&w, &liste)
    };
    let weg = Pipeweg::neu(verbinden_nach(eigener_ordner("s3s-leer"), uid()), &ohne).expect("way");
    assert_eq!(weg::schritt_3(&weg, &ohne, Instant::now()), Ok(()));
}

/// The way under Linux counts the ids of its requests from 1, as the client of the holder.
#[test]
fn the_direct_way_counts_its_requests() {
    let w = Wegwerf::neu("direkt");
    let h = gemeinsam::Halterattrappe::neu(&w, Vec::new());
    let weg = weg::Direktweg {
        pfad: h.pfad(),
        eigene_uid: uid(),
    };
    let mut l = weg.oeffnen().expect("way");
    assert_eq!((l.naechste_id(), l.naechste_id()), (1, 2));
}

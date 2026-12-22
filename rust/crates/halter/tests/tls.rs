//! TLS of a target against the truststore of the system (halter contract, codes 28b and 28c; decision of the
//! orchestrator, 18.12.2026), without touching the truststore: a throw-away CA exists only in this test. OpenSSL trusts
//! it only when its default path points to it (`SSL_CERT_FILE`, the same mechanism as the system store on Linux).
//!
//! The variable must not reach the other tests of this binary, so the trusting half runs the library in a child process
//! of this test binary (`kind_verbindet`) with an empty environment and only `SSL_CERT_FILE`. Cases: the right chain
//! and the right name reach the target and read its answer; a foreign CA and the empty environment end with
//! `halter.ziel_tls_kette`; the right CA with another name ends with `halter.ziel_tls_name`.
#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use halter::code::Code;
use halter::konfig::Adresse;
use halter::ziel;
use openssl::asn1::Asn1Time;
use openssl::bn::BigNum;
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::ssl::{SslAcceptor, SslMethod};
use openssl::x509::extension::{BasicConstraints, SubjectAlternativeName};
use openssl::x509::{X509, X509NameBuilder};

/// The port of the stand-in for the child; without it the child test does nothing.
const KIND_PORT: &str = "HALTER_TLS_KIND_PORT";
/// The name the child connects to.
const KIND_NAME: &str = "HALTER_TLS_KIND_NAME";

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

/// A fresh folder of this test below the temporary folder.
fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("halter-tls-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    p
}

fn schluessel() -> PKey<Private> {
    let gruppe = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
    PKey::from_ec_key(EcKey::generate(&gruppe).expect("key")).expect("pkey")
}

/// A certificate for `name`: a CA of its own (`aussteller` none) or a leaf with `name` as DNS name.
fn zertifikat(name: &str, pk: &PKey<Private>, aussteller: Option<(&X509, &PKey<Private>)>) -> X509 {
    let mut n = X509NameBuilder::new().expect("name");
    n.append_entry_by_text("CN", name).expect("cn");
    let n = n.build();
    let mut b = X509::builder().expect("builder");
    b.set_version(2).expect("version");
    let serial = if aussteller.is_none() { 1 } else { 2 };
    b.set_serial_number(
        &BigNum::from_u32(serial)
            .expect("bn")
            .to_asn1_integer()
            .expect("serial"),
    )
    .expect("serial");
    b.set_subject_name(&n).expect("subject");
    match aussteller {
        Some((c, _)) => b.set_issuer_name(c.subject_name()).expect("issuer"),
        None => b.set_issuer_name(&n).expect("issuer"),
    }
    b.set_pubkey(pk).expect("pubkey");
    b.set_not_before(&Asn1Time::days_from_now(0).expect("time"))
        .expect("before");
    b.set_not_after(&Asn1Time::days_from_now(2).expect("time"))
        .expect("after");
    if let Some((c, _)) = aussteller {
        let san = SubjectAlternativeName::new()
            .dns(name)
            .build(&b.x509v3_context(Some(c), None))
            .expect("san");
        b.append_extension(san).expect("ext");
    } else {
        b.append_extension(BasicConstraints::new().critical().ca().build().expect("bc"))
            .expect("ext");
    }
    b.sign(aussteller.map_or(pk, |(_, k)| k), MessageDigest::sha256())
        .expect("sign");
    b.build()
}

/// A throw-away CA written to `ordner/<datei>`; returns it with its key.
fn ca(ordner: &Path, datei: &str) -> (X509, PKey<Private>, PathBuf) {
    let k = schluessel();
    let c = zertifikat(datei, &k, None);
    let pfad = ordner.join(datei);
    std::fs::write(&pfad, c.to_pem().expect("pem")).expect("write the CA");
    (c, k, pfad)
}

/// A TLS stand-in on the loopback with a certificate for `name` from `aussteller`; it answers `200` to a request.
fn attrappe(name: &str, aussteller: (&X509, &PKey<Private>)) -> u16 {
    let key = schluessel();
    let cert = zertifikat(name, &key, Some(aussteller));
    let mut b = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls()).expect("acceptor");
    b.set_private_key(&key).expect("key");
    b.set_certificate(&cert).expect("cert");
    let acceptor = Arc::new(b.build());
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        for strom in listener.incoming() {
            let Ok(strom) = strom else { continue };
            let acceptor = Arc::clone(&acceptor);
            std::thread::spawn(move || {
                let Ok(mut s) = acceptor.accept(strom) else {
                    return;
                };
                let mut kopf = Vec::new();
                let mut eins = [0u8; 1];
                while !kopf.ends_with(b"\r\n\r\n") && s.read(&mut eins).is_ok_and(|n| n == 1) {
                    kopf.push(eins[0]);
                }
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                );
                let _ = s.flush();
                let _ = s.shutdown();
            });
        }
    });
    port
}

/// Runs `kind_verbindet` with `ca` as `SSL_CERT_FILE` (or no variable at all) against `name:port`; returns its result
/// line, `ok <first line of the answer>` or `code <code>`.
fn im_kind(ca: Option<&Path>, name: &str, port: u16) -> String {
    let mut c = std::process::Command::new(std::env::current_exe().expect("test binary"));
    c.args([
        "--exact",
        "kind_verbindet",
        "--nocapture",
        "--test-threads=1",
    ])
    .env_clear()
    .env(KIND_PORT, port.to_string())
    .env(KIND_NAME, name)
    .stdin(std::process::Stdio::null());
    if let Some(ca) = ca {
        c.env("SSL_CERT_FILE", ca);
    }
    let aus = c.output().expect("start the child");
    assert!(aus.status.success(), "{aus:?}");
    let text = String::from_utf8_lossy(&aus.stdout).into_owned();
    text.lines()
        .find_map(|z| z.split_once("ergebnis=").map(|(_, r)| r))
        .unwrap_or_else(|| panic!("no result in {text}"))
        .to_owned()
}

/// Only as the child of `im_kind` (else nothing): `ziel::verbinden` with TLS to `<name>:<port>`, then one request and the
/// first line of the answer.
#[test]
fn kind_verbindet() {
    let (Some(port), Some(name)) = (std::env::var_os(KIND_PORT), std::env::var_os(KIND_NAME))
    else {
        return;
    };
    let a = Adresse {
        host: name.into_string().expect("name"),
        port: port.to_str().expect("port").parse().expect("port"),
        tls: true,
        kopf: "authorization".to_owned(),
        vorsatz: "Bearer ".to_owned(),
    };
    let ergebnis = match ziel::verbinden(&a) {
        Ok(mut l) => {
            l.write_all(b"GET /v1/models HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
                .expect("request");
            let mut antwort = Vec::new();
            let _ = l.read_to_end(&mut antwort);
            let text = String::from_utf8_lossy(&antwort);
            format!("ok {}", text.lines().next().unwrap_or(""))
        }
        Err(code) => format!("code {}", code.code()),
    };
    std::io::stdout()
        .write_all(format!("\nergebnis={ergebnis}\n").as_bytes())
        .expect("stdout");
}

#[test]
fn the_right_chain_and_name_reach_the_target() {
    let o = ordner();
    let (c, k, datei) = ca(&o, "richtig.pem");
    let port = attrappe("localhost", (&c, &k));
    assert_eq!(
        im_kind(Some(&datei), "localhost", port),
        "ok HTTP/1.1 200 OK"
    );
    let _ = std::fs::remove_dir_all(&o);
}

#[test]
fn a_foreign_ca_ends_with_the_code_of_the_chain() {
    let o = ordner();
    let (c, k, _) = ca(&o, "fremd.pem");
    let (_, _, andere) = ca(&o, "vertraut.pem");
    let port = attrappe("localhost", (&c, &k));
    let soll = format!("code {}", Code::ZielTlsKette.code());
    assert_eq!(im_kind(Some(&andere), "localhost", port), soll);
    // The empty environment of production knows no throw-away CA either.
    assert_eq!(im_kind(None, "localhost", port), soll);
    let _ = std::fs::remove_dir_all(&o);
}

#[test]
fn another_name_ends_with_the_code_of_the_name() {
    let o = ordner();
    let (c, k, datei) = ca(&o, "richtig.pem");
    let port = attrappe("anders.example", (&c, &k));
    assert_eq!(
        im_kind(Some(&datei), "localhost", port),
        format!("code {}", Code::ZielTlsName.code())
    );
    let _ = std::fs::remove_dir_all(&o);
}

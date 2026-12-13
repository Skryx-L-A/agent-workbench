//! The pure part of the throw-away CA on every system: the DER pieces, the times, the forms, and a whole certificate with a
//! stand-in signature. The check against OpenSSL and the check of the exit run in `lauf` under Linux.

use super::{
    HOSTS_MAX, LAUFZEIT, Teile, base64, bauen, form, ganzzahl, grenzen_wert, host_form, pem,
    sha256, sitzung_form, tlv, zeit,
};
use crate::Fehler;

/// A point of the stand-in: no point of the curve, only of the form `04 || X || Y`.
fn punkt() -> [u8; 65] {
    let mut p = [0x11u8; 65];
    p[0] = 0x04;
    p
}

/// The scalar of the stand-in, derived at run time from a test word (no fixed key in the test data): no key of any use.
fn test_geheim() -> [u8; 32] {
    sha256(b"test: skalar der attrappe von winsys::ca")
}

fn teile<'a>(hosts: &'a [&'a str]) -> Teile<'a> {
    Teile {
        hosts,
        sitzung: "s-1",
        nicht_vor: 1_797_000_000,
        nicht_nach: 1_797_000_000 + LAUFZEIT,
        grenzen: true,
    }
}

/// Base64 back to bytes (the test side of [`base64`]).
fn base64_zurueck(text: &[u8]) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut n = 0;
    let mut v = Vec::new();
    for b in text.iter().filter(|b| **b != b'=' && **b != b'\n') {
        let wert = ALPHABET.iter().position(|a| a == b).expect("base64");
        bits = (bits << 6) | u32::try_from(wert).expect("six bits");
        n += 6;
        if n >= 8 {
            n -= 8;
            v.push(u8::try_from((bits >> n) & 0xff).expect("one byte"));
        }
    }
    v
}

/// The DER of a PEM with the label `art`.
fn der_von(pem_text: &[u8], art: &str) -> Vec<u8> {
    let text = std::str::from_utf8(pem_text).expect("ASCII");
    let kopf = format!("-----BEGIN {art}-----\n");
    let fuss = format!("-----END {art}-----\n");
    assert!(
        text.starts_with(&kopf) && text.ends_with(&fuss),
        "PEM {art}"
    );
    assert!(text.lines().all(|z| z.len() <= 64), "lines of 64");
    base64_zurueck(&text.as_bytes()[kopf.len()..text.len() - fuss.len()])
}

/// The first element of `der` and the rest: (tag, content, rest).
fn element(der: &[u8]) -> (u8, &[u8], &[u8]) {
    let tag = der[0];
    let (laenge, kopf) = if der[1] < 0x80 {
        (usize::from(der[1]), 2)
    } else {
        let n = usize::from(der[1] & 0x7f);
        let laenge = der[2..2 + n]
            .iter()
            .fold(0usize, |a, b| (a << 8) | usize::from(*b));
        (laenge, 2 + n)
    };
    (tag, &der[kopf..kopf + laenge], &der[kopf + laenge..])
}

fn enthaelt(heu: &[u8], nadel: &[u8]) -> bool {
    heu.windows(nadel.len()).any(|w| w == nadel)
}

#[test]
fn base64_follows_rfc_4648() {
    for (ein, aus) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(ein.as_bytes()), aus.as_bytes(), "{ein}");
        assert_eq!(base64_zurueck(aus.as_bytes()), ein.as_bytes(), "{ein}");
    }
    let alle: Vec<u8> = (0..=255).collect();
    assert_eq!(base64_zurueck(&base64(&alle)), alle);
}

#[test]
fn der_lengths_and_integers_take_their_shortest_form() {
    assert_eq!(tlv(0x04, &[7; 0x7f])[..2], [0x04, 0x7f]);
    assert_eq!(tlv(0x04, &[7; 0x80])[..3], [0x04, 0x81, 0x80]);
    assert_eq!(tlv(0x04, &[7; 0x100])[..4], [0x04, 0x82, 0x01, 0x00]);
    assert_eq!(tlv(0x30, &[]), [0x30, 0x00]);
    assert_eq!(ganzzahl(&[0, 0, 1]), [0x02, 0x01, 0x01]);
    assert_eq!(ganzzahl(&[0x80]), [0x02, 0x02, 0x00, 0x80]);
    assert_eq!(ganzzahl(&[0, 0x80, 1]), [0x02, 0x03, 0x00, 0x80, 0x01]);
    assert_eq!(ganzzahl(&[0, 0]), [0x02, 0x01, 0x00]);
    assert_eq!(ganzzahl(&[0x7f, 0]), [0x02, 0x02, 0x7f, 0x00]);
}

#[test]
fn times_are_utc_time_up_to_2049_and_generalized_after() {
    assert_eq!(zeit(0), Ok(tlv(0x17, b"700101000000Z")));
    assert_eq!(zeit(946_684_799), Ok(tlv(0x17, b"991231235959Z")));
    assert_eq!(zeit(2_524_607_999), Ok(tlv(0x17, b"491231235959Z")));
    assert_eq!(zeit(2_524_608_000), Ok(tlv(0x18, b"20500101000000Z")));
    assert_eq!(zeit(-1), Err(Fehler::Form));
    assert_eq!(zeit(i64::MAX), Err(Fehler::Form));
}

#[test]
fn the_sha_256_of_the_workspace_gives_the_bytes_of_fips_180_4() {
    assert_eq!(
        base64(&sha256(b"abc")),
        base64(&[
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad,
        ])
    );
}

#[test]
fn hosts_and_sessions_have_their_forms() {
    for gut in [
        "api.cloud.example",
        "a",
        "x-1.example",
        "exp.individual.githubcopilot.com",
    ] {
        assert!(host_form(gut), "{gut}");
    }
    for schlecht in [
        "",
        "*.cloud.example",
        "API.cloud.example",
        "a..b",
        ".a",
        "a.",
        "10.0.0.1",
        "a b",
        "a/b",
        "ä.example",
    ] {
        assert!(!host_form(schlecht), "{schlecht}");
    }
    assert!(!host_form(&"a".repeat(64)));
    assert!(sitzung_form("s-1") && sitzung_form(&"a".repeat(64)));
    for schlecht in ["", "s 1", "s/1", "s\n1"] {
        assert!(!sitzung_form(schlecht), "{schlecht:?}");
    }
    assert!(!sitzung_form(&"a".repeat(65)));
}

#[test]
fn a_ca_without_hosts_with_too_many_or_twice_or_with_an_empty_lifetime_is_refused_before_any_key() {
    let viele: Vec<String> = (0..=HOSTS_MAX).map(|i| format!("z{i}.example")).collect();
    let viele: Vec<&str> = viele.iter().map(String::as_str).collect();
    assert_eq!(form(&teile(&viele[..HOSTS_MAX])), Ok(()));
    for hosts in [
        &[][..],
        &viele[..],
        &["a.example", "a.example"][..],
        &["*.example"][..],
    ] {
        assert_eq!(form(&teile(hosts)), Err(Fehler::Form), "{hosts:?}");
    }
    let mut t = teile(&["a.example"]);
    t.nicht_nach = t.nicht_vor;
    assert_eq!(form(&t), Err(Fehler::Form));
    let mut t = teile(&["a.example"]);
    t.sitzung = "s 1";
    assert_eq!(form(&t), Err(Fehler::Form));
    // a refused form never reaches the signature
    let mut gerufen = false;
    let r = bauen(&teile(&[]), &punkt(), &test_geheim(), |_| {
        gerufen = true;
        Ok([0; 64])
    });
    assert!(r.is_err() && !gerufen);
    let mut flach = punkt();
    flach[0] = 0x02;
    assert!(
        bauen(&teile(&["a.example"]), &flach, &test_geheim(), |_| Ok(
            [0; 64]
        ))
        .is_err()
    );
}

#[test]
fn the_certificate_signs_the_digest_of_its_tbs_and_carries_the_constraints() {
    let hosts = ["api.cloud.example", "telemetry.cloud.example"];
    let mut digest = None;
    let mut sig = [0u8; 64];
    sig[0] = 0x80;
    sig[32] = 0x01;
    let ca = bauen(&teile(&hosts), &punkt(), &test_geheim(), |zu_signieren| {
        digest = Some(*zu_signieren);
        Ok(sig)
    })
    .expect("CA");
    let der = der_von(&ca.zertifikat, "CERTIFICATE");
    let (tag, zert, rest) = element(&der);
    assert!(tag == 0x30 && rest.is_empty());
    let (tag, _, nach_tbs) = element(zert);
    assert_eq!(tag, 0x30);
    let tbs_laenge = zert.len() - nach_tbs.len();
    assert_eq!(digest, Some(sha256(&zert[..tbs_laenge])));
    // the algorithm and the signature as ECDSA-Sig-Value with r = 0x80 00.. (a zero in front) and s = 0x01 00..
    let (_, alg, nach_alg) = element(nach_tbs);
    assert_eq!(
        alg,
        [0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02]
    );
    let (tag, bits, rest) = element(nach_alg);
    assert!(tag == 0x03 && bits[0] == 0 && rest.is_empty());
    let (_, sig_der, _) = element(&bits[1..]);
    let (_, r_wert, nach_r) = element(sig_der);
    let (_, s_wert, _) = element(nach_r);
    assert!(r_wert.len() == 33 && r_wert[0] == 0 && r_wert[1] == 0x80);
    assert!(s_wert.len() == 32 && s_wert[0] == 0x01);
    let tbs = &zert[..tbs_laenge];
    // CA:TRUE, pathlen 0, critical
    assert!(enthaelt(
        tbs,
        &[
            0x55, 0x1d, 0x13, 0x01, 0x01, 0xff, 0x04, 0x08, 0x30, 0x06, 0x01, 0x01, 0xff, 0x02,
            0x01, 0x00
        ]
    ));
    // keyCertSign and cRLSign, critical
    assert!(enthaelt(
        tbs,
        &[
            0x55, 0x1d, 0x0f, 0x01, 0x01, 0xff, 0x04, 0x04, 0x03, 0x02, 0x01, 0x06
        ]
    ));
    // the name constraints, critical, exactly with these hosts and both excluded ranges
    let mut grenzen = vec![0x55, 0x1d, 0x1e, 0x01, 0x01, 0xff];
    grenzen.extend(tlv(0x04, &grenzen_wert(&hosts)));
    assert!(enthaelt(tbs, &grenzen));
    for host in hosts {
        assert!(enthaelt(tbs, &tlv(0x82, host.as_bytes())), "{host}");
    }
    assert!(enthaelt(tbs, &tlv(0x87, &[0; 8])) && enthaelt(tbs, &tlv(0x87, &[0; 32])));
    assert!(enthaelt(tbs, b"werkbank sitzung s-1"));
    assert!(enthaelt(tbs, &tlv(0x17, b"261211144000Z")));
    // the key: PKCS#8 with the scalar and the point, never in the certificate
    let schluessel = der_von(&ca.schluessel, "PRIVATE KEY");
    assert!(enthaelt(&schluessel, &test_geheim()) && enthaelt(&schluessel, &punkt()));
    assert!(!enthaelt(&der, &test_geheim()));
    assert!(enthaelt(&der, &punkt()));
}

#[test]
fn without_constraints_there_is_no_extension_of_them() {
    let mut t = teile(&["a.example"]);
    t.grenzen = false;
    let ca = bauen(&t, &punkt(), &test_geheim(), |_| Ok([1; 64])).expect("CA");
    let der = der_von(&ca.zertifikat, "CERTIFICATE");
    assert!(!enthaelt(&der, &[0x06, 0x03, 0x55, 0x1d, 0x1e]));
    assert!(!enthaelt(&der, b"a.example"));
}

#[test]
fn a_signature_that_fails_gives_no_ca() {
    assert_eq!(
        bauen(&teile(&["a.example"]), &punkt(), &test_geheim(), |_| Err(
            Fehler::Os(-1)
        ))
        .err()
        .map(|_| ()),
        Some(())
    );
}

#[test]
fn pem_has_lines_of_64_and_its_label() {
    let text = pem("CERTIFICATE", &[0u8; 100]);
    let text = String::from_utf8(text).expect("ASCII");
    let zeilen: Vec<&str> = text.lines().collect();
    assert_eq!(zeilen.first().copied(), Some("-----BEGIN CERTIFICATE-----"));
    assert_eq!(zeilen.last().copied(), Some("-----END CERTIFICATE-----"));
    assert_eq!(zeilen[1].len(), 64);
    assert_eq!(zeilen.len(), 2 + 100_usize.div_ceil(3) * 4 / 64 + 1);
}

/// Outside Windows the CA refuses with `System`, after the check of the inputs.
#[cfg(not(windows))]
#[test]
fn outside_windows_there_is_no_ca() {
    assert!(matches!(
        crate::wegwerf_ca(&["a.example"], "s-1", 1_797_000_000),
        Err(Fehler::System)
    ));
    assert!(matches!(
        crate::wegwerf_ca(&[], "s-1", 1_797_000_000),
        Err(Fehler::Form)
    ));
}

#[test]
fn nullen_overwrites_every_byte_and_nothing_beyond() {
    let mut puffer = [0x5au8; 40];
    crate::nullen(&mut puffer[..33]);
    assert!(puffer[..33].iter().all(|&b| b == 0));
    assert!(puffer[33..].iter().all(|&b| b == 0x5a));
    let mut leer: [u8; 0] = [];
    crate::nullen(&mut leer);
}

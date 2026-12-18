//! The test vector `format-bekannt` byte for byte and the cases `kopf-stufen` (stage 1 to 3).

#![allow(
    clippy::many_single_char_names,
    reason = "f, e, s and k are the case, its input, its expectation and the key"
)]

mod gemeinsam;

use gemeinsam::{b64, fall, hex, schluessel};
use serde_json::Value;
use sicherung::liste::{self, Art};
use sicherung::manifest::{Eintrag, Inhalt, Rahmen, klartext_bauen, klartext_lesen};
use sicherung::{Code, format};

#[test]
fn format_bekannt_byte_genau() {
    let f = fall("format-bekannt");
    let e = &f["eingabe"];
    let s = &f["erwartet"];
    let k = schluessel(e["schluessel_datei"].as_str().expect("key"));
    assert_eq!(
        format::hex(&format::schluessel_id(&k)),
        s["schluessel_id"].as_str().expect("id")
    );
    let mut dateien = Vec::new();
    for x in e["eintraege"].as_array().expect("entries") {
        let bytes = b64(x["b64"].as_str().unwrap_or(""));
        let art = Art::aus_name(x["art"].as_str().expect("art")).expect("known art");
        let ordner = art == Art::Ordner;
        dateien.push(Inhalt {
            eintrag: Eintrag {
                wurzel: x["wurzel"].as_str().expect("wurzel").into(),
                person: x["person"].as_str().map(str::to_owned),
                pfad: x["pfad"].as_str().expect("pfad").into(),
                art,
                groesse: if ordner { 0 } else { bytes.len() as u64 },
                sha256: (!ordner).then(|| format::sha256_hex(&bytes)),
            },
            bytes,
        });
    }
    let ms = e["erstellt_ms"].as_u64().expect("ms");
    let (m, klartext) = klartext_bauen(
        e["system"].as_str().expect("system"),
        e["produkt"].as_str().expect("produkt"),
        ms,
        dateien.clone(),
    )
    .expect("plain text");
    let m_bytes = m.bytes().expect("manifest");
    let soll_m = formate::kette::kanonisch(&s["manifest"]).expect("canonical");
    assert_eq!(String::from_utf8(m_bytes.clone()).expect("utf8"), soll_m);
    assert_eq!(
        format::sha256_hex(&m_bytes),
        s["manifest_kanonisch_sha256"].as_str().expect("sha")
    );
    assert_eq!(
        klartext.len() as u64,
        s["klartext_laenge"].as_u64().expect("len")
    );
    assert_eq!(
        format::sha256_hex(&klartext),
        s["klartext_sha256"].as_str().expect("sha")
    );
    let mut n = [0u8; 24];
    n.copy_from_slice(&hex(e["nonce"].as_str().expect("nonce")));
    let datei = format::versiegeln(&klartext, &k, n, ms, m.personenbezug).expect("seal");
    assert_eq!(
        format::hex(&datei[..format::KOPF]),
        s["kopf_hex"].as_str().expect("head")
    );
    assert_eq!(datei, b64(s["datei_b64"].as_str().expect("file")));
    assert_eq!(datei.len() as u64, s["datei_laenge"].as_u64().expect("len"));
    assert_eq!(
        format::sha256_hex(&datei),
        s["datei_sha256"].as_str().expect("sha")
    );
    assert!(sicherung::schluessel::nicht_enthalten(&datei, &k));

    let (kopf, offen) = format::oeffnen(&datei, &k).expect("open");
    assert_eq!(offen, klartext);
    let mut l = liste::linux();
    l.push(liste::stelle(liste::linux()[0].regel, None));
    let (m2, inhalt) = klartext_lesen(
        &offen,
        Rahmen {
            system: "linux",
            erstellt_ms: kopf.erstellt_ms,
            personenbezug: kopf.personenbezug,
            liste: &l,
        },
    )
    .expect("stage 4");
    assert_eq!(m2, m);
    dateien.sort_by(|a, b| a.eintrag.schluessel().cmp(&b.eintrag.schluessel()));
    assert_eq!(inhalt, dateien);
}

#[test]
fn kopf_stufen() {
    let f = fall("kopf-stufen");
    let faelle = f["faelle"].as_array().expect("cases");
    assert!(faelle.len() >= 12);
    for x in faelle {
        let name = x["fall"].as_str().expect("name");
        let datei = b64(x["datei_b64"].as_str().expect("file"));
        let k = schluessel(x["schluessel_datei"].as_str().expect("key"));
        let ist = format::oeffnen(&datei, &k).map(|_| ()).err();
        let soll = match &x["erwartet"]["code"] {
            Value::Null => None,
            Value::String(c) => Some(c.as_str()),
            _ => panic!("{name}: code"),
        };
        assert_eq!(ist.map(Code::name), soll, "{name}");
        if let Some(c) = ist {
            assert_eq!(
                u64::from(c.rc()),
                x["erwartet"]["rc"].as_u64().expect("rc"),
                "{name}"
            );
        }
    }
}

#[test]
fn codes_wie_im_vertrag() {
    let pfad = gemeinsam::vertrag().join("codes.json");
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(pfad).expect("codes")).expect("json");
    let liste = v["codes"].as_array().expect("codes");
    assert_eq!(liste.len(), Code::ALLE.len());
    for (c, x) in Code::ALLE.iter().zip(liste) {
        assert_eq!(c.name(), x["code"].as_str().expect("code"));
        assert_eq!(
            u64::from(c.rc()),
            x["rc"].as_u64().expect("rc"),
            "{}",
            c.name()
        );
        assert_eq!(
            c.zeile(),
            x["zeile"].as_str().expect("zeile"),
            "{}",
            c.name()
        );
        assert_eq!(
            c.stufe().map(u64::from),
            x["stufe"].as_u64(),
            "{}",
            c.name()
        );
    }
}

//! The decision of the model path for one connection under macOS (contract macos-einschluss, version 2, section 4.3): every
//! case `entscheid-*` of version 2 runs here against [`modellweg::entscheid::entscheiden`], together with the order of the
//! steps and the edges that the cases do not name.
//!
//! The certificate has the built form `^wbs_[A-Za-z0-9_-]{43}$` (decision of the orchestrator, 16.12.2026); the certificate of
//! the run in every case must have it. The same 32 bytes as 64 hex characters in a head are a refusal (`schein-hex-*`).

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use modellweg::codes::Code;
use modellweg::entscheid::{FRIST, Zuordnung, entscheiden};
use modellweg::schein::Schein;
use serde_json::Value;

/// The certificate of the edge tests.
const S: &str = "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
/// Another certificate.
const T: &str = "wbs_0123456789abcdefghijklmnopqrstuvwxyzABCDE-_";
/// The bytes of `S` (32 zero bytes) as 64 hex characters.
const S_HEX: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn ordner() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/macos-einschluss/fassung-2")
}

fn lies(pfad: &Path) -> Value {
    let text = fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("text: {v}"))
}

fn zahl(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("number: {v}"))
}

fn zuordnung(z: &Value) -> Zuordnung {
    Zuordnung {
        treffer: usize::try_from(zahl(&z["treffer"])).expect("treffer"),
        uniqueid_gleich: z["uniqueid_gleich"].as_bool().expect("uniqueid_gleich"),
        kennung: i32::try_from(zahl(&z["kennung"])).expect("kennung"),
        gegen: i32::try_from(zahl(&z["gegen"])).expect("gegen"),
        dauer: Duration::from_millis(u64::try_from(zahl(&z["dauer_ms"])).expect("dauer_ms")),
    }
}

fn ergebnis(r: Result<(), Code>) -> &'static str {
    match r {
        Ok(()) => "angenommen",
        Err(c) => c.code(),
    }
}

fn schein(t: &str) -> Schein {
    Schein::aus(OsStr::new(t)).unwrap_or_else(|| panic!("form: {t}"))
}

fn ist_fall(p: &Path) -> bool {
    p.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| n.starts_with("entscheid-"))
        && p.extension().is_some_and(|e| e == "json")
}

#[test]
fn every_case_of_version_2() {
    let mut namen: Vec<PathBuf> = fs::read_dir(ordner().join("faelle"))
        .expect("cases")
        .map(|e| e.expect("entry").path())
        .filter(|p| ist_fall(p))
        .collect();
    namen.sort();
    assert_eq!(namen.len(), 19, "{namen:?}");
    for pfad in &namen {
        let name = pfad.file_name().and_then(OsStr::to_str).expect("name");
        let f = lies(pfad);
        let e = lies(&ordner().join("erwartet").join(name));
        assert_eq!(f["fassung"], 2, "{name}");
        assert_eq!(text(&f["form"]), "entscheid", "{name}");
        assert_eq!(e["fassung"], 2, "{name}");
        let koepfe: Vec<(&str, &str)> = f["koepfe"]
            .as_array()
            .expect("koepfe")
            .iter()
            .map(|k| {
                let k = k.as_array().expect("head");
                assert_eq!(k.len(), 2, "{name}");
                (text(&k[0]), text(&k[1]))
            })
            .collect();
        let ist = entscheiden(
            &zuordnung(&f["zuordnung"]),
            &schein(text(&f["schein_lauf"])),
            koepfe.iter().copied(),
        );
        assert_eq!(ergebnis(ist), text(&e["ergebnis"]), "{name}");
    }
}

fn gut() -> Zuordnung {
    Zuordnung {
        treffer: 1,
        uniqueid_gleich: true,
        kennung: 0,
        gegen: 1,
        dauer: Duration::from_millis(3),
    }
}

fn mit(z: Zuordnung, koepfe: &[(&str, &str)]) -> Result<(), Code> {
    entscheiden(&z, &schein(S), koepfe.iter().copied())
}

#[test]
fn the_steps_and_their_edges() {
    let bearer = format!("Bearer {S}");
    let fremd = format!("Bearer {T}");
    let hex = format!("Bearer {S_HEX}");
    let recht: &[(&str, &str)] = &[("authorization", &bearer)];
    assert_eq!(mit(gut(), recht), Ok(()));
    assert_eq!(mit(gut(), &[("x-api-key", S)]), Ok(()));
    // step 1: exactly one process
    for treffer in [0, 2, 3, usize::MAX] {
        let z = Zuordnung { treffer, ..gut() };
        assert_eq!(mit(z, recht), Err(Code::PeerFehler), "{treffer}");
    }
    // step 2: the same process before and after the question
    let z = Zuordnung {
        uniqueid_gleich: false,
        ..gut()
    };
    assert_eq!(mit(z, recht), Err(Code::PeerFehler));
    // step 3: an answer without meaning is an error, on either file
    for wert in [-1, 2, i32::MIN, i32::MAX] {
        let z = Zuordnung {
            kennung: wert,
            ..gut()
        };
        assert_eq!(mit(z, recht), Err(Code::PeerFehler), "kennung {wert}");
        let z = Zuordnung {
            gegen: wert,
            ..gut()
        };
        assert_eq!(mit(z, recht), Err(Code::PeerFehler), "gegen {wert}");
    }
    // step 4: only kennung allowed and gegen denied is this run
    for (kennung, gegen) in [(0, 0), (1, 1), (1, 0)] {
        let z = Zuordnung {
            kennung,
            gegen,
            ..gut()
        };
        let ist = mit(z, recht);
        assert_eq!(ist, Err(Code::PeerFremdeSitzung), "{kennung} {gegen}");
    }
    // step 4a: exactly the limit is in time, a nanosecond more is not
    let z = Zuordnung {
        dauer: FRIST,
        ..gut()
    };
    assert_eq!(mit(z, recht), Ok(()));
    let z = Zuordnung {
        dauer: FRIST + Duration::from_nanos(1),
        ..gut()
    };
    assert_eq!(mit(z, recht), Err(Code::PeerFehler));
    assert_eq!(FRIST, Duration::from_millis(500));
    // step 5: the rule of the heads of the built certificate; the hex form of the same bytes is another value
    let falsch: [&[(&str, &str)]; 7] = [
        &[],
        &[("authorization", &fremd)],
        &[("authorization", S)],
        &[("authorization", &hex)],
        &[("x-api-key", S_HEX)],
        &[("x-api-key", S), ("x-api-key", T)],
        &[("cookie", S)],
    ];
    for k in falsch {
        assert_eq!(mit(gut(), k), Err(Code::ScheinFalsch), "{k:?}");
    }
}

#[test]
fn the_order_of_the_steps() {
    let ohne: &[(&str, &str)] = &[];
    // the peer decides before the certificate
    let fremd = Zuordnung {
        kennung: 0,
        gegen: 0,
        ..gut()
    };
    assert_eq!(mit(fremd, ohne), Err(Code::PeerFremdeSitzung));
    let fehler = Zuordnung {
        treffer: 0,
        ..gut()
    };
    assert_eq!(mit(fehler, ohne), Err(Code::PeerFehler));
    // an error of steps 1 to 3 comes before the mark
    let z = Zuordnung {
        treffer: 2,
        kennung: 1,
        gegen: 0,
        ..gut()
    };
    assert_eq!(mit(z, ohne), Err(Code::PeerFehler));
    let z = Zuordnung {
        kennung: -1,
        gegen: 0,
        ..gut()
    };
    assert_eq!(mit(z, ohne), Err(Code::PeerFehler));
    // the mark comes before the limit: a foreign process that is also slow is foreign
    let z = Zuordnung {
        kennung: 1,
        gegen: 1,
        dauer: FRIST * 2,
        ..gut()
    };
    assert_eq!(mit(z, ohne), Err(Code::PeerFremdeSitzung));
    // the limit comes before the certificate
    let z = Zuordnung {
        dauer: FRIST * 2,
        ..gut()
    };
    assert_eq!(mit(z, ohne), Err(Code::PeerFehler));
}

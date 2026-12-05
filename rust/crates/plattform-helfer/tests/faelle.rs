//! The cases of the form `helfer` of the contract `rust/spec/windows-einschluss/` as tests.
//!
//! Every case of the form is decided here, through the course of one connection ([`dienst::bedienen`]) against a stand-in of
//! the system: the stages 2 to 5 need only the line, stage 1 the caller, stage 6 the lasting blocks of the SID, and the
//! answers `OK …` the list, stage 7 a list that cannot be read. A case whose answer is `Fehler 5 an der Pipe` is the access list of the pipe: it is checked
//! against [`dienst::sddl`], and the course is driven as well, because the check of the caller holds also with an open list
//! (case `helfer-aufrufer-pruefung`).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Instant;

use plattform_helfer::dienst::{self, Ausgang, Ausnahme, Lage, Sperren};
use plattform_helfer::zeile::Sid;
use serde_json::Value;

/// The SID of `NT SERVICE\wb-plattform` as the tests use it: the only caller the helper serves.
const PLATTFORM: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
/// A caller that is not the platform service.
const FREMD: &str = "S-1-5-21-1-2-3-1001";

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss")
}

fn json(pfad: &PathBuf) -> Value {
    let text = std::fs::read_to_string(pfad).expect("Datei");
    serde_json::from_str(&text).expect("JSON")
}

/// Standard base64 with padding (the field `b64` of a case).
fn b64(s: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = Vec::new();
    let (mut puffer, mut bits) = (0_u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let i = A.iter().position(|a| *a == c).expect("base64");
        puffer = (puffer << 6) | u32::try_from(i).expect("6 Bit");
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push(u8::try_from((puffer >> bits) & 0xff).expect("8 Bit"));
        }
    }
    aus
}

/// The state of the system for one case: the lasting blocks of the SID per layer, the list of loopback exceptions, and
/// whether that list can be read (stage 7).
struct Zustand {
    sperren: Sperren,
    liste: RefCell<Vec<Ausnahme>>,
    unlesbar: bool,
}

impl Lage for Zustand {
    fn sperren(&self, _sid: &Sid) -> Option<Sperren> {
        Some(self.sperren)
    }
    fn liste(&self) -> Option<Vec<Ausnahme>> {
        if self.unlesbar {
            return None;
        }
        Some(self.liste.borrow().clone())
    }
    fn schreiben(&self, liste: &[Ausnahme]) -> bool {
        *self.liste.borrow_mut() = liste.to_vec();
        true
    }
}

/// One connection of a case: all bytes at once, the caller as the case says.
struct Leitung {
    roh: Vec<u8>,
    gelesen: bool,
    geschrieben: Vec<u8>,
    aufrufer: Option<String>,
}

impl dienst::Verbindung for Leitung {
    fn lesen(&mut self, puffer: &mut [u8], _bis: Instant) -> dienst::Lesen {
        if self.gelesen {
            return dienst::Lesen::Ende;
        }
        self.gelesen = true;
        let n = self.roh.len().min(puffer.len());
        puffer[..n].copy_from_slice(&self.roh[..n]);
        self.roh.drain(..n);
        self.gelesen = self.roh.is_empty();
        dienst::Lesen::Stueck(n)
    }

    fn aufrufer(&mut self) -> Result<dienst::Aufrufer, dienst::OhneAufrufer> {
        Err(dienst::OhneAufrufer)
    }

    fn schreiben(&mut self, zeile: &[u8]) -> bool {
        self.geschrieben.extend_from_slice(zeile);
        true
    }
}

impl dienst::Helferverbindung for Leitung {
    fn token_sid(&mut self) -> Option<String> {
        self.aufrufer.clone()
    }
    fn prozess_sid(&mut self) -> Option<String> {
        self.aufrufer.clone()
    }
}

/// The answer the course of one connection writes, for `roh` from the caller `aufrufer` against `sperren` and `liste`
/// (`None`: the list cannot be read); `None` is no answer (the connection closed at its read limit).
fn fahren(
    roh: &[u8],
    aufrufer: &str,
    sperren: Sperren,
    liste: Option<&[Ausnahme]>,
) -> (Option<String>, Vec<Ausnahme>) {
    let mut v = Leitung {
        roh: roh.to_vec(),
        gelesen: false,
        geschrieben: Vec::new(),
        aufrufer: Some(aufrufer.to_owned()),
    };
    let zustand = Zustand {
        sperren,
        liste: RefCell::new(liste.unwrap_or_default().to_vec()),
        unlesbar: liste.is_none(),
    };
    let aus = dienst::bedienen(&mut v, &zustand, PLATTFORM, Instant::now());
    // what the connection wrote and the answer as a value say the same
    let text = match &aus {
        Ausgang::Beantwortet { antwort, .. } => {
            assert_eq!(v.geschrieben, antwort.zeile());
            Some(
                String::from_utf8_lossy(&v.geschrieben)
                    .trim_end_matches('\n')
                    .to_owned(),
            )
        }
        Ausgang::Frist | Ausgang::Abbruch => {
            assert_eq!(v.geschrieben, Vec::<u8>::new());
            None
        }
    };
    (text, zustand.liste.into_inner())
}

/// The word of a case without an answer, for the list of the answers seen.
const KEINE: &str = "keine Antwort";

/// The bytes of a case: either its `text` or its `b64`.
fn roh_von(name: &str, fall: &Value) -> Vec<u8> {
    match (fall["text"].as_str(), fall["b64"].as_str()) {
        (Some(t), None) => t.as_bytes().to_vec(),
        (None, Some(b)) => b64(b),
        _ => panic!("{name}: text oder b64"),
    }
}

/// Which of the two lasting blocks of the SID stand in the own sublayer: `true` both, `false` or no field none, and a text
/// names the one that stands (stage 6 takes only the pair, decision E-5 and finding S-1 of the review).
fn sperren_von(name: &str, lage: &Value) -> Sperren {
    let je_schicht = dienst::SPERREN_JE_SCHICHT;
    match &lage["sperre"] {
        Value::Bool(true) => Sperren {
            v4: je_schicht,
            v6: je_schicht,
        },
        Value::Null | Value::Bool(false) => Sperren { v4: 0, v6: 0 },
        Value::String(s) if s.starts_with("nur V4") => Sperren {
            v4: je_schicht,
            v6: 0,
        },
        Value::String(s) if s.starts_with("nur V6") => Sperren {
            v4: 0,
            v6: je_schicht,
        },
        // point 21 of the addendum "Netzgrenze je AppContainer-SID (Schritt N1)": a second block is no pair
        Value::String(s) if s.starts_with("zweimal V4") => Sperren {
            v4: 2 * je_schicht,
            v6: 0,
        },
        andere => panic!("{name}: lage.sperre {andere}"),
    }
}

/// Runs one case and gives the answer it earns, for the list of the answers seen.
fn ein_fall(name: &str, fall: &Value, soll: Option<&str>) -> String {
    assert_eq!(fall["form"], "helfer", "{name}");
    let roh = roh_von(name, fall);
    let lage = &fall["lage"];
    let liste: Vec<Ausnahme> = lage["liste"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|s| Ausnahme::neu(s.as_str().expect("SID")))
                .collect()
        })
        .unwrap_or_default();
    let unlesbar = match &lage["liste"] {
        Value::Null | Value::Array(_) => false,
        Value::String(s) if s == "unlesbar" => true,
        andere => panic!("{name}: lage.liste {andere}"),
    };
    let lesbar = (!unlesbar).then_some(liste.as_slice());
    let sperren = sperren_von(name, lage);
    if soll == Some("Fehler 5 an der Pipe") {
        // the caller of the case has no entry on the pipe: the access list alone refuses it
        let wer = lage["aufrufer"].as_str().expect("aufrufer");
        assert!(["Agent", "Person"].contains(&wer), "{name}: {wer}");
        let d = dienst::sddl("S-1-5-18", PLATTFORM);
        let wem: Vec<&str> = d
            .split_once("D:P")
            .expect("DACL")
            .1
            .split(')')
            .filter(|e| !e.is_empty())
            .map(|e| e.rsplit(';').next().expect("SID"))
            .collect();
        assert_eq!(wem, ["SY", PLATTFORM], "{name}");
        return soll.expect("Antwort").to_owned();
    }
    let aufrufer = if lage.get("aufrufer").is_some() {
        // the case of the measurement with an open list: the check in the code refuses the caller
        assert_eq!(soll, Some("ABGELEHNT aufrufer"), "{name}");
        FREMD
    } else {
        PLATTFORM
    };
    let (ist, neu) = fahren(&roh, aufrufer, sperren, lesbar);
    assert_eq!(ist.as_deref(), soll, "{name}");
    let erfolg = soll.is_some_and(|s| s.starts_with("OK "));
    // the list changes only on a success; every refusal and every case without an answer leaves it as it was
    if erfolg {
        let rest = ist
            .as_deref()
            .and_then(|i| {
                i.strip_prefix("OK gesetzt ")
                    .or_else(|| i.strip_prefix("OK entfernt "))
            })
            .expect("OK");
        assert!(rest == "vorher=0" || rest == "vorher=1", "{name}: {rest}");
    } else {
        assert_eq!(neu, liste, "{name}: die Liste blieb nicht gleich");
    }
    // a refusal before stage 6 does not depend on the blocks: with both of them the answer is the same
    if !erfolg && soll != Some("ABGELEHNT ohne_sperre") {
        let beide = Sperren {
            v4: dienst::SPERREN_JE_SCHICHT,
            v6: dienst::SPERREN_JE_SCHICHT,
        };
        let (mit, _) = fahren(&roh, aufrufer, beide, lesbar);
        assert_eq!(mit.as_deref(), soll, "{name}: die Stufe hing an der Sperre");
    }
    soll.unwrap_or(KEINE).to_owned()
}

#[test]
fn die_faelle_helfer() {
    let mut namen: Vec<_> = std::fs::read_dir(ordner().join("faelle"))
        .expect("faelle/")
        .map(|e| e.expect("Eintrag").file_name().into_string().expect("Name"))
        .filter(|n| {
            n.starts_with("helfer-") && Path::new(n).extension().is_some_and(|e| e == "json")
        })
        .collect();
    namen.sort();
    // 28 cases, and the 2 of point 21 of the addendum "Netzgrenze je AppContainer-SID (Schritt N1)"
    assert_eq!(namen.len(), 30);
    // every stage of the table of the contract gets at least one case, and so does every success
    let mut gesehen: Vec<String> = Vec::new();
    for datei in &namen {
        let name = datei.trim_end_matches(".json");
        let fall = json(&ordner().join("faelle").join(datei));
        let erwartet = json(&ordner().join("erwartet").join(datei));
        let soll: Option<String> = match &erwartet["antwort"] {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            andere => panic!("{datei}: antwort {andere}"),
        };
        gesehen.push(ein_fall(name, &fall, soll.as_deref()));
    }
    gesehen.sort();
    gesehen.dedup();
    assert_eq!(
        gesehen,
        [
            "ABGELEHNT anfrage_form",
            "ABGELEHNT anfrage_unbekannt",
            "ABGELEHNT aufrufer",
            "ABGELEHNT intern",
            "ABGELEHNT ohne_sperre",
            "ABGELEHNT sid_form",
            "ABGELEHNT zu_lang",
            "Fehler 5 an der Pipe",
            "OK entfernt vorher=0",
            "OK entfernt vorher=1",
            "OK gesetzt vorher=0",
            "OK gesetzt vorher=1",
            KEINE,
        ],
        // stage 7 has the case `helfer-intern-liste-unlesbar`; its other errors of the system are covered by
        // `tests/dienst.rs`, cases `stufe_7_bei_jedem_anderen_fehler` and `eine_vergiftete_sperre_gibt_stufe_7`
        "jede Antwort der Tabelle hat einen Fall"
    );
}

#[test]
fn der_base64_leser_der_faelle() {
    assert_eq!(b64("U0VUWkUK"), b"SETZE\n");
    assert_eq!(b64(""), b"");
}

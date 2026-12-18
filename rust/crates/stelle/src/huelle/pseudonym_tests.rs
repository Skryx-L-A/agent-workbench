//! `person.pseudonym` for `brain_mensch` in the shell (addendum `rust/spec/stelle/fassung2/pseudonym/README.md`): the visible
//! cases `p-*` against the shell with the store of contract 9 and the chain, and the required tests with their counter-checks.
//! An identifier of `kern` with `bm-` is refused (contract 6, section 18); the same identifier on both ways gives two
//! pseudonyms; the 65th request of `brain_mensch` in a window is refused, and refused requests do not count.
#![allow(
    clippy::many_single_char_names,
    reason = "test helpers favour short, explicit code"
)]

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use super::speicher::{aus_hex, text};
use super::{Stelle, personen, testordner};
use crate::kern::PSEUDONYM_FENSTER_MS;
use crate::start::Sicht;
use crate::{Aufrufer, Code, Protokollzeile, PrueferH1, Vorgang, laden, verketten};

const LADEN: i64 = 1_795_179_540_000;
const T0: i64 = LADEN + 60_000;
/// The fields of the line of a refusal at the limit, as they stand in the chain.
const GRENZE_ZEILE: &str = r#""aufrufer":"brain_mensch","ergebnis":"abgelehnt","fassung":2,"grund":"stelle.pseudonym_grenze""#;

fn einstellungen() -> String {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": []}],
        "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
    .to_string()
}

/// A folder of the test with the store `pb` and the chain `pr`; removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let basis = testordner::basis().canonicalize().expect("tmp");
        let p = basis.join(format!("ps{}{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        for d in ["", "pb", "pr"] {
            fs::create_dir_all(p.join(d)).expect("dir");
            fs::set_permissions(p.join(d), fs::Permissions::from_mode(0o700)).expect("chmod");
        }
        Self(p)
    }

    /// A file of the store in the form the store writes itself.
    fn datei(&self, name: &str, wert: &Value) {
        let pfad = self.0.join("pb").join(name);
        fs::write(&pfad, text(wert).expect("canonical")).expect("file");
        fs::set_permissions(&pfad, fs::Permissions::from_mode(0o600)).expect("chmod");
    }

    /// The identifiers of the store, sorted.
    fn personen(&self) -> Vec<String> {
        let bytes = fs::read(self.0.join("pb/zuordnung.json")).expect("store");
        let z: Value = serde_json::from_slice(&bytes).expect("JSON");
        let mut namen: Vec<String> = z["personen"]
            .as_object()
            .expect("persons")
            .keys()
            .cloned()
            .collect();
        namen.sort();
        namen
    }

    /// The month file of the chain of the cases (every time of these tests lies in November 2026), empty without a line.
    fn kette(&self) -> String {
        let name = formate::kette::abschnitt("stelle", LADEN).expect("name");
        fs::read_to_string(self.0.join("pr").join(name)).unwrap_or_default()
    }
}

impl Ordner {
    /// Every file of the chain folder, byte for byte, in name order.
    fn kette_ganz(&self) -> Vec<u8> {
        let mut namen: Vec<PathBuf> = fs::read_dir(self.0.join("pr"))
            .expect("chain folder")
            .map(|e| e.expect("an entry").path())
            .collect();
        namen.sort();
        namen
            .iter()
            .flat_map(|p| fs::read(p).expect("chain file"))
            .collect()
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The randomness of the store for the next step: the secret of a new person, or none (then the store fails).
type Naechster = Arc<Mutex<Option<[u8; 32]>>>;

fn zufall(n: &Naechster) -> personen::Zufall {
    let n = Arc::clone(n);
    Box::new(move || n.lock().ok().and_then(|z| *z))
}

fn zaehlend() -> personen::Zufall {
    let n = Arc::new(AtomicU8::new(1));
    Box::new(move || Some([n.fetch_add(1, Ordering::SeqCst); 32]))
}

/// The point over the store `pb` and the chain `pr`, loaded at `laden_ms`.
fn stelle(o: &Ordner, laden_ms: i64, z: personen::Zufall) -> Stelle {
    let speicher = personen::Speicher::oeffnen(&o.0.join("pb"), z, laden_ms).expect("store");
    let zustand = laden(
        einstellungen().as_bytes(),
        laden_ms,
        Box::new(PrueferH1::neu([1; 32])),
    )
    .expect("load")
    .mit_personen(Arc::new(speicher));
    Stelle::neu(zustand, &o.0.join("pr")).expect("chain")
}

fn aufrufer(text: &str) -> Aufrufer {
    match text {
        "kern" => Aufrufer::Kern,
        "hub" => Aufrufer::Hub,
        "mensch" => Aufrufer::Mensch,
        "brain" => Aufrufer::Brain,
        "brain_mensch" => Aufrufer::BrainMensch,
        "hersteller" => Aufrufer::Hersteller,
        "agent" => Aufrufer::Agent,
        "takt" => Aufrufer::Takt,
        "unbekannt" => Aufrufer::Unbekannt,
        andere => panic!("unknown caller {andere}"),
    }
}

fn frage(s: &mut Stelle, art: Aufrufer, eingabe: &Value, jetzt: i64) -> Value {
    let v = Vorgang::aus_name("person.pseudonym", eingabe.clone()).expect("operation");
    serde_json::from_slice(&s.ereignis(art, v, jetzt)).expect("answer")
}

/// The store of a case: its key and its persons, as the store writes them.
fn speicher_anlegen(o: &Ordner, fall: &Value, laden_ms: i64) {
    let sp = &fall["speicher"];
    let schluessel = json!([{"ab_ms": laden_ms, "wert": sp["schluessel"]}]);
    o.datei(
        "schluessel.json",
        &json!({"fassung": 1, "schluessel": schluessel}),
    );
    let personen: Map<String, Value> = sp["personen"]
        .as_object()
        .expect("persons")
        .iter()
        .map(|(k, g)| {
            let p = json!({"geheimnis": g, "seit_ms": laden_ms, "texte": {}});
            (k.clone(), p)
        })
        .collect();
    o.datei(
        "zuordnung.json",
        &json!({"fassung": 1, "personen": personen}),
    );
}

/// One case: the store as the case gives it, every step against the shell (answer, last line of the chain), and at the end
/// the identifiers of the store and the chain byte for byte. Returns the number of steps.
fn fall_spielen(name: &str, fall: &Value) -> usize {
    let laden_ms = fall["laden_ms"].as_i64().expect("laden_ms");
    assert_eq!(
        fall["fenster_ms"],
        json!(PSEUDONYM_FENSTER_MS),
        "{name}: window"
    );
    let o = Ordner::neu(name);
    speicher_anlegen(&o, fall, laden_ms);
    let naechster: Naechster = Arc::new(Mutex::new(None));
    let mut s = stelle(&o, laden_ms, zufall(&naechster));
    let mut kette = String::new();
    let schritte = fall["schritte"].as_array().expect("steps");
    for (n, schritt) in schritte.iter().enumerate() {
        let wo = format!("{name} step {}", n + 1);
        let neu = schritt
            .get("zufall")
            .and_then(Value::as_str)
            .map(|t| aus_hex(t).expect("hex"));
        *naechster.lock().expect("lock") = neu;
        let vorher = s.letzte.clone();
        let art = aufrufer(schritt["aufrufer"].as_str().expect("caller"));
        let jetzt = schritt["jetzt_ms"].as_i64().expect("jetzt_ms");
        let antwort = frage(&mut s, art, &schritt["eingabe"], jetzt);
        let erwartet = &schritt["erwartet"];
        assert_eq!(antwort, erwartet["antwort"], "{wo}: answer");
        let soll = erwartet["zeilen"].as_array().expect("lines");
        match soll.last() {
            None => assert_eq!(s.letzte, vorher, "{wo}: no line"),
            Some(z) => assert_eq!(
                s.letzte,
                z["sha256"].as_str().expect("sha256"),
                "{wo}: last line"
            ),
        }
        for z in soll {
            kette.push_str(z["text"].as_str().expect("text"));
            kette.push('\n');
        }
    }
    let ende = &fall["ende"];
    assert_eq!(json!(o.personen()), ende["personen"], "{name}: persons");
    assert_eq!(
        json!(kette.lines().count()),
        ende["zeilen"],
        "{name}: lines"
    );
    assert_eq!(o.kette(), kette, "{name}: the chain byte for byte");
    schritte.len()
}

#[test]
fn die_faelle_laufen_gegen_die_huelle() {
    let ordner = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/stelle/fassung2/pseudonym/faelle");
    let mut namen: Vec<PathBuf> = fs::read_dir(&ordner)
        .expect("the case folder is readable")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    let mut schritte = 0;
    for p in &namen {
        let name = p
            .file_stem()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let fall: Value =
            serde_json::from_str(&fs::read_to_string(p).expect("case")).expect("JSON");
        schritte += fall_spielen(&name, &fall);
    }
    // the cases as `bau_faelle.py` builds them: no case and no step may go missing
    assert_eq!(namen.len(), 7, "cases");
    assert_eq!(schritte, 110, "steps");
}

#[test]
fn kern_mit_bm_wird_abgelehnt() {
    let o = Ordner::neu("a");
    let mut s = stelle(&o, LADEN, zaehlend());
    let a = frage(&mut s, Aufrufer::Kern, &json!({"kennung": "bm-x"}), T0);
    assert_eq!(
        a,
        json!({"ok": false, "code": "stelle.eingabe_ungueltig", "grund": "Eingabe ungueltig"})
    );
    let kette = o.kette();
    assert!(
        kette.contains(r#""aufrufer":"kern","ergebnis":"abgelehnt""#),
        "{kette}"
    );
    assert!(!kette.contains("bm-x"), "no identifier in the chain");
    // counter-check: the same identifier without the prefix gets a pseudonym, and only it stands in the store
    let b = frage(&mut s, Aufrufer::Kern, &json!({"kennung": "x"}), T0 + 1);
    assert_eq!(b["ergebnis"], "pseudonym");
    assert_eq!(o.personen(), ["x"]);
}

#[test]
fn brain_mensch_und_kern_mit_derselben_kennung_haben_zwei_pseudonyme() {
    let o = Ordner::neu("b");
    let mut s = stelle(&o, LADEN, zaehlend());
    let x = json!({"kennung": "x"});
    let mensch = frage(&mut s, Aufrufer::BrainMensch, &x, T0);
    let kern = frage(&mut s, Aufrufer::Kern, &x, T0 + 1);
    assert_eq!(mensch["ergebnis"], "pseudonym");
    assert_eq!(kern["ergebnis"], "pseudonym");
    assert_ne!(mensch["pseudonym"], kern["pseudonym"]);
    // the answer carries only the pseudonym
    assert_eq!(mensch.as_object().expect("object").len(), 3);
    // counter-check: each way gives its own pseudonym again
    assert_eq!(frage(&mut s, Aufrufer::BrainMensch, &x, T0 + 2), mensch);
    assert_eq!(frage(&mut s, Aufrufer::Kern, &x, T0 + 3), kern);
    assert_eq!(o.personen(), ["bm-x", "x"]);
    assert_eq!(o.kette(), "", "an answer with a pseudonym writes no line");
}

#[test]
fn die_65_anfrage_im_fenster_wird_abgelehnt() {
    // a load time off the full minute: the windows count from the load time, not from the clock
    let laden_ms = LADEN + 15_000;
    let t0 = laden_ms + PSEUDONYM_FENSTER_MS;
    let o = Ordner::neu("c");
    let mut s = stelle(&o, laden_ms, zaehlend());
    let anna = json!({"kennung": "anna"});
    for i in 0..63 {
        let a = frage(&mut s, Aufrufer::BrainMensch, &anna, t0 + i);
        assert_eq!(a["ergebnis"], "pseudonym", "request {}", i + 1);
    }
    // refused requests do not count
    let falsch = [
        json!({"kennung": "Anna"}),
        json!({"kennung": "ps_anna"}),
        json!({}),
    ];
    for (e, t) in falsch.iter().zip(100_i64..) {
        let a = frage(&mut s, Aufrufer::BrainMensch, e, t0 + t);
        assert_eq!(a["code"], "stelle.eingabe_ungueltig", "{e}");
    }
    let a = frage(&mut s, Aufrufer::Hub, &anna, t0 + 110);
    assert_eq!(a["code"], "stelle.aufrufer_nicht_erlaubt");
    // counter-check of the limit: the 64th still gets its pseudonym
    let a = frage(&mut s, Aufrufer::BrainMensch, &anna, t0 + 120);
    assert_eq!(a["ergebnis"], "pseudonym", "request 64");
    let a = frage(&mut s, Aufrufer::BrainMensch, &anna, t0 + 121);
    assert_eq!(
        a,
        json!({"ok": false, "code": "stelle.pseudonym_grenze", "grund": "Zu viele Pseudonymanfragen"})
    );
    let kette = o.kette();
    assert!(kette.contains(GRENZE_ZEILE), "{kette}");
    // `kern` has no limit; the last millisecond of the window is still in it; the next window counts anew
    let a = frage(
        &mut s,
        Aufrufer::Kern,
        &json!({"kennung": "uid-1000"}),
        t0 + 122,
    );
    assert_eq!(a["ergebnis"], "pseudonym");
    let a = frage(
        &mut s,
        Aufrufer::BrainMensch,
        &anna,
        t0 + PSEUDONYM_FENSTER_MS - 1,
    );
    assert_eq!(a["code"], "stelle.pseudonym_grenze", "end of the window");
    let a = frage(
        &mut s,
        Aufrufer::BrainMensch,
        &anna,
        t0 + PSEUDONYM_FENSTER_MS,
    );
    assert_eq!(a["ergebnis"], "pseudonym", "next window");
}

#[test]
fn ein_fehler_des_speichers_zaehlt_mit_und_gibt_kein_pseudonym() {
    let o = Ordner::neu("d");
    let naechster: Naechster = Arc::new(Mutex::new(Some([7; 32])));
    let mut s = stelle(&o, LADEN, zufall(&naechster));
    *naechster.lock().expect("lock") = None;
    let neu = json!({"kennung": "neu"});
    for i in 0..64 {
        let a = frage(&mut s, Aufrufer::BrainMensch, &neu, T0 + i);
        assert_eq!(
            a,
            json!({"ok": false, "code": "stelle.person_fehler", "grund": "Pseudonym nicht bildbar"})
        );
    }
    let a = frage(&mut s, Aufrufer::BrainMensch, &neu, T0 + 64);
    assert_eq!(a["code"], "stelle.pseudonym_grenze");
    assert_eq!(o.personen(), Vec::<String>::new());
}

/// The part of every marker (addendum, section 6, "Gebaut"): it stands in no answer, no line and no error.
const MARKE: &[u8] = b"marker-";

fn enthaelt(bytes: &[u8]) -> bool {
    bytes.windows(MARKE.len()).any(|w| w == MARKE)
}

/// A text of an input with the marker `zz-marker-<n>`, of the same class as the original: a refused prefix stays, a refused
/// form stays refused (`Zz-…`), a length over the marker stays the same length.
fn mit_marker(k: &str, n: usize) -> String {
    let m = format!("zz-marker-{n}");
    if let Some(p) = ["bm-", "ps_", "ft_", "eh_"]
        .iter()
        .find(|p| k.starts_with(**p))
    {
        return format!("{p}{m}");
    }
    let gut = k.bytes().enumerate().all(|(i, c)| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || (i > 0 && matches!(c, b'.' | b'_' | b'-'))
    });
    let m = if gut && !k.is_empty() {
        m
    } else {
        format!("Z{}", &m[1..])
    };
    if k.len() > m.len() {
        format!("{m}{}", "a".repeat(k.len() - m.len()))
    } else {
        m
    }
}

/// The input of a step with the marker in every text of an object.
fn markiert(eingabe: &Value, n: usize) -> Value {
    match eingabe {
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| {
                    let v = v
                        .as_str()
                        .map_or_else(|| v.clone(), |t| json!(mit_marker(t, n)));
                    (k.clone(), v)
                })
                .collect(),
        ),
        anderes => anderes.clone(),
    }
}

/// Every step of a case with a marker in each identifier, against the shell, with the randomness of the system (`neu`) or
/// without (every new person fails in the store). Gathers the kind and the result of each step; `true` when the store
/// holds a marker.
fn mit_markern(
    name: &str,
    fall: &Value,
    neu: bool,
    gesehen: &mut BTreeSet<(String, String)>,
) -> bool {
    let laden_ms = fall["laden_ms"].as_i64().expect("laden_ms");
    let o = Ordner::neu(&format!("{name}-m{}", u8::from(neu)));
    speicher_anlegen(&o, fall, laden_ms);
    let naechster: Naechster = Arc::new(Mutex::new(None));
    let z = if neu { zaehlend() } else { zufall(&naechster) };
    let mut s = stelle(&o, laden_ms, z);
    let mut antworten = Vec::new();
    for (n, schritt) in fall["schritte"]
        .as_array()
        .expect("steps")
        .iter()
        .enumerate()
    {
        let text = schritt["aufrufer"].as_str().expect("caller");
        let v = Vorgang::aus_name("person.pseudonym", markiert(&schritt["eingabe"], n))
            .expect("operation");
        let jetzt = schritt["jetzt_ms"].as_i64().expect("jetzt_ms");
        let bytes = s.ereignis(aufrufer(text), v, jetzt);
        let a: Value = serde_json::from_slice(&bytes).expect("answer");
        let ergebnis = if a["ok"] == true {
            "ok".to_owned()
        } else {
            a["code"].as_str().expect("code").to_owned()
        };
        gesehen.insert((text.to_owned(), ergebnis));
        antworten.extend_from_slice(&bytes);
    }
    assert!(
        !enthaelt(&antworten),
        "{name}: an answer names an identifier"
    );
    assert!(
        !enthaelt(&o.kette_ganz()),
        "{name}: the chain names an identifier"
    );
    enthaelt(&fs::read(o.0.join("pb/zuordnung.json")).expect("store"))
}

/// The core passes an identifier only to the store (addendum, section 6, "Gebaut"; A104, A12): over every case `p-*` and
/// every way, also success, limit, failure of the store and a wrong caller, no answer, no line of the chain and no error
/// of the store holds the marker. Counter-checks: the search finds the marker in the store and in a field of a helper chain.
#[test]
fn keine_antwort_keine_zeile_und_kein_fehler_nennt_die_kennung() {
    let ordner = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/stelle/fassung2/pseudonym/faelle");
    let mut namen: Vec<PathBuf> = fs::read_dir(&ordner)
        .expect("the case folder is readable")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    let mut gesehen = BTreeSet::new();
    let mut im_speicher = false;
    for p in &namen {
        let name = p
            .file_stem()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let fall: Value =
            serde_json::from_str(&fs::read_to_string(p).expect("case")).expect("JSON");
        for neu in [true, false] {
            im_speicher |= mit_markern(&name, &fall, neu, &mut gesehen);
        }
    }
    // every way and every result was played
    for (art, ergebnis) in [
        ("kern", "ok"),
        ("brain_mensch", "ok"),
        ("brain_mensch", "stelle.pseudonym_grenze"),
        ("kern", "stelle.eingabe_ungueltig"),
        ("brain_mensch", "stelle.eingabe_ungueltig"),
        ("kern", "stelle.person_fehler"),
        ("brain_mensch", "stelle.person_fehler"),
        ("hub", "stelle.aufrufer_nicht_erlaubt"),
        ("brain", "stelle.aufrufer_nicht_erlaubt"),
    ] {
        let paar = (art.to_owned(), ergebnis.to_owned());
        assert!(gesehen.contains(&paar), "{art} {ergebnis} not played");
    }
    // the errors of the store name no identifier
    let o = Ordner::neu("marker-fehler");
    let ohne: Naechster = Arc::new(Mutex::new(Some([9; 32])));
    let speicher =
        personen::Speicher::oeffnen(&o.0.join("pb"), zufall(&ohne), LADEN).expect("store");
    *ohne.lock().expect("lock") = None;
    for k in ["zz-marker-0", "Zz-marker-0"] {
        let fehler = speicher.person(k, T0).expect_err("no person");
        assert!(!enthaelt(fehler.as_bytes()), "{fehler}");
    }
    // counter-check: the search finds the marker where it belongs, in the store and in a field of a helper chain
    assert!(im_speicher, "the markers reached the store");
    let sicht = Sicht {
        sitzung: Some("zz-marker-0".to_owned()),
        ..Sicht::default()
    };
    let zeile = Protokollzeile::SitzungAbgelehnt(Code::SitzungVergeben, sicht);
    let texte = verketten(&[zeile], formate::kette::NULL_HASH, T0).expect("lines");
    formate::kette::anhaengen_zeilen(&o.0.join("pr"), "stelle", formate::kette::NULL_HASH, &texte)
        .expect("append");
    assert!(
        enthaelt(&o.kette_ganz()),
        "the search finds the marker in a field of the chain"
    );
}

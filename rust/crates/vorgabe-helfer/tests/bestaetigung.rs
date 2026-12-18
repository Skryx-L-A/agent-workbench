//! A loosening with the confirmation of a second admin (contract 15.12.7, stages H10b and H10c): a request of admin A, the
//! confirmation of admin B over a connection of their own, each refusal with the file byte for byte unchanged and without a
//! temporary file. The peers are the measured uids as the layer of the test gives them (`Partner`); two real uids need a throwaway
//! VM (AL-20). The clock is the seam `uhr` of [`helfer::bearbeiten_mit`].

#![cfg(unix)]
#![allow(clippy::many_single_char_names)]

mod gemeinsam;

use gemeinsam::{Gestoert, HELFER_UID, Ort, modus, namen};
use serde_json::{Value, json};
use vorgabe_helfer::antrag::{Antraege, FRIST_MS};
use vorgabe_helfer::code::Code;
use vorgabe_helfer::helfer::{self, Ergebnis, Mehr, Orte, Partner};
use vorgabe_helfer::json::bytes_der;
use vorgabe_helfer::konten::Tabelle;

const NAME: &str = "firmenvorgabe.json";
const A: u32 = 1001;
const B: u32 = 1002;
const NUTZER: u32 = 1003;
const START: u64 = 1_795_179_540_000;

fn konten() -> Tabelle {
    Tabelle(vec![
        ("konto-admin".into(), A),
        ("konto-admin-zwei".into(), B),
        ("konto-nutzer".into(), NUTZER),
    ])
}

fn alt() -> Value {
    json!({"admins": ["konto-admin", "konto-admin-zwei"], "leseklassen": [
        {"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}]})
}

/// A loosening of [`alt`]: a new reader.
fn locker() -> Value {
    json!({"admins": ["konto-admin", "konto-admin-zwei"], "leseklassen": [
        {"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"},
        {"ebene": "nutzer", "wer": "konto-admin", "klasse": "oeffentlich"}]})
}

/// A narrowing of [`alt`]: the person no longer reads.
fn strenger() -> Value {
    json!({"admins": ["konto-admin", "konto-admin-zwei"], "leseklassen": []})
}

fn sha(b: &[u8]) -> String {
    formate::kette::sha256_hex(b)
}

struct Lage {
    _ort: Ort,
    orte: Orte,
    eigner: std::collections::HashMap<u64, u32>,
    antraege: Antraege,
}

impl Lage {
    fn neu(name: &str) -> Lage {
        let ort = Ort::neu(&format!("bestaetigung-{name}"));
        let e = ort.0.join("e");
        let v = e.join("vorgabe");
        std::fs::create_dir_all(&v).expect("folders");
        std::fs::write(v.join(NAME), bytes_der(&alt())).expect("file");
        modus(&v.join(NAME), 0o644);
        modus(&v, 0o755);
        modus(&e, 0o755);
        let mut d = Gestoert::neu(&[]);
        d.eigner_von(&e, 0);
        Lage {
            orte: Orte {
                ordner: v,
                name: NAME.into(),
                eltern: vec![e],
                helfer_uid: HELFER_UID,
                dienst_uid: None,
            },
            eigner: d.eigner,
            antraege: Antraege::neu(START),
            _ort: ort,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.orte.ordner.join(NAME)).expect("file")
    }

    /// One request of the peer `uid` at the clock `zeit` with the accounts `k` and the injected errors `fehler`.
    fn lauf_mit(
        &mut self,
        k: &Tabelle,
        fehler: &[&str],
        uid: u32,
        zeit: u64,
        anfrage: &Value,
    ) -> Ergebnis {
        let mut d = Gestoert::neu(fehler);
        d.eigner.clone_from(&self.eigner);
        let roh = serde_json::to_vec(anfrage).expect("json");
        let p = Partner {
            uid: Some(uid),
            eingeschlossen: false,
        };
        helfer::bearbeiten_mit(
            &self.orte,
            &d,
            k,
            p,
            &mut self.antraege,
            || zeit,
            || Ok(roh),
        )
    }

    fn lauf(&mut self, uid: u32, zeit: u64, anfrage: &Value) -> Ergebnis {
        self.lauf_mit(&konten(), &[], uid, zeit, anfrage)
    }

    fn beantragen(&self, inhalt: &Value) -> Value {
        json!({"art": "Beantragen", "fassung": 1, "basis": sha(&self.bytes()), "inhalt": inhalt})
    }

    fn ersetzen(&self, inhalt: &Value) -> Value {
        json!({"art": "Ersetzen", "fassung": 1, "basis": sha(&self.bytes()), "inhalt": inhalt})
    }

    /// The request of A for [`locker`] at `zeit`; returns its id.
    fn antrag_von_a(&mut self, zeit: u64) -> String {
        let a = self.beantragen(&locker());
        let e = self.lauf(A, zeit, &a);
        let Some(Mehr::Beantragt {
            antrag,
            neu,
            bis_ms,
        }) = e.mehr.clone()
        else {
            panic!("no request: {e:?}");
        };
        assert_eq!((e.code, e.sha256.as_deref()), (None, None));
        assert_eq!(neu, sha(&bytes_der(&locker())));
        assert_eq!(bis_ms, zeit + FRIST_MS);
        assert_eq!(e.zeile(), format!("werkbank-vorgabe: beantragt: {antrag}"));
        antrag
    }

    /// The file is byte for byte the old one and no temporary file stays.
    fn unveraendert(&self, vorher: &[u8], wo: &str) {
        assert_eq!(self.bytes(), vorher, "{wo}: byte for byte");
        assert_eq!(
            namen(&self.orte.ordner),
            vec![NAME.to_owned()],
            "{wo}: no temporary file"
        );
    }
}

fn bestaetigen(antrag: &str, basis: &str, neu: &str) -> Value {
    json!({"art": "Bestaetigen", "fassung": 1, "antrag": antrag, "basis": basis, "neu": neu})
}

fn sha_alt() -> String {
    sha(&bytes_der(&alt()))
}

fn sha_locker() -> String {
    sha(&bytes_der(&locker()))
}

#[test]
fn antrag_von_a_bestaetigung_von_b_schreibt_die_lockerung() {
    let mut l = Lage::neu("erfolg");
    let vorher = l.bytes();
    let id = l.antrag_von_a(START);
    assert_eq!(id, format!("an-{START}-1"));
    l.unveraendert(&vorher, "the request writes nothing");
    // B sees the request with its content
    let e = l.lauf(B, START + 1, &json!({"art": "Offene", "fassung": 1}));
    assert_eq!(e.code, None);
    assert_eq!(
        e.mehr,
        Some(Mehr::Offene(vec![
            json!({"antrag": id, "antragsteller": "konto-admin", "basis": sha_alt(),
                                      "bis_ms": START + FRIST_MS, "inhalt": locker(), "neu": sha_locker()})
        ]))
    );
    assert_eq!(e.zeile(), "werkbank-vorgabe: offene");
    // B confirms: the file is the loosening
    let e = l.lauf(B, START + 2, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!((e.code, e.sha256.clone()), (None, Some(sha_locker())));
    assert_eq!(e.mehr, Some(Mehr::Bestaetigt { antrag: id.clone() }));
    assert_eq!(
        e.zeile(),
        format!("werkbank-vorgabe: bestaetigt und ersetzt: {id}")
    );
    assert_eq!(
        e.antwort(),
        format!("{{\"code\": null, \"sha256\": \"{}\"}}\n", sha_locker()).into_bytes()
    );
    assert_eq!(l.bytes(), bytes_der(&locker()));
    assert_eq!(namen(&l.orte.ordner), vec![NAME.to_owned()]);
    let m = std::fs::metadata(l.orte.ordner.join(NAME)).expect("stat");
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o777,
        0o644
    );
    // the counter-check: the same loosening as `Ersetzen` of A alone stays refused (H10a)
    let mut l = Lage::neu("gegenprobe");
    let vorher = l.bytes();
    let a = l.ersetzen(&locker());
    assert_eq!(l.lauf(A, START, &a).code, Some(Code::LockerungNichtBefugt));
    l.unveraendert(&vorher, "Ersetzen of one admin");
}

#[test]
fn antwort_auf_den_antrag() {
    let mut l = Lage::neu("antwort");
    let a = l.beantragen(&locker());
    let e = l.lauf(A, START, &a);
    let soll = format!(
        "{{\"antrag\": \"an-{START}-1\", \"bis_ms\": {}, \"code\": null, \"neu\": \"{}\", \"sha256\": null}}\n",
        START + FRIST_MS,
        sha_locker()
    );
    assert_eq!(String::from_utf8(e.antwort()).expect("utf8"), soll);
    // a refusal has the one form of every kind of request
    let e = l.lauf(A, START, &a);
    assert_eq!(e.code, None, "A replaces its own request");
    let e = l.lauf(NUTZER, START, &a);
    assert_eq!(
        e.antwort(),
        b"{\"code\": \"firmenvorgabe.partner_nicht_admin\", \"sha256\": null}\n"
    );
}

#[test]
fn eigene_bestaetigung_ist_abgelehnt() {
    let mut l = Lage::neu("eigene");
    let vorher = l.bytes();
    let id = l.antrag_von_a(START);
    let e = l.lauf(A, START + 1, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(
        (e.code, e.sha256.clone(), e.mehr.clone()),
        (Some(Code::EigeneBestaetigung), None, None)
    );
    l.unveraendert(&vorher, "own confirmation");
    // the request stays: B confirms it afterwards (counter-check)
    let e = l.lauf(B, START + 2, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(e.code, None);
    assert_eq!(l.bytes(), bytes_der(&locker()));
}

#[test]
fn zweite_bestaetigung_ist_abgelehnt() {
    let mut l = Lage::neu("zweimal");
    let id = l.antrag_von_a(START);
    assert_eq!(
        l.lauf(B, START + 1, &bestaetigen(&id, &sha_alt(), &sha_locker()))
            .code,
        None
    );
    let nachher = l.bytes();
    // the same confirmation again, now against the new file as well: unknown, the request is used
    for basis in [sha_alt(), sha(&nachher)] {
        let e = l.lauf(B, START + 2, &bestaetigen(&id, &basis, &sha_locker()));
        assert_eq!(e.code, Some(Code::AntragUnbekannt), "{basis}");
        l.unveraendert(&nachher, "second confirmation");
    }
    // an id that was never given
    let e = l.lauf(
        B,
        START + 2,
        &bestaetigen(&format!("an-{START}-9"), &sha(&nachher), &sha_locker()),
    );
    assert_eq!(e.code, Some(Code::AntragUnbekannt));
    l.unveraendert(&nachher, "unknown id");
}

#[test]
fn nach_ablauf_der_frist_abgelehnt() {
    let mut l = Lage::neu("frist");
    let vorher = l.bytes();
    let id = l.antrag_von_a(START);
    // B sees nothing at the end of the deadline
    let e = l.lauf(B, START + FRIST_MS, &json!({"art": "Offene", "fassung": 1}));
    assert_eq!(e.mehr, Some(Mehr::Offene(vec![])));
    let e = l.lauf(
        B,
        START + FRIST_MS,
        &bestaetigen(&id, &sha_alt(), &sha_locker()),
    );
    assert_eq!(e.code, Some(Code::AntragAbgelaufen));
    l.unveraendert(&vorher, "run out");
    // the request is dropped, also for a clock that went back
    let e = l.lauf(B, START + 1, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(e.code, Some(Code::AntragUnbekannt));
    l.unveraendert(&vorher, "dropped");
    // the counter-check: 1 ms before the end the confirmation goes through
    let id = l.antrag_von_a(START + 10);
    let e = l.lauf(
        B,
        START + 10 + FRIST_MS - 1,
        &bestaetigen(&id, &sha_alt(), &sha_locker()),
    );
    assert_eq!(e.code, None);
    assert_eq!(l.bytes(), bytes_der(&locker()));
}

#[test]
fn anderer_hash_ist_abgelehnt() {
    let mut l = Lage::neu("hash");
    let vorher = l.bytes();
    let id = l.antrag_von_a(START);
    let fremd = sha(&bytes_der(&strenger()));
    for (basis, neu) in [
        (sha_alt(), fremd.clone()),
        (fremd.clone(), sha_locker()),
        (fremd.clone(), fremd),
    ] {
        let e = l.lauf(B, START + 1, &bestaetigen(&id, &basis, &neu));
        assert_eq!(e.code, Some(Code::AntragAnders), "{basis} {neu}");
        l.unveraendert(&vorher, "another hash");
    }
    // the request stays: the exact names go through (counter-check)
    assert_eq!(
        l.lauf(B, START + 2, &bestaetigen(&id, &sha_alt(), &sha_locker()))
            .code,
        None
    );
    assert_eq!(l.bytes(), bytes_der(&locker()));
}

#[test]
fn veraltete_basis_ist_abgelehnt() {
    let mut l = Lage::neu("veraltet");
    let id = l.antrag_von_a(START);
    // B narrows in between; a narrowing needs no request
    let a = l.ersetzen(&strenger());
    assert_eq!(l.lauf(B, START + 1, &a).code, None);
    let nachher = l.bytes();
    assert_eq!(nachher, bytes_der(&strenger()));
    let e = l.lauf(B, START + 2, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(e.code, Some(Code::AntragVeraltet));
    l.unveraendert(&nachher, "stale basis");
    // the request is dropped
    let e = l.lauf(B, START + 3, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(e.code, Some(Code::AntragUnbekannt));
    l.unveraendert(&nachher, "dropped");
    // a change of root by hand gives the same (counter-check without the helper)
    let mut l = Lage::neu("veraltet-root");
    let id = l.antrag_von_a(START);
    let von_hand = json!({"admins": ["konto-admin", "konto-admin-zwei"], "leseklassen": [], "werte": {"optionen.inventar": true}});
    std::fs::write(l.orte.ordner.join(NAME), bytes_der(&von_hand)).expect("by hand");
    let e = l.lauf(B, START + 1, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(e.code, Some(Code::AntragVeraltet));
    l.unveraendert(&bytes_der(&von_hand), "changed by hand");
}

#[test]
fn b_nicht_in_admins_ist_abgelehnt() {
    let mut l = Lage::neu("nichtadmin");
    let vorher = l.bytes();
    let id = l.antrag_von_a(START);
    // a user who is no admin: H5, before one byte of the request is read
    let mut gelesen = false;
    let mut d = Gestoert::neu(&[]);
    d.eigner.clone_from(&l.eigner);
    let p = Partner {
        uid: Some(NUTZER),
        eingeschlossen: false,
    };
    let e = helfer::bearbeiten_mit(
        &l.orte,
        &d,
        &konten(),
        p,
        &mut l.antraege,
        || START + 1,
        || {
            gelesen = true;
            Ok(serde_json::to_vec(&bestaetigen(&id, &sha_alt(), &sha_locker())).expect("json"))
        },
    );
    assert_eq!((e.code, gelesen), (Some(Code::PartnerNichtAdmin), false));
    l.unveraendert(&vorher, "B no admin");
    // the account of A now has another uid (NSS): A is no admin of the valid file any more
    let anders = Tabelle(vec![
        ("konto-admin".into(), 1009),
        ("konto-admin-zwei".into(), B),
        ("konto-nutzer".into(), NUTZER),
        ("konto-frueher".into(), A),
    ]);
    let e = l.lauf_mit(
        &anders,
        &[],
        B,
        START + 2,
        &bestaetigen(&id, &sha_alt(), &sha_locker()),
    );
    assert_eq!(e.code, Some(Code::AntragstellerNichtAdmin));
    l.unveraendert(&vorher, "A no admin");
    assert_eq!(
        l.lauf(B, START + 3, &bestaetigen(&id, &sha_alt(), &sha_locker()))
            .code,
        Some(Code::AntragUnbekannt),
        "the request is dropped"
    );
    // the counter-check: with the accounts as before a new request goes through
    let id = l.antrag_von_a(START + 4);
    assert_eq!(
        l.lauf(B, START + 5, &bestaetigen(&id, &sha_alt(), &sha_locker()))
            .code,
        None
    );
}

#[test]
fn verschaerfung_braucht_keinen_antrag() {
    let mut l = Lage::neu("strenger");
    let vorher = l.bytes();
    // a request for a narrowing is refused; the narrowing goes as `Ersetzen` of one admin
    let a = l.beantragen(&strenger());
    assert_eq!(l.lauf(A, START, &a).code, Some(Code::AntragOhneLockerung));
    l.unveraendert(&vorher, "request without loosening");
    assert_eq!(l.antraege.alle(), []);
    let a = l.ersetzen(&strenger());
    let e = l.lauf(A, START, &a);
    assert_eq!((e.code, e.mehr), (None, None));
    assert_eq!(l.bytes(), bytes_der(&strenger()));
    // a request goes through H9 and H10 as `Ersetzen`
    let mut l = Lage::neu("strenger-h9");
    let vorher = l.bytes();
    let mut a = l.beantragen(&locker());
    a["basis"] = json!(sha(b"anders"));
    assert_eq!(l.lauf(A, START, &a).code, Some(Code::Veraltet));
    let mut neu = locker();
    neu["admins"] = json!(["konto-admin"]);
    let a = l.beantragen(&neu);
    assert_eq!(l.lauf(A, START, &a).code, Some(Code::AdminsGeaendert));
    l.unveraendert(&vorher, "H9 and H10");
    assert_eq!(l.antraege.alle(), []);
}

#[test]
fn schreibfehler_bei_der_bestaetigung_verbraucht_den_antrag() {
    let mut l = Lage::neu("schreibfehler");
    let vorher = l.bytes();
    let id = l.antrag_von_a(START);
    let e = l.lauf_mit(
        &konten(),
        &["rename"],
        B,
        START + 1,
        &bestaetigen(&id, &sha_alt(), &sha_locker()),
    );
    assert_eq!(e.code, Some(Code::RenameFehlgeschlagen));
    l.unveraendert(&vorher, "rename");
    // used once: a new request is needed
    let e = l.lauf(B, START + 2, &bestaetigen(&id, &sha_alt(), &sha_locker()));
    assert_eq!(e.code, Some(Code::AntragUnbekannt));
    l.unveraendert(&vorher, "used");
}

#[test]
fn hoechstens_acht_antraege_anderer_admins() {
    let viele: Vec<String> = (0..10).map(|i| format!("konto-a{i}")).collect();
    let k = Tabelle(
        viele
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), 2000 + u32::try_from(i).expect("small")))
            .collect(),
    );
    let ort = Ort::neu("bestaetigung-voll");
    let e = ort.0.join("e");
    let v = e.join("vorgabe");
    std::fs::create_dir_all(&v).expect("folders");
    let alt = json!({"admins": viele, "leseklassen": []});
    let mut neu = alt.clone();
    neu["leseklassen"] = json!([{"ebene": "gruppe", "wer": "g", "klasse": "intern"}]);
    std::fs::write(v.join(NAME), bytes_der(&alt)).expect("file");
    modus(&v.join(NAME), 0o644);
    modus(&v, 0o755);
    modus(&e, 0o755);
    let mut d = Gestoert::neu(&[]);
    d.eigner_von(&e, 0);
    let orte = Orte {
        ordner: v,
        name: NAME.into(),
        eltern: vec![e],
        helfer_uid: HELFER_UID,
        dienst_uid: None,
    };
    let mut s = Antraege::neu(START);
    let a =
        json!({"art": "Beantragen", "fassung": 1, "basis": sha(&bytes_der(&alt)), "inhalt": neu});
    let mut einmal = |uid: u32, zeit: u64| {
        let roh = serde_json::to_vec(&a).expect("json");
        let p = Partner {
            uid: Some(uid),
            eingeschlossen: false,
        };
        helfer::bearbeiten_mit(&orte, &d, &k, p, &mut s, || zeit, || Ok(roh)).code
    };
    for uid in 2000..2008 {
        assert_eq!(einmal(uid, START), None, "{uid}");
    }
    assert_eq!(einmal(2008, START), Some(Code::AntraegeVoll));
    assert_eq!(
        einmal(2007, START),
        None,
        "an admin with an open request replaces it"
    );
    assert_eq!(
        einmal(2009, START + FRIST_MS),
        None,
        "run out requests make room"
    );
    assert_eq!(
        std::fs::read(orte.ordner.join(NAME)).expect("file"),
        bytes_der(&alt)
    );
}

#[test]
fn form_der_neuen_arten() {
    let mut l = Lage::neu("form");
    let vorher = l.bytes();
    let gut = bestaetigen(&format!("an-{START}-1"), &sha_alt(), &sha_locker());
    let mut falsch = vec![
        json!({"art": "Offene", "fassung": 1, "mehr": 1}),
        json!({"art": "Offene", "fassung": 2}),
        json!({"art": "Offene"}),
        json!({"art": "Beantragen", "fassung": 1, "basis": sha_alt()}),
        json!({"art": "Beantragen", "fassung": 1, "basis": "alt", "inhalt": locker()}),
    ];
    for (k, w) in [
        ("antrag", json!("")),
        ("antrag", json!("a".repeat(65))),
        ("antrag", json!("an 1")),
        ("antrag", json!(1)),
        ("basis", json!("alt")),
        ("neu", json!(sha_locker().to_uppercase())),
        ("fassung", json!(2)),
    ] {
        let mut x = gut.clone();
        x[k] = w;
        falsch.push(x);
    }
    let mut x = gut.clone();
    x["inhalt"] = locker();
    falsch.push(x);
    for k in ["antrag", "basis", "neu"] {
        let mut x = gut.clone();
        x.as_object_mut().expect("object").remove(k);
        falsch.push(x);
    }
    for x in falsch {
        assert_eq!(
            l.lauf(B, START, &x).code,
            Some(Code::AnfrageUngueltig),
            "{x}"
        );
        l.unveraendert(&vorher, "form");
    }
    // the counter-check: the good form reaches H10c
    assert_eq!(l.lauf(B, START, &gut).code, Some(Code::AntragUnbekannt));
    let x = json!({"art": "Bestaetigen", "fassung": 1, "antrag": "a".repeat(64), "basis": sha_alt(), "neu": sha_locker()});
    assert_eq!(
        l.lauf(B, START, &x).code,
        Some(Code::AntragUnbekannt),
        "64 characters"
    );
}

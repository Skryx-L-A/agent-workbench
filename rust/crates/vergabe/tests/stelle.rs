//! The assignment point against the rows of the contract vergabe, section 10 (VG-01 to VG-19), as far as the core carries
//! them. Keys come from fixed seeds; they are invented.
#![allow(
    clippy::many_single_char_names,
    reason = "short names of the steps: w world, v assignment, a answer, n message, s start structure"
)]

use ed25519_compact::{KeyPair, Seed};
use serde_json::{Map, Value, json};
use vergabe::form::{
    AntwortFehler, Signierer, antwort_gilt, geraet_von, lies_streng, schluessel_text,
    unterschreiben,
};
use vergabe::stelle::{Anforderung, Stelle, Wer};

const T0: i64 = 1_765_843_200_000;
const PERSON: &str = "ps_0123456789abcdef0123456789abcdef";
const ANDERE: &str = "ps_fedcba9876543210fedcba9876543210";
const CODE: &str = "kc-abcdefghijklmnopqrstuvwxyz-0123456789abcdef0123456789abcdef";

struct Schluessel(KeyPair);

impl Schluessel {
    fn aus(n: u8) -> Schluessel {
        Schluessel(KeyPair::from_seed(Seed::new([n; 32])))
    }

    fn oeffentlich(&self) -> [u8; 32] {
        *self.0.pk
    }
}

impl Signierer for Schluessel {
    fn signiere(&self, nachricht: &[u8]) -> [u8; 64] {
        *self.0.sk.sign(nachricht, None)
    }
}

fn sha(text: &str) -> String {
    formate::kette::sha256_hex(text.as_bytes())
}

fn bytes(obj: &Value, s: &Schluessel) -> Vec<u8> {
    let Value::Object(o) = obj.clone() else {
        panic!("kein Objekt");
    };
    let signiert = unterschreiben(o, s).expect("signierbar");
    formate::kette::kanonisch(&Value::Object(signiert))
        .expect("kanonisch")
        .into_bytes()
}

fn code_von(a: &Value) -> Option<&str> {
    a.get("code").and_then(Value::as_str)
}

fn ergebnis(a: &Value) -> Option<&str> {
    a.get("ergebnis").and_then(Value::as_str)
}

fn start() -> Map<String, Value> {
    let Value::Object(o) = json!({"fassung": 1, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-intern",
        "kunde": null, "arbeitsordner": "/srv/beispiel/projekt"})
    else {
        panic!("kein Objekt");
    };
    o
}

/// A coupled device: the assignment point, the server key, the device key, its identifier and the next `folge`.
struct Welt {
    stelle: Stelle,
    server: Schluessel,
    geraet: Schluessel,
    id: String,
    folge: i64,
}

impl Welt {
    fn gekoppelt() -> Welt {
        let server = Schluessel::aus(1);
        let geraet = Schluessel::aus(2);
        let mut stelle = Stelle::neu(T0, server.oeffentlich());
        stelle.code_anlegen(&sha(CODE), PERSON, T0).expect("Code");
        let a = stelle.anfrage(
            &bytes(
                &json!({"art": "kopplung", "fassung": 1, "code": CODE,
                    "schluessel": schluessel_text(&geraet.oeffentlich()), "folge": 1, "zeit_ms": T0}),
                &geraet,
            ),
            T0,
            &server,
        );
        assert_eq!(ergebnis(&a), Some("wartet"), "{a}");
        let kp = a
            .get("kopplung")
            .and_then(Value::as_str)
            .expect("kopplung")
            .to_owned();
        stelle
            .kopplung_entscheiden(&kp, PERSON, true, T0 + 1, T0 + 2)
            .expect("bestaetigt");
        let id = geraet_von(&geraet.oeffentlich());
        let a = stelle.anfrage(
            &bytes(
                &json!({"art": "kopplung_stand", "fassung": 1, "kopplung": kp, "geraet": id, "folge": 2,
                    "zeit_ms": T0 + 3}),
                &geraet,
            ),
            T0 + 3,
            &server,
        );
        assert_eq!(ergebnis(&a), Some("gekoppelt"), "{a}");
        assert_eq!(
            a.get("schluessel").and_then(Value::as_str),
            Some(schluessel_text(&server.oeffentlich()).as_str())
        );
        Welt {
            stelle,
            server,
            geraet,
            id,
            folge: 3,
        }
    }

    fn anfrage(&mut self, mut obj: Value, jetzt: i64) -> Value {
        obj["folge"] = json!(self.folge);
        obj["zeit_ms"] = json!(jetzt);
        obj["geraet"] = json!(self.id);
        obj["fassung"] = json!(1);
        self.folge += 1;
        let b = bytes(&obj, &self.geraet);
        self.stelle.anfrage(&b, jetzt, &self.server)
    }

    fn abholen(&mut self, jetzt: i64) -> Value {
        self.anfrage(json!({"art": "abholen"}), jetzt)
    }

    fn ausgang(
        &mut self,
        vergabe: &str,
        ergebnis: &str,
        code: &Value,
        sitzung: &Value,
        jetzt: i64,
    ) -> Value {
        self.anfrage(
            json!({"art": "ausgang", "vergabe": vergabe, "ergebnis": ergebnis, "code": code, "sitzung": sitzung}),
            jetzt,
        )
    }

    fn vergeben(&mut self, jetzt: i64) -> String {
        let s = start();
        let anf = Anforderung {
            person: PERSON,
            geraet: &self.id,
            start: &s,
            pfadform: start::Pfadform::Posix,
            gueltig_ms: 60_000,
        };
        self.stelle
            .ausstellen(&anf, jetzt, &self.server)
            .expect("ausgestellt")
    }
}

#[test]
fn vg01_coupling_with_a_fresh_confirmation() {
    let w = Welt::gekoppelt();
    assert_eq!(w.folge, 3);
}

#[test]
fn vg02_vg03_a_code_counts_once_and_within_its_deadline() {
    let mut w = Welt::gekoppelt();
    let neu = Schluessel::aus(3);
    let zweimal = bytes(
        &json!({"art": "kopplung", "fassung": 1, "code": CODE, "schluessel": schluessel_text(&neu.oeffentlich()),
            "folge": 1, "zeit_ms": T0 + 10}),
        &neu,
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(&zweimal, T0 + 10, &w.server)),
        Some("vg.code_ungueltig")
    );
    let spaet = "kc-bbcdefghijklmnopqrstuvwxyz-0123456789abcdef0123456789abcdef";
    w.stelle
        .code_anlegen(&sha(spaet), PERSON, T0)
        .expect("Code");
    let b = bytes(
        &json!({"art": "kopplung", "fassung": 1, "code": spaet, "schluessel": schluessel_text(&neu.oeffentlich()),
            "folge": 1, "zeit_ms": T0 + 600_000}),
        &neu,
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(&b, T0 + 600_000, &w.server)),
        Some("vg.code_ungueltig")
    );
}

#[test]
fn vg04_vg05_vg06_confirmation_rules() {
    let server = Schluessel::aus(1);
    let geraet = Schluessel::aus(2);
    let fremd = Schluessel::aus(9);
    let mut s = Stelle::neu(T0, server.oeffentlich());
    s.code_anlegen(&sha(CODE), PERSON, T0).expect("Code");
    // VG-06: signed by a key other than `schluessel`: refused, the code stays unused.
    let falsch = bytes(
        &json!({"art": "kopplung", "fassung": 1, "code": CODE, "schluessel": schluessel_text(&geraet.oeffentlich()),
            "folge": 1, "zeit_ms": T0}),
        &fremd,
    );
    assert_eq!(
        code_von(&s.anfrage(&falsch, T0, &server)),
        Some("vg.signatur")
    );
    let gut = bytes(
        &json!({"art": "kopplung", "fassung": 1, "code": CODE, "schluessel": schluessel_text(&geraet.oeffentlich()),
            "folge": 1, "zeit_ms": T0}),
        &geraet,
    );
    let a = s.anfrage(&gut, T0 + 5, &server);
    let kp = a
        .get("kopplung")
        .and_then(Value::as_str)
        .expect("kopplung")
        .to_owned();
    // VG-04: a sign-in from before the start of the coupling does not confirm.
    assert_eq!(
        s.kopplung_entscheiden(&kp, PERSON, true, T0 + 5, T0 + 6)
            .map_err(vergabe::codes::Code::code),
        Err("vg.anmeldung_alt")
    );
    assert_eq!(
        s.kopplung_entscheiden(&kp, ANDERE, true, T0 + 7, T0 + 8)
            .map_err(vergabe::codes::Code::code),
        Err("vg.person_fremd")
    );
    // VG-05: the human refuses.
    s.kopplung_entscheiden(&kp, PERSON, false, T0 + 7, T0 + 8)
        .expect("abgelehnt");
    let stand = bytes(
        &json!({"art": "kopplung_stand", "fassung": 1, "kopplung": kp, "geraet": geraet_von(&geraet.oeffentlich()),
            "folge": 2, "zeit_ms": T0 + 9}),
        &geraet,
    );
    assert_eq!(
        code_von(&s.anfrage(&stand, T0 + 9, &server)),
        Some("vg.kopplung_abgelehnt")
    );
}

#[test]
fn vg07_vg08_fetch_gives_the_same_assignment_until_an_outcome() {
    let mut w = Welt::gekoppelt();
    assert_eq!(ergebnis(&w.abholen(T0 + 10)), Some("leer"));
    let v = w.vergeben(T0 + 11);
    for _ in 0..2 {
        let a = w.abholen(T0 + 12);
        assert_eq!(ergebnis(&a), Some("nachricht"));
        let n = a.get("nachricht").expect("nachricht");
        assert_eq!(n.get("vergabe").and_then(Value::as_str), Some(v.as_str()));
        // The runner checks the signature with the key of the coupling.
        let roh = formate::kette::kanonisch(n).expect("kanonisch");
        let Some(Value::Object(o)) = lies_streng(roh.as_bytes()) else {
            panic!("kein Objekt");
        };
        assert!(vergabe::form::signatur_gilt(&o, &w.server.oeffentlich()));
    }
    let a = w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 13);
    assert_eq!(ergebnis(&a), Some("angenommen"), "{a}");
    assert_eq!(ergebnis(&w.abholen(T0 + 14)), Some("leer"));
}

#[test]
fn vg09_vg10_sequence_and_clock() {
    let mut w = Welt::gekoppelt();
    let b = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": w.id, "folge": 2, "zeit_ms": T0 + 10}),
        &w.geraet,
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(&b, T0 + 10, &w.server)),
        Some("vg.folge")
    );
    let b = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": w.id, "folge": 9, "zeit_ms": T0}),
        &w.geraet,
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(&b, T0 + 60_001, &w.server)),
        Some("vg.zeit")
    );
    // A refusal does not move the sequence: folge 9 still counts.
    let b = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": w.id, "folge": 9, "zeit_ms": T0 + 60_001}),
        &w.geraet,
    );
    assert_eq!(
        ergebnis(&w.stelle.anfrage(&b, T0 + 60_001, &w.server)),
        Some("leer")
    );
}

#[test]
fn vg11_vg12_vg13_vg14_outcomes() {
    let mut w = Welt::gekoppelt();
    let v = w.vergeben(T0 + 10);
    let v2 = w.vergeben(T0 + 10);
    assert_eq!(
        code_von(&w.ausgang(&v2, "beendet", &Value::Null, &json!("s-2"), T0 + 11)),
        Some("vg.ausgang_reihenfolge")
    );
    assert_eq!(
        ergebnis(&w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 12)),
        Some("angenommen")
    );
    assert_eq!(
        ergebnis(&w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 13)),
        Some("bekannt")
    );
    assert_eq!(
        code_von(&w.ausgang(&v, "gestartet", &Value::Null, &json!("s-2"), T0 + 14)),
        Some("vg.ausgang_widerspruch")
    );
    assert_eq!(
        code_von(&w.ausgang("vg-1-99", "gestartet", &Value::Null, &json!("s-1"), T0 + 15)),
        Some("vg.vergabe_unbekannt")
    );
    assert_eq!(
        code_von(&w.ausgang(&v, "gestartet", &json!("x"), &json!("s-1"), T0 + 16)),
        Some("vg.form")
    );
}

#[test]
fn vg15_revocation_waits_for_the_end_outcome() {
    let mut w = Welt::gekoppelt();
    let v = w.vergeben(T0 + 10);
    assert_eq!(ergebnis(&w.abholen(T0 + 11)), Some("nachricht"));
    assert_eq!(
        ergebnis(&w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 12)),
        Some("angenommen")
    );
    let id = w.id.clone();
    w.stelle
        .widerrufen(&id, Wer::Person(PERSON), T0 + 13, &w.server)
        .expect("Widerruf");
    let a = w.abholen(T0 + 14);
    let n = a.get("nachricht").expect("Abbruch bereit");
    assert_eq!(n.get("art").and_then(Value::as_str), Some("abbrechen"));
    let s = start();
    let anf = Anforderung {
        person: PERSON,
        geraet: &id,
        start: &s,
        pfadform: start::Pfadform::Posix,
        gueltig_ms: 60_000,
    };
    assert_eq!(
        w.stelle
            .ausstellen(&anf, T0 + 15, &w.server)
            .map_err(vergabe::codes::Code::code),
        Err("vg.widerrufen")
    );
    assert_eq!(
        ergebnis(&w.ausgang(&v, "abgebrochen", &Value::Null, &json!("s-1"), T0 + 16)),
        Some("angenommen")
    );
    assert_eq!(code_von(&w.abholen(T0 + 17)), Some("vg.widerrufen"));
}

#[test]
fn vg16_revocation_ends_after_its_deadline() {
    let mut w = Welt::gekoppelt();
    let _v = w.vergeben(T0 + 10);
    assert_eq!(ergebnis(&w.abholen(T0 + 11)), Some("nachricht"));
    let id = w.id.clone();
    w.stelle
        .widerrufen(&id, Wer::Admin, T0 + 12, &w.server)
        .expect("Widerruf");
    assert_eq!(ergebnis(&w.abholen(T0 + 13)), Some("nachricht"));
    assert_eq!(
        code_von(&w.abholen(T0 + 12 + 600_000)),
        Some("vg.widerrufen")
    );
}

#[test]
fn vg17_vg18_no_assignment_with_a_session_or_for_another_person() {
    let mut w = Welt::gekoppelt();
    let mut s = start();
    s.insert("sitzung".into(), json!("s-9"));
    let id = w.id.clone();
    let anf = Anforderung {
        person: PERSON,
        geraet: &id,
        start: &s,
        pfadform: start::Pfadform::Posix,
        gueltig_ms: 60_000,
    };
    assert_eq!(
        w.stelle
            .ausstellen(&anf, T0 + 10, &w.server)
            .map_err(vergabe::codes::Code::code),
        Err("start.sitzung_nicht_erlaubt")
    );
    let s = start();
    let anf = Anforderung {
        person: ANDERE,
        geraet: &id,
        start: &s,
        pfadform: start::Pfadform::Posix,
        gueltig_ms: 60_000,
    };
    assert_eq!(
        w.stelle
            .ausstellen(&anf, T0 + 11, &w.server)
            .map_err(vergabe::codes::Code::code),
        Err("vg.person_fremd")
    );
    let anf = Anforderung {
        person: PERSON,
        geraet: &id,
        start: &s,
        pfadform: start::Pfadform::Posix,
        gueltig_ms: 600_001,
    };
    assert_eq!(
        w.stelle
            .ausstellen(&anf, T0 + 12, &w.server)
            .map_err(vergabe::codes::Code::code),
        Err("vg.frist")
    );
}

#[test]
fn an_abort_before_the_fetch_ends_the_assignment_without_a_message() {
    let mut w = Welt::gekoppelt();
    let v = w.vergeben(T0 + 10);
    w.stelle
        .abbrechen(PERSON, &v, T0 + 11, &w.server)
        .expect("Abbruch");
    assert_eq!(ergebnis(&w.abholen(T0 + 12)), Some("leer"));
    assert_eq!(
        w.stelle
            .abbrechen(PERSON, &v, T0 + 13, &w.server)
            .map_err(vergabe::codes::Code::code),
        Err("vg.bereits_beendet")
    );
    assert_eq!(
        ergebnis(&w.ausgang(&v, "abgebrochen", &Value::Null, &Value::Null, T0 + 14)),
        Some("bekannt")
    );
}

#[test]
fn an_abort_may_be_the_first_outcome() {
    let mut w = Welt::gekoppelt();
    let v = w.vergeben(T0 + 10);
    assert_eq!(ergebnis(&w.abholen(T0 + 11)), Some("nachricht"));
    assert_eq!(
        ergebnis(&w.ausgang(&v, "abgebrochen", &Value::Null, &Value::Null, T0 + 12)),
        Some("angenommen")
    );
    assert_eq!(
        code_von(&w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 13)),
        Some("vg.ausgang_widerspruch")
    );
}

#[test]
fn an_unknown_device_and_a_wrong_version_are_refused_in_order() {
    let mut w = Welt::gekoppelt();
    let fremd = Schluessel::aus(7);
    let b = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": geraet_von(&fremd.oeffentlich()), "folge": 1,
            "zeit_ms": T0}),
        &fremd,
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(&b, T0, &w.server)),
        Some("vg.nicht_gekoppelt")
    );
    let b = bytes(
        &json!({"art": "abholen", "fassung": 2, "geraet": geraet_von(&fremd.oeffentlich()), "folge": 1,
            "zeit_ms": T0}),
        &fremd,
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(&b, T0, &w.server)),
        Some("vg.fassung_unbekannt")
    );
    assert_eq!(
        code_von(&w.stelle.anfrage(b"{\"art\":\"abholen\"", T0, &w.server)),
        Some("vg.form")
    );
}

/// Whether `a` counts in the runner: signed by the assignment point and bound to `geraet` and `folge` (contract vergabe,
/// section 15).
fn gebunden(a: &Value, geraet: &str, folge: i64, server: &Schluessel) -> Result<(), AntwortFehler> {
    let Value::Object(o) = a else {
        panic!("kein Objekt");
    };
    antwort_gilt(o, geraet, folge, &server.oeffentlich())
}

/// Whether `a` counts in the runner as the answer to the last request of `w`.
fn zuletzt_gebunden(w: &Welt, a: &Value) -> Result<(), AntwortFehler> {
    gebunden(a, &w.id, w.folge - 1, &w.server)
}

#[test]
fn every_answer_to_the_device_is_bound_to_its_request_and_signed() {
    let mut w = Welt::gekoppelt();
    let a = w.abholen(T0 + 10);
    assert_eq!(ergebnis(&a), Some("leer"));
    assert_eq!(zuletzt_gebunden(&w, &a), Ok(()));
    let v = w.vergeben(T0 + 11);
    let a = w.abholen(T0 + 12);
    assert_eq!(ergebnis(&a), Some("nachricht"));
    assert_eq!(zuletzt_gebunden(&w, &a), Ok(()));
    let a = w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 13);
    assert_eq!(ergebnis(&a), Some("angenommen"));
    assert_eq!(zuletzt_gebunden(&w, &a), Ok(()));
    let a = w.ausgang(&v, "gestartet", &Value::Null, &json!("s-1"), T0 + 14);
    assert_eq!(ergebnis(&a), Some("bekannt"));
    assert_eq!(zuletzt_gebunden(&w, &a), Ok(()));
    let a = w.ausgang(&v, "gestartet", &Value::Null, &json!("s-2"), T0 + 15);
    assert_eq!(code_von(&a), Some("vg.ausgang_widerspruch"));
    assert_eq!(zuletzt_gebunden(&w, &a), Ok(()));
    // A refusal of stage 6 is bound to the `folge` of its own request, not to the highest one.
    let b = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": w.id, "folge": 2, "zeit_ms": T0 + 16}),
        &w.geraet,
    );
    let a = w.stelle.anfrage(&b, T0 + 16, &w.server);
    assert_eq!(code_von(&a), Some("vg.folge"));
    assert_eq!(gebunden(&a, &w.id, 2, &w.server), Ok(()));
    assert_eq!(
        gebunden(&a, &w.id, w.folge - 1, &w.server),
        Err(AntwortFehler::Folge)
    );
}

#[test]
fn an_answer_is_signed_only_for_a_request_with_a_valid_signature_of_its_device() {
    let mut w = Welt::gekoppelt();
    let fremd = Schluessel::aus(9);
    let ohne_signatur = |a: &Value| a.get("signatur").is_none() && a.get("geraet").is_none();
    // Stage 1: nothing to bind to.
    let a = w.stelle.anfrage(b"{\"art\":\"abholen\"", T0, &w.server);
    assert_eq!(code_von(&a), Some("vg.form"));
    assert!(ohne_signatur(&a), "{a}");
    // The device of the request, but the signature of another key: nobody gets an answer signed for this device.
    let gefaelscht = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": w.id, "folge": 50, "zeit_ms": T0}),
        &fremd,
    );
    let a = w.stelle.anfrage(&gefaelscht, T0, &w.server);
    assert_eq!(code_von(&a), Some("vg.signatur"));
    assert!(ohne_signatur(&a), "{a}");
    // A device that is not coupled has no key to check with.
    let b = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": geraet_von(&fremd.oeffentlich()), "folge": 1,
            "zeit_ms": T0}),
        &fremd,
    );
    let a = w.stelle.anfrage(&b, T0, &w.server);
    assert_eq!(code_von(&a), Some("vg.nicht_gekoppelt"));
    assert!(ohne_signatur(&a), "{a}");
    // After the revocation: signed for the device itself, unsigned for a forged request.
    let id = w.id.clone();
    w.stelle
        .widerrufen(&id, Wer::Admin, T0 + 1, &w.server)
        .expect("Widerruf");
    let gefaelscht = bytes(
        &json!({"art": "abholen", "fassung": 1, "geraet": w.id, "folge": 51, "zeit_ms": T0 + 2}),
        &fremd,
    );
    let a = w.stelle.anfrage(&gefaelscht, T0 + 2, &w.server);
    assert_eq!(code_von(&a), Some("vg.widerrufen"));
    assert!(ohne_signatur(&a), "{a}");
    let a = w.abholen(T0 + 3);
    assert_eq!(code_von(&a), Some("vg.widerrufen"));
    assert_eq!(zuletzt_gebunden(&w, &a), Ok(()));
}

#[test]
fn the_answers_of_the_coupling_are_bound_to_the_key_of_the_request() {
    let server = Schluessel::aus(1);
    let geraet = Schluessel::aus(2);
    let fremd = Schluessel::aus(9);
    let id = geraet_von(&geraet.oeffentlich());
    let mut s = Stelle::neu(T0, server.oeffentlich());
    s.code_anlegen(&sha(CODE), PERSON, T0).expect("Code");
    let kopplung = json!({"art": "kopplung", "fassung": 1, "code": CODE,
        "schluessel": schluessel_text(&geraet.oeffentlich()), "folge": 1, "zeit_ms": T0});
    // Signed by another key than `schluessel` (VG-06): refused and unsigned.
    let a = s.anfrage(&bytes(&kopplung, &fremd), T0, &server);
    assert_eq!(code_von(&a), Some("vg.signatur"));
    assert!(a.get("signatur").is_none(), "{a}");
    let a = s.anfrage(&bytes(&kopplung, &geraet), T0, &server);
    assert_eq!(ergebnis(&a), Some("wartet"));
    assert_eq!(gebunden(&a, &id, 1, &server), Ok(()));
    let kp = a
        .get("kopplung")
        .and_then(Value::as_str)
        .expect("kopplung")
        .to_owned();
    s.kopplung_entscheiden(&kp, PERSON, true, T0 + 1, T0 + 2)
        .expect("bestaetigt");
    let stand = json!({"art": "kopplung_stand", "fassung": 1, "kopplung": kp, "geraet": id, "folge": 2,
        "zeit_ms": T0 + 3});
    let a = s.anfrage(&bytes(&stand, &geraet), T0 + 3, &server);
    assert_eq!(ergebnis(&a), Some("gekoppelt"));
    assert_eq!(gebunden(&a, &id, 2, &server), Ok(()));
    assert_eq!(gebunden(&a, &id, 2, &fremd), Err(AntwortFehler::Signatur));
}

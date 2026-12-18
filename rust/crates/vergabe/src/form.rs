//! The shared forms of the contract vergabe, section 4.1: strict JSON, RFC 8785, identifiers, times and Ed25519 over
//! RFC 8785 of an object without its key `signatur`, Base64 with padding.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_compact::{PublicKey, Signature};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// The largest message in bytes (section 4.1).
pub const GROESSTE_NACHRICHT: usize = 65_536;

/// The largest time in ms (the year 9999, as contract 6).
pub const GROESSTE_ZEIT: u64 = 253_402_300_799_999;

/// The largest integer in a signed message: 2^53 - 1. RFC 8785 writes every number as a double; above this two integers
/// share one form and so one signature.
pub const GROESSTE_ZAHL: u64 = (1 << 53) - 1;

/// Signs messages of the assignment point. The key stays in the key store; the core never holds it.
pub trait Signierer {
    /// The 64 bytes of Ed25519 over `nachricht`.
    fn signiere(&self, nachricht: &[u8]) -> [u8; 64];
}

/// The value of `bytes`, or `None` for no UTF-8, a BOM, a syntax error, a duplicate key on any level, text after the value
/// or a number out of range.
#[must_use]
pub fn lies_streng(bytes: &[u8]) -> Option<Value> {
    let mut leser = serde_json::Deserializer::from_slice(bytes);
    let Wert(wert) = Streng.deserialize(&mut leser).ok()?;
    leser.end().ok()?;
    Some(wert)
}

/// The bytes of RFC 8785 of `obj` without the key `signatur`, or `None` if a number in it is not safe.
#[must_use]
pub fn signierte_bytes(obj: &Map<String, Value>) -> Option<Vec<u8>> {
    let mut ohne = obj.clone();
    ohne.remove("signatur");
    let wert = Value::Object(ohne);
    if !zahlen_sicher(&wert) {
        return None;
    }
    formate::kette::kanonisch(&wert)
        .ok()
        .map(String::into_bytes)
}

/// True if `obj` carries in `signatur` a valid Ed25519 signature of `schluessel` over [`signierte_bytes`].
#[must_use]
pub fn signatur_gilt(obj: &Map<String, Value>, schluessel: &[u8; 32]) -> bool {
    let (Some(bytes), Some(sig)) = (
        signierte_bytes(obj),
        obj.get("signatur")
            .and_then(Value::as_str)
            .and_then(signatur_lesen),
    ) else {
        return false;
    };
    PublicKey::new(*schluessel)
        .verify(&bytes, &Signature::new(sig))
        .is_ok()
}

/// `obj` with the key `signatur` set by `s`. `None` if a number in `obj` is not safe.
#[must_use]
pub fn unterschreiben(
    mut obj: Map<String, Value>,
    s: &dyn Signierer,
) -> Option<Map<String, Value>> {
    obj.remove("signatur");
    let bytes = signierte_bytes(&obj)?;
    let sig = s.signiere(&bytes);
    obj.insert("signatur".into(), Value::String(STANDARD.encode(sig)));
    Some(obj)
}

/// Why an answer of the assignment point has no effect in the runner (contract vergabe, section 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntwortFehler {
    /// Not strictly readable, not an object, or without `ok` as a boolean.
    Form,
    /// Without `signatur`: the form before section 15.
    Unsigniert,
    /// The signature is out of form or not one of the key of the assignment point.
    Signatur,
    /// `geraet` is missing or names another device than the request.
    Geraet,
    /// `folge` is missing or not the one of the request: an old answer again.
    Folge,
}

/// `antwort` bound to the request with `geraet` and `folge` and signed by `s` (contract vergabe, section 15). `None` if a
/// number in it is not safe.
#[must_use]
pub fn antwort_binden(
    mut antwort: Map<String, Value>,
    geraet: &str,
    folge: i64,
    s: &dyn Signierer,
) -> Option<Map<String, Value>> {
    antwort.insert("geraet".into(), Value::String(geraet.to_owned()));
    antwort.insert("folge".into(), Value::from(folge));
    unterschreiben(antwort, s)
}

/// The bytes of an answer to the request with `geraet` and `folge`, checked before any effect (contract vergabe, section 15):
/// strictly read, signed with `server_schluessel`, bound to `geraet` and `folge`.
///
/// # Errors
/// [`AntwortFehler`], in this order: form, no signature, signature, device, sequence.
pub fn antwort_pruefen(
    roh: &[u8],
    geraet: &str,
    folge: i64,
    server_schluessel: &[u8; 32],
) -> Result<Map<String, Value>, AntwortFehler> {
    let Some(Value::Object(a)) = lies_streng(roh) else {
        return Err(AntwortFehler::Form);
    };
    antwort_gilt(&a, geraet, folge, server_schluessel)?;
    Ok(a)
}

/// [`antwort_pruefen`] for an answer that is read already.
///
/// # Errors
/// [`AntwortFehler`], in this order: form, no signature, signature, device, sequence.
pub fn antwort_gilt(
    a: &Map<String, Value>,
    geraet: &str,
    folge: i64,
    server_schluessel: &[u8; 32],
) -> Result<(), AntwortFehler> {
    if !matches!(a.get("ok"), Some(Value::Bool(_))) {
        return Err(AntwortFehler::Form);
    }
    if !a.contains_key("signatur") {
        return Err(AntwortFehler::Unsigniert);
    }
    if !signatur_gilt(a, server_schluessel) {
        return Err(AntwortFehler::Signatur);
    }
    if text(a.get("geraet")) != Some(geraet) {
        return Err(AntwortFehler::Geraet);
    }
    if ganzzahl(a.get("folge")) != Some(folge) {
        return Err(AntwortFehler::Folge);
    }
    Ok(())
}

/// The 64 bytes of a signature in its form: 88 characters of Base64 with padding.
#[must_use]
pub fn signatur_lesen(text: &str) -> Option<[u8; 64]> {
    if text.len() != 88 {
        return None;
    }
    STANDARD
        .decode(text)
        .ok()
        .and_then(|b| <[u8; 64]>::try_from(b).ok())
}

/// The 32 bytes of a public key in its form: 44 characters of Base64 with padding.
#[must_use]
pub fn schluessel_lesen(text: &str) -> Option<[u8; 32]> {
    if text.len() != 44 {
        return None;
    }
    STANDARD
        .decode(text)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
}

/// The key in its form: Base64 with padding.
#[must_use]
pub fn schluessel_text(schluessel: &[u8; 32]) -> String {
    STANDARD.encode(schluessel)
}

/// The identifier of a device: sha256 of its public key, lower hex.
#[must_use]
pub fn geraet_von(schluessel: &[u8; 32]) -> String {
    formate::kette::sha256_hex(schluessel)
}

/// The fingerprint of a device key (section 3.2, step 3): the first 8 bytes of the sha256 of the public key as 16 lower hex
/// digits in four groups of four, the groups divided by one space, such as `6668 7aad f862 bd77`. The runner prints it and the
/// surface shows it; both take it from here.
#[must_use]
pub fn fingerabdruck(schluessel: &[u8; 32]) -> String {
    let mut aus = String::with_capacity(19);
    for (i, c) in geraet_von(schluessel).chars().take(16).enumerate() {
        if i > 0 && i % 4 == 0 {
            aus.push(' ');
        }
        aus.push(c);
    }
    aus
}

/// True if every integer in `wert`, on any level, lies within plus or minus [`GROESSTE_ZAHL`].
#[must_use]
pub fn zahlen_sicher(wert: &Value) -> bool {
    match wert {
        Value::Number(n) => match (n.as_u64(), n.as_i64()) {
            (Some(u), _) => u <= GROESSTE_ZAHL,
            (None, Some(i)) => i.unsigned_abs() <= GROESSTE_ZAHL,
            (None, None) => true,
        },
        Value::Array(a) => a.iter().all(zahlen_sicher),
        Value::Object(o) => o.values().all(zahlen_sicher),
        Value::Null | Value::Bool(_) | Value::String(_) => true,
    }
}

/// True if `obj` has exactly the keys `felder`.
#[must_use]
pub fn felder_genau(obj: &Map<String, Value>, felder: &[&str]) -> bool {
    obj.len() == felder.len() && felder.iter().all(|f| obj.contains_key(*f))
}

/// An integer of `wert` (no `1.0`), or `None`.
#[must_use]
pub fn ganzzahl(wert: Option<&Value>) -> Option<i64> {
    let n = wert?.as_number()?;
    if n.is_f64() {
        return None;
    }
    n.as_i64()
}

/// A time of `wert`: an integer from 0 to [`GROESSTE_ZEIT`].
#[must_use]
pub fn zeit(wert: Option<&Value>) -> Option<i64> {
    let z = ganzzahl(wert)?;
    (0..=i64::try_from(GROESSTE_ZEIT).ok()?)
        .contains(&z)
        .then_some(z)
}

/// The text of `wert`, if it is one.
#[must_use]
pub fn text(wert: Option<&Value>) -> Option<&str> {
    wert?.as_str()
}

/// True for `^vg-[0-9]{1,15}-[1-9][0-9]{0,9}$`.
#[must_use]
pub fn ist_vergabe(text: &str) -> bool {
    kennung_mit_zaehler(text, "vg-")
}

/// True for `^kp-[1-9][0-9]{0,9}$`.
#[must_use]
pub fn ist_kopplung(text: &str) -> bool {
    text.strip_prefix("kp-").is_some_and(zaehler_form)
}

/// True for `^ps_[0-9a-f]{32}$`.
#[must_use]
pub fn ist_person(text: &str) -> bool {
    text.strip_prefix("ps_").is_some_and(|r| ist_hex(r, 32))
}

/// True for `^s-[1-9][0-9]{0,8}$`.
#[must_use]
pub fn ist_sitzung(text: &str) -> bool {
    text.strip_prefix("s-").is_some_and(|r| {
        (1..=9).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_digit()) && !r.starts_with('0')
    })
}

/// True for `^kc-[a-z2-7]{26}-[0-9a-f]{32}$` (section 3.1).
#[must_use]
pub fn ist_kopplungscode(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("kc-") else {
        return false;
    };
    let Some((zufall, praefix)) = rest.split_once('-') else {
        return false;
    };
    zufall.len() == 26
        && zufall
            .bytes()
            .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
        && ist_hex(praefix, 32)
}

/// True for exactly `laenge` characters of lower hex.
#[must_use]
pub fn ist_hex(text: &str, laenge: usize) -> bool {
    text.len() == laenge
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The time part and the counter of an identifier `<praefix><zeit>-<n>`, as the inquiry identifier of contract 6.
fn kennung_mit_zaehler(text: &str, praefix: &str) -> bool {
    let Some(rest) = text.strip_prefix(praefix) else {
        return false;
    };
    let Some((z, n)) = rest.split_once('-') else {
        return false;
    };
    (1..=15).contains(&z.len()) && z.bytes().all(|b| b.is_ascii_digit()) && zaehler_form(n)
}

/// True for `^[1-9][0-9]{0,9}$`.
fn zaehler_form(n: &str) -> bool {
    (1..=10).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0')
}

/// A read value. No `Default`: a changed visitor cannot hand back an empty value instead of the read one.
struct Wert(Value);

struct Streng;

impl<'de> DeserializeSeed<'de> for Streng {
    type Value = Wert;

    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Wert, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Streng {
    type Value = Wert;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Wert, E> {
        Ok(Wert(Value::Bool(v)))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Wert, E> {
        Ok(Wert(Value::Number(v.into())))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Wert, E> {
        Ok(Wert(Value::Number(v.into())))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Wert, E> {
        Number::from_f64(v)
            .map(|n| Wert(Value::Number(n)))
            .ok_or_else(|| E::custom("number"))
    }

    fn visit_str<E>(self, v: &str) -> Result<Wert, E> {
        Ok(Wert(Value::String(v.to_owned())))
    }

    fn visit_unit<E>(self) -> Result<Wert, E> {
        Ok(Wert(Value::Null))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Wert, A::Error> {
        let mut liste = Vec::new();
        while let Some(w) = a.next_element_seed(Streng)? {
            liste.push(w.0);
        }
        Ok(Wert(Value::Array(liste)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Wert, A::Error> {
        let mut objekt = Map::new();
        while let Some(schluessel) = a.next_key::<String>()? {
            let wert = a.next_value_seed(Streng)?;
            if objekt.insert(schluessel, wert.0).is_some() {
                return Err(de::Error::custom("duplicate key"));
            }
        }
        Ok(Wert(Value::Object(objekt)))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AntwortFehler, Signierer, antwort_binden, antwort_gilt, antwort_pruefen, fingerabdruck,
        ist_kopplung, ist_kopplungscode, ist_person, ist_sitzung, ist_vergabe, lies_streng, zeit,
    };
    use ed25519_compact::{KeyPair, Seed};
    use serde_json::{Map, Value, json};

    struct Schluessel(KeyPair);

    impl Signierer for Schluessel {
        fn signiere(&self, nachricht: &[u8]) -> [u8; 64] {
            *self.0.sk.sign(nachricht, None)
        }
    }

    fn schluessel(n: u8) -> Schluessel {
        Schluessel(KeyPair::from_seed(Seed::new([n; 32])))
    }

    fn objekt(v: &Value) -> Map<String, Value> {
        v.as_object().cloned().expect("Objekt")
    }

    #[test]
    fn an_answer_counts_only_signed_by_the_assignment_point_and_bound_to_its_request() {
        let server = schluessel(1);
        let pk = *server.0.pk;
        let geraet = "ab".repeat(32);
        let antwort = objekt(&json!({"ok": false, "code": "vg.widerrufen", "grund": "revoked"}));
        let gut = antwort_binden(antwort.clone(), &geraet, 7, &server).expect("signiert");
        // Counter check: the bound answer of the assignment point counts, also as bytes.
        assert_eq!(antwort_gilt(&gut, &geraet, 7, &pk), Ok(()));
        let roh = formate::kette::kanonisch(&Value::Object(gut.clone())).expect("kanonisch");
        assert_eq!(
            antwort_pruefen(roh.as_bytes(), &geraet, 7, &pk),
            Ok(gut.clone())
        );
        // The form before the decision: no signature, no binding.
        assert_eq!(
            antwort_gilt(&antwort, &geraet, 7, &pk),
            Err(AntwortFehler::Unsigniert)
        );
        // Bound, but without the signature.
        let mut ohne = gut.clone();
        ohne.remove("signatur");
        assert_eq!(
            antwort_gilt(&ohne, &geraet, 7, &pk),
            Err(AntwortFehler::Unsigniert)
        );
        // Signed by another key.
        let fremd = antwort_binden(antwort.clone(), &geraet, 7, &schluessel(9)).expect("signiert");
        assert_eq!(
            antwort_gilt(&fremd, &geraet, 7, &pk),
            Err(AntwortFehler::Signatur)
        );
        // A field changed after the signature.
        let mut geaendert = gut.clone();
        geaendert.insert("code".into(), json!("vg.folge"));
        assert_eq!(
            antwort_gilt(&geaendert, &geraet, 7, &pk),
            Err(AntwortFehler::Signatur)
        );
        // Signed by the assignment point, but for another device or for an earlier request.
        assert_eq!(
            antwort_gilt(&gut, &"cd".repeat(32), 7, &pk),
            Err(AntwortFehler::Geraet)
        );
        assert_eq!(
            antwort_gilt(&gut, &geraet, 8, &pk),
            Err(AntwortFehler::Folge)
        );
        assert_eq!(
            antwort_pruefen(b"{\"ok\":true", &geraet, 7, &pk),
            Err(AntwortFehler::Form)
        );
        assert_eq!(
            antwort_gilt(&objekt(&json!({"ergebnis": "leer"})), &geraet, 7, &pk),
            Err(AntwortFehler::Form)
        );
    }

    #[test]
    fn the_fingerprint_is_the_first_8_bytes_of_the_sha256_in_four_groups() {
        // sha256 of 32 zero bytes: 66687aadf862bd77..., of 32 bytes 0x01: 72cd6e8422c407fb... (shasum -a 256).
        assert_eq!(fingerabdruck(&[0; 32]), "6668 7aad f862 bd77");
        assert_eq!(fingerabdruck(&[1; 32]), "72cd 6e84 22c4 07fb");
    }

    #[test]
    fn strict_reading() {
        assert!(lies_streng(br#"{"a":1}"#).is_some());
        assert_eq!(lies_streng(br#"{"a":1,"a":1}"#), None);
        assert_eq!(lies_streng(br#"{"x":[{"a":1,"a":2}]}"#), None);
        assert_eq!(lies_streng(b"\xef\xbb\xbf{}"), None);
        assert_eq!(lies_streng(b"{} x"), None);
        assert_eq!(lies_streng(b"1e999"), None);
    }

    #[test]
    fn identifiers() {
        assert!(ist_vergabe("vg-1765843200000-7"));
        assert!(!ist_vergabe("vg-0-0"));
        assert!(!ist_vergabe("vg-1234567890123456-1"));
        assert!(!ist_vergabe("vg-1-12345678901"));
        assert!(ist_kopplung("kp-1") && !ist_kopplung("kp-0") && !ist_kopplung("kp-"));
        assert!(ist_person("ps_0123456789abcdef0123456789abcdef"));
        assert!(!ist_person("ps_0123456789ABCDEF0123456789abcdef"));
        assert!(ist_sitzung("s-1") && !ist_sitzung("s-0") && !ist_sitzung("s-1234567890"));
        assert!(ist_kopplungscode(
            "kc-abcdefghijklmnopqrstuvwxyz-0123456789abcdef0123456789abcdef"
        ));
        assert!(!ist_kopplungscode(
            "kc-abcdefghijklmnopqrstuvwxy1-0123456789abcdef0123456789abcdef"
        ));
    }

    #[test]
    fn times() {
        assert_eq!(zeit(Some(&json!(0))), Some(0));
        assert_eq!(
            zeit(Some(&json!(253_402_300_799_999_u64))),
            Some(253_402_300_799_999)
        );
        assert_eq!(zeit(Some(&json!(253_402_300_800_000_u64))), None);
        assert_eq!(zeit(Some(&json!(-1))), None);
        assert_eq!(zeit(Some(&json!(1.0))), None);
    }
}

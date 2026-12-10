//! Signed documents `{"daten": {..., "kid"}, "signatur"}` (sections 7.2 and 7.3): Ed25519 (RFC 8032) over RFC 8785 of
//! `daten`, Base64 with padding. The key is the one of `daten.kid` in the list of the root file; no other key counts.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_compact::{KeyPair, PublicKey, Seed, Signature};
use serde_json::{Map, Value};

use crate::json::{kanon, zahlen_sicher};

/// Checks one signature. [`Ed25519`] is the real check; the case runner has a symbolic one (contract, section 11.2).
pub trait Verifizierer {
    /// True if `signatur` is a valid signature of the key `kid` with the public key `schluessel` over `nachricht`.
    fn gilt(&self, kid: &str, schluessel: &[u8; 32], nachricht: &[u8], signatur: &Value) -> bool;
}

/// The real check: Ed25519, signature Base64 with padding (64 bytes).
#[derive(Debug, Clone, Copy, Default)]
pub struct Ed25519;

impl Verifizierer for Ed25519 {
    fn gilt(&self, _kid: &str, schluessel: &[u8; 32], nachricht: &[u8], signatur: &Value) -> bool {
        let Some(text) = signatur.as_str() else {
            return false;
        };
        ed25519_gilt(schluessel, nachricht, text)
    }
}

/// Ed25519 over `nachricht` with `schluessel`; `signatur` is Base64 with padding.
#[must_use]
pub fn ed25519_gilt(schluessel: &[u8; 32], nachricht: &[u8], signatur: &str) -> bool {
    let Some(sig) = STANDARD
        .decode(signatur)
        .ok()
        .and_then(|b| <[u8; 64]>::try_from(b).ok())
    else {
        return false;
    };
    PublicKey::new(*schluessel)
        .verify(nachricht, &Signature::new(sig))
        .is_ok()
}

/// The `daten` of a signed document, if `obj` has exactly the two fields `daten` (an object) and `signatur`.
#[must_use]
pub fn daten_von(obj: &Value) -> Option<&Map<String, Value>> {
    let o = obj.as_object()?;
    if o.len() != 2 || !o.contains_key("signatur") {
        return None;
    }
    o.get("daten")?.as_object()
}

/// True if `obj` is signed by the key named in `daten.kid`, and that key is in `liste`. Data with an integer beyond
/// 2^53 - 1 is never signed (two such numbers share one canonical form).
#[must_use]
pub fn signiert(obj: &Value, liste: &BTreeMap<String, [u8; 32]>, v: &dyn Verifizierer) -> bool {
    let (Some(daten), Some(signatur)) = (daten_von(obj), obj.get("signatur")) else {
        return false;
    };
    if !daten.values().all(zahlen_sicher) {
        return false;
    }
    let Some(kid) = daten.get("kid").and_then(Value::as_str) else {
        return false;
    };
    let Some(schluessel) = liste.get(kid) else {
        return false;
    };
    let Some(bytes) = kanon(&Value::Object(daten.clone())) else {
        return false;
    };
    v.gilt(kid, schluessel, bytes.as_bytes(), signatur)
}

/// Signs documents of the anchor service (the rollout slip). The key itself stays in the key store (section 3.6).
pub trait Signierer {
    /// The key id written into `daten.kid`.
    fn kid(&self) -> &str;
    /// The signature over `nachricht`, as it goes into the field `signatur`.
    fn signiere(&self, nachricht: &[u8]) -> Value;
}

/// An Ed25519 key of the anchor service.
pub struct Ed25519Signierer {
    kid: String,
    paar: KeyPair,
}

impl Ed25519Signierer {
    /// The key from its 32-byte seed (RFC 8032), as the key store holds it.
    #[must_use]
    pub fn aus_seed(kid: &str, seed: [u8; 32]) -> Self {
        Ed25519Signierer {
            kid: kid.to_owned(),
            paar: KeyPair::from_seed(Seed::new(seed)),
        }
    }

    /// The public key, as it goes into the root file.
    #[must_use]
    pub fn oeffentlich(&self) -> [u8; 32] {
        *self.paar.pk
    }
}

impl Signierer for Ed25519Signierer {
    fn kid(&self) -> &str {
        &self.kid
    }

    fn signiere(&self, nachricht: &[u8]) -> Value {
        Value::String(STANDARD.encode(*self.paar.sk.sign(nachricht, None)))
    }
}

/// `daten` with `kid` set to the key of `s`, signed: the whole document. `None` for data with an integer beyond
/// 2^53 - 1.
#[must_use]
pub fn unterschreiben(mut daten: Map<String, Value>, s: &dyn Signierer) -> Option<Value> {
    daten.insert("kid".into(), Value::String(s.kid().to_owned()));
    let d = Value::Object(daten);
    if !zahlen_sicher(&d) {
        return None;
    }
    let sig = s.signiere(kanon(&d)?.as_bytes());
    let mut obj = Map::new();
    obj.insert("daten".into(), d);
    obj.insert("signatur".into(), sig);
    Some(Value::Object(obj))
}

#[cfg(test)]
mod tests {
    use super::{
        Ed25519, Ed25519Signierer, Signierer, Verifizierer, daten_von, ed25519_gilt, signiert,
        unterschreiben,
    };
    use serde_json::{Map, json};
    use std::collections::BTreeMap;

    fn hex(t: &str) -> Vec<u8> {
        (0..t.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&t[i..i + 2], 16).expect("hex"))
            .collect()
    }

    /// RFC 8032, section 7.1, TEST 1 (empty message) and TEST 2 (one byte 0x72): public, fixed vectors.
    #[test]
    fn rfc8032_vectors() {
        use base64::Engine;
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let s1 = Ed25519Signierer::aus_seed(
            "t1",
            hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
                .try_into()
                .expect("32"),
        );
        let pk1: [u8; 32] = hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
            .try_into()
            .expect("32");
        assert_eq!(s1.oeffentlich(), pk1);
        let sig1 = hex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        assert_eq!(s1.signiere(b""), json!(b64(&sig1)));
        assert!(ed25519_gilt(&pk1, b"", &b64(&sig1)));
        assert!(!ed25519_gilt(&pk1, b"x", &b64(&sig1)));
        let pk2: [u8; 32] = hex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
            .try_into()
            .expect("32");
        let sig2 = hex(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        );
        assert!(ed25519_gilt(&pk2, &[0x72], &b64(&sig2)));
        assert!(!ed25519_gilt(&pk1, &[0x72], &b64(&sig2)));
        assert!(!ed25519_gilt(&pk2, &[0x72], &b64(&sig2[..63])));
        assert!(!ed25519_gilt(&pk2, &[0x72], "kein base64"));
        assert!(!Ed25519.gilt("k", &pk2, &[0x72], &json!(1)));
        assert!(Ed25519.gilt("k", &pk2, &[0x72], &json!(b64(&sig2))));
    }

    #[test]
    fn signed_documents() {
        let s = Ed25519Signierer::aus_seed("anker-1", [1; 32]);
        let fremd = Ed25519Signierer::aus_seed("anker-1", [2; 32]);
        let mut liste = BTreeMap::new();
        liste.insert("anker-1".to_owned(), s.oeffentlich());
        let mut d = Map::new();
        d.insert("art".into(), json!("ausrollschein"));
        let doc = unterschreiben(d.clone(), &s).expect("signed");
        assert_eq!(doc["daten"]["kid"], "anker-1");
        assert!(signiert(&doc, &liste, &Ed25519));
        assert!(!signiert(
            &unterschreiben(d.clone(), &fremd).expect("signed"),
            &liste,
            &Ed25519
        ));
        let mut geaendert = doc.clone();
        geaendert["daten"]["art"] = json!("x");
        assert!(!signiert(&geaendert, &liste, &Ed25519));
        let mut anderer_kid = doc.clone();
        anderer_kid["daten"]["kid"] = json!("anker-2");
        assert!(!signiert(&anderer_kid, &liste, &Ed25519));
        let mut ohne_kid = doc.clone();
        ohne_kid["daten"]
            .as_object_mut()
            .expect("obj")
            .remove("kid");
        assert!(!signiert(&ohne_kid, &liste, &Ed25519));
        let mut extra = doc.clone();
        extra["x"] = json!(1);
        assert!(!signiert(&extra, &liste, &Ed25519));
        assert!(daten_von(&extra).is_none());
        assert!(daten_von(&json!({"daten": {}, "x": 1})).is_none());
        assert!(daten_von(&json!({"daten": 1, "signatur": 1})).is_none());
    }

    /// Two integers above 2^53 - 1 share one canonical form: such data is neither signed nor accepted.
    #[test]
    fn unsafe_numbers_are_never_signed() {
        let s = Ed25519Signierer::aus_seed("anker-1", [1; 32]);
        let liste = BTreeMap::from([("anker-1".to_owned(), s.oeffentlich())]);
        let mut d = Map::new();
        d.insert("kern_fassung".into(), json!(9_007_199_254_740_991_u64));
        let gut = unterschreiben(d.clone(), &s).expect("signed");
        assert!(signiert(&gut, &liste, &Ed25519));
        d.insert("kern_fassung".into(), json!(9_007_199_254_740_992_u64));
        assert_eq!(unterschreiben(d.clone(), &s), None);
        // signed by hand over the canonical bytes: the check refuses it all the same
        d.insert("kid".into(), json!("anker-1"));
        let bytes = crate::json::kanon(&json!(d)).expect("canonical");
        let roh = json!({"daten": d, "signatur": s.signiere(bytes.as_bytes())});
        assert!(!signiert(&roh, &liste, &Ed25519));
        let mut tief = Map::new();
        tief.insert("bauschein".into(), json!({"daten": {"ab_ms": u64::MAX}}));
        assert_eq!(unterschreiben(tief, &s), None);
    }
}

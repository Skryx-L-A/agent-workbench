//! The human proof (section 5): one check for every operation with a proof (section 5.3).
//!
//! Real form of a proof of the class `geraet` (proposal for OPEN 1 of the contract, `EdDSA` only in this cut):
//! `{"klasse": "geraet", "geraet": <id>, "authenticator_data": <Base64>, "client_data_json": <Base64>,
//! "signatur": <Base64>}`. The signature is Ed25519 of the device key over `authenticatorData || sha256(clientDataJSON)`
//! (`WebAuthn`). `clientDataJSON` has `type` `webauthn.get` and `challenge` = Base64url without padding of the 32 bytes of
//! the challenge (sha256 over RFC 8785 of `{"art", "bezug", "nonce"}`). UP is bit 0 and UV is bit 2 of the flags
//! (byte 32 of `authenticatorData`), the counter is bytes 33 to 36, big endian.
//!
//! The binding to the anchor (`WebAuthn` Level 2, section 7.2): bytes 0 to 31 of `authenticatorData` (rpIdHash) are the
//! sha256 of `rp_id` of the root file, `origin` in `clientDataJSON` is `origin` of the root file, and `crossOrigin` is
//! missing or false. A counter of 0 never counts (step 5), also for devices that never count (contract, OPEN).

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::{Map, Value, json};

use crate::codes::Code;
use crate::json::{lies_streng, sha_wert};
use crate::signatur::ed25519_gilt;
use crate::stamm::{Geraet, Stamm};
use crate::zustand::Dienst;

/// The least time between the issue of a challenge and its answer (step 9; exactly this much counts).
pub const SICHTBAR_MS: u64 = 1000;
/// The greatest age of a challenge (step 10).
pub const MAX_ALTER_MS: u64 = 60_000;

/// What a device signature says, once its signature is checked against the key of the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behauptung {
    /// The signed challenge, 64 lower hex.
    pub herausforderung_sha256: String,
    /// Flag UP (presence at the device).
    pub up: bool,
    /// Flag UV (the device checked the human).
    pub uv: bool,
    /// The signature counter of the device.
    pub zaehler: u64,
    /// The rpIdHash the device signed, 64 lower hex.
    pub rp_id_sha256: String,
    /// `origin` of `clientDataJSON`.
    pub origin: String,
    /// `crossOrigin` of `clientDataJSON` (missing is false).
    pub cross_origin: bool,
}

/// Checks the signature of a device. [`WebAuthnEd25519`] is the real check; the case runner has a symbolic one.
pub trait Geraetepruefung {
    /// What the proof `n` says, if its signature is from `geraet`; `None` otherwise (step 2).
    fn pruefe(&self, id: &str, geraet: &Geraet, n: &Map<String, Value>) -> Option<Behauptung>;
}

/// The challenge for operation `art`, reference `bezug` and `nonce`: sha256 over RFC 8785 of the three.
#[must_use]
pub fn herausforderung(art: &str, bezug: &str, nonce: &str) -> Option<String> {
    sha_wert(&json!({"art": art, "bezug": bezug, "nonce": nonce}))
}

/// Lower hex of `bytes`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The bytes of lower or upper hex `text`, or `None`.
#[must_use]
pub fn aus_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// The real check of a `WebAuthn` assertion with an Ed25519 device key (form above).
#[derive(Debug, Clone, Copy, Default)]
pub struct WebAuthnEd25519;

const NACHWEIS_FELDER: [&str; 5] = [
    "klasse",
    "geraet",
    "authenticator_data",
    "client_data_json",
    "signatur",
];

impl Geraetepruefung for WebAuthnEd25519 {
    fn pruefe(&self, _id: &str, geraet: &Geraet, n: &Map<String, Value>) -> Option<Behauptung> {
        if n.len() != NACHWEIS_FELDER.len() || !NACHWEIS_FELDER.iter().all(|f| n.contains_key(*f)) {
            return None;
        }
        let b64 = |feld: &str| STANDARD.decode(n.get(feld)?.as_str()?).ok();
        let ad = b64("authenticator_data")?;
        let cdj = b64("client_data_json")?;
        let signatur = n.get("signatur")?.as_str()?;
        let kopf: &[u8; 37] = ad.first_chunk()?;
        let mut nachricht = ad.clone();
        nachricht.extend(aus_hex(&formate::kette::sha256_hex(&cdj))?);
        if !ed25519_gilt(&geraet.schluessel, &nachricht, signatur) {
            return None;
        }
        let c = lies_streng(&cdj)?;
        if c.get("type")?.as_str()? != "webauthn.get" {
            return None;
        }
        let challenge = URL_SAFE_NO_PAD.decode(c.get("challenge")?.as_str()?).ok()?;
        if challenge.len() != 32 {
            return None;
        }
        let origin = c.get("origin")?.as_str()?.to_owned();
        let cross_origin = match c.get("crossOrigin") {
            None => false,
            Some(v) => v.as_bool()?,
        };
        let flags = kopf[32];
        Some(Behauptung {
            herausforderung_sha256: hex(&challenge),
            up: flags & 0x01 != 0,
            uv: flags & 0x04 != 0,
            zaehler: u64::from(u32::from_be_bytes([kopf[33], kopf[34], kopf[35], kopf[36]])),
            rp_id_sha256: hex(&kopf[..32]),
            origin,
            cross_origin,
        })
    }
}

/// Section 5.3: the one check of a proof for every operation. Returns the pseudonym of the device.
///
/// On success the nonce is used and the counter stored in `z`.
///
/// # Errors
/// `anker.nachweis_klasse`, `anker.nachweis_ungueltig`, `anker.nachweis_verbraucht`, `anker.nachweis_zu_schnell` or
/// `anker.nachweis_abgelaufen`, in the order of section 5.3.
#[allow(
    clippy::too_many_arguments,
    reason = "the inputs of section 5.3, each named"
)]
pub fn pruefe(
    stamm: &Stamm,
    z: &mut Dienst,
    n: &Value,
    nonce: &str,
    art: &str,
    bezug: &str,
    jetzt_ms: u64,
    gp: &dyn Geraetepruefung,
) -> Result<String, Code> {
    let n = n.as_object().ok_or(Code::NachweisUngueltig)?;
    // 1. class
    if n.get("klasse").and_then(Value::as_str) != Some("geraet") {
        return Err(Code::NachweisKlasse);
    }
    // 2. device in the root file, signature from it
    let id = n
        .get("geraet")
        .and_then(Value::as_str)
        .ok_or(Code::NachweisUngueltig)?;
    let geraet = stamm.geraete.get(id).ok_or(Code::NachweisUngueltig)?;
    let b = gp.pruefe(id, geraet, n).ok_or(Code::NachweisUngueltig)?;
    //    and bound to the anchor: rpIdHash, origin, no cross origin
    let rp_ok = b.rp_id_sha256 == formate::kette::sha256_hex(stamm.rp_id.as_bytes());
    if !rp_ok || b.origin != stamm.origin || b.cross_origin {
        return Err(Code::NachweisUngueltig);
    }
    // 3. the challenge is exactly the one of this operation, reference and nonce
    if Some(b.herausforderung_sha256) != herausforderung(art, bezug, nonce) {
        return Err(Code::NachweisUngueltig);
    }
    // 4. UP and UV
    if !(b.up && b.uv) {
        return Err(Code::NachweisUngueltig);
    }
    // 5. counter
    if b.zaehler <= z.geraete_zaehler.get(id).copied().unwrap_or(0) {
        return Err(Code::NachweisUngueltig);
    }
    // 6. nonce used
    if z.nonces.iter().any(|x| x == nonce) {
        return Err(Code::NachweisVerbraucht);
    }
    // 7. nonce issued by the anchor for this operation and this reference
    let offen = z
        .offene_nonces
        .iter()
        .find(|o| o.nonce == nonce && o.art == art && o.bezug == bezug)
        .ok_or(Code::NachweisUngueltig)?;
    // 8. to 10. time
    let alter = jetzt_ms
        .checked_sub(offen.ausgestellt_ms)
        .ok_or(Code::NachweisUngueltig)?;
    if alter < SICHTBAR_MS {
        return Err(Code::NachweisZuSchnell);
    }
    if alter > MAX_ALTER_MS {
        return Err(Code::NachweisAbgelaufen);
    }
    // 11. valid: nonce used, counter stored
    z.offene_nonces.retain(|o| o.nonce != nonce);
    z.nonces.push(nonce.to_owned());
    z.geraete_zaehler.insert(id.to_owned(), b.zaehler);
    Ok(geraet.person.clone())
}

#[cfg(test)]
mod tests {
    use super::{aus_hex, hex};

    #[test]
    fn hex_both_ways() {
        assert_eq!(hex(&[0, 0xab, 0x10]), "00ab10");
        assert_eq!(aus_hex("00ab10"), Some(vec![0, 0xab, 0x10]));
        assert_eq!(aus_hex("0"), None);
        assert_eq!(aus_hex("zz"), None);
        assert_eq!(aus_hex(""), Some(vec![]));
    }
}

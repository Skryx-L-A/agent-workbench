//! The signed one-time slip for the holder (section 20): the point issues it in the answer of `mcp.einloesen`, and the holder
//! checks it before a call that needed a release (contract `halter`, section 6). The key is an own Ed25519 key pair of the
//! point for slips only, never the key `h1`.

use ed25519_compact::{KeyPair, Seed};
use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Value, json};

/// The own key of the point for slips, with the random salt of this start for `einmal`.
pub struct Scheinschluessel {
    paar: KeyPair,
    kid: String,
    salz: [u8; 32],
}

impl Scheinschluessel {
    /// The key from its 32 bytes of seed (the key file) and 32 random bytes drawn at the start.
    #[must_use]
    pub fn neu(samen: [u8; 32], salz: [u8; 32]) -> Self {
        let paar = KeyPair::from_seed(Seed::new(samen));
        let kid = kid(&paar.pk[..]);
        Self { paar, kid, salz }
    }

    /// The key identifier: `stelle-mcp-` and the first 16 hex characters of sha256 over the public key.
    #[must_use]
    pub fn kid(&self) -> &str {
        &self.kid
    }

    /// The public key in Base64 with padding (44 characters), as `halter.json` names it under the `kid`.
    #[must_use]
    pub fn oeffentlich_b64(&self) -> String {
        b64(&self.paar.pk[..])
    }

    /// The slip `{"daten", "signatur"}` for the request `anfrage` of the run `lauf`. `einmal` is sha256 over the salt of this
    /// start and the request identifier, cut to 32 hex: unique within a start, since every identifier is, and unknown to
    /// anyone without the salt. `None` if a value cannot be put into the canonical form.
    #[must_use]
    pub fn ausstellen(
        &self,
        anfrage: &str,
        digest: &str,
        lauf: &str,
        ausgestellt: i64,
        ablauf: i64,
    ) -> Option<Value> {
        let mut eingabe = self.salz.to_vec();
        eingabe.extend_from_slice(anfrage.as_bytes());
        let einmal = &sha256_hex(&eingabe)[..32];
        let daten = json!({
            "ablauf": ablauf, "anfrage": anfrage, "art": "mcp-schein", "ausgestellt": ausgestellt, "digest": digest,
            "einmal": einmal, "fassung": 1, "kid": self.kid, "lauf": lauf,
        });
        let bytes = kanonisch(&daten).ok()?;
        let signatur = self.paar.sk.sign(bytes.as_bytes(), None);
        Some(json!({"daten": daten, "signatur": b64(&signatur[..])}))
    }
}

/// The `digest` of the holder (contract `halter`, section 6): sha256 over RFC 8785 of `argumente`, `person`, `server`,
/// `vorschau_sha256` and `werkzeug`. It differs from the `digest` of the point, which binds no person and no preview.
#[must_use]
pub fn digest_halter(
    argumente: Option<&Value>,
    person: &str,
    server: &str,
    vorschau_sha256: Option<&str>,
    werkzeug: &str,
) -> Option<String> {
    let wert = json!({
        "argumente": argumente?, "person": person, "server": server, "vorschau_sha256": vorschau_sha256,
        "werkzeug": werkzeug,
    });
    kanonisch(&wert).ok().map(|t| sha256_hex(t.as_bytes()))
}

fn kid(oeffentlich: &[u8]) -> String {
    format!("stelle-mcp-{}", &sha256_hex(oeffentlich)[..16])
}

/// Base64 with padding (RFC 4648, section 4).
fn b64(bytes: &[u8]) -> String {
    const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for block in bytes.chunks(3) {
        let n = block
            .iter()
            .enumerate()
            .fold(0usize, |n, (i, b)| n | (usize::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= block.len() {
                aus.push(char::from(ZEICHEN[(n >> (18 - 6 * i)) & 63]));
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::b64;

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
            assert_eq!(b64(ein.as_bytes()), aus);
        }
        assert_eq!(b64(&[0xff; 3]), "////");
    }
}

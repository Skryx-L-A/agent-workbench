//! Part a: sessions, the state of a sign-in and CSRF (contract `braind`, section 3.1). In memory only.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::Sitzungsdaten;
use crate::typen::grenzen;

/// The name of the session cookie.
pub const COOKIE: &str = "braind_sitzung";

/// Seconds a started sign-in stays valid (section 3.1).
pub const ANMELDUNG_S: u64 = 600;

/// The most sign-ins that may wait at the same time; a flood of `GET /anmelden` cannot fill the memory.
pub const ANMELDUNGEN_MAX: usize = 1024;

/// The most sessions the service holds at the same time.
pub const SITZUNGEN_MAX: usize = 4096;

/// One session.
#[derive(Clone, Debug)]
pub struct Eintrag {
    /// The data of the session.
    pub daten: Sitzungsdaten,
    /// The value of the header `X-Braind-Csrf`.
    pub csrf: String,
    /// The start, for the limit of 12 hours.
    pub beginn: Instant,
    /// The last request, for the limit of 60 minutes.
    pub zuletzt: Instant,
}

/// A started sign-in: `state` and the PKCE verifier, valid 600 s, used once.
#[derive(Clone, Debug)]
pub struct Anmeldung {
    /// `state`.
    pub zustand: String,
    /// The PKCE verifier.
    pub verifier: String,
    /// When it expires.
    pub ablauf: Instant,
}

/// The sessions by the value of the cookie `braind_sitzung`.
#[derive(Debug, Default)]
pub struct Sitzungen {
    eintraege: Mutex<HashMap<String, Eintrag>>,
    anmeldungen: Mutex<Vec<Anmeldung>>,
}

/// A started sign-in as the route `/anmelden` needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anmeldebeginn {
    /// `state`.
    pub zustand: String,
    /// The PKCE challenge `S256` of the verifier.
    pub challenge: String,
}

/// A session found by its cookie.
#[derive(Clone, Debug)]
pub struct Gefunden {
    /// The data of the session.
    pub daten: Sitzungsdaten,
    /// The CSRF value of the session.
    pub csrf: String,
}

impl Sitzungen {
    /// Starts a sign-in.
    ///
    /// # Errors
    ///
    /// The error of the random source, or `None` as the error of a full table (`ZuViele` for the caller).
    pub fn anmeldung_beginnen(
        &self,
        jetzt: Instant,
    ) -> Result<Option<Anmeldebeginn>, std::io::Error> {
        let zustand = base64url(&zufall(32)?);
        let verifier = base64url(&zufall(32)?);
        let challenge = pkce_challenge(&verifier);
        let mut a = self
            .anmeldungen
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        a.retain(|x| x.ablauf > jetzt);
        if a.len() >= ANMELDUNGEN_MAX {
            return Ok(None);
        }
        a.push(Anmeldung {
            zustand: zustand.clone(),
            verifier,
            ablauf: jetzt + Duration::from_secs(ANMELDUNG_S),
        });
        Ok(Some(Anmeldebeginn { zustand, challenge }))
    }

    /// Takes the verifier of a started sign-in; the sign-in is used up and cannot be taken twice. `None` for an unknown,
    /// used or expired `state`.
    pub fn anmeldung_nehmen(&self, zustand: &str, jetzt: Instant) -> Option<String> {
        let mut a = self
            .anmeldungen
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        a.retain(|x| x.ablauf > jetzt);
        let i = a
            .iter()
            .position(|x| gleich_konstant(&x.zustand, zustand))?;
        Some(a.swap_remove(i).verifier)
    }

    /// Opens a session for `daten` and returns the value of the cookie and the CSRF value. `None` when the table is full.
    ///
    /// # Errors
    ///
    /// The error of the random source.
    pub fn oeffnen(
        &self,
        daten: Sitzungsdaten,
        jetzt: Instant,
    ) -> Result<Option<(String, String)>, std::io::Error> {
        let cookie = base64url(&zufall(32)?);
        let csrf = base64url(&zufall(32)?);
        let mut t = self
            .eintraege
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        t.retain(|_, e| !abgelaufen(e, jetzt));
        if t.len() >= SITZUNGEN_MAX {
            return Ok(None);
        }
        t.insert(
            cookie.clone(),
            Eintrag {
                daten,
                csrf: csrf.clone(),
                beginn: jetzt,
                zuletzt: jetzt,
            },
        );
        Ok(Some((cookie, csrf)))
    }

    /// Finds a session by its cookie and marks the request; an expired session is removed and not found.
    pub fn finde(&self, cookie: &str, jetzt: Instant) -> Option<Gefunden> {
        let mut t = self
            .eintraege
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let e = t.get_mut(cookie)?;
        if abgelaufen(e, jetzt) {
            t.remove(cookie);
            return None;
        }
        e.zuletzt = jetzt;
        Some(Gefunden {
            daten: e.daten.clone(),
            csrf: e.csrf.clone(),
        })
    }

    /// Ends a session; its token is gone with it.
    pub fn beenden(&self, cookie: &str) {
        self.eintraege
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(cookie);
    }

    /// Ends every session (the end of the service, the switch to `aus`).
    pub fn alle_beenden(&self) {
        self.eintraege
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.anmeldungen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// The number of open sessions, for the tests.
    #[must_use]
    pub fn anzahl(&self) -> usize {
        self.eintraege
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

/// Whether a session ran out: 12 hours since the start or 60 minutes without a request.
fn abgelaufen(e: &Eintrag, jetzt: Instant) -> bool {
    jetzt.saturating_duration_since(e.beginn) >= Duration::from_secs(grenzen::SITZUNG_H * 3600)
        || jetzt.saturating_duration_since(e.zuletzt)
            >= Duration::from_secs(grenzen::SITZUNG_LEER_MIN * 60)
}

/// Compares two texts in constant time over the longer length.
#[must_use]
pub fn gleich_konstant(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut unterschied = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        unterschied |= usize::from(x ^ y);
    }
    unterschied == 0
}

/// `n` random bytes from the system.
///
/// # Errors
///
/// The error of the source; a short read is an error.
#[cfg(unix)]
pub fn zufall(n: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut puffer = vec![0_u8; n];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut puffer)?;
    Ok(puffer)
}

/// Not built for this system: there is no random source, so no session and no sign-in (fail closed).
///
/// # Errors
///
/// Always.
#[cfg(not(unix))]
pub fn zufall(_n: usize) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other(
        "braind: no random source on this system",
    ))
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding.
#[must_use]
pub fn base64url(daten: &[u8]) -> String {
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for teil in daten.chunks(3) {
        let b0 = u32::from(teil.first().copied().unwrap_or(0));
        let b1 = u32::from(teil.get(1).copied().unwrap_or(0));
        let b2 = u32::from(teil.get(2).copied().unwrap_or(0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        let zeichen = teil.len() + 1;
        for i in 0..zeichen {
            let index = ((n >> (18 - 6 * i)) & 63) as usize;
            aus.push(char::from(ALPHABET.get(index).copied().unwrap_or(b'A')));
        }
    }
    aus
}

/// The bytes of a lower-case hex text.
fn hex_zu_bytes(hex: &str) -> Vec<u8> {
    let wert = |b: u8| match b {
        b'0'..=b'9' => b - b'0',
        _ => b.wrapping_sub(b'a') + 10,
    };
    hex.as_bytes()
        .chunks(2)
        .map(|p| {
            wert(p.first().copied().unwrap_or(b'0')) * 16 + wert(p.get(1).copied().unwrap_or(b'0'))
        })
        .collect()
}

/// The sha256 of `daten` as bytes.
#[must_use]
pub fn sha256(daten: &[u8]) -> Vec<u8> {
    hex_zu_bytes(&formate::kette::sha256_hex(daten))
}

/// The PKCE challenge `S256` of a verifier: base64url of the sha256 of its ASCII bytes (RFC 7636, section 4.2).
#[must_use]
pub fn pkce_challenge(verifier: &str) -> String {
    base64url(&sha256(verifier.as_bytes()))
}

/// HMAC-SHA256 (RFC 2104) of `nachricht` with `schluessel`.
#[must_use]
pub fn hmac_sha256(schluessel: &[u8], nachricht: &[u8]) -> Vec<u8> {
    let mut k = if schluessel.len() > 64 {
        sha256(schluessel)
    } else {
        schluessel.to_vec()
    };
    k.resize(64, 0);
    let mut innen: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    innen.extend_from_slice(nachricht);
    let mut aussen: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    aussen.extend_from_slice(&sha256(&innen));
    sha256(&aussen)
}

/// Lower-case hex of bytes.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

#[cfg(test)]
mod tests {
    use super::{Sitzungen, base64url, gleich_konstant, hex, hmac_sha256, pkce_challenge, sha256};
    use crate::typen::{Geheim, PersonSicht, Sitzungsdaten, grenzen};
    use std::time::{Duration, Instant};

    fn daten() -> Sitzungsdaten {
        Sitzungsdaten {
            person: PersonSicht {
                kennung: "p-eins".to_string(),
                pseudonym: "ps_00000000000000000000000000000a01".to_string(),
                gruppen: Vec::new(),
                admin: false,
            },
            token: Geheim::neu("t".to_string()),
            auffrischen: Geheim::neu("a".to_string()),
        }
    }

    #[test]
    fn compares_whole_texts() {
        assert!(gleich_konstant("abc", "abc"));
        assert!(!gleich_konstant("abc", "abd"));
        assert!(!gleich_konstant("abc", "abcd"));
        assert!(!gleich_konstant("", "a"));
        assert!(gleich_konstant("", ""));
    }

    #[test]
    fn base64url_matches_rfc_4648() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foob"), "Zm9vYg");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(base64url(&[7; 32]).len(), 43);
    }

    #[test]
    fn pkce_matches_the_example_of_rfc_7636() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // a key longer than the block is hashed first
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
        assert_eq!(sha256(b"").len(), 32);
    }

    #[test]
    fn a_sign_in_is_valid_once_and_for_600_seconds() {
        let s = Sitzungen::default();
        let t0 = Instant::now();
        let b = s.anmeldung_beginnen(t0).expect("random").expect("room");
        assert_eq!(b.zustand.len(), 43);
        assert_eq!(b.challenge.len(), 43);
        let v = s
            .anmeldung_nehmen(&b.zustand, t0 + Duration::from_secs(1))
            .expect("verifier");
        assert_eq!(pkce_challenge(&v), b.challenge);
        assert!(
            s.anmeldung_nehmen(&b.zustand, t0 + Duration::from_secs(2))
                .is_none()
        );
        let b2 = s.anmeldung_beginnen(t0).expect("random").expect("room");
        assert!(
            s.anmeldung_nehmen(&b2.zustand, t0 + Duration::from_secs(600))
                .is_none()
        );
        let b3 = s.anmeldung_beginnen(t0).expect("random").expect("room");
        assert!(
            s.anmeldung_nehmen(&b3.zustand, t0 + Duration::from_secs(599))
                .is_some()
        );
        assert!(s.anmeldung_nehmen("unbekannt", t0).is_none());
    }

    #[test]
    fn the_table_of_sign_ins_is_bounded() {
        let s = Sitzungen::default();
        let t0 = Instant::now();
        for _ in 0..super::ANMELDUNGEN_MAX {
            assert!(s.anmeldung_beginnen(t0).expect("random").is_some());
        }
        assert!(s.anmeldung_beginnen(t0).expect("random").is_none());
        // after the time a new one fits again
        assert!(
            s.anmeldung_beginnen(t0 + Duration::from_secs(601))
                .expect("random")
                .is_some()
        );
    }

    #[test]
    fn a_session_ends_after_12_hours_or_60_minutes_without_a_request() {
        let s = Sitzungen::default();
        let t0 = Instant::now();
        let (c, csrf) = s.oeffnen(daten(), t0).expect("random").expect("room");
        assert_eq!(c.len(), 43);
        assert_eq!(csrf.len(), 43);
        let g = s.finde(&c, t0 + Duration::from_mins(59)).expect("found");
        assert_eq!(g.csrf, csrf);
        // the request at minute 59 moved the idle time
        assert!(s.finde(&c, t0 + Duration::from_mins(118)).is_some());
        let mut t = t0 + Duration::from_mins(118);
        // keep it alive up to the 12 hour limit
        while t < t0 + Duration::from_secs(grenzen::SITZUNG_H * 3600 - 60 * 30) {
            t += Duration::from_mins(30);
            assert!(s.finde(&c, t).is_some());
        }
        assert!(
            s.finde(&c, t0 + Duration::from_secs(grenzen::SITZUNG_H * 3600))
                .is_none()
        );
        assert_eq!(s.anzahl(), 0);
        let (c2, _) = s.oeffnen(daten(), t0).expect("random").expect("room");
        assert!(s.finde(&c2, t0 + Duration::from_hours(1)).is_none());
        assert!(s.finde("nie", t0).is_none());
    }

    #[test]
    fn ending_removes_the_session() {
        let s = Sitzungen::default();
        let t0 = Instant::now();
        let (c, _) = s.oeffnen(daten(), t0).expect("random").expect("room");
        s.beenden(&c);
        assert!(s.finde(&c, t0).is_none());
        let (c2, _) = s.oeffnen(daten(), t0).expect("random").expect("room");
        s.alle_beenden();
        assert!(s.finde(&c2, t0).is_none());
    }
}

//! The certificate of the run at the entrance (contract 8, section 17a.3, point "Schein je Anfrage"): its form, the comparison
//! in constant time and the rule of the request heads. Everything here is a pure function, built and tested on every system;
//! only the start under Windows takes a certificate from its environment (stage 0, [`crate::anlauf::schein_nehmen`]), and
//! only a service with a certificate checks a request ([`crate::dienst::Lage::schein`]).
//!
//! - **Form:** `wbs_` and 43 characters of Base64url (32 bytes of chance), exactly `^wbs_[A-Za-z0-9_-]{43}$`, the form of the
//!   run certificate of the gateway contract (`rust/spec/gateway/README.md`, section 4).
//! - **Heads:** a request is accepted exactly when at least one head `authorization` or `x-api-key` is present and every one
//!   of these heads carries the certificate: `authorization` exactly as `Bearer `, one space and the certificate, `x-api-key`
//!   exactly the certificate (decision of the orchestrator, 04.12.2026). The names hold without case, the values byte for byte.

use std::ffi::OsStr;
use std::fmt;

/// The variable of the environment that brings the certificate to the model path under Windows (decision of the orchestrator,
/// 04.12.2026); never argv, never a file.
pub const UMGEBUNG: &str = "WB_MODELLWEG_SCHEIN";
/// The prefix of the certificate.
const VORSATZ: &[u8] = b"wbs_";
/// The number of Base64url characters after the prefix (32 bytes).
const ZEICHEN: usize = 43;
/// The whole length of the certificate.
pub const LAENGE: usize = VORSATZ.len() + ZEICHEN;
/// The prefix of the head `authorization`, exactly this spelling and one space.
const BEARER: &[u8] = b"Bearer ";

/// The certificate of this run. Its bytes never appear in a text of the program: [`fmt::Debug`] names only the type. It is no
/// secret against the agent (contract 8, OPEN 21), so the bytes are not overwritten at the end.
pub struct Schein([u8; LAENGE]);

impl Schein {
    /// The certificate from the text `wert`, if it has exactly the form; else `None`.
    #[must_use]
    pub fn aus(wert: &OsStr) -> Option<Self> {
        let b = wert.as_encoded_bytes();
        let form = b.len() == LAENGE
            && b.starts_with(VORSATZ)
            && b[VORSATZ.len()..]
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-');
        if !form {
            return None;
        }
        let mut s = [0_u8; LAENGE];
        s.copy_from_slice(b);
        Some(Self(s))
    }

    /// Whether a request with the heads `felder` (name and value) carries this certificate: at least one head
    /// `authorization` or `x-api-key`, and every one of them carries it. Other heads do not count.
    #[must_use]
    pub fn angenommen<'a>(&self, felder: impl IntoIterator<Item = (&'a str, &'a str)>) -> bool {
        let mut gesehen = false;
        let mut alle = true;
        for (name, wert) in felder {
            let wert = wert.as_bytes();
            let passt = if name.eq_ignore_ascii_case("authorization") {
                wert.strip_prefix(BEARER)
                    .is_some_and(|w| gleich(w, &self.0))
            } else if name.eq_ignore_ascii_case("x-api-key") {
                gleich(wert, &self.0)
            } else {
                continue;
            };
            gesehen = true;
            alle &= passt;
        }
        gesehen && alle
    }

    /// Whether `wert` is exactly this certificate, compared in constant time over the whole length ([`gleich`]). The exit of
    /// mode 2 takes the certificate from `Proxy-Authorization` at `CONNECT` (section 17a.10, point 2).
    #[must_use]
    pub fn ist(&self, wert: &[u8]) -> bool {
        gleich(wert, &self.0)
    }
}

impl fmt::Debug for Schein {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Schein(..)")
    }
}

/// Whether `a` and `b` are the same bytes. Two values of the same length are compared over their whole length without an early
/// end, so the time does not tell where they differ; values of another length are unequal at once (the length of the
/// certificate is no secret).
#[must_use]
pub fn gleich(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut unterschied = 0_u8;
    for (x, y) in a.iter().zip(b) {
        unterschied |= x ^ y;
    }
    std::hint::black_box(unterschied) == 0
}

#[cfg(test)]
mod tests {
    use super::{LAENGE, Schein, UMGEBUNG, gleich};
    use std::ffi::OsStr;

    const S: &str = "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const T: &str = "wbs_0123456789abcdefghijklmnopqrstuvwxyzABCDE-_";

    fn schein(t: &str) -> Schein {
        Schein::aus(OsStr::new(t)).expect("form")
    }

    #[test]
    fn the_form_of_the_certificate() {
        assert_eq!(LAENGE, 47);
        assert_eq!(UMGEBUNG, "WB_MODELLWEG_SCHEIN");
        for gut in [
            S,
            T,
            "wbs_-------------------------------------------",
            "wbs_zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            "wbs_ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ",
            "wbs_9999999999999999999999999999999999999999999",
            "wbs____________________________________________",
        ] {
            assert!(Schein::aus(OsStr::new(gut)).is_some(), "{gut}");
        }
        let kurz = &S[..46];
        let lang = format!("{S}A");
        let schlecht = [
            "",
            kurz,
            &lang,
            "wbt_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "WBS_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "xbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "wbs-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA+",
            "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA/",
            "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA ",
            " wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA.",
            "wbs_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAä",
        ];
        for t in schlecht {
            assert!(Schein::aus(OsStr::new(t)).is_none(), "{t:?}");
        }
        assert_eq!(format!("{:?}", schein(S)), "Schein(..)");
    }

    #[test]
    fn the_comparison_looks_at_every_byte() {
        assert!(gleich(b"", b""));
        assert!(gleich(b"abc", b"abc"));
        assert!(!gleich(b"abc", b"abd"));
        assert!(!gleich(b"abc", b"xbc"));
        assert!(!gleich(b"abc", b"ab"));
        assert!(!gleich(b"ab", b"abc"));
        // two bytes with the same difference: a sum or an exclusive or of the differences would cancel out
        assert!(!gleich(b"aa", b"bb"));
        assert!(!gleich(b"ab", b"ba"));
        // a difference in the first byte only, then one in the last only: an "and" of the differences would see none
        assert!(!gleich(b"\x01\x00", b"\x00\x00"));
        assert!(!gleich(b"\x00\x01", b"\x00\x00"));
        assert!(!gleich(b"\xff\x01", b"\x00\x01"));
    }

    #[test]
    fn the_rule_of_the_heads() {
        let s = schein(S);
        let bearer = format!("Bearer {S}");
        let fremd = format!("Bearer {T}");
        let klein = format!("bearer {S}");
        let zwei = format!("Bearer  {S}");
        let ja: [&[(&str, &str)]; 6] = [
            &[("authorization", &bearer)],
            &[("x-api-key", S)],
            &[("Authorization", &bearer)],
            &[("X-API-KEY", S)],
            &[
                ("authorization", &bearer),
                ("x-api-key", S),
                ("accept", "x"),
            ],
            &[("x-api-key", S), ("x-api-key", S), ("cookie", "a=b")],
        ];
        for f in ja {
            assert!(s.angenommen(f.iter().copied()), "{f:?}");
        }
        let nein: [&[(&str, &str)]; 14] = [
            &[],
            &[("accept", "x"), ("cookie", S)],
            &[("authorization", &fremd)],
            &[("x-api-key", T)],
            &[("authorization", &klein)],
            &[("authorization", &zwei)],
            &[("authorization", S)],
            &[("authorization", "Basic d2JzOng=")],
            &[("authorization", "")],
            &[("x-api-key", "")],
            &[("x-api-key", &bearer)],
            &[("authorization", &bearer), ("x-api-key", T)],
            &[("x-api-key", T), ("authorization", &bearer)],
            &[("authorization", &bearer), ("authorization", &fremd)],
        ];
        for f in nein {
            assert!(!s.angenommen(f.iter().copied()), "{f:?}");
        }
        // one wrong head among good ones refuses wherever it stands
        assert!(!s.angenommen([("x-api-key", S), ("x-api-key", T), ("x-api-key", S)]));
    }
}

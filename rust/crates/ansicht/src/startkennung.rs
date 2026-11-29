//! The start identifier (contract `seite` SE6 point 6, Nachtrag 29.11.2026): every start carries the head `X-Start-Kennung`, 32
//! lower-case hex characters from 16 random bytes of the browser (`crypto.getRandomValues`). The page makes it once for one start.
//! It keeps it while the start has no decided answer (no answer, or a status other than 200 and 422): sending the same start
//! structure again then repeats the same request, and the bridge and the service answer with the first answer instead of starting a
//! second session. A decided answer ends the identifier; a changed start structure gets a new one.

use serde_json::Value;

/// The identifier of the start that has no decided answer yet, with its start structure.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Startkennung {
    offen: Option<(String, Value)>,
}

/// Lower-case hex of 16 bytes: 32 characters.
#[must_use]
pub fn hex(bytes: &[u8; 16]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(32), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

impl Startkennung {
    /// The identifier for submitting `start`: the open one when the start structure is the same, else a new one from `zufall`.
    /// `None` when the browser gives no randomness: then no start goes out ([`crate::kern::Kern::start_vorbereiten`], contract `seite`,
    /// Nachtrag 29.11.2026 "Die Start-Kennung ist Pflicht").
    pub fn fuer(
        &mut self,
        start: &Value,
        zufall: impl FnOnce() -> Option<[u8; 16]>,
    ) -> Option<String> {
        if let Some((k, s)) = &self.offen
            && s == start
        {
            return Some(k.clone());
        }
        let k = hex(&zufall()?);
        self.offen = Some((k.clone(), start.clone()));
        Some(k)
    }

    /// The status of the answer (0 without one): 200 and 422 are decided and end the identifier; any other keeps it.
    pub fn antwort(&mut self, status: u16) {
        if matches!(status, 200 | 422) {
            self.offen = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn zufall(n: u8) -> impl FnOnce() -> Option<[u8; 16]> {
        move || Some([n; 16])
    }

    #[test]
    fn the_identifier_is_32_lower_case_hex() {
        let k = hex(&[
            0, 1, 0x0a, 0xff, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xa0, 0xb0,
            0xc0,
        ]);
        assert_eq!(k, "00010aff102030405060708090a0b0c0");
        assert_eq!(k.len(), 32);
    }

    #[test]
    fn without_a_decided_answer_the_same_start_keeps_its_identifier() {
        let mut s = Startkennung::default();
        let a = json!({"fassung": 1, "harness": "claude"});
        let k1 = s.fuer(&a, zufall(1)).expect("k");
        for status in [0, 502, 503, 504, 400] {
            s.antwort(status);
            assert_eq!(
                s.fuer(&a, zufall(2)).as_deref(),
                Some(k1.as_str()),
                "{status}"
            );
        }
        // a decided answer ends it: the next start of the same structure is a new start
        s.antwort(200);
        let k2 = s.fuer(&a, zufall(3)).expect("k");
        assert_ne!(k1, k2);
        s.antwort(422);
        assert_ne!(s.fuer(&a, zufall(4)).expect("k"), k2);
    }

    #[test]
    fn another_start_structure_gets_a_new_identifier() {
        let mut s = Startkennung::default();
        let k1 = s.fuer(&json!({"a": 1}), zufall(1)).expect("k");
        s.antwort(0);
        let k2 = s.fuer(&json!({"a": 2}), zufall(2)).expect("k");
        assert_ne!(k1, k2);
        // the old one is gone: back to the first structure is new again
        s.antwort(0);
        assert_ne!(s.fuer(&json!({"a": 1}), zufall(3)).expect("k"), k1);
    }

    #[test]
    fn without_randomness_there_is_no_identifier() {
        let mut s = Startkennung::default();
        assert_eq!(s.fuer(&json!({}), || None), None);
        assert_eq!(s, Startkennung::default());
    }
}

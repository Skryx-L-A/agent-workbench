//! Randomness of the start identifier (contract `seite` SE6 point 6, contract `dienst`, addendum "Start-Kennung"): 16 bytes of
//! the system for the 32 lower-case hex characters of [`ansicht::startkennung`]. The window brings no package for it: under Unix
//! it reads `/dev/urandom`, the source of randomness of the system. Elsewhere it has no source yet; there [`zufall16`] gives
//! `None`, and a start goes out without an identifier, as the browser view does without randomness (SE6 point 6, rule 4).

/// 16 random bytes of the system, `None` without them.
#[must_use]
pub fn zufall16() -> Option<[u8; 16]> {
    lesen()
}

#[cfg(unix)]
fn lesen() -> Option<[u8; 16]> {
    use std::io::Read as _;
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .ok()?;
    Some(b)
}

#[cfg(not(unix))]
fn lesen() -> Option<[u8; 16]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn two_draws_differ_and_give_32_lower_case_hex() {
        let a = zufall16().expect("Zufall des Systems");
        let b = zufall16().expect("Zufall des Systems");
        assert_ne!(a, b);
        let k = ansicht::startkennung::hex(&a);
        assert_eq!(k.len(), 32);
        assert!(k.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
    }
}

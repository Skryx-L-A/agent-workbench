//! Randomness of the start identifier (contract `seite` SE6 point 6, contract `dienst`, addendum "Start-Kennung"): 16 bytes of
//! the system for the 32 lower-case hex characters of [`ansicht::startkennung`]. Under Unix the window reads `/dev/urandom`,
//! the source of randomness of the system, without a package; under Windows it asks the system through `getrandom`
//! (`ProcessPrng`). Elsewhere it has no source; there [`zufall16`] gives `None`, and no start goes out: the window shows
//! `Kern::kein_zufall` like the browser view (contract `seite`, Nachtrag "Die Start-Kennung ist Pflicht").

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

#[cfg(windows)]
fn lesen() -> Option<[u8; 16]> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).ok()?;
    Some(b)
}

#[cfg(not(any(unix, windows)))]
fn lesen() -> Option<[u8; 16]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(unix, windows))]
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

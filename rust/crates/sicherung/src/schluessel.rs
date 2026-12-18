//! The key file (contract, section 6): `wb-sicherung-schluessel-1 <64 hex>` and LF, exactly 91 bytes.

use crate::Code;
use crate::format::{hex, hex_lesen};

/// The prefix of the line.
pub const VORSPANN: &str = "wb-sicherung-schluessel-1 ";
/// The length of the file.
pub const LAENGE: usize = 91;

/// The text of a key file.
#[must_use]
pub fn datei_text(schluessel: &[u8; 32]) -> String {
    format!("{VORSPANN}{}\n", hex(schluessel))
}

/// The 32 bytes of a key file.
///
/// # Errors
/// [`Code::SchluesselForm`] for every other form.
pub fn lesen(bytes: &[u8]) -> Result<[u8; 32], Code> {
    let f = Code::SchluesselForm;
    if bytes.len() != LAENGE || bytes.last() != Some(&b'\n') {
        return Err(f);
    }
    let text = std::str::from_utf8(&bytes[..LAENGE - 1]).map_err(|_| f)?;
    let rest = text.strip_prefix(VORSPANN).ok_or(f)?;
    let b = hex_lesen(rest).ok_or(f)?;
    let mut k = [0u8; 32];
    if b.len() != 32 {
        return Err(f);
    }
    k.copy_from_slice(&b);
    Ok(k)
}

/// A new key from the randomness of the system.
///
/// # Errors
/// [`Code::Intern`] when the system gives no randomness.
pub fn neu() -> Result<[u8; 32], Code> {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).map_err(|_| Code::Intern)?;
    Ok(k)
}

/// A new nonce of 24 bytes from the randomness of the system.
///
/// # Errors
/// [`Code::Intern`] when the system gives no randomness.
pub fn nonce() -> Result<[u8; 24], Code> {
    let mut n = [0u8; 24];
    getrandom::fill(&mut n).map_err(|_| Code::Intern)?;
    Ok(n)
}

/// True when neither the 32 bytes nor their hex stand in `datei` (contract, section 6, last point).
#[must_use]
pub fn nicht_enthalten(datei: &[u8], schluessel: &[u8; 32]) -> bool {
    let h = hex(schluessel);
    !enthaelt(datei, schluessel) && !enthaelt(datei, h.as_bytes())
}

fn enthaelt(heu: &[u8], nadel: &[u8]) -> bool {
    !nadel.is_empty() && heu.windows(nadel.len()).any(|w| w == nadel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form() {
        let k = [0xabu8; 32];
        let t = datei_text(&k);
        assert_eq!(t.len(), LAENGE);
        assert_eq!(lesen(t.as_bytes()), Ok(k));
        assert_eq!(
            lesen(t.to_uppercase().as_bytes()),
            Err(Code::SchluesselForm)
        );
        assert_eq!(lesen(&t.as_bytes()[..90]), Err(Code::SchluesselForm));
        let mut x = t.clone().into_bytes();
        x[90] = b' ';
        assert_eq!(lesen(&x), Err(Code::SchluesselForm));
        assert!(!nicht_enthalten(t.as_bytes(), &k));
        assert!(nicht_enthalten(b"abc", &k));
    }

    #[test]
    fn zufall() {
        assert_ne!(neu().ok(), neu().ok());
        assert_ne!(nonce().ok(), nonce().ok());
    }
}

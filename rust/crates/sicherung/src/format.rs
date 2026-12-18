//! The file of a backup (contract, section 4): head, cipher text with the tag of `Poly1305`, outer sha256. Stage 1 to 3.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};

use crate::Code;

/// Magic of the head.
pub const MAGIE: &[u8; 8] = b"WBSICHER";
/// Length of the head.
pub const KOPF: usize = 72;
/// Length of the tag of `Poly1305`.
pub const MARKE: usize = 16;
/// Length of the outer sha256.
pub const SUMME: usize = 32;
/// Least length of the plain text (the length field of the manifest).
pub const KLARTEXT_MIN: u64 = 4;
/// Largest plain text of version 1 (1 GiB; decision d).
pub const KLARTEXT_MAX: u64 = 1 << 30;
/// Bit 0 of the features: the backup holds personal data.
pub const MERKMAL_PERSONENBEZUG: u8 = 1;

/// The head of a backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kopf {
    /// Milliseconds since 1970 (UTC).
    pub erstellt_ms: u64,
    /// Bit 0 of the features.
    pub personenbezug: bool,
    /// The first 16 bytes of the key identifier.
    pub schluessel_id: [u8; 16],
    /// The nonce of `XChaCha20-Poly1305`.
    pub nonce: [u8; 24],
    /// Length of the plain text.
    pub laenge: u64,
}

impl Kopf {
    /// The 72 bytes of the head.
    #[must_use]
    pub fn bytes(&self) -> [u8; KOPF] {
        let mut k = [0u8; KOPF];
        k[..8].copy_from_slice(MAGIE);
        k[8..10].copy_from_slice(&1u16.to_be_bytes());
        k[10] = 1;
        k[11] = if self.personenbezug {
            MERKMAL_PERSONENBEZUG
        } else {
            0
        };
        k[12..20].copy_from_slice(&self.erstellt_ms.to_be_bytes());
        k[20..36].copy_from_slice(&self.schluessel_id);
        k[36..60].copy_from_slice(&self.nonce);
        k[60..68].copy_from_slice(&self.laenge.to_be_bytes());
        k
    }

    /// Stage 1 on the first bytes of a file and its whole length.
    ///
    /// # Errors
    /// [`Code::Form`] for every break of section 4.
    pub fn aus_anfang(anfang: &[u8], dateilaenge: u64) -> Result<Kopf, Code> {
        let rahmen = (KOPF + MARKE + SUMME) as u64;
        if anfang.len() < KOPF || dateilaenge < rahmen + KLARTEXT_MIN {
            return Err(Code::Form);
        }
        let k = &anfang[..KOPF];
        if &k[..8] != MAGIE
            || k[8..10] != [0, 1]
            || k[10] != 1
            || k[11] & !MERKMAL_PERSONENBEZUG != 0
        {
            return Err(Code::Form);
        }
        if k[68..72] != [0, 0, 0, 0] {
            return Err(Code::Form);
        }
        let laenge = u64::from_be_bytes(acht(&k[60..68]));
        if !(KLARTEXT_MIN..=KLARTEXT_MAX).contains(&laenge) || dateilaenge != rahmen + laenge {
            return Err(Code::Form);
        }
        let mut schluessel_id = [0u8; 16];
        schluessel_id.copy_from_slice(&k[20..36]);
        let mut nonce = [0u8; 24];
        nonce.copy_from_slice(&k[36..60]);
        Ok(Kopf {
            erstellt_ms: u64::from_be_bytes(acht(&k[12..20])),
            personenbezug: k[11] & MERKMAL_PERSONENBEZUG != 0,
            schluessel_id,
            nonce,
            laenge,
        })
    }
}

fn acht(b: &[u8]) -> [u8; 8] {
    let mut a = [0u8; 8];
    a.copy_from_slice(b);
    a
}

/// sha256 as 32 bytes (the implementation of `formate`).
#[must_use]
pub fn sha256(daten: &[u8]) -> [u8; 32] {
    let mut aus = [0u8; 32];
    if let Some(b) = hex_lesen(&formate::kette::sha256_hex(daten))
        && b.len() == 32
    {
        aus.copy_from_slice(&b);
    }
    aus
}

/// sha256 as 64 lower-case hex digits.
#[must_use]
pub fn sha256_hex(daten: &[u8]) -> String {
    formate::kette::sha256_hex(daten)
}

/// HMAC-SHA256 (RFC 2104) on the sha256 of `formate`.
#[must_use]
pub fn hmac_sha256(schluessel: &[u8], nachricht: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if schluessel.len() > 64 {
        block[..32].copy_from_slice(&sha256(schluessel));
    } else {
        block[..schluessel.len()].copy_from_slice(schluessel);
    }
    let mut innen = Vec::with_capacity(64 + nachricht.len());
    innen.extend(block.iter().map(|b| b ^ 0x36));
    innen.extend_from_slice(nachricht);
    let innen = sha256(&innen);
    let mut aussen = Vec::with_capacity(96);
    aussen.extend(block.iter().map(|b| b ^ 0x5c));
    aussen.extend_from_slice(&innen);
    sha256(&aussen)
}

/// Lower-case hex of `bytes`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const ZIFFERN: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(ZIFFERN[usize::from(b >> 4)]));
        s.push(char::from(ZIFFERN[usize::from(b & 15)]));
    }
    s
}

/// The bytes of lower-case hex, or `None` (also for upper case and an odd length).
#[must_use]
pub fn hex_lesen(text: &str) -> Option<Vec<u8>> {
    let b = text.as_bytes();
    if !b.len().is_multiple_of(2) {
        return None;
    }
    let ziffer = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    b.chunks(2)
        .map(|p| Some((ziffer(p[0])? << 4) | ziffer(p[1])?))
        .collect()
}

/// Compares in a time that does not depend on where the bytes differ.
#[must_use]
pub fn gleich(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The first 16 bytes of `sha256("werkbank-sicherung-schluessel-id" || 0x00 || schluessel)`.
#[must_use]
pub fn schluessel_id(schluessel: &[u8; 32]) -> [u8; 16] {
    let mut eingabe = b"werkbank-sicherung-schluessel-id\x00".to_vec();
    eingabe.extend_from_slice(schluessel);
    let h = sha256(&eingabe);
    let mut id = [0u8; 16];
    id.copy_from_slice(&h[..16]);
    id
}

/// Seals `klartext` into the bytes of a backup file.
///
/// # Errors
/// [`Code::ZuGross`] above 1 GiB, [`Code::Intern`] when the cipher fails or the text is shorter than four bytes.
pub fn versiegeln(
    klartext: &[u8],
    schluessel: &[u8; 32],
    nonce: [u8; 24],
    erstellt_ms: u64,
    personenbezug: bool,
) -> Result<Vec<u8>, Code> {
    let laenge = u64::try_from(klartext.len()).map_err(|_| Code::ZuGross)?;
    if laenge > KLARTEXT_MAX {
        return Err(Code::ZuGross);
    }
    if laenge < KLARTEXT_MIN {
        return Err(Code::Intern);
    }
    let kopf = Kopf {
        erstellt_ms,
        personenbezug,
        schluessel_id: schluessel_id(schluessel),
        nonce,
        laenge,
    }
    .bytes();
    let chiffre = XChaCha20Poly1305::new(Key::from_slice(schluessel));
    let chiffrat = chiffre
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: klartext,
                aad: &kopf,
            },
        )
        .map_err(|_| Code::Intern)?;
    let mut datei = Vec::with_capacity(KOPF + chiffrat.len() + SUMME);
    datei.extend_from_slice(&kopf);
    datei.extend_from_slice(&chiffrat);
    let summe = sha256(&datei);
    datei.extend_from_slice(&summe);
    Ok(datei)
}

/// Stage 1 to 3: the head, the outer sha256, the key identifier and the tag. Gives the head and the plain text.
///
/// # Errors
/// [`Code::Form`], [`Code::Pruefsumme`] or [`Code::Entschluesselung`], the first stage that fails.
pub fn oeffnen(datei: &[u8], schluessel: &[u8; 32]) -> Result<(Kopf, Vec<u8>), Code> {
    let laenge = u64::try_from(datei.len()).map_err(|_| Code::Form)?;
    let kopf = Kopf::aus_anfang(datei, laenge)?;
    let (vorn, summe) = datei.split_at(datei.len() - SUMME);
    if !gleich(&sha256(vorn), summe) {
        return Err(Code::Pruefsumme);
    }
    if !gleich(&kopf.schluessel_id, &schluessel_id(schluessel)) {
        return Err(Code::Entschluesselung);
    }
    let chiffre = XChaCha20Poly1305::new(Key::from_slice(schluessel));
    let klartext = chiffre
        .decrypt(
            XNonce::from_slice(&kopf.nonce),
            Payload {
                msg: &vorn[KOPF..],
                aad: &vorn[..KOPF],
            },
        )
        .map_err(|_| Code::Entschluesselung)?;
    Ok((kopf, klartext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_rfc4231_fall_2() {
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn hex_hin_und_her() {
        assert_eq!(
            hex_lesen(&hex(&[0, 1, 0xab, 0xff])),
            Some(vec![0, 1, 0xab, 0xff])
        );
        assert_eq!(hex_lesen("AB"), None);
        assert_eq!(hex_lesen("abc"), None);
    }

    #[test]
    fn gleich_vergleicht_alles() {
        assert!(gleich(b"abc", b"abc"));
        assert!(!gleich(b"abc", b"abd"));
        assert!(!gleich(b"abc", b"ab"));
    }

    #[test]
    fn versiegeln_und_oeffnen() {
        let k = [7u8; 32];
        let d = versiegeln(b"\0\0\0\0", &k, [1u8; 24], 5, true).unwrap_or_default();
        let (kopf, t) = oeffnen(&d, &k).unwrap_or_else(|_| panic!("oeffnen"));
        assert_eq!(t, b"\0\0\0\0");
        assert!(kopf.personenbezug);
        assert_eq!(kopf.erstellt_ms, 5);
        assert_eq!(
            oeffnen(&d, &[8u8; 32]).map(|_| ()),
            Err(Code::Entschluesselung)
        );
        assert_eq!(
            versiegeln(b"abc", &k, [1u8; 24], 5, false),
            Err(Code::Intern)
        );
    }
}

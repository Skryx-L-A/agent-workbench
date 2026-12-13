//! The throw-away CA of a cloud session, the pure part (contract 1, "Wegwerf-CA"; contract `modellweg`, sections 12 and 17a.10;
//! decision of the orchestrator, 11.12.2026: the CA under Windows through CNG): the DER of the certificate and of the key, and
//! their PEM. The certificate has the properties of the CA under Linux (`lauf::ca`): EC P-256, `CA:TRUE` with `pathlen` 0, key
//! usage `keyCertSign` and `cRLSign`, a subject key identifier, name constraints with a permitted DNS name for exactly every
//! host and the excluded IP ranges `0.0.0.0/0` and `::/0`, signed with ECDSA and SHA-256.
//!
//! No call of the system and no `unsafe`: the key pair and the signature come in from outside ([`bauen`]); under Windows from
//! CNG (`sys::P256`, [`crate::wegwerf_ca`]). So the encoding is tested on every system, also against the check of the exit.

use crate::Fehler;

/// The lifetime of the CA in seconds: 23 h, below the limit of 24 h of contract 8 (the value of `lauf::ca` under Linux).
pub const LAUFZEIT: i64 = 23 * 3600;
/// How far `notBefore` lies before the moment of the start (clock steps of the host; the value of `lauf::ca` under Linux).
pub const VORLAUF: i64 = 60;
/// The most hosts of one CA (contract 8, section 12: 1 to 16 targets).
pub const HOSTS_MAX: usize = 16;

/// What one certificate names.
pub struct Teile<'a> {
    /// The hosts of the target list, each a permitted DNS name.
    pub hosts: &'a [&'a str],
    /// The session, in the common name `werkbank sitzung <sitzung>`.
    pub sitzung: &'a str,
    /// `notBefore` in seconds since 1970.
    pub nicht_vor: i64,
    /// `notAfter` in seconds since 1970.
    pub nicht_nach: i64,
    /// Whether the certificate carries its name constraints. [`crate::wegwerf_ca`] always sets it; `false` exists for the
    /// counter probes of the check of the exit only.
    pub grenzen: bool,
}

/// The CA as PEM: the private key (PKCS#8, `PRIVATE KEY`) and the certificate (`CERTIFICATE`). The key is overwritten with
/// zeros when the value is dropped.
pub struct WegwerfCa {
    /// The key, PEM.
    pub schluessel: Vec<u8>,
    /// The certificate, PEM.
    pub zertifikat: Vec<u8>,
}

impl Drop for WegwerfCa {
    fn drop(&mut self) {
        crate::nullen(&mut self.schluessel);
    }
}

/// Whether `host` can stand in the name constraints: 1 to 253 bytes of lower-case letters, digits, `-` and `.`, no empty label
/// and no `*` (contract 8, section 12: no IP address, no `*`).
#[must_use]
pub fn host_form(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        && host.split('.').all(|l| !l.is_empty() && l.len() <= 63)
        && host.bytes().any(|b| !b.is_ascii_digit() && b != b'.')
}

/// Whether `sitzung` can stand in the common name: 1 to 64 bytes of ASCII letters, digits, `-` and `_`.
#[must_use]
pub fn sitzung_form(sitzung: &str) -> bool {
    !sitzung.is_empty()
        && sitzung.len() <= 64
        && sitzung
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The check of the inputs of a CA before any key exists.
///
/// # Errors
/// [`Fehler::Form`] for no host, more than [`HOSTS_MAX`], a host out of [`host_form`], a host twice, a session out of
/// [`sitzung_form`], or a lifetime that ends before it begins.
pub fn form(teile: &Teile<'_>) -> Result<(), Fehler> {
    let mut gesehen: Vec<&str> = Vec::new();
    for h in teile.hosts {
        if !host_form(h) || gesehen.contains(h) {
            return Err(Fehler::Form);
        }
        gesehen.push(h);
    }
    if gesehen.is_empty()
        || gesehen.len() > HOSTS_MAX
        || !sitzung_form(teile.sitzung)
        || teile.nicht_nach <= teile.nicht_vor
    {
        return Err(Fehler::Form);
    }
    Ok(())
}

/// The CA of `teile` for the key pair with the public point `punkt` (uncompressed, `04 || X || Y`) and the secret scalar
/// `geheim`, signed by `signieren`, which gets the SHA-256 digest of the part to be signed and gives the signature as `r || s`,
/// 32 bytes each.
///
/// # Errors
/// [`Fehler::Form`] for the inputs [`form`] refuses, a point that is not uncompressed, or a time outside 1970 to 9999; the error
/// of `signieren`.
pub fn bauen(
    teile: &Teile<'_>,
    punkt: &[u8; 65],
    geheim: &[u8; 32],
    signieren: impl FnOnce(&[u8; 32]) -> Result<[u8; 64], Fehler>,
) -> Result<WegwerfCa, Fehler> {
    form(teile)?;
    if punkt[0] != 0x04 {
        return Err(Fehler::Form);
    }
    let tbs = tbs(teile, punkt)?;
    let digest = sha256(&tbs);
    let sig = signieren(&digest)?;
    let mut zert = Vec::new();
    zert.extend_from_slice(&tbs);
    zert.extend_from_slice(&ALG_ECDSA_SHA256);
    zert.extend(bitstring(&signatur_der(&sig)));
    let zert = tlv(0x30, &zert);
    let mut schluessel_der = pkcs8(geheim, punkt);
    let schluessel = pem("PRIVATE KEY", &schluessel_der);
    crate::nullen(&mut schluessel_der);
    Ok(WegwerfCa {
        schluessel,
        zertifikat: pem("CERTIFICATE", &zert),
    })
}

/// `ecdsa-with-SHA256` (1.2.840.10045.4.3.2) as an algorithm identifier without parameters.
const ALG_ECDSA_SHA256: [u8; 12] = [
    0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02,
];
/// `id-ecPublicKey` (1.2.840.10045.2.1) with the curve `prime256v1` (1.2.840.10045.3.1.7).
const ALG_EC_P256: [u8; 21] = [
    0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48,
    0xce, 0x3d, 0x03, 0x01, 0x07,
];
/// The object identifiers of the name attribute and of the extensions.
const OID_CN: [u8; 3] = [0x55, 0x04, 0x03];
const OID_BASIS: [u8; 3] = [0x55, 0x1d, 0x13];
const OID_NUTZUNG: [u8; 3] = [0x55, 0x1d, 0x0f];
const OID_SKI: [u8; 3] = [0x55, 0x1d, 0x0e];
const OID_GRENZEN: [u8; 3] = [0x55, 0x1d, 0x1e];

/// A DER element: the tag, the length in its shortest form, the content.
fn tlv(tag: u8, inhalt: &[u8]) -> Vec<u8> {
    let mut v = vec![tag];
    let n = inhalt.len();
    if n < 0x80 {
        // below 0x80, so the cast keeps the value
        v.push(u8::try_from(n).unwrap_or(0));
    } else {
        let bytes = n.to_be_bytes();
        let erste = bytes
            .iter()
            .position(|b| *b != 0)
            .unwrap_or(bytes.len() - 1);
        let laenge = &bytes[erste..];
        v.push(0x80 | u8::try_from(laenge.len()).unwrap_or(0));
        v.extend_from_slice(laenge);
    }
    v.extend_from_slice(inhalt);
    v
}

/// A positive INTEGER of the big-endian bytes `b`: leading zeros dropped, one zero added when the top bit is set.
fn ganzzahl(b: &[u8]) -> Vec<u8> {
    let erste = b
        .iter()
        .position(|x| *x != 0)
        .unwrap_or(b.len().saturating_sub(1));
    let mut inhalt = Vec::new();
    if b.get(erste).is_some_and(|x| x & 0x80 != 0) {
        inhalt.push(0);
    }
    inhalt.extend_from_slice(&b[erste..]);
    if inhalt.is_empty() {
        inhalt.push(0);
    }
    tlv(0x02, &inhalt)
}

/// A BIT STRING without unused bits.
fn bitstring(b: &[u8]) -> Vec<u8> {
    let mut inhalt = vec![0];
    inhalt.extend_from_slice(b);
    tlv(0x03, &inhalt)
}

/// An extension: its OID, the flag `critical` when set, and its value in an OCTET STRING.
fn erweiterung(oid: &[u8], kritisch: bool, wert: &[u8]) -> Vec<u8> {
    let mut inhalt = tlv(0x06, oid);
    if kritisch {
        inhalt.extend_from_slice(&[0x01, 0x01, 0xff]);
    }
    inhalt.extend(tlv(0x04, wert));
    tlv(0x30, &inhalt)
}

/// The name `CN=werkbank sitzung <sitzung>` (`UTF8String`).
fn name(sitzung: &str) -> Vec<u8> {
    let mut atv = tlv(0x06, &OID_CN);
    atv.extend(tlv(0x0c, format!("werkbank sitzung {sitzung}").as_bytes()));
    tlv(0x30, &tlv(0x31, &tlv(0x30, &atv)))
}

/// A time of the validity: `UTCTime` `YYMMDDhhmmssZ` from 1950 to 2049, else `GeneralizedTime` `YYYYMMDDhhmmssZ` (RFC 5280,
/// section 4.1.2.5).
fn zeit(sekunden: i64) -> Result<Vec<u8>, Fehler> {
    let ms = sekunden.checked_mul(1000).ok_or(Fehler::Form)?;
    let text = formate::kette::zeit_text(ms).map_err(|_| Fehler::Form)?;
    // `JJJJ-MM-TTThh:mm:ss.mmmZ`
    let ziffern: String = text[..19].chars().filter(char::is_ascii_digit).collect();
    let jahr: i64 = text[..4].parse().map_err(|_| Fehler::Form)?;
    Ok(if (1950..2050).contains(&jahr) {
        tlv(0x17, format!("{}Z", &ziffern[2..]).as_bytes())
    } else {
        tlv(0x18, format!("{ziffern}Z").as_bytes())
    })
}

/// The SHA-256 digest of `daten` (`formate::kette::sha256_hex`, a tested implementation of the workspace).
fn sha256(daten: &[u8]) -> [u8; 32] {
    let hex = formate::kette::sha256_hex(daten);
    let mut d = [0u8; 32];
    for (i, z) in d.iter_mut().enumerate() {
        *z = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap_or(0);
    }
    d
}

/// The subject public key info of the point.
fn spki(punkt: &[u8; 65]) -> Vec<u8> {
    let mut inhalt = ALG_EC_P256.to_vec();
    inhalt.extend(bitstring(punkt));
    tlv(0x30, &inhalt)
}

/// The value of the extension `nameConstraints`: permitted `dNSName` per host, excluded `iPAddress` `0.0.0.0/0` and `::/0`.
fn grenzen_wert(hosts: &[&str]) -> Vec<u8> {
    let erlaubt: Vec<u8> = hosts
        .iter()
        .flat_map(|h| tlv(0x30, &tlv(0x82, h.as_bytes())))
        .collect();
    let mut aus = tlv(0x30, &tlv(0x87, &[0u8; 8]));
    aus.extend(tlv(0x30, &tlv(0x87, &[0u8; 32])));
    let mut inhalt = tlv(0xa0, &erlaubt);
    inhalt.extend(tlv(0xa1, &aus));
    tlv(0x30, &inhalt)
}

/// The part to be signed (`TBSCertificate`): version 3, a serial from the digest of the point, the algorithm, the same name as
/// issuer and subject, the validity, the key and the extensions.
fn tbs(t: &Teile<'_>, punkt: &[u8; 65]) -> Result<Vec<u8>, Fehler> {
    let kennung = sha256(punkt);
    // 16 bytes, positive, the first byte not zero (shortest form)
    let mut serial = [0u8; 16];
    serial.copy_from_slice(&kennung[16..]);
    serial[0] = (serial[0] & 0x7f) | 0x40;
    let mut gueltig = zeit(t.nicht_vor)?;
    gueltig.extend(zeit(t.nicht_nach)?);
    let mut erw = erweiterung(
        &OID_BASIS,
        true,
        &tlv(0x30, &[0x01, 0x01, 0xff, 0x02, 0x01, 0x00]),
    );
    // keyCertSign (bit 5) and cRLSign (bit 6): one byte 0x06 with one unused bit
    erw.extend(erweiterung(&OID_NUTZUNG, true, &[0x03, 0x02, 0x01, 0x06]));
    // RFC 7093, method 1: the leftmost 160 bits of the SHA-256 of the key
    erw.extend(erweiterung(&OID_SKI, false, &tlv(0x04, &kennung[..20])));
    if t.grenzen {
        erw.extend(erweiterung(&OID_GRENZEN, true, &grenzen_wert(t.hosts)));
    }
    let mut inhalt = vec![0xa0, 0x03, 0x02, 0x01, 0x02];
    inhalt.extend(ganzzahl(&serial));
    inhalt.extend_from_slice(&ALG_ECDSA_SHA256);
    inhalt.extend(name(t.sitzung));
    inhalt.extend(tlv(0x30, &gueltig));
    inhalt.extend(name(t.sitzung));
    inhalt.extend(spki(punkt));
    inhalt.extend(tlv(0xa3, &tlv(0x30, &erw)));
    Ok(tlv(0x30, &inhalt))
}

/// The signature `r || s` as `ECDSA-Sig-Value`.
fn signatur_der(sig: &[u8; 64]) -> Vec<u8> {
    let mut inhalt = ganzzahl(&sig[..32]);
    inhalt.extend(ganzzahl(&sig[32..]));
    tlv(0x30, &inhalt)
}

/// The key as PKCS#8 `PrivateKeyInfo` with an `ECPrivateKey` (RFC 5915) that carries the public point.
fn pkcs8(geheim: &[u8; 32], punkt: &[u8; 65]) -> Vec<u8> {
    let mut ec = vec![0x02, 0x01, 0x01];
    ec.extend(tlv(0x04, geheim));
    ec.extend(tlv(0xa1, &bitstring(punkt)));
    let mut ec = tlv(0x30, &ec);
    let mut inhalt = vec![0x02, 0x01, 0x00];
    inhalt.extend_from_slice(&ALG_EC_P256);
    inhalt.extend(tlv(0x04, &ec));
    crate::nullen(&mut ec);
    let v = tlv(0x30, &inhalt);
    crate::nullen(&mut inhalt);
    v
}

/// Base64 (RFC 4648, section 4) with padding.
fn base64(daten: &[u8]) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut v = Vec::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b0 = u32::from(block[0]);
        let b1 = block.get(1).copied().map_or(0, u32::from);
        let b2 = block.get(2).copied().map_or(0, u32::from);
        let n = (b0 << 16) | (b1 << 8) | b2;
        for i in 0..4 {
            if i <= block.len() {
                v.push(ALPHABET[usize::try_from((n >> (18 - 6 * i)) & 0x3f).unwrap_or(0)]);
            } else {
                v.push(b'=');
            }
        }
    }
    v
}

/// PEM with the label `art`: the Base64 of `der` in lines of 64 characters, each with LF.
fn pem(art: &str, der: &[u8]) -> Vec<u8> {
    let mut v = format!("-----BEGIN {art}-----\n").into_bytes();
    let mut text = base64(der);
    for zeile in text.chunks(64) {
        v.extend_from_slice(zeile);
        v.push(b'\n');
    }
    crate::nullen(&mut text);
    v.extend_from_slice(format!("-----END {art}-----\n").as_bytes());
    v
}

#[cfg(test)]
mod tests;

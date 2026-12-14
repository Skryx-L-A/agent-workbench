//! The key pair and the signature of the throw-away CA through CNG (`bcrypt.dll`, decision of the orchestrator, 11.12.2026): an
//! ephemeral ECDSA P-256 key pair that lives only in this process, its export as point and scalar, and the signature of one
//! SHA-256 digest. The certificate itself is pure DER ([`crate::ca`]). Windows only; together with `windows.rs`,
//! `beschreibung.rs`, `umgebung.rs` and `ladeconfig.rs` the only place of the crate with `unsafe`. Seven `unsafe` blocks, each
//! with a `SAFETY` comment that names the check of the status and the length of every buffer.
//!
//! The sha256 of a stream ([`sha256_strom`], decision of the orchestrator, 13.12.2026: the program of `opencode` before each
//! start): a hash object of CNG on the pseudo handle of SHA-256, fed piece by piece from a buffer of its own. Four more `unsafe`
//! blocks with their `SAFETY` comments.

use std::ptr;

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_ECCPRIVATE_BLOB, BCRYPT_ECDSA_P256_ALGORITHM,
    BCRYPT_ECDSA_PRIVATE_P256_MAGIC, BCRYPT_KEY_HANDLE, BCryptCloseAlgorithmProvider,
    BCryptDestroyKey, BCryptExportKey, BCryptFinalizeKeyPair, BCryptGenerateKeyPair,
    BCryptOpenAlgorithmProvider, BCryptSignHash,
};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
    BCryptFinishHash, BCryptHashData,
};

use crate::Fehler;
use crate::ca::{Teile, WegwerfCa, bauen};

/// The length of a private blob of P-256: the header `BCRYPT_ECCKEY_BLOB` (magic and key length, 4 bytes each), then X, Y
/// and d with 32 bytes each.
const BLOB_LAENGE: usize = 8 + 3 * 32;

/// The status of a call as an error: `STATUS_SUCCESS` (0) only is success.
fn status(st: i32) -> Result<(), Fehler> {
    if st == 0 { Ok(()) } else { Err(Fehler::Os(st)) }
}

/// An ephemeral P-256 key pair of CNG. Dropping it destroys the key and closes the provider.
struct P256 {
    alg: BCRYPT_ALG_HANDLE,
    schluessel: BCRYPT_KEY_HANDLE,
}

impl Drop for P256 {
    fn drop(&mut self) {
        if !self.schluessel.is_null() {
            // SAFETY: `schluessel` is the key that `BCryptGenerateKeyPair` gave this value and nobody else holds; it is destroyed
            // once, here. The status is ignored: nothing is left to do with a key that cannot be destroyed.
            let _ = unsafe { BCryptDestroyKey(self.schluessel) };
        }
        if !self.alg.is_null() {
            // SAFETY: `alg` is the provider that `BCryptOpenAlgorithmProvider` gave this value, closed once, here, after its key;
            // flags 0. The status is ignored for the same reason.
            let _ = unsafe { BCryptCloseAlgorithmProvider(self.alg, 0) };
        }
    }
}

impl P256 {
    /// A new key pair: the provider `ECDSA_P256`, a key of 256 bits, finalized.
    fn neu() -> Result<Self, Fehler> {
        let mut p = P256 {
            alg: ptr::null_mut(),
            schluessel: ptr::null_mut(),
        };
        // SAFETY: `p.alg` is a valid place for one handle; the name of the algorithm is a static NUL-terminated wide string of
        // windows-sys; no implementation (null) and flags 0. The status is checked below before the handle is used; on an error
        // the handle stays null and `Drop` does not close it.
        let st = unsafe {
            BCryptOpenAlgorithmProvider(&raw mut p.alg, BCRYPT_ECDSA_P256_ALGORITHM, ptr::null(), 0)
        };
        status(st)?;
        if p.alg.is_null() {
            return Err(Fehler::Os(st));
        }
        // SAFETY: `p.alg` is the open provider (status checked above); `p.schluessel` is a valid place for one handle; 256 is the
        // only length of P-256; flags 0. The status is checked below.
        let st = unsafe { BCryptGenerateKeyPair(p.alg, &raw mut p.schluessel, 256, 0) };
        status(st)?;
        if p.schluessel.is_null() {
            return Err(Fehler::Os(st));
        }
        // SAFETY: `p.schluessel` is the key just made and not yet finalized (status of the creation checked above); flags 0. The
        // status is checked below; no buffer is passed.
        let st = unsafe { BCryptFinalizeKeyPair(p.schluessel, 0) };
        status(st)?;
        Ok(p)
    }

    /// The public point (`04 || X || Y`) and the secret scalar d, from the private blob of the key. The blob is overwritten
    /// before it is freed.
    fn teile(&self) -> Result<([u8; 65], [u8; 32]), Fehler> {
        let mut blob = [0u8; BLOB_LAENGE];
        let mut geschrieben = 0u32;
        let laenge = u32::try_from(BLOB_LAENGE).map_err(|_| Fehler::Form)?;
        // SAFETY: `self.schluessel` is a finalized key (`neu`); no key to export with (null); the type of the blob is a static
        // NUL-terminated wide string of windows-sys; `blob` is a buffer of exactly `BLOB_LAENGE` (104) bytes and that length is
        // passed, so the call writes at most 104 bytes; `geschrieben` receives the written length. Status and length are
        // checked below before a byte is read.
        let st = unsafe {
            BCryptExportKey(
                self.schluessel,
                ptr::null_mut(),
                BCRYPT_ECCPRIVATE_BLOB,
                blob.as_mut_ptr(),
                laenge,
                &raw mut geschrieben,
                0,
            )
        };
        let ergebnis = status(st).and_then(|()| {
            let magie = u32::from_le_bytes([blob[0], blob[1], blob[2], blob[3]]);
            let schluessellaenge = u32::from_le_bytes([blob[4], blob[5], blob[6], blob[7]]);
            if geschrieben != laenge
                || magie != BCRYPT_ECDSA_PRIVATE_P256_MAGIC
                || schluessellaenge != 32
            {
                return Err(Fehler::Form);
            }
            let mut punkt = [0u8; 65];
            punkt[0] = 0x04;
            punkt[1..].copy_from_slice(&blob[8..72]);
            let mut geheim = [0u8; 32];
            geheim.copy_from_slice(&blob[72..104]);
            Ok((punkt, geheim))
        });
        super::nullen(&mut blob);
        ergebnis
    }

    /// The signature of the SHA-256 digest `digest` as `r || s`.
    fn signieren(&self, digest: &[u8; 32]) -> Result<[u8; 64], Fehler> {
        let mut sig = [0u8; 64];
        let mut geschrieben = 0u32;
        // SAFETY: `self.schluessel` is a finalized key (`neu`); ECDSA takes no padding information (null); the input is the
        // 32 bytes of `digest` with the length 32; the output is `sig` with exactly 64 bytes, the length of `r || s` for P-256,
        // and that length is passed; `geschrieben` receives the written length; flags 0. Status and length are checked below.
        let st = unsafe {
            BCryptSignHash(
                self.schluessel,
                ptr::null(),
                digest.as_ptr(),
                32,
                sig.as_mut_ptr(),
                64,
                &raw mut geschrieben,
                0,
            )
        };
        status(st)?;
        if geschrieben != 64 {
            return Err(Fehler::Form);
        }
        Ok(sig)
    }
}

/// The throw-away CA of `teile` with a new key pair of CNG. The scalar is overwritten before it is freed; the key pair ends
/// with the call.
pub(crate) fn wegwerf_ca(teile: &Teile<'_>) -> Result<WegwerfCa, Fehler> {
    let paar = P256::neu()?;
    let (punkt, mut geheim) = paar.teile()?;
    let ca = bauen(teile, &punkt, &geheim, |d| paar.signieren(d));
    super::nullen(&mut geheim);
    ca
}

/// The size of a piece that [`sha256_strom`] reads and hands to CNG at once.
const STUECK: usize = 1 << 20;

/// A hash object of SHA-256 of CNG. Dropping it destroys the object.
struct Sha256 {
    griff: BCRYPT_HASH_HANDLE,
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        if !self.griff.is_null() {
            // SAFETY: `griff` is the hash object that `BCryptCreateHash` gave this value and nobody else holds; it is destroyed
            // once, here. The status is ignored: nothing is left to do with an object that cannot be destroyed.
            let _ = unsafe { BCryptDestroyHash(self.griff) };
        }
    }
}

impl Sha256 {
    /// A new hash object on the pseudo handle `BCRYPT_SHA256_ALG_HANDLE` (Windows 10 and later), its memory kept by CNG.
    fn neu() -> Result<Self, Fehler> {
        let mut h = Sha256 {
            griff: ptr::null_mut(),
        };
        // SAFETY: `h.griff` is a valid place for one handle; the algorithm is the pseudo handle of SHA-256 of windows-sys, which
        // needs no open provider; no buffer for the object (null, length 0: CNG keeps its memory), no secret (null, length 0),
        // flags 0. The status is checked below before the handle is used; on an error the handle stays null and `Drop` does
        // not destroy it.
        let st = unsafe {
            BCryptCreateHash(
                BCRYPT_SHA256_ALG_HANDLE,
                &raw mut h.griff,
                ptr::null_mut(),
                0,
                ptr::null(),
                0,
                0,
            )
        };
        status(st)?;
        Ok(h)
    }

    /// Hashes the bytes of `stueck`, at most [`STUECK`] long.
    fn daten(&mut self, stueck: &[u8]) -> Result<(), Fehler> {
        let laenge = u32::try_from(stueck.len()).map_err(|_| Fehler::ZuLang)?;
        // SAFETY: `self.griff` is a hash object of `neu` that is not finished; the input is `stueck` with its own length, which
        // fits in `u32` (checked above); CNG only reads it; flags 0. The status is checked below.
        let st = unsafe { BCryptHashData(self.griff, stueck.as_ptr(), laenge, 0) };
        status(st)
    }

    /// The digest of the bytes hashed so far; the object is finished then and ends with the value.
    fn ende(self) -> Result<[u8; 32], Fehler> {
        let mut digest = [0u8; 32];
        // SAFETY: `self.griff` is a hash object of `neu` that is not finished; the output is `digest` with exactly 32 bytes, the
        // length of a digest of SHA-256, and that length is passed; flags 0. The status is checked below; `Drop` destroys the
        // object after this call.
        let st = unsafe { BCryptFinishHash(self.griff, digest.as_mut_ptr(), 32, 0) };
        status(st)?;
        Ok(digest)
    }
}

/// The sha256 of what `quelle` gives, at most `max` bytes: read in pieces of [`STUECK`] into a buffer of its own and hashed
/// piece by piece, so the content never stands in memory as a whole.
pub(crate) fn sha256_strom(quelle: &mut dyn std::io::Read, max: u64) -> Result<[u8; 32], Fehler> {
    let mut h = Sha256::neu()?;
    let mut puffer = vec![0u8; STUECK];
    let mut gelesen = 0u64;
    loop {
        let n = match quelle.read(&mut puffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.raw_os_error().map_or(Fehler::System, Fehler::Os)),
        };
        gelesen = gelesen.saturating_add(u64::try_from(n).map_err(|_| Fehler::ZuLang)?);
        if gelesen > max {
            return Err(Fehler::ZuLang);
        }
        h.daten(puffer.get(..n).ok_or(Fehler::ZuLang)?)?;
    }
    h.ende()
}

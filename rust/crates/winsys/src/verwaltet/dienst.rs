//! The SID of a virtual service account `NT SERVICE\<name>`, computed without the system: `S-1-5-80-` and the SHA-1 of the name
//! in capitals as UTF-16LE, read as five 32-bit numbers in little-endian order (the rule of `RtlCreateServiceSid`). The same
//! rule stands in the crate `peerkanal` (`Sid::dienst`); `winsys` keeps its own copy, so that it depends on no further crate.

use crate::sid::Sid;

/// The name of the service of the model way (`NT SERVICE\wb-modellweg`, the role `bruecke` of the holder configuration), whose
/// SID is the fourth entry of the log folder of a person.
pub(crate) const MODELLWEG_DIENST: &str = "wb-modellweg";

/// The SID of `NT SERVICE\<name>`: `S-1-5-80-` and the SHA-1 of the name in capitals as UTF-16LE, its 20 bytes read as five
/// 32-bit numbers in little-endian order. The capitals are those of ASCII; for a name whose letters are ASCII (every service of
/// the package) they are those of the system. No system call: the value is the same on every system.
pub(crate) fn dienst_sid(name: &str) -> Sid {
    let utf16: Vec<u8> = name
        .to_ascii_uppercase()
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    Sid::dienst_aus_hash(&sha1(&utf16))
}

/// SHA-1 (FIPS 180-4), only for [`dienst_sid`]: the system derives the SID of a service with it. No secret depends on it.
#[allow(clippy::many_single_char_names)] // the names of FIPS 180-4
fn sha1(daten: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut nachricht = daten.to_vec();
    let bits = (daten.len() as u64).wrapping_mul(8);
    nachricht.push(0x80);
    // Zeros up to 56 bytes modulo 64, in closed form: in a loop `while len % 64 != 56` a changed `%` never ends and grows the
    // message without a limit.
    let nullen = (119 - daten.len() % 64) % 64;
    nachricht.resize(nachricht.len() + nullen, 0);
    nachricht.extend_from_slice(&bits.to_be_bytes());
    for block in nachricht.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, c) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*c);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        // Ch and Maj of FIPS 180-4 as sums of two terms without a common bit: the sum is their OR. With `|` the operator `^`
        // would give the same value, so a changed operator would not show.
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) + (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) + (d & (b ^ c)), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut aus = [0u8; 20];
    for (i, x) in h.iter().enumerate() {
        aus[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: [u8; 20]) -> String {
        b.iter().fold(String::new(), |mut t, x| {
            use std::fmt::Write;
            let _ = write!(t, "{x:02x}");
            t
        })
    }

    /// The vectors of FIPS 180-4 (empty, "abc", two blocks) and each length around the edges of the padding; the values of the
    /// lengths are those of Python `hashlib` over the bytes `(7 * i + 1) mod 256`, as in `peerkanal`.
    #[test]
    fn sha1_bekannte_werte() {
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            hex(sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex(sha1(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
        for (n, soll) in [
            (55, "04bb34aef4880b625e6b1564a014abd25fc02bfe"),
            (64, "54305ee7e4c7bc5a96afc6d1994fc52d9bcb665f"),
            (119, "6839d6c27f22ed884ac43ae6bd3bfcee9e04b938"),
            (120, "8c40517a14ab8b78fd4b8958f4e31254a34c3fb0"),
        ] {
            let daten: Vec<u8> = (0..n)
                .map(|i: u8| i.wrapping_mul(7).wrapping_add(1))
                .collect();
            assert_eq!(hex(sha1(&daten)), soll, "{n}");
        }
    }

    /// `NT SERVICE\TrustedInstaller` is documented by Microsoft ("Well-known SIDs"; the owner of `C:\Windows\System32`) and the
    /// same on every Windows. The SIDs of the services of the package are the values of Python `hashlib` over the name in
    /// capitals as UTF-16LE; `wb-modellweg` and `wb-halter` also stand as test values in the crate `halter` (`W_MW`, `W_HALTER`,
    /// `crates/halter/src/konfig.rs`), `wb-plattform` in `peerkanal` (measured there with `sc showsid` in a VM). The name counts
    /// in capitals; the binary form is the one of the text.
    #[test]
    fn bekannte_dienst_sids() {
        let text = |n: &str| dienst_sid(n).text();
        let trusted = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
        assert_eq!(text("TrustedInstaller"), trusted);
        assert_eq!(text("trustedinstaller"), trusted);
        assert_eq!(
            dienst_sid("TrustedInstaller"),
            Sid::aus_text(trusted).expect("form")
        );
        assert_eq!(MODELLWEG_DIENST, "wb-modellweg");
        assert_eq!(
            text(MODELLWEG_DIENST),
            "S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873"
        );
        assert_eq!(
            text("wb-halter"),
            "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801"
        );
        assert_eq!(
            text("wb-plattform"),
            "S-1-5-80-3008460381-3285883375-3225195253-229837603-2978416923"
        );
        assert_eq!(text("a_b.c"), text("A_B.C"));
        assert_ne!(text("wb-modellweg"), text("wb-modellweg2"));
    }
}

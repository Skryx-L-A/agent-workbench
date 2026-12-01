//! The forms of a secret that a leak lock looks for, in one place for the holder and the model path: the bytes
//! themselves, Base64 and Base64url (with or without padding, at each of the three offsets in the text), and each of
//! them also percent encoded (upper or lower case hex, also mixed with plain bytes). A caller may add the hex form of a
//! secret ([`hexform`]); it is found in upper, lower and mixed case. No clock, no state, no allocation beyond the views.

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const B64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const HEX: &[u8; 16] = b"0123456789abcdef";

/// `true` if `nadel` stands in `heu`.
#[must_use]
pub fn enthaelt(heu: &[u8], nadel: &[u8]) -> bool {
    !nadel.is_empty() && nadel.len() <= heu.len() && heu.windows(nadel.len()).any(|f| f == nadel)
}

/// `true` if `nadel` stands in `heu`, upper and lower case ASCII letters counted as the same.
fn enthaelt_ohne_fall(heu: &[u8], nadel: &[u8]) -> bool {
    !nadel.is_empty()
        && nadel.len() <= heu.len()
        && heu
            .windows(nadel.len())
            .any(|f| f.eq_ignore_ascii_case(nadel))
}

/// The Base64 characters of `bytes` in `alphabet`, without padding; the last character may hold bits of zero.
fn zeichen(bytes: &[u8], alphabet: &[u8; 64]) -> Vec<u8> {
    let bits = bytes.len() * 8;
    (0..bits.div_ceil(6))
        .map(|i| {
            let mut n = 0usize;
            for b in i * 6..i * 6 + 6 {
                let bit = bytes.get(b / 8).map_or(0, |x| (x >> (7 - b % 8)) & 1);
                n = n * 2 + usize::from(bit);
            }
            alphabet[n]
        })
        .collect()
}

/// The forms of `wert` the lock looks for: the bytes themselves and, for each offset (0, 1 or 2 bytes before it in the
/// encoded text) and both alphabets, the Base64 characters that only bytes of `wert` determine. Padding and the bytes
/// around the secret change only the characters at both ends, so the form holds with and without padding.
#[must_use]
pub fn formen(wert: &[u8]) -> Vec<Vec<u8>> {
    let mut f = vec![wert.to_vec()];
    for versatz in 0..3 {
        let mut roh = vec![0u8; versatz];
        roh.extend_from_slice(wert);
        let erstes = (8 * versatz).div_ceil(6);
        let ende = 8 * (versatz + wert.len()) / 6;
        if ende <= erstes {
            continue;
        }
        for alphabet in [B64, B64URL] {
            let form = zeichen(&roh, alphabet)[erstes..ende].to_vec();
            if !f.contains(&form) {
                f.push(form);
            }
        }
    }
    f
}

/// The hex form of `wert`: two lower case hex digits per byte. [`trifft`] finds it in any case.
#[must_use]
pub fn hexform(wert: &[u8]) -> Vec<u8> {
    wert.iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 0x0f)]])
        .collect()
}

fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// `daten` with every `%XX` (upper or lower case hex) replaced by its byte; `None` if there is no `%`.
#[must_use]
pub fn prozent_dekodiert(daten: &[u8]) -> Option<Vec<u8>> {
    if !daten.contains(&b'%') {
        return None;
    }
    let mut aus = Vec::with_capacity(daten.len());
    // walk along the rest instead of an index: a changed step of an index would only hang the loop
    let mut rest = daten;
    while let Some((&c, nach)) = rest.split_first() {
        if c == b'%'
            && let [h, l, ..] = nach
            && let (Some(h), Some(l)) = (hex(*h), hex(*l))
        {
            aus.push(h * 16 + l);
            rest = &nach[2..];
        } else {
            aus.push(c);
            rest = nach;
        }
    }
    Some(aus)
}

/// `true` if one of `formen` stands in `daten`, or one of `hexformen` in any case of its letters, in `daten` itself or
/// in `daten` with its percent encoding undone.
#[must_use]
pub fn trifft(formen: &[Vec<u8>], hexformen: &[Vec<u8>], daten: &[u8]) -> bool {
    let dekodiert = prozent_dekodiert(daten);
    let sichten = std::iter::once(daten).chain(dekodiert.as_deref());
    sichten.into_iter().any(|s| {
        formen.iter().any(|f| enthaelt(s, f)) || hexformen.iter().any(|f| enthaelt_ohne_fall(s, f))
    })
}

/// `true` if one of `formen` stands in `daten` or in `daten` with its percent encoding undone (no hex form).
#[must_use]
pub fn trifft_formen(formen: &[Vec<u8>], daten: &[u8]) -> bool {
    trifft(formen, &[], daten)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeichen_wie_rfc_4648() {
        assert_eq!(zeichen(b"Man", B64), b"TWFu");
        assert_eq!(zeichen(b"Ma", B64), b"TWE");
        assert_eq!(zeichen(b"M", B64), b"TQ");
        assert_eq!(zeichen(&[0xfb, 0xff], B64), b"+/8");
        assert_eq!(zeichen(&[0xfb, 0xff], B64URL), b"-_8");
        assert_eq!(zeichen(b"", B64), b"");
    }

    #[test]
    fn formen_eines_werts() {
        let f = formen(b"Man");
        assert_eq!(f[0], b"Man");
        assert!(f.contains(&b"TWFu".to_vec()), "offset 0");
        // offset 1: x M a n -> only the characters of bits 12..30
        assert!(
            f.contains(&zeichen(b"\0Man", B64)[2..5].to_vec()),
            "offset 1"
        );
        assert!(
            f.contains(&zeichen(b"\0\0Man", B64)[3..6].to_vec()),
            "offset 2"
        );
        assert_eq!(f.len(), 4, "the alphabets agree here, no form twice");
        assert_eq!(formen(b"").len(), 1, "an empty value has only itself");
    }

    #[test]
    fn prozent_dekodiert_jede_schreibweise() {
        assert_eq!(prozent_dekodiert(b"abc"), None);
        assert_eq!(
            prozent_dekodiert(b"%4a%4A%Ff%09%af%AF%zz%4").expect("%"),
            b"JJ\xff\x09\xaf\xaf%zz%4"
        );
        assert_eq!(prozent_dekodiert(b"%g0%0g%").expect("%"), b"%g0%0g%");
        assert_eq!(
            prozent_dekodiert(b"%30%39%41%46%61%66").expect("%"),
            b"09AFaf"
        );
    }

    #[test]
    fn hexform_jedes_halbbyte() {
        assert_eq!(hexform(b""), b"");
        assert_eq!(
            hexform(&[0x00, 0x09, 0x0a, 0x0f, 0x10, 0x9f, 0xa0, 0xff]),
            b"00090a0f109fa0ff"
        );
        assert_eq!(hexform(b"Ab~"), b"41627e");
    }

    #[test]
    fn hex_in_jedem_fall_auch_prozentkodiert() {
        let hex = [hexform(b"Ab~z")];
        for text in [
            &b"x=41627e7a;"[..],
            b"x=41627E7A;",
            b"x=41627e7A;",
            b"%34%31%36%32%37%65%37%61",
        ] {
            assert!(trifft(&[], &hex, text), "{}", String::from_utf8_lossy(text));
        }
        for text in [&b"41627e7b"[..], b"41627e7", b"4162 7e7a", b""] {
            assert!(
                !trifft(&[], &hex, text),
                "{}",
                String::from_utf8_lossy(text)
            );
        }
        assert!(trifft(&[], &hex, b"41627E7a"), "the whole text is the form");
        assert!(
            !trifft(&[], &[Vec::new()], b"abc"),
            "an empty form finds nothing"
        );
        assert!(
            !trifft(&[Vec::new()], &[], b"abc"),
            "an empty form finds nothing"
        );
    }

    #[test]
    fn formen_nur_genau_hex_ohne_fall() {
        let f = formen(b"Ab~z");
        assert!(trifft(&f, &[], b"..Ab~z.."));
        assert!(trifft(&f, &[], b"Ab~z"), "the whole text is the form");
        assert!(!trifft(&f, &[], b"..aB~Z.."), "the raw form keeps its case");
        assert!(!trifft_formen(&f, b"41627e7a"), "no hex without a hex form");
        assert!(trifft_formen(&f, b"%41b~z"));
        assert!(!trifft_formen(&f, b"Ab~"));
    }
}

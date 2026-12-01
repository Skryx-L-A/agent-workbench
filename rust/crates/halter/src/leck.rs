//! The leak lock (section 8): before a byte goes out, the holder looks for every secret it holds, in each form a
//! target may give it back in: the bytes themselves, Base64 and Base64url (with or without padding, at each of the three
//! offsets in the text), hex with two digits per byte in any case, and percent encoding of each (upper or lower case
//! hex, also mixed with plain bytes). In a stream it keeps
//! the last [`Sperre::rueckhalt`] bytes back until the next part covers them; at the end of the stream the kept bytes go
//! out, because they cannot hold a whole form of a secret.

use crate::geheim::Geheim;
// The forms and their search live in `formate::leckformen`, the one place for the holder and the model path.
pub use formate::leckformen::{enthaelt, formen, prozent_dekodiert};
use formate::leckformen::{hexform, trifft as trifft_alle};

/// `true` if any of `werte` stands in `daten`, in any form of [`formen`] or as hex in any case, also percent encoded.
#[must_use]
pub fn trifft(werte: &[Geheim], daten: &[u8]) -> bool {
    werte
        .iter()
        .any(|w| trifft_alle(&formen(w.bytes()), &[hexform(w.bytes())], daten))
}

/// A secret was found in the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Treffer;

/// The lock over one stream of bytes, for the secrets it was made for.
pub struct Sperre<'a> {
    _werte: &'a [Geheim],
    formen: Vec<Vec<u8>>,
    hexformen: Vec<Vec<u8>>,
    rueckhalt: usize,
    puffer: Vec<u8>,
    gesehen: u64,
    frei: u64,
}

impl<'a> Sperre<'a> {
    /// A lock for the secrets `werte`.
    #[must_use]
    pub fn neu(werte: &'a [Geheim]) -> Self {
        let formen: Vec<Vec<u8>> = werte.iter().flat_map(|w| formen(w.bytes())).collect();
        let hexformen: Vec<Vec<u8>> = werte.iter().map(|w| hexform(w.bytes())).collect();
        let laengste = formen
            .iter()
            .chain(&hexformen)
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        Sperre {
            _werte: werte,
            formen,
            hexformen,
            // a form with each byte percent encoded takes three bytes per byte
            rueckhalt: (3 * laengste).saturating_sub(1),
            puffer: Vec::new(),
            gesehen: 0,
            frei: 0,
        }
    }

    /// How many bytes the lock keeps back: three times the longest form minus one.
    #[must_use]
    pub fn rueckhalt(&self) -> usize {
        self.rueckhalt
    }

    /// Takes the next bytes and returns the bytes that may go out now.
    ///
    /// # Errors
    /// [`Treffer`] if the kept bytes and `daten` together hold a secret; nothing more may go out then.
    pub fn schieben(&mut self, daten: &[u8]) -> Result<Vec<u8>, Treffer> {
        self.puffer.extend_from_slice(daten);
        self.gesehen += daten.len() as u64;
        if trifft_alle(&self.formen, &self.hexformen, &self.puffer) {
            self.puffer.clear();
            return Err(Treffer);
        }
        let raus = self.puffer.len().saturating_sub(self.rueckhalt);
        let frei: Vec<u8> = self.puffer.drain(..raus).collect();
        self.frei += frei.len() as u64;
        Ok(frei)
    }
    /// The end of the stream: the kept bytes, which were checked already.
    pub fn ende(&mut self) -> Vec<u8> {
        self.frei += self.puffer.len() as u64;
        std::mem::take(&mut self.puffer)
    }

    /// Number of bytes taken so far.
    #[must_use]
    pub fn gesehen(&self) -> u64 {
        self.gesehen
    }

    /// Number of bytes released so far.
    #[must_use]
    pub fn frei(&self) -> u64 {
        self.frei
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(t: &[u8]) -> Geheim {
        Geheim::neu(t.to_vec())
    }

    const WERT: &[u8] = b"hgx1-geheimwert";

    fn b64(bytes: &[u8]) -> String {
        crate::b64::kodieren(bytes)
    }

    fn url(t: &str) -> String {
        t.replace('+', "-").replace('/', "_")
    }

    fn prozent(bytes: &[u8], gross: bool) -> String {
        bytes
            .iter()
            .map(|b| {
                if gross {
                    format!("%{b:02X}")
                } else {
                    format!("%{b:02x}")
                }
            })
            .collect()
    }

    #[test]
    fn treffer_ueber_teilgrenze() {
        let w = [g(WERT)];
        let mut s = Sperre::neu(&w);
        assert_eq!(s.rueckhalt(), 89, "3 x 30 (hex of 15 bytes) - 1");
        let vorne = [b"0123456789".repeat(10), b"vorne hgx1-ge".to_vec()].concat();
        let a = s.schieben(&vorne).expect("no hit yet");
        // 113 bytes in, 89 kept back
        assert_eq!(a, &vorne[..24]);
        assert_eq!(s.schieben(b"heimwert hinten"), Err(Treffer));
    }

    #[test]
    fn base64_mit_und_ohne_auffuellung_in_jedem_versatz() {
        let w = [g(WERT)];
        for vorne in 0..3 {
            for hinten in 0..3 {
                let roh = [vec![b'v'; vorne], WERT.to_vec(), vec![b'h'; hinten]].concat();
                let mit = b64(&roh);
                let ohne = mit.trim_end_matches('=').to_owned();
                for text in [mit.clone(), ohne.clone(), url(&mit), url(&ohne)] {
                    let daten = format!("{{\"t\":\"{text}\"}}");
                    assert!(trifft(&w, daten.as_bytes()), "{vorne} {hinten} {text}");
                }
            }
        }
    }

    #[test]
    fn base64url_mit_eigenen_zeichen() {
        // bytes whose Base64 holds `+` and `/`: the url form differs
        let wert = [0xfb, 0xff, 0xbf, 0xfb, 0xff, 0xbf, 0xfb, 0xff, 0xbf];
        let w = [g(&wert)];
        let text = b64(&wert);
        assert!(text.contains('+') && text.contains('/'));
        assert!(trifft(&w, text.as_bytes()));
        assert!(trifft(&w, url(&text).as_bytes()));
    }

    #[test]
    fn prozentkodierung_gross_klein_und_gemischt() {
        let w = [g(WERT)];
        for gross in [true, false] {
            let t = format!("a={}&b=1", prozent(WERT, gross));
            assert!(trifft(&w, t.as_bytes()), "{t}");
        }
        let gemischt = format!("hgx1%2D{}", prozent(b"geheimwert", false));
        assert!(trifft(&w, gemischt.as_bytes()), "{gemischt}");
        let b64_in_url = format!("q={}", prozent(b64(WERT).as_bytes(), true));
        assert!(trifft(&w, b64_in_url.as_bytes()), "{b64_in_url}");
    }

    #[test]
    fn kodiert_ueber_teilgrenze() {
        let w = [g(WERT)];
        for form in [b64(WERT), url(&b64(WERT)), prozent(WERT, true)] {
            let mut s = Sperre::neu(&w);
            let (a, b) = form.as_bytes().split_at(form.len() / 2);
            let mut aus = s
                .schieben(&[b"x".repeat(100), a.to_vec()].concat())
                .expect("half");
            assert_eq!(s.schieben(b), Err(Treffer), "{form}");
            aus.extend(s.ende());
            assert!(!enthaelt(&aus, a), "the first half stayed back: {form}");
        }
    }

    fn hex_klein(bytes: &[u8]) -> String {
        use std::fmt::Write;
        bytes.iter().fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    }

    #[test]
    fn hex_in_gross_und_klein_wird_gesperrt() {
        let w = [g(WERT)];
        let klein = hex_klein(WERT);
        let gross = klein.to_uppercase();
        for form in [
            klein.clone(),
            gross.clone(),
            format!("{}{}", &klein[..10], &gross[10..]),
        ] {
            let daten = format!("{{\"t\":\"{form}\"}}");
            assert!(trifft(&w, daten.as_bytes()), "{form}");
            let mut s = Sperre::neu(&w);
            let (a, b) = form.as_bytes().split_at(form.len() / 2);
            let mut aus = s
                .schieben(&[b"x".repeat(100), a.to_vec()].concat())
                .expect("half");
            assert_eq!(s.schieben(b), Err(Treffer), "{form}");
            aus.extend(s.ende());
            assert!(!enthaelt(&aus, a), "the first half stayed back: {form}");
        }
        assert!(
            trifft(&w, prozent(gross.as_bytes(), false).as_bytes()),
            "hex, percent encoded"
        );
    }

    #[test]
    fn gegenprobe_hex_ohne_schluessel_geht_durch() {
        let w = [g(WERT)];
        let anderes = hex_klein(b"hgx1-geheimwerT");
        for text in [
            anderes.clone().into_bytes(),
            anderes.to_uppercase().into_bytes(),
            b"deadbeef 0123456789abcdef".to_vec(),
        ] {
            assert!(!trifft(&w, &text), "{}", String::from_utf8_lossy(&text));
            let mut s = Sperre::neu(&w);
            let mut aus = s.schieben(&text).expect("no hit");
            aus.extend(s.ende());
            assert_eq!(aus, text);
        }
    }

    #[test]
    fn gegenprobe_harmloser_text_geht_durch() {
        let w = [g(WERT)];
        let andere = b"hgx1-geheimwerT";
        for text in [
            b"hgx1-geheimwer und mehr Text".to_vec(),
            andere.to_vec(),
            b64(andere).into_bytes(),
            prozent(andere, true).into_bytes(),
            b"%zz%4 aGd4MS1n ordinary text 100% fine".to_vec(),
            b64(b"ein ganz anderer Inhalt").into_bytes(),
        ] {
            assert!(!trifft(&w, &text), "{}", String::from_utf8_lossy(&text));
            let mut s = Sperre::neu(&w);
            let mut aus = s.schieben(&text).expect("no hit");
            aus.extend(s.ende());
            assert_eq!(aus, text);
        }
    }

    #[test]
    fn ende_gibt_alles_frei() {
        let w = [g(b"0123456789abcdef")];
        let mut s = Sperre::neu(&w);
        let mut aus = s.schieben(&[b'x'; 40]).expect("no hit");
        aus.extend(s.ende());
        assert_eq!(aus.len(), 40);
        assert_eq!(s.frei(), 40);
        assert_eq!(s.gesehen(), 40);
    }

    /// The counters add up over several parts: what went out and what was taken.
    #[test]
    fn zaehler_ueber_mehrere_teile() {
        let werte = [g(b"zq")];
        let mut sperre = Sperre::neu(&werte);
        let halt = sperre.rueckhalt();
        assert!(halt < 100, "{halt}");
        let erste = sperre.schieben(&[b'x'; 100]).expect("no hit");
        assert_eq!(erste.len(), 100 - halt);
        assert_eq!(sperre.frei(), 100 - halt as u64);
        let zweite = sperre.schieben(&[b'y'; 50]).expect("no hit");
        assert_eq!(zweite.len(), 50);
        assert_eq!(sperre.frei(), 150 - halt as u64);
        assert_eq!(sperre.gesehen(), 150);
        assert_eq!(sperre.ende().len(), halt);
        assert_eq!(sperre.frei(), 150);
    }

    #[test]
    fn ohne_geheimnis_geht_alles_sofort() {
        let w: [Geheim; 0] = [];
        let mut s = Sperre::neu(&w);
        assert_eq!(s.schieben(b"abc").expect("no hit"), b"abc");
        assert_eq!(s.ende(), Vec::<u8>::new());
    }
}

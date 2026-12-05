//! The leak lock (contract 8, section 7): no form of a key goes to the harness, also not across the border of two parts.
//! The forms are those of the holder's lock (`formate::leckformen`: the bytes, Base64 and Base64url at each offset with
//! and without padding, each also percent encoded) and the hex form in any case. The lock holds back the last
//! (3 × length of the longest form − 1) bytes until the next part or the end comes: a form with each byte percent
//! encoded takes three bytes per byte.

use formate::leckformen;

/// The forms of the keys of one lock and how many bytes it holds back.
pub(crate) struct Formen {
    liste: Vec<Vec<u8>>,
    hex: Vec<Vec<u8>>,
    halten: usize,
}

impl Formen {
    /// The forms of `schluessel`.
    pub(crate) fn neu(schluessel: &[&[u8]]) -> Self {
        let liste: Vec<Vec<u8>> = schluessel
            .iter()
            .flat_map(|s| leckformen::formen(s))
            .collect();
        let hex: Vec<Vec<u8>> = schluessel.iter().map(|s| leckformen::hexform(s)).collect();
        let laengste = liste.iter().chain(&hex).map(Vec::len).max().unwrap_or(0);
        Self {
            liste,
            hex,
            halten: (3 * laengste).saturating_sub(1),
        }
    }

    /// Whether `heu` holds a form of a key.
    pub(crate) fn fund(&self, heu: &[u8]) -> bool {
        leckformen::trifft(&self.liste, &self.hex, heu)
    }

    /// How many bytes a lock holds back.
    pub(crate) fn halten(&self) -> usize {
        self.halten
    }

    /// The same forms with another number of held bytes: the tests of the frame bookkeeping use a small one.
    #[cfg(all(test, any(target_os = "linux", all(windows, target_env = "gnu"))))]
    pub(crate) fn mit_halten(mut self, halten: usize) -> Self {
        self.halten = halten;
        self
    }
}

/// The lock for one answer.
pub(crate) struct Sperre {
    formen: Formen,
    gehalten: Vec<u8>,
}

impl Sperre {
    /// A lock for keys of at least one byte each.
    pub(crate) fn neu(schluessel: &[&[u8]]) -> Self {
        Self {
            formen: Formen::neu(schluessel),
            gehalten: Vec::new(),
        }
    }

    /// Takes the next part. Returns the bytes that may go to the harness now, or `None` if a form of a key is found in
    /// the held bytes together with this part.
    pub(crate) fn teil(&mut self, teil: &[u8]) -> Option<Vec<u8>> {
        let mut puffer = std::mem::take(&mut self.gehalten);
        puffer.extend_from_slice(teil);
        if self.formen.fund(&puffer) {
            return None;
        }
        let frei = puffer.len().saturating_sub(self.formen.halten());
        self.gehalten = puffer.split_off(frei);
        Some(puffer)
    }

    /// The end of the answer: the held bytes may go now (they hold no whole form).
    pub(crate) fn ende(self) -> Vec<u8> {
        self.gehalten
    }
}

#[cfg(test)]
mod tests {
    use super::{Formen, Sperre};
    use crate::b64;

    /// A test key of the form of section 5.2; no real key.
    const KEY: &[u8] = b"mw-probe-schluessel-0042";

    fn prozent(bytes: &[u8], gross: bool) -> Vec<u8> {
        bytes
            .iter()
            .flat_map(|b| {
                if gross {
                    format!("%{b:02X}")
                } else {
                    format!("%{b:02x}")
                }
                .into_bytes()
            })
            .collect()
    }

    fn hex(bytes: &[u8], gross: bool) -> Vec<u8> {
        bytes
            .iter()
            .flat_map(|b| {
                if gross {
                    format!("{b:02X}")
                } else {
                    format!("{b:02x}")
                }
                .into_bytes()
            })
            .collect()
    }

    fn url(t: &str) -> String {
        t.replace('+', "-").replace('/', "_")
    }

    /// The bytes `roh` with `vorne` and `hinten` bytes around them in Base64, with or without padding, in both
    /// alphabets.
    fn base64_formen(vorne: usize, hinten: usize) -> Vec<Vec<u8>> {
        let roh = [vec![b'v'; vorne], KEY.to_vec(), vec![b'h'; hinten]].concat();
        let mit = b64::kodieren(&roh);
        let ohne = mit.trim_end_matches('=').to_owned();
        [mit.clone(), ohne.clone(), url(&mit), url(&ohne)]
            .into_iter()
            .map(String::into_bytes)
            .collect()
    }

    /// Every form the lock must find, with its name: the bytes, Base64 and Base64url at each offset with and without
    /// padding, percent encoded (upper, lower, mixed with plain bytes, also over Base64) and hex (upper, lower, mixed).
    fn alle_formen() -> Vec<(String, Vec<u8>)> {
        let mut f = vec![("roh".to_owned(), KEY.to_vec())];
        for vorne in 0..3 {
            for hinten in 0..3 {
                for (i, form) in base64_formen(vorne, hinten).into_iter().enumerate() {
                    f.push((format!("base64 {vorne} {hinten} {i}"), form));
                }
            }
        }
        f.push(("prozent gross".to_owned(), prozent(KEY, true)));
        f.push(("prozent klein".to_owned(), prozent(KEY, false)));
        f.push((
            "prozent gemischt".to_owned(),
            [
                b"mw".to_vec(),
                prozent(b"-probe-", false),
                b"schluessel-0042".to_vec(),
            ]
            .concat(),
        ));
        f.push((
            "prozent ueber base64".to_owned(),
            prozent(b64::kodieren(KEY).as_bytes(), true),
        ));
        f.push(("hex klein".to_owned(), hex(KEY, false)));
        f.push(("hex gross".to_owned(), hex(KEY, true)));
        let mut gemischt = hex(KEY, false);
        for (i, c) in gemischt.iter_mut().enumerate() {
            if i % 3 == 0 {
                c.make_ascii_uppercase();
            }
        }
        f.push(("hex gemischt".to_owned(), gemischt));
        f.push((
            "hex prozentkodiert".to_owned(),
            prozent(&hex(KEY, false), false),
        ));
        f
    }

    /// The bytes that went out until the lock stopped, and whether it stopped.
    fn durch(teile: &[&[u8]]) -> (Vec<u8>, bool) {
        let mut s = Sperre::neu(&[KEY]);
        let mut aus = Vec::new();
        for t in teile {
            match s.teil(t) {
                Some(frei) => aus.extend(frei),
                None => return (aus, true),
            }
        }
        aus.extend(s.ende());
        (aus, false)
    }

    #[test]
    fn jede_form_wird_gesperrt() {
        for (name, form) in alle_formen() {
            let text = [b"{\"echo\":\"".to_vec(), form, b"\"}".to_vec()].concat();
            assert_eq!(durch(&[&text]), (Vec::new(), true), "{name}");
        }
    }

    #[test]
    fn base64_und_base64url_mit_eigenen_zeichen() {
        // printable bytes whose Base64 holds `+` and `/`: the url form differs in them
        let key: &[u8] = b"~~~???~~~???";
        let text = b64::kodieren(key);
        assert_eq!(text, "fn5+Pz8/fn5+Pz8/");
        for form in [text.clone(), url(&text)] {
            let mut s = Sperre::neu(&[key]);
            assert_eq!(s.teil(form.as_bytes()), None, "{form}");
        }
    }

    #[test]
    fn jede_form_ueber_zwei_teile_wird_gesperrt() {
        let vorne = b"x".repeat(500);
        for (name, form) in alle_formen() {
            for schnitt in [1, form.len() / 2, form.len() - 1] {
                let (a, b) = form.split_at(schnitt);
                let erster = [vorne.clone(), a.to_vec()].concat();
                let (aus, gesperrt) = durch(&[&erster, b]);
                assert!(gesperrt, "{name} {schnitt}");
                assert!(
                    aus.iter().all(|&c| c == b'x'),
                    "only bytes before the form went out: {name} {schnitt}"
                );
            }
        }
    }

    #[test]
    fn aehnliche_bytes_gehen_durch() {
        let andere = b"mw-probe-schluessel-0043";
        let texte = [
            b"mw-probe-schluessel-004 und mehr Text".to_vec(),
            andere.to_vec(),
            b64::kodieren(andere).into_bytes(),
            prozent(andere, true),
            hex(andere, false),
            hex(andere, true),
            hex(&KEY[..KEY.len() - 1], false),
            b"MW-PROBE-SCHLUESSEL-0042".to_vec(),
            b"%zz%4 bXctcHJvYmUt ordinary text 100% fine 6d772d70".to_vec(),
            b64::kodieren(b"ein ganz anderer Inhalt").into_bytes(),
        ];
        for text in texte {
            let (aus, gesperrt) = durch(&[&text]);
            assert!(!gesperrt, "{}", String::from_utf8_lossy(&text));
            assert_eq!(aus, text);
        }
    }

    #[test]
    fn halten_ist_dreimal_die_laengste_form_weniger_eins() {
        // 24 bytes: Base64 32, hex 48
        assert_eq!(Formen::neu(&[KEY]).halten(), 3 * 48 - 1);
        assert_eq!(Formen::neu(&[b"AB", KEY]).halten(), 3 * 48 - 1);
        assert_eq!(Formen::neu(&[KEY, b"AB"]).halten(), 3 * 48 - 1);
        assert_eq!(Formen::neu(&[]).halten(), 0);
    }

    #[test]
    fn die_letzten_bytes_warten_auf_den_naechsten_teil() {
        let mut s = Sperre::neu(&[KEY]);
        let halten = 3 * 48 - 1;
        let lang = b"y".repeat(halten + 5);
        assert_eq!(s.teil(&lang), Some(b"y".repeat(5)));
        assert_eq!(s.teil(b"z"), Some(b"y".to_vec()));
        assert_eq!(s.teil(b""), Some(Vec::new()));
        let ende = s.ende();
        assert_eq!(ende.len(), halten);
        assert!(ende.ends_with(b"yz"));
    }

    #[test]
    fn ohne_schluessel_geht_alles_sofort() {
        let mut s = Sperre::neu(&[]);
        assert_eq!(s.teil(b"abc"), Some(b"abc".to_vec()));
        assert_eq!(s.ende(), Vec::<u8>::new());
    }
}

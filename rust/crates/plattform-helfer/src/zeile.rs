//! Stages 2 to 5 of the helper line, in this order: length, characters, verb, SID.

/// The most bytes of a request, with its LF.
pub const GRENZE: usize = 512;

/// The verb of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `SETZE`: add the SID to the list of loopback exceptions.
    Setze,
    /// `ENTFERNE`: remove the SID from the list.
    Entferne,
}

/// An `AppContainer` SID: `S-1-15-2-` and exactly seven decimal numbers without a leading zero, each at most 4 294 967 295.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sid(String);

impl Sid {
    /// Checks the form (stage 5).
    #[must_use]
    pub fn aus_text(s: &str) -> Option<Self> {
        let teile: Vec<&str> = s.strip_prefix("S-1-15-2-")?.split('-').collect();
        let zahl = |t: &&str| {
            let b = t.as_bytes();
            !b.is_empty()
                && b.iter().all(u8::is_ascii_digit)
                && (b[0] != b'0' || b.len() == 1)
                && t.parse::<u32>().is_ok()
        };
        (teile.len() == 7 && teile.iter().all(zahl)).then(|| Self(s.to_owned()))
    }

    /// The SID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A refusal of the stages 2 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ablehnung {
    /// Stage 2: no LF in the first 512 bytes, and at least 512 bytes read.
    ZuLang,
    /// Stage 3: a byte outside `A` to `Z`, `0` to `9`, `-` and space before the LF, or bytes after the LF.
    AnfrageForm,
    /// Stage 4: the line starts neither with `SETZE ` nor with `ENTFERNE `.
    AnfrageUnbekannt,
    /// Stage 5: the rest is no `AppContainer` SID of the form.
    SidForm,
}

impl Ablehnung {
    /// The stage of the refusal.
    #[must_use]
    pub fn stufe(self) -> u8 {
        match self {
            Ablehnung::ZuLang => 2,
            Ablehnung::AnfrageForm => 3,
            Ablehnung::AnfrageUnbekannt => 4,
            Ablehnung::SidForm => 5,
        }
    }

    /// The answer line with its LF.
    #[must_use]
    pub fn antwort(self) -> &'static [u8] {
        match self {
            Ablehnung::ZuLang => b"ABGELEHNT zu_lang\n",
            Ablehnung::AnfrageForm => b"ABGELEHNT anfrage_form\n",
            Ablehnung::AnfrageUnbekannt => b"ABGELEHNT anfrage_unbekannt\n",
            Ablehnung::SidForm => b"ABGELEHNT sid_form\n",
        }
    }
}

/// What the bytes of a connection give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ergebnis {
    /// No LF in fewer than 512 bytes: no answer yet (after 3 s the helper closes without one).
    KeineAntwort,
    /// A refusal; the list stays as it is.
    Abgelehnt(Ablehnung),
    /// A well-formed request; its answer depends on the state (stages 6 and 7).
    Anfrage(Verb, Sid),
}

/// The bytes allowed before the LF.
fn zeichen(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b' '
}

/// Stages 2 to 5 of the bytes received so far.
#[must_use]
pub fn pruefen(roh: &[u8]) -> Ergebnis {
    let Some(i) = roh.iter().take(GRENZE).position(|b| *b == b'\n') else {
        return if roh.len() >= GRENZE {
            Ergebnis::Abgelehnt(Ablehnung::ZuLang)
        } else {
            Ergebnis::KeineAntwort
        };
    };
    let (zeile, rest) = (&roh[..i], &roh[i + 1..]);
    if !rest.is_empty() || !zeile.iter().copied().all(zeichen) {
        return Ergebnis::Abgelehnt(Ablehnung::AnfrageForm);
    }
    // only ASCII from here on (stage 3)
    let text = String::from_utf8_lossy(zeile);
    let (verb, sid) = if let Some(sid) = text.strip_prefix("SETZE ") {
        (Verb::Setze, sid)
    } else if let Some(sid) = text.strip_prefix("ENTFERNE ") {
        (Verb::Entferne, sid)
    } else {
        return Ergebnis::Abgelehnt(Ablehnung::AnfrageUnbekannt);
    };
    match Sid::aus_text(sid) {
        Some(sid) => Ergebnis::Anfrage(verb, sid),
        None => Ergebnis::Abgelehnt(Ablehnung::SidForm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str =
        "S-1-15-2-1111111111-2222222222-3333333333-1444444444-1555555555-3666666666-2777777777";

    fn mit_lf(text: &str) -> Vec<u8> {
        format!("{text}\n").into_bytes()
    }

    #[test]
    fn setze_und_entferne() {
        let sid = Sid::aus_text(SID).expect("Form");
        assert_eq!(sid.as_str(), SID);
        assert_eq!(
            pruefen(&mit_lf(&format!("SETZE {SID}"))),
            Ergebnis::Anfrage(Verb::Setze, sid.clone())
        );
        assert_eq!(
            pruefen(&mit_lf(&format!("ENTFERNE {SID}"))),
            Ergebnis::Anfrage(Verb::Entferne, sid)
        );
    }

    #[test]
    fn stufe_2_die_laenge() {
        let mut v = vec![b'A'; GRENZE - 1];
        v.push(b'\n');
        // 511 bytes and the LF are 512: the length passes, the verb does not
        assert_eq!(
            pruefen(&v),
            Ergebnis::Abgelehnt(Ablehnung::AnfrageUnbekannt)
        );
        let mut v = vec![b'A'; GRENZE];
        assert_eq!(pruefen(&v), Ergebnis::Abgelehnt(Ablehnung::ZuLang));
        v.push(b'\n');
        assert_eq!(pruefen(&v), Ergebnis::Abgelehnt(Ablehnung::ZuLang));
        assert_eq!(pruefen(&vec![b'A'; GRENZE - 1]), Ergebnis::KeineAntwort);
        assert_eq!(pruefen(b""), Ergebnis::KeineAntwort);
        // a LF after the limit does not count
        let mut v = vec![b'a'; GRENZE];
        v.push(b'\n');
        assert_eq!(pruefen(&v), Ergebnis::Abgelehnt(Ablehnung::ZuLang));
    }

    #[test]
    fn stufe_3_die_zeichen() {
        for z in [
            &b"SETZE s\n"[..],
            b"SETZE S\r\n",
            b"SETZE \0\n",
            b"SETZE _\n",
            b"SETZE \xc3\x84\n",
            b"\t\n",
            b"SETZE S-1\nX",
        ] {
            assert_eq!(
                pruefen(z),
                Ergebnis::Abgelehnt(Ablehnung::AnfrageForm),
                "{z:?}"
            );
        }
        assert_eq!(
            pruefen(b"\n\n"),
            Ergebnis::Abgelehnt(Ablehnung::AnfrageForm)
        );
        // stage 3 comes before the verb and the SID
        assert_eq!(
            pruefen(b"setze S-1\n"),
            Ergebnis::Abgelehnt(Ablehnung::AnfrageForm)
        );
    }

    #[test]
    fn stufe_4_das_verb() {
        for z in [
            "",
            "SETZE",
            "ENTFERNE",
            "SETZ S-1",
            "LOESCHE S-1",
            " SETZE S-1",
            "SETZEN S-1",
            "ENTFERNE-S-1",
        ] {
            assert_eq!(
                pruefen(&mit_lf(z)),
                Ergebnis::Abgelehnt(Ablehnung::AnfrageUnbekannt),
                "{z:?}"
            );
        }
    }

    #[test]
    fn stufe_5_die_sid() {
        for s in [
            "",
            " S-1-15-2-1-2-3-4-5-6-7",
            "S-1-15-2-1-2-3-4-5-6",
            "S-1-15-2-1-2-3-4-5-6-7-8",
            "S-1-15-3-1-2-3-4-5-6-7",
            "S-1-5-18",
            "S-1-15-2-01-2-3-4-5-6-7",
            "S-1-15-2-1-2-3-4-5-6-4294967296",
            "S-1-15-2-1-2-3-4-5-6-99999999999",
            "S-1-15-2-1-2--4-5-6-7",
            "S-1-15-2-1-2-3-4-5-6-7-",
            "S-1-15-2-1-2-3-4-5-6-7 ",
            "S-1-15-2-1 2-3-4-5-6-7-8",
        ] {
            assert_eq!(
                pruefen(&mit_lf(&format!("SETZE {s}"))),
                Ergebnis::Abgelehnt(Ablehnung::SidForm),
                "{s:?}"
            );
        }
        for s in [
            "S-1-15-2-0-0-0-0-0-0-0",
            "S-1-15-2-4294967295-1-2-3-4-5-10",
            SID,
        ] {
            assert!(Sid::aus_text(s).is_some(), "{s}");
        }
        // `parse` alone would take a sign; the SID takes digits only
        for s in [
            "S-1-15-2-1-2-3-4-5-6-1x",
            "S-1-15-2-+1-2-3-4-5-6-7",
            "S-1-15-2-1-2-3-4-5-6-123456789012345678901",
        ] {
            assert!(Sid::aus_text(s).is_none(), "{s}");
        }
    }

    #[test]
    fn die_antworten_und_stufen() {
        assert_eq!(Ablehnung::ZuLang.antwort(), b"ABGELEHNT zu_lang\n");
        assert_eq!(
            Ablehnung::AnfrageForm.antwort(),
            b"ABGELEHNT anfrage_form\n"
        );
        assert_eq!(
            Ablehnung::AnfrageUnbekannt.antwort(),
            b"ABGELEHNT anfrage_unbekannt\n"
        );
        assert_eq!(Ablehnung::SidForm.antwort(), b"ABGELEHNT sid_form\n");
        let stufen: Vec<u8> = [
            Ablehnung::ZuLang,
            Ablehnung::AnfrageForm,
            Ablehnung::AnfrageUnbekannt,
            Ablehnung::SidForm,
        ]
        .iter()
        .map(|a| a.stufe())
        .collect();
        assert_eq!(stufen, [2, 3, 4, 5]);
    }
}

//! The frames on the socket (contract `dienst`, section 5): `[n: u32 big endian][art: u8][payload: n - 1 bytes]`.
//!
//! The crate is the codec only: the length, the largest size, writing a frame and reading frames from bytes. It knows no kind
//! (`art`) and holds no state of the service. The service, the bridge and the runner take the codec from here, so that all of
//! them build the same bytes and judge a head by the same limit.

/// The largest `n` that is read (DI3).
pub const MAX_HINEIN: usize = 1_048_576;

/// A frame as bytes: head of five bytes and the payload.
#[must_use]
pub fn rahmen(art: u8, nutzlast: &[u8]) -> Vec<u8> {
    let n = u32::try_from(nutzlast.len().saturating_add(1)).unwrap_or(u32::MAX);
    let mut aus = Vec::with_capacity(nutzlast.len() + 5);
    aus.extend_from_slice(&n.to_be_bytes());
    aus.push(art);
    aus.extend_from_slice(nutzlast);
    aus
}

/// What can be wrong with the head of a frame (DI3). The text is the code on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KopfFehler {
    /// `n` is 0.
    LaengeUngueltig,
    /// `n` is larger than [`MAX_HINEIN`]; known as soon as the four bytes of the head are there.
    ZuGross,
}

impl KopfFehler {
    /// The code in the frame `Fehler`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::LaengeUngueltig => "laenge_ungueltig",
            Self::ZuGross => "rahmen_zu_gross",
        }
    }
}

/// Takes the next whole frame off the front of `puffer` as (art, payload). `Ok(None)` if it is not complete yet. The head is
/// judged as soon as its four bytes are there: a length above the limit does not wait for the payload (DI3). A frame that is
/// returned always takes bytes off the buffer.
///
/// # Errors
///
/// [`KopfFehler::LaengeUngueltig`] if `n` is 0, [`KopfFehler::ZuGross`] if `n` is above [`MAX_HINEIN`]. The buffer is not
/// changed then.
pub fn naechster(puffer: &mut Vec<u8>) -> Result<Option<(u8, Vec<u8>)>, KopfFehler> {
    naechster_bis(puffer, MAX_HINEIN)
}

/// [`naechster`] with the largest `n` as a parameter. The limit depends on the direction: the service reads at most
/// [`MAX_HINEIN`], the frames out of the service are longer (DI3, "Grenze hinaus"), and a reader of those, such as the runner,
/// passes its own limit.
///
/// # Errors
///
/// [`KopfFehler::LaengeUngueltig`] if `n` is 0, [`KopfFehler::ZuGross`] if `n` is above `hoechstens`. The buffer is not
/// changed then.
pub fn naechster_bis(
    puffer: &mut Vec<u8>,
    hoechstens: usize,
) -> Result<Option<(u8, Vec<u8>)>, KopfFehler> {
    let Some(kopf) = puffer.first_chunk::<4>() else {
        return Ok(None);
    };
    let n = usize::try_from(u32::from_be_bytes(*kopf)).unwrap_or(usize::MAX);
    if n == 0 {
        return Err(KopfFehler::LaengeUngueltig);
    }
    if n > hoechstens {
        return Err(KopfFehler::ZuGross);
    }
    if puffer.len() < 4 + n {
        return Ok(None);
    }
    let art = puffer[4];
    let nutzlast = puffer[5..4 + n].to_vec();
    puffer.drain(..4 + n);
    Ok(Some((art, nutzlast)))
}

/// The input side of one connection: puts the pieces together (a frame in several reads, several frames in one read).
#[derive(Default)]
pub struct Eingang {
    puffer: Vec<u8>,
}

impl Eingang {
    /// Adds bytes that were read.
    pub fn anhaengen(&mut self, bytes: &[u8]) {
        self.puffer.extend_from_slice(bytes);
    }

    /// `true` if bytes of an unfinished frame are held (a connection that ends then is a plain `Trennen`, DI3).
    #[must_use]
    pub fn hat_rest(&self) -> bool {
        !self.puffer.is_empty()
    }

    /// Drops what is held (after an error the connection reads nothing more).
    pub fn leeren(&mut self) {
        self.puffer.clear();
    }

    /// The next whole frame as (art, payload), `None` if it is not complete yet. See [`naechster`].
    ///
    /// # Errors
    ///
    /// The same as [`naechster`].
    pub fn naechster(&mut self) -> Result<Option<(u8, Vec<u8>)>, KopfFehler> {
        naechster(&mut self.puffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rahmen_form() {
        assert_eq!(rahmen(0x06, b"ab"), vec![0, 0, 0, 3, 6, b'a', b'b']);
        assert_eq!(rahmen(0x11, b""), vec![0, 0, 0, 1, 0x11]);
    }

    #[test]
    fn in_stuecken_und_gebuendelt() {
        let mut e = Eingang::default();
        assert_eq!(e.naechster(), Ok(None));
        let a = rahmen(1, b"xyz");
        let b = rahmen(2, b"");
        let alles: Vec<u8> = a.iter().chain(&b).copied().collect();
        // all bytes but the last: the first frame is whole after its last byte, the second is not
        for (i, byte) in alles[..alles.len() - 1].iter().enumerate() {
            e.anhaengen(&[*byte]);
            if i + 1 < a.len() {
                assert_eq!(e.naechster(), Ok(None), "byte {i}");
            }
        }
        assert_eq!(e.naechster(), Ok(Some((1, b"xyz".to_vec()))));
        assert_eq!(e.naechster(), Ok(None));
        assert!(e.hat_rest());
        e.anhaengen(&alles[alles.len() - 1..]);
        assert_eq!(e.naechster(), Ok(Some((2, Vec::new()))));
        assert!(!e.hat_rest());
        e.anhaengen(&alles);
        assert_eq!(e.naechster(), Ok(Some((1, b"xyz".to_vec()))));
        assert_eq!(e.naechster(), Ok(Some((2, Vec::new()))));
    }

    #[test]
    fn kopf_wird_sofort_beurteilt() {
        let mut e = Eingang::default();
        e.anhaengen(&[0, 0, 0]);
        assert_eq!(e.naechster(), Ok(None));
        e.anhaengen(&[0]);
        assert_eq!(e.naechster(), Err(KopfFehler::LaengeUngueltig));
        e.leeren();
        assert!(!e.hat_rest());
        // exactly the limit waits for the payload, one more is an error at once
        let grenze = u32::try_from(MAX_HINEIN).unwrap_or(0);
        e.anhaengen(&grenze.to_be_bytes());
        assert_eq!(e.naechster(), Ok(None));
        e.leeren();
        e.anhaengen(&(grenze + 1).to_be_bytes());
        assert_eq!(e.naechster(), Err(KopfFehler::ZuGross));
        e.leeren();
        e.anhaengen(&u32::MAX.to_be_bytes());
        assert_eq!(e.naechster(), Err(KopfFehler::ZuGross));
    }

    #[test]
    fn grenze_ganz() {
        let mut e = Eingang::default();
        let nutz = vec![b' '; MAX_HINEIN - 1];
        e.anhaengen(&rahmen(1, &nutz));
        let Ok(Some((art, n))) = e.naechster() else {
            panic!("frame at the limit is read");
        };
        assert_eq!((art, n.len()), (1, MAX_HINEIN - 1));
    }

    #[test]
    fn codes() {
        assert_eq!(KopfFehler::LaengeUngueltig.code(), "laenge_ungueltig");
        assert_eq!(KopfFehler::ZuGross.code(), "rahmen_zu_gross");
    }

    #[test]
    fn hoechstgroesse_ist_eine_mebibyte() {
        assert_eq!(MAX_HINEIN, 1024 * 1024);
    }

    /// The bytes of the wire, spelled out by hand (not through `rahmen`): the head is `n` as four bytes big endian, then the
    /// kind, then the payload. The same table stands in the tests of `dienst` and `bruecke`.
    #[test]
    fn bytes_der_leitung() {
        let mittel = vec![b'm'; 300];
        let gross = vec![b'g'; 70_000];
        let faelle: [(u8, &[u8], [u8; 4]); 5] = [
            (1, &b""[..], [0, 0, 0, 1]),
            (6, &b"ab"[..], [0, 0, 0, 3]),
            (0x11, &b""[..], [0, 0, 0, 1]),
            (7, &mittel[..], [0, 0, 1, 45]),
            (8, &gross[..], [0, 1, 0x11, 0x71]),
        ];
        for (art, nutzlast, kopf) in faelle {
            let mut soll = kopf.to_vec();
            soll.push(art);
            soll.extend_from_slice(nutzlast);
            assert_eq!(rahmen(art, nutzlast), soll, "art {art}");
        }
    }

    #[test]
    fn die_grenze_ist_ein_parameter() {
        // exactly the limit waits for the payload, one more is an error at once, 0 stays invalid
        let mut ganz = vec![0, 0, 0, 16];
        assert_eq!(naechster_bis(&mut ganz, 16), Ok(None));
        let mut drueber = vec![0, 0, 0, 17];
        assert_eq!(naechster_bis(&mut drueber, 16), Err(KopfFehler::ZuGross));
        assert_eq!(drueber.len(), 4);
        let mut null = vec![0, 0, 0, 0];
        assert_eq!(
            naechster_bis(&mut null, 16),
            Err(KopfFehler::LaengeUngueltig)
        );
        // above the limit of the service, below a larger one
        let mut gross = u32::try_from(MAX_HINEIN + 1)
            .unwrap_or(0)
            .to_be_bytes()
            .to_vec();
        assert_eq!(naechster(&mut gross), Err(KopfFehler::ZuGross));
        assert_eq!(naechster_bis(&mut gross, 16_777_216), Ok(None));
        // a whole frame under a small limit
        let mut ein = rahmen(3, b"abc");
        assert_eq!(naechster_bis(&mut ein, 4), Ok(Some((3, b"abc".to_vec()))));
        assert_eq!(ein, Vec::<u8>::new());
    }

    #[test]
    fn freie_funktion_nimmt_vom_vorderen_ende() {
        let mut puffer = rahmen(6, b"xy");
        puffer.extend_from_slice(&rahmen(9, b""));
        puffer.extend_from_slice(&[0, 0]);
        assert_eq!(naechster(&mut puffer), Ok(Some((6, b"xy".to_vec()))));
        assert_eq!(naechster(&mut puffer), Ok(Some((9, Vec::new()))));
        // two bytes of a head: not complete, nothing taken
        assert_eq!(naechster(&mut puffer), Ok(None));
        assert_eq!(puffer, vec![0, 0]);
        let mut null = vec![0, 0, 0, 0, 1];
        assert_eq!(naechster(&mut null), Err(KopfFehler::LaengeUngueltig));
        assert_eq!(null.len(), 5);
    }
}

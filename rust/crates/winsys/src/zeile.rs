//! The lines of the control pipe (contract windows-einschluss, section "Steuer-Pipe des Plattformdienstes"), without the system:
//! one request line out, one answer line back, each at most [`ZEILE_MAX`] bytes before its LF.

use crate::Fehler;

/// The most bytes of a line before its LF.
pub const ZEILE_MAX: usize = 4096;

/// The name of the control pipe of the platform service.
pub const STEUER_PIPE: &str = r"\\.\pipe\wb-plattform";

/// The account of the platform service; the owner of every instance of the control pipe.
pub const PLATTFORM_KONTO: &str = r"NT SERVICE\wb-plattform";

/// The request `anfrage` as a line with its LF. The request holds no LF of its own, is not empty and has at most [`ZEILE_MAX`]
/// bytes. Its JSON form is the business of the caller and of the service.
///
/// # Errors
/// [`Fehler::Form`] for an empty request or one with an LF; [`Fehler::ZuLang`] past the limit.
pub(crate) fn anfrage_zeile(anfrage: &[u8]) -> Result<Vec<u8>, Fehler> {
    if anfrage.is_empty() || anfrage.contains(&b'\n') {
        return Err(Fehler::Form);
    }
    if anfrage.len() > ZEILE_MAX {
        return Err(Fehler::ZuLang);
    }
    let mut z = Vec::with_capacity(anfrage.len() + 1);
    z.extend_from_slice(anfrage);
    z.push(b'\n');
    Ok(z)
}

/// Collects the pieces of one answer line.
#[derive(Debug, Default)]
pub(crate) struct Leser {
    puffer: Vec<u8>,
}

impl Leser {
    /// Takes the next piece. `Ok(None)` while the LF is still missing; `Ok(Some(zeile))` with the line without its LF once it came.
    ///
    /// # Errors
    /// [`Fehler::ZuLang`] when the line passes [`ZEILE_MAX`] bytes before its LF, or when bytes follow the LF.
    pub(crate) fn nehmen(&mut self, stueck: &[u8]) -> Result<Option<Vec<u8>>, Fehler> {
        self.puffer.extend_from_slice(stueck);
        match self.puffer.iter().position(|b| *b == b'\n') {
            Some(i) if i > ZEILE_MAX || i + 1 != self.puffer.len() => Err(Fehler::ZuLang),
            Some(i) => {
                self.puffer.truncate(i);
                Ok(Some(std::mem::take(&mut self.puffer)))
            }
            None if self.puffer.len() > ZEILE_MAX => Err(Fehler::ZuLang),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request gets its LF; an empty one, one with an LF and one past the limit are refused.
    #[test]
    fn anfrage_mit_grenze() {
        assert_eq!(anfrage_zeile(b"{}"), Ok(b"{}\n".to_vec()));
        let grenze = vec![b'a'; ZEILE_MAX];
        assert_eq!(anfrage_zeile(&grenze).map(|z| z.len()), Ok(ZEILE_MAX + 1));
        assert_eq!(
            anfrage_zeile(&vec![b'a'; ZEILE_MAX + 1]),
            Err(Fehler::ZuLang)
        );
        assert_eq!(anfrage_zeile(b""), Err(Fehler::Form));
        assert_eq!(anfrage_zeile(b"{}\n"), Err(Fehler::Form));
        assert_eq!(anfrage_zeile(b"{\n}"), Err(Fehler::Form));
    }

    /// One line in pieces; the LF in the last piece; the limit holds for the line itself.
    #[test]
    fn antwort_in_stuecken() {
        let mut l = Leser::default();
        assert_eq!(l.nehmen(b"{\"ok\""), Ok(None));
        assert_eq!(l.nehmen(b":true}"), Ok(None));
        assert_eq!(l.nehmen(b"\n"), Ok(Some(b"{\"ok\":true}".to_vec())));
        let mut l = Leser::default();
        let mut z = vec![b'a'; ZEILE_MAX];
        assert_eq!(l.nehmen(&z), Ok(None));
        assert_eq!(l.nehmen(b"\n"), Ok(Some(z.clone())));
        let mut l = Leser::default();
        z.push(b'a');
        assert_eq!(
            l.nehmen(&z),
            Err(Fehler::ZuLang),
            "past the limit without an LF"
        );
        let mut l = Leser::default();
        z.push(b'\n');
        assert_eq!(
            l.nehmen(&z),
            Err(Fehler::ZuLang),
            "past the limit with the LF in the same piece"
        );
        let mut l = Leser::default();
        assert_eq!(
            l.nehmen(b"{}\n{}"),
            Err(Fehler::ZuLang),
            "bytes after the LF"
        );
        let mut l = Leser::default();
        assert_eq!(l.nehmen(b"{}\n\n"), Err(Fehler::ZuLang));
        let mut l = Leser::default();
        assert_eq!(l.nehmen(b"\n"), Ok(Some(Vec::new())));
    }

    /// The fixed names of the contract.
    #[test]
    fn feste_namen() {
        assert_eq!(STEUER_PIPE, "\\\\.\\pipe\\wb-plattform");
        assert_eq!(PLATTFORM_KONTO, "NT SERVICE\\wb-plattform");
        assert_eq!(ZEILE_MAX, 4096);
    }
}

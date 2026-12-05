//! Windows: the thin shells of the holder around `peerkanal`, built only under Windows (`cfg(windows)` in `sys/mod.rs`). The
//! Linux gate of mutants never compiles this file; its mutants run on the Windows test machine before every delivery under
//! Windows. No decision stands here: the choice over an answer of the pipe is [`crate::pipe::annahme_auswerten`], the read limit
//! of a stream of the way `Takt` is [`crate::strom::Takt`]; both are tested on every system.

use std::io::{self, Write};
use std::time::Duration;

use crate::antwort;
use crate::code::Code;
use crate::dienst::senden;
use crate::geheim::Geheim;
use crate::pipe::{Angenommen, Annehmer, Gemessen, Wartefehler, annahme_auswerten};
use crate::pruefung::Geprueft;
use crate::strom::{Lesefrist, Takt};

/// The pipe of step 4 as the source of connections of the server: each client the list of `peerkanal` let through is
/// confirmed (the hello goes back) and handed over with its SID; a refused client gives `None` (the library wrote its event to
/// the hook, OPEN in section 9 of the contract: no chain line for it yet). The choice is [`annahme_auswerten`].
pub struct Pipe(pub peerkanal::Server);

impl Annehmer for Pipe {
    type Strom = Takt<peerkanal::Verbindung>;

    fn annehmen(&self) -> Result<Option<Angenommen<Self::Strom>>, Wartefehler> {
        let angenommen = match self.0.annehmen() {
            Err(_) => Err(()),
            Ok(peerkanal::Annahme::Abgewiesen(_)) => Ok(None),
            Ok(peerkanal::Annahme::Vorlaeufig(v)) => {
                let p = v.peer();
                let gemessen = Gemessen {
                    sid: p.sid.clone(),
                    appcontainer_sid: p.appcontainer_sid.clone(),
                    eingeschraenkt: p.eingeschraenkt,
                };
                Ok(Some((gemessen, v)))
            }
        };
        annahme_auswerten(angenommen, |v| v.bestaetigen().ok().map(Takt))
    }
}

impl Lesefrist for peerkanal::Verbindung {
    fn frist_setzen(&mut self, frist: Option<Duration>) -> io::Result<()> {
        self.lesefrist(frist);
        Ok(())
    }
}

/// `modell.suche` under Windows: the holder as `NT SERVICE\wb-halter` reads no file of the person, and the paths of the form
/// are paths of Unix; the answer is `halter.intern` until OPEN 27 is decided.
pub(crate) fn suche_senden<S: Write>(strom: &mut S, g: &Geprueft, _wert: &Geheim) -> bool {
    senden(strom, &antwort::fehler(Some(&g.id), Code::Intern)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, json};

    use crate::form::Op;

    fn geprueft() -> Geprueft {
        Geprueft {
            op: Op::ModellSuche,
            anfrage: Map::new(),
            id: json!("s-1"),
            einloesen: None,
            digest: None,
            konto: None,
        }
    }

    /// A stream that refuses every write.
    struct Kaputt;

    impl Write for Kaputt {
        fn write(&mut self, _daten: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("write refused"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The answer is `halter.intern` with the `id` of the request, and a failed write is `false`.
    #[test]
    fn suche_antwortet_intern_und_meldet_den_schreibfehler() {
        let g = geprueft();
        let wert = Geheim::neu(b"schluessel".to_vec());
        let mut aus = Vec::new();
        assert!(suche_senden(&mut aus, &g, &wert));
        assert_eq!(
            aus,
            antwort::zeile(&antwort::fehler(Some(&g.id), Code::Intern))
        );
        assert!(!suche_senden(&mut Kaputt, &g, &wert));
    }
}

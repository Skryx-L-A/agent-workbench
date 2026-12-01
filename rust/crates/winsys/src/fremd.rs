//! The side of the reader of an entry with one reader, without the system (holder contract, section 2.2a, "Rechte der
//! Modellliste"; OPEN 30): the person opens a file or folder that a service made for it with `eigen_anlegen_mit_leser`, and judges
//! art, owner and list on the open handle before it reads a byte. The module `sys::windows` only opens, reads the attributes and
//! the descriptor at the handle, and hands them here.

use std::io::Read;

use crate::Fehler;
use crate::leser;
use crate::liste::{self, Art, Sicherheit};
use crate::sid::Sid;

/// The judgement of the reader `eigen` over an entry it opened: the art first (no reparse point, a folder or a file on a disk,
/// [`liste::art_pruefen`]), then owner and list ([`leser::urteil`] with `besitzer` as the owner and `eigen` as the reader).
///
/// # Errors
/// [`Fehler::Umgelenkt`] for a reparse point; [`Fehler::Art`]; [`Fehler::Fremd`] for another owner and for `eigen` equal to
/// `besitzer`; [`Fehler::Offen`] for every other breach of the list.
pub(crate) fn pruefen(
    attribute: u32,
    auf_platte: bool,
    s: &Sicherheit,
    besitzer: &Sid,
    eigen: &Sid,
    art: Art,
) -> Result<(), Fehler> {
    liste::art_pruefen(attribute, auf_platte, art)?;
    leser::urteil(s, besitzer, eigen, art)
}

/// Reads `quelle` to its end, at most `hoechstens` bytes: one byte more is asked for, and when it comes the whole read refuses.
/// `fehler` names a fault of reading.
///
/// # Errors
/// [`Fehler::ZuLang`] for more than `hoechstens` bytes; the result of `fehler` for a fault of reading.
pub(crate) fn begrenzt(
    quelle: impl Read,
    hoechstens: u64,
    fehler: impl Fn(&std::io::Error) -> Fehler,
) -> Result<Vec<u8>, Fehler> {
    let mut bytes = Vec::new();
    quelle
        .take(hoechstens.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| fehler(&e))?;
    if u64::try_from(bytes.len()).map_or(true, |n| n > hoechstens) {
        return Err(Fehler::ZuLang);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};
    use crate::liste::{ALLES, ATTR_ORDNER, ATTR_UMLENKUNG, ERLAUBT, GEERBT, SE_DACL_PROTECTED};

    /// `FILE_ATTRIBUTE_ARCHIVE`, an ordinary attribute of a file.
    const ARCHIV: u32 = 0x20;

    fn dienst() -> Sid {
        Sid::aus_text("S-1-5-80-1-2-3-4-5").expect("form")
    }

    fn gebaut(besitzer: &Sid, leser: &Sid, art: Art) -> Sicherheit {
        liste::beschreibung_lesen(&leser::beschreibung(besitzer, leser, art)).expect("form")
    }

    fn mit(besitzer: Option<&Sid>, e: &[Vec<u8>]) -> Sicherheit {
        liste::beschreibung_lesen(&sd(besitzer, SE_DACL_PROTECTED, Some(&acl(e)))).expect("form")
    }

    /// The list a service builds for the reader passes for a file and a folder, with the attributes of each.
    #[test]
    fn gebaute_liste_besteht() {
        let (d, l) = (dienst(), nutzer());
        assert_eq!(
            pruefen(
                ARCHIV,
                true,
                &gebaut(&d, &l, Art::Datei),
                &d,
                &l,
                Art::Datei
            ),
            Ok(())
        );
        assert_eq!(
            pruefen(
                ATTR_ORDNER,
                true,
                &gebaut(&d, &l, Art::Ordner),
                &d,
                &l,
                Art::Ordner
            ),
            Ok(())
        );
    }

    /// Counter probes of the reader over art and owner: a junction or link (reparse point), a folder where a file is wanted and the
    /// other way round, an entry not on a disk, another owner, and the reader as owner.
    #[test]
    fn gegenproben() {
        let (d, l) = (dienst(), nutzer());
        let datei = gebaut(&d, &l, Art::Datei);
        let ordner = gebaut(&d, &l, Art::Ordner);
        // junction: a folder with a reparse point; a link to a file likewise
        assert_eq!(
            pruefen(
                ATTR_ORDNER | ATTR_UMLENKUNG,
                true,
                &ordner,
                &d,
                &l,
                Art::Ordner
            ),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            pruefen(ARCHIV | ATTR_UMLENKUNG, true, &datei, &d, &l, Art::Datei),
            Err(Fehler::Umgelenkt)
        );
        // a folder in place of the file, a file in place of the folder, and no entry on a disk
        assert_eq!(
            pruefen(ATTR_ORDNER, true, &ordner, &d, &l, Art::Datei),
            Err(Fehler::Art)
        );
        assert_eq!(
            pruefen(ARCHIV, true, &datei, &d, &l, Art::Ordner),
            Err(Fehler::Art)
        );
        assert_eq!(
            pruefen(ARCHIV, false, &datei, &d, &l, Art::Datei),
            Err(Fehler::Art)
        );
        // another owner: the reader itself (a file it made) and another account
        assert_eq!(
            pruefen(
                ARCHIV,
                true,
                &gebaut(&l, &fremd(), Art::Datei),
                &d,
                &l,
                Art::Datei
            ),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            pruefen(
                ARCHIV,
                true,
                &gebaut(&fremd(), &l, Art::Datei),
                &d,
                &l,
                Art::Datei
            ),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            pruefen(ARCHIV, true, &datei, &l, &l, Art::Datei),
            Err(Fehler::Fremd)
        );
    }

    /// Counter probes of the list for the reader: the reader with a right to write, an inherited entry, a list without the reader, a
    /// second reader, and the list of another reader.
    #[test]
    fn gegenproben_der_liste() {
        let (d, l) = (dienst(), nutzer());
        // the reader with a right to write
        let schreibt = mit(
            Some(&d),
            &[
                eintrag(ERLAUBT, 0, ALLES, &d),
                eintrag(ERLAUBT, 0, leser::LESEN | 0x0000_0002, &l),
            ],
        );
        assert_eq!(
            pruefen(ARCHIV, true, &schreibt, &d, &l, Art::Datei),
            Err(Fehler::Offen)
        );
        // an inherited entry of the reader
        let geerbt = mit(
            Some(&d),
            &[
                eintrag(ERLAUBT, 0, ALLES, &d),
                eintrag(ERLAUBT, GEERBT, leser::LESEN, &l),
            ],
        );
        assert_eq!(
            pruefen(ARCHIV, true, &geerbt, &d, &l, Art::Datei),
            Err(Fehler::Offen)
        );
        // no reader at all
        let ohne = mit(Some(&d), &[eintrag(ERLAUBT, 0, ALLES, &d)]);
        assert_eq!(
            pruefen(ARCHIV, true, &ohne, &d, &l, Art::Datei),
            Err(Fehler::Offen)
        );
        // a second reader beside the own one
        let zwei = mit(
            Some(&d),
            &[
                eintrag(ERLAUBT, 0, ALLES, &d),
                eintrag(ERLAUBT, 0, leser::LESEN, &l),
                eintrag(ERLAUBT, 0, leser::LESEN, &fremd()),
            ],
        );
        assert_eq!(
            pruefen(ARCHIV, true, &zwei, &d, &l, Art::Datei),
            Err(Fehler::Offen)
        );
        // the list of another reader: the own account does not read it
        assert_eq!(
            pruefen(
                ARCHIV,
                true,
                &gebaut(&d, &fremd(), Art::Datei),
                &d,
                &l,
                Art::Datei
            ),
            Err(Fehler::Offen)
        );
    }

    /// The limit of reading: exactly the limit passes, one byte more refuses, nothing is an empty read, and a fault of reading
    /// gives the error of the caller.
    #[test]
    fn grenze_des_lesens() {
        struct Kaputt;
        impl Read for Kaputt {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::from_raw_os_error(5))
            }
        }
        let roh = |e: &std::io::Error| Fehler::Os(e.raw_os_error().unwrap_or(-1));
        assert_eq!(begrenzt(&b"abcd"[..], 4, roh), Ok(b"abcd".to_vec()));
        assert_eq!(begrenzt(&b"abcde"[..], 4, roh), Err(Fehler::ZuLang));
        assert_eq!(begrenzt(&b""[..], 4, roh), Ok(Vec::new()));
        assert_eq!(begrenzt(&b"a"[..], 0, roh), Err(Fehler::ZuLang));
        let gross = vec![7_u8; 262_145];
        assert_eq!(begrenzt(&gross[..], 262_144, roh), Err(Fehler::ZuLang));
        assert_eq!(
            begrenzt(&gross[..262_144], 262_144, roh).map(|b| b.len()),
            Ok(262_144)
        );
        assert_eq!(begrenzt(Kaputt, 4, roh), Err(Fehler::Os(5)));
    }
}

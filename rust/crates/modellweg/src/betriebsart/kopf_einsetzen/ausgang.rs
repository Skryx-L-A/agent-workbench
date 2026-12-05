//! The parts of the exit under Windows that are pure (contract 8, sections 17a.3 and 17a.10): the certificate of the run at
//! `CONNECT` and the order of reading a session file with its two checks of `winsys`. Both are built and tested on every system;
//! the start under Windows hands in the real calls of `winsys`.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use std::sync::Arc;

#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use crate::anlauf::Startfehler;
use crate::b64;
use crate::betriebsart::zielliste::Zielliste;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use crate::betriebsart::zielliste::Zulassung;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use crate::ca::Ca;
use crate::schein::Schein;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use crate::tls::Tls;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use crate::ziel::{Aufloeser, Fristen, SpaeterVerbinder, Verbinder};

/// The user name in `HTTPS_PROXY=http://wb:<Schein>@127.0.0.1:<port>` (17a.10, point 2).
const NUTZER: &[u8] = b"wb:";
/// The scheme of the head, exactly this spelling and one space.
const BASIC: &str = "Basic ";
/// Largest session file in bytes, as under Linux (`ca::lies_datei`).
pub const DATEI_MAX: u64 = 65_536;

/// Whether the head of a `CONNECT` (the bytes up to the empty line, the lines apart by CR LF) carries the certificate of the run
/// (17a.10, point 2, "Der Schein am Ausgang"): exactly one head `Proxy-Authorization` (the name without case), its value
/// `Basic ` and the Base64 of `wb:<Schein>`, the certificate compared in constant time over its whole length. Any other form,
/// a second such head or none is a refusal (`mw.schein_falsch`). The decoded value is overwritten before it is freed.
#[must_use]
pub fn connect_schein_ok(kopf: &[u8], schein: &Schein) -> bool {
    let Ok(text) = std::str::from_utf8(kopf) else {
        return false;
    };
    let mut werte = text.split("\r\n").skip(1).filter_map(|z| {
        let (name, wert) = z.split_once(':')?;
        name.eq_ignore_ascii_case("proxy-authorization")
            .then(|| wert.trim_matches([' ', '\t']))
    });
    let (Some(wert), None) = (werte.next(), werte.next()) else {
        return false;
    };
    let Some(mut roh) = wert.strip_prefix(BASIC).and_then(b64::dekodieren) else {
        return false;
    };
    let gut = roh
        .strip_prefix(NUTZER)
        .is_some_and(|rest| schein.ist(rest));
    roh.fill(0);
    gut
}

/// A session file of the exit under Windows (the target list and both files of the CA, 17a.10, point 2): `oeffnen` opens it
/// with the check of owner and list (`winsys::eigen_oeffnen`), `umlenkung` checks the same handle against a link, junction or
/// short name on the way (`winsys::nicht_umgelenkt`), then at most [`DATEI_MAX`] bytes are read. A failure of either check
/// stops before the first byte; any failure is `None` (the caller's code), and no text of `winsys` goes anywhere.
pub fn lies_geprueft<O, U, F>(pfad: &Path, oeffnen: O, umlenkung: U) -> Option<Vec<u8>>
where
    O: FnOnce(&Path) -> Result<File, F>,
    U: FnOnce(&Path, &File) -> Result<(), F>,
{
    let datei = oeffnen(pfad).ok()?;
    umlenkung(pfad, &datei).ok()?;
    let mut inhalt = Vec::new();
    (&datei).take(DATEI_MAX + 1).read_to_end(&mut inhalt).ok()?;
    (u64::try_from(inhalt.len()).ok()? <= DATEI_MAX).then_some(inhalt)
}

/// Step 2 of the exit (17a.10, point 2), the same on every system: the target list from `zielliste` (unreadable or invalid
/// `mw.ziele_ungueltig`, a `halter_ziel` that is not its host `mw.ziel_halter_name`), the approval of the CA
/// (`mw.ca_nicht_zugelassen`), then both files of the CA and its check against the hosts of the list (`mw.ca_ungueltig`).
/// `lesen` reads one session file (under Windows with the two checks of `winsys`); the bytes of the key are overwritten
/// before they are freed.
///
/// # Errors
/// The first failing check as [`Startfehler`].
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
pub fn liste_und_ca(
    lesen: impl Fn(&Path) -> Option<Vec<u8>>,
    zielliste: &Path,
    ca_schluessel: &Path,
    ca_zertifikat: &Path,
) -> Result<(Zielliste, Ca), Startfehler> {
    let text = lesen(zielliste).ok_or(Startfehler::ZieleUngueltig)?;
    let liste = crate::betriebsart::zielliste::lies(&text).map_err(|c| {
        if c == crate::betriebsart::zielliste::HALTER_NAME {
            Startfehler::ZielHalterName
        } else {
            Startfehler::ZieleUngueltig
        }
    })?;
    if liste.zulassung != Zulassung::Zugelassen {
        return Err(Startfehler::CaNichtZugelassen);
    }
    let hosts: Vec<&str> = liste.ziele.iter().map(|z| z.host.as_str()).collect();
    let mut schluessel = lesen(ca_schluessel).ok_or(Startfehler::CaUngueltig)?;
    let ca = lesen(ca_zertifikat).and_then(|z| Ca::aus_inhalt(&schluessel, &z, &hosts));
    schluessel.fill(0);
    let ca = ca.ok_or(Startfehler::CaUngueltig)?;
    Ok((liste, ca))
}

/// Step 6 of the exit (section 13.5), per target of the list in its order: a bound target gets no way of the exit (the service
/// part reaches it, the exit never resolves its host); an unbound one gets a connector that resolves at its first `CONNECT`,
/// with a TLS of its own from `tls`.
///
/// # Errors
/// `mw.intern` if `tls` gives none.
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
pub fn ziel_wege(
    liste: &Zielliste,
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    tls: impl Fn() -> Option<Box<dyn Tls>>,
) -> Result<Vec<Option<Box<dyn Verbinder>>>, Startfehler> {
    liste
        .ziele
        .iter()
        .map(|z| {
            if z.gebunden() {
                return Ok(None);
            }
            let t = tls().ok_or(Startfehler::Intern)?;
            let v: Box<dyn Verbinder> = Box::new(SpaeterVerbinder::neu(
                z.host.clone(),
                z.port,
                Arc::clone(aufloeser),
                Some(t),
                fristen,
            ));
            Ok(Some(v))
        })
        .collect()
}

/// The bound targets of a list for the session line: `halter_ziel` to the name of its target (17a.10, point 5).
#[must_use]
pub fn gebundene_ziele(liste: &Zielliste) -> BTreeMap<String, String> {
    liste
        .ziele
        .iter()
        .filter_map(|z| z.halter_ziel.clone().map(|h| (h, z.name.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::ffi::OsStr;
    use std::io::Write;

    use super::*;

    const S: &str = "wbs_scheinscheinscheinscheinscheinscheinscheins";
    const T: &str = "wbs_scheinscheinscheinscheinscheinscheinscheint";

    fn schein() -> Schein {
        Schein::aus(OsStr::new(S)).expect("form")
    }

    fn b64(t: &str) -> String {
        const Z: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let b = t.as_bytes();
        let mut aus = String::new();
        for g in b.chunks(3) {
            let n = (u32::from(g[0]) << 16)
                | (u32::from(*g.get(1).unwrap_or(&0)) << 8)
                | u32::from(*g.get(2).unwrap_or(&0));
            for i in 0..4 {
                if i <= g.len() {
                    aus.push(char::from(
                        Z[usize::try_from((n >> (18 - 6 * i)) & 63).unwrap_or(0)],
                    ));
                } else {
                    aus.push('=');
                }
            }
        }
        aus
    }

    fn connect(koepfe: &[String]) -> Vec<u8> {
        let mut k = "CONNECT api.github.com:443 HTTP/1.1\r\nHost: api.github.com:443".to_owned();
        for z in koepfe {
            k.push_str("\r\n");
            k.push_str(z);
        }
        k.into_bytes()
    }

    #[test]
    fn the_certificate_in_proxy_authorization() {
        let s = schein();
        let gut = format!("Proxy-Authorization: Basic {}", b64(&format!("wb:{S}")));
        assert!(connect_schein_ok(&connect(std::slice::from_ref(&gut)), &s));
        // the name without case, white space around the value
        let klein = format!("proxy-authorization:   Basic {}\t", b64(&format!("wb:{S}")));
        assert!(connect_schein_ok(&connect(&[klein]), &s));
        // other heads do not count
        assert!(connect_schein_ok(
            &connect(&["Authorization: Bearer x".to_owned(), gut.clone()]),
            &s
        ));
    }

    #[test]
    fn every_other_form_is_refused() {
        let s = schein();
        let mit = |wert: String| connect(&[format!("Proxy-Authorization: {wert}")]);
        for (name, kopf) in [
            ("kein Kopf", connect(&[])),
            (
                "falscher Schein",
                mit(format!("Basic {}", b64(&format!("wb:{T}")))),
            ),
            (
                "anderer Nutzer",
                mit(format!("Basic {}", b64(&format!("wc:{S}")))),
            ),
            ("ohne Nutzer", mit(format!("Basic {}", b64(S)))),
            ("leeres Passwort", mit(format!("Basic {}", b64("wb:")))),
            (
                "Schein zu lang",
                mit(format!("Basic {}", b64(&format!("wb:{S}x")))),
            ),
            (
                "Schein zu kurz",
                mit(format!("Basic {}", b64(&format!("wb:{}", &S[..46])))),
            ),
            ("Bearer", mit(format!("Bearer {S}"))),
            (
                "basic klein",
                mit(format!("basic {}", b64(&format!("wb:{S}")))),
            ),
            ("kein Base64", mit(format!("Basic wb:{S}"))),
            ("Schein im Klartext", mit(S.to_owned())),
            (
                "zwei Koepfe",
                connect(&[
                    format!("Proxy-Authorization: Basic {}", b64(&format!("wb:{S}"))),
                    format!("Proxy-Authorization: Basic {}", b64(&format!("wb:{S}"))),
                ]),
            ),
        ] {
            assert!(!connect_schein_ok(&kopf, &s), "{name}");
        }
        assert!(!connect_schein_ok(&[0xff, 0xfe], &s));
        // the request line itself is no head
        let zeile = format!(
            "Proxy-Authorization: Basic {}\r\nHost: x",
            b64(&format!("wb:{S}"))
        );
        assert!(!connect_schein_ok(zeile.as_bytes(), &s));
    }

    fn datei(inhalt: &[u8]) -> (std::path::PathBuf, File) {
        let ordner = std::env::temp_dir().join(format!(
            "mw-ausgang-{}-{}",
            std::process::id(),
            inhalt.len()
        ));
        let _ = std::fs::create_dir(&ordner);
        let pfad = ordner.join("d");
        let mut f = File::create(&pfad).expect("create");
        f.write_all(inhalt).expect("write");
        (pfad.clone(), File::open(&pfad).expect("open"))
    }

    #[test]
    fn a_session_file_with_both_checks() {
        let (pfad, _) = datei(b"inhalt");
        let geprueft = Cell::new(false);
        let gut = lies_geprueft(
            &pfad,
            |p| File::open(p).map_err(|_| ()),
            |_, _| {
                geprueft.set(true);
                Ok(())
            },
        );
        assert_eq!(gut.as_deref(), Some(&b"inhalt"[..]));
        assert!(geprueft.get());
        // the first check fails: the second never runs
        geprueft.set(false);
        let nein = lies_geprueft(
            &pfad,
            |_| Err(()),
            |_, _| {
                geprueft.set(true);
                Ok(())
            },
        );
        assert!(nein.is_none());
        assert!(!geprueft.get());
        // the second check fails: no byte
        assert!(lies_geprueft(&pfad, |p| File::open(p).map_err(|_| ()), |_, _| Err(())).is_none());
        let _ = std::fs::remove_file(&pfad);
    }

    #[test]
    fn the_limit_of_a_session_file() {
        let n = usize::try_from(DATEI_MAX).expect("size");
        let (pfad, _) = datei(&vec![b'a'; n]);
        let offen = |p: &Path| File::open(p).map_err(|_| ());
        assert_eq!(
            lies_geprueft(&pfad, offen, |_, _| Ok(())).map(|v| v.len()),
            Some(n)
        );
        let (zu_gross, _) = datei(&vec![b'a'; n + 1]);
        assert!(lies_geprueft(&zu_gross, offen, |_, _| Ok(())).is_none());
        let _ = std::fs::remove_file(&pfad);
        let _ = std::fs::remove_file(&zu_gross);
    }
}

//! The account of the token of this process for the trusted programs of the export gate (contract export-tor, 13.3 „Welches
//! git der Hook ruft“): the person (`TokenUser`) and, in an app container, its SID (`TokenAppContainerSid`). Pure rules, built
//! and tested on every system; `sys::windows::token` reads the token and asks the system.

use crate::{Fehler, Sid};

/// The app container of the token: `None` outside an app container (`TokenIsAppContainer` is 0), else the SID that `lesen`
/// reads from the token, which must have the form of an app container SID ([`Sid::ist_appcontainer`]). `lesen` is called
/// only in an app container. An error of `lesen` or another form is an error (fail closed: a token in an app container that
/// names none is never judged as a token outside one).
pub(crate) fn container_waehlen(
    im_container: bool,
    lesen: impl FnOnce() -> Result<Sid, Fehler>,
) -> Result<Option<Sid>, Fehler> {
    if !im_container {
        return Ok(None);
    }
    let sid = lesen()?;
    if sid.ist_appcontainer() {
        Ok(Some(sid))
    } else {
        Err(Fehler::Form)
    }
}

/// Whether the owner `besitzer` of an entry is the person or its app container: then the entry counts as writable, as an entry
/// of the own uid under POSIX (contract export-tor, 13.3). A descriptor that names no owner counts the same (fail closed).
pub(crate) fn eigener_besitz(
    besitzer: Option<&Sid>,
    person: &Sid,
    container: Option<&Sid>,
) -> bool {
    besitzer.is_none_or(|b| b == person || container == Some(b))
}

/// The SID a token information names by a pointer at its start (`TOKEN_USER`, `TOKEN_APPCONTAINER_INFORMATION`): `bytes` are
/// the bytes the system wrote, copied, and `anfang` is the address of the buffer they were written to. The pointer must point
/// inside the bytes; a null pointer, a pointer outside them or bytes without a whole SID give `None`. Only bytes of the copy
/// are read.
pub(crate) fn sid_hinter_zeiger(bytes: &[u8], anfang: usize) -> Option<Sid> {
    let zeiger = bytes
        .get(..size_of::<usize>())
        .and_then(|b| b.try_into().ok())
        .map(usize::from_ne_bytes)?;
    let versatz = zeiger.checked_sub(anfang)?;
    bytes.get(versatz..).and_then(Sid::am_anfang)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: &str = "S-1-5-21-1-2-3-1001";
    const CONTAINER: &str = "S-1-15-2-11-12-13-14-15-16-17";

    fn sid(text: &str) -> Sid {
        Sid::aus_text(text).expect("test SID")
    }

    /// Outside an app container the token is not asked and there is no container; inside one only an app container SID counts,
    /// and an error of the reading stays an error (the token cannot be read: fail closed).
    #[test]
    fn container_aus_dem_token() {
        assert_eq!(
            container_waehlen(false, || unreachable!("not asked")),
            Ok(None)
        );
        assert_eq!(
            container_waehlen(true, || Ok(sid(CONTAINER))),
            Ok(Some(sid(CONTAINER)))
        );
        for falsch in [PERSON, "S-1-15-2-1", "S-1-15-3-1024-1-2-3-4-5-6-7-8"] {
            assert_eq!(
                container_waehlen(true, || Ok(sid(falsch))),
                Err(Fehler::Form),
                "{falsch}"
            );
        }
        assert_eq!(
            container_waehlen(true, || Err(Fehler::Os(5))),
            Err(Fehler::Os(5))
        );
    }

    /// The owner counts for the person and for its app container; another owner, such as the administrators, does not; no
    /// owner counts (fail closed).
    #[test]
    fn besitz() {
        let p = sid(PERSON);
        let c = sid(CONTAINER);
        assert!(eigener_besitz(Some(&p), &p, None));
        assert!(eigener_besitz(Some(&p), &p, Some(&c)));
        assert!(eigener_besitz(Some(&c), &p, Some(&c)));
        assert!(!eigener_besitz(Some(&c), &p, None));
        assert!(!eigener_besitz(Some(&sid("S-1-5-32-544")), &p, Some(&c)));
        assert!(!eigener_besitz(
            Some(&sid("S-1-5-21-1-2-3-1002")),
            &p,
            Some(&c)
        ));
        assert!(eigener_besitz(None, &p, None));
        assert!(eigener_besitz(None, &p, Some(&c)));
    }

    /// The pointer at the start of a token information: inside the bytes the SID behind it; null, before the buffer, past the
    /// bytes or onto bytes without a whole SID gives none.
    #[test]
    fn zeiger_auf_die_sid() {
        let p = sid(PERSON);
        let anfang = 0x1000_usize;
        let versatz = 2 * size_of::<usize>();
        let mut bytes = (anfang + versatz).to_ne_bytes().to_vec();
        bytes.resize(versatz, 0);
        bytes.extend_from_slice(p.bytes());
        assert_eq!(sid_hinter_zeiger(&bytes, anfang), Some(p.clone()));
        let mut null = bytes.clone();
        null[..size_of::<usize>()].copy_from_slice(&0_usize.to_ne_bytes());
        assert_eq!(sid_hinter_zeiger(&null, anfang), None);
        let mut davor = bytes.clone();
        davor[..size_of::<usize>()].copy_from_slice(&(anfang - 1).to_ne_bytes());
        assert_eq!(sid_hinter_zeiger(&davor, anfang), None);
        let mut dahinter = bytes.clone();
        dahinter[..size_of::<usize>()].copy_from_slice(&(anfang + bytes.len()).to_ne_bytes());
        assert_eq!(sid_hinter_zeiger(&dahinter, anfang), None);
        let kurz = &bytes[..bytes.len() - 1];
        assert_eq!(sid_hinter_zeiger(kurz, anfang), None);
        assert_eq!(sid_hinter_zeiger(&bytes[..3], anfang), None);
    }

    /// [`crate::schreibbar_fuer_prozess`]: a path without the form of a Windows path is refused on every system before the
    /// token is read; outside Windows every call is [`Fehler::System`].
    #[test]
    fn form_und_ausserhalb() {
        use std::path::Path;
        for p in [r"\\?\C:\x", r"relativ\x", r"\\server\teil\x", r"C:\x:strom"] {
            assert_eq!(
                crate::schreibbar_fuer_prozess(Path::new(p), false),
                Err(Fehler::Form),
                "{p}"
            );
        }
        #[cfg(not(windows))]
        {
            assert_eq!(crate::prozess_konto(), Err(Fehler::System));
            for oben in [false, true] {
                assert_eq!(
                    crate::schreibbar_fuer_prozess(
                        Path::new(r"C:\Program Files\Git\cmd\git.exe"),
                        oben
                    ),
                    Err(Fehler::System)
                );
            }
        }
    }
}

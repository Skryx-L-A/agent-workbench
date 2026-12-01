//! The lock of the window grant per session (contract windows-einschluss, addendum "Sperre der Fensterfreigabe"), without the
//! system: the name of the named mutex, its descriptor, the check of the object found under that name, and the bounded retry of
//! a read whose buffer turned out too small. The module `sys::windows` makes, checks, waits for and releases the mutex.

use std::time::Duration;

use crate::fehler::win32;
use crate::liste::{self, ERLAUBT, GEERBT, Sicherheit};
use crate::{Fehler, Sid};

/// How long a run waits for the lock; past it the result is [`Fehler::Frist`] and no list is read or written.
pub(crate) const FRIST: Duration = Duration::from_secs(5);

/// `MUTEX_ALL_ACCESS` (`0x001F0001`): the standard rights, `SYNCHRONIZE` and `MUTEX_MODIFY_STATE`.
pub(crate) const MUTEX_ALLES: u32 = 0x001F_0001;

/// How often a read of a descriptor runs in all while it ends with `ERROR_INSUFFICIENT_BUFFER`.
pub(crate) const PUFFER_VERSUCHE: usize = 3;

/// The name of the mutex of the session `sitzung`, in the namespace of the session (`Local\`).
pub(crate) fn name(sitzung: u32) -> String {
    format!("Local\\winsys-fensterfreigabe-{sitzung}")
}

/// The descriptor of a new mutex: owner `eigen`, a protected list that allows `MUTEX_ALL_ACCESS` to `eigen` and to `SYSTEM`,
/// nothing else.
pub(crate) fn beschreibung(eigen: &Sid) -> Vec<u8> {
    let eintraege = [
        liste::eintrag_bauen(eigen, MUTEX_ALLES, 0),
        liste::eintrag_bauen(&Sid::system(), MUTEX_ALLES, 0),
    ];
    liste::geschuetzte_beschreibung(eigen, &eintraege)
}

/// The check of the mutex found under the name, made by this run or by another one: the owner is `eigen`, else
/// [`Fehler::Fremd`] (a squatter); the list exists, is protected, and every entry is an allowing one, not inherited, of `eigen`
/// or `SYSTEM`, else [`Fehler::Offen`].
pub(crate) fn pruefen(s: &Sicherheit, eigen: &Sid) -> Result<(), Fehler> {
    if s.besitzer.as_ref() != Some(eigen) {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    let system = Sid::system();
    let gut = s.geschuetzt()
        && liste.eintraege.iter().all(|e| {
            e.typ == ERLAUBT
                && e.flags & GEERBT == 0
                && e.sid
                    .as_ref()
                    .is_some_and(|sid| sid == eigen || *sid == system)
        });
    if gut { Ok(()) } else { Err(Fehler::Offen) }
}

/// The error of a failed `CreateMutexW`: access denied (the object of another, with a narrow list) and a name that belongs to an
/// object of another type are [`Fehler::Fremd`]; every other code goes through [`Fehler::aus_win32`].
pub(crate) fn anlegen_fehler(code: u32) -> Fehler {
    match code {
        win32::ERROR_ACCESS_DENIED | win32::ERROR_INVALID_HANDLE => Fehler::Fremd,
        c => Fehler::aus_win32(c),
    }
}

/// Runs `lesen` again while it ends with `ERROR_INSUFFICIENT_BUFFER` (another writer made the descriptor larger between the
/// size and the copy), at most `versuche` times in all. Every other result ends at once; after the last try the error stays.
/// With 0 tries `lesen` never runs and the result is that error (fail closed).
pub(crate) fn knapp_wiederholt<T>(
    versuche: usize,
    mut lesen: impl FnMut() -> Result<T, Fehler>,
) -> Result<T, Fehler> {
    let knapp = Fehler::aus_win32(win32::ERROR_INSUFFICIENT_BUFFER);
    for _ in 0..versuche {
        match lesen() {
            Err(e) if e == knapp => {}
            r => return r,
        }
    }
    Err(knapp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};
    use crate::liste::{SE_DACL_PROTECTED, VERBOTEN, beschreibung_lesen};

    #[test]
    fn name_je_sitzung() {
        assert_eq!(name(0), "Local\\winsys-fensterfreigabe-0");
        assert_eq!(name(7), "Local\\winsys-fensterfreigabe-7");
        assert_eq!(name(u32::MAX), "Local\\winsys-fensterfreigabe-4294967295");
        // one backslash, the one of the prefix: "The remainder of the name can contain any character except the backslash
        // character" (CreateMutexW, learn.microsoft.com)
        assert_eq!(name(1).matches('\\').count(), 1);
        assert_ne!(name(1), name(2));
    }

    /// The descriptor of a new mutex reads back as owner, protection and exactly two entries, and passes its own check.
    #[test]
    fn beschreibung_besteht_die_eigene_pruefung() {
        let n = nutzer();
        let s = beschreibung_lesen(&beschreibung(&n)).expect("form");
        assert_eq!(s.besitzer.as_ref(), Some(&n));
        assert!(s.geschuetzt());
        let l = s.liste.as_ref().expect("list");
        assert_eq!(l.eintraege.len(), 2);
        assert_eq!(l.eintraege[0].roh, liste::eintrag_bauen(&n, MUTEX_ALLES, 0));
        assert_eq!(
            l.eintraege[1].roh,
            liste::eintrag_bauen(&Sid::system(), MUTEX_ALLES, 0)
        );
        assert_eq!(pruefen(&s, &n), Ok(()));
        assert_eq!(MUTEX_ALLES, 0x001F_0001);
    }

    /// Counter probes: another owner or none is `Fremd`; no list, an unprotected list, an entry of another, a denying entry or
    /// an inherited entry is `Offen`.
    #[test]
    fn pruefen_mit_gegenproben() {
        let n = nutzer();
        let f = fremd();
        let gut = acl(&[eintrag(ERLAUBT, 0, MUTEX_ALLES, &n)]);
        let lesen = |b: Vec<u8>| beschreibung_lesen(&b).expect("form");
        assert_eq!(
            pruefen(&lesen(sd(Some(&n), SE_DACL_PROTECTED, Some(&gut))), &n),
            Ok(())
        );
        assert_eq!(
            pruefen(&lesen(sd(Some(&f), SE_DACL_PROTECTED, Some(&gut))), &n),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            pruefen(&lesen(sd(None, SE_DACL_PROTECTED, Some(&gut))), &n),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            pruefen(&lesen(sd(Some(&n), SE_DACL_PROTECTED, None)), &n),
            Err(Fehler::Offen)
        );
        assert_eq!(
            pruefen(&lesen(sd(Some(&n), 0, Some(&gut))), &n),
            Err(Fehler::Offen)
        );
        for schlecht in [
            eintrag(ERLAUBT, 0, MUTEX_ALLES, &f),
            eintrag(VERBOTEN, 0, MUTEX_ALLES, &f),
            eintrag(ERLAUBT, GEERBT, MUTEX_ALLES, &n),
            eintrag(ERLAUBT, 0, 1, &Sid::aus_text("S-1-1-0").expect("form")),
        ] {
            let l = acl(&[eintrag(ERLAUBT, 0, MUTEX_ALLES, &n), schlecht]);
            assert_eq!(
                pruefen(&lesen(sd(Some(&n), SE_DACL_PROTECTED, Some(&l))), &n),
                Err(Fehler::Offen)
            );
        }
    }

    #[test]
    fn fehler_beim_anlegen() {
        assert_eq!(anlegen_fehler(5), Fehler::Fremd);
        assert_eq!(anlegen_fehler(6), Fehler::Fremd);
        assert_eq!(anlegen_fehler(2), Fehler::Fehlt);
        for c in [0, 4, 7, 122, 1332] {
            assert_eq!(anlegen_fehler(c), Fehler::Os(c.cast_signed()), "{c}");
        }
    }

    /// The retry of a read whose buffer was too small: at most `versuche` runs, every other result ends at once.
    #[test]
    fn knapper_puffer_wird_begrenzt_wiederholt() {
        assert_eq!(PUFFER_VERSUCHE, 3);
        let lauf = |ergebnisse: &[Result<u8, Fehler>], versuche: usize| {
            let mut n = 0;
            let r = knapp_wiederholt(versuche, || {
                n += 1;
                ergebnisse[n - 1]
            });
            (r, n)
        };
        let k = Err(Fehler::Os(122));
        assert_eq!(lauf(&[Ok(7)], 3), (Ok(7), 1));
        assert_eq!(lauf(&[k, Ok(7)], 3), (Ok(7), 2));
        assert_eq!(lauf(&[k, k, Ok(7)], 3), (Ok(7), 3));
        assert_eq!(lauf(&[k, k, k, Ok(7)], 3), (k, 3), "never a fourth run");
        assert_eq!(lauf(&[Ok(7)], 0), (k, 0), "no try is no success");
        for e in [
            Fehler::Os(5),
            Fehler::Os(234),
            Fehler::Offen,
            Fehler::Zurueckgelesen,
        ] {
            assert_eq!(lauf(&[Err(e), Ok(7)], 3), (Err(e), 1), "{e:?}");
            assert_eq!(lauf(&[k, Err(e), Ok(7)], 3), (Err(e), 2), "{e:?}");
        }
    }
}

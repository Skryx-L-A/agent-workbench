//! The rights that make an entry writable for the agent (contract export-tor, section 13.4, build note for Windows): which bits
//! of the access mask the access check of the person and its app container must not grant. Pure values, built and tested on
//! every system; [`crate::schreibbar`] asks the system.
//!
//! The bits are those of Microsoft "File Security and Access Rights" and "Access Mask". To rename or delete an entry needs
//! `DELETE` on it or `FILE_DELETE_CHILD` on its folder; `WRITE_DAC` and `WRITE_OWNER` give every other right; `FILE_ADD_FILE` in
//! the hook folder would put another hook there. The same bits are what this crate already forbids the reader of a managed entry
//! and every account on its parent (`liste.rs`, `verboten_fuer_leser` and `ELTERN_VERBOTEN`). The generic rights and
//! `MAXIMUM_ALLOWED` are not here: the access check maps them before it answers.

/// `MAXIMUM_ALLOWED`: the access check answers with every right it grants.
pub(crate) const HOECHSTES: u32 = 0x0200_0000;

/// The rights on the hook folder, `pre-push`, `pre-commit`, `hook.json` and the folders they resolve into: `FILE_WRITE_DATA` or
/// `FILE_ADD_FILE` (`0x2`), `FILE_APPEND_DATA` or `FILE_ADD_SUBDIRECTORY` (`0x4`), `FILE_WRITE_EA` (`0x10`), `FILE_DELETE_CHILD`
/// (`0x40`), `FILE_WRITE_ATTRIBUTES` (`0x100`), `DELETE` (`0x10000`), `WRITE_DAC` (`0x40000`), `WRITE_OWNER` (`0x80000`). One
/// number, not an or of the bits: each `|` of disjoint bits would be a mutant `^` that no test can tell apart.
pub const SCHREIBEN_EINTRAG: u32 = 0x000D_0156;

/// The rights on a folder above the hook folder: only those that rename or replace what lies inside it, or change its list or
/// owner: `FILE_DELETE_CHILD`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER` (`0x000D0040`). Who may only add to such a folder replaces
/// nothing that exists; the counterpart of the sticky bit.
pub const SCHREIBEN_OBEN: u32 = 0x000D_0040;

/// The mask for an entry (`oben`: a folder above the hook folder).
pub(crate) fn maske(oben: bool) -> u32 {
    if oben {
        SCHREIBEN_OBEN
    } else {
        SCHREIBEN_EINTRAG
    }
}

/// Whether the rights `gewaehrt` that the access check granted hold one of the mask.
pub(crate) fn schreibt(gewaehrt: u32, oben: bool) -> bool {
    gewaehrt & maske(oben) != 0
}

/// The verdict on one reply of the access check: the granted rights `recht` and the error code `fehler` of the reply. Code 0
/// and `ERROR_ACCESS_DENIED` (with `MAXIMUM_ALLOWED` the code for "nothing granted"): whether `recht` holds a right of the
/// mask. Every other code is `Err` with that code, and the caller counts the entry as writable (fail closed): a code the check
/// did not mean as "nothing granted" must never read as "not writable".
pub(crate) fn urteil(recht: u32, fehler: u32, oben: bool) -> Result<bool, u32> {
    match fehler {
        0 | crate::fehler::win32::ERROR_ACCESS_DENIED => Ok(schreibt(recht, oben)),
        code => Err(code),
    }
}

/// The single rights of the mask (`oben`: a folder above the hook folder), one bit each, lowest first: what a process in an app
/// container asks the system for, one open at a time, where it may not read the list of a folder ([`urteil_proben`]).
pub(crate) fn einzelrechte(oben: bool) -> Vec<u32> {
    (0..32)
        .map(|i| 1_u32 << i)
        .filter(|b| maske(oben) & b != 0)
        .collect()
}

/// What `CreateFileW` asks for with every open beside the rights of the caller: `SYNCHRONIZE` and `FILE_READ_ATTRIBUTES`
/// (`0x00100080`; derived from the build of `CreateFileW`, not measured). A probe of [`einzelrechte`] asks for one right and
/// this addition; its refusal says something about the right only where an open with the addition alone is granted (contract
/// export-tor, 13.4, "Im Hook").
pub(crate) const ZUSATZ: u32 = 0x0010_0080;

/// The verdict on the probes of [`einzelrechte`]: `grund` is the open with [`ZUSATZ`] alone, each `Ok(())` of `proben` an
/// open with one right and the addition that the system granted, each `Err` the error code of an open it refused. A refused
/// `grund`: writable, because no probe can tell a refused right from the refused addition (fail closed). One granted open:
/// writable. Every open refused with `ERROR_ACCESS_DENIED`: not writable for this token. Any other code is `Err` with that
/// code, and the caller counts the entry as writable (fail closed); no probe at all is writable as well.
pub(crate) fn urteil_proben(
    grund: Result<(), u32>,
    proben: &[Result<(), u32>],
) -> Result<bool, u32> {
    if grund.is_err() || proben.is_empty() || proben.iter().any(Result::is_ok) {
        return Ok(true);
    }
    match proben
        .iter()
        .copied()
        .filter_map(Result::err)
        .find(|c| *c != crate::fehler::win32::ERROR_ACCESS_DENIED)
    {
        Some(code) => Err(code),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The masks are exactly the named bits, and the parent mask lies inside the mask of an entry.
    #[test]
    fn masken() {
        let eintrag: [(&str, u32); 8] = [
            ("FILE_WRITE_DATA", 0x0002),
            ("FILE_APPEND_DATA", 0x0004),
            ("FILE_WRITE_EA", 0x0010),
            ("FILE_DELETE_CHILD", 0x0040),
            ("FILE_WRITE_ATTRIBUTES", 0x0100),
            ("DELETE", 0x0001_0000),
            ("WRITE_DAC", 0x0004_0000),
            ("WRITE_OWNER", 0x0008_0000),
        ];
        assert_eq!(SCHREIBEN_EINTRAG, eintrag.iter().fold(0, |a, (_, b)| a | b));
        let oben = ["FILE_DELETE_CHILD", "DELETE", "WRITE_DAC", "WRITE_OWNER"];
        let summe = eintrag
            .iter()
            .filter(|(n, _)| oben.contains(n))
            .fold(0, |a, (_, b)| a | b);
        assert_eq!(SCHREIBEN_OBEN, summe);
        assert_eq!(SCHREIBEN_EINTRAG & SCHREIBEN_OBEN, SCHREIBEN_OBEN);
        assert_eq!(maske(false), SCHREIBEN_EINTRAG);
        assert_eq!(maske(true), SCHREIBEN_OBEN);
        assert_eq!(HOECHSTES, 0x0200_0000);
    }

    /// Reading and traversing never count; each right of the mask counts alone; adding to a folder above does not count.
    #[test]
    fn welche_rechte_zaehlen() {
        // FILE_GENERIC_READ | FILE_GENERIC_EXECUTE (0x1200a9)
        assert!(!schreibt(0x0012_00a9, false));
        assert!(!schreibt(0x0012_00a9, true));
        assert!(!schreibt(0, false));
        for bit in (0..32)
            .map(|i| 1_u32 << i)
            .filter(|b| SCHREIBEN_EINTRAG & b != 0)
        {
            assert!(schreibt(bit, false), "{bit:#x}");
            assert_eq!(schreibt(bit, true), SCHREIBEN_OBEN & bit != 0, "{bit:#x}");
        }
        // FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY on a folder above: as with the sticky bit, not writable
        assert!(!schreibt(0x0006, true));
        assert!(schreibt(0x0006, false));
        // FILE_ALL_ACCESS
        assert!(schreibt(0x001F_01FF, true));
    }

    /// The reply of the access check: code 0 and `ERROR_ACCESS_DENIED` (5) judge the rights of the reply, every other code is
    /// an error with that code, also with rights in the reply.
    #[test]
    fn urteil_ueber_die_antwort() {
        for oben in [false, true] {
            assert_eq!(urteil(SCHREIBEN_OBEN, 0, oben), Ok(true));
            assert_eq!(urteil(0x0012_00a9, 0, oben), Ok(false));
            assert_eq!(urteil(0, 0, oben), Ok(false));
            assert_eq!(urteil(0, 5, oben), Ok(false));
            assert_eq!(urteil(0x001F_01FF, 5, oben), Ok(true));
            for code in [1, 4, 6, 87, 1314] {
                assert_eq!(urteil(0, code, oben), Err(code), "{code}");
                assert_eq!(urteil(0x001F_01FF, code, oben), Err(code), "{code}");
            }
        }
        assert_eq!(urteil(0x0006, 0, true), Ok(false));
        assert_eq!(urteil(0x0006, 0, false), Ok(true));
    }

    /// The single rights are exactly the bits of each mask, one bit each.
    #[test]
    fn einzelrechte_der_masken() {
        for oben in [false, true] {
            let r = einzelrechte(oben);
            assert_eq!(r.iter().fold(0, |a, b| a | b), maske(oben));
            assert!(r.iter().all(|b| b.is_power_of_two()));
        }
        assert_eq!(
            einzelrechte(true),
            [0x40, 0x0001_0000, 0x0004_0000, 0x0008_0000]
        );
        assert_eq!(einzelrechte(false).len(), 8);
    }

    /// One granted open is writable, also beside other errors; only refusals with `ERROR_ACCESS_DENIED` (5) are not writable;
    /// any other code is that error; no probe is writable. A refused open with the addition alone is writable, whatever the
    /// probes say and with any code (contract 13.4, "Im Hook", M121).
    #[test]
    fn urteil_ueber_die_proben() {
        let nein: Result<(), u32> = Err(5);
        let ja: Result<(), u32> = Ok(());
        assert_eq!(urteil_proben(ja, &[nein, nein, nein, nein]), Ok(false));
        assert_eq!(urteil_proben(ja, &[nein]), Ok(false));
        assert_eq!(urteil_proben(ja, &[nein, Ok(()), nein]), Ok(true));
        assert_eq!(urteil_proben(ja, &[Ok(())]), Ok(true));
        assert_eq!(urteil_proben(ja, &[Err(32), Ok(())]), Ok(true));
        assert_eq!(urteil_proben(ja, &[nein, Err(32), nein]), Err(32));
        assert_eq!(urteil_proben(ja, &[Err(2), nein]), Err(2));
        assert_eq!(urteil_proben(ja, &[nein, Err(0)]), Err(0));
        assert_eq!(urteil_proben(ja, &[]), Ok(true));
        for grund in [nein, Err(2), Err(32), Err(0)] {
            assert_eq!(urteil_proben(grund, &[nein, nein, nein, nein]), Ok(true));
            assert_eq!(urteil_proben(grund, &[nein]), Ok(true));
            assert_eq!(urteil_proben(grund, &[Ok(())]), Ok(true));
            assert_eq!(urteil_proben(grund, &[nein, Err(32)]), Ok(true));
        }
    }

    /// The addition of `CreateFileW` is `SYNCHRONIZE` and `FILE_READ_ATTRIBUTES` and shares no bit with either mask, so a probe
    /// still asks for exactly one right of the mask.
    #[test]
    fn zusatz_ohne_recht_der_maske() {
        assert_eq!(ZUSATZ, 0x0010_0000 + 0x0080);
        for oben in [false, true] {
            assert_eq!(ZUSATZ & maske(oben), 0);
        }
    }

    /// [`crate::schreibbar`]: a path without the form of a Windows path is refused on every system before the first system
    /// call; outside Windows every call is [`crate::Fehler::System`].
    #[test]
    fn schreibbar_form_und_ausserhalb() {
        use crate::{Fehler, Sid, schreibbar};
        use std::path::Path;
        let konto = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        let container = Sid::aus_text("S-1-15-2-11-12-13-14-15-16-17").expect("form");
        for p in [r"\\?\C:\x", r"relativ\x", r"\\server\teil\x", r"C:\x:strom"] {
            assert_eq!(
                schreibbar(Path::new(p), &konto, Some(&container), false),
                Err(Fehler::Form),
                "{p}"
            );
        }
        #[cfg(not(windows))]
        for oben in [false, true] {
            assert_eq!(
                schreibbar(
                    Path::new(r"C:\Programme\wb"),
                    &konto,
                    Some(&container),
                    oben
                ),
                Err(Fehler::System)
            );
            assert_eq!(
                schreibbar(Path::new(r"C:\"), &konto, None, oben),
                Err(Fehler::System)
            );
        }
    }
}

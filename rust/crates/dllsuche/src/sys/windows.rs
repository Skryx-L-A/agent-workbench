//! Windows: the one call of the crate, `SetDefaultDllDirectories` of `kernel32`.

use std::io::Write;

/// `LOAD_LIBRARY_SEARCH_SYSTEM32` of `SetDefaultDllDirectories`: a library named without a path comes from `System32` only.
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

/// The exit code when the search cannot be narrowed (the code of the shield at the start, as in `dienst` and `bruecke`).
const CODE: u8 = 5;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetDefaultDllDirectories(verzeichnisse: u32) -> i32;
}

/// The first step of `main` of the program `programm` under Windows. `None` when libraries come from `System32` only from now
/// on; `Some(5)` after the line `<programm>: DLL-Suche: nicht auf System32 beschraenkbar` on stderr when the call fails. The
/// caller then ends with that code before anything else happens.
#[must_use]
pub fn haerten(programm: &str) -> Option<u8> {
    // SAFETY: the call takes one flag word and changes only the search path of this process.
    let ok = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } != 0;
    urteil(ok, programm, &mut std::io::stderr())
}

/// The decision of [`haerten`] for the result `ok` of the call, with the line into `fehler`.
fn urteil(ok: bool, programm: &str, fehler: &mut impl Write) -> Option<u8> {
    if ok {
        return None;
    }
    let _ = writeln!(
        fehler,
        "{programm}: DLL-Suche: nicht auf System32 beschraenkbar"
    );
    Some(CODE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A failed call ends with 5 and exactly one line; the call succeeds in this process.
    #[test]
    fn ein_fehlschlag_endet_mit_5_und_einer_zeile_und_der_aufruf_gelingt_hier() {
        let mut fehler = Vec::new();
        assert_eq!(urteil(true, "probe", &mut fehler), None);
        assert!(fehler.is_empty(), "no line when the call succeeds");
        assert_eq!(urteil(false, "probe", &mut fehler), Some(5));
        assert_eq!(
            fehler,
            b"probe: DLL-Suche: nicht auf System32 beschraenkbar\n"
        );
        assert_eq!(haerten("probe"), None);
    }
}

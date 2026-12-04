//! The calls of the system for the company default under Windows (regelebenen 15.12.4, Paket Teil B, row `admin\`). Every
//! decision without a call stands in the crate root and is tested on every system; this file only opens and reads.
//!
//! SECURITY: the level `%ProgramData%\agent-workbench` is checked with `winsys::eltern_oeffnen` (no reparse point, not redirected,
//! owner the administrators or `SYSTEM`, no right to delete or change it for another account). The folder `admin\` and the file are
//! opened with `winsys::verwaltet_oeffnen` for the group of the users: protected list without inherited entry, owner the
//! administrators or `SYSTEM`, no right to write for the users, on the volume of the folder of Windows. All three handles stay open
//! until the bytes are read, and none shares deletion, so no entry on the way can be renamed or replaced meanwhile.

use std::path::Path;

use regelebenen::vorgabe::Vorgabefehler;

use crate::{Eigner, LESER_WINDOWS, begrenzt_lesen, orte_windows};

/// See [`crate::pruefen`]: the places from `%ProgramData%` of the system, the three opens, then [`begrenzt_lesen`]. Every refusal
/// of a call, also a missing entry, is `firmenvorgabe.datei_unsicher`, as under Unix.
pub(crate) fn lesen(pfad: &str, eigner: Eigner) -> Result<Vec<u8>, Vorgabefehler> {
    let unsicher = Vorgabefehler::DateiUnsicher;
    let programmdaten = winsys::programmdaten().map_err(|_| unsicher)?;
    let programmdaten = programmdaten.to_str().ok_or(unsicher)?;
    let [ebene, ordner, datei] = orte_windows(pfad, eigner, programmdaten)?;
    let leser = winsys::Sid::aus_text(LESER_WINDOWS).map_err(|_| unsicher)?;
    let _ebene = winsys::eltern_oeffnen(Path::new(&ebene)).map_err(|_| unsicher)?;
    let _ordner = winsys::verwaltet_oeffnen(Path::new(&ordner), winsys::Art::Ordner, &leser)
        .map_err(|_| unsicher)?;
    let df = winsys::verwaltet_oeffnen(Path::new(&datei), winsys::Art::Datei, &leser)
        .map_err(|_| unsicher)?;
    begrenzt_lesen(df)
}

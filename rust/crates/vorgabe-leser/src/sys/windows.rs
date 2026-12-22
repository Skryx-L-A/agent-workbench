//! The calls of the system for the company default under Windows (regelebenen 15.12.4, Paket Teil B, row `admin\`). Every
//! decision without a call stands in the crate root and is tested on every system; this file only opens and reads.
//!
//! SECURITY: the level `%ProgramData%\agent-workbench` is checked with `winsys::eltern_oeffnen` (no reparse point, not redirected,
//! owner the administrators or `SYSTEM`, no right to delete or change it for another account). The folder `admin\` and the file are
//! opened with `winsys::verwaltet_oeffnen` for the group of the users: protected list without inherited entry, owner the
//! administrators or `SYSTEM`, no right to write for the users, on the volume of the folder of Windows. All three handles stay open
//! until the bytes are read, and none shares deletion, so no entry on the way can be renamed or replaced meanwhile.
//!
//! A missing file (decision of the orchestrator, 04.12.2026): `winsys` gives `ERROR_FILE_NOT_FOUND` and `ERROR_PATH_NOT_FOUND`
//! as the same `Fehler::Fehlt`. So the file is first opened here alone, without reading and without following a reparse point,
//! and only the code of that open decides "fehlt" ([`fehlt_windows`]). The handle stays open and shares no deletion, so the file
//! cannot vanish before `winsys::verwaltet_oeffnen` checks it; every failure from there on is `firmenvorgabe.datei_unsicher`.

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use regelebenen::vorgabe::{self, Vorgabefehler};

use crate::{Eigner, LESER_WINDOWS, begrenzt_lesen_bis, fehlt_windows, orte_windows};

// The six Win32 values come from `winsys` (decision of the orchestrator, 04.12.2026: no literals, no own dependency on
// `windows-sys`). `FILE_READ_ATTRIBUTES | SYNCHRONIZE`: no right to the data, so the open neither reads nor blocks a reader.
// `FILE_SHARE_READ`: others may read, but not write, rename or delete while the handle is open. `FILE_FLAG_BACKUP_SEMANTICS`, as
// in `winsys`: a folder in place of the file opens too and is then refused there. `FILE_FLAG_OPEN_REPARSE_POINT`: a link in place
// of the file is opened itself, never followed. `SECURITY_IDENTIFICATION`, as in `winsys`. alt: six `const … : u32` literals
// from `winnt.h` and `winbase.h`.
use winsys::konst::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_READ, SECURITY_IDENTIFICATION, SYNCHRONIZE,
};

/// See [`crate::pruefen_oder_fehlt`]: the places from `%ProgramData%` of the system, the opens of level and folder, the open of
/// the file alone (only its code tells "fehlt"), the checked open of the file, then [`begrenzt_lesen_bis`]. Every other refusal of a
/// call is `firmenvorgabe.datei_unsicher`, as under Unix.
pub(crate) fn lesen(pfad: &str, eigner: Eigner) -> Result<Option<Vec<u8>>, Vorgabefehler> {
    let unsicher = Vorgabefehler::DateiUnsicher;
    let programmdaten = winsys::programmdaten().map_err(|_| unsicher)?;
    let programmdaten = programmdaten.to_str().ok_or(unsicher)?;
    let [ebene, ordner, datei] = orte_windows(pfad, eigner, programmdaten)?;
    let leser = winsys::Sid::aus_text(LESER_WINDOWS).map_err(|_| unsicher)?;
    let _ebene = winsys::eltern_oeffnen(Path::new(&ebene)).map_err(|_| unsicher)?;
    let _ordner = winsys::verwaltet_oeffnen(Path::new(&ordner), winsys::Art::Ordner, &leser)
        .map_err(|_| unsicher)?;
    let _halt = match OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(Path::new(&datei))
    {
        Ok(h) => h,
        Err(e) => return fehlt_windows(e.raw_os_error()).map(|()| None),
    };
    let df = winsys::verwaltet_oeffnen(Path::new(&datei), winsys::Art::Datei, &leser)
        .map_err(|_| unsicher)?;
    begrenzt_lesen_bis(df, vorgabe::GRENZE_DATEI).map(Some)
}

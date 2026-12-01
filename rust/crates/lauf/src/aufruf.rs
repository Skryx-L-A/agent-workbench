//! Step 1 of contract 1 ("Ablauf vor dem exec"): the form of the call. On every system, as it opens no file and makes no
//! connection; the program under Unix ([`crate::ablauf`]) and under Windows (`crate::sys::windows`) read the call alike.

use std::ffi::OsString;
use std::path::Path;

use crate::fehler::Fehler;

/// Step 1: `<startdatei>`, `--meldung <pfad> <startdatei>` with an absolute `<pfad>` (the form the core service
/// uses), or `--meldung <pfad> --worker <startdatei>` (decision of the orchestrator, 28.11.2026: only the service sets the
/// option, for a worker). Returns the path of the socket of the service, if given, whether the start is a worker, and the
/// start file.
///
/// # Errors
/// `lauf.aufruf` for every other form: an option after the start file, a relative path, an option without a path (also
/// alone), `--worker` without `--meldung`, at another place or twice.
pub fn aufruf_lesen(args: &[OsString]) -> Result<(Option<&Path>, bool, &OsString), Fehler> {
    let keine_option = |a: &OsString| a != MELDUNG_OPTION && a != WORKER_OPTION;
    match args {
        [startdatei] if keine_option(startdatei) => Ok((None, false, startdatei)),
        [option, pfad, startdatei]
            if option == MELDUNG_OPTION
                && Path::new(pfad).is_absolute()
                && startdatei != WORKER_OPTION =>
        {
            Ok((Some(Path::new(pfad)), false, startdatei))
        }
        [option, pfad, worker, startdatei]
            if option == MELDUNG_OPTION
                && Path::new(pfad).is_absolute()
                && worker == WORKER_OPTION
                && keine_option(startdatei) =>
        {
            Ok((Some(Path::new(pfad)), true, startdatei))
        }
        _ => Err(Fehler::Aufruf),
    }
}

/// The option of the report (contract 1, "Meldung an den Dienst").
pub const MELDUNG_OPTION: &str = "--meldung";

/// The option of a worker (contract 1, "Modell oder Effort beim Worker nicht waehlbar"): step 4b checks the model and the
/// effort against the list of contract `modellwahl`.
pub const WORKER_OPTION: &str = "--worker";

//! Step 1 of contract 1 ("Ablauf vor dem exec"): the form of the call. On every system, as it opens no file and makes no
//! connection; the program under Unix ([`crate::ablauf`]) and under Windows (`crate::sys::windows`) read the call alike.

use std::ffi::OsString;
use std::path::Path;

use crate::fehler::Fehler;

/// The call of step 1 read by [`aufruf_mit_kanal_lesen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aufruf<'a> {
    /// The socket of the service (`--meldung <pfad>`), if given.
    pub meldung: Option<&'a Path>,
    /// Whether the start is a worker (`--worker`).
    pub worker: bool,
    /// The socket of the report channel of the gate (`--gate-kanal <pfad>`), if given; only with `--meldung`.
    pub gate_kanal: Option<&'a Path>,
    /// The socket of the MCP hub of the session (`--mcp-hub <pfad>`), if given; only with `--meldung` (contract `dienst`, Nachtrag
    /// 18.12.2026 "MCP-Hub je Sitzung", point 3.8).
    pub mcp_hub: Option<&'a Path>,
    /// The start file.
    pub startdatei: &'a OsString,
}

/// Step 1: `<startdatei>`, `--meldung <pfad> <startdatei>` with an absolute `<pfad>` (the form the core service
/// uses), or `--meldung <pfad> --worker <startdatei>` (decision of the orchestrator, 28.11.2026: only the service sets the
/// option, for a worker). Returns the path of the socket of the service, if given, whether the start is a worker, and the
/// start file. The report channel of the gate is no form of this function: a call with `--gate-kanal` is `lauf.aufruf`
/// here (Windows has no channel, contract `dienst`, section 22 point 12); the Unix program reads it with
/// [`aufruf_mit_kanal_lesen`].
///
/// # Errors
/// `lauf.aufruf` for every other form: an option after the start file, a relative path, an option without a path (also
/// alone), `--worker` without `--meldung`, at another place or twice.
pub fn aufruf_lesen(args: &[OsString]) -> Result<(Option<&Path>, bool, &OsString), Fehler> {
    match aufruf_mit_kanal_lesen(args)? {
        Aufruf {
            meldung,
            worker,
            gate_kanal: None,
            mcp_hub: None,
            startdatei,
        } => Ok((meldung, worker, startdatei)),
        Aufruf { .. } => Err(Fehler::Aufruf),
    }
}

/// Step 1 with the report channel of the gate (contract 1, "Meldekanal des Gate", point 1; decision of the orchestrator on
/// the order, 10.12.2026): the forms of [`aufruf_lesen`], and in both forms with `--meldung` the pair
/// `--gate-kanal <pfad>` right before the start file, so after `--worker` when it is given. `<pfad>` is absolute, normal
/// ([`einschluss::pfad::normal`]) and at most [`GATE_KANAL_MAX`] bytes long. The program never connects to this socket
/// and reads and writes nothing there.
///
/// # Errors
/// `lauf.aufruf` for every other form; for the channel: without `--meldung`, after the start file, before `--meldung` or
/// `--worker`, a relative, not normal or too long path, without a value, twice.
pub fn aufruf_mit_kanal_lesen(args: &[OsString]) -> Result<Aufruf<'_>, Fehler> {
    // the pair `--mcp-hub <pfad>` right before the start file, after every other option, only with `--meldung` (contract `dienst`,
    // Nachtrag "MCP-Hub je Sitzung", point 3.8); without it the forms are the ones below, unchanged
    if let [vorne @ .., option, pfad, startdatei] = args
        && option == MCP_HUB_OPTION
    {
        let mut rest: Vec<OsString> = vorne.to_vec();
        rest.push(startdatei.clone());
        let ohne = ohne_hub_lesen(&rest)?;
        if ohne.meldung.is_none()
            || !kanal_pfad_gut(pfad)
            || startdatei == MCP_HUB_OPTION
            || vorne.iter().any(|a| a == MCP_HUB_OPTION)
        {
            return Err(Fehler::Aufruf);
        }
        // the parts of `ohne` point into `rest`; the same values stand in `args` at the same places before the pair
        let meldung = ohne.meldung.map(|_| Path::new(&args[1]));
        let gate_kanal = ohne.gate_kanal.map(|_| Path::new(&vorne[vorne.len() - 1]));
        return Ok(Aufruf {
            meldung,
            worker: ohne.worker,
            gate_kanal,
            mcp_hub: Some(Path::new(pfad)),
            startdatei,
        });
    }
    ohne_hub_lesen(args)
}

/// The forms of [`aufruf_mit_kanal_lesen`] without the pair `--mcp-hub`.
fn ohne_hub_lesen(args: &[OsString]) -> Result<Aufruf<'_>, Fehler> {
    fn aufruf<'a>(
        meldung: Option<&'a OsString>,
        worker: bool,
        gate_kanal: Option<&'a OsString>,
        startdatei: &'a OsString,
    ) -> Aufruf<'a> {
        Aufruf {
            meldung: meldung.map(Path::new),
            worker,
            gate_kanal: gate_kanal.map(Path::new),
            mcp_hub: None,
            startdatei,
        }
    }
    let keine_option =
        |a: &OsString| a != MELDUNG_OPTION && a != WORKER_OPTION && a != GATE_KANAL_OPTION;
    let meldung_gut = |option: &OsString, pfad: &OsString| {
        option == MELDUNG_OPTION && Path::new(pfad).is_absolute()
    };
    let kanal_gut =
        |option: &OsString, pfad: &OsString| option == GATE_KANAL_OPTION && kanal_pfad_gut(pfad);
    match args {
        [startdatei] if keine_option(startdatei) => Ok(aufruf(None, false, None, startdatei)),
        [option, pfad, startdatei]
            if meldung_gut(option, pfad)
                && startdatei != WORKER_OPTION
                && startdatei != GATE_KANAL_OPTION =>
        {
            Ok(aufruf(Some(pfad), false, None, startdatei))
        }
        [option, pfad, worker, startdatei]
            if meldung_gut(option, pfad) && worker == WORKER_OPTION && keine_option(startdatei) =>
        {
            Ok(aufruf(Some(pfad), true, None, startdatei))
        }
        [option, pfad, kanal, kanal_pfad, startdatei]
            if meldung_gut(option, pfad)
                && kanal_gut(kanal, kanal_pfad)
                && keine_option(startdatei) =>
        {
            Ok(aufruf(Some(pfad), false, Some(kanal_pfad), startdatei))
        }
        [option, pfad, worker, kanal, kanal_pfad, startdatei]
            if meldung_gut(option, pfad)
                && worker == WORKER_OPTION
                && kanal_gut(kanal, kanal_pfad)
                && keine_option(startdatei) =>
        {
            Ok(aufruf(Some(pfad), true, Some(kanal_pfad), startdatei))
        }
        _ => Err(Fehler::Aufruf),
    }
}

/// The path of the channel: absolute, normal and at most [`GATE_KANAL_MAX`] bytes.
fn kanal_pfad_gut(pfad: &OsString) -> bool {
    pfad.len() <= GATE_KANAL_MAX && einschluss::pfad::normal(Path::new(pfad))
}

/// The option of the report (contract 1, "Meldung an den Dienst").
pub const MELDUNG_OPTION: &str = "--meldung";

/// The option of a worker (contract 1, "Modell oder Effort beim Worker nicht waehlbar"): step 4b checks the model and the
/// effort against the list of contract `modellwahl`.
pub const WORKER_OPTION: &str = "--worker";

/// The option of the report channel of the gate (contract 1, "Meldekanal des Gate").
pub const GATE_KANAL_OPTION: &str = "--gate-kanal";

/// The option of the socket of the MCP hub of the session (contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung"); its path
/// has the form of the path of the channel.
pub const MCP_HUB_OPTION: &str = "--mcp-hub";

/// The longest path of the channel in bytes (contract 1, "Meldekanal des Gate", point 1; the limit of `meldung.sock` in
/// contract `dienst`, section 18).
pub const GATE_KANAL_MAX: usize = 100;

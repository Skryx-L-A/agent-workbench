//! Steps 7a and 7b of "Lauf starten" under Windows (contract windows-einschluss, "Ablauf in „Lauf starten“ unter Windows",
//! "Such-Pipe" and "Weiterleiter und Sitzungsports"): the helpers of the session outside the enclosure. Each helper starts in
//! a job of its own with `KILL_ON_JOB_CLOSE`, whose handle only this program holds ([`HilfeSystem::hilfe_starten`]); when this
//! program ends, even hard, the helper ends. Its readiness is exactly one line on standard output within a time limit: the
//! search process writes `{"bereit":true}`, a helper with a session port `{"bereit":true,"port":<n>}`.
//!
//! The start of a helper is one function ([`starten`]) with the form of its ready line ([`Bereitform`]), so the start of the
//! model path (step 7b) and later the one of the exit (mode 2, its own function beside it) take the same way. This module holds
//! no `unsafe` and no call of the system; every call goes through the trait.

use std::path::Path;
use std::time::Duration;

use crate::fehler::{Fehler, Schritt};

/// The time limit for the ready line of a helper (contract windows-einschluss, steps 7a and 7b: 10 s).
pub const BEREIT_FRIST: Duration = Duration::from_secs(10);

/// The longest ready line without its LF that is read; a longer line is no readiness.
pub const ZEILE_MAX: usize = 256;

/// The longest wait for the end of a helper whose standard output ended before a ready line, or into whose standard input the
/// bytes could not be written ([`nachfrist`]): a process that ends closes its pipes as it ends, so its exit code is there at
/// once; a helper that still runs after it is no readiness as before.
pub const ENDE_NACHFRIST: Duration = Duration::from_secs(1);

/// Why a helper did not become ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ausfall {
    /// The program is missing.
    Fehlt,
    /// No ready line within the limit, and no end of the helper seen: it wrote nothing, a line over [`ZEILE_MAX`], or the
    /// start of the job failed.
    NichtBereit,
    /// The helper ended before its ready line, with this exit code (the unsigned number of Windows). Only the number: its
    /// standard error stays discarded (contract windows-einschluss, addendum "Stelle in Schritt 7b").
    Beendet(u32),
}

impl Ausfall {
    /// The failure of a helper without a ready line by its end: [`Ausfall::Beendet`] with the exit code `code` when it has
    /// ended, [`Ausfall::NichtBereit`] when it still runs or gives no code.
    #[must_use]
    pub fn beim_ende(code: Option<i32>) -> Ausfall {
        code.map_or(Ausfall::NichtBereit, |c| {
            Ausfall::Beendet(c.cast_unsigned())
        })
    }
}

/// How the start of a helper missed its ready line, for the wait for its end ([`nachfrist`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OhneZeile {
    /// The bytes of `eingabe` could not be written into its standard input (the reading end is closed).
    Schreiben,
    /// Its standard output ended or broke the form of a line ([`erste_zeile`] gave `None`) before the limit.
    Ende,
    /// The limit passed without a line.
    Frist,
}

/// How long the start waits for the end of a helper that missed its ready line in the way `wie`, with `rest` left of the limit
/// for the ready line: up to [`ENDE_NACHFRIST`] after a failed write or an end of its output, never past the limit; nothing
/// after the limit, which only asks whether it has ended by then. The helper is ended with its job afterwards in every case.
#[must_use]
pub fn nachfrist(wie: OhneZeile, rest: Duration) -> Duration {
    match wie {
        OhneZeile::Schreiben => ENDE_NACHFRIST,
        OhneZeile::Ende => rest.min(ENDE_NACHFRIST),
        OhneZeile::Frist => Duration::ZERO,
    }
}

/// The calls of the system of steps 7a and 7b.
pub trait HilfeSystem {
    /// A helper that runs, held in its job: dropping it ends every process of the job.
    type Hilfe;

    /// Starts `programm` with `args` in a job of its own (`winsys::im_job_starten`): standard input empty, or with `eingabe`
    /// a pipe into which these bytes are written and which is then closed; standard error discarded, standard output a pipe,
    /// an environment that is empty but for `SystemRoot` and `umgebung`. Returns the helper and its first line on standard
    /// output without the LF, read within `frist` and at most [`ZEILE_MAX`] bytes before the LF. On every failure the helper
    /// has ended already; one that ended by itself before its ready line, seen within [`nachfrist`], is
    /// [`Ausfall::Beendet`] with its exit code.
    ///
    /// # Errors
    /// [`Ausfall`].
    fn hilfe_starten(
        &self,
        programm: &Path,
        args: &[String],
        umgebung: &[(String, String)],
        eingabe: Option<&[u8]>,
        frist: Duration,
    ) -> Result<(Self::Hilfe, Vec<u8>), Ausfall>;

    /// The 32 bytes of randomness of the system for the ticket of the run (`getrandom`, `ProcessPrng` under Windows). `None`
    /// when the system gives none.
    fn schein_zufall(&self) -> Option<[u8; crate::schein::ZUFALL_BYTES]>;
}

/// The first line of `quelle` without its LF: at most [`ZEILE_MAX`] bytes before the LF. `None` when the source ends before an
/// LF, cannot be read, or holds no LF within [`ZEILE_MAX`] + 1 bytes. Reads byte by byte, never past the LF.
pub fn erste_zeile(mut quelle: impl std::io::Read) -> Option<Vec<u8>> {
    let mut zeile = Vec::new();
    loop {
        let mut b = [0_u8; 1];
        quelle.read_exact(&mut b).ok()?;
        let [b] = b;
        if b == b'\n' {
            return Some(zeile);
        }
        if zeile.len() == ZEILE_MAX {
            return None;
        }
        zeile.push(b);
    }
}

/// The form of a ready line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bereitform {
    /// Exactly `{"bereit":true}` (the search process).
    Ohne,
    /// Exactly `{"bereit":true,"port":<n>}` with `n` from 1 to 65535 (a helper with a session port).
    MitPort,
}

/// The port of a ready line of the form `form`: `Some(None)` for a line of [`Bereitform::Ohne`], `Some(Some(n))` for one of
/// [`Bereitform::MitPort`], `None` for every other line (another or a further field, another type, port 0, a text that is no
/// JSON).
#[must_use]
pub fn bereit_lesen(zeile: &[u8], form: Bereitform) -> Option<Option<u16>> {
    let wert: serde_json::Value = serde_json::from_slice(zeile).ok()?;
    let objekt = wert.as_object()?;
    if objekt.get("bereit") != Some(&serde_json::Value::Bool(true)) {
        return None;
    }
    match form {
        Bereitform::Ohne => (objekt.len() == 1).then_some(None),
        Bereitform::MitPort => {
            let port = objekt.get("port")?.as_u64()?;
            let port = u16::try_from(port).ok().filter(|p| *p != 0)?;
            (objekt.len() == 2).then_some(Some(port))
        }
    }
}

/// A helper that runs, with the port of its ready line (`None` for [`Bereitform::Ohne`]).
pub struct Gestartet<H> {
    /// The helper, held in its job.
    pub hilfe: H,
    /// The port of the ready line.
    pub port: Option<u16>,
}

/// Starts the helper `programm` with `args` and the variables `umgebung` and requires a ready line of the form `form` within
/// [`BEREIT_FRIST`].
///
/// # Errors
/// [`Ausfall::Fehlt`] for a missing program; [`Ausfall::Beendet`] for a helper that ended before its ready line;
/// [`Ausfall::NichtBereit`] for no ready line or a line out of form (the helper is ended then, its job closed).
pub fn starten<S: HilfeSystem>(
    sys: &S,
    programm: &Path,
    args: &[String],
    umgebung: &[(String, String)],
    eingabe: Option<&[u8]>,
    form: Bereitform,
) -> Result<Gestartet<S::Hilfe>, Ausfall> {
    let (hilfe, zeile) = sys.hilfe_starten(programm, args, umgebung, eingabe, BEREIT_FRIST)?;
    let port = bereit_lesen(&zeile, form).ok_or(Ausfall::NichtBereit)?;
    Ok(Gestartet { hilfe, port })
}

/// The name of the search pipe of the session from 32 hex characters of randomness `zufall`:
/// `\\.\pipe\wb-such-<zufall>`. `None` unless `zufall` is 32 lower-case hex characters.
#[must_use]
pub fn such_pipe(zufall: &str) -> Option<String> {
    (zufall.len() == 32
        && zufall
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then(|| format!(r"\\.\pipe\wb-such-{zufall}"))
}

/// What step 7a needs from the checked start: the vault, the route, the session, the settings file, the protocol folder of
/// the configuration, and the SID of the app container of step 6d.
pub struct Suche<'a> {
    /// The program of the search process (`programme.rangkern` of `lauf.json`).
    pub programm: &'a Path,
    /// The vault (`vault` of `lauf.json`).
    pub vault: &'a Path,
    /// The route of the start file.
    pub route: &'a str,
    /// The session of the start file.
    pub sitzung: &'a str,
    /// The settings file (`einstellungen` of `lauf.json`).
    pub einstellungen: &'a Path,
    /// The protocol folder (`protokoll` of `lauf.json`).
    pub protokoll: &'a Path,
    /// The SID of the app container of step 6d.
    pub paket_sid: &'a str,
    /// The customer of the start file, `None` without one (contract 4, "Kunde der Sitzung").
    pub kunde: Option<&'a str>,
}

/// The arguments of the search process under Windows (contract 4 with its addendum for Windows): the Unix form without
/// `--socket-rechte`, the pipe `pipe` as `--socket`, and `--paket-sid`; then, as under Unix, `--kunde` with the customer of
/// the start, left out without one.
#[must_use]
pub fn such_argumente(s: &Suche<'_>, pipe: &str) -> Vec<String> {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let mut a = vec![
        "sitzung".to_owned(),
        text(s.vault),
        "--socket".to_owned(),
        pipe.to_owned(),
        "--route".to_owned(),
        s.route.to_owned(),
        "--sitzung".to_owned(),
        s.sitzung.to_owned(),
        "--einstellungen".to_owned(),
        text(s.einstellungen),
        "--protokoll".to_owned(),
        text(s.protokoll),
        "--paket-sid".to_owned(),
        s.paket_sid.to_owned(),
    ];
    if let Some(kunde) = s.kunde {
        a.extend(["--kunde".to_owned(), kunde.to_owned()]);
    }
    a
}

/// Step 7a: the search process with a new pipe from `zufall` (32 hex characters), started in its job, ready with
/// `{"bereit":true}` within 10 s. Returns the helper and the name of the pipe, which the MCP tool in the container gets.
///
/// # Errors
/// `lauf.suche_fehlt` (69) without randomness or for a missing program; `lauf.suche_nicht_bereit` (69) without readiness.
pub fn suche_starten<S: HilfeSystem>(
    sys: &S,
    s: &Suche<'_>,
    zufall: Option<&str>,
) -> Result<(S::Hilfe, String), Fehler> {
    let pipe = zufall
        .and_then(such_pipe)
        .ok_or_else(|| Fehler::SucheFehlt.im_schritt(Schritt::Suche))?;
    let g = starten(
        sys,
        s.programm,
        &such_argumente(s, &pipe),
        &[],
        None,
        Bereitform::Ohne,
    )
    .map_err(|a| {
        match a {
            Ausfall::Fehlt => Fehler::SucheFehlt,
            Ausfall::NichtBereit | Ausfall::Beendet(_) => Fehler::SucheNichtBereit,
        }
        .im_schritt(Schritt::Suche)
    })?;
    Ok((g.hilfe, pipe))
}

#[cfg(test)]
mod tests;

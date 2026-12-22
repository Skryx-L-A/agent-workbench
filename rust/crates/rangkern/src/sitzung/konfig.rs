//! The arguments of `rangkern sitzung` (contract 4, section "Aufruf").

use std::collections::HashSet;
use std::path::PathBuf;

use crate::cli::{Args, db_paths, embedder_of, parse_args};
use crate::embed::Embedder;
use crate::notes::is_key;
use crate::vdb::DbPaths;

use super::plattform::{Plattform, aufruf_ok, paket_sid_ok};

/// The options of the process; each stands at most once and only in full.
const OPTIONS: [&str; 15] = [
    "--socket",
    "--route",
    "--sitzung",
    "--einstellungen",
    "--protokoll",
    "--socket-rechte",
    "--vectors",
    "--index-db",
    "--extra-db",
    "--embed",
    "--embed-timeout-ms",
    "--marker",
    "--marker-zaehlung",
    "--dienst",
    "--kunde",
];

/// The option of the package SID: required under Windows, unknown elsewhere (addendum for Windows, section 2).
const PAKET_SID: &str = "--paket-sid";

/// The option of the rights of the socket: under Windows a usage error, because the DACL alone sets the rights.
const SOCKET_RECHTE: &str = "--socket-rechte";

/// The option of the service mode (addendum "Anfrage des Dienstes", section 2) and its one value.
const DIENST: &str = "--dienst";
const DIENST_BRAIND: &str = "braind";

/// The option of the customer of the session and of the corpus (contract 4, "Kunde der Sitzung", addendum of 18.12.2026):
/// with and without `--dienst`, on every platform.
const KUNDE: &str = "--kunde";

/// The five options that are required.
const REQUIRED: [&str; 5] = [
    "--socket",
    "--route",
    "--sitzung",
    "--einstellungen",
    "--protokoll",
];

/// The probe-run mode: the markers to count and the file of the counts.
#[derive(Debug)]
pub struct Probelauf {
    /// The markers, 1 to 16, each of the form `^[A-Z0-9-]{1,32}$`, none twice.
    pub marker: Vec<String>,
    /// The file the counts are written to.
    pub zaehlung: PathBuf,
}

/// Whether the text is a marker: 1 to 32 characters of `A-Z0-9-`.
fn ist_marker(text: &str) -> bool {
    (1..=32).contains(&text.len())
        && text
            .bytes()
            .all(|b| matches!(b, b'A'..=b'Z' | b'0'..=b'9' | b'-'))
}

/// The markers of `--marker`: 1 to 16, separated by commas, each of the marker form, none twice.
fn marker_lesen(text: &str) -> Option<Vec<String>> {
    let marker: Vec<String> = text.split(',').map(str::to_owned).collect();
    let unique = marker.iter().collect::<HashSet<_>>().len() == marker.len();
    (marker.len() <= 16 && unique && marker.iter().all(|m| ist_marker(m))).then_some(marker)
}

/// Where the note vectors come from.
#[derive(Debug)]
pub enum Vektoren {
    /// The vector file (`--vectors`), or none.
    Datei(Option<PathBuf>),
    /// The databases of the model (`--index-db`, `--extra-db`).
    Datenbanken(DbPaths),
}

/// The valid arguments of a start.
#[derive(Debug)]
pub struct Konfig {
    /// The vault.
    pub vault: PathBuf,
    /// The path of the socket.
    pub socket: PathBuf,
    /// The rights of the socket: `0o600` or `0o666`.
    pub rechte: u32,
    /// The key of the route of this session.
    pub route: String,
    /// The key of the session.
    pub sitzung: String,
    /// The settings file.
    pub einstellungen: PathBuf,
    /// The folder of the log files.
    pub protokoll: PathBuf,
    /// The note vectors.
    pub vektoren: Vektoren,
    /// The call to Ollama, none without `--embed`.
    pub embedder: Option<Embedder>,
    /// The probe-run mode with its markers, none without `--probelauf`.
    pub probelauf: Option<Probelauf>,
    /// The `AppContainer` SID of the project (`--paket-sid`): always set under Windows, never elsewhere.
    pub paket_sid: Option<String>,
    /// The service mode for `braind` (`--dienst braind`): the corpus of a stage and the fields for its peer.
    pub dienst: bool,
    /// The customer of the session (`--kunde`), in every mode; it must be in `kunden` of the settings (exit 78). Only notes
    /// without a customer and notes of this customer are in the corpus of the session.
    pub kunde: Option<String>,
}

impl Konfig {
    /// Reads the arguments after the command name. `None` is a usage error (exit 64): an unknown option or one in short
    /// form, a missing or a repeated one, a vault that is no folder, a route or a session that is no key, a right other than
    /// `0600` and `0666`, or an option for the vectors or the embedding that `rangkern serve` would refuse.
    #[must_use]
    pub fn lesen(args: &[String]) -> Option<Self> {
        Self::lesen_fuer(Plattform::AKTUELL, args)
    }

    /// [`Konfig::lesen`] for a platform: under macOS the socket path must also be absolute and at most 103 bytes long, and the
    /// rights must be `0600` (addendum to contract 4, section 2). Under Windows the socket is a pipe name, `--paket-sid` is
    /// required and `--socket-rechte` is a usage error (addendum for Windows, section 2); elsewhere `--paket-sid` is unknown.
    #[must_use]
    pub fn lesen_fuer(plattform: Plattform, args: &[String]) -> Option<Self> {
        // `--probelauf` is a switch, not an option with a value: it stands at most once, in full.
        let schalter = args.iter().filter(|arg| *arg == "--probelauf").count();
        let uebrige: Vec<String> = args
            .iter()
            .filter(|arg| *arg != "--probelauf")
            .cloned()
            .collect();
        let windows = plattform == Plattform::Windows;
        let mut optionen = OPTIONS.to_vec();
        let mut pflicht = REQUIRED.to_vec();
        if windows {
            optionen.push(PAKET_SID);
            pflicht.push(PAKET_SID);
        }
        let parsed = parse_args(&uebrige, &optionen, 1)?;
        // An option stands at most once, the five (Windows: six) are required, and no option has an empty value (before any
        // look at a file, a folder or the socket).
        if optionen.iter().any(|name| parsed.count(name) > 1)
            || pflicht.iter().any(|name| parsed.count(name) == 0)
            || optionen.iter().any(|name| parsed.option(name) == Some(""))
        {
            return None;
        }
        // Under Windows an option that would silently do nothing is refused, also with the value 0600.
        if windows && parsed.count(SOCKET_RECHTE) > 0 {
            return None;
        }
        let paket_sid = match parsed.option(PAKET_SID) {
            Some(sid) if paket_sid_ok(sid) => Some(sid.to_owned()),
            Some(_) => return None,
            None => None,
        };
        let vault = PathBuf::from(&parsed.positional[0]);
        if !vault.is_dir() {
            return None;
        }
        let route = parsed.option("--route")?;
        let sitzung = parsed.option("--sitzung")?;
        if !is_key(route) || !is_key(sitzung) {
            return None;
        }
        let rechte = match parsed.option(SOCKET_RECHTE) {
            None | Some("0600") => 0o600,
            Some("0666") => 0o666,
            Some(_) => return None,
        };
        let socket = PathBuf::from(parsed.option("--socket")?);
        if !aufruf_ok(plattform, &socket, rechte) {
            return None;
        }
        // The three options of the probe run stand together or not at all.
        let probelauf = match (
            schalter,
            parsed.option("--marker"),
            parsed.option("--marker-zaehlung"),
        ) {
            (0, None, None) => None,
            (1, Some(marker), Some(datei)) => Some(Probelauf {
                marker: marker_lesen(marker)?,
                zaehlung: PathBuf::from(datei),
            }),
            _ => return None,
        };
        let (dienst, kunde) = dienst_lesen(plattform, &parsed, schalter)?;
        let dbs = db_paths(&parsed).ok()?;
        let embedder = embedder_of(&parsed, dbs.as_ref()).ok()?;
        let vektoren = match dbs {
            Some(dbs) => Vektoren::Datenbanken(dbs),
            None => Vektoren::Datei(parsed.option("--vectors").map(PathBuf::from)),
        };
        Some(Self {
            vault,
            socket,
            rechte,
            route: route.to_owned(),
            sitzung: sitzung.to_owned(),
            einstellungen: PathBuf::from(parsed.option("--einstellungen")?),
            protokoll: PathBuf::from(parsed.option("--protokoll")?),
            vektoren,
            embedder,
            probelauf,
            paket_sid,
            dienst,
            kunde,
        })
    }
}

/// The service mode and the customer (addendum "Anfrage des Dienstes", section 2). `None` is a usage error: `--dienst` with
/// another value than `braind`, `--dienst` with the probe run (`--probelauf`, `--marker`, `--marker-zaehlung`), `--dienst`
/// with `--socket-rechte` other than `0600`, `--dienst` under Windows, and `--kunde` that is no key. `--kunde` without
/// `--dienst` is the customer of the session (addendum of 18.12.2026). Whether the customer is in the settings is checked
/// with them (exit 78).
fn dienst_lesen(
    plattform: Plattform,
    parsed: &Args,
    schalter: usize,
) -> Option<(bool, Option<String>)> {
    let kunde = parsed.option(KUNDE);
    if kunde.is_some_and(|kunde| !is_key(kunde)) {
        return None;
    }
    let Some(wert) = parsed.option(DIENST) else {
        return Some((false, kunde.map(str::to_owned)));
    };
    if wert != DIENST_BRAIND || plattform == Plattform::Windows {
        return None;
    }
    if schalter > 0 || parsed.count("--marker") > 0 || parsed.count("--marker-zaehlung") > 0 {
        return None;
    }
    if parsed
        .option(SOCKET_RECHTE)
        .is_some_and(|rechte| rechte != "0600")
    {
        return None;
    }
    Some((true, kunde.map(str::to_owned)))
}

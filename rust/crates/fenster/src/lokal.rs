//! The local path to the service (contract `dienst`, DI-L11; gap L11; client part in the addendum "Client des App-Fensters
//! (DI-L11)" of the contract `seite`).
//!
//! The window is a client of `peerkanal` version 1. Before the first frame it checks the server with the expected identity of
//! its own account (DI-L11 point 3): under Linux and macOS the uid of the server from the kernel, under Windows the owner of the
//! pipe instance. `peerkanal` sends no byte before that check; when it fails, the window sends no frame, writes one line with a
//! code and ends with an exit code of its own ([`Ablehnung`]). What cannot be checked counts as wrong (fail closed).
//!
//! - Linux and macOS: the socket `<socket.ordner>/fenster.sock`. The folder comes from the start file of the service
//!   ([`STARTDATEI_VORGABE`] or `--startdatei`); the window never creates it and only checks it (own folder, mode 0700, no link).
//! - Windows: the pipe `\\.\pipe\werkbank-fenster-<16 hex>`, the first 16 hex digits of the sha256 of the own SID as text, in the
//!   form of `winsys::Sid::text` ([`kanal_windows`]). The start file is `%ProgramData%\agent-workbench\lauf\<SID>\kern.json`
//!   ([`OrtWindows`]), kept by the administrators and only read by the person ([`startdatei_windows`]), or the file of
//!   `--startdatei`.
//!
//! When the start file names `lokal`, its channel must be the one the window builds itself; otherwise no frame goes out.
//! After the handshake the connection carries the frames of the contract `dienst` (section 5), the same as the stream of the
//! bridge: events of the view go out as kind 1, frames of kind 5 to 8 come in. One thread per connection moves the bytes.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ansicht::netz::Zerleger;
use peerkanal::{ClientVorgabe, Code, Erwartet, Kanalname, Verbindung};
use serde_json::Value;

use crate::bedienwege::Luecken;
use crate::weg::{Rahmen, Weg};

/// The channel of the window under Linux and macOS (rule of the packages, 16.12.2026): the socket `<socket.ordner>/fenster.sock`.
pub const KANAL_UNIX: &str = peerkanal::kanal::FENSTER_UNIX;
/// The start of the channel of the window under Windows; 16 lower-case hex digits follow ([`kanal_windows`]).
pub const KANAL_WINDOWS_VORSILBE: &str = peerkanal::kanal::FENSTER_WINDOWS_ANFANG;
/// The start file of the service as the package for Linux writes it (`rust/paket/ubuntu-26.04-x64/postinst`, block
/// `dienst.json`); under Linux and macOS the window reads it when `--startdatei` names no other.
pub const STARTDATEI_VORGABE: &str = "/etc/werkbank/kern.json";
/// The name of the start file of the service in the folder of the person under Windows ([`OrtWindows`]).
pub const STARTDATEI_WINDOWS: &str = "kern.json";
/// `FILE_ALL_ACCESS`: the right of the administrators and of `SYSTEM` on the start file under Windows (`FA` in SDDL).
const VOLL: u32 = 0x001F_01FF;
/// `FILE_GENERIC_READ`: the one right of the person on the start file under Windows (`FR` in SDDL).
const NUR_LESEN: u32 = 0x0012_0089;
/// The start file has at most this many bytes, the limit of the start file of the bridge.
const STARTDATEI_MAX: u64 = 65_536;
/// The time limit of the client: waiting for a free instance and for the answer to the hello.
pub const FRIST: Duration = Duration::from_secs(5);
/// How long one read of the thread waits before it looks at the events of the window again.
const TAKT: Duration = Duration::from_millis(10);
/// The kind of an event of the view (contract `dienst`, section 5).
pub const ART_EREIGNIS: u8 = 0x01;
/// The gap the local path closes itself (section 4 of `rust/spec/VERTRAEGE.md`).
pub const LUECKE_LOKAL: u8 = 11;

/// The exit code for a start file that is missing, unreadable, invalid or without `lokal`: 2, like a wrong call.
pub const EXIT_STARTDATEI: u8 = 2;
/// The exit code when no service listens (`EX_TEMPFAIL` of sysexits).
pub const EXIT_NICHT_ERREICHBAR: u8 = 75;
/// The exit code when a check of the local path refuses (`EX_NOPERM` of sysexits): the server, the folder, the channel or the
/// own identity.
pub const EXIT_ABGELEHNT: u8 = 77;

/// Why the local path did not open. Each one is a code and a sentence for the person ([`Ablehnung::zeile`]); no frame went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ablehnung {
    /// The start file is missing, unreadable, too big or not in its form.
    Startdatei,
    /// The start file has no key `lokal`: the service offers no local path. Under Windows also: the start file of the service
    /// or a folder above it is missing, so the service did not run.
    OhneLokal,
    /// Windows: the start file of the service is not kept by the administrators as the package writes it (another owner, a list
    /// other than exactly the three entries, a reparse point, a redirection, another volume).
    StartdateiRechte,
    /// The start file names another channel than the one the window builds.
    KanalAbweichend,
    /// The window cannot measure the identity of its own account.
    EigeneKennung,
    /// The socket folder is not an own folder with mode 0700 (Unix).
    OrdnerRechte,
    /// No service listens: no socket folder, no socket or no pipe (`pk.nicht_erreichbar`).
    NichtErreichbar,
    /// The service closed after the hello without an answer (`pk.abgewiesen`).
    Abgewiesen,
    /// The system refuses the access (`pk.zugriff_verweigert`).
    ZugriffVerweigert,
    /// The identity of the server cannot be read (`pk.server_unmessbar`).
    ServerUnmessbar,
    /// The server is not the own account (`pk.falscher_server`).
    FalscherServer,
}

impl Ablehnung {
    /// The code the line names.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Startdatei => "lokal.startdatei",
            Self::OhneLokal => "lokal.fehlt",
            Self::StartdateiRechte => "lokal.startdatei_rechte",
            Self::KanalAbweichend => "lokal.kanal_abweichend",
            Self::EigeneKennung => "lokal.eigene_kennung",
            Self::OrdnerRechte => "lokal.ordner_rechte",
            Self::NichtErreichbar => "lokal.nicht_erreichbar",
            Self::Abgewiesen => "lokal.abgewiesen",
            Self::ZugriffVerweigert => "lokal.zugriff_verweigert",
            Self::ServerUnmessbar => "lokal.server_unmessbar",
            Self::FalscherServer => "lokal.falscher_server",
        }
    }

    /// The sentence for the person, ASCII like the other lines of the window on stderr.
    #[must_use]
    pub fn satz(self) -> &'static str {
        match self {
            Self::Startdatei => {
                "Die Startdatei des Dienstes fehlt, ist nicht lesbar oder ungueltig. Darum verbindet sich das Fenster nicht."
            }
            Self::OhneLokal => {
                "Die Startdatei des Dienstes fehlt oder nennt keinen lokalen Weg. Darum verbindet sich das Fenster nicht."
            }
            Self::StartdateiRechte => {
                "Die Startdatei des Dienstes ist nicht so geschuetzt, wie das Paket sie anlegt. Darum verbindet sich das Fenster nicht."
            }
            Self::KanalAbweichend => {
                "Die Startdatei des Dienstes nennt einen anderen Kanal als das Fenster. Darum verbindet sich das Fenster nicht."
            }
            Self::EigeneKennung => {
                "Das Fenster kann die Kennung des eigenen Kontos nicht bestimmen. Darum verbindet es sich nicht."
            }
            Self::OrdnerRechte => {
                "Der Ordner des lokalen Wegs gehoert nicht allein dem eigenen Konto. Darum verbindet sich das Fenster nicht."
            }
            Self::NichtErreichbar => "Der Dienst laeuft nicht. Melde dich ab und wieder an.",
            Self::Abgewiesen => {
                "Der Dienst hat die Verbindung des Fensters abgewiesen. Darum verbindet sich das Fenster nicht."
            }
            Self::ZugriffVerweigert => {
                "Das System verweigert den Zugriff auf den lokalen Weg. Darum verbindet sich das Fenster nicht."
            }
            Self::ServerUnmessbar => {
                "Die Kennung des Dienstes laesst sich nicht pruefen. Darum verbindet sich das Fenster nicht."
            }
            Self::FalscherServer => {
                "Am lokalen Weg wartet ein Programm eines anderen Kontos. Darum verbindet sich das Fenster nicht."
            }
        }
    }

    /// The exit code of the window.
    #[must_use]
    pub fn exit(self) -> u8 {
        match self {
            Self::Startdatei | Self::OhneLokal => EXIT_STARTDATEI,
            Self::NichtErreichbar => EXIT_NICHT_ERREICHBAR,
            Self::KanalAbweichend
            | Self::StartdateiRechte
            | Self::EigeneKennung
            | Self::OrdnerRechte
            | Self::Abgewiesen
            | Self::ZugriffVerweigert
            | Self::ServerUnmessbar
            | Self::FalscherServer => EXIT_ABGELEHNT,
        }
    }

    /// The line on stderr: `werkbank-fenster: <sentence> (Code <code>)`.
    #[must_use]
    pub fn zeile(self) -> String {
        format!("werkbank-fenster: {} (Code {})", self.satz(), self.code())
    }

    /// The refusal for an error of `peerkanal::verbinden`. An unknown code is no connection (fail closed).
    #[must_use]
    pub fn aus_code(code: Code) -> Self {
        match code {
            Code::VorgabeUngueltig => Self::Startdatei,
            Code::ZugriffVerweigert => Self::ZugriffVerweigert,
            Code::ServerUnmessbar => Self::ServerUnmessbar,
            Code::FalscherServer => Self::FalscherServer,
            Code::Abgewiesen => Self::Abgewiesen,
            _ => Self::NichtErreichbar,
        }
    }
}

/// What the window takes from the start file of the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startwerte {
    /// `socket.ordner`, if the file names it.
    pub ordner: Option<PathBuf>,
    /// `lokal.kanal`; `None` without the key `lokal`.
    pub kanal: Option<String>,
    /// `deflate`, default true (contract `dienst`, section "Startdatei").
    pub deflate: bool,
}

/// Reads the values of the window from the bytes of a start file. Only the form of these three keys is checked; the service
/// checks the rest.
///
/// # Errors
/// [`Ablehnung::Startdatei`] for a file above the limit, no JSON object, or a key of a wrong form.
pub fn startwerte(daten: &[u8]) -> Result<Startwerte, Ablehnung> {
    if u64::try_from(daten.len()).unwrap_or(u64::MAX) > STARTDATEI_MAX {
        return Err(Ablehnung::Startdatei);
    }
    let Ok(Value::Object(o)) = serde_json::from_slice::<Value>(daten) else {
        return Err(Ablehnung::Startdatei);
    };
    let ordner = match o.get("socket") {
        None => None,
        Some(Value::Object(s)) => match s.get("ordner") {
            Some(Value::String(t)) => Some(PathBuf::from(t)),
            _ => return Err(Ablehnung::Startdatei),
        },
        Some(_) => return Err(Ablehnung::Startdatei),
    };
    let kanal = match o.get("lokal") {
        None => None,
        Some(Value::Object(l)) => match l.get("kanal") {
            Some(Value::String(k)) => Some(k.clone()),
            _ => return Err(Ablehnung::Startdatei),
        },
        Some(_) => return Err(Ablehnung::Startdatei),
    };
    let deflate = match o.get("deflate") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(Ablehnung::Startdatei),
    };
    Ok(Startwerte {
        ordner,
        kanal,
        deflate,
    })
}

/// Reads a start file, at most [`STARTDATEI_MAX`] bytes.
fn datei_lesen(pfad: &Path) -> Result<Vec<u8>, Ablehnung> {
    let mut daten = Vec::new();
    File::open(pfad)
        .and_then(|f| f.take(STARTDATEI_MAX + 1).read_to_end(&mut daten))
        .map_err(|_| Ablehnung::Startdatei)?;
    Ok(daten)
}

/// The place of the start file of the service under Windows: `<ProgramData>\agent-workbench\lauf\<SID>\kern.json`, the same
/// folder as the files of `lauf` (`lauf::ablauf_win::Ort`), with the same rule for the parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrtWindows {
    /// The level `<ProgramData>\agent-workbench`.
    pub ebene: String,
    /// The folder of the person `<ebene>\lauf\<SID>`.
    pub ordner: String,
    /// The start file `<ordner>\kern.json`.
    pub datei: String,
}

impl OrtWindows {
    /// The place from `programmdaten` (`%ProgramData%` as the system names it) and `sid` (the text of the own SID, `S-` and then
    /// only digits and `-`). `None` for a SID of another form or an empty `programmdaten`. The form of a Windows path is checked
    /// by `winsys` at the open.
    #[must_use]
    pub fn neu(programmdaten: &str, sid: &str) -> Option<Self> {
        let rest = sid.strip_prefix("S-")?;
        if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
            return None;
        }
        let programmdaten = programmdaten.trim_end_matches('\\');
        if programmdaten.is_empty() {
            return None;
        }
        let ebene = format!("{programmdaten}\\agent-workbench");
        let ordner = format!("{ebene}\\lauf\\{sid}");
        let datei = format!("{ordner}\\{STARTDATEI_WINDOWS}");
        Some(Self {
            ebene,
            ordner,
            datei,
        })
    }
}

/// What the window asks of Windows for its start file (the seam of the tests; [`Echt`] is the system).
pub trait WindowsSystem {
    /// `%ProgramData%` as the system names it (`winsys::programmdaten`), never from the environment or an argument.
    ///
    /// # Errors
    /// The error of `winsys`.
    fn programmdaten(&self) -> Result<PathBuf, winsys::Fehler>;

    /// The `TokenUser` SID of the own token (`winsys::eigene_sid`), never from the environment or an argument.
    ///
    /// # Errors
    /// The error of `winsys`.
    fn eigene_sid(&self) -> Result<winsys::Sid, winsys::Fehler>;

    /// Opens the level, the folder of the person and the start file of `ort` in this order and holds level and folder while it
    /// reads at most `max + 1` bytes of the file: the bytes and the owner and list of the file.
    ///
    /// # Errors
    /// The error of `winsys`; [`winsys::Fehler::Fehlt`] when one of the three is missing.
    fn lesen(
        &self,
        ort: &OrtWindows,
        leser: &winsys::Sid,
        max: u64,
    ) -> Result<(Vec<u8>, winsys::Deskriptor), winsys::Fehler>;
}

/// The system itself. Outside Windows every call of `winsys` refuses with [`winsys::Fehler::System`].
pub struct Echt;

impl WindowsSystem for Echt {
    fn programmdaten(&self) -> Result<PathBuf, winsys::Fehler> {
        winsys::programmdaten()
    }

    fn eigene_sid(&self) -> Result<winsys::Sid, winsys::Fehler> {
        winsys::eigene_sid()
    }

    fn lesen(
        &self,
        ort: &OrtWindows,
        leser: &winsys::Sid,
        max: u64,
    ) -> Result<(Vec<u8>, winsys::Deskriptor), winsys::Fehler> {
        // held until the return: the checked level and folder cannot be renamed or deleted while the file is opened and read
        let _ebene = winsys::eltern_oeffnen(Path::new(&ort.ebene))?;
        let _ordner =
            winsys::verwaltet_oeffnen(Path::new(&ort.ordner), winsys::Art::Ordner, leser)?;
        let datei = winsys::verwaltet_oeffnen(Path::new(&ort.datei), winsys::Art::Datei, leser)?;
        let deskriptor = winsys::deskriptor(&datei)?;
        let mut inhalt = Vec::new();
        (&datei)
            .take(max + 1)
            .read_to_end(&mut inhalt)
            .map_err(|e| winsys::Fehler::Os(e.raw_os_error().unwrap_or(0)))?;
        Ok((inhalt, deskriptor))
    }
}

/// The owner and the list of the start file under Windows are the ones the package writes: the owner the administrators or
/// `SYSTEM`, the list protected and exactly `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)` in any order, without flags, without a
/// fourth entry and without a denying one.
#[must_use]
pub fn liste_genau(d: &winsys::Deskriptor, person: &winsys::Sid) -> bool {
    let soll = [
        (winsys::Sid::administratoren(), VOLL),
        (winsys::Sid::system(), VOLL),
        (person.clone(), NUR_LESEN),
    ];
    (d.besitzer == winsys::Sid::administratoren() || d.besitzer == winsys::Sid::system())
        && d.geschuetzt
        && d.eintraege.len() == soll.len()
        && soll.iter().all(|(sid, maske)| {
            d.eintraege.iter().any(|e| {
                e.erlaubt && !e.verboten && e.flags == 0 && e.maske == *maske && e.sid == *sid
            })
        })
}

/// The refusal for an error of `winsys` at the start file under Windows: missing is [`Ablehnung::OhneLokal`] (the service did
/// not run), a finding of the check is [`Ablehnung::StartdateiRechte`], every other error [`Ablehnung::Startdatei`].
#[must_use]
pub fn aus_winsys(f: winsys::Fehler) -> Ablehnung {
    match f {
        winsys::Fehler::Fehlt => Ablehnung::OhneLokal,
        winsys::Fehler::Fremd
        | winsys::Fehler::Offen
        | winsys::Fehler::Umgelenkt
        | winsys::Fehler::Volume
        | winsys::Fehler::Art => Ablehnung::StartdateiRechte,
        _ => Ablehnung::Startdatei,
    }
}

/// Windows: reads the start file of the service at [`OrtWindows`] for the own SID `sid`, checked like the files of `lauf`
/// (`winsys::verwaltet_oeffnen`) and on top with [`liste_genau`]. Nothing is sent before.
///
/// # Errors
/// [`Ablehnung::OhneLokal`] when the file or a folder above it is missing, [`Ablehnung::StartdateiRechte`] for every finding of
/// the check, [`Ablehnung::Startdatei`] for every other error.
pub fn startdatei_windows<S: WindowsSystem>(
    sys: &S,
    sid: &winsys::Sid,
) -> Result<Vec<u8>, Ablehnung> {
    let programmdaten = sys.programmdaten().map_err(|_| Ablehnung::Startdatei)?;
    let programmdaten = programmdaten.to_str().ok_or(Ablehnung::Startdatei)?;
    let ort = OrtWindows::neu(programmdaten, &sid.text()).ok_or(Ablehnung::Startdatei)?;
    let (daten, deskriptor) = sys.lesen(&ort, sid, STARTDATEI_MAX).map_err(aus_winsys)?;
    if !liste_genau(&deskriptor, sid) {
        return Err(Ablehnung::StartdateiRechte);
    }
    Ok(daten)
}

/// Where the window connects: the channel, under Unix the socket folder, and whether raster frames come packed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ziel {
    /// The channel name.
    pub kanal: String,
    /// Unix: the socket folder. `None` under Windows.
    pub ordner: Option<PathBuf>,
    /// Whether the payload of raster frames is packed with Deflate (`deflate` of the start file).
    pub deflate: bool,
}

/// The target from the own channel and the values of the start file, if one was read. `unix`: the socket folder is mandatory.
///
/// # Errors
/// [`Ablehnung::OhneLokal`] for a start file without `lokal`, [`Ablehnung::KanalAbweichend`] for another channel in it,
/// [`Ablehnung::Startdatei`] under Unix without a start file or without `socket.ordner`.
pub fn pruefen(kanal: String, werte: Option<&Startwerte>, unix: bool) -> Result<Ziel, Ablehnung> {
    if let Some(w) = werte {
        match &w.kanal {
            None => return Err(Ablehnung::OhneLokal),
            Some(k) if *k != kanal => return Err(Ablehnung::KanalAbweichend),
            Some(_) => {}
        }
    }
    let ordner = if unix {
        Some(
            werte
                .and_then(|w| w.ordner.clone())
                .ok_or(Ablehnung::Startdatei)?,
        )
    } else {
        None
    };
    Ok(Ziel {
        kanal,
        ordner,
        deflate: werte.is_none_or(|w| w.deflate),
    })
}

/// The channel of the window under Windows: [`KANAL_WINDOWS_VORSILBE`] and the first 16 hex digits (lower case) of the sha256
/// of `sid_text`, the SID exactly as `winsys::Sid::text` gives it (`S-1-5-21-…`, ASCII, without a line end, not lowered).
/// The name comes from `peerkanal::kanal::fenster_windows`, the one source of the channel for the window and for the writer of
/// the start file. Under Windows it equals `peerkanal::kanal::fenster`; this form is the Windows one on every system, so that
/// [`ziel_mit`] and the check values run everywhere with a stand-in system.
#[must_use]
pub fn kanal_windows(sid_text: &str) -> String {
    peerkanal::kanal::fenster_windows(sid_text)
}

/// The effective uid from the text of `/proc/self/status`: the second number of the line `Uid:` (real, effective, saved,
/// file system).
#[cfg_attr(not(unix), allow(dead_code))]
fn euid_aus_status(text: &str) -> Option<u32> {
    let zeile = text.lines().find(|z| z.starts_with("Uid:"))?;
    zeile.split_whitespace().nth(2)?.parse().ok()
}

/// The effective uid of this process, measured by the kernel: under Linux from `/proc/self/status`. Other Unix systems have no
/// way without `unsafe` or a new package in this crate yet; there it is `None` (fail closed).
#[cfg(unix)]
fn eigene_uid() -> Option<u32> {
    if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .as_deref()
            .and_then(euid_aus_status)
    } else {
        None
    }
}

/// The identity the window expects of the server: its own account (DI-L11 point 3). Unix the effective uid, Windows the
/// `TokenUser` SID of the own token (`peerkanal::eigene_sid`).
///
/// # Errors
/// [`Ablehnung::EigeneKennung`] when it cannot be measured.
pub fn eigene_kennung() -> Result<Erwartet, Ablehnung> {
    #[cfg(unix)]
    {
        eigene_uid()
            .map(|uid| Erwartet::Unix { uid })
            .ok_or(Ablehnung::EigeneKennung)
    }
    #[cfg(not(unix))]
    {
        peerkanal::eigene_sid()
            .map(|sid| Erwartet::Windows { sid })
            .map_err(|_| Ablehnung::EigeneKennung)
    }
}

/// Unix: the socket folder is an own folder with mode exactly 0700 and no link (DI2 points 1 to 3). The window never creates
/// it. A missing folder means that no service runs.
///
/// # Errors
/// [`Ablehnung::NichtErreichbar`] for a missing folder, [`Ablehnung::OrdnerRechte`] for every other finding.
#[cfg(unix)]
pub fn ordner_pruefen(ordner: &Path, uid: u32) -> Result<(), Ablehnung> {
    use std::os::unix::fs::MetadataExt;
    let m = match std::fs::symlink_metadata(ordner) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Err(Ablehnung::NichtErreichbar),
        Err(_) => return Err(Ablehnung::OrdnerRechte),
    };
    if !m.file_type().is_dir() || m.uid() != uid || m.mode() & 0o7777 != 0o700 {
        return Err(Ablehnung::OrdnerRechte);
    }
    Ok(())
}

/// The target for the own account `eigen`: the channel by the rule of the system, the start file and under Unix the check of
/// the socket folder. Under Unix the start file is `startdatei`, without it [`STARTDATEI_VORGABE`]; under Windows `startdatei`,
/// without it the file of [`startdatei_windows`].
///
/// # Errors
/// Every [`Ablehnung`] of [`startwerte`], [`pruefen`], [`startdatei_windows`] and the check of the folder.
pub fn ziel(startdatei: Option<&Path>, eigen: &Erwartet) -> Result<Ziel, Ablehnung> {
    ziel_mit(startdatei, eigen, &Echt)
}

/// [`ziel`] with the system `sys` for Windows (the seam of the tests). Under Windows the SID of the folder and of the channel is
/// `winsys::Sid::text` of the own token, the same function the package uses for the folder, the channel and `kern.json`; it must
/// be the SID that `eigen` expects of the server.
///
/// # Errors
/// As [`ziel`]; [`Ablehnung::EigeneKennung`] when the SID of `sys` cannot be read or is not the one of `eigen`.
pub fn ziel_mit<S: WindowsSystem>(
    startdatei: Option<&Path>,
    eigen: &Erwartet,
    sys: &S,
) -> Result<Ziel, Ablehnung> {
    match eigen {
        Erwartet::Unix { .. } => {
            let pfad = startdatei.unwrap_or(Path::new(STARTDATEI_VORGABE));
            let werte = startwerte(&datei_lesen(pfad)?)?;
            let z = pruefen(KANAL_UNIX.to_owned(), Some(&werte), true)?;
            #[cfg(unix)]
            if let (Some(o), Erwartet::Unix { uid }) = (&z.ordner, eigen) {
                ordner_pruefen(o, *uid)?;
            }
            Ok(z)
        }
        Erwartet::Windows { sid } => {
            let eigene = sys.eigene_sid().map_err(|_| Ablehnung::EigeneKennung)?;
            let text = eigene.text();
            if text != sid.als_str() {
                return Err(Ablehnung::EigeneKennung);
            }
            let daten = match startdatei {
                Some(p) => datei_lesen(p)?,
                None => startdatei_windows(sys, &eigene)?,
            };
            pruefen(kanal_windows(&text), Some(&startwerte(&daten)?), false)
        }
    }
}

/// Connects to `ziel` and checks the server against `erwartet` before any byte (DI-L11 point 3). The seam of the tests: they
/// name another identity than the own one.
///
/// # Errors
/// The [`Ablehnung`] of the code of `peerkanal` ([`Ablehnung::aus_code`]); then no frame went out.
pub fn verbinden(ziel: &Ziel, erwartet: Erwartet) -> Result<Lokal, Ablehnung> {
    let name = Kanalname::neu(&ziel.kanal).map_err(|_| Ablehnung::Startdatei)?;
    let vorgabe = ClientVorgabe {
        name,
        erwartet,
        frist: FRIST,
        unix_ordner: ziel.ordner.clone(),
    };
    let verbindung = peerkanal::verbinden(&vorgabe).map_err(|f| Ablehnung::aus_code(f.code))?;
    Ok(Lokal::starten(verbindung, ziel.deflate))
}

/// The local path of a real start: own identity, target, connection.
///
/// # Errors
/// Every [`Ablehnung`]; then no frame went out.
pub fn oeffnen(startdatei: Option<&Path>) -> Result<Lokal, Ablehnung> {
    let eigen = eigene_kennung()?;
    let z = ziel(startdatei, &eigen)?;
    verbinden(&z, eigen)
}

/// A frame of the contract `dienst`: `[n: u32 big endian][art][payload]`, `n` counting the kind and the payload.
#[must_use]
pub fn rahmen(art: u8, nutz: &[u8]) -> Vec<u8> {
    let n = u32::try_from(nutz.len() + 1).unwrap_or(u32::MAX);
    let mut aus = Vec::with_capacity(nutz.len() + 5);
    aus.extend_from_slice(&n.to_be_bytes());
    aus.push(art);
    aus.extend_from_slice(nutz);
    aus
}

/// Wakes the window when frames came: the context of egui, set once the window exists.
#[derive(Clone, Default)]
pub struct Wecker(Arc<Mutex<Option<egui::Context>>>);

impl Wecker {
    /// Sets the context to wake.
    pub fn setzen(&self, ctx: egui::Context) {
        if let Ok(mut g) = self.0.lock() {
            *g = Some(ctx);
        }
    }

    fn wecken(&self) {
        if let Ok(g) = self.0.lock()
            && let Some(ctx) = g.as_ref()
        {
            ctx.request_repaint();
        }
    }
}

/// The path to the service over the local channel, behind [`Weg`].
pub struct Lokal {
    raus: Sender<Vec<u8>>,
    rein: Receiver<Rahmen>,
    zu: bool,
    deflate: bool,
    wecker: Wecker,
}

impl Lokal {
    /// Starts the thread of the connection.
    fn starten(verbindung: Verbindung, deflate: bool) -> Self {
        let (raus, raus_ende) = mpsc::channel::<Vec<u8>>();
        let (rein_anfang, rein) = mpsc::channel::<Rahmen>();
        let wecker = Wecker::default();
        let w = wecker.clone();
        std::thread::spawn(move || pumpe(verbindung, &raus_ende, &rein_anfang, &w));
        Self {
            raus,
            rein,
            zu: false,
            deflate,
            wecker,
        }
    }

    /// The waker of this path, for the context of the window.
    #[must_use]
    pub fn wecker(&self) -> Wecker {
        self.wecker.clone()
    }
}

/// The thread of one connection: writes the frames of the window, reads the frames of the service, until one side ends. A
/// frame the splitter refuses ends the connection, as in the browser view.
fn pumpe(mut v: Verbindung, raus: &Receiver<Vec<u8>>, rein: &Sender<Rahmen>, wecker: &Wecker) {
    v.lesefrist(Some(TAKT));
    let mut zerleger = Zerleger::default();
    let mut puffer = vec![0u8; 65_536];
    'leben: loop {
        loop {
            match raus.try_recv() {
                Ok(daten) => {
                    if v.write_all(&daten).is_err() {
                        break 'leben;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'leben,
            }
        }
        match v.read(&mut puffer) {
            Ok(0) => break,
            Ok(n) => {
                let Ok(stuecke) = zerleger.nimm(&puffer[..n]) else {
                    break;
                };
                for (art, nutz) in stuecke {
                    if rein.send(Rahmen { art, nutz }).is_err() {
                        break 'leben;
                    }
                }
                wecker.wecken();
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(_) => break,
        }
    }
    wecker.wecken();
}

impl Weg for Lokal {
    fn senden(&mut self, ereignis: &Value) {
        if let Ok(nutz) = serde_json::to_vec(ereignis) {
            let _ = self.raus.send(rahmen(ART_EREIGNIS, &nutz));
        }
    }

    fn abholen(&mut self) -> Vec<Rahmen> {
        let mut aus = Vec::new();
        loop {
            match self.rein.try_recv() {
                Ok(r) => aus.push(r),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.zu = true;
                    break;
                }
            }
        }
        aus
    }

    fn offen(&self) -> bool {
        !self.zu
    }

    fn geschlossen(&self) -> Luecken {
        Luecken::KEINE.mit(LUECKE_LOKAL)
    }

    fn ist_attrappe(&self) -> bool {
        false
    }

    fn deflate(&self) -> bool {
        self.deflate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The check value of the rule (16.12.2026): the SID as `ConvertSidToStringSidW` gives it.
    #[test]
    fn der_kanal_unter_windows_folgt_dem_pruefwert() {
        assert_eq!(
            kanal_windows("S-1-5-21-1-2-3-1001"),
            "werkbank-fenster-c169ebe52e9c0ba4"
        );
        let k = kanal_windows("S-1-5-21-1-2-3-1001");
        assert!(Kanalname::neu(&k).is_ok(), "{k}");
    }

    /// Counter-check: the channel hashes the text unchanged. The lowered form (the form of the person, `sid-s-1-5-21-1-2-3-1001`)
    /// gives another channel.
    #[test]
    fn der_kanal_nimmt_die_sid_nicht_klein() {
        assert_eq!(
            kanal_windows("s-1-5-21-1-2-3-1001"),
            "werkbank-fenster-79c67058300cd878"
        );
        assert_ne!(
            kanal_windows("s-1-5-21-1-2-3-1001"),
            kanal_windows("S-1-5-21-1-2-3-1001")
        );
        assert_eq!(
            format!("sid-{}", "S-1-5-21-1-2-3-1001".to_ascii_lowercase()),
            "sid-s-1-5-21-1-2-3-1001"
        );
    }

    #[test]
    fn die_effektive_uid_ist_die_zweite_zahl() {
        let text = "Name:\tx\nUmask:\t0022\nUid:\t1000\t1001\t1002\t1003\nGid:\t5\t5\t5\t5\n";
        assert_eq!(euid_aus_status(text), Some(1001));
        assert_eq!(euid_aus_status("Uid:\t1000\n"), None);
        assert_eq!(euid_aus_status("Gid:\t1 2 3 4\n"), None);
        assert_eq!(euid_aus_status("Uid:\t1000\tx\t1\t1\n"), None);
    }

    #[test]
    fn die_startdatei_gibt_ordner_kanal_und_deflate() {
        let w = startwerte(
            br#"{"socket":{"ordner":"/run/user/1000/werkbank","name":"dienst.sock"},"lokal":{"kanal":"fenster"},"deflate":false}"#,
        )
        .expect("form");
        assert_eq!(w.ordner, Some(PathBuf::from("/run/user/1000/werkbank")));
        assert_eq!(w.kanal.as_deref(), Some("fenster"));
        assert!(!w.deflate);
        let ohne = startwerte(br#"{"socket":{"ordner":"/x"}}"#).expect("form");
        assert_eq!(ohne.kanal, None);
        assert!(ohne.deflate, "deflate defaults to true");
        for falsch in [
            "[]",
            "kein json",
            r#"{"socket":"/x"}"#,
            r#"{"socket":{"ordner":1}}"#,
            r#"{"lokal":"fenster"}"#,
            r#"{"lokal":{"kanal":7}}"#,
            r#"{"deflate":"ja"}"#,
        ] {
            assert_eq!(
                startwerte(falsch.as_bytes()),
                Err(Ablehnung::Startdatei),
                "{falsch}"
            );
        }
        let gross = vec![b' '; 65_537];
        assert_eq!(startwerte(&gross), Err(Ablehnung::Startdatei));
    }

    /// The channel of the start file must be the own one; without `lokal` there is no local path (no frame goes out).
    #[test]
    fn ein_anderer_kanal_oder_kein_lokal_wird_gemeldet() {
        let mit = |kanal: Option<&str>| Startwerte {
            ordner: Some(PathBuf::from("/o")),
            kanal: kanal.map(str::to_owned),
            deflate: true,
        };
        assert_eq!(
            pruefen("fenster".into(), Some(&mit(Some("anders"))), true),
            Err(Ablehnung::KanalAbweichend)
        );
        assert_eq!(
            pruefen("fenster".into(), Some(&mit(None)), true),
            Err(Ablehnung::OhneLokal)
        );
        assert_eq!(
            pruefen("fenster".into(), None, true),
            Err(Ablehnung::Startdatei)
        );
        let z = pruefen("fenster".into(), Some(&mit(Some("fenster"))), true).expect("ziel");
        assert_eq!(z.ordner, Some(PathBuf::from("/o")));
        // Windows: no folder, the start file is optional, deflate defaults to true
        let w = pruefen("werkbank-fenster-c169ebe52e9c0ba4".into(), None, false).expect("ziel");
        assert_eq!(w.ordner, None);
        assert!(w.deflate);
        assert_eq!(
            pruefen(
                "werkbank-fenster-c169ebe52e9c0ba4".into(),
                Some(&mit(Some("fenster"))),
                false
            ),
            Err(Ablehnung::KanalAbweichend)
        );
    }

    /// Every refusal is one ASCII line with its code; the codes are distinct; refusals of a check end with 77.
    #[test]
    fn jede_ablehnung_hat_code_satz_und_exitcode() {
        let alle = [
            Ablehnung::Startdatei,
            Ablehnung::OhneLokal,
            Ablehnung::StartdateiRechte,
            Ablehnung::KanalAbweichend,
            Ablehnung::EigeneKennung,
            Ablehnung::OrdnerRechte,
            Ablehnung::NichtErreichbar,
            Ablehnung::Abgewiesen,
            Ablehnung::ZugriffVerweigert,
            Ablehnung::ServerUnmessbar,
            Ablehnung::FalscherServer,
        ];
        let mut codes: Vec<&str> = alle.iter().map(|a| a.code()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), alle.len());
        for a in alle {
            let z = a.zeile();
            assert!(z.starts_with("werkbank-fenster: "), "{z}");
            assert!(z.ends_with(&format!("(Code {})", a.code())), "{z}");
            assert!(z.is_ascii() && !z.contains('\n'), "{z}");
        }
        assert_eq!(Ablehnung::FalscherServer.exit(), 77);
        assert_eq!(Ablehnung::ServerUnmessbar.exit(), 77);
        assert_eq!(Ablehnung::KanalAbweichend.exit(), 77);
        assert_eq!(Ablehnung::NichtErreichbar.exit(), 75);
        assert_eq!(Ablehnung::Startdatei.exit(), 2);
        assert_eq!(Ablehnung::OhneLokal.exit(), 2);
        assert_eq!(Ablehnung::StartdateiRechte.exit(), 77);
        assert_eq!(
            Ablehnung::NichtErreichbar.satz(),
            "Der Dienst laeuft nicht. Melde dich ab und wieder an."
        );
        assert_eq!(
            Ablehnung::aus_code(Code::FalscherServer),
            Ablehnung::FalscherServer
        );
        assert_eq!(
            Ablehnung::aus_code(Code::NichtErreichbar),
            Ablehnung::NichtErreichbar
        );
        assert_eq!(Ablehnung::aus_code(Code::Io), Ablehnung::NichtErreichbar);
    }

    #[test]
    fn ein_rahmen_hat_laenge_art_und_nutzlast() {
        assert_eq!(rahmen(1, b"{}"), vec![0, 0, 0, 3, 1, b'{', b'}']);
    }

    /// The start file of the service under Windows, through a system of the test ([`WindowsSystem`]); these tests run on every
    /// system, like the tests of `lauf` with their own `WinSystem`.
    mod windows_datei {
        use super::super::*;
        use std::cell::RefCell;

        const SID: &str = "S-1-5-21-1-2-3-1001";
        const KANAL: &str = "werkbank-fenster-c169ebe52e9c0ba4";

        /// A system of the test: its answers and the place it was asked for.
        struct System {
            programmdaten: Result<PathBuf, winsys::Fehler>,
            sid: Result<winsys::Sid, winsys::Fehler>,
            antwort: Result<(Vec<u8>, winsys::Deskriptor), winsys::Fehler>,
            gefragt: RefCell<Option<OrtWindows>>,
        }

        impl WindowsSystem for System {
            fn programmdaten(&self) -> Result<PathBuf, winsys::Fehler> {
                self.programmdaten.clone()
            }

            fn eigene_sid(&self) -> Result<winsys::Sid, winsys::Fehler> {
                self.sid.clone()
            }

            fn lesen(
                &self,
                ort: &OrtWindows,
                _leser: &winsys::Sid,
                _max: u64,
            ) -> Result<(Vec<u8>, winsys::Deskriptor), winsys::Fehler> {
                *self.gefragt.borrow_mut() = Some(ort.clone());
                self.antwort.clone()
            }
        }

        fn person() -> winsys::Sid {
            winsys::Sid::aus_text(SID).expect("sid")
        }

        fn eintrag(maske: u32, sid: winsys::Sid) -> winsys::Ace {
            winsys::Ace {
                erlaubt: true,
                verboten: false,
                flags: 0,
                maske,
                sid,
            }
        }

        /// The list as the package writes it: `O:BA`, protected, `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`.
        fn gut() -> winsys::Deskriptor {
            winsys::Deskriptor {
                besitzer: winsys::Sid::administratoren(),
                geschuetzt: true,
                eintraege: vec![
                    eintrag(0x001F_01FF, winsys::Sid::administratoren()),
                    eintrag(0x001F_01FF, winsys::Sid::system()),
                    eintrag(0x0012_0089, person()),
                ],
            }
        }

        fn kern(kanal: &str) -> Vec<u8> {
            format!(r#"{{"socket":{{"ordner":"C:\\x","name":"dienst.sock"}},"lokal":{{"kanal":"{kanal}"}},"deflate":false}}"#)
                .into_bytes()
        }

        fn system(antwort: Result<(Vec<u8>, winsys::Deskriptor), winsys::Fehler>) -> System {
            System {
                programmdaten: Ok(PathBuf::from(r"C:\ProgramData")),
                sid: Ok(person()),
                antwort,
                gefragt: RefCell::new(None),
            }
        }

        fn eigen() -> Erwartet {
            Erwartet::Windows {
                sid: peerkanal::Sid::neu(SID).expect("sid"),
            }
        }

        #[test]
        fn der_ort_ist_der_ordner_der_person() {
            let o = OrtWindows::neu(r"C:\ProgramData\", SID).expect("ort");
            assert_eq!(o.ebene, r"C:\ProgramData\agent-workbench");
            assert_eq!(
                o.ordner,
                r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001"
            );
            assert_eq!(
                o.datei,
                r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001\kern.json"
            );
            assert_eq!(OrtWindows::neu(r"C:\ProgramData", SID), Some(o));
            for falsch in [
                "s-1-5-21-1-2-3-1001",
                "S-",
                "S-1-5-21-1-2-3-1001\\..",
                "sid-s-1-5-21-1-2-3-1001",
            ] {
                assert_eq!(OrtWindows::neu(r"C:\ProgramData", falsch), None, "{falsch}");
            }
            assert_eq!(OrtWindows::neu(r"\", SID), None);
        }

        /// A good file: the channel of the own SID, `deflate` from the file, the file of the own SID was asked for.
        #[test]
        fn eine_gute_datei_gibt_kanal_und_deflate() {
            let sys = system(Ok((kern(KANAL), gut())));
            let z = ziel_mit(None, &eigen(), &sys).expect("ziel");
            assert_eq!(z.kanal, KANAL);
            assert_eq!(z.ordner, None);
            assert!(!z.deflate);
            assert_eq!(
                sys.gefragt.borrow().as_ref().map(|o| o.datei.clone()),
                Some(
                    r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001\kern.json".to_owned()
                )
            );
            assert!(liste_genau(&gut(), &person()));
            // without the key `deflate` the default of the contract `dienst` holds
            let sys = system(Ok((
                format!(r#"{{"lokal":{{"kanal":"{KANAL}"}}}}"#).into_bytes(),
                gut(),
            )));
            assert!(ziel_mit(None, &eigen(), &sys).expect("ziel").deflate);
        }

        /// A file with another owner or another list is refused with `lokal.startdatei_rechte` (77); the good list passes
        /// (counter-check in the test before).
        #[test]
        fn eine_datei_mit_falschem_besitzer_oder_liste_wird_abgelehnt() {
            let mut falsch = Vec::new();
            let mut d = gut();
            d.besitzer = person();
            falsch.push(("besitzer person", d));
            let mut d = gut();
            d.geschuetzt = false;
            falsch.push(("nicht geschuetzt", d));
            let mut d = gut();
            d.eintraege[2].maske = 0x001F_01FF;
            falsch.push(("person schreibt", d));
            let mut d = gut();
            d.eintraege[2].flags = 0x10;
            falsch.push(("geerbt", d));
            let mut d = gut();
            d.eintraege.pop();
            falsch.push(("ohne person", d));
            let mut d = gut();
            d.eintraege[1] = eintrag(0x0012_0089, winsys::Sid::aus_text("S-1-1-0").expect("sid"));
            falsch.push(("jeder statt SYSTEM", d));
            let mut d = gut();
            d.eintraege.push(winsys::Ace {
                erlaubt: false,
                verboten: true,
                flags: 0,
                maske: 0x0002_0000,
                sid: person(),
            });
            falsch.push(("vierter eintrag", d));
            for (fall, d) in falsch {
                assert!(!liste_genau(&d, &person()), "{fall}");
                let sys = system(Ok((kern(KANAL), d)));
                assert_eq!(
                    ziel_mit(None, &eigen(), &sys),
                    Err(Ablehnung::StartdateiRechte),
                    "{fall}"
                );
            }
            for f in [
                winsys::Fehler::Fremd,
                winsys::Fehler::Offen,
                winsys::Fehler::Umgelenkt,
                winsys::Fehler::Volume,
                winsys::Fehler::Art,
            ] {
                let sys = system(Err(f));
                assert_eq!(
                    ziel_mit(None, &eigen(), &sys),
                    Err(Ablehnung::StartdateiRechte),
                    "{f:?}"
                );
            }
            assert_eq!(Ablehnung::StartdateiRechte.exit(), 77);
        }

        /// A missing file (or folder above it) is `lokal.fehlt` (2): without the file the service did not run. Another error of
        /// the system is `lokal.startdatei` (2), and so is a missing folder `%ProgramData%`.
        #[test]
        fn eine_fehlende_datei_endet_mit_lokal_fehlt() {
            let sys = system(Err(winsys::Fehler::Fehlt));
            assert_eq!(ziel_mit(None, &eigen(), &sys), Err(Ablehnung::OhneLokal));
            assert_eq!(Ablehnung::OhneLokal.exit(), 2);
            let sys = system(Err(winsys::Fehler::Os(5)));
            assert_eq!(ziel_mit(None, &eigen(), &sys), Err(Ablehnung::Startdatei));
            let mut sys = system(Ok((kern(KANAL), gut())));
            sys.programmdaten = Err(winsys::Fehler::Os(2));
            assert_eq!(ziel_mit(None, &eigen(), &sys), Err(Ablehnung::Startdatei));
            assert!(
                sys.gefragt.borrow().is_none(),
                "no file is opened without the folder"
            );
        }

        /// Another channel in the file (here the one of the lowered SID) is `lokal.kanal_abweichend`; a file without `lokal` is
        /// `lokal.fehlt`; a file over the limit `lokal.startdatei`.
        #[test]
        fn ein_anderer_kanal_wird_abgelehnt() {
            let sys = system(Ok((kern("werkbank-fenster-79c67058300cd878"), gut())));
            assert_eq!(
                ziel_mit(None, &eigen(), &sys),
                Err(Ablehnung::KanalAbweichend)
            );
            let sys = system(Ok((br#"{"deflate":true}"#.to_vec(), gut())));
            assert_eq!(ziel_mit(None, &eigen(), &sys), Err(Ablehnung::OhneLokal));
            let sys = system(Ok((vec![b' '; 65_537], gut())));
            assert_eq!(ziel_mit(None, &eigen(), &sys), Err(Ablehnung::Startdatei));
        }

        /// The SID of the token (`winsys`) must be the one the window expects of the server (`peerkanal`); otherwise and without a
        /// SID nothing is opened.
        #[test]
        fn die_sid_des_tokens_ist_die_erwartete() {
            let mut sys = system(Ok((kern(KANAL), gut())));
            sys.sid = Ok(winsys::Sid::aus_text("S-1-5-21-1-2-3-1002").expect("sid"));
            assert_eq!(
                ziel_mit(None, &eigen(), &sys),
                Err(Ablehnung::EigeneKennung)
            );
            sys.sid = Err(winsys::Fehler::Os(5));
            assert_eq!(
                ziel_mit(None, &eigen(), &sys),
                Err(Ablehnung::EigeneKennung)
            );
            assert!(sys.gefragt.borrow().is_none());
        }

        /// Outside Windows the system itself refuses every call: the Windows path ends fail closed.
        #[cfg(not(windows))]
        #[test]
        fn ausserhalb_von_windows_lehnt_das_system_ab() {
            assert_eq!(ziel(None, &eigen()), Err(Ablehnung::EigeneKennung));
            assert_eq!(
                startdatei_windows(&Echt, &person()),
                Err(Ablehnung::Startdatei)
            );
        }
    }

    /// The tests with a socket (Linux and macOS): a server of `peerkanal` in a folder 0700 of the test.
    #[cfg(unix)]
    mod kanal {
        use super::super::*;
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        use std::os::unix::net::UnixListener;
        use std::time::Instant;

        use peerkanal::{Annahme, Erlaubnis, Server, ServerVorgabe, SocketModus, UnixOrt};

        /// A folder 0700 of the test below the temporary folder of the system, never in the work tree; removed at the end.
        struct Ordner(PathBuf);

        impl Ordner {
            fn neu(name: &str) -> Self {
                let basis = std::env::temp_dir().canonicalize().expect("tmp");
                let baum = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .canonicalize()
                    .expect("tree");
                assert!(
                    !basis.starts_with(&baum),
                    "the temporary folder lies in the work tree: {}",
                    basis.display()
                );
                let p = basis.join(format!("wbf{}{name}", std::process::id()));
                let _ = std::fs::remove_dir_all(&p);
                std::fs::create_dir(&p).expect("dir");
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700))
                    .expect("chmod");
                Self(p)
            }

            /// The owner of the folder: the effective uid of the test.
            fn uid(&self) -> u32 {
                std::fs::metadata(&self.0).expect("meta").uid()
            }

            fn ziel(&self) -> Ziel {
                Ziel {
                    kanal: KANAL_UNIX.to_owned(),
                    ordner: Some(self.0.clone()),
                    deflate: false,
                }
            }
        }

        impl Drop for Ordner {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn server(o: &Ordner) -> Server {
            let mut v = ServerVorgabe::neu(
                Kanalname::neu(KANAL_UNIX).expect("name"),
                vec![Erlaubnis::Unix {
                    uid: o.uid(),
                    gid: None,
                }],
                2,
            );
            v.unix = Some(UnixOrt {
                ordner: o.0.clone(),
                modus: SocketModus::M0600,
            });
            v.hallo_frist = Duration::from_millis(500);
            Server::anlegen(v).expect("server")
        }

        /// Another uid than the own one: the seam for a server of another account, which one account cannot make.
        fn fremde_uid(uid: u32) -> u32 {
            if uid == 0 { 1 } else { uid - 1 }
        }

        fn fremd(uid: u32) -> Erwartet {
            Erwartet::Unix {
                uid: fremde_uid(uid),
            }
        }

        /// The own server: the connection stands, the first message of the service arrives, and the first event of the window
        /// reaches the service as a frame of kind 1.
        #[test]
        fn der_eigene_server_verbindet_und_die_erste_nachricht_kommt_an() {
            let o = Ordner::neu("eigen");
            let s = server(&o);
            let gegenseite = std::thread::spawn(move || {
                let Ok(Annahme::Vorlaeufig(vl)) = s.annehmen() else {
                    panic!("refused");
                };
                let mut verb = vl.bestaetigen().expect("hello");
                verb.write_all(&rahmen(6, br#"{"art":"Ereignisliste","arten":[]}"#))
                    .expect("write");
                let mut kopf = [0u8; 4];
                verb.read_exact(&mut kopf).expect("head");
                let n = usize::try_from(u32::from_be_bytes(kopf)).expect("n");
                let mut rest = vec![0u8; n];
                verb.read_exact(&mut rest).expect("frame");
                rest
            });
            let mut weg = verbinden(&o.ziel(), Erwartet::Unix { uid: o.uid() }).expect("connect");
            assert!(weg.offen());
            assert!(!weg.ist_attrappe());
            weg.senden(&serde_json::json!({"art": "Abo", "sitzung": "s-1"}));
            let ende = Instant::now() + Duration::from_secs(5);
            let mut erste = Vec::new();
            while erste.is_empty() && Instant::now() < ende {
                erste = weg.abholen();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(
                erste,
                vec![Rahmen {
                    art: 6,
                    nutz: br#"{"art":"Ereignisliste","arten":[]}"#.to_vec()
                }]
            );
            let empfangen = gegenseite.join().expect("server");
            assert_eq!(empfangen[0], ART_EREIGNIS);
            let ereignis: Value = serde_json::from_slice(&empfangen[1..]).expect("json");
            assert_eq!(ereignis["art"], "Abo");
        }

        /// A server of another identity under the same name is refused: `lokal.falscher_server`, exit code 77, and the server
        /// gets no byte at all (it sees only the end, `pk.hallo_fehlt`). Counter-check: the own server above connects.
        #[test]
        fn ein_server_mit_anderer_kennung_wird_ohne_rahmen_abgelehnt() {
            let o = Ordner::neu("fremd");
            let s = server(&o);
            let gegenseite = std::thread::spawn(move || match s.annehmen() {
                Ok(Annahme::Abgewiesen(e)) => e.grund.als_text(),
                _ => "angenommen".to_owned(),
            });
            let r = verbinden(&o.ziel(), fremd(o.uid()));
            assert_eq!(r.err(), Some(Ablehnung::FalscherServer));
            assert_eq!(Ablehnung::FalscherServer.exit(), EXIT_ABGELEHNT);
            assert_eq!(gegenseite.join().expect("server"), "pk.hallo_fehlt");
        }

        /// The name is taken by another server (a plain listener, not the service) of another identity: no connection, no byte
        /// to it, and the line with its code.
        #[test]
        fn ein_vorbelegter_name_bekommt_kein_byte() {
            let o = Ordner::neu("belegt");
            let hoerer = UnixListener::bind(o.0.join("fenster.sock")).expect("bind");
            let gegenseite = std::thread::spawn(move || {
                let (mut strom, _) = hoerer.accept().expect("accept");
                // macOS answers the time limit with EINVAL once the other side has closed the connection (the window may give up
                // before this thread sets it). Then the read below ends at once and still sees every byte that was sent.
                match strom.set_read_timeout(Some(Duration::from_secs(5))) {
                    Ok(()) => {}
                    Err(e) if e.kind() == ErrorKind::InvalidInput => {}
                    Err(e) => panic!("timeout: {e:?}"),
                }
                let mut alles = Vec::new();
                let _ = strom.read_to_end(&mut alles);
                alles
            });
            let r = verbinden(&o.ziel(), fremd(o.uid()));
            let a = r.err().expect("refused");
            assert_eq!(a, Ablehnung::FalscherServer);
            assert!(a.zeile().contains("(Code lokal.falscher_server)"));
            assert_eq!(gegenseite.join().expect("listener"), Vec::<u8>::new());
        }

        /// No server: one line, no crash. Missing socket and missing folder both say that the service does not run.
        #[test]
        fn ohne_server_kommt_eine_meldung() {
            let o = Ordner::neu("leer");
            let r = verbinden(&o.ziel(), Erwartet::Unix { uid: o.uid() });
            assert_eq!(r.err(), Some(Ablehnung::NichtErreichbar));
            assert_eq!(
                ordner_pruefen(&o.0.join("fehlt"), o.uid()),
                Err(Ablehnung::NichtErreichbar)
            );
            assert_eq!(ordner_pruefen(&o.0, o.uid()), Ok(()));
        }

        /// The folder: only an own folder 0700 without a link; the window changes nothing at it.
        #[test]
        fn der_ordner_muss_eigen_und_0700_sein() {
            let o = Ordner::neu("rechte");
            assert_eq!(
                ordner_pruefen(&o.0, fremde_uid(o.uid())),
                Err(Ablehnung::OrdnerRechte)
            );
            let link = o.0.join("link");
            std::os::unix::fs::symlink(&o.0, &link).expect("link");
            assert_eq!(ordner_pruefen(&link, o.uid()), Err(Ablehnung::OrdnerRechte));
            let offen = o.0.join("offen");
            std::fs::create_dir(&offen).expect("dir");
            std::fs::set_permissions(&offen, std::fs::Permissions::from_mode(0o755))
                .expect("chmod");
            assert_eq!(
                ordner_pruefen(&offen, o.uid()),
                Err(Ablehnung::OrdnerRechte)
            );
            assert_eq!(
                std::fs::metadata(&offen).expect("meta").mode() & 0o7777,
                0o755
            );
        }

        /// The start file in a test folder: `ziel` reads it, takes `socket.ordner` and checks the folder.
        #[test]
        fn ziel_liest_die_startdatei_und_prueft_den_ordner() {
            let o = Ordner::neu("start");
            let datei = o.0.join("kern.json");
            let text = format!(
                r#"{{"socket":{{"ordner":"{}","name":"dienst.sock"}},"lokal":{{"kanal":"fenster"}}}}"#,
                o.0.display()
            );
            std::fs::write(&datei, text).expect("write");
            let z = ziel(Some(&datei), &Erwartet::Unix { uid: o.uid() }).expect("ziel");
            assert_eq!(z.ordner.as_deref(), Some(o.0.as_path()));
            assert!(z.deflate);
            assert_eq!(
                ziel(
                    Some(&o.0.join("fehlt.json")),
                    &Erwartet::Unix { uid: o.uid() }
                ),
                Err(Ablehnung::Startdatei)
            );
        }
    }

    /// The tests with a pipe (Windows, in the VM): a server of `peerkanal` under the own SID.
    #[cfg(windows)]
    mod pipe {
        use super::super::*;
        use peerkanal::{Annahme, Erlaubnis, Server, ServerVorgabe, Sid};

        fn ziel(name: &str) -> Ziel {
            Ziel {
                kanal: format!("wbf-test-{}-{name}", std::process::id()),
                ordner: None,
                deflate: false,
            }
        }

        fn server(z: &Ziel, sid: &Sid) -> Server {
            let mut v = ServerVorgabe::neu(
                Kanalname::neu(&z.kanal).expect("name"),
                vec![Erlaubnis::Windows {
                    sid: sid.clone(),
                    appcontainer_sid: None,
                }],
                2,
            );
            v.hallo_frist = Duration::from_millis(500);
            Server::anlegen(v).expect("server")
        }

        /// The own server connects and the first message arrives; another expected SID (the seam) is refused without a byte.
        #[test]
        fn eigener_und_fremder_server_unter_windows() {
            let sid = peerkanal::eigene_sid().expect("sid");
            let z = ziel("eigen");
            let s = server(&z, &sid);
            let gegenseite = std::thread::spawn(move || {
                let Ok(Annahme::Vorlaeufig(vl)) = s.annehmen() else {
                    panic!("refused");
                };
                let mut verb = vl.bestaetigen().expect("hello");
                verb.write_all(&rahmen(6, br#"{"art":"Ereignisliste"}"#))
                    .expect("write");
                std::thread::sleep(Duration::from_millis(500));
            });
            let mut weg = verbinden(&z, Erwartet::Windows { sid: sid.clone() }).expect("connect");
            let ende = std::time::Instant::now() + Duration::from_secs(5);
            let mut erste = Vec::new();
            while erste.is_empty() && std::time::Instant::now() < ende {
                erste = weg.abholen();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(erste.first().map(|r| r.art), Some(6));
            gegenseite.join().expect("server");

            let z2 = ziel("fremd");
            let s2 = server(&z2, &sid);
            let gegenseite =
                std::thread::spawn(move || matches!(s2.annehmen(), Ok(Annahme::Vorlaeufig(_))));
            let anders = Sid::dienst("werkbank-fenster-test").expect("sid");
            assert_eq!(
                verbinden(&z2, Erwartet::Windows { sid: anders }).err(),
                Some(Ablehnung::FalscherServer)
            );
            assert!(!gegenseite.join().expect("server"));
        }

        /// The channel of the real start is built from the own SID by the rule; the SID of `winsys` is the one of `peerkanal`.
        #[test]
        fn der_kanal_kommt_aus_der_eigenen_sid() {
            let sid = peerkanal::eigene_sid().expect("sid");
            assert_eq!(Echt.eigene_sid().expect("winsys sid").text(), sid.als_str());
            assert!(Echt.programmdaten().is_ok());
            let datei =
                std::env::temp_dir().join(format!("wbf-test-{}-kern.json", std::process::id()));
            let text = format!(
                r#"{{"lokal":{{"kanal":"{}"}}}}"#,
                kanal_windows(sid.als_str())
            );
            std::fs::write(&datei, text).expect("write");
            let z = super::super::ziel(Some(&datei), &Erwartet::Windows { sid: sid.clone() });
            let _ = std::fs::remove_file(&datei);
            let z = z.expect("ziel");
            assert_eq!(z.kanal, kanal_windows(sid.als_str()));
            assert_eq!(z.ordner, None);
            assert!(z.deflate);
        }

        /// The real checks of `winsys` on a folder of the test below the temporary folder: a level that is missing is
        /// `lokal.fehlt`; a level, folder and file of the own account (not of the administrators) are `lokal.startdatei_rechte`.
        #[test]
        fn die_startdatei_im_temporaeren_ordner_wird_echt_geprueft() {
            struct ImTemp(PathBuf);
            impl WindowsSystem for ImTemp {
                fn programmdaten(&self) -> Result<PathBuf, winsys::Fehler> {
                    Ok(self.0.clone())
                }
                fn eigene_sid(&self) -> Result<winsys::Sid, winsys::Fehler> {
                    winsys::eigene_sid()
                }
                fn lesen(
                    &self,
                    ort: &OrtWindows,
                    leser: &winsys::Sid,
                    max: u64,
                ) -> Result<(Vec<u8>, winsys::Deskriptor), winsys::Fehler> {
                    Echt.lesen(ort, leser, max)
                }
            }
            let sid = winsys::eigene_sid().expect("sid");
            let basis = std::env::temp_dir().join(format!("wbf-test-{}-pd", std::process::id()));
            let _ = std::fs::remove_dir_all(&basis);
            std::fs::create_dir_all(&basis).expect("basis");
            let sys = ImTemp(basis.clone());
            let fehlt = startdatei_windows(&sys, &sid);
            let ordner = basis.join("agent-workbench").join("lauf").join(sid.text());
            std::fs::create_dir_all(&ordner).expect("ordner");
            std::fs::write(ordner.join("kern.json"), br#"{"lokal":{"kanal":"x"}}"#).expect("datei");
            let eigen = startdatei_windows(&sys, &sid);
            let _ = std::fs::remove_dir_all(&basis);
            assert_eq!(fehlt, Err(Ablehnung::OhneLokal));
            assert_eq!(eigen, Err(Ablehnung::StartdateiRechte));
        }
    }
}

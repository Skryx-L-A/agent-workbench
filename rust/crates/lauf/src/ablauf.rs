//! The steps 0 to 8 of contract 1 ("Ablauf vor dem exec"), in this order. The first fault ends the program; after step
//! 7 the children are ended with SIGTERM first.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use einstellungen::{Einstellungen, Route, Routenart, Schema, Ziel};
use start::{Startdatei, Startform};

pub use crate::aufruf::{
    GATE_KANAL_OPTION, MELDUNG_OPTION, WORKER_OPTION, aufruf_lesen, aufruf_mit_kanal_lesen,
};
use crate::fehler::Fehler;
use crate::kind::{Ausfall, BEREIT_FRIST, Kind};
use crate::konfig::Konfig;
use crate::meldung::Meldung;
use crate::route_pruefung::{self, Quelle, lokal_teile};
#[cfg(test)]
use crate::route_pruefung::{modellwahl_pruefen, ziel_pruefen};
use crate::uebergabe::Platz;
use crate::{dateien, gespraech, harness, kind, marke, plattform, uebergabe};

/// The longest host path of a socket in bytes, without the closing zero byte (`sun_path`: 108 on Linux, 104 on macOS).
pub const SOCKET_MAX: usize = if cfg!(target_os = "linux") { 107 } else { 103 };

/// What the start found in the own environment, read once at the start.
#[derive(Debug, Clone)]
pub struct Umgebung {
    /// The names of the own environment (step 0).
    pub namen: Vec<OsString>,
    /// The own `TERM`, the one variable of the service the harness gets.
    pub term: Option<String>,
    /// The own `XDG_CACHE_HOME`: the base of the cache folder of the harness when it lies inside the home (step 6a).
    pub xdg_cache: Option<OsString>,
}

impl Umgebung {
    /// The environment of this process.
    #[must_use]
    pub fn eigene() -> Umgebung {
        Umgebung {
            namen: std::env::vars_os().map(|(n, _)| n).collect(),
            term: std::env::var("TERM").ok(),
            xdg_cache: std::env::var_os("XDG_CACHE_HOME"),
        }
    }
}

/// The checked start: the start file, the settings, the configuration and the paths derived from them.
struct Lage {
    start: Startdatei,
    einst: Einstellungen,
    konfig: Konfig,
    /// The folder of the start file (resolved): the session files lie next to it.
    startordner: PathBuf,
    /// `realpath(arbeitsordner)`.
    ordner: PathBuf,
    /// Step 5d: the conversation of the predecessor, when the start continues one.
    fortsetzung: Option<gespraech::Fortsetzung>,
    /// Step 4b: the measured list names more than `off` for the model of the start (contract 1, "Startform `pi` mit
    /// `reasoning`"). Only with `--worker`; without it there is no measurement and the value is `false`.
    denkt: bool,
    /// Step 1: the socket of the report channel of the gate (`--gate-kanal`, contract 1, "Meldekanal des Gate"); `None`
    /// without the option.
    gate_kanal: Option<PathBuf>,
    /// Step 1: the socket of the MCP hub of the session (`--mcp-hub`, contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung");
    /// `None` without the option or without a usable shim ([`hub_annehmen`]).
    mcp_hub: Option<PathBuf>,
    /// The shim of the hub beside `programme.such_mcp`, set together with `mcp_hub`: the program of the MCP entry `werkbank`.
    mcp_shim: Option<PathBuf>,
    /// The state of the company default when it was read and is valid (`Firmenstand::Da`): the source of the price of step 7a
    /// (contract 8, section 8a). `None` without one; the run then hands no price to the model path.
    firma: Option<regelebenen::Stand>,
}

impl Lage {
    fn route(&self) -> Result<&Route, Fehler> {
        self.einst.route(self.start.route()).ok_or(Fehler::Intern)
    }
}

/// The session files this run made next to the start file (key and certificate of the CA, bundle, PID files). They
/// are removed again when a step fails; a file that existed before is never recorded (it was refused, not made).
#[derive(Default)]
struct Spuren(Vec<PathBuf>);

impl Spuren {
    /// Writes a new file and records it as soon as it exists: a name that was refused (taken, or a fault before the
    /// file was made) is never recorded, so it is never removed.
    fn schreiben(&mut self, pfad: &Path, inhalt: &[u8]) -> std::io::Result<()> {
        let mut datei = dateien::datei_anlegen(pfad)?;
        self.0.push(pfad.to_path_buf());
        dateien::datei_fuellen(&mut datei, inhalt)
    }

    /// Best effort: a fault of the removal changes nothing about the code of the program.
    fn loeschen(&mut self) {
        for p in self.0.drain(..) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// The children that run so far; ended when a later step fails.
#[derive(Default)]
struct Kinder {
    suche: Option<Kind>,
    modellweg: Option<Kind>,
    spuren: Spuren,
    /// The socket folder of the session, once this run made it (a folder that was there before is never recorded).
    ordner: Option<PathBuf>,
    /// The session folder of the harness (`sitzungen/<sitzung>`), once this run made it: a folder that was there before
    /// (`lauf.sitzung_belegt`) is never recorded, so it is never removed.
    sitzung: Option<PathBuf>,
    /// The PID of the watcher, once it runs.
    wache: Option<u32>,
    /// The PID of the holding process of the report, once it runs ([`crate::anfordern`]); it ends with this process.
    halter: Option<u32>,
    /// The old key of a conversation this run renamed to the new session (step 8): a fault before the exec renames it
    /// back.
    umbenannt: Option<String>,
}

impl Kinder {
    fn beenden(&mut self) {
        if let Some(k) = self.modellweg.take() {
            k.beenden();
        }
        if let Some(k) = self.suche.take() {
            k.beenden();
        }
    }
}

/// The whole program. `args` are the arguments without the program name. Returns only with a fault: on success the
/// process stays the parent of the starter and ends with it (contract 1, "Lebensdauer").
#[must_use]
pub fn lauf(args: &[OsString], umgebung: &Umgebung) -> Fehler {
    // step 0, before everything else
    if crate::tls_gesetzt(&umgebung.namen) {
        return Fehler::TlsUmgebung;
    }
    // step 1: the arguments, before any file or connection
    let aufruf = match aufruf_mit_kanal_lesen(args) {
        Ok(a) => a,
        Err(f) => return f,
    };
    // descriptor 3 (and with a report descriptor 4) is reserved before the first file is opened
    let mut platz = Platz::reservieren();
    let mut meldung = match aufruf.meldung {
        None => Meldung::default(),
        Some(p) => {
            let vier = Meldung::reservieren();
            // the first step after the arguments; without a connection only the line on standard error remains
            match Meldung::verbinden(p, vier) {
                Ok(m) => m,
                Err(f) => return f,
            }
        }
    };
    let fehler = if meldung.aktiv() && !meldung.vier_da() {
        Fehler::MeldungFehlt
    } else {
        pruefen_und_starten(aufruf, umgebung, &mut platz, &mut meldung)
    };
    // a start that reached the starter has ended this process already; every fault here is one before the start
    meldung.melden(&fehler);
    fehler
}

/// Steps 2 to 8 and the clean-up after a fault.
fn pruefen_und_starten(
    aufruf: crate::aufruf::Aufruf<'_>,
    umgebung: &Umgebung,
    platz: &mut Platz,
    meldung: &mut Meldung,
) -> Fehler {
    let mut lage = match pruefen(std::slice::from_ref(aufruf.startdatei), aufruf.worker) {
        Ok(lage) => lage,
        Err(f) => return f,
    };
    lage.gate_kanal = aufruf.gate_kanal.map(Path::to_path_buf);
    if let Some(hub) = aufruf.mcp_hub {
        if !cfg!(target_os = "linux") {
            return Fehler::Aufruf;
        }
        hub_annehmen(&mut lage, hub);
    }
    let mut kinder = Kinder::default();
    let fehler = starten(&lage, umgebung, platz, meldung, &mut kinder);
    if let Some(alt) = kinder.umbenannt.take() {
        // first of all: the conversation goes back to its old session, best effort and never over another one
        gespraech::zurueck(&lage.konfig.gespraeche, lage.start.sitzung(), &alt);
    }
    kinder.beenden();
    // after the children, which may still read the files
    kinder.spuren.loeschen();
    if let Some(o) = kinder.ordner.take() {
        // by name and through descriptors, never through a link, like the session folder; best effort, like the files: a
        // fault of the removal changes nothing about the code
        let _ = dateien::ordner_entfernen(&o);
    }
    if let Some(o) = kinder.sitzung.take() {
        // by name and through descriptors, never through a link; best effort as well
        let _ = dateien::ordner_entfernen(&o);
    }
    fehler
}

/// Steps 1 to 5b with the configuration of this build; with `worker` step 4b of the model list reads the list of the
/// harness ([`modellliste`]).
fn pruefen(args: &[OsString], worker: bool) -> Result<Lage, Fehler> {
    pruefen_mit_wahl(
        args,
        crate::konfig::pfad,
        crate::ziele::vorgabe::lesen,
        Some(crate::ziele::firma::lesen),
        worker.then_some(&modellliste),
    )
}

/// The list of the harness of the start (contract `modellwahl`, sections 1 and 3): for `copilot` the file of the holder
/// below the home of the configuration, read with the reader rule for the own uid; for `pi` and `opencode` the
/// measurement of the target of the local route, with the key file of the route that step 7a gives the model path
/// (`--schluessel-datei`), read for the own uid only when the server asks for a key.
fn modellliste(
    start: &Startdatei,
    route: &Route,
    konfig: &Konfig,
    jetzt_ms: i64,
) -> Option<modellwahl::Liste> {
    modellwahl::liste_fuer(
        start.harness(),
        route,
        &konfig.heim,
        rustix::process::geteuid().as_raw(),
        konfig
            .schluessel
            .get(route.schluessel())
            .map(PathBuf::as_path),
        jetzt_ms,
    )
}

/// Steps 1 to 5d without a worker (the unit tests of the other steps).
#[cfg(test)]
fn pruefen_mit(
    args: &[OsString],
    konfig_pfad: impl FnOnce() -> Option<PathBuf>,
    vorgabe: impl FnOnce() -> Result<Einstellungen, Fehler>,
) -> Result<Lage, Fehler> {
    pruefen_mit_wahl(args, konfig_pfad, vorgabe, KEINE_FIRMA, None)
}

/// The unit tests of the other steps: no state of the company default, so the values of the admins are not compared.
#[cfg(test)]
const KEINE_FIRMA: Option<fn(&[String]) -> crate::ziele::admin::Firmenstand> = None;

/// Steps 1 to 5d. `konfig_pfad` names the configuration; it is asked for at step 3, after the start file was read. The
/// unit tests pass a configuration of their own (the delivered build reads a fixed path below `/etc`). `vorgabe` reads
/// the default of the firm, for every route; the unit tests pass a default of their own. `firma` reads the state of the
/// company default for the values of the admins in step 4b from the classes of the settings file
/// ([`crate::ziele::firma::lesen`]); only the unit tests of the other steps pass `None`. `wahl` is the source of the list
/// of step 4b, only for a worker (`None` without `--worker`: no check of the model list). Step 5d comes after steps 4b and
/// 5c.
fn pruefen_mit_wahl(
    args: &[OsString],
    konfig_pfad: impl FnOnce() -> Option<PathBuf>,
    vorgabe: impl FnOnce() -> Result<Einstellungen, Fehler>,
    firma: Option<impl FnOnce(&[String]) -> crate::ziele::admin::Firmenstand>,
    wahl: Option<Quelle<'_>>,
) -> Result<Lage, Fehler> {
    // step 1
    let [pfad] = args else {
        return Err(Fehler::Aufruf);
    };
    let pfad = Path::new(pfad);
    // step 2
    let bytes = dateien::startdatei_lesen(pfad)?;
    // step 3
    let konfig = crate::konfig::lesen_datei(&konfig_pfad().ok_or(Fehler::KonfigFehlt)?)?;
    let gelesen = einstellungen_mit_bytes(&konfig.einstellungen)?;
    // the company default for the values of the admins, read with the rights of the service (contract 2, point "Bezug")
    let firma = firma.map(|lesen| lesen(gelesen.einst.klassen()));
    // steps 4, the lock of auto, 4a and 4b: the checks of both systems, in their one place
    let route_pruefung::Geprueft { start, denkt } = route_pruefung::pruefen(
        &bytes,
        start::Pfadform::dieses_system(),
        &gelesen.einst,
        &konfig,
        vorgabe,
        // the values of the admins against the Soll of the loader, with the bytes step 3 read and checked
        firma.as_ref().map(|firma| crate::ziele::admin::Bezug {
            datei: &gelesen.bytes,
            firma,
        }),
        wahl,
        jetzt_ms,
    )?;
    let einst = gelesen.einst;
    let route = einst.route(start.route()).ok_or(Fehler::Intern)?;
    // step 5
    let arbeit = Path::new(start.arbeitsordner());
    if !arbeit.is_dir() {
        return Err(Fehler::OrdnerFehlt);
    }
    let ordner = std::fs::canonicalize(arbeit).map_err(|_| Fehler::OrdnerFehlt)?;
    // step 5a
    if let Some(m) = start.marker() {
        dateien::zaehlordner_pruefen(Path::new(m.ordner()))?;
    }
    // step 5b
    let ordner_text = ordner
        .to_str()
        .filter(|t| crate::ordner_form(t))
        .ok_or(Fehler::OrdnerMarkeKaputt)?;
    marke::pruefen_und_markieren(
        &konfig.zustand,
        marke::Anfrage {
            ordner: ordner_text,
            kunde: start.kunde(),
            klasse: route.klasse(),
        },
        einst.klassen(),
        marke::SPERR_FRIST,
    )?;
    let startordner = startordner(pfad).ok_or(Fehler::Intern)?;
    // step 5c
    startordner_frei(&startordner)?;
    // step 5d: before the enclosure and before any child; a fault never becomes a new start without the conversation
    let fortsetzbar = harness::fortsetzen_optionen(start.harness(), "").is_some()
        && !konfig.ohne_fortsetzen.iter().any(|h| h == start.harness());
    let fortsetzung = gespraech::pruefen(&konfig.gespraeche, &start, fortsetzbar)?;
    let firma = match firma {
        Some(crate::ziele::admin::Firmenstand::Da(stand)) => Some(stand),
        _ => None,
    };
    Ok(Lage {
        start,
        einst,
        konfig,
        startordner,
        ordner,
        fortsetzung,
        denkt,
        gate_kanal: None,
        mcp_hub: None,
        mcp_shim: None,
        firma,
    })
}

pub(crate) fn einstellungen_lesen(pfad: &Path) -> Result<Einstellungen, Fehler> {
    einstellungen_mit_bytes(pfad).map(|g| g.einst)
}

/// Step 3, the settings file with the bytes it was read from: opened once, read once.
fn einstellungen_mit_bytes(
    pfad: &Path,
) -> Result<crate::konfig_form::GeleseneEinstellungen, Fehler> {
    let datei = std::fs::File::open(pfad).map_err(|_| Fehler::EinstUnlesbar)?;
    crate::konfig_form::einstellungen_aus(datei)
}

// step 5c and the names of the PID files: the same check under Windows, so it lives in the neutral module
#[cfg(test)]
use crate::ordnerschritte::SESSIONSDATEIEN;
use crate::ordnerschritte::startordner_frei;

fn startordner(pfad: &Path) -> Option<PathBuf> {
    let eltern = match pfad.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    std::fs::canonicalize(eltern).ok()
}

/// The bundle of the enclosure: the host bundle with the certificate of the CA appended, on a line of its own.
#[must_use]
pub fn bundle_inhalt(mut wirt: Vec<u8>, ca: &[u8]) -> Vec<u8> {
    if !wirt.is_empty() && !wirt.ends_with(b"\n") {
        wirt.push(b'\n');
    }
    wirt.extend_from_slice(ca);
    wirt
}

/// `TERM` of the harness: the own `TERM` when it is one word of printable ASCII, else `dumb`.
#[must_use]
pub fn term_wert(eigener: Option<String>) -> String {
    eigener
        .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic()))
        .unwrap_or_else(|| "dumb".to_owned())
}

/// Steps 6 to 8.
fn starten(
    lage: &Lage,
    umgebung: &Umgebung,
    platz: &mut Platz,
    meldung: &mut Meldung,
    kinder: &mut Kinder,
) -> Fehler {
    let route = match lage.route() {
        Ok(r) => r,
        Err(f) => return f,
    };
    // step 6; descriptor 5 of the lifeline is the place's own too (without it the start ends at step 8, before the
    // trampoline: `Platz::leine_legen`)
    let eigene = [meldung.eigene(), platz.eigene()].concat();
    let verteilung = match einschluss_pruefen(
        lage,
        route,
        &einschluss_programm(&lage.konfig),
        platz,
        &eigene,
    ) {
        Ok(v) => v,
        Err(f) => return f,
    };
    // step 6g, after step 6 (the enclosure is there) and before the first child: the repository of the agent, only with the key
    // `ausfuhrtor`; the lock at his record lives as long as this value, so as long as this process
    let mut git = match git_einrichten(lage, umgebung) {
        Ok(v) => v,
        Err(f) => return f,
    };
    // step 6a, before the first child
    let paket = match paket_bereitstellen(lage, umgebung, platz) {
        Ok(p) => p,
        Err(f) => return f,
    };
    // step 7
    let sockel = match socket_ordner(lage) {
        Ok(s) => s,
        Err(f) => return f,
    };
    kinder.ordner = Some(sockel.clone());
    // the fork condition, once before both children: between the two starts no thread begins
    if let Err(f) = einthreadig_oder_intern() {
        return f;
    }
    match such_starten(lage, &sockel) {
        Ok(k) => kinder.suche = Some(k),
        Err(f) => return f,
    }
    // step 7a
    let modell_socket = sockel.join("modell.sock");
    let cloud = match modellweg_starten(lage, route, &modell_socket, &mut kinder.spuren) {
        Ok((k, cloud)) => {
            kinder.modellweg = Some(k);
            cloud
        }
        Err(f) => return f,
    };
    // step 8
    if let Err(f) = pids_schreiben(lage, kinder) {
        return f;
    }
    // the socket of the worker request, only with a report: the holding process listens on it
    let anfordern = match anfordern_binden(&sockel, meldung.aktiv()) {
        Ok(a) => a,
        Err(f) => return f,
    };
    let mut beschreibung = match beschreibung_bauen(
        lage,
        umgebung,
        &sockel,
        cloud.as_ref(),
        verteilung,
        paket,
        kinder,
    ) {
        Ok(b) => b,
        Err(f) => return f,
    };
    beschreibung.git = git.as_ref().map(|e| e.ordner.clone());
    beschreibung.anfordern_socket = anfordern.as_ref().map(|(p, _)| p.clone());
    // the watcher starts last: it removes the session folder, which exists and is this run's only from here on
    match wache_starten(lage, &sockel, kinder) {
        Ok(pid) => kinder.wache = Some(pid),
        Err(f) => return f,
    }
    // the pre-run of pi: the shell is loaded, or no hand-over
    if let Err(f) = pi_vorlauf(lage, platz, &beschreibung) {
        return f;
    }
    if let Err(f) = git_vor_harness(lage, platz, &beschreibung, git.as_mut()) {
        return f;
    }
    // the last step before the hand-over: exactly one line with the excerpt of the argv, or no hand-over (fail closed)
    if let Err(f) = argv_protokollieren(lage, &beschreibung.argv, jetzt_ms()) {
        return f;
    }
    // the hint of the platform for the harness, one line on standard error (plattform::hinweis); a failed write does not
    // end the start, because the hint is no gate (fail open). This file is built for Unix only, so the system here is
    // `Unix`: under Windows the same call belongs to the Windows step 8.
    if let Some(satz) = plattform::hinweis(plattform::aktuell(), lage.start.harness()) {
        let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{satz}\n").as_bytes());
    }
    // the minimum version of the Node of pi under Linux (contract 1, "Mindestfassung der Node von pi"): at most one warning line
    // on standard error, after the line `lauf.harness`; a warning and no gate, so a failed write does not end the start
    if cfg!(target_os = "linux")
        && let Some(z) = crate::node_mindest::hinweis(
            lage.start.harness(),
            &lage.konfig.path,
            &crate::node_mindest::Orte::dieses_baus(),
        )
    {
        let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{z}\n").as_bytes());
    }
    // the holding process takes the connection and the listener; from here on every line goes through its pipe
    if let Some((_, hoerer)) = anfordern {
        match meldung.halter_starten(&lage.konfig.programme.kind, hoerer) {
            Ok(pid) => kinder.halter = pid,
            Err(f) => return f,
        }
    }
    uebergeben(lage, platz, meldung, &beschreibung, kinder, git.as_mut())
}

/// The source of the chain of the line `lauf.harness`: the chain of the model path of the session (contract 5, section
/// 6.9).
pub const PROTOKOLL_QUELLE: &str = "gateway";

/// Milliseconds since 1970 of the clock; `None` for a clock before 1970 or past `i64`.
fn jetzt_ms() -> Option<i64> {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    i64::try_from(d.as_millis()).ok()
}

/// Step 8, before the hand-over: appends the line `lauf.harness` (contract 5, section 6.9) to the chain `gateway` in the
/// log folder of the configuration. Standard error stays empty.
///
/// # Errors
/// `lauf.protokoll` for every fault of the clock or of `formate::kette::anhaengen_zeile` (fail closed).
fn argv_protokollieren(lage: &Lage, argv: &[String], zeit_ms: Option<i64>) -> Result<(), Fehler> {
    let zeit_ms = zeit_ms.ok_or(Fehler::Protokoll)?;
    let zeile = harness::zeile(
        lage.start.harness(),
        lage.start.modell(),
        start::effort_angabe(&lage.start, &lage.einst),
        lage.start.route(),
        lage.start.sitzung(),
        argv,
    );
    formate::kette::anhaengen_zeile(&lage.konfig.protokoll, PROTOKOLL_QUELLE, zeit_ms, &zeile)
        .map(|_| ())
        .map_err(|_| Fehler::Protokoll)
}

/// The children this process keeps past the hand-over (search process, model path, watcher): the parent of the starter
/// leaves them to the watcher. Their pipes are closed here, as the `exec` closed them before.
fn bekannte(kinder: &mut Kinder) -> Vec<u32> {
    let mut b = Vec::new();
    for k in [kinder.suche.as_mut(), kinder.modellweg.as_mut()]
        .into_iter()
        .flatten()
    {
        k.ausgabe_schliessen();
        b.push(k.pid());
    }
    b.extend(kinder.wache);
    b.extend(kinder.halter);
    b
}

/// The name of the socket of the worker request in the socket folder of the session (no longer than `modell.sock`, so
/// the limit of [`socket_ordner`] holds for it too).
pub const ANFORDERN_SOCKET: &str = "anfr.sock";

/// Binds the listening socket of the worker request in the socket folder (mode 0600 in the folder 0700), when the
/// program reports to the service; without a report there is none.
///
/// # Errors
/// `lauf.intern` when the socket cannot be bound or its mode cannot be set.
fn anfordern_binden(
    sockel: &Path,
    melden: bool,
) -> Result<Option<(PathBuf, std::os::fd::OwnedFd)>, Fehler> {
    use std::os::unix::fs::PermissionsExt;
    if !melden {
        return Ok(None);
    }
    let pfad = sockel.join(ANFORDERN_SOCKET);
    let hoerer = std::os::unix::net::UnixListener::bind(&pfad).map_err(|_| Fehler::Intern)?;
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600))
        .map_err(|_| Fehler::Intern)?;
    Ok(Some((pfad, std::os::fd::OwnedFd::from(hoerer))))
}

/// The hand-over of step 8: the delivered build starts the starter, the test build `bwrap` of the configuration. One
/// function with a `cfg` on its body: cargo-mutants reads the text and would keep the mutants of a second function that
/// the run without (or with) the feature never builds.
fn uebergeben(
    lage: &Lage,
    platz: &mut Platz,
    meldung: &mut Meldung,
    b: &einschluss::Beschreibung,
    kinder: &mut Kinder,
    mut git: Option<&mut crate::git_ordner::Einrichtung>,
) -> Fehler {
    let bekannt = bekannte(kinder);
    // after the harness: the work of the agent comes to the person; the exit stays the one of the harness
    let mut danach = |platz: &mut Platz, ende: uebergabe::Ausgang| {
        if let Some(e) = git.as_deref_mut() {
            let mut kurz = |ausgabe: Option<&Path>, argv, frist| {
                git_kurz(lage, platz, b, ausgabe, argv, frist)
            };
            let abgelehnt = ende == uebergabe::Ausgang::Code(5);
            melden(&e.arbeit.nach_harness(&mut kurz, abgelehnt));
        }
    };
    #[cfg(not(feature = "pruefbau"))]
    let fehler = uebergabe::starter_halten(
        &lage.konfig.programme.kind,
        Path::new(einschluss::starter::STARTER_PFAD),
        platz,
        meldung,
        b,
        &bekannt,
        &mut danach,
    );
    #[cfg(feature = "pruefbau")]
    let fehler = uebergabe::bwrap_halten(
        &lage.konfig.programme.kind,
        (lage.konfig.bwrap.as_deref(), lage.konfig.zelle.as_deref()),
        platz,
        meldung,
        b,
        &bekannt,
        &mut danach,
    );
    fehler
}

/// Step 6: the platform has the enclosure, the starter (or in the test build `bwrap`) is an executable file, the
/// process holds descriptor 3 and no inherited descriptor (`eigene`: the descriptors of the report, its own), and a
/// cloud route knows the place of the system bundle.
fn einschluss_pruefen(
    lage: &Lage,
    route: &Route,
    programm: &Path,
    platz: &Platz,
    eigene: &[i32],
) -> Result<Option<einschluss::Verteilung>, Fehler> {
    // macOS: steps 6c and 6d of the Seatbelt way; they end with 69 until step 7a under macOS is built
    if cfg!(target_os = "macos") {
        #[cfg(target_os = "macos")]
        return Err(crate::mac_schritte::schritt_6(
            Path::new(crate::mac_schritte::DIENST_WURZEL),
            rustix::process::getuid().as_raw(),
            lage.start.sitzung(),
        ));
    }
    if !cfg!(target_os = "linux") {
        return Err(Fehler::EinschlussFehlt);
    }
    if !ausfuehrbar(programm) {
        return Err(Fehler::EinschlussFehlt);
    }
    if !uebergabe::platz_gut(
        cfg!(feature = "pruefbau"),
        platz.da(),
        uebergabe::drei_belegt(),
    ) {
        return Err(Fehler::EinschlussFehlt);
    }
    if uebergabe::fremde_deskriptoren().is_none_or(|f| f.iter().any(|n| !eigene.contains(n))) {
        return Err(Fehler::EinschlussFehlt);
    }
    if route.art() == Routenart::Cloud && mit_cloud_ausgang(lage.start.harness()) {
        return einschluss::Verteilung::vom_host()
            .map(Some)
            .map_err(|_| Fehler::EinschlussFehlt);
    }
    Ok(None)
}

/// Whether the enclosure gives `harness` the cloud exit (the forwarder and the bundle of the session).
fn mit_cloud_ausgang(harness: &str) -> bool {
    [einschluss::HARNESS_COPILOT, einschluss::HARNESS_CLAUDE].contains(&harness)
}

/// The program of step 6: the starter, in the test build `bwrap` (of the configuration, if it names one).
fn einschluss_programm(k: &Konfig) -> PathBuf {
    if cfg!(feature = "pruefbau") {
        k.bwrap
            .clone()
            .unwrap_or_else(|| PathBuf::from(einschluss::BWRAP_PFAD))
    } else {
        PathBuf::from(einschluss::starter::STARTER_PFAD)
    }
}

fn ausfuehrbar(pfad: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(pfad).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Step 6g ([`crate::git_ordner::einrichten`]): the git part for the description, the lock at the record of the agent and what the
/// steps around the harness need; `None` without the key `ausfuhrtor`.
fn git_einrichten(
    lage: &Lage,
    umgebung: &Umgebung,
) -> Result<Option<crate::git_ordner::Einrichtung>, Fehler> {
    let harness: Vec<&Path> = lage.konfig.harness.values().map(PathBuf::as_path).collect();
    crate::git_ordner::einrichten(
        lage.konfig.ausfuhrtor.as_ref(),
        lage.start.git(),
        &umgebung.namen,
        &lage.ordner,
        &crate::git_ordner::Orte {
            heim: &lage.konfig.heim,
            zustand: &lage.konfig.zustand,
            kind: &lage.konfig.programme.kind,
            harness: &harness,
            grenzen: crate::git_holen::Grenzen::eigene(),
            container: None,
        },
    )
}

/// The repository of the agent right before the hand-over ([`crate::git_ordner::Arbeit::vor_harness`]): from the second start on
/// whole and without a gitlink, and the work of a session that ended hard comes to the person first.
fn git_vor_harness(
    lage: &Lage,
    platz: &mut Platz,
    b: &einschluss::Beschreibung,
    git: Option<&mut crate::git_ordner::Einrichtung>,
) -> Result<(), Fehler> {
    let Some(e) = git else {
        return Ok(());
    };
    let mut kurz =
        |ausgabe: Option<&Path>, argv, frist| git_kurz(lage, platz, b, ausgabe, argv, frist);
    melden(&e.arbeit.vor_harness(&mut kurz)?);
    Ok(())
}

/// Lines on standard error beside the one of a fault; a closed standard error changes nothing.
fn melden(text: &str) {
    let _ = std::io::Write::write_all(&mut std::io::stderr(), text.as_bytes());
}

/// One run of [`crate::git_holen`] in a short enclosure: the description of the start with the argv and the folder for the bundle,
/// with a state folder of its own (new and empty, removed afterwards) and without the conversation and the sockets of the worker
/// request and of the gate.
fn git_kurz(
    lage: &Lage,
    platz: &mut Platz,
    b: &einschluss::Beschreibung,
    ausgabe: Option<&Path>,
    argv: Vec<String>,
    frist: std::time::Duration,
) -> uebergabe::KurzEnde {
    let mut v = b.clone();
    v.argv = argv;
    v.anfordern_socket = None;
    v.gate_socket = None;
    if let Some(g) = &mut v.git {
        g.ausgabe = ausgabe.map(Path::to_path_buf);
    }
    let zustand = lage
        .konfig
        .sitzungen
        .join(lage.start.sitzung())
        .join(GIT_ZUSTAND);
    dateien::ordner_neu(&zustand).ok()?;
    v.zustand.host.clone_from(&zustand);
    v.zustand.gespraech = None;
    v.zustand.fortsetzen = false;
    let ende = kurz_fahren(lage, platz, &v, None, frist)
        .unwrap_or_else(|_| Some((None, crate::git_holen::STARTER_ABBRUCH.to_vec())));
    // by name and through descriptors, never through a link, like the session folder
    let _ = dateien::ordner_entfernen(&zustand);
    ende
}

/// The state folder of a short enclosure for git in the session folder.
const GIT_ZUSTAND: &str = "git-zustand";

/// Step 6a (only for the harness `copilot`): the complete package folder of the harness in the cache folder of the user,
/// extracted in the small enclosure when it is missing or incomplete (see [`crate::paket`]). `None` for every other
/// harness.
fn paket_bereitstellen(
    lage: &Lage,
    umgebung: &Umgebung,
    platz: &mut Platz,
) -> Result<Option<einschluss::Paket>, Fehler> {
    if lage.start.harness() != einschluss::HARNESS_COPILOT {
        return Ok(None);
    }
    let k = &lage.konfig;
    // a missing program stays the fault of step 8 (`lauf.harness_fehlt`, after the children): nothing to extract
    let Some(programm) = k
        .harness
        .get(einschluss::HARNESS_COPILOT)
        .filter(|p| ausfuehrbar(p))
    else {
        return Ok(None);
    };
    let form = crate::paket::form_lesen(programm, crate::paket::eigene_architektur())?;
    let cache = crate::paket::cache_ordner(&k.heim, umgebung.xdg_cache.as_ref());
    let v = einschluss::Vorentpacken {
        heim: k.heim.clone(),
        cache: cache.clone(),
        programmordner: k.programmordner.clone(),
        programm: programm.clone(),
        path: k.path.clone(),
        system: einschluss::System::vom_host()
            .unwrap_or_else(|_| einschluss::System::usr_merge(rustix::process::geteuid().as_raw())),
    };
    let (quelle, _tat) =
        crate::paket::bereitstellen(&cache, &k.heim, &form, || vorentpacken(lage, platz, &v))?;
    Ok(Some(einschluss::Paket {
        quelle,
        plattform: form.plattform,
        fassung: form.fassung,
    }))
}

/// The extraction of step 6a. The delivered build: the starter with the call `vorentpacken` and the text form on
/// descriptor 3, as a child. The test build: `bwrap` of the configuration directly, with the same checked arguments.
/// One function with a `cfg` on its body, for the same reason as [`uebergeben`].
fn vorentpacken(
    lage: &Lage,
    platz: &mut Platz,
    v: &einschluss::Vorentpacken,
) -> Result<crate::paket::Ende, Fehler> {
    #[cfg(not(feature = "pruefbau"))]
    let befehl = {
        let _ = lage;
        uebergabe::auf_drei_legen(platz, einschluss::vorentpacken_schreiben(v).as_bytes())
            .map_err(|_| Fehler::PaketEntpacken {
                rc: None,
                wort: "start",
            })?;
        einschluss::starter::vorentpacken_befehl(Path::new(einschluss::starter::STARTER_PFAD))
    };
    #[cfg(feature = "pruefbau")]
    let befehl = {
        let _ = platz;
        let args = v.argumente().map_err(|_| Fehler::PaketEntpacken {
            rc: None,
            wort: "start",
        })?;
        let bwrap = lage
            .konfig
            .bwrap
            .clone()
            .unwrap_or_else(|| PathBuf::from(einschluss::BWRAP_PFAD));
        let mut befehl = std::process::Command::new(bwrap);
        befehl.args(args).env_clear();
        befehl
    };
    crate::paket::lauf_messen(befehl, crate::paket::ENTPACK_FRIST)
}

/// Step 7, first part: the socket folder 0700 of the session, outside the enclosure, with a short path.
fn socket_ordner(lage: &Lage) -> Result<PathBuf, Fehler> {
    let ordner = lage.konfig.laufzeit.join(lage.start.sitzung());
    let laengster = ordner.join("modell.sock");
    if laengster.as_os_str().len() > SOCKET_MAX {
        return Err(Fehler::SucheFehlt);
    }
    dateien::ordner_neu(&ordner).map_err(|_| Fehler::SucheFehlt)?;
    Ok(ordner)
}

/// The three options of a trial run, or none.
fn marker_optionen(start: &Startdatei, endung: &str) -> Vec<String> {
    match start.marker() {
        Some(m) => vec![
            "--probelauf".to_owned(),
            "--marker".to_owned(),
            m.liste().join(","),
            "--marker-zaehlung".to_owned(),
            format!("{}/{}.{endung}.json", m.ordner(), start.sitzung()),
        ],
        None => Vec::new(),
    }
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The arguments of the search process (contract 4, "Aufruf"). The customer of the start goes as `--kunde`: the session
/// then sees only notes without a customer and notes of that customer (contract 4, "Kunde der Sitzung", addendum of
/// 18.12.2026); without a customer the option is left out and the session sees only notes without a customer.
#[must_use]
fn such_argumente(lage: &Lage, socket: &Path) -> Vec<String> {
    let k = &lage.konfig;
    let mut a = vec![
        "sitzung".to_owned(),
        text(&k.vault),
        "--socket".to_owned(),
        text(socket),
        "--route".to_owned(),
        lage.start.route().to_owned(),
        "--sitzung".to_owned(),
        lage.start.sitzung().to_owned(),
        "--einstellungen".to_owned(),
        text(&k.einstellungen),
        "--protokoll".to_owned(),
        text(&k.protokoll),
        "--socket-rechte".to_owned(),
        "0600".to_owned(),
    ];
    if let Some(kunde) = lage.start.kunde() {
        a.extend(["--kunde".to_owned(), kunde.to_owned()]);
    }
    a.extend(marker_optionen(&lage.start, "suche"));
    a
}

fn einthreadig_oder_intern() -> Result<(), Fehler> {
    if kind::einthreadig() {
        Ok(())
    } else {
        Err(Fehler::Intern)
    }
}

fn such_starten(lage: &Lage, sockel: &Path) -> Result<Kind, Fehler> {
    let args = such_argumente(lage, &sockel.join("such.sock"));
    kind::starten(
        &lage.konfig.programme.kind,
        &lage.konfig.programme.rangkern,
        &args,
        lage.konfig.bereit_frist.unwrap_or(BEREIT_FRIST),
    )
    .map_err(|a| match a {
        Ausfall::Fehlt => Fehler::SucheFehlt,
        // the code of a missing holder belongs to the model path; from the search process it is just no readiness
        Ausfall::NichtBereit | Ausfall::HalterFehlt => Fehler::SucheNichtBereit,
    })
}

/// The base address of the local route, as `--ziel` of the model path takes it.
#[must_use]
pub fn ziel_text(ziel: &Ziel) -> String {
    let schema = match ziel.schema() {
        Schema::Http => "http",
        Schema::Https => "https",
    };
    format!("{schema}://{}:{}{}", ziel.host(), ziel.port(), ziel.pfad())
}

/// The parts of the cloud exit that step 8 binds: the bundle of the session.
struct CloudTeile {
    bundle: PathBuf,
}

/// The arguments every mode shares (contract 8, section 4).
fn modellweg_basis(lage: &Lage, betriebsart: &str, socket: &Path) -> Vec<String> {
    vec![
        "--betriebsart".to_owned(),
        betriebsart.to_owned(),
        "--socket".to_owned(),
        text(socket),
        "--socket-rechte".to_owned(),
        "0600".to_owned(),
        "--sitzung".to_owned(),
        lage.start.sitzung().to_owned(),
        "--route".to_owned(),
        lage.start.route().to_owned(),
        "--protokoll".to_owned(),
        text(&lage.konfig.protokoll),
    ]
}

/// Whether the store of the holder below `heim` holds the key of the gateway (start contract, step 7a, addendum of
/// 18.12.2026): a regular file `anmeldung.gateway` in `.local/state/agent-workbench/halter/geheim`, looked at without
/// following a link. Only the kind of the file counts, never its content; the holder checks the rest when he uses it.
fn gateway_angemeldet(heim: &Path) -> bool {
    let pfad = [
        ".local",
        "state",
        "agent-workbench",
        "halter",
        "geheim",
        "anmeldung.gateway",
    ]
    .iter()
    .fold(heim.to_path_buf(), |p, e| p.join(e));
    std::fs::symlink_metadata(pfad).is_ok_and(|m| m.file_type().is_file())
}

/// Step 7a: mode `openai-lokal` for the local route, mode `kopf-einsetzen` with the target list and the throw-away CA
/// for the cloud route.
fn modellweg_starten(
    lage: &Lage,
    route: &Route,
    socket: &Path,
    spuren: &mut Spuren,
) -> Result<(Kind, Option<CloudTeile>), Fehler> {
    // contract 8, part E, section E7 (E-2): a company path that cannot be taken ends here, before the model path, with its
    // diagnosis `fw.*`; never a fallback to another route. A route that is no company path starts as before.
    crate::firmenweg::pruefe_route(
        route,
        crate::firmenweg::Lage {
            gateway_angemeldet: gateway_angemeldet(&lage.konfig.heim),
            ca_zulassung: &lage.konfig.ca_zulassung,
        },
    )
    .map_err(Fehler::Firmenweg)?;
    let (mut args, cloud) = match route.art() {
        Routenart::Lokal => {
            // the model of the route, and at a route without one the model of the start (contract 1, "Lokale Route
            // ohne Modell"); the same check as step 4a, so no model path without target and model (fail closed)
            let (ziel, modell) = lokal_teile(route, lage.start.modell())?;
            let mut a = modellweg_basis(lage, "openai-lokal", socket);
            a.extend([
                "--ziel".to_owned(),
                ziel_text(ziel),
                "--modell".to_owned(),
                modell.to_owned(),
            ]);
            // the key of an `https` target is the person's own one with the holder (contract 8, section 5.2, addendum of
            // 18.12.2026): the model path names the target of the holder, the entry in `schluessel` is not read; the loopback
            // route keeps its key file
            if ziel.schema() == Schema::Https {
                a.extend(["--halter-ziel".to_owned(), ziel.host().to_owned()]);
            } else {
                let schluessel = lage
                    .konfig
                    .schluessel
                    .get(route.schluessel())
                    .ok_or(Fehler::ModellwegFehlt)?;
                a.extend(["--schluessel-datei".to_owned(), text(schluessel)]);
            }
            // the cost options (contract 8, section 8a): only this mode takes them; the price of the route and the model from the
            // level `firma` (`regelebenen::kosten::preis`), none without a company default or on an error of the level
            a.extend(crate::kostenoptionen::optionen_der_firma(
                lage.firma.as_ref(),
                lage.start.route(),
                modell,
                lage.start.projekt(),
            ));
            (a, None)
        }
        Routenart::Cloud => cloud_vorbereiten(lage, route, socket, spuren)?,
        // a kind of route this program does not know has no model path (fail closed)
        _ => return Err(Fehler::ModellwegFehlt),
    };
    args.extend(marker_optionen(&lage.start, "modellweg"));
    let k = kind::starten(
        &lage.konfig.programme.kind,
        &lage.konfig.programme.modellweg,
        &args,
        lage.konfig.bereit_frist.unwrap_or(BEREIT_FRIST),
    )
    .map_err(|a| match a {
        Ausfall::Fehlt => Fehler::ModellwegFehlt,
        Ausfall::NichtBereit => Fehler::ModellwegNichtBereit,
        Ausfall::HalterFehlt => Fehler::HalterFehlt,
    })?;
    Ok((k, cloud))
}

/// The session files of the cloud route next to the start file: the target list, the key and the certificate of the
/// CA and the bundle of the enclosure (the host bundle with the certificate of the CA appended).
///
/// One function with a `cfg` on its body (Linux only, like the CA), for the same reason as [`uebergeben`].
fn cloud_vorbereiten(
    lage: &Lage,
    route: &Route,
    socket: &Path,
    spuren: &mut Spuren,
) -> Result<(Vec<String>, Option<CloudTeile>), Fehler> {
    #[cfg(not(target_os = "linux"))]
    let ergebnis = {
        let _ = (lage, route, socket, spuren);
        Err(Fehler::EinschlussFehlt)
    };
    #[cfg(target_os = "linux")]
    let ergebnis = cloud_vorbereiten_linux(lage, route, socket, spuren);
    ergebnis
}

#[cfg(target_os = "linux")]
fn cloud_vorbereiten_linux(
    lage: &Lage,
    route: &Route,
    socket: &Path,
    spuren: &mut Spuren,
) -> Result<(Vec<String>, Option<CloudTeile>), Fehler> {
    let fehlt = |_| Fehler::ModellwegFehlt;
    // a target in the subdomain form cannot go into the list: no silent start without it
    if crate::ziele::hat_unterdomaene(route) {
        return Err(Fehler::Zielliste);
    }
    let ziele = crate::ziele::ziele(route);
    // no target or more than the model path takes: no list and no CA (a CA without a DNS name in its constraints would
    // allow every name)
    if ziele.is_empty() || ziele.len() > crate::ziele::ZIELE_MAX {
        return Err(Fehler::Zielliste);
    }
    let gebunden = ziele.iter().any(|z| z.gebunden);
    // The list names no key file any more: the key of a bound target lies with the holder. The route of a bound
    // target still has to carry one in the configuration, so a route without it ends the start as before.
    if gebunden && !lage.konfig.schluessel.contains_key(route.schluessel()) {
        return Err(Fehler::ModellwegFehlt);
    }
    // step 7a0: the target list in the state folder, before the model path starts; it stays after the session
    let sitzungen = lage.konfig.zustand.join("sitzungen");
    if !dateien::eigener_ordner_0700(&sitzungen) {
        return Err(Fehler::Zielliste);
    }
    let liste = sitzungen.join(format!("{}.zielliste.json", lage.start.sitzung()));
    dateien::datei_neu(
        &liste,
        crate::ziele::text(&ziele, &lage.konfig.ca_zulassung).as_bytes(),
    )
    .map_err(|_| Fehler::Zielliste)?;
    let hosts: Vec<&str> = ziele.iter().map(|z| z.host.as_str()).collect();
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Fehler::ModellwegFehlt)?
        .as_secs();
    let jetzt = i64::try_from(jetzt).map_err(|_| Fehler::ModellwegFehlt)?;
    let ca = crate::ca::erzeugen(&hosts, lage.start.sitzung(), jetzt)
        .map_err(|_| Fehler::ModellwegFehlt)?;
    let ca_schluessel = lage.startordner.join("ca.key");
    let ca_zertifikat = lage.startordner.join("ca.crt");
    spuren
        .schreiben(&ca_schluessel, &ca.schluessel)
        .map_err(fehlt)?;
    spuren
        .schreiben(&ca_zertifikat, &ca.zertifikat)
        .map_err(fehlt)?;
    let cloud = if mit_cloud_ausgang(lage.start.harness()) {
        let verteilung = einschluss::Verteilung::vom_host().map_err(|_| Fehler::EinschlussFehlt)?;
        let ort = verteilung
            .bundle_orte()
            .first()
            .ok_or(Fehler::EinschlussFehlt)?;
        let inhalt = bundle_inhalt(std::fs::read(ort).map_err(fehlt)?, &ca.zertifikat);
        let bundle = lage.startordner.join("ca-bundle.pem");
        spuren.schreiben(&bundle, &inhalt).map_err(fehlt)?;
        Some(CloudTeile { bundle })
    } else {
        None
    };
    let mut a = modellweg_basis(lage, "kopf-einsetzen", socket);
    a.extend([
        "--zielliste".to_owned(),
        text(&liste),
        "--ca-schluessel".to_owned(),
        text(&ca_schluessel),
        "--ca-zertifikat".to_owned(),
        text(&ca_zertifikat),
    ]);
    Ok((a, cloud))
}

/// Step 8, last part: the watcher (contract 1, "Lebensdauer", point 3). It outlives this process, which becomes the
/// starter and then the harness: when that ends, also when the starter refuses, the watcher ends both children and
/// removes the session folder and the socket folder. The files next to the start file stay for the core service.
fn wache_starten(lage: &Lage, sockel: &Path, kinder: &Kinder) -> Result<u32, Fehler> {
    let (Some(suche), Some(modellweg)) = (kinder.suche.as_ref(), kinder.modellweg.as_ref()) else {
        return Err(Fehler::Intern);
    };
    let sitzung = kinder.sitzung.as_deref().ok_or(Fehler::Intern)?;
    kind::wache_starten(
        &lage.konfig.programme.kind,
        [suche, modellweg],
        sockel,
        sitzung,
    )
    .map_err(|_| Fehler::Intern)
}

/// Step 8, first part: `suche.pid` and `modellweg.pid` next to the start file (decimal and LF, mode 0600).
fn pids_schreiben(lage: &Lage, kinder: &mut Kinder) -> Result<(), Fehler> {
    for (name, pid) in [
        ("suche.pid", kinder.suche.as_ref().map(Kind::pid)),
        ("modellweg.pid", kinder.modellweg.as_ref().map(Kind::pid)),
    ] {
        let pid = pid.ok_or(Fehler::Intern)?;
        kinder
            .spuren
            .schreiben(&lage.startordner.join(name), format!("{pid}\n").as_bytes())
            .map_err(|_| Fehler::Intern)?;
    }
    Ok(())
}

/// The folders the enclosure must not meet: vault, log, the folder of the start file, state folder, the folder of the
/// conversations (the state folder of the harness may lie below it, never be it), run folder, the
/// counting folder of a trial run and, whatever the installation does, the folder of every key file and the folder of
/// the settings file. Each folder once; the root is never one of them.
#[must_use]
pub fn geschuetzte_ordner(
    k: &Konfig,
    startordner: &Path,
    zaehlordner: Option<&Path>,
) -> Vec<PathBuf> {
    let mut liste = vec![
        k.vault.clone(),
        k.protokoll.clone(),
        startordner.to_path_buf(),
        k.zustand.clone(),
        k.gespraeche.clone(),
        k.laufzeit.clone(),
    ];
    liste.extend(zaehlordner.map(Path::to_path_buf));
    let mut dateiordner: Vec<PathBuf> = k
        .schluessel
        .values()
        .map(PathBuf::as_path)
        .chain(std::iter::once(k.einstellungen.as_path()))
        .filter_map(Path::parent)
        .filter(|o| o.parent().is_some())
        .map(Path::to_path_buf)
        .collect();
    dateiordner.sort();
    for o in dateiordner {
        if !liste.contains(&o) {
            liste.push(o);
        }
    }
    liste
}

/// Step 8, second part: the session folders (folder of the configuration file 0700 with the file 0600), the
/// conversation ([`gespraech_bereitstellen`]) and the typed description of the enclosure.
/// The configuration files of the harness that the enclosure binds read-only: written into `konfig_ordner` of the session.
fn harness_dateien(lage: &Lage, konfig_ordner: &Path) -> Result<Vec<einschluss::Datei>, Fehler> {
    let k = &lage.konfig;
    let harness_name = lage.start.harness();
    let intern = |_| Fehler::Intern;
    let mut dateien_liste = Vec::new();
    if let (Some(ziel), Some(inhalt)) = (
        harness::datei_ziel(harness_name),
        harness::datei_text(
            harness_name,
            lage.start.modell(),
            &k.programme.such_mcp,
            start::effort(&lage.start, &lage.einst),
            lage.denkt,
        ),
    ) {
        dateien::ordner_neu(konfig_ordner).map_err(intern)?;
        let name = Path::new(ziel)
            .file_name()
            .ok_or(Fehler::Intern)?
            .to_owned();
        let quelle = konfig_ordner.join(name);
        // the first file of pi names its provider, not a server: the entry of the hub goes into its MCP file below
        let inhalt = if harness_name == einschluss::HARNESS_PI {
            inhalt
        } else {
            harness::mit_werkbank(harness_name, &inhalt, lage.mcp_shim.as_deref())
                .ok_or(Fehler::Intern)?
        };
        // with the block `harness` opencode offers only its shell and the search tool (contract 1, "Sperre des Lesewerkzeugs")
        let inhalt = if harness_name == einschluss::HARNESS_OPENCODE && lage.einst.harness_block() {
            harness::opencode_mit_werkzeugsperre(&inhalt).ok_or(Fehler::Intern)?
        } else {
            inhalt
        };
        dateien::datei_neu(&quelle, inhalt.as_bytes()).map_err(intern)?;
        dateien_liste.push(einschluss::Datei {
            quelle,
            ziel: k.heim.join(ziel),
        });
    }
    if harness_name == einschluss::HARNESS_PI {
        // the second file of pi: its MCP file with the search tool of the session, read-only like the first
        let quelle = konfig_ordner.join(PI_MCP_NAME);
        let inhalt = harness::mit_werkbank(
            harness_name,
            &harness::pi_mcp(&k.programme.such_mcp),
            lage.mcp_shim.as_deref(),
        )
        .ok_or(Fehler::Intern)?;
        dateien::datei_neu(&quelle, inhalt.as_bytes()).map_err(intern)?;
        dateien_liste.push(einschluss::Datei {
            quelle,
            ziel: k.heim.join(harness::PI_MCP_ZIEL),
        });
    }
    // the files with a fixed content of the protection of the configuration (`settings.json` and `auth.json` of pi), read-only like
    // the rest
    for (ziel, inhalt) in
        harness::konfigschutz_unix(harness_name).map_or(&[][..], |s| s.platzhalter)
    {
        let name = Path::new(ziel)
            .file_name()
            .ok_or(Fehler::Intern)?
            .to_owned();
        let quelle = konfig_ordner.join(name);
        dateien::datei_neu(&quelle, inhalt.as_bytes()).map_err(intern)?;
        dateien_liste.push(einschluss::Datei {
            quelle,
            ziel: k.heim.join(ziel),
        });
    }
    Ok(dateien_liste)
}

/// The program of the harness of the start, once it is ready: executable, its gate and its search server in place, and for
/// opencode a measured version; otherwise the start ends here (`HarnessFehlt`, for opencode in the step of its version).
fn harness_programm<'a>(k: &'a Konfig, harness_name: &str) -> Result<&'a Path, Fehler> {
    let programm = k.harness.get(harness_name).ok_or(Fehler::HarnessFehlt)?;
    if !ausfuehrbar(programm)
        || !gate_bereit(&k.gate, harness_name)
        || !such_mcp_bereit(&k.programme.such_mcp, harness_name)
    {
        return Err(Fehler::HarnessFehlt);
    }
    if harness_name == einschluss::HARNESS_OPENCODE
        && !opencode_fassung_gut(programm, k.gate.opencode_soll())
    {
        return Err(Fehler::HarnessFehlt.im_schritt(crate::fehler::Schritt::OpencodeFassung));
    }
    Ok(programm.as_path())
}

fn beschreibung_bauen(
    lage: &Lage,
    umgebung: &Umgebung,
    sockel: &Path,
    cloud: Option<&CloudTeile>,
    verteilung: Option<einschluss::Verteilung>,
    paket: Option<einschluss::Paket>,
    kinder: &mut Kinder,
) -> Result<einschluss::Beschreibung, Fehler> {
    let k = &lage.konfig;
    let harness_name = lage.start.harness();
    let programm = harness_programm(k, harness_name)?;
    let sitzung = k.sitzungen.join(lage.start.sitzung());
    let konfig_ordner = sitzung.join("konfig");
    // the folder of a session is made once: a session that ran before (or was refused after this step) has it already
    dateien::ordner_neu(&sitzung).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => Fehler::SitzungBelegt,
        _ => Fehler::Intern,
    })?;
    // recorded as soon as it exists, so a later fault removes it again (and a refused name never)
    kinder.sitzung = Some(sitzung.clone());
    let mut dateien_liste = harness_dateien(lage, &konfig_ordner)?;
    let daten = gate_einrichten(lage, &konfig_ordner, &mut dateien_liste)?;
    let modell_socket = sockel.join("modell.sock");
    // the second data file of copilot after the policy of the gate (contract 1, "Konfigurationsorte von copilot")
    let daten = copilot_verwaltung_anfuegen(
        daten,
        harness_name,
        &konfig_ordner,
        &k.programme.such_mcp,
        lage.mcp_shim.as_deref(),
    )?;
    let lokal = lage.route()?.art() == Routenart::Lokal;
    let cloud_teil = match (cloud, verteilung) {
        (Some(c), Some(v)) => Some(einschluss::Cloud {
            weiterreicher: modell_socket.clone(),
            weiter_programm: k.programme.weiter.clone(),
            bundle: c.bundle.clone(),
            verteilung: v,
        }),
        _ => None,
    };
    let term = term_wert(umgebung.term.clone());
    let geschuetzt = geschuetzte_ordner(
        k,
        &lage.startordner,
        lage.start.marker().map(|m| Path::new(m.ordner())),
    );
    let system = einschluss::System::vom_host()
        .unwrap_or_else(|_| einschluss::System::usr_merge(rustix::process::geteuid().as_raw()));
    // the tool cell (contract 1, "Werkzeug-Zelle"): the package root of every harness of the configuration
    // a package form whose root is not measured ends the start (OPEN Z-W1, fail closed)
    let zelle_verboten = harness::zelle_verboten_echt(
        k.harness.iter().map(|(n, p)| (n.as_str(), p.as_path())),
        &[Path::new("/usr"), lage.ordner.as_path()]
            .into_iter()
            .chain(k.programmordner.iter().map(PathBuf::as_path))
            .collect::<Vec<_>>(),
    )
    .map_err(Fehler::HarnessFormUngemessen)?;
    // a harness whose own read tools are not switched off reaches the forbidden places outside the cell; with the block
    // `harness` in the settings only such a harness starts (contract 1, "Sperre des Lesewerkzeugs"; fail closed)
    if let Some(wort) = harness::lesewerkzeug_offen(
        harness_name,
        lage.einst.harness_block(),
        !zelle_verboten.is_empty(),
    ) {
        return Err(Fehler::HarnessFormUngemessen(wort));
    }
    // the last thing before the description: a conversation is never made for a start that fails before this point
    let (zustand, gespraech_ordner, sitzungsoption) =
        gespraech_bereitstellen(lage, &sitzung, &mut kinder.umbenannt)?;
    let argv = harness_argv(lage, programm, &sitzungsoption);
    // pi starts only untrusted and without other extensions: the MCP file of the working folder holds `!` values the
    // cell can write (review 14.12.2026, M2, fail closed)
    if let Some(wort) = harness::pi_argv_ungeprueft(lage.start.harness(), &argv) {
        return Err(Fehler::HarnessFormUngemessen(wort));
    }
    Ok(einschluss::Beschreibung {
        harness: harness_name.to_owned(),
        arbeitsordner: lage.ordner.clone(),
        programmordner: k.programmordner.clone(),
        zustand: einschluss::Zustand {
            host: zustand,
            name: harness::zustand_name(harness_name).to_owned(),
            fortsetzen: lage.fortsetzung.is_some(),
            gespraech: gespraech_ordner,
        },
        heim: k.heim.clone(),
        such_socket: sockel.join("such.sock"),
        modell_socket: cloud_teil.is_none().then(|| modell_socket.clone()),
        anfordern_socket: None,
        gate_socket: lage.gate_kanal.clone(),
        mcp_socket: lage.mcp_hub.clone(),
        lokal_weiter: lokal.then(|| k.programme.weiter.clone()),
        cloud: cloud_teil,
        paket,
        dateien: dateien_liste,
        daten,
        umgebung: einschluss::Umgebung {
            home: text(&k.heim),
            path: k.path.clone(),
            term,
            lang: "C.UTF-8".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt,
        argv,
        marke_vorlader: None,
        // step 6g sets it after this step
        git: None,
        system,
        zelle_verboten,
    })
}

/// The argv of the harness of step 8 ([`harness::argv`]) with the options of the gate ([`crate::gate::argv_ergaenzen`]).
fn harness_argv(lage: &Lage, programm: &Path, sitzungsoption: &[String]) -> Vec<String> {
    let harness_name = lage.start.harness();
    let mut argv = harness::argv(
        harness_name,
        programm,
        lage.start.modell(),
        &lage.konfig.heim,
        lage.einst.copilot_ohne_rueckfrage(),
        start::effort(&lage.start, &lage.einst),
        sitzungsoption,
    );
    // the adviser after stage 15b, which only `claude` passes (contract `modellwahl`, section 10)
    if let Some(berater) = lage.start.berater() {
        argv.extend(["--advisor".to_owned(), berater.to_owned()]);
    }
    // only `pi` takes the options of the gate; the check reads the recall shell for it alone
    let recall = harness_name == einschluss::HARNESS_PI && pi_recall_bereit(&lage.konfig.gate);
    crate::gate::argv_ergaenzen(&mut argv, harness_name, &lage.konfig.gate, recall);
    // the options of the protection of the configuration close places of the runtime; they stand at the end
    if let Some(s) = harness::konfigschutz_unix(harness_name) {
        argv.extend(s.optionen.iter().map(|o| (*o).to_owned()));
    }
    // with the block `harness` the switches of the own read tools follow; they do not lift the lock of the read tool
    // (contract 1, "Sperre des Lesewerkzeugs")
    if lage.einst.harness_block() {
        argv.extend(harness::werkzeug_schalter(harness_name));
    }
    argv
}

/// Step 8, after the data files of the gate: for `copilot` its managed settings ([`harness::copilot_verwaltet`]), written
/// into the folder of the configuration files of the session (0600, [`COPILOT_VERWALTET_NAME`]) and appended as its second
/// data file at [`einschluss::COPILOT_VERWALTET_ZIEL`]. They hold the path of `such_mcp`, so they come from no fixed file
/// of the installation (contract 1, "Konfigurationsorte von copilot"). Any other harness keeps `daten` as it is.
fn copilot_verwaltung_anfuegen(
    mut daten: Vec<einschluss::Daten>,
    harness_name: &str,
    konfig_ordner: &Path,
    such_mcp: &Path,
    shim: Option<&Path>,
) -> Result<Vec<einschluss::Daten>, Fehler> {
    if harness_name == einschluss::HARNESS_COPILOT {
        let quelle = konfig_ordner.join(COPILOT_VERWALTET_NAME);
        let inhalt =
            harness::mit_werkbank(harness_name, &harness::copilot_verwaltet(such_mcp), shim)
                .ok_or(Fehler::Intern)?;
        dateien::datei_neu(&quelle, inhalt.as_bytes()).map_err(|_| Fehler::Intern)?;
        daten.push(einschluss::Daten {
            quelle,
            ziel: PathBuf::from(einschluss::COPILOT_VERWALTET_ZIEL),
        });
    }
    Ok(daten)
}

/// The name of the managed settings of `copilot` in the folder of the configuration files of the session.
pub const COPILOT_VERWALTET_NAME: &str = "copilot-managed-settings.json";

/// Step 8, the recall shell of `pi` (contract `brain-hooks`, section 4.7; contract 1, "Einrichtung des Gate"): `true`
/// when the configuration names one, it is a file after [`crate::gate::datei_gut`] (checked with `lstat`, no link) and
/// its sha256 is [`crate::gate::PI_RECALL_SHA256`]. Fail-safe: `false` leaves only the recall out, the start goes on.
fn pi_recall_bereit(gate: &crate::gate::Gate) -> bool {
    gate.pi_recall.as_deref().is_some_and(|r| {
        datei_ohne_verweis_gut(r, false)
            && huelle_summe(r).is_some_and(|s| s == crate::gate::PI_RECALL_SHA256)
    })
}

/// Step 8, the gate (contract `gate`, section 8; contract 1, "Einrichtung des Gate"): `true` when the gate program (for
/// `claude`, whose managed settings name it) or the gate program and the file of the harness are files after [`crate::gate::datei_gut`]
/// (checked with `lstat`, no link); for `pi` also the sha256 of its shell is [`crate::gate::Gate::pi_sha256`], and its
/// preloader ([`crate::gate::Gate::pi_vorlader`]) is such a file with [`crate::gate::PI_VORLADER_SHA256`]. A missing
/// gate ends the start as `lauf.harness_fehlt` (A165).
fn gate_bereit(gate: &crate::gate::Gate, harness: &str) -> bool {
    if harness == einschluss::HARNESS_CLAUDE {
        return datei_ohne_verweis_gut(&gate.programm, true);
    }
    gate.datei(harness).is_none_or(|datei| {
        datei_ohne_verweis_gut(&gate.programm, true) && datei_ohne_verweis_gut(datei, false)
    }) && (harness != einschluss::HARNESS_PI
        || (huelle_summe(&gate.pi_huelle).is_some_and(|s| s == gate.pi_sha256)
            && datei_ohne_verweis_gut(&gate.pi_vorlader(), false)
            && huelle_summe(&gate.pi_vorlader())
                .is_some_and(|s| s == crate::gate::PI_VORLADER_SHA256)))
}

/// A file of step 8 read with `lstat` (no link followed) after [`crate::gate::datei_gut`]; `programm` also asks for the
/// bit to execute of its owner.
fn datei_ohne_verweis_gut(pfad: &Path, programm: bool) -> bool {
    use std::os::unix::fs::MetadataExt;
    let eigen = rustix::process::geteuid().as_raw();
    std::fs::symlink_metadata(pfad).is_ok_and(|m| {
        crate::gate::datei_gut(m.file_type().is_file(), m.mode(), m.uid(), eigen, programm)
    })
}

/// Contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 6: the session takes the hub only for a harness with an MCP
/// file (`pi`, `opencode`, `copilot`, `claude`) and only when the shim beside `programme.such_mcp` is a program after the rule of the
/// gate program ([`datei_ohne_verweis_gut`]). Otherwise it starts without the hub: no socket in the enclosure, no entry `werkbank`
/// (fail closed, never a direct server).
fn hub_annehmen(lage: &mut Lage, hub: &Path) {
    let shim = lage
        .konfig
        .programme
        .such_mcp
        .with_file_name(harness::WERKBANK_SHIM);
    let mit_mcp = [
        einschluss::HARNESS_PI,
        einschluss::HARNESS_OPENCODE,
        einschluss::HARNESS_COPILOT,
        einschluss::HARNESS_CLAUDE,
    ]
    .contains(&lage.start.harness());
    if mit_mcp && datei_ohne_verweis_gut(&shim, true) {
        lage.mcp_hub = Some(hub.to_path_buf());
        lage.mcp_shim = Some(shim);
    }
}

/// Step 8, the program of the search tool (contract 1, "Programm der Wissenssuche in Schritt 8"): for `pi`, `opencode`,
/// `copilot` and `claude` the program `programme.such_mcp` of the configuration must be a program after the rule of the gate
/// program ([`datei_ohne_verweis_gut`]: `lstat`, regular file, no link, executable for its owner). `true` for every other
/// harness. A missing program ends the start as `lauf.harness_fehlt` before anything is handed over.
fn such_mcp_bereit(such_mcp: &Path, harness: &str) -> bool {
    ![
        einschluss::HARNESS_PI,
        einschluss::HARNESS_OPENCODE,
        einschluss::HARNESS_COPILOT,
        einschluss::HARNESS_CLAUDE,
    ]
    .contains(&harness)
        || datei_ohne_verweis_gut(such_mcp, true)
}

/// Step 8, the fixed version of `opencode` (contract 1, section opencode; decision of the orchestrator, 13.12.2026): the program
/// `programm` is opened once, without following a link and without blocking (`O_NOFOLLOW | O_NONBLOCK`). On that open descriptor
/// it is a file after [`crate::gate::datei_gut`] (regular, owned by root or the own user, writable for no group and no other user,
/// executable for its owner) of at most [`crate::gate::OPENCODE_MAX`] bytes, and the sha256 of exactly that descriptor
/// ([`strom_summe`]) is `soll`, the fixed sum of [`crate::gate::Gate::opencode_soll`]. The rule of the owner guards the time
/// between this check and the start: only root or the own user can write the file. `false` for every fault.
fn opencode_fassung_gut(programm: &Path, soll: &str) -> bool {
    use rustix::fs::{Mode, OFlags};
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let Ok(fd) = rustix::fs::open(
        programm,
        OFlags::NOFOLLOW
            .union(OFlags::NONBLOCK)
            .union(OFlags::CLOEXEC),
        Mode::empty(),
    ) else {
        return false;
    };
    let datei = std::fs::File::from(fd);
    let eigen = rustix::process::geteuid().as_raw();
    datei.metadata().is_ok_and(|m| {
        crate::gate::datei_gut(m.file_type().is_file(), m.mode(), m.uid(), eigen, true)
            && m.len() <= crate::gate::OPENCODE_MAX
    }) && strom_summe(
        datei.take(crate::gate::OPENCODE_MAX + 1),
        crate::gate::OPENCODE_MAX,
    )
    .is_some_and(|s| s == soll)
}

/// The sha256 in lower-case hex of what `quelle` gives, at most `max` bytes: read in pieces of 1 MiB into a buffer of its own and
/// hashed piece by piece by openssl (`openssl::sha::Sha256`, with the SHA instructions of the CPU), so the content never stands
/// in memory as a whole. Measured on the Linux test machine (contract 1, section opencode): 127 to 129 ms for the 214386864 bytes
/// of the program of 1.19.5, against 1.1 s of the own sha256 of the product. `None` for a read error and for more than `max`
/// bytes. Linux only: lauf has openssl on Linux only (Cargo.toml); the other systems take the sum below.
#[cfg(target_os = "linux")]
fn strom_summe(mut quelle: impl std::io::Read, max: u64) -> Option<String> {
    let mut summe = openssl::sha::Sha256::new();
    let mut puffer = vec![0u8; 1 << 20];
    let mut gelesen = 0u64;
    loop {
        let n = match quelle.read(&mut puffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        gelesen = gelesen.saturating_add(u64::try_from(n).ok()?);
        if gelesen > max {
            return None;
        }
        summe.update(puffer.get(..n)?);
    }
    let mut hex = String::with_capacity(64);
    for b in summe.finish() {
        hex.push(char::from(b"0123456789abcdef"[usize::from(b >> 4)]));
        hex.push(char::from(b"0123456789abcdef"[usize::from(b & 15)]));
    }
    Some(hex)
}

/// The same sum outside Linux, where lauf has no openssl (Cargo.toml): at most `max` bytes of `quelle` read once
/// ([`crate::konfig_form::begrenzt_lesen`]) and hashed by the own sha256 of the product ([`formate::kette::sha256_hex`]),
/// like [`huelle_summe`]. The program then stands in memory once; the own sha256 took 1.1 s for the 214386864 bytes of the
/// program of 1.19.5. `None` for a read error and for more than `max` bytes.
#[cfg(not(target_os = "linux"))]
fn strom_summe(quelle: impl std::io::Read, max: u64) -> Option<String> {
    crate::konfig_form::begrenzt_lesen(quelle, max)
        .map(|inhalt| formate::kette::sha256_hex(&inhalt))
}

/// The sha256 of the shell at `pfad` in lower-case hex, read without following a link and at most
/// [`crate::gate::HUELLE_MAX`] bytes; `None` for every fault.
fn huelle_summe(pfad: &Path) -> Option<String> {
    use rustix::fs::{Mode, OFlags};
    // read only: `RDONLY` is no bit of its own
    let fd = rustix::fs::open(pfad, OFlags::NOFOLLOW.union(OFlags::CLOEXEC), Mode::empty()).ok()?;
    crate::konfig_form::begrenzt_lesen(std::fs::File::from(fd), crate::gate::HUELLE_MAX)
        .map(|inhalt| formate::kette::sha256_hex(&inhalt))
}

/// The name of the state folder of the pre-run of `pi` in the session folder: new and empty for the pre-run, removed after
/// it, so the start finds its own state folder empty.
pub const VORLAUF_ZUSTAND: &str = "vorlauf";

/// Step 8, the pre-run of `pi` (contract 1, "Einrichtung des Gate"; [`crate::gate`]): the description of the start with
/// the argv of the pre-run, started like the start itself but as a plain child with its own lifeline, at most
/// [`crate::gate::VORLAUF_FRIST`]. Its state folder is a new empty folder [`VORLAUF_ZUSTAND`] in the session folder,
/// without the folder of the conversation; `bwrap` makes mount points in a writable bind and `pi` may write its state,
/// and the start needs its own state folder empty. The folder is removed after the pre-run. Nothing for every other
/// harness.
///
/// # Errors
/// `lauf.harness_fehlt` when the pre-run cannot be started, runs out of time, or ends otherwise than by
/// [`crate::gate::vorlauf_gut`]; `lauf.intern` when its state folder cannot be made.
fn pi_vorlauf(lage: &Lage, platz: &mut Platz, b: &einschluss::Beschreibung) -> Result<(), Fehler> {
    if b.harness != einschluss::HARNESS_PI {
        return Ok(());
    }
    let mut v = b.clone();
    v.argv = lage
        .konfig
        .gate
        .vorlauf_argv(b.argv.first().ok_or(Fehler::HarnessFehlt)?);
    v.anfordern_socket = None;
    // the channel of the mark (contract 1, addendum "Kanal der Marke"): a new one-time value, its preloader next to the shell
    v.marke_vorlader = Some(lage.konfig.gate.pi_vorlader());
    let wert = marke::zufall_kennung().ok_or(Fehler::Intern)?;
    let zustand = lage
        .konfig
        .sitzungen
        .join(lage.start.sitzung())
        .join(VORLAUF_ZUSTAND);
    dateien::ordner_neu(&zustand).map_err(|_| Fehler::Intern)?;
    v.zustand.host.clone_from(&zustand);
    v.zustand.gespraech = None;
    v.zustand.fortsetzen = false;
    let ergebnis = kurz_fahren(lage, platz, &v, Some(&wert), crate::gate::VORLAUF_FRIST)
        .and_then(|ende| vorlauf_ende(ende, &wert));
    // by name and through descriptors, never through a link, like the session folder
    let _ = dateien::ordner_entfernen(&zustand);
    ergebnis
}

/// A short enclosure with the description `v`: the delivered build through the starter, the test build through `bwrap` after the
/// checks of the starter. `wert` is the value of the channel of the mark, if the run has one. Its end ([`uebergabe::vorlauf`]).
///
/// # Errors
/// The fault of a check of the test build (`lauf.ordner_fehlt`, `lauf.einschluss_fehlt`).
#[cfg_attr(not(feature = "pruefbau"), allow(clippy::unnecessary_wraps))]
fn kurz_fahren(
    lage: &Lage,
    platz: &mut Platz,
    v: &einschluss::Beschreibung,
    wert: Option<&str>,
    frist: std::time::Duration,
) -> Result<uebergabe::KurzEnde, Fehler> {
    #[cfg(not(feature = "pruefbau"))]
    let ende = {
        let _ = lage;
        uebergabe::vorlauf(
            platz,
            Some(einschluss::beschreibung_schreiben(v).as_bytes()),
            wert,
            einschluss::starter::start_befehl(Path::new(einschluss::starter::STARTER_PFAD)),
            frist,
        )
    };
    // the test build checks like the starter, which checks every call (`uebergabe::bwrap_halten`)
    #[cfg(feature = "pruefbau")]
    let ende = {
        let mut profil = einschluss::Profil::bauen(v).map_err(|_| Fehler::EinschlussFehlt)?;
        if let Some(bwrap) = lage.konfig.bwrap.as_deref() {
            profil = profil.mit_bwrap(bwrap.to_path_buf());
        }
        if let Some(zelle) = lage.konfig.zelle.as_deref() {
            profil = profil.mit_zelle(zelle);
        }
        // the reserved places of the data files go free before the check: its test run lays the data files on the
        // same numbers (`einschluss::Profil::vorpruefen`), and so does the pre-run below
        platz.daten_freigeben();
        match profil.vorpruefen() {
            Ok(()) => {}
            Err(einschluss::Fehler::ArbeitsordnerFehlt) => return Err(Fehler::OrdnerFehlt),
            Err(_) => return Err(Fehler::EinschlussFehlt),
        }
        // the data files on their descriptors, as the starter lays them, until the pre-run has ended
        let _daten = profil.daten_legen().map_err(|_| Fehler::EinschlussFehlt)?;
        uebergabe::vorlauf(platz, None, wert, profil.befehl(), frist)
    };
    Ok(ende)
}

/// The fault of the end of the pre-run of `pi`: none after [`crate::gate::vorlauf_gut`]; `lauf.einschluss_fehlt` when
/// the starter refused with its own line, as the start itself would end; `lauf.harness_fehlt` for every other end.
fn vorlauf_ende(ende: uebergabe::KurzEnde, wert: &str) -> Result<(), Fehler> {
    match ende {
        Some((rc, fehler)) if crate::gate::vorlauf_gut(rc, &fehler, wert) => Ok(()),
        Some((_, fehler)) if fehler.starts_with(crate::git_holen::STARTER_ABBRUCH) => {
            Err(Fehler::EinschlussFehlt)
        }
        _ => Err(Fehler::HarnessFehlt),
    }
}

/// Step 8, the data files of the gate: for `copilot` the policy of the installation at
/// [`einschluss::COPILOT_POLICY_ZIEL`], with the report channel of the gate (`Lage::gate_kanal`) instead the policy
/// [`crate::gate::copilot_policy_mit_kanal`], written exclusively into the folder of the configuration files of the session
/// (0600, [`crate::gate::COPILOT_POLICY_KANAL_NAME`]; contract 1, "Meldekanal des Gate", point 3); for `opencode` the system configuration with the shell as plugin
/// ([`crate::gate::Gate::opencode_konfig`]), written into the folder of the configuration files of the session (0600),
/// at [`einschluss::OPENCODE_KONFIG_ZIEL`], and the lock file [`einschluss::OPENCODE_SPERRE`] in `dateien`, so opencode
/// does not wait for npm; for `claude` its managed settings with the hook of the gate ([`harness::claude_verwaltet`]), written
/// the same way ([`CLAUDE_VERWALTET_NAME`]), at [`einschluss::CLAUDE_VERWALTET_ZIEL`]. No data file for any other harness.
fn gate_einrichten(
    lage: &Lage,
    konfig_ordner: &Path,
    dateien_liste: &mut Vec<einschluss::Datei>,
) -> Result<Vec<einschluss::Daten>, Fehler> {
    let gate = &lage.konfig.gate;
    let heim = &lage.konfig.heim;
    let kanal = lage.gate_kanal.is_some();
    match lage.start.harness() {
        "copilot" if kanal => {
            let quelle = konfig_ordner.join(crate::gate::COPILOT_POLICY_KANAL_NAME);
            dateien::datei_neu(&quelle, crate::gate::copilot_policy_mit_kanal().as_bytes())
                .map_err(|_| Fehler::Intern)?;
            Ok(vec![einschluss::Daten {
                quelle,
                ziel: PathBuf::from(einschluss::COPILOT_POLICY_ZIEL),
            }])
        }
        "copilot" => Ok(vec![einschluss::Daten {
            quelle: gate.copilot_policy.clone(),
            ziel: PathBuf::from(einschluss::COPILOT_POLICY_ZIEL),
        }]),
        "opencode" => {
            let quelle = konfig_ordner.join(GATE_OPENCODE_NAME);
            dateien::datei_neu(&quelle, gate.opencode_konfig().as_bytes())
                .map_err(|_| Fehler::Intern)?;
            let sperre = konfig_ordner.join(GATE_SPERRE_NAME);
            dateien::datei_neu(&sperre, einschluss::OPENCODE_SPERRE_INHALT.as_bytes())
                .map_err(|_| Fehler::Intern)?;
            dateien_liste.push(einschluss::Datei {
                quelle: sperre,
                ziel: heim.join(einschluss::OPENCODE_SPERRE),
            });
            Ok(vec![einschluss::Daten {
                quelle,
                ziel: PathBuf::from(einschluss::OPENCODE_KONFIG_ZIEL),
            }])
        }
        einschluss::HARNESS_CLAUDE => {
            let quelle = konfig_ordner.join(CLAUDE_VERWALTET_NAME);
            let such_mcp = &lage.konfig.programme.such_mcp;
            let inhalt = harness::mit_werkbank(
                einschluss::HARNESS_CLAUDE,
                &harness::claude_verwaltet(such_mcp, &gate.programm),
                lage.mcp_shim.as_deref(),
            )
            .ok_or(Fehler::Intern)?;
            dateien::datei_neu(&quelle, inhalt.as_bytes()).map_err(|_| Fehler::Intern)?;
            Ok(vec![einschluss::Daten {
                quelle,
                ziel: PathBuf::from(einschluss::CLAUDE_VERWALTET_ZIEL),
            }])
        }
        _ => Ok(Vec::new()),
    }
}

/// The name of the managed settings of `claude` in the folder of the configuration files of the session.
pub const CLAUDE_VERWALTET_NAME: &str = "claude-managed-settings.json";

/// The name of the system configuration of `opencode` in the folder of the configuration files of the session; never
/// the name of its own configuration file (`opencode.json`).
pub const GATE_OPENCODE_NAME: &str = "gate-opencode.json";

/// The name of the MCP file of `pi` ([`harness::PI_MCP_ZIEL`]) in the folder of the configuration files of the session.
pub const PI_MCP_NAME: &str = "mcp.json";

/// The name of the lock file of `opencode` ([`einschluss::OPENCODE_SPERRE`]) in the folder of the configuration files
/// of the session.
pub const GATE_SPERRE_NAME: &str = "package-lock.json";

/// Step 8, the conversation (contract 1, "Ablage des Gesprächs"). Returns the state folder of the harness, the folder of
/// the conversation and the session option of the start form.
///
/// The state folder of the harness is always the empty `zustand` in the session folder, which the watcher removes at
/// the end: what a session writes there as a setting never reaches a later one (contract 1, "Gespräch und
/// Einstellungen im Zustandsordner", OPEN 34). Only the folder of the conversation passes on; the enclosure binds it at
/// the place of the conversation of the harness inside the state folder.
/// - Continuing: renames `gespraeche/<fortsetzung_von>` to `gespraeche/<sitzung>` without replacing (and records the
///   old key in `umbenannt`, so a later fault renames it back); the option to continue with the key of step 5d.
/// - New start of version 2: makes `gespraeche/<sitzung>` exclusively with `gespraech.json` (a new UUID v4) and the
///   empty folder of the conversation; `--session-id <uuid>`.
/// - New start of version 2 of a harness without an option to continue (`opencode`): the same folder with
///   `gespraech.json` without a key (`kennung` `null`) and the empty folder of the conversation; no session option.
/// - Start of version 1: makes `gespraeche/<sitzung>` with `gespraech.json` (`kennung` `null`) only; no folder of the
///   conversation and no session option.
fn gespraech_bereitstellen(
    lage: &Lage,
    sitzung_ordner: &Path,
    umbenannt: &mut Option<String>,
) -> Result<(PathBuf, Option<PathBuf>, Vec<String>), Fehler> {
    let k = &lage.konfig;
    let start = &lage.start;
    let neu = |kennung: Option<String>| gespraech::Gespraech {
        harness: start.harness().to_owned(),
        arbeitsordner: start.arbeitsordner().to_owned(),
        route: start.route().to_owned(),
        kunde: start.kunde().map(str::to_owned),
        kennung,
    };
    let zustand = sitzung_ordner.join("zustand");
    dateien::ordner_neu(&zustand).map_err(|_| Fehler::Intern)?;
    if let Some(f) = &lage.fortsetzung {
        let optionen =
            harness::fortsetzen_optionen(start.harness(), &f.kennung).ok_or(Fehler::Intern)?;
        let ordner = gespraech::uebernehmen(&k.gespraeche, &f.alt, start.sitzung())?;
        *umbenannt = Some(f.alt.clone());
        return Ok((zustand, Some(ordner.join(gespraech::ZUSTAND)), optionen));
    }
    if start.fassung() == 2 && harness::fortsetzen_optionen(start.harness(), "").is_none() {
        // a harness that takes no key from outside (opencode): its conversation is kept at its place, without a key and
        // without a session option, so it cannot be continued (5d.3a) and never restarts silently
        let ordner = gespraech::anlegen(&k.gespraeche, start.sitzung(), &neu(None), true)?;
        return Ok((zustand, Some(ordner.join(gespraech::ZUSTAND)), Vec::new()));
    }
    if start.fassung() == 2 {
        let kennung = gespraech::neue_kennung().ok_or(Fehler::Intern)?;
        let ordner = gespraech::anlegen(
            &k.gespraeche,
            start.sitzung(),
            &neu(Some(kennung.clone())),
            true,
        )?;
        return Ok((
            zustand,
            Some(ordner.join(gespraech::ZUSTAND)),
            harness::neu_optionen(&kennung),
        ));
    }
    gespraech::anlegen(&k.gespraeche, start.sitzung(), &neu(None), false)?;
    Ok((zustand, None, Vec::new()))
}

#[cfg(test)]
mod tests;

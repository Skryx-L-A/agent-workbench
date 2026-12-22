//! The start under Windows (contract 8, sections 4 and 17a, addendum E1): mode 1 (`openai-lokal`) with the entrance over TCP,
//! and mode 2 (`kopf-einsetzen`), the exit, after section 17a.10 (`vorbereiten_zwei`). Mode 2 is built only for
//! `x86_64-pc-windows-gnu`, the target of the delivery; under msvc the call refuses it as not built (`mw.betriebsart_unbekannt`,
//! 64; section 17a.10, point 9).
//! Built only under Windows; the steps reuse the parts every system shares ([`crate::anlauf`]) and the entrance
//! ([`crate::eingang`]), both tested on the Mac.
//!
//! The steps in their order:
//! - **Stage 0:** no variable of OpenSSL (`mw.umgebung_unsicher`, 78); then the certificate of the run from
//!   `WB_MODELLWEG_SCHEIN` (section 17a.3, point "Schein je Anfrage"): missing or of another form is `mw.aufruf` (64); the
//!   variable is then removed from the own environment through `winsys`, and a variable that stays is `mw.umgebung_rest` (78).
//! - **Step 1:** the core image step of `winsys` (section 17a.2, decision of the orchestrator, 01.12.2026, E5): the exclusion
//!   from Windows Error Reporting and the key `LocalDumps\modellweg.exe` with `DumpCount` 0; a refusal is `mw.kernabbild`
//!   (5) with the line `mw.kernabbild_grund: <code of winsys>`, before any file is read and any port bound
//!   ([`crate::anlauf::anfang_windows_mit_schein`]). No signal handler and no death signal: the job of the starter with
//!   `KILL_ON_JOB_CLOSE` ends this process with the run (section 17a.2). Then the call; `--socket` and `--socket-rechte` are
//!   unknown here (`mw.aufruf`).
//! - **Step 3:** mode 1 reads the key file with the check of the access list (section 17a.7, `mw.schluessel_datei`, 78); mode 2
//!   asks the service part per bound target (section 17a.10, point 2).
//! - **Steps 4 to 6:** as under Unix (protocol folder, trial run, resolution of the target). The count file of a trial run is
//!   not built under Windows (`mw.zaehlung_fehler`, 74).
//! - **Step 7:** the session port ([`crate::eingang::binden`]); no pair after five attempts is `mw.socket_belegt` (74).
//! - **Steps 8 and 9:** the line of a trial run on stderr, then `{"bereit":true,"port":<n>}` and LF on stdout.
//!
//! After readiness one thread per listener accepts; each connection gets its thread, which checks the peer before the
//! first byte and only then serves the request; the request must carry the certificate ([`crate::dienst::Lage::schein`]; in
//! mode 2 the `CONNECT`, section 17a.10, point 2).

use std::ffi::OsString;
use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
#[cfg(target_env = "gnu")]
use std::time::Instant;

pub use crate::anlauf::{
    Abbruch, PROBELAUF_ZEILE, PROGRAMM, Startfehler, UMGEBUNG_UNSICHER, abbruch_melden,
    abschirmen_windows, anfang_windows, anfang_windows_mit_schein, jetzt_ms, umgebung_sicher,
};
use crate::anlauf::{bereit_melden, fehler, probelauf_starten, schluesselfehler};
use crate::aufruf;
#[cfg(target_env = "gnu")]
use crate::betrieb::Betrieb;
use crate::betrieb::{Faden, Server, Uhr};
use crate::betriebsart::kopf_einsetzen::ausgang;
#[cfg(target_env = "gnu")]
use crate::betriebsart::kopf_einsetzen::{self, weg};
use crate::betriebsart::{ArtOptionen, openai_lokal};
use crate::codes::Code;
use crate::dienst::{Dienst, Lage};
use crate::eingang::{self, Paar, Pruefer, SteuerPipe};
use crate::schein::Schein;
use crate::schluessel;
use crate::tls::{SystemTls, Tls};
#[cfg(target_env = "gnu")]
use crate::tunnel::{Sitzungsdaten, Tunnel};
use crate::ziel::{self, Aufloeser, Fristen, NetzVerbinder};

/// A service behind the entrance: it serves a connection whose peer passed, and writes the line of one that the entrance
/// refused ([`Dienst`] in mode 1, [`Tunnel`] in mode 2).
pub trait Eingangsdienst: Server {
    /// The line of a connection that the entrance closed before its first byte, with the code of the peer.
    fn eingang_abweisen(&self, code: Code);
}

impl Eingangsdienst for Dienst {
    fn eingang_abweisen(&self, code: Code) {
        self.abweisen(code);
    }
}

#[cfg(target_env = "gnu")]
impl Eingangsdienst for Tunnel {
    fn eingang_abweisen(&self, code: Code) {
        self.abweisen_eingang(code.code());
    }
}

/// The state after step 7: the service and its session port, ready for the ready line.
pub struct Bereit {
    /// The service.
    pub dienst: Arc<dyn Eingangsdienst>,
    /// The two listeners of the session port.
    pub paar: Paar,
    /// The session of the call; only a peer of this session is served.
    pub sitzung: String,
    /// Whether this is a trial run (section 9).
    pub probelauf: bool,
}

/// Steps 1 (the call) to 7 under Windows. `schein` is the certificate of the run from stage 0; every request (mode 1) or every
/// `CONNECT` (mode 2) must carry it.
///
/// # Errors
/// The first failing step as [`Abbruch`] (with the code of the holder for step 3 of mode 2).
pub fn vorbereiten(
    args: &[OsString],
    schein: Schein,
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    uhr: Uhr,
) -> Result<Bereit, Abbruch> {
    let a = aufruf::lies(args).map_err(Startfehler::from)?;
    match a.art.clone() {
        ArtOptionen::OpenaiLokal(o) => Ok(vorbereiten_eins(a, o, schein, aufloeser, fristen, uhr)?),
        #[cfg(target_env = "gnu")]
        ArtOptionen::KopfEinsetzen(o) => vorbereiten_zwei(
            a,
            &o,
            schein,
            Box::new(crate::dienstteil::client::verbinden),
            aufloeser,
            fristen,
            uhr,
        ),
    }
}

/// Steps 3 to 7 of mode 1.
fn vorbereiten_eins(
    a: aufruf::Aufruf,
    optionen: openai_lokal::Optionen,
    schein: Schein,
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    uhr: Uhr,
) -> Result<Bereit, Startfehler> {
    // The holder way of mode 1 is Linux only; the call refuses `--halter-ziel` here (section 5.2, addendum of 18.12.2026).
    let datei = optionen
        .schluessel_datei
        .as_ref()
        .ok_or(Startfehler::Aufruf)?;
    let schluessel = Some(schluessel::lies(datei).map_err(schluesselfehler)?);
    if !a.protokoll.is_dir() {
        return Err(Startfehler::ProtokollOrdner);
    }
    let zaehlung = probelauf_starten(&a, &uhr)?;
    let adressen = ziel::aufloesen(&optionen.ziel, &**aufloeser, a.ziel_oeffentlich)
        .map_err(Startfehler::from)?;
    let tls: Option<Box<dyn Tls>> = if optionen.ziel.tls {
        Some(Box::new(SystemTls::neu().map_err(|_| Startfehler::Intern)?))
    } else {
        None
    };
    let verbinder = NetzVerbinder::neu(adressen, optionen.ziel.host.clone(), tls, fristen);
    let paar = eingang::binden().map_err(|_| Startfehler::SocketBelegt)?;
    let probelauf = zaehlung.is_some();
    let sitzung = a.sitzung.clone();
    let lage = Lage {
        art: optionen,
        sitzung: a.sitzung,
        route: a.route,
        protokoll: a.protokoll,
        schluessel,
        halter: None,
        probelauf: zaehlung,
        pfad_voll: a.pfad_voll,
        schein: Some(schein),
    };
    Ok(Bereit {
        dienst: Arc::new(Dienst::neu(lage, Box::new(verbinder), uhr).mit_kosten(a.kosten)),
        paar,
        sitzung,
        probelauf,
    })
}

/// Steps 2 to 7 of mode 2, the exit (section 17a.10, point 2): the target list and both files of the CA with the two checks of
/// `winsys` (the key with `--ca-schluessel -` from the standard input instead, [`schluessel_lesen`]), the approval and the check
/// of the CA as under Linux; per bound target the service part over `verbinden` (5 s for
/// all together); the protocol folder; the trial run (its count file is not built under Windows: `mw.zaehlung_fehler`); no
/// resolution at the start; the session port. The service checks the certificate of the run at every `CONNECT`.
///
/// # Errors
/// The first failing step as [`Abbruch`].
#[cfg(target_env = "gnu")]
pub fn vorbereiten_zwei(
    a: aufruf::Aufruf,
    optionen: &kopf_einsetzen::Optionen,
    schein: Schein,
    verbinden: weg::Verbinden,
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    uhr: Uhr,
) -> Result<Bereit, Abbruch> {
    let (liste, ca) = ausgang::liste_und_ca(
        |p: &Path| schluessel_lesen(p, &optionen.ca_schluessel),
        &optionen.zielliste,
        &optionen.ca_schluessel,
        &optionen.ca_zertifikat,
    )?;
    let angaben = weg::Sitzungsangaben {
        pfad_voll: a.pfad_voll,
        protokoll: a.protokoll.to_string_lossy().into_owned(),
        route: a.route.clone(),
        sitzung: a.sitzung.clone(),
        ziele: ausgang::gebundene_ziele(&liste),
    };
    let pipeweg = weg::Pipeweg::neu(verbinden, &angaben).map_err(|_| Startfehler::Intern)?;
    weg::schritt_3(&pipeweg, &angaben, Instant::now()).map_err(weg::Startabsage::abbruch)?;
    if !a.protokoll.is_dir() {
        return Err(Startfehler::ProtokollOrdner.into());
    }
    let zaehlung = probelauf_starten(&a, &uhr)?;
    let ziel_wege = ausgang::ziel_wege(&liste, aufloeser, fristen, || {
        SystemTls::neu().ok().map(|t| Box::new(t) as Box<dyn Tls>)
    })?;
    let paar = eingang::binden().map_err(|_| Startfehler::SocketBelegt)?;
    let probelauf = zaehlung.is_some();
    let sitzung = a.sitzung.clone();
    let tunnel = Tunnel::mit_weg(
        liste,
        ca,
        ziel_wege,
        Sitzungsdaten {
            sitzung: a.sitzung,
            route: a.route,
            protokoll: a.protokoll,
            probelauf: zaehlung,
            pfad_voll: a.pfad_voll,
        },
        Box::new(pipeweg),
        Some(schein),
        Betrieb::neu(uhr),
    );
    Ok(Bereit {
        dienst: Arc::new(tunnel),
        paar,
        sitzung,
        probelauf,
    })
}

/// [`vorbereiten`], the line of a trial run on stderr and the ready line with the port on stdout.
///
/// # Errors
/// The exit code of the first failing step, after its stderr line.
pub fn starten(
    args: &[OsString],
    schein: Schein,
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    uhr: Uhr,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<Bereit, u8> {
    let bereit = vorbereiten(args, schein, aufloeser, fristen, uhr)
        .map_err(|a| abbruch_melden(stderr, &a))?;
    bereit_melden(
        bereit.probelauf,
        &eingang::bereit_zeile(bereit.paar.port),
        stdout,
        stderr,
    )?;
    Ok(bereit)
}

/// A session file of the exit with the real calls of `winsys` ([`ausgang::lies_geprueft`]: an own file with the read right,
/// then no redirection).
pub fn lies_datei(pfad: &Path) -> Option<Vec<u8>> {
    ausgang::lies_geprueft(
        pfad,
        |p| winsys::eigen_oeffnen(p, winsys::Art::Datei, true),
        winsys::nicht_umgelenkt,
    )
}

/// The files of step 2 of the exit: the key `schluessel` of the call, when it is `-` ([`kopf_einsetzen::SCHLUESSEL_EINGABE`]), from
/// the standard input up to its end, at most [`kopf_einsetzen::SCHLUESSEL_EINGABE_MAX`] bytes within
/// [`kopf_einsetzen::SCHLUESSEL_FRIST`] (section 13.5); every other path with [`lies_datei`]. The standard input is read here
/// once and for nothing else, and the exit starts no process that could inherit it.
#[cfg(target_env = "gnu")]
fn schluessel_lesen(pfad: &Path, schluessel: &Path) -> Option<Vec<u8>> {
    if pfad == schluessel && pfad == Path::new(kopf_einsetzen::SCHLUESSEL_EINGABE) {
        kopf_einsetzen::lies_bis_ende(
            std::io::stdin(),
            kopf_einsetzen::SCHLUESSEL_EINGABE_MAX,
            kopf_einsetzen::SCHLUESSEL_FRIST,
        )
    } else {
        lies_datei(pfad)
    }
}

/// The program under Windows: stage 0 (with the certificate of the run), step 1 (the core image step of `winsys`), the steps,
/// then the service until the job of the starter ends the process. Returns the exit code of a failure before readiness.
pub fn haupt(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    // before the call, the key file and the port: no secret is read before the shield stands; the certificate leaves the
    // environment while this process has a single thread
    let schein = match anfang_windows_mit_schein(
        std::env::var_os,
        |name| winsys::umgebung_entfernen(name).is_ok(),
        winsys::kernabbild_abschirmen,
        stderr,
    ) {
        Ok(s) => s,
        Err(exit) => return exit,
    };
    let bereit = match starten(
        args,
        schein,
        &(Arc::new(ziel::system_aufloeser) as Arc<Aufloeser>),
        ziel::FRISTEN,
        Box::new(jetzt_ms),
        stdout,
        stderr,
    ) {
        Ok(b) => b,
        Err(exit) => return exit,
    };
    dienen(bereit, stderr)
}

/// The service after readiness: one thread per listener. Returns only if the second thread cannot start (`mw.intern`).
fn dienen(bereit: Bereit, stderr: &mut dyn Write) -> u8 {
    let pruefer = Arc::new(Pruefer::neu(Arc::new(SteuerPipe), bereit.sitzung));
    let Paar { v4, v6, .. } = bereit.paar;
    let dienst = bereit.dienst;
    let (d, p) = (Arc::clone(&dienst), Arc::clone(&pruefer));
    if std::thread::Builder::new()
        .spawn(move || annehmen(&v6, &d, &p))
        .is_err()
    {
        return fehler(stderr, Startfehler::Intern);
    }
    annehmen(&v4, &dienst, &pruefer);
    fehler(stderr, Startfehler::Intern)
}

/// Accepts on one listener for ever. Each connection takes a place among the threads ([`Dienst::faden`]) before its
/// thread starts; the thread checks the peer and serves the connection or writes the line of the refusal.
fn annehmen(listener: &TcpListener, dienst: &Arc<dyn Eingangsdienst>, pruefer: &Arc<Pruefer>) {
    loop {
        let Ok((strom, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let faden = Faden::nimm(Arc::clone(dienst) as Arc<dyn Server>);
        let (d, p) = (Arc::clone(dienst), Arc::clone(pruefer));
        let _ = std::thread::Builder::new().spawn(move || {
            eingang::verbindung(
                strom,
                &p,
                |s| faden.bediene(s),
                |code| d.eingang_abweisen(code),
            );
        });
    }
}

//! The start under Windows (contract 8, sections 4 and 17a, addendum E1): mode 1 (`openai-lokal`) with the entrance over TCP.
//! Built only under Windows; the steps reuse the parts every system shares ([`crate::anlauf`]) and the entrance
//! ([`crate::eingang`]), both tested on the Mac.
//!
//! The steps in their order:
//! - **Stage 0:** no variable of OpenSSL (`mw.umgebung_unsicher`, 78).
//! - **Step 1:** the core image step of `winsys` (section 17a.2, decision of the orchestrator, 01.12.2026, E5): the exclusion
//!   from Windows Error Reporting and the key `LocalDumps\modellweg.exe` with `DumpCount` 0; a refusal is `mw.kernabbild`
//!   (5) with the line `mw.kernabbild_grund: <code of winsys>`, before any file is read and any port bound
//!   ([`crate::anlauf::anfang_windows`]). No signal handler and no death signal: the job of the starter with
//!   `KILL_ON_JOB_CLOSE` ends this process with the run (section 17a.2). Then the call; `--socket` and `--socket-rechte` are
//!   unknown here (`mw.aufruf`), and mode 2 is not built (`mw.betriebsart_unbekannt`).
//! - **Step 3:** the key file is refused (section 17a.7, `mw.schluessel_datei`, 78).
//! - **Steps 4 to 6:** as under Unix (protocol folder, trial run, resolution of the target). The count file of a trial run is
//!   not built under Windows (`mw.zaehlung_fehler`, 74).
//! - **Step 7:** the session port ([`crate::eingang::binden`]); no pair after five attempts is `mw.socket_belegt` (74).
//! - **Steps 8 and 9:** the line of a trial run on stderr, then `{"bereit":true,"port":<n>}` and LF on stdout.
//!
//! After readiness one thread per listener accepts; each connection gets its thread, which checks the peer before the
//! first byte and only then serves the request.

use std::ffi::OsString;
use std::io::Write;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

pub use crate::anlauf::{
    Abbruch, PROBELAUF_ZEILE, PROGRAMM, Startfehler, UMGEBUNG_UNSICHER, abbruch_melden,
    abschirmen_windows, anfang_windows, jetzt_ms, umgebung_sicher,
};
use crate::anlauf::{fehler, probelauf_starten, schluesselfehler};
use crate::aufruf::{self, Aufruffehler};
use crate::betrieb::Uhr;
use crate::betriebsart::ArtOptionen;
use crate::dienst::{Dienst, Lage};
use crate::eingang::{self, Paar, Pruefer, SteuerPipe};
use crate::schluessel;
use crate::tls::{SystemTls, Tls};
use crate::ziel::{self, Aufloeser, Fristen, NetzVerbinder};

/// The state after step 7: the service and its session port, ready for the ready line.
pub struct Bereit {
    /// The service.
    pub dienst: Arc<Dienst>,
    /// The two listeners of the session port.
    pub paar: Paar,
    /// The session of the call; only a peer of this session is served.
    pub sitzung: String,
    /// Whether this is a trial run (section 9).
    pub probelauf: bool,
}

/// Steps 1 (the call) to 7 under Windows.
///
/// # Errors
/// The first failing step as [`Startfehler`].
pub fn vorbereiten(
    args: &[OsString],
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    uhr: Uhr,
) -> Result<Bereit, Startfehler> {
    let a = aufruf::lies(args).map_err(|f| match f {
        Aufruffehler::Aufruf => Startfehler::Aufruf,
        Aufruffehler::BetriebsartUnbekannt => Startfehler::BetriebsartUnbekannt,
        Aufruffehler::ProbelaufAufruf => Startfehler::ProbelaufAufruf,
    })?;
    // the only mode built under Windows
    let ArtOptionen::OpenaiLokal(optionen) = a.art.clone();
    let schluessel = schluessel::lies(&optionen.schluessel_datei).map_err(schluesselfehler)?;
    if !a.protokoll.is_dir() {
        return Err(Startfehler::ProtokollOrdner);
    }
    let zaehlung = probelauf_starten(&a, &uhr)?;
    let adressen =
        ziel::aufloesen(&optionen.ziel, &**aufloeser, a.ziel_oeffentlich).map_err(|f| match f {
            ziel::Aufloesfehler::Unaufloesbar => Startfehler::ZielUnaufloesbar,
            ziel::Aufloesfehler::Oeffentlich => Startfehler::ZielOeffentlich,
        })?;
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
        probelauf: zaehlung,
        pfad_voll: a.pfad_voll,
    };
    Ok(Bereit {
        dienst: Arc::new(Dienst::neu(lage, Box::new(verbinder), uhr)),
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
    aufloeser: &Arc<Aufloeser>,
    fristen: Fristen,
    uhr: Uhr,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<Bereit, u8> {
    let bereit = vorbereiten(args, aufloeser, fristen, uhr).map_err(|f| fehler(stderr, f))?;
    if bereit.probelauf {
        let _ = stderr.write_all(PROBELAUF_ZEILE.as_bytes());
        let _ = stderr.flush();
    }
    if stdout
        .write_all(eingang::bereit_zeile(bereit.paar.port).as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return Err(fehler(stderr, Startfehler::Intern));
    }
    Ok(bereit)
}

/// The program under Windows: stage 0, step 1 (the core image step of `winsys`), the steps, then the service until the job
/// of the starter ends the process. Returns the exit code of a failure before readiness.
pub fn haupt(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    // before the call, the key file and the port: no secret is read before the shield stands
    if let Err(exit) = anfang_windows(std::env::var_os, winsys::kernabbild_abschirmen, stderr) {
        return exit;
    }
    let bereit = match starten(
        args,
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
fn annehmen(listener: &TcpListener, dienst: &Arc<Dienst>, pruefer: &Arc<Pruefer>) {
    loop {
        let Ok((strom, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let faden = dienst.faden();
        let (d, p) = (Arc::clone(dienst), Arc::clone(pruefer));
        let _ = std::thread::Builder::new().spawn(move || {
            eingang::verbindung(strom, &p, |s| faden.bediene(s), |code| d.abweisen(code));
        });
    }
}

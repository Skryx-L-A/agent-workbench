//! The way to the core service over its socket (contract `runner`, section 4.3; contract `dienst`, DI3 and DI12). One short
//! connection per call, as the bridge does: `Starten` waits for `Gestartet` or `Ablehnung`, `Beenden` is written and given a
//! moment, the list is the `Sitzungsliste` the service sends on every connect (DI12 point 5). So a read with a deadline never
//! leaves a long connection in an unknown state (under Windows a deadline makes the client unusable, `winsys::UnixKlient`).
//!
//! Before the connection the parent folder of the socket is checked: under Unix own, a folder, no link, mode 0700; under Windows
//! `winsys::UnixKlient::verbinden` checks it (own like 0700, not redirected).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use vergabe::empfang::DienstAntwort;

use crate::ablauf::{DienstKanal, KanalFehler};
use crate::rahmen::{self, Eingang, Meldung, Sitzung};

/// The wait for the answer to `Starten` (as the bridge, `DIENST_FRIST`).
pub const FRIST_STARTEN: Duration = Duration::from_secs(10);
/// The wait for the list after a connect.
pub const FRIST_LISTE: Duration = Duration::from_secs(5);
/// The moment after `Beenden`.
pub const FRIST_BEENDEN: Duration = Duration::from_secs(2);

/// The way to the service at the socket of the configuration.
#[derive(Debug, Clone)]
pub struct Dienstweg {
    socket: PathBuf,
    /// The start identifier of the service in the frames of the last exchange (`None`: they carried none).
    start: Option<String>,
}

impl Dienstweg {
    /// The way to the socket `socket` (from the configuration, never from an assignment).
    #[must_use]
    pub fn neu(socket: PathBuf) -> Dienstweg {
        Dienstweg {
            socket,
            start: None,
        }
    }

    /// Writes `daten` on a new connection and reads frames until `fertig` says so or `frist` is over. The start identifier of
    /// the service that the frames of this exchange carried is kept for [`DienstKanal::start_kennung`], also after an error.
    fn gespraech(
        &mut self,
        daten: Option<&[u8]>,
        frist: Duration,
        fertig: &mut dyn FnMut(Meldung) -> Option<Result<(), KanalFehler>>,
    ) -> Result<(), KanalFehler> {
        let mut gesehen = None;
        let r = self.gespraech_lesen(daten, frist, fertig, &mut gesehen);
        self.start = gesehen;
        r
    }

    fn gespraech_lesen(
        &self,
        daten: Option<&[u8]>,
        frist: Duration,
        fertig: &mut dyn FnMut(Meldung) -> Option<Result<(), KanalFehler>>,
        gesehen: &mut Option<String>,
    ) -> Result<(), KanalFehler> {
        let ende = Instant::now() + frist;
        let mut leitung =
            Leitung::verbinden(&self.socket).map_err(|()| KanalFehler::NichtErreicht)?;
        if let Some(d) = daten {
            leitung
                .schreiben(d, ende)
                .map_err(|()| KanalFehler::NichtErreicht)?;
        }
        let mut eingang = Eingang::default();
        let mut stueck = vec![0u8; 65_536];
        loop {
            while let Some((art, nutzlast)) =
                eingang.naechster().map_err(|_| KanalFehler::OhneAntwort)?
            {
                let meldung = rahmen::lesen(art, &nutzlast).ok_or(KanalFehler::OhneAntwort)?;
                if let Some(k) = rahmen::start_kennung(art, &nutzlast) {
                    *gesehen = Some(k);
                }
                if let Some(r) = fertig(meldung) {
                    return r;
                }
            }
            match leitung.lesen(&mut stueck, ende) {
                Ok(0) | Err(()) => return Err(KanalFehler::OhneAntwort),
                Ok(n) => eingang.dazu(&stueck[..n]),
            }
        }
    }
}

impl DienstKanal for Dienstweg {
    fn starten(&mut self, start: &Map<String, Value>) -> Result<DienstAntwort, KanalFehler> {
        let mut antwort = None;
        let r = self.gespraech(
            Some(&rahmen::starten(start)),
            FRIST_STARTEN,
            &mut |m| match m {
                Meldung::Gestartet(s) => {
                    antwort = Some(DienstAntwort::Gestartet(s));
                    Some(Ok(()))
                }
                Meldung::Ablehnung(c) => {
                    antwort = Some(DienstAntwort::Ablehnung(c));
                    Some(Ok(()))
                }
                // A protocol error ends the connection before anything started (DI3).
                Meldung::Fehler(_) => Some(Err(KanalFehler::NichtErreicht)),
                Meldung::Sitzungsliste(_) | Meldung::Sonst => None,
            },
        );
        r?;
        antwort.ok_or(KanalFehler::OhneAntwort)
    }

    fn beenden(&mut self, sitzung: &str) -> Result<(), KanalFehler> {
        let mut listen = 0u32;
        let r = self.gespraech(
            Some(&rahmen::beenden(sitzung)),
            FRIST_BEENDEN,
            &mut |m| match m {
                // The first list comes with the connect, the next one after the change (DI12 point 6: the list is the answer).
                Meldung::Sitzungsliste(_) => {
                    listen += 1;
                    (listen >= 2).then_some(Ok(()))
                }
                Meldung::Ablehnung(_) | Meldung::Fehler(_) => Some(Ok(())),
                Meldung::Gestartet(_) | Meldung::Sonst => None,
            },
        );
        match r {
            // The event was written; no second list within the moment is no failure.
            Ok(()) | Err(KanalFehler::OhneAntwort) => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn liste(&mut self) -> Result<Vec<Sitzung>, KanalFehler> {
        let mut liste = None;
        self.gespraech(None, FRIST_LISTE, &mut |m| match m {
            Meldung::Sitzungsliste(l) => {
                liste = Some(l);
                Some(Ok(()))
            }
            Meldung::Fehler(_) => Some(Err(KanalFehler::NichtErreicht)),
            _ => None,
        })?;
        liste.ok_or(KanalFehler::OhneAntwort)
    }

    fn start_kennung(&self) -> Option<String> {
        self.start.clone()
    }
}

#[cfg(unix)]
struct Leitung(std::os::unix::net::UnixStream);

#[cfg(unix)]
impl Leitung {
    fn verbinden(socket: &std::path::Path) -> Result<Leitung, ()> {
        use std::os::unix::fs::MetadataExt;
        let ordner = socket.parent().ok_or(())?;
        let m = std::fs::symlink_metadata(ordner).map_err(|_| ())?;
        let eigen = m.uid() == rustix::process::geteuid().as_raw();
        if !m.file_type().is_dir() || !eigen || m.mode() & 0o777 != 0o700 {
            return Err(());
        }
        std::os::unix::net::UnixStream::connect(socket)
            .map(Leitung)
            .map_err(|_| ())
    }

    fn schreiben(&mut self, daten: &[u8], ende: Instant) -> Result<(), ()> {
        use std::io::Write;
        let mut s = frist::Strom::neu(&mut self.0, ende);
        s.write_all(daten).map_err(|_| ())
    }

    fn lesen(&mut self, puffer: &mut [u8], ende: Instant) -> Result<usize, ()> {
        use std::io::Read;
        let mut s = frist::Strom::neu(&mut self.0, ende);
        loop {
            match s.read(puffer) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return Err(()),
            }
        }
    }
}

#[cfg(windows)]
struct Leitung(winsys::UnixKlient);

#[cfg(windows)]
impl Leitung {
    fn verbinden(socket: &std::path::Path) -> Result<Leitung, ()> {
        winsys::UnixKlient::verbinden(socket)
            .map(Leitung)
            .map_err(|_| ())
    }

    fn schreiben(&mut self, daten: &[u8], ende: Instant) -> Result<(), ()> {
        let rest = frist::rest(ende).ok_or(())?;
        self.0.schreiben(daten, rest).map_err(|_| ())
    }

    fn lesen(&mut self, puffer: &mut [u8], ende: Instant) -> Result<usize, ()> {
        let rest = frist::rest(ende).ok_or(())?;
        self.0.lesen(puffer, rest).map_err(|_| ())
    }
}

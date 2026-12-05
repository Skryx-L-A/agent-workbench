//! The way of a bound target to the holder (contract 8, sections 5.1 and 17a.10): under Linux the exit speaks to the holder
//! itself ([`Direktweg`]), under Windows it speaks to the service part over `\\.\pipe\wb-modellweg` ([`Pipeweg`]), which checks
//! again (B2) and hands every line of the holder through byte for byte. The tunnel sees only the two traits: [`Halterweg`]
//! opens one [`Leitung`] per request, and a [`Leitung`] carries the lines of the holder.
//!
//! The pipe way is built on every system: `peerkanal` reaches a Unix socket of its own under Unix, so a stand-in of the
//! service part tests the order of the lines, the mapping of every outcome (17a.10, point 5, "Was der Ausgang daraus macht")
//! and who writes the line, on Linux. Only the connection with the fixed name and the owner SID is Windows
//! ([`crate::dienstteil::client::verbinden`]).

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::anlauf::{Abbruch, Startfehler};
use crate::dienstteil::client::{self, Betrieb, Lage, Schreiber, Start};
use crate::halter::{self, Zeile};

/// How long the exit waits for the line `beginn` of a request over the service part: 10 s longer than the service part waits
/// for the holder, so that its line `mw.halter_frist` still comes (17a.10, point 5, "610 s").
pub const FRIST_AUSGANG: Duration = Duration::from_secs(610);
/// The `id` of the session line; the request after it has the `id` 1.
const SITZUNG_ID: u64 = 0;

/// What the exit answers for a failure of the way, and whether it writes the line itself (B4). `zeile` is false where the
/// service part writes the line (a refusal after B2, a code of the holder before `beginn`) or nobody does
/// (`mw.protokoll_fehlt` of the service part).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ausgang {
    /// The own code; its status and fixed body come from [`super::ablehnung`].
    pub code: &'static str,
    /// Whether the exit writes the line of this request.
    pub zeile: bool,
}

impl Ausgang {
    /// A failure whose line the exit writes.
    #[must_use]
    pub fn eigen(code: &'static str) -> Self {
        Self { code, zeile: true }
    }
}

/// One connection that carries one request to the holder and its answer: the lines of the holder contract.
pub trait Leitung: Send {
    /// The `id` of the next request.
    fn naechste_id(&mut self) -> u64;
    /// Sets how long a read of an answer waits; `None` waits without a limit.
    ///
    /// # Errors
    /// The limit cannot be set.
    fn frist(&mut self, frist: Option<Duration>) -> io::Result<()>;
    /// Sends one line and its LF.
    ///
    /// # Errors
    /// The own code of a broken way.
    fn senden(&mut self, zeile: &str) -> Result<(), &'static str>;
    /// The next line; `Ok(None)` when the limit of the read passed without a line.
    ///
    /// # Errors
    /// The own code of a broken way or of a line outside the closed form.
    fn zeile_oder_nichts(&mut self) -> Result<Option<Zeile>, &'static str>;
    /// How long a request waits for its line `beginn`.
    fn kopf_frist(&self) -> Duration;
    /// The next line; a passed limit is `mw.halter_frist`.
    ///
    /// # Errors
    /// As [`Leitung::zeile_oder_nichts`], and `mw.halter_frist`.
    fn naechste_zeile(&mut self) -> Result<Zeile, &'static str> {
        self.zeile_oder_nichts()?.ok_or("mw.halter_frist")
    }
}

/// The way of the bound targets of one exit.
pub trait Halterweg: Send + Sync {
    /// One connection for one request in the tunnel.
    ///
    /// # Errors
    /// The answer of the exit when the way cannot be opened.
    fn oeffnen(&self) -> Result<Box<dyn Leitung>, Ausgang>;
    /// The answer of the exit to a line with `code` before `beginn` (an `antwort` or `ende` with a code).
    fn vor_beginn(&self, code: &str) -> Ausgang;
}

// --- Linux: the holder itself -------------------------------------------------------------------------------------------

#[cfg(unix)]
impl Leitung for halter::Klient {
    fn naechste_id(&mut self) -> u64 {
        halter::Klient::naechste_id(self)
    }

    fn frist(&mut self, frist: Option<Duration>) -> io::Result<()> {
        halter::Klient::frist(self, frist)
    }

    fn senden(&mut self, zeile: &str) -> Result<(), &'static str> {
        halter::Klient::senden(self, zeile)
    }

    fn zeile_oder_nichts(&mut self) -> Result<Option<Zeile>, &'static str> {
        halter::Klient::zeile_oder_nichts(self)
    }

    fn kopf_frist(&self) -> Duration {
        halter::FRIST_KOPF
    }
}

/// The way under Linux: one connection to the holder at his fixed endpoint per request, with the check of the counterparty
/// (contract 8, section 5.1). The exit writes every line; a holder that is gone is `mw.halter_fehler` in the session.
#[cfg(target_os = "linux")]
pub struct Direktweg {
    /// The endpoint of the holder (the fixed path in the program, the path of an own holder in a test).
    pub pfad: std::path::PathBuf,
    /// The own uid, checked at the socket and its folder.
    pub eigene_uid: u32,
}

#[cfg(target_os = "linux")]
impl Halterweg for Direktweg {
    fn oeffnen(&self) -> Result<Box<dyn Leitung>, Ausgang> {
        halter::Klient::verbinde(&self.pfad, self.eigene_uid)
            .map(|k| Box::new(k) as Box<dyn Leitung>)
            .map_err(|_| Ausgang::eigen("mw.halter_fehler"))
    }

    fn vor_beginn(&self, code: &str) -> Ausgang {
        Ausgang::eigen(halter::auf_mw(code))
    }
}

// --- Windows: over the service part ---------------------------------------------------------------------------------------

/// What the exit tells the service part in its session line (17a.10, point 5, step 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitzungsangaben {
    /// `--protokoll-pfad-voll` of the call.
    pub pfad_voll: bool,
    /// The absolute folder of the chain, Windows form.
    pub protokoll: String,
    /// The route of the call.
    pub route: String,
    /// The session of the call.
    pub sitzung: String,
    /// Each bound target (`halter_ziel`) to its name in the target list (1 to 16).
    pub ziele: BTreeMap<String, String>,
}

impl Sitzungsangaben {
    /// The session line `dienstteil.sitzung` in RFC 8785 without LF, with the `id` 0. It never carries `konto`: the service
    /// part measures the account at its pipe (B3).
    ///
    /// # Errors
    /// `mw.intern` if a value has no form in RFC 8785 (never for these values).
    pub fn zeile(&self) -> Result<String, &'static str> {
        let ziele: serde_json::Map<String, Value> = self
            .ziele
            .iter()
            .map(|(h, n)| (h.clone(), Value::String(n.clone())))
            .collect();
        let v = json!({
            "fassung": 1,
            "id": SITZUNG_ID,
            "op": "dienstteil.sitzung",
            "pfad_voll": self.pfad_voll,
            "protokoll": self.protokoll,
            "route": self.route,
            "sitzung": self.sitzung,
            "ziele": Value::Object(ziele),
        });
        formate::kette::kanonisch(&v).map_err(|_| "mw.intern")
    }
}

/// The connection of the exit to the service part: a function that opens one with the check of the owner before the first
/// byte, under Windows [`client::verbinden`].
pub type Verbinden = Box<dyn Fn() -> Result<peerkanal::Verbindung, Lage> + Send + Sync>;

/// The way under Windows: per request one connection to the service part, its session line, then the request
/// (17a.10, point 6).
pub struct Pipeweg {
    verbinden: Verbinden,
    sitzungszeile: String,
}

impl Pipeweg {
    /// The way with the connection `verbinden` and the session line of `angaben`.
    ///
    /// # Errors
    /// `mw.intern` if the session line has no form.
    pub fn neu(verbinden: Verbinden, angaben: &Sitzungsangaben) -> Result<Self, &'static str> {
        Ok(Self {
            verbinden,
            sitzungszeile: angaben.zeile()?,
        })
    }

    /// One connection with its session line accepted, waiting at most `frist` for the answer to the session line.
    ///
    /// # Errors
    /// The [`Lage`] of the row of 17a.10, point 5.
    pub fn sitzung(&self, frist: Duration) -> Result<PipeLeitung, Lage> {
        let v = (self.verbinden)()?;
        let mut l = PipeLeitung::neu(v);
        l.frist(Some(frist.max(Duration::from_millis(1))))
            .map_err(|_| Lage::Abriss)?;
        l.senden(&self.sitzungszeile)
            .map_err(|_| Lage::GeschlossenOhneByte)?;
        match l.lies() {
            // The limit per person closes the connection before a byte (decision c).
            // A close while the session line still waits unread may come as a reset of the system: no byte either.
            Gelesen::Ende | Gelesen::Abgebrochen if l.nichts_gelesen() => {
                Err(Lage::GeschlossenOhneByte)
            }
            Gelesen::Frist => Err(Lage::FristAusgang),
            Gelesen::Zeile(z) => match antwort_auf_sitzung(&z) {
                Ok(()) => Ok(l),
                Err(lage) => Err(lage),
            },
            Gelesen::Ende | Gelesen::Abgebrochen | Gelesen::Fehler => Err(Lage::Abriss),
        }
    }
}

/// The answer of the service part to the session line: exactly `{"art":"antwort","fassung":1,"id":0,"ok":true}` lets the
/// request go; an own error line gives the [`Lage`] of its code; everything else is a break.
fn antwort_auf_sitzung(zeile: &[u8]) -> Result<(), Lage> {
    let ok = json!({"art": "antwort", "fassung": 1, "id": SITZUNG_ID, "ok": true});
    if formate::kette::kanonisch(&ok).is_ok_and(|s| s.as_bytes() == zeile) {
        return Ok(());
    }
    match Zeile::lies(zeile) {
        Some(Zeile::Antwort { code: Some(c), .. }) => Err(client::lage_von_code(&c, true)),
        _ => Err(Lage::Abriss),
    }
}

/// The answer of the exit in operation for a [`Lage`] (17a.10, point 5, column "Betrieb"): its own code and whether it
/// writes the line. A row without operation is a break of the service part.
#[must_use]
pub fn im_betrieb(lage: Lage) -> Ausgang {
    match client::im_betrieb(lage) {
        Some(Betrieb::Antwort(_, code, schreiber)) => Ausgang {
            code,
            zeile: schreiber == Schreiber::Ausgang,
        },
        // a code of the holder: after section 5.1; the line belongs to the service part before `beginn`, to the exit after
        Some(Betrieb::NachAbschnitt5_1(s) | Betrieb::NachBeginn(s)) => Ausgang {
            code: "mw.halter_fehler",
            zeile: s == Schreiber::Ausgang,
        },
        None => Ausgang::eigen("mw.dienstteil_fehler"),
    }
}

/// The failure of the start (step 3) for a [`Lage`] (17a.10, point 5, column "Start"): exit code and own code. A row
/// without a start is a failure of the service part (`mw.dienstteil_fehler`, 78).
#[must_use]
pub fn beim_start(lage: Lage) -> (u8, &'static str) {
    match client::beim_start(lage) {
        Some(Start::Ende(exit, code)) => (exit, code),
        Some(Start::NachAbschnitt13_5) => (78, "mw.halter_fehler"),
        None => (78, "mw.dienstteil_fehler"),
    }
}

impl Halterweg for Pipeweg {
    fn oeffnen(&self) -> Result<Box<dyn Leitung>, Ausgang> {
        self.sitzung(FRIST_AUSGANG)
            .map(|l| Box::new(l) as Box<dyn Leitung>)
            .map_err(im_betrieb)
    }

    fn vor_beginn(&self, code: &str) -> Ausgang {
        if code.starts_with("halter.") {
            // the service part wrote the line (17a.10, point 7); the harness gets the mapping of section 5.1
            return Ausgang {
                code: halter::auf_mw(code),
                zeile: false,
            };
        }
        im_betrieb(client::lage_von_code(code, false))
    }
}

/// What one read of a line brought.
#[derive(Debug, PartialEq, Eq)]
enum Gelesen {
    Zeile(Vec<u8>),
    Frist,
    Ende,
    /// The other side closed hard: a reset, a broken pipe or an aborted connection.
    Abgebrochen,
    Fehler,
}

/// The meaning of a failed read: a passed limit is [`Gelesen::Frist`], a signal (`Interrupted`, as `peerkanal` hands it on)
/// reads again (`None`), a hard close of the other side is [`Gelesen::Abgebrochen`], every other error is
/// [`Gelesen::Fehler`]. It stands apart from the loop so that each way is pinned by a
/// test, as `halter::lesefolge`: a read error other than a limit is not producible on a socket of a test.
fn nach_lesefehler(e: &io::Error) -> Option<Gelesen> {
    if crate::ziel::frist_abgelaufen(e.kind()) {
        Some(Gelesen::Frist)
    } else if e.kind() == io::ErrorKind::Interrupted {
        None
    } else if matches!(
        art_des_systems(e),
        io::ErrorKind::ConnectionReset
            | io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionAborted
    ) {
        Some(Gelesen::Abgebrochen)
    } else {
        Some(Gelesen::Fehler)
    }
}

/// One connection to the service part: the lines of the holder contract over `peerkanal`. A broken way, an unreadable line
/// and a line above [`halter::ZEILE_MAX`] are `mw.dienstteil_fehler`; a passed limit is `mw.halter_frist` (17a.10, point 5).
pub struct PipeLeitung {
    v: peerkanal::Verbindung,
    vorrat: Vec<u8>,
    gesucht: usize,
    gelesen: bool,
    naechste_id: u64,
}

impl PipeLeitung {
    fn neu(v: peerkanal::Verbindung) -> Self {
        Self {
            v,
            vorrat: Vec::new(),
            gesucht: 0,
            gelesen: false,
            naechste_id: SITZUNG_ID + 1,
        }
    }

    fn nichts_gelesen(&self) -> bool {
        !self.gelesen
    }

    fn lies(&mut self) -> Gelesen {
        loop {
            if let Some(i) = self.vorrat[self.gesucht..]
                .iter()
                .position(|c| *c == b'\n')
                .map(|i| self.gesucht + i)
            {
                let mut zeile: Vec<u8> = self.vorrat.drain(..=i).collect();
                zeile.pop();
                self.gesucht = 0;
                return Gelesen::Zeile(zeile);
            }
            self.gesucht = self.vorrat.len();
            if self.vorrat.len() > halter::ZEILE_MAX {
                return Gelesen::Fehler;
            }
            let mut block = [0_u8; 16_384];
            match self.v.read(&mut block) {
                Ok(0) => return Gelesen::Ende,
                Ok(n) => {
                    self.gelesen = true;
                    self.vorrat.extend_from_slice(&block[..n]);
                }
                Err(e) => {
                    if let Some(g) = nach_lesefehler(&e) {
                        return g;
                    }
                }
            }
        }
    }
}

impl Leitung for PipeLeitung {
    fn naechste_id(&mut self) -> u64 {
        let id = self.naechste_id;
        self.naechste_id = self.naechste_id.saturating_add(1);
        id
    }

    fn frist(&mut self, frist: Option<Duration>) -> io::Result<()> {
        if frist.is_some_and(|d| d.is_zero()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a limit of zero",
            ));
        }
        self.v.lesefrist(frist);
        Ok(())
    }

    fn senden(&mut self, zeile: &str) -> Result<(), &'static str> {
        let mut bytes = Vec::with_capacity(zeile.len() + 1);
        bytes.extend_from_slice(zeile.as_bytes());
        bytes.push(b'\n');
        self.v
            .write_all(&bytes)
            .and_then(|()| self.v.flush())
            .map_err(|_| "mw.dienstteil_fehler")
    }

    fn zeile_oder_nichts(&mut self) -> Result<Option<Zeile>, &'static str> {
        match self.lies() {
            Gelesen::Zeile(z) => Zeile::lies(&z).map(Some).ok_or("mw.dienstteil_fehler"),
            Gelesen::Frist => Ok(None),
            Gelesen::Ende | Gelesen::Abgebrochen | Gelesen::Fehler => Err("mw.dienstteil_fehler"),
        }
    }

    fn kopf_frist(&self) -> Duration {
        FRIST_AUSGANG
    }
}

/// The kind of a read error as the system gave it. `peerkanal` hands every error of the system on as `Other` with its own
/// error, which carries the number of the system (`os_fehler`); that number gives the kind. Every other error keeps its kind.
fn art_des_systems(e: &io::Error) -> io::ErrorKind {
    e.get_ref()
        .and_then(|innen| innen.downcast_ref::<peerkanal::Fehler>())
        .and_then(|f| f.os_fehler)
        .map_or_else(|| e.kind(), |n| io::Error::from_raw_os_error(n).kind())
}

// --- Step 3 of the start: `schluessel.vorhanden` per bound target ---------------------------------------------------------

/// The failure of step 3: the exit code, the own code and, for a refusal of the holder with a code of the closed form, that
/// code for the second line `mw.halter_grund`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Startabsage {
    /// The exit code.
    pub exit: u8,
    /// The own code.
    pub code: &'static str,
    /// The code of the holder (only `halter.*` of the closed form).
    pub halter_code: Option<String>,
}

impl Startabsage {
    /// The failure of the start with the code of the holder for the second line; a code outside step 3 is
    /// `mw.dienstteil_fehler`.
    #[must_use]
    pub fn abbruch(self) -> Abbruch {
        let fehler = match self.code {
            "mw.dienstteil_fehlt" => Startfehler::DienstteilFehlt,
            "mw.dienstteil_unecht" => Startfehler::DienstteilUnecht,
            "mw.protokoll_fremd" => Startfehler::ProtokollFremd,
            "mw.halter_fehlt" => Startfehler::HalterFehlt,
            "mw.halter_unecht" => Startfehler::HalterUnecht,
            "mw.halter_kein_schluessel" => Startfehler::HalterKeinSchluessel,
            "mw.halter_fehler" => Startfehler::HalterFehler,
            "mw.halter_frist" => Startfehler::HalterFrist,
            _ => Startfehler::DienstteilFehler,
        };
        Abbruch {
            fehler,
            halter_code: self.halter_code,
        }
    }

    fn von(lage: Lage) -> Self {
        let (exit, code) = beim_start(lage);
        Self {
            exit,
            code,
            halter_code: None,
        }
    }
}

/// Step 3 of the start of the exit (17a.10, point 2): [`schluessel_da`] for the bound targets of the session line within
/// [`halter::FRIST_START`] from `jetzt`; a list without a bound target does not need the service part.
///
/// # Errors
/// The [`Startabsage`] of the first target that fails.
pub fn schritt_3(
    weg: &Pipeweg,
    angaben: &Sitzungsangaben,
    jetzt: Instant,
) -> Result<(), Startabsage> {
    let gebunden: Vec<&str> = angaben.ziele.keys().map(String::as_str).collect();
    if gebunden.is_empty() {
        return Ok(());
    }
    schluessel_da(weg, &gebunden, jetzt + halter::FRIST_START)
}

/// Step 3 of the exit under Windows (17a.10, point 2): per bound target one connection to the service part, its session line,
/// then `schluessel.vorhanden` with `ziel`; all within `bis` together. Fail closed: only `{"vorhanden":true}` for every target
/// lets the start go on.
///
/// # Errors
/// The [`Startabsage`] of the first target that fails.
pub fn schluessel_da(weg: &Pipeweg, ziele: &[&str], bis: Instant) -> Result<(), Startabsage> {
    let rest = || {
        bis.checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
    };
    for ziel in ziele {
        let frist = rest().ok_or_else(|| Startabsage::von(Lage::FristAusgang))?;
        let mut l = weg.sitzung(frist).map_err(Startabsage::von)?;
        let frist = rest().ok_or_else(|| Startabsage::von(Lage::FristAusgang))?;
        l.frist(Some(frist))
            .map_err(|_| Startabsage::von(Lage::Abriss))?;
        let id = l.naechste_id();
        let zeile =
            halter::schluessel_vorhanden(id, ziel).map_err(|_| Startabsage::von(Lage::Intern))?;
        l.senden(&zeile)
            .map_err(|_| Startabsage::von(Lage::Abriss))?;
        let antwort = match l.lies() {
            Gelesen::Zeile(z) => z,
            Gelesen::Frist => return Err(Startabsage::von(Lage::FristAusgang)),
            Gelesen::Ende | Gelesen::Abgebrochen | Gelesen::Fehler => {
                return Err(Startabsage::von(Lage::Abriss));
            }
        };
        vorhanden(&antwort)?;
    }
    Ok(())
}

/// The answer to `schluessel.vorhanden` (17a.10, point 2, and section 13.5, step 3): `true` goes on; `false` is
/// `mw.halter_kein_schluessel` without a second line (no account, Festlegung 5); `halter.kein_schluessel`,
/// `halter.vertreter` and `halter.ziel_unbekannt` are `mw.halter_kein_schluessel`, any other code of the holder
/// `mw.halter_fehler`, each with the second line; an own code of the service part goes after point 5.
fn vorhanden(zeile: &[u8]) -> Result<(), Startabsage> {
    match Zeile::lies(zeile) {
        Some(Zeile::Antwort {
            code: None,
            vorhanden: Some(true),
            ..
        }) => Ok(()),
        Some(Zeile::Antwort {
            code: None,
            vorhanden: Some(false),
            ..
        }) => Err(Startabsage {
            exit: 78,
            code: "mw.halter_kein_schluessel",
            halter_code: None,
        }),
        Some(Zeile::Antwort { code: Some(c), .. }) if c.starts_with("halter.") => {
            let code = match c.as_str() {
                "halter.kein_schluessel" | "halter.vertreter" | "halter.ziel_unbekannt" => {
                    "mw.halter_kein_schluessel"
                }
                _ => "mw.halter_fehler",
            };
            Err(Startabsage {
                exit: 78,
                code,
                halter_code: halter::halter_code_form(&c).then_some(c),
            })
        }
        Some(Zeile::Antwort { code: Some(c), .. }) => {
            Err(Startabsage::von(client::lage_von_code(&c, false)))
        }
        _ => Err(Startabsage::von(Lage::Abriss)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A limit of either kind is `Frist`, a signal reads again, a hard close of the other side is `Abgebrochen`, every other
    /// error ends the read.
    #[test]
    fn a_failed_read_is_a_limit_a_signal_or_the_end() {
        for art in [io::ErrorKind::WouldBlock, io::ErrorKind::TimedOut] {
            assert_eq!(
                nach_lesefehler(&io::Error::from(art)),
                Some(Gelesen::Frist),
                "{art:?}"
            );
        }
        assert_eq!(
            nach_lesefehler(&io::Error::from(io::ErrorKind::Interrupted)),
            None
        );
        for art in [
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::ConnectionAborted,
        ] {
            assert_eq!(
                nach_lesefehler(&io::Error::from(art)),
                Some(Gelesen::Abgebrochen),
                "{art:?}"
            );
        }
        for art in [io::ErrorKind::UnexpectedEof, io::ErrorKind::Other] {
            assert_eq!(
                nach_lesefehler(&io::Error::from(art)),
                Some(Gelesen::Fehler),
                "{art:?}"
            );
        }
        // as `peerkanal` hands them on: `Other` with the number of the system inside
        let von_peerkanal = |os_fehler: Option<i32>| {
            io::Error::other(peerkanal::Fehler {
                code: peerkanal::Code::Io,
                os_fehler,
            })
        };
        let nummer = |art: io::ErrorKind| {
            (1..=20_000)
                .find(|n| io::Error::from_raw_os_error(*n).kind() == art)
                .expect("a number of the system for this kind")
        };
        for art in [
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::ConnectionAborted,
        ] {
            assert_eq!(
                nach_lesefehler(&von_peerkanal(Some(nummer(art)))),
                Some(Gelesen::Abgebrochen),
                "{art:?}"
            );
        }
        assert_eq!(
            nach_lesefehler(&von_peerkanal(Some(nummer(io::ErrorKind::NotFound)))),
            Some(Gelesen::Fehler)
        );
        assert_eq!(nach_lesefehler(&von_peerkanal(None)), Some(Gelesen::Fehler));
    }

    #[test]
    fn the_session_line_has_the_closed_form_of_the_service_part() {
        let a = Sitzungsangaben {
            pfad_voll: false,
            protokoll: r"C:\Users\person-a\AppData\Local\werkbank\sitzungen\s-1\protokoll"
                .to_owned(),
            route: "cloud-beispiel".to_owned(),
            sitzung: "s-1".to_owned(),
            ziele: BTreeMap::from([
                ("api.github.com".to_owned(), "github-api".to_owned()),
                (
                    "api.individual.githubcopilot.com".to_owned(),
                    "copilot-plan".to_owned(),
                ),
            ]),
        };
        let z = a.zeile().expect("form");
        // the line of the case `sitzung_gueltig` of faelle/dienstteil.json, byte for byte
        assert_eq!(
            z,
            r#"{"fassung":1,"id":0,"op":"dienstteil.sitzung","pfad_voll":false,"protokoll":"C:\\Users\\person-a\\AppData\\Local\\werkbank\\sitzungen\\s-1\\protokoll","route":"cloud-beispiel","sitzung":"s-1","ziele":{"api.github.com":"github-api","api.individual.githubcopilot.com":"copilot-plan"}}"#
        );
        let s = crate::dienstteil::zeilen::sitzung_lesen(z.as_bytes())
            .expect("the service part takes it");
        assert!(!z.contains("konto"));
        assert_eq!(s.sitzung, "s-1");
        assert_eq!(s.ziele.len(), 2);
    }

    #[test]
    fn the_answer_to_the_session_line() {
        assert_eq!(
            antwort_auf_sitzung(br#"{"art":"antwort","fassung":1,"id":0,"ok":true}"#),
            Ok(())
        );
        // another id, another order, a space: no
        for z in [
            &br#"{"art":"antwort","fassung":1,"id":1,"ok":true}"#[..],
            br#"{"fassung":1,"art":"antwort","id":0,"ok":true}"#,
            br#"{"art":"antwort","fassung":1,"id":0,"ok":true} "#,
            b"",
            b"kaputt",
        ] {
            assert_eq!(antwort_auf_sitzung(z), Err(Lage::Abriss));
        }
        let fehler = |c: &str| {
            format!(r#"{{"art":"antwort","code":"{c}","fassung":1,"grund":"x","id":0,"ok":false}}"#)
        };
        assert_eq!(
            antwort_auf_sitzung(fehler("mw.teile_weichen_ab").as_bytes()),
            Err(Lage::SitzungAbgelehnt)
        );
        assert_eq!(
            antwort_auf_sitzung(fehler("mw.protokoll_fremd").as_bytes()),
            Err(Lage::ProtokollFremd)
        );
        assert_eq!(
            antwort_auf_sitzung(fehler("mw.intern").as_bytes()),
            Err(Lage::Intern)
        );
        assert_eq!(
            antwort_auf_sitzung(fehler("mw.unbekannt").as_bytes()),
            Err(Lage::Abriss)
        );
    }

    #[test]
    fn the_answer_to_schluessel_vorhanden() {
        let antwort = |inhalt: &str| format!(r#"{{"art":"antwort","fassung":1,"id":1,{inhalt}}}"#);
        assert_eq!(
            vorhanden(antwort(r#""ok":true,"vorhanden":true"#).as_bytes()),
            Ok(())
        );
        let nein = vorhanden(antwort(r#""ok":true,"vorhanden":false"#).as_bytes()).expect_err("no");
        assert_eq!(
            (nein.exit, nein.code, nein.halter_code),
            (78, "mw.halter_kein_schluessel", None)
        );
        for (c, code) in [
            ("halter.kein_schluessel", "mw.halter_kein_schluessel"),
            ("halter.vertreter", "mw.halter_kein_schluessel"),
            ("halter.ziel_unbekannt", "mw.halter_kein_schluessel"),
            ("halter.peer", "mw.halter_fehler"),
        ] {
            let a =
                vorhanden(antwort(&format!(r#""code":"{c}","ok":false"#)).as_bytes()).expect_err(c);
            assert_eq!(
                (a.exit, a.code, a.halter_code.as_deref()),
                (78, code, Some(c)),
                "{c}"
            );
        }
        for (c, exit, code) in [
            ("mw.halter_fehlt", 75, "mw.halter_fehlt"),
            ("mw.halter_unecht", 78, "mw.halter_unecht"),
            ("mw.halter_fehler", 78, "mw.halter_fehler"),
            ("mw.halter_frist", 75, "mw.halter_frist"),
            ("mw.intern", 78, "mw.dienstteil_fehler"),
            ("mw.protokoll_fremd", 78, "mw.protokoll_fremd"),
            ("mw.teile_weichen_ab", 78, "mw.dienstteil_fehler"),
            ("mw.protokoll_fehlt", 78, "mw.dienstteil_fehler"),
            ("mw.anders", 78, "mw.dienstteil_fehler"),
        ] {
            let a =
                vorhanden(antwort(&format!(r#""code":"{c}","ok":false"#)).as_bytes()).expect_err(c);
            assert_eq!((a.exit, a.code, a.halter_code), (exit, code, None), "{c}");
        }
        for kaputt in [
            &b"kaputt"[..],
            br#"{"art":"beginn","fassung":1,"id":1,"kopf":{},"status":200}"#,
        ] {
            let a = vorhanden(kaputt).expect_err("break");
            assert_eq!((a.exit, a.code), (78, "mw.dienstteil_fehler"));
        }
    }

    /// Every failure of step 3 keeps its exit and code as a failure of the start, and only a code of the holder reaches the
    /// second line.
    #[test]
    fn the_failure_of_step_3_as_a_failure_of_the_start() {
        for (exit, code) in [
            (75, "mw.dienstteil_fehlt"),
            (78, "mw.dienstteil_unecht"),
            (78, "mw.dienstteil_fehler"),
            (78, "mw.protokoll_fremd"),
            (75, "mw.halter_fehlt"),
            (78, "mw.halter_unecht"),
            (78, "mw.halter_kein_schluessel"),
            (78, "mw.halter_fehler"),
            (75, "mw.halter_frist"),
        ] {
            let a = Startabsage {
                exit,
                code,
                halter_code: None,
            }
            .abbruch();
            assert_eq!((a.fehler.exit(), a.fehler.code()), (exit, code), "{code}");
            assert_eq!(a.grundzeile(), None);
        }
        let a = Startabsage {
            exit: 78,
            code: "mw.halter_kein_schluessel",
            halter_code: Some("halter.vertreter".to_owned()),
        }
        .abbruch();
        assert_eq!(
            a.grundzeile().as_deref(),
            Some("mw.halter_grund: halter.vertreter\n")
        );
        let a = Startabsage {
            exit: 70,
            code: "mw.intern",
            halter_code: None,
        }
        .abbruch();
        assert_eq!(a.fehler, Startfehler::DienstteilFehler);
        // every exit of the table of the start is one of these
        for lage in [
            Lage::GeschlossenOhneByte,
            Lage::PipeBesetzt,
            Lage::PipeFehlt,
            Lage::BesitzerFalsch,
            Lage::SitzungAbgelehnt,
            Lage::ProtokollFremd,
            Lage::HalterFehlt,
            Lage::HalterUnecht,
            Lage::HalterFehler,
            Lage::HalterFrist,
            Lage::FristAusgang,
            Lage::Intern,
            Lage::Abriss,
        ] {
            let s = Startabsage::von(lage);
            let (exit, code) = (s.exit, s.code);
            let a = s.abbruch();
            assert_eq!((a.fehler.exit(), a.fehler.code()), (exit, code), "{lage:?}");
        }
    }

    /// The table "Was der Ausgang daraus macht" (17a.10, point 5) as the exit applies it, row by row of
    /// `faelle/dienstteil.json`, `abbildung`.
    #[test]
    fn every_row_of_the_mapping() {
        assert_eq!(
            beim_start(Lage::GeschlossenOhneByte),
            (75, "mw.dienstteil_fehlt")
        );
        assert_eq!(
            beim_start(Lage::BesitzerFalsch),
            (78, "mw.dienstteil_unecht")
        );
        assert_eq!(
            beim_start(Lage::HalterCodeVorBeginn),
            (78, "mw.halter_fehler")
        );
        assert_eq!(
            beim_start(Lage::AnfrageAbgelehnt),
            (78, "mw.dienstteil_fehler")
        );
        assert_eq!(
            im_betrieb(Lage::GeschlossenOhneByte),
            Ausgang::eigen("mw.ausgelastet")
        );
        assert_eq!(
            im_betrieb(Lage::AnfrageAbgelehnt),
            Ausgang {
                code: "mw.teile_weichen_ab",
                zeile: false
            }
        );
        assert_eq!(
            im_betrieb(Lage::ProtokollFehlt),
            Ausgang {
                code: "mw.protokoll_fehlt",
                zeile: false
            }
        );
        assert_eq!(
            im_betrieb(Lage::HalterCodeVorBeginn),
            Ausgang {
                code: "mw.halter_fehler",
                zeile: false
            }
        );
        assert_eq!(
            im_betrieb(Lage::HalterCodeNachBeginn),
            Ausgang::eigen("mw.halter_fehler")
        );
        assert_eq!(
            im_betrieb(Lage::HalterFehlt),
            Ausgang::eigen("mw.dienstteil_fehler")
        );
        assert_eq!(
            im_betrieb(Lage::FristAusgang),
            Ausgang::eigen("mw.halter_frist")
        );
    }
}

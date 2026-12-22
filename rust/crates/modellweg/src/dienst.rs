//! Serving the harness (contract 8, sections 7 to 10): one request per connection, the ten stages in their order, the way
//! to the target, the answer with the leak lock, and one line per request.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::Betriebsart;
use crate::betrieb::{Abbruch, Betrieb, Faden, Harness, Huelle, Platz, Server};
pub use crate::betrieb::{FAEDEN_MAX, PARALLEL_MAX, TUNNEL_MAX, Uhr};
use crate::betriebsart::Regeln;
use crate::betriebsart::openai_lokal::{OpenaiLokal, Optionen};
use crate::codes::Code;
use crate::http::{self, KoerperLeser, Lesefehler};
use crate::kosten::{self, Kosten};
use crate::pfad::pfad_feld;
use crate::probelauf::Zaehlung;
use crate::protokoll::{self, Modellweg};
use crate::schein::Schein;
use crate::schluessel::Schluessel;
use crate::sperre::{Formen, Sperre};
use crate::ziel::{Verbinder, Ziel};

/// Largest `Content-Length` of a request (stage 8).
pub const KOERPER_MAX: u64 = 33_554_432;
/// Deadline of each read from the harness (head and body).
const HARNESS_FRIST: Duration = Duration::from_secs(60);

/// What one process of mode 1 serves: the call, the key and the target.
pub struct Lage {
    /// The options of `openai-lokal`.
    pub art: Optionen,
    /// Session of the call.
    pub sitzung: String,
    /// Route of the call.
    pub route: String,
    /// Folder of the chain.
    pub protokoll: PathBuf,
    /// The key from the key file; `None` over the holder (section 5.2, addendum of 18.12.2026).
    pub schluessel: Option<Schluessel>,
    /// The way over the holder, who sets the key himself; `None` with a key file.
    pub halter: Option<Halterziel>,
    /// The marker count of a trial run (section 9), else `None`.
    pub probelauf: Option<Zaehlung>,
    /// Whether the whole path stands in the field `pfad` of the line (`--protokoll-pfad-voll`, section 8).
    pub pfad_voll: bool,
    /// The certificate of the run (section 17a.3, point "Schein je Anfrage"): under Windows always set, and then every request
    /// must carry it ([`Code::ScheinFalsch`]); `None` under Unix, where no request is checked for it.
    pub schein: Option<Schein>,
}

/// The way of mode 1 over the holder (section 5.2, addendum of 18.12.2026): his endpoint, the own uid checked there,
/// and the target in `halter.json` whose key he sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Halterziel {
    /// The endpoint of the holder (the fixed path in the program, the path of a stand-in in a test).
    pub pfad: PathBuf,
    /// The own uid, checked at the socket and its folder.
    pub eigene_uid: u32,
    /// `--halter-ziel`.
    pub ziel: String,
}

/// The result of one request for its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ausgang {
    ergebnis: &'static str,
    grund: Option<Code>,
    status: u16,
    tokens: Option<(u64, u64)>,
    /// Whether the request carried a non-empty list `tools` (section 8a, item 4); only this feature of the request is kept.
    mit_werkzeugen: bool,
}

impl Ausgang {
    fn eigen(code: Code) -> Self {
        Self {
            ergebnis: code.ergebnis(),
            grund: Some(code),
            status: code.status(),
            tokens: None,
            mit_werkzeugen: false,
        }
    }
}

/// The service of one process of mode 1.
pub struct Dienst {
    lage: Lage,
    betriebsart: Betriebsart,
    modell: String,
    ziel: Ziel,
    regeln: Box<dyn Regeln>,
    verbinder: Box<dyn Verbinder>,
    betrieb: Betrieb,
    /// The cost options of the call (section 8a).
    kosten: Kosten,
    /// Whether no line of this process was the start load yet (section 8a, item 4). Held while a line is appended, so
    /// the order of the lines decides.
    startlast_offen: Mutex<bool>,
}

impl Server for Dienst {
    fn bediene(&self, harness: Harness) {
        Dienst::bediene(self, harness);
    }

    fn betrieb(&self) -> &Betrieb {
        &self.betrieb
    }
}

impl Dienst {
    /// The service for `lage`; `verbinder` opens connections to the target, `uhr` gives the time of each line.
    #[must_use]
    pub fn neu(lage: Lage, verbinder: Box<dyn Verbinder>, uhr: Uhr) -> Self {
        Self {
            betriebsart: Betriebsart::OpenaiLokal,
            modell: lage.art.modell.clone(),
            ziel: lage.art.ziel.clone(),
            regeln: Box::new(OpenaiLokal::neu(lage.art.modell.clone())),
            lage,
            verbinder,
            betrieb: Betrieb::neu(uhr),
            kosten: Kosten::default(),
            startlast_offen: Mutex::new(true),
        }
    }

    /// The service with the cost options of the call (section 8a): the price and the project of each line.
    #[must_use]
    pub fn mit_kosten(mut self, kosten: Kosten) -> Self {
        self.kosten = kosten;
        self
    }

    /// Waits until fewer than [`FAEDEN_MAX`] connections are served and takes a place.
    #[must_use]
    pub fn faden(self: &Arc<Self>) -> Faden {
        let server: Arc<dyn Server> = Arc::clone(self) as Arc<dyn Server>;
        Faden::nimm(server)
    }

    /// Waits at most `frist` until no connection is served any more; true if none is left.
    #[must_use]
    pub fn warte_leer(&self, frist: Duration) -> bool {
        self.betrieb.warte_leer(frist)
    }

    /// End of the process: every running request is torn down (each still writes its line), new ones too.
    pub fn abreissen_alle(&self) {
        self.betrieb.abreissen_alle();
    }

    /// Serves one connection of the harness: one request, one answer, one line, then the connection is closed.
    pub fn bediene(&self, harness: Harness) {
        let Some(anmeldung) = self.betrieb.anmelden(&harness) else {
            return;
        };
        let mut huelle = anmeldung.abbruch.huelle(harness);
        let _ = huelle.lesefrist(Some(HARNESS_FRIST));
        let mut pfad = None;
        if let Some(ausgang) = self.verarbeite(&mut huelle, &anmeldung.abbruch, &mut pfad) {
            self.zeile(ausgang, pfad);
        }
        let _ = huelle.shutdown(std::net::Shutdown::Both);
        drop(anmeldung);
    }

    /// The stages 1 to 10 and the way to the target. `None` only for `mw.protokoll_fehlt` (no line).
    /// `pfad` takes the limited path of the request as soon as the head is read, for the line (section 8).
    fn verarbeite(
        &self,
        h: &mut Huelle,
        abbruch: &Abbruch,
        pfad: &mut Option<String>,
    ) -> Option<Ausgang> {
        if self.betrieb.protokoll_kaputt.load(Ordering::SeqCst) {
            let _ = http::lies_anfragekopf(h);
            let _ = h.write_all(&Code::ProtokollFehlt.antwort());
            return None;
        }
        let Some((kopf, rest)) = http::lies_anfragekopf(h) else {
            return Some(ablehnen(h, Code::AnfrageUnlesbar));
        };
        // The certificate first, before the path, the places, the rules and the body; its line carries no path.
        if let Some(schein) = &self.lage.schein
            && !schein.angenommen(kopf.felder.iter().map(|(n, w)| (n.as_str(), w.as_str())))
        {
            return Some(ablehnen(h, Code::ScheinFalsch));
        }
        *pfad = Some(pfad_feld(&kopf.ziel, self.lage.pfad_voll));
        let Ok(laenge) = kopf.inhaltslaenge() else {
            return Some(ablehnen(h, Code::AnfrageUnlesbar));
        };
        let Some(_platz) = self.platz() else {
            return Some(ablehnen(h, Code::Ausgelastet));
        };
        if let Err(code) = self.regeln.pruefe_kopf(&kopf) {
            return Some(ablehnen(h, code));
        }
        if kopf.werte("transfer-encoding").next().is_some() {
            return Some(ablehnen(h, Code::ChunkedNichtUnterstuetzt));
        }
        let Some(laenge) = laenge else {
            return Some(ablehnen(h, Code::LaengeFehlt));
        };
        if laenge > KOERPER_MAX {
            return Some(ablehnen(h, Code::KoerperZuGross));
        }
        let Some(koerper) = lies_koerper(h, rest, laenge) else {
            return Some(ablehnen(h, Code::AnfrageUnlesbar));
        };
        let mit_werkzeugen = match self.regeln.pruefe_koerper(&koerper) {
            Ok(mit) => mit,
            Err(code) => return Some(ablehnen(h, code)),
        };
        if let Some(z) = &self.lage.probelauf
            && z.zaehle(&koerper).is_err()
        {
            return Some(ablehnen(h, Code::ZaehlungFehler));
        }
        if let Some(hz) = &self.lage.halter {
            return Some(self.ueber_halter(h, hz, &kopf, &koerper, abbruch, mit_werkzeugen));
        }
        let anfrage =
            self.regeln
                .an_ziel(&kopf, &koerper, &self.ziel, self.lage.schluessel.as_ref());
        Some(self.weiterreichen(h, anfrage, abbruch, mit_werkzeugen))
    }

    /// Stage 3: one of the [`PARALLEL_MAX`] places, or `None`.
    fn platz(&self) -> Option<Platz<'_>> {
        self.betrieb.platz(PARALLEL_MAX)
    }

    /// Sends the request to the target and hands the answer back through the leak lock.
    fn weiterreichen(
        &self,
        h: &mut Huelle,
        mut anfrage: Vec<u8>,
        abbruch: &Abbruch,
        mit_werkzeugen: bool,
    ) -> Ausgang {
        let verbindung = match self.verbinder.verbinde() {
            Ok(v) => v,
            Err(fehler) => return ziel_weg(h, &mut anfrage, fehler),
        };
        abbruch.setze_ziel(&self.betrieb, verbindung.abreissen);
        let mut strom = verbindung.strom;
        let gesendet = strom.write_all(&anfrage).and_then(|()| strom.flush());
        anfrage.fill(0);
        if gesendet.is_err() {
            return ablehnen(h, Code::ZielNichtErreichbar);
        }
        let (kopf, rest) = match http::lies_antwortkopf(&mut strom) {
            Ok(k) => k,
            Err(Lesefehler::Frist) => return ablehnen(h, Code::ZielFrist),
            Err(Lesefehler::Sonst) => return ablehnen(h, Code::ZielNichtErreichbar),
        };
        let Some(rahmung) = kopf.rahmung() else {
            return ablehnen(h, Code::ZielNichtErreichbar);
        };
        let schluessel: Vec<&[u8]> = self.lage.schluessel.iter().map(Schluessel::bytes).collect();
        let inhaltstyp = kopf.inhaltstyp();
        if inhaltstyp.is_some_and(|t| Formen::neu(&schluessel).fund(t)) {
            return ablehnen(h, Code::LeckGesperrt);
        }
        let antwortkopf = harness_kopf(kopf.status, inhaltstyp);
        let gerahmt = mit_koerper(kopf.status);
        let mut leser = KoerperLeser::neu(strom, rest, rahmung);
        let mut sperre = Sperre::neu(&schluessel);
        let mut zaehler = self.regeln.zaehler();
        let mut kopf_gesendet = false;
        let weiter = |tokens| Ausgang {
            ergebnis: "weitergereicht",
            grund: None,
            status: kopf.status,
            tokens,
            mit_werkzeugen,
        };
        // A write error towards the harness: its own line with the status of the target, no tokens (section 11). A
        // tear-down by the own end is no harness abort; its line stays `weitergereicht`.
        let abriss = |tokens| {
            if abbruch.gerissen() {
                return weiter(tokens);
            }
            Ausgang {
                status: kopf.status,
                ..Ausgang::eigen(Code::HarnessAbriss)
            }
        };
        loop {
            match leser.teil() {
                Ok(Some(teil)) => {
                    zaehler.teil(&teil);
                    let Some(frei) = sperre.teil(&teil) else {
                        if kopf_gesendet {
                            // The connection is torn down by `bediene` right after the line.
                            return Ausgang {
                                ergebnis: "leck_gesperrt",
                                grund: Some(Code::LeckGesperrt),
                                status: kopf.status,
                                tokens: None,
                                mit_werkzeugen,
                            };
                        }
                        return ablehnen(h, Code::LeckGesperrt);
                    };
                    if frei.is_empty() {
                        continue;
                    }
                    if !kopf_gesendet {
                        kopf_gesendet = true;
                        if h.write_all(&antwortkopf).is_err() {
                            return abriss(zaehler.ende());
                        }
                    }
                    if stueck_senden(h, gerahmt, &frei).is_err() {
                        return abriss(zaehler.ende());
                    }
                }
                Ok(None) => {
                    // The head if it did not go yet, the held rest and, only at this clean end of the body of the
                    // target, the last chunk, in one write; a failure of it is a harness abort like any other.
                    let mut schluss = if kopf_gesendet {
                        Vec::new()
                    } else {
                        antwortkopf.clone()
                    };
                    schluss.extend_from_slice(&stueck(gerahmt, &sperre.ende()));
                    if gerahmt {
                        schluss.extend_from_slice(b"0\r\n\r\n");
                    }
                    if h.write_all(&schluss).is_err() {
                        return abriss(zaehler.ende());
                    }
                    return weiter(zaehler.ende());
                }
                Err(_) => {
                    // A read error of the target, or its end inside the body: no last chunk, so the harness sees a
                    // broken answer and not a complete one.
                    if !kopf_gesendet {
                        let _ = h.write_all(&antwortkopf);
                    }
                    return weiter(zaehler.ende());
                }
            }
        }
    }

    /// The way over the holder (section 5.2, addendum of 18.12.2026): one connection per request with the check of the
    /// counterparty, the checked request as `modell.aufruf`, and the answer built out of `beginn`, `teil` and `ende`. The
    /// holder sets the key and runs the leak lock; the model path holds no key for this target. Fail closed: a failure of
    /// the holder ends the request with its own code, never with a fall back on a file.
    #[cfg(target_os = "linux")]
    fn ueber_halter(
        &self,
        h: &mut Huelle,
        hz: &Halterziel,
        kopf: &http::Anfragekopf,
        koerper: &[u8],
        abbruch: &Abbruch,
        mit_werkzeugen: bool,
    ) -> Ausgang {
        let Ok(mut k) = crate::halter::Klient::verbinde(&hz.pfad, hz.eigene_uid) else {
            return ablehnen(h, Code::HalterFehler);
        };
        if let Ok(f) = k.abreisser() {
            abbruch.setze_ziel(&self.betrieb, f);
        }
        if k.frist(Some(crate::halter::FRIST_KOPF)).is_err() {
            return ablehnen(h, Code::HalterFehler);
        }
        let id = k.naechste_id();
        let mut felder = vec![("content-type".to_owned(), "application/json".to_owned())];
        if let Some(a) = crate::betriebsart::openai_lokal::accept(kopf) {
            felder.push(("accept".to_owned(), a.to_owned()));
        }
        let pfad = crate::betriebsart::openai_lokal::PFAD;
        let gesendet =
            crate::halter::modell_aufruf(id, &hz.ziel, "POST", pfad, None, &felder, koerper)
                .and_then(|z| k.senden(&z));
        if let Err(c) = gesendet {
            return ablehnen(h, Code::aus_halter(c));
        }
        let (status, antwortfelder) = match k.naechste_zeile() {
            Ok(crate::halter::Zeile::Beginn { status, kopf }) => (status, kopf),
            Ok(
                crate::halter::Zeile::Ende(Some(c))
                | crate::halter::Zeile::Antwort { code: Some(c), .. },
            ) => return ablehnen(h, Code::aus_halter(&c)),
            Ok(_) => return ablehnen(h, Code::HalterFehler),
            Err(c) => return ablehnen(h, Code::aus_halter(c)),
        };
        let inhaltstyp = antwortfelder
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("content-type"))
            .map(|(_, w)| w.as_bytes());
        let antwortkopf = harness_kopf(status, inhaltstyp);
        self.koerper_vom_halter(h, &mut k, &antwortkopf, status, abbruch, mit_werkzeugen)
    }

    /// Mode 1 is built over the holder only under Linux; elsewhere the call never carries `--halter-ziel`.
    #[cfg(not(target_os = "linux"))]
    #[allow(clippy::unused_self, reason = "the same form as the Linux function")]
    fn ueber_halter(
        &self,
        h: &mut Huelle,
        _hz: &Halterziel,
        _kopf: &http::Anfragekopf,
        _koerper: &[u8],
        _abbruch: &Abbruch,
        _mit_werkzeugen: bool,
    ) -> Ausgang {
        ablehnen(h, Code::HalterFehler)
    }

    /// The body of an answer of the holder: the lines `teil` as chunks to the harness, counted for the tokens; the line
    /// `ende` closes it. A failure before the first byte is the own answer; after it the answer ends without its last
    /// chunk, and the line keeps the status that went out with the own code (section 5.1, "Ein Fehler nach der Zeile
    /// `beginn`").
    #[cfg(target_os = "linux")]
    fn koerper_vom_halter(
        &self,
        h: &mut Huelle,
        k: &mut crate::halter::Klient,
        antwortkopf: &[u8],
        status: u16,
        abbruch: &Abbruch,
        mit_werkzeugen: bool,
    ) -> Ausgang {
        let gerahmt = mit_koerper(status);
        let mut zaehler = self.regeln.zaehler();
        let mut kopf_gesendet = false;
        let weiter = |tokens| Ausgang {
            ergebnis: "weitergereicht",
            grund: None,
            status,
            tokens,
            mit_werkzeugen,
        };
        let abriss = |tokens| {
            if abbruch.gerissen() {
                return weiter(tokens);
            }
            Ausgang {
                status,
                ..Ausgang::eigen(Code::HarnessAbriss)
            }
        };
        let spaet = |h: &mut Huelle, code: Code, gesendet: bool| {
            if gesendet {
                return Ausgang {
                    status,
                    ..Ausgang::eigen(code)
                };
            }
            ablehnen(h, code)
        };
        loop {
            let z = match k.naechste_zeile() {
                Ok(z) => z,
                Err(c) => return spaet(h, Code::aus_halter(c), kopf_gesendet),
            };
            match z {
                crate::halter::Zeile::Teil(daten) => {
                    zaehler.teil(&daten);
                    if daten.is_empty() {
                        continue;
                    }
                    if !kopf_gesendet {
                        kopf_gesendet = true;
                        if h.write_all(antwortkopf).is_err() {
                            return abriss(zaehler.ende());
                        }
                    }
                    if stueck_senden(h, gerahmt, &daten).is_err() {
                        return abriss(zaehler.ende());
                    }
                }
                crate::halter::Zeile::Ende(None) => {
                    let mut schluss = if kopf_gesendet {
                        Vec::new()
                    } else {
                        antwortkopf.to_vec()
                    };
                    if gerahmt {
                        schluss.extend_from_slice(b"0\r\n\r\n");
                    }
                    if h.write_all(&schluss).is_err() {
                        return abriss(zaehler.ende());
                    }
                    return weiter(zaehler.ende());
                }
                crate::halter::Zeile::Ende(Some(c)) => {
                    return spaet(h, Code::aus_halter(&c), kopf_gesendet);
                }
                crate::halter::Zeile::Beginn { .. } | crate::halter::Zeile::Antwort { .. } => {
                    return spaet(h, Code::HalterFehler, kopf_gesendet);
                }
            }
        }
    }

    /// A connection that the entrance closed before its first byte (section 17a.3, addendum E1): no byte goes to the harness,
    /// and the chain gets one line with the fixed code. Only the codes of the entrance ([`Code::ohne_antwort`]) come here;
    /// any other code is ignored, so this way never writes the line of a request that was not refused at the entrance.
    pub fn abweisen(&self, code: Code) {
        if code.ohne_antwort() {
            self.zeile(Ausgang::eigen(code), None);
        }
    }

    /// Appends the line of a request; a failure blocks every further request (`mw.protokoll_fehlt`).
    /// The path stands in the line only at a rejection (section 8); a `GET` never gets past stage 4 or 5 here.
    fn zeile(&self, a: Ausgang, pfad: Option<String>) {
        // Only `weitergereicht` carries tokens; every other result is built without them.
        let (token_ein, token_aus) = a
            .tokens
            .map_or((None, None), |(ein, aus)| (Some(ein), Some(aus)));
        let m = Modellweg {
            zeit_ms: (self.betrieb.uhr)(),
            betriebsart: self.betriebsart.name().to_owned(),
            sitzung: self.lage.sitzung.clone(),
            route: self.lage.route.clone(),
            modell: self.modell.clone(),
            ergebnis: a.ergebnis.to_owned(),
            grund: a.grund.map(|c| c.code().to_owned()),
            status: u32::from(a.status),
            token_ein,
            token_aus,
            pfad: pfad.filter(|_| a.ergebnis == "abgelehnt"),
            host: None,
            projekt: self.kosten.projekt.clone(),
            startlast: false,
            preis: self.kosten.preis.clone(),
        };
        // The first line of the process with a success of the target whose request carried tools is the start load
        // (section 8a, item 4). The lock is held over the append, so the start load is the first such line in the chain,
        // and a failed append keeps it open.
        let mut offen = self
            .startlast_offen
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let m = Modellweg {
            startlast: kosten::ist_startlast(*offen, &m.ergebnis, m.status, a.mit_werkzeugen),
            ..m
        };
        if protokoll::anhaengen_modellweg(&self.lage.protokoll, &m).is_err() {
            self.betrieb.protokoll_kaputt.store(true, Ordering::SeqCst);
        } else if m.startlast {
            *offen = false;
        }
    }
}

/// Sends an own answer and returns its result.
/// No connection to the target: the request is cleared, the answer names why (section 6).
fn ziel_weg(h: &mut Huelle, anfrage: &mut [u8], fehler: crate::ziel::Zielfehler) -> Ausgang {
    anfrage.fill(0);
    ablehnen(h, Code::aus_zielfehler(fehler))
}

fn ablehnen(h: &mut Huelle, code: Code) -> Ausgang {
    let _ = h.write_all(&code.antwort());
    Ausgang::eigen(code)
}

/// The body of exactly `laenge` bytes: the bytes after the head and the rest from the stream. Too few: `None`.
/// Bytes beyond the length are not read.
fn lies_koerper<R: Read>(h: &mut R, mut koerper: Vec<u8>, laenge: u64) -> Option<Vec<u8>> {
    let n = usize::try_from(laenge).ok()?;
    if koerper.len() >= n {
        koerper.truncate(n);
        return Some(koerper);
    }
    let fehlt = u64::try_from(n - koerper.len()).ok()?;
    h.take(fehlt).read_to_end(&mut koerper).ok()?;
    (koerper.len() == n).then_some(koerper)
}

/// The head to the harness: status, `content-type` of the target if it passed, own framing. A body goes `chunked`, so the
/// harness can tell a complete answer (with the last chunk) from a broken one; an answer without a body (1xx, 204, 304)
/// has no framing of a body.
fn harness_kopf(status: u16, inhaltstyp: Option<&[u8]>) -> Vec<u8> {
    let mut v = format!("HTTP/1.1 {status} \r\n").into_bytes();
    if let Some(t) = inhaltstyp {
        v.extend_from_slice(b"content-type: ");
        v.extend_from_slice(t);
        v.extend_from_slice(b"\r\n");
    }
    if mit_koerper(status) {
        v.extend_from_slice(b"transfer-encoding: chunked\r\n");
    }
    v.extend_from_slice(b"Connection: close\r\n\r\n");
    v
}

/// Whether an answer with this status has a body (RFC 9110, section 6.4.1: never for 1xx, 204 and 304).
fn mit_koerper(status: u16) -> bool {
    !(status < 200 || status == 204 || status == 304)
}

/// Bytes of the body to the harness: one chunk when the answer is `gerahmt`, else as they are; an empty part writes
/// nothing (an empty chunk would be the last one).
fn stueck_senden(h: &mut Huelle, gerahmt: bool, bytes: &[u8]) -> std::io::Result<()> {
    h.write_all(&stueck(gerahmt, bytes))
}

/// The bytes of [`stueck_senden`]: one chunk when `gerahmt`, else the bytes as they are; nothing for an empty part.
fn stueck(gerahmt: bool, bytes: &[u8]) -> Vec<u8> {
    if bytes.is_empty() {
        return Vec::new();
    }
    if !gerahmt {
        return bytes.to_vec();
    }
    let mut stueck = format!("{:x}\r\n", bytes.len()).into_bytes();
    stueck.extend_from_slice(bytes);
    stueck.extend_from_slice(b"\r\n");
    stueck
}

#[cfg(test)]
mod tests {
    use super::{Dienst, FAEDEN_MAX, Lage, PARALLEL_MAX, harness_kopf, lies_koerper};
    use crate::betriebsart::openai_lokal::Optionen;
    use crate::codes::Code;
    use crate::schluessel::Schluessel;
    use crate::ziel::{Verbinder, Verbindung, Ziel, Zielfehler};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    struct Nie;

    impl Verbinder for Nie {
        fn verbinde(&self) -> Result<Verbindung, Zielfehler> {
            Err(Zielfehler::NichtErreichbar)
        }
    }

    fn dienst() -> Arc<Dienst> {
        dienst_in(PathBuf::from("/nicht/da"))
    }

    fn dienst_in(protokoll: PathBuf) -> Arc<Dienst> {
        let lage = Lage {
            art: Optionen {
                ziel: Ziel::lies("http://127.0.0.1:9/v1").expect("target"),
                modell: "m".to_owned(),
                schluessel_datei: Some(PathBuf::from("/x")),
                halter_ziel: None,
            },
            sitzung: "s".to_owned(),
            route: "r".to_owned(),
            protokoll,
            schluessel: Some(Schluessel::fuer_test(b"k")),
            halter: None,
            probelauf: None,
            pfad_voll: false,
            schein: None,
        };
        Arc::new(Dienst::neu(lage, Box::new(Nie), Box::new(|| 0)))
    }

    #[test]
    fn eight_places_and_no_ninth() {
        let d = dienst();
        let plaetze: Vec<_> = (0..PARALLEL_MAX)
            .map(|_| d.platz().expect("a place"))
            .collect();
        assert!(d.platz().is_none());
        drop(plaetze);
        assert!(d.platz().is_some());
    }

    #[test]
    fn sixty_four_threads_and_no_more() {
        let d = dienst();
        let (tx, rx) = mpsc::channel();
        let d2 = Arc::clone(&d);
        std::thread::spawn(move || {
            let alle: Vec<_> = (0..FAEDEN_MAX).map(|_| d2.faden()).collect();
            tx.send(alle).expect("send");
        });
        let alle = rx.recv_timeout(Duration::from_secs(2)).expect("64 places");
        let (tx, rx) = mpsc::channel();
        let d3 = Arc::clone(&d);
        std::thread::spawn(move || {
            let f = d3.faden();
            let _ = tx.send(());
            drop(f);
        });
        assert!(
            rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "a 65th place"
        );
        assert!(!d.warte_leer(Duration::from_millis(20)));
        drop(alle);
        rx.recv_timeout(Duration::from_secs(2))
            .expect("a freed place");
        assert!(d.warte_leer(Duration::from_secs(2)));
    }

    #[test]
    fn the_body_has_exactly_its_length() {
        assert_eq!(
            lies_koerper(&mut &b"cdef"[..], b"ab".to_vec(), 4),
            Some(b"abcd".to_vec())
        );
        assert_eq!(
            lies_koerper(&mut &b""[..], b"abc".to_vec(), 2),
            Some(b"ab".to_vec())
        );
        assert_eq!(
            lies_koerper(&mut &b""[..], b"ab".to_vec(), 2),
            Some(b"ab".to_vec())
        );
        assert_eq!(lies_koerper(&mut &b"c"[..], b"ab".to_vec(), 4), None);
        assert_eq!(lies_koerper(&mut &b""[..], Vec::new(), 0), Some(Vec::new()));
        assert_eq!(
            lies_koerper(&mut &b"bcdEXTRA"[..], b"a".to_vec(), 4),
            Some(b"abcd".to_vec())
        );
    }

    /// A refusal at the entrance (section 17a.3, addendum E1) writes exactly one line with its code, status 403 and no path;
    /// a code that does not belong to the entrance writes nothing on this way.
    #[test]
    fn a_refusal_at_the_entrance_writes_one_line() {
        let ordner = std::env::temp_dir().join(format!("mw-unit-abweisen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir(&ordner).expect("folder");
        let d = dienst_in(ordner.clone());
        d.abweisen(Code::PeerFremdeSitzung);
        d.abweisen(Code::ModellNichtErlaubt);
        let mut zeilen = Vec::new();
        for eintrag in std::fs::read_dir(&ordner).expect("read") {
            let pfad = eintrag.expect("entry").path();
            let name = pfad.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with("gateway-")
                && pfad
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
            {
                let text = std::fs::read_to_string(&pfad).expect("lines");
                zeilen.extend(text.lines().map(str::to_owned));
            }
        }
        std::fs::remove_dir_all(&ordner).expect("remove");
        assert_eq!(zeilen.len(), 1, "{zeilen:?}");
        let z = &zeilen[0];
        assert!(z.contains("\"grund\":\"mw.peer_fremde_sitzung\""), "{z}");
        assert!(z.contains("\"ergebnis\":\"abgelehnt\""), "{z}");
        assert!(z.contains("\"status\":403"), "{z}");
        assert!(z.contains("\"pfad\":null"), "{z}");
    }

    #[test]
    fn the_head_to_the_harness() {
        assert_eq!(
            harness_kopf(302, None),
            b"HTTP/1.1 302 \r\ntransfer-encoding: chunked\r\nConnection: close\r\n\r\n".to_vec()
        );
        assert_eq!(
            harness_kopf(200, Some(b"a/b")),
            b"HTTP/1.1 200 \r\ncontent-type: a/b\r\ntransfer-encoding: chunked\r\nConnection: close\r\n\r\n"
                .to_vec()
        );
        assert_eq!(
            harness_kopf(204, None),
            b"HTTP/1.1 204 \r\nConnection: close\r\n\r\n".to_vec()
        );
        assert_eq!(
            harness_kopf(304, None),
            b"HTTP/1.1 304 \r\nConnection: close\r\n\r\n".to_vec()
        );
        assert_eq!(
            harness_kopf(199, None),
            b"HTTP/1.1 199 \r\nConnection: close\r\n\r\n".to_vec()
        );
    }
}

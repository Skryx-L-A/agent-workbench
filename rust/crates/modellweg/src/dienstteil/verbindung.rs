//! One connection of the pipe from the session line to the last line (contract 8, section 17a.10, points 5 to 7), against three
//! traits: the stream of the exit ([`Leitung`]), the way to the holder ([`Halterweg`]) and the chain of the session ([`Kette`]).
//! Under Windows they are `peerkanal` and the chain of the person; in the tests stand-ins that replay `faelle/dienstteil.json`.
//!
//! The order:
//! 1. The session line ([`zeilen::sitzung_lesen`]), then the folder of the chain, opened and checked for the person of the SID
//!    of the pipe and held until the connection ends (`mw.protokoll_fremd`, 17a.4); then `ok`.
//! 2. Exactly one request after B2 ([`zeilen::anfrage_pruefen`]); a refusal writes the line of the service first
//!    (`mw.teile_weichen_ab`), a second session line is refused without a line.
//! 3. A new connection to the holder; its owner must be the service SID of the holder before the first byte goes out
//!    (decision b). Then the request with `konto` from the pipe.
//! 4. Every line of the holder goes back byte for byte. An own error line only before the first line of the holder; a code of
//!    the holder before `beginn` gets the line of the service before its line goes back (B4).
//! 5. In the stream after `beginn` with 101: `strom.teil` and `strom.ende` of this `id` go to the holder unchanged; every other
//!    line breaks both ways.

use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::regeln::Regeln;
use super::zeilen::{self, Anfrage, Code, Halterzeile, Op, Sitzung, ZEILE_MAX, ZeileDienstteil};

/// A stream of the pipe with a read limit: the exit side and the holder side. A read that waits longer than the limit returns
/// [`io::ErrorKind::TimedOut`] (or `WouldBlock`) and the stream stays.
pub trait Leitung: Read + Write {
    /// Sets the limit of every following read.
    fn lesefrist(&mut self, frist: Option<Duration>);
}

/// Why the way to the holder did not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HalterLage {
    /// No pipe, busy, or refused before the owner could be read.
    Fehlt,
    /// The owner of the pipe instance is not the service SID of the holder.
    Unecht,
}

/// The way to the holder: a new connection per request.
pub trait Halterweg {
    /// The stream.
    type Leitung: Leitung;
    /// Opens a connection and returns it with the owner of the pipe instance as read before any byte.
    ///
    /// # Errors
    /// [`HalterLage`].
    fn verbinden(&self) -> Result<(Self::Leitung, Option<String>), HalterLage>;
    /// The SID that must own the pipe of the holder (`NT SERVICE\wb-halter`).
    fn besitzer_soll(&self) -> &str;
}

/// The chain of the session: its folder, opened and checked, and the append of the line of the service.
pub trait Kette {
    /// What holds the checked folder until the connection ends, so that the line goes into the folder that was checked.
    type Griff;
    /// Opens the folder `ordner` of the chain for the person of `sid` and checks it on what it holds; `None` when the folder is
    /// not the folder of that person or cannot be opened or checked (`mw.protokoll_fremd`, fail closed).
    fn oeffnen(&self, ordner: &str, sid: &str) -> Option<Self::Griff>;
    /// Appends the line `z` of the session `s` in the folder `ordner` that [`Kette::oeffnen`] gave.
    ///
    /// # Errors
    /// [`Schreibfehler`] when the line cannot be appended.
    fn schreiben(
        &self,
        ordner: &Self::Griff,
        s: &Sitzung,
        z: &ZeileDienstteil,
    ) -> Result<(), Schreibfehler>;
}

/// The line of the service could not be appended to the chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schreibfehler {
    /// A fault of writing (`mw.protokoll_fehlt`).
    Fehlt,
    /// A file of the chain was refused: redirected, with another link, or not the checked one (`mw.protokoll_fremd`).
    Fremd,
}

/// The time limits of one connection.
#[derive(Debug, Clone, Copy)]
pub struct Fristen {
    /// Until the first line of the holder (`mw.halter_frist`, 600 s).
    pub beginn: Duration,
    /// The step of every wait, after which the stop is looked at.
    pub takt: Duration,
}

/// The limits of the service: 600 s until `beginn`, a step of 100 ms.
pub const FRISTEN: Fristen = Fristen {
    beginn: Duration::from_secs(600),
    takt: Duration::from_millis(100),
};

/// How a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ende {
    /// Both ways were broken (a foreign line in the stream, a line of the holder that cannot be read, an error of writing, or the
    /// stop).
    pub abriss: bool,
}

/// The lines of a stream, kept across reads that wait.
#[derive(Debug, Default)]
pub struct Zeilen {
    puffer: Vec<u8>,
}

/// One step of [`Zeilen::naechste`].
#[derive(Debug, PartialEq, Eq)]
pub enum Gelesen {
    /// A whole line, without its LF.
    Zeile(Vec<u8>),
    /// The read waited without a whole line.
    Warten,
    /// The end of the stream (a rest without LF counts as no line).
    Ende,
    /// More than [`ZEILE_MAX`] bytes without LF, or an error of the system.
    Fehler,
}

impl Zeilen {
    /// The next line of `s`: whatever is held, then one read.
    pub fn naechste(&mut self, s: &mut impl Read) -> Gelesen {
        let mut stueck = vec![0_u8; 65_536];
        loop {
            if let Some(i) = self.puffer.iter().position(|b| *b == b'\n') {
                let mut zeile: Vec<u8> = self.puffer.drain(..=i).collect();
                zeile.pop();
                return Gelesen::Zeile(zeile);
            }
            if self.puffer.len() > ZEILE_MAX {
                return Gelesen::Fehler;
            }
            match s.read(&mut stueck) {
                Ok(0) => return Gelesen::Ende,
                Ok(n) => self.puffer.extend_from_slice(&stueck[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    return Gelesen::Warten;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Gelesen::Fehler,
            }
        }
    }
}

/// Waits for the next whole line of `s`, looking at `halt` after every step; `Warten` is never returned.
fn warte_zeile(z: &mut Zeilen, s: &mut impl Read, halt: &dyn Fn() -> bool) -> Gelesen {
    loop {
        match z.naechste(s) {
            Gelesen::Warten if !halt() => {}
            Gelesen::Warten => return Gelesen::Fehler,
            anders => return anders,
        }
    }
}

fn senden(s: &mut impl Write, zeile: &[u8]) -> bool {
    let mut b = Vec::with_capacity(zeile.len() + 1);
    b.extend_from_slice(zeile);
    b.push(b'\n');
    s.write_all(&b).and_then(|()| s.flush()).is_ok()
}

/// Everything one connection needs besides its streams.
pub struct Umgebung<'a, H: Halterweg, K: Kette> {
    /// The rules of `halter.json`.
    pub regeln: &'a Regeln,
    /// The way to the holder.
    pub halter: &'a H,
    /// The chain.
    pub kette: &'a K,
    /// The time limits.
    pub fristen: Fristen,
    /// The stop of the service: once set, the connection ends with a break.
    pub halt: &'a dyn Fn() -> bool,
}

/// The end of a connection with a break of the pipe.
const ABRISS: Ende = Ende { abriss: true };

/// Serves one connection of the exit whose pipe measured `sid` (point 5, decision b).
pub fn bedienen<A: Leitung, H: Halterweg, K: Kette>(
    ausgang: &mut A,
    sid: &str,
    u: &Umgebung<'_, H, K>,
) -> Ende {
    ausgang.lesefrist(Some(u.fristen.takt));
    let mut von_ausgang = Zeilen::default();
    // the folder stays held until the end of the connection
    let (sitzung, ordner) = match eroeffnen(ausgang, &mut von_ausgang, sid, u) {
        Ok(offen) => offen,
        Err(ende) => return ende,
    };
    let anfrage = match anfrage_lesen(ausgang, &mut von_ausgang, &sitzung, &ordner, sid, u) {
        Ok(anfrage) => anfrage,
        Err(ende) => return ende,
    };
    weiterreichen(ausgang, &mut von_ausgang, &sitzung, &ordner, &anfrage, u)
}

/// The next line of the exit, or the end: a line too long or broken answers `mw.teile_weichen_ab` and breaks.
fn zeile_vom_ausgang<A: Leitung>(
    ausgang: &mut A,
    von_ausgang: &mut Zeilen,
    halt: &dyn Fn() -> bool,
) -> Result<Vec<u8>, Ende> {
    match warte_zeile(von_ausgang, ausgang, halt) {
        Gelesen::Zeile(zeile) => Ok(zeile),
        Gelesen::Fehler => {
            let _ = senden(
                ausgang,
                zeilen::fehlerzeile(Code::TeileWeichenAb, None).as_bytes(),
            );
            Err(ABRISS)
        }
        _ => Err(Ende::default()),
    }
}

/// Step 1: the session line, then the folder of the chain for the person of the pipe, then `ok`.
fn eroeffnen<A: Leitung, H: Halterweg, K: Kette>(
    ausgang: &mut A,
    von_ausgang: &mut Zeilen,
    sid: &str,
    u: &Umgebung<'_, H, K>,
) -> Result<(Sitzung, K::Griff), Ende> {
    let erste = zeile_vom_ausgang(ausgang, von_ausgang, u.halt)?;
    let sitzung = match zeilen::sitzung_lesen(&erste) {
        Ok(sitzung) => sitzung,
        Err(id) => {
            let _ = senden(
                ausgang,
                zeilen::fehlerzeile(Code::TeileWeichenAb, id.as_ref()).as_bytes(),
            );
            return Err(Ende::default());
        }
    };
    // the folder of the chain is the one of the person of the pipe, never of another person (17a.4)
    let Some(ordner) = u.kette.oeffnen(&sitzung.protokoll, sid) else {
        let _ = senden(
            ausgang,
            zeilen::fehlerzeile(Code::ProtokollFremd, Some(&sitzung.id)).as_bytes(),
        );
        return Err(Ende::default());
    };
    if !senden(ausgang, zeilen::okzeile(&sitzung.id).as_bytes()) {
        return Err(ABRISS);
    }
    Ok((sitzung, ordner))
}

/// Step 2: exactly one request after B2; a refusal writes the line of the service first, a second session line is refused
/// without a line.
fn anfrage_lesen<A: Leitung, H: Halterweg, K: Kette>(
    ausgang: &mut A,
    von_ausgang: &mut Zeilen,
    sitzung: &Sitzung,
    ordner: &K::Griff,
    sid: &str,
    u: &Umgebung<'_, H, K>,
) -> Result<Anfrage, Ende> {
    let zweite = zeile_vom_ausgang(ausgang, von_ausgang, u.halt)?;
    if let Some(wert) = zeilen::lies(&zweite)
        && wert.get("op").and_then(Value::as_str) == Some(zeilen::SITZUNG_OP)
    {
        let _ = senden(
            ausgang,
            zeilen::fehlerzeile(Code::TeileWeichenAb, wert.get("id")).as_bytes(),
        );
        return Err(Ende::default());
    }
    zeilen::anfrage_pruefen(&zweite, sitzung, u.regeln, sid).map_err(|abgelehnt| {
        let id = abgelehnt.wert.as_ref().and_then(|wert| wert.get("id"));
        let zeile = zeilen::zeile(
            sitzung,
            abgelehnt.wert.as_ref(),
            None,
            "abgelehnt",
            Code::TeileWeichenAb.code(),
            502,
        );
        let code =
            eigene_zeile(u.kette, ordner, sitzung, zeile.as_ref()).unwrap_or(Code::TeileWeichenAb);
        let _ = senden(ausgang, zeilen::fehlerzeile(code, id).as_bytes());
        Ende::default()
    })
}

/// Step 3: the connection to the holder, accepted only when the owner of its pipe instance, read before any byte, is the
/// holder. The error code differs at the start (`vorhanden`) from a request in operation.
fn halter_verbinden<H: Halterweg>(halter: &H, beim_start: bool) -> Result<H::Leitung, Code> {
    match halter.verbinden() {
        Ok((leitung, besitzer)) if besitzer.as_deref() == Some(halter.besitzer_soll()) => {
            Ok(leitung)
        }
        Ok(_) | Err(HalterLage::Unecht) if beim_start => Err(Code::HalterUnecht),
        Err(HalterLage::Fehlt) if beim_start => Err(Code::HalterFehlt),
        _ => Err(Code::HalterFehler),
    }
}

/// Steps 3 to 5: the holder with the check of its owner, its first line within its limit, then the answer line by line.
fn weiterreichen<A: Leitung, H: Halterweg, K: Kette>(
    ausgang: &mut A,
    von_ausgang: &mut Zeilen,
    sitzung: &Sitzung,
    ordner: &K::Griff,
    anfrage: &Anfrage,
    u: &Umgebung<'_, H, K>,
) -> Ende {
    let id = anfrage.wert.get("id").cloned().unwrap_or(Value::Null);
    // the code of an own error line before the first line of the holder, with the line of the service (B4)
    let eigener_fehler = |ausgang: &mut A, code: Code| {
        let zeile = zeilen::zeile(
            sitzung,
            Some(&anfrage.wert),
            anfrage.regel.as_deref(),
            "ziel_fehler",
            code.code(),
            code.wert(),
        );
        let code = eigene_zeile(u.kette, ordner, sitzung, zeile.as_ref()).unwrap_or(code);
        let _ = senden(ausgang, zeilen::fehlerzeile(code, Some(&id)).as_bytes());
    };
    // 3. the holder, its owner before any byte
    let mut halter = match halter_verbinden(u.halter, anfrage.op == Op::Vorhanden) {
        Ok(leitung) => leitung,
        Err(code) => {
            eigener_fehler(ausgang, code);
            return Ende::default();
        }
    };
    if !senden(&mut halter, anfrage.an_halter.as_bytes()) {
        eigener_fehler(ausgang, Code::HalterFehler);
        return Ende::default();
    }
    // 4. the first line of the holder within its limit
    halter.lesefrist(Some(u.fristen.takt));
    let mut von_halter = Zeilen::default();
    let anfang = Instant::now();
    let erste_h = loop {
        match von_halter.naechste(&mut halter) {
            Gelesen::Zeile(zeile) => break zeile,
            Gelesen::Warten if (u.halt)() => return ABRISS,
            Gelesen::Warten if anfang.elapsed() >= u.fristen.beginn => {
                eigener_fehler(ausgang, Code::HalterFrist);
                return Ende::default();
            }
            Gelesen::Warten => {}
            Gelesen::Ende | Gelesen::Fehler => {
                eigener_fehler(ausgang, Code::HalterFehler);
                return Ende::default();
            }
        }
    };
    let Some(kopf) = Halterzeile::lies(&erste_h) else {
        return ABRISS;
    };
    if kopf.fehler_vor_beginn() {
        let (code, status) = zeilen::halter_abbild(kopf.code.as_deref().unwrap_or_default());
        let zeile = zeilen::zeile(
            sitzung,
            Some(&anfrage.wert),
            anfrage.regel.as_deref(),
            "ziel_fehler",
            code,
            status,
        );
        if let Some(eigen) = eigene_zeile(u.kette, ordner, sitzung, zeile.as_ref()) {
            let _ = senden(ausgang, zeilen::fehlerzeile(eigen, Some(&id)).as_bytes());
            return Ende::default();
        }
    }
    if !senden(ausgang, &erste_h) {
        return ABRISS;
    }
    if kopf.letzte() {
        return Ende::default();
    }
    if anfrage.op == Op::Strom && kopf.art == "beginn" && kopf.status == Some(101) {
        return strom(
            ausgang,
            von_ausgang,
            &mut halter,
            &mut von_halter,
            &id,
            u.halt,
        );
    }
    // 5. the rest of the answer: `teil` until `ende`
    loop {
        match warte_zeile(&mut von_halter, &mut halter, u.halt) {
            Gelesen::Zeile(zeile) => {
                if !senden(ausgang, &zeile) {
                    return ABRISS;
                }
                if Halterzeile::lies(&zeile).is_none_or(|h| h.letzte()) {
                    return Ende::default();
                }
            }
            Gelesen::Ende => return Ende::default(),
            _ => return ABRISS,
        }
    }
}

/// The line of the service, if the request writes one: `None` after a written line or without a line, else
/// [`Code::ProtokollFehlt`] or, for a refused file of the chain, [`Code::ProtokollFremd`] (then nobody writes a line, point 7).
fn eigene_zeile<K: Kette>(
    kette: &K,
    ordner: &K::Griff,
    s: &Sitzung,
    z: Option<&ZeileDienstteil>,
) -> Option<Code> {
    let z = z?;
    kette.schreiben(ordner, s, z).err().map(|f| match f {
        Schreibfehler::Fehlt => Code::ProtokollFehlt,
        Schreibfehler::Fremd => Code::ProtokollFremd,
    })
}

/// Point 6, step 6: the stream after `beginn` with 101, both ways in turn until the end of either side or the last line of the
/// holder.
fn strom<A: Leitung, L: Leitung>(
    ausgang: &mut A,
    von_ausgang: &mut Zeilen,
    halter: &mut L,
    von_halter: &mut Zeilen,
    id: &Value,
    halt: &dyn Fn() -> bool,
) -> Ende {
    loop {
        if halt() {
            return ABRISS;
        }
        match von_ausgang.naechste(ausgang) {
            Gelesen::Zeile(z) => {
                if !zeilen::strom_zeile_ok(&z, id) || !senden(halter, &z) {
                    return ABRISS;
                }
                continue;
            }
            Gelesen::Warten => {}
            Gelesen::Ende => return Ende::default(),
            Gelesen::Fehler => return ABRISS,
        }
        match von_halter.naechste(halter) {
            Gelesen::Zeile(z) => {
                if !senden(ausgang, &z) {
                    return ABRISS;
                }
                if Halterzeile::lies(&z).is_none_or(|h| h.letzte()) {
                    return Ende::default();
                }
            }
            Gelesen::Warten => {}
            Gelesen::Ende => return Ende::default(),
            Gelesen::Fehler => return ABRISS,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use serde_json::json;

    use super::*;

    /// A reader that waits once between its two parts.
    struct Stockend(Vec<Result<Vec<u8>, io::ErrorKind>>);

    impl Read for Stockend {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            match self.0.remove(0) {
                Ok(d) => {
                    b[..d.len()].copy_from_slice(&d);
                    Ok(d.len())
                }
                Err(k) => Err(k.into()),
            }
        }
    }

    #[test]
    fn zeilen_ueber_wartende_lesungen() {
        let mut s = Stockend(vec![
            Ok(b"ab".to_vec()),
            Err(io::ErrorKind::TimedOut),
            Ok(b"c\nd\n".to_vec()),
            Err(io::ErrorKind::Interrupted),
            Ok(b"rest".to_vec()),
        ]);
        let mut z = Zeilen::default();
        assert_eq!(z.naechste(&mut s), Gelesen::Warten);
        assert_eq!(z.naechste(&mut s), Gelesen::Zeile(b"abc".to_vec()));
        assert_eq!(z.naechste(&mut s), Gelesen::Zeile(b"d".to_vec()));
        assert_eq!(z.naechste(&mut s), Gelesen::Ende);
        let mut f = Stockend(vec![Err(io::ErrorKind::BrokenPipe)]);
        assert_eq!(Zeilen::default().naechste(&mut f), Gelesen::Fehler);
    }

    #[test]
    fn zeile_bis_zur_grenze() {
        let mut z = Zeilen {
            puffer: vec![b'a'; ZEILE_MAX],
        };
        let mut s = Stockend(vec![Ok(b"\n".to_vec())]);
        assert!(matches!(z.naechste(&mut s), Gelesen::Zeile(l) if l.len() == ZEILE_MAX));
        let mut z = Zeilen {
            puffer: vec![b'a'; ZEILE_MAX + 1],
        };
        let mut s = Stockend(vec![Ok(b"\n".to_vec())]);
        assert_eq!(z.naechste(&mut s), Gelesen::Fehler);
    }

    #[test]
    fn warten_endet_nur_mit_dem_halt() {
        let lesungen = || Stockend(vec![Err(io::ErrorKind::TimedOut), Ok(b"x\n".to_vec())]);
        assert_eq!(
            warte_zeile(&mut Zeilen::default(), &mut lesungen(), &|| false),
            Gelesen::Zeile(b"x".to_vec())
        );
        assert_eq!(
            warte_zeile(&mut Zeilen::default(), &mut lesungen(), &|| true),
            Gelesen::Fehler
        );
    }

    const SID: &str = "S-1-5-21-1000000001-1000000002-1000000003-1001";
    const HALTER: &str = "S-1-5-80-1-2-3-4-5";
    const ZIEL: &str = "api.individual.githubcopilot.com";

    /// A stream: its reads in turn, then the end or, with `wartet`, a wait without end; what is written is kept.
    struct Probe {
        lesungen: Vec<Result<Vec<u8>, io::ErrorKind>>,
        wartet: bool,
        geschrieben: Rc<RefCell<Vec<u8>>>,
    }

    impl Probe {
        fn neu(lesungen: Vec<Result<Vec<u8>, io::ErrorKind>>, wartet: bool) -> Self {
            Self {
                lesungen,
                wartet,
                geschrieben: Rc::default(),
            }
        }
    }

    fn zeilen_von(b: &RefCell<Vec<u8>>) -> Vec<String> {
        String::from_utf8(b.borrow().clone())
            .expect("UTF-8")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    impl Read for Probe {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            if self.lesungen.is_empty() {
                return if self.wartet {
                    Err(io::ErrorKind::TimedOut.into())
                } else {
                    Ok(0)
                };
            }
            match self.lesungen.remove(0) {
                Ok(d) => {
                    b[..d.len()].copy_from_slice(&d);
                    Ok(d.len())
                }
                Err(k) => Err(k.into()),
            }
        }
    }

    impl Write for Probe {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.geschrieben.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Leitung for Probe {
        fn lesefrist(&mut self, _frist: Option<Duration>) {}
    }

    /// The holder: one connection with the expected owner.
    struct Halter(RefCell<Option<Probe>>);

    impl Halterweg for Halter {
        type Leitung = Probe;

        fn verbinden(&self) -> Result<(Probe, Option<String>), HalterLage> {
            let l = self.0.borrow_mut().take().ok_or(HalterLage::Fehlt)?;
            Ok((l, Some(HALTER.to_owned())))
        }

        fn besitzer_soll(&self) -> &str {
            HALTER
        }
    }

    /// The chain of the person of the pipe.
    #[derive(Default)]
    struct Protokoll(RefCell<Vec<ZeileDienstteil>>);

    impl Kette for Protokoll {
        type Griff = ();

        fn oeffnen(&self, _ordner: &str, sid: &str) -> Option<()> {
            (sid == SID).then_some(())
        }
        fn schreiben(
            &self,
            _ordner: &(),
            _s: &Sitzung,
            z: &ZeileDienstteil,
        ) -> Result<(), Schreibfehler> {
            self.0.borrow_mut().push(z.clone());
            Ok(())
        }
    }

    fn zeile(v: &Value) -> String {
        formate::kette::kanonisch(v).expect("kanonisch")
    }

    fn mit_lf(zeilen: &[String]) -> Vec<u8> {
        zeilen
            .iter()
            .flat_map(|z| format!("{z}\n").into_bytes())
            .collect()
    }

    fn sitzung() -> String {
        zeile(
            &json!({"fassung": 1, "id": 0, "op": "dienstteil.sitzung", "pfad_voll": false,
            "protokoll": r"C:\Users\person-a\AppData\Local\werkbank\sitzungen\s-1\protokoll", "route": "r-1",
            "sitzung": "s-1", "ziele": {ZIEL: "plan"}}),
        )
    }

    fn aufruf() -> String {
        zeile(
            &json!({"abfrage": null, "fassung": 1, "id": 1, "koerper_b64": "", "kopf": {}, "methode": "GET",
            "op": "modell.aufruf", "pfad": "/models", "ziel": ZIEL}),
        )
    }

    fn strom_anfrage() -> String {
        zeile(
            &json!({"abfrage": null, "fassung": 1, "id": 1, "kopf": {}, "op": "modell.strom",
            "pfad": "/responses", "ziel": ZIEL}),
        )
    }

    fn strom_teil() -> String {
        zeile(&json!({"b64": "AA==", "fassung": 1, "id": 1, "op": "strom.teil"}))
    }

    const OK: &str = r#"{"art":"antwort","fassung":1,"id":0,"ok":true}"#;
    const ANTWORT: &str = r#"{"art":"antwort","fassung":1,"id":1,"ok":true}"#;
    const TEIL: &str = r#"{"art":"teil","b64":"AA==","fassung":1,"id":1}"#;
    const ENDE: &str = r#"{"art":"ende","fassung":1,"id":1,"ok":true}"#;

    fn beginn(status: u16) -> String {
        format!(r#"{{"art":"beginn","fassung":1,"id":1,"kopf":{{}},"status":{status}}}"#)
    }

    /// What one connection did.
    struct Lauf {
        ende: Ende,
        an_ausgang: Vec<String>,
        an_halter: Vec<String>,
    }

    /// One connection: the exit and the holder as `Probe`, the first line of the holder within `beginn`.
    fn lauf(mut ausgang: Probe, halter: Probe, beginn: Duration) -> Lauf {
        let an_halter = Rc::clone(&halter.geschrieben);
        let regeln = Regeln::aus(
            &BTreeMap::from([(
                ZIEL.to_owned(),
                vec!["GET /*".to_owned(), "POST /*".to_owned()],
            )]),
            &[],
        );
        let h = Halter(RefCell::new(Some(halter)));
        let kette = Protokoll::default();
        let u = Umgebung {
            regeln: &regeln,
            halter: &h,
            kette: &kette,
            fristen: Fristen {
                beginn,
                takt: Duration::from_millis(1),
            },
            halt: &|| false,
        };
        let ende = bedienen(&mut ausgang, SID, &u);
        Lauf {
            ende,
            an_ausgang: zeilen_von(&ausgang.geschrieben),
            an_halter: zeilen_von(&an_halter),
        }
    }

    fn ausgang(zeilen: &[String], wartet: bool) -> Probe {
        Probe::neu(vec![Ok(mit_lf(zeilen))], wartet)
    }

    fn halter(zeilen: &[String]) -> Probe {
        Probe::neu(vec![Ok(mit_lf(zeilen))], false)
    }

    #[test]
    fn fehler_beim_lesen_des_ausgangs_antwortet_und_bricht() {
        let l = lauf(
            Probe::neu(vec![Err(io::ErrorKind::BrokenPipe)], false),
            halter(&[]),
            Duration::ZERO,
        );
        assert!(l.ende.abriss);
        assert_eq!(
            l.an_ausgang,
            [zeilen::fehlerzeile(Code::TeileWeichenAb, None)]
        );
    }

    #[test]
    fn wartet_auf_die_erste_zeile_des_halters_bis_zur_frist() {
        let h = Probe::neu(
            vec![
                Err(io::ErrorKind::TimedOut),
                Ok(mit_lf(&[ANTWORT.to_owned()])),
            ],
            false,
        );
        let l = lauf(
            ausgang(&[sitzung(), aufruf()], false),
            h,
            Duration::from_secs(60),
        );
        assert_eq!(
            (l.ende, l.an_ausgang),
            (Ende::default(), vec![OK.to_owned(), ANTWORT.to_owned()])
        );
    }

    #[test]
    fn ende_des_halters_nach_beginn_ist_kein_abriss() {
        let l = lauf(
            ausgang(&[sitzung(), aufruf()], false),
            halter(&[beginn(200)]),
            Duration::ZERO,
        );
        assert_eq!(
            (l.ende, l.an_ausgang),
            (Ende::default(), vec![OK.to_owned(), beginn(200)])
        );
    }

    #[test]
    fn strom_nur_fuer_modell_strom_mit_beginn_101() {
        // the exit sends a part of the stream after the request: only the stream hands it to the holder
        let teil = |anfrage: String, kopf: String| {
            lauf(
                ausgang(&[sitzung(), anfrage, strom_teil()], false),
                halter(&[kopf, ENDE.to_owned()]),
                Duration::ZERO,
            )
            .an_halter
            .len()
        };
        assert_eq!(teil(strom_anfrage(), beginn(101)), 2);
        // each part alone: not the stream, not `beginn`, not 101
        assert_eq!(teil(aufruf(), beginn(101)), 1);
        let teil_101 = r#"{"art":"teil","b64":"AA==","fassung":1,"id":1,"status":101}"#;
        assert_eq!(teil(strom_anfrage(), teil_101.to_owned()), 1);
        assert_eq!(teil(strom_anfrage(), beginn(200)), 1);
    }

    /// A chain whose append always fails with its fault.
    struct Scheitert(Schreibfehler);

    impl Kette for Scheitert {
        type Griff = ();

        fn oeffnen(&self, _ordner: &str, _sid: &str) -> Option<()> {
            Some(())
        }
        fn schreiben(
            &self,
            _ordner: &(),
            _s: &Sitzung,
            _z: &ZeileDienstteil,
        ) -> Result<(), Schreibfehler> {
            Err(self.0)
        }
    }

    #[test]
    fn fehler_der_kette_zum_code() {
        let s = zeilen::sitzung_lesen(sitzung().as_bytes()).expect("Sitzung");
        let z = ZeileDienstteil {
            ergebnis: "abgelehnt",
            grund: "mw.teile_weichen_ab",
            status: 502,
            ziel: None,
            host: None,
            methode: None,
            pfadregel: None,
            kopf: None,
            pfad: None,
        };
        let code = |f| eigene_zeile(&Scheitert(f), &(), &s, Some(&z));
        assert_eq!(code(Schreibfehler::Fehlt), Some(Code::ProtokollFehlt));
        assert_eq!(code(Schreibfehler::Fremd), Some(Code::ProtokollFremd));
        assert_eq!(
            eigene_zeile(&Scheitert(Schreibfehler::Fremd), &(), &s, None),
            None
        );
        assert_eq!(eigene_zeile(&Protokoll::default(), &(), &s, Some(&z)), None);
    }

    #[test]
    fn strom_reicht_jede_zeile_des_halters() {
        let l = lauf(
            ausgang(&[sitzung(), strom_anfrage()], true),
            Probe::neu(
                vec![Ok(mit_lf(&[beginn(101), TEIL.to_owned(), ENDE.to_owned()]))],
                false,
            ),
            Duration::ZERO,
        );
        assert_eq!(
            (l.ende, l.an_ausgang),
            (
                Ende::default(),
                vec![OK.to_owned(), beginn(101), TEIL.to_owned(), ENDE.to_owned()]
            )
        );
    }
}

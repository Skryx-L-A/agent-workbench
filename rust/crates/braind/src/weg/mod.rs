//! Part a: routing and the order of checks of every route (contract `braind`, section 6), and the log line
//! `braind.zugriff` (section 5.2).
//!
//! Owned by part a alone. The first failing check decides the answer: operating switch, frame and limits, route known,
//! session, CSRF, rate, form of the body, reading class, role in the room, the route itself.

pub mod formen;
pub mod protokoll;
pub mod start;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use serde_json::{Value, json};

use crate::http::rate::{Art, Raten};
use crate::http::sitzung::{COOKIE, Gefunden, Sitzungen, gleich_konstant, hex, hmac_sha256};
use crate::http::{Anfrage, Antwort, Koerperart, Methode, json as json_lesen};
use crate::typen::{Hinweis, Rolle, Weg, Zugriff, grenzen};
use crate::{
    Betrieb, Dienst, Einheit, Ereignis, Fehlercode, Lage, Notiz, Sitzungsdaten, Urteil, Weise,
};
use formen::{kennung_ok, notizpfad_ok, pfad_ok, schluessel_ok};
use protokoll::{Sperrzeile, Zeilenschreiber};

/// Finds the route of a method and a path (already split into decoded segments); [`Weg::Unbekannt`] when none fits.
/// The second value says whether the method is wrong for a known path (405).
#[must_use]
pub fn erkenne(methode: Methode, pfad: &[String]) -> (Weg, bool) {
    let teile: Vec<&str> = pfad.iter().map(String::as_str).collect();
    let weg = match teile.as_slice() {
        ["gesund"] => (Weg::Gesund, methode == Methode::Get),
        ["anmelden"] | ["anmelden", "rueckruf"] => (Weg::Anmelden, methode == Methode::Get),
        ["abmelden"] => (Weg::Abmelden, methode == Methode::Post),
        ["ereignis", "forgejo"] => (Weg::Ereignis, methode == Methode::Post),
        ["ich"] => (Weg::Ich, methode == Methode::Get),
        ["raeume"] => (Weg::Raeume, methode == Methode::Get),
        ["suche"] => (Weg::Suche, methode == Methode::Get),
        ["notiz", _raum] => (Weg::NotizAnlegen, methode == Methode::Post),
        ["notiz", _raum, _, ..] => match methode {
            Methode::Get => (Weg::NotizLesen, true),
            Methode::Put => (Weg::NotizAendern, true),
            _ => (Weg::NotizLesen, false),
        },
        ["datei", _raum, _, ..] => match methode {
            Methode::Get => (Weg::DateiLesen, true),
            Methode::Put => (Weg::Hochladen, true),
            _ => (Weg::DateiLesen, false),
        },
        ["klasse", _raum, _, ..] => (Weg::KlasseSetzen, methode == Methode::Post),
        ["freigabe", _kennung] => (Weg::FreigabeStand, methode == Methode::Get),
        ["freigabe", _kennung, "einloesen"] => (Weg::FreigabeEinloesen, methode == Methode::Post),
        ["chat", "routen"] => (Weg::ChatRouten, methode == Methode::Get),
        ["chat"] => (Weg::Chat, methode == Methode::Post),
        ["chat", "vorschlag", _kennung, "bestaetigen"] => {
            (Weg::VorschlagBestaetigen, methode == Methode::Post)
        }
        ["chat", "vorschlag", _kennung, "verwerfen"] => {
            (Weg::VorschlagVerwerfen, methode == Methode::Post)
        }
        ["diagnose"] => (Weg::Diagnose, methode == Methode::Get),
        _ => (Weg::Unbekannt, true),
    };
    (weg.0, !weg.1)
}

/// The service as part a runs it: the four parts, the settings and everything part a keeps in memory.
pub struct Rahmen {
    /// The settings and the four parts.
    pub dienst: Dienst,
    /// Where the lines `braind.zugriff` go.
    pub schreiber: Box<dyn Zeilenschreiber>,
    /// The sessions and the started sign-ins.
    pub sitzungen: Sitzungen,
    /// The windows of the rates.
    pub raten: Raten,
    /// The pseudonyms with a chat that runs (one chat per person).
    chats: Mutex<HashSet<String>>,
    /// The secret of the Forgejo events.
    ereignis_geheimnis: Vec<u8>,
}

impl Rahmen {
    /// Builds the frame.
    #[must_use]
    pub fn neu(
        dienst: Dienst,
        schreiber: Box<dyn Zeilenschreiber>,
        ereignis_geheimnis: Vec<u8>,
    ) -> Self {
        Self {
            dienst,
            schreiber,
            sitzungen: Sitzungen::default(),
            raten: Raten::default(),
            chats: Mutex::new(HashSet::new()),
            ereignis_geheimnis,
        }
    }

    /// The settings of this moment.
    #[must_use]
    pub fn lage(&self) -> Arc<Lage> {
        Arc::clone(
            &self
                .dienst
                .lage
                .read()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// Replaces the settings as a whole (section 10.3). A switch to [`Betrieb::Aus`] ends the search processes and every
    /// session at once.
    pub fn lage_tauschen(&self, neu: Lage) {
        let aus = !neu.konfig.betrieb.laeuft();
        *self
            .dienst
            .lage
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Arc::new(neu);
        if aus {
            self.dienst.suche.beenden();
            self.sitzungen.alle_beenden();
        }
    }
}

/// A chat that runs; the person may start the next one only after this one ended (section 2.2).
struct ChatWache<'a> {
    menge: &'a Mutex<HashSet<String>>,
    person: String,
}

impl<'a> ChatWache<'a> {
    fn nehmen(menge: &'a Mutex<HashSet<String>>, person: &str) -> Option<Self> {
        let neu = menge
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(person.to_string());
        neu.then(|| Self {
            menge,
            person: person.to_string(),
        })
    }
}

impl Drop for ChatWache<'_> {
    fn drop(&mut self) {
        self.menge
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.person);
    }
}

/// What a route brings back when it succeeds.
struct Gut {
    antwort: Antwort,
    anzahl: u32,
    gesperrt: u32,
    /// The pseudonym for the line when the route made the session itself (the callback of the sign-in).
    handelnd: Option<String>,
    /// The lines `ausgabe.gesperrt` the route owes; they are written before the answer leaves, like the line of the access.
    sperrzeilen: Vec<Sperrzeile>,
}

impl Gut {
    fn neu(antwort: Antwort, anzahl: u32, gesperrt: u32) -> Self {
        Self {
            antwort,
            anzahl,
            gesperrt,
            handelnd: None,
            sperrzeilen: Vec::new(),
        }
    }

    fn json(status: u16, wert: &Value, anzahl: u32, gesperrt: u32) -> Self {
        Self::neu(Antwort::json(status, wert), anzahl, gesperrt)
    }
}

/// What a route brings back when it fails: the code, and the number of units R2 or R3 blocked on the way (a blocked note
/// answers 404 like a missing one, but the line counts it).
struct Fail {
    code: Fehlercode,
    gesperrt: u32,
}

impl From<Fehlercode> for Fail {
    fn from(code: Fehlercode) -> Self {
        Self { code, gesperrt: 0 }
    }
}

type Ergebnis = Result<Gut, Fail>;

/// Reads the body of a request once, when a route needs it.
type Lader<'a> = &'a mut dyn FnMut() -> Result<Vec<u8>, Fehlercode>;

/// Answers one request with the order of checks of section 6 and writes the line `braind.zugriff` before the answer
/// leaves. `lader` reads the body from the connection; it is called only for a route that needs a body and only after the
/// checks up to the rate have passed. A chat answers as a whole: the line carries the numbers of the whole chat and must
/// stand before the first byte of the stream, so the events are collected first.
#[must_use]
pub fn beantworte(rahmen: &Rahmen, anfrage: &Anfrage, lader: Lader<'_>) -> Antwort {
    let lage = rahmen.lage();
    if !lage.konfig.betrieb.laeuft() {
        return Antwort::fehler(Fehlercode::BetriebAus);
    }
    let jetzt = Instant::now();
    let (weg, falsche_methode) = erkenne(anfrage.methode, &anfrage.pfad);
    if weg == Weg::Gesund && !falsche_methode {
        return gesund(&lage);
    }
    let cookie = anfrage.cookie(COOKIE);
    let sitzung = cookie.and_then(|c| rahmen.sitzungen.finde(c, jetzt));
    let lauf = Lauf {
        r: rahmen,
        lage: &lage,
        a: anfrage,
        weg,
        sitzung: sitzung.as_ref(),
        jetzt,
    };
    let ergebnis = lauf.ablauf(falsche_methode, lader);
    let mut handelnd = sitzung.as_ref().map(|s| s.daten.person.pseudonym.clone());
    let mut sperrzeilen = Vec::new();
    let (mut antwort, mut anzahl, gesperrt) = match ergebnis {
        Ok(g) => {
            if g.handelnd.is_some() {
                handelnd = g.handelnd;
            }
            sperrzeilen = g.sperrzeilen;
            (g.antwort, g.anzahl, g.gesperrt)
        }
        Err(f) => {
            let mut a = Antwort::fehler(f.code);
            if f.code == Fehlercode::AnmeldungAbgelaufen {
                if let Some(c) = cookie {
                    rahmen.sitzungen.beenden(c);
                }
                a = a.mit("set-cookie", &cookie_loeschen());
            }
            (a, 0, f.gesperrt)
        }
    };
    if sperrzeilen
        .iter()
        .any(|z| rahmen.schreiber.gesperrt(z).is_err())
    {
        antwort = Antwort::fehler(Fehlercode::Protokoll);
        anzahl = 0;
    }
    let zeile = Zugriff {
        weg,
        status: antwort.status,
        anzahl,
        gesperrt,
        handelnd,
    };
    if rahmen.schreiber.anhaengen(&zeile).is_err() {
        antwort = Antwort::fehler(Fehlercode::Protokoll);
    }
    antwort
}

/// The line for a request whose head could not be read (a limit of section 2.2 broke): there is no route and no session.
/// `false` means the line could not be written and the answer is `braind.protokoll`.
#[must_use]
pub fn rahmenfehler_protokollieren(rahmen: &Rahmen, status: u16) -> bool {
    let zeile = Zugriff {
        weg: Weg::Unbekannt,
        status,
        anzahl: 0,
        gesperrt: 0,
        handelnd: None,
    };
    rahmen.schreiber.anhaengen(&zeile).is_ok()
}

fn gesund(lage: &Lage) -> Antwort {
    let betrieb = match lage.konfig.betrieb {
        Betrieb::Angebunden => "angebunden",
        _ => "werkbank",
    };
    Antwort::json(200, &json!({"betrieb": betrieb, "fassung": 1}))
}

fn cookie_setzen(wert: &str) -> String {
    format!(
        "{COOKIE}={wert}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={}",
        grenzen::SITZUNG_H * 3600
    )
}

fn cookie_loeschen() -> String {
    format!("{COOKIE}=; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=0")
}

/// Percent-encodes a value for a query (RFC 3986 unreserved characters stay).
fn prozent(text: &str) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            s.push(char::from(b));
        } else {
            let _ = write!(s, "%{b:02X}");
        }
    }
    s
}

/// The value of a query key that stands exactly once, not empty, at most 2 048 bytes.
fn abfrage_einzeln<'x>(a: &'x Anfrage, name: &str) -> Result<&'x str, Fehlercode> {
    let mut w = a.abfrage_werte(name);
    match (w.next(), w.next()) {
        (Some(x), None) if !x.is_empty() && x.len() <= 2048 => Ok(x),
        _ => Err(Fehlercode::AnfrageUngueltig),
    }
}

/// The state of one request while it runs through the checks.
struct Lauf<'a> {
    r: &'a Rahmen,
    lage: &'a Lage,
    a: &'a Anfrage,
    weg: Weg,
    sitzung: Option<&'a Gefunden>,
    jetzt: Instant,
}

impl Lauf<'_> {
    /// Steps 2 to 10 of section 6.
    fn ablauf(&self, falsche_methode: bool, lader: Lader<'_>) -> Ergebnis {
        // 2. limits: the head reader checked the head; a body over the limit of its kind is answered here, unread
        if self.a.laenge > Koerperart::von(self.a.methode, &self.a.pfad).grenze() {
            return Err(Fehlercode::KoerperZuGross.into());
        }
        // 3. route known
        if self.weg == Weg::Unbekannt {
            return Err(Fehlercode::WegUnbekannt.into());
        }
        if falsche_methode {
            return Err(Fehlercode::Methode.into());
        }
        match self.weg {
            Weg::Anmelden => return self.anmelden(),
            Weg::Ereignis => return self.ereignis(lader),
            _ => {}
        }
        // 4. session
        let Some(sitzung) = self.sitzung else {
            return Err(Fehlercode::AnmeldungFehlt.into());
        };
        // 5. CSRF
        if self.a.methode != Methode::Get {
            self.csrf_pruefen(sitzung)?;
        }
        // 6. rate
        self.rate_pruefen(sitzung)?;
        let _wache;
        if self.weg == Weg::Chat {
            _wache = self.chat_wache(&sitzung.daten)?;
        }
        // 7 to 10: the route itself
        match self.weg {
            Weg::Ich => Ok(self.ich(sitzung)),
            Weg::Abmelden => Ok(self.abmelden()),
            Weg::Diagnose => self.diagnose(&sitzung.daten),
            Weg::Raeume => self.raeume(&sitzung.daten),
            Weg::Suche => self.suche(&sitzung.daten),
            Weg::NotizLesen => self.notiz_lesen(&sitzung.daten),
            Weg::DateiLesen => self.datei_lesen(&sitzung.daten),
            Weg::NotizAnlegen => self.notiz_anlegen(&sitzung.daten, lader),
            Weg::NotizAendern => self.notiz_aendern(&sitzung.daten, lader),
            Weg::KlasseSetzen => self.klasse_setzen(&sitzung.daten, lader),
            Weg::Hochladen => self.hochladen(&sitzung.daten, lader),
            Weg::FreigabeStand => self.freigabe_stand(&sitzung.daten),
            Weg::FreigabeEinloesen => self.freigabe_einloesen(&sitzung.daten),
            Weg::ChatRouten => self.chat_routen(&sitzung.daten),
            Weg::Chat => self.chat(&sitzung.daten, lader),
            Weg::VorschlagBestaetigen => self.vorschlag_bestaetigen(&sitzung.daten),
            Weg::VorschlagVerwerfen => self.vorschlag_verwerfen(&sitzung.daten),
            Weg::Gesund | Weg::Anmelden | Weg::Ereignis | Weg::Unbekannt => {
                Err(Fehlercode::WegUnbekannt.into())
            }
        }
    }

    fn csrf_pruefen(&self, sitzung: &Gefunden) -> Result<(), Fehlercode> {
        let csrf = self.a.feld("x-braind-csrf").unwrap_or_default();
        let origin = self.a.feld("origin").unwrap_or_default();
        let csrf_gut = gleich_konstant(csrf, &sitzung.csrf);
        let origin_gut = gleich_konstant(origin, &self.lage.konfig.ursprung);
        if csrf_gut && origin_gut {
            Ok(())
        } else {
            Err(Fehlercode::Csrf)
        }
    }

    fn rate_pruefen(&self, sitzung: &Gefunden) -> Result<(), Fehlercode> {
        let ps = &sitzung.daten.person.pseudonym;
        let mut arten = vec![Art::Person];
        match self.weg {
            Weg::Hochladen => arten.push(Art::Hochladen),
            Weg::Chat => arten.push(Art::Chat),
            _ => {}
        }
        for art in arten {
            if !self.r.raten.zaehle(art, ps, self.jetzt) {
                return Err(Fehlercode::ZuViele);
            }
        }
        Ok(())
    }

    fn chat_wache(&self, daten: &Sitzungsdaten) -> Result<ChatWache<'_>, Fehlercode> {
        ChatWache::nehmen(&self.r.chats, &daten.person.pseudonym).ok_or(Fehlercode::ZuViele)
    }

    /// Step 8: the reading class of the person; none means 403.
    fn leseklasse(&self, daten: &Sitzungsdaten) -> Result<String, Fehlercode> {
        self.r
            .dienst
            .rechte
            .leseklasse(self.lage, &daten.person)
            .ok_or(Fehlercode::PersonOhneLeseklasse)
    }

    // --- routes without a session ---------------------------------------------------------------------------------

    fn anmelden(&self) -> Ergebnis {
        if !self
            .r
            .raten
            .zaehle(Art::Anmelden, &self.a.quelle, self.jetzt)
        {
            return Err(Fehlercode::ZuViele.into());
        }
        let k = &self.lage.konfig;
        if self.a.pfad.get(1).is_none() {
            let beginn = self
                .r
                .sitzungen
                .anmeldung_beginnen(self.jetzt)
                .map_err(|_| Fehlercode::Intern)?
                .ok_or(Fehlercode::ZuViele)?;
            let ziel = format!(
                "{}/login/oauth/authorize?client_id={}&redirect_uri={}&response_type=code&state={}&code_challenge={}&code_challenge_method=S256",
                k.forgejo_oeffentlich,
                prozent(&k.client_id),
                prozent(&format!("{}/anmelden/rueckruf", k.ursprung)),
                beginn.zustand,
                beginn.challenge
            );
            return Ok(Gut::neu(Antwort::leer(302).mit("location", &ziel), 0, 0));
        }
        // the callback
        let code = abfrage_einzeln(self.a, "code")?;
        let zustand = abfrage_einzeln(self.a, "state")?;
        let verifier = self
            .r
            .sitzungen
            .anmeldung_nehmen(zustand, self.jetzt)
            .ok_or(Fehlercode::ZustandUnbekannt)?;
        let daten = self.r.dienst.rechte.anmelden(self.lage, code, &verifier)?;
        let pseudonym = daten.person.pseudonym.clone();
        let (cookie, _csrf) = self
            .r
            .sitzungen
            .oeffnen(daten, self.jetzt)
            .map_err(|_| Fehlercode::Intern)?
            .ok_or(Fehlercode::Ausgelastet)?;
        let antwort = Antwort::leer(302)
            .mit("location", "/")
            .mit("set-cookie", &cookie_setzen(&cookie));
        let mut gut = Gut::neu(antwort, 0, 0);
        gut.handelnd = Some(pseudonym);
        Ok(gut)
    }

    fn ereignis(&self, lader: Lader<'_>) -> Ergebnis {
        let koerper = lader()?;
        let signatur = self.a.feld("x-forgejo-signature").unwrap_or_default();
        let form_gut = signatur.len() == 64
            && signatur
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
        if !form_gut || self.r.ereignis_geheimnis.is_empty() {
            return Err(Fehlercode::Signatur.into());
        }
        let erwartet = hex(&hmac_sha256(&self.r.ereignis_geheimnis, &koerper));
        if !gleich_konstant(signatur, &erwartet) {
            return Err(Fehlercode::Signatur.into());
        }
        let Some(Value::Object(ereignis)) = json_lesen::lesen(&koerper) else {
            return Err(Fehlercode::AnfrageUngueltig.into());
        };
        if let Some(Value::Object(repo)) = ereignis.get("repository") {
            for feld in ["name", "full_name"] {
                if let Some(Value::String(raum)) = repo.get(feld) {
                    self.r.dienst.rechte.raum_vergessen(raum);
                }
            }
        }
        Ok(Gut::neu(Antwort::leer(204), 0, 0))
    }

    // --- person and rooms -----------------------------------------------------------------------------------------

    fn ich(&self, sitzung: &Gefunden) -> Gut {
        let p = &sitzung.daten.person;
        let leseklasse = self.r.dienst.rechte.leseklasse(self.lage, p);
        Gut::json(
            200,
            &json!({
                "pseudonym": p.pseudonym,
                "kennung": p.kennung,
                "leseklasse": leseklasse,
                "admin": self.lage.admins.contains(&p.pseudonym),
                "csrf": sitzung.csrf,
            }),
            0,
            0,
        )
    }

    fn abmelden(&self) -> Gut {
        if let Some(c) = self.a.cookie(COOKIE) {
            self.r.sitzungen.beenden(c);
        }
        Gut::neu(
            Antwort::leer(204).mit("set-cookie", &cookie_loeschen()),
            0,
            0,
        )
    }

    fn diagnose(&self, daten: &Sitzungsdaten) -> Ergebnis {
        // The role admin holds as the company default says now, not as it said at the login (contract `braind` 3.2).
        if !self.lage.admins.contains(&daten.person.pseudonym) {
            return Err(Fehlercode::AdminFehlt.into());
        }
        let betrieb = match self.lage.konfig.betrieb {
            Betrieb::Angebunden => "angebunden",
            _ => "werkbank",
        };
        let suche: Vec<Value> = self
            .r
            .dienst
            .suche
            .stufen()
            .iter()
            .map(
                |s| json!({"stufe": s.stufe, "erreichbar": s.erreichbar, "rueckfall": s.rueckfall}),
            )
            .collect();
        let modellweg: Vec<Value> = self
            .r
            .dienst
            .chat
            .routen(self.lage)
            .iter()
            .map(|r| json!({"route": r.route, "erreichbar": self.r.dienst.chat.erreichbar(self.lage, &r.route)}))
            .collect();
        Ok(Gut::json(
            200,
            &json!({"betrieb": betrieb, "suche": suche, "modellweg": modellweg}),
            0,
            0,
        ))
    }

    fn raeume(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let mut liste = self.r.dienst.rechte.raeume(daten)?;
        liste.sort_by(|a, b| a.0.cmp(&b.0));
        let raeume: Vec<Value> = liste
            .iter()
            .map(|(raum, rolle)| json!({"raum": raum, "rolle": rolle_text(*rolle)}))
            .collect();
        Ok(Gut::json(200, &json!({"raeume": raeume}), 0, 0))
    }

    // --- search and reading ---------------------------------------------------------------------------------------

    fn suche(&self, daten: &Sitzungsdaten) -> Ergebnis {
        let frage = formen::suche(self.a)?;
        self.leseklasse(daten)?;
        let antwort = self
            .r
            .dienst
            .suche
            .suchen(self.lage, daten, &frage, &Weise::Lesen)?;
        let hinweis = match self.lage.konfig.hinweis {
            Hinweis::Zahl => json!(antwort.gesperrt),
            Hinweis::NieKundendaten => {
                json!(antwort.gesperrt.saturating_sub(antwort.gesperrt_kunde))
            }
            Hinweis::Aus => Value::Null,
        };
        let treffer: Vec<Value> = antwort.treffer.iter().map(formen::treffer_json).collect();
        let anzahl = u32::try_from(antwort.treffer.len()).unwrap_or(u32::MAX);
        let mut koerper =
            json!({"treffer": treffer, "gesperrt": hinweis, "rueckfall": antwort.rueckfall});
        if let Some(s) = sortierung_json(antwort.sortierung) {
            koerper["sortierung"] = s;
        }
        Ok(Gut::json(200, &koerper, anzahl, antwort.gesperrt))
    }

    /// Reads a note and checks R for it. A blocked note and a note of a room without a role both answer 404; the first one
    /// is counted as blocked in the line.
    fn lesbar(&self, daten: &Sitzungsdaten, raum: &str, pfad: &str) -> Result<Notiz, Fail> {
        if !schluessel_ok(raum) || !notizpfad_ok(pfad) {
            return Err(Fehlercode::NichtGefunden.into());
        }
        let notiz = self.r.dienst.rechte.notiz(daten, raum, pfad)?;
        match self
            .r
            .dienst
            .rechte
            .pruefe(self.lage, daten, &notiz.einheit, &Weise::Lesen)?
        {
            Urteil::Frei => Ok(notiz),
            Urteil::Gesperrt => Err(Fail {
                code: Fehlercode::NichtGefunden,
                gesperrt: 1,
            }),
            Urteil::Unsichtbar => Err(Fehlercode::NichtGefunden.into()),
        }
    }

    /// The successors of a note that R allows for this person (section 4.2); every other one is left out.
    fn nachfolger(&self, daten: &Sitzungsdaten, notiz: &Notiz) -> Vec<crate::typen::Verweis> {
        notiz
            .abgeloest_durch
            .iter()
            .filter(|v| {
                self.r
                    .dienst
                    .rechte
                    .notiz(daten, &v.raum, &v.pfad)
                    .and_then(|z| {
                        self.r
                            .dienst
                            .rechte
                            .pruefe(self.lage, daten, &z.einheit, &Weise::Lesen)
                    })
                    == Ok(Urteil::Frei)
            })
            .cloned()
            .collect()
    }

    fn klasse_anzeige(&self, einheit: &Einheit) -> Result<String, Fehlercode> {
        use crate::typen::Feldwert;
        match &einheit.klasse {
            Feldwert::Text(s) => Ok(s.clone()),
            Feldwert::Fehlt => Ok(self.lage.vorgabe.vorgabestufe().to_string()),
            Feldwert::KeinText => Err(Fehlercode::Intern),
        }
    }

    fn pfad_ab(&self, von: usize) -> String {
        self.a.pfad.get(von..).unwrap_or_default().join("/")
    }

    fn notiz_lesen(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        let pfad = self.pfad_ab(2);
        let notiz = self.lesbar(daten, raum, &pfad)?;
        let mut o = json!({
            "raum": raum,
            "pfad": pfad,
            "inhalt": notiz.inhalt,
            "sha256": formate::kette::sha256_hex(&notiz.roh),
            "klasse": self.klasse_anzeige(&notiz.einheit)?,
            "kunde": kunde_text(&notiz.einheit),
            "status": notiz.status,
        });
        if let (Some(nf), Some(m)) = (
            formen::nachfolger_json(&self.nachfolger(daten, &notiz)),
            o.as_object_mut(),
        ) {
            m.insert("abgeloest_durch".to_string(), nf);
        }
        Ok(Gut::json(200, &o, 1, 0))
    }

    /// `GET /datei/<raum>/<pfad>`: the part for the rights checks R for the file through its companion note and gives
    /// the bytes; what the person may not read does not exist for them.
    fn datei_lesen(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        let pfad = self.pfad_ab(2);
        // A note is never a file of this route, whatever the case of its suffix.
        let ist_notiz = std::path::Path::new(&pfad)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !schluessel_ok(raum) || !pfad_ok(&pfad) || ist_notiz {
            return Err(Fehlercode::NichtGefunden.into());
        }
        let inhalt = self.r.dienst.rechte.datei(self.lage, daten, raum, &pfad)?;
        let endung = pfad
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let antwort = Antwort {
            status: 200,
            kopf: vec![
                ("content-type".to_string(), medientyp(&endung).to_string()),
                ("content-disposition".to_string(), "attachment".to_string()),
            ],
            koerper: inhalt,
        };
        Ok(Gut::neu(antwort, 1, 0))
    }

    // --- writing --------------------------------------------------------------------------------------------------

    fn raum_aus_pfad(&self) -> Result<&str, Fehlercode> {
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        if schluessel_ok(raum) {
            Ok(raum)
        } else {
            Err(Fehlercode::NichtGefunden)
        }
    }

    fn notiz_anlegen(&self, daten: &Sitzungsdaten, lader: Lader<'_>) -> Ergebnis {
        let koerper = lader()?;
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        let anfrage = formen::anlegen(raum, &koerper)?;
        self.leseklasse(daten)?;
        self.raum_aus_pfad()?;
        let e = self
            .r
            .dienst
            .schreibweg
            .schreiben(self.lage, daten, &anfrage)?;
        Ok(ergebnis_gut(&e, 201))
    }

    fn notiz_aendern(&self, daten: &Sitzungsdaten, lader: Lader<'_>) -> Ergebnis {
        let koerper = lader()?;
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        let pfad = self.pfad_ab(2);
        let anfrage = formen::aendern(raum, &pfad, &koerper)?;
        self.leseklasse(daten)?;
        self.lesbar(daten, raum, &pfad)?;
        let e = self
            .r
            .dienst
            .schreibweg
            .schreiben(self.lage, daten, &anfrage)?;
        Ok(ergebnis_gut(&e, 200))
    }

    fn klasse_setzen(&self, daten: &Sitzungsdaten, lader: Lader<'_>) -> Ergebnis {
        let koerper = lader()?;
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        let pfad = self.pfad_ab(2);
        let anfrage = formen::klasse_setzen(raum, &pfad, &koerper)?;
        self.leseklasse(daten)?;
        // the person must be able to read the note before anything is said about it (section 2.3)
        self.lesbar(daten, raum, &pfad).map_err(|f| Fail {
            code: f.code,
            gesperrt: 0,
        })?;
        let e = self
            .r
            .dienst
            .schreibweg
            .schreiben(self.lage, daten, &anfrage)?;
        Ok(ergebnis_gut(&e, 200))
    }

    fn hochladen(&self, daten: &Sitzungsdaten, lader: Lader<'_>) -> Ergebnis {
        let raum = self.a.pfad.get(1).map_or("", String::as_str);
        let pfad = self.pfad_ab(2);
        let anfrage = formen::hochladen(self.a, raum, &pfad)?;
        self.leseklasse(daten)?;
        self.raum_aus_pfad()?;
        let koerper = lader()?;
        let h = self
            .r
            .dienst
            .schreibweg
            .hochladen(self.lage, daten, &anfrage, &koerper)?;
        Ok(Gut::json(
            201,
            &json!({
                "raum": h.raum,
                "pfad": h.pfad,
                "begleitnotiz": h.begleitnotiz,
                "klasse": h.klasse,
                "kunde": h.kunde,
            }),
            1,
            0,
        ))
    }

    fn kennung_aus_pfad(&self) -> Result<&str, Fehlercode> {
        let k = self.a.pfad.get(1).map_or("", String::as_str);
        if kennung_ok(k) {
            Ok(k)
        } else {
            Err(Fehlercode::NichtGefunden)
        }
    }

    fn freigabe_stand(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let kennung = self.kennung_aus_pfad()?;
        let stand = self.r.dienst.schreibweg.freigabe_stand(daten, kennung)?;
        Ok(Gut::json(
            200,
            &json!({"kennung": kennung, "stand": formen::stand_text(stand)}),
            0,
            0,
        ))
    }

    fn freigabe_einloesen(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let kennung = self.kennung_aus_pfad()?;
        let e = self
            .r
            .dienst
            .schreibweg
            .freigabe_einloesen(self.lage, daten, kennung)?;
        Ok(ergebnis_gut(&e, 200))
    }

    // --- chat -----------------------------------------------------------------------------------------------------

    fn chat_routen(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let routen = self.r.dienst.chat.routen(self.lage);
        Ok(Gut::json(200, &formen::routen_json(&routen), 0, 0))
    }

    fn chat(&self, daten: &Sitzungsdaten, lader: Lader<'_>) -> Ergebnis {
        let koerper = lader()?;
        let anfrage = formen::chat(&koerper)?;
        self.leseklasse(daten)?;
        let mut ereignisse: Vec<Ereignis> = Vec::new();
        let ausgang =
            self.r
                .dienst
                .chat
                .fuehren(self.lage, daten, &anfrage, &mut |e: &Ereignis| {
                    ereignisse.push(e.clone());
                    ereignisse.len() < CHAT_EREIGNISSE_MAX
                });
        let (anzahl, gesperrt, sperren) = match ausgang {
            Ok(b) => (b.anzahl, b.gesperrt, b.sperren),
            Err(code) => {
                if ereignisse.is_empty() {
                    return Err(code.into());
                }
                ereignisse.push(Ereignis::Fehler(code));
                ereignisse.push(Ereignis::Ende(crate::ChatEnde::Fehler));
                let mut anzahl = 0_u32;
                let mut gesperrt = 0_u32;
                for e in &ereignisse {
                    match e {
                        Ereignis::Quellen(q) => {
                            anzahl =
                                anzahl.saturating_add(u32::try_from(q.len()).unwrap_or(u32::MAX));
                        }
                        Ereignis::Gesperrt(n) => gesperrt = gesperrt.saturating_add(*n),
                        _ => {}
                    }
                }
                (anzahl, gesperrt, Vec::new())
            }
        };
        let unterhaltung = ereignisse.iter().find_map(|e| match e {
            Ereignis::Route { unterhaltung, .. } => Some(unterhaltung.clone()),
            _ => None,
        });
        let mut sperrzeilen = Vec::new();
        for sperre in sperren {
            let Some(u) = &unterhaltung else {
                // a blocked output without a conversation cannot be logged: nothing leaves
                return Err(Fehlercode::Protokoll.into());
            };
            sperrzeilen.push(Sperrzeile {
                route: anfrage.route.clone(),
                sitzung: u.clone(),
                sperre,
            });
        }
        let mut strom = String::new();
        for e in &ereignisse {
            if let Some((name, data)) = formen::ereignis_json(e) {
                strom.push_str(&formen::ereignis_zeilen(name, &data));
            }
        }
        let antwort = Antwort {
            status: 200,
            kopf: vec![("content-type".to_string(), "text/event-stream".to_string())],
            koerper: strom.into_bytes(),
        };
        let mut gut = Gut::neu(antwort, anzahl, gesperrt);
        gut.sperrzeilen = sperrzeilen;
        Ok(gut)
    }

    fn vorschlag_kennung(&self) -> Result<&str, Fehlercode> {
        let k = self.a.pfad.get(2).map_or("", String::as_str);
        if kennung_ok(k) {
            Ok(k)
        } else {
            Err(Fehlercode::NichtGefunden)
        }
    }

    fn vorschlag_bestaetigen(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let kennung = self.vorschlag_kennung()?;
        let e = self.r.dienst.chat.bestaetigen(self.lage, daten, kennung)?;
        Ok(ergebnis_gut(&e, 200))
    }

    fn vorschlag_verwerfen(&self, daten: &Sitzungsdaten) -> Ergebnis {
        self.leseklasse(daten)?;
        let kennung = self.vorschlag_kennung()?;
        self.r.dienst.chat.verwerfen(daten, kennung)?;
        Ok(Gut::neu(Antwort::leer(204), 0, 0))
    }
}

/// The most events a chat may collect before the answer; `fuehren` ends the chat when the collector says `false`.
const CHAT_EREIGNISSE_MAX: usize = 4096;

fn ergebnis_gut(e: &crate::Schreibergebnis, status: u16) -> Gut {
    let (s, v, n) = formen::ergebnis_json(e, status);
    Gut::json(s, &v, n, 0)
}

fn rolle_text(r: Rolle) -> &'static str {
    match r {
        Rolle::Lesen => "lesen",
        Rolle::Schreiben => "schreiben",
        Rolle::Admin => "admin",
    }
}

fn kunde_text(e: &Einheit) -> Option<String> {
    match &e.kunde {
        crate::typen::Feldwert::Text(s) => Some(s.clone()),
        _ => None,
    }
}

/// The type of a file by its ending; the endings of section 6.4 only.
fn medientyp(endung: &str) -> &'static str {
    match endung {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

/// The field `sortierung` of the answer of `/suche` (section 9.1, addendum 18.12.2026): `None` when the option is off, so the
/// field does not stand; else `sortiert` and `grund` (`null` or the code).
fn sortierung_json(stand: Option<crate::Sortierstand>) -> Option<Value> {
    stand.map(|s| json!({"sortiert": s.sortiert, "grund": s.grund.map(crate::Sortiergrund::code)}))
}

#[cfg(test)]
mod tests {
    use super::{erkenne, medientyp, prozent, sortierung_json};
    use crate::http::Methode;
    use crate::typen::Weg;

    fn p(s: &str) -> Vec<String> {
        s.split('/')
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn the_field_sortierung_stands_only_when_the_option_is_on() {
        use crate::{Sortiergrund, Sortierstand};
        use serde_json::json;
        assert_eq!(sortierung_json(None), None);
        let stand = |sortiert, grund| Some(Sortierstand { sortiert, grund });
        assert_eq!(
            sortierung_json(stand(true, None)),
            Some(json!({"sortiert": true, "grund": null}))
        );
        assert_eq!(
            sortierung_json(stand(true, Some(Sortiergrund::TorRoute))),
            Some(json!({"sortiert": true, "grund": "tor_route"}))
        );
        for (grund, code) in [
            (Sortiergrund::TorKunde, "tor_kunde"),
            (Sortiergrund::TorRoute, "tor_route"),
            (Sortiergrund::ZuWenige, "zu_wenige"),
            (Sortiergrund::RouteFehlt, "route_fehlt"),
            (Sortiergrund::Belegt, "belegt"),
            (Sortiergrund::Frist, "frist"),
            (Sortiergrund::Fehler, "fehler"),
            (Sortiergrund::AntwortUngueltig, "antwort_ungueltig"),
        ] {
            assert_eq!(
                sortierung_json(stand(false, Some(grund))),
                Some(json!({"sortiert": false, "grund": code}))
            );
        }
    }

    #[test]
    fn routes_and_methods() {
        assert_eq!(erkenne(Methode::Get, &p("/suche")), (Weg::Suche, false));
        assert_eq!(erkenne(Methode::Post, &p("/suche")), (Weg::Suche, true));
        assert_eq!(
            erkenne(Methode::Get, &p("/notiz/r-eins/a/b.md")),
            (Weg::NotizLesen, false)
        );
        assert_eq!(
            erkenne(Methode::Put, &p("/notiz/r-eins/a/b.md")),
            (Weg::NotizAendern, false)
        );
        assert_eq!(
            erkenne(Methode::Post, &p("/notiz/r-eins")),
            (Weg::NotizAnlegen, false)
        );
        assert_eq!(
            erkenne(Methode::Put, &p("/datei/r-eins/a/b.png")),
            (Weg::Hochladen, false)
        );
        assert_eq!(
            erkenne(Methode::Post, &p("/chat/vorschlag/vs-1/bestaetigen")),
            (Weg::VorschlagBestaetigen, false)
        );
        assert_eq!(
            erkenne(Methode::Get, &p("/gibt-es-nicht")),
            (Weg::Unbekannt, false)
        );
    }

    #[test]
    fn every_route_of_section_6_is_known() {
        let tabelle = [
            (Methode::Get, "/gesund", Weg::Gesund),
            (Methode::Get, "/anmelden", Weg::Anmelden),
            (Methode::Get, "/anmelden/rueckruf", Weg::Anmelden),
            (Methode::Post, "/abmelden", Weg::Abmelden),
            (Methode::Post, "/ereignis/forgejo", Weg::Ereignis),
            (Methode::Get, "/ich", Weg::Ich),
            (Methode::Get, "/raeume", Weg::Raeume),
            (Methode::Get, "/suche", Weg::Suche),
            (Methode::Get, "/notiz/r/a.md", Weg::NotizLesen),
            (Methode::Get, "/datei/r/a.png", Weg::DateiLesen),
            (Methode::Post, "/notiz/r", Weg::NotizAnlegen),
            (Methode::Put, "/notiz/r/a.md", Weg::NotizAendern),
            (Methode::Post, "/klasse/r/a.md", Weg::KlasseSetzen),
            (Methode::Put, "/datei/r/a.png", Weg::Hochladen),
            (Methode::Get, "/freigabe/k-1", Weg::FreigabeStand),
            (
                Methode::Post,
                "/freigabe/k-1/einloesen",
                Weg::FreigabeEinloesen,
            ),
            (Methode::Get, "/chat/routen", Weg::ChatRouten),
            (Methode::Post, "/chat", Weg::Chat),
            (
                Methode::Post,
                "/chat/vorschlag/vs-1/bestaetigen",
                Weg::VorschlagBestaetigen,
            ),
            (
                Methode::Post,
                "/chat/vorschlag/vs-1/verwerfen",
                Weg::VorschlagVerwerfen,
            ),
            (Methode::Get, "/diagnose", Weg::Diagnose),
        ];
        for (m, pfad, weg) in tabelle {
            assert_eq!(erkenne(m, &p(pfad)), (weg, false), "{pfad}");
        }
        // a wrong method on a known path is 405, an unknown path is none
        assert_eq!(erkenne(Methode::Delete, &p("/ich")), (Weg::Ich, true));
        assert_eq!(
            erkenne(Methode::Get, &p("/notiz/r")),
            (Weg::NotizAnlegen, true)
        );
        assert_eq!(
            erkenne(Methode::Post, &p("/notiz/r/a.md")),
            (Weg::NotizLesen, true)
        );
        assert_eq!(
            erkenne(Methode::Delete, &p("/datei/r/a.png")),
            (Weg::DateiLesen, true)
        );
        assert_eq!(
            erkenne(Methode::Get, &p("/chat/vorschlag/x/bestaetigen")),
            (Weg::VorschlagBestaetigen, true)
        );
        assert_eq!(erkenne(Methode::Get, &p("/")).0, Weg::Unbekannt);
        assert_eq!(erkenne(Methode::Get, &p("/ich/x")).0, Weg::Unbekannt);
        assert_eq!(erkenne(Methode::Get, &p("/notiz")).0, Weg::Unbekannt);
    }

    #[test]
    fn query_values_and_file_types() {
        assert_eq!(prozent("a b/c~-._"), "a%20b%2Fc~-._");
        assert_eq!(prozent("https://x"), "https%3A%2F%2Fx");
        assert_eq!(medientyp("png"), "image/png");
        assert_eq!(medientyp("svg"), "application/octet-stream");
    }
}

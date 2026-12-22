//! The adapter of the kind `wiki` (access `mcp`), the pure part: how the areas, the pages and the text of a page are read
//! through a call path, page by page, and what is said when less than everything was read (section 3, rule Q12 of the
//! contract, the case of a read that breaks off).
//!
//! The crate has no network and no call into a hub. The call path is the trait [`Aufrufweg`]; whoever connects the adapter
//! implements it with the tools of the gateway (the list of areas, the list of pages of an area and the text of a page, each
//! with `start` and `limit` or `offset` and `max_chars`). Here the call path is only read through:
//!
//! - The adapter reads the areas of the source (all of them, or those of the selection `nur`, byte by byte), the pages of each
//!   area and the text of each page in pieces, up to the limits of [`Grenzen`]: pages per run, characters per page, areas
//!   per run and a time limit for the whole run.
//! - The text of a page is foreign content and stays data: it is joined, never read as an instruction, never cut inside a
//!   character, and never longer than the limit.
//! - What is not read is never left out silently. [`Gelesen::stand`] (the result of reading of section 6.2, type
//!   [`Lesestand`]) is not complete as soon as one [`Ausfall`] exists, with the reason, the area and, if there is one, the page. A tool the hub blocks, a time limit, a break in the paging, a page
//!   that changes while it is read, a list that moves while it is read (an identifier twice) and every limit that cuts the
//!   result are such reasons.
//! - The origin of a page is its area (the identifier of the area of the source) and the place of the finding: the identifier
//!   of the page and its revision ([`Seite::fundstelle`]).
//!
//! The adapter writes nothing and keeps no key; a tool of the call path that is not read only is never part of the trait.
//! The grading of a page (data class and customer, section 6.1) is [`einstufen_seiten`]: it goes by the area of the page.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use uebergang::klassen::Klassen;

use crate::einstufen::{self, Anfrage, Einstufung, Regeldateien};
use crate::form::kennung_form;
use crate::lesestand::{LeseGrund, Lesestand};
use crate::quellen::{Art, Quelle, Quellendatei};
use crate::untergrenze::Untergrenzen;

/// One page of a list: the identifiers of one run of the list and whether more follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Liste {
    /// The identifiers of the entries, in the order of the wiki.
    pub eintraege: Vec<String>,
    /// More entries follow after these.
    pub weiter: bool,
}

/// One piece of the text of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stueck {
    /// The characters from the offset on, at most as many as asked for.
    pub text: String,
    /// The revision of the page that this piece comes from.
    pub revision: String,
    /// This piece is the end of the text.
    pub ende: bool,
}

/// Why a call of the call path gave no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AufrufFehler {
    /// The hub blocks the tool (a tool that changed is blocked until it is checked).
    Gesperrt,
    /// The time limit of the call ran out.
    Frist,
    /// The source answered with a rate limit.
    Ratenbegrenzung,
    /// The call failed: the connection broke or the login ran out.
    Aufruf,
    /// The area or the page is not there (any more).
    NichtGefunden,
}

/// The call path to the wiki. Offsets and limits count characters, not bytes. All calls only read.
pub trait Aufrufweg {
    /// The identifiers of the areas, `limit` entries from `start` at most.
    ///
    /// # Errors
    ///
    /// The reason the call gave no answer.
    fn liste_bereiche(&self, start: usize, limit: usize) -> Result<Liste, AufrufFehler>;

    /// The identifiers of the pages of an area, `limit` entries from `start` at most.
    ///
    /// # Errors
    ///
    /// The reason the call gave no answer.
    fn liste_seiten(
        &self,
        bereich: &str,
        start: usize,
        limit: usize,
    ) -> Result<Liste, AufrufFehler>;

    /// The text of a page from the character `offset` on, `max_zeichen` characters at most.
    ///
    /// # Errors
    ///
    /// The reason the call gave no answer.
    fn seite(
        &self,
        kennung: &str,
        offset: usize,
        max_zeichen: usize,
    ) -> Result<Stueck, AufrufFehler>;
}

/// The limits of one run. Each is at least 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grenzen {
    /// Pages that are read in one run, over all areas.
    pub seiten_je_lauf: usize,
    /// Characters that are kept of one page.
    pub zeichen_je_seite: usize,
    /// Characters that one call for text asks for.
    pub stueck_zeichen: usize,
    /// Entries that one call for a list asks for.
    pub listen_limit: usize,
    /// Areas that are read in one run when the source has no selection.
    pub bereiche_je_lauf: usize,
    /// The time limit of the whole run; `None` has none.
    pub frist: Option<Duration>,
}

impl Default for Grenzen {
    fn default() -> Self {
        Self {
            seiten_je_lauf: 1000,
            zeichen_je_seite: 200_000,
            stueck_zeichen: 50_000,
            listen_limit: 50,
            bereiche_je_lauf: 100,
            frist: Some(Duration::from_secs(600)),
        }
    }
}

impl Grenzen {
    fn gueltig(&self) -> bool {
        self.seiten_je_lauf >= 1
            && self.zeichen_je_seite >= 1
            && self.stueck_zeichen >= 1
            && self.listen_limit >= 1
            && self.bereiche_je_lauf >= 1
    }
}

/// Why nothing is read at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verweigert {
    /// The source is not in the file.
    QuelleUnbekannt,
    /// The source is no wiki.
    NichtWiki,
    /// The source is off.
    QuelleAus,
    /// A limit is 0.
    GrenzenUngueltig,
}

impl Verweigert {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::QuelleUnbekannt => "quelle-unbekannt",
            Self::NichtWiki => "nicht-wiki",
            Self::QuelleAus => "quelle-aus",
            Self::GrenzenUngueltig => "grenzen-ungueltig",
        }
    }
}

/// Why a part of the source is not in the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// The hub blocks a tool of the call path. The run stops.
    Gesperrt,
    /// The time limit of the run ran out. The run stops.
    Frist,
    /// The source answered with a rate limit. The run stops.
    Ratenbegrenzung,
    /// A call failed.
    Aufruf,
    /// The limit of pages per run cut the result. The run stops.
    Seitengrenze,
    /// The limit of characters per page cut the text of a page; the page is in the result, cut.
    Zeichengrenze,
    /// The limit of areas per run cut the result.
    Bereichsgrenze,
    /// A list or a text went on without a new entry or a new character.
    KeinFortschritt,
    /// An answer broke the form: too many entries or characters, an identifier or revision of a wrong form.
    AntwortUngueltig,
    /// The revision of a page changed while it was read; the page is not in the result.
    SeiteGeaendert,
    /// A page is not there (any more); it is not in the result.
    SeiteFehlt,
    /// An area of the selection is not there; nothing of it is in the result.
    BereichUnbekannt,
    /// A list gave one identifier twice: the list moved while it was read, so an entry may be missing. The identifier is
    /// kept once.
    ListeVeraendert,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Gesperrt => "werkzeug-gesperrt",
            Self::Frist => "frist",
            Self::Ratenbegrenzung => "ratenbegrenzung",
            Self::Aufruf => "aufruf-fehler",
            Self::Seitengrenze => "seitengrenze",
            Self::Zeichengrenze => "zeichengrenze",
            Self::Bereichsgrenze => "bereichsgrenze",
            Self::KeinFortschritt => "kein-fortschritt",
            Self::AntwortUngueltig => "antwort-ungueltig",
            Self::SeiteGeaendert => "seite-geaendert",
            Self::SeiteFehlt => "seite-fehlt",
            Self::BereichUnbekannt => "bereich-unbekannt",
            Self::ListeVeraendert => "liste-veraendert",
        }
    }

    /// The reason of a failed call; `nicht_gefunden` is the reason when the thing asked for is not there.
    fn aus_aufruf(fehler: AufrufFehler, nicht_gefunden: Self) -> Self {
        match fehler {
            AufrufFehler::Gesperrt => Self::Gesperrt,
            AufrufFehler::Frist => Self::Frist,
            AufrufFehler::Ratenbegrenzung => Self::Ratenbegrenzung,
            AufrufFehler::Aufruf => Self::Aufruf,
            AufrufFehler::NichtGefunden => nicht_gefunden,
        }
    }

    /// Whether the run stops at this reason.
    fn haelt_an(self) -> bool {
        matches!(
            self,
            Self::Gesperrt | Self::Frist | Self::Ratenbegrenzung | Self::Seitengrenze
        )
    }

    /// The reason in the result of reading of the contract (section 8.4): the common reasons of all adapters.
    #[must_use]
    pub fn lese_grund(self) -> LeseGrund {
        match self {
            Self::Gesperrt => LeseGrund::WerkzeugGesperrt,
            Self::Frist => LeseGrund::Frist,
            Self::Ratenbegrenzung => LeseGrund::Ratenbegrenzung,
            Self::Seitengrenze | Self::Zeichengrenze | Self::Bereichsgrenze => LeseGrund::Grenze,
            Self::ListeVeraendert => LeseGrund::ListeVeraendert,
            Self::Aufruf
            | Self::KeinFortschritt
            | Self::AntwortUngueltig
            | Self::SeiteGeaendert
            | Self::SeiteFehlt
            | Self::BereichUnbekannt => LeseGrund::Abbruch,
        }
    }
}

/// One thing the result lacks, with the reason. It names an area and a page, never a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ausfall {
    /// The area; `None` for the list of areas.
    pub bereich: Option<String>,
    /// The page; `None` when the whole area or the list is meant.
    pub seite: Option<String>,
    /// The reason.
    pub grund: Grund,
}

/// A page that is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seite {
    /// The area: the identifier of the area of the source.
    pub bereich: String,
    /// The identifier of the page.
    pub kennung: String,
    /// The revision the whole text comes from.
    pub revision: String,
    /// The text, joined from the pieces. Foreign content: data.
    pub text: String,
    /// The number of the pieces the text came in.
    pub teile: usize,
    /// The limit of characters per page cut the text.
    pub abgeschnitten: bool,
}

impl Seite {
    /// The place of the finding: `{"seite", "revision"}`, the fields of the kind in section 3.
    #[must_use]
    pub fn fundstelle(&self) -> Value {
        json!({"seite": self.kennung, "revision": self.revision})
    }
}

/// The result of one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    /// The pages that are read: by area (bytes of the identifier), in the order of the wiki inside an area.
    pub seiten: Vec<Seite>,
    /// The result of reading of the contract: complete only when `ausfaelle` is empty, `gelesen` is the number of the pages in
    /// `seiten`, and the reason is that of the first failure ([`Grund::lese_grund`]).
    pub stand: Lesestand,
    /// All that is missing, in the order it was found.
    pub ausfaelle: Vec<Ausfall>,
}

impl Gelesen {
    /// The first reason of a failure in the detail of the adapter; `None` when the result is complete.
    #[must_use]
    pub fn grund(&self) -> Option<Grund> {
        self.ausfaelle.first().map(|a| a.grund)
    }

    /// The JSON form without any page text: the three fields of the result of reading (`vollstaendig`, `gelesen`, `grund`) and
    /// the `ausfaelle` with the detailed reasons of the adapter.
    #[must_use]
    pub fn zu_json(&self) -> Value {
        let ausfaelle: Vec<Value> = self
            .ausfaelle
            .iter()
            .map(|a| json!({"bereich": a.bereich, "seite": a.seite, "grund": a.grund.code()}))
            .collect();
        let mut o = self.stand.als_json();
        o["ausfaelle"] = Value::Array(ausfaelle);
        o
    }
}

/// The grading of the pages of a run, one for each page of `gelesen.seiten` in the same order: the unit for the gate
/// (data class and customer) goes by the area of the page, section 6.1. A wiki source has no rule file.
///
/// # Errors
///
/// The reason of the grading, for the first page that is refused (the source, the limits of the admins or the area).
pub fn einstufen_seiten(
    klassen: &Klassen,
    quellen: &Quellendatei,
    untergrenzen: &Untergrenzen,
    schluessel: &str,
    gelesen: &Gelesen,
) -> Result<Vec<Einstufung>, einstufen::Grund> {
    let regeln = Regeldateien::new();
    gelesen
        .seiten
        .iter()
        .map(|s| {
            einstufen::einstufen(
                klassen,
                quellen,
                &regeln,
                schluessel,
                &Anfrage::bereich(Some(&s.bereich)),
                untergrenzen,
            )
        })
        .collect()
}

/// The state of one run.
struct Lauf<'a, W: Aufrufweg + ?Sized> {
    weg: &'a W,
    grenzen: &'a Grenzen,
    beginn: Instant,
    /// The pages that were asked for, read or not.
    verbraucht: usize,
    seiten: Vec<Seite>,
    ausfaelle: Vec<Ausfall>,
    halt: bool,
}

/// Whether a text has the form of a revision: not empty, no control character.
fn revision_form(r: &str) -> bool {
    !r.is_empty() && !r.chars().any(char::is_control)
}

impl<W: Aufrufweg + ?Sized> Lauf<'_, W> {
    fn frist_um(&self) -> bool {
        self.grenzen
            .frist
            .is_some_and(|f| self.beginn.elapsed() >= f)
    }

    fn ausfall(&mut self, bereich: Option<&str>, seite: Option<&str>, grund: Grund) {
        self.ausfaelle.push(Ausfall {
            bereich: bereich.map(str::to_owned),
            seite: seite.map(str::to_owned),
            grund,
        });
        if grund.haelt_an() {
            self.halt = true;
        }
    }

    /// The areas to read: the selection, sorted and without doubles, or all areas of the wiki.
    fn bereiche(&mut self, nur: Option<&[String]>) -> Vec<String> {
        if let Some(nur) = nur {
            return nur
                .iter()
                .cloned()
                .collect::<BTreeSet<String>>()
                .into_iter()
                .collect();
        }
        let obergrenze = self.grenzen.bereiche_je_lauf;
        let limit = self.grenzen.listen_limit;
        let mut alle = BTreeSet::new();
        let mut start = 0_usize;
        loop {
            if self.frist_um() {
                self.ausfall(None, None, Grund::Frist);
                break;
            }
            let liste = match self.weg.liste_bereiche(start, limit) {
                Ok(l) => l,
                Err(f) => {
                    self.ausfall(None, None, Grund::aus_aufruf(f, Grund::Aufruf));
                    break;
                }
            };
            if liste.eintraege.len() > limit {
                self.ausfall(None, None, Grund::AntwortUngueltig);
                break;
            }
            let leer = liste.eintraege.is_empty();
            start += liste.eintraege.len();
            let mut ungueltig = false;
            let mut doppelt = false;
            for k in liste.eintraege {
                if !kennung_form(&k) {
                    ungueltig = true;
                } else if !alle.insert(k) {
                    doppelt = true;
                }
            }
            if ungueltig {
                self.ausfall(None, None, Grund::AntwortUngueltig);
            }
            if doppelt {
                self.ausfall(None, None, Grund::ListeVeraendert);
            }
            if start > obergrenze {
                self.ausfall(None, None, Grund::Bereichsgrenze);
                while alle.len() > obergrenze {
                    alle.pop_last();
                }
                break;
            }
            if !liste.weiter {
                break;
            }
            if leer {
                self.ausfall(None, None, Grund::KeinFortschritt);
                break;
            }
        }
        alle.into_iter().collect()
    }

    /// The pages of an area, at most as many as the run may still read, and whether more were found than that.
    fn seitenliste(&mut self, bereich: &str) -> (Vec<String>, bool) {
        let rest = self.grenzen.seiten_je_lauf.saturating_sub(self.verbraucht);
        let mut kennungen = Vec::new();
        let mut gesehen = BTreeSet::new();
        let mut start = 0_usize;
        let mut mehr = false;
        loop {
            if self.frist_um() {
                self.ausfall(Some(bereich), None, Grund::Frist);
                break;
            }
            // One more than the run may read, to see that there is more.
            let limit = self.grenzen.listen_limit.min(rest + 1 - start);
            let liste = match self.weg.liste_seiten(bereich, start, limit) {
                Ok(l) => l,
                Err(f) => {
                    self.ausfall(
                        Some(bereich),
                        None,
                        Grund::aus_aufruf(f, Grund::BereichUnbekannt),
                    );
                    break;
                }
            };
            if liste.eintraege.len() > limit {
                self.ausfall(Some(bereich), None, Grund::AntwortUngueltig);
                break;
            }
            let leer = liste.eintraege.is_empty();
            start += liste.eintraege.len();
            let mut ungueltig = false;
            let mut doppelt = false;
            for k in liste.eintraege {
                if !kennung_form(&k) {
                    ungueltig = true;
                } else if gesehen.insert(k.clone()) {
                    kennungen.push(k);
                } else {
                    doppelt = true;
                }
            }
            if ungueltig {
                self.ausfall(Some(bereich), None, Grund::AntwortUngueltig);
            }
            if doppelt {
                self.ausfall(Some(bereich), None, Grund::ListeVeraendert);
            }
            if start > rest {
                kennungen.truncate(rest);
                mehr = true;
                break;
            }
            if !liste.weiter {
                break;
            }
            if leer {
                self.ausfall(Some(bereich), None, Grund::KeinFortschritt);
                break;
            }
        }
        (kennungen, mehr)
    }

    /// The text of one page in pieces. A page that fails is not returned: the reason is.
    fn seite_lesen(&self, bereich: &str, kennung: &str) -> Result<Seite, Grund> {
        let obergrenze = self.grenzen.zeichen_je_seite;
        let mut text = String::new();
        let mut gelesen = 0_usize;
        let mut teile = 0_usize;
        let mut revision: Option<String> = None;
        let mut abgeschnitten = false;
        loop {
            if self.frist_um() {
                return Err(Grund::Frist);
            }
            let gewollt = self.grenzen.stueck_zeichen.min(obergrenze - gelesen);
            let stueck = self
                .weg
                .seite(kennung, gelesen, gewollt)
                .map_err(|f| Grund::aus_aufruf(f, Grund::SeiteFehlt))?;
            let n = stueck.text.chars().count();
            if n > gewollt || !revision_form(&stueck.revision) {
                return Err(Grund::AntwortUngueltig);
            }
            match &revision {
                None => revision = Some(stueck.revision.clone()),
                Some(r) if *r != stueck.revision => return Err(Grund::SeiteGeaendert),
                Some(_) => {}
            }
            teile += 1;
            gelesen += n;
            text.push_str(&stueck.text);
            if stueck.ende {
                break;
            }
            if n == 0 {
                return Err(Grund::KeinFortschritt);
            }
            if gelesen >= obergrenze {
                abgeschnitten = true;
                break;
            }
        }
        Ok(Seite {
            bereich: bereich.to_owned(),
            kennung: kennung.to_owned(),
            revision: revision.unwrap_or_default(),
            text,
            teile,
            abgeschnitten,
        })
    }

    /// One area: its list, then each page.
    fn bereich_lesen(&mut self, bereich: &str) {
        let (kennungen, mehr) = self.seitenliste(bereich);
        for k in kennungen {
            if self.halt {
                return;
            }
            self.verbraucht += 1;
            match self.seite_lesen(bereich, &k) {
                Ok(s) => {
                    if s.abgeschnitten {
                        self.ausfall(Some(bereich), Some(&k), Grund::Zeichengrenze);
                    }
                    self.seiten.push(s);
                }
                Err(g) => self.ausfall(Some(bereich), Some(&k), g),
            }
        }
        if mehr {
            self.ausfall(Some(bereich), None, Grund::Seitengrenze);
        }
    }
}

/// The source of the kind `wiki` that is read; the refusal otherwise.
fn quelle_pruefen<'a>(
    quellen: &'a Quellendatei,
    schluessel: &str,
) -> Result<&'a Quelle, Verweigert> {
    let q = quellen
        .quellen
        .get(schluessel)
        .ok_or(Verweigert::QuelleUnbekannt)?;
    if q.art != Art::Wiki {
        return Err(Verweigert::NichtWiki);
    }
    if !q.an {
        return Err(Verweigert::QuelleAus);
    }
    Ok(q)
}

/// Reads a wiki source through a call path: the areas (all, or the selection `nur`), the pages of each and the text of each
/// page in pieces, up to the limits. Whatever is not read is in `ausfaelle` with its reason; `vollstaendig` says it at once.
///
/// # Errors
///
/// [`Verweigert`] when the source is not an active wiki of the file or a limit is 0; nothing is called then.
pub fn lesen<W: Aufrufweg + ?Sized>(
    weg: &W,
    quellen: &Quellendatei,
    schluessel: &str,
    grenzen: &Grenzen,
) -> Result<Gelesen, Verweigert> {
    let q = quelle_pruefen(quellen, schluessel)?;
    if !grenzen.gueltig() {
        return Err(Verweigert::GrenzenUngueltig);
    }
    let mut lauf = Lauf {
        weg,
        grenzen,
        beginn: Instant::now(),
        verbraucht: 0,
        seiten: Vec::new(),
        ausfaelle: Vec::new(),
        halt: false,
    };
    for bereich in lauf.bereiche(q.nur.as_deref()) {
        if lauf.halt {
            break;
        }
        lauf.bereich_lesen(&bereich);
    }
    let gelesen = u64::try_from(lauf.seiten.len()).unwrap_or(u64::MAX);
    let stand = match lauf.ausfaelle.first() {
        None => Lesestand::vollstaendig(gelesen),
        Some(a) => Lesestand::abgebrochen(gelesen, a.grund.lese_grund()),
    };
    Ok(Gelesen {
        seiten: lauf.seiten,
        stand,
        ausfaelle: lauf.ausfaelle,
    })
}

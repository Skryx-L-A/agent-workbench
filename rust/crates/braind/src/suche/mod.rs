//! Part c: the search processes per stage and the mix of two customers (contract `braind`, section 9).
//!
//! Owned by part c alone. One process `rangkern sitzung` per class and, for customer data, per customer; after the search
//! every hit and every reference passes [`crate::Rechte::pruefe`] again.
//!
//! A stage is named by the key of its class. A stage of a customer is named `<highest class>:<customer>`. A person with the
//! read class `n` asks the stage of the class `n`; a person with the highest class asks in addition every stage of a
//! customer (in a chat only the stage of the customer of the conversation). The lists of the stages are mixed with
//! reciprocal rank fusion, never by score (section 9).

pub mod prozess;
pub mod sortierung;
#[cfg(test)]
pub(crate) mod testhilfe;

use std::collections::HashMap;
use std::sync::Arc;

use datentor::Vorgabe;

use self::prozess::{SocketProzess, Startplan, kundenroute, stufennamen};
use crate::typen::grenzen::{K_MAX, RRF_K};
use crate::typen::{Feldwert, Treffer, Verweis};
use crate::{
    Einheit, Fehlercode, Frage, Lage, Rechte, Sitzungsdaten, Sperre, Stufenstand, SuchAntwort,
    Suche, Urteil, Weise,
};

/// The reason of a blocked output whose class or customer is no text (contract 3).
pub(crate) const GRUND_OHNE_KLASSE: &str = "einheit-ohne-klasse";

/// One hit of a search process, with the fields the service needs (contract, section 14, need 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rohtreffer {
    /// The room (`space`).
    pub raum: String,
    /// The path (`rel`).
    pub pfad: String,
    /// The title.
    pub titel: String,
    /// The excerpt.
    pub auszug: String,
    /// The raw class.
    pub klasse: Feldwert,
    /// The raw customer.
    pub kunde: Feldwert,
    /// The status.
    pub status: String,
    /// The successors with their raw class and customer.
    pub abgeloest_durch: Vec<Einheit>,
}

/// The answer of one search process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rohantwort {
    /// The hits in rank order, enough of them that the gate never shortens before the filter.
    pub treffer: Vec<Rohtreffer>,
    /// `fallback` of the process.
    pub rueckfall: bool,
}

/// The socket of one search process.
pub trait Suchprozess: Send + Sync {
    /// The stage of the process: a class key, or `<class>:<customer>` for the stage of a customer.
    fn stufe(&self) -> &str;

    /// One search.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::SucheStumm`].
    fn suchen(&self, q: &str, k: u32, raeume: &[String]) -> Result<Rohantwort, Fehlercode>;

    /// Whether the last call reached the process (A125, the diagnosis). A process that was never asked counts as reachable.
    fn erreichbar(&self) -> bool {
        true
    }

    /// The number of answers with `fallback: true` since the start (A125).
    fn rueckfaelle(&self) -> u64 {
        0
    }

    /// Ends the process (`betrieb: aus` and the end of the service).
    fn beenden(&self) {}
}

/// Mixes ranked lists with reciprocal rank fusion (`k` 15), never by score; ties keep the order of the lists.
#[must_use]
pub fn rrf(listen: &[Vec<String>], k: u32) -> Vec<String> {
    let mut punkte: Vec<(String, f64, usize)> = Vec::new();
    let mut reihe = 0usize;
    for liste in listen {
        for (rang, schluessel) in liste.iter().enumerate() {
            let wert =
                1.0 / (f64::from(k) + f64::from(u32::try_from(rang).unwrap_or(u32::MAX)) + 1.0);
            if let Some(e) = punkte.iter_mut().find(|e| e.0 == *schluessel) {
                e.1 += wert;
            } else {
                punkte.push((schluessel.clone(), wert, reihe));
                reihe += 1;
            }
        }
    }
    punkte.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.2.cmp(&b.2)));
    punkte.into_iter().map(|e| e.0).collect()
}

/// The stages with their processes.
pub struct Stufen {
    /// The rights for the second check of R.
    pub rechte: Arc<dyn Rechte>,
    /// The processes, one per stage.
    pub prozesse: Vec<Box<dyn Suchprozess>>,
    /// The model paths of the LLM-Sortierung (section 9, addendum 18.12.2026); empty when no route has one.
    pub sortierer: sortierung::Sortierer,
}

/// The key of a unit in a mixed list: room and path, never joined by a character that a path can hold.
fn schluessel(raum: &str, pfad: &str) -> String {
    format!("{raum}\u{0}{pfad}")
}

/// The position of the stage a request asks: the read class of the person, in a chat the stricter value of it and the
/// class of the route (section 9).
fn stufe_rang(lage: &Lage, lese: usize, weise: &Weise) -> Result<usize, Fehlercode> {
    match weise {
        Weise::Lesen => Ok(lese),
        Weise::Chat { route, .. } => {
            let route_rang = lage
                .vorgabe
                .route(route)
                .and_then(|r| r.klasse.as_deref())
                .and_then(|k| lage.vorgabe.rang(k))
                .ok_or(Fehlercode::RouteOhneKlasse)?;
            Ok(lese.min(route_rang))
        }
    }
}

/// The processes a request asks. A missing process of a needed stage is a silent search ([`Fehlercode::SucheStumm`]):
/// the hits of other stages never stand in for it.
fn waehle<'a>(
    prozesse: &'a [Box<dyn Suchprozess>],
    vorgabe: &Vorgabe,
    rang: usize,
    weise: &Weise,
) -> Result<Vec<&'a dyn Suchprozess>, Fehlercode> {
    let klassen = vorgabe.klassen();
    let klasse = klassen.get(rang).ok_or(Fehlercode::Intern)?;
    let mut aus: Vec<&dyn Suchprozess> = Vec::new();
    let eigene = prozesse
        .iter()
        .find(|p| p.stufe() == klasse)
        .ok_or(Fehlercode::SucheStumm)?;
    aus.push(eigene.as_ref());
    if rang + 1 != klassen.len() {
        return Ok(aus);
    }
    let vorsatz = format!("{klasse}:");
    match weise {
        Weise::Lesen => {
            for p in prozesse.iter().filter(|p| p.stufe().starts_with(&vorsatz)) {
                aus.push(p.as_ref());
            }
        }
        Weise::Chat {
            kunde: Some(kunde), ..
        } => {
            let name = format!("{vorsatz}{kunde}");
            match prozesse.iter().find(|p| p.stufe() == name) {
                Some(p) => aus.push(p.as_ref()),
                // A customer without a local route has no stage by design: its room gives no hit. A stage that should
                // run and is missing is silent.
                None if kundenroute(vorgabe, kunde).is_none() => {}
                None => return Err(Fehlercode::SucheStumm),
            }
        }
        Weise::Chat { kunde: None, .. } => {}
    }
    Ok(aus)
}

/// The class of a hit as the browser sees it: the written class, the default class when the field is missing. A class
/// that is no text never passes R, so `None` here means the hit counts as blocked.
fn klasse_text(lage: &Lage, klasse: &Feldwert) -> Option<String> {
    match klasse {
        Feldwert::Text(t) => Some(t.clone()),
        Feldwert::Fehlt => Some(lage.vorgabe.vorgabestufe().to_owned()),
        Feldwert::KeinText => None,
    }
}

/// A field value that is no text.
struct KeinText;

/// The customer of a hit as the browser sees it: `Ok(None)` for no customer, [`KeinText`] for a value that is no text.
fn kunde_text(kunde: &Feldwert) -> Result<Option<String>, KeinText> {
    match kunde {
        Feldwert::Text(t) => Ok(Some(t.clone())),
        Feldwert::Fehlt => Ok(None),
        Feldwert::KeinText => Err(KeinText),
    }
}

/// The unit of a hit for R.
fn einheit_von(t: &Rohtreffer) -> Einheit {
    Einheit {
        raum: t.raum.clone(),
        pfad: t.pfad.clone(),
        klasse: t.klasse.clone(),
        kunde: t.kunde.clone(),
    }
}

/// The successors of a hit that R allows; the others do not appear, not even as a path (section 4.2).
fn nachfolger(
    rechte: &dyn Rechte,
    lage: &Lage,
    sitzung: &Sitzungsdaten,
    t: &Rohtreffer,
    weise: &Weise,
) -> Result<Vec<Verweis>, Fehlercode> {
    let mut aus = Vec::new();
    for n in &t.abgeloest_durch {
        if rechte.pruefe(lage, sitzung, n, weise)? == Urteil::Frei {
            aus.push(Verweis {
                raum: n.raum.clone(),
                pfad: n.pfad.clone(),
            });
        }
    }
    Ok(aus)
}

/// The hits of every asked process, one list per process, as rank lists of keys, and the hits by key (the first of a
/// key wins).
fn mischen(antworten: Vec<Vec<Rohtreffer>>) -> Vec<Rohtreffer> {
    let listen: Vec<Vec<String>> = antworten
        .iter()
        .map(|l| l.iter().map(|t| schluessel(&t.raum, &t.pfad)).collect())
        .collect();
    let mut nach_schluessel: HashMap<String, Rohtreffer> = HashMap::new();
    for t in antworten.into_iter().flatten() {
        nach_schluessel
            .entry(schluessel(&t.raum, &t.pfad))
            .or_insert(t);
    }
    rrf(&listen, RRF_K)
        .into_iter()
        .filter_map(|s| nach_schluessel.remove(&s))
        .collect()
}

/// The process of a stage that could not start: it never answers, so a search that needs the stage is silent.
#[derive(Debug)]
pub struct StummerProzess {
    stufe: String,
}

impl StummerProzess {
    /// The stand-in for the stage `stufe`.
    #[must_use]
    pub fn neu(stufe: &str) -> Self {
        Self {
            stufe: stufe.to_owned(),
        }
    }
}

impl Suchprozess for StummerProzess {
    fn stufe(&self) -> &str {
        &self.stufe
    }

    fn suchen(&self, _q: &str, _k: u32, _raeume: &[String]) -> Result<Rohantwort, Fehlercode> {
        Err(Fehlercode::SucheStumm)
    }

    fn erreichbar(&self) -> bool {
        false
    }
}

impl Stufen {
    /// Starts one process per stage of the settings ([`stufennamen`]). A stage whose process does not start, or that has
    /// no route, gets a [`StummerProzess`], so the diagnosis lists it as unreachable and a search that needs it is silent.
    /// A stage of a customer without a local route gets nothing: its room gives no hit.
    #[must_use]
    pub fn starten(lage: &Lage, rechte: Arc<dyn Rechte>) -> Self {
        let mut prozesse: Vec<Box<dyn Suchprozess>> = Vec::new();
        for (nr, name) in stufennamen(&lage.vorgabe).iter().enumerate() {
            let ohne_route = name
                .split_once(':')
                .is_some_and(|(_, kunde)| kundenroute(&lage.vorgabe, kunde).is_none());
            match Startplan::fuer_stufe(lage, name, nr) {
                Some(plan) => match SocketProzess::starten(&plan, name) {
                    Ok(p) => prozesse.push(Box::new(p)),
                    Err(_) => prozesse.push(Box::new(StummerProzess::neu(name))),
                },
                None if ohne_route => {}
                None => prozesse.push(Box::new(StummerProzess::neu(name))),
            }
        }
        Self {
            rechte,
            prozesse,
            sortierer: sortierung::Sortierer::default(),
        }
    }

    /// The same stages with the model paths of the LLM-Sortierung.
    #[must_use]
    pub fn mit_sortierer(mut self, sortierer: sortierung::Sortierer) -> Self {
        self.sortierer = sortierer;
        self
    }

    /// The hits after R, in the order of the mix; `Unsichtbar` hits are gone, the others carry their verdict. A hit with a
    /// class or customer that is no text counts as blocked, whatever R said.
    fn beurteilt(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        gemischt: Vec<Rohtreffer>,
        weise: &Weise,
    ) -> Result<Vec<(Rohtreffer, Urteil)>, Fehlercode> {
        let mut aus = Vec::new();
        for t in gemischt {
            let mut u = self.rechte.pruefe(lage, sitzung, &einheit_von(&t), weise)?;
            let brauchbar = klasse_text(lage, &t.klasse).is_some() && kunde_text(&t.kunde).is_ok();
            if u == Urteil::Frei && !brauchbar {
                u = Urteil::Gesperrt;
            }
            if u != Urteil::Unsichtbar {
                aus.push((t, u));
            }
        }
        Ok(aus)
    }

    /// The hit as it goes to the browser, with the successors that R allows.
    fn treffer(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        t: &Rohtreffer,
        weise: &Weise,
    ) -> Result<Treffer, Fehlercode> {
        let (Some(klasse), Ok(kunde)) = (klasse_text(lage, &t.klasse), kunde_text(&t.kunde)) else {
            return Err(Fehlercode::Intern);
        };
        Ok(Treffer {
            raum: t.raum.clone(),
            pfad: t.pfad.clone(),
            titel: t.titel.clone(),
            auszug: t.auszug.clone(),
            klasse,
            kunde,
            status: t.status.clone(),
            abgeloest_durch: nachfolger(self.rechte.as_ref(), lage, sitzung, t, weise)?,
        })
    }
}

impl Suche for Stufen {
    fn suchen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        frage: &Frage,
        weise: &Weise,
    ) -> Result<SuchAntwort, Fehlercode> {
        let lese = self
            .rechte
            .leseklasse(lage, &sitzung.person)
            .and_then(|k| lage.vorgabe.rang(&k))
            .ok_or(Fehlercode::PersonOhneLeseklasse)?;
        let rang = stufe_rang(lage, lese, weise)?;
        let rollen: Vec<String> = self
            .rechte
            .raeume(sitzung)?
            .into_iter()
            .map(|(raum, _)| raum)
            .filter(|r| frage.raeume.is_empty() || frage.raeume.contains(r))
            .collect();
        let mut rueckfall = false;
        let mut antworten = Vec::new();
        if !rollen.is_empty() {
            let gefragt = waehle(&self.prozesse, &lage.vorgabe, rang, weise)?;
            for p in gefragt {
                let a = p
                    .suchen(&frage.q, K_MAX, &rollen)
                    .map_err(|_| Fehlercode::SucheStumm)?;
                rueckfall |= a.rueckfall;
                let sichtbar = a.treffer.into_iter().filter(|t| rollen.contains(&t.raum));
                antworten.push(sichtbar.collect::<Vec<_>>());
            }
        }
        let k = usize::try_from(frage.k.clamp(1, K_MAX)).unwrap_or(1);
        let mut beurteilt = self.beurteilt(lage, sitzung, mischen(antworten), weise)?;
        let sortierung = self.sortierer.sortieren(
            self.rechte.as_ref(),
            lage,
            sitzung,
            weise,
            &frage.q,
            &mut beurteilt,
        )?;
        let mut treffer = Vec::new();
        for (t, u) in &beurteilt {
            if *u == Urteil::Frei && treffer.len() < k {
                treffer.push(self.treffer(lage, sitzung, t, weise)?);
            }
        }
        let (gesperrt, gesperrt_kunde, sperren) =
            self.zaehlen(lage, sitzung, &beurteilt, k, weise)?;
        Ok(SuchAntwort {
            treffer,
            gesperrt,
            gesperrt_kunde,
            rueckfall,
            sperren,
            sortierung,
        })
    }

    fn stufen(&self) -> Vec<Stufenstand> {
        self.prozesse
            .iter()
            .map(|p| Stufenstand {
                stufe: p.stufe().to_owned(),
                erreichbar: p.erreichbar(),
                rueckfall: p.rueckfaelle(),
            })
            .collect()
    }

    fn beenden(&self) {
        for p in &self.prozesse {
            p.beenden();
        }
    }
}

/// Adds one blocked output to the groups: a group of the same reason, class and customer grows, else a new one starts. The
/// order is the order of the first occurrence.
pub(crate) fn sperre_eintragen(liste: &mut Vec<Sperre>, neu: Sperre) {
    if let Some(g) = liste
        .iter_mut()
        .find(|g| g.grund == neu.grund && g.klasse == neu.klasse && g.kunde == neu.kunde)
    {
        g.anzahl = g.anzahl.saturating_add(neu.anzahl);
    } else {
        liste.push(neu);
    }
}

/// The blocked output of one unit for the log: with the reason of R, or `einheit-ohne-klasse` when the class or the customer
/// is no text.
///
/// # Errors
///
/// [`Fehlercode::Intern`] when R blocked the unit but gives no reason (fail closed: no line can be written then), and the
/// errors of [`Rechte`].
pub(crate) fn sperre_von(
    rechte: &dyn Rechte,
    lage: &Lage,
    sitzung: &Sitzungsdaten,
    einheit: &Einheit,
    weise: &Weise,
) -> Result<Sperre, Fehlercode> {
    let klasse = klasse_text(lage, &einheit.klasse);
    let kunde = kunde_text(&einheit.kunde);
    let (Some(klasse), Ok(kunde)) = (klasse, kunde) else {
        return Ok(Sperre {
            anzahl: 1,
            grund: GRUND_OHNE_KLASSE.to_owned(),
            klasse: None,
            kunde: None,
        });
    };
    let grund = rechte
        .sperrgrund(lage, sitzung, einheit, weise)?
        .ok_or(Fehlercode::Intern)?;
    Ok(Sperre {
        anzahl: 1,
        grund,
        klasse: Some(klasse),
        kunde,
    })
}

impl Stufen {
    /// The number of blocked hits among the first `k` of the list that R1 left (section 4.3), how many of them belong to a
    /// customer, and the groups for the log. A hit whose room has no role is not in `beurteilt` at all and never counts.
    fn zaehlen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        beurteilt: &[(Rohtreffer, Urteil)],
        k: usize,
        weise: &Weise,
    ) -> Result<(u32, u32, Vec<Sperre>), Fehlercode> {
        let mut gesperrt = 0u32;
        let mut kunde = 0u32;
        let mut sperren = Vec::new();
        for (t, u) in beurteilt.iter().take(k) {
            if *u == Urteil::Gesperrt {
                gesperrt = gesperrt.saturating_add(1);
                if t.kunde != Feldwert::Fehlt {
                    kunde = kunde.saturating_add(1);
                }
                let s = sperre_von(self.rechte.as_ref(), lage, sitzung, &einheit_von(t), weise)?;
                sperre_eintragen(&mut sperren, s);
            }
        }
        Ok((gesperrt, kunde, sperren))
    }
}

#[cfg(test)]
mod tests;

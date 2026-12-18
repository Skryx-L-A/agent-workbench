//! Part c: the LLM-Sortierung behind the gates (contract `braind`, section 9, addendum 18.12.2026; A138).
//!
//! After the mix and after R the first hits may go to one route of the registry, which answers with a new order. The gate
//! before the call is fail closed:
//!
//! - the option is on (contract 2, version 3, field `llm_sortierung`), else nothing happens and the answer has no field
//!   `sortierung`;
//! - no candidate belongs to a customer or has the highest class, and the request is no chat of a customer: else no call;
//! - each candidate is free for the route: R with the route (`darf_person`, the floor of the cloud) gives `frei`, and the
//!   class of the route reaches the class of the candidate. A candidate that fails keeps its place and the route never
//!   sees it;
//! - the route sees only a number, the title and the excerpt of a candidate it may see; never a room, a path or a class.
//!
//! An error, the deadline or an answer that is no order of exactly the candidates leaves the order of the mix, and the
//! answer says why. The model of the route is the model of the registry; this module names none.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::{Value, json};

use super::{Rohtreffer, einheit_von, klasse_text};
use crate::chat::Modellweg;
use crate::typen::Feldwert;
use crate::{Fehlercode, Lage, Rechte, Sitzungsdaten, Sortiergrund, Sortierstand, Urteil, Weise};

/// Calls of the route that may be open at once. A call past its deadline runs on until the model path ends it (at most
/// 120 s); this bound keeps such calls from piling up.
pub const OFFEN_MAX: usize = 4;

/// Characters of an excerpt at most, as measured (19.11.2026: 1500 characters per candidate).
pub const AUSZUG_ZEICHEN: usize = 1500;

/// The task of the route: prompt v1 of the measurement of 19.11.2026, with title and excerpt instead of path and passage.
pub const SYSTEM: &str = "Du bist ein Relevanz-Ranker fuer eine Notizsuche. Du bekommst eine Frage und nummerierte Notizen \
(Titel, Auszug). Ordne die Notizen danach, wie direkt sie die Frage beantworten: zuerst die Notiz, die die konkrete, gueltige \
Antwort enthaelt; abgeloeste oder nur thematisch verwandte Notizen nach hinten. Antworte nur mit allen Nummern in neuer \
Reihenfolge, kommagetrennt, ohne weiteren Text.";

/// The option as the search uses it: present only when the settings switch it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sortierwahl {
    /// The route of the registry.
    pub route: String,
    /// The number of free hits after the mix that are candidates at most.
    pub tiefe: usize,
    /// The deadline of one call.
    pub frist: Duration,
}

impl Sortierwahl {
    /// The option of the settings; `None` when the field is absent or says `an: false`.
    #[must_use]
    pub fn aus_einstellungen(e: &einstellungen::Einstellungen) -> Option<Self> {
        let s = e.llm_sortierung().filter(|s| s.an())?;
        Some(Self {
            route: s.route().to_owned(),
            tiefe: usize::try_from(s.tiefe()).unwrap_or(usize::MAX),
            frist: Duration::from_millis(s.frist_ms()),
        })
    }
}

/// The model paths that may order hits, one per route of the registry, and the number of open calls.
#[derive(Default)]
pub struct Sortierer {
    wege: Vec<Arc<dyn Modellweg>>,
    offen: Arc<AtomicUsize>,
}

impl Sortierer {
    /// The sorter over the model paths of the registry.
    #[must_use]
    pub fn neu(wege: Vec<Arc<dyn Modellweg>>) -> Self {
        Self {
            wege,
            offen: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Orders the first free hits of `beurteilt` through the route of the option, in place. `None` when the option is off.
    ///
    /// # Errors
    ///
    /// The errors of [`Rechte::pruefe`]: a check that fails ends the search, as everywhere else.
    pub(crate) fn sortieren(
        &self,
        rechte: &dyn Rechte,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        weise: &Weise,
        q: &str,
        beurteilt: &mut [(Rohtreffer, Urteil)],
    ) -> Result<Option<Sortierstand>, Fehlercode> {
        let Some(wahl) = &lage.sortierung else {
            return Ok(None);
        };
        let ohne = |grund| {
            Ok(Some(Sortierstand {
                sortiert: false,
                grund: Some(grund),
            }))
        };
        if let Weise::Chat { kunde: Some(_), .. } = weise {
            return ohne(Sortiergrund::TorKunde);
        }
        let kandidaten: Vec<usize> = beurteilt
            .iter()
            .enumerate()
            .filter(|(_, e)| e.1 == Urteil::Frei)
            .map(|(i, _)| i)
            .take(wahl.tiefe)
            .collect();
        if kandidaten
            .iter()
            .any(|&i| kundendaten(lage, &beurteilt[i].0))
        {
            return ohne(Sortiergrund::TorKunde);
        }
        let route_weise = Weise::Chat {
            route: wahl.route.clone(),
            kunde: None,
        };
        let mut senden = Vec::new();
        for &i in &kandidaten {
            let t = &beurteilt[i].0;
            if route_sieht(lage, &wahl.route, t)
                && rechte.pruefe(lage, sitzung, &einheit_von(t), &route_weise)? == Urteil::Frei
            {
                senden.push(i);
            }
        }
        let ausgelassen = senden.len() != kandidaten.len();
        if senden.len() < 2 {
            return ohne(if ausgelassen {
                Sortiergrund::TorRoute
            } else {
                Sortiergrund::ZuWenige
            });
        }
        let in_registry = lage
            .konfig
            .chat_routen
            .iter()
            .any(|(r, _)| *r == wahl.route);
        let Some(weg) = self.wege.iter().find(|w| w.route() == wahl.route) else {
            return ohne(Sortiergrund::RouteFehlt);
        };
        if !in_registry {
            return ohne(Sortiergrund::RouteFehlt);
        }
        let teile: Vec<(&str, &str)> = senden
            .iter()
            .map(|&i| {
                (
                    beurteilt[i].0.titel.as_str(),
                    beurteilt[i].0.auszug.as_str(),
                )
            })
            .collect();
        let antwort = match self.rufen(weg, anfrage(q, &teile), wahl.frist) {
            Ok(a) => a,
            Err(grund) => return ohne(grund),
        };
        let Some(folge) = antwort_text(&antwort).and_then(|t| reihenfolge(t, senden.len())) else {
            return ohne(Sortiergrund::AntwortUngueltig);
        };
        anwenden(beurteilt, &senden, &folge);
        Ok(Some(Sortierstand {
            sortiert: true,
            grund: ausgelassen.then_some(Sortiergrund::TorRoute),
        }))
    }

    /// One call through the model path with a deadline. The call runs in a thread of its own; past the deadline the search
    /// goes on without it.
    fn rufen(
        &self,
        weg: &Arc<dyn Modellweg>,
        anfrage: Value,
        frist: Duration,
    ) -> Result<Value, Sortiergrund> {
        if self.offen.fetch_add(1, Ordering::SeqCst) >= OFFEN_MAX {
            self.offen.fetch_sub(1, Ordering::SeqCst);
            return Err(Sortiergrund::Belegt);
        }
        let platz = Platz(Arc::clone(&self.offen));
        let (tx, rx) = mpsc::channel();
        let w = Arc::clone(weg);
        std::thread::Builder::new()
            .name("braind-sortierung".to_owned())
            .spawn(move || {
                let antwort = w.rufe(&anfrage);
                // the place is free before the answer arrives, so a search right after this one finds it free
                drop(platz);
                let _ = tx.send(antwort);
            })
            .map_err(|_| Sortiergrund::Fehler)?;
        match rx.recv_timeout(frist) {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => Err(Sortiergrund::Fehler),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Sortiergrund::Frist),
        }
    }
}

/// One open call; its end frees the place, also when the thread panics.
struct Platz(Arc<AtomicUsize>);

impl Drop for Platz {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Whether a hit is customer data: it names a customer (also a customer that is no text), or its class is the highest class
/// or no class of the settings. A hit without a class has the default class.
pub(crate) fn kundendaten(lage: &Lage, t: &Rohtreffer) -> bool {
    if t.kunde != Feldwert::Fehlt {
        return true;
    }
    let klassen = lage.vorgabe.klassen().len();
    match klasse_text(lage, &t.klasse).and_then(|k| lage.vorgabe.rang(&k)) {
        Some(rang) => rang + 1 >= klassen,
        None => true,
    }
}

/// Whether the class of the route reaches the class of the hit (the class rule of the zone of the route, A128; as long as the
/// settings know no zones, the class of the route is that rule). A route without a class, or one the settings do not know,
/// sees nothing.
pub(crate) fn route_sieht(lage: &Lage, route: &str, t: &Rohtreffer) -> bool {
    let Some(route_rang) = lage
        .vorgabe
        .route(route)
        .and_then(|r| r.klasse.as_deref())
        .and_then(|k| lage.vorgabe.rang(k))
    else {
        return false;
    };
    klasse_text(lage, &t.klasse)
        .and_then(|k| lage.vorgabe.rang(&k))
        .is_some_and(|rang| rang <= route_rang)
}

/// The request to the route: the task and the candidates as `[n] Titel: …` with the excerpt, numbered from 1.
#[must_use]
pub fn anfrage(q: &str, teile: &[(&str, &str)]) -> Value {
    let mut text = format!("Frage: {q}\n\n");
    for (i, (titel, auszug)) in teile.iter().enumerate() {
        let kurz: String = auszug.chars().take(AUSZUG_ZEICHEN).collect();
        let _ = write!(text, "[{}] Titel: {titel}\n{kurz}\n\n", i + 1);
    }
    let _ = write!(
        text,
        "Frage: {q}\nNummern 1-{} in neuer Reihenfolge:",
        teile.len()
    );
    json!({"messages": [
        {"role": "system", "content": SYSTEM},
        {"role": "user", "content": text},
    ]})
}

/// The text of the answer of the model path (`choices[0].message.content`).
fn antwort_text(antwort: &Value) -> Option<&str> {
    antwort.pointer("/choices/0/message/content")?.as_str()
}

/// The order of the answer as positions from 0: each number from 1 to `n` exactly once, separated by commas or white
/// space; brackets around the list and a closing full stop are allowed. Anything else, a number outside 1 to `n`, a doubled
/// number or a missing one makes the answer invalid (`None`).
#[must_use]
pub fn reihenfolge(text: &str, n: usize) -> Option<Vec<usize>> {
    let rumpf = text.trim();
    let rumpf = rumpf.strip_suffix('.').unwrap_or(rumpf).trim();
    let rumpf = rumpf
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(rumpf);
    let mut gesehen = vec![false; n];
    let mut aus = Vec::with_capacity(n);
    for teil in rumpf
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
    {
        if !teil.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let nummer: usize = teil.parse().ok()?;
        let platz = nummer.checked_sub(1).filter(|&p| p < n)?;
        if std::mem::replace(&mut gesehen[platz], true) {
            return None;
        }
        aus.push(platz);
    }
    (aus.len() == n).then_some(aus)
}

/// The status of a demoted note (contract 4: `superseded`, `archived` or `expired`).
pub const ABGELOEST: [&str; 3] = ["superseded", "archived", "expired"];

fn abgeloest(t: &Rohtreffer) -> bool {
    ABGELOEST.contains(&t.status.as_str())
}

/// Puts the candidates of `senden` in the order `folge` onto their own places; every other entry keeps its place. After the
/// order of the route the valid candidates stand before the demoted ones ([`ABGELOEST`]), each group in the order of the
/// route: the prompt shows no status (as measured, 30.09.2026).
fn anwenden(beurteilt: &mut [(Rohtreffer, Urteil)], senden: &[usize], folge: &[usize]) {
    let alt: Vec<(Rohtreffer, Urteil)> = senden.iter().map(|&i| beurteilt[i].clone()).collect();
    let neu: Vec<&(Rohtreffer, Urteil)> = folge
        .iter()
        .map(|&f| &alt[f])
        .filter(|e| !abgeloest(&e.0))
        .chain(folge.iter().map(|&f| &alt[f]).filter(|e| abgeloest(&e.0)))
        .collect();
    for (&platz, eintrag) in senden.iter().zip(neu) {
        beurteilt[platz] = eintrag.clone();
    }
}

#[cfg(test)]
mod tests;

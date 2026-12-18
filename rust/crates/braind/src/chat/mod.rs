//! Part c: the chat over the registry and the model path, and the proposals of a class (contract `braind`, section 8).
//!
//! Owned by part c alone. There is no default route and no fallback; the model has no tool that writes.

mod lauf;
pub mod modellweg;
pub mod vorschlag;

use std::sync::Arc;
use std::time::Instant;

use crate::typen::grenzen::{CHAT_NACHRICHTEN, NACHRICHT};
use crate::typen::{Kundenwahl, Schreibart, Sprecher};
use crate::{
    Chat, ChatAnfrage, ChatBilanz, ChatRoute, Ereignis, Fehlercode, Lage, Rechte, SchreibAnfrage,
    Schreibergebnis, Schreibweg, Sitzungsdaten, Startfehler, Suche,
};

/// One call through the model path of a route (contract 8, mode `openai-lokal` or the mode of contract 7).
pub trait Modellweg: Send + Sync {
    /// The route of this model path.
    fn route(&self) -> &str;

    /// One chat completion with the given messages and tools as JSON of the `OpenAI` form; the answer as JSON.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::ModellwegStumm`], [`Fehlercode::ModellFehler`].
    fn rufe(&self, anfrage: &serde_json::Value) -> Result<serde_json::Value, Fehlercode>;

    /// Whether the model path answers now: its socket takes a connection. The default is `true`, for a stand-in without a
    /// socket.
    fn erreichbar(&self) -> bool {
        true
    }
}

/// The chat with its model paths, the search, the rights and the write path.
pub struct Gespraech {
    /// The rights, for R on every source.
    pub rechte: Arc<dyn Rechte>,
    /// The search.
    pub suche: Arc<dyn Suche>,
    /// The write path, for a confirmed proposal.
    pub schreibweg: Arc<dyn Schreibweg>,
    /// One model path per route of the registry.
    pub modellwege: Vec<Box<dyn Modellweg>>,
    /// The open proposals.
    pub vorschlaege: vorschlag::Ablage,
}

/// A shared model path is a model path: the chat and the LLM-Sortierung of the search use the same process of a route.
impl<T: Modellweg + ?Sized> Modellweg for Arc<T> {
    fn route(&self) -> &str {
        (**self).route()
    }

    fn rufe(&self, anfrage: &serde_json::Value) -> Result<serde_json::Value, Fehlercode> {
        (**self).rufe(anfrage)
    }

    fn erreichbar(&self) -> bool {
        (**self).erreichbar()
    }
}

/// Starts the model paths of the registry: one per route that has a target in `Konfig.modellziele`, started as a process
/// (contract 8) with the socket `m<n>.sock` in `socket_ordner`. A model path that does not start is silent and not
/// reachable; a route of the registry without a target gets none. No route falls back to another. The chat and the
/// LLM-Sortierung of the search share these paths.
///
/// # Errors
///
/// [`Startfehler::KonfigUngueltig`] when a route stands twice in the registry or in the targets, or a target names a route
/// that is not in the registry.
pub fn modellwege_starten(lage: &Lage) -> Result<Vec<Arc<dyn Modellweg>>, Startfehler> {
    let k = &lage.konfig;
    for (i, (route, _)) in k.chat_routen.iter().enumerate() {
        if k.chat_routen[..i].iter().any(|(r, _)| r == route) {
            return Err(Startfehler::KonfigUngueltig);
        }
    }
    for (i, z) in k.modellziele.iter().enumerate() {
        let doppelt = k.modellziele[..i].iter().any(|x| x.route == z.route);
        let bekannt = k.chat_routen.iter().any(|(r, _)| *r == z.route);
        if doppelt || !bekannt {
            return Err(Startfehler::KonfigUngueltig);
        }
    }
    let mut wege: Vec<Arc<dyn Modellweg>> = Vec::new();
    for (nr, (route, modell)) in k.chat_routen.iter().enumerate() {
        let Some(z) = k.modellziele.iter().find(|z| z.route == *route) else {
            continue;
        };
        let start = modellweg::Modellstart::openai_lokal(
            k.modellweg.clone(),
            k.socket_ordner.join(format!("m{nr}.sock")),
            route,
            k.protokoll_ordner.clone(),
            &z.ziel,
            modell,
            z.schluessel_datei.clone(),
        );
        match modellweg::ProzessModellweg::starten(&start, modell) {
            Ok(w) => wege.push(Arc::new(w)),
            Err(_) => wege.push(Arc::new(modellweg::StummerModellweg::neu(route))),
        }
    }
    Ok(wege)
}

impl Gespraech {
    /// Builds the chat for the service with the model paths of [`modellwege_starten`]. The search is the one the service hands
    /// in, for example [`crate::suche::Stufen::starten`].
    ///
    /// # Errors
    ///
    /// As [`modellwege_starten`].
    pub fn starten(
        lage: &Lage,
        rechte: Arc<dyn Rechte>,
        suche: Arc<dyn Suche>,
        schreibweg: Arc<dyn Schreibweg>,
    ) -> Result<Self, Startfehler> {
        Ok(Self::mit_wegen(
            rechte,
            suche,
            schreibweg,
            &modellwege_starten(lage)?,
        ))
    }

    /// Builds the chat over model paths that run already, shared with the search.
    #[must_use]
    pub fn mit_wegen(
        rechte: Arc<dyn Rechte>,
        suche: Arc<dyn Suche>,
        schreibweg: Arc<dyn Schreibweg>,
        wege: &[Arc<dyn Modellweg>],
    ) -> Self {
        Self {
            rechte,
            suche,
            schreibweg,
            modellwege: wege
                .iter()
                .map(|w| Box::new(Arc::clone(w)) as Box<dyn Modellweg>)
                .collect(),
            vorschlaege: vorschlag::Ablage::default(),
        }
    }
}

/// The form of a request: a route, one to 100 messages of at most 32 KiB, the last from the person.
fn anfrage_pruefen(a: &ChatAnfrage) -> Result<(), Fehlercode> {
    let n = &a.nachrichten;
    let gut = !a.route.is_empty()
        && (1..=CHAT_NACHRICHTEN).contains(&n.len())
        && n.iter().all(|m| m.text.len() <= NACHRICHT)
        && n.last().is_some_and(|m| m.rolle == Sprecher::Person);
    if gut {
        Ok(())
    } else {
        Err(Fehlercode::AnfrageUngueltig)
    }
}

/// The model of the route in the registry, after the checks of section 8.1 and 8.2 in their order: the route stands in
/// the registry and in the settings (404), it has a class (503), the customer reaches the route (404).
fn route_pruefen<'l>(lage: &'l Lage, a: &ChatAnfrage) -> Result<&'l str, Fehlercode> {
    let (_, modell) = lage
        .konfig
        .chat_routen
        .iter()
        .find(|(r, _)| *r == a.route)
        .ok_or(Fehlercode::RouteUnbekannt)?;
    let route = lage
        .vorgabe
        .route(&a.route)
        .ok_or(Fehlercode::RouteUnbekannt)?;
    if route.klasse.is_none() {
        return Err(Fehlercode::RouteOhneKlasse);
    }
    if let Some(k) = &a.kunde {
        // Forbidden goes before allowed (rule D9); an unknown customer is not reachable.
        let erreichbar = lage
            .vorgabe
            .kunde(k)
            .is_some_and(|k| !k.verboten.contains(&a.route) && k.erlaubt.contains(&a.route));
        if !erreichbar {
            return Err(Fehlercode::NichtGefunden);
        }
    }
    Ok(modell)
}

impl Chat for Gespraech {
    fn routen(&self, lage: &Lage) -> Vec<ChatRoute> {
        lage.konfig
            .chat_routen
            .iter()
            .filter_map(|(route, modell)| {
                let r = lage.vorgabe.route(route)?;
                Some(ChatRoute {
                    route: route.clone(),
                    cloud: r.art == datentor::Art::Cloud,
                    klasse: r.klasse.clone(),
                    modell: modell.clone(),
                })
            })
            .collect()
    }

    fn fuehren(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &ChatAnfrage,
        senke: &mut dyn FnMut(&Ereignis) -> bool,
    ) -> Result<ChatBilanz, Fehlercode> {
        anfrage_pruefen(anfrage)?;
        if self.rechte.leseklasse(lage, &sitzung.person).is_none() {
            return Err(Fehlercode::PersonOhneLeseklasse);
        }
        let modell = route_pruefen(lage, anfrage)?;
        let unterhaltung = vorschlag::neue_kennung("u-")?;
        let mut lauf = lauf::Lauf::neu(self, lage, sitzung, anfrage, senke);
        Ok(lauf.ausfuehren(modell, &unterhaltung))
    }

    fn bestaetigen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let offen = self
            .vorschlaege
            .nehmen(&sitzung.person.pseudonym, kennung, Instant::now())
            .ok_or(Fehlercode::NichtGefunden)?;
        let gebunden = vorschlag::bindung(&offen.vorschlag, offen.grund.as_deref(), &offen.vorher);
        if gebunden != offen.bindung {
            return Err(Fehlercode::NichtGefunden);
        }
        self.schreibweg.schreiben(
            lage,
            sitzung,
            &SchreibAnfrage {
                art: Schreibart::Umklassieren,
                raum: offen.vorschlag.raum,
                pfad: offen.vorschlag.pfad,
                inhalt: None,
                klasse: Some(offen.vorschlag.klasse),
                kunde: Kundenwahl::from(offen.vorschlag.kunde),
                grund: offen.grund,
                vorher_sha256: Some(offen.vorher),
            },
        )
    }

    fn erreichbar(&self, lage: &Lage, route: &str) -> bool {
        lage.konfig.chat_routen.iter().any(|(r, _)| r == route)
            && self
                .modellwege
                .iter()
                .find(|m| m.route() == route)
                .is_some_and(|m| m.erreichbar())
    }

    fn verwerfen(&self, sitzung: &Sitzungsdaten, kennung: &str) -> Result<(), Fehlercode> {
        self.vorschlaege
            .nehmen(&sitzung.person.pseudonym, kennung, Instant::now())
            .ok_or(Fehlercode::NichtGefunden)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

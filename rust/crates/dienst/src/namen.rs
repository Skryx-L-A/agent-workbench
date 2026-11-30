//! The names of the local measurement in `Startwahl` (contract `dienst`, Nachtrag 30.11.2026 "Namen der lokalen Messung in der
//! `Startwahl`").
//!
//! An open local route is a route of the kind `lokal` with `ziel` and without `modell` (contract 2, version 2). For each pair of such a
//! route and a harness with a local measurement (`pi`, `opencode`) the service measures the target in a thread of its own while a viewer
//! is connected, and keeps the last finished measurement here. The rebuild of `Startwahl` reads only this store; it never asks a server.
//!
//! SECURITY, fail closed: without a finished measurement, with a measurement of another target or with one older than the longest age
//! of the reader the names are empty, never `auto` (`modellwahl::lage`, lage 5 only).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use einstellungen::{Einstellungen, Route, Routenart, Ziel};
use modellwahl::Lage;
use modellwahl::lokal::Lokal;

use crate::rueckfall::{Gemessen, Messung};

/// The earliest time a new measurement of a pair begins after the end of its last one (point 1).
pub(crate) const NAMEN_PAUSE: Duration = Duration::from_secs(10);
/// How many measurements of pairs run at the same time at most (point 1); the measurements of starts do not count.
pub(crate) const NAMEN_MESSUNGEN_MAX: usize = 8;

/// A pair: the key of an open local route and the name of the harness.
pub(crate) type Paar = (String, String);

/// Whether `route` is an open local route: the kind `lokal`, a target, no model.
pub(crate) fn offen(route: &Route) -> bool {
    route.art() == Routenart::Lokal && route.ziel().is_some() && route.modell().is_none()
}

/// Whether `harness` has a local measurement (`pi`, `opencode`).
pub(crate) fn lokal_gemessen(harness: &str) -> bool {
    Lokal::aus(harness).is_some()
}

/// The pairs of `einst`, in the order of the routes and of the harness table.
fn paare(einst: &Einstellungen) -> Vec<(Paar, &Route)> {
    einst
        .routen()
        .iter()
        .filter(|r| offen(r))
        .flat_map(|r| {
            crate::starten::HARNESS
                .iter()
                // only `pi` and `opencode` have a local measurement; both are harnesses of local routes
                .filter(|(h, _, _)| lokal_gemessen(h))
                .map(move |(h, _, _)| ((r.schluessel().to_owned(), (*h).to_owned()), r))
        })
        .collect()
}

/// The store of the measurements of the pairs.
#[derive(Debug, Default)]
pub(crate) struct Namen {
    /// The last finished measurement of each pair and the target it measured.
    fertig: BTreeMap<Paar, (Ziel, Gemessen)>,
    /// The pairs whose measurement runs now.
    laufend: BTreeSet<Paar>,
    /// The end of the last measurement of each pair.
    ende: BTreeMap<Paar, Instant>,
}

impl Namen {
    /// The measurements that are due at `jetzt` (point 1), each marked as running; the pairs that `einst` no longer has lose their
    /// measurements (point 4). At most [`NAMEN_MESSUNGEN_MAX`] run at the same time, one per pair, and a new one of a pair begins
    /// only [`NAMEN_PAUSE`] after the end of its last one.
    pub(crate) fn faellige(
        &mut self,
        einst: &Einstellungen,
        heim: &Path,
        jetzt: Instant,
    ) -> Vec<(Paar, Ziel, Messung)> {
        let paare = paare(einst);
        let da = |p: &Paar| paare.iter().any(|(q, _)| q == p);
        self.fertig.retain(|p, _| da(p));
        self.ende.retain(|p, _| da(p));
        let mut aus = Vec::new();
        for (p, route) in &paare {
            if self.laufend.len() >= NAMEN_MESSUNGEN_MAX {
                break;
            }
            let ruht = self
                .ende
                .get(p)
                .is_some_and(|t| jetzt.saturating_duration_since(*t) < NAMEN_PAUSE);
            if self.laufend.contains(p) || ruht {
                continue;
            }
            let (Some(ziel), Some(m)) = (route.ziel(), Messung::neu(&p.1, route, heim)) else {
                continue;
            };
            self.laufend.insert(p.clone());
            aus.push((p.clone(), ziel.clone(), m));
        }
        aus
    }

    /// The measurement of `paar` ended at `jetzt` (with a result or without one).
    pub(crate) fn beendet(&mut self, paar: &Paar, jetzt: Instant) {
        self.laufend.remove(paar);
        self.ende.insert(paar.clone(), jetzt);
    }

    /// A finished measurement of `paar` at `ziel` (point 4): it replaces the stored one unless it began earlier. `true` when it did.
    pub(crate) fn ersetzen(&mut self, paar: Paar, ziel: Ziel, gemessen: Gemessen) -> bool {
        if self
            .fertig
            .get(&paar)
            .is_some_and(|(_, alt)| alt.jetzt > gemessen.jetzt)
        {
            return false;
        }
        self.fertig.insert(paar, (ziel, gemessen));
        true
    }

    /// The names of `harness` at the open local route `route` at `jetzt_ms` (points 2 and 3): the entries of the last finished
    /// measurement of the pair at the target of the route that are waehlbar now, without an effort, in the order of the list.
    pub(crate) fn namen(&self, route: &Route, harness: &str, jetzt_ms: i64) -> Vec<&str> {
        let paar = (route.schluessel().to_owned(), harness.to_owned());
        let Some((_, g)) = self
            .fertig
            .get(&paar)
            .filter(|(z, _)| route.ziel() == Some(z))
        else {
            return Vec::new();
        };
        let Some(l) = g.liste.as_ref() else {
            return Vec::new();
        };
        l.modelle()
            .iter()
            .map(modellwahl::Eintrag::modell)
            .filter(|m| {
                modellwahl::lage(Some(l), harness, Some(m), None, jetzt_ms) == Lage::Waehlbar
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn einst(routen: &serde_json::Value) -> Einstellungen {
        let v = serde_json::json!({"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
            "routen": routen, "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}});
        einstellungen::lesen(v.to_string().as_bytes()).expect("settings")
    }

    fn lokal(schluessel: &str, port: u16, modell: Option<&str>) -> serde_json::Value {
        let mut r = serde_json::json!({"schluessel": schluessel, "art": "lokal", "klasse": "kundendaten",
            "ziel": format!("http://127.0.0.1:{port}/v1"), "netzziele": []});
        if let Some(m) = modell {
            r["modell"] = serde_json::json!(m);
        }
        r
    }

    /// A list of `harness` as the measurement gives it, measured at `jetzt`.
    fn liste(harness: &str, namen: &[&str], jetzt: i64) -> Gemessen {
        let daten: Vec<String> = namen
            .iter()
            .map(|n| format!("{{\"id\":\"{n}\"}}"))
            .collect();
        let v1 = modellwahl::lokal::Abruf::Antwort {
            status: 200,
            koerper: einstellungen::json::lesen(
                format!("{{\"data\":[{}]}}", daten.join(",")).as_bytes(),
            )
            .ok(),
        };
        let l = modellwahl::lokal::liste(Lokal::aus(harness).expect("local"), &v1, None, jetzt);
        Gemessen {
            liste: Some(l),
            jetzt,
        }
    }

    fn jetzt_ms() -> i64 {
        i64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_millis(),
        )
        .expect("ms")
    }

    #[test]
    fn nur_eine_offene_lokale_route_ist_ein_paar() {
        let e = einst(&serde_json::json!([
            lokal("offen", 9, None),
            lokal("fest", 9, Some("qwen3:8b"))
        ]));
        let p: Vec<Paar> = paare(&e).into_iter().map(|(p, _)| p).collect();
        assert_eq!(
            p,
            vec![
                ("offen".to_owned(), "pi".to_owned()),
                ("offen".to_owned(), "opencode".to_owned())
            ]
        );
        assert!(!offen(e.route("fest").expect("route")));
    }

    /// Point 1: one measurement per pair, a pause of 10 s after the end, at most 8 at the same time; point 4: a pair that is gone
    /// loses its measurement.
    #[test]
    fn faellig_je_paar_mit_pause_und_grenze() {
        let heim = Path::new("/nicht/da");
        let routen: Vec<serde_json::Value> =
            (0..5).map(|i| lokal(&format!("r{i}"), 9, None)).collect();
        let e = einst(&serde_json::json!(routen));
        let mut n = Namen::default();
        let t = Instant::now();
        let paare_von = |v: &[(Paar, Ziel, Messung)]| -> Vec<Paar> {
            v.iter().map(|(p, _, _)| p.clone()).collect()
        };
        let erste = paare_von(&n.faellige(&e, heim, t));
        assert_eq!(
            erste.len(),
            NAMEN_MESSUNGEN_MAX,
            "10 pairs, at most 8 at the same time"
        );
        assert_eq!(
            paare_von(&n.faellige(&e, heim, t)),
            Vec::<Paar>::new(),
            "the running pairs do not measure again"
        );
        for p in &erste {
            n.beendet(p, t);
        }
        let zwei = paare_von(&n.faellige(&e, heim, t));
        assert_eq!(
            zwei.len(),
            2,
            "the two pairs that never measured; the eight that just ended rest"
        );
        assert!(zwei.iter().all(|p| !erste.contains(p)));
        for p in &zwei {
            n.beendet(p, t);
        }
        let vorher = (t + NAMEN_PAUSE)
            .checked_sub(Duration::from_millis(1))
            .expect("time");
        assert_eq!(
            paare_von(&n.faellige(&e, heim, vorher)),
            Vec::<Paar>::new(),
            "not before the pause"
        );
        let nach = paare_von(&n.faellige(&e, heim, t + NAMEN_PAUSE));
        assert_eq!(
            nach, erste,
            "after the pause, again at most 8, in the order of the routes"
        );
        let p = &erste[0];
        assert!(n.ersetzen(
            p.clone(),
            e.route(&p.0).and_then(Route::ziel).cloned().expect("ziel"),
            liste("pi", &["a"], 1)
        ));
        let ohne = einst(&serde_json::json!([lokal("r9", 9, None)]));
        let _ = n.faellige(&ohne, heim, t);
        assert_eq!(
            (n.fertig.len(), n.ende.len()),
            (0, 0),
            "the pairs that are gone lose their measurements"
        );
    }

    /// Points 2 to 4: names only from a finished measurement at the same target, waehlbar now, never `auto`; a later one replaces,
    /// an earlier one does not.
    #[test]
    fn namen_nur_aus_der_fertigen_messung_am_selben_ziel() {
        let jetzt = jetzt_ms();
        let e = einst(&serde_json::json!([lokal("offen", 9, None)]));
        let r = e.route("offen").expect("route");
        let ziel = r.ziel().cloned().expect("ziel");
        let paar = ("offen".to_owned(), "pi".to_owned());
        let mut n = Namen::default();
        assert_eq!(
            n.namen(r, "pi", jetzt),
            Vec::<&str>::new(),
            "no measurement: no names, never auto"
        );
        assert!(n.ersetzen(
            paar.clone(),
            ziel.clone(),
            liste(
                "pi",
                &["qwen3:8b", "auto", "qwen-auto", "llama3.3:70b"],
                jetzt
            )
        ));
        assert_eq!(n.namen(r, "pi", jetzt), vec!["qwen3:8b", "llama3.3:70b"]);
        assert_eq!(
            n.namen(r, "opencode", jetzt),
            Vec::<&str>::new(),
            "another harness, another pair"
        );
        assert!(
            !n.ersetzen(paar.clone(), ziel.clone(), liste("pi", &["alt"], jetzt - 1)),
            "an earlier one does not replace"
        );
        assert_eq!(n.namen(r, "pi", jetzt), vec!["qwen3:8b", "llama3.3:70b"]);
        assert!(n.ersetzen(paar.clone(), ziel.clone(), liste("pi", &["neu"], jetzt)));
        assert_eq!(n.namen(r, "pi", jetzt), vec!["neu"]);
        // older than 24 h: lage 1, no names
        assert_eq!(
            n.namen(r, "pi", jetzt + modellwahl::HOECHSTDAUER_MS + 1),
            Vec::<&str>::new()
        );
        // another target of the route: the measurement does not count
        let anders = einst(&serde_json::json!([lokal("offen", 10, None)]));
        assert_eq!(
            n.namen(anders.route("offen").expect("route"), "pi", jetzt),
            Vec::<&str>::new()
        );
        // an empty list and a server that is not reachable
        assert!(n.ersetzen(paar.clone(), ziel.clone(), liste("pi", &[], jetzt)));
        assert_eq!(n.namen(r, "pi", jetzt), Vec::<&str>::new());
        let nicht = modellwahl::lokal::liste(
            Lokal::aus("pi").expect("local"),
            &modellwahl::lokal::Abruf::NichtErreichbar,
            None,
            jetzt,
        );
        assert!(n.ersetzen(
            paar,
            ziel,
            Gemessen {
                liste: Some(nicht),
                jetzt
            }
        ));
        assert_eq!(n.namen(r, "pi", jetzt), Vec::<&str>::new());
    }
}

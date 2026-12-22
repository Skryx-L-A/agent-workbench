//! Routes and zones in the start form and in the list (gap L14; A46, A129; contract `seite`, Nachtrag "Routen und Zonen"):
//! `Startwahl` of version 3 carries per route `status`, `grund`, `zone` and `waehlbar`, and an entry of `Sitzungsliste` may carry
//! `zone`. Both views take every text of this display from here, so the window and the browser show the same words.

use serde_json::Value;

use crate::woerter::{
    ROUTE_EVALUIERUNG, ROUTE_FREI, ROUTE_GESPERRT, ROUTE_UNBEKANNT, TRENNER, ZONE,
};

/// The status of a route (contract `regelebenen`, `routen_status`): only `frei` lets a run start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The route is open.
    Frei,
    /// The route is blocked for everyone.
    Gesperrt,
    /// The route is in evaluation; it is blocked like `gesperrt`.
    Evaluierung,
    /// A value the view does not know; it is blocked (fail closed).
    Unbekannt,
}

impl Status {
    /// The status of the text `t`; an unknown text is [`Status::Unbekannt`].
    #[must_use]
    pub fn lesen(t: &str) -> Status {
        match t {
            "frei" => Status::Frei,
            "gesperrt" => Status::Gesperrt,
            "evaluierung" => Status::Evaluierung,
            _ => Status::Unbekannt,
        }
    }

    /// The word of the status in both views.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Status::Frei => ROUTE_FREI,
            Status::Gesperrt => ROUTE_GESPERRT,
            Status::Evaluierung => ROUTE_EVALUIERUNG,
            Status::Unbekannt => ROUTE_UNBEKANNT,
        }
    }
}

/// The zone of a route as the people see it: its name and its prefix (A129). The gate knows neither (contract `datentor zonen`,
/// section 1); they are display data of the admins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    /// The name, for example `Z4`.
    pub name: String,
    /// The prefix, for example `PUBLIC`.
    pub praefix: String,
}

impl Zone {
    /// `{"name", "praefix"}` with two non-empty texts; anything else is no zone.
    #[must_use]
    pub fn lesen(v: Option<&Value>) -> Option<Zone> {
        let v = v?;
        let text = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        Some(Zone {
            name: text("name")?,
            praefix: text("praefix")?,
        })
    }

    /// The text of the zone in both views: „Zone Z4 [PUBLIC]“.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{ZONE} {} [{}]", self.name, self.praefix)
    }
}

/// What `Startwahl` says of one route beyond its key (version 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lage {
    /// The key of the route.
    pub schluessel: String,
    /// Its status.
    pub status: Status,
    /// The reason of a status other than `frei`, as the admins wrote it.
    pub grund: Option<String>,
    /// Its zone; `None` without one.
    pub zone: Option<Zone>,
    /// Whether the form lets it be chosen: only `waehlbar: true` together with the status `frei` (fail closed).
    pub waehlbar: bool,
}

impl Lage {
    /// The fields of a route of `Startwahl`; `None` when the route has no key or no `status` (a route of version 1 or 2).
    #[must_use]
    pub fn lesen(route: &Value) -> Option<Lage> {
        let schluessel = route
            .get("schluessel")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())?;
        let status = Status::lesen(route.get("status").and_then(Value::as_str)?);
        Some(Lage {
            schluessel: schluessel.to_owned(),
            status,
            grund: route
                .get("grund")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            zone: Zone::lesen(route.get("zone")),
            waehlbar: status == Status::Frei && route.get("waehlbar") == Some(&Value::Bool(true)),
        })
    }

    /// The text of the route in the field „Route“, the same in both views: the key, then the zone, for a route that cannot be
    /// chosen first status and reason: „r2 · gesperrt · Wartung · Zone Z4 [PUBLIC]“, „rl · Zone Z1 [LOCAL]“.
    #[must_use]
    pub fn zeile(&self) -> String {
        let mut teile = vec![self.schluessel.clone()];
        if !self.waehlbar {
            // a route that is `frei` but not waehlbar names no status word of its own: it reads as blocked
            let wort = match self.status {
                Status::Frei => ROUTE_GESPERRT,
                s => s.wort(),
            };
            teile.push(wort.to_owned());
            teile.extend(self.grund.clone());
        }
        teile.extend(self.zone.as_ref().map(Zone::text));
        teile.join(TRENNER)
    }
}

/// The text of a model in the field „Modell“ when its route has a zone: „[PUBLIC] gpt-x (rp)“ (the form the company asked
/// for: `[Zone] Modell (Route)`); without a zone the model alone.
#[must_use]
pub fn modell_text(modell: &str, route: &str, zone: Option<&Zone>) -> String {
    match zone {
        Some(z) => format!("[{}] {modell} ({route})", z.praefix),
        None => modell.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A46: a blocked route names status, reason and zone; an open one its zone; the status word of an unknown status is
    /// its own and the route is not waehlbar.
    #[test]
    fn the_line_of_a_route_names_status_reason_and_zone() {
        let r2 = Lage::lesen(
            &json!({"schluessel": "r2", "status": "gesperrt", "grund": "Wartung",
            "zone": {"name": "Z4", "praefix": "PUBLIC"}, "waehlbar": false}),
        )
        .expect("r2");
        assert_eq!(r2.zeile(), "r2 · gesperrt · Wartung · Zone Z4 [PUBLIC]");
        assert!(!r2.waehlbar);
        let r1 = Lage::lesen(&json!({"schluessel": "r1", "status": "frei", "grund": null,
            "zone": {"name": "Z1", "praefix": "LOCAL"}, "waehlbar": true}))
        .expect("r1");
        assert_eq!(r1.zeile(), "r1 · Zone Z1 [LOCAL]");
        assert!(r1.waehlbar);
        let r3 = Lage::lesen(
            &json!({"schluessel": "r3", "status": "evaluierung", "grund": "Test", "zone": null,
            "waehlbar": false}),
        )
        .expect("r3");
        assert_eq!(r3.zeile(), "r3 · in Evaluierung · Test");
        // fail closed: `waehlbar` true does not open a route that is not `frei`, and an unknown status is blocked
        let r4 = Lage::lesen(&json!({"schluessel": "r4", "status": "offen", "waehlbar": true}))
            .expect("r4");
        assert_eq!((r4.status, r4.waehlbar), (Status::Unbekannt, false));
        assert_eq!(r4.zeile(), "r4 · Status unbekannt");
        let r5 = Lage::lesen(&json!({"schluessel": "r5", "status": "frei"})).expect("r5");
        assert!(!r5.waehlbar);
        assert_eq!(r5.zeile(), "r5 · gesperrt");
        let r6 = Lage::lesen(&json!({"schluessel": "r6", "status": "frei", "waehlbar": "ja"}))
            .expect("r6");
        assert!(!r6.waehlbar);
        // a route of version 1 or 2 has no status
        assert_eq!(
            Lage::lesen(&json!({"schluessel": "r1", "modell": null})),
            None
        );
        assert_eq!(
            Lage::lesen(&json!({"schluessel": "", "status": "frei"})),
            None
        );
    }

    /// A129: a zone needs a non-empty name and prefix; the model reads `[Präfix] Modell (Route)`.
    #[test]
    fn a_zone_has_name_and_prefix_and_the_model_carries_them() {
        let z = Zone::lesen(Some(&json!({"name": "Z4", "praefix": "PUBLIC"}))).expect("zone");
        assert_eq!(z.text(), "Zone Z4 [PUBLIC]");
        assert_eq!(modell_text("gpt-x", "rp", Some(&z)), "[PUBLIC] gpt-x (rp)");
        assert_eq!(modell_text("gpt-x", "rp", None), "gpt-x");
        for schlecht in [
            json!(null),
            json!({"name": "Z4"}),
            json!({"name": "", "praefix": "P"}),
            json!({"name": "Z4", "praefix": 1}),
        ] {
            assert_eq!(Zone::lesen(Some(&schlecht)), None, "{schlecht}");
        }
        assert_eq!(Status::lesen("frei").wort(), "frei");
        assert_eq!(Status::lesen("evaluierung").wort(), "in Evaluierung");
    }
}

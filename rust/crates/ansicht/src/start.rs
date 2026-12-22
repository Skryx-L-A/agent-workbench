//! Start form (contract `seite` SE6 points 3 and 4, contract `dienst` DI12 point 10): the message `Startwahl` fills
//! the choice fields; submitting gives the start structure, "ohne Kunde" as `null`.
//!
//! Version 2 (contract `start`, "Fassung 2"): `Startwahl` with `fassung: 2` says that the service takes the start structure of version
//! 2. From then on the form has the field `Name`, whatever the route. The field `Effort` stands only while the chosen route carries
//! efforts for the chosen harness; for a route without efforts the start structure has `effort: null`.

use serde_json::{Value, json};

/// The entry for no customer; it sends `null`.
pub const OHNE_KUNDE: &str = "ohne Kunde";
/// The name `auto`. The form never fills it and never sends it (Nachtrag 29.11.2026); the constant stays for callers that check
/// against it, such as the tests of the app window.
pub const MODELL_AUTO: &str = "auto";
/// The text of the one entry of the field `Modell` when nothing is waehlbar for the route and the harness; its value is empty, and
/// submitting sends no start ([`Startform::modell_fehlt`]; contract `seite`, SE6.4, Nachtrag 29.11.2026). Never `auto`, never `null`.
pub const KEIN_MODELL: &str = crate::woerter::KEIN_MODELL;
/// The entry of the field `Effort` that sends `null` (contract `start`, message `Startwahl` with efforts).
pub const VORGABE_HARNESS: &str = crate::woerter::VORGABE_DES_PROGRAMMS;

/// The waehlbar models of one route per harness: `(harness, names)` in the order of `Startwahl`.
pub type ModelleJeHarness = Vec<(String, Vec<String>)>;

/// One option: value and visible text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eintrag {
    /// The value sent.
    pub wert: String,
    /// The text shown.
    pub text: String,
}

impl Eintrag {
    /// An option whose value is its text.
    #[must_use]
    pub fn gleich(t: &str) -> Eintrag {
        Eintrag {
            wert: t.to_owned(),
            text: t.to_owned(),
        }
    }
}

/// One choice field: its options and the chosen value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wahlfeld {
    /// The options in order.
    pub eintraege: Vec<Eintrag>,
    /// The chosen value.
    pub wert: String,
}

impl Wahlfeld {
    /// A field with these options; the first is chosen unless `wert` names one.
    #[must_use]
    pub fn neu(eintraege: Vec<Eintrag>, wert: Option<&str>) -> Wahlfeld {
        let wert = wert
            .filter(|w| eintraege.iter().any(|e| e.wert == *w))
            .map(str::to_owned)
            .or_else(|| eintraege.first().map(|e| e.wert.clone()))
            .unwrap_or_default();
        Wahlfeld { eintraege, wert }
    }

    /// New options; the choice stays when its entry is still there, else `vorgabe` or the first entry.
    pub fn setzen(&mut self, eintraege: Vec<Eintrag>, vorgabe: Option<&str>) {
        let bisher = self.wert.clone();
        let bleibt = eintraege.iter().any(|e| e.wert == bisher);
        *self = Wahlfeld::neu(eintraege, if bleibt { Some(&bisher) } else { vorgabe });
    }
}

/// The start form: four choice fields and the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startform {
    /// Harness.
    pub harness: Wahlfeld,
    /// Model.
    pub modell: Wahlfeld,
    /// Route.
    pub route: Wahlfeld,
    /// Customer ("ohne Kunde" has the value "").
    pub kunde: Wahlfeld,
    /// Working folder.
    pub arbeitsordner: String,
    /// The model of each route (`None`: the route has none); empty until the first `Startwahl`.
    pub modelle: Vec<(String, Option<String>)>,
    /// The waehlbar models of each route without a model, per harness (`routen[].modelle` of `Startwahl`, Nachtrag 29.11.2026), in
    /// the order of the message; a route or a harness without them has none.
    pub waehlbar: Vec<(String, ModelleJeHarness)>,
    /// Whether a `Startwahl` came.
    pub startwahl_da: bool,
    /// Whether the last `Startwahl` has version 2: the service takes the start structure of version 2 (`name` and `effort`).
    pub fassung2: bool,
    /// The name of the new session (window "Sitzungen", SE2 point 2); sent with version 2, empty as `null`.
    pub name: String,
    /// The efforts of each route (`routen[].efforts` of `Startwahl` version 2); empty with version 1.
    pub efforts: Vec<(String, Vec<crate::ziel::Effort>)>,
    /// The effort of the new session: "Vorgabe des Harness" (value `""`, sent as `null`) and the allowed efforts of the chosen route
    /// and harness; without allowed efforts the field `effort-wahl` is absent.
    pub effort: Wahlfeld,
    /// The identifier of the start that has no decided answer yet (SE6 point 6, Nachtrag 29.11.2026).
    pub kennung: crate::startkennung::Startkennung,
    /// Status, reason, zone and choice of each route (`Startwahl` version 3, gap L14); empty when the routes carry no `status`.
    pub routenlage: Vec<crate::routen::Lage>,
}

impl Default for Startform {
    /// The fixed sample entries of the contract `seite`, valid until the first `Startwahl`.
    fn default() -> Self {
        Startform {
            harness: Wahlfeld::neu(
                vec![
                    Eintrag::gleich("claude"),
                    Eintrag::gleich("pi"),
                    Eintrag::gleich("opencode"),
                ],
                None,
            ),
            modell: Wahlfeld::neu(
                vec![
                    Eintrag::gleich("cloud-beispiel"),
                    Eintrag::gleich("lokal-beispiel"),
                ],
                None,
            ),
            route: Wahlfeld::neu(
                vec![Eintrag::gleich("cloud"), Eintrag::gleich("lokal")],
                None,
            ),
            kunde: Wahlfeld::neu(
                vec![
                    Eintrag::gleich("k-beispiel"),
                    Eintrag::gleich("k-zwei"),
                    ohne_kunde(),
                ],
                Some(""),
            ),
            arbeitsordner: String::new(),
            modelle: Vec::new(),
            waehlbar: Vec::new(),
            startwahl_da: false,
            fassung2: false,
            name: String::new(),
            efforts: Vec::new(),
            effort: Wahlfeld::neu(Vec::new(), None),
            kennung: crate::startkennung::Startkennung::default(),
            routenlage: Vec::new(),
        }
    }
}

/// The visible text of an effort value: `off` and `none` read as the word for "aus" ([`crate::woerter::DENKSTUFE_AUS`]), every
/// other value as it is (`einstellungen` version 2, values per harness).
#[must_use]
pub fn effort_text(wert: &str) -> &str {
    match wert {
        "off" | "none" => crate::woerter::DENKSTUFE_AUS,
        x => x,
    }
}

fn ohne_kunde() -> Eintrag {
    Eintrag {
        wert: String::new(),
        text: OHNE_KUNDE.to_owned(),
    }
}

fn text(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// `modelle` of a route of `Startwahl`: per harness its names, `[{"harness": …, "namen": […]}]`; an entry or a name that is no
/// non-empty text is left out, and so is a name with `auto` as a part of its own (the service never sends one; fail closed).
fn waehlbar_lesen(route: &Value) -> ModelleJeHarness {
    route
        .get("modelle")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let h = text(e.get("harness"))?.to_owned();
            let namen = e
                .get("namen")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|n| text(Some(n)))
                .filter(|n| !fuehrt_auto(n))
                .map(str::to_owned)
                .collect();
            Some((h, namen))
        })
        .collect()
}

/// `true` if `modell` carries `auto` as a part of its own, in any case; the parts lie between `.`, `-`, `_`, `:`, `/`, `@` and
/// `+` (the rule of contract `modellwahl`, section 4; the view is a wasm crate without the reader, so it checks the same rule here as
/// a second line only).
fn fuehrt_auto(modell: &str) -> bool {
    modell
        .split(['.', '-', '_', ':', '/', '@', '+'])
        .any(|t| t.eq_ignore_ascii_case("auto"))
}

impl Startform {
    /// Takes a message `Startwahl` (SE6 point 4) of version 1, 2 or 3; another version changes nothing. The fields of version 3
    /// (`status`, `grund`, `zone`, `waehlbar`) are read wherever a route carries `status` (gap L14): a route that is not waehlbar
    /// stays in the field „Route“ with its line ([`crate::routen::Lage::zeile`]) and is never chosen.
    pub fn startwahl(&mut self, n: &Value) {
        let (Some(fassung @ (1..=3)), Some(harness), Some(routen), Some(kunden)) = (
            n.get("fassung").and_then(Value::as_i64),
            n.get("harness").and_then(Value::as_array),
            n.get("routen").and_then(Value::as_array),
            n.get("kunden").and_then(Value::as_array),
        ) else {
            return;
        };
        let harness: Vec<Eintrag> = harness
            .iter()
            .filter_map(|h| text(h.get("name")))
            .map(Eintrag::gleich)
            .collect();
        let mit_schluessel: Vec<(&str, Option<String>)> = routen
            .iter()
            .filter_map(|r| {
                text(r.get("schluessel")).map(|s| (s, text(r.get("modell")).map(str::to_owned)))
            })
            .collect();
        let mut kunden: Vec<Eintrag> = kunden
            .iter()
            .filter_map(|k| text(Some(k)))
            .map(Eintrag::gleich)
            .collect();
        kunden.push(ohne_kunde());
        if !harness.is_empty() {
            self.harness.setzen(harness, None);
        }
        self.routenlage = routen
            .iter()
            .filter_map(crate::routen::Lage::lesen)
            .collect();
        if !mit_schluessel.is_empty() {
            let eintraege = mit_schluessel
                .iter()
                .map(|(s, _)| match self.lage(s) {
                    Some(l) => Eintrag {
                        wert: (*s).to_owned(),
                        text: l.zeile(),
                    },
                    None => Eintrag::gleich(s),
                })
                .collect();
            self.route.setzen(eintraege, None);
            if !self.waehlbar(&self.route.wert) {
                self.route.wert = self.erste_waehlbare();
            }
        }
        self.kunde.setzen(kunden, Some(""));
        self.modelle = mit_schluessel
            .into_iter()
            .map(|(s, m)| (s.to_owned(), m))
            .collect();
        self.waehlbar = routen
            .iter()
            .filter_map(|r| Some((text(r.get("schluessel"))?.to_owned(), waehlbar_lesen(r))))
            .collect();
        self.fassung2 = fassung == 2;
        self.efforts = if self.fassung2 {
            routen
                .iter()
                .filter_map(|r| {
                    let s = text(r.get("schluessel"))?;
                    Some((s.to_owned(), crate::ziel::efforts_lesen(r)))
                })
                .collect()
        } else {
            Vec::new()
        };
        self.startwahl_da = true;
        self.modell_fuellen();
    }

    /// "+" opens the window with an empty form (decision F1): every choice on its first entry, the customer on "ohne Kunde",
    /// name and folder empty, the effort on the default of the user. The entries stay.
    pub fn leeren(&mut self) {
        for f in [&mut self.harness, &mut self.route] {
            f.wert = f
                .eintraege
                .first()
                .map(|e| e.wert.clone())
                .unwrap_or_default();
        }
        self.route.wert = self.erste_waehlbare();
        let ohne = self.kunde.eintraege.iter().any(|e| e.wert.is_empty());
        self.kunde.wert = if ohne {
            String::new()
        } else {
            self.kunde
                .eintraege
                .first()
                .map(|e| e.wert.clone())
                .unwrap_or_default()
        };
        self.name.clear();
        self.arbeitsordner.clear();
        if self.startwahl_da {
            self.modell_fuellen();
        } else {
            self.modell.wert = self
                .modell
                .eintraege
                .first()
                .map(|e| e.wert.clone())
                .unwrap_or_default();
        }
    }

    /// The field `Modell` after a `Startwahl` (SE6.4, Nachtrag 29.11.2026): the one model of the chosen route; for a route without a
    /// model the waehlbar models of the route for the chosen harness, the choice staying when its entry stays, else the first; without
    /// any the one entry [`KEIN_MODELL`] with the empty value. Never `auto`.
    fn modell_fuellen(&mut self) {
        let fest = self
            .modelle
            .iter()
            .find(|(r, _)| *r == self.route.wert)
            .and_then(|(_, m)| m.clone());
        // A129: with a zone the text is `[Präfix] Modell (Route)`, the value stays the model
        let route = self.route.wert.clone();
        let zone = self.lage(&route).and_then(|l| l.zone.clone());
        let eintrag = |m: &str| Eintrag {
            wert: m.to_owned(),
            text: crate::routen::modell_text(m, &route, zone.as_ref()),
        };
        let eintraege = if let Some(m) = fest {
            vec![eintrag(&m)]
        } else {
            let namen: Vec<Eintrag> = self
                .waehlbar
                .iter()
                .find(|(r, _)| *r == self.route.wert)
                .and_then(|(_, h)| h.iter().find(|(h, _)| *h == self.harness.wert))
                .map(|(_, n)| n.iter().map(|m| eintrag(m)).collect())
                .unwrap_or_default();
            if namen.is_empty() {
                vec![Eintrag {
                    wert: String::new(),
                    text: KEIN_MODELL.to_owned(),
                }]
            } else {
                namen
            }
        };
        let bisher = self.modell.wert.clone();
        self.modell = Wahlfeld::neu(eintraege, Some(&bisher));
        self.effort_fuellen();
    }

    /// Whether the form has no model to send (SE6.4, Nachtrag 29.11.2026): after a `Startwahl` the field `Modell` holds only
    /// [`KEIN_MODELL`]. Submitting then sends nothing and shows [`crate::woerter::KEIN_MODELL_WAEHLBAR`].
    #[must_use]
    pub fn modell_fehlt(&self) -> bool {
        self.startwahl_da && self.modell.wert.is_empty()
    }

    /// The field `Effort` after the choice of route and harness: the allowed efforts of the entry of the harness in the route, with
    /// "Vorgabe des Harness" first and the default of the user chosen; no entries when the route carries no allowed effort for it.
    fn effort_fuellen(&mut self) {
        let e = self
            .efforts
            .iter()
            .find(|(r, _)| *r == self.route.wert)
            .and_then(|(_, e)| e.iter().find(|x| x.harness == self.harness.wert))
            .filter(|e| !e.erlaubt.is_empty());
        self.effort = match e {
            Some(e) => {
                let mut eintraege = vec![Eintrag {
                    wert: String::new(),
                    text: VORGABE_HARNESS.to_owned(),
                }];
                eintraege.extend(e.erlaubt.iter().map(|x| Eintrag {
                    wert: x.clone(),
                    text: effort_text(x).to_owned(),
                }));
                Wahlfeld::neu(eintraege, Some(e.vorgabe.as_deref().unwrap_or("")))
            }
            None => Wahlfeld::neu(Vec::new(), None),
        };
    }

    /// Whether the form has the field `Name`: the service takes version 2 of the start structure (`Startwahl` with `fassung: 2`). The
    /// name does not hang on the route.
    #[must_use]
    pub fn mit_name(&self) -> bool {
        self.fassung2
    }

    /// Whether the form has the field `Effort`: version 2 and the chosen route carries allowed efforts for the chosen harness.
    #[must_use]
    pub fn mit_effort(&self) -> bool {
        self.fassung2 && !self.effort.eintraege.is_empty()
    }

    /// A new choice of the harness; after a `Startwahl` the model (the waehlbar models are per harness) and the field `Effort` follow it.
    pub fn harness_waehlen(&mut self, wert: &str) {
        wert.clone_into(&mut self.harness.wert);
        if self.startwahl_da {
            self.modell_fuellen();
        }
    }

    /// A new choice of the route; after a `Startwahl` the model follows it. A route that is not waehlbar (gap L14, A46) is never
    /// chosen: the choice stays as it was.
    pub fn route_waehlen(&mut self, wert: &str) {
        if !self.waehlbar(wert) {
            return;
        }
        wert.clone_into(&mut self.route.wert);
        if self.startwahl_da {
            self.modell_fuellen();
        }
    }

    /// What `Startwahl` version 3 says of the route `schluessel`; `None` for a route without `status`.
    #[must_use]
    pub fn lage(&self, schluessel: &str) -> Option<&crate::routen::Lage> {
        self.routenlage.iter().find(|l| l.schluessel == schluessel)
    }

    /// Whether the route `schluessel` may be chosen: a route without `status` always (version 1 and 2), one with it only when it is
    /// waehlbar (A46).
    #[must_use]
    pub fn waehlbar(&self, schluessel: &str) -> bool {
        self.lage(schluessel).is_none_or(|l| l.waehlbar)
    }

    /// The first route of the field „Route“ that may be chosen; else the first route, which then blocks the start
    /// ([`Startform::route_fehlt`]).
    fn erste_waehlbare(&self) -> String {
        self.route
            .eintraege
            .iter()
            .find(|e| self.waehlbar(&e.wert))
            .or_else(|| self.route.eintraege.first())
            .map(|e| e.wert.clone())
            .unwrap_or_default()
    }

    /// Whether the form has no route to send (A46): the chosen route is not waehlbar, because no route is. Submitting then sends
    /// nothing and shows [`crate::woerter::KEINE_ROUTE_WAEHLBAR`].
    #[must_use]
    pub fn route_fehlt(&self) -> bool {
        !self.waehlbar(&self.route.wert)
    }

    /// The start structure (SE6 point 3).
    #[must_use]
    pub fn struktur(&self) -> Value {
        let f1 = json!({
            "fassung": 1,
            "harness": self.harness.wert,
            "modell": self.modell.wert,
            "route": self.route.wert,
            "kunde": if self.kunde.wert.is_empty() { Value::Null } else { json!(self.kunde.wert) },
            "arbeitsordner": self.arbeitsordner,
        });
        if !self.fassung2 {
            return f1;
        }
        let effort = Some(self.effort.wert.as_str()).filter(|e| self.mit_effort() && !e.is_empty());
        crate::ziel::struktur_fassung2(
            f1,
            Some(self.name.as_str()).filter(|n| !n.is_empty()),
            effort,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_until_the_first_startwahl() {
        let f = Startform::default();
        assert_eq!(f.kunde.wert, "");
        assert_eq!(f.modell.wert, "cloud-beispiel");
        let s = f.struktur();
        assert_eq!(s["kunde"], Value::Null);
        assert_eq!(s["fassung"], 1);
    }

    #[test]
    fn startwahl_fills_and_the_model_follows_the_route() {
        let mut f = Startform::default();
        f.startwahl(
            &json!({"fassung": 1, "harness": [{"name": "h1"}, {"name": ""}],
            "routen": [{"schluessel": "r1", "modell": "m1"}, {"schluessel": "r2", "modell": null}],
            "kunden": [null, "k1"]}),
        );
        assert_eq!(f.harness.eintraege, vec![Eintrag::gleich("h1")]);
        assert_eq!(
            f.kunde.eintraege.last().map(|e| e.text.as_str()),
            Some(OHNE_KUNDE)
        );
        assert_eq!(f.kunde.wert, "");
        assert_eq!(f.modell.eintraege, vec![Eintrag::gleich("m1")]);
        assert!(!f.modell_fehlt());
        f.route_waehlen("r2");
        assert_eq!(
            f.modell.eintraege,
            vec![Eintrag {
                wert: String::new(),
                text: KEIN_MODELL.to_owned()
            }]
        );
        assert!(f.modell_fehlt());
        f.kunde.wert = "k1".into();
        assert_eq!(f.struktur()["kunde"], "k1");
    }

    /// Nachtrag 29.11.2026: a route without a model offers the waehlbar models of `Startwahl` for the chosen harness, the first
    /// chosen; another harness has its own (or none: [`KEIN_MODELL`]); a name with `auto` as a part never stands there.
    #[test]
    fn a_route_without_a_model_offers_the_waehlbar_models_never_auto() {
        let mut f = Startform::default();
        f.startwahl(&json!({"fassung": 1, "harness": [{"name": "copilot"}, {"name": "claude"}],
            "routen": [{"schluessel": "frei", "modell": null,
                        "modelle": [{"harness": "copilot", "namen": ["gpt-x", "auto", "gpt-y-Auto", "autopilot", ""]}]},
                       {"schluessel": "fest", "modell": "m1"}],
            "kunden": []}));
        let werte = |f: &Startform| {
            f.modell
                .eintraege
                .iter()
                .map(|e| e.wert.clone())
                .collect::<Vec<_>>()
        };
        // the choice of the harness stays `claude` (the sample before the `Startwahl`): it has no models on this route
        assert_eq!(f.harness.wert, "claude");
        assert!(f.modell_fehlt());
        assert_eq!(f.modell.eintraege[0].text, KEIN_MODELL);
        f.harness_waehlen("copilot");
        assert_eq!(werte(&f), ["gpt-x", "autopilot"]);
        assert_eq!(f.modell.wert, "gpt-x");
        f.modell.wert = "autopilot".into();
        assert_eq!(f.struktur()["modell"], "autopilot");
        f.harness_waehlen("claude");
        assert!(f.modell_fehlt());
        f.harness_waehlen("copilot");
        assert_eq!(f.modell.wert, "gpt-x");
        f.route_waehlen("fest");
        assert_eq!(werte(&f), ["m1"]);
        // a route without `modelle` (a service without the list): nothing waehlbar
        f.startwahl(&json!({"fassung": 1, "harness": [{"name": "copilot"}], "routen": [{"schluessel": "frei", "modell": null}],
            "kunden": []}));
        assert!(f.modell_fehlt());
        assert!(fuehrt_auto("a.AUTO.b") && !fuehrt_auto("autopilot") && !fuehrt_auto("gpt-auton"));
    }

    #[test]
    fn a_choice_stays_when_its_entry_stays() {
        let mut f = Startform::default();
        f.startwahl(&json!({"fassung": 1, "harness": [{"name": "a"}, {"name": "b"}], "routen": [], "kunden": []}));
        f.harness.wert = "b".into();
        f.startwahl(&json!({"fassung": 1, "harness": [{"name": "b"}, {"name": "c"}], "routen": [], "kunden": []}));
        assert_eq!(f.harness.wert, "b");
        f.startwahl(&json!({"fassung": 4, "harness": [], "routen": [], "kunden": []}));
        assert_eq!(f.harness.wert, "b");
    }

    fn wahl2() -> Value {
        json!({"fassung": 2,
            "harness": [{"name": "claude", "art": "cloud", "routenart": "cloud"}, {"name": "copilot", "art": "cloud", "routenart": "cloud"}],
            "routen": [{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "modell": null,
                        "efforts": [{"harness": "claude", "modell": "auto", "erlaubt": [], "vorgabe": null},
                                    {"harness": "copilot", "modell": "auto", "erlaubt": ["low", "medium", "high"], "vorgabe": "medium"}]},
                       {"schluessel": "ohne", "art": "cloud", "klasse": "intern", "modell": null,
                        "efforts": [{"harness": "claude", "modell": "auto", "erlaubt": [], "vorgabe": null},
                                    {"harness": "copilot", "modell": "auto", "erlaubt": [], "vorgabe": null}]}],
            "kunden": [null]})
    }

    /// Decision of 27.11.2026: the name appears with version 2 and does not hang on the route; the effort appears while
    /// the chosen route carries efforts and goes away for a route without; then the start sends no effort.
    #[test]
    fn name_with_version_2_and_effort_with_the_route() {
        let mut f = Startform::default();
        assert!(!f.mit_name() && !f.mit_effort());
        f.startwahl(&wahl2());
        f.leeren();
        assert!(f.mit_name());
        assert!(
            !f.mit_effort(),
            "claude has no allowed effort on this route"
        );
        f.harness_waehlen("copilot");
        assert!(f.mit_effort());
        assert_eq!(f.effort.wert, "medium");
        assert_eq!(f.effort.eintraege[0].text, VORGABE_HARNESS);
        f.name = "Bau".into();
        let s = f.struktur();
        assert_eq!(
            (&s["fassung"], &s["name"], &s["effort"]),
            (&json!(2), &json!("Bau"), &json!("medium"))
        );
        f.route_waehlen("ohne");
        assert!(f.mit_name() && !f.mit_effort());
        let s = f.struktur();
        assert_eq!((&s["name"], &s["effort"]), (&json!("Bau"), &Value::Null));
        f.route_waehlen("copilot");
        f.effort.wert = String::new();
        f.name.clear();
        let s = f.struktur();
        assert_eq!((&s["name"], &s["effort"]), (&Value::Null, &Value::Null));
        // decision of 28.11.2026: `off` and `none` read as the word for "aus", the value stays
        f.startwahl(&json!({"fassung": 2, "harness": [{"name": "pi"}],
            "routen": [{"schluessel": "lokal", "modell": "q", "efforts": [{"harness": "pi", "modell": "q", "erlaubt": ["off", "low"], "vorgabe": null}]}],
            "kunden": []}));
        assert_eq!(
            f.effort
                .eintraege
                .iter()
                .map(|e| (e.wert.as_str(), e.text.as_str()))
                .collect::<Vec<_>>(),
            [
                ("", VORGABE_HARNESS),
                ("off", crate::woerter::DENKSTUFE_AUS),
                ("low", "low")
            ]
        );
        assert_eq!((effort_text("none"), effort_text("high")), ("aus", "high"));
        // back to version 1: no name, no effort, version 1
        f.startwahl(&json!({"fassung": 1, "harness": [{"name": "claude"}], "routen": [{"schluessel": "r"}], "kunden": []}));
        assert!(!f.mit_name() && !f.mit_effort());
        assert_eq!(f.struktur()["fassung"], 1);
    }

    /// `Startwahl` version 3 (A46, A129): R1 frei and R2 gesperrt with a reason; both stand in the field „Route“, R2 with status,
    /// reason and zone, and R2 cannot be chosen, neither by a choice nor after a new `Startwahl` nor by emptying the form.
    fn wahl3(r2_waehlbar: bool) -> Value {
        json!({"fassung": 3, "harness": [{"name": "pi"}],
            "routen": [{"schluessel": "r2", "art": "lokal", "klasse": "intern", "modell": "m2", "status": "gesperrt",
                        "grund": "Wartung", "zone": {"name": "Z4", "praefix": "PUBLIC"}, "waehlbar": r2_waehlbar},
                       {"schluessel": "r1", "art": "lokal", "klasse": "intern", "modell": "m1", "status": "frei",
                        "grund": null, "zone": {"name": "Z1", "praefix": "LOCAL"}, "waehlbar": true}],
            "kunden": [null]})
    }

    #[test]
    fn a_blocked_route_stays_in_the_list_and_is_never_chosen() {
        let mut f = Startform::default();
        f.startwahl(&wahl3(false));
        let texte: Vec<&str> = f.route.eintraege.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(
            texte,
            [
                "r2 · gesperrt · Wartung · Zone Z4 [PUBLIC]",
                "r1 · Zone Z1 [LOCAL]"
            ]
        );
        // the first route is blocked: the form chooses the first waehlbar one
        assert_eq!(f.route.wert, "r1");
        assert!(!f.route_fehlt());
        f.route_waehlen("r2");
        assert_eq!(f.route.wert, "r1", "a blocked route was chosen");
        assert!(!f.waehlbar("r2") && f.waehlbar("r1") && f.waehlbar("ohne-status"));
        f.leeren();
        assert_eq!(f.route.wert, "r1");
        assert_eq!(f.struktur()["route"], "r1");
        // A129: the model carries prefix and route, the value stays the model
        assert_eq!(
            f.modell.eintraege,
            vec![Eintrag {
                wert: "m1".into(),
                text: "[LOCAL] m1 (r1)".into()
            }]
        );
        assert_eq!(f.struktur()["modell"], "m1");
        // version 3 opens neither name nor effort (version 2)
        assert!(!f.mit_name() && !f.mit_effort());
        assert_eq!(f.struktur()["fassung"], 1);
        // the same route marked waehlbar by mistake stays blocked: only `frei` opens
        f.startwahl(&wahl3(true));
        f.route_waehlen("r2");
        assert_eq!(f.route.wert, "r1");
    }

    /// No route waehlbar: the form keeps the first one and says the start is missing its route.
    #[test]
    fn without_a_waehlbar_route_the_start_is_missing() {
        let mut f = Startform::default();
        f.startwahl(&json!({"fassung": 3, "harness": [{"name": "pi"}],
            "routen": [{"schluessel": "r2", "modell": "m2", "status": "evaluierung", "grund": "Test", "zone": null,
                        "waehlbar": false}],
            "kunden": []}));
        assert_eq!(f.route.wert, "r2");
        assert!(f.route_fehlt());
        assert_eq!(f.route.eintraege[0].text, "r2 · in Evaluierung · Test");
        // back to version 1: every route may be chosen again
        f.startwahl(&json!({"fassung": 1, "harness": [{"name": "pi"}], "routen": [{"schluessel": "r2", "modell": "m2"}],
            "kunden": []}));
        assert!(!f.route_fehlt());
        assert_eq!(f.route.eintraege, vec![Eintrag::gleich("r2")]);
        assert_eq!(f.routenlage, Vec::<crate::routen::Lage>::new());
    }
}

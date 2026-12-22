//! The data gate `datentor` (contract `rust/spec/datentor/VERTRAG.md`, contract 3 of the walking skeleton).
//!
//! The gate is a pure library without input, output, clock or randomness. It gets a loaded [`Vorgabe`] and, per call, a
//! unit, a route and a customer. It answers with an [`Antwort`]: allowed or not, and the reason. A unit is seen only by
//! its class. The caller hands the model only the number of blocked units, never reason, class or message.
//!
//! The rules run in the order of the contract table; the first rule that applies decides (D12). Keys are compared byte
//! for byte (D14). [`darf`] is a pure function and never panics (D15).

pub mod einst;
pub mod klassen;
pub mod person;
pub mod umbau;
pub mod zonen;

/// The kind of a route: it decides only whether customer data need a release (rule D11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// A route to a cloud model.
    Cloud,
    /// A route to a local model.
    Lokal,
}

/// A route of the settings: key, kind and the highest class the route may see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// The key of the route.
    pub schluessel: String,
    /// The kind of the route.
    pub art: Art,
    /// The highest class the route may see; `None` means the route has no class (rule D3).
    pub klasse: Option<String>,
}

/// A customer of the settings with the routes it allows and forbids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kunde {
    /// The key of the customer.
    pub schluessel: String,
    /// The keys of the routes this customer allows.
    pub erlaubt: Vec<String>,
    /// The keys of the routes this customer forbids; forbidden goes before allowed (rule D9).
    pub verboten: Vec<String>,
}

/// A release of the admins: customer data of this customer may go to this cloud route (rule D11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Freigabe {
    /// The key of the cloud route.
    pub route: String,
    /// The key of the customer.
    pub kunde: String,
}

/// One entry of the block `modellklassen` (addendum A194, point 1): the selection of classes a model may see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modellklassen {
    /// The key of the provider, the name of contract `modellwahl`.
    pub anbieter: String,
    /// The model; `None` makes the entry the default of the provider for every model without an entry of its own.
    pub modell: Option<String>,
    /// The selection: a subset of `klassen`, in any order, maybe empty.
    pub klassen: Vec<String>,
}

/// The role of a recipient (addendum A199): the model that does the work, or a model that advises. The role does not
/// change the rule; every recipient must see the class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rolle {
    /// The model that does the work; the only role today.
    #[default]
    Arbeitet,
    /// A model that advises the working one.
    Beraet,
}

/// One recipient of a question: provider, model and role (addenda A194, point 2, and A199). `None` or an empty text
/// means unknown, which gets the strictest selection (A194, point 3, steps 4 and 5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modellbezug<'a> {
    /// The key of the provider.
    pub anbieter: Option<&'a str>,
    /// The name of the model.
    pub modell: Option<&'a str>,
    /// The role of the recipient.
    pub rolle: Rolle,
}

/// The most recipients of one question (addendum A199).
pub const EMPFAENGER_MAX: usize = 16;

/// The most entries of the block `modellklassen`.
pub const MODELLKLASSEN_MAX: usize = 256;

/// The first violation found by [`Vorgabe::neu`] or [`Vorgabe::mit_modellklassen`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VorgabeFehler {
    /// `klassen` is empty.
    KlassenLeer,
    /// A key does not have the form `^[a-z0-9][a-z0-9._-]{0,63}$`.
    SchluesselForm(String),
    /// A key occurs twice in its list.
    SchluesselDoppelt(String),
    /// `vorgabestufe` is not in `klassen`.
    VorgabestufeUnbekannt(String),
    /// The class of a route is not in `klassen`.
    RouteKlasseUnbekannt {
        /// The key of the route.
        route: String,
        /// The class that is not in `klassen`.
        klasse: String,
    },
    /// `erlaubt` or `verboten` of a customer names a route that does not exist.
    RouteUnbekannt {
        /// The key of the customer.
        kunde: String,
        /// The key of the route that does not exist.
        route: String,
    },
    /// A release names a route that does not exist.
    FreigabeRouteUnbekannt(String),
    /// A release names a route of the kind `lokal`.
    FreigabeRouteLokal(String),
    /// A release names a customer that does not exist.
    FreigabeKundeUnbekannt(String),
    /// The block `modellklassen` has more than [`MODELLKLASSEN_MAX`] entries.
    ModellklassenZuViele,
    /// A model name breaks the name rule of contract 1.
    ModellForm(String),
    /// A class of a selection is not in `klassen`.
    ModellklasseUnbekannt(String),
    /// A class occurs twice in one selection.
    ModellklasseDoppelt(String),
    /// Two entries for the same pair of provider and model; the provider is named.
    ModellEintragDoppelt(String),
    /// A class of `strenge_klassen` is not in `klassen` (addendum of 18.12.2026, separate highest class).
    StrengeKlasseUnbekannt(String),
}

impl std::fmt::Display for VorgabeFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KlassenLeer => write!(f, "klassen is empty"),
            Self::SchluesselForm(s) => write!(f, "key {s:?} does not have the key form"),
            Self::SchluesselDoppelt(s) => write!(f, "key {s:?} occurs twice"),
            Self::VorgabestufeUnbekannt(s) => write!(f, "vorgabestufe {s:?} is not in klassen"),
            Self::RouteKlasseUnbekannt { route, klasse } => {
                write!(f, "class {klasse:?} of route {route:?} is not in klassen")
            }
            Self::RouteUnbekannt { kunde, route } => {
                write!(f, "customer {kunde:?} names the unknown route {route:?}")
            }
            Self::FreigabeRouteUnbekannt(s) => write!(f, "release names the unknown route {s:?}"),
            Self::FreigabeRouteLokal(s) => write!(f, "release names the local route {s:?}"),
            Self::FreigabeKundeUnbekannt(s) => {
                write!(f, "release names the unknown customer {s:?}")
            }
            Self::ModellklassenZuViele => {
                write!(f, "modellklassen has more than {MODELLKLASSEN_MAX} entries")
            }
            Self::ModellForm(s) => write!(f, "model {s:?} breaks the name rule"),
            Self::ModellklasseUnbekannt(s) => {
                write!(f, "class {s:?} of a model selection is not in klassen")
            }
            Self::ModellklasseDoppelt(s) => {
                write!(f, "class {s:?} occurs twice in a model selection")
            }
            Self::ModellEintragDoppelt(s) => {
                write!(f, "provider {s:?} has two entries for the same model")
            }
            Self::StrengeKlasseUnbekannt(s) => {
                write!(f, "class {s:?} of strenge_klassen is not in klassen")
            }
        }
    }
}

impl std::error::Error for VorgabeFehler {}

/// The loaded and checked settings, the gate's only state (A44). It can only be made by [`Vorgabe::neu`].
#[derive(Clone, Debug)]
pub struct Vorgabe {
    /// The classes, the lowest first; never empty.
    klassen: Vec<String>,
    /// The position of the class that reading in gives a unit without a class (A35); the gate itself never applies it.
    vorgabestufe: usize,
    routen: Vec<Route>,
    kunden: Vec<Kunde>,
    freigaben: Vec<Freigabe>,
    /// The entries of the addendum A194; empty without the block.
    modellklassen: Vec<Modellklassen>,
    /// The positions of the classes of `strenge_klassen` (D17); empty without the field.
    strenge: Vec<usize>,
}

/// True if `s` follows the name rule of `modell` in contract 1: 1 to 128 characters of `[A-Za-z0-9._:/@+-]`.
fn ist_modell(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b':' | b'/' | b'@' | b'+' | b'-')
        })
}

/// True if `s` has the key form `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn ist_schluessel(s: &str) -> bool {
    let b = s.as_bytes();
    let Some((erstes, rest)) = b.split_first() else {
        return false;
    };
    b.len() <= 64
        && (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && rest.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// Checks the form of every key and that no key occurs twice.
fn schluessel_pruefen<'a>(schluessel: impl Iterator<Item = &'a str>) -> Result<(), VorgabeFehler> {
    let mut gesehen: Vec<&str> = Vec::new();
    for s in schluessel {
        if !ist_schluessel(s) {
            return Err(VorgabeFehler::SchluesselForm(s.to_owned()));
        }
        if gesehen.contains(&s) {
            return Err(VorgabeFehler::SchluesselDoppelt(s.to_owned()));
        }
        gesehen.push(s);
    }
    Ok(())
}

impl Vorgabe {
    /// Builds the settings and checks section 2 of the contract; the error names the first violation.
    ///
    /// `vorgabestufe` is the class of a unit without a class; `None` means the highest class (A35). The fixed value
    /// `vorgabe: "nie"` of `kundendaten_an_cloud` is not a parameter: it has only this one value (A50).
    ///
    /// # Errors
    ///
    /// Returns the first violation: no class, a key of the wrong form or twice in its list, a `vorgabestufe` or a class
    /// of a route outside `klassen`, a customer list with an unknown route, or a release for an unknown route, a local
    /// route or an unknown customer.
    pub fn neu(
        klassen: Vec<String>,
        vorgabestufe: Option<String>,
        routen: Vec<Route>,
        kunden: Vec<Kunde>,
        freigaben: Vec<Freigabe>,
    ) -> Result<Self, VorgabeFehler> {
        if klassen.is_empty() {
            return Err(VorgabeFehler::KlassenLeer);
        }
        schluessel_pruefen(klassen.iter().map(String::as_str))?;
        let stufe = match vorgabestufe {
            Some(s) => match klassen.iter().position(|k| *k == s) {
                Some(i) => i,
                None => return Err(VorgabeFehler::VorgabestufeUnbekannt(s)),
            },
            None => klassen.len() - 1,
        };
        schluessel_pruefen(routen.iter().map(|r| r.schluessel.as_str()))?;
        for r in &routen {
            if let Some(k) = &r.klasse
                && !klassen.contains(k)
            {
                return Err(VorgabeFehler::RouteKlasseUnbekannt {
                    route: r.schluessel.clone(),
                    klasse: k.clone(),
                });
            }
        }
        schluessel_pruefen(kunden.iter().map(|k| k.schluessel.as_str()))?;
        for k in &kunden {
            for r in k.erlaubt.iter().chain(&k.verboten) {
                if !routen.iter().any(|x| &x.schluessel == r) {
                    return Err(VorgabeFehler::RouteUnbekannt {
                        kunde: k.schluessel.clone(),
                        route: r.clone(),
                    });
                }
            }
        }
        for f in &freigaben {
            match routen.iter().find(|r| r.schluessel == f.route) {
                None => return Err(VorgabeFehler::FreigabeRouteUnbekannt(f.route.clone())),
                Some(r) if r.art == Art::Lokal => {
                    return Err(VorgabeFehler::FreigabeRouteLokal(f.route.clone()));
                }
                Some(_) => {}
            }
            if !kunden.iter().any(|k| k.schluessel == f.kunde) {
                return Err(VorgabeFehler::FreigabeKundeUnbekannt(f.kunde.clone()));
            }
        }
        Ok(Self {
            klassen,
            vorgabestufe: stufe,
            routen,
            kunden,
            freigaben,
            modellklassen: Vec::new(),
            strenge: Vec::new(),
        })
    }

    /// Adds the block `modellklassen` (addendum A194, point 1) and checks it; without this call the block is empty and
    /// the safe default applies (point 5).
    ///
    /// # Errors
    ///
    /// Returns the first violation: too many entries, a provider key of the wrong form, a model name against the rule, a
    /// class outside `klassen` or twice in one selection, or two entries for the same pair of provider and model.
    pub fn mit_modellklassen(
        mut self,
        modellklassen: Vec<Modellklassen>,
    ) -> Result<Self, VorgabeFehler> {
        if modellklassen.len() > MODELLKLASSEN_MAX {
            return Err(VorgabeFehler::ModellklassenZuViele);
        }
        for (i, e) in modellklassen.iter().enumerate() {
            if !ist_schluessel(&e.anbieter) {
                return Err(VorgabeFehler::SchluesselForm(e.anbieter.clone()));
            }
            if let Some(m) = &e.modell
                && !ist_modell(m)
            {
                return Err(VorgabeFehler::ModellForm(m.clone()));
            }
            for (j, k) in e.klassen.iter().enumerate() {
                if self.rang(k).is_none() {
                    return Err(VorgabeFehler::ModellklasseUnbekannt(k.clone()));
                }
                if e.klassen[..j].contains(k) {
                    return Err(VorgabeFehler::ModellklasseDoppelt(k.clone()));
                }
            }
            if modellklassen[..i]
                .iter()
                .any(|x| x.anbieter == e.anbieter && x.modell == e.modell)
            {
                return Err(VorgabeFehler::ModellEintragDoppelt(e.anbieter.clone()));
            }
        }
        self.modellklassen = modellklassen;
        Ok(self)
    }

    /// Adds the field `strenge_klassen` (addendum of 18.12.2026, separate highest class): a unit of such a class may only
    /// go to a route whose class is exactly this class (rule D17), whatever its rank and whatever the block `modellklassen`
    /// says. Without this call the list is empty.
    ///
    /// # Errors
    ///
    /// Returns the first violation: a class outside `klassen` or a class named twice.
    pub fn mit_strengen_klassen(mut self, strenge: &[String]) -> Result<Self, VorgabeFehler> {
        let mut raenge = Vec::new();
        for (i, k) in strenge.iter().enumerate() {
            let Some(r) = self.rang(k) else {
                return Err(VorgabeFehler::StrengeKlasseUnbekannt(k.clone()));
            };
            if strenge[..i].contains(k) {
                return Err(VorgabeFehler::SchluesselDoppelt(k.clone()));
            }
            raenge.push(r);
        }
        self.strenge = raenge;
        Ok(self)
    }

    /// The classes of `strenge_klassen` in the order of the field.
    #[must_use]
    pub fn strenge_klassen(&self) -> Vec<&str> {
        self.strenge
            .iter()
            .filter_map(|&r| self.klassen.get(r).map(String::as_str))
            .collect()
    }

    /// The position of a class in `klassen`, the lowest class at 0, compared byte for byte (D14); `None` if the class
    /// is not in `klassen`.
    #[must_use]
    pub fn rang(&self, klasse: &str) -> Option<usize> {
        self.klassen.iter().position(|k| k == klasse)
    }

    /// The classes, the lowest first; never empty. Read only, the order is the rank of [`Vorgabe::rang`].
    #[must_use]
    pub fn klassen(&self) -> &[String] {
        &self.klassen
    }

    /// The key of the class that reading in gives a unit without a class (A35); the highest class if the settings name none.
    /// The gate never applies it: a caller that reads a unit without a class sets this class explicitly before it asks the
    /// gate (addendum of 18.12.2026, point 2), and a unit without a class is blocked by D4.
    #[must_use]
    pub fn vorgabestufe(&self) -> &str {
        self.klassen
            .get(self.vorgabestufe)
            .map_or("", String::as_str)
    }

    /// The routes in the order of the settings.
    #[must_use]
    pub fn routen(&self) -> &[Route] {
        &self.routen
    }

    /// The customers in the order of the settings.
    #[must_use]
    pub fn kunden(&self) -> &[Kunde] {
        &self.kunden
    }

    /// The route with this key, compared byte for byte; `None` if the settings have no such route.
    #[must_use]
    pub fn route(&self, schluessel: &str) -> Option<&Route> {
        self.routen.iter().find(|r| r.schluessel == schluessel)
    }

    /// The customer with this key, compared byte for byte; `None` if the settings have no such customer.
    #[must_use]
    pub fn kunde(&self, schluessel: &str) -> Option<&Kunde> {
        self.kunden.iter().find(|k| k.schluessel == schluessel)
    }

    /// The position of the highest class.
    fn hoechste(&self) -> usize {
        self.klassen.len() - 1
    }
}

/// The unit as the gate sees it: only the class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Einheit<'a> {
    /// The class of the unit; `None` means the unit has none, which rule D4 blocks (addendum of 18.12.2026).
    pub klasse: Option<&'a str>,
}

/// The reason of an [`Antwort`], in the order of the rules D2 to D11; `Frei` is D1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// D1: the unit may go to the route.
    Frei,
    /// D2: the route is missing or empty.
    RouteFehlt,
    /// D3: the route is not in the settings or has no class.
    RouteOhneKlasse,
    /// D4: the class of the unit is missing or is not in `klassen`.
    EinheitOhneKlasse,
    /// D6: the effective class of the unit lies above the class of the route.
    KlasseUeberRoute,
    /// D17 (addendum of 18.12.2026, separate highest class): the effective class is in `strenge_klassen`, and the class
    /// of the route is another class.
    KlasseNurEigeneRoute,
    /// D7: a unit of the highest class without a customer.
    KundeFehlt,
    /// D8: the customer is not in the settings.
    KundeOhneEintrag,
    /// D9: the customer forbids the route.
    RouteFuerKundeVerboten,
    /// D10: the customer does not allow the route.
    RouteFuerKundeNichtErlaubt,
    /// D16 (addendum A194): the effective class is not in the selection of the model.
    KlasseNichtFuerModell,
    /// D11: a unit with a customer to a cloud route without a release for this route and customer.
    KundendatenAnCloud,
}

impl Grund {
    /// The code of the reason, in key form (the contract's table, column "Code").
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Frei => "frei",
            Self::RouteFehlt => "route-fehlt",
            Self::RouteOhneKlasse => "route-ohne-klasse",
            Self::EinheitOhneKlasse => "einheit-ohne-klasse",
            Self::KlasseUeberRoute => "klasse-ueber-route",
            Self::KlasseNurEigeneRoute => "klasse-nur-eigene-route",
            Self::KundeFehlt => "kunde-fehlt",
            Self::KundeOhneEintrag => "kunde-ohne-eintrag",
            Self::RouteFuerKundeVerboten => "route-fuer-kunde-verboten",
            Self::RouteFuerKundeNichtErlaubt => "route-fuer-kunde-nicht-erlaubt",
            Self::KlasseNichtFuerModell => "klasse-nicht-fuer-modell",
            Self::KundendatenAnCloud => "kundendaten-an-cloud",
        }
    }
}

/// The answer of the gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Antwort {
    /// The reason; `Grund::Frei` means allowed.
    pub grund: Grund,
    /// The effective class of the unit (rule D5, its own class), or `None` if the unit has no valid class. It is set for
    /// every reason.
    pub klasse: Option<String>,
}

impl Antwort {
    /// True exactly if the reason is `Grund::Frei`.
    #[must_use]
    pub fn darf(&self) -> bool {
        self.grund == Grund::Frei
    }

    /// The fixed message of the reason; `{route}` is the route as it was passed. It never names content, title, path or
    /// customer of the unit.
    #[must_use]
    pub fn meldung(&self, route: Option<&str>) -> String {
        let r = route.unwrap_or_default();
        match self.grund {
            Grund::Frei => "frei".to_owned(),
            Grund::RouteFehlt => "Anfrage ohne Route".to_owned(),
            Grund::RouteOhneKlasse => format!("Route {r} hat keine Klasse"),
            Grund::EinheitOhneKlasse => "Einheit ohne gültige Klasse".to_owned(),
            Grund::KlasseUeberRoute => format!("Klasse der Einheit liegt über Route {r}"),
            Grund::KlasseNurEigeneRoute => {
                format!(
                    "Klasse der Einheit darf nur auf eine Route ihrer Klasse, nicht auf Route {r}"
                )
            }
            Grund::KundeFehlt => "Kundendaten ohne Kunde".to_owned(),
            Grund::KundeOhneEintrag => "Kunde ohne Eintrag in der Kundenvorgabe".to_owned(),
            Grund::RouteFuerKundeVerboten => format!("Route {r} ist für diesen Kunden verboten"),
            Grund::RouteFuerKundeNichtErlaubt => {
                format!("Route {r} ist für diesen Kunden nicht erlaubt")
            }
            Grund::KlasseNichtFuerModell => {
                format!("Klasse der Einheit ist für das Modell auf Route {r} nicht freigegeben")
            }
            Grund::KundendatenAnCloud => format!("Kundendaten an Cloud-Route {r} ohne Freigabe"),
        }
    }
}

/// Decides whether `einheit` may go to `route`; `kunde` is the customer the unit belongs to, or none.
///
/// The route is the key of the session's route, never a value from the agent's request. The rules run in the order of the
/// contract table; the first that applies decides (D12). Class and customer are separate axes (addendum of 18.12.2026):
/// the class rules D4, D6 and D16 check the unit's own class, the customer rules D8 to D11 hold for every unit with a
/// customer, and a cloud route needs a release for exactly this route and customer (D11). Keys are compared byte for byte
/// (D14). The function is pure and never panics (D15).
#[must_use]
pub fn darf(
    v: &Vorgabe,
    einheit: &Einheit<'_>,
    route: Option<&str>,
    kunde: Option<&str>,
) -> Antwort {
    darf_modell(v, einheit, route, kunde, &[Modellbezug::default()])
}

/// [`darf`] with the recipients of the question (addenda A194 and A199): today one working model, later also advising
/// ones. Rule D16 runs after D6: the effective class must be in the selection of every recipient; without an entry the
/// safe default applies (a cloud route sees no customer data). No recipient frees nothing (fail closed).
#[must_use]
pub fn darf_modell(
    v: &Vorgabe,
    einheit: &Einheit<'_>,
    route: Option<&str>,
    kunde: Option<&str>,
    empfaenger: &[Modellbezug<'_>],
) -> Antwort {
    let wirksam = wirksamer_rang(v, einheit);
    let klasse = wirksam.and_then(|w| v.klassen.get(w)).cloned();
    Antwort {
        grund: pruefen(v, wirksam, route, kunde, empfaenger),
        klasse,
    }
}

/// D16, true if the model may see the class at position `rang` (addendum A194, point 3). The entry of the model, else
/// the default of the provider, else the safe default of the route kind; an unknown model gets the meet of the default
/// and every model entry of its provider, an unknown provider the meet of the safe default and every entry.
fn modell_sieht(v: &Vorgabe, art: Art, m: Modellbezug<'_>, rang: usize) -> bool {
    let sicher = art == Art::Lokal || rang != v.hoechste();
    let enthaelt = |e: &Modellklassen| e.klassen.iter().any(|k| v.rang(k) == Some(rang));
    let Some(anbieter) = m.anbieter.filter(|a| !a.is_empty()) else {
        return sicher && v.modellklassen.iter().all(enthaelt);
    };
    let eigene = || {
        v.modellklassen
            .iter()
            .filter(move |e| e.anbieter == anbieter)
    };
    let vorgabe = eigene()
        .find(|e| e.modell.is_none())
        .map_or(sicher, enthaelt);
    match m.modell.filter(|x| !x.is_empty()) {
        None => vorgabe && eigene().filter(|e| e.modell.is_some()).all(enthaelt),
        Some(modell) => eigene()
            .find(|e| e.modell.as_deref() == Some(modell))
            .map_or(vorgabe, enthaelt),
    }
}

/// D5, the effective class of `einheit` as a key of `klassen`: its own class. The customer does not raise it, and the
/// `vorgabestufe` does not apply in the gate (addendum of 18.12.2026).
///
/// # Errors
///
/// Returns `Grund::EinheitOhneKlasse` if the class of the unit is missing or not in `klassen` (D4); this is the only error.
pub fn wirksam<'v>(v: &'v Vorgabe, einheit: &Einheit<'_>) -> Result<&'v str, Grund> {
    wirksamer_rang(v, einheit)
        .and_then(|w| v.klassen.get(w))
        .map(String::as_str)
        .ok_or(Grund::EinheitOhneKlasse)
}

/// D5 as a position in `klassen`; `None` for a class that is missing or unknown (D4).
fn wirksamer_rang(v: &Vorgabe, einheit: &Einheit<'_>) -> Option<usize> {
    einheit.klasse.and_then(|k| v.rang(k))
}

/// The rules D2 to D11 in table order; `wirksam` is the effective class, `None` for a class that is missing or unknown.
fn pruefen(
    v: &Vorgabe,
    wirksam: Option<usize>,
    route: Option<&str>,
    kunde: Option<&str>,
    empfaenger: &[Modellbezug<'_>],
) -> Grund {
    let route = match route {
        None | Some("") => return Grund::RouteFehlt,
        Some(r) => r,
    };
    let Some(eintrag) = v.routen.iter().find(|r| r.schluessel == route) else {
        return Grund::RouteOhneKlasse;
    };
    let Some(routenrang) = eintrag.klasse.as_deref().and_then(|k| v.rang(k)) else {
        return Grund::RouteOhneKlasse;
    };
    let Some(wirksam) = wirksam else {
        return Grund::EinheitOhneKlasse;
    };
    if wirksam > routenrang {
        return Grund::KlasseUeberRoute;
    }
    if v.strenge.contains(&wirksam) && routenrang != wirksam {
        return Grund::KlasseNurEigeneRoute;
    }
    let alle_sehen = !empfaenger.is_empty()
        && empfaenger
            .iter()
            .all(|m| modell_sieht(v, eintrag.art, *m, wirksam));
    if !alle_sehen {
        return Grund::KlasseNichtFuerModell;
    }
    let Some(kunde) = kunde else {
        return if wirksam == v.hoechste() {
            Grund::KundeFehlt
        } else {
            Grund::Frei
        };
    };
    if let Some(g) = kunde_pruefen(v, route, kunde) {
        return g;
    }
    if eintrag.art == Art::Cloud && !a50_freigabe(v, route, kunde) {
        return Grund::KundendatenAnCloud;
    }
    Grund::Frei
}

/// The rules D8 to D10 for a unit of `kunde` on `route`, whatever its class; `None` if none applies.
fn kunde_pruefen(v: &Vorgabe, route: &str, kunde: &str) -> Option<Grund> {
    let Some(k) = v.kunden.iter().find(|k| k.schluessel == kunde) else {
        return Some(Grund::KundeOhneEintrag);
    };
    if k.verboten.iter().any(|r| r == route) {
        return Some(Grund::RouteFuerKundeVerboten);
    }
    if !k.erlaubt.iter().any(|r| r == route) {
        return Some(Grund::RouteFuerKundeNichtErlaubt);
    }
    None
}

/// True if a release of contract 3 exists for exactly this route and customer (D11).
fn a50_freigabe(v: &Vorgabe, route: &str, kunde: &str) -> bool {
    v.freigaben
        .iter()
        .any(|f| f.route == route && f.kunde == kunde)
}

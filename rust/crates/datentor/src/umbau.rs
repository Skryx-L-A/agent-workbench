//! The rebuild mode (addendum A158 of the contract `rust/spec/datentor/VERTRAG.md`): a unit above the class of the model is
//! rebuilt before the output instead of blocked. The option is off by default; with the option off [`darf_umbau`] gives
//! exactly the answer of [`darf_modell`].
//!
//! The gate stays a pure library. It decides only: allowed, not allowed, or rebuild, and by whom. A rebuild is never a
//! release: the original never leaves, [`UmbauAntwort::darf`] stays `false`, and the code is `umbauen`, never `frei`. A
//! rebuilder is never the target model and never a model that may not see the original itself. Without an admissible
//! rebuilder the answer is "not allowed" with the code `umbau-ohne-umbauer` (no silent pass).
//!
//! The first rebuilder works by rules only, without a model ([`Umbauer::Regeln`]): it hands the model the fixed text
//! [`REGELTEXT`], which holds no byte of the unit, so no marker of the original can reach the model.

use crate::{
    Antwort, Einheit, Grund, Modellbezug, Rolle, Vorgabe, darf_modell, ist_modell, ist_schluessel,
};

/// The most rebuilders of one view.
pub const UMBAUER_MAX: usize = 8;

/// The fixed text the rule rebuilder hands the model instead of the unit. It does not depend on the unit.
pub const REGELTEXT: &str = "[Einheit umgebaut: Der Inhalt liegt über der Klasse dieses Modells. Inhalt, Titel, Pfad, Klasse und Kunde sind entfernt.]";

/// The limit of the rule rebuilder, shown to the person next to the option and at the count of rebuilt units.
pub const GRENZE_REGELN: &str = "Umbau nach Regeln: Das Modell erfährt nur, dass eine Einheit getroffen wurde. Inhalt, Titel, Pfad, Klasse und Kunde der Einheit sieht es nicht.";

/// The limit of a model rebuilder, shown like [`GRENZE_REGELN`].
pub const GRENZE_MODELL: &str = "Umbau durch ein Modell: Ein anderes Modell, das die Einheit sehen darf, schreibt eine Fassung für die Klasse des Zielmodells. Dass diese Fassung nichts aus dem Original verrät, ist nicht gemessen.";

/// Who rebuilds a unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Umbauer {
    /// The rule rebuilder without a model: the fixed text [`REGELTEXT`].
    Regeln,
    /// A model on a route of the settings. The library does not run it; the caller does, or delivers nothing.
    Modell {
        /// The key of the route of the rebuilding model.
        route: String,
        /// The key of the provider of the rebuilding model.
        anbieter: String,
        /// The name of the rebuilding model.
        modell: String,
    },
}

impl Umbauer {
    /// The code of the rebuilder for the log line: `regeln` or `modell`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Regeln => "regeln",
            Self::Modell { .. } => "modell",
        }
    }

    /// The limit of the rebuilder as a fixed text for the display.
    #[must_use]
    pub fn grenze(&self) -> &'static str {
        match self {
            Self::Regeln => GRENZE_REGELN,
            Self::Modell { .. } => GRENZE_MODELL,
        }
    }
}

/// The first violation found by [`Umbau::neu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UmbauFehler {
    /// More than [`UMBAUER_MAX`] rebuilders.
    ZuViele,
    /// The same rebuilder twice.
    Doppelt,
    /// A model rebuilder names a route that is not in the settings.
    RouteUnbekannt(String),
    /// A provider key does not have the key form.
    SchluesselForm(String),
    /// A model name breaks the name rule of contract 1.
    ModellForm(String),
}

impl std::fmt::Display for UmbauFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZuViele => write!(f, "more than {UMBAUER_MAX} rebuilders"),
            Self::Doppelt => write!(f, "a rebuilder occurs twice"),
            Self::RouteUnbekannt(s) => write!(f, "rebuilder names the unknown route {s:?}"),
            Self::SchluesselForm(s) => write!(f, "key {s:?} does not have the key form"),
            Self::ModellForm(s) => write!(f, "model {s:?} breaks the name rule"),
        }
    }
}

impl std::error::Error for UmbauFehler {}

/// The view of the gate on the option of the rebuild mode: on or off, and the rebuilders in the order of preference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Umbau {
    an: bool,
    umbauer: Vec<Umbauer>,
}

impl Default for Umbau {
    fn default() -> Self {
        Self::aus()
    }
}

impl Umbau {
    /// The default: the option is off; the list holds the rule rebuilder.
    #[must_use]
    pub fn aus() -> Self {
        Self {
            an: false,
            umbauer: vec![Umbauer::Regeln],
        }
    }

    /// Builds the view and checks it; the error names the first violation. The list is checked also with the option
    /// off (fail closed, as the model zones).
    ///
    /// # Errors
    ///
    /// Returns the first violation: more than [`UMBAUER_MAX`] rebuilders, a rebuilder twice, or a model rebuilder with an
    /// unknown route, a provider key of the wrong form or a model name against the rule.
    pub fn neu(v: &Vorgabe, an: bool, umbauer: Vec<Umbauer>) -> Result<Self, UmbauFehler> {
        if umbauer.len() > UMBAUER_MAX {
            return Err(UmbauFehler::ZuViele);
        }
        for (i, u) in umbauer.iter().enumerate() {
            if umbauer[..i].contains(u) {
                return Err(UmbauFehler::Doppelt);
            }
            if let Umbauer::Modell {
                route,
                anbieter,
                modell,
            } = u
            {
                if !v.routen.iter().any(|r| r.schluessel == *route) {
                    return Err(UmbauFehler::RouteUnbekannt(route.clone()));
                }
                if !ist_schluessel(anbieter) {
                    return Err(UmbauFehler::SchluesselForm(anbieter.clone()));
                }
                if !ist_modell(modell) {
                    return Err(UmbauFehler::ModellForm(modell.clone()));
                }
            }
        }
        Ok(Self { an, umbauer })
    }

    /// True if the option is on.
    #[must_use]
    pub fn an(&self) -> bool {
        self.an
    }

    /// The rebuilders in the order of preference.
    #[must_use]
    pub fn umbauer(&self) -> &[Umbauer] {
        &self.umbauer
    }
}

/// The reason of an [`UmbauAntwort`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UmbauGrund {
    /// A reason of contract 3; `Tor(Grund::Frei)` means allowed.
    Tor(Grund),
    /// U1: the unit is rebuilt; only the rebuilt version goes to the model.
    Umbauen,
    /// U2: the unit would be rebuilt, but no rebuilder is admissible; nothing goes out.
    OhneUmbauer,
}

impl UmbauGrund {
    /// The code of the reason, in key form.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Tor(g) => g.code(),
            Self::Umbauen => "umbauen",
            Self::OhneUmbauer => "umbau-ohne-umbauer",
        }
    }
}

/// The order of a rebuild: who rebuilds and for which class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auftrag {
    /// The chosen rebuilder, the first admissible one of the list.
    pub umbauer: Umbauer,
    /// The class of the rebuilt version as a key of `klassen`; it lies below the effective class of the unit.
    pub zielklasse: String,
}

/// The answer of [`darf_umbau`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UmbauAntwort {
    /// The reason; `UmbauGrund::Tor(Grund::Frei)` means allowed.
    pub grund: UmbauGrund,
    /// The effective class of the unit (rule D5), as in [`Antwort`].
    pub klasse: Option<String>,
    /// The reason of contract 3 that led to the rebuild (D6 or D16); `None` unless the reason is `Umbauen` or
    /// `OhneUmbauer`.
    pub anlass: Option<Grund>,
    /// The order; `Some` exactly if the reason is `Umbauen`.
    pub auftrag: Option<Auftrag>,
}

impl UmbauAntwort {
    /// True exactly if the reason is `frei`. A rebuild is never a release, so this is `false` for `Umbauen`.
    #[must_use]
    pub fn darf(&self) -> bool {
        self.grund == UmbauGrund::Tor(Grund::Frei)
    }

    /// True exactly if the reason is `Umbauen`.
    #[must_use]
    pub fn umbauen(&self) -> bool {
        self.grund == UmbauGrund::Umbauen
    }

    /// The fixed message of the reason; `{route}` is the route as it was passed. It never names content, title, path,
    /// customer or model.
    #[must_use]
    pub fn meldung(&self, route: Option<&str>) -> String {
        let r = route.unwrap_or_default();
        match self.grund {
            UmbauGrund::Tor(g) => Antwort {
                grund: g,
                klasse: None,
            }
            .meldung(route),
            UmbauGrund::Umbauen => format!("Einheit wird für Route {r} umgebaut"),
            UmbauGrund::OhneUmbauer => format!("Kein Umbauer für die Einheit auf Route {r}"),
        }
    }
}

/// One question to the gate: route, customer and recipients, as for [`darf_modell`].
#[derive(Clone, Copy)]
struct Frage<'a> {
    route: Option<&'a str>,
    kunde: Option<&'a str>,
    empfaenger: &'a [Modellbezug<'a>],
}

/// [`darf_modell`] with the rebuild mode (addendum A158). With the option off, or for any reason other than D6
/// `klasse-ueber-route` and D16 `klasse-nicht-fuer-modell`, the answer is that of [`darf_modell`]. Otherwise the first
/// admissible rebuilder of the list gives `Umbauen` with the order, and without one the answer is `OhneUmbauer`. The
/// function is pure and never panics.
#[must_use]
pub fn darf_umbau(
    v: &Vorgabe,
    u: &Umbau,
    einheit: &Einheit<'_>,
    route: Option<&str>,
    kunde: Option<&str>,
    empfaenger: &[Modellbezug<'_>],
) -> UmbauAntwort {
    let a = darf_modell(v, einheit, route, kunde, empfaenger);
    let tor = |a: Antwort| UmbauAntwort {
        grund: UmbauGrund::Tor(a.grund),
        klasse: a.klasse,
        anlass: None,
        auftrag: None,
    };
    if !u.an
        || !matches!(
            a.grund,
            Grund::KlasseUeberRoute | Grund::KlasseNichtFuerModell
        )
    {
        return tor(a);
    }
    let Some(wirksam) = a.klasse.as_deref().and_then(|k| v.rang(k)) else {
        return tor(a);
    };
    let frage = Frage {
        route,
        kunde,
        empfaenger,
    };
    let auftrag = u
        .umbauer
        .iter()
        .find_map(|x| auftrag_fuer(v, x, einheit, frage, wirksam));
    UmbauAntwort {
        grund: if auftrag.is_some() {
            UmbauGrund::Umbauen
        } else {
            UmbauGrund::OhneUmbauer
        },
        klasse: a.klasse,
        anlass: Some(a.grund),
        auftrag,
    }
}

/// The order for `umbauer`, or `None` if it is not admissible for this question. The rebuilt version has no customer and
/// the target class; it must be allowed for the route and every recipient of the question.
fn auftrag_fuer(
    v: &Vorgabe,
    umbauer: &Umbauer,
    einheit: &Einheit<'_>,
    frage: Frage<'_>,
    wirksam: usize,
) -> Option<Auftrag> {
    let ziel = match umbauer {
        // mutants: regel_rang_null
        Umbauer::Regeln => (0 < wirksam && erlaubt_als(v, frage, 0)).then_some(0)?,
        Umbauer::Modell {
            route,
            anbieter,
            modell,
        } => {
            let bezug = Modellbezug {
                anbieter: Some(anbieter.as_str()),
                modell: Some(modell.as_str()),
                rolle: Rolle::Arbeitet,
            };
            if !frage
                .empfaenger
                .iter()
                .all(|e| sicher_anders(e, anbieter, modell))
            {
                return None;
            }
            if !darf_modell(v, einheit, Some(route.as_str()), frage.kunde, &[bezug]).darf() {
                return None;
            }
            (0..wirksam).rev().find(|p| erlaubt_als(v, frage, *p))?
        }
    };
    Some(Auftrag {
        umbauer: umbauer.clone(),
        zielklasse: v.klassen.get(ziel)?.clone(),
    })
}

/// True if a unit of the class at position `rang` without a customer may go to the route and every recipient.
fn erlaubt_als(v: &Vorgabe, frage: Frage<'_>, rang: usize) -> bool {
    let Some(klasse) = v.klassen.get(rang) else {
        return false;
    };
    let einheit = Einheit {
        klasse: Some(klasse.as_str()),
    };
    darf_modell(v, &einheit, frage.route, None, frage.empfaenger).darf()
}

/// True if the recipient is surely not the model `anbieter`/`modell`: it names both, and one of them differs byte for
/// byte. A recipient without provider or model could be any model, so it is never surely another one.
fn sicher_anders(e: &Modellbezug<'_>, anbieter: &str, modell: &str) -> bool {
    match (
        e.anbieter.filter(|a| !a.is_empty()),
        e.modell.filter(|m| !m.is_empty()),
    ) {
        (Some(a), Some(m)) => a != anbieter || m != modell,
        _ => false,
    }
}

/// The rebuilt version of `original` after `auftrag`, the text that goes to the model instead of the unit. The rule
/// rebuilder gives [`REGELTEXT`], which does not depend on `original`. A model rebuilder gives `None`: the library does not
/// run models; the caller runs it, or delivers nothing.
#[must_use]
pub fn umbauen(auftrag: &Auftrag, _original: &str) -> Option<String> {
    match auftrag.umbauer {
        Umbauer::Regeln => Some(REGELTEXT.to_owned()),
        Umbauer::Modell { .. } => None,
    }
}

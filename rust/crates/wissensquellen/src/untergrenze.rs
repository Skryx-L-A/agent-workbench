//! The lower limit of the data class per kind and per location (rule Q14, section 4.5).
//!
//! The admins set the limits; the contract takes them as an input and not from the source file of the person. A limit raises
//! the data class of a piece and never lowers it. It lifts no rule of a customer and sets no customer. If a limit of the kind
//! and a limit of the location both apply, the higher one counts.
//!
//! The person writes the location, so its spelling must not decide whether a limit applies:
//!
//! - A URL has one spelling ([`crate::form::url_teile`]); any other is refused, in the source file and in the limits.
//! - Many servers do not tell upper from lower case, so the paths of a URL and of a document store are folded for this comparison.
//!   That only adds limits. When limits differ only in the case of their location, the highest one counts.
//! - A local path of a git source that the limits do not name exactly may be a clone of any protected repository. The strictest of
//!   all limits of git locations applies. The remote of the clone is not asked, the person can change it.
//! - A document store is compared as one path of `server`, `wurzel` and the path of the piece. A limit covers everything below its
//!   location, also when the source is signed up above it.

use std::collections::{BTreeMap, BTreeSet};

use notiz_kern::text::exclusion_key;
use serde_json::Value;
use uebergang::klassen::Klassen;

use crate::form::{absolut_form, deckt, schluessel_form, url_form, url_teile};
use crate::quellen::{Art, Quelle, Zugang, ablage_ort, ort_kennung, pfad_verbinden};

/// Why the limits are refused: the stage delivers nothing then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// An unknown kind or access, a missing key, a location that has not the form of its access, or one that stands twice.
    Form,
    /// A data class is not in `klassen` of the settings.
    DatenklasseUnbekannt,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "untergrenze-form",
            Self::DatenklasseUnbekannt => "untergrenze-datenklasse-unbekannt",
        }
    }
}

/// The limit of one location.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ortsgrenze {
    zugang: Zugang,
    ort: String,
    klasse: String,
}

/// The checked limits: data class per code of a kind, and the limits of the locations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Inhalt {
    arten: BTreeMap<String, String>,
    orte: Vec<Ortsgrenze>,
}

/// A URL for the comparison with a limit: scheme, host and port, and the folded path without `.git` at its end.
fn gefaltet(url: &str) -> Option<(String, String)> {
    let (kopf, pfad) = url_teile(url)?;
    let pfad = exclusion_key(&pfad);
    let pfad = pfad.strip_suffix(".git").unwrap_or(&pfad);
    Some((kopf, pfad.trim_end_matches('/').to_owned()))
}

impl Ortsgrenze {
    /// Whether the limit names the location of a source that is no local path and no document store.
    fn nennt(&self, q: &Quelle) -> bool {
        match self.zugang {
            Zugang::Mcp => self.ort == q.ort_feld("server"),
            Zugang::Git => {
                gefaltet(&self.ort).is_some_and(|o| Some(o) == gefaltet(q.ort_feld("repo")))
            }
            Zugang::Index | Zugang::Versionsverwaltung => {
                gefaltet(&self.ort).is_some_and(|o| Some(o) == gefaltet(q.ort_feld("server")))
            }
        }
    }

    /// Whether the limit covers a piece of a document store: its location lies at or above the piece. Without a path of a piece
    /// the whole source is meant, and a location below it counts too. A place that cannot be compared counts as covered.
    fn deckt_ablage(&self, q: &Quelle, pfad: Option<&str>) -> bool {
        let (Some((kopf, oben)), Some((q_kopf, wurzel))) = (
            ablage_ort(&self.ort, ""),
            ablage_ort(q.ort_feld("server"), q.ort_feld("wurzel")),
        ) else {
            return true;
        };
        let (oben, voll) = (exclusion_key(&oben), exclusion_key(&wurzel));
        kopf == q_kopf
            && match pfad {
                Some(p) => deckt(&oben, &exclusion_key(&pfad_verbinden(&wurzel, p))),
                None => deckt(&oben, &voll) || deckt(&voll, &oben),
            }
    }
}

impl Inhalt {
    /// The limits of the locations that apply to a piece of a source.
    fn orte_fuer(&self, q: &Quelle, pfad: Option<&str>) -> Vec<&Ortsgrenze> {
        let zugang = q.art.zugang();
        let gleiche: Vec<&Ortsgrenze> = self.orte.iter().filter(|o| o.zugang == zugang).collect();
        if zugang == Zugang::Versionsverwaltung {
            return gleiche
                .into_iter()
                .filter(|o| o.deckt_ablage(q, pfad))
                .collect();
        }
        let repo = q.ort_feld("repo");
        if zugang == Zugang::Git && repo.starts_with('/') {
            // `/a/x` and `/a/x.git` are two folders, so only a `/` at the end is no difference here. The case counts: a
            // named path can have a lower limit than the strictest one.
            let genau = |t: &str| t.trim_end_matches('/').to_owned();
            return match gleiche.iter().find(|o| genau(&o.ort) == genau(repo)) {
                Some(o) => vec![*o],
                None => gleiche,
            };
        }
        gleiche.into_iter().filter(|o| o.nennt(q)).collect()
    }
}

/// The limits of the admins, or the reason why they were refused. Without limits, none applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untergrenzen {
    stand: Result<Inhalt, Grund>,
}

impl Default for Untergrenzen {
    fn default() -> Self {
        Self::keine()
    }
}

impl Untergrenzen {
    /// No limit applies.
    #[must_use]
    pub fn keine() -> Self {
        Self {
            stand: Ok(Inhalt::default()),
        }
    }

    /// The limits of a JSON value; `None` is no limit. A wrong form is kept and shows when a piece is graded.
    #[must_use]
    pub fn aus_json(wert: Option<&Value>, klassen: &Klassen) -> Self {
        match wert {
            None | Some(Value::Null) => Self::keine(),
            Some(w) => Self {
                stand: lesen(w, klassen),
            },
        }
    }

    /// The reason why the limits are refused, if they are.
    ///
    /// # Errors
    ///
    /// The [`Grund`] of the refusal.
    pub fn pruefen(&self) -> Result<(), Grund> {
        match &self.stand {
            Ok(_) => Ok(()),
            Err(g) => Err(*g),
        }
    }

    /// Lifts the data class to the limit of the kind or of the location of the piece; the highest one counts. `pfad` is the path
    /// of the piece in the source (kinds with paths). Returns the new class when it was lifted, else `None`. The customer is not
    /// touched. Refused limits lift to the highest class: a caller that did not ask [`Untergrenzen::pruefen`] first never gets a
    /// class without the limits.
    #[must_use]
    pub fn anheben(
        &self,
        klassen: &Klassen,
        q: &Quelle,
        pfad: Option<&str>,
        klasse: &str,
    ) -> Option<String> {
        let hoch = match &self.stand {
            Err(_) => klassen.hoechste(),
            Ok(inhalt) => inhalt
                .arten
                .get(q.art.code())
                .into_iter()
                .chain(inhalt.orte_fuer(q, pfad).into_iter().map(|o| &o.klasse))
                .max_by_key(|k| klassen.rang_streng(k))?
                .as_str(),
        };
        (klassen.rang_streng(hoch) > klassen.rang_streng(klasse)).then(|| hoch.to_owned())
    }
}

/// Whether a location of the limits has the form that a source with this access has (section 4.2); a document store is named by
/// one URL. Another spelling would never meet a source.
fn ort_gut(zugang: Zugang, ort: &str) -> bool {
    match zugang {
        Zugang::Git => url_form(ort) || absolut_form(ort),
        Zugang::Mcp => schluessel_form(ort),
        Zugang::Versionsverwaltung | Zugang::Index => url_form(ort),
    }
}

/// The identity of a location of the limits, for a location that stands twice.
fn kennung(zugang: Zugang, ort: &str) -> String {
    match ablage_ort(ort, "") {
        Some((kopf, pfad)) if zugang == Zugang::Versionsverwaltung => format!("vv {kopf}/{pfad}"),
        _ => ort_kennung(zugang, ort),
    }
}

fn lesen(wert: &Value, klassen: &Klassen) -> Result<Inhalt, Grund> {
    let Value::Object(o) = wert else {
        return Err(Grund::Form);
    };
    if !o.keys().all(|k| matches!(k.as_str(), "arten" | "orte")) {
        return Err(Grund::Form);
    }
    let leer_arten = serde_json::Map::new();
    let arten = match o.get("arten") {
        None => &leer_arten,
        Some(Value::Object(a)) => a,
        Some(_) => return Err(Grund::Form),
    };
    let orte: &[Value] = match o.get("orte") {
        None => &[],
        Some(Value::Array(l)) => l,
        Some(_) => return Err(Grund::Form),
    };
    let bekannt = |k: &str| klassen.rang(k).is_some();
    let mut inhalt = Inhalt::default();
    let mut gesehen = BTreeSet::new();
    for (art, k) in arten {
        if Art::aus_code(art).is_none() {
            return Err(Grund::Form);
        }
        match k.as_str() {
            Some(k) if bekannt(k) => inhalt.arten.insert(art.clone(), k.to_owned()),
            _ => return Err(Grund::DatenklasseUnbekannt),
        };
    }
    for e in orte {
        let Value::Object(e) = e else {
            return Err(Grund::Form);
        };
        if e.len() != 3
            || !["zugang", "ort", "datenklasse"]
                .iter()
                .all(|f| e.contains_key(*f))
        {
            return Err(Grund::Form);
        }
        let zugang = e
            .get("zugang")
            .and_then(Value::as_str)
            .and_then(Zugang::aus_code)
            .ok_or(Grund::Form)?;
        let (Some(ort), Some(klasse)) = (
            e.get("ort").and_then(Value::as_str),
            e.get("datenklasse").and_then(Value::as_str),
        ) else {
            return Err(Grund::Form);
        };
        if !ort_gut(zugang, ort) {
            return Err(Grund::Form);
        }
        if !bekannt(klasse) {
            return Err(Grund::DatenklasseUnbekannt);
        }
        if !gesehen.insert(kennung(zugang, ort)) {
            return Err(Grund::Form);
        }
        inhalt.orte.push(Ortsgrenze {
            zugang,
            ort: ort.to_owned(),
            klasse: klasse.to_owned(),
        });
    }
    Ok(inhalt)
}

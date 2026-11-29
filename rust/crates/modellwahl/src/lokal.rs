//! The list of `pi` and `opencode` (contract `modellwahl`, section 3): the reader measures the local server of the route
//! itself, read only, `GET <ziel>/models` (the form of `OpenAI`, `data[].id`) for the names and, after a usable first answer,
//! `GET /api/tags` at the same host and port (the form of `Ollama`, `models[].name` and `models[].capabilities`) for the
//! capabilities. Each call has [`FRIST`]. The list stays in memory; there is no file.

use std::time::Duration;

use einstellungen::json::{Wert, feld};

use crate::{
    ANBIETER_LOKAL, Eintrag, Liste, MODELLE_MAX, QUELLE_TAGS, QUELLE_V1, Stand, Verfuegbar,
    name_gilt,
};

/// The time limit of one call.
pub const FRIST: Duration = Duration::from_secs(2);
/// The path of the capabilities at the host and port of the target.
pub const PFAD_TAGS: &str = "/api/tags";

/// A harness that reads the local server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lokal {
    /// `pi`.
    Pi,
    /// `opencode`.
    Opencode,
}

impl Lokal {
    /// The harness of `name`, `None` for a harness without a local source.
    #[must_use]
    pub fn aus(name: &str) -> Option<Lokal> {
        match name {
            "pi" => Some(Lokal::Pi),
            "opencode" => Some(Lokal::Opencode),
            _ => None,
        }
    }

    /// The name of the harness.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Lokal::Pi => "pi",
            Lokal::Opencode => "opencode",
        }
    }

    /// The efforts of a model with `thinking` (pi 1.7.0 with `"reasoning": true`, opencode 2.3.2: section 3).
    fn denken(self) -> &'static [&'static str] {
        match self {
            Lokal::Pi => &["off", "minimal", "low", "medium", "high"],
            Lokal::Opencode => &["low", "medium", "high"],
        }
    }

    /// The efforts of a model without `thinking`.
    fn ohne_denken(self) -> &'static [&'static str] {
        match self {
            Lokal::Pi => &["off"],
            Lokal::Opencode => &[],
        }
    }
}

/// One call as the reader saw it.
#[derive(Debug, Clone, PartialEq)]
pub enum Abruf {
    /// No answer: no connection, no time left, or no status line.
    NichtErreichbar,
    /// An answer with its status; `koerper` is the body when it was complete and strict JSON, else `None`.
    Antwort {
        /// The HTTP status.
        status: u16,
        /// The body as JSON.
        koerper: Option<Wert>,
    },
}

impl Abruf {
    /// The fields of a body with status 200 that is an object, else `None`.
    fn objekt(&self) -> Option<&[(String, Wert)]> {
        match self {
            Abruf::Antwort {
                status: 200,
                koerper: Some(Wert::Objekt(f)),
            } => Some(f),
            _ => None,
        }
    }
}

/// The list of `harness` from the two answers, measured at `gemessen_ms` (section 3, "Abbildung"). The first answer
/// decides: not reachable is `quelle_nicht_erreichbar`; a status other than 200 or a body without the list `data` is
/// `antwort_ungueltig`. A failed second answer leaves the first valid (source `lokal-v1-models`).
#[must_use]
pub fn liste(harness: Lokal, v1: &Abruf, tags: Option<&Abruf>, gemessen_ms: i64) -> Liste {
    let h = harness.name();
    if *v1 == Abruf::NichtErreichbar {
        return Liste::leer(h, QUELLE_V1, "quelle_nicht_erreichbar", Some(gemessen_ms));
    }
    let Some(Wert::Liste(daten)) = v1.objekt().and_then(|f| feld(f, "data")) else {
        return Liste::leer(h, QUELLE_V1, "antwort_ungueltig", Some(gemessen_ms));
    };
    let faehig = tags.and_then(faehigkeiten);
    let mut modelle: Vec<Eintrag> = Vec::new();
    let (mut verworfen, mut abgeschnitten) = (0_u64, false);
    for e in daten {
        let name = match e {
            Wert::Objekt(f) => match feld(f, "id") {
                Some(Wert::Text(t)) => Some(t),
                _ => None,
            },
            _ => None,
        };
        let Some(name) = name.filter(|n| name_gilt(n) && !modelle.iter().any(|m| &m.modell == *n))
        else {
            verworfen += 1;
            continue;
        };
        if modelle.len() == MODELLE_MAX {
            abgeschnitten = true;
            break;
        }
        let caps = faehig.as_ref().and_then(|f| {
            // the last entry of a name counts, as in a JSON object read by name
            f.iter().rev().find(|(n, _)| *n == name).map(|(_, c)| *c)
        });
        let (verfuegbar, grund, efforts) = match caps {
            None => (Verfuegbar::Ja, None, None),
            Some(c) => {
                let hat = |w: &str| c.iter().any(|x| matches!(x, Wert::Text(t) if t == w));
                let (v, g) = if hat("completion") {
                    (Verfuegbar::Ja, None)
                } else {
                    (Verfuegbar::Nein, Some("kein_chat"))
                };
                let ef = if hat("thinking") {
                    harness.denken()
                } else {
                    harness.ohne_denken()
                };
                (v, g, Some(ef.to_vec()))
            }
        };
        modelle.push(Eintrag {
            modell: name.clone(),
            verfuegbar,
            grund,
            efforts,
        });
    }
    Liste {
        harness: h,
        anbieter: ANBIETER_LOKAL.to_owned(),
        quelle: if faehig.is_some() {
            QUELLE_TAGS
        } else {
            QUELLE_V1
        },
        stand: Stand::Gemessen,
        grund: None,
        gemessen_ms: Some(gemessen_ms),
        verworfen,
        abgeschnitten,
        modelle,
    }
}

/// The capabilities of a usable answer of `GET /api/tags`: each entry with a text `name` and a list `capabilities`.
fn faehigkeiten(tags: &Abruf) -> Option<Vec<(&String, &[Wert])>> {
    let Some(Wert::Liste(modelle)) = tags.objekt().and_then(|f| feld(f, "models")) else {
        return None;
    };
    Some(
        modelle
            .iter()
            .filter_map(|m| {
                let Wert::Objekt(f) = m else {
                    return None;
                };
                match (feld(f, "name"), feld(f, "capabilities")) {
                    (Some(Wert::Text(n)), Some(Wert::Liste(c))) => Some((n, c.as_slice())),
                    _ => None,
                }
            })
            .collect(),
    )
}

/// Measures the local server at `ziel` for `harness` at `gemessen_ms`: `GET <ziel>/models` and, after a usable answer,
/// `GET /api/tags`, each within [`FRIST`], without a key and without a thread.
#[must_use]
pub fn messen(harness: Lokal, ziel: &einstellungen::Ziel, gemessen_ms: i64) -> Liste {
    messen_an(
        harness,
        ziel.schema() == einstellungen::Schema::Https,
        ziel.host(),
        ziel.port(),
        ziel.pfad(),
        gemessen_ms,
    )
}

/// [`messen`] with the parts of the target: TLS for `https`, `host`, `port` and the path of the base (ending in `/v1`).
#[must_use]
pub fn messen_an(
    harness: Lokal,
    tls: bool,
    host: &str,
    port: u16,
    pfad: &str,
    gemessen_ms: i64,
) -> Liste {
    let v1 = crate::http::holen(tls, host, port, &format!("{pfad}/models"), FRIST);
    let tags = v1
        .objekt()
        .is_some()
        .then(|| crate::http::holen(tls, host, port, PFAD_TAGS, FRIST));
    liste(harness, &v1, tags.as_ref(), gemessen_ms)
}

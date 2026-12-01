//! The list of `pi` and `opencode` (contract `modellwahl`, section 3): the reader measures the local server of the route
//! itself, read only, `GET <ziel>/models` (the form of `OpenAI`, `data[].id`) for the names and, after a usable first answer,
//! `GET /api/tags` at the same host and port (the form of `Ollama`, `models[].name` and `models[].capabilities`) for the
//! capabilities. Each call has [`FRIST`]. The list stays in memory; there is no file.
//!
//! A server that answers `GET <ziel>/models` without a key with 401 or 403 is asked exactly once more with the key of the
//! route (decision of the orchestrator, 29.11.2026): the file the model path reads, with its rule, in the head the model path
//! sets. The key goes only to `<ziel>/models`, never to `/api/tags` and never along a redirect.

use std::path::Path;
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
    /// The answer to the call with the key held the key (the leak lock of the model path); it counts as invalid.
    Gesperrt,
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
/// decides (`v1`, after 401 or 403 the answer to the call with the key, if there was one): not reachable is
/// `quelle_nicht_erreichbar`; 401 or 403 is `nicht_berechtigt` (decision of the orchestrator, 29.11.2026); another status
/// than 200, a body without the list `data` or an answer the leak lock stopped is `antwort_ungueltig`. A failed second
/// answer leaves the first valid (source `lokal-v1-models`).
#[must_use]
pub fn liste(harness: Lokal, v1: &Abruf, tags: Option<&Abruf>, gemessen_ms: i64) -> Liste {
    let h = harness.name();
    if *v1 == Abruf::NichtErreichbar {
        return Liste::leer(h, QUELLE_V1, "quelle_nicht_erreichbar", Some(gemessen_ms));
    }
    if matches!(v1, Abruf::Antwort { status, .. } if STATUS_SCHLUESSEL.contains(status)) {
        return Liste::leer(h, QUELLE_V1, "nicht_berechtigt", Some(gemessen_ms));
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

/// The statuses of a server that asks for a key; as the last answer they give `nicht_berechtigt`.
pub const STATUS_SCHLUESSEL: [u16; 2] = [401, 403];

/// Measures the local server at `ziel` for `harness` at `gemessen_ms`: `GET <ziel>/models` and, after a usable answer,
/// `GET /api/tags`, each within [`FRIST`], without a thread. `schluessel` is the key file of the route, read only when the
/// first answer is 401 or 403: under Unix for the user `uid`, under Windows by the rule of the model path without `uid`.
#[must_use]
pub fn messen(
    harness: Lokal,
    ziel: &einstellungen::Ziel,
    schluessel: Option<&Path>,
    uid: u32,
    gemessen_ms: i64,
) -> Liste {
    messen_an(
        harness,
        ziel.schema() == einstellungen::Schema::Https,
        ziel.host(),
        ziel.port(),
        ziel.pfad(),
        schluessel,
        uid,
        gemessen_ms,
    )
}

/// [`messen`] with the parts of the target: TLS for `https`, `host`, `port` and the path of the base (ending in `/v1`).
/// The name is resolved once; every call goes to these addresses. Only after 401 or 403 and only where a key may go
/// ([`crate::http::Ort::schluessel_erlaubt`]) the key file is read and `GET <ziel>/models` is asked once more with it.
/// The key is zeroed right after that call, before `GET /api/tags`. Without a key file, with a file that breaks the
/// rule, or with another answer than 200 the list stays `nicht_geprueft`: `nicht_berechtigt` if the last answer is 401
/// or 403. The rule of the file is the one of the model path on every system: under Unix the user `uid` owns it with mode
/// 0600, under Windows the open with the check of the owner and the list and the check against a redirection, and `uid`
/// is not used ([`crate::schluessel::lesen`]).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn messen_an(
    harness: Lokal,
    tls: bool,
    host: &str,
    port: u16,
    pfad: &str,
    schluessel: Option<&Path>,
    uid: u32,
    gemessen_ms: i64,
) -> Liste {
    messen_mit(
        harness,
        tls,
        host,
        port,
        pfad,
        || schluessel.and_then(|p| crate::schluessel::lesen(p, uid)),
        gemessen_ms,
    )
}

/// [`messen_an`] with the reader of the key given in: `lesen` is called at most once, only after 401 or 403 and only where a
/// key may go, and its `None` (no file, a file that breaks the rule) leaves the list `nicht_geprueft`. The key it gives is
/// zeroed right after the second call.
pub(crate) fn messen_mit(
    harness: Lokal,
    tls: bool,
    host: &str,
    port: u16,
    pfad: &str,
    lesen: impl FnOnce() -> Option<crate::schluessel::Geheim>,
    gemessen_ms: i64,
) -> Liste {
    let Some(ort) = crate::http::Ort::neu(tls, host, port) else {
        return liste(harness, &Abruf::NichtErreichbar, None, gemessen_ms);
    };
    let models = format!("{pfad}/models");
    let mut v1 = crate::http::holen(&ort, &models, FRIST, None);
    let verlangt =
        matches!(&v1, Abruf::Antwort { status, .. } if STATUS_SCHLUESSEL.contains(status));
    if verlangt
        && ort.schluessel_erlaubt()
        && let Some(k) = lesen()
    {
        v1 = crate::http::holen(&ort, &models, FRIST, Some(k.bytes()));
    }
    let tags = v1
        .objekt()
        .is_some()
        .then(|| crate::http::holen(&ort, PFAD_TAGS, FRIST, None));
    liste(harness, &v1, tags.as_ref(), gemessen_ms)
}

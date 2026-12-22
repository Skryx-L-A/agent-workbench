//! The reader of the model list (contract `rust/spec/modellwahl`, sections 1, 2 and 4; decision of the orchestrator
//! after the directive of the operator of 28.11.2026, recognising models), shared by "Lauf starten" (step 4b with
//! `--worker`, contract 1) and the core service (the fallback of a start by the human, contract `modellwahl`,
//! section 5).
//!
//! - [`lesen`] reads one list and checks the schema and the rules of section 1 and 2. A list that breaks either is
//!   invalid; whoever reads it treats it as `nicht_geprueft` (fail closed).
//! - [`datei::copilot_lesen`] reads the list the holder lays down for one target of `copilot`, with the reader rule (own
//!   folder 0700, no link; own regular file 0600); any other state is `None`, that is "nicht geprueft". [`liste_fuer`]
//!   takes the list of the target of the route (decision of the orchestrator, 29.11.2026). Under Windows the reader takes the
//!   list of its account below `%ProgramData%` with the rule of the reader of the holder contract, section 2.2a (`datei::copilot_lesen_windows`;
//!   decision of the orchestrator, 01.12.2026).
//! - [`lokal::messen`] measures the local server of a route for `pi` and `opencode` itself (section 3): `GET <ziel>/models`
//!   and `GET /api/tags`, each within 2 s, read only, no thread. The list stays in memory. After 401 or 403 it asks
//!   `GET <ziel>/models` once more with the key of the route ([`schluessel`], decision of the orchestrator, 29.11.2026).
//! - [`lage`] is the rule "waehlbar" of section 4 with the longest age of 24 h and a time from the future; [`entscheiden`]
//!   turns its result into the abort of a worker or the fallback of a start by the human (section 5).
//!
//! - [`wahl_der_werkbank`] is the choice of way (b) of section 5: the first entry of the list that is waehlbar, with a
//!   fixed model of the route only that one.
//!
//! - [`paar::pruefen`] is the rule for a pair of a working and an advising model with the fixed table of capabilities per
//!   harness ([`paar::TABELLE`]; section 10, addendum A199).
//!
//! - [`stufe::waehlen`] is the choice of a model inside a stage of the company, with the price as an option (section 12; A29, A87).
//! - [`freigabe::nur_freigegebene`] keeps only the models the admin released for the provider of the list (key `modellfreigabe`
//!   of the levels; section 13, addendum A196): [`lage`] and the fallback then apply to that list, so a model that is not
//!   released is not waehlbar. [`erkennung::entfallen`] names the models that are gone since the last measurement with the
//!   fixed note for the admin area, and [`erkennung::faellig`] is the rule of when the holder measures.
//!
//! Every fault of reading, measuring or checking ends in [`Lage::NichtGeprueft`]; no path leads to "waehlbar" without a
//! valid list that names the model. An entry whose name carries [`MODELL_AUTO`] as a part of its own ([`fuehrt_auto`])
//! is never waehlbar, also not as the fixed model of a route (section 4; decisions of the orchestrator, 29.11.2026):
//! `--model auto` lets the CLI call `POST /auto`, which hands it an `access_token`, and behind a name like
//! `gpt-5.6-luna-free-auto` a choice by the service is not ruled out.

use einstellungen::json::{Wert, feld};

pub mod datei;
pub mod endpunkt;
pub mod erkennung;
pub mod freigabe;
mod http;
pub mod lokal;
pub mod paar;
pub mod schluessel;
pub mod stufe;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_endpunkt;
#[cfg(test)]
mod tests_freigabe;
#[cfg(test)]
mod tests_paar;
#[cfg(test)]
mod tests_stufe;

/// The version of the list form.
pub const FASSUNG: i64 = 1;
/// The longest age of a list in ms (24 h, inclusive at the border; contract `modellwahl`, section 3).
pub const HOECHSTDAUER_MS: i64 = 86_400_000;
/// Most entries of a list.
pub const MODELLE_MAX: usize = 200;
/// Most bytes of a name (the form of `modell` in contract 1).
pub const NAME_MAX: usize = 128;
/// Longest part of a name between two separators.
pub const TEIL_MAX: usize = 19;
/// The separators of a name besides letters and digits.
pub const TRENNER: &[u8] = b"._:/@+-";
/// Starts of a name that make it token-like (any case).
pub const TOKEN_PRAEFIXE: [&str; 7] =
    ["gho_", "ghu_", "ghp_", "ghs_", "ghr_", "github_pat_", "sk-"];
/// Words that make a name token-like (any case, also as a part).
pub const WOERTER: [&str; 5] = ["token", "secret", "key", "session", "credential"];
/// The provider of the list of `copilot` (the target of the holder).
pub const ANBIETER_COPILOT: &str = "copilot";
/// The provider of `pi` and `opencode` (the local server of the route, contract 1).
pub const ANBIETER_LOKAL: &str = "wb-lokal";
/// The code of an invalid list.
pub const CODE_UNGUELTIG: &str = "modellwahl.liste_ungueltig";
/// The exit code of an abort at step 4b (`EX_UNAVAILABLE`).
pub const EXIT_ABBRUCH: u8 = 69;
/// The name that leaves the choice to the CLI (`--model auto`, `POST /auto`). No name that carries it as a part of its
/// own is waehlbar ([`fuehrt_auto`]).
pub const MODELL_AUTO: &str = "auto";

const ZEIT_MAX: i64 = 9_007_199_254_740_991;
const VERWORFEN_MAX: i64 = 1_000_000;
const SCHLUESSEL: [&str; 10] = [
    "fassung",
    "harness",
    "anbieter",
    "quelle",
    "stand",
    "grund",
    "gemessen_ms",
    "verworfen",
    "abgeschnitten",
    "modelle",
];
const SCHLUESSEL_EINTRAG: [&str; 4] = ["modell", "verfuegbar", "grund", "efforts"];
const HARNESSE: [&str; 3] = ["copilot", "pi", "opencode"];
const QUELLE_HALTER: &str = "halter-get-models";
/// The source of a local list from `GET <ziel>/models` alone.
pub(crate) const QUELLE_V1: &str = "lokal-v1-models";
/// The source of a local list with the capabilities of `GET /api/tags`.
pub(crate) const QUELLE_TAGS: &str = "lokal-api-tags";
const QUELLEN: [&str; 3] = [QUELLE_HALTER, QUELLE_V1, QUELLE_TAGS];
const GRUENDE_LISTE: [&str; 4] = [
    "keine_messung",
    "quelle_nicht_erreichbar",
    "antwort_ungueltig",
    "nicht_berechtigt",
];
const GRUENDE_EINTRAG: [&str; 6] = [
    "policy_fehlt",
    "policy_disabled",
    "policy_anderer",
    "picker_aus",
    "picker_fehlt",
    "kein_chat",
];
const EFFORT_WERTE: [&str; 8] = [
    "none", "off", "minimal", "low", "medium", "high", "xhigh", "max",
];
const WERTE_COPILOT: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
const WERTE_PI: [&str; 7] = ["off", "minimal", "low", "medium", "high", "xhigh", "max"];

/// The effort values of `harness` in their order (contract 2, "Werte je Harness"); empty for a harness without a list.
#[must_use]
pub fn werte(harness: &str) -> &'static [&'static str] {
    match harness {
        "copilot" | "opencode" => &WERTE_COPILOT,
        "pi" => &WERTE_PI,
        _ => &[],
    }
}

/// The neutral effort of `harness` (section 4): `none` for `copilot`, `off` for `pi`; `opencode` has none.
#[must_use]
pub fn neutraler_effort(harness: &str) -> Option<&'static str> {
    match harness {
        "copilot" => Some("none"),
        "pi" => Some("off"),
        _ => None,
    }
}

/// The provider of the list of `harness` in the pilot; `None` for a harness without a list.
#[must_use]
pub fn anbieter(harness: &str) -> Option<&'static str> {
    match harness {
        "copilot" => Some(ANBIETER_COPILOT),
        "pi" | "opencode" => Some(ANBIETER_LOKAL),
        _ => None,
    }
}

/// `true` if `name` passes the name rule of section 2: 1 to [`NAME_MAX`] bytes of `[A-Za-z0-9._:/@+-]`, no start of
/// [`TOKEN_PRAEFIXE`] and no word of [`WOERTER`] (any case), no part between two separators longer than [`TEIL_MAX`].
#[must_use]
pub fn name_gilt(name: &str) -> bool {
    let klein = name.to_ascii_lowercase();
    (1..=NAME_MAX).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || TRENNER.contains(&b))
        && !TOKEN_PRAEFIXE.iter().any(|p| klein.starts_with(p))
        && !WOERTER.iter().any(|w| klein.contains(w))
        && name
            .as_bytes()
            .split(|b| TRENNER.contains(b))
            .all(|t| t.len() <= TEIL_MAX)
}

/// Whether a list holds a usable measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// `gemessen`.
    Gemessen,
    /// `nicht_geprueft`.
    NichtGeprueft,
}

/// The result of the measurement for one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verfuegbar {
    /// `ja`.
    Ja,
    /// `nein`.
    Nein,
    /// `nicht_geprueft`.
    NichtGeprueft,
}

/// One entry of `modelle`. Every value except the name is a word of a fixed list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    pub(crate) modell: String,
    pub(crate) verfuegbar: Verfuegbar,
    pub(crate) grund: Option<&'static str>,
    pub(crate) efforts: Option<Vec<&'static str>>,
}

impl Eintrag {
    /// The name of the model.
    #[must_use]
    pub fn modell(&self) -> &str {
        &self.modell
    }

    /// The result of the measurement.
    #[must_use]
    pub fn verfuegbar(&self) -> Verfuegbar {
        self.verfuegbar
    }

    /// The reason, `None` exactly at [`Verfuegbar::Ja`].
    #[must_use]
    pub fn grund(&self) -> Option<&'static str> {
        self.grund
    }

    /// The measured efforts; `None` is "nicht geprueft", an empty list "no effort".
    #[must_use]
    pub fn efforts(&self) -> Option<&[&'static str]> {
        self.efforts.as_deref()
    }

    /// The model thinks: its efforts name more than `off` (contract 1, "Startform `pi` mit `reasoning`"). `false` for
    /// efforts that are not checked.
    #[must_use]
    pub fn denkt(&self) -> bool {
        self.efforts
            .as_ref()
            .is_some_and(|e| e.iter().any(|x| *x != "off"))
    }
}

/// A valid list of section 1. It exists only through [`lesen`] or a measurement, so every list is valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Liste {
    pub(crate) harness: &'static str,
    pub(crate) anbieter: String,
    pub(crate) quelle: &'static str,
    pub(crate) stand: Stand,
    pub(crate) grund: Option<&'static str>,
    pub(crate) gemessen_ms: Option<i64>,
    pub(crate) verworfen: u64,
    pub(crate) abgeschnitten: bool,
    pub(crate) modelle: Vec<Eintrag>,
}

impl Liste {
    /// The harness.
    #[must_use]
    pub fn harness(&self) -> &'static str {
        self.harness
    }

    /// The provider.
    #[must_use]
    pub fn anbieter(&self) -> &str {
        &self.anbieter
    }

    /// The source.
    #[must_use]
    pub fn quelle(&self) -> &'static str {
        self.quelle
    }

    /// The state.
    #[must_use]
    pub fn stand(&self) -> Stand {
        self.stand
    }

    /// The reason of a list `nicht_geprueft`.
    #[must_use]
    pub fn grund(&self) -> Option<&'static str> {
        self.grund
    }

    /// The time of the measurement in Unix ms.
    #[must_use]
    pub fn gemessen_ms(&self) -> Option<i64> {
        self.gemessen_ms
    }

    /// Names the name rule dropped, doubles included.
    #[must_use]
    pub fn verworfen(&self) -> u64 {
        self.verworfen
    }

    /// The source had more than 200 valid names.
    #[must_use]
    pub fn abgeschnitten(&self) -> bool {
        self.abgeschnitten
    }

    /// The entries in the order of the source.
    #[must_use]
    pub fn modelle(&self) -> &[Eintrag] {
        &self.modelle
    }

    /// The entry named exactly `modell` (byte for byte).
    #[must_use]
    pub fn eintrag(&self, modell: &str) -> Option<&Eintrag> {
        self.modelle.iter().find(|e| e.modell == modell)
    }

    /// A list `nicht_geprueft` with `grund` at `gemessen_ms`.
    pub(crate) fn leer(
        harness: &'static str,
        quelle: &'static str,
        grund: &'static str,
        gemessen_ms: Option<i64>,
    ) -> Liste {
        Liste {
            harness,
            anbieter: anbieter(harness).unwrap_or(ANBIETER_LOKAL).to_owned(),
            quelle,
            stand: Stand::NichtGeprueft,
            grund: Some(grund),
            gemessen_ms,
            verworfen: 0,
            abgeschnitten: false,
            modelle: Vec::new(),
        }
    }
}

/// The list breaks the schema or a rule of section 1 or 2 ([`CODE_UNGUELTIG`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ungueltig;

/// Reads one list from its bytes (strict JSON: no duplicate key, nothing after the value) and checks the schema and the
/// rules of sections 1 and 2.
///
/// # Errors
/// [`Ungueltig`] for every fault; the reader then treats the list as `nicht_geprueft`.
pub fn lesen(bytes: &[u8]) -> Result<Liste, Ungueltig> {
    let wert = einstellungen::json::lesen(bytes).map_err(|_| Ungueltig)?;
    aus_wert(&wert).ok_or(Ungueltig)
}

/// The list of a JSON value, `None` if it breaks the schema or a rule.
#[must_use]
pub fn aus_wert(wert: &Wert) -> Option<Liste> {
    let f = genau(wert, &SCHLUESSEL)?;
    if ganzzahl(feld(f, "fassung")?)? != FASSUNG {
        return None;
    }
    let harness = fest(feld(f, "harness")?, &HARNESSE)?;
    let Wert::Text(anbieter) = feld(f, "anbieter")? else {
        return None;
    };
    if !anbieter_gilt(anbieter) {
        return None;
    }
    let quelle = fest(feld(f, "quelle")?, &QUELLEN)?;
    let stand = match fest(feld(f, "stand")?, &["gemessen", "nicht_geprueft"])? {
        "gemessen" => Stand::Gemessen,
        _ => Stand::NichtGeprueft,
    };
    let grund = fest_oder_null(feld(f, "grund")?, &GRUENDE_LISTE)?;
    let gemessen_ms = match feld(f, "gemessen_ms")? {
        Wert::Null => None,
        w => Some(ganzzahl(w).filter(|n| (0..=ZEIT_MAX).contains(n))?),
    };
    let verworfen = ganzzahl(feld(f, "verworfen")?)
        .filter(|n| (0..=VERWORFEN_MAX).contains(n))
        .and_then(|n| u64::try_from(n).ok())?;
    let Wert::Bool(abgeschnitten) = feld(f, "abgeschnitten")? else {
        return None;
    };
    let Wert::Liste(roh) = feld(f, "modelle")? else {
        return None;
    };
    if roh.len() > MODELLE_MAX {
        return None;
    }
    let modelle = roh.iter().map(eintrag).collect::<Option<Vec<_>>>()?;
    let liste = Liste {
        harness,
        anbieter: anbieter.clone(),
        quelle,
        stand,
        grund,
        gemessen_ms,
        verworfen,
        abgeschnitten: *abgeschnitten,
        modelle,
    };
    regeln_gelten(&liste).then_some(liste)
}

/// The fields of an object with no key outside `namen`. A missing key ends the reading at its `feld`, and the reader
/// refuses a duplicate key, so together the object has exactly these keys.
fn genau<'a>(wert: &'a Wert, namen: &[&str]) -> Option<&'a [(String, Wert)]> {
    let Wert::Objekt(f) = wert else {
        return None;
    };
    f.iter()
        .all(|(k, _)| namen.contains(&k.as_str()))
        .then_some(f.as_slice())
}

fn ganzzahl(wert: &Wert) -> Option<i64> {
    match wert {
        Wert::Ganzzahl(t) => t.parse().ok(),
        _ => None,
    }
}

/// The word of `liste` the value names; only a text of the list counts.
fn fest(wert: &Wert, liste: &[&'static str]) -> Option<&'static str> {
    match wert {
        Wert::Text(t) => liste.iter().copied().find(|w| w == t),
        _ => None,
    }
}

/// `Some(None)` for `null`, `Some(Some(word))` for a word of `liste`, `None` otherwise (the value is invalid).
#[allow(clippy::option_option)]
fn fest_oder_null(wert: &Wert, liste: &[&'static str]) -> Option<Option<&'static str>> {
    match wert {
        Wert::Null => Some(None),
        w => fest(w, liste).map(Some),
    }
}

/// The pattern `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn anbieter_gilt(t: &str) -> bool {
    let b = t.as_bytes();
    (1..=64).contains(&b.len())
        && b.iter().enumerate().all(|(i, c)| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || (i > 0 && b"._-".contains(c))
        })
}

/// One entry of `modelle` after the schema; the name rule and the rest follow in [`regeln_gelten`].
fn eintrag(wert: &Wert) -> Option<Eintrag> {
    let f = genau(wert, &SCHLUESSEL_EINTRAG)?;
    let Wert::Text(modell) = feld(f, "modell")? else {
        return None;
    };
    let verfuegbar = match fest(feld(f, "verfuegbar")?, &["ja", "nein", "nicht_geprueft"])? {
        "ja" => Verfuegbar::Ja,
        "nein" => Verfuegbar::Nein,
        _ => Verfuegbar::NichtGeprueft,
    };
    let grund = fest_oder_null(feld(f, "grund")?, &GRUENDE_EINTRAG)?;
    let efforts = match feld(f, "efforts")? {
        Wert::Null => None,
        // no own limit of 7 entries (`maxItems`): the strict order over the at most 7 values of a harness in
        // `regeln_gelten` refuses every longer list
        Wert::Liste(l) => {
            let e = l
                .iter()
                .map(|x| fest(x, &EFFORT_WERTE))
                .collect::<Option<Vec<_>>>()?;
            Some(e)
        }
        _ => return None,
    };
    Some(Eintrag {
        modell: modell.clone(),
        verfuegbar,
        grund,
        efforts,
    })
}

/// The rules of section 1 beside the schema: the source fits the harness; `gemessen` has no reason and a time;
/// `nicht_geprueft` has a reason and no models, and a time exactly when the reason is not `keine_messung`; each name
/// passes the name rule once; the reason fits `verfuegbar` and the harness; the efforts are values of the harness in its
/// order, each once (strictly in the order, so also `uniqueItems` of the schema).
fn regeln_gelten(l: &Liste) -> bool {
    let quelle_passt = if l.harness == "copilot" {
        l.quelle == QUELLE_HALTER
    } else {
        l.quelle != QUELLE_HALTER
    };
    let stand_passt = match l.stand {
        Stand::Gemessen => l.grund.is_none() && l.gemessen_ms.is_some(),
        Stand::NichtGeprueft => {
            l.modelle.is_empty()
                && l.grund
                    .is_some_and(|g| (g == "keine_messung") == l.gemessen_ms.is_none())
        }
    };
    let werte = werte(l.harness);
    let eintraege_passen = l.modelle.iter().enumerate().all(|(i, e)| {
        name_gilt(&e.modell)
            && !l.modelle[..i].iter().any(|v| v.modell == e.modell)
            && grund_passt(l.harness, e.verfuegbar, e.grund)
            && e.efforts.as_ref().is_none_or(|ef| {
                let stellen: Option<Vec<usize>> = ef
                    .iter()
                    .map(|x| werte.iter().position(|w| w == x))
                    .collect();
                stellen.is_some_and(|s| s.windows(2).all(|p| p[0] < p[1]))
            })
    });
    quelle_passt && stand_passt && eintraege_passen
}

/// The table of reasons of section 1.
fn grund_passt(harness: &str, v: Verfuegbar, grund: Option<&str>) -> bool {
    let copilot = harness == "copilot";
    match (v, grund) {
        (Verfuegbar::Ja, g) => g.is_none(),
        (Verfuegbar::Nein, Some("policy_disabled" | "policy_anderer" | "picker_aus"))
        | (Verfuegbar::NichtGeprueft, Some("policy_fehlt" | "picker_fehlt")) => copilot,
        (Verfuegbar::Nein, Some("kein_chat")) => !copilot,
        _ => false,
    }
}

/// The result of the rule "waehlbar" (section 4), in the order of the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lage {
    /// 1: no list, an invalid one, `nicht_geprueft`, older than the longest age or from the future.
    NichtGeprueft,
    /// 2: no entry except one whose name carries [`MODELL_AUTO`] ([`fuehrt_auto`]) has `verfuegbar` `ja`.
    KeineWaehlbar,
    /// 3: no entry is named exactly like the model, it is not `ja`, or the model carries [`MODELL_AUTO`] ([`fuehrt_auto`]).
    ModellNichtWaehlbar,
    /// 4: the effort is set, not neutral and not among the efforts of the entry.
    EffortNichtWaehlbar,
    /// 5: the start is waehlbar.
    Waehlbar,
}

impl Lage {
    /// The code of "Lauf starten" for a worker (contract 1, step 4b): lage 1 `lauf.modellwahl_nicht_geprueft`, 2 and 3
    /// `lauf.modell_nicht_waehlbar`, 4 `lauf.effort_nicht_waehlbar`; `None` for [`Lage::Waehlbar`].
    #[must_use]
    pub fn worker_code(self) -> Option<&'static str> {
        match self {
            Lage::NichtGeprueft => Some("lauf.modellwahl_nicht_geprueft"),
            Lage::KeineWaehlbar | Lage::ModellNichtWaehlbar => Some("lauf.modell_nicht_waehlbar"),
            Lage::EffortNichtWaehlbar => Some("lauf.effort_nicht_waehlbar"),
            Lage::Waehlbar => None,
        }
    }

    /// The note of the fallback of a start by the human (section 5); `None` for [`Lage::Waehlbar`].
    #[must_use]
    pub fn hinweis(self) -> Option<&'static str> {
        match self {
            Lage::NichtGeprueft => Some("modellwahl.nicht_geprueft"),
            Lage::KeineWaehlbar => Some("modellwahl.keine_waehlbar"),
            Lage::ModellNichtWaehlbar => Some("modellwahl.modell_nicht_waehlbar"),
            Lage::EffortNichtWaehlbar => Some("modellwahl.effort_nicht_waehlbar"),
            Lage::Waehlbar => None,
        }
    }
}

/// The rule "waehlbar" (section 4) for a start with `harness`, `modell` (`None` without a model) and the effort passed on
/// (`None` without one) at `jetzt_ms`. `liste` is the list of the harness, `None` without one. The list must be of the
/// harness and of its provider, `gemessen`, and measured at most [`HOECHSTDAUER_MS`] before `jetzt_ms` and not after it.
#[must_use]
pub fn lage(
    liste: Option<&Liste>,
    harness: &str,
    modell: Option<&str>,
    effort: Option<&str>,
    jetzt_ms: i64,
) -> Lage {
    let Some(l) = liste.filter(|l| {
        l.harness == harness
            && anbieter(harness) == Some(l.anbieter.as_str())
            && l.stand == Stand::Gemessen
    }) else {
        return Lage::NichtGeprueft;
    };
    if !frisch(l, jetzt_ms) {
        return Lage::NichtGeprueft;
    }
    if !l.modelle.iter().any(traegt) {
        return Lage::KeineWaehlbar;
    }
    let Some(e) = modell.and_then(|m| l.eintrag(m)).filter(|e| traegt(e)) else {
        return Lage::ModellNichtWaehlbar;
    };
    if let Some(x) = effort
        && Some(x) != neutraler_effort(harness)
        && !e.efforts.as_ref().is_some_and(|ef| ef.contains(&x))
    {
        return Lage::EffortNichtWaehlbar;
    }
    Lage::Waehlbar
}

/// `true` if the entry `e` can be chosen: `verfuegbar` `ja` and its name does not carry [`MODELL_AUTO`] (section 4).
fn traegt(e: &Eintrag) -> bool {
    e.verfuegbar == Verfuegbar::Ja && !fuehrt_auto(&e.modell)
}

/// `true` if `modell` carries [`MODELL_AUTO`] as a part of its own, in any case: a part is the text between two
/// separators of [`TRENNER`] (`.`, `_`, `:`, `/`, `@`, `+`, `-`) or at an end. `auto`, `gpt-5.6-luna-free-auto`,
/// `auto-x` and `a.auto.b` carry it; `autopilot` and `gpt-auton` do not (section 4; decision of the orchestrator, 29.11.2026).
#[must_use]
pub fn fuehrt_auto(modell: &str) -> bool {
    modell
        .as_bytes()
        .split(|b| TRENNER.contains(b))
        .any(|t| t.eq_ignore_ascii_case(MODELL_AUTO.as_bytes()))
}

/// The choice of way (b) of section 5 (the rule "tragfaehig", point 2, without the check of contract 1): the first entry of
/// `liste` in its order whose start with `harness` and `effort` is waehlbar at `jetzt_ms` ([`lage`]); with `route_modell`, the
/// fixed model of the route, only that one counts. `None` is "kein waehlbares Modell" (fail closed). Never a name that
/// carries [`MODELL_AUTO`].
#[must_use]
pub fn wahl_der_werkbank<'a>(
    liste: Option<&'a Liste>,
    harness: &str,
    route_modell: Option<&str>,
    effort: Option<&str>,
    jetzt_ms: i64,
) -> Option<&'a str> {
    let l = liste?;
    l.modelle
        .iter()
        .map(|e| e.modell.as_str())
        .filter(|m| route_modell.is_none_or(|r| r == *m))
        .find(|m| lage(Some(l), harness, Some(m), effort, jetzt_ms) == Lage::Waehlbar)
}

/// `true` if `l` was measured at most [`HOECHSTDAUER_MS`] before `jetzt_ms` and not after it (without overflow).
fn frisch(l: &Liste, jetzt_ms: i64) -> bool {
    l.gemessen_ms.is_some_and(|t| {
        t <= jetzt_ms
            && jetzt_ms
                .checked_sub(t)
                .is_some_and(|alter| alter <= HOECHSTDAUER_MS)
    })
}

/// The way of the fallback (section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weg {
    /// `ohne_effort`: the model, no effort option.
    OhneEffort,
    /// `neutraler_effort`: a matching entry of the limit gives the neutral effort explicitly.
    NeutralerEffort,
}

impl Weg {
    /// The word of the contract.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Weg::OhneEffort => "ohne_effort",
            Weg::NeutralerEffort => "neutraler_effort",
        }
    }
}

/// What a start does after the rule (section 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entscheid {
    /// The start runs as given.
    Start,
    /// A worker ends with [`EXIT_ABBRUCH`] and the code.
    Abbruch(&'static str),
    /// A start by the human takes the fallback and shows the note.
    Rueckfall {
        /// The way.
        weg: Weg,
        /// The model of the route, else the one of the start.
        modell: String,
        /// The note.
        hinweis: &'static str,
    },
}

/// Section 5: a worker (`worker`) ends at every `lage` but 5 ([`Lage::worker_code`]); a start by the human without a model
/// is not checked; any other start by the human needs the fallback: the model of the route (`route_modell`), else the
/// one of the start, without an effort, or with the neutral effort when an entry of the limit matches (`grenze`). Whether
/// that fallback holds, and with which model, decides the rule "tragfaehig" ([`tragfaehig`]); a [`Entscheid::Rueckfall`]
/// alone is not yet a start.
#[must_use]
pub fn entscheiden(
    lage: Lage,
    worker: bool,
    modell: Option<&str>,
    route_modell: Option<&str>,
    grenze: bool,
) -> Entscheid {
    if worker {
        return lage
            .worker_code()
            .map_or(Entscheid::Start, Entscheid::Abbruch);
    }
    match (modell, lage.hinweis()) {
        (Some(m), Some(hinweis)) => Entscheid::Rueckfall {
            weg: if grenze {
                Weg::NeutralerEffort
            } else {
                Weg::OhneEffort
            },
            modell: route_modell.unwrap_or(m).to_owned(),
            hinweis,
        },
        _ => Entscheid::Start,
    }
}

/// The effort `copilot` sends itself when the start passes none (contract 1, "Effort immer ausdrücklich"; the same value as
/// `start::COPILOT_OHNE_OPTION`, which stage 18 checks for the form `weglassen`).
pub const COPILOT_OHNE_OPTION: &str = "medium";

/// The end of a start by the human without a fallback that holds (section 5, rule "tragfaehig", point 3).
pub const KEIN_WAEHLBARES_MODELL: &str = "modellwahl.kein_waehlbares_modell";

/// Way (a) holds after the fixed table of section 5, rule "tragfaehig", point 1: `copilot` no (measured 400 with CLI 1.0.88),
/// `pi` yes, `opencode` yes. Only a measurement entered in section 8 changes the row of `copilot`.
#[must_use]
pub fn a_tragfaehig(harness: &str) -> bool {
    matches!(harness, "pi" | "opencode")
}

/// The effort the rule "waehlbar" sees for a start on `weg` (section 5, rule "tragfaehig", point 2): `ohne_effort` at `copilot`
/// is [`COPILOT_OHNE_OPTION`], at `pi` and `opencode` none; `neutraler_effort` is the neutral effort of the harness.
#[must_use]
pub fn effort_des_rueckfalls(harness: &str, weg: Weg) -> Option<&'static str> {
    match weg {
        Weg::OhneEffort if harness == "copilot" => Some(COPILOT_OHNE_OPTION),
        Weg::OhneEffort => None,
        Weg::NeutralerEffort => neutraler_effort(harness),
    }
}

/// What a start by the human does after the rule "tragfaehig" (section 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wahl {
    /// The decision of [`entscheiden`] without a fallback: the start runs as given, or a worker ends.
    Entscheid(Entscheid),
    /// The fallback holds: way (a) with the model of the fallback (`werkbank` false) or way (b) with the choice of the
    /// workbench (`werkbank` true).
    Rueckfall {
        /// The way.
        weg: Weg,
        /// The model of the start file.
        modell: String,
        /// The note of the lage.
        hinweis: &'static str,
        /// Way (b), "Wahl der Werkbank".
        werkbank: bool,
    },
    /// No fallback holds: the end [`KEIN_WAEHLBARES_MODELL`] without a start file; `grund` is the note of the lage.
    Ende {
        /// The note of the lage.
        grund: &'static str,
    },
}

/// The rule "tragfaehig" of section 5 for the decision `entscheid` of [`entscheiden`] (decision of the orchestrator, 28. and
/// 29.11.2026): a [`Entscheid::Rueckfall`] takes way (a) when the table holds for `harness` ([`a_tragfaehig`]) and neither
/// `start_modell` nor the model of the fallback carries [`MODELL_AUTO`]; else way (b), never in lage 1 (note
/// `modellwahl.nicht_geprueft`): [`wahl_der_werkbank`] with the effort of the fallback ([`effort_des_rueckfalls`]) and, with
/// `route_modell`, only that model; else the end. Any other decision passes through. SECURITY, fail closed: at `copilot` without a
/// list, or without an entry that is waehlbar with the effort of the fallback, the start ends. The check of contract 1 (stage 18)
/// and the rule of an open local route stay with the service.
#[must_use]
pub fn tragfaehig(
    entscheid: Entscheid,
    start_modell: Option<&str>,
    liste: Option<&Liste>,
    harness: &str,
    route_modell: Option<&str>,
    jetzt_ms: i64,
) -> Wahl {
    let Entscheid::Rueckfall {
        weg,
        modell,
        hinweis,
    } = entscheid
    else {
        return Wahl::Entscheid(entscheid);
    };
    let ohne_wahl = start_modell.is_some_and(fuehrt_auto) || fuehrt_auto(&modell);
    if a_tragfaehig(harness) && !ohne_wahl {
        return Wahl::Rueckfall {
            weg,
            modell,
            hinweis,
            werkbank: false,
        };
    }
    let nicht_geprueft = hinweis == Lage::NichtGeprueft.hinweis().unwrap_or_default();
    let wahl = liste.filter(|_| !nicht_geprueft).and_then(|l| {
        wahl_der_werkbank(
            Some(l),
            harness,
            route_modell,
            effort_des_rueckfalls(harness, weg),
            jetzt_ms,
        )
    });
    match wahl {
        Some(m) => Wahl::Rueckfall {
            weg,
            modell: m.to_owned(),
            hinweis,
            werkbank: true,
        },
        None => Wahl::Ende { grund: hinweis },
    }
}

/// The list of `harness` for a start on `route`: for `copilot` the file of the target of the route below `heim` with the
/// reader rule for `uid` ([`copilot_liste`]); for `pi` and `opencode` on a local route the measurement of its target at
/// `jetzt_ms` ([`lokal::messen`]) with `schluessel`, the key file of the route the model path gets, read for `uid` only
/// when the server asks for a key; otherwise none (another harness, or `pi` and `opencode` on a cloud route: no list).
#[cfg(unix)]
#[must_use]
pub fn liste_fuer(
    harness: &str,
    route: &einstellungen::Route,
    heim: &std::path::Path,
    uid: u32,
    schluessel: Option<&std::path::Path>,
    jetzt_ms: i64,
) -> Option<Liste> {
    if harness == "copilot" {
        return copilot_liste(route, heim, uid, jetzt_ms);
    }
    let lokal = lokal::Lokal::aus(harness)?;
    if route.art() != einstellungen::Routenart::Lokal {
        return None;
    }
    let ziel = route.ziel()?;
    // An `https` target is the gateway of the company: its key lies with the holder, so the list is the one of his own
    // query (section 3, "Gateway über den Halter"); no own measurement, no key file.
    if ziel.schema() == einstellungen::Schema::Https {
        return gateway_liste(harness, ziel.host(), heim, uid);
    }
    Some(lokal::messen(lokal, ziel, schluessel, uid, jetzt_ms))
}

/// The list of the gateway of the company for `harness` (`pi` or `opencode`): the file `pi-<host>.json` of the holder
/// ([`datei::gateway_lesen`]); it names the models of the gateway, so it holds for both harnesses alike.
#[cfg(unix)]
fn gateway_liste(harness: &str, host: &str, heim: &std::path::Path, uid: u32) -> Option<Liste> {
    let harness = HARNESSE
        .into_iter()
        .find(|h| *h == harness && *h != "copilot")?;
    let mut l = datei::gateway_lesen(heim, host, uid)?;
    l.harness = harness;
    Some(l)
}

/// The list of `copilot` for `route` (contract `modellwahl`, section 1, "Ort"; decision of the orchestrator, 29.11.2026: one
/// list per target). With exactly one target of the route ([`datei::route_ziele`]) its file ([`datei::copilot_lesen`]);
/// with more than one the one list among them that is `gemessen` and measured at most [`HOECHSTDAUER_MS`] before
/// `jetzt_ms` and not after it. No target, or with more than one none or more than one such list, gives `None`: no
/// unique target is "nicht geprueft" (fail closed).
#[cfg(unix)]
#[must_use]
pub fn copilot_liste(
    route: &einstellungen::Route,
    heim: &std::path::Path,
    uid: u32,
    jetzt_ms: i64,
) -> Option<Liste> {
    aus_zielen(&datei::route_ziele(route), jetzt_ms, |z| {
        datei::copilot_lesen(heim, z, uid)
    })
}

/// The rule of [`copilot_liste`] over the targets `ziele` of a route, on every system: with exactly one target the list `lesen` gives
/// for it; with more than one the one list among theirs that is `gemessen` and measured at most [`HOECHSTDAUER_MS`] before `jetzt_ms`
/// and not after it. No target, or with more than one none or more than one such list, gives `None` (fail closed).
#[must_use]
pub fn aus_zielen(
    ziele: &[&str],
    jetzt_ms: i64,
    mut lesen: impl FnMut(&str) -> Option<Liste>,
) -> Option<Liste> {
    if let [ziel] = ziele {
        return lesen(ziel);
    }
    let mut gilt = ziele
        .iter()
        .filter_map(|z| lesen(z))
        .filter(|l| l.stand == Stand::Gemessen && frisch(l, jetzt_ms));
    match (gilt.next(), gilt.next()) {
        (Some(l), None) => Some(l),
        _ => None,
    }
}

/// [`liste_fuer`] under Windows (decision of the orchestrator, 01.12.2026): for `copilot` the list of the own account below
/// `%ProgramData%` ([`copilot_liste`]); for `pi` and `opencode` on a local route the measurement of its target as under Unix
/// ([`lokal::messen`]), with the key file `schluessel` of the route the model path gets, read only after a 401 or 403 by the rule of
/// the model path under Windows (`modellweg::schluessel::lies`: the open with `winsys::eigen_oeffnen`, the check against a redirection,
/// the limit and the form). Every fault of the file is "nicht geprueft" (fail closed); without a key file in the settings nothing is
/// read. Otherwise none.
#[cfg(windows)]
#[must_use]
pub fn liste_fuer(
    harness: &str,
    route: &einstellungen::Route,
    schluessel: Option<&std::path::Path>,
    jetzt_ms: i64,
) -> Option<Liste> {
    if harness == "copilot" {
        return copilot_liste(route, jetzt_ms);
    }
    let lokal = lokal::Lokal::aus(harness)?;
    if route.art() != einstellungen::Routenart::Lokal {
        return None;
    }
    // the rule of the key file under Windows needs no uid: the owner is the own user at the open handle
    route
        .ziel()
        .map(|z| lokal::messen(lokal, z, schluessel, 0, jetzt_ms))
}

/// [`copilot_liste`] under Windows (holder contract, section 2.2a, "Rechte der Modellliste"; decision of the orchestrator, 01.12.2026):
/// the folder of the own account ([`datei::windows_ordner`] below `winsys::programmdaten`, never from the environment, with the SID of
/// `winsys::eigene_sid`), before it the level `%ProgramData%\agent-workbench` with `winsys::eltern_oeffnen` ([`datei::windows_ebene`]), the owner the service SID of `NT SERVICE\wb-halter` ([`datei::HALTER_DIENST`], computed from the name), and the
/// rule of [`aus_zielen`] over the files of [`datei::copilot_lesen_windows`]. Every fault on the way is `None` (fail closed).
/// Decision of the orchestrator, 02.12.2026: `winsys::programmdaten` reads the raw value of the registry with the drive of the folder
/// of Windows (alt: `SHGetKnownFolderPath`, which follows `%SystemDrive%` of the process), and the level, the folder and the files
/// must lie on the volume of the folder of Windows (`winsys::Fehler::Volume`, checked at each open handle by `winsys::eltern_oeffnen`,
/// `winsys::fremd_oeffnen` and `winsys::fremd_lesen`). An unknown or foreign place is `None`, so the list counts as "nicht geprueft".
#[cfg(windows)]
#[must_use]
pub fn copilot_liste(route: &einstellungen::Route, jetzt_ms: i64) -> Option<Liste> {
    let programmdaten = winsys::programmdaten().ok()?;
    let eigen = winsys::eigene_sid().ok()?;
    let ordner = datei::windows_ordner(programmdaten.to_str()?, &eigen.text())?;
    // the level `%ProgramData%\agent-workbench` first: no reparse point, owner the administrators or `SYSTEM`; held while the lists
    // are read
    let ebene = datei::windows_ebene(programmdaten.to_str()?)?;
    let _ebene = winsys::eltern_oeffnen(std::path::Path::new(&ebene)).ok()?;
    let halter = peerkanal::Sid::dienst(datei::HALTER_DIENST).ok()?;
    let halter = winsys::Sid::aus_text(halter.als_str()).ok()?;
    aus_zielen(&datei::route_ziele(route), jetzt_ms, |z| {
        datei::copilot_lesen_windows(&ordner, z, &halter)
    })
}

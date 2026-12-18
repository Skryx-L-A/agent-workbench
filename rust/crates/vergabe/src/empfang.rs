//! The check of a message of the assignment point in the runner (contract `runner`, section 4.2, stages 1 to 9, with the
//! supplement of 16.12.2026). The forms are those of the contract vergabe, sections 4.1 and 4.3.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::form::{
    GROESSTE_NACHRICHT, felder_genau, ganzzahl, ist_hex, ist_person, ist_vergabe, lies_streng,
    signatur_gilt, signatur_lesen, text, zahlen_sicher, zeit,
};

/// The longest validity of an assignment in ms.
pub const LAENGSTE_GUELTIGKEIT: i64 = 600_000;

/// How far `ausgestellt_ms` may lie after the own clock, in ms.
pub const UHR_SPIELRAUM: i64 = 60_000;

const FELDER_VERGABE: [&str; 9] = [
    "art",
    "fassung",
    "vergabe",
    "geraet",
    "person",
    "ausgestellt_ms",
    "ablauf_ms",
    "start",
    "signatur",
];
const FELDER_ABBRECHEN: [&str; 6] = [
    "art",
    "fassung",
    "vergabe",
    "geraet",
    "ausgestellt_ms",
    "signatur",
];

/// A refusal of the runner (contract `runner`, section 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerCode {
    /// `runner.form`
    Form,
    /// `runner.fassung_unbekannt`
    FassungUnbekannt,
    /// `runner.signatur`
    Signatur,
    /// `runner.geraet_fremd`
    GeraetFremd,
    /// `runner.person_fremd`
    PersonFremd,
    /// `runner.frist`
    Frist,
    /// `runner.vergabe_doppelt`
    VergabeDoppelt,
    /// `runner.start_feld`
    StartFeld,
    /// `runner.dienst_fehlt`
    DienstFehlt,
    /// `runner.vergabe_unbekannt`
    VergabeUnbekannt,
}

impl RunnerCode {
    /// The code of the contract, such as `runner.form`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "runner.form",
            Self::FassungUnbekannt => "runner.fassung_unbekannt",
            Self::Signatur => "runner.signatur",
            Self::GeraetFremd => "runner.geraet_fremd",
            Self::PersonFremd => "runner.person_fremd",
            Self::Frist => "runner.frist",
            Self::VergabeDoppelt => "runner.vergabe_doppelt",
            Self::StartFeld => "runner.start_feld",
            Self::DienstFehlt => "runner.dienst_fehlt",
            Self::VergabeUnbekannt => "runner.vergabe_unbekannt",
        }
    }
}

/// What the runner knows when a message arrives.
#[derive(Debug, Clone)]
pub struct Lage {
    /// The own clock in ms.
    pub uhr_ms: i64,
    /// The pseudonym of the coupled person.
    pub person: String,
    /// The identifier of this device.
    pub geraet: String,
    /// The public key of the assignment point from the coupling.
    pub server_schluessel: [u8; 32],
    /// Every assignment seen so far (the list in the state folder).
    pub gesehen: BTreeSet<String>,
    /// True if the runner is connected to the core service.
    pub dienst_verbunden: bool,
}

/// The result of the check.
#[derive(Debug, Clone, PartialEq)]
pub enum Empfang {
    /// A valid assignment: give `start` unchanged to the core service as `Starten`.
    Starten {
        /// The identifier of the assignment.
        vergabe: String,
        /// The start structure of the assignment.
        start: Map<String, Value>,
    },
    /// A valid abort of a seen assignment.
    Abbrechen {
        /// The identifier of the assignment.
        vergabe: String,
    },
    /// A refusal. `ausgang` says whether the runner sends the outcome `abgelehnt` with this code.
    Abgelehnt {
        /// The code of the first violated stage.
        code: RunnerCode,
        /// The identifier, once the stages up to 3 have checked it.
        vergabe: Option<String>,
        /// True if an outcome `abgelehnt` goes to the assignment point.
        ausgang: bool,
    },
}

/// The answer of the core service to `Starten` (contract `dienst`, DI12 point 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DienstAntwort {
    /// `Gestartet` with the identifier `s-<n>`.
    Gestartet(String),
    /// `Ablehnung` with its `code`, such as `start.kunde_route_gesperrt`.
    Ablehnung(String),
}

/// The fields of an outcome without `folge`, `zeit_ms` and `signatur` (contract vergabe, section 4.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausgang {
    /// `abgelehnt`, `gestartet`, `beendet` or `abgebrochen`.
    pub ergebnis: &'static str,
    /// The code or `None`.
    pub code: Option<String>,
    /// The session or `None`.
    pub sitzung: Option<String>,
}

/// The outcome after the answer of the core service: the code of a refusal goes on unchanged.
#[must_use]
pub fn ausgang_nach_dienst(antwort: &DienstAntwort) -> Ausgang {
    match antwort {
        DienstAntwort::Gestartet(sitzung) => Ausgang {
            ergebnis: "gestartet",
            code: None,
            sitzung: Some(sitzung.clone()),
        },
        DienstAntwort::Ablehnung(code) => abgelehnt(code),
    }
}

/// The outcome `abgelehnt` with `code`.
#[must_use]
pub fn abgelehnt(code: &str) -> Ausgang {
    Ausgang {
        ergebnis: "abgelehnt",
        code: Some(code.to_owned()),
        sitzung: None,
    }
}

/// Checks one message of the assignment point in the order of stages 1 to 9.
#[must_use]
pub fn empfangen(lage: &Lage, bytes: &[u8]) -> Empfang {
    let nein = |code, vergabe: Option<&str>, ausgang| Empfang::Abgelehnt {
        code,
        vergabe: vergabe.map(str::to_owned),
        ausgang,
    };
    // Stage 1: size, strict reading, closed form.
    let Some(obj) = form(bytes) else {
        return nein(RunnerCode::Form, None, false);
    };
    let ist_vergabe_art = text(obj.get("art")) == Some("vergabe");
    // Stage 2: the version.
    if ganzzahl(obj.get("fassung")) != Some(1) {
        return nein(RunnerCode::FassungUnbekannt, None, false);
    }
    // Stage 3: the signature of the assignment point.
    if !signatur_gilt(&obj, &lage.server_schluessel) {
        return nein(RunnerCode::Signatur, None, false);
    }
    let vergabe = text(obj.get("vergabe")).unwrap_or_default().to_owned();
    // Stage 4: this device.
    if text(obj.get("geraet")) != Some(lage.geraet.as_str()) {
        return nein(
            RunnerCode::GeraetFremd,
            Some(vergabe.as_str()),
            ist_vergabe_art,
        );
    }
    if !ist_vergabe_art {
        if !lage.gesehen.contains(&vergabe) {
            return nein(RunnerCode::VergabeUnbekannt, Some(vergabe.as_str()), false);
        }
        return Empfang::Abbrechen { vergabe };
    }
    // Stage 5: the coupled person.
    if text(obj.get("person")) != Some(lage.person.as_str()) {
        return nein(RunnerCode::PersonFremd, Some(vergabe.as_str()), true);
    }
    // Stage 6: the time window.
    let (Some(ausgestellt), Some(ablauf)) =
        (zeit(obj.get("ausgestellt_ms")), zeit(obj.get("ablauf_ms")))
    else {
        return nein(RunnerCode::Form, None, false);
    };
    let frist_gut = ausgestellt <= lage.uhr_ms.saturating_add(UHR_SPIELRAUM)
        && lage.uhr_ms < ablauf
        && ablauf > ausgestellt
        && ablauf - ausgestellt <= LAENGSTE_GUELTIGKEIT;
    if !frist_gut {
        return nein(RunnerCode::Frist, Some(vergabe.as_str()), true);
    }
    // Stage 7: once only. A second outcome would contradict the first one at the assignment point.
    if lage.gesehen.contains(&vergabe) {
        return nein(RunnerCode::VergabeDoppelt, Some(vergabe.as_str()), false);
    }
    let Some(start) = obj.get("start").and_then(Value::as_object) else {
        return nein(RunnerCode::Form, None, false);
    };
    // Stage 8: no session and no marker.
    if start.contains_key("sitzung") || start.contains_key("marker") {
        return nein(RunnerCode::StartFeld, Some(vergabe.as_str()), true);
    }
    // Stage 9: the core service.
    if !lage.dienst_verbunden {
        return nein(RunnerCode::DienstFehlt, Some(vergabe.as_str()), true);
    }
    Empfang::Starten {
        vergabe,
        start: start.clone(),
    }
}

/// Stage 1: the message as an object of the closed form of `vergabe` or `abbrechen`, or `None`.
fn form(bytes: &[u8]) -> Option<Map<String, Value>> {
    if bytes.len() > GROESSTE_NACHRICHT {
        return None;
    }
    let wert = lies_streng(bytes)?;
    if !zahlen_sicher(&wert) {
        return None;
    }
    let Value::Object(obj) = wert else {
        return None;
    };
    let vergabe_art = match text(obj.get("art"))? {
        "vergabe" => true,
        "abbrechen" => false,
        _ => return None,
    };
    let felder: &[&str] = if vergabe_art {
        &FELDER_VERGABE
    } else {
        &FELDER_ABBRECHEN
    };
    let gut = felder_genau(&obj, felder)
        && ganzzahl(obj.get("fassung")).is_some()
        && text(obj.get("vergabe")).is_some_and(ist_vergabe)
        && text(obj.get("geraet")).is_some_and(|g| ist_hex(g, 64))
        && zeit(obj.get("ausgestellt_ms")).is_some()
        && text(obj.get("signatur")).and_then(signatur_lesen).is_some()
        && (!vergabe_art
            || (text(obj.get("person")).is_some_and(ist_person)
                && zeit(obj.get("ablauf_ms")).is_some()
                && obj.get("start").is_some_and(Value::is_object)));
    gut.then_some(obj)
}

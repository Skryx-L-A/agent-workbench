//! The choice of model at the start, as the view shows it (contract `seite`, addendum of 29.11.2026; contract `dienst`, addendum
//! „Modellwahl beim Start“, points 3a and 5).
//!
//! - An entry of `Sitzungsliste` may carry `modellwahl: {"hinweis", "weg", optional "wahl": "werkbank"}`. The view then shows a
//!   quiet hint at the session ([`Modellwahl::kurz`]) and on request the reason in plain words ([`Modellwahl::grund`]).
//! - The rejection with the code [`CODE_KEIN_MODELL`] carries the hint of the situation in `grund`; the view shows a plain text
//!   per hint ([`ablehnung_text`]).
//!
//! Unknown values stay quiet or fall back to a general sentence; a code is never shown as text.

use serde_json::Value;

use crate::woerter::{
    KEIN_MODELL_ALLGEMEIN, KEIN_MODELL_TEXTE, MODELLWAHL_ALLGEMEIN, MODELLWAHL_ANGEPASST,
    MODELLWAHL_HINWEISE, MODELLWAHL_WEGE, MODELLWAHL_WERKBANK,
};

/// The code of the rejection of a start without a viable fallback (contract `dienst`, addendum „Modellwahl beim Start“, 3a).
pub const CODE_KEIN_MODELL: &str = "modellwahl.kein_waehlbares_modell";

/// The field `modellwahl` of one entry of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modellwahl {
    /// The hint of the situation, as sent (may be unknown or empty).
    pub hinweis: String,
    /// The way of the fallback, as sent (may be unknown or empty).
    pub weg: String,
    /// Whether the workbench chose the model (`"wahl": "werkbank"`).
    pub werkbank: bool,
}

impl Modellwahl {
    /// The field of an entry: `None` without the field or when it is no object; then the row stays as today.
    #[must_use]
    pub fn lesen(eintrag: &Value) -> Option<Modellwahl> {
        let m = eintrag.get("modellwahl")?.as_object()?;
        let text = |name: &str| {
            m.get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        Some(Modellwahl {
            hinweis: text("hinweis"),
            weg: text("weg"),
            werkbank: m.get("wahl").and_then(Value::as_str) == Some("werkbank"),
        })
    }

    /// The quiet hint at the session: „Modell von der Werkbank gewählt“ after the choice of the workbench, else „Von der
    /// Werkbank angepasst“.
    #[must_use]
    pub fn kurz(&self) -> &'static str {
        if self.werkbank {
            MODELLWAHL_WERKBANK
        } else {
            MODELLWAHL_ANGEPASST
        }
    }

    /// The reason in plain words: the sentence of the hint (or the general sentence), the choice of the workbench, the sentence
    /// of the way (none for an unknown way).
    #[must_use]
    pub fn grund(&self) -> String {
        let mut saetze =
            vec![satz(&MODELLWAHL_HINWEISE, &self.hinweis).unwrap_or(MODELLWAHL_ALLGEMEIN)];
        let wahl = format!("{MODELLWAHL_WERKBANK}.");
        if self.werkbank {
            saetze.push(&wahl);
        }
        if let Some(w) = satz(&MODELLWAHL_WEGE, &self.weg) {
            saetze.push(w);
        }
        saetze.join(" ")
    }
}

fn satz(tabelle: &[(&str, &'static str)], schluessel: &str) -> Option<&'static str> {
    tabelle
        .iter()
        .find(|(k, _)| *k == schluessel)
        .map(|(_, t)| *t)
}

/// The text of the rejection [`CODE_KEIN_MODELL`] for its field `grund`; an unknown or missing reason gives the general text.
#[must_use]
pub fn ablehnung_text(grund: &str) -> &'static str {
    satz(&KEIN_MODELL_TEXTE, grund).unwrap_or(KEIN_MODELL_ALLGEMEIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn m(v: &Value) -> Option<Modellwahl> {
        Modellwahl::lesen(&json!({"id": "s-1", "modellwahl": v}))
    }

    #[test]
    fn without_the_field_or_with_another_form_nothing_is_shown() {
        assert_eq!(Modellwahl::lesen(&json!({"id": "s-1"})), None);
        assert_eq!(m(&json!(null)), None);
        assert_eq!(m(&json!("modellwahl.nicht_geprueft")), None);
        assert_eq!(m(&json!([1])), None);
    }

    #[test]
    fn each_hint_and_way_has_its_own_sentence() {
        let fall = |hinweis: &str, weg: &str| {
            m(&json!({"hinweis": hinweis, "weg": weg}))
                .expect("Feld")
                .grund()
        };
        assert_eq!(
            fall("modellwahl.nicht_geprueft", "ohne_effort"),
            "Die Werkbank konnte die Modelle noch nicht prüfen. Die Denkstufe ist die Vorgabe des Programms."
        );
        assert_eq!(
            fall("modellwahl.keine_waehlbar", "neutraler_effort"),
            "Gerade ist kein Modell wählbar. Die Denkstufe ist aus."
        );
        assert_eq!(
            fall("modellwahl.modell_nicht_waehlbar", "ohne_effort"),
            "Das gewählte Modell ist nicht wählbar. Die Denkstufe ist die Vorgabe des Programms."
        );
        assert_eq!(
            fall("modellwahl.effort_nicht_waehlbar", "neutraler_effort"),
            "Die gewählte Denkstufe ist bei diesem Modell nicht wählbar. Die Denkstufe ist aus."
        );
        // unknown values: the general sentence, no sentence of the way, never the code
        let unbekannt = fall("modellwahl.neu_x", "neu_y");
        assert_eq!(
            unbekannt,
            "Die Werkbank hat Modell oder Denkstufe angepasst."
        );
        assert!(!unbekannt.contains("neu_"));
        assert_eq!(
            m(&json!({})).expect("Feld").grund(),
            "Die Werkbank hat Modell oder Denkstufe angepasst."
        );
    }

    #[test]
    fn the_choice_of_the_workbench_has_its_own_hint() {
        let w = m(&json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"}))
            .expect("Feld");
        assert!(w.werkbank);
        assert_eq!(w.kurz(), "Modell von der Werkbank gewählt");
        assert_eq!(
            w.grund(),
            "Das gewählte Modell ist nicht wählbar. Modell von der Werkbank gewählt. Die Denkstufe ist die Vorgabe des Programms."
        );
        let ohne = m(&json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "anders"}))
            .expect("Feld");
        assert!(!ohne.werkbank);
        assert_eq!(ohne.kurz(), "Von der Werkbank angepasst");
    }

    #[test]
    fn each_reason_of_the_rejection_has_its_own_text() {
        for (grund, text) in [
            (
                "modellwahl.nicht_geprueft",
                "Kein Modell wählbar: Die Werkbank konnte die Modelle noch nicht prüfen. Bitte später noch einmal starten.",
            ),
            (
                "modellwahl.keine_waehlbar",
                "Kein Modell wählbar: Für dieses Programm ist gerade keines verfügbar.",
            ),
            (
                "modellwahl.modell_nicht_waehlbar",
                "Kein Modell wählbar: Das gewählte Modell ist nicht wählbar, und kein anderes passt.",
            ),
            (
                "modellwahl.effort_nicht_waehlbar",
                "Kein Modell wählbar: Kein Modell passt zur gewählten Denkstufe.",
            ),
            (
                "neu_x",
                "Kein Modell wählbar. Die Sitzung wurde nicht gestartet.",
            ),
            (
                "",
                "Kein Modell wählbar. Die Sitzung wurde nicht gestartet.",
            ),
        ] {
            assert_eq!(ablehnung_text(grund), text, "{grund}");
        }
    }
}

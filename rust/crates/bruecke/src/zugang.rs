//! The view per person (contract section 21, requirement A162): the bridge serves the browser only for a person for whom the
//! browser is released.
//!
//! The bridge knows no person: it runs as the user service of one person (contract section 1). Which view that person may use is the
//! value `ansicht_zugang` of the start file, which the installation takes from the admin setting (contract `regelebenen`, section
//! 15.21). The bridge links no other crate of the product for this, so the code and the sentence below are a second copy of
//! `regelebenen::ansicht` (`CODE_BROWSER`, `TEXT_BROWSER`); the test `the_refusal_is_the_one_of_the_contract` pins both.

use serde_json::json;

use crate::dienst::py_json;
use crate::fehler::Antwort;

/// The word of the protocol line and the `grund` of the answer.
pub(crate) const GRUND: &str = "ansicht";
/// The fixed code of the refusal.
pub(crate) const CODE: &str = "ansicht.browser_nicht_zugelassen";
/// The fixed sentence for the person.
pub(crate) const TEXT: &str =
    "Für Ihr Konto ist der Browser nicht freigegeben. Öffnen Sie die Werkbank als App-Fenster.";

/// Whether the browser is released for the value of `ansicht_zugang`: `fenster` no, `browser` and `beide` yes. Any other text
/// (also another case) is `None`; the start file is then invalid and the bridge does not start.
pub(crate) fn browser_erlaubt(wert: &str) -> Option<bool> {
    match wert {
        "fenster" => Some(false),
        "browser" | "beide" => Some(true),
        _ => None,
    }
}

/// The answer to every request when the browser is not released: 403 with the code, the word and the sentence in the form of the
/// answer 422 of `POST /starten`. It is sent before any connection to the service is made.
pub(crate) fn abgelehnt() -> Antwort {
    let koerper = py_json(&json!({"code": CODE, "grund": GRUND, "text": TEXT}));
    Antwort::mit(403, "application/json", koerper.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_window_value_refuses_the_browser() {
        assert_eq!(browser_erlaubt("fenster"), Some(false));
        assert_eq!(browser_erlaubt("browser"), Some(true));
        assert_eq!(browser_erlaubt("beide"), Some(true));
        for schlecht in ["", "Fenster", "BROWSER", "alle", "fenster ", " beide"] {
            assert_eq!(browser_erlaubt(schlecht), None, "{schlecht:?}");
        }
    }

    #[test]
    fn the_refusal_is_the_one_of_the_contract() {
        assert_eq!(CODE, "ansicht.browser_nicht_zugelassen");
        assert_eq!(GRUND, "ansicht");
        let a = abgelehnt();
        assert_eq!(a.status, 403);
        assert_eq!(a.typ, Some("application/json"));
        assert!(a.extra.is_empty());
        assert_eq!(
            String::from_utf8(a.koerper).unwrap_or_default(),
            "{\"code\": \"ansicht.browser_nicht_zugelassen\", \"grund\": \"ansicht\", \
             \"text\": \"F\\u00fcr Ihr Konto ist der Browser nicht freigegeben. \
             \\u00d6ffnen Sie die Werkbank als App-Fenster.\"}"
        );
    }
}

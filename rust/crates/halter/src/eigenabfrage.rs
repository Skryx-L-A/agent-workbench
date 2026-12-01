//! The own query of the model list (contract `halter`, section 4, "Eigene Abfrage"; decision of the orchestrator, 29.11.2026):
//! the holder asks `GET /models` of each target with `anmeldung.copilot` itself after a login and when no valid list of
//! that target is there, so that the first list does not wait for a start of the Copilot CLI. Each target has its own
//! list, its own plan and its own journal line (decision of the orchestrator, 29.11.2026). The request is only `GET /models`,
//! never another path and never a chat call; it reads only and costs no unit of the account.
//!
//! This module holds the pure parts: the plan of one target (when a query is due, with the least gap, the backoff after
//! errors and the stop after `nicht_berechtigt` until a new token), the rule "valid list" of the trigger and the journal line. The way to the target is the one of every
//! call of the holder ([`crate::dienst`], under Linux).

use std::time::Duration;

use serde_json::{Value, json};

/// The method of the own query; no other is ever sent.
pub const METHODE: &str = "GET";
/// The path of the own query; no other is ever sent.
pub const PFAD: &str = "/models";
/// How often the loop of the holder looks (the first look comes at once after the start).
pub const TAKT: Duration = Duration::from_secs(60);
/// The least gap between two own queries, also after a success and for a new token: 10 min.
pub const ABSTAND_MS: i64 = 600_000;
/// The longest gap after errors in a row: 6 h.
pub const RUECKZUG_MAX_MS: i64 = 21_600_000;
/// The longest age of a valid list (contract `modellwahl`, section 3): 24 h, at the border included.
pub const HOECHSTDAUER_MS: i64 = 86_400_000;
/// The start of the journal line of one own query.
pub const PRAEFIX: &str = "halter.eigenabfrage: ";
/// The result of a query whose list is `gemessen`.
pub const GEMESSEN: &str = "gemessen";
/// The result of a query that hit the leak lock (the list is `nicht_geprueft` with `antwort_ungueltig`).
pub const LECK: &str = "leck_gesperrt";

/// Why the holder asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anlass {
    /// The held token is new (a login since the last look).
    Anmeldung,
    /// No valid list is there (missing, broken, `nicht_geprueft` or older than 24 h).
    Liste,
}

impl Anlass {
    /// The word of the journal line.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Anlass::Anmeldung => "anmeldung",
            Anlass::Liste => "liste",
        }
    }
}

/// `true` if `inhalt` (the file of the list) is a valid list for the trigger at `jetzt_ms`: a JSON object with `fassung` 1,
/// `stand` `gemessen` and `gemessen_ms` an integer in `[jetzt_ms - HOECHSTDAUER_MS, jetzt_ms]`. Everything else is no
/// valid list, so the holder asks (within the plan).
#[must_use]
pub fn liste_gilt(inhalt: &[u8], jetzt_ms: i64) -> bool {
    let Ok(v) = serde_json::from_slice::<Value>(inhalt) else {
        return false;
    };
    let Some(ms) = v.get("gemessen_ms").and_then(Value::as_i64) else {
        return false;
    };
    v.get("fassung").and_then(Value::as_i64) == Some(1)
        && v.get("stand").and_then(Value::as_str) == Some(GEMESSEN)
        && ms <= jetzt_ms
        && jetzt_ms.saturating_sub(ms) <= HOECHSTDAUER_MS
}

/// The gap after the last own query when `fehler` queries in a row failed: [`ABSTAND_MS`] for 0 and 1, then doubled per
/// error, at most [`RUECKZUG_MAX_MS`].
#[must_use]
pub fn abstand_ms(fehler: u32) -> i64 {
    let stufe = fehler.saturating_sub(1).min(6);
    (ABSTAND_MS << stufe).min(RUECKZUG_MAX_MS)
}

/// The end of one own query for its plan (decision of the orchestrator, 29.11.2026: after `nicht_berechtigt` the holder
/// asks this target no more until the next login).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ende {
    /// The list is `gemessen` and laid down.
    Erfolg,
    /// The target answered 401 or 403 with a full body (`nicht_berechtigt`): the target is not asked again until a new
    /// token is seen.
    NichtBerechtigt,
    /// Every other end (`antwort_ungueltig`, `quelle_nicht_erreichbar`, the leak lock, a failed write): one more error
    /// of the backoff.
    Fehler,
}

impl Ende {
    /// The end of a query with the result `ergebnis` of its journal line and whether its list was laid down.
    /// `nicht_berechtigt` is the answer of the target and counts also when the write failed.
    #[must_use]
    pub fn aus(geschrieben: bool, ergebnis: &str) -> Ende {
        if ergebnis == crate::modellwahl::NICHT_BERECHTIGT {
            Ende::NichtBerechtigt
        } else if geschrieben && ergebnis == GEMESSEN {
            Ende::Erfolg
        } else {
            Ende::Fehler
        }
    }
}

impl From<bool> for Ende {
    /// `true` is a success, `false` an error of the backoff.
    fn from(erfolg: bool) -> Ende {
        if erfolg { Ende::Erfolg } else { Ende::Fehler }
    }
}

/// The state of the own query of one target in one run of the holder. It lives only in memory, also the stop after
/// `nicht_berechtigt`: after a restart the holder asks such a target once anew. The fingerprint of the token is its
/// SHA-512 and never leaves the holder.
#[derive(Debug, Default)]
pub struct Plan {
    /// The first look of the run is made.
    gesehen: bool,
    /// The fingerprint of the last look, `None` without a token.
    abdruck: Option<[u8; 64]>,
    /// A new token waits for its query.
    neu: bool,
    /// The clock of the last own query.
    letzte_ms: Option<i64>,
    /// Failed own queries in a row.
    fehler: u32,
    /// The last own query ended with `nicht_berechtigt`; nothing is due until a new token.
    gesperrt: bool,
}

impl Plan {
    /// One look at `jetzt_ms` with the fingerprint `token` of the held token (`None` without one) and whether a valid
    /// list is there. A fingerprint other than the one seen before (not at the first look of the run) marks a login,
    /// which waits until a query runs and sets the errors and the stop after `nicht_berechtigt` back. Without a token
    /// and while stopped nothing is due. A login, else a missing
    /// valid list, is due once the gap of [`abstand_ms`] since the last own query has passed; a clock that went back
    /// starts the gap anew. `Some` takes the query as made at `jetzt_ms`.
    pub fn anlass(
        &mut self,
        token: Option<[u8; 64]>,
        liste_gilt: bool,
        jetzt_ms: i64,
    ) -> Option<Anlass> {
        if self.gesehen && token.is_some() && self.abdruck != token {
            self.neu = true;
            self.fehler = 0;
            self.gesperrt = false;
        }
        self.gesehen = true;
        self.abdruck = token;
        token?;
        if self.gesperrt {
            return None;
        }
        let anlass = if self.neu {
            Anlass::Anmeldung
        } else if liste_gilt {
            return None;
        } else {
            Anlass::Liste
        };
        if let Some(letzte) = self.letzte_ms {
            // a clock that went back: the gap starts at the new now
            let letzte = letzte.min(jetzt_ms);
            self.letzte_ms = Some(letzte);
            if jetzt_ms.saturating_sub(letzte) < abstand_ms(self.fehler) {
                return None;
            }
        }
        self.neu = false;
        self.letzte_ms = Some(jetzt_ms);
        Some(anlass)
    }

    /// The end of the query that [`Plan::anlass`] gave: a success (list `gemessen` and laid down) sets the errors to 0,
    /// `nicht_berechtigt` stops the target until a new token, every other end counts one more error.
    pub fn ergebnis(&mut self, ende: impl Into<Ende>) {
        match ende.into() {
            Ende::Erfolg => self.fehler = 0,
            Ende::NichtBerechtigt => self.gesperrt = true,
            Ende::Fehler => self.fehler = self.fehler.saturating_add(1),
        }
    }
}

/// The journal line of one own query at the target `ziel` (a name that passed [`crate::modellwahl::ziel_gilt`]):
/// [`PRAEFIX`] and the canonical JSON object with exactly `anlass`, `ergebnis` ([`GEMESSEN`], a reason of a list
/// `nicht_geprueft` such as `nicht_berechtigt` after 401 or 403, or [`LECK`]), `status` (the HTTP status, `null` before the head of the target) and `ziel`, then LF.
/// No path, no head, no model name, no value.
#[must_use]
pub fn zeile(anlass: Anlass, ziel: &str, ergebnis: &str, status: Option<u16>) -> String {
    let w = json!({"anlass": anlass.text(), "ergebnis": ergebnis, "status": status, "ziel": ziel});
    format!(
        "{PRAEFIX}{}\n",
        crate::json::kanonisch(&w).unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: i64 = 1_795_000_000_000;
    const A: Option<[u8; 64]> = Some([1; 64]);
    const B: Option<[u8; 64]> = Some([2; 64]);

    fn liste(stand: &str, ms: &Value) -> Vec<u8> {
        json!({"fassung": 1, "stand": stand, "gemessen_ms": ms})
            .to_string()
            .into_bytes()
    }

    /// The border of 24 h counts, one ms more does not; a time after now, another stand, version or form is no list.
    #[test]
    fn gueltige_liste_mit_grenzen() {
        assert!(liste_gilt(&liste("gemessen", &json!(T)), T));
        assert!(liste_gilt(
            &liste("gemessen", &json!(T - HOECHSTDAUER_MS)),
            T
        ));
        assert!(!liste_gilt(
            &liste("gemessen", &json!(T - HOECHSTDAUER_MS - 1)),
            T
        ));
        assert!(!liste_gilt(&liste("gemessen", &json!(T + 1)), T));
        assert!(!liste_gilt(&liste("gemessen", &json!(i64::MIN)), T));
        assert!(!liste_gilt(&liste("nicht_geprueft", &json!(T)), T));
        assert!(!liste_gilt(&liste("gemessen", &Value::Null), T));
        assert!(!liste_gilt(&liste("gemessen", &json!(1.5)), T));
        let v2 = json!({"fassung": 2, "stand": "gemessen", "gemessen_ms": T});
        assert!(!liste_gilt(v2.to_string().as_bytes(), T));
        assert!(!liste_gilt(b"", T));
        assert!(!liste_gilt(b"[]", T));
    }

    #[test]
    fn abstand_verdoppelt_bis_sechs_stunden() {
        let min = 60_000;
        assert_eq!(abstand_ms(0), 10 * min);
        assert_eq!(abstand_ms(1), 10 * min);
        assert_eq!(abstand_ms(2), 20 * min);
        assert_eq!(abstand_ms(3), 40 * min);
        assert_eq!(abstand_ms(6), 320 * min);
        assert_eq!(abstand_ms(7), 360 * min);
        assert_eq!(abstand_ms(u32::MAX), 360 * min);
    }

    /// Without a token nothing is due; the first token after the start is no login, a missing list is due at once.
    #[test]
    fn erster_blick_und_ohne_token() {
        let mut p = Plan::default();
        assert_eq!(p.anlass(None, false, T), None);
        assert_eq!(p.anlass(None, false, T + 1), None);
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, true, T), None, "the first look is no login");
        assert_eq!(
            p.anlass(A, true, T + 10 * ABSTAND_MS),
            None,
            "valid list, same token"
        );
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
    }

    /// A login is due once, even with a valid list; a token that goes and comes again is a login too.
    #[test]
    fn anmeldung_einmal_auch_mit_gueltiger_liste() {
        let mut p = Plan::default();
        assert_eq!(p.anlass(None, true, T), None);
        assert_eq!(p.anlass(A, true, T + 1), Some(Anlass::Anmeldung));
        p.ergebnis(true);
        assert_eq!(p.anlass(A, true, T + 2 * ABSTAND_MS), None);
        assert_eq!(p.anlass(None, true, T + 3 * ABSTAND_MS), None);
        assert_eq!(
            p.anlass(A, true, T + 4 * ABSTAND_MS),
            Some(Anlass::Anmeldung)
        );
    }

    /// A new token inside the least gap waits and is due right at the end of the gap, not before.
    #[test]
    fn anmeldung_wartet_den_abstand_ab() {
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
        p.ergebnis(true);
        assert_eq!(p.anlass(B, true, T + 60_000), None, "inside the gap");
        assert_eq!(p.anlass(B, true, T + ABSTAND_MS - 1), None, "still inside");
        assert_eq!(p.anlass(B, true, T + ABSTAND_MS), Some(Anlass::Anmeldung));
        p.ergebnis(true);
        assert_eq!(p.anlass(B, true, T + 3 * ABSTAND_MS), None);
    }

    /// Errors in a row lengthen the gap; a success sets it back; a new token sets the errors back.
    #[test]
    fn rueckzug_nach_fehlern() {
        let mut p = Plan::default();
        let mut t = T;
        assert_eq!(p.anlass(A, false, t), Some(Anlass::Liste));
        p.ergebnis(false);
        assert_eq!(p.anlass(A, false, t + ABSTAND_MS - 1), None);
        t += ABSTAND_MS;
        assert_eq!(p.anlass(A, false, t), Some(Anlass::Liste), "after 10 min");
        p.ergebnis(false);
        assert_eq!(p.anlass(A, false, t + 2 * ABSTAND_MS - 1), None);
        t += 2 * ABSTAND_MS;
        assert_eq!(p.anlass(A, false, t), Some(Anlass::Liste), "after 20 min");
        p.ergebnis(false);
        assert_eq!(
            p.anlass(A, false, t + 4 * ABSTAND_MS - 1),
            None,
            "40 min now"
        );
        // a new token: the errors go to 0, the least gap stays
        assert_eq!(p.anlass(B, false, t + ABSTAND_MS - 1), None);
        assert_eq!(p.anlass(B, false, t + ABSTAND_MS), Some(Anlass::Anmeldung));
        t += ABSTAND_MS;
        p.ergebnis(true);
        assert_eq!(
            p.anlass(B, false, t + ABSTAND_MS),
            Some(Anlass::Liste),
            "10 min after a success"
        );
    }

    /// After `nicht_berechtigt` the target is asked no more, also long after every backoff and without a valid list,
    /// until a new token is seen; then the least gap holds (decision of the orchestrator, 29.11.2026). A token that goes and
    /// comes again is a login too.
    #[test]
    fn nicht_berechtigt_sperrt_bis_zur_anmeldung() {
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
        p.ergebnis(Ende::NichtBerechtigt);
        for t in [
            ABSTAND_MS,
            2 * ABSTAND_MS,
            RUECKZUG_MAX_MS,
            100 * RUECKZUG_MAX_MS,
        ] {
            assert_eq!(p.anlass(A, false, T + t), None, "same token, {t} ms");
        }
        // a new token inside the least gap waits for it, then the target is asked again
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
        p.ergebnis(Ende::NichtBerechtigt);
        assert_eq!(
            p.anlass(B, false, T + ABSTAND_MS - 1),
            None,
            "inside the gap"
        );
        assert_eq!(p.anlass(B, false, T + ABSTAND_MS), Some(Anlass::Anmeldung));
        p.ergebnis(Ende::Fehler);
        assert_eq!(
            p.anlass(B, false, T + 2 * ABSTAND_MS),
            Some(Anlass::Liste),
            "the stop went with the login, the backoff holds again"
        );
        p.ergebnis(Ende::NichtBerechtigt);
        assert_eq!(p.anlass(B, false, T + 10 * RUECKZUG_MAX_MS), None);
        // the token goes and the same comes again: a login
        assert_eq!(p.anlass(None, false, T + 11 * RUECKZUG_MAX_MS), None);
        assert_eq!(
            p.anlass(B, false, T + 12 * RUECKZUG_MAX_MS),
            Some(Anlass::Anmeldung)
        );
    }

    /// The stop holds only the plan of its target; another target with the same token keeps its plan, and an error
    /// other than `nicht_berechtigt` keeps the backoff.
    #[test]
    fn nicht_berechtigt_nur_am_eigenen_ziel_500_behaelt_den_rueckzug() {
        let (mut p, mut q) = (Plan::default(), Plan::default());
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
        assert_eq!(q.anlass(A, false, T), Some(Anlass::Liste));
        p.ergebnis(Ende::NichtBerechtigt);
        q.ergebnis(Ende::Fehler);
        assert_eq!(p.anlass(A, false, T + ABSTAND_MS), None);
        assert_eq!(q.anlass(A, false, T + ABSTAND_MS - 1), None);
        assert_eq!(q.anlass(A, false, T + ABSTAND_MS), Some(Anlass::Liste));
        q.ergebnis(Ende::Fehler);
        assert_eq!(q.anlass(A, false, T + 3 * ABSTAND_MS - 1), None, "20 min");
        assert_eq!(q.anlass(A, false, T + 3 * ABSTAND_MS), Some(Anlass::Liste));
        assert_eq!(p.anlass(A, false, T + 3 * ABSTAND_MS), None);
    }

    /// The stop lives only in memory: a new plan (a restart of the holder) asks once anew, because the first look is no
    /// login and the list `nicht_geprueft` is no valid list.
    #[test]
    fn nicht_berechtigt_nur_im_speicher() {
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
        p.ergebnis(Ende::NichtBerechtigt);
        assert_eq!(p.anlass(A, false, T + ABSTAND_MS), None);
        let mut neu = Plan::default();
        assert_eq!(neu.anlass(A, false, T + ABSTAND_MS), Some(Anlass::Liste));
        neu.ergebnis(Ende::NichtBerechtigt);
        assert_eq!(neu.anlass(A, false, T + 2 * ABSTAND_MS), None);
    }

    /// `nicht_berechtigt` is the answer of the target and counts also after a failed write; `gemessen` is a success only
    /// when laid down; every other result is an error.
    #[test]
    fn ende_aus_ergebnis_und_ablegen() {
        use crate::modellwahl::{NICHT_BERECHTIGT, NICHT_ERREICHBAR, UNGUELTIG};
        for (geschrieben, ergebnis, ende) in [
            (true, GEMESSEN, Ende::Erfolg),
            (false, GEMESSEN, Ende::Fehler),
            (true, NICHT_BERECHTIGT, Ende::NichtBerechtigt),
            (false, NICHT_BERECHTIGT, Ende::NichtBerechtigt),
            (true, UNGUELTIG, Ende::Fehler),
            (false, UNGUELTIG, Ende::Fehler),
            (true, NICHT_ERREICHBAR, Ende::Fehler),
            (true, LECK, Ende::Fehler),
        ] {
            assert_eq!(
                Ende::aus(geschrieben, ergebnis),
                ende,
                "{geschrieben} {ergebnis}"
            );
        }
        assert_eq!(Ende::from(true), Ende::Erfolg);
        assert_eq!(Ende::from(false), Ende::Fehler);
    }

    /// A clock that goes back starts the gap anew instead of asking.
    #[test]
    fn uhr_rueckwaerts() {
        let mut p = Plan::default();
        assert_eq!(p.anlass(A, false, T), Some(Anlass::Liste));
        p.ergebnis(false);
        assert_eq!(p.anlass(A, false, T - 1), None);
        assert_eq!(p.anlass(A, false, T - 1 + ABSTAND_MS - 1), None);
        assert_eq!(p.anlass(A, false, T - 1 + ABSTAND_MS), Some(Anlass::Liste));
    }

    #[test]
    fn zeile_ohne_pfad_und_wert() {
        assert_eq!(
            zeile(Anlass::Anmeldung, "ziel-1", GEMESSEN, Some(200)),
            "halter.eigenabfrage: {\"anlass\":\"anmeldung\",\"ergebnis\":\"gemessen\",\"status\":200,\"ziel\":\"ziel-1\"}\n"
        );
        assert_eq!(
            zeile(
                Anlass::Liste,
                "api.business.githubcopilot.com",
                "quelle_nicht_erreichbar",
                None
            ),
            "halter.eigenabfrage: {\"anlass\":\"liste\",\"ergebnis\":\"quelle_nicht_erreichbar\",\"status\":null,\"ziel\":\"api.business.githubcopilot.com\"}\n"
        );
        assert_eq!(
            zeile(
                Anlass::Liste,
                "api.business.githubcopilot.com",
                crate::modellwahl::NICHT_BERECHTIGT,
                Some(401)
            ),
            "halter.eigenabfrage: {\"anlass\":\"liste\",\"ergebnis\":\"nicht_berechtigt\",\"status\":401,\"ziel\":\"api.business.githubcopilot.com\"}\n"
        );
    }
}

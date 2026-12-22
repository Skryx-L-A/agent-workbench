//! Stage 16b at the point (contract 6, section 4, "Stufe 16b an der Stelle"; contract `regelebenen`, section 15.24): the route
//! releases per account of the company default. The shell reads the company default once at the start, like the service
//! (`huelle::routenfreigaben_laden`, Unix only), and hands in a reader of `identitaet.json`; the core decides per start with the
//! account the service names and the time of the event. The file is read again at each start that needs groups, since its
//! snapshot holds at most 15 minutes (contract `regelebenen` 15.24.5); the core reads no clock.

use std::sync::Arc;

use regelebenen::vorgabe::Firmenvorgabe;

use crate::modellklassen::Unlesbar;

/// A reader of the file of the identity service, set by the shell: its bytes, or `None` when it is missing or fails the check of
/// the reader.
pub type Leser = Arc<dyn Fn() -> Option<Vec<u8>> + Send + Sync>;

/// What the shell read: the company default with its field `routenfreigaben`, and the reader of `identitaet.json` (`None` when
/// the company default maps no groups: then no group counts).
#[derive(Clone)]
pub struct Regeln {
    /// The loaded company default.
    pub vorgabe: Firmenvorgabe,
    /// The reader of the file of the identity service.
    pub identitaet: Option<Leser>,
}

/// The state of stage 16b: `Ok(None)` without the field (every route for every account, as before), `Ok(Some)` with the
/// field, `Err` for a company default that the configuration names but that cannot be read or is not safe (every start is
/// blocked, fail closed).
pub type Stand = Result<Option<Box<Regeln>>, Unlesbar>;

/// The account of a start: its name in the form of the list of admin accounts and its platform id (`uid-<uid>` or
/// `sid-<SID>`), both measured by the service at the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Konto {
    pub(crate) name: String,
    pub(crate) id: String,
}

/// Whether `konto` may use `route` at `jetzt_ms` (15.24.3).
pub(crate) fn darf(stand: &Stand, route: &str, konto: Option<&Konto>, jetzt_ms: i64) -> bool {
    let regeln = match stand {
        Err(Unlesbar) => return false,
        Ok(None) => return true,
        Ok(Some(r)) => r,
    };
    // the file only for an account and a route whose entry names groups
    let braucht_gruppen = regeln
        .vorgabe
        .routenfreigaben
        .as_deref()
        .and_then(|f| f.eintraege.iter().find(|e| e.route == route))
        .is_some_and(|e| !e.gruppen.is_empty());
    let gruppen = match (konto, &regeln.identitaet) {
        (Some(k), Some(lesen)) if braucht_gruppen => {
            let datei = lesen();
            regelebenen::routenfreigaben::gruppen_des(
                &regeln.vorgabe,
                datei.as_deref(),
                jetzt_ms,
                &k.name,
                &k.id,
            )
        }
        _ => Vec::new(),
    };
    regelebenen::routenfreigaben::darf(
        regeln.vorgabe.routenfreigaben.as_deref(),
        route,
        konto.map(|k| k.name.as_str()),
        &gruppen,
    )
}

/// The form of a platform id: `uid-` or `sid-` and then 1 to 250 characters of `[a-z0-9-]`.
pub(crate) fn ist_konto_id(s: &str) -> bool {
    let rest = s.strip_prefix("uid-").or_else(|| s.strip_prefix("sid-"));
    rest.is_some_and(|r| {
        (1..=250).contains(&r.len())
            && r.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rules of the company default `inhalt`, with the reader `leser` of the identity file.
    fn regeln_mit(inhalt: &str, leser: Option<Leser>) -> Box<Regeln> {
        Box::new(Regeln {
            vorgabe: regelebenen::vorgabe::laden(inhalt.as_bytes()).expect("valid"),
            identitaet: leser,
        })
    }

    fn p() -> Konto {
        Konto {
            name: "konto-p".to_owned(),
            id: "uid-1001".to_owned(),
        }
    }

    #[test]
    fn without_field_free_and_unreadable_blocks() {
        assert!(darf(&Ok(None), "cloud", None, 0));
        assert!(!darf(&Err(Unlesbar), "cloud", Some(&p()), 0));
        assert!(
            darf(
                &Ok(Some(regeln_mit(
                    r#"{"admins": [], "leseklassen": []}"#,
                    None
                ))),
                "cloud",
                None,
                0
            ),
            "a company default without the field frees every route"
        );
    }

    #[test]
    fn the_allowlist_decides_per_account() {
        let s: Stand = Ok(Some(regeln_mit(
            r#"{"admins": [], "leseklassen": [], "routenfreigaben": [
                {"route": "firma", "alle": true}, {"route": "cloud", "konten": ["konto-p"]}]}"#,
            None,
        )));
        assert!(darf(&s, "firma", None, 0));
        assert!(darf(&s, "cloud", Some(&p()), 0));
        let q = Konto {
            name: "konto-q".to_owned(),
            id: "uid-1002".to_owned(),
        };
        assert!(!darf(&s, "cloud", Some(&q), 0));
        assert!(!darf(&s, "cloud", None, 0));
        assert!(!darf(&s, "laptop", Some(&p()), 0));
    }

    #[test]
    fn groups_come_from_the_reader_at_each_start() {
        let datei = serde_json::to_vec(
            &serde_json::json!({"fassung": 1, "anschluss": "verzeichnis",
            "erstellt": "2026-12-18T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00Z",
            "konten": [{"konto": "konto-p", "konto_id": "uid-1001",
                        "person": {"aussteller": "https://anmeldung.example/firma", "subjekt": "p"},
                        "gruppen": [{"quelle": "ad-firma", "kennung": "S-1"}]}]}),
        )
        .expect("bytes");
        let leser: Leser = Arc::new(move || Some(datei.clone()));
        let s: Stand = Ok(Some(regeln_mit(
            r#"{"admins": [], "leseklassen": [], "identitaet": {"datei": true}, "routenfreigaben": [
                {"route": "cloud", "gruppen": [{"quelle": "ad-firma", "kennung": "S-1"}]}]}"#,
            Some(leser),
        )));
        let jetzt = regelebenen::identitaet::zeit_ms("2026-12-18T08:05:00Z").expect("time");
        let spaeter = regelebenen::identitaet::zeit_ms("2026-12-18T08:15:00Z").expect("time");
        assert!(darf(&s, "cloud", Some(&p()), jetzt));
        assert!(
            !darf(&s, "cloud", Some(&p()), spaeter),
            "an expired file gives no group"
        );
        assert!(!darf(&s, "cloud", None, jetzt));
        let q = Konto {
            name: "konto-p".to_owned(),
            id: "uid-1002".to_owned(),
        };
        assert!(
            !darf(&s, "cloud", Some(&q), jetzt),
            "another platform id gives no group"
        );
    }

    #[test]
    fn platform_id_form() {
        for gut in ["uid-0", "uid-1001", "sid-s-1-5-21-7-2001"] {
            assert!(ist_konto_id(gut), "{gut}");
        }
        for schlecht in ["", "uid-", "1001", "uid-1001 ", "UID-1", "sid-S-1", "gid-1"] {
            assert!(!ist_konto_id(schlecht), "{schlecht}");
        }
    }
}

//! The audit line `sitzung.gefaltet` of contract 5, section 6.19 (`rust/spec/protokollzeile/README.md`): what the service writes into
//! the chain when it folds a resting session into the session that woke it (contract, Nachtrag 08.12.2026, DI-R5 point 5; Nachtrag
//! 21.12.2026 for the line).
//!
//! [`zeile`] is pure: it builds the fields of the line from the facts of the fold. [`schreiben`] appends it through `formate`;
//! `fassung`, `vorher` and `zeit` come from the writer of `formate` (contract 5, section 5.3). The line names the two identifiers, the
//! reason of the waking, the place in the list and the number of waiting messages; it names no message, no name of a session and no
//! path (A104).

use std::path::Path;

use serde_json::{Value, json};

use crate::ruhe::Weckgrund;

/// The source of the chain: the folds of the service, in the folder of `lauf.protokoll` (contract 5, section 6.19).
pub(crate) const QUELLE: &str = "sitzung";
/// The action of the line.
pub(crate) const ART: &str = "sitzung.gefaltet";
/// The word of the field `grund` when the service no longer knows why the session was woken (a waking from before a restart).
pub(crate) const GRUND_UNBEKANNT: &str = "unbekannt";

/// The facts of a fold.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Faltung<'a> {
    /// The identifier of the resting session that went.
    pub(crate) alt: &'a str,
    /// The identifier of the successor that took its place.
    pub(crate) neu: &'a str,
    /// Why the session was woken; `None` when the service no longer knows.
    pub(crate) grund: Option<Weckgrund>,
    /// The place of the successor in the list the viewers see, counted from 0.
    pub(crate) platz: usize,
    /// The number of messages that waited for the old session (DI-R7), 0 to 999.
    pub(crate) eingang: u32,
}

/// The fields of the line for `f`; the writer adds `fassung`, `vorher` and `zeit`. `platz` above the range of the field is cut to its
/// largest value (the list holds a few hundred entries at most, so this never happens).
pub(crate) fn zeile(f: &Faltung<'_>) -> Value {
    json!({
        "aktionsname": ART,
        "alt": f.alt,
        "eingang": f.eingang,
        "ergebnis": "gefaltet",
        "grund": f.grund.map_or(GRUND_UNBEKANNT, Weckgrund::wort),
        "neu": f.neu,
        "platz": u32::try_from(f.platz).unwrap_or(u32::MAX),
    })
}

/// Appends the line for `f` to the chain of [`QUELLE`] in `ordner` at `zeit_ms` (section 5.3).
///
/// # Errors
/// The code of `formate`: the folder cannot be used, the chain is broken, or the line cannot be written.
pub(crate) fn schreiben(ordner: &str, f: &Faltung<'_>, zeit_ms: i64) -> Result<(), String> {
    formate::kette::anhaengen_zeile(Path::new(ordner), QUELLE, zeit_ms, &zeile(f))
        .map(|_| ())
        .map_err(|e| e.code())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ART, Faltung, GRUND_UNBEKANNT, QUELLE, schreiben, zeile};
    use crate::ruhe::Weckgrund;

    fn falt(grund: Option<Weckgrund>) -> Faltung<'static> {
        Faltung {
            alt: "s-1",
            neu: "s-3",
            grund,
            platz: 2,
            eingang: 4,
        }
    }

    #[test]
    fn die_zeile_traegt_genau_die_felder_des_vertrags() {
        assert_eq!(
            zeile(&falt(Some(Weckgrund::Wecken))),
            json!({"aktionsname": "sitzung.gefaltet", "alt": "s-1", "eingang": 4, "ergebnis": "gefaltet",
                "grund": "wecken", "neu": "s-3", "platz": 2})
        );
        assert_eq!(ART, "sitzung.gefaltet");
        assert_eq!(QUELLE, "sitzung");
    }

    #[test]
    fn jeder_grund_hat_sein_wort_und_ohne_grund_steht_unbekannt() {
        for (grund, wort) in [
            (Weckgrund::Wecken, "wecken"),
            (Weckgrund::Nachricht, "nachricht"),
            (Weckgrund::Fortsetzen, "fortsetzen"),
        ] {
            assert_eq!(zeile(&falt(Some(grund)))["grund"], wort);
        }
        assert_eq!(zeile(&falt(None))["grund"], GRUND_UNBEKANNT);
        assert_eq!(GRUND_UNBEKANNT, "unbekannt");
    }

    #[test]
    fn platz_und_eingang_gehen_unveraendert_in_die_zeile() {
        let mut f = falt(None);
        f.platz = 0;
        f.eingang = 0;
        let z = zeile(&f);
        assert_eq!(
            (z["platz"].clone(), z["eingang"].clone()),
            (json!(0), json!(0))
        );
        f.platz = 327;
        f.eingang = 999;
        let z = zeile(&f);
        assert_eq!(
            (z["platz"].clone(), z["eingang"].clone()),
            (json!(327), json!(999))
        );
        f.platz = usize::MAX;
        assert_eq!(
            zeile(&f)["platz"],
            json!(u32::MAX),
            "cut to the range of the field"
        );
    }

    #[test]
    fn die_zeile_geht_in_die_kette_und_die_pruefung_ist_gruen() {
        let ordner =
            std::env::temp_dir().join(format!("dienst-faltungszeile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let pfad = ordner.to_string_lossy().into_owned();
        let zeiten = [1_795_179_600_000_i64, 1_795_179_600_001];
        for (z, (grund, neu)) in zeiten
            .iter()
            .zip([(Some(Weckgrund::Wecken), "s-3"), (None, "s-5")])
        {
            let mut f = falt(grund);
            f.neu = neu;
            schreiben(&pfad, &f, *z).expect("written");
        }
        let p = formate::kette::pruefe_quelle(&ordner, QUELLE, formate::kette::NULL_HASH, None)
            .expect("source");
        assert!(p.ok(), "{p:?}");
        assert_eq!(p.zeilen, 2);
        // a folder that is missing, or a pattern that leaves the form, is no write
        assert!(schreiben("/tmp/dienst-faltungszeile-fehlt/x", &falt(None), zeiten[0]).is_err());
        let mut gleich = falt(None);
        gleich.neu = gleich.alt;
        assert!(
            schreiben(&pfad, &gleich, zeiten[1]).is_err(),
            "alt equals neu"
        );
        let _ = std::fs::remove_dir_all(&ordner);
    }
}

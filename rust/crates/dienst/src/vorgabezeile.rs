//! The audit lines `vorgabe.geladen` and `vorgabe.abgelehnt` of contract 5, section 6.10 (`rust/spec/protokollzeile/README.md`):
//! what the service writes into the chain when it loads the Firmenvorgabe at the start (contract, Nachtrag 04.12.2026, DI-P3).
//!
//! [`zeile`] is pure: it decides from the outcome of the loading and the last lines of the chain whether a line is due and builds
//! its fields. [`schreiben`] reads the chain and appends the line through `formate`. `fassung`, `vorher` and `zeit` come from the writer of `formate` (contract 5, section 5.3). The line names no key, no
//! value, no path and no name (A104); `alt` and `neu` are checksums (A27).

use std::path::Path;

use serde_json::{Value, json};

/// The source of the chain: only the two kinds of this module stand in it (contract, Nachtrag 04.12.2026, DI-P3).
pub(crate) const QUELLE: &str = "vorgabe";
/// The start code when the line cannot be written or the chain cannot be read: the Firmenvorgabe does not count (fail closed).
pub(crate) const PROTOKOLL: &str = "firmenvorgabe.protokoll";
/// The action of a loaded file.
pub(crate) const GELADEN: &str = "vorgabe.geladen";
/// The action of a refused file.
pub(crate) const ABGELEHNT: &str = "vorgabe.abgelehnt";

/// The outcome of loading the Firmenvorgabe at the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Laden {
    /// The file passed every check; `neu` is [`pruefsumme`] of its whole content, `werte` included.
    Geladen { neu: String },
    /// The file was refused with the fixed code; `neu` is [`pruefsumme`] of the content, `None` when the file is no readable JSON
    /// object.
    Abgelehnt {
        code: &'static str,
        neu: Option<String>,
    },
}

/// sha256 (hex, lower case) over RFC 8785 of `inhalt`: `neu` of contract 5, section 6.10. A JSON value of `serde_json` holds no
/// number that is not finite, so the canonical form cannot fail; should it fail all the same, the result is `None` and the line
/// cannot be built (fail closed).
pub(crate) fn pruefsumme(inhalt: &Value) -> Option<String> {
    let text = formate::kette::kanonisch(inhalt).ok()?;
    Some(formate::kette::sha256_hex(text.as_bytes()))
}

/// The line that is due for `laden`, or `None` (contract 5, section 6.10, "Wer schreibt wann"):
///
/// - `letzte` is the last line of the two kinds in the chain, `letzte_geladen` the last line `vorgabe.geladen` (section 5.7).
/// - A loaded file gives a line exactly when `neu` differs from `neu` of `letzte_geladen`; so `neu` is never `alt`.
/// - A refused file gives a line unless `letzte` is already `vorgabe.abgelehnt` with the same `code` and the same `neu`.
/// - `alt` is `neu` of `letzte_geladen`, `null` without one.
///
/// The value holds `aktionsname`, `alt`, `code`, `ergebnis` and `neu`; the writer adds `fassung`, `vorher` and `zeit`.
pub(crate) fn zeile(
    laden: &Laden,
    letzte: Option<&Value>,
    letzte_geladen: Option<&Value>,
) -> Option<Value> {
    let alt = letzte_geladen
        .and_then(|z| z.get("neu"))
        .and_then(Value::as_str);
    match laden {
        Laden::Geladen { neu } => (alt != Some(neu.as_str())).then(|| {
            json!({"aktionsname": GELADEN, "alt": alt, "code": null, "ergebnis": "geladen", "neu": neu})
        }),
        Laden::Abgelehnt { code, neu } => {
            let gleich = letzte.is_some_and(|z| {
                z.get("aktionsname").and_then(Value::as_str) == Some(ABGELEHNT)
                    && z.get("code").and_then(Value::as_str) == Some(*code)
                    && z.get("neu") == Some(&neu.as_ref().map_or(Value::Null, |n| json!(n)))
            });
            (!gleich).then(|| {
                json!({"aktionsname": ABGELEHNT, "alt": alt, "code": code, "ergebnis": "abgelehnt", "neu": neu})
            })
        }
    }
}

/// Reads the chain of [`QUELLE`] in `ordner` (contract 5, section 5.7) and appends the line that is due for `laden` at `zeit_ms`
/// (section 5.3). `Ok` when the line stands in the chain or none was due.
///
/// # Errors
/// `Err` with the code of `formate` without a folder, for a break of the chain (also behind the last line of the two kinds), and when
/// the line cannot be written. The caller then lets the Firmenvorgabe not count ([`PROTOKOLL`]).
pub(crate) fn schreiben(ordner: Option<&str>, laden: &Laden, zeit_ms: i64) -> Result<(), String> {
    let ordner = Path::new(ordner.ok_or_else(|| "kein_ordner".to_owned())?);
    let lesen = |filter: &[(&str, Value)]| {
        formate::kette::letzte_zeile_der_art(ordner, QUELLE, formate::kette::NULL_HASH, filter)
            .map(|g| g.map(|g| g.zeile))
            .map_err(|f| f.code())
    };
    // only the two kinds stand in the source, so the last line of the source is the last line of the two kinds
    let letzte = lesen(&[])?;
    let letzte_geladen = lesen(&[("aktionsname", json!(GELADEN))])?;
    let Some(z) = zeile(laden, letzte.as_ref(), letzte_geladen.as_ref()) else {
        return Ok(());
    };
    formate::kette::anhaengen_zeile(ordner, QUELLE, zeit_ms, &z)
        .map(|_| ())
        .map_err(|f| f.code())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{ABGELEHNT, GELADEN, Laden, pruefsumme, zeile};

    fn h(c: char) -> String {
        c.to_string().repeat(64)
    }

    fn geladen(neu: &str) -> Value {
        json!({"aktionsname": GELADEN, "alt": null, "code": null, "ergebnis": "geladen", "neu": neu})
    }

    fn abgelehnt(code: &str, neu: Option<&str>) -> Value {
        json!({"aktionsname": ABGELEHNT, "alt": null, "code": code, "ergebnis": "abgelehnt", "neu": neu})
    }

    #[test]
    fn die_pruefsumme_ist_rfc_8785_der_ganzen_datei() {
        let a = json!({"werte": {"export_tor.entwurf_sperrt": true}, "admins": ["anna"], "leseklassen": []});
        let b = json!({"admins": ["anna"], "leseklassen": [], "werte": {"export_tor.entwurf_sperrt": true}});
        assert_eq!(
            pruefsumme(&a),
            pruefsumme(&b),
            "the order of the keys does not count"
        );
        // sha256 of `{"a":1}`
        assert_eq!(
            pruefsumme(&json!({"a": 1})).as_deref(),
            Some("015abd7f5cc57a2dd94b7590f04ad8084273905ee33ec5cebeae62276a97f862")
        );
        let ohne_werte = json!({"admins": ["anna"], "leseklassen": []});
        let aus = json!({"admins": ["anna"], "leseklassen": [], "werte": {"export_tor.entwurf_sperrt": false}});
        assert_ne!(pruefsumme(&a), pruefsumme(&ohne_werte), "werte counts");
        assert_ne!(
            pruefsumme(&a),
            pruefsumme(&aus),
            "a changed value gives another checksum"
        );
    }

    #[test]
    fn der_erste_start_schreibt_geladen_mit_alt_null() {
        let z = zeile(&Laden::Geladen { neu: h('a') }, None, None).expect("a line");
        assert_eq!(
            z,
            json!({"aktionsname": "vorgabe.geladen", "alt": null, "code": null, "ergebnis": "geladen", "neu": h('a')})
        );
    }

    #[test]
    fn ein_unveraenderter_neustart_schreibt_nichts() {
        let letzte = geladen(&h('a'));
        assert_eq!(
            zeile(
                &Laden::Geladen { neu: h('a') },
                Some(&letzte),
                Some(&letzte)
            ),
            None
        );
    }

    #[test]
    fn eine_andere_datei_schreibt_geladen_mit_dem_alten_neu() {
        let letzte = geladen(&h('a'));
        let z = zeile(
            &Laden::Geladen { neu: h('b') },
            Some(&letzte),
            Some(&letzte),
        )
        .expect("a line");
        assert_eq!(z["alt"], json!(h('a')));
        assert_eq!(z["neu"], json!(h('b')));
        assert_ne!(z["alt"], z["neu"]);
    }

    #[test]
    fn nach_einer_ablehnung_schreibt_dieselbe_datei_nichts() {
        // geladen a, then refused, then a again: `neu` would equal `alt`, which 6.10 forbids
        let g = geladen(&h('a'));
        let a = abgelehnt("firmenvorgabe.ladefehler", Some(&h('c')));
        assert_eq!(
            zeile(&Laden::Geladen { neu: h('a') }, Some(&a), Some(&g)),
            None
        );
    }

    #[test]
    fn eine_ablehnung_schreibt_einmal() {
        let g = geladen(&h('a'));
        let laden = Laden::Abgelehnt {
            code: "firmenvorgabe.ladefehler",
            neu: Some(h('c')),
        };
        let z = zeile(&laden, Some(&g), Some(&g)).expect("a line");
        assert_eq!(
            z,
            json!({"aktionsname": "vorgabe.abgelehnt", "alt": h('a'), "code": "firmenvorgabe.ladefehler", "ergebnis": "abgelehnt", "neu": h('c')})
        );
        let letzte = abgelehnt("firmenvorgabe.ladefehler", Some(&h('c')));
        assert_eq!(
            zeile(&laden, Some(&letzte), Some(&g)),
            None,
            "the same refusal"
        );
        // another code or another `neu` is another result
        let anders = abgelehnt("firmenvorgabe.datei_unsicher", Some(&h('c')));
        assert!(zeile(&laden, Some(&anders), Some(&g)).is_some());
        let andere_datei = abgelehnt("firmenvorgabe.ladefehler", Some(&h('d')));
        assert!(zeile(&laden, Some(&andere_datei), Some(&g)).is_some());
    }

    #[test]
    fn eine_unlesbare_datei_hat_neu_null() {
        let laden = Laden::Abgelehnt {
            code: "firmenvorgabe.datei_unsicher",
            neu: None,
        };
        let z = zeile(&laden, None, None).expect("a line");
        assert_eq!(z["neu"], Value::Null);
        assert_eq!(z["alt"], Value::Null);
        let letzte = abgelehnt("firmenvorgabe.datei_unsicher", None);
        assert_eq!(zeile(&laden, Some(&letzte), None), None);
        let mit = abgelehnt("firmenvorgabe.datei_unsicher", Some(&h('c')));
        assert!(
            zeile(&laden, Some(&mit), None).is_some(),
            "null is not a checksum"
        );
    }

    #[test]
    fn die_zeile_hat_genau_fuenf_felder_ohne_handelnd() {
        for z in [
            zeile(&Laden::Geladen { neu: h('a') }, None, None),
            zeile(
                &Laden::Abgelehnt {
                    code: "firmenvorgabe.ladefehler",
                    neu: None,
                },
                None,
                None,
            ),
        ] {
            let z = z.expect("a line");
            let mut felder: Vec<&String> = z.as_object().expect("object").keys().collect();
            felder.sort();
            assert_eq!(felder, ["aktionsname", "alt", "code", "ergebnis", "neu"]);
        }
    }

    /// A folder of its own below the temporary folder, removed at the end.
    struct Wegwerf(std::path::PathBuf);

    impl Wegwerf {
        fn neu(name: &str) -> Self {
            let p = std::env::temp_dir()
                .join(format!("dienst-vorgabezeile-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).expect("folder");
            Self(p)
        }

        fn text(&self) -> &str {
            self.0.to_str().expect("utf-8")
        }

        /// The lines of the source in the order of the chain (one month in these tests).
        fn zeilen(&self) -> Vec<Value> {
            let mut namen: Vec<_> = std::fs::read_dir(&self.0)
                .expect("folder")
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| {
                    n.starts_with("vorgabe-")
                        && std::path::Path::new(n)
                            .extension()
                            .is_some_and(|e| e == "jsonl")
                })
                .collect();
            namen.sort();
            namen
                .iter()
                .flat_map(|n| {
                    std::fs::read_to_string(self.0.join(n))
                        .expect("file")
                        .lines()
                        .map(|z| serde_json::from_str::<Value>(z).expect("json"))
                        .collect::<Vec<_>>()
                })
                .collect()
        }
    }

    impl Drop for Wegwerf {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const ZEIT: i64 = 1_796_400_000_000;

    #[test]
    fn die_kette_traegt_jede_aenderung_genau_einmal() {
        let ordner = Wegwerf::neu("aenderung");
        let erst = Laden::Geladen { neu: h('a') };
        assert_eq!(super::schreiben(Some(ordner.text()), &erst, ZEIT), Ok(()));
        assert_eq!(
            super::schreiben(Some(ordner.text()), &erst, ZEIT + 1),
            Ok(()),
            "an unchanged restart"
        );
        let zweit = Laden::Geladen { neu: h('b') };
        assert_eq!(
            super::schreiben(Some(ordner.text()), &zweit, ZEIT + 2),
            Ok(())
        );
        let abgelehnt = Laden::Abgelehnt {
            code: "firmenvorgabe.ladefehler",
            neu: None,
        };
        assert_eq!(
            super::schreiben(Some(ordner.text()), &abgelehnt, ZEIT + 3),
            Ok(())
        );
        assert_eq!(
            super::schreiben(Some(ordner.text()), &abgelehnt, ZEIT + 4),
            Ok(()),
            "the same refusal"
        );
        let zeilen = ordner.zeilen();
        let kurz: Vec<(Value, Value, Value)> = zeilen
            .iter()
            .map(|zeile| {
                (
                    zeile["aktionsname"].clone(),
                    zeile["alt"].clone(),
                    zeile["neu"].clone(),
                )
            })
            .collect();
        assert_eq!(
            kurz,
            vec![
                (json!(GELADEN), Value::Null, json!(h('a'))),
                (json!(GELADEN), json!(h('a')), json!(h('b'))),
                (json!(ABGELEHNT), json!(h('b')), Value::Null),
            ]
        );
        assert_eq!(zeilen[0]["fassung"], json!(2));
        assert_eq!(zeilen[0]["vorher"], json!(formate::kette::NULL_HASH));
        let mut felder: Vec<&String> = zeilen[2].as_object().expect("object").keys().collect();
        felder.sort();
        assert_eq!(
            felder,
            [
                "aktionsname",
                "alt",
                "code",
                "ergebnis",
                "fassung",
                "neu",
                "vorher",
                "zeit"
            ],
            "the closed form of 6.10"
        );
    }

    #[test]
    fn ohne_ordner_und_mit_gebrochener_kette_ist_es_ein_fehler() {
        let a = Laden::Geladen { neu: h('a') };
        assert!(super::schreiben(None, &a, ZEIT).is_err());
        let w = Wegwerf::neu("weg");
        let weg = w.0.join("fehlt");
        assert!(
            super::schreiben(weg.to_str(), &a, ZEIT).is_err(),
            "a missing folder"
        );
        let w = Wegwerf::neu("bruch");
        assert_eq!(super::schreiben(Some(w.text()), &a, ZEIT), Ok(()));
        let datei = std::fs::read_dir(&w.0)
            .expect("folder")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| {
                p.extension().is_some_and(|e| e == "jsonl")
                    && !p.to_string_lossy().ends_with(".anker.jsonl")
            })
            .expect("the month");
        let text = std::fs::read_to_string(&datei).expect("file");
        std::fs::write(&datei, text.replace(formate::kette::NULL_HASH, &h('f')))
            .expect("changed by hand");
        let vorher = std::fs::read(&datei).expect("file");
        assert!(
            super::schreiben(Some(w.text()), &Laden::Geladen { neu: h('b') }, ZEIT + 1).is_err(),
            "a break is an error"
        );
        assert_eq!(
            std::fs::read(&datei).expect("file"),
            vorher,
            "nothing written after a break"
        );
    }
}

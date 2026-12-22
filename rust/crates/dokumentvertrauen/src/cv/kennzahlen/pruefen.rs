//! `v27_cv.export_pruefen(d)` mit `_aggregat`: strenge Exportprüfung des CV3-Aggregats auf einer
//! Positivliste von Schlüsseln, Werten und Kleinzellen.
//!
//! `export_pruefen` gibt `Ok(true)` zurück, wenn Python das Aggregat annimmt, und `Ok(false)`, wenn Python
//! einen `ValueError` wirft. Die Brücke übergibt den Fall im zweiten Fall an Python, damit dessen Ausnahme
//! mit Text bleibt. `Err` heißt: eine andere Ausnahme oder eine Eingabe außerhalb der Nachbildung.

use std::collections::HashSet;
use std::sync::OnceLock;

use super::aggregat::{NAMEN, REFERENZEN, SPEICHER, pfad, schluessel};
use super::v26::{QUELLEN, ROLLEN, VORHERSAGEN};
use super::v27::FEHLER;
use crate::cv::bootstrap::metriken;
use crate::cv::folds::{BOOTSTRAP_SEED, FOLDS, SEED};
use crate::ml::KLASSEN;
use crate::regeln::dokument::wahr;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const SCHEMA: &str = "v27-cv3-1";
pub const ZEILEN_SCHEMA: &str = "v27-cv3-zeile-1";
pub const AKTIONEN: [&str; 6] = [
    "keine",
    "loeschen",
    "zusammenfuehren",
    "abwerten",
    "neu_konvertieren",
    "mensch",
];

/// `v25_cv._FELDER`.
const FELDER: &str = "zeilen primaer familien klassen alle_zeilen aktionen kandidaten sicherheit n fehlend \
    ausserhalb_klassenmenge abdeckung genauigkeit makro_f1_fest6 makro_f1_definiert klassen_definiert \
    klassen_ohne_support klassen_ohne_vorhersage je_klasse konfusion support vorhergesagt tp fp fn precision \
    recall f1 gold_paare kandidat aktion_uebereinstimmung entfernt entfernt_falsch falsch_je_zeile \
    falsche_eskalation fehlerquote_entfernen gold_entfernen gold_mensch mensch_rate mensch_recall \
    mensch_vorhergesagt n_mit_erwartung recall_entfernen matrix keine_problematisch basis variante \
    basis_mensch_recall mensch_nicht_schlechter keine_nicht_haeufiger zulaessig makro_f1 f1_konvertierung \
    recall_mensch a b differenz intervall95 ziehungen";
/// Zusätzliche Felder von `v27_cv._FELDER`.
const FELDER_V27: [&str; 12] = [
    "fehlerarten",
    "ansichten",
    "dokument",
    "familie",
    "einheiten",
    "aktion_nenner",
    "anzahl",
    "nenner",
    "anteil",
    "gepoolt",
    "je_fold",
    "dokumente",
];
const ZEILEN_SCHLUESSEL: [&str; 14] = [
    "schema",
    "variante",
    "folds",
    "seed",
    "bootstrap_seed",
    "kennzahlen",
    "fold_ergebnisse",
    "vergleiche",
    "aktionen_je_klasse",
    "fehlerarten",
    "ansichten",
    "zulaessig",
    "hybrid_aktion_ok",
    "dokument_sicherheit",
];
const GRUPPEN: [&str; 6] = [
    "kennzahlen",
    "vergleiche",
    "aktionen_je_klasse",
    "fehlerarten",
    "ansichten",
    "dokument_sicherheit",
];

/// Erlaubte Schlüssel der Aggregate: `_FELDER | _WERTE | _AKTIONSPAARE | SPEICHER` von `v27_cv`.
pub fn erlaubte_schluessel() -> &'static HashSet<String> {
    static MENGE: OnceLock<HashSet<String>> = OnceLock::new();
    MENGE.get_or_init(|| {
        let mut m: HashSet<String> = FELDER.split_whitespace().map(str::to_owned).collect();
        m.extend(FELDER_V27.iter().map(|s| (*s).to_owned()));
        m.extend(FEHLER.iter().map(|s| (*s).to_owned()));
        for scope in ["alle", "primaer"] {
            m.extend(metriken().into_iter().map(|k| format!("{k}_{scope}")));
        }
        m.extend(erlaubte_werte().iter().cloned());
        for a in AKTIONEN {
            for b in AKTIONEN.iter().copied().chain(["fehlend"]) {
                m.insert(format!("{a} → {b}"));
            }
        }
        m.extend(SPEICHER.iter().map(|s| (*s).to_owned()));
        m
    })
}

/// Erlaubte Texte: `_WERTE` von `v27_cv`.
pub fn erlaubte_werte() -> &'static HashSet<String> {
    static MENGE: OnceLock<HashSet<String>> = OnceLock::new();
    MENGE.get_or_init(|| {
        let mut m: HashSet<String> = KLASSEN.iter().map(|k| (*k).to_owned()).collect();
        m.extend(["unklar", "fehlend", "unbekannt", "P+S1", "<5"].map(str::to_owned));
        m.extend(NAMEN.iter().map(|n| (*n).to_owned()));
        m
    })
}

fn ungueltig(text: &str) -> Fehler {
    Fehler::neu(format!("ValueError: {text}"))
}

/// Die Schlüssel eines Abbilds, wenn alle Text sind; sonst ist das Abbild ungültig für die Positivlisten.
fn schluessel_von(w: &Wert) -> Ergebnis<Vec<&str>> {
    let Wert::Abbild(paare) = w else {
        return Err(ungueltig("kein dict"));
    };
    paare
        .iter()
        .map(|(k, _)| k.als_text().ok_or_else(|| ungueltig("Schlüssel ohne Text")))
        .collect()
}

/// `set(w) == set(soll)` für ein Abbild.
fn gleiche_schluessel(w: &Wert, soll: &[&str]) -> Ergebnis<bool> {
    let mut ist = schluessel_von(w)?;
    let mut erwartet: Vec<&str> = soll.to_vec();
    ist.sort_unstable();
    erwartet.sort_unstable();
    erwartet.dedup();
    Ok(ist == erwartet)
}

fn verlange(bedingung: bool, text: &str) -> Ergebnis<()> {
    if bedingung {
        Ok(())
    } else {
        Err(ungueltig(text))
    }
}

/// `x == n` in Python für Zahlen (`5.0 == 5`, `True == 1`).
fn gleich_ganz(w: &Wert, n: i64) -> bool {
    match w {
        Wert::Int(i) => *i == n,
        Wert::Float(x) => *x == n as f64,
        Wert::Bool(b) => i64::from(*b) == n,
        _ => false,
    }
}

fn ist_bool(w: &Wert) -> Ergebnis<bool> {
    match w {
        Wert::Bool(b) => Ok(*b),
        _ => Err(ungueltig("kein bool")),
    }
}

fn liste(w: &Wert) -> Ergebnis<&[Wert]> {
    match w {
        Wert::Liste(l) => Ok(l),
        _ => Err(ungueltig("keine Liste")),
    }
}

/// `_aggregat(d)`: Positivliste für Schlüssel, Texte, Kleinzellen und endliche Zahlen.
fn aggregat(d: &Wert) -> Ergebnis<()> {
    match d {
        Wert::Abbild(paare) => {
            let erlaubt = erlaubte_schluessel();
            for (k, _) in paare {
                verlange(
                    k.als_text().is_some_and(|t| erlaubt.contains(t)),
                    "Aggregatschluessel",
                )?;
            }
            paare.iter().try_for_each(|(_, v)| aggregat(v))
        }
        Wert::Liste(l) => l.iter().try_for_each(aggregat),
        Wert::Text(t) => verlange(erlaubte_werte().contains(t), "Aggregattext"),
        Wert::Int(i) => verlange(*i >= 5, "Kleinzelle ungeschuetzt"),
        Wert::Float(x) => verlange(x.is_finite(), "Aggregatwert"),
        Wert::Bool(_) | Wert::Null => Ok(()),
        _ => Err(ungueltig("Aggregatwert")),
    }
}

fn pruefe_zeile(z: &Wert) -> Ergebnis<()> {
    verlange(
        gleiche_schluessel(z, &ZEILEN_SCHLUESSEL)?,
        "Zeilenschluessel",
    )?;
    verlange(
        schluessel(z, "schema")?.als_text() == Some(ZEILEN_SCHEMA),
        "Zeilenschema",
    )?;
    verlange(gleich_ganz(schluessel(z, "folds")?, FOLDS as i64), "folds")?;
    verlange(gleich_ganz(schluessel(z, "seed")?, SEED), "seed")?;
    verlange(
        gleich_ganz(schluessel(z, "bootstrap_seed")?, BOOTSTRAP_SEED),
        "bootstrap_seed",
    )?;
    let folds = liste(schluessel(z, "fold_ergebnisse")?)?;
    verlange(folds.len() == FOLDS, "Foldzahl")?;
    ist_bool(schluessel(z, "zulaessig")?)?;
    ist_bool(schluessel(z, "hybrid_aktion_ok")?)?;
    for gruppe in GRUPPEN {
        let g = schluessel(z, gruppe)?;
        verlange(gleiche_schluessel(g, &SPEICHER)?, "Speicher")?;
        aggregat(g)?;
    }
    for sp in SPEICHER {
        let doc = pfad(z, &["dokument_sicherheit", sp])?;
        verlange(
            gleiche_schluessel(doc, &["gepoolt", "je_fold"])?,
            "Dokumenttor",
        )?;
        let je_fold = liste(schluessel(doc, "je_fold")?)?;
        verlange(je_fold.len() == FOLDS, "Dokumenttor je Fold")?;
        for s in std::iter::once(schluessel(doc, "gepoolt")?).chain(je_fold) {
            verlange(
                gleiche_schluessel(
                    s,
                    &["basis", "variante", "dokumente", "keine_nicht_haeufiger"],
                )?,
                "Dokumenttor",
            )?;
            ist_bool(schluessel(s, "keine_nicht_haeufiger")?)?;
        }
        let vergleich = pfad(z, &["vergleiche", sp])?;
        verlange(gleiche_schluessel(vergleich, &REFERENZEN)?, "Referenz")?;
        let metriken_soll = export_metriken();
        let soll: Vec<&str> = metriken_soll.iter().map(String::as_str).collect();
        for r in REFERENZEN {
            verlange(
                gleiche_schluessel(schluessel(vergleich, r)?, &soll)?,
                "Metrik",
            )?;
        }
        verlange(
            gleiche_schluessel(pfad(z, &["fehlerarten", sp])?, &FEHLER)?,
            "Fehlerarten",
        )?;
        verlange(
            gleiche_schluessel(pfad(z, &["ansichten", sp])?, &["dokument", "familie"])?,
            "Ansicht",
        )?;
    }
    for (fold, f) in folds.iter().enumerate() {
        verlange(
            gleiche_schluessel(f, &["fold", "speicher"])?,
            "Foldschluessel",
        )?;
        verlange(
            gleich_ganz(schluessel(f, "fold")?, fold as i64),
            "Foldnummer",
        )?;
        verlange(
            gleiche_schluessel(schluessel(f, "speicher")?, &SPEICHER)?,
            "Foldspeicher",
        )?;
        aggregat(schluessel(f, "speicher")?)?;
    }
    if wahr(schluessel(z, "zulaessig")?) {
        for sp in ["rag", "vault"] {
            let doc = pfad(z, &["dokument_sicherheit", sp])?;
            let tore = std::iter::once(schluessel(doc, "gepoolt")?)
                .chain(liste(schluessel(doc, "je_fold")?)?);
            for s in tore {
                verlange(
                    schluessel(s, "keine_nicht_haeufiger")? == &Wert::Bool(true),
                    "Dokumenttor abweichend",
                )?;
            }
            let mut checks = vec![pfad(z, &["kennzahlen", sp, "sicherheit"])?];
            for f in folds {
                checks.push(pfad(f, &["speicher", sp, "sicherheit"])?);
            }
            for s in checks {
                let ok = schluessel(s, "zulaessig")? == &Wert::Bool(true)
                    && schluessel(s, "entfernt_falsch")?.als_text() == Some("<5")
                    && schluessel(s, "mensch_nicht_schlechter")? == &Wert::Bool(true)
                    && schluessel(s, "keine_nicht_haeufiger")? == &Wert::Bool(true);
                verlange(ok, "Sicherheitskontrolle abweichend")?;
            }
        }
    }
    Ok(())
}

/// `cv2.EXPORT_METRIKEN`: `f"{m}_{scope}"` für `scope in (alle, primaer)` und jede Kennzahl.
pub fn export_metriken() -> Vec<String> {
    ["alle", "primaer"]
        .iter()
        .flat_map(|scope| metriken().into_iter().map(move |m| format!("{m}_{scope}")))
        .collect()
}

fn kern(d: &Wert) -> Ergebnis<()> {
    verlange(
        gleiche_schluessel(d, &["schema", "zeilen", "auswahl", "quellenkonfusion"])?,
        "Aggregat",
    )?;
    verlange(
        schluessel(d, "schema")?.als_text() == Some(SCHEMA),
        "Schema",
    )?;
    let auswahl = match schluessel(d, "auswahl")? {
        Wert::Null => None,
        Wert::Text(t) if NAMEN.contains(&t.as_str()) => Some(t.as_str()),
        _ => return Err(ungueltig("Auswahl")),
    };
    let zeilen = liste(schluessel(d, "zeilen")?)?;
    let namen: Vec<Option<&str>> = zeilen
        .iter()
        .map(|z| match z {
            Wert::Abbild(_) => Ok(z.feld("variante").and_then(Wert::als_text)),
            _ => Err(ungueltig("Zeile ohne dict")),
        })
        .collect::<Ergebnis<_>>()?;
    verlange(
        namen.len() == NAMEN.len() && namen.iter().zip(NAMEN).all(|(a, b)| *a == Some(b)),
        "Varianten",
    )?;
    for z in zeilen {
        pruefe_zeile(z)?;
    }
    if let Some(gewaehlt) = auswahl {
        let nach = |name: &str| {
            zeilen
                .iter()
                .find(|z| z.feld("variante").and_then(Wert::als_text) == Some(name))
        };
        let (Some(r_safe), Some(zeile)) = (nach("R_safe"), nach(gewaehlt)) else {
            return Err(ungueltig("Auswahl fehlt"));
        };
        let ok = wahr(schluessel(r_safe, "zulaessig")?)
            && wahr(schluessel(zeile, "zulaessig")?)
            && wahr(schluessel(zeile, "hybrid_aktion_ok")?);
        verlange(ok, "Auswahl unzulaessig")?;
    }
    let varianten: Vec<&str> = match auswahl {
        None | Some("R_safe") => vec!["R_safe"],
        Some(g) => vec!["R_safe", g],
    };
    let mut erwartet: HashSet<(&str, &str, &str, &str)> = HashSet::new();
    for n in &varianten {
        for sp in ["rag", "vault"] {
            for r in ROLLEN {
                for q in QUELLEN {
                    erwartet.insert((*n, sp, r, q));
                }
            }
        }
    }
    let mut gesehen: HashSet<(&str, &str, &str, &str)> = HashSet::new();
    for z in liste(schluessel(d, "quellenkonfusion")?)? {
        verlange(
            gleiche_schluessel(z, &["variante", "speicher", "rolle", "quelle", "matrix"])?,
            "Quellkonfusion",
        )?;
        let text = |n: &str| schluessel(z, n).map(Wert::als_text);
        let (Some(v), Some(sp), Some(r), Some(q)) = (
            text("variante")?,
            text("speicher")?,
            text("rolle")?,
            text("quelle")?,
        ) else {
            return Err(ungueltig("Quellkonfusion"));
        };
        let key = (v, sp, r, q);
        let matrix = schluessel(z, "matrix")?;
        verlange(
            erwartet.contains(&key) && !gesehen.contains(&key),
            "unbekannte oder wiederholte Quellkonfusion",
        )?;
        verlange(gleiche_schluessel(matrix, &KLASSEN)?, "Quellkonfusion")?;
        gesehen.insert(key);
        let Wert::Abbild(zeilen_matrix) = matrix else {
            return Err(ungueltig("matrix"));
        };
        for (_, row) in zeilen_matrix {
            verlange(gleiche_schluessel(row, &VORHERSAGEN)?, "Quellkonfusion")?;
            let Wert::Abbild(zellen) = row else {
                return Err(ungueltig("zeile"));
            };
            for (_, n) in zellen {
                let ok = n.als_text() == Some("<5") || matches!(n, Wert::Int(i) if *i >= 5);
                verlange(ok, "Quellkleinzelle ungeschuetzt")?;
            }
        }
    }
    verlange(gesehen == erwartet, "Quellkonfusion fehlt")
}

/// `True`, wenn `v27_cv.export_pruefen` das Aggregat annimmt; `False` bei `ValueError`.
pub fn export_pruefen(d: &Wert) -> Ergebnis<bool> {
    match kern(d) {
        Ok(()) => Ok(true),
        Err(f) if f.0.starts_with("ValueError") => Ok(false),
        Err(f) => Err(f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Wert {
        Wert::Text(s.to_owned())
    }

    #[test]
    fn positivlisten_haben_die_erwartete_groesse() {
        // 6 Grundkennzahlen und 18 Klassenkennzahlen, je mit `alle` und `primaer`.
        assert_eq!(export_metriken().len(), 48);
        let schluessel = erlaubte_schluessel();
        assert!(schluessel.contains("makro_f1_alle") && schluessel.contains("recall_ok_primaer"));
        assert!(
            schluessel.contains("keine → fehlend")
                && schluessel.contains("rag")
                && schluessel.contains("ok")
        );
        assert!(!schluessel.contains("fehlend → keine"));
        assert!(erlaubte_werte().contains("<5") && erlaubte_werte().contains("H2_safe"));
    }

    #[test]
    fn aggregat_prueft_schluessel_texte_kleinzellen_und_zahlen() {
        let gut = Wert::abbild([
            ("n", Wert::Int(5)),
            ("makro_f1", Wert::Float(0.5)),
            ("zulaessig", Wert::Bool(true)),
        ]);
        assert!(aggregat(&gut).is_ok());
        for schlecht in [
            Wert::abbild([("zusatz", Wert::Int(9))]),
            Wert::abbild([("n", Wert::Int(4))]),
            Wert::abbild([("n", text("hallo"))]),
            Wert::abbild([("n", Wert::Float(f64::INFINITY))]),
            Wert::abbild([("n", Wert::Tupel(vec![]))]),
            Wert::abbild([("n", Wert::Liste(vec![text("ok"), Wert::Int(3)]))]),
        ] {
            assert!(aggregat(&schlecht).is_err(), "{schlecht:?}");
        }
        assert!(
            aggregat(&Wert::abbild([(
                "n",
                Wert::Liste(vec![text("ok"), text("<5"), Wert::Null])
            )]))
            .is_ok()
        );
    }

    #[test]
    fn ungueltiges_oberstes_aggregat_ist_false() {
        assert!(!export_pruefen(&Wert::abbild([("schema", text("x"))])).unwrap());
        assert!(!export_pruefen(&Wert::Int(1)).unwrap());
        let leer = Wert::abbild([
            ("schema", text(SCHEMA)),
            ("zeilen", Wert::Liste(vec![])),
            ("auswahl", Wert::Null),
            ("quellenkonfusion", Wert::Liste(vec![])),
        ]);
        assert!(!export_pruefen(&leer).unwrap());
    }
}

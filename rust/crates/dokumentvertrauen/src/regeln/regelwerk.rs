//! Regeln für Duplikat, Generierung, Konvertierung, Struktur, Linie und Alter (`processors/vertrauen/regeln.py`).

use std::collections::{BTreeSet, HashMap};

use super::befund::Befund;
use super::datum::Datum;
use super::dokument::{AlterSchluessel, Dokument};
use super::schalter::Schalter;
use super::struktur;
use super::textbefund::{
    Schwellen, TABELLE_SCHWELLE, UNLESBAR_SCHWELLE, WORTSALAT_SCHWELLE, textbefund,
};
use crate::k1::{self, Wortliste};
use crate::k2::modell::Modelldatei;
use crate::k2::{self, NGRAMM_SIGMA};
use crate::paare::kandidaten::{Bestand, Paar, datei_von};
use crate::paare::normalisierung::{gleiche_herkunft, norm_hash, normalisiere};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const ALTER_JE_JAHR: f64 = 0.05;
pub const ALTER_MINDESTFAKTOR: f64 = 0.7;

/// Aus der Kalibrierung gebaute Modelle für K1 und K2 (ohne Modell bleibt das Merkmal inaktiv).
#[derive(Default)]
pub struct Modelle<'a> {
    pub wortliste: Option<&'a Wortliste>,
    pub ngramm: Option<&'a Modelldatei>,
}

/// `int(text)` für ASCII-Ziffern mit Vorzeichen, Leerraum und Unterstrichen zwischen Ziffern.
fn python_int(text: &str) -> Option<i128> {
    let t = crate::python::text::strip(text);
    let (negativ, ziffern) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let gueltig = !ziffern.is_empty()
        && !ziffern.starts_with('_')
        && !ziffern.ends_with('_')
        && !ziffern.contains("__")
        && ziffern.chars().all(|c| c.is_ascii_digit() || c == '_');
    if !gueltig {
        return None;
    }
    let wert: i128 = ziffern.replace('_', "").parse().ok()?;
    Some(if negativ { -wert } else { wert })
}

/// `_id_sortierung`: `(datei, int(index))` aus `datei#index`.
fn id_sortierung(chunk_id: &str) -> Ergebnis<(&str, i128)> {
    let (datei, index) = chunk_id.rsplit_once('#').unwrap_or(("", chunk_id));
    let n = python_int(index).ok_or_else(|| Fehler::neu("ValueError: ungültige Chunk-ID"))?;
    Ok((datei, n))
}

fn text_wert(w: Option<&Wert>) -> Option<String> {
    match w {
        Some(Wert::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

pub fn regel_generiert(
    d: &Dokument,
    bestand: &Bestand,
    befunde: &mut [Befund],
    schalter: &Schalter,
) {
    if !d.ist_generiert() {
        return;
    }
    let generator = text_wert(d.h("generiert").and_then(|g| g.feld("generator")));
    for c in &d.chunks {
        let nr = bestand.nach_id[c.chunk_id.as_str()];
        let b = &mut befunde[nr];
        b.merke("generiert");
        b.setze(
            schalter,
            "generiert",
            0.95,
            "regel:generiert",
            "keine",
            &[],
            generator.clone(),
            None,
            None,
        );
    }
}

pub fn regel_konvertierung(
    d: &Dokument,
    bestand: &Bestand,
    befunde: &mut [Befund],
    schalter: &Schalter,
    modelle: &Modelle,
) -> Ergebnis<()> {
    let guete = match d.k("guete") {
        Some(Wert::Text(g)) => Some(g.as_str()),
        _ => None,
    };
    let k1 = schalter.aktiv("K1");
    let ngramm = if schalter.aktiv("K2") {
        modelle.ngramm
    } else {
        None
    };
    let wortliste = if k1 { modelle.wortliste } else { None };
    let schwellen = Schwellen {
        unlesbar: schalter.schwelle("UNLESBAR_SCHWELLE", UNLESBAR_SCHWELLE),
        tabelle: schalter.schwelle("TABELLE_SCHWELLE", TABELLE_SCHWELLE),
        wortsalat: schalter.schwelle("WORTSALAT_SCHWELLE", WORTSALAT_SCHWELLE),
    };
    for c in &d.chunks {
        let mut gruende: Vec<String> = textbefund(&c.text, &schwellen)
            .into_iter()
            .map(str::to_owned)
            .collect();
        if k1 {
            let gruende_k1 = k1::k1_gruende(&c.text, wortliste, |n, s| schalter.schwelle(n, s));
            gruende.extend(gruende_k1.into_iter().map(str::to_owned));
        }
        if let Some(modell) = ngramm
            && k2::k2_auffaellig(&c.text, modell, schalter.schwelle("K2_SIGMA", NGRAMM_SIGMA))?
        {
            gruende.push("k2_ngramm_auffaellig".to_owned());
        }
        if let Some(g @ ("POOR" | "FAIR")) = guete {
            gruende.insert(0, format!("guete_{}", g.to_lowercase()));
        }
        if gruende.is_empty() {
            continue;
        }
        let mut konfidenz = if guete == Some("POOR") || gruende.len() > 1 {
            0.9
        } else {
            0.7
        };
        if gruende == ["k2_ngramm_auffaellig"] {
            konfidenz = 0.6;
        }
        let b = &mut befunde[bestand.nach_id[c.chunk_id.as_str()]];
        for g in &gruende {
            b.merke(g);
        }
        // Nur K-Gründe: die Regel-ID gehört dem Hebel, damit seine Abdeckung getrennt messbar ist.
        let regel = gruende
            .iter()
            .all(|g| g.starts_with("k1_") || g.starts_with("k2_"))
            .then(|| {
                let praefixe: BTreeSet<String> =
                    gruende.iter().map(|g| g[..2].to_uppercase()).collect();
                praefixe.into_iter().collect::<Vec<_>>().join("+")
            });
        b.setze(
            schalter,
            "konvertierung_schlecht",
            konfidenz,
            "regel:konvertierung",
            "neu_konvertieren",
            &[],
            Some(gruende.join(", ")),
            regel.as_deref(),
            None,
        );
    }
    Ok(())
}

fn maximum(werte: impl Iterator<Item = AlterSchluessel>) -> Option<AlterSchluessel> {
    let mut beste: Option<AlterSchluessel> = None;
    for w in werte {
        if beste.is_none_or(|b| w > b) {
            beste = Some(w);
        }
    }
    beste
}

/// Behält bei gleichem Inhalt die neueste Datei, bei Gleichstand die kleinere Chunk-ID.
pub fn regel_duplikat(
    dokumente: &[Dokument],
    bestand: &Bestand,
    befunde: &mut [Befund],
    schalter: &Schalter,
) -> Ergebnis<()> {
    let nach_datei: HashMap<&str, usize> = dokumente
        .iter()
        .enumerate()
        .map(|(i, d)| (d.datei.as_str(), i))
        .collect();
    let schluessel: Vec<AlterSchluessel> =
        dokumente.iter().map(Dokument::alter_schluessel).collect();
    let d27 = schalter.aktiv("D27");
    type Gruppe = ((String, String, String), Vec<usize>);
    let mut gruppen: Vec<Gruppe> = Vec::new();
    let mut stelle: HashMap<(String, String, String), usize> = HashMap::new();
    for d in dokumente {
        for c in &d.chunks {
            let hash = norm_hash(&c.text, d27);
            let schl = if d27 {
                if !gleiche_herkunft(d, d) {
                    continue;
                }
                let (Some(Wert::Text(sys)), Some(Wert::Text(quelle))) =
                    (d.h("system"), d.h("quelle_id"))
                else {
                    return Err(Fehler::neu("KeyError: herkunft"));
                };
                (sys.clone(), quelle.clone(), hash)
            } else {
                (String::new(), String::new(), hash)
            };
            let nr = bestand.nach_id[c.chunk_id.as_str()];
            match stelle.get(&schl) {
                Some(&i) => gruppen[i].1.push(nr),
                None => {
                    stelle.insert(schl.clone(), gruppen.len());
                    gruppen.push((schl, vec![nr]));
                }
            }
        }
    }
    let doc_von = |nr: usize| -> Ergebnis<usize> {
        let datei = &bestand.chunk(nr).datei;
        nach_datei
            .get(datei.as_str())
            .copied()
            .ok_or_else(|| Fehler::neu("KeyError: datei"))
    };
    for (_, gruppe) in &gruppen {
        let mut dateien: Vec<&str> = gruppe
            .iter()
            .map(|&nr| bestand.chunk(nr).datei.as_str())
            .collect();
        dateien.sort_unstable();
        dateien.dedup();
        if dateien.len() < 2 {
            continue;
        }
        let mut aelter = Vec::with_capacity(gruppe.len());
        for &nr in gruppe {
            aelter.push(schluessel[doc_von(nr)?]);
        }
        let neueste = maximum(aelter.iter().copied()).ok_or_else(|| Fehler::neu("leere Gruppe"))?;
        let mut gewinner: Option<(usize, (&str, i128))> = None;
        for (&nr, schl) in gruppe.iter().zip(&aelter) {
            if *schl != neueste {
                continue;
            }
            let id = id_sortierung(&bestand.chunk(nr).chunk_id)?;
            if gewinner.is_none_or(|(_, g)| id < g) {
                gewinner = Some((nr, id));
            }
        }
        let (gewinner, _) = gewinner.ok_or_else(|| Fehler::neu("kein Gewinner"))?;
        let g = bestand.chunk(gewinner);
        for &nr in gruppe {
            let c = bestand.chunk(nr);
            if c.chunk_id == g.chunk_id || c.datei == g.datei {
                continue;
            }
            if d27 && normalisiere(&c.text, true) != normalisiere(&g.text, true) {
                continue;
            }
            befunde[nr].setze(
                schalter,
                "duplikat",
                0.99,
                "regel:duplikat",
                "loeschen",
                std::slice::from_ref(&g.chunk_id),
                Some("gleicher Inhalt".to_owned()),
                None,
                None,
            );
        }
    }
    Ok(())
}

/// Wie `wende_regeln_an`: Generierung und Konvertierung je Dokument, dann Duplikate.
pub fn wende_regeln_an(
    dokumente: &[Dokument],
    bestand: &Bestand,
    befunde: &mut [Befund],
    schalter: &Schalter,
    modelle: &Modelle,
) -> Ergebnis<()> {
    for d in dokumente {
        regel_generiert(d, bestand, befunde, schalter);
        regel_konvertierung(d, bestand, befunde, schalter, modelle)?;
    }
    regel_duplikat(dokumente, bestand, befunde, schalter)
}

fn tag(d: Option<Datum>) -> Option<(i32, u32, u32)> {
    d.map(|d| (d.jahr, d.monat, d.tag))
}

/// K3: markiert den Chunk eines Paares als Konvertierungsschaden, dem gegenüber dem Gegenstück Zahlen, Zellen oder
/// Zeilen fehlen. Nur Paare verschiedener Dateien mit gleichem Datum (oder ohne Datum).
pub fn regel_struktur(
    dokumente: &[Dokument],
    bestand: &Bestand,
    paare: &[Paar],
    befunde: &mut [Befund],
    schalter: &Schalter,
) -> Ergebnis<()> {
    let nach_datei: HashMap<&str, &Dokument> =
        dokumente.iter().map(|d| (d.datei.as_str(), d)).collect();
    let hole = |id: &str| {
        nach_datei
            .get(datei_von(id))
            .copied()
            .ok_or_else(|| Fehler::neu("KeyError: datei"))
    };
    for p in paare {
        if p.gruende.contains("hash") {
            continue;
        }
        let (da, db) = (hole(&p.a)?, hole(&p.b)?);
        let (ta, tb) = (tag(da.datum_von()), tag(db.datum_von()));
        if da.datei == db.datei || (ta.is_some() && tb.is_some() && ta != tb) {
            continue;
        }
        for (x, y) in [(&p.a, &p.b), (&p.b, &p.a)] {
            let nummer = |id: &str| {
                bestand
                    .nach_id
                    .get(id)
                    .copied()
                    .ok_or_else(|| Fehler::neu("KeyError: chunk_id"))
            };
            let (nx, ny) = (nummer(x)?, nummer(y)?);
            let gruende =
                struktur::verlust(&bestand.chunk(nx).text, &bestand.chunk(ny).text, schalter);
            if gruende.is_empty() {
                continue;
            }
            let b = &mut befunde[nx];
            for g in &gruende {
                b.merke(g);
            }
            if b.klasse != "konvertierung_schlecht" {
                b.setze(
                    schalter,
                    "konvertierung_schlecht",
                    0.7,
                    "regel:struktur",
                    "neu_konvertieren",
                    std::slice::from_ref(y),
                    Some(gruende.join(", ")),
                    Some("K3"),
                    None,
                );
            }
        }
    }
    Ok(())
}

/// Mindert den Faktor je Jahr seit dem fachlichen Datum, nie unter den Mindestfaktor.
pub fn alter_faktor(d: &Dokument, jetzt: &Datum) -> f64 {
    let Some(datum) = d.datum_von() else {
        return 1.0;
    };
    let jahre = (datum.tage_bis(jetzt) as f64 / 365.25).max(0.0);
    (1.0 - ALTER_JE_JAHR * jahre).max(ALTER_MINDESTFAKTOR)
}

/// Findet möglicherweise abgelöste Paare derselben Herkunftslinie mit älterer Fassung zuerst.
pub fn regel_linie(dokumente: &[Dokument], paare: &[Paar]) -> Ergebnis<BTreeSet<(String, String)>> {
    let nach_datei: HashMap<&str, &Dokument> =
        dokumente.iter().map(|d| (d.datei.as_str(), d)).collect();
    let mut verdacht = BTreeSet::new();
    for p in paare {
        if !p.gruende.contains("linie") {
            continue;
        }
        let hole = |id: &str| {
            nach_datei
                .get(datei_von(id))
                .copied()
                .ok_or_else(|| Fehler::neu("KeyError: datei"))
        };
        let (ka, kb) = (
            hole(&p.a)?.alter_schluessel(),
            hole(&p.b)?.alter_schluessel(),
        );
        if ka < kb {
            verdacht.insert((p.a.clone(), p.b.clone()));
        } else if kb < ka {
            verdacht.insert((p.b.clone(), p.a.clone()));
        }
    }
    Ok(verdacht)
}

//! Regellauf über einen Bestand: Kandidatenpaare, Regeln und Paarurteile ohne Schreib- und Netzstufe
//! (`evaluation/messung/v25_cv.regellauf`).

use std::collections::BTreeMap;

use super::befund::{Befund, Spur};
use super::dokument::Dokument;
use super::regelwerk::{Modelle, wende_regeln_an};
use super::schalter::Schalter;
use super::urteil::{Eingabe, RegelUrteiler, wende_an};
use crate::paare::kandidaten::{Bestand, Paar, datei_von, kandidaten};
use crate::python::gleitkomma::runde;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// `max_llm_paare` des Regellaufs: mehr Paare brechen ab (`Regelurteile fehlen`).
const MAX_PAARE: usize = 100_000;

/// Ergebniszeile je Chunk wie in `regellauf` (`vorh[cid]`).
#[derive(Debug, Clone, PartialEq)]
pub struct Zeile {
    pub chunk_id: String,
    pub datei: String,
    pub speicher: Wert,
    pub klasse: &'static str,
    pub aktion: &'static str,
    pub konfidenz: f64,
    pub entschieden_von: String,
    pub regel_id: String,
    pub regel_spur: Vec<Spur>,
    pub bezug: Vec<String>,
    pub merkmale: Vec<String>,
}

pub struct Lauf {
    pub urteile: Vec<Zeile>,
    pub paare: Vec<Paar>,
}

/// Offene Paare mit älterer Fassung als A; gleiche Herkunftslinien zuerst (`_llm_paare`).
fn ausgewaehlte_paare(
    paare: &[Paar],
    bestand: &Bestand,
    befunde: &[Befund],
    dokumente: &[Dokument],
) -> Ergebnis<Vec<(usize, usize)>> {
    let nach_datei: BTreeMap<&str, &Dokument> =
        dokumente.iter().map(|d| (d.datei.as_str(), d)).collect();
    let mut auswahl: Vec<(bool, f64, &str, &str)> = Vec::new();
    for p in paare {
        let (ba, bb) = (
            &befunde[bestand.nach_id[p.a.as_str()]],
            &befunde[bestand.nach_id[p.b.as_str()]],
        );
        if ba.klasse == "duplikat" || bb.klasse == "duplikat" || p.gruende.contains("hash") {
            continue;
        }
        if ba.klasse == "konvertierung_schlecht" || bb.klasse == "konvertierung_schlecht" {
            continue;
        }
        let hole = |id: &str| {
            nach_datei
                .get(datei_von(id))
                .copied()
                .ok_or_else(|| Fehler::neu("KeyError: datei"))
        };
        let (da, db) = (hole(&p.a)?, hole(&p.b)?);
        let (a, b) = if da.alter_schluessel() <= db.alter_schluessel() {
            (&p.a, &p.b)
        } else {
            (&p.b, &p.a)
        };
        let staerke = p.jaccard.max(p.kosinus.unwrap_or(0.0));
        auswahl.push((!p.gruende.contains("linie"), -staerke, a, b));
    }
    auswahl.sort_by(|x, y| {
        x.0.cmp(&y.0)
            .then(x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| x.2.cmp(y.2))
            .then_with(|| x.3.cmp(y.3))
    });
    if auswahl.len() > MAX_PAARE {
        return Err(Fehler::neu("RuntimeError: Regelurteile fehlen"));
    }
    Ok(auswahl
        .into_iter()
        .map(|(_, _, a, b)| (bestand.nach_id[a], bestand.nach_id[b]))
        .collect())
}

/// `regellauf(dokumente, zuordnung, namen, modelle, schwellen)`; die Schalter samt Schwellen liegen in `schalter`.
pub fn regellauf(
    dokumente: &[Dokument],
    zuordnung: &BTreeMap<String, Wert>,
    schalter: &Schalter,
    modelle: &Modelle,
) -> Ergebnis<Lauf> {
    let (bestand, mut intern) = Bestand::neu(dokumente)?;
    let paare = kandidaten(&bestand, schalter, None)?;
    let mut befunde: Vec<Befund> = (0..bestand.chunks.len())
        .map(|nr| Befund::neu(bestand.id(nr)))
        .collect();
    wende_regeln_an(dokumente, &bestand, &mut befunde, schalter, modelle)?;
    let liste = ausgewaehlte_paare(&paare, &bestand, &befunde, dokumente)?;
    let datum: BTreeMap<&str, _> = dokumente
        .iter()
        .map(|d| (d.datei.as_str(), d.datum_urteil()))
        .collect();
    let urteiler = RegelUrteiler { schalter };
    for (a, b) in liste {
        let eingabe = |nr: usize| -> Eingabe<'_> {
            let c = bestand.chunk(nr);
            let (d, _) = bestand.chunks[nr];
            Eingabe {
                text: &c.text,
                schindeln: &bestand.mengen[nr],
                quelle_id: d.h("quelle_id"),
                datum: datum[d.datei.as_str()],
            }
        };
        let (ea, eb) = (eingabe(a), eingabe(b));
        let u = urteiler.entscheide(&ea, &eb, &mut intern)?;
        wende_an(&u, a, b, &mut befunde, schalter);
    }
    let mut zeilen: Vec<Zeile> = Vec::with_capacity(befunde.len());
    for b in befunde {
        let datei = datei_von(&b.chunk_id).to_owned();
        let speicher = zuordnung
            .get(&datei)
            .cloned()
            .ok_or_else(|| Fehler::neu(format!("KeyError: {datei}")))?;
        let regel_id = b
            .regel_id
            .clone()
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| b.entschieden_von.clone());
        zeilen.push(Zeile {
            chunk_id: b.chunk_id,
            datei,
            speicher,
            klasse: b.klasse,
            aktion: b.aktion,
            konfidenz: runde(b.konfidenz, 4),
            entschieden_von: b.entschieden_von,
            regel_id,
            regel_spur: b.spur,
            bezug: b.bezug,
            merkmale: b.merkmale,
        });
    }
    zeilen.sort_by(|a, b| a.chunk_id.cmp(&b.chunk_id));
    Ok(Lauf {
        urteile: zeilen,
        paare,
    })
}

fn texte(liste: &[String]) -> Wert {
    Wert::Liste(liste.iter().cloned().map(Wert::Text).collect())
}

impl Lauf {
    /// `{"urteile": {...}, "paare": [...]}` im Wertemodell des Prüfstands.
    pub fn als_wert(&self) -> Wert {
        let urteile = self
            .urteile
            .iter()
            .map(|z| {
                let spur = z
                    .regel_spur
                    .iter()
                    .map(|(r, k, a, ok)| {
                        Wert::Tupel(vec![
                            Wert::Text(r.clone()),
                            Wert::Text((*k).to_owned()),
                            Wert::Text((*a).to_owned()),
                            Wert::Bool(*ok),
                        ])
                    })
                    .collect();
                let eintrag = Wert::abbild([
                    ("chunk_id", Wert::Text(z.chunk_id.clone())),
                    ("datei", Wert::Text(z.datei.clone())),
                    ("speicher", z.speicher.clone()),
                    ("klasse", Wert::Text(z.klasse.to_owned())),
                    ("aktion", Wert::Text(z.aktion.to_owned())),
                    ("konfidenz", Wert::Float(z.konfidenz)),
                    ("entschieden_von", Wert::Text(z.entschieden_von.clone())),
                    ("regel_id", Wert::Text(z.regel_id.clone())),
                    ("regel_spur", Wert::Liste(spur)),
                    ("bezug", texte(&z.bezug)),
                    ("merkmale", texte(&z.merkmale)),
                ]);
                (Wert::Text(z.chunk_id.clone()), eintrag)
            })
            .collect();
        let paare = self.paare.iter().map(Paar::als_wert).collect();
        Wert::abbild([
            ("urteile", Wert::Abbild(urteile)),
            ("paare", Wert::Liste(paare)),
        ])
    }
}

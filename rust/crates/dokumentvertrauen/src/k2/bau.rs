//! `baue_ngramm`: Modell aus Kalibrierungs-ok-Texten mit Referenzstatistik aus einem Halbmodell.

use formate::kette::sha256_hex;
use rustc_hash::FxHashMap;

use super::modell::{Ngramm, Referenz};
use super::{START, normalisierung::normalisiere_zeichen};
use crate::python::gleitkomma;
use crate::vertrag::Ergebnis;
use crate::vertrag::wert::Wert;

/// Gebautes Modell samt Referenzstatistik.
pub struct Gebaut {
    pub modell: Ngramm,
    pub referenz: Referenz,
}

fn zaehle<'a>(
    texte: impl IntoIterator<Item = &'a str>,
    ordnungen: &[usize],
    min_haeufigkeit: u64,
) -> Vec<(usize, FxHashMap<String, u64>)> {
    let versatz = ordnungen.iter().max().map_or(0, |n| n - 1);
    let mut zaehler: Vec<(usize, FxHashMap<String, u64>)> = ordnungen
        .iter()
        .map(|&n| (n, FxHashMap::default()))
        .collect();
    for text in texte {
        let mut t = String::new();
        t.extend(std::iter::repeat_n(START, versatz));
        t.push_str(&normalisiere_zeichen(text));
        let grenzen: Vec<usize> = t
            .char_indices()
            .map(|(b, _)| b)
            .chain(std::iter::once(t.len()))
            .collect();
        for (n, z) in &mut zaehler {
            for i in 0..(grenzen.len() - 1).saturating_sub(*n - 1) {
                let gramm = &t[grenzen[i]..grenzen[i + *n]];
                match z.get_mut(gramm) {
                    Some(anzahl) => *anzahl += 1,
                    None => {
                        z.insert(gramm.to_owned(), 1);
                    }
                }
            }
        }
    }
    for (n, z) in &mut zaehler {
        if *n >= 4 {
            z.retain(|_, c| *c >= min_haeufigkeit);
        }
    }
    zaehler
}

fn gerades_anfangsbyte(text: &str) -> bool {
    u8::from_str_radix(&sha256_hex(text.as_bytes())[..2], 16).is_ok_and(|byte| byte % 2 == 0)
}

/// Wie `baue_ngramm` in Python; die Reihenfolge der Texte ist ohne Einfluss.
pub fn baue_ngramm(texte: &[&str], ordnungen: &[usize], min_haeufigkeit: u64) -> Ergebnis<Gebaut> {
    let mut texte: Vec<&str> = texte.to_vec();
    texte.sort_unstable();
    texte.dedup();
    let mut ordnungen = ordnungen.to_vec();
    ordnungen.sort_unstable();
    ordnungen.dedup();
    let (halb, rest): (Vec<&str>, Vec<&str>) =
        texte.iter().copied().partition(|t| gerades_anfangsbyte(t));
    let mut referenz = Referenz::leer();
    if !halb.is_empty() && !rest.is_empty() {
        let probe = Ngramm::neu(zaehle(halb.iter().copied(), &ordnungen, min_haeufigkeit))?;
        let werte: Vec<f64> = rest
            .iter()
            .filter_map(|t| probe.bits_je_zeichen(t))
            .collect();
        if werte.len() >= 3 {
            let n = werte.len() as f64;
            let mittel = gleitkomma::summe(werte.iter().copied()) / n;
            let abstaende = werte.iter().map(|w| gleitkomma::quadrat(w - mittel));
            let streuung = (gleitkomma::summe(abstaende) / n).sqrt();
            referenz = Referenz {
                n: Wert::Int(werte.len() as i64),
                mittel: Wert::Float(gleitkomma::runde(mittel, 6)),
                streuung: Wert::Float(gleitkomma::runde(streuung, 6)),
            };
        }
    }
    let modell = Ngramm::neu(zaehle(texte.iter().copied(), &ordnungen, min_haeufigkeit))?;
    Ok(Gebaut { modell, referenz })
}

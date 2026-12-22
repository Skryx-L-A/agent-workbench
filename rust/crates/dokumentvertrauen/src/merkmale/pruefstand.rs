//! Einheiten `merkmale.v25`, `merkmale.v28_text` und `merkmale.v28_kontext` für den nativen Prüfstand.

use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::v25::{Konfig, exportiere};
use super::v28::{REFERENZ, STATISCH, eigene, mit_referenz, statisch};
use crate::k1::Wortliste;
use crate::k2::modell::Modelldatei;
use crate::paare::kandidaten::{Paar, datei_von};
use crate::pruefstand::Vorrat;
use crate::regeln::dokument::Dokument;
use crate::regeln::regelwerk::Modelle;
use crate::regeln::schalter::Schalter;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Einheiten dieses Pakets.
pub const EINHEITEN: [&str; 3] = ["merkmale.v25", "merkmale.v28_text", "merkmale.v28_kontext"];

/// Name des gemeinsamen Assets der Phase-0-Aufnahme mit Wortliste und n-Gramm-Modell.
const ASSET_MODELLE: &str = "k1_k2";
const PRAEFIX: &str = "merkmale_";

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
}

/// Welche Assets die gewählten Einheiten brauchen (`gewaehlt` fragt nach der Einheit).
///
/// Kandidatenlisten und Modelle weiterer Fälle tragen den Namensanfang `merkmale_`.
pub fn braucht_asset(name: &str, gewaehlt: &impl Fn(&str) -> bool) -> bool {
    match name {
        "dokumente" => gewaehlt("merkmale.v25") || gewaehlt("merkmale.v28_kontext"),
        "wahrheit" => gewaehlt("merkmale.v28_kontext"),
        "basispaare" | "v25paare" => gewaehlt("merkmale.v25"),
        _ => name.starts_with(PRAEFIX) && gewaehlt("merkmale.v25"),
    }
}

fn eingabe_text<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    eingabe
        .feld(name)
        .and_then(Wert::als_text)
        .ok_or_else(|| Fehler::neu(format!("Eingabe: Text {name} fehlt")))
}

fn text_liste<'a>(wert: &'a Wert, name: &str) -> Ergebnis<Vec<&'a str>> {
    wert.feld(name)
        .and_then(Wert::als_liste)
        .ok_or_else(|| Fehler::neu(format!("Eingabe: Liste {name} fehlt")))?
        .iter()
        .map(|t| {
            t.als_text()
                .ok_or_else(|| Fehler::neu(format!("{name}: Text erwartet")))
        })
        .collect()
}

fn fliesskomma(name: &str, w: f64) -> (Wert, Wert) {
    (Wert::Text(name.to_owned()), Wert::Float(w))
}

fn abbild_aus(namen: &[&str], werte: &[f64], praefix: &str) -> Wert {
    let eintraege = namen
        .iter()
        .zip(werte)
        .map(|(n, w)| fliesskomma(&format!("{praefix}{n}"), *w));
    Wert::Abbild(eintraege.collect())
}

/// `merkmale.v28_text`: `statisch(text, sprache)` ohne Namensanfang.
fn v28_text(eingabe: &Wert) -> Ergebnis<Wert> {
    let m = statisch(
        eingabe_text(eingabe, "text")?,
        eingabe_text(eingabe, "sprache")?,
    );
    Ok(abbild_aus(&STATISCH, &m, ""))
}

/// `merkmale.v28_kontext`: `eigene` und `mit_referenz`, die Familie je Chunk kommt aus dem Asset `wahrheit`.
fn v28_kontext(eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
    let dokumente = vorrat.dokumente(eingabe_text(eingabe, "docs")?)?;
    let Some(zeilen) = vorrat.wert("wahrheit")?.als_liste() else {
        return Err(Fehler::neu("Asset wahrheit: Liste erwartet"));
    };
    let mut familie: FxHashMap<&str, &str> = FxHashMap::default();
    for z in zeilen {
        let (Some(id), Some(gruppe)) = (
            z.feld("chunk_id").and_then(Wert::als_text),
            z.feld("gruppe").and_then(Wert::als_text),
        ) else {
            return Err(Fehler::neu(
                "wahrheit: chunk_id und gruppe als Text erwartet",
            ));
        };
        familie.insert(id, gruppe);
    }
    let namen: Vec<String> = STATISCH
        .iter()
        .chain(super::v28::NACHBAR.iter())
        .map(|n| format!("v28_{n}"))
        .collect();
    let eigene_werte = eigene(dokumente)?
        .into_iter()
        .map(|(cid, m)| {
            let eintraege = namen
                .iter()
                .zip(m)
                .map(|(n, w)| fliesskomma(n, w))
                .collect();
            (Wert::Text(cid), Wert::Abbild(eintraege))
        })
        .collect();
    let referenz = mit_referenz(
        dokumente,
        &familie,
        &text_liste(eingabe, "ok_fit_chunks")?,
        &text_liste(eingabe, "ids")?,
    )?
    .into_iter()
    .map(|(cid, m)| (Wert::Text(cid), abbild_aus(&REFERENZ, &m, "v28_")))
    .collect();
    Ok(Wert::abbild([
        ("eigene", Wert::Abbild(eigene_werte)),
        ("referenz", Wert::Abbild(referenz)),
    ]))
}

/// Wortliste und n-Gramm-Modell eines Falls: das Asset `k1_k2`, ein eigenes Asset oder keines.
// allow: Boxung der grossen Variante aendert die Rechenwege nicht.
#[allow(clippy::large_enum_variant)]
enum Modellwahl {
    Phase0,
    Keine,
    Eigene(Wortliste, Modelldatei),
}

fn modellwahl(eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Modellwahl> {
    match eingabe.feld("modelle") {
        None => Ok(Modellwahl::Phase0),
        Some(Wert::Null) => Ok(Modellwahl::Keine),
        Some(Wert::Text(name)) if name == ASSET_MODELLE => Ok(Modellwahl::Phase0),
        Some(Wert::Text(name)) => {
            let w = vorrat.wert(name)?;
            let feld = |n: &str| {
                w.feld(n)
                    .ok_or_else(|| Fehler::neu(format!("Asset {name}: {n} fehlt")))
            };
            Ok(Modellwahl::Eigene(
                Wortliste::aus_wert(feld("wortliste")?)?,
                Modelldatei::aus_wert(feld("ngramm")?)?,
            ))
        }
        Some(_) => Err(Fehler::neu("Eingabe: modelle muss Text oder null sein")),
    }
}

/// Schalter S1 mit den Schwellen des Falls; ohne `schwellen` sind alle Schalter aus.
fn schalter_aus(eingabe: &Wert) -> Ergebnis<Schalter> {
    match eingabe.feld("schwellen") {
        None | Some(Wert::Null) => Schalter::neu([]),
        Some(Wert::Abbild(paare)) => {
            let mut werte = BTreeMap::new();
            for (k, v) in paare {
                let name = k
                    .als_text()
                    .ok_or_else(|| Fehler::neu("schwellen: Text erwartet"))?;
                let zahl = match v {
                    Wert::Float(x) => *x,
                    Wert::Int(i) => *i as f64,
                    _ => return Err(Fehler::neu("schwellen: Zahl erwartet")),
                };
                werte.insert(name.to_owned(), zahl);
            }
            Ok(Schalter::neu(["S1"])?.mit_schwellen(werte))
        }
        Some(_) => Err(Fehler::neu(
            "Eingabe: schwellen muss ein Abbild oder null sein",
        )),
    }
}

/// `merkmale.v25`: `exportiere(dokumente, kandidaten, wortliste, ngramm)`.
fn v25(eingabe: &Wert, vorrat: &Vorrat, phase0: &Modelle) -> Ergebnis<Wert> {
    let alle = vorrat.dokumente(eingabe_text(eingabe, "docs")?)?;
    let kandidaten = vorrat
        .wert(eingabe_text(eingabe, "kandidaten")?)?
        .als_liste()
        .ok_or_else(|| Fehler::neu("Kandidaten: Liste erwartet"))?
        .iter()
        .map(Paar::aus_wert)
        .collect::<Ergebnis<Vec<_>>>()?;
    let (dokumente, kandidaten): (Vec<Dokument>, Vec<Paar>) = match eingabe.feld("dateien") {
        None | Some(Wert::Null) => (alle.to_vec(), kandidaten),
        Some(_) => {
            let dateien = text_liste(eingabe, "dateien")?;
            let drin = |chunk_id: &str| dateien.contains(&datei_von(chunk_id));
            (
                alle.iter()
                    .filter(|d| dateien.contains(&d.datei.as_str()))
                    .cloned()
                    .collect(),
                kandidaten
                    .into_iter()
                    .filter(|p| drin(&p.a) && drin(&p.b))
                    .collect(),
            )
        }
    };
    let schalter = schalter_aus(eingabe)?;
    let wahl = modellwahl(eingabe, vorrat)?;
    let (wortliste, ngramm) = match &wahl {
        Modellwahl::Phase0 => (phase0.wortliste, phase0.ngramm),
        Modellwahl::Keine => (None, None),
        Modellwahl::Eigene(w, n) => (Some(w), Some(n)),
    };
    let bits = |text: &str| ngramm.and_then(|m| m.ngramm.bits_je_zeichen(text));
    let konfig = Konfig {
        wortliste,
        bits: ngramm.map(|_| &bits as &(dyn Fn(&str) -> Option<f64> + Sync)),
        schalter: &schalter,
        threads: 1,
    };
    Ok(exportiere(&dokumente, &kandidaten, &konfig)?.als_wert())
}

/// Führt eine Einheit dieses Pakets aus; `modelle` sind Wortliste und n-Gramm-Modell des Assets `k1_k2`.
pub fn fuehre_aus(
    einheit: &str,
    eingabe: &Wert,
    vorrat: &Vorrat,
    modelle: &Modelle,
) -> Ergebnis<Wert> {
    match einheit {
        "merkmale.v25" => v25(eingabe, vorrat, modelle),
        "merkmale.v28_text" => v28_text(eingabe),
        "merkmale.v28_kontext" => v28_kontext(eingabe, vorrat),
        andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
    }
}

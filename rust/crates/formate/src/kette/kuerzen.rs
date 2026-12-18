//! Pruning a source after its retention (contract 5, section 5.8; A103): whole month files from the front of the chain, only
//! closed months whose end plus the retention lies in the past, and first one line `kette.gekuerzt` that names how far the
//! chain was cut. The check of a folder then starts at the first file that is left, with `letzte` of the anchor of the last
//! month that went (section 5.4), and asks for that line.

use std::fs::{self, File};
use std::path::Path;

use serde_json::{Map, Value, json};

use super::datum::{monatsende_ms, text_zeit};
use super::monate::{
    Oeffner, Vorgabe, anker_lesen, anker_name, monat_aus_name, monatsnamen, objekt_zeile,
    unter_sperre,
};
use super::pruefen::jahr_monat;
use super::quelle::pruefe_quelle_mit;
use super::schreiber::ein_ausgabe;
use super::{Fehler, abschnitt, ist_sha256, quelle_ok};

/// The kind of the line of a pruning.
pub const ART: &str = "kette.gekuerzt";
/// The longest retention in days (`protokoll.aufbewahrung_tage` of the contract of the rule levels, 15.1.3).
pub const FRIST_MAX: i64 = 36_500;
/// Milliseconds of one day.
const MS_JE_TAG: i64 = 86_400_000;
/// The most month files one line names (one per month from 1970 to 9999).
const ANZAHL_MAX: u64 = 96_360;

/// What a pruning did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gekuerzt {
    /// The names of the month files that went, ascending.
    pub geloescht: Vec<String>,
    /// The sha256 of the line `kette.gekuerzt`, the new last line of the chain.
    pub letzte: String,
}

/// The line is a closed `kette.gekuerzt` line of version 2 (section 5.8): exactly eight fields, `ergebnis` `geloescht`,
/// `bis_monat` a month `JJJJ-MM`, `anzahl` from 1 and `frist_tage` from 1 to [`FRIST_MAX`].
pub(super) fn gekuerzt_form(map: &Map<String, Value>) -> bool {
    const FELDER: [&str; 8] = [
        "aktionsname",
        "anzahl",
        "bis_monat",
        "ergebnis",
        "fassung",
        "frist_tage",
        "vorher",
        "zeit",
    ];
    let zahl = |schluessel: &str| map.get(schluessel).and_then(Value::as_u64);
    map.len() == FELDER.len()
        && FELDER.iter().all(|f| map.contains_key(*f))
        && map.get("ergebnis").and_then(Value::as_str) == Some("geloescht")
        && map
            .get("bis_monat")
            .and_then(Value::as_str)
            .is_some_and(jahr_monat)
        && zahl("anzahl").is_some_and(|n| (1..=ANZAHL_MAX).contains(&n))
        && zahl("frist_tage").is_some_and(|n| (1..=FRIST_MAX.unsigned_abs()).contains(&n))
}

/// Deletes the month files of `quelle` in `ordner` whose time is over: from the oldest on, each closed (a later month file
/// exists), with its anchor (a file without a line needs none), and with the end of its month plus `frist_tage` days at or before
/// `jetzt_ms`, but never later than the time of the last line of the chain (a clock set forward deletes no sooner than the
/// chain itself shows; contract 5, section 5.8). The first file that does not qualify ends the pruning; the last file is never closed and stays. `frist_tage` 0
/// deletes nothing and touches no file, nor does a folder with fewer than two month files. `vorher` is the expected `vorher` of the first line of an uncut chain, as in
/// [`super::pruefe_quelle`].
///
/// Under the lock of the source, in this order: the whole folder must check green (a break is never deleted); then the line
/// `kette.gekuerzt` (`bis_monat` the last month that goes, `anzahl` the number of files, `frist_tage`) is appended like every
/// line at the time `jetzt_ms`; only then the files go. `Ok(None)` when nothing was due; nothing is written then.
///
/// # Errors
/// `feld_ungueltig:quelle`, `feld_ungueltig:vorher`, `feld_ungueltig:frist_tage` (outside 0 to [`FRIST_MAX`]),
/// `zeit_ungueltig`; under the lock `kette_bruch:<grund>` and the errors of [`super::anhaengen_zeile`]; `ein_ausgabe` when a file
/// cannot be opened, locked, listed or deleted (the line then stands, and the files that are left go at the next pruning).
pub fn kuerzen(
    ordner: &Path,
    quelle: &str,
    vorher: &str,
    jetzt_ms: i64,
    frist_tage: i64,
) -> Result<Option<Gekuerzt>, Fehler> {
    if !quelle_ok(quelle) {
        return Err(Fehler::FeldUngueltig("quelle"));
    }
    if !ist_sha256(vorher) {
        return Err(Fehler::FeldUngueltig("vorher"));
    }
    if !(0..=FRIST_MAX).contains(&frist_tage) {
        return Err(Fehler::FeldUngueltig("frist_tage"));
    }
    abschnitt(quelle, jetzt_ms)?;
    if frist_tage == 0 {
        return Ok(None);
    }
    // a look without the lock: with fewer than two month files no month is closed, and no file is opened or made; under the
    // lock the list is made again
    match monatsnamen(ordner, quelle) {
        Ok(namen) if namen.len() < 2 => return Ok(None),
        Ok(_) => {}
        Err(e) => return Err(ein_ausgabe(&e)),
    }
    let oeffner = Vorgabe;
    let mut anker = oeffner
        .sperre(&ordner.join(anker_name(quelle)))
        .map_err(|e| ein_ausgabe(&e))?;
    anker.lock().map_err(|e| ein_ausgabe(&e))?;
    let lage = Lage {
        ordner,
        quelle,
        vorher,
        jetzt_ms,
        frist_tage,
    };
    let ergebnis = unter_sperre_kuerzen(&oeffner, &mut anker, &lage);
    let _ = anker.unlock();
    ergebnis
}

/// The inputs of one pruning.
struct Lage<'a> {
    ordner: &'a Path,
    quelle: &'a str,
    vorher: &'a str,
    /// The time of the pruning: the clock, under the lock no later than the last line of the chain.
    jetzt_ms: i64,
    frist_tage: i64,
}

/// The names of the month files that are due, ascending (see [`kuerzen`]).
fn faellig(
    oeffner: &dyn Oeffner,
    lage: &Lage<'_>,
    namen: &[String],
    verankert: &[String],
) -> Result<Vec<String>, Fehler> {
    let frist_ms = lage.frist_tage.saturating_mul(MS_JE_TAG);
    let mut weg = Vec::new();
    // the last file is never closed
    let geschlossen = namen.len().saturating_sub(1);
    for n in namen.iter().take(geschlossen) {
        let Some(ende) = monat_aus_name(lage.quelle, n).and_then(monatsende_ms) else {
            break;
        };
        if ende.saturating_add(frist_ms) > lage.jetzt_ms {
            break;
        }
        let leer = oeffner
            .laenge(&lage.ordner.join(n))
            .map_err(|e| ein_ausgabe(&e))?
            == 0;
        if !leer && !verankert.contains(n) {
            break;
        }
        weg.push(n.clone());
    }
    Ok(weg)
}

fn unter_sperre_kuerzen(
    oeffner: &dyn Oeffner,
    anker: &mut File,
    lage: &Lage<'_>,
) -> Result<Option<Gekuerzt>, Fehler> {
    let mut zuletzt: Option<i64> = None;
    let pruefung = pruefe_quelle_mit(lage.ordner, lage.quelle, lage.vorher, None, &mut |_, w| {
        zuletzt = w.get("zeit").and_then(Value::as_str).and_then(text_zeit);
    });
    if let Some(b) = pruefung.bruch {
        return Err(Fehler::KetteBruch(b));
    }
    // a chain without a line shows no time: nothing is due
    let Some(zuletzt) = zuletzt else {
        return Ok(None);
    };
    let lage = &Lage {
        jetzt_ms: lage.jetzt_ms.min(zuletzt),
        ..*lage
    };
    let name = abschnitt(lage.quelle, lage.jetzt_ms)?;
    let verankert: Vec<String> = anker_lesen(anker)?
        .into_iter()
        .map(|e| e.abschnitt)
        .collect();
    let namen = monatsnamen(lage.ordner, lage.quelle).map_err(|e| ein_ausgabe(&e))?;
    let weg = faellig(oeffner, lage, &namen, &verankert)?;
    let Some(bis) = weg.last().and_then(|n| monat_aus_name(lage.quelle, n)) else {
        return Ok(None);
    };
    let objekt = json!({
        "aktionsname": ART,
        "anzahl": weg.len(),
        "bis_monat": bis,
        "ergebnis": "geloescht",
        "frist_tage": lage.frist_tage,
    });
    let Value::Object(objekt) = objekt else {
        return Err(Fehler::FeldUngueltig("zeile"));
    };
    let letzte = unter_sperre(
        oeffner,
        anker,
        lage.ordner,
        lage.quelle,
        &name,
        None,
        &|v| objekt_zeile(&objekt, lage.jetzt_ms, v).map(|z| vec![z]),
    )?;
    for n in &weg {
        fs::remove_file(lage.ordner.join(n)).map_err(|e| ein_ausgabe(&e))?;
    }
    Ok(Some(Gekuerzt {
        geloescht: weg,
        letzte,
    }))
}

#[cfg(test)]
mod tests;

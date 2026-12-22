//! The limits of the admins (`grenzen`): the reader of the value, the refusal of a wrong form, the bounds of a limit per
//! file, and the pinned values that the code takes from them.
//!
//! What each test shows:
//!
//! - A valid limit per location is read and checked (`gueltige_grenze_je_ort`).
//! - A location with a field that is not `datei_max` is a wrong form, also when it has three fields
//!   (`ort_mit_falschem_feld_ist_falsche_form`).
//! - A value below 1 KiB or above 16 MiB is a wrong value; both bounds take effect (`grenzwerte_der_datei_max`).
//! - The bounds, the default limit and the limit of one git read are pinned to their values (`festwerte`).

use serde_json::{Value, json};
use wissensquellen::git::BATCH_MAX;
use wissensquellen::grenzen::{DATEI_MAX_OBEN, DATEI_MAX_UNTEN, DATEI_MAX_VORGABE, Grenzen, Grund};

fn pruefe(wert: &Value) -> Result<(), Grund> {
    Grenzen::aus_json(Some(wert)).pruefen()
}

fn je_ort(datei_max: u64) -> Value {
    json!({"orte": [{"zugang": "git", "ort": "/srv/wissen.git", "datei_max": datei_max}]})
}

#[test]
fn gueltige_grenze_je_ort() {
    assert_eq!(pruefe(&je_ort(2048)), Ok(()));
    assert_eq!(Grenzen::aus_json(None).pruefen(), Ok(()));
}

#[test]
fn ort_mit_falschem_feld_ist_falsche_form() {
    let mit_fremdem_feld =
        json!({"orte": [{"zugang": "git", "ort": "/srv/wissen.git", "anders": 2048}]});
    assert_eq!(pruefe(&mit_fremdem_feld), Err(Grund::Form));
    let ohne_zugang = json!({"orte": [{"ort": "/srv/wissen.git", "datei_max": 2048}]});
    assert_eq!(pruefe(&ohne_zugang), Err(Grund::Form));
}

#[test]
fn grenzwerte_der_datei_max() {
    assert_eq!(pruefe(&je_ort(1023)), Err(Grund::Wert));
    assert_eq!(pruefe(&je_ort(1024)), Ok(()));
    assert_eq!(pruefe(&je_ort(16 * 1_048_576)), Ok(()));
    assert_eq!(pruefe(&je_ort(16 * 1_048_576 + 1)), Err(Grund::Wert));
}

#[test]
fn festwerte() {
    assert_eq!(DATEI_MAX_UNTEN, 1024);
    assert_eq!(DATEI_MAX_VORGABE, 1_048_576);
    assert_eq!(DATEI_MAX_OBEN, 16 * 1_048_576);
    assert_eq!(BATCH_MAX, 64 * 1024 * 1024);
}

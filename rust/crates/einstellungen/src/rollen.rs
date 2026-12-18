//! Version 3 of contract 2 (addendum of 16 December 2026): the fields `rollen` and `gruppen`.
//!
//! Both fields have the form of the company file of the contract `regelebenen` (section 3.1): `rollen` maps a pseudonym to one or
//! two of the roles `admin` and `einsicht`, `gruppen` is a list of groups with their members. The loader of `regelebenen` is the
//! only writer; this reader only checks the form. Each check records the violation it finds in the [`Befund`]; the lowest stage
//! wins at the end. Missing or wrong parts keep a placeholder, and the recorded violation decides.

use std::collections::HashSet;

use crate::Fehler;
use crate::aufbau::{Befund, anzahl, kennung, ohne_doppel, pflicht, unbekannte};
use crate::fassung3::ist_pseudonym;
use crate::json::{Wert, feld};
use crate::typen::{Gruppe, Rolle, Rollenzeile};

const ROLLEN_MAX: usize = 1024;
const GRUPPEN_MAX: usize = 256;
const MITGLIEDER_MAX: usize = 4096;
const GRUPPE: [&str; 2] = ["schluessel", "mitglieder"];

/// The optional field `rollen`: an object from a pseudonym to a list of one or two roles. Stages 6, 8, 10, 42, 43 and 44. Absent
/// means no entries: nobody has a role.
pub(crate) fn rollen(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Rollenzeile> {
    let Some(wert) = feld(felder, "rollen") else {
        return Vec::new();
    };
    let Wert::Objekt(eintraege) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(eintraege.len(), 1, ROLLEN_MAX, befund);
    let mut zeilen = Vec::new();
    for (pseudonym, liste) in eintraege {
        if !ist_pseudonym(pseudonym) {
            befund.melde(Fehler::PseudonymForm);
        }
        zeilen.push(Rollenzeile {
            pseudonym: pseudonym.clone(),
            rollen: rollenliste(liste, befund),
        });
    }
    if !zeilen.is_empty() && !zeilen.iter().any(|z| z.rollen.contains(&Rolle::Admin)) {
        befund.melde(Fehler::AdminFehlt);
    }
    zeilen
}

/// The roles of one person: a list of one or two texts, each a known role, none twice.
fn rollenliste(wert: &Wert, befund: &mut Befund) -> Vec<Rolle> {
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 1, 2, befund);
    let mut rollen = Vec::new();
    let mut woerter = Vec::new();
    for element in elemente {
        match element {
            Wert::Text(t) => {
                woerter.push(t.as_str());
                match Rolle::aus_wert(t) {
                    Some(rolle) => rollen.push(rolle),
                    None => befund.melde(Fehler::RolleUnbekannt),
                }
            }
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(woerter.into_iter(), befund);
    rollen
}

/// The optional field `gruppen`: a list of at most 256 groups. Absent means no group. Stages 3, 5, 6, 8, 9, 10, 42 and 45.
pub(crate) fn gruppen(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Gruppe> {
    let Some(wert) = feld(felder, "gruppen") else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, GRUPPEN_MAX, befund);
    let mut liste = Vec::new();
    for element in elemente {
        match element {
            Wert::Objekt(felder) => liste.push(gruppe_lesen(felder, befund)),
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(liste.iter().map(|g| g.schluessel.as_str()), befund);
    let mut gesehen = HashSet::new();
    let doppelt = liste
        .iter()
        .flat_map(|g| g.mitglieder.iter().map(String::as_str))
        .any(|m| !gesehen.insert(m));
    if doppelt {
        befund.melde(Fehler::MitgliedDoppelt);
    }
    liste
}

/// One group: `schluessel` (a key) and `mitglieder` (at most 4096 pseudonyms).
fn gruppe_lesen(felder: &[(String, Wert)], befund: &mut Befund) -> Gruppe {
    unbekannte(felder, &GRUPPE, befund);
    let schluessel = kennung(felder, "schluessel", befund).unwrap_or_default();
    let mut mitglieder = Vec::new();
    match pflicht(felder, "mitglieder", befund) {
        Some(Wert::Liste(elemente)) => {
            anzahl(elemente.len(), 0, MITGLIEDER_MAX, befund);
            for element in elemente {
                match element {
                    Wert::Text(t) => {
                        if !ist_pseudonym(t) {
                            befund.melde(Fehler::PseudonymForm);
                        }
                        mitglieder.push(t.clone());
                    }
                    _ => befund.melde(Fehler::TypFalsch),
                }
            }
        }
        Some(_) => befund.melde(Fehler::TypFalsch),
        None => {}
    }
    Gruppe {
        schluessel: schluessel.to_owned(),
        mitglieder,
    }
}

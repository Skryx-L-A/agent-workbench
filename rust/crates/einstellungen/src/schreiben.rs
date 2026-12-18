//! Version 3 of contract 2 (addendum 17.12.2026): the block `schreiben` of the admins and the list `orte` of the classes of
//! places (A32).
//!
//! The block has the form in which the write gate reads it (contract `schreibtor`, section 7): `vorbelegung_mensch` and the
//! rules of the admins. The list `orte` names a class for a room or a folder of a room. Both are closed on every level; a
//! violation is an error of the file, never a part that is left out. A missing block is the block of the gate's default:
//! `vorbelegung_mensch` `auto` and no rule. A missing list gives no place a class.

use crate::Fehler;
use crate::aufbau::{Befund, anzahl, kennung, ohne_doppel, pflicht, unbekannte};
use crate::json::{Wert, feld};

const SCHREIBEN: [&str; 2] = ["vorbelegung_mensch", "regeln"];
const REGEL: [&str; 4] = ["schluessel", "ordner", "kennzeichen", "klasse"];
const ORT: [&str; 4] = ["schluessel", "raum", "ordner", "klasse"];
/// At most this many rules, as in the gate (contract `schreibtor`, section 7).
const REGELN_MAX: usize = 1024;
/// At most this many places; the file of at most 65 536 bytes holds about that many short entries.
const ORTE_MAX: usize = 1024;

/// What a person who writes has chosen in advance (A37): the class of the place, or nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Vorbelegung {
    /// `auto`: the class is computed unless the person picks one. The default of a missing block or field.
    #[default]
    Auto,
    /// `keine`: the person must pick a class.
    Keine,
}

/// A rule of the admins in the block `schreiben`: a folder and an optional mark raise the class of a new note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schreibregel {
    pub(crate) schluessel: String,
    pub(crate) ordner: String,
    pub(crate) kennzeichen: Option<String>,
    pub(crate) klasse: String,
}

impl Schreibregel {
    /// The key of the rule.
    #[must_use]
    pub fn schluessel(&self) -> &str {
        &self.schluessel
    }

    /// The folder, relative to the root of a room, without a slash at the start or the end.
    #[must_use]
    pub fn ordner(&self) -> &str {
        &self.ordner
    }

    /// The mark a note must carry; `None` means any note under the folder.
    #[must_use]
    pub fn kennzeichen(&self) -> Option<&str> {
        self.kennzeichen.as_deref()
    }

    /// The class the rule demands at least, as named in `klassen`.
    #[must_use]
    pub fn klasse(&self) -> &str {
        &self.klasse
    }
}

/// An entry of `orte`: the class of a room, or of a folder in a room (A32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ort {
    pub(crate) schluessel: String,
    pub(crate) raum: String,
    pub(crate) ordner: Option<String>,
    pub(crate) klasse: String,
    pub(crate) rang: usize,
}

impl Ort {
    /// The key of the entry.
    #[must_use]
    pub fn schluessel(&self) -> &str {
        &self.schluessel
    }

    /// The room (a key).
    #[must_use]
    pub fn raum(&self) -> &str {
        &self.raum
    }

    /// The folder in the room; `None` means the whole room.
    #[must_use]
    pub fn ordner(&self) -> Option<&str> {
        self.ordner.as_deref()
    }

    /// The class of the place, as named in `klassen`.
    #[must_use]
    pub fn klasse(&self) -> &str {
        &self.klasse
    }

    /// The position of the class in `klassen`, the lowest 0.
    #[must_use]
    pub fn rang(&self) -> usize {
        self.rang
    }

    /// True if the place holds the path `pfad` in the room `raum`: the same room, and the folder is a folder of the path by
    /// whole segments (`kunden/o` holds `kunden/o/x.md`, not `kunden/ox/x.md`). Bytes compare exactly.
    #[must_use]
    pub fn trifft(&self, raum: &str, pfad: &str) -> bool {
        self.raum == raum
            && self.ordner.as_deref().is_none_or(|o| {
                pfad.strip_prefix(o)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
    }
}

/// The class of the place of `pfad` in `raum`: the highest class of all places that hold the path, or `None` when no place
/// holds it. The highest, not the nearest: a place only raises, as a rule of the admins does, and the order of the list does
/// not count.
#[must_use]
pub fn ortsklasse<'a>(orte: &'a [Ort], raum: &str, pfad: &str) -> Option<&'a Ort> {
    orte.iter()
        .filter(|o| o.trifft(raum, pfad))
        .max_by_key(|o| o.rang)
}

/// The block `schreiben`, as read: the choice in advance and the rules. A missing block is `(Auto, [])`.
pub(crate) fn block(
    felder: &[(String, Wert)],
    befund: &mut Befund,
) -> (Vorbelegung, Vec<Schreibregel>) {
    let Some(wert) = feld(felder, "schreiben") else {
        return (Vorbelegung::Auto, Vec::new());
    };
    let Wert::Objekt(objekt) = wert else {
        befund.melde(Fehler::TypFalsch);
        return (Vorbelegung::Auto, Vec::new());
    };
    unbekannte(objekt, &SCHREIBEN, befund);
    let vorbelegung = match feld(objekt, "vorbelegung_mensch") {
        None => Vorbelegung::Auto,
        Some(Wert::Text(t)) if t == "auto" => Vorbelegung::Auto,
        Some(Wert::Text(t)) if t == "keine" => Vorbelegung::Keine,
        Some(Wert::Text(_)) => {
            befund.melde(Fehler::VorbelegungUnbekannt);
            Vorbelegung::Auto
        }
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            Vorbelegung::Auto
        }
    };
    let regeln = match feld(objekt, "regeln") {
        None => Vec::new(),
        Some(Wert::Liste(elemente)) => {
            anzahl(elemente.len(), 0, REGELN_MAX, befund);
            let regeln: Vec<Schreibregel> =
                elemente.iter().filter_map(|e| regel(e, befund)).collect();
            ohne_doppel(regeln.iter().map(|r| r.schluessel.as_str()), befund);
            regeln
        }
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            Vec::new()
        }
    };
    (vorbelegung, regeln)
}

/// One rule: `schluessel`, `ordner` and `klasse` required, `kennzeichen` optional, nothing else.
fn regel(wert: &Wert, befund: &mut Befund) -> Option<Schreibregel> {
    let Wert::Objekt(felder) = wert else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    unbekannte(felder, &REGEL, befund);
    let schluessel = kennung(felder, "schluessel", befund).unwrap_or_default();
    let ordner = ordner(pflicht(felder, "ordner", befund), befund).unwrap_or_default();
    let klasse = kennung(felder, "klasse", befund).unwrap_or_default();
    let kennzeichen = feld(felder, "kennzeichen").map(|_| {
        kennung(felder, "kennzeichen", befund)
            .unwrap_or_default()
            .to_owned()
    });
    Some(Schreibregel {
        schluessel: schluessel.to_owned(),
        ordner,
        kennzeichen,
        klasse: klasse.to_owned(),
    })
}

/// The list `orte`. A missing list is empty: no place has a class.
pub(crate) fn orte(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Ort> {
    let Some(wert) = feld(felder, "orte") else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, ORTE_MAX, befund);
    let orte: Vec<Ort> = elemente.iter().filter_map(|e| ort(e, befund)).collect();
    ohne_doppel(orte.iter().map(|o| o.schluessel.as_str()), befund);
    ohne_doppel(
        orte.iter().map(|o| (o.raum.as_str(), o.ordner.as_deref())),
        befund,
    );
    orte
}

/// One place: `schluessel`, `raum` and `klasse` required, `ordner` optional, nothing else.
fn ort(wert: &Wert, befund: &mut Befund) -> Option<Ort> {
    let Wert::Objekt(felder) = wert else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    unbekannte(felder, &ORT, befund);
    let schluessel = kennung(felder, "schluessel", befund).unwrap_or_default();
    let raum = kennung(felder, "raum", befund).unwrap_or_default();
    let klasse = kennung(felder, "klasse", befund).unwrap_or_default();
    let ordner = feld(felder, "ordner").map(|w| ordner(Some(w), befund).unwrap_or_default());
    Some(Ort {
        schluessel: schluessel.to_owned(),
        raum: raum.to_owned(),
        ordner,
        klasse: klasse.to_owned(),
        rang: 0,
    })
}

/// A folder: a text, not empty, no slash at the start or the end, no `//`, no segment `..`, no control character (U+0000 to
/// U+001F, U+007F). The same form as the folder of a rule in the gate (contract `schreibtor`, section 7). A missing value was
/// recorded by the caller; a value that is no text is stage 6, a text of the wrong form stage 47.
fn ordner(wert: Option<&Wert>, befund: &mut Befund) -> Option<String> {
    let Wert::Text(o) = wert? else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    if !ordner_form(o) {
        befund.melde(Fehler::OrdnerForm);
    }
    Some(o.clone())
}

/// The form of a folder (contract `schreibtor`, section 7).
pub(crate) fn ordner_form(o: &str) -> bool {
    !o.is_empty()
        && !o.starts_with('/')
        && !o.ends_with('/')
        && !o.contains("//")
        && !o.split('/').any(|t| t == "..")
        && !o.chars().any(|c| c.is_ascii_control())
}

/// Stage 12: the class of a rule and of a place must stand in `klassen`, byte for byte. Sets the rank of each place.
pub(crate) fn querverweise(
    regeln: &[Schreibregel],
    orte: &mut [Ort],
    klassen: &[String],
    befund: &mut Befund,
) {
    if regeln.iter().any(|r| !klassen.contains(&r.klasse)) {
        befund.melde(Fehler::KlasseUnbekannt);
    }
    for o in orte {
        match klassen.iter().position(|k| *k == o.klasse) {
            Some(rang) => o.rang = rang,
            None => befund.melde(Fehler::KlasseUnbekannt),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Ort, ordner_form, ortsklasse};

    fn ort(raum: &str, ordner: Option<&str>, rang: usize) -> Ort {
        Ort {
            schluessel: format!("o-{rang}"),
            raum: raum.to_owned(),
            ordner: ordner.map(str::to_owned),
            klasse: format!("k{rang}"),
            rang,
        }
    }

    #[test]
    fn a_place_holds_its_folder_by_whole_segments() {
        let o = ort("r-eins", Some("kunden/o"), 1);
        assert!(o.trifft("r-eins", "kunden/o/x.md"));
        assert!(o.trifft("r-eins", "kunden/o/tief/x.md"));
        assert!(!o.trifft("r-eins", "kunden/ox/x.md"));
        assert!(!o.trifft("r-eins", "kunden/o.md"));
        assert!(!o.trifft("r-zwei", "kunden/o/x.md"));
        assert!(!o.trifft("r-eins", "Kunden/o/x.md"));
        let ganz = ort("r-eins", None, 0);
        assert!(ganz.trifft("r-eins", "x.md"));
        assert!(!ganz.trifft("r-einsx", "x.md"));
    }

    #[test]
    fn the_class_of_the_place_is_the_highest_of_all_places_that_hold_the_path() {
        let orte = [
            ort("r", None, 2),
            ort("r", Some("a"), 0),
            ort("r", Some("a/b"), 1),
        ];
        assert_eq!(ortsklasse(&orte, "r", "a/b/x.md").map(Ort::rang), Some(2));
        let orte = [ort("r", Some("a"), 0), ort("r", Some("a/b"), 1)];
        assert_eq!(ortsklasse(&orte, "r", "a/b/x.md").map(Ort::rang), Some(1));
        assert_eq!(ortsklasse(&orte, "r", "a/x.md").map(Ort::rang), Some(0));
        assert_eq!(ortsklasse(&orte, "r", "c/x.md"), None);
        assert_eq!(ortsklasse(&[], "r", "x.md"), None);
    }

    #[test]
    fn the_folder_has_the_form_of_the_gate() {
        for gut in ["a", "kunden/o", "a.b/c-d", ".a", "a/./b"] {
            assert!(ordner_form(gut), "{gut}");
        }
        for schlecht in [
            "", "/a", "a/", "a//b", "..", "a/../b", "a\u{0}b", "a\u{7f}", "a\nb",
        ] {
            assert!(!ordner_form(schlecht), "{schlecht:?}");
        }
    }
}

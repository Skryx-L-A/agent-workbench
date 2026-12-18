//! Unit tests of the pure parts. All data are invented.

mod eingabe;
mod fehler;
mod json;
mod pruefung;
mod rechnung;

use crate::eingabe::{Klassendatei, klassendatei_lesen};
use crate::klassen::Klassen;
use crate::rechnung::{Einheit, Kopf};

/// A class file with two folders and a default class.
pub(crate) const KD: &str = r#"{"fassung":1,"altklassen":{"PUBLIC":"oeffentlich","INTERNAL":"intern","CONFIDENTIAL":"vertraulich","CUSTOMER":"kundendaten"},"ordner":{"f1":{"klasse":"intern"},"f2":{"klasse":"kundendaten","kunden":["k-rad"]}},"vorgabe":"intern"}"#;

pub(crate) const HASH_A: &str = "e51256e91b333f74b01f950aa4be017477cf4529889b1f416bd40e5a08f64757";
pub(crate) const HASH_B: &str = "6541e5c1f17e71fbb830e4e439f8bc460515c29146b1a208d942327ee362d700";

pub(crate) fn klassen() -> Klassen {
    Klassen {
        liste: ["oeffentlich", "intern", "vertraulich", "kundendaten"]
            .map(str::to_owned)
            .to_vec(),
        stufe: "kundendaten".to_owned(),
        kunden: ["k-brot", "k-rad"].map(str::to_owned).into_iter().collect(),
    }
}

pub(crate) fn kd() -> Klassendatei {
    klassendatei_lesen(KD.as_bytes(), &klassen()).expect("valid class file")
}

pub(crate) fn einheit(rel: &str, hash: &str, kopf: Kopf) -> Einheit {
    Einheit {
        rel: rel.to_owned(),
        sha256: hash.to_owned(),
        kopf,
    }
}

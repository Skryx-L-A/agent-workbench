//! The pure comparison of the check command (rule U9, A55).

use std::collections::{BTreeMap, BTreeSet};

use formate::kette::sha256_hex;

use crate::eingabe::IstStand;
use crate::klassen::Klassen;
use crate::rechnung::{Einheit, Klassenstand, Regeldatei, naechster, ordner_von, stempel};

/// The result of `check` without the journal state (section 5.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pruefung {
    /// Units of the old state missing today in the vault or in the stamps.
    pub fehlend: Vec<String>,
    /// Units in the vault or in the stamps the old state did not have.
    pub zusaetzlich: Vec<String>,
    /// Units whose bytes differ from the run.
    pub geaendert: Vec<String>,
    /// Units whose stamp differs from the calculation from today's rule file and head.
    pub klasse_abweichend: Vec<String>,
    /// The stamps were made with today's rule file.
    pub stand_passt: bool,
    /// With an old state: folders below it in class, or without a customer it had, and without `senken`.
    pub unter_ist: Vec<String>,
}

impl Pruefung {
    /// Green: every list empty and `stand_passt`.
    #[must_use]
    pub fn gruen(&self) -> bool {
        self.stand_passt
            && self.fehlend.is_empty()
            && self.zusaetzlich.is_empty()
            && self.geaendert.is_empty()
            && self.klasse_abweichend.is_empty()
            && self.unter_ist.is_empty()
    }
}

/// Compares the transferred state with the old one.
///
/// `alt` are the units of the last finished run (path to sha256), `jetzt` the units of the vault today, `ist` a fresh
/// export of the old stack for `unter_ist`.
#[must_use]
pub fn pruefen(
    klassen: &Klassen,
    alt: &BTreeMap<String, String>,
    jetzt: &[Einheit],
    regeln: &Regeldatei,
    stand: &Klassenstand,
    ist: Option<&IstStand>,
) -> Pruefung {
    let heute: BTreeMap<&str, &Einheit> = jetzt.iter().map(|e| (e.rel.as_str(), e)).collect();
    let stempel_je_rel: BTreeMap<&str, _> = stand
        .einheiten
        .iter()
        .map(|s| (s.rel.as_str(), s))
        .collect();
    let fehlend = alt
        .keys()
        .filter(|r| !heute.contains_key(r.as_str()) || !stempel_je_rel.contains_key(r.as_str()))
        .cloned()
        .collect();
    let zusaetzlich: BTreeSet<&str> = heute
        .keys()
        .chain(stempel_je_rel.keys())
        .copied()
        .filter(|r| !alt.contains_key(*r))
        .collect();
    let geaendert = alt
        .iter()
        .filter(|(r, hash)| heute.get(r.as_str()).is_some_and(|e| e.sha256 != **hash))
        .map(|(r, _)| r.clone())
        .collect();
    let mut klasse_abweichend = Vec::new();
    for (rel, einheit) in &heute {
        let Some(ist_stempel) = stempel_je_rel.get(rel) else {
            continue;
        };
        let soll = stempel(klassen, regeln, einheit, &mut Vec::new());
        let anderer_hash = alt.get(*rel).is_some_and(|h| *h != ist_stempel.sha256);
        if anderer_hash
            || ist_stempel.geerbt != soll.geerbt
            || ist_stempel.klasse != soll.klasse
            || ist_stempel.kunden != soll.kunden
            || ist_stempel.herkunft != soll.herkunft
        {
            klasse_abweichend.push((*rel).to_owned());
        }
    }
    Pruefung {
        fehlend,
        zusaetzlich: zusaetzlich.into_iter().map(str::to_owned).collect(),
        geaendert,
        klasse_abweichend,
        stand_passt: stand.regeln_sha256 == sha256_hex(&regeln.bytes()),
        unter_ist: ist.map_or_else(Vec::new, |ist| unter_ist(klassen, regeln, jetzt, ist)),
    }
}

/// The folders with units whose class today lies below the old state or that lack a customer of the old state, and whose
/// entry does not carry `senken` (rule U6).
fn unter_ist(
    klassen: &Klassen,
    regeln: &Regeldatei,
    jetzt: &[Einheit],
    ist: &IstStand,
) -> Vec<String> {
    let ordner: BTreeSet<&str> = jetzt.iter().map(|e| ordner_von(&e.rel)).collect();
    ordner
        .into_iter()
        .filter(|o| {
            let eintrag = naechster(&regeln.ordner, o).and_then(|n| regeln.ordner.get(n));
            let heute = eintrag.map_or(regeln.vorgabe.as_str(), |r| r.klasse.as_str());
            let heute_kunden = eintrag.map_or_else(Vec::new, |r| r.kunden.clone());
            let alt = ist.ordner.get(*o).unwrap_or(&ist.vorgabe);
            let tiefer = klassen.rang_streng(&alt.klasse) > klassen.rang_streng(heute);
            let kunde_fehlt = alt.kunden.iter().any(|k| !heute_kunden.contains(k));
            !eintrag.is_some_and(|r| r.senken) && (tiefer || kunde_fehlt)
        })
        .map(str::to_owned)
        .collect()
}

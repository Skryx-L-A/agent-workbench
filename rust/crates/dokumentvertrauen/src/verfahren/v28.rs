//! `v28_verfahren`: erweitertes Routing für Konvertierungsschäden und das H3b-Tor `tor_g28`.

use super::entscheidung::{
    Aenderungen, Ansicht, KONV, Urteil, Wahrscheinlichkeiten, ist_text, v25_keine,
};
use super::v27::{self, Duplikatbeleg, sichere};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Strukturmerkmale des Tors G28 (`evaluation/messung/v28_lauf.py`, `TOR_MERKMALE`).
pub const TOR_MERKMALE: [&str; 7] = [
    "v28_latin1_mojibake",
    "v28_c1_steuer",
    "v28_seite_zeilen",
    "v28_trennung_zeilenende",
    "v28_ziffer_im_wort",
    "v28_tabelle_leer_abs",
    "v28_umlaut_ii",
];

/// `entscheide(basis, regel, wahrscheinlichkeiten, duplikat, neu_geroutet=...)`: die Änderungen an
/// einer Kopie von `regel`.
pub fn entscheide(
    basis: &Ansicht,
    regel: &Ansicht,
    wahrscheinlichkeiten: Option<&Wahrscheinlichkeiten>,
    duplikat: Option<&Duplikatbeleg>,
    neu_geroutet: bool,
) -> Ergebnis<Aenderungen> {
    if !neu_geroutet {
        return v27::entscheide(basis, regel, wahrscheinlichkeiten, duplikat, true);
    }
    let mut r = Urteil::neu(regel);
    sichere(basis, &mut r, duplikat)?;
    let w = match wahrscheinlichkeiten {
        Some(w) if duplikat.is_none() && ist_text(r.ansicht().aktion()?, "keine") => w,
        _ => {
            sichere(basis, &mut r, duplikat)?;
            return Ok(r.aenderungen());
        }
    };
    let ml = v25_keine(w)?;
    if ml.klasse != KONV {
        sichere(basis, &mut r, duplikat)?;
        return Ok(r.aenderungen());
    }
    r.ueberlagere(ml.eintraege);
    r.setze("entschieden_von", Wert::Text("v28:ml_konv".to_owned()));
    r.setze("regel_id", Wert::Text("v28:ml_konv".to_owned()));
    sichere(basis, &mut r, duplikat)?;
    Ok(r.aenderungen())
}

/// `tor_g28(m)`: schlägt an, wenn mindestens ein Strukturmerkmal vorkommt (`m[k] >= 1`).
pub fn tor_g28(merkmale: &Wert) -> Ergebnis<bool> {
    for name in TOR_MERKMALE {
        let wert = merkmale
            .feld(name)
            .ok_or_else(|| Fehler::neu(format!("KeyError: {name}")))?;
        let erreicht = match wert {
            Wert::Float(x) => *x >= 1.0,
            Wert::Int(i) => *i >= 1,
            _ => return Err(Fehler::neu("Abgelehnt: Tormerkmal ohne Zahl")),
        };
        if erreicht {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Ob H3b die Zeile neu routet: R setzt keine Aktion, aber das Tor schlägt an. `route` kommt zuerst,
/// das Tor liest die Merkmale nur für Zeilen ohne R-Aktion.
pub fn neu_geroutet(regel: &Ansicht, merkmale: &Wert) -> Ergebnis<bool> {
    Ok(!v27::route(regel)? && tor_g28(merkmale)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::KLASSEN;

    fn urteil(aktion: &str) -> Ansicht {
        Ansicht {
            aktion: Some(Wert::Text(aktion.to_owned())),
            klasse: Some(Wert::Text("ok".to_owned())),
            bezug: Some(Wert::Liste(Vec::new())),
        }
    }

    fn einzel(klasse: &str) -> Wahrscheinlichkeiten {
        KLASSEN
            .iter()
            .map(|k| ((*k).to_owned(), f64::from(*k == klasse)))
            .collect()
    }

    fn setzungen(a: &Aenderungen, schluessel: &str) -> Option<Wert> {
        a.iter()
            .rev()
            .find(|(k, _)| *k == schluessel)
            .map(|(_, v)| v.clone())
    }

    #[test]
    fn tor_oeffnet_nur_konvertierungsschaeden() {
        let basis = urteil("keine");
        let regel = urteil("keine");
        let konv = einzel("konvertierung_schlecht");
        let a = entscheide(&basis, &regel, Some(&konv), None, true).unwrap();
        assert_eq!(
            setzungen(&a, "entschieden_von"),
            Some(Wert::Text("v28:ml_konv".to_owned()))
        );
        assert_eq!(
            setzungen(&a, "aktion"),
            Some(Wert::Text("neu_konvertieren".to_owned()))
        );
        let anderes = einzel("veraltet");
        assert!(
            entscheide(&basis, &regel, Some(&anderes), None, true)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn ohne_neues_routing_gilt_v27() {
        let basis = urteil("keine");
        let aktiv = urteil("mensch");
        let w = einzel("veraltet");
        let v28 = entscheide(&basis, &aktiv, Some(&w), None, false).unwrap();
        assert_eq!(
            v28,
            v27::entscheide(&basis, &aktiv, Some(&w), None, true).unwrap()
        );
        // Mit dem Tor entscheidet das Modell auf aktiven R-Zeilen nicht.
        assert!(
            entscheide(&basis, &aktiv, Some(&w), None, true)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn tor_liest_merkmale_der_reihe_nach() {
        let mit = |werte: &[(&str, Wert)]| {
            let paare = werte
                .iter()
                .map(|(k, v)| (Wert::Text((*k).to_owned()), v.clone()));
            Wert::Abbild(paare.collect())
        };
        let alle_null: Vec<(&str, Wert)> = TOR_MERKMALE
            .iter()
            .map(|k| (*k, Wert::Float(0.0)))
            .collect();
        assert!(!tor_g28(&mit(&alle_null)).unwrap());
        let mut treffer = alle_null.clone();
        treffer[0].1 = Wert::Int(1);
        assert!(tor_g28(&mit(&treffer)).unwrap());
        // Ein Treffer vor der Lücke genügt, eine Lücke davor wirft.
        assert!(tor_g28(&mit(&treffer[..1])).unwrap());
        assert!(tor_g28(&mit(&alle_null[1..])).is_err());
        let mut nan = alle_null;
        nan[2].1 = Wert::Float(f64::NAN);
        assert!(!tor_g28(&mit(&nan)).unwrap());
    }

    #[test]
    fn neu_routen_nur_ohne_r_aktion() {
        let werte: Vec<(Wert, Wert)> = TOR_MERKMALE
            .iter()
            .map(|k| (Wert::Text((*k).to_owned()), Wert::Float(2.0)))
            .collect();
        let treffer = Wert::Abbild(werte);
        assert!(neu_geroutet(&urteil("keine"), &treffer).unwrap());
        assert!(!neu_geroutet(&urteil("abwerten"), &treffer).unwrap());
        // Für geroutete Zeilen bleibt `merkmale` unberührt, auch wenn es fehlt.
        assert!(!neu_geroutet(&urteil("abwerten"), &Wert::Null).unwrap());
    }
}

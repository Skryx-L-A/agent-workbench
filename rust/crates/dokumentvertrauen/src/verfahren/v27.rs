//! `v27_verfahren`: Duplikatbeleg, abschließende Guards, Routing und die bedingte LR-Entscheidung.

use super::entscheidung::{
    Aenderungen, Ansicht, Urteil, Wahrscheinlichkeiten, ist_text, v25_keine,
};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// `Duplikatbeleg`: Nachweis aus der korrigierten Regel; `bezug` ist `[partner]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Duplikatbeleg {
    pub chunk_id: String,
    pub partner: String,
    /// Wird nur durchgereicht, `int` oder `float` wie übergeben.
    pub konfidenz: Wert,
    pub klasse: String,
    pub aktion: String,
    pub entschieden_von: String,
}

impl Duplikatbeleg {
    /// Mit den Standardwerten der Dataclass (Konfidenz `0.99`).
    pub fn neu(chunk_id: String, partner: String, konfidenz: f64) -> Self {
        Self {
            chunk_id,
            partner,
            konfidenz: Wert::Float(konfidenz),
            klasse: "duplikat".to_owned(),
            aktion: "loeschen".to_owned(),
            entschieden_von: "regel:duplikat".to_owned(),
        }
    }

    /// Aus einem Abbild `Duplikatbeleg(**d)`: `chunk_id` und `partner` sind Pflicht.
    pub fn aus_wert(wert: &Wert) -> Ergebnis<Self> {
        let Wert::Abbild(paare) = wert else {
            return Err(Fehler::neu("Duplikatbeleg: Abbild erwartet"));
        };
        let mut beleg = Self::neu(String::new(), String::new(), 0.99);
        let (mut chunk_id, mut partner) = (false, false);
        for (k, v) in paare {
            let name = k
                .als_text()
                .ok_or_else(|| Fehler::neu("Duplikatbeleg: Textschlüssel"))?;
            let text = || {
                v.als_text()
                    .map(str::to_owned)
                    .ok_or_else(|| Fehler::neu(format!("Duplikatbeleg: Text {name} erwartet")))
            };
            match name {
                "chunk_id" => (beleg.chunk_id, chunk_id) = (text()?, true),
                "partner" => (beleg.partner, partner) = (text()?, true),
                "konfidenz" if matches!(v, Wert::Float(_) | Wert::Int(_)) => {
                    beleg.konfidenz = v.clone();
                }
                "klasse" => beleg.klasse = text()?,
                "aktion" => beleg.aktion = text()?,
                "entschieden_von" => beleg.entschieden_von = text()?,
                _ => return Err(Fehler::neu(format!("Duplikatbeleg: Feld {name}"))),
            }
        }
        if chunk_id && partner {
            Ok(beleg)
        } else {
            Err(Fehler::neu("Duplikatbeleg: chunk_id und partner fehlen"))
        }
    }

    pub fn als_wert(&self) -> Wert {
        Wert::abbild([
            ("chunk_id", Wert::Text(self.chunk_id.clone())),
            ("partner", Wert::Text(self.partner.clone())),
            ("konfidenz", self.konfidenz.clone()),
            ("klasse", Wert::Text(self.klasse.clone())),
            ("aktion", Wert::Text(self.aktion.clone())),
            ("entschieden_von", Wert::Text(self.entschieden_von.clone())),
        ])
    }
}

/// Grund, aus dem `guards` die Aktion auf `mensch` setzt; `None` lässt das Urteil unverändert.
fn guard_grund(
    basis: &Ansicht,
    v: &Ansicht,
    duplikat: Option<&Duplikatbeleg>,
) -> Ergebnis<Option<&'static str>> {
    let aktion = v.aktion()?;
    let mut grund = None;
    if ist_text(aktion, "loeschen") || ist_text(aktion, "zusammenfuehren") {
        // Python wertet die Bedingungen der Reihe nach aus; `bezug` und `klasse` lesen erst die letzten.
        let verweigert = match duplikat {
            None => true,
            Some(d) => {
                d.aktion != "loeschen"
                    || d.klasse != "duplikat"
                    || d.entschieden_von != "regel:duplikat"
                    || v.bezug_texte()? != [d.partner.as_str()]
                    || !ist_text(aktion, "loeschen")
                    || !ist_text(v.klasse()?, "duplikat")
            }
        };
        if verweigert {
            grund = Some("v27:entfernen_verweigert");
        }
    }
    let basis_aktion = basis.aktion()?;
    if ist_text(basis_aktion, "mensch") {
        grund = Some("v27:basis_mensch");
    } else if ist_text(aktion, "keine") && !ist_text(basis_aktion, "keine") {
        grund = Some("v27:basis_aktiv");
    }
    Ok(grund)
}

/// `guards(basis, urteil, duplikat)` auf einem laufenden Urteil.
pub fn sichere(
    basis: &Ansicht,
    urteil: &mut Urteil,
    duplikat: Option<&Duplikatbeleg>,
) -> Ergebnis<()> {
    if let Some(grund) = guard_grund(basis, urteil.ansicht(), duplikat)? {
        urteil.setze("aktion", Wert::Text("mensch".to_owned()));
        urteil.setze("regel_id", Wert::Text(grund.to_owned()));
        urteil.setze("sicherheitsguard", Wert::Bool(true));
    }
    Ok(())
}

/// `guards(basis, urteil, duplikat)`: die Änderungen an einer Kopie von `urteil`.
pub fn guards(
    basis: &Ansicht,
    urteil: &Ansicht,
    duplikat: Option<&Duplikatbeleg>,
) -> Ergebnis<Aenderungen> {
    let mut v = Urteil::neu(urteil);
    sichere(basis, &mut v, duplikat)?;
    Ok(v.aenderungen())
}

/// `route(regel)`: das produktive Gate sieht ausschließlich die gesicherte R-Aktion.
pub fn route(regel: &Ansicht) -> Ergebnis<bool> {
    Ok(!ist_text(regel.aktion()?, "keine"))
}

/// `entscheide(basis, regel, wahrscheinlichkeiten, duplikat, hybrid=...)`: die Änderungen an einer
/// Kopie von `regel`.
pub fn entscheide(
    basis: &Ansicht,
    regel: &Ansicht,
    wahrscheinlichkeiten: Option<&Wahrscheinlichkeiten>,
    duplikat: Option<&Duplikatbeleg>,
    hybrid: bool,
) -> Ergebnis<Aenderungen> {
    let mut r = Urteil::neu(regel);
    sichere(basis, &mut r, duplikat)?;
    let ml = match wahrscheinlichkeiten {
        Some(w) if hybrid && route(r.ansicht())? && duplikat.is_none() => w,
        _ => {
            sichere(basis, &mut r, duplikat)?;
            return Ok(r.aenderungen());
        }
    };
    let r_aktion = r.ansicht().aktion()?.clone();
    let ml_urteil = v25_keine(ml)?;
    r.ueberlagere(ml_urteil.eintraege);
    r.setze("entschieden_von", Wert::Text("v27:ml".to_owned()));
    r.setze("regel_id", Wert::Text("v27:ml".to_owned()));
    if ist_text(r.ansicht().aktion()?, "keine") {
        r.setze("aktion", r_aktion);
        r.setze("regel_id", Wert::Text("v27:r_aktion".to_owned()));
    }
    sichere(basis, &mut r, duplikat)?;
    Ok(r.aenderungen())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::KLASSEN;

    fn urteil(aktion: &str, klasse: &str, bezug: &[&str]) -> Ansicht {
        let bezug = bezug.iter().map(|b| Wert::Text((*b).to_owned())).collect();
        Ansicht {
            aktion: Some(Wert::Text(aktion.to_owned())),
            klasse: Some(Wert::Text(klasse.to_owned())),
            bezug: Some(Wert::Liste(bezug)),
        }
    }

    fn beleg(partner: &str) -> Duplikatbeleg {
        Duplikatbeleg::neu("a#0".to_owned(), partner.to_owned(), 0.99)
    }

    fn einzel(klasse: &str) -> Wahrscheinlichkeiten {
        KLASSEN
            .iter()
            .map(|k| ((*k).to_owned(), f64::from(*k == klasse)))
            .collect()
    }

    fn grund(aenderungen: &Aenderungen) -> Option<&Wert> {
        aenderungen
            .iter()
            .rev()
            .find(|(k, _)| *k == "regel_id")
            .map(|(_, w)| w)
    }

    #[test]
    fn loeschen_braucht_den_passenden_beleg() {
        let basis = urteil("keine", "ok", &[]);
        let regel = urteil("loeschen", "duplikat", &["b#0"]);
        assert!(
            guards(&basis, &regel, Some(&beleg("b#0")))
                .unwrap()
                .is_empty()
        );
        let ohne = guards(&basis, &regel, None).unwrap();
        assert_eq!(
            grund(&ohne),
            Some(&Wert::Text("v27:entfernen_verweigert".to_owned()))
        );
        let fremd = guards(&basis, &regel, Some(&beleg("c#0"))).unwrap();
        assert_eq!(fremd.len(), 3);
        let zusammen = urteil("zusammenfuehren", "duplikat", &["b#0"]);
        assert_eq!(
            guards(&basis, &zusammen, Some(&beleg("b#0")))
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn basisguards_haben_vorrang() {
        let mensch = urteil("mensch", "ok", &[]);
        let regel = urteil("loeschen", "duplikat", &["b#0"]);
        let a = guards(&mensch, &regel, Some(&beleg("b#0"))).unwrap();
        assert_eq!(grund(&a), Some(&Wert::Text("v27:basis_mensch".to_owned())));
        let aktiv = urteil("abwerten", "veraltet", &[]);
        let keine = urteil("keine", "ok", &[]);
        let a = guards(&aktiv, &keine, None).unwrap();
        assert_eq!(grund(&a), Some(&Wert::Text("v27:basis_aktiv".to_owned())));
    }

    #[test]
    fn fehlende_schluessel_werfen_erst_beim_lesen() {
        let basis = urteil("keine", "ok", &[]);
        let ohne_klasse = Ansicht {
            klasse: None,
            ..urteil("abwerten", "x", &[])
        };
        assert!(guards(&basis, &ohne_klasse, None).is_ok());
        let loeschen = Ansicht {
            klasse: None,
            ..urteil("loeschen", "x", &["b#0"])
        };
        assert!(guards(&basis, &loeschen, Some(&beleg("b#0"))).is_err());
        assert!(guards(&basis, &Ansicht::default(), None).is_err());
        assert!(guards(&Ansicht::default(), &ohne_klasse, None).is_err());
    }

    #[test]
    fn modell_setzt_klasse_und_aktion_nur_auf_aktiven_zeilen() {
        let basis = urteil("keine", "ok", &[]);
        let aktiv = urteil("mensch", "konflikt", &[]);
        let w = einzel("veraltet");
        let a = entscheide(&basis, &aktiv, Some(&w), None, true).unwrap();
        let gesetzt = |k: &str| {
            a.iter()
                .rev()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(gesetzt("aktion"), Some(Wert::Text("abwerten".to_owned())));
        assert_eq!(
            gesetzt("entschieden_von"),
            Some(Wert::Text("v27:ml".to_owned()))
        );
        let passiv = urteil("keine", "ok", &[]);
        assert!(
            entscheide(&basis, &passiv, Some(&w), None, true)
                .unwrap()
                .is_empty()
        );
        assert!(
            entscheide(&basis, &aktiv, Some(&w), None, false)
                .unwrap()
                .is_empty()
        );
        assert!(
            entscheide(&basis, &aktiv, None, None, true)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn ml_ohne_aktion_behaelt_die_r_aktion() {
        let basis = urteil("keine", "ok", &[]);
        let regel = urteil("abwerten", "veraltet", &[]);
        let a = entscheide(&basis, &regel, Some(&einzel("ok")), None, true).unwrap();
        let (_, aktion) = a.iter().rev().find(|(k, _)| *k == "aktion").unwrap();
        assert_eq!(aktion, &Wert::Text("abwerten".to_owned()));
        assert_eq!(grund(&a), Some(&Wert::Text("v27:r_aktion".to_owned())));
    }

    #[test]
    fn ungueltige_scores_werfen_nur_auf_dem_modellweg() {
        let basis = urteil("keine", "ok", &[]);
        let aktiv = urteil("mensch", "konflikt", &[]);
        let falsch = einzel("ok")[1..].to_vec();
        assert!(entscheide(&basis, &aktiv, Some(&falsch), None, true).is_err());
        assert!(entscheide(&basis, &aktiv, Some(&falsch), None, false).is_ok());
    }
}

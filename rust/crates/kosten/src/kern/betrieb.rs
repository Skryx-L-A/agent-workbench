//! The pure core of the watch in operation (contract `kosten-auswertung`, section 15): the same reading of a line and the
//! same running sum as the command, fed line by line.
//!
//! [`Wachkern`] opens no file and reads no clock. The caller gives the setting, the window of months, the lines of one
//! or more chains in their order and the outcome of its reading; the core gives the content of the message
//! `Budgetwarnungen` and the chain lines `kosten.budget_ueberschritten` that are due. It knows no person: every line
//! names the chain it comes from, and the order of the lines is checked per chain, so a collector of several chains
//! calls it the same way as the service with one chain.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::EINSTELLUNG_UNGUELTIG;
use super::aufruf::Monat;
use super::budget::{Budgetlauf, Status, Warnung, ziel_felder};
use super::einstellung::Einstellung;
use super::rechnung::betrag;
use super::zeile::{self, Lesung};

/// The unit of the watch: the largest unit a line may carry, so no amount is ever divided (section 15.1).
pub const EINHEIT_BETRIEB: u32 = 9;

/// The kind of the chain line of a warning (section 15.4, contract 5, section 6.13).
pub const ZEILENART: &str = "kosten.budget_ueberschritten";

/// The code of the disturbance when the thread of the watch ended (section 15.7).
pub const WACHE_BEENDET: &str = "ka.wache_beendet";

/// The state of a watch with a setting that counts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Zaehlung {
    einstellung: Einstellung,
    waehrung: String,
    budgets: Budgetlauf,
    /// Per chain the place (`datei`, `zeile`) of the last line taken.
    zuletzt: BTreeMap<String, (String, u64)>,
    warnungen: Vec<Warnung>,
    /// A disturbance that stays until a new start: break, form or currency.
    bleibend: Option<Value>,
    /// A failed reading; it goes when a reading succeeds.
    lesefehler: bool,
}

/// What the setting allows.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Zustand {
    /// The option is off or there is no budget: no message.
    Aus,
    /// The setting cannot count: a message with this disturbance and no warning.
    Gestoert(Value),
    /// The watch counts.
    Zaehlt(Box<Zaehlung>),
}

/// The pure core of the watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wachkern {
    von: Monat,
    bis: Monat,
    zustand: Zustand,
}

impl Wachkern {
    /// A watch for the setting (or the code of the loader that failed) and the window from `von` to `bis`. The order of
    /// the checks: the loader, the bounds of the setting, the option, a budget at all, the prices (section 15.3).
    #[must_use]
    pub fn neu(einstellung: Result<Einstellung, String>, von: Monat, bis: Monat) -> Self {
        let zustand = match einstellung {
            Err(grund) => Zustand::Gestoert(json!({"code": "ka.vorgabe", "grund": grund})),
            Ok(e) if !e.gueltig() => {
                Zustand::Gestoert(json!({"code": "ka.vorgabe", "grund": EINSTELLUNG_UNGUELTIG}))
            }
            Ok(e) if !e.an || e.budgets.is_empty() => Zustand::Aus,
            Ok(e) => match e.waehrung.clone() {
                None => Zustand::Gestoert(json!({"code": "ka.budget_ohne_preise"})),
                Some(waehrung) => Zustand::Zaehlt(Box::new(Zaehlung {
                    budgets: Budgetlauf::neu(&e, Some(EINHEIT_BETRIEB)),
                    einstellung: e,
                    waehrung,
                    zuletzt: BTreeMap::new(),
                    warnungen: Vec::new(),
                    bleibend: None,
                    lesefehler: false,
                })),
            },
        };
        Self { von, bis, zustand }
    }

    /// True when the watch counts lines; otherwise the caller need not read the chain.
    #[must_use]
    pub fn zaehlt(&self) -> bool {
        matches!(&self.zustand, Zustand::Zaehlt(z) if z.bleibend.is_none())
    }

    /// Moves the window. Months before `von` and after `bis` are forgotten with their warnings.
    pub fn fenster(&mut self, von: Monat, bis: Monat) {
        self.von = von;
        self.bis = bis;
        if let Zustand::Zaehlt(z) = &mut self.zustand {
            z.budgets.vergiss_vor(von);
            z.warnungen.retain(|w| w.monat >= von && w.monat <= bis);
        }
    }

    /// Takes one line of the chain `kette` at its place. A line whose place is not after the place of the last line
    /// taken from the same chain is passed over (section 15.4). After a lasting disturbance no line counts.
    pub fn zeile(&mut self, kette: &str, datei: &str, nummer: u64, wert: &Value) {
        let (von, bis) = (self.von, self.bis);
        let Zustand::Zaehlt(z) = &mut self.zustand else {
            return;
        };
        let z: &mut Zaehlung = z;
        if z.bleibend.is_some() {
            return;
        }
        let ort = (datei.to_owned(), nummer);
        if z.zuletzt.get(kette).is_some_and(|letzter| ort <= *letzter) {
            return;
        }
        z.zuletzt.insert(kette.to_owned(), ort);
        match zeile::lesen(wert, datei, nummer, von, bis) {
            Lesung::Ignoriert | Lesung::Ausserhalb => {}
            Lesung::Fehler(feld) => {
                z.bleibend = Some(
                    json!({"code": "ka.zeile_form", "datei": datei, "feld": feld, "zeile": nummer}),
                );
            }
            Lesung::Satz(satz) => {
                if satz
                    .kosten
                    .as_ref()
                    .is_some_and(|b| b.waehrung != z.waehrung)
                {
                    z.bleibend = Some(
                        json!({"code": "ka.waehrung_gemischt", "datei": datei, "zeile": nummer}),
                    );
                    return;
                }
                let b = betrag(&satz, Some(EINHEIT_BETRIEB));
                let neu = z.budgets.schritt(&z.einstellung, &satz, b);
                z.warnungen.extend(neu);
            }
        }
    }

    /// A break of the chain: a lasting disturbance with the fields of contract 5 (section 15.7).
    pub fn bruch(&mut self, datei: &str, grund: &str, zeile: Option<u64>) {
        if let Zustand::Zaehlt(z) = &mut self.zustand
            && z.bleibend.is_none()
        {
            z.bleibend = Some(
                json!({"bruch": {"datei": datei, "grund": grund, "zeile": zeile},
                "code": "ka.kette_bruch"}),
            );
        }
    }

    /// The outcome of one reading: `false` sets the passing disturbance `ka.protokoll_fehlt`, `true` takes it away.
    pub fn gelesen(&mut self, ok: bool) {
        if let Zustand::Zaehlt(z) = &mut self.zustand {
            z.lesefehler = !ok;
        }
    }

    /// The content of the message `Budgetwarnungen` without `art` and `t` (section 15.5), or `None` without a message.
    /// A lasting disturbance comes before a passing one. The field `budgets` lists every budget of the window whose
    /// status is not `nicht_ueberschritten` (section 7a), in the order of the list `budgets`.
    #[must_use]
    pub fn meldung(&self) -> Option<Value> {
        let (stoerung, warnungen, budgets): (Value, Vec<Value>, Vec<Value>) = match &self.zustand {
            Zustand::Aus => return None,
            Zustand::Gestoert(s) => (s.clone(), Vec::new(), Vec::new()),
            Zustand::Zaehlt(z) => {
                let stoerung = z.bleibend.clone().unwrap_or_else(|| {
                    if z.lesefehler {
                        json!({"code": "ka.protokoll_fehlt"})
                    } else {
                        Value::Null
                    }
                });
                (
                    stoerung,
                    z.warnungen
                        .iter()
                        .map(|w| betrieb_json(w, &z.waehrung))
                        .collect(),
                    budgets_json(&z.budgets.liste(self.von, self.bis), &z.waehrung),
                )
            }
        };
        Some(
            json!({"bis": self.bis.text(), "budgets": budgets, "stoerung": stoerung,
            "von": self.von.text(), "warnungen": warnungen}),
        )
    }

    /// The chain lines `kosten.budget_ueberschritten` that are due (contract 5, section 6.13): one per warning of the
    /// window whose budget and month have no line in `vorhanden` yet. `vorhanden` are the lines of the source `kosten`
    /// that the caller read; lines of another kind there do not count. Each value lacks `fassung`, `vorher` and `zeit`,
    /// which the writer adds.
    #[must_use]
    pub fn faellige_zeilen(&self, vorhanden: &[Value]) -> Vec<Value> {
        let Zustand::Zaehlt(z) = &self.zustand else {
            return Vec::new();
        };
        z.warnungen
            .iter()
            .filter(|w| {
                let (p, k) = ziel_felder(&w.ziel);
                let monat = w.monat.text();
                !vorhanden.iter().any(|v| {
                    v.get("aktionsname").and_then(Value::as_str) == Some(ZEILENART)
                        && v.get("projekt") == Some(&p)
                        && v.get("kunde") == Some(&k)
                        && v.get("monat").and_then(Value::as_str) == Some(monat.as_str())
                })
            })
            .map(|w| {
                let (p, k) = ziel_felder(&w.ziel);
                json!({"aktionsname": ZEILENART, "einheit": EINHEIT_BETRIEB, "ergebnis": "gewarnt",
                    "grenze": w.grenze.to_string(), "kostenzeile": {"datei": w.datei, "zeile": w.zeile, "zeit": w.zeit},
                    "kunde": k, "monat": w.monat.text(), "projekt": p, "summe": w.summe.to_string(),
                    "waehrung": z.waehrung})
            })
            .collect()
    }
}

/// A warning in the form of section 15.5: the form of section 7 with `einheit` and `waehrung`.
fn betrieb_json(w: &Warnung, waehrung: &str) -> Value {
    let mut v = w.json();
    v["einheit"] = json!(EINHEIT_BETRIEB);
    v["waehrung"] = json!(waehrung);
    v
}

/// The budgets of the list `budgets` (section 7a) whose status is not `nicht_ueberschritten`, each with `einheit` and
/// `waehrung` as in a warning. The other fields are those of the list, unchanged.
fn budgets_json(liste: &Value, waehrung: &str) -> Vec<Value> {
    liste
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|b| {
            b.get("status").and_then(Value::as_str) != Some(Status::NichtUeberschritten.text())
        })
        .map(|b| {
            let mut v = b.clone();
            v["einheit"] = json!(EINHEIT_BETRIEB);
            v["waehrung"] = json!(waehrung);
            v
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Value, json};

    use super::{Wachkern, ZEILENART};
    use crate::kern::aufruf::Monat;
    use crate::kern::{Budget, Einstellung, Ziel};

    fn monat(text: &str) -> Monat {
        Monat::lesen(text).expect("Monat")
    }

    fn einstellung() -> Einstellung {
        Einstellung {
            an: true,
            budgets: vec![Budget {
                ziel: Ziel::Projekt("p-eins".to_owned()),
                grenze: 10,
            }],
            kunden: BTreeMap::new(),
            waehrung: Some("EUR".to_owned()),
            einheit: Some(9),
        }
    }

    fn zeile(kosten: u64, sekunde: u32) -> Value {
        json!({"aktionsname": "modellweg.aufruf", "fassung": 2, "ergebnis": "weitergereicht", "startlast": false,
            "zeit": format!("2026-12-01T00:00:{sekunde:02}.000Z"), "sitzung": "s-1", "projekt": "p-eins",
            "route": "lokal-beispiel", "kosten": kosten, "waehrung": "EUR", "einheit": 9})
    }

    fn kern() -> Wachkern {
        Wachkern::neu(Ok(einstellung()), monat("2026-12"), monat("2026-12"))
    }

    #[test]
    fn fehler_des_laders_und_ungueltige_einstellung_stoeren() {
        let k = Wachkern::neu(
            Err("firmenvorgabe.ladefehler".to_owned()),
            monat("2026-12"),
            monat("2026-12"),
        );
        assert_eq!(
            k.meldung().expect("Meldung")["stoerung"],
            json!({"code": "ka.vorgabe", "grund": "firmenvorgabe.ladefehler"})
        );
        assert!(!k.zaehlt());
        let mut e = einstellung();
        e.budgets[0].grenze = 0;
        let k = Wachkern::neu(Ok(e), monat("2026-12"), monat("2026-12"));
        assert_eq!(
            k.meldung().expect("Meldung")["stoerung"],
            json!({"code": "ka.vorgabe", "grund": "kosten.einstellung_ungueltig"})
        );
    }

    #[test]
    fn ohne_budget_keine_meldung() {
        let mut e = einstellung();
        e.budgets.clear();
        let mut k = Wachkern::neu(Ok(e), monat("2026-12"), monat("2026-12"));
        k.zeile("", "gateway-2026-12.jsonl", 1, &zeile(11, 1));
        assert_eq!(k.meldung(), None);
        assert!(!k.zaehlt());
    }

    #[test]
    fn faellige_zeilen_nur_ohne_vorhandene_zeile() {
        let mut k = kern();
        assert!(k.zaehlt());
        assert_eq!(k.faellige_zeilen(&[]), Vec::<Value>::new());
        k.zeile("", "gateway-2026-12.jsonl", 1, &zeile(11, 1));
        let faellig = k.faellige_zeilen(&[]);
        assert_eq!(
            faellig,
            vec![
                json!({"aktionsname": ZEILENART, "einheit": 9, "ergebnis": "gewarnt", "grenze": "10",
                "kostenzeile": {"datei": "gateway-2026-12.jsonl", "zeile": 1, "zeit": "2026-12-01T00:00:01.000Z"},
                "kunde": null, "monat": "2026-12", "projekt": "p-eins", "summe": "11", "waehrung": "EUR"})
            ]
        );
        // the line of the chain counts by budget and month, not by its other fields
        let mut vorhanden = faellig[0].clone();
        vorhanden["summe"] = json!("12");
        assert_eq!(k.faellige_zeilen(&[vorhanden.clone()]), Vec::<Value>::new());
        // another month, another budget or another kind does not count
        for (feld, wert) in [
            ("monat", json!("2026-11")),
            ("projekt", json!("p-zwei")),
            ("kunde", json!("p-eins")),
            ("aktionsname", json!("vorgabe.geladen")),
        ] {
            let mut anders = vorhanden.clone();
            anders[feld] = wert;
            assert_eq!(k.faellige_zeilen(&[anders]).len(), 1, "{feld}");
        }
    }

    #[test]
    fn bleibende_stoerung_vor_lesefehler_und_nur_die_erste() {
        let mut k = kern();
        k.gelesen(false);
        assert_eq!(
            k.meldung().expect("Meldung")["stoerung"],
            json!({"code": "ka.protokoll_fehlt"})
        );
        k.bruch("gateway-2026-12.jsonl", "kette_gebrochen", Some(3));
        k.bruch("gateway-2026-12.jsonl", "anderer", Some(4));
        assert_eq!(
            k.meldung().expect("Meldung")["stoerung"],
            json!({"code": "ka.kette_bruch",
                "bruch": {"datei": "gateway-2026-12.jsonl", "grund": "kette_gebrochen", "zeile": 3}})
        );
        assert!(!k.zaehlt());
        k.gelesen(true);
        assert_eq!(
            k.meldung().expect("Meldung")["stoerung"]["code"],
            json!("ka.kette_bruch")
        );
    }
}

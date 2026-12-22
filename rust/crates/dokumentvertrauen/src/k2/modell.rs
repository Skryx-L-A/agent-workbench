//! Geglättetes Zeichen-n-Gramm-Modell (Witten-Bell) mit der Rechenreihenfolge von Python.

use std::fmt::Write;

use formate::kette::sha256_hex;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    NGRAMM_MIN_ZEICHEN, NGRAMM_STANDARD_BITS, START, normalisierung::normalisiere_zeichen,
};
use crate::python::{gleitkomma, text::ab_start};
use crate::vertrag::json::{schreibe_kanonisch, schreibe_text};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const MODELL_SCHEMA: &str = "v24-modell/1";
pub const ART: &str = "ngramm";

/// Statistik der ok-Texte; die Werte bleiben, wie sie sind (Zahl, Float oder `null`).
#[derive(Debug, Clone, PartialEq)]
pub struct Referenz {
    pub n: Wert,
    pub mittel: Wert,
    pub streuung: Wert,
}

impl Referenz {
    pub fn leer() -> Self {
        Self {
            n: Wert::Int(0),
            mittel: Wert::Null,
            streuung: Wert::Null,
        }
    }

    pub fn als_wert(&self) -> Wert {
        Wert::abbild([
            ("n", self.n.clone()),
            ("mittel", self.mittel.clone()),
            ("streuung", self.streuung.clone()),
        ])
    }
}

pub type Zaehler = FxHashMap<String, u64>;

/// Zähler je Ordnung; `kontext` hält je Vorgänger Summe und Zahl der verschiedenen Fortsetzungen.
#[derive(Debug, Clone)]
pub struct Ngramm {
    ordnungen: Vec<usize>,
    zaehler: Vec<Zaehler>,
    kontext: Vec<FxHashMap<String, (u64, u64)>>,
    alphabet: u64,
}

impl Ngramm {
    pub fn neu(zaehler: impl IntoIterator<Item = (usize, Zaehler)>) -> Ergebnis<Self> {
        let mut paare: Vec<(usize, Zaehler)> = zaehler.into_iter().collect();
        paare.sort_by_key(|(n, _)| *n);
        if paare.is_empty() || paare.windows(2).any(|w| w[0].0 == w[1].0) || paare[0].0 == 0 {
            return Err(Fehler::neu(
                "Ngramm: Ordnungen müssen eindeutig und positiv sein",
            ));
        }
        let ordnungen: Vec<usize> = paare.iter().map(|(n, _)| *n).collect();
        let mut zeichen = FxHashSet::default();
        let mut kontext = Vec::with_capacity(paare.len());
        for (i, (_, z)) in paare.iter().enumerate() {
            let mut kn: FxHashMap<String, (u64, u64)> = FxHashMap::default();
            for (gramm, anzahl) in z {
                let letzte = gramm.char_indices().next_back().map_or(0, |(b, _)| b);
                let vorgaenger = &gramm[..letzte];
                if let Some(eintrag) = kn.get_mut(vorgaenger) {
                    eintrag.0 += anzahl;
                    eintrag.1 += 1;
                } else {
                    kn.insert(vorgaenger.to_owned(), (*anzahl, 1));
                }
                if i == 0 {
                    zeichen.extend(gramm.chars());
                }
            }
            kontext.push(kn);
        }
        Ok(Self {
            ordnungen,
            zaehler: paare.into_iter().map(|(_, z)| z).collect(),
            kontext,
            alphabet: zeichen.len() as u64 + 1,
        })
    }

    pub fn ordnungen(&self) -> &[usize] {
        &self.ordnungen
    }

    pub fn alphabet(&self) -> u64 {
        self.alphabet
    }

    /// Zähler je Ordnung in aufsteigender Ordnung, in unbestimmter Reihenfolge der Einträge.
    pub fn zaehler_je_ordnung(&self) -> impl Iterator<Item = (usize, &Zaehler)> {
        self.ordnungen.iter().copied().zip(&self.zaehler)
    }

    fn rechne(&self, i: usize, h: &str, gramm: &str, p: f64) -> f64 {
        let (summe, typen) = self.kontext[i].get(h).copied().unwrap_or((0, 0));
        if summe == 0 {
            return p;
        }
        let anzahl = self.zaehler[i].get(gramm).copied().unwrap_or(0);
        (anzahl as f64 + typen as f64 * p) / (summe + typen) as f64
    }

    /// Wie `Ngramm._p` (auch mit dem negativen Teilstück-Start bei zu kurzem Kontext).
    pub fn p(&self, kontext: &str, zeichen: &str) -> f64 {
        let laenge = kontext.chars().count() as isize;
        let mut p = 1.0 / self.alphabet as f64;
        for (i, &n) in self.ordnungen.iter().enumerate() {
            let h = if n > 1 {
                ab_start(kontext, laenge - (n as isize - 1))
            } else {
                ""
            };
            p = self.rechne(i, h, &[h, zeichen].concat(), p);
        }
        p
    }

    /// Mittlere Kreuzentropie in Bit je Zeichen; `None` bei zu kurzem Text.
    pub fn bits_je_zeichen(&self, text: &str) -> Option<f64> {
        let t = normalisiere_zeichen(text);
        let laenge = t.chars().count();
        if laenge < NGRAMM_MIN_ZEICHEN {
            return None;
        }
        let versatz = self.ordnungen.last().map_or(0, |n| n - 1);
        let mut puffer = String::with_capacity(versatz * START.len_utf8() + t.len());
        puffer.extend(std::iter::repeat_n(START, versatz));
        puffer.push_str(&t);
        let grenzen: Vec<usize> = puffer
            .char_indices()
            .map(|(b, _)| b)
            .chain(std::iter::once(puffer.len()))
            .collect();
        let start = 1.0 / self.alphabet as f64;
        let summe = gleitkomma::summe((0..laenge).map(|i| {
            let ende = versatz + i;
            let mut p = start;
            for (j, &n) in self.ordnungen.iter().enumerate() {
                let von = if n > 1 { ende - (n - 1) } else { ende };
                let h = &puffer[grenzen[von]..grenzen[ende]];
                p = self.rechne(j, h, &puffer[grenzen[von]..grenzen[ende + 1]], p);
            }
            -p.log2()
        }));
        Some(summe / laenge as f64)
    }

    /// Einträge je Ordnung, nach Gramm sortiert (wie `sorted(zaehler[n].items())`).
    pub fn sortierte_eintraege(&self) -> Vec<(usize, Vec<(&str, u64)>)> {
        self.ordnungen
            .iter()
            .zip(&self.zaehler)
            .map(|(&n, z)| {
                let mut eintraege: Vec<(&str, u64)> =
                    z.iter().map(|(g, c)| (g.as_str(), *c)).collect();
                eintraege.sort_unstable_by(|a, b| a.0.cmp(b.0));
                (n, eintraege)
            })
            .collect()
    }

    /// Prüfsumme wie `_sha`: SHA-256 über das kanonische JSON von Schema, Art, Version und Inhalt.
    pub fn sha256(&self, version: &str, referenz: &Referenz) -> Ergebnis<String> {
        let mut rumpf = String::new();
        self.schreibe_rumpf(&mut rumpf, version, referenz)?;
        Ok(sha256_hex(rumpf.as_bytes()))
    }

    fn schreibe_rumpf(
        &self,
        ziel: &mut impl Write,
        version: &str,
        referenz: &Referenz,
    ) -> Ergebnis<()> {
        let fehler = |_| Fehler::neu("Schreiben fehlgeschlagen");
        ziel.write_str("{\"art\":\"ngramm\",\"inhalt\":{\"ordnungen\":[")
            .map_err(fehler)?;
        for (i, (n, eintraege)) in self.sortierte_eintraege().into_iter().enumerate() {
            if i > 0 {
                ziel.write_char(',').map_err(fehler)?;
            }
            write!(ziel, "[{n},[").map_err(fehler)?;
            for (j, (gramm, anzahl)) in eintraege.into_iter().enumerate() {
                if j > 0 {
                    ziel.write_char(',').map_err(fehler)?;
                }
                ziel.write_char('[').map_err(fehler)?;
                schreibe_text(ziel, gramm).map_err(fehler)?;
                write!(ziel, ",{anzahl}]").map_err(fehler)?;
            }
            ziel.write_str("]]").map_err(fehler)?;
        }
        ziel.write_str("],\"referenz\":").map_err(fehler)?;
        schreibe_kanonisch(ziel, &referenz.als_wert())?;
        write!(ziel, "}},\"schema\":\"{MODELL_SCHEMA}\",\"version\":").map_err(fehler)?;
        schreibe_text(ziel, version).map_err(fehler)?;
        ziel.write_char('}').map_err(fehler)
    }
}

/// Modell mit Metadaten und Prüfsumme, wie Python-`Ngramm` es als Datei trägt.
#[derive(Debug, Clone)]
pub struct Modelldatei {
    pub ngramm: Ngramm,
    pub version: String,
    pub referenz: Referenz,
    pub sha256: String,
}

fn zahl(wert: &Wert) -> Ergebnis<u64> {
    wert.als_int()
        .and_then(|n| u64::try_from(n).ok())
        .ok_or_else(|| Fehler::neu("Modelldatei: Zahl erwartet"))
}

impl Modelldatei {
    pub fn neu(ngramm: Ngramm, version: String, referenz: Referenz) -> Ergebnis<Self> {
        let sha256 = ngramm.sha256(&version, &referenz)?;
        Ok(Self {
            ngramm,
            version,
            referenz,
            sha256,
        })
    }

    /// Wie `Ngramm.aus_dict` samt `pruefe_modelldatei` (Schlüssel, Schema, Art, Herkunft, Summe).
    pub fn aus_wert(daten: &Wert) -> Ergebnis<Self> {
        let fehler = |text: &str| Fehler::neu(format!("Modelldatei: {text}"));
        let feld = |name: &str| daten.feld(name).ok_or_else(|| fehler("Schlüssel"));
        let schema = feld("schema")?;
        let art = feld("art")?;
        let version = feld("version")?;
        let herkunft = feld("herkunft")?;
        let inhalt = feld("inhalt")?;
        let sha = feld("sha256")?;
        if schema.als_text() != Some(MODELL_SCHEMA) || art.als_text() != Some(ART) {
            return Err(fehler("Schema oder Art"));
        }
        if herkunft.als_text() != Some("kalibrierung") {
            return Err(fehler("Modelle dürfen nur aus der Kalibrierung stammen"));
        }
        let version = version
            .als_text()
            .ok_or_else(|| fehler("Version"))?
            .to_owned();
        let referenz = inhalt.feld("referenz").ok_or_else(|| fehler("Referenz"))?;
        let referenz = Referenz {
            n: referenz.feld("n").cloned().unwrap_or(Wert::Null),
            mittel: referenz.feld("mittel").cloned().unwrap_or(Wert::Null),
            streuung: referenz.feld("streuung").cloned().unwrap_or(Wert::Null),
        };
        let mut zaehler = Vec::new();
        let ordnungen = inhalt.feld("ordnungen").and_then(Wert::als_liste);
        for ordnung in ordnungen.ok_or_else(|| fehler("Ordnungen"))? {
            let [n, eintraege] = ordnung.als_liste().ok_or_else(|| fehler("Ordnung"))? else {
                return Err(fehler("Ordnung"));
            };
            let mut z = Zaehler::default();
            for eintrag in eintraege.als_liste().ok_or_else(|| fehler("Einträge"))? {
                let [gramm, anzahl] = eintrag.als_liste().ok_or_else(|| fehler("Eintrag"))? else {
                    return Err(fehler("Eintrag"));
                };
                let gramm = gramm.als_text().ok_or_else(|| fehler("Gramm"))?;
                z.insert(gramm.to_owned(), zahl(anzahl)?);
            }
            zaehler.push((zahl(n)? as usize, z));
        }
        let ngramm = Ngramm::neu(zaehler)?;
        let berechnet = ngramm.sha256(&version, &referenz)?;
        if sha.als_text() != Some(berechnet.as_str()) {
            return Err(fehler("Prüfsumme"));
        }
        Ok(Self {
            ngramm,
            version,
            referenz,
            sha256: berechnet,
        })
    }

    /// Wie `Ngramm.als_dict()`, Schlüssel in der Einfügereihenfolge von Python.
    pub fn als_wert(&self) -> Wert {
        let ordnungen = self
            .ngramm
            .sortierte_eintraege()
            .into_iter()
            .map(|(n, eintraege)| {
                let paare = eintraege
                    .into_iter()
                    .map(|(g, c)| Wert::Liste(vec![Wert::Text(g.to_owned()), Wert::Int(c as i64)]))
                    .collect();
                Wert::Liste(vec![Wert::Int(n as i64), Wert::Liste(paare)])
            })
            .collect();
        Wert::abbild([
            ("schema", Wert::Text(MODELL_SCHEMA.to_owned())),
            ("art", Wert::Text(ART.to_owned())),
            ("version", Wert::Text(self.version.clone())),
            ("herkunft", Wert::Text("kalibrierung".to_owned())),
            (
                "inhalt",
                Wert::abbild([
                    ("ordnungen", Wert::Liste(ordnungen)),
                    ("referenz", self.referenz.als_wert()),
                ]),
            ),
            ("sha256", Wert::Text(self.sha256.clone())),
        ])
    }
}

fn als_f64(wert: &Wert) -> Option<f64> {
    match wert {
        Wert::Float(x) => Some(*x),
        Wert::Int(i) => Some(*i as f64),
        _ => None,
    }
}

/// `Ngramm.schwelle(sigma)`: Mittel plus Sigma-fache Streuung der ok-Texte (mindestens 0,1), sonst ein fester Standard.
pub fn ngramm_schwelle(modell: &Modelldatei, sigma: f64) -> Ergebnis<f64> {
    let Some(mittel) = als_f64(&modell.referenz.mittel) else {
        return Ok(NGRAMM_STANDARD_BITS);
    };
    let streuung = als_f64(&modell.referenz.streuung)
        .ok_or_else(|| Fehler::neu("Referenz: streuung fehlt"))?;
    Ok(mittel + sigma * if 0.1 > streuung { 0.1 } else { streuung })
}

/// `konvmerkmale.k2_auffaellig`: wahr, wenn die Kreuzentropie des Textes über der Grenze der Kalibrierung liegt.
pub fn k2_auffaellig(text: &str, modell: &Modelldatei, sigma: f64) -> Ergebnis<bool> {
    let Some(bits) = modell.ngramm.bits_je_zeichen(text) else {
        return Ok(false);
    };
    Ok(bits > ngramm_schwelle(modell, sigma)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modell() -> Ngramm {
        let mut z3 = Zaehler::default();
        let mut z4 = Zaehler::default();
        for (g, c) in [("abc", 2u64), ("bcd", 1), ("cde", 1)] {
            z3.insert(g.to_owned(), c);
        }
        for (g, c) in [("abcd", 2u64), ("bcde", 1)] {
            z4.insert(g.to_owned(), c);
        }
        Ngramm::neu([(4, z4), (3, z3)]).unwrap()
    }

    #[test]
    fn alphabet_zaehlt_zeichen_der_ersten_ordnung_plus_eins() {
        assert_eq!(modell().alphabet(), 6);
        assert_eq!(modell().ordnungen(), [3, 4]);
    }

    #[test]
    fn p_interpoliert_niedrige_vor_hohen_ordnungen() {
        let m = modell();
        let p3 = (1.0 + 1.0 / 6.0) / 2.0;
        assert_eq!(m.p("abc", "d"), (2.0 + p3) / 3.0);
        assert_eq!(m.p("zbc", "d"), p3);
        assert_eq!(m.p("zz", "q"), 1.0 / 6.0);
        assert_eq!(m.p("", "a"), 1.0 / 6.0);
    }

    #[test]
    fn zu_kurzer_text_hat_keine_bits() {
        assert_eq!(modell().bits_je_zeichen("kurz"), None);
    }

    #[test]
    fn auffaelligkeitsgrenze_nutzt_mindeststreuung_und_standard() {
        let mit = |mittel, streuung| {
            let referenz = Referenz {
                n: Wert::Int(5),
                mittel,
                streuung,
            };
            Modelldatei::neu(modell(), "t".to_owned(), referenz).unwrap()
        };
        assert_eq!(
            ngramm_schwelle(&mit(Wert::Null, Wert::Null), 3.0).unwrap(),
            4.5
        );
        let klein = ngramm_schwelle(&mit(Wert::Float(4.0), Wert::Float(0.05)), 3.0);
        assert_eq!(klein.unwrap(), 4.0 + 3.0 * 0.1);
        assert_eq!(
            ngramm_schwelle(&mit(Wert::Int(4), Wert::Float(0.5)), 2.0).unwrap(),
            5.0
        );
        assert!(ngramm_schwelle(&mit(Wert::Float(4.0), Wert::Null), 3.0).is_err());
        assert!(!k2_auffaellig("kurz", &mit(Wert::Float(0.0), Wert::Float(0.0)), 3.0).unwrap());
    }

    #[test]
    fn ordnungen_muessen_gueltig_sein() {
        assert!(Ngramm::neu(Vec::new()).is_err());
        assert!(Ngramm::neu([(0, Zaehler::default())]).is_err());
    }
}

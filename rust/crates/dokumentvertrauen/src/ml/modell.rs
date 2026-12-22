//! Eingefrorenes Klassifikatormodell: Prüfung, kanonisches JSON samt SHA-256, Wertemodell und Vorhersage.

use std::fmt::Write;

use formate::kette::sha256_hex;

use super::vorbereitung::ueberlauf;
use super::{KLASSEN, KLASSEN_ANZAHL, SCHEMA};
use crate::python::gleitkomma::{darstellung, exp, max2, maximum, min2, summe, teile};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Zahl, die Python als `int` oder `float` hält (`rate` und `l2` bleiben, wie übergeben).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zahl {
    Int(i64),
    Float(f64),
}

impl Zahl {
    pub fn als_f64(self) -> f64 {
        match self {
            Zahl::Int(i) => i as f64,
            Zahl::Float(x) => x,
        }
    }

    fn als_wert(self) -> Wert {
        match self {
            Zahl::Int(i) => Wert::Int(i),
            Zahl::Float(x) => Wert::Float(x),
        }
    }

    fn aus_wert(wert: &Wert) -> Ergebnis<Self> {
        match wert {
            Wert::Int(i) => Ok(Zahl::Int(*i)),
            Wert::Float(x) => Ok(Zahl::Float(*x)),
            _ => Err(Fehler::neu("ungueltige Modellparameter")),
        }
    }
}

/// Parameter in der Reihenfolge, in der `_pack` sie ablegt.
#[derive(Debug, Clone, PartialEq)]
pub enum Parameter {
    Lr {
        epochen: i64,
        rate: Zahl,
        l2: Zahl,
        max_merkmale: i64,
    },
    Boosting {
        runden: i64,
        rate: Zahl,
        l2: Zahl,
        min_blatt: i64,
        max_merkmale: i64,
        max_schnitte: i64,
    },
}

impl Parameter {
    pub fn rate(&self) -> Zahl {
        match self {
            Parameter::Lr { rate, .. } | Parameter::Boosting { rate, .. } => *rate,
        }
    }

    pub fn l2(&self) -> Zahl {
        match self {
            Parameter::Lr { l2, .. } | Parameter::Boosting { l2, .. } => *l2,
        }
    }

    pub fn art(&self) -> &'static str {
        match self {
            Parameter::Lr { .. } => "lr",
            Parameter::Boosting { .. } => "boosting",
        }
    }

    fn ganze(&self) -> Vec<i64> {
        match self {
            Parameter::Lr {
                epochen,
                max_merkmale,
                ..
            } => vec![*epochen, *max_merkmale],
            Parameter::Boosting {
                runden,
                min_blatt,
                max_merkmale,
                max_schnitte,
                ..
            } => {
                vec![*runden, *min_blatt, *max_merkmale, *max_schnitte]
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stump {
    pub merkmal: Option<usize>,
    pub schnitt: f64,
    pub links: Vec<f64>,
    pub rechts: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Zustand {
    Lr {
        gewichte: Vec<Vec<f64>>,
    },
    Boosting {
        initial: Vec<f64>,
        stumps: Vec<Stump>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Klassifikator {
    pub merkmale: Vec<String>,
    pub mittel: Vec<f64>,
    pub skalen: Vec<f64>,
    pub parameter: Parameter,
    pub zustand: Zustand,
    pub trainingszeilen: i64,
    pub sha256: String,
}

/// Softmax mit abgezogenem Maximum wie `_softmax`; `Err` bei Division durch 0.
pub fn softmax(z: &[f64; KLASSEN_ANZAHL]) -> Ergebnis<[f64; KLASSEN_ANZAHL]> {
    let groesste = maximum(z).unwrap_or(0.0);
    let mut e = [0.0; KLASSEN_ANZAHL];
    for (a, x) in e.iter_mut().zip(z) {
        *a = exp(x - groesste);
    }
    let n = summe(e);
    if n == 0.0 {
        return Err(ueberlauf());
    }
    Ok(e.map(|x| x / n))
}

fn json_zahl(ziel: &mut String, x: f64) -> Ergebnis<()> {
    if !x.is_finite() {
        return Err(Fehler::neu(
            "Out of range float values are not JSON compliant",
        ));
    }
    ziel.push_str(&darstellung(x));
    Ok(())
}

fn json_floats(ziel: &mut String, werte: &[f64]) -> Ergebnis<()> {
    ziel.push('[');
    for (i, x) in werte.iter().enumerate() {
        if i > 0 {
            ziel.push(',');
        }
        json_zahl(ziel, *x)?;
    }
    ziel.push(']');
    Ok(())
}

/// Text wie `json.dumps(..., ensure_ascii=True)`: alles außerhalb von Leerzeichen bis `~` wird maskiert.
fn json_text(ziel: &mut String, text: &str) {
    ziel.push('"');
    for zeichen in text.chars() {
        match zeichen {
            '"' => ziel.push_str("\\\""),
            '\\' => ziel.push_str("\\\\"),
            '\n' => ziel.push_str("\\n"),
            '\r' => ziel.push_str("\\r"),
            '\t' => ziel.push_str("\\t"),
            '\u{8}' => ziel.push_str("\\b"),
            '\u{c}' => ziel.push_str("\\f"),
            ' '..='~' => ziel.push(zeichen),
            _ => {
                let mut einheiten = [0u16; 2];
                for einheit in zeichen.encode_utf16(&mut einheiten) {
                    let _ = write!(ziel, "\\u{einheit:04x}");
                }
            }
        }
    }
    ziel.push('"');
}

fn json_zahl_wert(ziel: &mut String, zahl: Zahl) -> Ergebnis<()> {
    match zahl {
        Zahl::Int(i) => {
            let _ = write!(ziel, "{i}");
            Ok(())
        }
        Zahl::Float(x) => json_zahl(ziel, x),
    }
}

fn weiter(ziel: &mut String, schluessel: &str) {
    ziel.push(',');
    json_text(ziel, schluessel);
    ziel.push(':');
}

impl Klassifikator {
    /// Baut das Modell wie `_pack`: Prüfsumme über das kanonische JSON, danach `pruefe`.
    pub fn neu(
        merkmale: Vec<String>,
        mittel: Vec<f64>,
        skalen: Vec<f64>,
        parameter: Parameter,
        zustand: Zustand,
        trainingszeilen: i64,
    ) -> Ergebnis<Self> {
        let mut modell = Self {
            merkmale,
            mittel,
            skalen,
            parameter,
            zustand,
            trainingszeilen,
            sha256: String::new(),
        };
        modell.sha256 = modell.berechne_sha256()?;
        modell.pruefe()?;
        Ok(modell)
    }

    fn json_parameter(&self, ziel: &mut String) -> Ergebnis<()> {
        ziel.push('{');
        let ganz = |ziel: &mut String, name: &str, wert: i64| {
            json_text(ziel, name);
            let _ = write!(ziel, ":{wert}");
        };
        let zahl = |ziel: &mut String, name: &str, wert: Zahl| -> Ergebnis<()> {
            json_text(ziel, name);
            ziel.push(':');
            json_zahl_wert(ziel, wert)
        };
        match &self.parameter {
            Parameter::Lr {
                epochen,
                rate,
                l2,
                max_merkmale,
            } => {
                ganz(ziel, "epochen", *epochen);
                ziel.push(',');
                zahl(ziel, "l2", *l2)?;
                ziel.push(',');
                ganz(ziel, "max_merkmale", *max_merkmale);
                ziel.push(',');
                zahl(ziel, "rate", *rate)?;
            }
            Parameter::Boosting {
                runden,
                rate,
                l2,
                min_blatt,
                max_merkmale,
                max_schnitte,
            } => {
                zahl(ziel, "l2", *l2)?;
                ziel.push(',');
                ganz(ziel, "max_merkmale", *max_merkmale);
                ziel.push(',');
                ganz(ziel, "max_schnitte", *max_schnitte);
                ziel.push(',');
                ganz(ziel, "min_blatt", *min_blatt);
                ziel.push(',');
                zahl(ziel, "rate", *rate)?;
                ziel.push(',');
                ganz(ziel, "runden", *runden);
            }
        }
        ziel.push('}');
        Ok(())
    }

    fn json_zustand(&self, ziel: &mut String) -> Ergebnis<()> {
        match &self.zustand {
            Zustand::Lr { gewichte } => {
                ziel.push_str("{\"gewichte\":[");
                for (i, w) in gewichte.iter().enumerate() {
                    if i > 0 {
                        ziel.push(',');
                    }
                    json_floats(ziel, w)?;
                }
                ziel.push_str("]}");
            }
            Zustand::Boosting { initial, stumps } => {
                ziel.push_str("{\"initial\":");
                json_floats(ziel, initial)?;
                ziel.push_str(",\"stumps\":[");
                for (i, s) in stumps.iter().enumerate() {
                    if i > 0 {
                        ziel.push(',');
                    }
                    ziel.push_str("{\"links\":");
                    json_floats(ziel, &s.links)?;
                    ziel.push_str(",\"merkmal\":");
                    match s.merkmal {
                        Some(m) => {
                            let _ = write!(ziel, "{m}");
                        }
                        None => ziel.push_str("null"),
                    }
                    ziel.push_str(",\"rechts\":");
                    json_floats(ziel, &s.rechts)?;
                    ziel.push_str(",\"schnitt\":");
                    json_zahl(ziel, s.schnitt)?;
                    ziel.push('}');
                }
                ziel.push_str("]}");
            }
        }
        Ok(())
    }

    /// Kanonisches JSON (`sort_keys`, kompakt, ASCII) wie `_json`, mit oder ohne Feld `sha256`.
    pub fn kanonisch(&self, mit_sha256: bool) -> Ergebnis<String> {
        let mut aus = String::with_capacity(4096);
        aus.push_str("{\"art\":");
        json_text(&mut aus, self.parameter.art());
        aus.push_str(",\"klassen\":[");
        for (i, k) in KLASSEN.iter().enumerate() {
            if i > 0 {
                aus.push(',');
            }
            json_text(&mut aus, k);
        }
        aus.push_str("],\"merkmale\":[");
        for (i, name) in self.merkmale.iter().enumerate() {
            if i > 0 {
                aus.push(',');
            }
            json_text(&mut aus, name);
        }
        aus.push_str("],\"mittel\":");
        json_floats(&mut aus, &self.mittel)?;
        aus.push_str(",\"parameter\":");
        self.json_parameter(&mut aus)?;
        weiter(&mut aus, "schema");
        json_text(&mut aus, SCHEMA);
        if mit_sha256 {
            weiter(&mut aus, "sha256");
            json_text(&mut aus, &self.sha256);
        }
        weiter(&mut aus, "skalen");
        json_floats(&mut aus, &self.skalen)?;
        let _ = write!(aus, ",\"trainingszeilen\":{}", self.trainingszeilen);
        aus.push_str(",\"zustand\":");
        self.json_zustand(&mut aus)?;
        aus.push('}');
        Ok(aus)
    }

    fn berechne_sha256(&self) -> Ergebnis<String> {
        Ok(sha256_hex(self.kanonisch(false)?.as_bytes()))
    }

    /// Wie `serialisiere`: kanonisches JSON samt Prüfsumme und Zeilenende.
    pub fn serialisiere(&self) -> Ergebnis<String> {
        self.pruefe()?;
        Ok(self.kanonisch(true)? + "\n")
    }

    /// Prüft Dimensionen, endliche Zahlen und Parameter ohne die Prüfsumme (die Vorhersage prüft nur das).
    pub fn pruefe_form(&self) -> Ergebnis<()> {
        let ungueltig = |text: &str| Err(Fehler::neu(text));
        if self.trainingszeilen < 1 {
            return ungueltig("ungueltiges Klassifikatorschema");
        }
        let d = self.merkmale.len();
        let falsch_geordnet = self.merkmale.windows(2).any(|w| w[0] >= w[1]);
        if falsch_geordnet || self.mittel.len() != d || self.skalen.len() != d {
            return ungueltig("ungueltige Merkmalsdimensionen");
        }
        if self.mittel.iter().any(|v| !v.is_finite()) {
            return ungueltig("nicht endlicher Zahlenwert");
        }
        if self.skalen.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return ungueltig("ungueltige Skalierung");
        }
        let (rate, l2) = (
            self.parameter.rate().als_f64(),
            self.parameter.l2().als_f64(),
        );
        if !rate.is_finite() || rate <= 0.0 || !l2.is_finite() || l2 < 0.0 {
            return ungueltig("ungueltige Lernrate oder Regularisierung");
        }
        if self.parameter.ganze().iter().any(|&g| g < 1) {
            return ungueltig("ungueltige ganzzahlige Modellparameter");
        }
        let endlich = |v: &[f64]| v.iter().all(|x| x.is_finite());
        match (&self.parameter, &self.zustand) {
            (Parameter::Lr { .. }, Zustand::Lr { gewichte }) => {
                if gewichte.len() != KLASSEN_ANZAHL {
                    return ungueltig("ungueltige LR-Dimensionen");
                }
                if gewichte.iter().any(|w| w.len() != d + 1 || !endlich(w)) {
                    return ungueltig("ungueltige Vektordimension");
                }
            }
            (Parameter::Boosting { runden, .. }, Zustand::Boosting { initial, stumps }) => {
                if initial.len() != KLASSEN_ANZAHL {
                    return ungueltig("ungueltiges Boosting");
                }
                if stumps.len() as i64 != *runden {
                    return ungueltig("leeres Boosting");
                }
                let vektor_ok = |v: &[f64]| v.len() == KLASSEN_ANZAHL && endlich(v);
                let stump_ok = |s: &Stump| {
                    s.merkmal.is_none_or(|m| m < d)
                        && s.schnitt.is_finite()
                        && vektor_ok(&s.links)
                        && vektor_ok(&s.rechts)
                };
                if !vektor_ok(initial) || !stumps.iter().all(stump_ok) {
                    return ungueltig("ungueltiger Stump");
                }
            }
            _ => return ungueltig("ungueltiges Klassifikatorschema"),
        }
        Ok(())
    }

    /// Wie `pruefe` in Python: Form, endliche Zahlen und Prüfsumme.
    pub fn pruefe(&self) -> Ergebnis<()> {
        self.pruefe_form()?;
        if self.berechne_sha256()? != self.sha256 {
            return Err(Fehler::neu("Klassifikator-Pruefsumme weicht ab"));
        }
        Ok(())
    }

    /// Das Modell als geordnetes Abbild wie das Python-Dict (Reihenfolge der Schlüssel bleibt).
    pub fn als_wert(&self) -> Wert {
        let floats = |v: &[f64]| Wert::Liste(v.iter().map(|x| Wert::Float(*x)).collect());
        let parameter = match &self.parameter {
            Parameter::Lr {
                epochen,
                rate,
                l2,
                max_merkmale,
            } => Wert::abbild([
                ("epochen", Wert::Int(*epochen)),
                ("rate", rate.als_wert()),
                ("l2", l2.als_wert()),
                ("max_merkmale", Wert::Int(*max_merkmale)),
            ]),
            Parameter::Boosting {
                runden,
                rate,
                l2,
                min_blatt,
                max_merkmale,
                max_schnitte,
            } => Wert::abbild([
                ("runden", Wert::Int(*runden)),
                ("rate", rate.als_wert()),
                ("l2", l2.als_wert()),
                ("min_blatt", Wert::Int(*min_blatt)),
                ("max_merkmale", Wert::Int(*max_merkmale)),
                ("max_schnitte", Wert::Int(*max_schnitte)),
            ]),
        };
        let stump_wert = |s: &Stump| {
            let merkmal = s.merkmal.map_or(Wert::Null, |m| Wert::Int(m as i64));
            Wert::abbild([
                ("merkmal", merkmal),
                ("schnitt", Wert::Float(s.schnitt)),
                ("links", floats(&s.links)),
                ("rechts", floats(&s.rechts)),
            ])
        };
        let zustand = match &self.zustand {
            Zustand::Lr { gewichte } => {
                let zeilen = gewichte.iter().map(|w| floats(w)).collect();
                Wert::abbild([("gewichte", Wert::Liste(zeilen))])
            }
            Zustand::Boosting { initial, stumps } => Wert::abbild([
                ("initial", floats(initial)),
                (
                    "stumps",
                    Wert::Liste(stumps.iter().map(stump_wert).collect()),
                ),
            ]),
        };
        let text = |t: &str| Wert::Text(t.to_owned());
        Wert::abbild([
            ("schema", text(SCHEMA)),
            ("art", text(self.parameter.art())),
            (
                "klassen",
                Wert::Liste(KLASSEN.iter().map(|k| text(k)).collect()),
            ),
            (
                "merkmale",
                Wert::Liste(self.merkmale.iter().map(|k| text(k)).collect()),
            ),
            ("mittel", floats(&self.mittel)),
            ("skalen", floats(&self.skalen)),
            ("parameter", parameter),
            ("zustand", zustand),
            ("trainingszeilen", Wert::Int(self.trainingszeilen)),
            ("sha256", Wert::Text(self.sha256.clone())),
        ])
    }

    /// Liest ein Modell aus dem Wertemodell (Falldatei); nur genau typisierte Modelle, danach `pruefe`.
    pub fn aus_wert(wert: &Wert) -> Ergebnis<Self> {
        let Wert::Abbild(eintraege) = wert else {
            return Err(Fehler::neu("ungueltiges Klassifikatorschema"));
        };
        let schema = || Fehler::neu("ungueltiges Klassifikatorschema");
        let feld = |name: &str| wert.feld(name).ok_or_else(schema);
        if eintraege.len() != 10 {
            return Err(schema());
        }
        if text(feld("schema")?)? != SCHEMA {
            return Err(schema());
        }
        let klassen = liste(feld("klassen")?)?;
        let klassen: Vec<&str> = klassen.iter().map(text).collect::<Ergebnis<_>>()?;
        if klassen != KLASSEN {
            return Err(schema());
        }
        let art = text(feld("art")?)?;
        let merkmale: Vec<String> = liste(feld("merkmale")?)?
            .iter()
            .map(|w| text(w).map(str::to_owned))
            .collect::<Ergebnis<_>>()?;
        let p = feld("parameter")?;
        let pf = |name: &str| p.feld(name).ok_or_else(schema);
        let z = feld("zustand")?;
        let (parameter, zustand) = match art {
            "lr" => {
                if !matches!(p, Wert::Abbild(e) if e.len() == 4) {
                    return Err(schema());
                }
                let gewichte = match z {
                    Wert::Abbild(e) if e.len() == 1 => {
                        let w = z.feld("gewichte").ok_or_else(schema)?;
                        liste(w)?.iter().map(floats).collect::<Ergebnis<Vec<_>>>()?
                    }
                    _ => return Err(schema()),
                };
                (
                    Parameter::Lr {
                        epochen: ganz(pf("epochen")?)?,
                        rate: Zahl::aus_wert(pf("rate")?)?,
                        l2: Zahl::aus_wert(pf("l2")?)?,
                        max_merkmale: ganz(pf("max_merkmale")?)?,
                    },
                    Zustand::Lr { gewichte },
                )
            }
            "boosting" => {
                if !matches!(p, Wert::Abbild(e) if e.len() == 6) {
                    return Err(schema());
                }
                let (initial, stumps) = match z {
                    Wert::Abbild(e) if e.len() == 2 => {
                        let initial = floats(z.feld("initial").ok_or_else(schema)?)?;
                        let stumps = liste(z.feld("stumps").ok_or_else(schema)?)?
                            .iter()
                            .map(stump_aus_wert)
                            .collect::<Ergebnis<Vec<_>>>()?;
                        (initial, stumps)
                    }
                    _ => return Err(schema()),
                };
                (
                    Parameter::Boosting {
                        runden: ganz(pf("runden")?)?,
                        rate: Zahl::aus_wert(pf("rate")?)?,
                        l2: Zahl::aus_wert(pf("l2")?)?,
                        min_blatt: ganz(pf("min_blatt")?)?,
                        max_merkmale: ganz(pf("max_merkmale")?)?,
                        max_schnitte: ganz(pf("max_schnitte")?)?,
                    },
                    Zustand::Boosting { initial, stumps },
                )
            }
            _ => return Err(schema()),
        };
        let modell = Self {
            mittel: floats(feld("mittel")?)?,
            skalen: floats(feld("skalen")?)?,
            merkmale,
            parameter,
            zustand,
            trainingszeilen: ganz(feld("trainingszeilen")?)?,
            sha256: text(feld("sha256")?)?.to_owned(),
        };
        modell.pruefe()?;
        Ok(modell)
    }

    /// Wahrscheinlichkeiten wie `wahrscheinlichkeiten` in Python. `wert(name)` liefert das Merkmal der
    /// Zeile (`0.0`, wenn es fehlt) oder einen Fehler für nicht endliche und ungültige Werte.
    pub fn wahrscheinlichkeiten(
        &self,
        mut wert: impl FnMut(&str) -> Ergebnis<f64>,
    ) -> Ergebnis<[f64; KLASSEN_ANZAHL]> {
        let mut z = Vec::with_capacity(self.merkmale.len());
        for ((name, m), s) in self.merkmale.iter().zip(&self.mittel).zip(&self.skalen) {
            let q = teile(wert(name)? - m, *s).ok_or_else(ueberlauf)?;
            z.push(max2(-8.0, min2(8.0, q)));
        }
        let d = z.len();
        let mut logits = [0.0; KLASSEN_ANZAHL];
        match &self.zustand {
            Zustand::Lr { gewichte } => {
                for (l, w) in logits.iter_mut().zip(gewichte) {
                    *l = w[d] + summe(w[..d].iter().zip(&z).map(|(a, b)| a * b));
                }
            }
            Zustand::Boosting { initial, stumps } => {
                logits.copy_from_slice(initial);
                let rate = self.parameter.rate().als_f64();
                for s in stumps {
                    let links = s.merkmal.is_none_or(|m| z[m] <= s.schnitt);
                    let blatt = if links { &s.links } else { &s.rechts };
                    for (l, b) in logits.iter_mut().zip(blatt) {
                        *l += rate * b;
                    }
                }
            }
        }
        softmax(&logits)
    }
}

fn schema_fehler() -> Fehler {
    Fehler::neu("ungueltiges Klassifikatorschema")
}

fn text(w: &Wert) -> Ergebnis<&str> {
    w.als_text().ok_or_else(schema_fehler)
}

fn liste(w: &Wert) -> Ergebnis<&[Wert]> {
    w.als_liste().ok_or_else(schema_fehler)
}

fn ganz(w: &Wert) -> Ergebnis<i64> {
    w.als_int().ok_or_else(schema_fehler)
}

/// Liste aus genau `float`-Werten; ein `int` an dieser Stelle gilt nicht als gleiches Modell.
fn floats(w: &Wert) -> Ergebnis<Vec<f64>> {
    liste(w)?
        .iter()
        .map(|x| match x {
            Wert::Float(f) => Ok(*f),
            _ => Err(schema_fehler()),
        })
        .collect()
}

fn stump_aus_wert(wert: &Wert) -> Ergebnis<Stump> {
    let schema = || Fehler::neu("ungueltiger Stump");
    if !matches!(wert, Wert::Abbild(e) if e.len() == 4) {
        return Err(schema());
    }
    let merkmal = match wert.feld("merkmal").ok_or_else(schema)? {
        Wert::Null => None,
        Wert::Int(i) => Some(usize::try_from(*i).map_err(|_| schema())?),
        _ => return Err(schema()),
    };
    let schnitt = match wert.feld("schnitt").ok_or_else(schema)? {
        Wert::Float(f) => *f,
        _ => return Err(schema()),
    };
    Ok(Stump {
        merkmal,
        schnitt,
        links: floats(wert.feld("links").ok_or_else(schema)?)?,
        rechts: floats(wert.feld("rechts").ok_or_else(schema)?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::boosting::{BoostingParameter, trainiere_boosting};
    use crate::ml::daten::Zeilen;
    use crate::ml::lr::{LrParameter, trainiere_lr};

    fn spielzeug() -> (Zeilen, Vec<usize>) {
        let mut zeilen = Zeilen::neu();
        let mut labels = Vec::new();
        for i in 0..36 {
            let klasse = i % 6;
            let x = klasse as f64 + (i / 6) as f64 * 0.01;
            zeilen
                .fuege([("ä", x), ("x\u{7f}", (i % 5) as f64)])
                .unwrap();
            labels.push(klasse);
        }
        (zeilen, labels)
    }

    #[test]
    fn json_text_maskiert_wie_ensure_ascii() {
        let mut s = String::new();
        json_text(&mut s, "a\u{7f}é😀\"\\\n");
        assert_eq!(s, "\"a\\u007f\\u00e9\\ud83d\\ude00\\\"\\\\\\n\"");
    }

    #[test]
    fn modelle_haben_stimmige_pruefsumme_und_rundreise() {
        let (zeilen, labels) = spielzeug();
        let matrix = zeilen.dicht(None).unwrap();
        let lr = LrParameter {
            epochen: 5,
            ..Default::default()
        };
        let boosting = BoostingParameter {
            runden: 4,
            ..Default::default()
        };
        let lr = trainiere_lr(&matrix, &labels, &lr).unwrap();
        let gbdt = trainiere_boosting(&matrix, &labels, &boosting).unwrap();
        for modell in [lr, gbdt] {
            assert_eq!(Klassifikator::aus_wert(&modell.als_wert()).unwrap(), modell);
            let text = modell.serialisiere().unwrap();
            assert!(text.ends_with("}\n") && text.contains(&modell.sha256));
            assert_eq!(
                text.matches("\\u00e4").count(),
                1,
                "Namen werden ASCII-maskiert"
            );
            let mut kaputt = modell.clone();
            kaputt.trainingszeilen += 1;
            assert!(kaputt.pruefe().is_err());
            let mut skala = modell.clone();
            skala.skalen[0] = 0.0;
            assert!(skala.pruefe_form().is_err());
        }
    }

    #[test]
    fn vorhersage_summiert_zu_eins_und_ignoriert_unbekannte_merkmale() {
        let (zeilen, labels) = spielzeug();
        let matrix = zeilen.dicht(None).unwrap();
        let modell = trainiere_lr(&matrix, &labels, &LrParameter::default()).unwrap();
        let p = modell.wahrscheinlichkeiten(|_| Ok(0.0)).unwrap();
        assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        let nicht_endlich = modell.wahrscheinlichkeiten(|_| Err(Fehler::neu("x")));
        assert!(nicht_endlich.is_err());
    }
}

//! Paarurteile der Regeln: `RegelUrteiler`, `pruefer.entscheide` und `pruefer.wende_an`.

use super::aussagen;
use super::befund::{Befund, Rest, Wahrscheinlichkeiten};
use super::datum::Datum;
use super::schalter::Schalter;
use crate::paare::schindeln::{Interner, SHINGLE_WOERTER, jaccard, shingles};
use crate::vertrag::Ergebnis;
use crate::vertrag::wert::Wert;

pub const URTEIL_KLASSEN: [&str; 4] = ["ok", "veraltet", "konflikt", "unklar"];
pub const MENSCH_SCHWELLE: f64 = 0.5;

const URTEIL_J_UNABHAENGIG: f64 = 0.5;
const URTEIL_J_GLEICH: f64 = 0.9;
const V1_UNABHAENGIG: f64 = 0.3;
const V1_BAND_UNTEN: f64 = 0.5;
const V1_BAND_OBEN: f64 = 0.9;
const V2_AUSSAGE: f64 = 0.5;
const V2B_AUSSAGE: f64 = 0.5;
const V2B_ZAHL_MENSCH: f64 = 0.0;
const V1B_UNABHAENGIG: f64 = 0.3;
const V1B_BAND_UNTEN: f64 = 0.5;
const V1B_BAND_OBEN: f64 = 0.9;

pub const NAME: &str = "regel:aehnlichkeit";

#[derive(Debug, Clone, PartialEq)]
pub struct Urteil {
    pub klasse: &'static str,
    pub wahrscheinlichkeiten: Wahrscheinlichkeiten,
    pub konfidenz: f64,
    pub betroffen: &'static str,
    pub aktion: &'static str,
    pub begruendung: Option<String>,
    pub entschieden_von: String,
    pub latenz_s: f64,
    pub kann_entscheiden: bool,
    pub empfehlung: Option<String>,
    pub regel_id: Option<String>,
    pub beleg: Option<&'static str>,
}

#[allow(clippy::too_many_arguments)]
fn urteil(
    klasse: &'static str,
    konfidenz: f64,
    betroffen: &'static str,
    aktion: &'static str,
    grund: &str,
    regel: Option<&str>,
    beleg: Option<&'static str>,
    kann: bool,
) -> Urteil {
    let w = URTEIL_KLASSEN
        .iter()
        .map(|&k| {
            (
                k,
                if k == klasse {
                    konfidenz
                } else {
                    (1.0 - konfidenz) / 3.0
                },
            )
        })
        .collect();
    Urteil {
        klasse,
        wahrscheinlichkeiten: w,
        konfidenz,
        betroffen,
        aktion,
        begruendung: Some(grund.to_owned()),
        entschieden_von: NAME.to_owned(),
        latenz_s: 0.0,
        kann_entscheiden: kann,
        empfehlung: None,
        regel_id: regel.filter(|r| !r.is_empty()).map(str::to_owned),
        beleg,
    }
}

/// Ein Chunk als Eingabe des Urteilers (Text, Shingles, Herkunftslinie und Datum).
pub struct Eingabe<'a> {
    pub text: &'a str,
    pub schindeln: &'a [u32],
    pub quelle_id: Option<&'a Wert>,
    pub datum: Option<Datum>,
}

/// `{z.rstrip(".,") for z in re.findall(r"\d[\d.,]*", text)}` als sortierte Liste.
fn zahlen(text: &str) -> Vec<String> {
    use crate::python::text::ist_dezimal;
    let mut treffer = Vec::new();
    let mut start: Option<usize> = None;
    for (i, z) in text.char_indices() {
        match start {
            None if ist_dezimal(z) => start = Some(i),
            Some(s) if !(ist_dezimal(z) || z == '.' || z == ',') => {
                treffer.push(strip_rechts(&text[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        treffer.push(strip_rechts(&text[s..]));
    }
    treffer.sort();
    treffer.dedup();
    treffer
}

fn strip_rechts(s: &str) -> String {
    s.trim_end_matches(['.', ',']).to_owned()
}

fn gruppe_nicht_leer(q: Option<&Wert>) -> Option<&Wert> {
    q.filter(|w| !matches!(w, Wert::Null))
}

/// Urteilt über zwei Chunks ohne Modellaufruf (Herkunftslinie, Datum, Textähnlichkeit, Zahlen).
pub struct RegelUrteiler<'a> {
    pub schalter: &'a Schalter,
}

impl RegelUrteiler<'_> {
    pub fn urteile(&self, a: &Eingabe, b: &Eingabe, intern: &mut Interner) -> Ergebnis<Urteil> {
        let s = |name: &str, standard: f64| self.schalter.schwelle(name, standard);
        let j = jaccard(a.schindeln, b.schindeln);
        let (qa, qb) = (
            gruppe_nicht_leer(a.quelle_id),
            gruppe_nicht_leer(b.quelle_id),
        );
        let linie = qa.is_some() && qa == qb;
        let neuer =
            matches!((a.datum, b.datum), (Some(da), Some(db)) if db.utc_mikro > da.utc_mikro);
        let zahlen_anders = zahlen(a.text) != zahlen(b.text);
        if self.schalter.aktiv("V2b") {
            if let Some(u) = self.aussagen_b(a, b, linie, neuer, intern)? {
                return Ok(u);
            }
        } else if self.schalter.aktiv("V2")
            && let Some(u) = self.aussagen(a, b, linie, neuer, intern)?
        {
            return Ok(u);
        }
        if self.schalter.aktiv("V1b") {
            return Ok(self.v1b(j, linie, neuer, zahlen_anders));
        }
        if self.schalter.aktiv("V1") {
            return Ok(self.v1(j, linie, neuer, zahlen_anders));
        }
        if linie && neuer {
            return Ok(urteil(
                "veraltet",
                0.8,
                "A",
                "loeschen",
                "neuere Fassung der Linie",
                None,
                Some("datum"),
                true,
            ));
        }
        if j < s("URTEIL_J_UNABHAENGIG", URTEIL_J_UNABHAENGIG) {
            return Ok(urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "wenig ähnlich",
                None,
                None,
                true,
            ));
        }
        if !zahlen_anders && j >= s("URTEIL_J_GLEICH", URTEIL_J_GLEICH) {
            return Ok(urteil(
                "ok",
                0.8,
                "keiner",
                "keine",
                "gleicher Inhalt",
                None,
                None,
                true,
            ));
        }
        if neuer {
            return Ok(urteil(
                "veraltet",
                0.6,
                "A",
                "abwerten",
                "ähnlicher Text, neueres Datum",
                None,
                Some("datum"),
                true,
            ));
        }
        Ok(urteil(
            "konflikt",
            0.6,
            "beide",
            "abwerten",
            "ähnlicher Text, gleiches Datum",
            None,
            None,
            true,
        ))
    }

    /// V1: das Datum ist nur ein Hinweis; veraltet braucht einen inhaltlichen Ablösungsbeleg.
    fn v1(&self, j: f64, linie: bool, neuer: bool, zahlen_anders: bool) -> Urteil {
        let s = |name: &str, standard: f64| self.schalter.schwelle(name, standard);
        if j < s("V1_UNABHAENGIG", V1_UNABHAENGIG) {
            return urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "kein Aussagenbezug",
                Some("V1:unabhaengig"),
                None,
                true,
            );
        }
        if j < s("V1_BAND_UNTEN", V1_BAND_UNTEN) {
            if linie && neuer {
                return urteil(
                    "unklar",
                    0.5,
                    "keiner",
                    "keine",
                    "Datum allein, Aussagenbezug schwach",
                    Some("V1:datum_allein"),
                    None,
                    true,
                );
            }
            return urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "wenig ähnlich",
                None,
                None,
                true,
            );
        }
        if !zahlen_anders && j >= s("V1_BAND_OBEN", V1_BAND_OBEN) {
            return urteil(
                "ok",
                0.8,
                "keiner",
                "keine",
                "gleicher Inhalt",
                None,
                None,
                true,
            );
        }
        if neuer {
            if zahlen_anders {
                return urteil(
                    "veraltet",
                    if linie { 0.8 } else { 0.6 },
                    "A",
                    if linie { "loeschen" } else { "abwerten" },
                    "gleiche Aussage, Wert geändert, neueres Datum",
                    Some("V1:beleg"),
                    Some("inhalt"),
                    true,
                );
            }
            return urteil(
                "unklar",
                0.5,
                "keiner",
                "keine",
                "Datum allein, kein geänderter Wert",
                Some("V1:datum_allein"),
                None,
                true,
            );
        }
        urteil(
            "konflikt",
            0.6,
            "beide",
            "abwerten",
            "ähnlicher Text, gleiches Datum",
            None,
            None,
            true,
        )
    }

    /// V1b: das Datum ist nur ein Hinweis, die Klasse bleibt aber eine Vermutung statt `unklar`.
    fn v1b(&self, j: f64, linie: bool, neuer: bool, zahlen_anders: bool) -> Urteil {
        let s = |name: &str, standard: f64| self.schalter.schwelle(name, standard);
        if j < s("V1B_UNABHAENGIG", V1B_UNABHAENGIG) {
            return urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "kein Aussagenbezug",
                Some("V1b:unabhaengig"),
                None,
                true,
            );
        }
        if !zahlen_anders && j >= s("V1B_BAND_OBEN", V1B_BAND_OBEN) {
            return urteil(
                "ok",
                0.8,
                "keiner",
                "keine",
                "gleicher Inhalt",
                Some("V1b:gleich"),
                None,
                true,
            );
        }
        if j < s("V1B_BAND_UNTEN", V1B_BAND_UNTEN) {
            if linie && neuer {
                return urteil(
                    "veraltet",
                    0.55,
                    "A",
                    "abwerten",
                    "Datum als Hinweis, Aussagenbezug schwach",
                    Some("V1b:datum_hinweis"),
                    Some("datum"),
                    true,
                );
            }
            return urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "wenig ähnlich",
                Some("V1b:wenig_aehnlich"),
                None,
                true,
            );
        }
        if neuer {
            if zahlen_anders {
                return urteil(
                    "veraltet",
                    if linie { 0.8 } else { 0.6 },
                    "A",
                    "abwerten",
                    "gleiche Aussage, Wert geändert, neueres Datum",
                    Some("V1b:beleg"),
                    Some("inhalt_wert"),
                    true,
                );
            }
            return urteil(
                "veraltet",
                0.55,
                "A",
                "abwerten",
                "Datum als Hinweis, kein geänderter Wert",
                Some("V1b:datum_hinweis"),
                Some("datum"),
                true,
            );
        }
        urteil(
            "konflikt",
            0.6,
            "beide",
            "abwerten",
            "ähnlicher Text, gleiches Datum",
            None,
            None,
            true,
        )
    }

    fn masken_aehnlichkeit(&self, a: &Eingabe, b: &Eingabe, intern: &mut Interner) -> f64 {
        let sa = shingles(&aussagen::maskiert(a.text), SHINGLE_WOERTER, intern);
        let sb = shingles(&aussagen::maskiert(b.text), SHINGLE_WOERTER, intern);
        jaccard(&sa, &sb)
    }

    /// V2: vergleicht Zahlen mit Einheit, Daten, Verneinung und Geltungsbereich bei gleicher Aussage.
    fn aussagen(
        &self,
        a: &Eingabe,
        b: &Eingabe,
        linie: bool,
        neuer: bool,
        intern: &mut Interner,
    ) -> Ergebnis<Option<Urteil>> {
        if self.masken_aehnlichkeit(a, b, intern) < self.schalter.schwelle("V2_AUSSAGE", V2_AUSSAGE)
        {
            return Ok(None);
        }
        let ae = aussagen::aenderungen(a.text, b.text, false)?;
        if ae.geltung_anders {
            return Ok(Some(urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "anderer Geltungsbereich oder Zeitraum",
                Some("V2:geltung"),
                None,
                true,
            )));
        }
        let wert = !ae.geaenderte_einheiten.is_empty() || ae.daten_anders;
        if ae.negation_anders || wert {
            let regel = if ae.negation_anders {
                "V2:negation"
            } else {
                "V2:wert"
            };
            if neuer {
                return Ok(Some(urteil(
                    "veraltet",
                    0.75,
                    "A",
                    if linie { "loeschen" } else { "abwerten" },
                    "gleiche Aussage, geändert, neuere Fassung",
                    Some(&format!("{regel}_neu")),
                    Some("inhalt"),
                    true,
                )));
            }
            return Ok(Some(urteil(
                "konflikt",
                0.7,
                "beide",
                "abwerten",
                "gleiche Aussage, Wert widerspricht",
                Some(&format!("{regel}_konflikt")),
                None,
                true,
            )));
        }
        if ae.zahl_ohne_einheit_anders {
            return Ok(Some(urteil(
                "unklar",
                0.45,
                "keiner",
                "keine",
                "Zahl ohne Einheit geändert",
                Some("V2:zahl_unklar"),
                None,
                true,
            )));
        }
        Ok(None)
    }

    /// V2b: Aussagenvergleich, aber das Datum entscheidet nur innerhalb derselben Linie über veraltet.
    fn aussagen_b(
        &self,
        a: &Eingabe,
        b: &Eingabe,
        linie: bool,
        neuer: bool,
        intern: &mut Interner,
    ) -> Ergebnis<Option<Urteil>> {
        let s = |name: &str, standard: f64| self.schalter.schwelle(name, standard);
        if self.masken_aehnlichkeit(a, b, intern) < s("V2B_AUSSAGE", V2B_AUSSAGE) {
            return Ok(None);
        }
        let ae = aussagen::aenderungen(a.text, b.text, true)?;
        if ae.geltung_anders {
            return Ok(Some(urteil(
                "ok",
                0.7,
                "keiner",
                "keine",
                "anderer Geltungsbereich oder Zeitraum",
                Some("V2b:geltung"),
                None,
                true,
            )));
        }
        let wert = !ae.geaenderte_einheiten.is_empty() || ae.daten_anders;
        if ae.negation_anders || wert {
            let regel = if ae.negation_anders {
                "V2b:negation"
            } else {
                "V2b:wert"
            };
            if linie && neuer {
                return Ok(Some(urteil(
                    "veraltet",
                    0.75,
                    "A",
                    "abwerten",
                    "gleiche Aussage, geändert, neuere Fassung",
                    Some(&format!("{regel}_neu")),
                    Some("inhalt_wert"),
                    true,
                )));
            }
            return Ok(Some(urteil(
                "konflikt",
                0.7,
                if neuer { "A" } else { "beide" },
                "abwerten",
                "gleiche Aussage, Wert widerspricht",
                Some(&format!("{regel}_konflikt")),
                None,
                true,
            )));
        }
        if ae.zahl_ohne_einheit_anders && s("V2B_ZAHL_MENSCH", V2B_ZAHL_MENSCH) >= 1.0 {
            return Ok(Some(urteil(
                if neuer { "veraltet" } else { "konflikt" },
                0.6,
                if neuer { "A" } else { "beide" },
                "mensch",
                "Zahl ohne Einheit geändert",
                Some("V2b:zahl_mensch"),
                None,
                false,
            )));
        }
        Ok(None)
    }

    /// `pruefer.entscheide`: unsichere Urteile erneut prüfen (ohne Zusatzkontext derselbe Aufruf).
    pub fn entscheide(&self, a: &Eingabe, b: &Eingabe, intern: &mut Interner) -> Ergebnis<Urteil> {
        let mensch = self.schalter.schwelle("MENSCH_SCHWELLE", MENSCH_SCHWELLE);
        let mut u = self.urteile(a, b, intern)?;
        if u.klasse == "unklar" || u.konfidenz < mensch {
            let latenz = u.latenz_s;
            u = self.urteile(a, b, intern)?;
            u.latenz_s += latenz;
        }
        if u.klasse == "unklar"
            || u.konfidenz < mensch
            || (u.klasse == "konflikt" && !matches!(u.betroffen, "A" | "B"))
        {
            u.kann_entscheiden = false;
        }
        if !u.kann_entscheiden && u.empfehlung.as_deref().is_none_or(str::is_empty) {
            let mut zweit: Vec<&(&str, f64)> = u.wahrscheinlichkeiten.iter().collect();
            zweit.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
            let vorschlag = if zweit[0].0 != "unklar" {
                zweit[0].0
            } else {
                zweit[1].0
            };
            u.empfehlung = Some(format!(
                "vermutlich {vorschlag}; Aktion {} prüfen",
                u.aktion
            ));
        }
        Ok(u)
    }
}

fn rest_aus(u: &Urteil, empfehlung: Option<Option<String>>) -> Option<Rest> {
    Some(Rest {
        empfehlung,
        latenz_s: u.latenz_s,
        wahrscheinlichkeiten: u.wahrscheinlichkeiten.clone(),
    })
}

/// `pruefer.wende_an`: überträgt ein Urteil auf die Befunde der beiden Chunks (Indizes in `befunde`).
pub fn wende_an(u: &Urteil, a: usize, b: usize, befunde: &mut [Befund], schalter: &Schalter) {
    let a_id = befunde[a].chunk_id.clone();
    let b_id = befunde[b].chunk_id.clone();
    let regel = u.regel_id.clone();
    let regel_oder_urteiler = regel.clone().unwrap_or_else(|| u.entschieden_von.clone());
    let a1 = schalter.aktiv("A1");
    if !u.kann_entscheiden {
        let klasse = if matches!(u.klasse, "veraltet" | "konflikt") {
            u.klasse
        } else {
            "unklar"
        };
        let ziele: Vec<usize> = match u.betroffen {
            "A" => vec![a],
            "B" => vec![b],
            _ => vec![a, b],
        };
        for cid in ziele {
            let anderer = if cid == a { b_id.clone() } else { a_id.clone() };
            befunde[cid].setze(
                schalter,
                klasse,
                u.konfidenz,
                &u.entschieden_von,
                "mensch",
                &[anderer],
                u.begruendung.clone(),
                regel.as_deref(),
                rest_aus(u, Some(u.empfehlung.clone())),
            );
        }
        return;
    }
    if u.klasse == "ok" {
        for cid in [a, b] {
            let bf = &mut befunde[cid];
            let wahl = (
                u.konfidenz,
                u.entschieden_von.clone(),
                regel_oder_urteiler.clone(),
            );
            let startet = bf.entschieden_von.starts_with("regel:keine")
                || bf.entschieden_von.starts_with("llm");
            if a1 {
                let besser = match &bf.ok_wahl {
                    None => true,
                    Some(alt) => {
                        (wahl.0, &wahl.1, &wahl.2).partial_cmp(&(alt.0, &alt.1, &alt.2))
                            == Some(std::cmp::Ordering::Less)
                    }
                };
                if bf.klasse == "ok" && (bf.ok_wahl.is_some() || startet) && besser {
                    bf.konfidenz = u.konfidenz;
                    bf.entschieden_von = u.entschieden_von.clone();
                    bf.latenz_s = Some(u.latenz_s);
                    bf.wahrscheinlichkeiten = Some(u.wahrscheinlichkeiten.clone());
                    bf.regel_id = Some(wahl.2.clone());
                    bf.ok_wahl = Some(wahl);
                }
            } else if bf.klasse == "ok"
                && startet
                && (bf.entschieden_von == "regel:keine" || u.konfidenz < bf.konfidenz)
            {
                bf.konfidenz = u.konfidenz;
                bf.entschieden_von = u.entschieden_von.clone();
                bf.latenz_s = Some(u.latenz_s);
                bf.wahrscheinlichkeiten = Some(u.wahrscheinlichkeiten.clone());
                bf.regel_id = Some(regel_oder_urteiler.clone());
            }
            if a1 {
                bf.rufe_auf_a1(&regel_oder_urteiler, "ok", "keine");
            } else {
                let ist_ok = bf.klasse == "ok";
                bf.spur
                    .push((regel_oder_urteiler.clone(), "ok", "keine", ist_ok));
            }
        }
        return;
    }
    if schalter.aktiv("A2") && u.klasse == "veraltet" && !matches!(u.betroffen, "A" | "B") {
        // Unklare Richtung der Ablösung: kein Eintrag wird verändert, ein Mensch entscheidet.
        for cid in [a, b] {
            let anderer = if cid == a { b_id.clone() } else { a_id.clone() };
            befunde[cid].setze(
                schalter,
                "veraltet",
                u.konfidenz,
                &u.entschieden_von,
                "mensch",
                &[anderer],
                u.begruendung.clone(),
                Some("A2:richtung_unklar"),
                rest_aus(u, Some(Some("Richtung der Ablösung unklar".to_owned()))),
            );
        }
        return;
    }
    let (betroffen, anderer_id) = if u.betroffen == "B" {
        (b, a_id.clone())
    } else {
        (a, b_id.clone())
    };
    let mut aktion = u.aktion;
    if u.klasse == "veraltet" && aktion == "keine" {
        aktion = "abwerten";
    }
    if u.klasse == "konflikt" && !matches!(aktion, "abwerten" | "zusammenfuehren") {
        aktion = "abwerten";
    }
    let mut regel_neu = regel;
    if schalter.aktiv("A2")
        && u.klasse == "veraltet"
        && matches!(aktion, "loeschen" | "zusammenfuehren")
        && u.beleg == Some("datum")
    {
        // Das Datum allein belegt keine Ablösung: abwerten statt entfernen.
        aktion = "abwerten";
        regel_neu = Some("A2:datum_allein".to_owned());
    }
    let betroffen_id = befunde[betroffen].chunk_id.clone();
    befunde[betroffen].setze(
        schalter,
        u.klasse,
        u.konfidenz,
        &u.entschieden_von,
        aktion,
        &[anderer_id],
        u.begruendung.clone(),
        regel_neu.as_deref(),
        rest_aus(u, None),
    );
    if u.klasse == "konflikt" {
        let anderer = if betroffen == a { b } else { a };
        befunde[anderer].merke("konflikt_geprueft");
        if !befunde[anderer].bezug.contains(&betroffen_id) && befunde[anderer].klasse == "ok" {
            befunde[anderer].bezug.push(betroffen_id);
        }
    }
}

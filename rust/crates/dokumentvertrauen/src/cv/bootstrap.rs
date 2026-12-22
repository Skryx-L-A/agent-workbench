//! Familien-Bootstrap aus `v26_cv.familien_vergleiche` einschließlich der Kennzahlen je Ziehung
//! (`_vektor`, `_werte`) und des 95-%-Intervalls (`qualitaet.intervall`).
//!
//! Die Ziehungen kommen nacheinander aus dem Python-Zufallsgenerator (`Zufall`). Die Summen der
//! Familienvektoren sind ganzzahlig und deshalb unabhängig von der Reihenfolge; jede Ziehung rechnet auf
//! einem Thread, die Ergebnisse kommen in der Reihenfolge der Ziehungen zurück. Damit sind die Ergebnisse
//! für jede Threadzahl bitgleich.

use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;

use super::Zahl;
use super::folds::Zeile;
use super::zufall::Zufall;
use crate::ml::{KLASSEN, KLASSEN_ANZAHL, klasse_index};
use crate::python::gleitkomma::summe;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const GRUND_METRIKEN: [&str; 6] = [
    "makro_f1",
    "genauigkeit",
    "aktion_uebereinstimmung",
    "falsche_eskalation",
    "fehlerquote_entfernen",
    "recall_mensch",
];
/// Länge von `METRIKEN`: sechs Grundkennzahlen und je Klasse Precision, Recall und F1.
pub const METRIKEN_ANZAHL: usize = 6 + 3 * KLASSEN_ANZAHL;
/// Länge des Familienvektors: je Klasse (tp, vorhergesagt, gold) und sieben Aktionszähler.
const VEKTOR: usize = 3 * KLASSEN_ANZAHL + 7;
/// Ziehungen je Block; ein Block wird erzeugt und dann auf den Threads verteilt.
const BLOCK: usize = 128;

/// Namen der Kennzahlen in der Reihenfolge von `v26_cv.METRIKEN`.
pub fn metriken() -> Vec<String> {
    let mut aus: Vec<String> = GRUND_METRIKEN.iter().map(|m| (*m).to_owned()).collect();
    for k in KLASSEN {
        for m in ["precision", "recall", "f1"] {
            aus.push(format!("{m}_{k}"));
        }
    }
    aus
}

/// Vorhergesagte Klasse und Aktion eines Chunks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vorhersage {
    pub klasse: String,
    pub aktion: String,
}

/// Vorhersagen einer Variante je Chunk-ID.
pub type Vorhersagen = HashMap<String, Vorhersage>;

type Kennzahlen = [Option<Zahl>; METRIKEN_ANZAHL];

/// Gold einer Zeile für die Zähler.
struct Gold {
    klasse: Option<usize>,
    erwartet: bool,
    entfernend: bool,
    mensch: bool,
}

/// Vorhersage einer Zeile für die Zähler.
struct Urteil {
    klasse: Option<usize>,
    entfernt: bool,
    mensch: bool,
    gleich: bool,
}

fn gold_von(z: &Zeile) -> Gold {
    let erwartet = z.aktion_erwartet.as_deref();
    Gold {
        klasse: klasse_index(&z.klasse),
        erwartet: erwartet.is_some(),
        entfernend: matches!(erwartet, Some("loeschen" | "zusammenfuehren")),
        mensch: erwartet == Some("mensch"),
    }
}

fn urteil_von(z: &Zeile, vorhersagen: &Vorhersagen) -> Ergebnis<Urteil> {
    let v = vorhersagen
        .get(&z.chunk_id)
        .ok_or_else(|| Fehler::neu("Vorhersage fehlt für eine Goldzeile"))?;
    Ok(Urteil {
        klasse: klasse_index(&v.klasse),
        entfernt: matches!(v.aktion.as_str(), "loeschen" | "zusammenfuehren"),
        mensch: v.aktion == "mensch",
        gleich: z.aktion_erwartet.as_deref() == Some(v.aktion.as_str()),
    })
}

/// `_vektor(vorh, rows)` für eine Familie.
fn vektor(gold: &[&Gold], urteile: &[&Urteil]) -> [i64; VEKTOR] {
    let mut s = [0_i64; VEKTOR];
    let basis = 3 * KLASSEN_ANZAHL;
    for (g, u) in gold.iter().zip(urteile) {
        if let Some(gk) = g.klasse {
            s[3 * gk + 2] += 1;
            if g.klasse == u.klasse {
                s[3 * gk] += 1;
            }
        }
        if let Some(uk) = u.klasse {
            s[3 * uk + 1] += 1;
        }
        s[basis] += i64::from(g.erwartet);
        s[basis + 1] += i64::from(g.erwartet && u.gleich);
        s[basis + 2] += i64::from(u.mensch && !g.mensch);
        s[basis + 3] += i64::from(u.entfernt);
        s[basis + 4] += i64::from(u.entfernt && !g.entfernend);
        s[basis + 5] += i64::from(g.mensch);
        s[basis + 6] += i64::from(g.mensch && u.mensch);
    }
    s
}

fn anteil(zaehler: i64, nenner: i64) -> Option<Zahl> {
    (nenner != 0).then(|| Zahl::Float(zaehler as f64 / nenner as f64))
}

/// `_werte(s)`: die Kennzahlen aus der Summe der Familienvektoren, in der Reihenfolge von `METRIKEN`.
fn werte(s: &[i64; VEKTOR]) -> Kennzahlen {
    let mut aus: Kennzahlen = [None; METRIKEN_ANZAHL];
    let mut f1 = [0.0_f64; KLASSEN_ANZAHL];
    for i in 0..KLASSEN_ANZAHL {
        let (tp, pred, gold) = (s[3 * i], s[3 * i + 1], s[3 * i + 2]);
        let p = if pred != 0 {
            tp as f64 / pred as f64
        } else {
            0.0
        };
        let r = if gold != 0 {
            tp as f64 / gold as f64
        } else {
            0.0
        };
        f1[i] = if pred + gold != 0 {
            (2 * tp) as f64 / (pred + gold) as f64
        } else {
            0.0
        };
        aus[6 + 3 * i] = Some(Zahl::Float(p));
        aus[7 + 3 * i] = Some(Zahl::Float(r));
        aus[8 + 3 * i] = Some(Zahl::Float(f1[i]));
    }
    let n: i64 = (0..KLASSEN_ANZAHL).map(|i| s[3 * i + 2]).sum();
    let treffer: i64 = (0..KLASSEN_ANZAHL).map(|i| s[3 * i]).sum();
    let b = 3 * KLASSEN_ANZAHL;
    aus[0] = Some(Zahl::Float(summe(f1) / KLASSEN_ANZAHL as f64));
    aus[1] = anteil(treffer, n);
    aus[2] = anteil(s[b + 1], s[b]);
    aus[3] = Some(Zahl::Int(s[b + 2]));
    aus[4] = anteil(s[b + 4], s[b + 3]);
    aus[5] = anteil(s[b + 6], s[b + 5]);
    aus
}

/// `qualitaet.intervall(werte, 0.95)`: Perzentile 2,5 und 97,5 der sortierten Werte, `None` bei keinem Wert.
pub fn intervall(mut werte: Vec<f64>) -> Option<[f64; 2]> {
    if werte.is_empty() {
        return None;
    }
    werte.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let a = (1.0 - 0.95) / 2.0;
    Some([
        perzentil(&werte, 100.0 * a),
        perzentil(&werte, 100.0 * (1.0 - a)),
    ])
}

/// `bewertung.perzentil` auf bereits sortierten Werten.
fn perzentil(werte: &[f64], p: f64) -> f64 {
    let pos = (werte.len() - 1) as f64 * p / 100.0;
    let (unten, oben) = (pos.floor(), pos.ceil());
    let (u, o) = (werte[unten as usize], werte[oben as usize]);
    u + (o - u) * (pos - unten)
}

/// Ergebnis eines Vergleichs einer Variante mit einer Referenz für eine Kennzahl.
#[derive(Debug, Clone, PartialEq)]
pub struct Vergleich {
    pub a: Option<Zahl>,
    pub b: Option<Zahl>,
    pub differenz: Option<Zahl>,
    pub intervall95: Option<[f64; 2]>,
    pub ziehungen: usize,
    pub familien: usize,
}

impl Vergleich {
    pub fn als_wert(&self) -> Wert {
        let zahl = |z: Option<Zahl>| z.map_or(Wert::Null, Zahl::als_wert);
        let intervall = self.intervall95.map_or(Wert::Null, |[u, o]| {
            Wert::Liste(vec![Wert::Float(u), Wert::Float(o)])
        });
        Wert::abbild([
            ("a", zahl(self.a)),
            ("b", zahl(self.b)),
            ("differenz", zahl(self.differenz)),
            ("intervall95", intervall),
            ("ziehungen", Wert::Int(self.ziehungen as i64)),
            ("familien", Wert::Int(self.familien as i64)),
        ])
    }
}

/// Vergleiche einer Variante mit einer Referenz, je Kennzahl mit Umfang (`_alle`, `_primaer`).
pub type JeKennzahl = Vec<(String, Vergleich)>;
/// Vergleiche einer Variante, je Referenz.
pub type JeReferenz = Vec<(String, JeKennzahl)>;

/// Vergleiche je Variante, Referenz und Kennzahl in der Einfügereihenfolge von Python.
#[derive(Debug, Clone, PartialEq)]
pub struct Vergleiche(pub Vec<(String, JeReferenz)>);

impl Vergleiche {
    pub fn als_wert(&self) -> Wert {
        let text = |s: &str| Wert::Text(s.to_owned());
        Wert::Abbild(
            self.0
                .iter()
                .map(|(name, refs)| {
                    let refs = refs
                        .iter()
                        .map(|(r, ms)| {
                            let ms = ms.iter().map(|(m, v)| (text(m), v.als_wert())).collect();
                            (text(r), Wert::Abbild(ms))
                        })
                        .collect();
                    (text(name), Wert::Abbild(refs))
                })
                .collect(),
        )
    }
}

/// Ein Bootstrap-Auftrag: Goldzeilen, Vorhersagen aller Varianten (in Dict-Reihenfolge) und Parameter.
pub struct Auftrag<'a> {
    pub zeilen: Vec<&'a Zeile>,
    pub vorhersagen: &'a [(String, Vorhersagen)],
    pub ziehungen: i64,
    pub seed: i64,
    pub namen: Vec<String>,
    pub referenzen: Vec<String>,
}

/// Punktwerte und Stichproben eines Umfangs.
struct Umfang {
    familien: usize,
    punkte: Vec<Kennzahlen>,
    stichproben: Vec<Vec<Kennzahlen>>,
}

fn rechne_umfang(a: &Auftrag<'_>, nur_primaer: bool, namen_idx: &[usize]) -> Ergebnis<Umfang> {
    let mut nach: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, z) in a.zeilen.iter().enumerate() {
        if !nur_primaer || z.rolle == "primaer" {
            nach.entry(z.gruppe.as_str()).or_default().push(i);
        }
    }
    if nach.is_empty() {
        return Err(Fehler::neu("Bootstrap ohne Familien"));
    }
    let gold: Vec<Gold> = a.zeilen.iter().map(|z| gold_von(z)).collect();
    let mut vektoren: Vec<Vec<[i64; VEKTOR]>> = Vec::with_capacity(a.vorhersagen.len());
    for (_, vorhersagen) in a.vorhersagen {
        let urteile: Vec<Urteil> = a
            .zeilen
            .iter()
            .map(|z| urteil_von(z, vorhersagen))
            .collect::<Ergebnis<_>>()?;
        vektoren.push(
            nach.values()
                .map(|idx| {
                    let g: Vec<&Gold> = idx.iter().map(|&i| &gold[i]).collect();
                    let u: Vec<&Urteil> = idx.iter().map(|&i| &urteile[i]).collect();
                    vektor(&g, &u)
                })
                .collect(),
        );
    }
    let familien = nach.len();
    let punkte = vektoren
        .iter()
        .map(|vs| {
            let mut gesamt = [0_i64; VEKTOR];
            for v in vs {
                for (g, x) in gesamt.iter_mut().zip(v) {
                    *g += x;
                }
            }
            werte(&gesamt)
        })
        .collect();
    let ziehungen =
        usize::try_from(a.ziehungen).map_err(|_| Fehler::neu("ungueltige Bootstrapanzahl"))?;
    let mut zufall = Zufall::aus_int(a.seed);
    let mut stichproben: Vec<Vec<Kennzahlen>> = namen_idx
        .iter()
        .map(|_| Vec::with_capacity(ziehungen))
        .collect();
    let mut offen = ziehungen;
    while offen > 0 {
        let block = offen.min(BLOCK);
        let mut gewichte = vec![0_u32; block * familien];
        for d in 0..block {
            for _ in 0..familien {
                gewichte[d * familien + zufall.unter_usize(familien)] += 1;
            }
        }
        let ergebnisse: Vec<Vec<Kennzahlen>> = gewichte
            .par_chunks(familien)
            .map(|zaehler| {
                namen_idx
                    .iter()
                    .map(|&v| {
                        let mut summen = [0_i64; VEKTOR];
                        for (vek, &c) in vektoren[v].iter().zip(zaehler) {
                            if c != 0 {
                                for (s, x) in summen.iter_mut().zip(vek) {
                                    *s += x * i64::from(c);
                                }
                            }
                        }
                        werte(&summen)
                    })
                    .collect()
            })
            .collect();
        for je_name in ergebnisse {
            for (ziel, k) in stichproben.iter_mut().zip(je_name) {
                ziel.push(k);
            }
        }
        offen -= block;
    }
    Ok(Umfang {
        familien,
        punkte,
        stichproben,
    })
}

fn unterschied(a: Zahl, b: Zahl) -> Zahl {
    match (a, b) {
        (Zahl::Int(a), Zahl::Int(b)) => Zahl::Int(b - a),
        (a, b) => Zahl::Float(b.als_f64() - a.als_f64()),
    }
}

/// Eine Ausführung auf dem aktuellen Pool; rayon verteilt die Ziehungen eines Blocks.
fn rechne(a: &Auftrag<'_>) -> Ergebnis<Vergleiche> {
    if a.ziehungen < 1 {
        return Err(Fehler::neu("ungueltige Bootstrapanzahl"));
    }
    let position = |name: &str| a.vorhersagen.iter().position(|(n, _)| n == name);
    let mut namen_idx = Vec::with_capacity(a.namen.len());
    for (i, name) in a.namen.iter().enumerate() {
        if a.namen[..i].contains(name) {
            return Err(Fehler::neu("doppelter Variantenname"));
        }
        let idx =
            position(name).ok_or_else(|| Fehler::neu("Vorhersagen für eine Variante fehlen"))?;
        namen_idx.push(idx);
    }
    let mut ref_idx = Vec::with_capacity(a.referenzen.len());
    for r in &a.referenzen {
        let idx = a.namen.iter().position(|n| n == r);
        ref_idx.push(idx.ok_or_else(|| Fehler::neu("Referenz nicht unter den Varianten"))?);
    }
    let mut ergebnis: Vec<(String, JeReferenz)> = a
        .namen
        .iter()
        .map(|n| {
            (
                n.clone(),
                a.referenzen
                    .iter()
                    .map(|r| (r.clone(), Vec::new()))
                    .collect(),
            )
        })
        .collect();
    let metrik_namen = metriken();
    for (umfang, nur_primaer) in [("alle", false), ("primaer", true)] {
        let u = rechne_umfang(a, nur_primaer, &namen_idx)?;
        for (n, je_name) in ergebnis.iter_mut().enumerate() {
            for (r, je_ref) in je_name.1.iter_mut().enumerate() {
                for (m, metrik) in metrik_namen.iter().enumerate() {
                    let punkt_a = u.punkte[namen_idx[ref_idx[r]]][m];
                    let punkt_b = u.punkte[namen_idx[n]][m];
                    let diffs: Vec<f64> = u.stichproben[ref_idx[r]]
                        .iter()
                        .zip(&u.stichproben[n])
                        .filter_map(|(va, vb)| Some(unterschied(va[m]?, vb[m]?).als_f64()))
                        .collect();
                    let differenz = match (punkt_a, punkt_b) {
                        (Some(a), Some(b)) => Some(unterschied(a, b)),
                        _ => None,
                    };
                    je_ref.1.push((
                        format!("{metrik}_{umfang}"),
                        Vergleich {
                            a: punkt_a,
                            b: punkt_b,
                            differenz,
                            ziehungen: diffs.len(),
                            intervall95: intervall(diffs),
                            familien: u.familien,
                        },
                    ));
                }
            }
        }
    }
    Ok(Vergleiche(ergebnis))
}

/// Führt `f` auf einem eigenen Pool mit `threads` Threads aus, oder auf dem globalen Pool (`None`).
pub fn mit_threads<T: Send>(threads: Option<usize>, f: impl FnOnce() -> T + Send) -> Ergebnis<T> {
    match threads {
        None => Ok(f()),
        Some(n) => {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(n.max(1))
                .build()
                .map_err(|e| Fehler::neu(format!("Threadpool: {e}")))?;
            Ok(pool.install(f))
        }
    }
}

/// `familien_vergleiche(rows, vorhersagen, ziehungen, namen=..., referenzen=...)` mit dem Seed `seed`.
pub fn familien_vergleiche(a: &Auftrag<'_>, threads: Option<usize>) -> Ergebnis<Vergleiche> {
    mit_threads(threads, || rechne(a))?
}

/// Mehrere unabhängige Aufträge (etwa je Speicher); jeder liefert sein eigenes Ergebnis in Auftragsreihenfolge.
pub fn familien_vergleiche_viele(
    auftraege: &[Auftrag<'_>],
    threads: Option<usize>,
) -> Ergebnis<Vec<Ergebnis<Vergleiche>>> {
    mit_threads(threads, || auftraege.par_iter().map(rechne).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zeile(id: usize, gruppe: usize, klasse: &str, rolle: &str, erwartet: Option<&str>) -> Zeile {
        Zeile {
            chunk_id: format!("d{id}.md#0"),
            gruppe: format!("g{gruppe:03}"),
            klasse: klasse.to_owned(),
            rolle: rolle.to_owned(),
            split: "dev".to_owned(),
            aktion_erwartet: erwartet.map(str::to_owned),
            ..Zeile::default()
        }
    }

    /// Deterministische Testdaten: gleiche Familie je drei Zeilen, Vorhersage aus einem Zähler abgeleitet.
    fn daten(familien: usize) -> (Vec<Zeile>, Vec<(String, Vorhersagen)>) {
        let mut zeilen = Vec::new();
        let (mut basis, mut besser) = (Vorhersagen::new(), Vorhersagen::new());
        for i in 0..familien * 3 {
            let klasse = KLASSEN[(i * 7 + i / 3) % 6];
            let rolle = if i % 3 == 0 { "primaer" } else { "partner" };
            let erwartet = ["keine", "loeschen", "mensch", "abwerten"][i % 4];
            let z = zeile(i, i / 3, klasse, rolle, (i % 5 != 0).then_some(erwartet));
            let aktionen = ["keine", "loeschen", "mensch", "zusammenfuehren", "abwerten"];
            let vorher = Vorhersage {
                klasse: KLASSEN[(i * 5) % 6].to_owned(),
                aktion: aktionen[i % 5].to_owned(),
            };
            let nachher = Vorhersage {
                klasse: klasse.to_owned(),
                aktion: aktionen[(i + 2) % 5].to_owned(),
            };
            basis.insert(z.chunk_id.clone(), vorher);
            besser.insert(z.chunk_id.clone(), nachher);
            zeilen.push(z);
        }
        (
            zeilen,
            vec![("basis".to_owned(), basis), ("besser".to_owned(), besser)],
        )
    }

    fn auftrag<'a>(z: &'a [Zeile], v: &'a [(String, Vorhersagen)], ziehungen: i64) -> Auftrag<'a> {
        Auftrag {
            zeilen: z.iter().collect(),
            vorhersagen: v,
            ziehungen,
            seed: 20_261_125,
            namen: vec!["basis".to_owned(), "besser".to_owned()],
            referenzen: vec!["basis".to_owned()],
        }
    }

    #[test]
    fn ergebnis_ist_fuer_jede_threadzahl_bitgleich() {
        let (z, v) = daten(40);
        let a = auftrag(&z, &v, 300);
        let eins = familien_vergleiche(&a, Some(1)).unwrap();
        for threads in [2, 3, 16] {
            assert_eq!(eins, familien_vergleiche(&a, Some(threads)).unwrap());
        }
        let zwei = [auftrag(&z, &v, 300), auftrag(&z, &v, 5)];
        let viele = familien_vergleiche_viele(&zwei, Some(4)).unwrap();
        assert_eq!(viele[0].as_ref().unwrap(), &eins);
        let kurz = familien_vergleiche(&auftrag(&z, &v, 5), Some(1)).unwrap();
        assert_eq!(viele[1].as_ref().unwrap(), &kurz);
    }

    #[test]
    fn aufbau_und_punktwerte_der_ausgabe() {
        let (z, v) = daten(12);
        let r = familien_vergleiche(&auftrag(&z, &v, 50), Some(1)).unwrap();
        assert_eq!(r.0.len(), 2);
        let (name, refs) = &r.0[1];
        assert_eq!((name.as_str(), refs.len()), ("besser", 1));
        let schluessel: Vec<&str> = refs[0].1.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(schluessel.len(), 2 * METRIKEN_ANZAHL);
        assert_eq!(schluessel[0], "makro_f1_alle");
        assert_eq!(schluessel[METRIKEN_ANZAHL], "makro_f1_primaer");
        let ident = &r.0[0].1[0].1;
        let null = |d: Zahl| d == Zahl::Float(0.0) || d == Zahl::Int(0);
        assert!(ident.iter().all(|(_, v)| v.differenz.is_none_or(null)));
        let eskalation = refs[0]
            .1
            .iter()
            .find(|(k, _)| k == "falsche_eskalation_alle")
            .unwrap();
        assert!(matches!(eskalation.1.a, Some(Zahl::Int(_))));
        assert_eq!(eskalation.1.familien, 12);
        assert_eq!(eskalation.1.ziehungen, 50);
    }

    #[test]
    fn leere_und_ungueltige_eingaben_scheitern() {
        let (z, v) = daten(6);
        assert!(familien_vergleiche(&auftrag(&z, &v, 0), Some(1)).is_err());
        let mut a = auftrag(&z, &v, 5);
        a.referenzen = vec!["fehlt".to_owned()];
        assert!(familien_vergleiche(&a, Some(1)).is_err());
        let mut a = auftrag(&z, &v, 5);
        a.zeilen.clear();
        assert!(familien_vergleiche(&a, Some(1)).is_err());
        let kurz = vec![("basis".to_owned(), Vorhersagen::new())];
        let mut a = auftrag(&z, &kurz, 5);
        a.namen = vec!["basis".to_owned()];
        assert!(familien_vergleiche(&a, Some(1)).is_err());
    }

    #[test]
    fn intervall_folgt_der_perzentilformel() {
        assert_eq!(intervall(vec![]), None);
        assert_eq!(intervall(vec![3.0]), Some([3.0, 3.0]));
        let werte: Vec<f64> = (0..101).rev().map(f64::from).collect();
        let [u, o] = intervall(werte).unwrap();
        assert!((u - 2.500_000_000_000_002).abs() < 1e-9 && (o - 97.5).abs() < 1e-9);
    }
}

//! Zusätzliche Kandidatenquellen: BM25, Titel- und Bezeichnerüberlappung (V3, V3b) und ihre Bausteine
//! (`paare._bm25_kandidaten`, `_titel_kandidaten`, `_entitaets_kandidaten`, `_terme`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use rustc_hash::{FxHashMap, FxHashSet};

use super::kandidaten::{Bestand, Sammler, datei_von, sortiert};
use super::schindeln::woerter;
use crate::python::gleitkomma;
use crate::python::text::casefold;
use crate::regeln::dokument::{Dokument, wahr};
use crate::regeln::schalter::Schalter;
use crate::text::klassen::ist_ziffer;
use crate::text::regex::{Flags, Regex, schnitt, zeichen};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

const V3B_BUDGET_FAKTOR: f64 = 0.5;
const V3B_PRO_CHUNK: f64 = 2.0;
const V3B_BM25_MIN: f64 = 0.35;
const V3B_BM25_HOCH: f64 = 0.6;
const V3B_ENTITAET_MIN: f64 = 2.0;
const V3B_TITEL_MIN: f64 = 0.6;
const V3_BUDGET_FAKTOR: f64 = 1.0;
const V3_PRO_CHUNK: f64 = 3.0;
const V3_BM25_MIN: f64 = 0.25;
const V3_TITEL_MIN: f64 = 0.6;
const V3_ENTITAET_MIN: f64 = 2.0;
const V3_MAX_DF: usize = 50;
const V3_ENTITAET_MAX_DF: usize = 10;
const BM25_K1: f64 = 1.5;
const BM25_B: f64 = 0.75;

static STOP: LazyLock<FxHashSet<&'static str>> = LazyLock::new(|| {
    "der die das den dem des ein eine einer einen einem eines und oder aber auch nicht von mit für auf aus bei \
nach zum zur über unter durch wird werden wurde ist sind war the and for with that this from are was not has have you"
        .split_whitespace()
        .collect()
});

static BEZEICHNER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::mit_flags(
        r"\b(?:[A-Za-z]{2,}[-_]?\d[\w-]{2,}|[A-Z][a-z]+[A-Z]\w+|[A-Z]{3,}\w*)\b",
        Flags::KEINE,
    )
    .expect("festes Muster")
});

/// `_terme(text)`: Wörter ab drei Zeichen ohne Stoppwörter.
pub(crate) fn terme(text: &str) -> Vec<String> {
    woerter(&casefold(text))
        .into_iter()
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(w))
        .map(str::to_owned)
        .collect()
}

pub(super) type PaarId = (String, String);
type Auswahl = (f64, f64, PaarId, Vec<(&'static str, f64)>);
pub(super) type Bewertet = Vec<(f64, PaarId)>;

/// BM25 je Chunk mit seinen seltensten Termen als Anfrage; Treffer relativ zur eigenen Trefferzahl normiert.
pub(super) fn bm25_kandidaten(
    bestand: &Bestand,
    pro_chunk: usize,
    minimum: f64,
    max_df: usize,
) -> Bewertet {
    let n_chunks = bestand.chunks.len();
    let terme_je: Vec<Vec<String>> = (0..n_chunks)
        .map(|nr| terme(&bestand.chunk(nr).text))
        .collect();
    let mut df: FxHashMap<&str, usize> = FxHashMap::default();
    for ts in &terme_je {
        let eindeutig: FxHashSet<&str> = ts.iter().map(String::as_str).collect();
        for t in eindeutig {
            *df.entry(t).or_insert(0) += 1;
        }
    }
    let gesamt: usize = terme_je.iter().map(Vec::len).sum();
    let mittel = if n_chunks > 0 {
        gesamt as f64 / n_chunks as f64
    } else {
        1.0
    };
    let mut index: FxHashMap<&str, Vec<(usize, usize)>> = FxHashMap::default();
    for (nr, ts) in terme_je.iter().enumerate() {
        let mut zaehler: Vec<(&str, usize)> = Vec::new();
        let mut stelle: FxHashMap<&str, usize> = FxHashMap::default();
        for t in ts {
            match stelle.get(t.as_str()) {
                Some(&i) => zaehler[i].1 += 1,
                None => {
                    stelle.insert(t, zaehler.len());
                    zaehler.push((t, 1));
                }
            }
        }
        for (t, f) in zaehler {
            if (2..=max_df).contains(&df[t]) {
                index.entry(t).or_default().push((nr, f));
            }
        }
    }
    let idf_je: FxHashMap<&str, f64> = df
        .iter()
        .map(|(&t, &d)| {
            let d = d as f64;
            let idf = gleitkomma::log(1.0 + (n_chunks as f64 - d + 0.5) / (d + 0.5));
            (t, idf.unwrap_or(f64::NAN))
        })
        .collect();
    let idf = |t: &str| idf_je[t];
    let teil = |t: &str, f: usize, laenge: usize| -> f64 {
        let f = f as f64;
        idf(t) * f * (BM25_K1 + 1.0)
            / (f + BM25_K1 * (1.0 - BM25_B + BM25_B * laenge as f64 / mittel))
    };
    let mut ergebnis = Vec::new();
    for (nr, ts) in terme_je.iter().enumerate() {
        let mut anfrage: Vec<&str> = ts
            .iter()
            .map(String::as_str)
            .filter(|t| index.contains_key(t))
            .collect();
        anfrage.sort_unstable();
        anfrage.dedup();
        anfrage.sort_by(|a, b| {
            idf(b)
                .partial_cmp(&idf(a))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(b))
        });
        anfrage.truncate(12);
        if anfrage.is_empty() {
            continue;
        }
        let eigene_id = bestand.id(nr);
        let mut selbst = 0.0;
        let mut punkte: FxHashMap<usize, f64> = FxHashMap::default();
        let mut reihenfolge: Vec<usize> = Vec::new();
        for t in &anfrage {
            for &(cnr, f) in &index[t] {
                let wert = teil(t, f, terme_je[cnr].len());
                match punkte.get_mut(&cnr) {
                    Some(p) => *p += wert,
                    None => {
                        punkte.insert(cnr, wert);
                        reihenfolge.push(cnr);
                    }
                }
                if cnr == nr {
                    selbst += wert;
                }
            }
        }
        let mut treffer: Vec<(f64, &str)> = reihenfolge
            .iter()
            .filter(|&&cnr| cnr != nr && datei_von(bestand.id(cnr)) != datei_von(eigene_id))
            .map(|&cnr| ((punkte[&cnr] / selbst).min(1.0), bestand.id(cnr)))
            .collect();
        treffer.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(b.1))
        });
        for (wert, cid) in treffer.into_iter().take(pro_chunk) {
            if wert >= minimum {
                let (a, b) = sortiert(eigene_id, cid);
                ergebnis.push((wert, (a.to_owned(), b.to_owned())));
            }
        }
    }
    ergebnis
}

/// `str(herkunft.get("titel") or "")` für Text und Zahlen; andere Typen lehnt der Kern ab.
fn titel_text(wert: Option<&Wert>) -> Ergebnis<String> {
    match wert {
        Some(w) if wahr(w) => match w {
            Wert::Text(t) => Ok(t.clone()),
            Wert::Int(i) => Ok(i.to_string()),
            Wert::Bool(true) => Ok("True".to_owned()),
            Wert::Float(x) => Ok(gleitkomma::darstellung(*x)),
            _ => Err(Fehler::neu("TypeError: titel muss Text oder Zahl sein")),
        },
        _ => Ok(String::new()),
    }
}

/// Dokumente mit stark überlappendem Titel; je Chunk das ähnlichste Gegenstück im anderen Dokument.
pub(super) fn titel_kandidaten(bestand: &Bestand, minimum: f64) -> Ergebnis<Bewertet> {
    let titel = bestand
        .dokumente
        .iter()
        .map(|d| {
            let terme = terme(&titel_text(d.h("titel"))?);
            Ok((
                d.datei.as_str(),
                terme.into_iter().collect::<BTreeSet<String>>(),
            ))
        })
        .collect::<Ergebnis<Vec<_>>>()?;
    let mut index: FxHashMap<&str, Vec<&str>> = FxHashMap::default();
    for (datei, ts) in &titel {
        for t in ts {
            index.entry(t).or_default().push(datei);
        }
    }
    let mut gesehen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for dateien in index.values() {
        if dateien.len() > V3_MAX_DF {
            continue;
        }
        let mut sortiert_liste = dateien.clone();
        sortiert_liste.sort_unstable();
        for (i, &a) in sortiert_liste.iter().enumerate() {
            for &b in &sortiert_liste[i + 1..] {
                gesehen.insert((a, b));
            }
        }
    }
    let nach_datei: FxHashMap<&str, &Dokument> = bestand
        .dokumente
        .iter()
        .map(|d| (d.datei.as_str(), *d))
        .collect();
    let titel_von: FxHashMap<&str, &BTreeSet<String>> =
        titel.iter().map(|(d, t)| (*d, t)).collect();
    let mut ergebnis = Vec::new();
    for (a, b) in gesehen {
        let (ta, tb) = (titel_von[a], titel_von[b]);
        let gemeinsam = ta.intersection(tb).count();
        let vereinigung = ta.union(tb).count();
        let wert = gemeinsam as f64 / vereinigung as f64;
        if gemeinsam < 2 || wert < minimum {
            continue;
        }
        for (x, y) in [(a, b), (b, a)] {
            for c in &nach_datei[x].chunks {
                let mut bester: Option<(&str, f64)> = None;
                for z in &nach_datei[y].chunks {
                    let j = bestand.jaccard_ids(&c.chunk_id, &z.chunk_id);
                    let besser = match bester {
                        None => true,
                        Some((bid, bj)) => j > bj || (j == bj && z.chunk_id.as_str() > bid),
                    };
                    if besser {
                        bester = Some((&z.chunk_id, j));
                    }
                }
                if let Some((bid, _)) = bester {
                    let (p, q) = sortiert(&c.chunk_id, bid);
                    ergebnis.push((wert, (p.to_owned(), q.to_owned())));
                }
            }
        }
    }
    Ok(ergebnis)
}

/// Chunks, die mindestens `minimum` seltene Bezeichner teilen (oder einen langen Bezeichner mit Ziffern).
pub(super) fn entitaets_kandidaten(
    bestand: &Bestand,
    minimum: usize,
    max_df: usize,
    einzel_bezeichner: bool,
) -> Bewertet {
    let mut index: FxHashMap<String, Vec<usize>> = FxHashMap::default();
    for nr in 0..bestand.chunks.len() {
        let z = zeichen(&bestand.chunk(nr).text);
        let einzigartig: BTreeSet<String> = BEZEICHNER
            .alle(&z)
            .iter()
            .map(|t| schnitt(&z, t.start(), t.ende()))
            .collect();
        for e in einzigartig {
            index.entry(e).or_default().push(nr);
        }
    }
    let mut gemeinsam: BTreeMap<PaarId, BTreeSet<&str>> = BTreeMap::new();
    for (e, ids) in &index {
        if !(2..=max_df).contains(&ids.len()) {
            continue;
        }
        let mut namen: Vec<&str> = ids.iter().map(|&nr| bestand.id(nr)).collect();
        namen.sort_unstable();
        for (i, &a) in namen.iter().enumerate() {
            for &b in &namen[i + 1..] {
                if datei_von(a) != datei_von(b) {
                    gemeinsam
                        .entry((a.to_owned(), b.to_owned()))
                        .or_default()
                        .insert(e);
                }
            }
        }
    }
    gemeinsam
        .into_iter()
        .filter(|(_, es)| {
            es.len() >= minimum
                || (einzel_bezeichner
                    && es
                        .iter()
                        .any(|e| e.chars().count() >= 6 && e.chars().any(ist_ziffer)))
        })
        .map(|(paar, es)| (es.len() as f64, paar))
        .collect()
}

fn ganze_zahl(x: f64) -> usize {
    x.trunc().max(0.0) as usize
}

/// V3: BM25, Titel- und Bezeichnerüberlappung als weitere Kandidatenquellen mit gemeinsamem Budget.
pub(super) fn paare_zusaetzlich(
    bestand: &Bestand,
    sammler: &mut Sammler,
    schalter: &Schalter,
) -> Ergebnis<()> {
    let s = |name: &str, standard: f64| schalter.schwelle(name, standard);
    let quellen: [(&'static str, Bewertet); 3] = [
        (
            "bm25",
            bm25_kandidaten(
                bestand,
                ganze_zahl(s("V3_PRO_CHUNK", V3_PRO_CHUNK)),
                s("V3_BM25_MIN", V3_BM25_MIN),
                V3_MAX_DF,
            ),
        ),
        (
            "titel",
            titel_kandidaten(bestand, s("V3_TITEL_MIN", V3_TITEL_MIN))?,
        ),
        (
            "entitaet",
            entitaets_kandidaten(
                bestand,
                ganze_zahl(s("V3_ENTITAET_MIN", V3_ENTITAET_MIN)),
                V3_ENTITAET_MAX_DF,
                true,
            ),
        ),
    ];
    let mut ordnung: Vec<(&'static str, Vec<(PaarId, f64)>)> = Vec::new();
    for (name, liste) in quellen {
        let mut beste: BTreeMap<PaarId, f64> = BTreeMap::new();
        for (wert, paar) in liste {
            if !sammler.enthaelt(&paar) && beste.get(&paar).is_none_or(|b| wert > *b) {
                beste.insert(paar, wert);
            }
        }
        let mut sortiert_liste: Vec<(PaarId, f64)> = beste.into_iter().collect();
        sortiert_liste.sort_by(|x, y| {
            y.1.partial_cmp(&x.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| x.0.cmp(&y.0))
        });
        ordnung.push((name, sortiert_liste));
    }
    let budget = ganze_zahl(s("V3_BUDGET_FAKTOR", V3_BUDGET_FAKTOR) * bestand.chunks.len() as f64);
    let mut zeiger = vec![0usize; ordnung.len()];
    let mut uebernommen = 0;
    while uebernommen < budget && ordnung.iter().zip(&zeiger).any(|((_, l), z)| *z < l.len()) {
        for (k, (name, liste)) in ordnung.iter().enumerate() {
            if uebernommen >= budget {
                break;
            }
            while zeiger[k] < liste.len() && sammler.enthaelt(&liste[zeiger[k]].0) {
                zeiger[k] += 1;
            }
            if zeiger[k] >= liste.len() {
                continue;
            }
            let (a, b) = &liste[zeiger[k]].0;
            zeiger[k] += 1;
            let j = bestand.jaccard_ids(a, b);
            sammler.add(a, b, name, Some(j));
            uebernommen += 1;
        }
    }
    Ok(())
}

/// V3b: nur belastbare zusätzliche Kandidaten, mit kleinerem Budget als V3.
pub(super) fn paare_zusaetzlich_b(
    bestand: &Bestand,
    sammler: &mut Sammler,
    schalter: &Schalter,
) -> Ergebnis<()> {
    let s = |name: &str, standard: f64| schalter.schwelle(name, standard);
    let quellen: [(&'static str, Bewertet); 3] = [
        (
            "bm25",
            bm25_kandidaten(
                bestand,
                ganze_zahl(s("V3B_PRO_CHUNK", V3B_PRO_CHUNK)),
                s("V3B_BM25_MIN", V3B_BM25_MIN),
                V3_MAX_DF,
            ),
        ),
        (
            "titel",
            titel_kandidaten(bestand, s("V3B_TITEL_MIN", V3B_TITEL_MIN))?,
        ),
        (
            "entitaet",
            entitaets_kandidaten(
                bestand,
                ganze_zahl(s("V3B_ENTITAET_MIN", V3B_ENTITAET_MIN)),
                V3_ENTITAET_MAX_DF,
                false,
            ),
        ),
    ];
    let mut punkte: BTreeMap<PaarId, Vec<(&'static str, f64)>> = BTreeMap::new();
    for (name, liste) in quellen {
        for (wert, paar) in liste {
            if sammler.enthaelt(&paar) {
                continue;
            }
            let je = punkte.entry(paar).or_default();
            let neu = if name == "entitaet" { wert / 4.0 } else { wert }.min(1.0);
            match je.iter_mut().find(|(n, _)| *n == name) {
                Some((_, alt)) => *alt = if neu > *alt { neu } else { *alt },
                None => je.push((name, if neu > 0.0 { neu } else { 0.0 })),
            }
        }
    }
    let hoch = s("V3B_BM25_HOCH", V3B_BM25_HOCH);
    let mut auswahl: Vec<Auswahl> = punkte
        .into_iter()
        .filter(|(_, je)| {
            je.len() >= 2
                || je
                    .iter()
                    .find(|(n, _)| *n == "bm25")
                    .map_or(0.0, |(_, w)| *w)
                    >= hoch
                || je.iter().any(|(n, _)| *n == "entitaet")
        })
        .map(|(paar, je)| {
            let summe = gleitkomma::summe(je.iter().map(|(_, w)| *w));
            (-(je.len() as f64), -summe, paar, je)
        })
        .collect();
    auswahl.sort_by(|x, y| {
        x.0.partial_cmp(&y.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| x.2.cmp(&y.2))
    });
    let budget =
        ganze_zahl(s("V3B_BUDGET_FAKTOR", V3B_BUDGET_FAKTOR) * bestand.chunks.len() as f64);
    for (_, _, (a, b), je) in auswahl.into_iter().take(budget) {
        let j = bestand.jaccard_ids(&a, &b);
        sammler.add(&a, &b, "v3b", Some(j));
        for (name, _) in je {
            if let Some(p) = sammler.paare.get_mut(&(a.clone(), b.clone())) {
                p.gruende.insert(name);
            }
        }
    }
    Ok(())
}

//! V25-Chunk-, Paar- und gerichtete Aggregatmerkmale.
//!
//! Bildet `processors/vertrauen/v25_merkmale.py` samt `chunk_merkmale` aus
//! `evaluation/messung/entscheidungsbaum.py` nach. Alle Werte sind Gleitkommazahlen in der
//! Rechenreihenfolge der Referenz; die Summe nutzt die kompensierte Summe von CPython.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use crate::k1::{self, Wortliste};
use crate::paare::kandidaten::{Paar, datei_von};
use crate::paare::schindeln::{Interner, Menge, SHINGLE_WOERTER, jaccard, shingles};
use crate::paare::terme;
use crate::python::gleitkomma::{max2, min2, summe};
use crate::python::text::{casefold, teile_leerraum, zeilen};
use crate::regeln::aussagen::{daten, geltung, maskiert, verneinungen, werte, zahlen_ohne_einheit};
use crate::regeln::datum::Datum;
use crate::regeln::dokument::{AlterSchluessel, Chunk, Dokument, wahr};
use crate::regeln::schalter::Schalter;
use crate::regeln::struktur::{verlust, zahlen};
use crate::regeln::textbefund::{tabelle_kaputt, unlesbar_anteil, wortsalat_anteil};
use crate::text::regex::zeichen;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const VERSION: &str = "v25-merkmale-1";

/// Gründe, die als Merkmal `grund_*` eingehen (`v25_merkmale.GRUENDE`).
pub const GRUENDE: [&str; 10] = [
    "hash",
    "linie",
    "jaccard",
    "embedding",
    "bm25",
    "titel",
    "entitaet",
    "v25_lexikalisch",
    "v25_aussage",
    "v25_linie",
];

const SPRACHEN: [&str; 2] = ["de", "en"];
const KOPFZEILE_WIEDERHOLUNGEN: f64 = 3.0;
const MITTEL: [&str; 3] = ["max", "min", "mittel"];

/// Merkmale des besten Partners je Chunk (`chunk_merkmale` des Entscheidungsbaums).
const BASIS_PARTNER: [&str; 10] = [
    "p_jaccard",
    "p_linie",
    "p_hash",
    "p_neuer",
    "p_gleiche_aussage",
    "p_wert",
    "p_negation",
    "p_geltung",
    "p_zahl_ohne_einheit",
    "p_verlust",
];

/// Namen der Paarmerkmale in der Reihenfolge des Wörterbuchs `m` der Referenz.
const PAAR: [&str; 28] = [
    "jaccard",
    "kosinus",
    "kosinus_vorhanden",
    "token_jaccard",
    "aussage_jaccard",
    "titel_jaccard",
    "datum_beide",
    "datum_tage",
    "neuer",
    "gleiche_linie",
    "wert",
    "daten_anders",
    "negation",
    "geltung",
    "zahl_ohne_einheit",
    "verlust_a",
    "verlust_b",
    "laengen_verhaeltnis",
    "grund_hash",
    "grund_linie",
    "grund_jaccard",
    "grund_embedding",
    "grund_bm25",
    "grund_titel",
    "grund_entitaet",
    "grund_v25_lexikalisch",
    "grund_v25_aussage",
    "grund_v25_linie",
];

const P_JACCARD: usize = 0;
const P_TOKEN: usize = 3;
const P_AUSSAGE: usize = 4;
const P_DATUM_TAGE: usize = 7;
const P_NEUER: usize = 8;
const P_WERT: usize = 10;
const P_DATEN: usize = 11;
const P_NEGATION: usize = 12;
const P_GELTUNG: usize = 13;
const P_ZAHL: usize = 14;
const P_VERLUST_A: usize = 15;
const P_VERLUST_B: usize = 16;
const P_GRUND_HASH: usize = 18;
const P_GRUND_LINIE: usize = 19;
/// Gerichtete Merkmale: die Paarmerkmale ohne `a_`/`b_`, dann `verlust_eigen` und `verlust_partner`.
const GERICHTET: usize = PAAR.len() + 2;
const G_VERLUST_EIGEN: usize = PAAR.len();
const G_VERLUST_PARTNER: usize = PAAR.len() + 1;
/// Stelle des Rangs, der nicht in `g` steht.
const G_RANG: usize = GERICHTET;

/// Eingaben, die nicht aus den Dokumenten stammen.
// allow: Der Typ dokumentiert die oeffentliche Schnittstelle von Konfig.
#[allow(clippy::type_complexity)]
pub struct Konfig<'a> {
    pub wortliste: Option<&'a Wortliste>,
    /// `ngramm.bits_je_zeichen(text)`; `None` entspricht einem fehlenden Modell.
    pub bits: Option<&'a (dyn Fn(&str) -> Option<f64> + Sync)>,
    pub schalter: &'a Schalter,
    /// 1 rechnet seriell; mehr verteilt unabhängige Chunks und Paare auf einen eigenen Pool.
    pub threads: usize,
}

/// Merkmale aller Chunks und Paare mit gemeinsamer, sortierter Namensliste.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub chunk_namen: Vec<String>,
    /// Je Chunk in der Reihenfolge der sortierten Dokumente: Werte zu `chunk_namen`, `None` fehlt.
    pub chunks: Vec<(String, Vec<Option<f64>>)>,
    pub paar_namen: Vec<String>,
    /// Je Paar `(a, b)` in sortierter Reihenfolge: Werte zu `paar_namen`.
    pub paare: Vec<((String, String), Vec<f64>)>,
}

impl Export {
    /// Wie das Ergebnis von `exportiere` im Wertemodell des Prüfstands.
    pub fn als_wert(&self) -> Wert {
        let namen = |n: &[String]| n.iter().map(|n| Wert::Text(n.clone())).collect::<Vec<_>>();
        let chunk_namen = namen(&self.chunk_namen);
        let chunks = self
            .chunks
            .iter()
            .map(|(cid, werte)| {
                let eintraege = chunk_namen
                    .iter()
                    .zip(werte)
                    .filter_map(|(n, w)| w.map(|w| (n.clone(), Wert::Float(w))))
                    .collect();
                (Wert::Text(cid.clone()), Wert::Abbild(eintraege))
            })
            .collect();
        let paar_namen = namen(&self.paar_namen);
        let paare = self
            .paare
            .iter()
            .map(|((a, b), werte)| {
                let eintraege = paar_namen
                    .iter()
                    .zip(werte)
                    .map(|(n, w)| (n.clone(), Wert::Float(*w)));
                (
                    Wert::Tupel(vec![Wert::Text(a.clone()), Wert::Text(b.clone())]),
                    Wert::Abbild(eintraege.collect()),
                )
            })
            .collect();
        Wert::abbild([
            ("version", Wert::Text(VERSION.to_owned())),
            ("chunks", Wert::Abbild(chunks)),
            ("paare", Wert::Abbild(paare)),
        ])
    }
}

/// Wendet `f` auf jedes Element an; die Ergebnisse kommen in der Reihenfolge der Elemente zurück.
fn abbilden<T: Sync, R: Send>(
    pool: Option<&rayon::ThreadPool>,
    elemente: &[T],
    f: impl Fn(&T) -> R + Sync + Send,
) -> Vec<R> {
    match pool {
        None => elemente.iter().map(f).collect(),
        Some(pool) => pool.install(|| elemente.par_iter().map(f).collect()),
    }
}

fn wahrheit(b: bool) -> f64 {
    f64::from(u8::from(b))
}

/// `x is not None` für einen Wert aus dem Sidecar.
fn vorhanden(w: Option<&Wert>) -> bool {
    !matches!(w, None | Some(Wert::Null))
}

/// `float(x or 0.0)`: falsche Werte zählen als 0.0.
fn zahl_oder_null(w: Option<&Wert>) -> Ergebnis<f64> {
    let Some(w) = w.filter(|w| wahr(w)) else {
        return Ok(0.0);
    };
    match w {
        Wert::Int(i) => Ok(*i as f64),
        Wert::Float(x) => Ok(*x),
        Wert::Bool(b) => Ok(wahrheit(*b)),
        _ => Err(Fehler::neu("konfidenz: Zahl erwartet")),
    }
}

/// Wie `a == b` in Python für Werte aus einem Sidecar (Zahlen vergleichen nach Wert).
fn python_gleich(a: Option<&Wert>, b: Option<&Wert>) -> bool {
    let zahl = |w: &Wert| match w {
        Wert::Int(i) => Some(*i as f64),
        Wert::Float(x) => Some(*x),
        Wert::Bool(b) => Some(wahrheit(*b)),
        _ => None,
    };
    match (a, b) {
        (Some(x), Some(y)) => match (zahl(x), zahl(y)) {
            (Some(p), Some(q)) => p == q,
            _ => x == y,
        },
        (None, None) => true,
        _ => false,
    }
}

/// `d.herkunft.get("titel") or ""`; ein anderer Typ wirft in Python.
fn titel(d: &Dokument) -> Ergebnis<&str> {
    match d.h("titel") {
        None | Some(Wert::Null) => Ok(""),
        Some(Wert::Text(t)) => Ok(t),
        Some(w) if !wahr(w) => Ok(""),
        Some(_) => Err(Fehler::neu("titel: Text erwartet")),
    }
}

/// Dokumentweise Größen, die in jedem Chunk und Paar vorkommen.
struct Kopf {
    datum: Option<Datum>,
    alter: AlterSchluessel,
    /// `datum_vorhanden`, `revision_vorhanden`, `guete_good`, `guete_fair`, `guete_poor`.
    flags: [f64; 5],
    konfidenz: f64,
    konfidenz_vorhanden: f64,
    generiert: f64,
    sprache: [f64; 3],
    /// `_guete(dok)` der Entscheidungsbaum-Merkmale.
    guete: f64,
    titel_terme: Menge,
}

fn kopf(d: &Dokument, titel_nr: &mut Interner) -> Ergebnis<Kopf> {
    let guete = d.k("guete");
    let ist = |name: &str| wahrheit(guete == Some(&Wert::Text(name.to_owned())));
    let guete_wert = match guete {
        Some(Wert::Text(t)) if t == "POOR" => 2.0,
        Some(Wert::Text(t)) if t == "FAIR" => 1.0,
        Some(Wert::Liste(_) | Wert::Abbild(_) | Wert::Menge(_)) => {
            return Err(Fehler::neu("guete: unhashbar"));
        }
        _ => 0.0,
    };
    let sprache = casefold(super::v28::sprache_von(d)?);
    let sprache = sprache.split('-').next().unwrap_or("");
    let datum = d.datum_von();
    let mut titel_terme: Vec<u32> = terme(titel(d)?)
        .into_iter()
        .map(|t| titel_nr.nummer(t))
        .collect();
    titel_terme.sort_unstable();
    titel_terme.dedup();
    Ok(Kopf {
        datum,
        alter: d.alter_schluessel(),
        flags: [
            wahrheit(datum.is_some()),
            wahrheit(vorhanden(d.h("revision_nr"))),
            ist("GOOD"),
            ist("FAIR"),
            ist("POOR"),
        ],
        konfidenz: zahl_oder_null(d.k("konfidenz"))?,
        konfidenz_vorhanden: wahrheit(vorhanden(d.k("konfidenz"))),
        generiert: wahrheit(d.ist_generiert()),
        sprache: [
            wahrheit(sprache == SPRACHEN[0]),
            wahrheit(sprache == SPRACHEN[1]),
            wahrheit(!SPRACHEN.contains(&sprache)),
        ],
        guete: guete_wert,
        titel_terme,
    })
}

/// Namen der Chunkmerkmale (`_chunk`) in der Reihenfolge von [`einzel`].
fn einzel_namen(mit_wortliste: bool) -> Vec<&'static str> {
    let mut n = vec![
        "k1_mojibake",
        "k1_steuerzeichen_je_1000",
        "k1_trennfragmente",
        "k1_kopfzeile_anteil",
        "k1_tabelle_abweichung",
        "k1_tabelle_leer",
    ];
    if mit_wortliste {
        n.extend(["k1_unbekannt_anteil", "k1_unbekannt_woerter"]);
    }
    n.extend([
        "k1_wortliste_vorhanden",
        "k2_bits",
        "k2_vorhanden",
        "zeichen",
        "woerter",
        "zeilen",
        "index",
        "negationen",
        "zahlen",
        "geltungen",
        "datum_vorhanden",
        "revision_vorhanden",
        "guete_good",
        "guete_fair",
        "guete_poor",
        "konvertierung_konfidenz",
        "konvertierung_konfidenz_vorhanden",
        "generiert",
        "v23_unlesbar",
        "v23_tabelle",
        "v23_wortsalat",
        "sprache_de",
        "sprache_en",
        "sprache_andere",
    ]);
    n
}

/// Wiederholungsschwelle der Kopfzeilen wie die Referenz: `int(schwelle)` und, wie die Brücke von K1, begrenzt.
fn wiederholungen(schalter: &Schalter, text: &str) -> Ergebnis<usize> {
    let w = schalter.schwelle("K1_KOPFZEILE_WIEDERHOLUNGEN", KOPFZEILE_WIEDERHOLUNGEN);
    if !w.is_finite() {
        return Err(Fehler::neu(
            "K1_KOPFZEILE_WIEDERHOLUNGEN: endliche Zahl erwartet",
        ));
    }
    Ok((w.trunc().max(0.0) as usize).min(text.chars().count() + 1))
}

/// `_chunk(dok, chunk, wortliste, ngramm)` ohne die Namen.
fn einzel(kopf: &Kopf, chunk: &Chunk, k: &Konfig) -> Ergebnis<Vec<f64>> {
    let text = chunk.text.as_str();
    let m = k1::merkmale(text, k.wortliste, wiederholungen(k.schalter, text)?);
    let bits = k.bits.and_then(|f| f(text));
    let z = zeichen(text);
    let mut w = vec![
        m.mojibake as f64,
        m.steuerzeichen_je_1000,
        m.trennfragmente as f64,
        m.kopfzeile_anteil,
        m.tabelle_abweichung,
        m.tabelle_leer,
    ];
    if let Some((anteil, n)) = m.unbekannt {
        w.extend([anteil, n as f64]);
    }
    w.extend([
        wahrheit(k.wortliste.is_some()),
        bits.unwrap_or(0.0),
        wahrheit(bits.is_some()),
        text.chars().count() as f64,
        teile_leerraum(text).count() as f64,
        zeilen(text).len() as f64,
        chunk.index as f64,
        verneinungen(&z) as f64,
        zahlen(text).len() as f64,
        geltung(&z).len() as f64,
    ]);
    w.extend(kopf.flags);
    w.extend([
        kopf.konfidenz,
        kopf.konfidenz_vorhanden,
        kopf.generiert,
        unlesbar_anteil(text),
        tabelle_kaputt(text),
        wortsalat_anteil(text),
    ]);
    w.extend(kopf.sprache);
    Ok(w)
}

/// `(b - a).total_seconds() / 86400`; `total_seconds` ist der exakt gerundete Quotient aus Mikrosekunden.
fn datum_tage(a: &Datum, b: &Datum) -> f64 {
    Datum {
        jahr: 1,
        monat: 1,
        tag: 1,
        utc_mikro: b.utc_mikro - a.utc_mikro,
    }
    .zeitstempel()
        / 86400.0
}

/// Ein Chunk und der Index seines Dokuments in der Reihenfolge der sortierten Dokumente.
struct Eintrag<'a> {
    dok: usize,
    chunk: &'a Chunk,
}

/// Aussagemerkmale eines Chunks, einmal gerechnet (`aussagen.aenderungen` rechnet sie je Paar neu).
struct Aussage {
    werte: Vec<(&'static str, BTreeSet<String>)>,
    daten: BTreeSet<String>,
    geltung: BTreeSet<String>,
    verneinungen: usize,
    zahlen: BTreeSet<String>,
}

fn aussage(text: &str) -> Ergebnis<Aussage> {
    let z = zeichen(text);
    Ok(Aussage {
        werte: werte(&z)?,
        daten: daten(&z),
        geltung: geltung(&z),
        verneinungen: verneinungen(&z),
        zahlen: zahlen_ohne_einheit(&z),
    })
}

/// Was sich zwischen zwei Aussagen geändert hat: `aussagen.aenderungen(a, b)` ohne strikte Geltung.
struct Aenderung {
    einheiten: usize,
    daten: bool,
    negation: bool,
    geltung: bool,
    zahl_ohne_einheit: bool,
}

fn vergleiche(a: &Aussage, b: &Aussage) -> Aenderung {
    let einheiten = a
        .werte
        .iter()
        .filter(|(k, x)| b.werte.iter().any(|(k2, y)| k2 == k && x != y))
        .count();
    Aenderung {
        einheiten,
        daten: !a.daten.is_empty() && !b.daten.is_empty() && a.daten != b.daten,
        negation: a.verneinungen != b.verneinungen,
        geltung: !a.geltung.is_empty() && !b.geltung.is_empty() && a.geltung != b.geltung,
        zahl_ohne_einheit: a.zahlen != b.zahlen,
    }
}

/// Vorab berechnete Größen eines Chunks, der in einem Paar vorkommt.
struct Paarteil {
    terme: Menge,
    schindeln: Menge,
    aussage: Aussage,
}

/// Alles, was `paar_werte` je Paar braucht.
struct Paarumfeld<'a> {
    eintraege: &'a [Eintrag<'a>],
    dokumente: &'a [&'a Dokument],
    koepfe: &'a [Kopf],
    teile: &'a [Option<Paarteil>],
    einzel: &'a [Vec<f64>],
    schalter: &'a Schalter,
}

/// Paarmerkmale `m` der Referenz, danach `a_*` und `b_*` der beiden Chunks (ungeordnet).
fn paar_werte(u: &Paarumfeld, p: &Paar, na: usize, nb: usize) -> Ergebnis<Vec<f64>> {
    let (a, b) = (&u.eintraege[na], &u.eintraege[nb]);
    let (ta, tb) = (a.chunk.text.as_str(), b.chunk.text.as_str());
    let (ka, kb) = (&u.koepfe[a.dok], &u.koepfe[b.dok]);
    let (da, db) = (u.dokumente[a.dok], u.dokumente[b.dok]);
    let fehlt = || Fehler::neu("Paarteil fehlt");
    let (pa, pb) = (
        u.teile[na].as_ref().ok_or_else(fehlt)?,
        u.teile[nb].as_ref().ok_or_else(fehlt)?,
    );
    let ae = vergleiche(&pa.aussage, &pb.aussage);
    let kosinus = p.kosinus.filter(|k| *k != 0.0).unwrap_or(0.0);
    let (datum_beide, tage) = match (&ka.datum, &kb.datum) {
        (Some(x), Some(y)) => (1.0, datum_tage(x, y)),
        _ => (0.0, 0.0),
    };
    let neuer = wahrheit(ka.alter < kb.alter) - wahrheit(ka.alter > kb.alter);
    let quelle = da.h("quelle_id");
    let gleiche_linie = quelle.is_some_and(wahr) && python_gleich(quelle, db.h("quelle_id"));
    let (la, lb) = (ta.chars().count(), tb.chars().count());
    let mut m = vec![
        p.jaccard,
        kosinus,
        wahrheit(p.kosinus.is_some()),
        jaccard(&pa.terme, &pb.terme),
        jaccard(&pa.schindeln, &pb.schindeln),
        jaccard(&ka.titel_terme, &kb.titel_terme),
        datum_beide,
        tage,
        neuer,
        wahrheit(gleiche_linie),
        ae.einheiten as f64,
        wahrheit(ae.daten),
        wahrheit(ae.negation),
        wahrheit(ae.geltung),
        wahrheit(ae.zahl_ohne_einheit),
        wahrheit(!verlust(ta, tb, u.schalter).is_empty()),
        wahrheit(!verlust(tb, ta, u.schalter).is_empty()),
        la.min(lb) as f64 / la.max(lb).max(1) as f64,
    ];
    m.extend(GRUENDE.iter().map(|g| wahrheit(p.gruende.contains(g))));
    m.extend_from_slice(&u.einzel[na]);
    m.extend_from_slice(&u.einzel[nb]);
    Ok(m)
}

/// `max(werte, default=0.0)` und `min(werte, default=0.0)`.
fn hoechst_und_niedrigst(werte: &[f64]) -> (f64, f64) {
    match werte.split_first() {
        None => (0.0, 0.0),
        Some((erster, rest)) => (
            rest.iter().fold(*erster, |m, &x| max2(m, x)),
            rest.iter().fold(*erster, |m, &x| min2(m, x)),
        ),
    }
}

fn absteigend(a: f64, b: f64) -> Ordering {
    b.partial_cmp(&a).unwrap_or(Ordering::Equal)
}

/// `exportiere(dokumente, kandidaten, wortliste, ngramm)`.
pub fn exportiere(dokumente: &[Dokument], kandidaten: &[Paar], k: &Konfig) -> Ergebnis<Export> {
    let mut dokumente: Vec<&Dokument> = dokumente.iter().collect();
    dokumente.sort_by(|a, b| a.datei.cmp(&b.datei));
    let eintraege: Vec<Eintrag> = dokumente
        .iter()
        .enumerate()
        .flat_map(|(dok, d)| d.chunks.iter().map(move |chunk| Eintrag { dok, chunk }))
        .collect();
    let mut nach_id: FxHashMap<&str, usize> = FxHashMap::default();
    for (nr, e) in eintraege.iter().enumerate() {
        if nach_id.insert(&e.chunk.chunk_id, nr).is_some() {
            return Err(Fehler::neu("doppelte Chunk-Identitaet"));
        }
    }
    let ungueltig = |p: &Paar| {
        !nach_id.contains_key(p.a.as_str()) || !nach_id.contains_key(p.b.as_str()) || p.a >= p.b
    };
    if kandidaten.iter().any(ungueltig) {
        return Err(Fehler::neu("ungueltiges Kandidatenpaar"));
    }
    let mut paare: Vec<&Paar> = kandidaten.iter().collect();
    paare.sort_by(|x, y| (&x.a, &x.b).cmp(&(&y.a, &y.b)));
    if paare
        .windows(2)
        .any(|w| (&w[0].a, &w[0].b) == (&w[1].a, &w[1].b))
    {
        return Err(Fehler::neu("doppeltes Kandidatenpaar"));
    }
    // Ein nicht endlicher Wert geht in die Aggregate beider Chunks ein; die Referenz wirft dann.
    if paare
        .iter()
        .any(|p| !p.jaccard.is_finite() || p.kosinus.is_some_and(|c| !c.is_finite()))
    {
        return Err(Fehler::neu("nicht endliches Merkmal"));
    }

    let mut titel_nr = Interner::default();
    let koepfe = dokumente
        .iter()
        .map(|d| kopf(d, &mut titel_nr))
        .collect::<Ergebnis<Vec<_>>>()?;
    // Ein Pool für alle Abschnitte; bei einem Thread rechnet der aufrufende Thread.
    let pool = (k.threads > 1)
        .then(|| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(k.threads)
                .build()
        })
        .transpose()
        .map_err(|e| Fehler::neu(format!("Threadpool: {e}")))?;
    let einzel_alle = abbilden(pool.as_ref(), &eintraege, |e| {
        einzel(&koepfe[e.dok], e.chunk, k)
    })
    .into_iter()
    .collect::<Ergebnis<Vec<_>>>()?;

    // Mengen nur für Chunks, die in einem Paar vorkommen.
    let mut in_paar = vec![false; eintraege.len()];
    for p in &paare {
        in_paar[nach_id[p.a.as_str()]] = true;
        in_paar[nach_id[p.b.as_str()]] = true;
    }
    let nummern: Vec<usize> = (0..eintraege.len()).collect();
    let vorab = abbilden(pool.as_ref(), &nummern, |&nr| {
        if !in_paar[nr] {
            return Ok(None);
        }
        let text = &eintraege[nr].chunk.text;
        Ok(Some((maskiert(text), aussage(text)?)))
    });
    let (mut terme_nr, mut schindel_nr) = (Interner::default(), Interner::default());
    let mut teile: Vec<Option<Paarteil>> = Vec::with_capacity(eintraege.len());
    for (e, v) in eintraege.iter().zip(vorab) {
        teile.push(match v? {
            None => None,
            Some((maske, aussage)) => {
                let mut t: Vec<u32> = terme(&e.chunk.text)
                    .into_iter()
                    .map(|t| terme_nr.nummer(t))
                    .collect();
                t.sort_unstable();
                t.dedup();
                let schindeln = shingles(&maske, SHINGLE_WOERTER, &mut schindel_nr);
                Some(Paarteil {
                    terme: t,
                    schindeln,
                    aussage,
                })
            }
        });
    }

    let umfeld = Paarumfeld {
        eintraege: &eintraege,
        dokumente: &dokumente,
        koepfe: &koepfe,
        teile: &teile,
        einzel: &einzel_alle,
        schalter: k.schalter,
    };
    let paar_werte_alle = abbilden(pool.as_ref(), &paare, |p| {
        paar_werte(&umfeld, p, nach_id[p.a.as_str()], nach_id[p.b.as_str()])
    })
    .into_iter()
    .collect::<Ergebnis<Vec<_>>>()?;

    // Gerichtete Merkmale je Chunk in der Reihenfolge der sortierten Paare.
    let mut je_chunk: Vec<Vec<(usize, [f64; GERICHTET])>> = vec![Vec::new(); eintraege.len()];
    for (p, m) in paare.iter().zip(&paar_werte_alle) {
        let (na, nb) = (nach_id[p.a.as_str()], nach_id[p.b.as_str()]);
        for (eigen, partner, richtung) in [(na, nb, 1.0), (nb, na, -1.0)] {
            let mut g = [0.0; GERICHTET];
            g[..PAAR.len()].copy_from_slice(&m[..PAAR.len()]);
            g[P_NEUER] *= richtung;
            g[P_DATUM_TAGE] *= richtung;
            let (eigener, fremder) = if richtung > 0.0 {
                (P_VERLUST_A, P_VERLUST_B)
            } else {
                (P_VERLUST_B, P_VERLUST_A)
            };
            g[G_VERLUST_EIGEN] = m[eigener];
            g[G_VERLUST_PARTNER] = m[fremder];
            je_chunk[eigen].push((partner, g));
        }
    }

    // Namenslisten, einmal sortiert.
    let einzel_n = einzel_namen(k.wortliste.is_some());
    // Ohne jedes Paar beschränkt die Referenz das Schema auf diese fünf Namen und den Rang.
    let aggregate: Vec<(&str, usize)> = if paare.is_empty() {
        vec![
            ("jaccard", P_JACCARD),
            ("neuer", P_NEUER),
            ("datum_tage", P_DATUM_TAGE),
            ("verlust_eigen", G_VERLUST_EIGEN),
            ("verlust_partner", G_VERLUST_PARTNER),
            ("rang", G_RANG),
        ]
    } else {
        let paar_stellen = PAAR.iter().copied().enumerate().map(|(i, n)| (n, i));
        paar_stellen
            .chain([
                ("verlust_eigen", G_VERLUST_EIGEN),
                ("verlust_partner", G_VERLUST_PARTNER),
                ("rang", G_RANG),
            ])
            .collect()
    };
    let aggregat_name = |n: &str, s: &str| format!("paar_{n}_{s}");
    let mut chunk_namen: Vec<String> = einzel_n.iter().map(|n| (*n).to_owned()).collect();
    chunk_namen.extend(["guete", "partner"].map(str::to_owned));
    chunk_namen.extend(BASIS_PARTNER.map(str::to_owned));
    for (n, _) in &aggregate {
        chunk_namen.extend(MITTEL.map(|s| aggregat_name(n, s)));
    }
    chunk_namen.sort();
    chunk_namen.dedup();
    let stelle: FxHashMap<&str, usize> = chunk_namen
        .iter()
        .enumerate()
        .map(|(i, n)| (n.as_str(), i))
        .collect();
    let einzel_stelle: Vec<usize> = einzel_n.iter().map(|n| stelle[n]).collect();
    let basis_stelle = BASIS_PARTNER.map(|n| stelle[n]);
    let aggregat_stelle: Vec<[usize; 3]> = aggregate
        .iter()
        .map(|(n, _)| MITTEL.map(|s| stelle[aggregat_name(n, s).as_str()]))
        .collect();
    let nach_datei: FxHashMap<&str, usize> = dokumente
        .iter()
        .enumerate()
        .map(|(i, d)| (d.datei.as_str(), i))
        .collect();

    let mut chunks = Vec::with_capacity(eintraege.len());
    for (nr, e) in eintraege.iter().enumerate() {
        let mut werte: Vec<Option<f64>> = vec![None; chunk_namen.len()];
        let partner = &je_chunk[nr];
        werte[stelle["guete"]] = Some(koepfe[e.dok].guete);
        werte[stelle["partner"]] = Some(partner.len() as f64);
        // Bester Partner nach `(-jaccard, Chunk-ID)`; seine Merkmale stehen schon in den Paarwerten.
        let bester = partner.iter().min_by(|(x, gx), (y, gy)| {
            absteigend(gx[P_JACCARD], gy[P_JACCARD]).then_with(|| {
                eintraege[*x]
                    .chunk
                    .chunk_id
                    .cmp(&eintraege[*y].chunk.chunk_id)
            })
        });
        if let Some((anderer, g)) = bester {
            let fremd_id = &eintraege[*anderer].chunk.chunk_id;
            let fremd = nach_datei
                .get(datei_von(fremd_id))
                .ok_or_else(|| Fehler::neu(format!("KeyError: {:?}", datei_von(fremd_id))))?;
            let (eigen_alter, fremd_alter) = (koepfe[e.dok].alter, koepfe[*fremd].alter);
            let basis = [
                g[P_JACCARD],
                g[P_GRUND_LINIE],
                g[P_GRUND_HASH],
                wahrheit(eigen_alter < fremd_alter) - wahrheit(eigen_alter > fremd_alter),
                g[P_AUSSAGE],
                wahrheit(g[P_WERT] > 0.0 || g[P_DATEN] > 0.0),
                g[P_NEGATION],
                g[P_GELTUNG],
                g[P_ZAHL],
                g[G_VERLUST_EIGEN],
            ];
            for (s, v) in basis_stelle.iter().zip(basis) {
                werte[*s] = Some(v);
            }
        }
        for (s, v) in einzel_stelle.iter().zip(&einzel_alle[nr]) {
            werte[*s] = Some(*v);
        }
        let mut sortiert: Vec<&(usize, [f64; GERICHTET])> = partner.iter().collect();
        sortiert.sort_by(|(x, gx), (y, gy)| {
            absteigend(gx[P_JACCARD], gy[P_JACCARD])
                .then(absteigend(gx[P_TOKEN], gy[P_TOKEN]))
                .then_with(|| {
                    eintraege[*x]
                        .chunk
                        .chunk_id
                        .cmp(&eintraege[*y].chunk.chunk_id)
                })
        });
        for ((_, i), stellen) in aggregate.iter().zip(&aggregat_stelle) {
            let reihe: Vec<f64> = if *i == G_RANG {
                (1..=sortiert.len()).map(|rang| rang as f64).collect()
            } else {
                sortiert.iter().map(|(_, g)| g[*i]).collect()
            };
            let (hoechst, niedrigst) = hoechst_und_niedrigst(&reihe);
            let mittel = if reihe.is_empty() {
                0.0
            } else {
                summe(reihe.iter().copied()) / reihe.len() as f64
            };
            werte[stellen[0]] = Some(hoechst);
            werte[stellen[1]] = Some(niedrigst);
            werte[stellen[2]] = Some(mittel);
        }
        if werte.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Fehler::neu("nicht endliches Merkmal"));
        }
        chunks.push((e.chunk.chunk_id.clone(), werte));
    }

    let mut paar_namen: Vec<String> = PAAR.map(str::to_owned).to_vec();
    paar_namen.extend(einzel_n.iter().map(|n| format!("a_{n}")));
    paar_namen.extend(einzel_n.iter().map(|n| format!("b_{n}")));
    let mut ordnung: Vec<usize> = (0..paar_namen.len()).collect();
    ordnung.sort_by(|&x, &y| paar_namen[x].cmp(&paar_namen[y]));
    let paare_aus = paare
        .iter()
        .zip(&paar_werte_alle)
        .map(|(p, m)| {
            (
                (p.a.clone(), p.b.clone()),
                ordnung.iter().map(|&i| m[i]).collect(),
            )
        })
        .collect();
    let paar_namen = ordnung.iter().map(|&i| paar_namen[i].clone()).collect();
    Ok(Export {
        chunk_namen,
        chunks,
        paar_namen,
        paare: paare_aus,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn dokument(datei: &str, texte: &[&str]) -> Dokument {
        let chunks = texte
            .iter()
            .enumerate()
            .map(|(i, t)| Chunk {
                chunk_id: format!("{datei}#{i}"),
                datei: datei.to_owned(),
                index: i as i64,
                text: (*t).to_owned(),
            })
            .collect();
        Dokument {
            datei: datei.to_owned(),
            chunks,
            herkunft: Wert::Abbild(Vec::new()),
            konvertierung: Wert::Abbild(Vec::new()),
        }
    }

    fn paar(a: &str, b: &str, jaccard: f64) -> Paar {
        Paar {
            a: a.to_owned(),
            b: b.to_owned(),
            gruende: BTreeSet::from(["jaccard"]),
            jaccard,
            kosinus: None,
        }
    }

    fn export(docs: &[Dokument], paare: &[Paar], threads: usize) -> Ergebnis<Export> {
        let schalter = Schalter::neu([]).unwrap();
        exportiere(
            docs,
            paare,
            &Konfig {
                wortliste: None,
                bits: None,
                schalter: &schalter,
                threads,
            },
        )
    }

    fn wert(e: &Export, chunk: usize, name: &str) -> Option<f64> {
        let stelle = e.chunk_namen.iter().position(|n| n == name)?;
        e.chunks[chunk].1[stelle]
    }

    const TEXT: &str = "Der Preis beträgt 12 Euro, die Frist 14 Tage.";

    #[test]
    fn ohne_paare_bleibt_das_kurze_schema() {
        let docs = [
            dokument("a.md", &[TEXT]),
            dokument("b.md", &[TEXT, "Zweiter Chunk."]),
        ];
        let e = export(&docs, &[], 1).unwrap();
        assert!(e.chunk_namen.windows(2).all(|w| w[0] < w[1]));
        assert!(e.chunk_namen.contains(&"paar_rang_max".to_owned()));
        assert!(!e.chunk_namen.contains(&"paar_wert_max".to_owned()));
        assert!(e.paare.is_empty());
        assert_eq!(wert(&e, 0, "partner"), Some(0.0));
        assert_eq!(wert(&e, 0, "p_jaccard"), None);
        assert_eq!(e.chunks.len(), 3);
    }

    #[test]
    fn gerichtete_aggregate_tragen_die_negative_null_der_referenz() {
        let docs = [dokument("a.md", &[TEXT]), dokument("b.md", &[TEXT])];
        let e = export(&docs, &[paar("a.md#0", "b.md#0", 0.5)], 1).unwrap();
        // `neuer` ist 0.0; die Gegenrichtung multipliziert mit -1 und behält `-0.0` im Maximum.
        let a = wert(&e, 0, "paar_neuer_max").unwrap();
        let b = wert(&e, 1, "paar_neuer_max").unwrap();
        assert!(a == 0.0 && a.is_sign_positive());
        assert!(b == 0.0 && b.is_sign_negative());
        // Die Summe startet bei 0 und macht aus `-0.0` wieder `0.0`; `p_neuer` wird nicht negiert.
        assert!(wert(&e, 1, "paar_neuer_mittel").unwrap().is_sign_positive());
        assert!(wert(&e, 1, "p_neuer").unwrap().is_sign_positive());
        assert_eq!(wert(&e, 1, "paar_rang_max"), Some(1.0));
        assert_eq!(wert(&e, 0, "p_jaccard"), Some(0.5));
        assert_eq!(e.paare.len(), 1);
    }

    #[test]
    fn partner_sortieren_nach_jaccard_dann_token_dann_id() {
        let docs = [
            dokument("a.md", &[TEXT]),
            dokument("b.md", &[TEXT]),
            dokument("c.md", &["Ein ganz anderer Text ohne Zahlen."]),
        ];
        let paare = [paar("a.md#0", "b.md#0", 0.4), paar("a.md#0", "c.md#0", 0.9)];
        let e = export(&docs, &paare, 1).unwrap();
        assert_eq!(wert(&e, 0, "paar_jaccard_max"), Some(0.9));
        assert_eq!(wert(&e, 0, "paar_jaccard_min"), Some(0.4));
        assert_eq!(wert(&e, 0, "paar_rang_max"), Some(2.0));
        // Bester Partner von a ist c (Jaccard 0.9).
        assert_eq!(wert(&e, 0, "p_jaccard"), Some(0.9));
    }

    #[test]
    fn eingaben_der_referenz_mit_ausnahme_geben_fehler() {
        let docs = [dokument("a.md", &[TEXT]), dokument("b.md", &[TEXT])];
        let gut = paar("a.md#0", "b.md#0", 0.5);
        assert!(export(&docs, std::slice::from_ref(&gut), 1).is_ok());
        assert!(export(&docs, &[paar("b.md#0", "a.md#0", 0.5)], 1).is_err());
        assert!(export(&docs, &[gut.clone(), gut.clone()], 1).is_err());
        assert!(export(&docs, &[paar("a.md#0", "fehlt#0", 0.5)], 1).is_err());
        assert!(export(&docs, &[paar("a.md#0", "b.md#0", f64::NAN)], 1).is_err());
        let doppelt = [dokument("a.md", &[TEXT]), dokument("a.md", &[TEXT])];
        assert!(export(&doppelt, &[], 1).is_err());
    }

    #[test]
    fn vorab_berechnete_aussagen_vergleichen_wie_aenderungen() {
        let texte = [
            "Die Frist beträgt 14 Tage, nicht 30 Tage. Gültig ab Januar 2025.",
            "Die Frist beträgt 21 Tage. Valid until 2030-01-01, only for Berlin.",
            "Der Preis liegt bei 12,50 Euro, am 12.03.2025 geschlossen. INC0012",
            "Kein Zugriff ohne Freigabe. Das Limit ist 3 MB und 5 GB, 7 mal.",
            "Frist 14 Tage Geschäftsjahr 2024 und Q3 2025 gilt nur für Einkauf.",
            "",
            "Text ohne jede Angabe.",
        ];
        for a in texte {
            for b in texte {
                let soll = crate::regeln::aussagen::aenderungen(a, b, false).unwrap();
                let ist = vergleiche(&aussage(a).unwrap(), &aussage(b).unwrap());
                assert_eq!(soll.geaenderte_einheiten.len(), ist.einheiten, "{a} | {b}");
                assert_eq!(soll.daten_anders, ist.daten, "{a} | {b}");
                assert_eq!(soll.negation_anders, ist.negation, "{a} | {b}");
                assert_eq!(soll.geltung_anders, ist.geltung, "{a} | {b}");
                assert_eq!(
                    soll.zahl_ohne_einheit_anders, ist.zahl_ohne_einheit,
                    "{a} | {b}"
                );
            }
        }
    }

    #[test]
    fn mehrere_threads_geben_dieselben_werte() {
        let docs: Vec<Dokument> = (0..8)
            .map(|i| dokument(&format!("d{i}.md"), &[&format!("{TEXT} Nummer {i}."), TEXT]))
            .collect();
        let paare: Vec<Paar> = (0..7)
            .map(|i| {
                paar(
                    &format!("d{i}.md#0"),
                    &format!("d{}.md#1", i + 1),
                    0.1 * (i as f64 + 1.0),
                )
            })
            .collect();
        assert_eq!(
            export(&docs, &paare, 1).unwrap(),
            export(&docs, &paare, 3).unwrap()
        );
    }
}

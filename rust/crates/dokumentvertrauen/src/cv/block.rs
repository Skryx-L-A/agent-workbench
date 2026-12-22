//! Ein Block der festen CV3 im Kern (Paket G, fünfte Stufe): ein Fold und ein Speicher von
//! `v27_cv._messe_speicher`.
//!
//! Der Block nutzt die vorhandenen Fassungen: Referenzmodelle und S1 aus `s1_lauf`, die Regelläufe aus
//! `regeln::lauf`, Duplikatbelege und Entscheidungen aus `verfahren`, Kandidaten aus `paare::v25`, Merkmale aus
//! `merkmale::v25` und die LR-Fits aus `ml`. Die Basis (Regellauf ohne Schalter je Partition) gehört zum Fold
//! und wird für beide Speicher einmal gerechnet (`bereite_fold_vor`, Python: `_basis`).
//!
//! Alle Schritte sind reine Funktionen ihrer Eingaben. Der Block rechnet S1 und die von S1 unabhängigen
//! Merkmale gleichzeitig und danach die Regelläufe und den ersten Fit; das Ergebnis ist für jede Threadzahl
//! gleich. Die Threadzahl ist ausdrücklich (`Optionen::threads`): ein eigener Pool, in dem auch S1 rechnet.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use rayon::prelude::*;

use super::bootstrap::mit_threads;
use super::folds::{
    Datei, Teil, Zeile, Zuordnung, faltung, familien_folds, partition, speicher_teile,
};
use super::s1_lauf::{S1Eingabe, VERSION_MODELLE, baue_modelle, s1};
use crate::merkmale::v25::{Export, Konfig, exportiere};
use crate::ml::daten::Zeilen;
use crate::ml::lr::LrParameter;
use crate::ml::modell::Klassifikator;
use crate::ml::parallel::{Fit, Verfahren};
use crate::ml::{KLASSEN, klasse_index};
use crate::paare::kandidaten::{Bestand, Paar};
use crate::paare::v25::{BUDGET_FAKTOR, PRO_CHUNK, kandidaten_v25};
use crate::regeln::dokument::Dokument;
use crate::regeln::lauf::{Lauf, regellauf};
use crate::regeln::regelwerk::Modelle;
use crate::regeln::schalter::Schalter;
use crate::verfahren::belege::belege;
use crate::verfahren::entscheidung::{
    Ansicht, Wahrscheinlichkeiten, wahrscheinlichkeiten_als_wert, wende_an,
};
use crate::verfahren::v27::{Duplikatbeleg, entscheide, route};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Die Varianten eines Blocks in der Reihenfolge von `v27_cv.NAMEN`.
pub const NAMEN: [&str; 5] = ["basis", "P+S1", "R_safe", "H1_safe", "H2_safe"];
/// Schalter des Produktprofils `P` (`schalter.profil("P")`).
pub const PROFIL_P: [&str; 3] = ["K1", "K2", "A2"];
/// Die beiden Hybridvarianten und ihre Routingart im Modellexport.
const HYBRIDE: [(&str, &str); 2] = [("H1_safe", "primaer_fit"), ("H2_safe", "r_aktiv")];

/// Eingaben aller Blöcke: Dokumente, Gold und Zuordnung der Datei zum Speicher.
pub struct Daten<'a> {
    pub dokumente: &'a [Dokument],
    pub zeilen: &'a [Zeile],
    pub zuordnung: &'a Zuordnung,
    /// Dieselbe Zuordnung als Wertemodell (die Regelläufe tragen den Speicher in jedes Urteil).
    pub zuordnung_wert: &'a BTreeMap<String, Wert>,
    pub seed: i64,
}

/// Einstellungen eines Blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Optionen {
    pub modell_export: bool,
    pub score_export: bool,
    /// Eigener Pool mit dieser Größe; `None` nutzt den globalen rayon-Pool.
    pub threads: Option<usize>,
}

/// Ein Regelurteil: das Dict im Wertemodell und die Schlüssel, die Routing und Guards lesen.
struct Eintrag {
    chunk_id: String,
    wert: Wert,
    ansicht: Ansicht,
}

/// Die Urteile einer Partition in der Reihenfolge von `regellauf` (nach Chunk-ID sortiert).
struct Urteile {
    eintraege: Vec<Eintrag>,
    index: HashMap<String, usize>,
}

impl Urteile {
    fn neu(eintraege: Vec<Eintrag>) -> Self {
        let index = eintraege
            .iter()
            .enumerate()
            .map(|(i, e)| (e.chunk_id.clone(), i))
            .collect();
        Self { eintraege, index }
    }

    /// Die Dicts der Urteile (über `Lauf::als_wert`, damit Schlüssel und Reihenfolge die der Aufnahme sind).
    fn aus_lauf(lauf: Lauf) -> Ergebnis<(Self, Vec<Paar>)> {
        let Lauf { urteile, paare } = lauf;
        let abbild = Lauf {
            urteile,
            paare: Vec::new(),
        }
        .als_wert();
        let Wert::Abbild(felder) = abbild else {
            return Err(Fehler::neu("Regellauf: Abbild erwartet"));
        };
        let Some((_, Wert::Abbild(je_chunk))) = felder.into_iter().next() else {
            return Err(Fehler::neu("Regellauf: urteile erwartet"));
        };
        let mut eintraege = Vec::with_capacity(je_chunk.len());
        for (id, wert) in je_chunk {
            let Wert::Text(chunk_id) = id else {
                return Err(Fehler::neu("Regellauf: Chunk-ID muss Text sein"));
            };
            let ansicht = Ansicht::aus_wert(&wert)?;
            eintraege.push(Eintrag {
                chunk_id,
                wert,
                ansicht,
            });
        }
        Ok((Self::neu(eintraege), paare))
    }

    fn hole(&self, chunk_id: &str) -> Ergebnis<&Eintrag> {
        self.index
            .get(chunk_id)
            .map(|&i| &self.eintraege[i])
            .ok_or_else(|| Fehler::neu(format!("KeyError: {chunk_id}")))
    }
}

/// Basis einer Partition: der Regellauf ohne Schalter und seine Kandidatenpaare (`alt.regellauf(ds, zuordnung)`).
struct Teilbasis {
    urteile: Urteile,
    paare: Vec<Paar>,
}

/// Partition und Basis eines Folds; sie gelten für beide Speicher.
pub struct Fold {
    teile: [Teil; 3],
    docs: [Vec<Dokument>; 3],
    basis: [Teilbasis; 3],
}

impl Fold {
    /// Positionen der Testzeilen (`partition["test"]`) in `Daten::zeilen`.
    pub fn test_zeilen(&self) -> &[usize] {
        &self.teile[2].zeilen
    }
}

/// `v27_cv._partition` und `_basis` für einen Fold.
pub fn bereite_fold_vor(daten: &Daten<'_>, fold: i64, threads: Option<usize>) -> Ergebnis<Fold> {
    let bestand: Vec<Datei> = daten.dokumente.iter().map(Datei::aus_dokument).collect();
    let folds = faltung(&familien_folds(daten.zeilen, &bestand, daten.seed)?);
    let teile = partition(fold, &folds, daten.zeilen, &bestand)?;
    let docs: [Vec<Dokument>; 3] = std::array::from_fn(|p| {
        teile[p]
            .dokumente
            .iter()
            .map(|&i| daten.dokumente[i].clone())
            .collect()
    });
    let ohne = Schalter::neu([])?;
    let teilbasen = mit_threads(threads, || {
        docs.par_iter()
            .map(|ds| {
                let lauf = regellauf(ds, daten.zuordnung_wert, &ohne, &Modelle::default())?;
                let (urteile, paare) = Urteile::aus_lauf(lauf)?;
                Ok(Teilbasis { urteile, paare })
            })
            .collect::<Vec<Ergebnis<Teilbasis>>>()
    })?;
    let basis = teilbasen
        .into_iter()
        .collect::<Ergebnis<Vec<_>>>()?
        .try_into()
        .map_err(|_| Fehler::neu("Partition: drei Teile erwartet"))?;
    Ok(Fold { teile, docs, basis })
}

/// Merkmale je Chunk einer Partition: die Spalten von `exportiere` und die Spalten `regel_basis_*`.
struct Merkmale {
    namen: Vec<String>,
    spalte: HashMap<String, usize>,
    index: HashMap<String, usize>,
    zeilen: Vec<Vec<Option<f64>>>,
}

fn text_von<'a>(wert: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    wert.feld(name)
        .and_then(Wert::als_text)
        .ok_or_else(|| Fehler::neu(format!("Urteil: Text {name} fehlt")))
}

fn wahrheitswert(b: bool) -> f64 {
    f64::from(u8::from(b))
}

/// `alt._export`: `exportiere` plus die Spalten `regel_basis_<klasse>`, `regel_basis_mensch` und
/// `regel_basis_konfidenz` aus der Basis der Partition.
fn merkmale(
    docs: &[Dokument],
    kandidaten: &[Paar],
    modelle: &Modelle<'_>,
    basis: &Urteile,
    ohne_schalter: &Schalter,
) -> Ergebnis<Merkmale> {
    let bits = |text: &str| modelle.ngramm.and_then(|m| m.ngramm.bits_je_zeichen(text));
    let konfig = Konfig {
        wortliste: modelle.wortliste,
        bits: modelle
            .ngramm
            .map(|_| &bits as &(dyn Fn(&str) -> Option<f64> + Sync)),
        schalter: ohne_schalter,
        // Die Pool-Größe bestimmt der Block; ein eigener Pool im Export würde sie überbuchen.
        threads: 1,
    };
    let Export {
        chunk_namen,
        chunks,
        ..
    } = exportiere(docs, kandidaten, &konfig)?;
    let mut namen = chunk_namen;
    namen.extend(KLASSEN.iter().map(|k| format!("regel_basis_{k}")));
    namen.push("regel_basis_mensch".to_owned());
    namen.push("regel_basis_konfidenz".to_owned());
    let spalte: HashMap<String, usize> = namen
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i))
        .collect();
    if spalte.len() != namen.len() {
        return Err(Fehler::neu("Merkmalsname kollidiert mit einer Basisspalte"));
    }
    let mut index = HashMap::with_capacity(chunks.len());
    let mut zeilen = Vec::with_capacity(chunks.len());
    for (chunk_id, mut werte) in chunks {
        let b = &basis.hole(&chunk_id)?.wert;
        let klasse = text_von(b, "klasse")?;
        werte.extend(KLASSEN.iter().map(|k| Some(wahrheitswert(klasse == *k))));
        werte.push(Some(wahrheitswert(text_von(b, "aktion")? == "mensch")));
        let konfidenz = match b.feld("konfidenz") {
            Some(Wert::Float(x)) => *x,
            _ => return Err(Fehler::neu("Urteil: Float konfidenz fehlt")),
        };
        werte.push(Some(konfidenz));
        debug_assert_eq!(werte.len(), namen.len());
        index.insert(chunk_id, zeilen.len());
        zeilen.push(werte);
    }
    Ok(Merkmale {
        namen,
        spalte,
        index,
        zeilen,
    })
}

impl Merkmale {
    fn zeile(&self, chunk_id: &str) -> Ergebnis<&[Option<f64>]> {
        self.index
            .get(chunk_id)
            .map(|&i| self.zeilen[i].as_slice())
            .ok_or_else(|| Fehler::neu(format!("KeyError: {chunk_id}")))
    }
}

/// Kandidaten und Merkmale aller drei Partitionen (`v25_kandidaten.kandidaten`, `alt._export`).
struct Vorbereitet {
    kandidaten: Vec<Vec<Paar>>,
    merkmale: Vec<Merkmale>,
}

fn kandidaten_und_merkmale(fold: &Fold, modelle: &Modelle<'_>) -> Ergebnis<Vorbereitet> {
    let ohne = Schalter::neu([])?;
    let je_teil = (0..3)
        .into_par_iter()
        .map(|p| {
            let (bestand, _) = Bestand::sortiert(&fold.docs[p])?;
            let basis = fold.basis[p].paare.clone();
            let kand = kandidaten_v25(&bestand, basis, PRO_CHUNK, BUDGET_FAKTOR)?;
            let merk = merkmale(&fold.docs[p], &kand, modelle, &fold.basis[p].urteile, &ohne)?;
            Ok((kand, merk))
        })
        .collect::<Vec<Ergebnis<(Vec<Paar>, Merkmale)>>>();
    let (mut kand_je, mut merk_je) = (Vec::with_capacity(3), Vec::with_capacity(3));
    for e in je_teil {
        let (k, m) = e?;
        kand_je.push(k);
        merk_je.push(m);
    }
    Ok(Vorbereitet {
        kandidaten: kand_je,
        merkmale: merk_je,
    })
}

/// R_safe einer Partition (`v27_cv.regel_safe`): Regellauf mit `P`, `S1` und `D27`, danach die Guards mit dem
/// Duplikatbeleg des korrigierten D27-Vertrags.
struct RSafe {
    urteile: Urteile,
    paare: Vec<Paar>,
    belege: HashMap<String, Duplikatbeleg>,
}

fn r_safe(
    docs: &[Dokument],
    basis: &Urteile,
    daten: &Daten<'_>,
    modelle: &Modelle<'_>,
    schalter: &Schalter,
) -> Ergebnis<RSafe> {
    let lauf = regellauf(docs, daten.zuordnung_wert, schalter, modelle)?;
    let (regel, paare) = Urteile::aus_lauf(lauf)?;
    let belege: HashMap<String, Duplikatbeleg> = belege(docs, &Schalter::neu(["D27"])?)?
        .into_iter()
        .map(|b| (b.chunk_id.clone(), b))
        .collect();
    let mut eintraege = Vec::with_capacity(regel.eintraege.len());
    for e in &regel.eintraege {
        let b = basis.hole(&e.chunk_id)?;
        let aenderungen = entscheide(&b.ansicht, &e.ansicht, None, belege.get(&e.chunk_id), false)?;
        let wert = wende_an(&e.wert, &aenderungen)?;
        let ansicht = Ansicht::aus_wert(&wert)?;
        eintraege.push(Eintrag {
            chunk_id: e.chunk_id.clone(),
            wert,
            ansicht,
        });
    }
    Ok(RSafe {
        urteile: Urteile::neu(eintraege),
        paare,
        belege,
    })
}

/// Die Urteile des Regellaufs `P+S1` auf der Testpartition (`alt.regellauf(test, ..., P + (S1,), ...)[0]`).
fn p_s1(
    docs: &[Dokument],
    daten: &Daten<'_>,
    modelle: &Modelle<'_>,
    schalter: &Schalter,
) -> Ergebnis<Urteile> {
    Ok(Urteile::aus_lauf(regellauf(docs, daten.zuordnung_wert, schalter, modelle)?)?.0)
}

/// Die Merkmalszeilen eines Fits: alle Zeilen des Fit-Teils im Speicher, die Auswahl wählt je Variante.
fn fit_zeilen(merk: &Merkmale, zeilen: &[&Zeile]) -> Ergebnis<Arc<Zeilen>> {
    let mut aus = Zeilen::neu();
    for z in zeilen {
        let werte = merk.zeile(&z.chunk_id)?;
        aus.fuege(
            merk.namen
                .iter()
                .zip(werte)
                .filter_map(|(n, w)| w.map(|w| (n.as_str(), w))),
        )?;
    }
    Ok(Arc::new(aus))
}

/// Ein trainiertes Modell der Variante und die Zeilen, auf denen es lernte.
struct Hybrid {
    name: &'static str,
    routing: &'static str,
    /// Positionen der Fit-Zeilen in den Speicherzeilen des Fit-Teils.
    auswahl: Vec<usize>,
    modell: Option<Klassifikator>,
}

fn trainiere(
    zeilen: &Arc<Zeilen>,
    zeilen_fit: &[&Zeile],
    auswahl: &[usize],
) -> Ergebnis<Option<Klassifikator>> {
    if auswahl.is_empty() {
        return Ok(None);
    }
    let labels = auswahl
        .iter()
        .map(|&i| {
            klasse_index(&zeilen_fit[i].klasse).ok_or_else(|| Fehler::neu("unbekannte Klasse"))
        })
        .collect::<Ergebnis<Vec<_>>>()?;
    let fit = Fit {
        zeilen: Arc::clone(zeilen),
        auswahl: Some(auswahl.to_vec()),
        labels,
        verfahren: Verfahren::Lr(LrParameter::default()),
    };
    fit.trainiere().map(Some)
}

/// `v25_ml.wahrscheinlichkeiten(modell, zeile)` als `{klasse: p}` in der Reihenfolge von `KLASSEN`.
fn wahrscheinlichkeiten(
    modell: &Klassifikator,
    merk: &Merkmale,
    chunk_id: &str,
) -> Ergebnis<Wahrscheinlichkeiten> {
    let werte = merk.zeile(chunk_id)?;
    let p = modell.wahrscheinlichkeiten(|name| {
        let wert = merk.spalte.get(name).and_then(|&i| werte[i]).unwrap_or(0.0);
        if wert.is_finite() {
            Ok(wert)
        } else {
            Err(Fehler::neu("nicht endlicher Zahlenwert"))
        }
    })?;
    Ok(KLASSEN
        .iter()
        .zip(p)
        .map(|(k, x)| ((*k).to_owned(), x))
        .collect())
}

/// Ergebnis eines Blocks: die Vorhersagen je Variante und Chunk der Testzeilen, die Kandidatenpaare je Variante,
/// die Modellexporte der Hybride und die Wahrscheinlichkeiten ihrer gerouteten Testzeilen.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub vorhersagen: Vec<(&'static str, Vec<(String, Wert)>)>,
    pub paare: Vec<(&'static str, Vec<Paar>)>,
    /// Leer ohne `modell_export`.
    pub modelle: Vec<(&'static str, Wert)>,
    /// Leer ohne `score_export`.
    pub scores: Vec<(&'static str, Vec<(String, Wahrscheinlichkeiten)>)>,
}

fn text(s: &str) -> Wert {
    Wert::Text(s.to_owned())
}

impl Block {
    /// `{"vorhersagen": ..., "paare": ..., "modelle": ..., "scores": ...}` im Wertemodell des Prüfstands.
    pub fn als_wert(&self) -> Wert {
        let je_variante = |liste: &[(&str, Wert)]| {
            Wert::Abbild(liste.iter().map(|(n, w)| (text(n), w.clone())).collect())
        };
        let vorhersagen: Vec<(&str, Wert)> = self
            .vorhersagen
            .iter()
            .map(|(n, v)| {
                let je_chunk = v.iter().map(|(id, w)| (text(id), w.clone())).collect();
                (*n, Wert::Abbild(je_chunk))
            })
            .collect();
        let paare: Vec<(&str, Wert)> = self
            .paare
            .iter()
            .map(|(n, ps)| (*n, Wert::Liste(ps.iter().map(Paar::als_wert).collect())))
            .collect();
        let scores: Vec<(&str, Wert)> = self
            .scores
            .iter()
            .map(|(n, s)| {
                let je_chunk = s
                    .iter()
                    .map(|(id, w)| (text(id), wahrscheinlichkeiten_als_wert(w)))
                    .collect();
                (*n, Wert::Abbild(je_chunk))
            })
            .collect();
        Wert::abbild([
            ("vorhersagen", je_variante(&vorhersagen)),
            ("paare", je_variante(&paare)),
            ("modelle", je_variante(&self.modelle)),
            ("scores", je_variante(&scores)),
        ])
    }
}

/// `v27_cv._messe_speicher(speicher, ...)` für einen Fold und einen Speicher.
///
/// Fehler (`Err`) heißen: Python würde eine Ausnahme werfen oder die Eingabe liegt außerhalb dessen, was die
/// Nachbildung abdeckt.
pub fn block(daten: &Daten<'_>, fold: &Fold, speicher: &str, opt: &Optionen) -> Ergebnis<Block> {
    let je_speicher = speicher_teile(daten.zeilen, &fold.teile, daten.zuordnung, speicher)?;
    mit_threads(opt.threads, || rechne(daten, fold, &je_speicher, opt))?
}

fn rechne(
    daten: &Daten<'_>,
    fold: &Fold,
    rows: &[Vec<usize>; 3],
    opt: &Optionen,
) -> Ergebnis<Block> {
    let zeilen_von =
        |teil: usize| -> Vec<&Zeile> { rows[teil].iter().map(|&i| &daten.zeilen[i]).collect() };
    let (fit, kal, test) = (zeilen_von(0), zeilen_von(1), zeilen_von(2));

    // Referenzmodelle aus den `ok`-Zeilen des Fit-Teils (`alt._modelle`).
    let ok_ids: HashSet<&str> = fit
        .iter()
        .filter(|z| z.klasse == "ok")
        .map(|z| z.chunk_id.as_str())
        .collect();
    let fit_docs: Vec<&Dokument> = fold.docs[0].iter().collect();
    let (wortliste, ngramm) = baue_modelle(&fit_docs, &ok_ids)?;
    let modelle = Modelle {
        wortliste: Some(&wortliste),
        ngramm: Some(&ngramm),
    };

    // S1 auf der Kalibrierungspartition; die Merkmale brauchen S1 nicht und rechnen gleichzeitig.
    let primaer_kal: Vec<(&str, &str)> = kal
        .iter()
        .filter(|z| z.rolle == "primaer")
        .map(|z| (z.chunk_id.as_str(), z.klasse.as_str()))
        .collect();
    let eingabe = S1Eingabe {
        dokumente: &fold.docs[1],
        primaer: &primaer_kal,
        zuordnung: daten.zuordnung_wert,
        modelle: &modelle,
        profil: &PROFIL_P,
    };
    let (s1_ergebnis, vorbereitet) = rayon::join(
        || s1(&eingabe, None),
        || kandidaten_und_merkmale(fold, &modelle),
    );
    let (s1_ergebnis, vorbereitet) = (s1_ergebnis?, vorbereitet?);
    let datei = &s1_ergebnis.datei;

    // R_safe je Partition, `P+S1` auf dem Test und der Fit der Variante `H1_safe`.
    let schwellen: BTreeMap<String, f64> = datei
        .werte
        .iter()
        .map(|(n, z)| (n.clone(), z.als_f64()))
        .collect();
    let schalter_r = Schalter::neu(PROFIL_P.iter().copied().chain(["S1", "D27"]))?
        .mit_schwellen(schwellen.clone());
    let schalter_ps1 =
        Schalter::neu(PROFIL_P.iter().copied().chain(["S1"]))?.mit_schwellen(schwellen);
    let rs = |p: usize| {
        r_safe(
            &fold.docs[p],
            &fold.basis[p].urteile,
            daten,
            &modelle,
            &schalter_r,
        )
    };
    let zeilen_h = fit_zeilen(&vorbereitet.merkmale[0], &fit)?;
    let primaer_fit: Vec<usize> = fit
        .iter()
        .enumerate()
        .filter(|(_, z)| z.rolle == "primaer")
        .map(|(i, _)| i)
        .collect();
    let (regeln, h1) = rayon::join(
        || {
            let ((r_fit, r_kal), (r_test, ps1)) = rayon::join(
                || rayon::join(|| rs(0), || rs(1)),
                || {
                    rayon::join(
                        || rs(2),
                        || p_s1(&fold.docs[2], daten, &modelle, &schalter_ps1),
                    )
                },
            );
            Ok::<_, Fehler>((r_fit?, r_kal?, r_test?, ps1?))
        },
        || trainiere(&zeilen_h, &fit, &primaer_fit),
    );
    let (r_fit, _r_kal, r_test, ps1) = regeln?;
    let h1 = h1?;

    // `H2_safe` lernt auf den Zeilen, die `route(R_safe)` erfüllen.
    let mut geroutet = Vec::new();
    for (i, z) in fit.iter().enumerate() {
        if route(&r_fit.urteile.hole(&z.chunk_id)?.ansicht)? {
            geroutet.push(i);
        }
    }
    let h2 = trainiere(&zeilen_h, &fit, &geroutet)?;
    let hybride = [
        Hybrid {
            name: HYBRIDE[0].0,
            routing: HYBRIDE[0].1,
            auswahl: primaer_fit,
            modell: h1,
        },
        Hybrid {
            name: HYBRIDE[1].0,
            routing: HYBRIDE[1].1,
            auswahl: geroutet,
            modell: h2,
        },
    ];

    // Wahrscheinlichkeiten der gerouteten Testzeilen und die Hybridentscheidung (`entscheide(hybrid=True)`).
    let basis_test = &fold.basis[2].urteile;
    let merk_test = &vorbereitet.merkmale[2];
    let mut vorhersagen: Vec<(&'static str, Vec<(String, Wert)>)> = Vec::new();
    let aus_urteilen = |u: &Urteile| -> Ergebnis<Vec<(String, Wert)>> {
        test.iter()
            .map(|z| Ok((z.chunk_id.clone(), u.hole(&z.chunk_id)?.wert.clone())))
            .collect()
    };
    vorhersagen.push((NAMEN[0], aus_urteilen(basis_test)?));
    vorhersagen.push((NAMEN[1], aus_urteilen(&ps1)?));
    vorhersagen.push((NAMEN[2], aus_urteilen(&r_test.urteile)?));
    let mut scores = Vec::new();
    for h in &hybride {
        let mut probs: Vec<(String, Wahrscheinlichkeiten)> = Vec::new();
        if let Some(modell) = &h.modell {
            for z in &test {
                if route(&r_test.urteile.hole(&z.chunk_id)?.ansicht)? {
                    let p = wahrscheinlichkeiten(modell, merk_test, &z.chunk_id)?;
                    probs.push((z.chunk_id.clone(), p));
                }
            }
        }
        let je_chunk: HashMap<&str, &Wahrscheinlichkeiten> =
            probs.iter().map(|(id, p)| (id.as_str(), p)).collect();
        let mut entscheidungen = Vec::with_capacity(test.len());
        for z in &test {
            let id = z.chunk_id.as_str();
            let (b, r) = (basis_test.hole(id)?, r_test.urteile.hole(id)?);
            let aenderungen = entscheide(
                &b.ansicht,
                &r.ansicht,
                je_chunk.get(id).copied(),
                r_test.belege.get(id),
                true,
            )?;
            entscheidungen.push((z.chunk_id.clone(), wende_an(&r.wert, &aenderungen)?));
        }
        vorhersagen.push((h.name, entscheidungen));
        scores.push((h.name, probs));
    }

    // Kandidatenpaare je Variante: Basis und `P+S1` teilen die Basispaare der Testpartition.
    let [_, _, kand_test] = <[Vec<Paar>; 3]>::try_from(vorbereitet.kandidaten)
        .map_err(|_| Fehler::neu("Kandidaten: drei Teile erwartet"))?;
    let basis_paare = fold.basis[2].paare.clone();
    let paare = vec![
        (NAMEN[0], basis_paare.clone()),
        (NAMEN[1], basis_paare),
        (NAMEN[2], r_test.paare),
        (NAMEN[3], kand_test.clone()),
        (NAMEN[4], kand_test),
    ];

    let modelle_export = if opt.modell_export {
        let referenzen = Wert::abbild([
            ("K1_wortliste", wortliste.als_wert(VERSION_MODELLE)?),
            ("K2_ngramm", ngramm.als_wert()),
        ]);
        let ids = |z: &[&Zeile]| Wert::Liste(z.iter().map(|z| text(&z.chunk_id)).collect());
        let familien = |z: &[&Zeile]| -> Wert {
            let sortiert: BTreeSet<&str> = z.iter().map(|z| z.gruppe.as_str()).collect();
            Wert::Liste(sortiert.into_iter().map(text).collect())
        };
        let kal_familien = familien(&kal);
        hybride
            .iter()
            .map(|h| {
                let gewaehlt: Vec<&Zeile> = h.auswahl.iter().map(|&i| fit[i]).collect();
                let klassifikator = h
                    .modell
                    .as_ref()
                    .map_or(Wert::Null, Klassifikator::als_wert);
                let wert = Wert::abbild([
                    ("klassifikator", klassifikator),
                    ("s1", datei.als_wert()),
                    ("referenzen", referenzen.clone()),
                    ("fit_familien", familien(&gewaehlt)),
                    ("kalibrierungs_familien", kal_familien.clone()),
                    ("fit_zeilen", ids(&gewaehlt)),
                    ("routing", text(h.routing)),
                ]);
                (h.name, wert)
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(Block {
        vorhersagen,
        paare,
        modelle: modelle_export,
        scores: if opt.score_export { scores } else { Vec::new() },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cv::folds::SEED;

    fn text(t: &str) -> Wert {
        Wert::Text(t.to_owned())
    }

    fn dokument(datei: &str, inhalt: &str, schlecht: bool) -> Dokument {
        let chunk = Wert::abbild([
            ("chunk_id", text(&format!("{datei}#0"))),
            ("datei", text(datei)),
            ("index", Wert::Int(0)),
            ("text", text(inhalt)),
        ]);
        let herkunft = Wert::abbild([("system", text("wiki")), ("quelle_id", text("q"))]);
        let guete = if schlecht { text("POOR") } else { Wert::Null };
        let konvertierung = Wert::abbild([("guete", guete)]);
        let sidecar = Wert::abbild([("herkunft", herkunft), ("konvertierung", konvertierung)]);
        let wert = Wert::abbild([
            ("datei", text(datei)),
            ("chunks", Wert::Liste(vec![chunk])),
            ("sidecar", sidecar),
        ]);
        Dokument::aus_wert(&wert).unwrap()
    }

    /// Zehn Familien mal zwei Speicher mal zwei Dokumente (wie die synthetische CV in den Python-Tests).
    struct Probe {
        dokumente: Vec<Dokument>,
        zeilen: Vec<Zeile>,
        zuordnung: Zuordnung,
        zuordnung_wert: BTreeMap<String, Wert>,
    }

    fn probe() -> Probe {
        let (mut dokumente, mut zeilen) = (Vec::new(), Vec::new());
        let (mut zuordnung, mut zuordnung_wert) = (Zuordnung::new(), BTreeMap::new());
        for g in 0..10 {
            for sp in ["rag", "vault"] {
                for (i, klasse) in [
                    "ok",
                    if g % 2 == 1 {
                        "konflikt"
                    } else {
                        "konvertierung_schlecht"
                    },
                ]
                .into_iter()
                .enumerate()
                {
                    let datei = format!("{sp}-{g}-{i}.md");
                    let inhalt = format!(
                        "Bereich {sp} Thema{g:03}x: Frist dauert {} Tage. Der Ablauf wird regelmaessig \
                         kontrolliert und vollstaendig im Protokoll dokumentiert.",
                        10 + g + i
                    );
                    dokumente.push(dokument(
                        &datei,
                        &inhalt,
                        klasse == "konvertierung_schlecht",
                    ));
                    zuordnung.insert(datei.clone(), sp.to_owned());
                    zuordnung_wert.insert(datei.clone(), text(sp));
                    zeilen.push(Zeile {
                        chunk_id: format!("{datei}#0"),
                        gruppe: format!("g{g}"),
                        klasse: klasse.to_owned(),
                        rolle: "primaer".to_owned(),
                        split: ["kalibrierung", "dev", "test"][g % 3].to_owned(),
                        ..Zeile::default()
                    });
                }
            }
        }
        Probe {
            dokumente,
            zeilen,
            zuordnung,
            zuordnung_wert,
        }
    }

    fn daten(p: &Probe) -> Daten<'_> {
        Daten {
            dokumente: &p.dokumente,
            zeilen: &p.zeilen,
            zuordnung: &p.zuordnung,
            zuordnung_wert: &p.zuordnung_wert,
            seed: SEED,
        }
    }

    fn lauf(
        p: &Probe,
        fold: i64,
        speicher: &str,
        threads: Option<usize>,
        export: bool,
    ) -> Ergebnis<Block> {
        let d = daten(p);
        let f = bereite_fold_vor(&d, fold, threads)?;
        block(
            &d,
            &f,
            speicher,
            &Optionen {
                modell_export: export,
                score_export: export,
                threads,
            },
        )
    }

    #[test]
    fn block_hat_alle_varianten_und_ist_fuer_jede_threadzahl_gleich() {
        let p = probe();
        for (fold, speicher) in [(0, "rag"), (3, "vault")] {
            let eins = lauf(&p, fold, speicher, Some(1), true).unwrap();
            let namen: Vec<&str> = eins.vorhersagen.iter().map(|(n, _)| *n).collect();
            assert_eq!(namen, NAMEN);
            assert!(eins.vorhersagen.iter().all(|(_, v)| v.len() == 4));
            assert_eq!(eins.paare.len(), 5);
            let namen: Vec<&str> = eins.modelle.iter().map(|(n, _)| *n).collect();
            assert_eq!(namen, ["H1_safe", "H2_safe"]);
            assert_eq!(eins.scores.len(), 2);
            for threads in [Some(2), Some(5), None] {
                assert_eq!(
                    lauf(&p, fold, speicher, threads, true).unwrap(),
                    eins,
                    "{threads:?}"
                );
            }
        }
    }

    #[test]
    fn ohne_export_bleiben_modelle_und_scores_leer() {
        let p = probe();
        let aus = lauf(&p, 1, "rag", Some(2), false).unwrap();
        assert!(aus.modelle.is_empty() && aus.scores.is_empty());
        let mit = lauf(&p, 1, "rag", Some(2), true).unwrap();
        assert_eq!(aus.vorhersagen, mit.vorhersagen);
        assert_eq!(aus.paare, mit.paare);
    }

    #[test]
    fn modellexport_nennt_routing_familien_und_fit_zeilen() {
        let p = probe();
        let aus = lauf(&p, 2, "vault", Some(2), true).unwrap();
        let (_, h1) = &aus.modelle[0];
        assert_eq!(h1.feld("routing"), Some(&text("primaer_fit")));
        let Some(Wert::Liste(zeilen)) = h1.feld("fit_zeilen") else {
            panic!("fit_zeilen fehlt")
        };
        assert!(!zeilen.is_empty());
        let Some(Wert::Liste(familien)) = h1.feld("fit_familien") else {
            panic!("fit_familien fehlt")
        };
        let namen: Vec<&str> = familien.iter().filter_map(Wert::als_text).collect();
        assert!(namen.windows(2).all(|w| w[0] < w[1]));
        assert!(matches!(h1.feld("klassifikator"), Some(Wert::Abbild(_))));
        let (_, h2) = &aus.modelle[1];
        assert_eq!(h2.feld("routing"), Some(&text("r_aktiv")));
    }

    #[test]
    fn fehlender_speicher_und_fehlende_zuordnung_lehnt_der_block_ab() {
        let p = probe();
        let d = daten(&p);
        let f = bereite_fold_vor(&d, 0, Some(1)).unwrap();
        let opt = Optionen {
            modell_export: true,
            score_export: true,
            threads: Some(1),
        };
        assert!(block(&d, &f, "unbekannt", &opt).is_err());
        let ohne = Zuordnung::new();
        let d2 = Daten {
            zuordnung: &ohne,
            ..daten(&p)
        };
        assert!(block(&d2, &f, "rag", &opt).is_err());
    }
}

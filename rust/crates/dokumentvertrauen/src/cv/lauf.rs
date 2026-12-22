//! Der ganze CV3-Lauf im Kern (Paket G, sechste Stufe): `v27_cv.messe` über alle Folds und beide Speicher mit
//! Out-of-Fold-Vorhersagen, Kennzahlen je Variante, Familien-Bootstrap, Auswahl, Quellenkonfusion und dem
//! geschützten Export. Dazu die privaten Ausgaben, die der Prüfstand mit aufnimmt: die Modelle der Hybride, die
//! Scores und die OOF-Datei (`oof-privat.json`).
//!
//! Der Lauf setzt die vorhandenen Fassungen zusammen: Partition und Basis je Fold (`block::bereite_fold_vor`),
//! die zehn Fold-Speicher-Blöcke (`block::block`), die Kennzahlen und Aggregationen (`kennzahlen`) und den
//! Bootstrap (`bootstrap`). Die Blöcke sind unabhängig voneinander; sie laufen auf höchstens so vielen
//! Betriebssystem-Threads, wie das Threadbudget Blöcke zulässt, und jeder Block rechnet in einem eigenen Pool mit
//! dem Rest des Budgets. Die Ergebnisse werden unabhängig von der Fertigstellung in der Reihenfolge Fold, `rag`,
//! `vault` zusammengesetzt; damit ist die Ausgabe für jede Threadzahl gleich.
//!
//! Fehler (`Err`) heißen wie in den anderen Stufen: Python würde eine Ausnahme werfen oder die Eingabe liegt
//! außerhalb dessen, was die Nachbildung abdeckt.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::block::{Block, Daten, Fold, NAMEN, Optionen, bereite_fold_vor, block};
use super::bootstrap::{Auftrag, Vorhersage, Vorhersagen, familien_vergleiche_viele};
use super::datei_von;
use super::folds::{BOOTSTRAP_SEED, Datei, FOLDS, SEED, Zeile, familien_folds};
use super::kennzahlen::Varianten;
use super::kennzahlen::aggregat::{REFERENZEN, SPEICHER, auswahl, erlaubt, pfad, schuetze};
use super::kennzahlen::pruefen::{SCHEMA, ZEILEN_SCHEMA, export_pruefen};
use super::kennzahlen::sicherheit::kennzahlen;
use super::kennzahlen::v26::{klassenaktionen, quellenkonfusion};
use super::kennzahlen::v27::{ansichten, dokument_sicherheit, fehlerarten};
use crate::paare::kandidaten::Paar;
use crate::python::gleitkomma::summe;
use crate::verfahren::entscheidung::wahrscheinlichkeiten_als_wert;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Die beiden Speicher eines Folds in der Reihenfolge von `v27_cv._serial`.
const BLOCK_SPEICHER: [&str; 2] = ["rag", "vault"];
/// Anzahl der Fold-Speicher-Blöcke.
const BLOECKE: usize = FOLDS * BLOCK_SPEICHER.len();

/// Die Ausgabe des Laufs, wie sie der Prüfstand aufnimmt (`Python.cv3_lauf`): der geschützte Export, die
/// OOF-Datei, die Modelldateien (Name der Datei zu Inhalt) und die Scores je Fold und Speicher.
#[derive(Debug, Clone, PartialEq)]
pub struct Lauf {
    pub export: Wert,
    pub oof: Wert,
    pub modelle: Wert,
    pub scores: Wert,
}

impl Lauf {
    pub fn als_wert(&self) -> Wert {
        Wert::abbild([
            ("export", self.export.clone()),
            ("oof", self.oof.clone()),
            ("modelle", self.modelle.clone()),
            ("scores", self.scores.clone()),
        ])
    }
}

fn text(s: &str) -> Wert {
    Wert::Text(s.to_owned())
}

fn ganz(n: usize) -> Wert {
    Wert::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

fn finde<'a, T>(liste: &'a [(&'static str, T)], name: &str) -> Ergebnis<&'a T> {
    liste
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, w)| w)
        .ok_or_else(|| Fehler::neu(format!("KeyError: Variante {name}")))
}

/// Führt `f(0..anzahl)` auf höchstens `arbeiter` Betriebssystem-Threads aus; die Ergebnisse stehen in der
/// Reihenfolge der Aufgaben, egal wann sie fertig werden. Nach dem ersten Fehler beginnt keine neue Aufgabe.
fn verteile<T: Send>(
    anzahl: usize,
    arbeiter: usize,
    f: impl Fn(usize) -> Ergebnis<T> + Sync,
) -> Ergebnis<Vec<T>> {
    let naechste = AtomicUsize::new(0);
    let fehlgeschlagen = AtomicBool::new(false);
    let ergebnisse: Mutex<Vec<Option<Ergebnis<T>>>> =
        Mutex::new((0..anzahl).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..arbeiter.clamp(1, anzahl.max(1)) {
            s.spawn(|| {
                loop {
                    let i = naechste.fetch_add(1, Ordering::SeqCst);
                    if i >= anzahl || fehlgeschlagen.load(Ordering::SeqCst) {
                        break;
                    }
                    let r = f(i);
                    if r.is_err() {
                        fehlgeschlagen.store(true, Ordering::SeqCst);
                    }
                    if let Ok(mut aus) = ergebnisse.lock() {
                        aus[i] = Some(r);
                    }
                }
            });
        }
    });
    let alle = ergebnisse
        .into_inner()
        .map_err(|_| Fehler::neu("Arbeiter abgebrochen"))?;
    let mut aus = Vec::with_capacity(anzahl);
    for r in alle {
        match r {
            Some(r) => aus.push(r?),
            None => return Err(Fehler::neu("Aufgabe nicht gerechnet")),
        }
    }
    Ok(aus)
}

/// Der Inhalt einer von Python geschriebenen und wieder gelesenen JSON-Datei (`json.dump(..., sort_keys=True,
/// allow_nan=False)` und `json.loads`): Schlüssel sortiert und als Text, Tupel als Listen. Mengen, Bytes und
/// Werte außerhalb von JSON lehnt der Kern ab (Python würde eine Ausnahme werfen).
fn json_gelesen(w: &Wert) -> Ergebnis<Wert> {
    Ok(match w {
        Wert::Null | Wert::Bool(_) | Wert::Int(_) | Wert::Text(_) => w.clone(),
        Wert::Float(x) if x.is_finite() => w.clone(),
        Wert::Float(_) => return Err(Fehler::neu("ValueError: Float außerhalb von JSON")),
        Wert::Liste(l) | Wert::Tupel(l) => {
            Wert::Liste(l.iter().map(json_gelesen).collect::<Ergebnis<_>>()?)
        }
        Wert::Abbild(paare) => {
            let mut eintraege: Vec<(String, Option<i64>, &Wert)> = Vec::with_capacity(paare.len());
            for (k, v) in paare {
                match k {
                    Wert::Text(t) => eintraege.push((t.clone(), None, v)),
                    Wert::Int(i) => eintraege.push((i.to_string(), Some(*i), v)),
                    _ => return Err(fehler_schluessel()),
                }
            }
            let alle_text = eintraege.iter().all(|e| e.1.is_none());
            let alle_int = eintraege.iter().all(|e| e.1.is_some());
            if !(alle_text || alle_int) {
                return Err(fehler_schluessel());
            }
            if alle_int {
                eintraege.sort_by_key(|e| e.1);
            } else {
                eintraege.sort_by(|a, b| a.0.cmp(&b.0));
            }
            Wert::Abbild(
                eintraege
                    .into_iter()
                    .map(|(k, _, v)| Ok((Wert::Text(k), json_gelesen(v)?)))
                    .collect::<Ergebnis<_>>()?,
            )
        }
        Wert::Menge(_) | Wert::Bytes(_) => {
            return Err(Fehler::neu("TypeError: Wert ist nicht JSON-serialisierbar"));
        }
    })
}

fn fehler_schluessel() -> Fehler {
    Fehler::neu("TypeError: Schlüssel nicht sortierbar oder nicht JSON-fähig")
}

fn text_von<'a>(w: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    w.feld(name)
        .and_then(Wert::als_text)
        .ok_or_else(|| Fehler::neu(format!("Urteil: Text {name} fehlt")))
}

/// Klasse und Aktion der Urteile (Dicts) eines Blocks je Chunk.
fn vorhersagen_aus(urteile: &[(String, Wert)]) -> Ergebnis<Vorhersagen> {
    let mut aus = Vorhersagen::with_capacity(urteile.len());
    for (id, w) in urteile {
        let v = Vorhersage {
            klasse: text_von(w, "klasse")?.to_owned(),
            aktion: text_von(w, "aktion")?.to_owned(),
        };
        aus.insert(id.clone(), v);
    }
    Ok(aus)
}

fn zahl(w: &Wert) -> Ergebnis<f64> {
    match w {
        Wert::Float(x) => Ok(*x),
        Wert::Int(i) => Ok(*i as f64),
        _ => Err(Fehler::neu("TypeError: Zahl erwartet")),
    }
}

/// `sum(z["kennzahlen"][sp]["aktionen"]["aktion_uebereinstimmung"] for sp in ("rag", "vault"))`.
fn aktionssumme(z: &Wert) -> Ergebnis<f64> {
    let mut werte = Vec::with_capacity(2);
    for sp in BLOCK_SPEICHER {
        werte.push(zahl(pfad(
            z,
            &["kennzahlen", sp, "aktionen", "aktion_uebereinstimmung"],
        )?)?);
    }
    Ok(summe(werte))
}

/// Gold, Zuordnung und Vorhersagen für die Kennzahlen eines Speichers (`alle` oder ein Speichername).
fn speicher_zeilen<'a>(
    zeilen: &[&'a Zeile],
    daten: &Daten<'_>,
    sp: &str,
) -> Ergebnis<Vec<&'a Zeile>> {
    let mut aus = Vec::new();
    for &z in zeilen {
        if sp != "alle" {
            let eigener = daten
                .zuordnung
                .get(datei_von(&z.chunk_id))
                .ok_or_else(|| Fehler::neu("KeyError: Speicherzuordnung"))?;
            if eigener != sp {
                continue;
            }
        }
        aus.push(z);
    }
    Ok(aus)
}

fn nach_speicher(je: &[JeSpeicher], n: usize, f: impl Fn(&JeSpeicher) -> &Vec<Wert>) -> Wert {
    Wert::Abbild(
        SPEICHER
            .iter()
            .enumerate()
            .map(|(s, sp)| (text(sp), f(&je[s])[n].clone()))
            .collect(),
    )
}

/// Was `messe` je Speicher und Variante sammelt.
#[derive(Default)]
struct JeSpeicher {
    kennzahlen: Vec<Wert>,
    vergleiche: Vec<Wert>,
    fehler: Vec<Wert>,
    ansichten: Vec<Wert>,
    aktionen: Vec<Wert>,
    dokumenttore: Vec<Wert>,
}

/// `v27_cv.messe(...)` mit Modell- und Score-Export für `ziehungen` Bootstrap-Ziehungen.
///
/// `threads` ist das Threadbudget des Laufs (`None`: die Größe des globalen rayon-Pools). Die Dokumente müssen
/// einem der Speicher `rag` oder `vault` zugeordnet sein; `daten.seed` muss der feste Seed der CV3 sein.
pub fn cv3_lauf(daten: &Daten<'_>, ziehungen: i64, threads: Option<usize>) -> Ergebnis<Lauf> {
    if daten.seed != SEED {
        return Err(Fehler::neu(
            "Der CV3-Lauf kennt nur den festen Seed der Folds",
        ));
    }
    if ziehungen < 1 {
        return Err(Fehler::neu("ValueError: ungueltige Bootstrapanzahl"));
    }
    let bestand: Vec<Datei> = daten.dokumente.iter().map(Datei::aus_dokument).collect();
    let folds_je_familie = familien_folds(daten.zeilen, &bestand, daten.seed)?;
    for d in daten.dokumente {
        if !matches!(
            daten.zuordnung.get(&d.datei).map(String::as_str),
            Some("rag" | "vault")
        ) {
            return Err(Fehler::neu("ValueError: ungueltige Speicherzuordnung"));
        }
    }
    let gesamt = threads.unwrap_or_else(rayon::current_num_threads).max(1);

    let aussen = gesamt.min(FOLDS);
    let innen = gesamt.div_ceil(aussen);
    let folds: Vec<Fold> = verteile(FOLDS, aussen, |f| {
        bereite_fold_vor(daten, f as i64, Some(innen))
    })?;
    let aussen = gesamt.min(BLOECKE);
    let optionen = Optionen {
        modell_export: true,
        score_export: true,
        threads: Some(gesamt.div_ceil(aussen)),
    };
    let bloecke: Vec<Block> = verteile(BLOECKE, aussen, |i| {
        block(
            daten,
            &folds[i / BLOCK_SPEICHER.len()],
            BLOCK_SPEICHER[i % BLOCK_SPEICHER.len()],
            &optionen,
        )
    })?;

    let alle_zeilen: Vec<&Zeile> = daten.zeilen.iter().collect();
    let mut oof: Vec<Vec<(String, Wert)>> = vec![Vec::new(); NAMEN.len()];
    let mut oof_ids: Vec<HashSet<String>> = vec![HashSet::new(); NAMEN.len()];
    let mut paare_oof: Vec<Vec<Paar>> = vec![Vec::new(); NAMEN.len()];
    let mut fold_ergebnisse: Vec<Vec<Wert>> = vec![Vec::new(); NAMEN.len()];
    let mut doc_folds: Vec<Vec<Vec<Wert>>> = vec![vec![Vec::new(); SPEICHER.len()]; NAMEN.len()];
    let mut modell_dateien: Vec<(String, Wert)> = Vec::new();
    let mut scores: Vec<Wert> = Vec::new();

    for (fold, fold_daten) in folds.iter().enumerate() {
        let test: Vec<&Zeile> = fold_daten
            .test_zeilen()
            .iter()
            .map(|&i| &daten.zeilen[i])
            .collect();
        let je_block = [&bloecke[2 * fold], &bloecke[2 * fold + 1]];
        for (b, sp) in je_block.iter().zip(BLOCK_SPEICHER) {
            for (name, modell) in &b.modelle {
                modell_dateien.push((
                    format!("fold-{fold}-{sp}-{name}.json"),
                    json_gelesen(modell)?,
                ));
            }
            let je_variante = b
                .scores
                .iter()
                .map(|(name, s)| {
                    let je_chunk = s
                        .iter()
                        .map(|(id, w)| (text(id), wahrscheinlichkeiten_als_wert(w)))
                        .collect();
                    (text(name), Wert::Abbild(je_chunk))
                })
                .collect();
            scores.push(Wert::Liste(vec![
                ganz(fold),
                text(sp),
                Wert::Abbild(je_variante),
            ]));
        }
        // Wie bisher liefert der zuletzt ausgewertete Speicher die Fold-Paare.
        let fold_paare = je_block[1];
        let mut fold_vorh: Vec<Vec<(String, Wert)>> = Vec::with_capacity(NAMEN.len());
        for name in NAMEN {
            let mut v = Vec::new();
            for b in je_block {
                v.extend(finde(&b.vorhersagen, name)?.iter().cloned());
            }
            fold_vorh.push(v);
        }
        let karten: Vec<Vorhersagen> = fold_vorh
            .iter()
            .map(|v| vorhersagen_aus(v))
            .collect::<Ergebnis<_>>()?;
        for (n, name) in NAMEN.iter().enumerate() {
            let kand = finde(&fold_paare.paare, name)?;
            let kand_ab: Vec<(&str, &str)> =
                kand.iter().map(|p| (p.a.as_str(), p.b.as_str())).collect();
            for (id, _) in &fold_vorh[n] {
                if !oof_ids[n].insert(id.clone()) {
                    return Err(Fehler::neu("RuntimeError: mehrfache OOF-Vorhersage"));
                }
            }
            oof[n].append(&mut fold_vorh[n]);
            paare_oof[n].extend(kand.iter().cloned());
            let mut je_speicher = Vec::with_capacity(SPEICHER.len());
            for sp in SPEICHER {
                let rows = speicher_zeilen(&test, daten, sp)?;
                je_speicher.push((
                    text(sp),
                    kennzahlen(&rows, &karten[n], &kand_ab, &karten[0])?,
                ));
            }
            fold_ergebnisse[n].push(Wert::abbild([
                ("fold", ganz(fold)),
                ("speicher", Wert::Abbild(je_speicher)),
            ]));
            for (s, sp) in SPEICHER.iter().enumerate() {
                let rows = speicher_zeilen(&test, daten, sp)?;
                doc_folds[n][s].push(dokument_sicherheit(&rows, &karten[n], &karten[0])?);
            }
        }
    }

    let alle_ids: HashSet<&str> = daten.zeilen.iter().map(|z| z.chunk_id.as_str()).collect();
    for ids in &oof_ids {
        if ids.len() != alle_ids.len() || !ids.iter().all(|i| alle_ids.contains(i.as_str())) {
            return Err(Fehler::neu("RuntimeError: fehlende OOF-Vorhersage"));
        }
    }
    let oof_karten: Varianten = NAMEN
        .iter()
        .zip(&oof)
        .map(|(n, v)| Ok(((*n).to_owned(), vorhersagen_aus(v)?)))
        .collect::<Ergebnis<_>>()?;

    let oof_datei = oof_wert(&folds_je_familie, &oof, &paare_oof)?;
    modell_dateien.sort_by(|a, b| a.0.cmp(&b.0));
    let modelle = Wert::Abbild(
        modell_dateien
            .into_iter()
            .map(|(n, w)| (Wert::Text(n), w))
            .collect(),
    );

    // Kennzahlen, Bootstrap und Ansichten je Speicher (`rag`, `vault`, `alle`).
    let zeilen_je_speicher: Vec<Vec<&Zeile>> = SPEICHER
        .iter()
        .map(|sp| speicher_zeilen(&alle_zeilen, daten, sp))
        .collect::<Ergebnis<_>>()?;
    let basis_karte = &oof_karten[0].1;
    let auftraege: Vec<Auftrag<'_>> = zeilen_je_speicher
        .iter()
        .map(|rows| Auftrag {
            zeilen: rows.clone(),
            vorhersagen: &oof_karten,
            ziehungen,
            seed: BOOTSTRAP_SEED,
            namen: NAMEN.iter().map(|n| (*n).to_owned()).collect(),
            referenzen: REFERENZEN.iter().map(|n| (*n).to_owned()).collect(),
        })
        .collect();
    let vergleiche = familien_vergleiche_viele(&auftraege, Some(gesamt))?;
    let mut je_speicher: Vec<JeSpeicher> = Vec::with_capacity(SPEICHER.len());
    for (s, v) in vergleiche.into_iter().enumerate() {
        let rows = &zeilen_je_speicher[s];
        let vergleiche = v?.als_wert();
        let mut a = JeSpeicher::default();
        for (n, name) in NAMEN.iter().enumerate() {
            let kand_ab: Vec<(&str, &str)> = paare_oof[n]
                .iter()
                .map(|p| (p.a.as_str(), p.b.as_str()))
                .collect();
            a.kennzahlen
                .push(kennzahlen(rows, &oof_karten[n].1, &kand_ab, basis_karte)?);
            a.vergleiche.push(
                vergleiche
                    .feld(name)
                    .cloned()
                    .ok_or_else(|| Fehler::neu("KeyError: Vergleich der Variante"))?,
            );
            a.fehler.push(fehlerarten(rows, &oof_karten[n].1)?);
            a.ansichten.push(ansichten(rows, &oof_karten[n].1));
            a.aktionen.push(klassenaktionen(rows, &oof_karten[n].1));
            a.dokumenttore.push(Wert::abbild([
                (
                    "gepoolt",
                    dokument_sicherheit(rows, &oof_karten[n].1, basis_karte)?,
                ),
                ("je_fold", Wert::Liste(doc_folds[n][s].clone())),
            ]));
        }
        je_speicher.push(a);
    }

    let mut zeilen: Vec<Wert> = Vec::with_capacity(NAMEN.len());
    for (n, name) in NAMEN.iter().enumerate() {
        zeilen.push(Wert::abbild([
            ("schema", text(ZEILEN_SCHEMA)),
            ("variante", text(name)),
            ("folds", ganz(FOLDS)),
            ("seed", Wert::Int(SEED)),
            ("bootstrap_seed", Wert::Int(BOOTSTRAP_SEED)),
            (
                "kennzahlen",
                nach_speicher(&je_speicher, n, |a| &a.kennzahlen),
            ),
            ("fold_ergebnisse", Wert::Liste(fold_ergebnisse[n].clone())),
            (
                "vergleiche",
                nach_speicher(&je_speicher, n, |a| &a.vergleiche),
            ),
            (
                "aktionen_je_klasse",
                nach_speicher(&je_speicher, n, |a| &a.aktionen),
            ),
            ("fehlerarten", nach_speicher(&je_speicher, n, |a| &a.fehler)),
            (
                "dokument_sicherheit",
                nach_speicher(&je_speicher, n, |a| &a.dokumenttore),
            ),
            (
                "ansichten",
                nach_speicher(&je_speicher, n, |a| &a.ansichten),
            ),
        ]));
    }
    let gewaehlt = auswahl(&zeilen)?;
    let r_aktion = zeilen.get(2).map(aktionssumme);
    for z in &mut zeilen {
        let zulaessig = erlaubt(z)?;
        let hybrid = matches!(text_von(z, "variante")?, "H1_safe" | "H2_safe");
        let aktion_ok = if hybrid {
            let r = r_aktion
                .clone()
                .ok_or_else(|| Fehler::neu("R_safe fehlt"))??;
            aktionssumme(z)? >= r
        } else {
            true
        };
        if let Wert::Abbild(paare) = z {
            paare.push((text("zulaessig"), Wert::Bool(zulaessig)));
            paare.push((text("hybrid_aktion_ok"), Wert::Bool(aktion_ok)));
        }
    }
    let konfusion = quellenkonfusion(
        &alle_zeilen,
        &oof_karten,
        gewaehlt.as_deref(),
        daten.zuordnung,
        "R_safe",
    )?;
    let export = Wert::abbild([
        ("schema", text(SCHEMA)),
        ("zeilen", schuetze(&Wert::Liste(zeilen))),
        ("auswahl", gewaehlt.as_deref().map_or(Wert::Null, text)),
        ("quellenkonfusion", konfusion),
    ]);
    if !export_pruefen(&export)? {
        return Err(Fehler::neu("ValueError: ungueltiges CV3-Aggregat"));
    }
    Ok(Lauf {
        export,
        oof: oof_datei,
        modelle,
        scores: Wert::Liste(scores),
    })
}

/// `oof-privat.json`, wie Python sie schreibt und `json.loads` sie liest: Folds je Familie, Vorhersagen und Paare
/// (`a`, `b`, sortierte Gründe) je Variante.
fn oof_wert(
    folds: &[(String, usize)],
    oof: &[Vec<(String, Wert)>],
    paare: &[Vec<Paar>],
) -> Ergebnis<Wert> {
    let folds: HashMap<&str, usize> = folds.iter().map(|(g, f)| (g.as_str(), *f)).collect();
    let folds_wert = Wert::Abbild(folds.iter().map(|(g, f)| (text(g), ganz(*f))).collect());
    let vorhersagen = Wert::Abbild(
        NAMEN
            .iter()
            .zip(oof)
            .map(|(n, v)| {
                let je_chunk = v.iter().map(|(id, w)| (text(id), w.clone())).collect();
                (text(n), Wert::Abbild(je_chunk))
            })
            .collect(),
    );
    let paare_wert = Wert::Abbild(
        NAMEN
            .iter()
            .zip(paare)
            .map(|(n, ps)| {
                let liste = ps
                    .iter()
                    .map(|p| {
                        let gruende = p.gruende.iter().map(|g| text(g)).collect();
                        Wert::abbild([
                            ("a", text(&p.a)),
                            ("b", text(&p.b)),
                            ("gruende", Wert::Liste(gruende)),
                        ])
                    })
                    .collect();
                (text(n), Wert::Liste(liste))
            })
            .collect(),
    );
    json_gelesen(&Wert::abbild([
        ("folds", folds_wert),
        ("vorhersagen", vorhersagen),
        ("paare", paare_wert),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cv::folds::Zuordnung;
    use crate::regeln::dokument::Dokument;
    use std::collections::BTreeMap;

    fn dokument(datei: &str, inhalt: &str, schlecht: bool) -> Dokument {
        let chunk = Wert::abbild([
            ("chunk_id", text(&format!("{datei}#0"))),
            ("datei", text(datei)),
            ("index", Wert::Int(0)),
            ("text", text(inhalt)),
        ]);
        let herkunft = Wert::abbild([("system", text("wiki")), ("quelle_id", text("q"))]);
        let guete = if schlecht { text("POOR") } else { Wert::Null };
        let sidecar = Wert::abbild([
            ("herkunft", herkunft),
            ("konvertierung", Wert::abbild([("guete", guete)])),
        ]);
        let wert = Wert::abbild([
            ("datei", text(datei)),
            ("chunks", Wert::Liste(vec![chunk])),
            ("sidecar", sidecar),
        ]);
        Dokument::aus_wert(&wert).unwrap()
    }

    /// Zehn Familien mal zwei Speicher mal vier Dokumente: genug Zeilen je Klasse für den Export.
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
                for (i, klasse) in ["ok", "ok", "konflikt", "konvertierung_schlecht"]
                    .into_iter()
                    .enumerate()
                {
                    let datei = format!("{sp}-{g}-{i}.md");
                    let inhalt = format!(
                        "Bereich {sp} Thema{g:03}x{i}: Frist dauert {} Tage. Der Ablauf wird regelmaessig \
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
                        aktion_erwartet: Some("keine".to_owned()),
                        quelle: Some("fiktiv".to_owned()),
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

    fn lauf(p: &Probe, ziehungen: i64, threads: Option<usize>) -> Ergebnis<Lauf> {
        let daten = Daten {
            dokumente: &p.dokumente,
            zeilen: &p.zeilen,
            zuordnung: &p.zuordnung,
            zuordnung_wert: &p.zuordnung_wert,
            seed: SEED,
        };
        cv3_lauf(&daten, ziehungen, threads)
    }

    #[test]
    fn lauf_ist_fuer_jede_threadzahl_gleich_und_hat_die_vier_teile() {
        let p = probe();
        let eins = lauf(&p, 30, Some(1)).unwrap();
        for threads in [Some(3), Some(16), None] {
            assert_eq!(lauf(&p, 30, threads).unwrap(), eins, "{threads:?}");
        }
        let Wert::Abbild(teile) = eins.als_wert() else {
            panic!("Abbild erwartet")
        };
        let namen: Vec<&str> = teile.iter().filter_map(|(k, _)| k.als_text()).collect();
        assert_eq!(namen, ["export", "oof", "modelle", "scores"]);
        assert_eq!(eins.export.feld("schema"), Some(&text(SCHEMA)));
        let Some(Wert::Liste(zeilen)) = eins.export.feld("zeilen") else {
            panic!("zeilen fehlen")
        };
        assert_eq!(zeilen.len(), 5);
        // Zwei Modelldateien je Fold und Speicher, zehn Score-Einträge, sortierte Dateinamen.
        let Wert::Abbild(modelle) = &eins.modelle else {
            panic!("Abbild erwartet")
        };
        let dateien: Vec<&str> = modelle.iter().filter_map(|(k, _)| k.als_text()).collect();
        assert_eq!(dateien.len(), 20);
        assert!(dateien.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(dateien[0], "fold-0-rag-H1_safe.json");
        assert!(matches!(&eins.scores, Wert::Liste(s) if s.len() == 10));
        let Some(Wert::Abbild(folds)) = eins.oof.feld("folds") else {
            panic!("folds fehlen")
        };
        assert_eq!(folds.len(), 10);
    }

    #[test]
    fn ungueltige_eingaben_lehnt_der_lauf_ab() {
        let p = probe();
        assert!(lauf(&p, 0, Some(1)).is_err());
        let mut ohne = probe();
        ohne.zuordnung.remove("rag-0-0.md");
        assert!(lauf(&ohne, 5, Some(1)).is_err());
        let daten = Daten {
            dokumente: &p.dokumente,
            zeilen: &p.zeilen,
            zuordnung: &p.zuordnung,
            zuordnung_wert: &p.zuordnung_wert,
            seed: SEED + 1,
        };
        assert!(cv3_lauf(&daten, 5, Some(1)).is_err());
    }

    #[test]
    fn json_gelesen_sortiert_schluessel_und_wandelt_tupel() {
        let w = Wert::abbild([
            ("b", Wert::Tupel(vec![Wert::Int(1), Wert::Float(0.5)])),
            (
                "a",
                Wert::Abbild(vec![
                    (Wert::Int(10), Wert::Null),
                    (Wert::Int(2), Wert::Bool(true)),
                ]),
            ),
        ]);
        let soll = Wert::abbild([
            (
                "a",
                Wert::abbild([("2", Wert::Bool(true)), ("10", Wert::Null)]),
            ),
            ("b", Wert::Liste(vec![Wert::Int(1), Wert::Float(0.5)])),
        ]);
        assert_eq!(json_gelesen(&w).unwrap(), soll);
        assert!(json_gelesen(&Wert::Float(f64::NAN)).is_err());
        assert!(json_gelesen(&Wert::Menge(Vec::new())).is_err());
        let gemischt = Wert::Abbild(vec![(Wert::Int(1), Wert::Null), (text("a"), Wert::Null)]);
        assert!(json_gelesen(&gemischt).is_err());
    }
}

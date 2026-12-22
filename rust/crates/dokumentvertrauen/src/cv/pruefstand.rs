//! Einheiten `cv.*` für den nativen Prüfstand: Zufallsnachbildung, Folds, Partition, Bootstrap, Makro-F1,
//! die S1-Schwellensuche, der ganze S1-Block (`cv.s1`), der ganze Fold-Speicher-Block (`cv.block`) und der
//! ganze integrierte Lauf (`cv3.lauf`). Die Threadzahl von Bootstrap, S1, Block und Lauf kommt aus
//! `VERTRAUEN_CV_THREADS`; ohne Angabe gilt der globale rayon-Pool (`RAYON_NUM_THREADS`).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use super::block::{Daten, Fold, Optionen, bereite_fold_vor, block};
use super::bootstrap::{Auftrag, Vorhersage, Vorhersagen, familien_vergleiche};
use super::folds::{
    Datei, SEED, TEILE, Zeile, Zuordnung, faltung, familien_folds, partition, speicher_teile,
    zuordnung_aus_wert,
};
use super::kennzahlen;
use super::lauf::cv3_lauf;
use super::makro::makro_f1_fest;
use super::s1::{Abstieg, Eintrag, Katalog, katalog_k1_k2, optimiere};
use super::s1_lauf::{BlockEingabe, s1_block, threads_aus_umgebung};
use super::zufall::{Zufall, kumuliere};
use super::{Zahl, datei_von};
use crate::pruefstand::Vorrat;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Einheiten dieses Pakets.
pub const EINHEITEN: [&str; 10] = [
    "cv.zufall",
    "cv.folds",
    "cv.partition",
    "cv.bootstrap",
    "cv.makro_f1",
    "cv.s1_katalog",
    "cv.s1_optimiere",
    "cv.s1",
    "cv.block",
    "cv3.lauf",
];

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit) || kennzahlen::pruefstand::ist_einheit(einheit)
}

/// Welche Assets die gewählten Einheiten brauchen (`gewaehlt` fragt nach der Einheit).
pub fn braucht_asset(name: &str, gewaehlt: &impl Fn(&str) -> bool) -> bool {
    let bestand = gewaehlt("cv.folds") || gewaehlt("cv.partition");
    let ganze_bloecke = gewaehlt("cv.s1") || gewaehlt("cv.block") || gewaehlt("cv3.lauf");
    kennzahlen::pruefstand::braucht_asset(name, gewaehlt)
        || match name {
            "dokumente" => bestand || ganze_bloecke,
            "cv_bestand" => bestand,
            "wahrheit" => {
                bestand || gewaehlt("cv.bootstrap") || gewaehlt("cv.makro_f1") || ganze_bloecke
            }
            "zuordnung" => gewaehlt("cv.partition") || gewaehlt("cv.bootstrap") || ganze_bloecke,
            "cv_oof" => gewaehlt("cv.bootstrap") || gewaehlt("cv.makro_f1"),
            _ => false,
        }
}

pub(crate) fn fehler(text: &str) -> Fehler {
    Fehler::neu(text.to_owned())
}

pub(crate) fn feld<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<&'a Wert> {
    eingabe
        .feld(name)
        .ok_or_else(|| Fehler::neu(format!("Eingabe: {name} fehlt")))
}

pub(crate) fn text_feld<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    feld(eingabe, name)?
        .als_text()
        .ok_or_else(|| Fehler::neu(format!("Eingabe: Text {name} erwartet")))
}

fn int_von(wert: &Wert) -> Ergebnis<i64> {
    wert.als_int().ok_or_else(|| fehler("Ganzzahl erwartet"))
}

fn int_feld(eingabe: &Wert, name: &str) -> Ergebnis<i64> {
    int_von(feld(eingabe, name)?)
}

pub(crate) fn int_optional(eingabe: &Wert, name: &str) -> Ergebnis<Option<i64>> {
    match eingabe.feld(name) {
        None | Some(Wert::Null) => Ok(None),
        Some(w) => int_von(w).map(Some),
    }
}

fn bool_optional(eingabe: &Wert, name: &str) -> Ergebnis<Option<bool>> {
    match eingabe.feld(name) {
        None | Some(Wert::Null) => Ok(None),
        Some(Wert::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Fehler::neu(format!(
            "Eingabe: Wahrheitswert {name} erwartet"
        ))),
    }
}

pub(crate) fn texte_feld(eingabe: &Wert, name: &str) -> Ergebnis<Vec<String>> {
    feld(eingabe, name)?
        .als_liste()
        .ok_or_else(|| fehler("Eingabe: Liste erwartet"))?
        .iter()
        .map(|t| {
            t.als_text()
                .map(str::to_owned)
                .ok_or_else(|| fehler("Eingabe: Text erwartet"))
        })
        .collect()
}

fn float_von(wert: &Wert) -> Ergebnis<f64> {
    match wert {
        Wert::Float(x) => Ok(*x),
        Wert::Int(i) => Ok(*i as f64),
        _ => Err(fehler("Zahl erwartet")),
    }
}

fn zahl_von(wert: &Wert) -> Ergebnis<Zahl> {
    match wert {
        Wert::Float(x) => Ok(Zahl::Float(*x)),
        Wert::Int(i) => Ok(Zahl::Int(*i)),
        _ => Err(fehler("Zahl erwartet")),
    }
}

fn text(s: &str) -> Wert {
    Wert::Text(s.to_owned())
}

fn ganz(x: u128) -> Ergebnis<Wert> {
    i64::try_from(x)
        .map(Wert::Int)
        .map_err(|_| fehler("Wert außerhalb von i64"))
}

fn indizes(werte: Vec<usize>) -> Wert {
    Wert::Liste(werte.into_iter().map(|i| Wert::Int(i as i64)).collect())
}

fn saat(seed: &Wert) -> Ergebnis<Zufall> {
    match seed {
        Wert::Int(i) => Ok(Zufall::aus_int(*i)),
        Wert::Text(t) => Ok(Zufall::aus_text(t)),
        Wert::Bytes(b) => Ok(Zufall::aus_bytes(b)),
        _ => Err(fehler("Seed muss int, str oder bytes sein")),
    }
}

/// Führt eine Folge von Zufallsoperationen aus (`("random",)`, `("getrandbits", k)` und so weiter).
fn zufall_einheit(eingabe: &Wert) -> Ergebnis<Wert> {
    let mut z = saat(feld(eingabe, "seed")?)?;
    let ops = feld(eingabe, "ops")?
        .als_liste()
        .ok_or_else(|| fehler("ops: Liste erwartet"))?;
    let mut aus = Vec::with_capacity(ops.len());
    for op in ops {
        let teile = op
            .als_liste()
            .ok_or_else(|| fehler("Operation: Liste erwartet"))?;
        let (Some(name), args) = (teile.first().and_then(Wert::als_text), &teile[1..]) else {
            return Err(fehler("Operation ohne Namen"));
        };
        let arg = |i: usize| {
            args.get(i)
                .ok_or_else(|| fehler("Operation: Argument fehlt"))
        };
        let groesse = |i: usize| -> Ergebnis<usize> {
            usize::try_from(int_von(arg(i)?)?).map_err(|_| fehler("Operation: negative Größe"))
        };
        aus.push(match name {
            "random" => Wert::Float(z.zufallszahl()),
            "getrandbits" => {
                let k = u32::try_from(int_von(arg(0)?)?).map_err(|_| fehler("k ungültig"))?;
                ganz(z.getrandbits(k)?)?
            }
            "randbelow" => {
                let n = u128::try_from(int_von(arg(0)?)?).map_err(|_| fehler("n ungültig"))?;
                ganz(z.randbelow(n)?)?
            }
            "randrange" => {
                let stop = match arg(1)? {
                    Wert::Null => None,
                    w => Some(i128::from(int_von(w)?)),
                };
                let schritt = i128::from(int_von(arg(2)?)?);
                let wert = z.randrange(i128::from(int_von(arg(0)?)?), stop, schritt)?;
                Wert::Int(i64::try_from(wert).map_err(|_| fehler("Wert außerhalb von i64"))?)
            }
            "choice" => Wert::Int(z.choice(groesse(0)?)? as i64),
            "choices" => indizes(z.choices(groesse(0)?, groesse(1)?)?),
            "choices_gew" => {
                let gewichte = arg(0)?
                    .als_liste()
                    .ok_or_else(|| fehler("Gewichte: Liste erwartet"))?
                    .iter()
                    .map(float_von)
                    .collect::<Ergebnis<Vec<_>>>()?;
                indizes(z.choices_gewichtet(&kumuliere(&gewichte), groesse(1)?)?)
            }
            "sample" => {
                let population: Vec<usize> = (0..groesse(0)?).collect();
                indizes(z.sample(&population, groesse(1)?)?)
            }
            "shuffle" => {
                let mut x: Vec<usize> = (0..groesse(0)?).collect();
                z.shuffle(&mut x);
                indizes(x)
            }
            andere => return Err(Fehler::neu(format!("Unbekannte Operation: {andere}"))),
        });
    }
    Ok(Wert::Liste(aus))
}

/// Vorhersagen je Variante in der Reihenfolge des Dicts.
type Varianten = Vec<(String, Vorhersagen)>;

pub(crate) fn vorhersagen_aus_wert(wert: &Wert) -> Ergebnis<Varianten> {
    let Wert::Abbild(varianten) = wert else {
        return Err(fehler("Vorhersagen: Abbild erwartet"));
    };
    let mut aus = Vec::with_capacity(varianten.len());
    for (name, chunks) in varianten {
        let name = name
            .als_text()
            .ok_or_else(|| fehler("Variantenname muss Text sein"))?;
        let Wert::Abbild(chunks) = chunks else {
            return Err(fehler("Vorhersagen einer Variante: Abbild erwartet"));
        };
        let mut je_chunk = Vorhersagen::with_capacity(chunks.len());
        for (id, v) in chunks {
            let id = id
                .als_text()
                .ok_or_else(|| fehler("Chunk-ID muss Text sein"))?;
            je_chunk.insert(
                id.to_owned(),
                Vorhersage {
                    klasse: text_feld(v, "klasse")?.to_owned(),
                    aktion: text_feld(v, "aktion")?.to_owned(),
                },
            );
        }
        aus.push((name.to_owned(), je_chunk));
    }
    Ok(aus)
}

fn katalog_aus_wert(wert: &Wert) -> Ergebnis<Katalog> {
    let Wert::Abbild(paare) = wert else {
        return Err(fehler("Katalog: Abbild erwartet"));
    };
    paare
        .iter()
        .map(|(name, eintrag)| {
            let name = name
                .als_text()
                .ok_or_else(|| fehler("Schwellenname muss Text sein"))?;
            let teile = eintrag
                .als_liste()
                .ok_or_else(|| fehler("Katalogeintrag: Paar erwartet"))?;
            let [standard, gitter] = teile else {
                return Err(fehler("Katalogeintrag: Paar erwartet"));
            };
            let gitter = gitter
                .als_liste()
                .ok_or_else(|| fehler("Gitter: Liste erwartet"))?
                .iter()
                .map(zahl_von)
                .collect::<Ergebnis<_>>()?;
            Ok((
                name.to_owned(),
                Eintrag {
                    standard: zahl_von(standard)?,
                    gitter,
                },
            ))
        })
        .collect()
}

fn katalog_als_wert(katalog: &Katalog) -> Wert {
    Wert::Abbild(
        katalog
            .iter()
            .map(|(name, e)| {
                let gitter = Wert::Tupel(e.gitter.iter().map(|z| z.als_wert()).collect());
                (text(name), Wert::Tupel(vec![e.standard.als_wert(), gitter]))
            })
            .collect(),
    )
}

/// Schlüssel einer Auswertung: Name und Zahlenwert (Bitmuster, `-0.0` wie `0.0`), nach Namen sortiert.
fn tabellenschluessel(werte: &[(String, Zahl)]) -> Vec<(String, u64)> {
    let mut schluessel: Vec<(String, u64)> = werte
        .iter()
        .map(|(n, w)| {
            let x = w.als_f64();
            (n.clone(), if x == 0.0 { 0.0_f64 } else { x }.to_bits())
        })
        .collect();
    schluessel.sort();
    schluessel
}

fn abstieg_als_wert(a: &Abstieg) -> Wert {
    let optional = |x: Option<f64>| x.map_or(Wert::Null, Wert::Float);
    Wert::abbild([
        (
            "werte",
            Wert::Abbild(
                a.werte
                    .iter()
                    .map(|(n, w)| (text(n), w.als_wert()))
                    .collect(),
            ),
        ),
        ("ziel_vorher", optional(a.ziel_vorher)),
        ("ziel_nachher", optional(a.ziel_nachher)),
        ("auswertungen", Wert::Int(a.auswertungen as i64)),
        ("ende", text(a.ende)),
    ])
}

fn s1_optimiere_einheit(eingabe: &Wert) -> Ergebnis<Wert> {
    let kat = katalog_aus_wert(feld(eingabe, "kat")?)?;
    let mut tabelle: HashMap<Vec<(String, u64)>, Option<f64>> = HashMap::new();
    let zeilen = feld(eingabe, "tabelle")?
        .als_liste()
        .ok_or_else(|| fehler("tabelle: Liste erwartet"))?;
    for zeile in zeilen {
        let Some([paare, ziel]) = zeile.als_liste() else {
            return Err(fehler("tabelle: Paar erwartet"));
        };
        let werte = paare
            .als_liste()
            .ok_or_else(|| fehler("tabelle: Werte erwartet"))?
            .iter()
            .map(|p| match p.als_liste() {
                Some([name, wert]) => {
                    let name = name
                        .als_text()
                        .ok_or_else(|| fehler("Schwellenname fehlt"))?;
                    Ok((name.to_owned(), zahl_von(wert)?))
                }
                _ => Err(fehler("tabelle: (Name, Wert) erwartet")),
            })
            .collect::<Ergebnis<Vec<_>>>()?;
        let ziel = match ziel {
            Wert::Null => None,
            w => Some(float_von(w)?),
        };
        tabelle.insert(tabellenschluessel(&werte), ziel);
    }
    let durchgaenge = int_optional(eingabe, "durchgaenge")?.unwrap_or(1);
    let max = int_optional(eingabe, "max_auswertungen")?
        .map(|m| usize::try_from(m).map_err(|_| fehler("max_auswertungen ungültig")))
        .transpose()?;
    let durchgaenge = usize::try_from(durchgaenge).map_err(|_| fehler("durchgaenge ungültig"))?;
    let abstieg = optimiere(
        |werte| {
            tabelle
                .get(&tabellenschluessel(werte))
                .copied()
                .ok_or_else(|| fehler("Tabelle ohne Eintrag für die Auswertung"))
        },
        &kat,
        durchgaenge,
        max,
    )?;
    Ok(abstieg_als_wert(&abstieg))
}

/// Aufgenommene Assets, einmal in die Typen der CV-Blätter übernommen.
#[derive(Default)]
pub struct Zustand {
    wahrheit: RefCell<Option<Rc<Vec<Zeile>>>>,
    zuordnung: RefCell<Option<Rc<Zuordnung>>>,
    zuordnung_wert: RefCell<Option<Rc<BTreeMap<String, Wert>>>>,
    bestaende: RefCell<HashMap<String, Rc<Vec<Datei>>>>,
    vorhersagen: RefCell<HashMap<String, Rc<Varianten>>>,
    /// Partition und Basis je Fold (Dokumente, Fold, Seed); beide Speicher eines Folds teilen sie.
    folds: RefCell<HashMap<(String, i64, i64), Rc<Fold>>>,
    kennzahlen: kennzahlen::pruefstand::Zustand,
}

impl Zustand {
    fn wahrheit(&self, vorrat: &Vorrat) -> Ergebnis<Rc<Vec<Zeile>>> {
        if let Some(w) = &*self.wahrheit.borrow() {
            return Ok(Rc::clone(w));
        }
        let zeilen = Rc::new(Zeile::liste_aus_wert(vorrat.wert("wahrheit")?)?);
        *self.wahrheit.borrow_mut() = Some(Rc::clone(&zeilen));
        Ok(zeilen)
    }

    fn zuordnung(&self, vorrat: &Vorrat) -> Ergebnis<Rc<Zuordnung>> {
        if let Some(z) = &*self.zuordnung.borrow() {
            return Ok(Rc::clone(z));
        }
        let zuordnung = Rc::new(zuordnung_aus_wert(vorrat.wert("zuordnung")?)?);
        *self.zuordnung.borrow_mut() = Some(Rc::clone(&zuordnung));
        Ok(zuordnung)
    }

    fn zuordnung_wert(&self, vorrat: &Vorrat) -> Ergebnis<Rc<BTreeMap<String, Wert>>> {
        if let Some(z) = &*self.zuordnung_wert.borrow() {
            return Ok(Rc::clone(z));
        }
        let Wert::Abbild(paare) = vorrat.wert("zuordnung")? else {
            return Err(fehler("Asset zuordnung: Abbild erwartet"));
        };
        let mut karte = BTreeMap::new();
        for (k, v) in paare {
            let name = k
                .als_text()
                .ok_or_else(|| fehler("zuordnung: Text erwartet"))?;
            karte.insert(name.to_owned(), v.clone());
        }
        let karte = Rc::new(karte);
        *self.zuordnung_wert.borrow_mut() = Some(Rc::clone(&karte));
        Ok(karte)
    }

    fn bestand(&self, vorrat: &Vorrat, name: &str) -> Ergebnis<Rc<Vec<Datei>>> {
        if let Some(b) = self.bestaende.borrow().get(name) {
            return Ok(Rc::clone(b));
        }
        let dateien = if name == "dokumente" {
            vorrat
                .dokumente(name)?
                .iter()
                .map(Datei::aus_dokument)
                .collect()
        } else {
            Datei::liste_aus_wert(vorrat.wert(name)?)?
        };
        let dateien = Rc::new(dateien);
        self.bestaende
            .borrow_mut()
            .insert(name.to_owned(), Rc::clone(&dateien));
        Ok(dateien)
    }

    fn vorhersagen(&self, vorrat: &Vorrat, name: &str) -> Ergebnis<Rc<Varianten>> {
        if let Some(v) = self.vorhersagen.borrow().get(name) {
            return Ok(Rc::clone(v));
        }
        let v = Rc::new(vorhersagen_aus_wert(vorrat.wert(name)?)?);
        self.vorhersagen
            .borrow_mut()
            .insert(name.to_owned(), Rc::clone(&v));
        Ok(v)
    }

    fn folds_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let bestand = self.bestand(vorrat, text_feld(eingabe, "docs")?)?;
        let seed = int_optional(eingabe, "seed")?.unwrap_or(SEED);
        let folds = familien_folds(&zeilen, &bestand, seed)?;
        Ok(Wert::Abbild(
            folds
                .iter()
                .map(|(g, f)| (text(g), Wert::Int(*f as i64)))
                .collect(),
        ))
    }

    fn partition_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let zuordnung = self.zuordnung(vorrat)?;
        let bestand = self.bestand(vorrat, text_feld(eingabe, "docs")?)?;
        let seed = int_optional(eingabe, "seed")?.unwrap_or(SEED);
        let folds = faltung(&familien_folds(&zeilen, &bestand, seed)?);
        let teile = partition(int_feld(eingabe, "fold")?, &folds, &zeilen, &bestand)?;
        let rag = speicher_teile(&zeilen, &teile, &zuordnung, "rag")?;
        let vault = speicher_teile(&zeilen, &teile, &zuordnung, "vault")?;
        let ids =
            |idx: &[usize]| Wert::Liste(idx.iter().map(|&i| text(&zeilen[i].chunk_id)).collect());
        Ok(Wert::Abbild(
            TEILE
                .iter()
                .enumerate()
                .map(|(n, name)| {
                    let dateien = teile[n]
                        .dokumente
                        .iter()
                        .map(|&i| text(&bestand[i].name))
                        .collect();
                    (
                        text(name),
                        Wert::abbild([
                            ("zeilen", ids(&teile[n].zeilen)),
                            ("dokumente", Wert::Liste(dateien)),
                            ("rag", ids(&rag[n])),
                            ("vault", ids(&vault[n])),
                        ]),
                    )
                })
                .collect(),
        ))
    }

    fn bootstrap_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let vorhersagen = self.vorhersagen(vorrat, text_feld(eingabe, "vorhersagen")?)?;
        let speicher = text_feld(eingabe, "speicher")?;
        let auswahl = auswahl_zeilen(&zeilen, eingabe)?;
        let mut gewaehlt = Vec::new();
        if speicher == "alle" {
            gewaehlt = auswahl;
        } else {
            let zuordnung = self.zuordnung(vorrat)?;
            for z in auswahl {
                let sp = zuordnung
                    .get(datei_von(&z.chunk_id))
                    .ok_or_else(|| fehler("Datei ohne Speicherzuordnung"))?;
                if sp == speicher {
                    gewaehlt.push(z);
                }
            }
        }
        let auftrag = Auftrag {
            zeilen: gewaehlt,
            vorhersagen: &vorhersagen,
            ziehungen: int_feld(eingabe, "ziehungen")?,
            seed: int_feld(eingabe, "seed")?,
            namen: texte_feld(eingabe, "namen")?,
            referenzen: texte_feld(eingabe, "referenzen")?,
        };
        Ok(familien_vergleiche(&auftrag, threads_aus_umgebung())?.als_wert())
    }

    fn makro_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let vorhersagen = self.vorhersagen(vorrat, text_feld(eingabe, "vorhersagen")?)?;
        let name = text_feld(eingabe, "name")?;
        let (_, je_chunk) = vorhersagen
            .iter()
            .find(|(n, _)| n == name)
            .ok_or_else(|| fehler("Vorhersagen für die Variante fehlen"))?;
        let paare = auswahl_zeilen(&zeilen, eingabe)?.into_iter().map(|z| {
            (
                z.klasse.as_str(),
                je_chunk.get(&z.chunk_id).map(|v| v.klasse.as_str()),
            )
        });
        Ok(Wert::Float(makro_f1_fest(paare)))
    }

    /// `cv.s1`: der ganze S1-Block eines Folds und Speichers (Partition, Referenzmodelle, Abstieg, Schwellendatei).
    fn s1_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let zuordnung = self.zuordnung(vorrat)?;
        let dokumente = vorrat.dokumente(text_feld(eingabe, "docs")?)?;
        let zuordnung_wert = self.zuordnung_wert(vorrat)?;
        let profil = texte_feld(eingabe, "profil")?;
        let profil: Vec<&str> = profil.iter().map(String::as_str).collect();
        let b = BlockEingabe {
            dokumente,
            zeilen: &zeilen,
            zuordnung: &zuordnung,
            zuordnung_wert: &zuordnung_wert,
            fold: int_feld(eingabe, "fold")?,
            speicher: text_feld(eingabe, "speicher")?,
            seed: int_optional(eingabe, "seed")?.unwrap_or(SEED),
            profil: &profil,
            threads: threads_aus_umgebung(),
        };
        Ok(s1_block(&b)?.als_wert())
    }

    /// `cv.block`: ein Fold-Speicher-Block von `v27_cv._messe_speicher` (S1, Basis, R_safe, Kandidaten,
    /// Merkmale, zwei LR-Fits und die Hybridentscheidung). Partition und Basis rechnet der erste Block eines
    /// Folds; der zweite Speicher nutzt sie weiter.
    fn block_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let zuordnung = self.zuordnung(vorrat)?;
        let zuordnung_wert = self.zuordnung_wert(vorrat)?;
        let docs = text_feld(eingabe, "docs")?;
        let daten = Daten {
            dokumente: vorrat.dokumente(docs)?,
            zeilen: &zeilen,
            zuordnung: &zuordnung,
            zuordnung_wert: &zuordnung_wert,
            seed: int_optional(eingabe, "seed")?.unwrap_or(SEED),
        };
        let fold = int_feld(eingabe, "fold")?;
        let threads = threads_aus_umgebung();
        let schluessel = (docs.to_owned(), fold, daten.seed);
        let vorhanden = self.folds.borrow().get(&schluessel).map(Rc::clone);
        let vorbereitet = match vorhanden {
            Some(f) => f,
            None => {
                let f = Rc::new(bereite_fold_vor(&daten, fold, threads)?);
                self.folds.borrow_mut().insert(schluessel, Rc::clone(&f));
                f
            }
        };
        let opt = Optionen {
            modell_export: bool_optional(eingabe, "modell_export")?.unwrap_or(true),
            score_export: bool_optional(eingabe, "score_export")?.unwrap_or(true),
            threads,
        };
        Ok(block(&daten, &vorbereitet, text_feld(eingabe, "speicher")?, &opt)?.als_wert())
    }

    /// `cv3.lauf`: der ganze CV3-Lauf (`v27_cv.messe` mit Modell- und Score-Export) und seine privaten Ausgaben.
    fn lauf_einheit(&self, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let zeilen = self.wahrheit(vorrat)?;
        let zuordnung = self.zuordnung(vorrat)?;
        let zuordnung_wert = self.zuordnung_wert(vorrat)?;
        let daten = Daten {
            dokumente: vorrat.dokumente(text_feld(eingabe, "docs")?)?,
            zeilen: &zeilen,
            zuordnung: &zuordnung,
            zuordnung_wert: &zuordnung_wert,
            seed: SEED,
        };
        let ziehungen = int_feld(eingabe, "ziehungen")?;
        Ok(cv3_lauf(&daten, ziehungen, threads_aus_umgebung())?.als_wert())
    }

    /// Führt eine Einheit dieses Pakets aus.
    pub fn fuehre_aus(&self, einheit: &str, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        match einheit {
            "cv.zufall" => zufall_einheit(eingabe),
            "cv.folds" => self.folds_einheit(eingabe, vorrat),
            "cv.partition" => self.partition_einheit(eingabe, vorrat),
            "cv.bootstrap" => self.bootstrap_einheit(eingabe, vorrat),
            "cv.makro_f1" => self.makro_einheit(eingabe, vorrat),
            "cv.s1" => self.s1_einheit(eingabe, vorrat),
            "cv.block" => self.block_einheit(eingabe, vorrat),
            "cv3.lauf" => self.lauf_einheit(eingabe, vorrat),
            e if kennzahlen::pruefstand::ist_einheit(e) => {
                self.kennzahlen.fuehre_aus(e, eingabe, vorrat)
            }
            "cv.s1_katalog" => {
                let profil = texte_feld(eingabe, "profil")?;
                let namen: Vec<&str> = profil.iter().map(String::as_str).collect();
                Ok(katalog_als_wert(&katalog_k1_k2(&namen)))
            }
            "cv.s1_optimiere" => s1_optimiere_einheit(eingabe),
            andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
        }
    }
}

/// Die Goldzeilen in Reihenfolge der Wahrheit; mit `ids` nur diese.
fn auswahl_zeilen<'a>(zeilen: &'a [Zeile], eingabe: &Wert) -> Ergebnis<Vec<&'a Zeile>> {
    match eingabe.feld("ids") {
        None | Some(Wert::Null) => Ok(zeilen.iter().collect()),
        Some(_) => {
            let ids: std::collections::HashSet<String> =
                texte_feld(eingabe, "ids")?.into_iter().collect();
            Ok(zeilen
                .iter()
                .filter(|z| ids.contains(&z.chunk_id))
                .collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn liste(werte: &[Wert]) -> Wert {
        Wert::Liste(werte.to_vec())
    }

    #[test]
    fn zufall_einheit_folgt_cpython() {
        let ops = liste(&[
            Wert::Tupel(vec![text("random")]),
            Wert::Tupel(vec![text("getrandbits"), Wert::Int(32)]),
            Wert::Tupel(vec![
                text("randrange"),
                Wert::Int(5),
                Wert::Null,
                Wert::Int(1),
            ]),
            Wert::Tupel(vec![text("shuffle"), Wert::Int(4)]),
        ]);
        let aus = zufall_einheit(&Wert::abbild([("seed", Wert::Int(1)), ("ops", ops)])).unwrap();
        let soll = liste(&[
            Wert::Float(0.134_364_244_112_401_22),
            Wert::Int(3_639_700_191),
            Wert::Int(0),
            liste(&[Wert::Int(3), Wert::Int(1), Wert::Int(0), Wert::Int(2)]),
        ]);
        assert_eq!(aus, soll);
        let schlecht = liste(&[Wert::Tupel(vec![text("unbekannt")])]);
        assert!(
            zufall_einheit(&Wert::abbild([("seed", Wert::Int(1)), ("ops", schlecht)])).is_err()
        );
    }

    #[test]
    fn s1_einheiten_schlagen_in_der_tabelle_nach() {
        let kat = katalog_als_wert(&katalog_k1_k2(&["K2"]));
        let eintrag = |sigma: Option<f64>, ziel: f64| {
            let paar = |s: f64| Wert::Tupel(vec![text("K2_SIGMA"), Wert::Float(s)]);
            let werte: Vec<Wert> = sigma.map(paar).into_iter().collect();
            Wert::Tupel(vec![Wert::Tupel(werte), Wert::Float(ziel)])
        };
        let tabelle = liste(&[
            eintrag(None, -1.0),
            eintrag(Some(2.0), -2.0),
            eintrag(Some(2.5), -1.5),
            eintrag(Some(4.0), 0.0),
            eintrag(Some(5.0), -1.0),
        ]);
        let eingabe = Wert::abbild([("kat", kat.clone()), ("tabelle", tabelle)]);
        let aus = s1_optimiere_einheit(&eingabe).unwrap();
        assert_eq!(
            aus.feld("werte"),
            Some(&Wert::abbild([("K2_SIGMA", Wert::Float(4.0))]))
        );
        assert_eq!(aus.feld("auswertungen"), Some(&Wert::Int(5)));
        assert_eq!(aus.feld("ende"), Some(&text("fertig")));
        let luecke = liste(&[eintrag(None, -1.0)]);
        assert!(s1_optimiere_einheit(&Wert::abbild([("kat", kat), ("tabelle", luecke)])).is_err());
        let profil = Wert::abbild([("profil", liste(&[text("K1"), text("K2")]))]);
        let katalog = Zustand::default().fuehre_aus("cv.s1_katalog", &profil, &Vorrat::default());
        assert!(matches!(katalog.unwrap(), Wert::Abbild(p) if p.len() == 9));
    }
}

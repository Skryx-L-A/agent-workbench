//! The service object: create or open a world, apply actions, keep the store in step (contract section 10).

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use serde_json::{Value, json};
use welt::{Akteur, Handlung, Welt, Wirkung};

use crate::ablage::{self, Datei, FORMAT, KANAL, ORDNER, VERLAUF, WELT};
use crate::datei;
use crate::fehler::{AblageCode, Ablagefehler, Ausgang, Fehler, ablage as nein};
use crate::json::{self, akteur_aus, akteur_json, handlung_aus, handlung_json, objekt};

/// One world and its store. Only one service holds a store at a time (lock on the history).
///
/// The service is the only caller of the core: it reads the store, lets the core apply the action, writes every
/// touched file atomically, appends the history and only then answers. A refused action writes nothing.
pub struct Weltdienst {
    ordner: datei::Ordner,
    welt: Welt,
    nummer: u64,
    dateien: BTreeMap<String, Datei>,
    verlauf: File,
    gestoert: bool,
}

impl Weltdienst {
    /// Creates a new world in the folder `ordner`, which must not exist yet; its parent must exist.
    ///
    /// `wurzel` is the fixed root of the service, set by the caller (the connection in `dienst`), never by a request.
    /// `ordner` must lie below it. The root and every folder between it and `ordner` must belong to root or the
    /// service account and be writable neither for the group nor for others (contract 6.4).
    ///
    /// `eigner` is the uid of the service account; the caller measures it (its own effective uid). Every folder and
    /// file of the store must belong to it.
    ///
    /// # Errors
    ///
    /// [`Fehler::Abgelehnt`] with `kennung_ungueltig` if the core refuses the identifiers or the name;
    /// [`Fehler::Ablage`] with `ablage_vorhanden` if the folder exists, `ablage_ausserhalb` if it is not below the
    /// root, `ablage_eltern` for an unsafe parent, or another code of contract 10.5.
    pub fn anlegen(
        wurzel: &Path,
        ordner: &Path,
        eigner: u32,
        kennung: &str,
        name: &str,
        mensch: &str,
        hauptagent: &str,
    ) -> Result<Self, Fehler> {
        let welt = Welt::neu(kennung, name, mensch, hauptagent).map_err(Fehler::Abgelehnt)?;
        let soll = ablage::dateien(&welt);
        ablage::namen_pruefen(&soll)?;
        let ordner = datei::welt_anlegen(wurzel, ordner, eigner)?;
        for sub in ORDNER {
            datei::unterordner_anlegen(&ordner, sub)?;
        }
        let mut dateien = BTreeMap::new();
        for (pfad, inhalt) in soll {
            let d = Datei { stand: 1, inhalt };
            datei::schreiben(&ordner, &pfad, &ablage::bytes(&pfad, &d)?)?;
            dateien.insert(pfad, d);
        }
        let verlauf = datei::verlauf_anlegen(&ordner, VERLAUF)?;
        datei::sperren(&verlauf, VERLAUF)?;
        let zeile = zeile_bytes(&anlage_zeile(kennung, name, mensch, hauptagent))?;
        datei::anhaengen(&verlauf, VERLAUF, &zeile)?;
        Ok(Self {
            ordner,
            welt,
            nummer: 1,
            dateien,
            verlauf,
            gestoert: false,
        })
    }

    /// Opens the world in `ordner`: checks every folder and file, replays the history and restores the files of an
    /// action that was interrupted between writing its files and appending its history line.
    ///
    /// `wurzel` and `eigner` are as for [`Weltdienst::anlegen`]: the fixed root of the service and the uid of the
    /// service account, both set by the caller.
    ///
    /// # Errors
    ///
    /// [`Fehler::Ablage`] with a code of contract 10.5: a store folder outside the root, an unsafe parent, a
    /// missing, linked, foreign or wrongly moded path, a broken file, a history that does not replay, files that
    /// differ from the history beyond one interrupted action, or a store held by another service.
    pub fn oeffnen(wurzel: &Path, ordner: &Path, eigner: u32) -> Result<Self, Fehler> {
        let ordner = datei::welt_oeffnen(wurzel, ordner, eigner)?;
        for sub in ORDNER {
            datei::unterordner_pruefen(&ordner, sub)?;
        }
        let verlauf = datei::verlauf_oeffnen(&ordner, VERLAUF)?;
        datei::sperren(&verlauf, VERLAUF)?;
        let (welt, nummer) = nachspielen(&verlauf)?;
        let soll = ablage::dateien(&welt);
        ablage::namen_pruefen(&soll)?;
        let ist = vorhandene_dateien(&ordner)?;
        let dateien = abgleichen(&ordner, nummer, soll, ist)?;
        Ok(Self {
            ordner,
            welt,
            nummer,
            dateien,
            verlauf,
            gestoert: false,
        })
    }

    /// Applies one action of `akteur` and returns its effects once the store holds it.
    ///
    /// SECURITY (contract 5.3): the core trusts `akteur`. Only the service calls this, with the actor set from a
    /// measured origin (the peer check at the socket and the proof of the human for `Mensch` and `Admin`, the run
    /// ticket for `Agent`, the service itself for `System`), never from the text of a request.
    ///
    /// `erwartet` is the version the caller expects for the ticket the action names (contract 3.3, rule 10).
    ///
    /// # Errors
    ///
    /// [`Fehler::Abgelehnt`] if the core refuses; nothing is written. [`Fehler::Ablage`] with
    /// `ablage_namenskollision` before any write, or `ablage_schreiben` if a write failed: then the service takes no
    /// further action until the world is opened again, which restores the store from the history.
    pub fn handeln(
        &mut self,
        akteur: &Akteur,
        handlung: Handlung,
        erwartet: Option<u64>,
    ) -> Result<Vec<Wirkung>, Fehler> {
        if self.gestoert {
            return Err(Fehler::Ablage(Ablagefehler::neu(
                AblageCode::Schreiben,
                None,
                "Ein Schreiben ist gescheitert; die Welt muss neu geoeffnet werden",
            )));
        }
        let eintrag = handlung_json(&handlung);
        let mut neu = self.welt.clone();
        let wirkungen = neu
            .anwenden(akteur, handlung, erwartet)
            .map_err(Fehler::Abgelehnt)?;
        let n = self.nummer + 1;
        let soll = ablage::dateien(&neu);
        ablage::namen_pruefen(&soll)?;
        if let Some(weg) = self.dateien.keys().find(|p| !soll.contains_key(*p)) {
            return Err(Fehler::Ablage(Ablagefehler::neu(
                AblageCode::Abweichung,
                Some(weg.as_str()),
                "Die Handlung wuerde eine Datei entfernen",
            )));
        }
        let zeile = zeile_bytes(&handlungs_zeile(n, akteur, &eintrag, erwartet, &wirkungen))?;
        let mut schreiben = Vec::new();
        for (pfad, inhalt) in soll {
            if self.dateien.get(&pfad).is_none_or(|d| d.inhalt != inhalt) {
                let d = Datei { stand: n, inhalt };
                let b = ablage::bytes(&pfad, &d)?;
                schreiben.push((pfad, d, b));
            }
        }
        self.gestoert = true;
        for (pfad, _, b) in &schreiben {
            datei::schreiben(&self.ordner, pfad, b)?;
        }
        datei::anhaengen(&self.verlauf, VERLAUF, &zeile)?;
        self.gestoert = false;
        for (pfad, d, _) in schreiben {
            self.dateien.insert(pfad, d);
        }
        self.welt = neu;
        self.nummer = n;
        Ok(wirkungen)
    }

    /// The earliest wake time of a parked ticket (contract 5.5); the service sets its alarm to it.
    #[must_use]
    pub fn naechste_weckzeit(&self) -> Option<u64> {
        self.welt.naechste_weckzeit()
    }

    /// The world as the store holds it.
    #[must_use]
    pub fn welt(&self) -> &Welt {
        &self.welt
    }

    /// The number of the last line of the history; 1 right after creation.
    #[must_use]
    pub fn nummer(&self) -> u64 {
        self.nummer
    }
}

fn zeile_bytes(v: &Value) -> Ausgang<Vec<u8>> {
    match serde_json::to_vec(v) {
        Ok(mut aus) => {
            aus.push(b'\n');
            Ok(aus)
        }
        Err(e) => nein(AblageCode::Schreiben, Some(VERLAUF), e.to_string()),
    }
}

fn anlage_zeile(kennung: &str, name: &str, mensch: &str, hauptagent: &str) -> Value {
    json!({
        "nummer": 1,
        "format": FORMAT,
        "anlage": {"kennung": kennung, "name": name, "mensch": mensch, "hauptagent": hauptagent},
    })
}

fn handlungs_zeile(
    nummer: u64,
    akteur: &Akteur,
    handlung: &Value,
    erwartet: Option<u64>,
    wirkungen: &[Wirkung],
) -> Value {
    let ereignisse: Vec<Value> = wirkungen
        .iter()
        .filter_map(|w| match w {
            Wirkung::Verlauf {
                ticket,
                art,
                akteur,
            } => Some(json!({"ticket": ticket, "art": art, "akteur": akteur_json(akteur)})),
            _ => None,
        })
        .collect();
    json!({
        "nummer": nummer,
        "akteur": akteur_json(akteur),
        "handlung": handlung,
        "erwartet": erwartet,
        "ereignisse": ereignisse,
    })
}

/// Reads the history, cuts a torn last line and replays every line from the creation of the world. Each line must
/// be the line the replay writes again (same action, same expected version, same history events).
fn nachspielen(verlauf: &File) -> Ausgang<(Welt, u64)> {
    let roh = datei::verlauf_lesen(verlauf, VERLAUF)?;
    let ganz = roh.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    if ganz < roh.len() {
        // An append that was interrupted; its action was never answered.
        let laenge = u64::try_from(ganz).unwrap_or(u64::MAX);
        datei::abschneiden(verlauf, VERLAUF, laenge)?;
    }
    let mut zeilen = roh[..ganz].split(|b| *b == b'\n').filter(|z| !z.is_empty());
    let kaputt = |nummer: u64, text: String| {
        Ablagefehler::neu(
            AblageCode::Kaputt,
            Some(VERLAUF),
            format!("Zeile {nummer}: {text}"),
        )
    };
    let Some(erste) = zeilen.next() else {
        return nein(
            AblageCode::Kaputt,
            Some(VERLAUF),
            "Der Verlauf ist leer; die Anlage der Welt fehlt",
        );
    };
    let erste: Value = serde_json::from_slice(erste).map_err(|e| kaputt(1, e.to_string()))?;
    let mut welt = anlage_lesen(&erste).map_err(|e| match e {
        Lesefehler::Fassung(text) => Ablagefehler::neu(AblageCode::Fassung, Some(VERLAUF), text),
        Lesefehler::Kaputt(text) => kaputt(1, text),
    })?;
    let mut nummer = 1;
    for zeile in zeilen {
        nummer += 1;
        let gelesen: Value =
            serde_json::from_slice(zeile).map_err(|e| kaputt(nummer, e.to_string()))?;
        let (akteur, handlung, erwartet) =
            handlung_lesen(&gelesen, nummer).map_err(|text| kaputt(nummer, text))?;
        let eintrag = handlung_json(&handlung);
        let wirkungen = welt.anwenden(&akteur, handlung, erwartet).map_err(|a| {
            Ablagefehler::neu(
                AblageCode::Abweichung,
                Some(VERLAUF),
                format!("Zeile {nummer} spielt nicht nach: {a}"),
            )
        })?;
        if handlungs_zeile(nummer, &akteur, &eintrag, erwartet, &wirkungen) != gelesen {
            return nein(
                AblageCode::Abweichung,
                Some(VERLAUF),
                format!("Zeile {nummer} passt nicht zum Nachspielen"),
            );
        }
    }
    Ok((welt, nummer))
}

enum Lesefehler {
    Fassung(String),
    Kaputt(String),
}

fn anlage_lesen(v: &Value) -> Result<Welt, Lesefehler> {
    let kaputt = Lesefehler::Kaputt;
    let o = objekt(v, "Anlage").map_err(kaputt)?;
    if json::zahl(o, "nummer").map_err(kaputt)? != 1 {
        return Err(Lesefehler::Kaputt(
            "Die erste Zeile hat nicht die Nummer 1".to_owned(),
        ));
    }
    let format = json::zahl(o, "format").map_err(kaputt)?;
    if format != FORMAT {
        return Err(Lesefehler::Fassung(format!(
            "Format {format} ist unbekannt, erwartet {FORMAT}"
        )));
    }
    let a = objekt(json::feld(o, "anlage").map_err(kaputt)?, "Anlage").map_err(kaputt)?;
    let teile = (
        json::text(a, "kennung").map_err(kaputt)?,
        json::text(a, "name").map_err(kaputt)?,
        json::text(a, "mensch").map_err(kaputt)?,
        json::text(a, "hauptagent").map_err(kaputt)?,
    );
    if anlage_zeile(&teile.0, &teile.1, &teile.2, &teile.3) != *v {
        return Err(Lesefehler::Kaputt(
            "Die Anlage hat Felder ausserhalb der Form".to_owned(),
        ));
    }
    Welt::neu(&teile.0, &teile.1, &teile.2, &teile.3).map_err(|a| Lesefehler::Kaputt(a.to_string()))
}

fn handlung_lesen(v: &Value, nummer: u64) -> json::J<(Akteur, Handlung, Option<u64>)> {
    let o = objekt(v, "Zeile")?;
    if json::zahl(o, "nummer")? != nummer {
        return Err(format!("Die Nummer ist nicht {nummer}"));
    }
    let akteur = akteur_aus(json::feld(o, "akteur")?)?;
    let handlung = handlung_aus(json::feld(o, "handlung")?)?;
    let erwartet = json::oder_null(o, "erwartet", |e| {
        e.as_u64()
            .ok_or_else(|| "Feld erwartet ist keine Zahl ab 0".to_owned())
    })?;
    Ok((akteur, handlung, erwartet))
}

/// True for the name of a temporary file of an atomic write.
fn ist_zwischendatei(name: &str) -> bool {
    // exactly the lower-case ending the store writes; another spelling is no temporary file and stays an error
    name.starts_with('.') && name.as_bytes().ends_with(b".tmp")
}

/// Reads every file of the store, checked; removes temporary files of interrupted writes. An entry that does not
/// belong to the store is an error.
fn vorhandene_dateien(ordner: &datei::Ordner) -> Ausgang<BTreeMap<String, Datei>> {
    let mut pfade = Vec::new();
    for name in datei::eintraege(ordner, ".")? {
        if ist_zwischendatei(&name) {
            datei::entfernen(ordner, &name)?;
        } else if name == WELT || name == KANAL {
            pfade.push(name);
        } else if name != VERLAUF && !ORDNER.contains(&name.as_str()) {
            return nein(
                AblageCode::Kaputt,
                Some(name.as_str()),
                "Der Eintrag gehoert nicht zur Ablage",
            );
        }
    }
    for sub in ORDNER {
        for name in datei::eintraege(ordner, sub)? {
            let rel = format!("{sub}/{name}");
            if ist_zwischendatei(&name) {
                datei::entfernen(ordner, &rel)?;
            } else {
                pfade.push(rel);
            }
        }
    }
    let mut aus = BTreeMap::new();
    for rel in pfade {
        let roh = datei::lesen(ordner, &rel)?;
        let d = ablage::datei_lesen(&rel, &roh)?;
        aus.insert(rel, d);
    }
    Ok(aus)
}

/// Compares the files on disk with the replayed world after history line `nummer`.
///
/// A file with stamp `nummer + 1` belongs to the interrupted action: it is written again from the replay (stamp
/// `nummer`) or removed. Every other file must carry a stamp up to `nummer` and the replayed content.
fn abgleichen(
    ordner: &datei::Ordner,
    nummer: u64,
    soll: BTreeMap<String, Value>,
    mut ist: BTreeMap<String, Datei>,
) -> Ausgang<BTreeMap<String, Datei>> {
    let abweichung =
        |pfad: &str, text: &str| nein::<()>(AblageCode::Abweichung, Some(pfad), text.to_owned());
    let mut aus = BTreeMap::new();
    for (pfad, inhalt) in soll {
        match ist.remove(&pfad) {
            Some(d) if d.stand == nummer + 1 => {
                let neu = Datei {
                    stand: nummer,
                    inhalt,
                };
                datei::schreiben(ordner, &pfad, &ablage::bytes(&pfad, &neu)?)?;
                aus.insert(pfad, neu);
            }
            Some(d) if d.stand <= nummer && d.inhalt == inhalt => {
                aus.insert(pfad, d);
            }
            Some(_) => abweichung(&pfad, "Die Datei weicht vom Verlauf ab")?,
            None => abweichung(&pfad, "Die Datei fehlt, der Verlauf nennt sie")?,
        }
    }
    for (pfad, d) in ist {
        if d.stand == nummer + 1 {
            datei::entfernen(ordner, &pfad)?;
        } else {
            abweichung(&pfad, "Die Datei steht in keinem Eintrag des Verlaufs")?;
        }
    }
    Ok(aus)
}

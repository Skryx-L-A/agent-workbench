//! The watch in operation over the file system (contract `kosten-auswertung`, section 15.2): the caller (the service)
//! calls [`Wache::takt`] every [`TAKT_MS`] and [`Wache::fenster`] when the month changes; the watch reads the chain and
//! hands every line exactly once, in the order of the chain, to the pure [`Wachkern`].
//!
//! At the start and after every move of the window it checks the whole source `gateway` like the command. In between it
//! reads only the bytes appended since the last reading, only whole lines with LF, and each new line must name the
//! sha256 of the line before it in `vorher`. The watch reads no clock and never writes; a failure never stops a run, it
//! only changes the disturbance of the message.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::datei::{self, Ende, GEAENDERT, monatsdatei};
use crate::kern::aufruf::Monat;
use crate::kern::betrieb::Wachkern;
use crate::kern::{Einstellung, Kettenfehler};

/// The interval of the reading in ms (section 15.2; derived, OPEN 10).
pub const TAKT_MS: u64 = 5000;

/// Why a reading between two checks stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Halt {
    /// The folder or a file could not be read: a passing disturbance.
    Lesen,
    /// The chain broke after the check: file and line.
    Bruch(String, Option<u64>),
}

/// The watch of one chain folder.
#[derive(Debug, Clone)]
pub struct Wache {
    ordner: PathBuf,
    kette: String,
    kern: Wachkern,
    stelle: Option<Ende>,
}

impl Wache {
    /// A watch over the folder of the chain `ordner`; `kette` names the chain for the core (the service gives `""`).
    /// Nothing is read yet.
    #[must_use]
    pub fn neu(
        ordner: &Path,
        kette: &str,
        einstellung: Result<Einstellung, String>,
        von: Monat,
        bis: Monat,
    ) -> Self {
        Self {
            ordner: ordner.to_owned(),
            kette: kette.to_owned(),
            kern: Wachkern::neu(einstellung, von, bis),
            stelle: None,
        }
    }

    /// The core, for the message and the due chain lines.
    #[must_use]
    pub fn kern(&self) -> &Wachkern {
        &self.kern
    }

    /// Checks the whole source and gives its lines to the core; lines taken before are passed over by the core.
    pub fn pruefen(&mut self) {
        if !self.kern.zaehlt() {
            return;
        }
        let kern = &mut self.kern;
        let kette = self.kette.as_str();
        let ergebnis =
            datei::pruefen_und_lesen(&self.ordner, &mut |d, n, w| kern.zeile(kette, d, n, w));
        match ergebnis {
            Ok(ende) => {
                self.kern.gelesen(true);
                self.stelle = Some(ende);
            }
            Err(Kettenfehler::OrdnerFehlt) => {
                self.kern.gelesen(false);
                self.stelle = None;
            }
            Err(Kettenfehler::Bruch {
                datei,
                grund,
                zeile,
            }) => {
                self.kern.bruch(&datei, &grund, zeile);
                self.stelle = None;
            }
        }
    }

    /// One beat: without a place yet the whole check, else the lines appended since the last reading.
    pub fn takt(&mut self) {
        if !self.kern.zaehlt() {
            return;
        }
        let Some(mut stelle) = self.stelle.clone() else {
            self.pruefen();
            return;
        };
        let ergebnis = weiterlesen(&self.ordner, &self.kette, &mut self.kern, &mut stelle);
        self.stelle = Some(stelle);
        match ergebnis {
            Ok(()) => self.kern.gelesen(true),
            Err(Halt::Lesen) => self.kern.gelesen(false),
            Err(Halt::Bruch(datei, zeile)) => self.kern.bruch(&datei, GEAENDERT, zeile),
        }
    }

    /// Moves the window (the month of the service changed) and checks the whole source again (section 15.2).
    pub fn fenster(&mut self, von: Monat, bis: Monat) {
        self.kern.fenster(von, bis);
        self.pruefen();
    }

    /// The content of the message `Budgetwarnungen` without `art` and `t`, or `None`.
    #[must_use]
    pub fn meldung(&self) -> Option<Value> {
        self.kern.meldung()
    }
}

/// Reads the lines after `stelle` from the month files of `ordner`, in the order of the file names, and moves `stelle`
/// after each line given to `kern`. A last line without LF is not read yet.
fn weiterlesen(
    ordner: &Path,
    kette: &str,
    kern: &mut Wachkern,
    stelle: &mut Ende,
) -> Result<(), Halt> {
    let eintraege = fs::read_dir(ordner).map_err(|_| Halt::Lesen)?;
    let mut namen: Vec<String> = eintraege
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| monatsdatei(n))
        .filter(|n| stelle.datei.as_ref().is_none_or(|d| n >= d))
        .collect();
    namen.sort();
    for name in namen {
        let eigene = stelle.datei.as_deref() == Some(name.as_str());
        let (mut nummer, mut versatz) = if eigene {
            (stelle.nummer, stelle.versatz)
        } else {
            (0, 0)
        };
        let mut datei = File::open(ordner.join(&name)).map_err(|_| Halt::Lesen)?;
        let laenge = datei.metadata().map_err(|_| Halt::Lesen)?.len();
        if laenge < versatz {
            return Err(Halt::Bruch(name, None));
        }
        datei
            .seek(SeekFrom::Start(versatz))
            .map_err(|_| Halt::Lesen)?;
        let mut leser = BufReader::new(datei);
        let mut roh = Vec::new();
        loop {
            roh.clear();
            let n = leser.read_until(b'\n', &mut roh).map_err(|_| Halt::Lesen)?;
            if n == 0 {
                break;
            }
            if roh.last() != Some(&b'\n') {
                // the writer has not finished the line; it is read in a later beat, and no later file comes first
                return Ok(());
            }
            roh.pop();
            nummer += 1;
            versatz += u64::try_from(n).unwrap_or(u64::MAX);
            let Ok(wert) = serde_json::from_slice::<Value>(&roh) else {
                return Err(Halt::Bruch(name, Some(nummer)));
            };
            let erwartet = stelle
                .letzte
                .as_deref()
                .unwrap_or(formate::kette::NULL_HASH);
            if wert.get("vorher").and_then(Value::as_str) != Some(erwartet) {
                return Err(Halt::Bruch(name, Some(nummer)));
            }
            kern.zeile(kette, &name, nummer, &wert);
            *stelle = Ende {
                datei: Some(name.clone()),
                nummer,
                versatz,
                letzte: Some(formate::kette::sha256_hex(&roh)),
            };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};

    use super::Wache;
    use crate::kern::aufruf::Monat;
    use crate::kern::{Budget, Einstellung, Ziel};

    /// A fresh folder of its own for one test.
    fn ordner(name: &str) -> PathBuf {
        let o = std::env::temp_dir().join(format!("kosten-wache-{}-{name}", std::process::id()));
        if o.exists() {
            fs::remove_dir_all(&o).expect("alter Ordner entfernt");
        }
        fs::create_dir_all(&o).expect("Ordner angelegt");
        o
    }

    fn einstellung() -> Einstellung {
        Einstellung {
            an: true,
            budgets: vec![Budget {
                ziel: Ziel::Projekt("p-eins".to_owned()),
                grenze: 10,
            }],
            kunden: BTreeMap::new(),
            waehrung: Some("EUR".to_owned()),
            einheit: Some(9),
        }
    }

    /// Appends one line of the chain with `vorher` and hands back its sha256.
    fn anhaengen(ordner: &Path, vorher: &str, kosten: u64, sekunde: u32) -> String {
        let wert = json!({"aktionsname": "modellweg.aufruf", "fassung": 2, "ergebnis": "weitergereicht",
            "startlast": false, "zeit": format!("2026-12-01T00:00:{sekunde:02}.000Z"), "sitzung": "s-1",
            "projekt": "p-eins", "route": "lokal-beispiel", "kosten": kosten, "waehrung": "EUR", "einheit": 9,
            "vorher": vorher});
        let text = formate::kette::kanonisch(&wert).expect("kanonisch");
        let mut d = OpenOptions::new()
            .create(true)
            .append(true)
            .open(ordner.join("gateway-2026-12.jsonl"))
            .expect("Datei");
        d.write_all(format!("{text}\n").as_bytes())
            .expect("schreiben");
        formate::kette::sha256_hex(text.as_bytes())
    }

    fn monat() -> Monat {
        Monat::lesen("2026-12").expect("Monat")
    }

    #[test]
    fn neue_zeilen_zaehlen_einmal_und_ein_falsches_vorher_bricht() {
        let o = ordner("takt");
        let mut w = Wache::neu(&o, "", Ok(einstellung()), monat(), monat());
        // the folder holds no file yet: an empty chain, no disturbance
        w.takt();
        assert_eq!(w.meldung().expect("Meldung")["stoerung"], Value::Null);
        let erste = anhaengen(&o, formate::kette::NULL_HASH, 6, 1);
        w.takt();
        assert_eq!(w.meldung().expect("Meldung")["warnungen"], json!([]));
        let zweite = anhaengen(&o, &erste, 5, 2);
        w.takt();
        w.takt();
        let m = w.meldung().expect("Meldung");
        assert_eq!(m["warnungen"].as_array().map(Vec::len), Some(1));
        assert_eq!(m["warnungen"][0]["zeile"], json!(2));
        assert_eq!(m["warnungen"][0]["summe"], json!("11"));
        // a line that does not name the line before it breaks the chain; the warning stays
        anhaengen(&o, &erste, 1, 3);
        w.takt();
        let m = w.meldung().expect("Meldung");
        assert_eq!(m["stoerung"]["code"], json!("ka.kette_bruch"));
        assert_eq!(m["stoerung"]["bruch"]["zeile"], json!(3));
        assert_eq!(m["warnungen"].as_array().map(Vec::len), Some(1));
        assert_ne!(erste, zweite);
        fs::remove_dir_all(&o).expect("Ordner entfernt");
    }

    #[test]
    fn eine_halbe_zeile_wartet() {
        // The lines of these tests are not the closed form of `modellweg.aufruf`, so they come only after the whole
        // check of the empty chain; the check itself is the one of the command (`datei::pruefen_und_lesen`).
        let o = ordner("halb");
        let mut w = Wache::neu(&o, "", Ok(einstellung()), monat(), monat());
        w.takt();
        let erste = anhaengen(&o, formate::kette::NULL_HASH, 11, 1);
        w.takt();
        let vorher = w.meldung().expect("Meldung");
        assert_eq!(vorher["warnungen"].as_array().map(Vec::len), Some(1));
        let mut d = OpenOptions::new()
            .append(true)
            .open(o.join("gateway-2026-12.jsonl"))
            .expect("Datei");
        d.write_all(b"{\"halb\":").expect("schreiben");
        w.takt();
        assert_eq!(w.meldung().expect("Meldung"), vorher, "a half line waits");
        assert_ne!(erste, "");
        fs::remove_dir_all(&o).expect("Ordner entfernt");
    }

    #[test]
    fn ein_fehlender_ordner_stoert_voruebergehend() {
        let o = ordner("fehlt").join("nicht-da");
        let mut w = Wache::neu(&o, "", Ok(einstellung()), monat(), monat());
        w.takt();
        assert_eq!(
            w.meldung().expect("Meldung")["stoerung"],
            json!({"code": "ka.protokoll_fehlt"})
        );
        fs::create_dir_all(&o).expect("Ordner angelegt");
        w.takt();
        assert_eq!(w.meldung().expect("Meldung")["stoerung"], Value::Null);
        fs::remove_dir_all(o.parent().expect("Eltern")).expect("Ordner entfernt");
    }
}

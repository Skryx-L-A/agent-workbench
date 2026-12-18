//! [`Umgebung`] over the file system (contract `kosten-auswertung`, sections 3.3 and 8).
//!
//! The chain: first `formate::kette::pruefe_quelle` over the source `gateway` (all months, with anchors), then the
//! month files are read again in the same order. Each line read must name the sha256 of the line before it in `vorher`,
//! and the last line read must be the last line of the check, with as many lines. So the lines shown are the lines that
//! were checked; a file changed in between ends with the reason [`GEAENDERT`].
//!
//! The export: a new file `<datei>.neu` with the rights 0600 (Unix), written and synced, then linked to `<datei>`
//! without replacing (`hard_link` fails when the name exists) and the new name removed. When `<datei>.neu` exists
//! already, nothing is written.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use serde_json::Value;

use crate::kern::{Einstellung, Kettenfehler, Umgebung};

/// The reason of the break when the files changed between the check and the reading.
pub const GEAENDERT: &str = "geaendert_nach_pruefung";

/// The source of the cost lines.
const QUELLE: &str = "gateway";

/// True for a month file `gateway-JJJJ-MM.jsonl` with a month from 01 to 12.
#[must_use]
pub fn monatsdatei(name: &str) -> bool {
    name.strip_prefix("gateway-")
        .and_then(|r| r.strip_suffix(".jsonl"))
        .and_then(crate::kern::aufruf::Monat::lesen)
        .is_some()
}

/// The file system with a given setting.
#[derive(Debug, Clone)]
pub struct DateiUmgebung {
    einstellung: Result<Einstellung, String>,
}

impl DateiUmgebung {
    /// An environment that gives `einstellung` as the setting.
    #[must_use]
    pub fn neu(einstellung: Result<Einstellung, String>) -> Self {
        Self { einstellung }
    }
}

/// A break with the reason [`GEAENDERT`].
fn geaendert(datei: &str, zeile: Option<u64>) -> Kettenfehler {
    Kettenfehler::Bruch {
        datei: datei.to_owned(),
        grund: GEAENDERT.to_owned(),
        zeile,
    }
}

impl Umgebung for DateiUmgebung {
    fn einstellung(&mut self) -> Result<Einstellung, String> {
        self.einstellung.clone()
    }

    fn export_vorhanden(&mut self, pfad: &str) -> bool {
        fs::symlink_metadata(pfad).is_ok()
    }

    fn kette(
        &mut self,
        ordner: &str,
        sicht: &mut dyn FnMut(&str, u64, &Value),
    ) -> Result<(), Kettenfehler> {
        pruefen_und_lesen(Path::new(ordner), sicht).map(|_| ())
    }

    fn export_schreiben(&mut self, pfad: &str, inhalt: &str) -> bool {
        let neu = format!("{pfad}.neu");
        let mut optionen = OpenOptions::new();
        optionen.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            optionen.mode(0o600);
        }
        let Ok(mut datei) = optionen.open(&neu) else {
            return false;
        };
        let geschrieben = datei
            .write_all(inhalt.as_bytes())
            .and_then(|()| datei.sync_all());
        drop(datei);
        let gelinkt = geschrieben.and_then(|()| fs::hard_link(&neu, pfad));
        let _ = fs::remove_file(&neu);
        gelinkt.is_ok()
    }
}

/// Reads the month files `namen` of `ordner` again after the check and shows each line to `sicht`. `zeilen` and `letzte`
/// are the count and the sha256 of the last line from the check. It reads at most `zeilen` lines; a line that does not
/// name the sha256 of the line before it in `vorher`, a different count or a different last line ends with [`GEAENDERT`].
#[cfg(test)]
fn nachlesen(
    ordner: &Path,
    namen: &[String],
    zeilen: u64,
    letzte: Option<&str>,
    sicht: &mut dyn FnMut(&str, u64, &Value),
) -> Result<(), Kettenfehler> {
    nachlesen_bis(ordner, namen, zeilen, letzte, sicht).map(|_| ())
}

/// Where reading the checked chain stopped: the last file read, its lines and bytes read, and the sha256 of the last
/// line. The watch in operation goes on from here (contract section 15.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ende {
    /// The last month file read, or `None` without a file.
    pub datei: Option<String>,
    /// The lines read from that file.
    pub nummer: u64,
    /// The bytes read from that file.
    pub versatz: u64,
    /// The sha256 of the last line, or `None` without a line.
    pub letzte: Option<String>,
}

/// Reads the checked chain like `nachlesen` and also hands back where it stopped.
fn nachlesen_bis(
    ordner: &Path,
    namen: &[String],
    zeilen: u64,
    letzte: Option<&str>,
    sicht: &mut dyn FnMut(&str, u64, &Value),
) -> Result<Ende, Kettenfehler> {
    let mut gelesen: u64 = 0;
    let mut vorige: Option<String> = None;
    let mut letzte_datei = String::new();
    let mut ende = Ende {
        datei: None,
        nummer: 0,
        versatz: 0,
        letzte: None,
    };
    for name in namen {
        if gelesen == zeilen {
            break;
        }
        letzte_datei.clone_from(name);
        let datei = File::open(ordner.join(name)).map_err(|_| geaendert(name, None))?;
        let mut leser = BufReader::new(datei);
        let mut nummer: u64 = 0;
        let mut versatz: u64 = 0;
        let mut roh = Vec::new();
        ende.datei = Some(name.clone());
        ende.nummer = 0;
        ende.versatz = 0;
        while gelesen < zeilen {
            roh.clear();
            let n = leser
                .read_until(b'\n', &mut roh)
                .map_err(|_| geaendert(name, None))?;
            if n == 0 {
                break;
            }
            nummer += 1;
            versatz += u64::try_from(n).unwrap_or(u64::MAX);
            if roh.pop() != Some(b'\n') {
                return Err(geaendert(name, Some(nummer)));
            }
            let wert: Value =
                serde_json::from_slice(&roh).map_err(|_| geaendert(name, Some(nummer)))?;
            if let Some(v) = &vorige
                && wert.get("vorher").and_then(Value::as_str) != Some(v.as_str())
            {
                return Err(geaendert(name, Some(nummer)));
            }
            sicht(name, nummer, &wert);
            vorige = Some(formate::kette::sha256_hex(&roh));
            gelesen += 1;
            ende.nummer = nummer;
            ende.versatz = versatz;
        }
    }
    if gelesen != zeilen || vorige.as_deref() != letzte {
        return Err(geaendert(&letzte_datei, None));
    }
    ende.letzte = vorige;
    Ok(ende)
}

/// Checks the whole source `gateway` in `ordner` like the command and shows every line to `sicht` (contract section
/// 15.2, start of the watch). Hands back where reading stopped.
///
/// # Errors
/// A missing folder or a break, as [`Umgebung::kette`].
pub fn pruefen_und_lesen(
    ordner: &Path,
    sicht: &mut dyn FnMut(&str, u64, &Value),
) -> Result<Ende, Kettenfehler> {
    let Ok(eintraege) = fs::read_dir(ordner) else {
        return Err(Kettenfehler::OrdnerFehlt);
    };
    let mut namen: Vec<String> = eintraege
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| monatsdatei(n))
        .collect();
    namen.sort();
    let pruefung = formate::kette::pruefe_quelle(ordner, QUELLE, formate::kette::NULL_HASH, None)
        .map_err(|f| geaendert(&f.code(), None))?;
    if let Some(b) = pruefung.bruch {
        return Err(Kettenfehler::Bruch {
            datei: b.datei,
            grund: b.grund,
            zeile: b.zeile,
        });
    }
    nachlesen_bis(
        ordner,
        &namen,
        pruefung.zeilen,
        pruefung.letzte.as_deref(),
        sicht,
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::Value;

    use super::{GEAENDERT, nachlesen};
    use crate::kern::Kettenfehler;

    /// A fresh folder with one month file of two lines; the second names the sha256 of the first in `vorher`. Hands back
    /// the folder, the name of the file and the sha256 of both lines.
    fn zwei_zeilen(name: &str) -> (PathBuf, String, String, String) {
        let ordner =
            std::env::temp_dir().join(format!("kosten-nachlesen-{}-{name}", std::process::id()));
        if ordner.exists() {
            fs::remove_dir_all(&ordner).expect("alter Ordner entfernt");
        }
        fs::create_dir_all(&ordner).expect("Ordner angelegt");
        let erste = "{\"n\":1}".to_owned();
        let sha_erste = formate::kette::sha256_hex(erste.as_bytes());
        let zweite = format!("{{\"n\":2,\"vorher\":\"{sha_erste}\"}}");
        let sha_zweite = formate::kette::sha256_hex(zweite.as_bytes());
        let datei = "gateway-2026-12.jsonl".to_owned();
        fs::write(ordner.join(&datei), format!("{erste}\n{zweite}\n")).expect("Datei");
        (ordner, datei, sha_erste, sha_zweite)
    }

    /// Runs [`nachlesen`] and hands back the result and the numbers of the lines shown.
    fn lauf(
        ordner: &Path,
        datei: &str,
        zeilen: u64,
        letzte: Option<&str>,
    ) -> (Result<(), Kettenfehler>, Vec<u64>) {
        let mut gezeigt = Vec::new();
        let ergebnis = nachlesen(
            ordner,
            &[datei.to_owned()],
            zeilen,
            letzte,
            &mut |_, n, _: &Value| gezeigt.push(n),
        );
        (ergebnis, gezeigt)
    }

    fn bruch(datei: &str) -> Result<(), Kettenfehler> {
        Err(Kettenfehler::Bruch {
            datei: datei.to_owned(),
            grund: GEAENDERT.to_owned(),
            zeile: None,
        })
    }

    #[test]
    fn liest_nur_die_gepruefte_zahl() {
        // The file grew after the check: one line checked, two in the file. Only the checked line counts.
        let (ordner, datei, sha_erste, _) = zwei_zeilen("gewachsen");
        assert_eq!(
            lauf(&ordner, &datei, 1, Some(&sha_erste)),
            (Ok(()), vec![1])
        );
        fs::remove_dir_all(&ordner).expect("Ordner entfernt");
    }

    #[test]
    fn andere_zahl_oder_letzte_zeile_bricht() {
        let (ordner, datei, sha_erste, sha_zweite) = zwei_zeilen("geschrumpft");
        assert_eq!(
            lauf(&ordner, &datei, 2, Some(&sha_zweite)),
            (Ok(()), vec![1, 2])
        );
        // Fewer lines than checked, the last one the same.
        assert_eq!(
            lauf(&ordner, &datei, 3, Some(&sha_zweite)),
            (bruch(&datei), vec![1, 2])
        );
        // As many lines as checked, another last line.
        assert_eq!(
            lauf(&ordner, &datei, 2, Some(&sha_erste)),
            (bruch(&datei), vec![1, 2])
        );
        fs::remove_dir_all(&ordner).expect("Ordner entfernt");
    }
}

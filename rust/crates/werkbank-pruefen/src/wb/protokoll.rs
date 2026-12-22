//! `wb protokoll einsicht|abholen|export` (contract `rust/spec/paket`, part "wb protokoll"; contract `stelle`, version 2, section 4.6,
//! addendum 18.12.2026): a person with the role `einsicht` looks into one month of one source of the audit chain through the decision
//! point. `wb` is a client of the kind `konsole`: the point measures the account of the process on its channel `stelle-konsole` and
//! takes the person from it, so `wb` sends no proof and no name.
//!
//! - `einsicht <quelle> <monat> [--zweck <z>] --ordner <pfad>`: `einsicht.anfragen`. With the rule `rolle` the point answers with the
//!   lines of the month; `wb` writes them to stdout as they are. With `rolle-vier-augen` the point opens a request; `wb` names it on
//!   stderr and ends with 75, and the person picks the lines up after a second person confirmed it.
//! - `abholen <antrag> --ordner <pfad>`: `antrag.ergebnis`, the pick-up of a confirmed request, once.
//! - `export …` with the arguments of `einsicht` or `abholen` (`export --antrag <antrag> --ordner <pfad>`): the same, but `wb` first
//!   checks the lines as one chain (`formate::kette::pruefe_quelle`) and writes them only when the chain is whole; a broken chain
//!   writes nothing to stdout.
//!
//! `--ordner` is the folder of the socket of the channel; the expected owner of the point is the owner of that folder, which nobody
//! else may write. The call is built for Unix; under Windows it ends with 2 (OPEN in the contract).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Ende;
use crate::bewerte::{Ergebnis, Strom};

/// The name of the channel of the console at the point.
pub const KANAL: &str = "stelle-konsole";

/// The largest answer of the point in bytes (contract `stelle`, section 13.3), plus its LF.
pub const ANTWORT_MAX: usize = 2_097_152 + 1;

/// The sources of the chain (contract 5).
const QUELLEN: [&str; 4] = ["gateway", "stelle", "brain", "halter"];

/// A connection to the point: one frame out, one answer line back.
pub trait Kanal {
    /// Sends `rahmen` (one line with LF) and returns the answer line without LF.
    ///
    /// # Errors
    /// The fixed code of the failure (`pk.*` of `peerkanal`, `wb.protokoll_ordner_unsicher`, `wb.protokoll_antwort_ungueltig`).
    fn frage(&self, rahmen: &[u8]) -> Result<Vec<u8>, String>;
}

/// What the call asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Frage {
    /// `einsicht.anfragen`.
    Einsicht {
        quelle: String,
        monat: String,
        zweck: Option<String>,
    },
    /// `antrag.ergebnis`.
    Abholen { antrag: String },
}

/// The parsed call.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Aufruf {
    frage: Frage,
    export: bool,
    ordner: PathBuf,
}

fn ist_monat(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 7
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && matches!((b[5], b[6]), (b'0', b'1'..=b'9') | (b'1', b'0'..=b'2'))
}

/// A key `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn ist_kennung(t: &str) -> bool {
    let b = t.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// A request `^an-[0-9]{1,15}-[1-9][0-9]{0,9}$`.
fn ist_antrag(t: &str) -> bool {
    let Some(rest) = t.strip_prefix("an-") else {
        return false;
    };
    let Some((zeit, n)) = rest.split_once('-') else {
        return false;
    };
    (1..=15).contains(&zeit.len())
        && zeit.bytes().all(|c| c.is_ascii_digit())
        && (1..=10).contains(&n.len())
        && n.bytes().all(|c| c.is_ascii_digit())
        && !n.starts_with('0')
}

/// Reads the call strictly: every option once, nothing unknown.
fn lesen(argumente: &[&str]) -> Option<Aufruf> {
    let (export, rest) = match argumente.split_first()? {
        (&"einsicht" | &"abholen", rest) => (false, rest),
        (&"export", rest) => (true, rest),
        _ => return None,
    };
    let abholen = argumente[0] == "abholen";
    let mut frei = Vec::new();
    let (mut zweck, mut ordner, mut antrag) = (None, None, None);
    let mut i = 0;
    while i < rest.len() {
        let ziel = match rest[i] {
            "--zweck" => &mut zweck,
            "--ordner" => &mut ordner,
            "--antrag" if export => &mut antrag,
            t if t.starts_with("--") => return None,
            t => {
                frei.push(t);
                i += 1;
                continue;
            }
        };
        let wert: &str = rest.get(i + 1).copied()?;
        if ziel.replace(wert).is_some() {
            return None;
        }
        i += 2;
    }
    let ordner = PathBuf::from(ordner?);
    if !ordner.is_absolute() {
        return None;
    }
    let gesucht: Option<&str> = match (abholen, antrag, frei.as_slice()) {
        (true, None, [a]) => Some(a),
        (false, Some(a), []) => Some(a),
        _ => None,
    };
    let frage = match (gesucht, frei.as_slice()) {
        (Some(a), _) if zweck.is_none() && ist_antrag(a) => Frage::Abholen {
            antrag: a.to_owned(),
        },
        (None, [quelle, monat]) if !abholen && antrag.is_none() => {
            if !(QUELLEN.contains(quelle) && ist_monat(monat) && zweck.is_none_or(ist_kennung)) {
                return None;
            }
            Frage::Einsicht {
                quelle: (*quelle).to_owned(),
                monat: (*monat).to_owned(),
                zweck: zweck.map(str::to_owned),
            }
        }
        _ => return None,
    };
    Some(Aufruf {
        frage,
        export,
        ordner,
    })
}

fn fehler(rc: u8, zeile: String) -> Ergebnis {
    Ergebnis {
        rc,
        strom: Strom::Stderr,
        zeilen: vec![zeile],
    }
}

/// The frame of the question; `nonce` is 32 hex digits, used once.
fn rahmen(frage: &Frage, nonce: &str) -> Vec<u8> {
    let wert = match frage {
        Frage::Einsicht {
            quelle,
            monat,
            zweck,
        } => json!({"vorgang": "einsicht.anfragen",
            "eingabe": {"monat": monat, "nonce": nonce, "quelle": quelle, "zweck": zweck}}),
        Frage::Abholen { antrag } => {
            json!({"vorgang": "antrag.ergebnis", "eingabe": {"antrag": antrag}})
        }
    };
    let mut b = wert.to_string().into_bytes();
    b.push(b'\n');
    b
}

/// The source and the month a question names, for the check of the export; for a pick-up from the answer.
fn quelle_und_monat(a: &Value) -> Option<(String, String)> {
    let quelle = a.get("quelle")?.as_str().filter(|q| QUELLEN.contains(q))?;
    let monat = a.get("monat")?.as_str().filter(|m| ist_monat(m))?;
    Some((quelle.to_owned(), monat.to_owned()))
}

/// Runs `wb protokoll …` (without `protokoll`) against `kanal` from [`Echt`] or a test; `nonce` gives 32 hex digits.
#[must_use]
pub fn ausfuehren_mit(
    argumente: &[&str],
    kanal: &dyn Fn(&Path) -> Box<dyn Kanal>,
    nonce: &dyn Fn() -> Option<String>,
) -> Ergebnis {
    let Some(aufruf) = lesen(argumente) else {
        return Ende::Aufruf.ergebnis();
    };
    let Some(n) = nonce().filter(|n| n.len() == 32 && n.bytes().all(|c| c.is_ascii_hexdigit()))
    else {
        return fehler(70, "wb.protokoll_zufall_fehlt".to_owned());
    };
    let antwort = match kanal(&aufruf.ordner).frage(&rahmen(&aufruf.frage, &n)) {
        Ok(a) => a,
        Err(code) => return fehler(69, format!("wb.protokoll_stelle_nicht_erreichbar {code}")),
    };
    let Ok(a) = serde_json::from_slice::<Value>(&antwort) else {
        return fehler(70, "wb.protokoll_antwort_ungueltig".to_owned());
    };
    match (a.get("ok"), a.get("ergebnis").and_then(Value::as_str)) {
        (Some(Value::Bool(false)), _) => {
            let code = a.get("code").and_then(Value::as_str).unwrap_or_default();
            if code.starts_with("stelle.") && code.len() <= 64 && code.is_ascii() {
                fehler(1, format!("wb.protokoll_abgelehnt {code}"))
            } else {
                fehler(70, "wb.protokoll_antwort_ungueltig".to_owned())
            }
        }
        (Some(Value::Bool(true)), Some("antrag_offen")) => {
            let antrag = a
                .get("antrag")
                .and_then(Value::as_str)
                .filter(|t| ist_antrag(t));
            let frist = a.get("frist_bis_ms").and_then(Value::as_i64);
            match (antrag, frist) {
                (Some(antrag), Some(frist)) => {
                    fehler(75, format!("wb.protokoll_antrag_offen {antrag} {frist}"))
                }
                _ => fehler(70, "wb.protokoll_antwort_ungueltig".to_owned()),
            }
        }
        (Some(Value::Bool(true)), Some("einsicht_erlaubt")) => {
            let zeilen: Option<Vec<String>> = a
                .get("zeilen")
                .and_then(Value::as_array)
                .and_then(|l| l.iter().map(|z| z.as_str().map(str::to_owned)).collect());
            let (Some(zeilen), Some((quelle, monat))) = (zeilen, quelle_und_monat(&a)) else {
                return fehler(70, "wb.protokoll_antwort_ungueltig".to_owned());
            };
            if aufruf.export
                && let Err(grund) = kette_pruefen(&quelle, &monat, &zeilen)
            {
                return fehler(1, format!("wb.protokoll_kette_gebrochen {grund}"));
            }
            Ergebnis {
                rc: 0,
                strom: Strom::Stdout,
                zeilen,
            }
        }
        _ => fehler(70, "wb.protokoll_antwort_ungueltig".to_owned()),
    }
}

/// Distinguishes the folders of checks running at the same time in one process.
static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Checks the lines of one month as one chain with `formate::kette::pruefe_quelle`: they go into a fresh private folder as
/// `<quelle>-<monat>.jsonl` (removed again), the first line's `vorher` is the start. A month without lines is whole.
///
/// # Errors
/// The reason of the break (`<datei>:<zeile>:<grund>`), or `ordner` when the folder of the check cannot be made.
fn kette_pruefen(quelle: &str, monat: &str, zeilen: &[String]) -> Result<(), String> {
    let Some(erste) = zeilen.first() else {
        return Ok(());
    };
    let vorher = serde_json::from_str::<Value>(erste)
        .ok()
        .and_then(|z| z.get("vorher")?.as_str().map(str::to_owned))
        .ok_or_else(|| format!("{quelle}-{monat}.jsonl:1:vorher"))?;
    let n = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let ordner = std::env::temp_dir().join(format!("wb-protokoll-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    let ergebnis = im_ordner_pruefen(&ordner, quelle, monat, &vorher, zeilen);
    let _ = std::fs::remove_dir_all(&ordner);
    ergebnis
}

/// The part of [`kette_pruefen`] inside the folder of the check.
fn im_ordner_pruefen(
    ordner: &Path,
    quelle: &str,
    monat: &str,
    vorher: &str,
    zeilen: &[String],
) -> Result<(), String> {
    privater_ordner(ordner).map_err(|()| "ordner".to_owned())?;
    let mut text = zeilen.join("\n");
    text.push('\n');
    std::fs::write(ordner.join(format!("{quelle}-{monat}.jsonl")), text)
        .map_err(|_| "ordner".to_owned())?;
    let p = formate::kette::pruefe_quelle(ordner, quelle, vorher, None)
        .map_err(|_| "quelle".to_owned())?;
    match p.bruch {
        None => Ok(()),
        Some(b) => Err(format!("{}:{}:{}", b.datei, b.zeile.unwrap_or(0), b.grund)),
    }
}

/// A new folder that only the own account may enter (0700 under Unix).
fn privater_ordner(pfad: &Path) -> Result<(), ()> {
    #[cfg(unix)]
    let b = {
        use std::os::unix::fs::DirBuilderExt;
        let mut b = std::fs::DirBuilder::new();
        b.mode(0o700);
        b
    };
    #[cfg(not(unix))]
    let b = std::fs::DirBuilder::new();
    b.create(pfad).map_err(|_| ())
}

/// The real channel: `peerkanal` to `stelle-konsole` in the folder, the owner of the folder as the expected server.
#[derive(Debug)]
pub struct Echt {
    ordner: PathBuf,
}

impl Echt {
    /// The channel in `ordner`.
    #[must_use]
    pub fn neu(ordner: &Path) -> Self {
        Self {
            ordner: ordner.to_path_buf(),
        }
    }
}

/// The owner of the folder of the socket: a folder (no link) that neither the group nor others may write.
///
/// # Errors
/// `wb.protokoll_ordner_unsicher`.
#[cfg(unix)]
pub fn ordner_eigner(ordner: &Path) -> Result<u32, String> {
    use std::os::unix::fs::MetadataExt;
    let m =
        std::fs::symlink_metadata(ordner).map_err(|_| "wb.protokoll_ordner_unsicher".to_owned())?;
    if !m.is_dir() || m.mode() & 0o022 != 0 {
        return Err("wb.protokoll_ordner_unsicher".to_owned());
    }
    Ok(m.uid())
}

impl Kanal for Echt {
    #[cfg(unix)]
    fn frage(&self, rahmen: &[u8]) -> Result<Vec<u8>, String> {
        use std::io::{BufRead, BufReader, Read, Write};
        let uid = ordner_eigner(&self.ordner)?;
        let v = peerkanal::ClientVorgabe {
            name: peerkanal::Kennung::neu(KANAL).map_err(|f| f.code.als_str().to_owned())?,
            erwartet: peerkanal::Erwartet::Unix { uid },
            frist: std::time::Duration::from_secs(10),
            unix_ordner: Some(self.ordner.clone()),
        };
        let mut verbindung = peerkanal::verbinden(&v).map_err(|f| f.code.als_str().to_owned())?;
        verbindung.lesefrist(Some(std::time::Duration::from_secs(60)));
        verbindung
            .write_all(rahmen)
            .map_err(|_| "pk.io".to_owned())?;
        let mut a = Vec::new();
        BufReader::new(verbindung)
            .take(u64::try_from(ANTWORT_MAX).unwrap_or(u64::MAX))
            .read_until(b'\n', &mut a)
            .map_err(|_| "pk.io".to_owned())?;
        if a.pop() != Some(b'\n') {
            return Err("wb.protokoll_antwort_ungueltig".to_owned());
        }
        Ok(a)
    }

    #[cfg(not(unix))]
    fn frage(&self, _rahmen: &[u8]) -> Result<Vec<u8>, String> {
        // the folder of a socket is a thing of Unix; the channel of the console under Windows is OPEN
        let _ = self.ordner.as_path();
        Err("pk.nicht_unterstuetzt".to_owned())
    }
}

/// 32 hex digits from the random source of the system (`/dev/urandom`), or `None`.
#[must_use]
pub fn nonce_des_systems() -> Option<String> {
    use std::io::Read;
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut b)
        .ok()?;
    Some(b.iter().fold(String::with_capacity(32), |mut s, x| {
        use std::fmt::Write as _;
        let _ = write!(s, "{x:02x}");
        s
    }))
}

/// Runs `wb protokoll …` (without `protokoll`) on the real machine. Under Windows it ends with 2: the channel of the console is
/// built for Unix only.
#[must_use]
pub fn ausfuehren(argumente: &[&str]) -> Ergebnis {
    if cfg!(windows) {
        return fehler(
            2,
            "wb: nicht verfuegbar: wb protokoll only on Unix".to_owned(),
        );
    }
    ausfuehren_mit(argumente, &|o| Box::new(Echt::neu(o)), &nonce_des_systems)
}

#[cfg(test)]
mod tests;

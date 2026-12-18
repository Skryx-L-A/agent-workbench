//! `wb sichern` (contract, sections 8 and 9) and the clean-up of a target (section 11).

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::format::{self, KLARTEXT_MAX, KOPF, Kopf};
use crate::liste::{Art, Teil, Wurzel};
use crate::manifest::{Eintrag, Inhalt, Rahmen, klartext_bauen, klartext_lesen};
use crate::umgebung::{Aufbewahrung, Umgebung};
use crate::{Bericht, Code, pfade, schluessel};

/// Tries of the consistent read (section 8).
const VERSUCHE: usize = 3;
/// Tries while a writer holds the lock of a database for a moment (20 ms apart, so at most 10 s).
const SPERRE_VERSUCHE: usize = 500;
/// 30 days in milliseconds (decision 5).
const DREISSIG_TAGE: u64 = 30 * 86_400_000;

/// `wb sichern [<ziel>]`: the path of the new file.
///
/// # Errors
/// The code of the first failing step of section 9.
pub fn sichern(
    env: &dyn Umgebung,
    ziel: Option<&Path>,
    bericht: &mut Bericht,
) -> Result<PathBuf, Code> {
    pfade::vorab(env)?;
    let einstellungen = env.einstellungen()?;
    let k = schluessel_des_rechners(env)?;
    if env.stelle_ohne_ort() {
        return Err(Code::OrtUnbekannt);
    }
    let ziel = match ziel {
        Some(z) => z.to_path_buf(),
        None => einstellungen.ziel.clone().ok_or(Code::ZielFehlt)?,
    };
    if pfade::gesperrt(env, &ziel, None) {
        return Err(Code::ZielVerboten);
    }
    pfade::ordner_beschreibbar(&ziel)?;

    let arbeit = pfade::arbeitsordner(env)?;
    let gesammelt = sammeln(env, &arbeit);
    let _ = fs::remove_dir_all(&arbeit);
    let dateien = gesammelt?;

    let jetzt = env.jetzt_ms();
    let (manifest, klartext) = klartext_bauen(env.system(), &env.produkt(), jetzt, dateien)?;
    if klartext.len() as u64 > KLARTEXT_MAX {
        return Err(Code::ZuGross);
    }
    let mut nonce = [0u8; 24];
    env.zufall(&mut nonce)?;
    let datei = format::versiegeln(&klartext, &k, nonce, jetzt, manifest.personenbezug)?;
    if !schluessel::nicht_enthalten(&datei, &k) {
        return Err(Code::Intern);
    }
    let mut zufall = [0u8; 4];
    env.zufall(&mut zufall)?;
    let name = dateiname(jetzt, zufall)?;
    let pfad = ziel.join(&name);
    neu_schreiben(&ziel, &name, &datei)?;

    // Self-check: stage 1 to 4 on the bytes read back.
    let zurueck = fs::read(&pfad).map_err(|_| Code::Intern);
    let gut = zurueck.and_then(|b| {
        let (kopf, t) = format::oeffnen(&b, &k).map_err(|_| Code::Intern)?;
        let liste = env.liste();
        let rahmen = Rahmen {
            system: env.system(),
            erstellt_ms: kopf.erstellt_ms,
            personenbezug: kopf.personenbezug,
            liste: &liste,
        };
        klartext_lesen(&t, rahmen)
            .map(|_| ())
            .map_err(|_| Code::Intern)
    });
    if let Err(c) = gut {
        let _ = fs::remove_file(&pfad);
        return Err(c);
    }
    aufraeumen_in(env, &ziel, einstellungen.aufbewahrung, Some(&name), bericht)?;
    Ok(pfad)
}

/// The key of the machine (section 6).
///
/// # Errors
/// `sich.schluessel_fehlt` or `sich.schluessel_form`.
pub fn schluessel_des_rechners(env: &dyn Umgebung) -> Result<[u8; 32], Code> {
    let pfad = env.schluessel_ordner().join("schluessel");
    let meta = fs::symlink_metadata(&pfad).map_err(|_| Code::SchluesselFehlt)?;
    if !meta.is_file() || !env.schluessel_rechte_ok(&pfad) {
        return Err(Code::SchluesselForm);
    }
    schluessel::lesen(&fs::read(&pfad).map_err(|_| Code::SchluesselForm)?)
}

/// `werkbank-<JJJJMMTT>-<hhmmss>-<8 hex>.wbs` (section 4).
///
/// # Errors
/// [`Code::Intern`] outside the range of the time.
pub fn dateiname(ms: u64, zufall: [u8; 4]) -> Result<String, Code> {
    let t = formate::kette::zeit_text(i64::try_from(ms).map_err(|_| Code::Intern)?)
        .map_err(|_| Code::Intern)?;
    // `JJJJ-MM-TTThh:mm:ss.mmmZ`
    let z: String = t.chars().filter(char::is_ascii_digit).collect();
    if z.len() < 14 {
        return Err(Code::Intern);
    }
    Ok(format!(
        "werkbank-{}-{}-{}.wbs",
        &z[..8],
        &z[8..14],
        format::hex(&zufall)
    ))
}

/// Writes `<ziel>/.<name>.neu`, then renames it to `<name>` (section 9, step 4).
fn neu_schreiben(ziel: &Path, name: &str, bytes: &[u8]) -> Result<(), Code> {
    let tmp = ziel.join(format!(".{name}.neu"));
    let geschrieben = (|| {
        let mut f = pfade::neu_anlegen(&tmp).map_err(|_| Code::ZielUnbeschreibbar)?;
        f.write_all(bytes).map_err(|_| Code::ZielUnbeschreibbar)?;
        f.sync_all().map_err(|_| Code::ZielUnbeschreibbar)?;
        fs::rename(&tmp, ziel.join(name)).map_err(|_| Code::ZielUnbeschreibbar)?;
        pfade::ordner_sync(ziel);
        Ok(())
    })();
    if geschrieben.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    geschrieben
}

/// Collects every file of the positive list (sections 7 and 8).
///
/// # Errors
/// `sich.unstimmig`, `sich.nicht_lesbar`, `sich.zu_gross`.
pub fn sammeln(env: &dyn Umgebung, arbeit: &Path) -> Result<Vec<Inhalt>, Code> {
    let mut aus = Vec::new();
    let mut summe: u64 = 0;
    for w in env.liste() {
        let personen: Vec<Option<String>> = if w.person {
            env.personen(&w).into_iter().map(Some).collect()
        } else {
            vec![None]
        };
        for person in personen {
            let Some(ort) = env.ort(&w, person.as_deref()) else {
                continue;
            };
            for teil in &w.teile {
                teil_sammeln(&w, teil, person.as_deref(), &ort, arbeit, &mut aus)?;
            }
        }
    }
    for d in &aus {
        summe = summe.saturating_add(d.eintrag.groesse);
        if summe > KLARTEXT_MAX {
            return Err(Code::ZuGross);
        }
    }
    Ok(aus)
}

fn teil_sammeln(
    w: &Wurzel,
    teil: &Teil,
    person: Option<&str>,
    ort: &Path,
    arbeit: &Path,
    aus: &mut Vec<Inhalt>,
) -> Result<(), Code> {
    let start = if teil.pfad.is_empty() {
        ort.to_path_buf()
    } else {
        ort.join(teil.pfad)
    };
    let Ok(meta) = fs::symlink_metadata(&start) else {
        return Ok(());
    };
    if !teil.ganz {
        if meta.is_file() {
            datei_sammeln(w, teil.pfad, person, &start, arbeit, aus)?;
        }
        return Ok(());
    }
    if !meta.is_dir() {
        return Ok(());
    }
    let mut stapel = vec![(start, teil.pfad.to_owned())];
    while let Some((ordner, rel)) = stapel.pop() {
        let mut namen: Vec<_> = fs::read_dir(&ordner)
            .map_err(|_| Code::NichtLesbar)?
            .filter_map(Result::ok)
            .collect();
        namen.sort_by_key(fs::DirEntry::file_name);
        if namen.is_empty() && !rel.is_empty() {
            aus.push(Inhalt {
                eintrag: eintrag(w, person, &rel, Art::Ordner, &[]),
                bytes: Vec::new(),
            });
        }
        for e in namen {
            let Some(name) = e.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            // A file still being written (`.neu.<name>`, written then renamed) is no state yet (section 7, rule `.neu.`).
            if name.starts_with(".neu.") {
                continue;
            }
            let neu_rel = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            let Ok(m) = fs::symlink_metadata(e.path()) else {
                continue;
            };
            if m.is_dir() {
                stapel.push((e.path(), neu_rel));
            } else if m.is_file() {
                datei_sammeln(w, &neu_rel, person, &e.path(), arbeit, aus)?;
            }
            // Links and other kinds never go in.
        }
    }
    Ok(())
}

fn eintrag(w: &Wurzel, person: Option<&str>, pfad: &str, art: Art, bytes: &[u8]) -> Eintrag {
    let ordner = art == Art::Ordner;
    Eintrag {
        wurzel: w.name.to_owned(),
        person: person.map(str::to_owned),
        pfad: pfad.to_owned(),
        art,
        groesse: if ordner { 0 } else { bytes.len() as u64 },
        sha256: (!ordner).then(|| format::sha256_hex(bytes)),
    }
}

fn datei_sammeln(
    w: &Wurzel,
    rel: &str,
    person: Option<&str>,
    pfad: &Path,
    arbeit: &Path,
    aus: &mut Vec<Inhalt>,
) -> Result<(), Code> {
    let bytes = stimmig_lesen(pfad)?;
    let Some(art) = w.art_fuer(rel, &bytes) else {
        return Ok(());
    };
    let bytes = match art {
        Art::Protokoll => bis_letztes_lf(bytes),
        Art::Datenbank => datenbank_kopie(pfad, arbeit)?,
        _ => bytes,
    };
    aus.push(Inhalt {
        eintrag: eintrag(w, person, rel, art, &bytes),
        bytes,
    });
    Ok(())
}

/// Reads a file whole; size and change time at the open handle before and after must match, at most three tries.
///
/// # Errors
/// `sich.nicht_lesbar` or `sich.unstimmig`.
pub fn stimmig_lesen(pfad: &Path) -> Result<Vec<u8>, Code> {
    for _ in 0..VERSUCHE {
        let mut f = fs::File::open(pfad).map_err(|_| Code::NichtLesbar)?;
        let vor = f.metadata().map_err(|_| Code::NichtLesbar)?;
        let mut b = Vec::new();
        f.read_to_end(&mut b).map_err(|_| Code::NichtLesbar)?;
        let nach = f.metadata().map_err(|_| Code::NichtLesbar)?;
        if vor.len() == nach.len()
            && b.len() as u64 == nach.len()
            && vor.modified().ok() == nach.modified().ok()
        {
            return Ok(b);
        }
    }
    Err(Code::Unstimmig)
}

/// The bytes up to and with the last LF; a half line at the end does not go in (section 8).
#[must_use]
pub fn bis_letztes_lf(mut b: Vec<u8>) -> Vec<u8> {
    let n = b.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
    b.truncate(n);
    b
}

/// A copy through the backup API of `SQLite`, then `journal_mode=DELETE` and `PRAGMA integrity_check` (section 8).
///
/// # Errors
/// `sich.unstimmig` when the copy is not whole, `sich.nicht_lesbar` when the source does not open.
pub fn datenbank_kopie(pfad: &Path, arbeit: &Path) -> Result<Vec<u8>, Code> {
    use rusqlite::{Connection, OpenFlags};
    let quelle = Connection::open_with_flags(
        pfad,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| Code::NichtLesbar)?;
    let mut n = 0u32;
    let ziel = loop {
        let z = arbeit.join(format!("kopie-{n}.sqlite"));
        if !z.exists() {
            break z;
        }
        n += 1;
    };
    let ergebnis = (|| {
        let mut kopie = Connection::open(&ziel).map_err(|_| Code::Intern)?;
        {
            let b =
                rusqlite::backup::Backup::new(&quelle, &mut kopie).map_err(|_| Code::Unstimmig)?;
            // All pages in one step. A writer that holds the lock for a moment is waited for (`Busy`, `Locked`), at most
            // `SPERRE_VERSUCHE` times; a step that never finishes is `sich.unstimmig`.
            let mut fertig = false;
            for _ in 0..SPERRE_VERSUCHE {
                match b.step(-1) {
                    Ok(rusqlite::backup::StepResult::Done) => {
                        fertig = true;
                        break;
                    }
                    Ok(
                        rusqlite::backup::StepResult::Busy | rusqlite::backup::StepResult::Locked,
                    ) => {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    _ => return Err(Code::Unstimmig),
                }
            }
            if !fertig {
                return Err(Code::Unstimmig);
            }
        }
        let _: String = kopie
            .query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))
            .map_err(|_| Code::Unstimmig)?;
        if !integritaet_ok(&kopie) {
            return Err(Code::Unstimmig);
        }
        kopie.close().map_err(|_| Code::Intern)?;
        fs::read(&ziel).map_err(|_| Code::Intern)
    })();
    let _ = fs::remove_file(&ziel);
    ergebnis
}

/// `PRAGMA integrity_check` gives exactly one line `ok`.
#[must_use]
pub fn integritaet_ok(db: &rusqlite::Connection) -> bool {
    let Ok(mut s) = db.prepare("PRAGMA integrity_check") else {
        return false;
    };
    let Ok(zeilen) = s.query_map([], |r| r.get::<_, String>(0)) else {
        return false;
    };
    let z: Vec<String> = zeilen.filter_map(Result::ok).collect();
    z == ["ok"]
}

/// `wb sicherung aufraeumen [<ziel>]` (section 11).
///
/// # Errors
/// The code of the first failing check.
pub fn aufraeumen(
    env: &dyn Umgebung,
    ziel: Option<&Path>,
    bericht: &mut Bericht,
) -> Result<(), Code> {
    pfade::vorab(env)?;
    let einstellungen = env.einstellungen()?;
    let ziel = match ziel {
        Some(z) => z.to_path_buf(),
        None => einstellungen.ziel.clone().ok_or(Code::ZielFehlt)?,
    };
    if pfade::gesperrt(env, &ziel, None) {
        return Err(Code::ZielVerboten);
    }
    pfade::ordner_beschreibbar(&ziel)?;
    aufraeumen_in(env, &ziel, einstellungen.aufbewahrung, None, bericht)
}

/// True for a name `werkbank-JJJJMMTT-hhmmss-<8 hex>.wbs`.
#[must_use]
pub fn name_passt(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 37
        && name.starts_with("werkbank-")
        && &b[33..] == b".wbs"
        && b[9..17].iter().all(u8::is_ascii_digit)
        && b[17] == b'-'
        && b[18..24].iter().all(u8::is_ascii_digit)
        && b[24] == b'-'
        && b[25..33]
            .iter()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn aufraeumen_in(
    env: &dyn Umgebung,
    ziel: &Path,
    aufbewahrung: Option<Aufbewahrung>,
    geschuetzt: Option<&str>,
    bericht: &mut Bericht,
) -> Result<(), Code> {
    let jetzt = env.jetzt_ms();
    let mut gefunden: Vec<(u64, String, bool)> = Vec::new();
    for e in fs::read_dir(ziel)
        .map_err(|_| Code::ZielUnbeschreibbar)?
        .filter_map(Result::ok)
    {
        let Some(name) = e.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !name_passt(&name) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(e.path()) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mut anfang = [0u8; KOPF];
        let Ok(mut f) = fs::File::open(e.path()) else {
            continue;
        };
        if f.read_exact(&mut anfang).is_err() {
            continue;
        }
        let Ok(kopf) = Kopf::aus_anfang(&anfang, meta.len()) else {
            continue;
        };
        gefunden.push((kopf.erstellt_ms, name, kopf.personenbezug));
    }
    // Newest first; on equal time by name.
    gefunden.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let mut weg = Vec::new();
    for (i, (ms, name, bezug)) in gefunden.iter().enumerate() {
        let alter = jetzt.saturating_sub(*ms);
        let nach_regel = match aufbewahrung {
            Some(Aufbewahrung::Anzahl(n)) => i >= n as usize,
            Some(Aufbewahrung::Tage(n)) => alter > u64::from(n) * 86_400_000,
            None => false,
        };
        let frist = *bezug && alter > DREISSIG_TAGE;
        if (nach_regel || frist) && Some(name.as_str()) != geschuetzt {
            weg.push(name.clone());
        }
    }
    weg.sort();
    for name in weg {
        fs::remove_file(ziel.join(&name)).map_err(|_| Code::ZielUnbeschreibbar)?;
        bericht.zeile(format!("sich.geloescht: {name}"));
    }
    pfade::ordner_sync(ziel);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen() {
        let n = dateiname(1_797_000_000_000, [0xde, 0xad, 0xbe, 0xef]).unwrap_or_default();
        assert_eq!(n, "werkbank-20261211-144000-deadbeef.wbs");
        assert!(name_passt(&n));
        assert!(!name_passt("werkbank-20261211-144000-DEADBEEF.wbs"));
        assert!(!name_passt("werkbank-2026122-1440000-deadbeef.wbs"));
        assert!(!name_passt("xwerkbank-20261211-144000-deadbeef.wbs"));
    }

    #[test]
    fn halbe_zeile() {
        assert_eq!(bis_letztes_lf(b"a\nb\nc".to_vec()), b"a\nb\n");
        assert_eq!(bis_letztes_lf(b"abc".to_vec()), b"");
    }

    #[test]
    fn sqlite_kopf() {
        assert_eq!(crate::liste::SQLITE_KOPF.len(), 16);
    }
}

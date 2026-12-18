//! `wb wiederherstellen` (contract, section 10): check target, eight stages, replacement with `vorher/`, `--zurueck`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::format::{self, KLARTEXT_MAX, KOPF, MARKE as TAG, SUMME, hex, hex_lesen, hmac_sha256};
use crate::liste::{Art, Klasse, Regel, Wurzel};
use crate::manifest::{Inhalt, Rahmen, klartext_lesen};
use crate::pfade::{self, MARKE};
use crate::sichern::{integritaet_ok, schluessel_des_rechners};
use crate::umgebung::Umgebung;
use crate::{Bericht, Code, schluessel};

/// What the restore is asked to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Auftrag {
    /// The backup file.
    pub datei: PathBuf,
    /// `--schluessel <datei>`.
    pub schluessel: Option<PathBuf>,
    /// `--pruefziel <ordner>`.
    pub pruefziel: Option<PathBuf>,
    /// `--nur-pruefen`.
    pub nur_pruefen: bool,
    /// Only for the cases (section 17), never an option: stop after this stage and leave the check target standing.
    pub halt_nach_stufe: Option<u8>,
}

/// What a restore left behind, for the report and the cases.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ergebnis {
    /// The check target.
    pub pruefziel: PathBuf,
    /// The files of the quarantine, as `<wurzel>/<person or ->/<pfad>`.
    pub quarantaene: Vec<String>,
    /// True when the run stopped after a stage on request; the check target then stays.
    pub angehalten: bool,
}

/// One file of the operation that goes into the quarantine, with its bytes and the break.
#[derive(Debug, Clone)]
struct Quarantaene {
    name: String,
    bytes: Vec<u8>,
    grund: String,
}

/// The state between the stages.
struct Lauf<'a> {
    env: &'a dyn Umgebung,
    liste: Vec<Wurzel>,
    pz: PathBuf,
    inhalt: Vec<Inhalt>,
    quarantaene: Vec<Quarantaene>,
    marken: BTreeSet<String>,
}

/// `wb wiederherstellen`.
///
/// # Errors
/// The code of the first failing check or stage.
pub fn wiederherstellen(
    env: &dyn Umgebung,
    a: &Auftrag,
    bericht: &mut Bericht,
) -> Result<Ergebnis, Code> {
    pfade::vorab(env)?;
    let (k, fremd) = match &a.schluessel {
        Some(p) => {
            let b = fs::read(p).map_err(|_| Code::SchluesselFehlt)?;
            (schluessel::lesen(&b)?, true)
        }
        None => (schluessel_des_rechners(env)?, false),
    };
    let meta = fs::metadata(&a.datei).map_err(|_| Code::NichtLesbar)?;
    if !meta.is_file() {
        return Err(Code::NichtLesbar);
    }
    let datei = if meta.len() > KLARTEXT_MAX + (KOPF + TAG + SUMME) as u64 {
        Vec::new()
    } else {
        fs::read(&a.datei).map_err(|_| Code::NichtLesbar)?
    };
    if !a.nur_pruefen && env.betrieb_laeuft() {
        return Err(Code::BetriebLaeuft);
    }
    let (pz, angelegt) = pruefziel_vorbereiten(env, a)?;
    let mut lauf = Lauf {
        env,
        liste: env.liste(),
        pz: pz.clone(),
        inhalt: Vec::new(),
        quarantaene: Vec::new(),
        marken: BTreeSet::new(),
    };
    let ergebnis = lauf.stufen(&datei, &k, a, bericht);
    let mut aus = Ergebnis {
        pruefziel: pz.clone(),
        ..Ergebnis::default()
    };
    let ergebnis = match ergebnis {
        Ok(true) => {
            aus.angehalten = true;
            aus.quarantaene = lauf.quarantaene.iter().map(|q| q.name.clone()).collect();
            return Ok(aus);
        }
        Ok(false) if a.nur_pruefen => Ok(()),
        Ok(false) => lauf.ersetzen(&k, fremd, bericht),
        Err(c) => Err(c),
    };
    aus.quarantaene = lauf.quarantaene.iter().map(|q| q.name.clone()).collect();
    pruefziel_entfernen(&pz, angelegt);
    ergebnis.map(|()| aus)
}

fn pruefziel_vorbereiten(env: &dyn Umgebung, a: &Auftrag) -> Result<(PathBuf, bool), Code> {
    let vorgabe = env.pruefziel_vorgabe();
    let pz = a.pruefziel.clone().unwrap_or_else(|| vorgabe.clone());
    if pz != vorgabe && pfade::gesperrt(env, &pz, Some(&vorgabe)) {
        return Err(Code::PruefzielVerboten);
    }
    let mut ziele: Vec<PathBuf> = a
        .datei
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    if let Ok(e) = env.einstellungen() {
        ziele.extend(e.ziel);
    }
    if ziele.iter().any(|z| pz.starts_with(z)) {
        return Err(Code::PruefzielVerboten);
    }
    if let Ok(m) = fs::symlink_metadata(&pz) {
        if !m.is_dir() {
            return Err(Code::PruefzielNichtLeer);
        }
        let leer = fs::read_dir(&pz)
            .map_err(|_| Code::PruefzielNichtLeer)?
            .next()
            .is_none();
        if !leer {
            return Err(Code::PruefzielNichtLeer);
        }
        env.rechte_verwaltung(&pz, true)?;
        Ok((pz, false))
    } else {
        fs::create_dir(&pz).map_err(|_| Code::PruefzielVerboten)?;
        env.rechte_verwaltung(&pz, true)?;
        Ok((pz, true))
    }
}

/// Removes everything this run wrote into the check target; a folder that stood before stays empty.
fn pruefziel_entfernen(pz: &Path, angelegt: bool) {
    if angelegt {
        let _ = fs::remove_dir_all(pz);
    } else if let Ok(it) = fs::read_dir(pz) {
        for e in it.filter_map(Result::ok) {
            pfade::entfernen(&e.path());
        }
    }
}

/// `<pz>/<wurzel>/<person or ->`.
#[must_use]
pub fn basis(pz: &Path, wurzel: &str, person: Option<&str>) -> PathBuf {
    pz.join(wurzel).join(person.unwrap_or("-"))
}

fn rel(basis: &Path, pfad: &str) -> PathBuf {
    pfad.split('/').fold(basis.to_path_buf(), |p, t| p.join(t))
}

fn schreiben(pfad: &Path, bytes: &[u8]) -> Result<(), Code> {
    if let Some(e) = pfad.parent() {
        fs::create_dir_all(e).map_err(|_| Code::Intern)?;
    }
    pfade::entfernen(pfad);
    let mut f = pfade::neu_anlegen(pfad).map_err(|_| Code::Intern)?;
    std::io::Write::write_all(&mut f, bytes).map_err(|_| Code::Intern)?;
    f.sync_all().map_err(|_| Code::Intern)
}

/// The source of a chain file: `<q>-JJJJ-MM.jsonl` or `<q>.anker.jsonl`.
#[must_use]
pub fn quelle_von(name: &str) -> Option<&str> {
    if let Some(q) = name.strip_suffix(".anker.jsonl") {
        return (!q.is_empty()).then_some(q);
    }
    let stamm = name.strip_suffix(".jsonl")?;
    let b = stamm.as_bytes();
    if b.len() < 9 {
        return None;
    }
    let (q, datum) = stamm.split_at(stamm.len() - 8);
    let d = datum.as_bytes();
    let form = d[0] == b'-'
        && d[1..5].iter().all(u8::is_ascii_digit)
        && d[5] == b'-'
        && d[6..8].iter().all(u8::is_ascii_digit);
    (form && !q.is_empty()).then_some(q)
}

/// The deletion marks of every readable line `person.geloescht` with result `geloescht`.
#[must_use]
pub fn loeschmarken(bytes: &[u8]) -> BTreeSet<String> {
    let mut aus = BTreeSet::new();
    for zeile in bytes.split(|&c| c == b'\n') {
        let Ok(v) = serde_json::from_slice::<Value>(zeile) else {
            continue;
        };
        if v.get("aktionsname").and_then(Value::as_str) != Some("person.geloescht")
            || v.get("ergebnis").and_then(Value::as_str) != Some("geloescht")
        {
            continue;
        }
        if let Some(m) = v.get("loeschmarke").and_then(Value::as_str)
            && m.len() == 64
            && hex_lesen(m).is_some()
        {
            aus.insert(m.to_owned());
        }
    }
    aus
}

/// Every file below `ordner` as (relative path with `/`, path).
fn dateien_unter(ordner: &Path) -> Vec<(String, PathBuf)> {
    let mut aus = Vec::new();
    let mut stapel = vec![(ordner.to_path_buf(), String::new())];
    while let Some((o, r)) = stapel.pop() {
        let Ok(it) = fs::read_dir(&o) else { continue };
        for e in it.filter_map(Result::ok) {
            let Some(n) = e.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let nr = if r.is_empty() { n } else { format!("{r}/{n}") };
            let Ok(m) = fs::symlink_metadata(e.path()) else {
                continue;
            };
            if m.is_dir() {
                stapel.push((e.path(), nr));
            } else if m.is_file() {
                aus.push((nr, e.path()));
            }
        }
    }
    aus.sort();
    aus
}

fn pruefe_kette(ordner: &Path, quelle: &str) -> Result<formate::kette::Pruefung, Code> {
    formate::kette::pruefe_quelle(ordner, quelle, formate::kette::NULL_HASH, None)
        .map_err(|_| Code::Kette)
}

impl Lauf<'_> {
    fn wurzel(&self, name: &str) -> Result<&Wurzel, Code> {
        self.liste
            .iter()
            .find(|w| w.name == name)
            .ok_or(Code::Intern)
    }

    /// Stage 1 to 8. `Ok(true)` when stopped after a stage on request.
    fn stufen(
        &mut self,
        datei: &[u8],
        k: &[u8; 32],
        a: &Auftrag,
        bericht: &mut Bericht,
    ) -> Result<bool, Code> {
        let halt = |n: u8| a.halt_nach_stufe == Some(n);
        // Stage 1 to 3 in one call; its error names the first red stage.
        let geoeffnet = format::oeffnen(datei, k);
        let (kopf, klartext) = match geoeffnet {
            Ok(x) => x,
            Err(c) => {
                let rot = c.stufe().unwrap_or(1);
                for n in 1..rot {
                    bericht.zeile(format!("sich.stufe: {n} gruen"));
                }
                bericht.zeile(format!("sich.stufe: {rot} rot"));
                return Err(c);
            }
        };
        for n in 1..=3u8 {
            bericht.zeile(format!("sich.stufe: {n} gruen"));
            if halt(n) {
                return Ok(true);
            }
        }
        let r = self.stufe4(&klartext, kopf.erstellt_ms, kopf.personenbezug);
        Self::melden(bericht, 4, r)?;
        if halt(4) {
            return Ok(true);
        }
        for n in 5..=8u8 {
            let r = match n {
                5 => self.stufe5(),
                6 => self.stufe6(),
                7 => self.stufe7(),
                _ => self.stufe8(),
            };
            Self::melden(bericht, n, r)?;
            if halt(n) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn melden(bericht: &mut Bericht, n: u8, r: Result<(), Code>) -> Result<(), Code> {
        match r {
            Ok(()) => {
                bericht.zeile(format!("sich.stufe: {n} gruen"));
                Ok(())
            }
            Err(c) => {
                bericht.zeile(format!("sich.stufe: {n} rot"));
                Err(c)
            }
        }
    }

    fn stufe4(
        &mut self,
        klartext: &[u8],
        erstellt_ms: u64,
        personenbezug: bool,
    ) -> Result<(), Code> {
        let rahmen = Rahmen {
            system: self.env.system(),
            erstellt_ms,
            personenbezug,
            liste: &self.liste,
        };
        let (_, inhalt) = klartext_lesen(klartext, rahmen)?;
        for d in &inhalt {
            let e = &d.eintrag;
            let ziel = rel(&basis(&self.pz, &e.wurzel, e.person.as_deref()), &e.pfad);
            if e.art == Art::Ordner {
                fs::create_dir_all(&ziel).map_err(|_| Code::Manifest)?;
                continue;
            }
            schreiben(&ziel, &d.bytes).map_err(|_| Code::Manifest)?;
            let zurueck = fs::read(&ziel).map_err(|_| Code::Manifest)?;
            if zurueck.len() as u64 != e.groesse || Some(format::sha256_hex(&zurueck)) != e.sha256 {
                return Err(Code::Manifest);
            }
        }
        self.inhalt = inhalt;
        Ok(())
    }

    fn stufe5(&mut self) -> Result<(), Code> {
        use rusqlite::{Connection, OpenFlags};
        for d in self
            .inhalt
            .iter()
            .filter(|d| d.eintrag.art == Art::Datenbank)
        {
            let e = &d.eintrag;
            let pfad = rel(&basis(&self.pz, &e.wurzel, e.person.as_deref()), &e.pfad);
            let db = Connection::open_with_flags(
                &pfad,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .map_err(|_| Code::Datenbank)?;
            if !integritaet_ok(&db) {
                return Err(Code::Datenbank);
            }
        }
        Ok(())
    }

    /// The groups and parts of the kind `protokoll` that the backup holds.
    fn protokoll_teile(&self) -> BTreeSet<(String, Option<String>, String)> {
        let mut aus = BTreeSet::new();
        for d in &self.inhalt {
            let e = &d.eintrag;
            let Ok(w) = self.wurzel(&e.wurzel) else {
                continue;
            };
            if let Some(t) = w.teil(&e.pfad)
                && t.art == Art::Protokoll
                && t.ganz
            {
                aus.insert((e.wurzel.clone(), e.person.clone(), t.pfad.to_owned()));
            }
        }
        aus
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the three rules of stage 6 in their order, as section 10.3 reads"
    )]
    fn stufe6(&mut self) -> Result<(), Code> {
        for (wn, person, teil) in self.protokoll_teile() {
            let w = self.wurzel(&wn)?.clone();
            let Some(ort) = self.env.ort(&w, person.as_deref()) else {
                continue;
            };
            let pz_wurzel = basis(&self.pz, &wn, person.as_deref());
            let pz_teil = if teil.is_empty() {
                pz_wurzel.clone()
            } else {
                rel(&pz_wurzel, &teil)
            };
            let op_teil = if teil.is_empty() {
                ort.clone()
            } else {
                rel(&ort, &teil)
            };
            let gesichert: BTreeMap<String, PathBuf> =
                dateien_unter(&pz_teil).into_iter().collect();
            let betrieb: BTreeMap<String, PathBuf> = dateien_unter(&op_teil).into_iter().collect();
            // Chains: (folder relative to the part, source).
            let mut ketten: BTreeSet<(String, String)> = BTreeSet::new();
            for r in gesichert.keys() {
                let (o, n) = r.rsplit_once('/').unwrap_or(("", r));
                let q = quelle_von(n).ok_or(Code::Kette)?;
                ketten.insert((o.to_owned(), q.to_owned()));
            }
            for r in betrieb.keys() {
                let (o, n) = r.rsplit_once('/').unwrap_or(("", r));
                match quelle_von(n) {
                    Some(q) => {
                        ketten.insert((o.to_owned(), q.to_owned()));
                    }
                    None if !gesichert.contains_key(r) => {
                        // A file of no source that lies only in the operation stays as it is.
                        let b = fs::read(&betrieb[r]).map_err(|_| Code::Kette)?;
                        schreiben(&rel(&pz_teil, r), &b).map_err(|_| Code::Kette)?;
                    }
                    None => {}
                }
            }
            for (o, q) in ketten {
                let gehoert = |r: &String| {
                    let (ro, n) = r.rsplit_once('/').unwrap_or(("", r));
                    ro == o && quelle_von(n) == Some(q.as_str())
                };
                let b_dateien: Vec<&String> = gesichert.keys().filter(|r| gehoert(r)).collect();
                let o_dateien: Vec<&String> = betrieb.keys().filter(|r| gehoert(r)).collect();
                let op_ordner = if o.is_empty() {
                    op_teil.clone()
                } else {
                    rel(&op_teil, &o)
                };
                let pz_ordner = if o.is_empty() {
                    pz_teil.clone()
                } else {
                    rel(&pz_teil, &o)
                };
                let gebrochen = if o_dateien.is_empty() {
                    None
                } else {
                    let p = pruefe_kette(&op_ordner, &q)?;
                    (!p.ok()).then(|| p.ausgabe())
                };
                if let Some(grund) = gebrochen {
                    // Rule 2: the chain of the backup applies; the broken one goes into the quarantine.
                    for r in &o_dateien {
                        let bytes = fs::read(&betrieb[*r]).map_err(|_| Code::Kette)?;
                        self.marken.extend(loeschmarken(&bytes));
                        let pfad = if teil.is_empty() {
                            (*r).clone()
                        } else {
                            format!("{teil}/{r}")
                        };
                        let name = format!("{wn}/{}/{pfad}", person.as_deref().unwrap_or("-"));
                        self.quarantaene.push(Quarantaene {
                            name,
                            bytes,
                            grund: grund.clone(),
                        });
                    }
                } else {
                    // Rule 1: per file the longer of two prefixes; anything else is red.
                    let alle: BTreeSet<&String> =
                        b_dateien.iter().chain(o_dateien.iter()).copied().collect();
                    for r in alle {
                        let b = gesichert
                            .get(r)
                            .map(fs::read)
                            .transpose()
                            .map_err(|_| Code::Kette)?;
                        let op = betrieb
                            .get(r)
                            .map(fs::read)
                            .transpose()
                            .map_err(|_| Code::Kette)?;
                        let gilt = match (b, op) {
                            (Some(b), Some(op)) if op.starts_with(&b) => op,
                            (Some(b), Some(op)) if b.starts_with(&op) => b,
                            (Some(_), Some(_)) => return Err(Code::Kette),
                            (Some(b), None) => b,
                            (None, Some(op)) => op,
                            (None, None) => continue,
                        };
                        schreiben(&rel(&pz_teil, r), &gilt).map_err(|_| Code::Kette)?;
                    }
                }
                // Rule 3: every chain in the check target is whole.
                if b_dateien.is_empty() && fs::read_dir(&pz_ordner).is_err() {
                    continue;
                }
                if !pruefe_kette(&pz_ordner, &q)?.ok() {
                    return Err(Code::Kette);
                }
            }
        }
        Ok(())
    }

    /// Every path below the check target per group, folders first, with its row and relative path.
    fn baum(&self) -> Vec<(Wurzel, Option<String>, String, PathBuf, bool)> {
        let mut aus = Vec::new();
        let mut gruppen: BTreeSet<(String, Option<String>)> = BTreeSet::new();
        for d in &self.inhalt {
            gruppen.insert((d.eintrag.wurzel.clone(), d.eintrag.person.clone()));
        }
        for (wn, person) in gruppen {
            let Ok(w) = self.wurzel(&wn) else { continue };
            let b = basis(&self.pz, &wn, person.as_deref());
            aus.push((w.clone(), person.clone(), String::new(), b.clone(), true));
            let mut stapel = vec![(b, String::new())];
            while let Some((o, r)) = stapel.pop() {
                let Ok(it) = fs::read_dir(&o) else { continue };
                for e in it.filter_map(Result::ok) {
                    let Some(n) = e.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    let nr = if r.is_empty() { n } else { format!("{r}/{n}") };
                    let ordner = e.path().is_dir();
                    aus.push((w.clone(), person.clone(), nr.clone(), e.path(), ordner));
                    if ordner {
                        stapel.push((e.path(), nr));
                    }
                }
            }
        }
        aus
    }

    fn stufe7(&mut self) -> Result<(), Code> {
        let baum = self.baum();
        for (w, person, r, pfad, ordner) in &baum {
            let regel = if r.is_empty() {
                w.regel
            } else {
                w.regel_fuer(r)
            };
            if nur_rueckspiel(regel) {
                continue;
            }
            self.env
                .rechte_setzen(pfad, regel, person.as_deref(), *ordner)
                .map_err(|_| Code::Rechte)?;
        }
        for (w, person, r, pfad, ordner) in &baum {
            let regel = if r.is_empty() {
                w.regel
            } else {
                w.regel_fuer(r)
            };
            if nur_rueckspiel(regel) {
                continue;
            }
            if !self
                .env
                .rechte_pruefen(pfad, regel, person.as_deref(), *ordner)
            {
                return Err(Code::Rechte);
            }
        }
        Ok(())
    }

    fn stufe8(&mut self) -> Result<(), Code> {
        let b = basis(&self.pz, "system.stelle", None);
        let zp = rel(&b, "personenbezug/zuordnung.json");
        let sp = rel(&b, "personenbezug/schluessel.json");
        if !zp.is_file() || !sp.is_file() {
            return Ok(());
        }
        let mut marken = self.marken.clone();
        for (_, p) in dateien_unter(&rel(&b, "protokoll")) {
            marken.extend(loeschmarken(&fs::read(p).map_err(|_| Code::Abgleich)?));
        }
        let s: Value = serde_json::from_slice(&fs::read(&sp).map_err(|_| Code::Abgleich)?)
            .map_err(|_| Code::Abgleich)?;
        let mut schluessel = Vec::new();
        for e in s
            .get("schluessel")
            .and_then(Value::as_array)
            .ok_or(Code::Abgleich)?
        {
            let w = e
                .get("wert")
                .and_then(Value::as_str)
                .and_then(hex_lesen)
                .ok_or(Code::Abgleich)?;
            schluessel.push(w);
        }
        let mut z: Value = serde_json::from_slice(&fs::read(&zp).map_err(|_| Code::Abgleich)?)
            .map_err(|_| Code::Abgleich)?;
        let personen = z
            .get_mut("personen")
            .and_then(Value::as_object_mut)
            .ok_or(Code::Abgleich)?;
        let mut weg = Vec::new();
        for (kennung, p) in personen.iter() {
            let g = p
                .get("geheimnis")
                .and_then(Value::as_str)
                .and_then(hex_lesen)
                .ok_or(Code::Abgleich)?;
            let mut nachricht = b"wb-person-loeschung\n".to_vec();
            nachricht.extend_from_slice(&g);
            if schluessel
                .iter()
                .any(|k| marken.contains(&hex(&hmac_sha256(k, &nachricht))))
            {
                weg.push(kennung.clone());
            }
        }
        for k in &weg {
            personen.remove(k);
        }
        let mut text = formate::kette::kanonisch(&z).map_err(|_| Code::Abgleich)?;
        text.push('\n');
        schreiben(&zp, text.as_bytes()).map_err(|_| Code::Abgleich)
    }

    /// Section 10.4.
    fn ersetzen(&mut self, k: &[u8; 32], fremd: bool, bericht: &mut Bericht) -> Result<(), Code> {
        if self.env.betrieb_laeuft() {
            return Err(Code::BetriebLaeuft);
        }
        let plan = self.plan()?;
        let marke = self.env.schluessel_ordner().join(MARKE);
        let marke_text = json!({
            "pruefziel": self.pz.to_string_lossy(),
            "schritte": plan.schritte.iter().map(|s| json!({
                "neu": s.neu.to_string_lossy(), "vorher": s.vorher.to_string_lossy(), "ziel": s.ziel.to_string_lossy()
            })).collect::<Vec<_>>(),
        });
        fs::create_dir_all(self.env.schluessel_ordner()).map_err(|_| Code::Intern)?;
        schreiben(&marke, marke_text.to_string().as_bytes())?;
        let r = self
            .quarantaene_schreiben(bericht)
            .and_then(|()| self.ausfuehren(&plan));
        if let Err(c) = r {
            zurueckspielen(&plan.schritte);
            pfade::entfernen(&marke);
            return Err(if c == Code::BetriebLaeuft {
                c
            } else {
                Code::Intern
            });
        }
        if fremd && fs::symlink_metadata(self.env.schluessel_ordner().join("schluessel")).is_err() {
            crate::befehl::schluessel_ablegen(self.env, k)?;
        }
        pfade::entfernen(&marke);
        Ok(())
    }

    fn quarantaene_schreiben(&self, bericht: &mut Bericht) -> Result<(), Code> {
        if self.quarantaene.is_empty() {
            return Ok(());
        }
        let wurzel = self.env.quarantaene();
        fs::create_dir_all(&wurzel).map_err(|_| Code::Intern)?;
        self.env.rechte_verwaltung(&wurzel, true)?;
        let q = wurzel.join(self.env.jetzt_ms().to_string());
        fs::create_dir(&q).map_err(|_| Code::Intern)?;
        self.env.rechte_verwaltung(&q, true)?;
        let mut grund = String::new();
        for e in &self.quarantaene {
            let p = rel(&q, &e.name);
            schreiben(&p, &e.bytes)?;
            self.env.rechte_verwaltung(&p, false)?;
            let mut o = p.parent();
            while let Some(x) = o {
                if x == q {
                    break;
                }
                self.env.rechte_verwaltung(x, true)?;
                o = x.parent();
            }
            grund.push_str(&e.name);
            grund.push_str(": ");
            grund.push_str(&e.grund);
            grund.push('\n');
            bericht.zeile(format!("sich.quarantaene: {}", e.name));
        }
        let g = q.join("GRUND.txt");
        schreiben(&g, grund.as_bytes())?;
        self.env.rechte_verwaltung(&g, false)
    }

    fn plan(&self) -> Result<Plan, Code> {
        let mut teile: BTreeSet<(String, Option<String>, usize)> = BTreeSet::new();
        for d in &self.inhalt {
            let e = &d.eintrag;
            let w = self.wurzel(&e.wurzel)?;
            let i = w
                .teile
                .iter()
                .position(|t| Some(t) == w.teil(&e.pfad))
                .ok_or(Code::Intern)?;
            teile.insert((e.wurzel.clone(), e.person.clone(), i));
        }
        let mut plan = Plan::default();
        for (wn, person, i) in teile {
            let w = self.wurzel(&wn)?;
            let t = &w.teile[i];
            let ort = self.env.ort(w, person.as_deref()).ok_or(Code::Intern)?;
            let b = basis(&self.pz, &wn, person.as_deref());
            let vb = self
                .pz
                .join("vorher")
                .join(&wn)
                .join(person.as_deref().unwrap_or("-"));
            let (ziel, neu, vorher) = if t.pfad.is_empty() {
                (ort.clone(), b.clone(), vb.join("ganz"))
            } else {
                (rel(&ort, t.pfad), rel(&b, t.pfad), rel(&vb, t.pfad))
            };
            let regel = t.regel.unwrap_or(w.regel);
            if let Regel::Windows(k) = regel
                && nur_rueckspiel(regel)
            {
                let mut dateien = Vec::new();
                let liste = if neu.is_dir() {
                    dateien_unter(&neu)
                        .into_iter()
                        .map(|(r, p)| {
                            (
                                format!("{}/{r}", t.pfad).trim_start_matches('/').to_owned(),
                                p,
                            )
                        })
                        .collect()
                } else {
                    vec![(t.pfad.to_owned(), neu.clone())]
                };
                for (r, p) in liste {
                    dateien.push((r, fs::read(&p).map_err(|_| Code::Intern)?));
                }
                plan.rueckspiel.push((k, person.clone(), dateien));
                continue;
            }
            plan.schritte.push(Schritt {
                ziel,
                neu,
                vorher,
                wurzel: w.clone(),
                person,
                ort,
            });
        }
        Ok(plan)
    }

    fn ausfuehren(&self, plan: &Plan) -> Result<(), Code> {
        for s in &plan.schritte {
            if fs::symlink_metadata(&s.ort).is_err() {
                fs::create_dir_all(&s.ort).map_err(|_| Code::Intern)?;
                self.env
                    .rechte_setzen(&s.ort, s.wurzel.regel, s.person.as_deref(), true)?;
            }
            if let Some(e) = s.vorher.parent() {
                fs::create_dir_all(e).map_err(|_| Code::Intern)?;
            }
            if fs::symlink_metadata(&s.ziel).is_ok() {
                fs::rename(&s.ziel, &s.vorher).map_err(|_| Code::Intern)?;
            }
            if fs::symlink_metadata(&s.neu).is_ok() {
                if let Some(e) = s.ziel.parent() {
                    fs::create_dir_all(e).map_err(|_| Code::Intern)?;
                }
                fs::rename(&s.neu, &s.ziel).map_err(|_| Code::Intern)?;
                let regel = if s.ziel == s.ort {
                    s.wurzel.regel
                } else {
                    s.wurzel.regel_fuer(&rel_von(&s.ort, &s.ziel))
                };
                let ordner = s.ziel.is_dir();
                if !self
                    .env
                    .rechte_pruefen(&s.ziel, regel, s.person.as_deref(), ordner)
                {
                    return Err(Code::Intern);
                }
            }
        }
        for (k, person, dateien) in &plan.rueckspiel {
            self.env
                .rueckspiel_ablegen(*k, person.as_deref(), dateien)?;
        }
        Ok(())
    }
}

fn rel_von(ort: &Path, ziel: &Path) -> String {
    ziel.strip_prefix(ort)
        .map(|p| {
            p.iter()
                .map(|t| t.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default()
}

/// Classes the restore cannot place itself under Windows: they go to the restore folder (section 20).
fn nur_rueckspiel(regel: Regel) -> bool {
    matches!(regel, Regel::Windows(Klasse::Eigen(_) | Klasse::Person))
}

#[derive(Debug, Clone)]
struct Schritt {
    ziel: PathBuf,
    neu: PathBuf,
    vorher: PathBuf,
    wurzel: Wurzel,
    person: Option<String>,
    ort: PathBuf,
}

#[derive(Debug, Default)]
struct Plan {
    schritte: Vec<Schritt>,
    rueckspiel: Vec<(Klasse, Option<String>, Dateien)>,
}

/// The files of one restore folder: path relative to the service and bytes.
type Dateien = Vec<(String, Vec<u8>)>;

/// Brings `vorher/` back, step by step from the last one (section 10.4, point 4, and `--zurueck`).
fn zurueckspielen(schritte: &[Schritt]) {
    let paare: Vec<(PathBuf, PathBuf, PathBuf)> = schritte
        .iter()
        .map(|s| (s.ziel.clone(), s.neu.clone(), s.vorher.clone()))
        .collect();
    zurueck_paare(&paare);
}

fn zurueck_paare(paare: &[(PathBuf, PathBuf, PathBuf)]) {
    for (ziel, neu, vorher) in paare.iter().rev() {
        if fs::symlink_metadata(vorher).is_ok() {
            pfade::entfernen(ziel);
            let _ = fs::rename(vorher, ziel);
        } else if fs::symlink_metadata(neu).is_err() {
            // The new part was placed where nothing stood before.
            pfade::entfernen(ziel);
        }
        // Else nothing happened to this part yet.
    }
}

/// `wb wiederherstellen --zurueck` (section 10.4).
///
/// # Errors
/// `sich.nicht_erhoeht`, `sich.intern` for a mark that cannot be read.
pub fn zurueck(env: &dyn Umgebung) -> Result<(), Code> {
    if !env.erhoeht() {
        return Err(Code::NichtErhoeht);
    }
    let marke = env.schluessel_ordner().join(MARKE);
    let Ok(b) = fs::read(&marke) else {
        return Ok(());
    };
    let v: Value = serde_json::from_slice(&b).map_err(|_| Code::Intern)?;
    let mut paare = Vec::new();
    for s in v
        .get("schritte")
        .and_then(Value::as_array)
        .ok_or(Code::Intern)?
    {
        let p = |n: &str| {
            s.get(n)
                .and_then(Value::as_str)
                .map(PathBuf::from)
                .ok_or(Code::Intern)
        };
        paare.push((p("ziel")?, p("neu")?, p("vorher")?));
    }
    zurueck_paare(&paare);
    if let Some(pz) = v.get("pruefziel").and_then(Value::as_str) {
        let pz = PathBuf::from(pz);
        if pz == env.pruefziel_vorgabe() {
            let _ = fs::remove_dir_all(&pz);
        } else {
            pruefziel_entfernen(&pz, false);
        }
    }
    pfade::entfernen(&marke);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quellen() {
        assert_eq!(quelle_von("vorgabe-2026-12.jsonl"), Some("vorgabe"));
        assert_eq!(quelle_von("vorgabe.anker.jsonl"), Some("vorgabe"));
        assert_eq!(quelle_von("ordnermarke-2026-01.jsonl"), Some("ordnermarke"));
        assert_eq!(quelle_von("-2026-12.jsonl"), None);
        assert_eq!(quelle_von("vorgabe-2026-1x.jsonl"), None);
        assert_eq!(quelle_von("notiz.txt"), None);
        assert_eq!(quelle_von(".anker.jsonl"), None);
    }

    #[test]
    fn marken() {
        let m = "a".repeat(64);
        let z = format!(
            "{{\"aktionsname\":\"person.geloescht\",\"ergebnis\":\"geloescht\",\"loeschmarke\":\"{m}\"}}\nkaputt\n\
             {{\"aktionsname\":\"person.geloescht\",\"ergebnis\":\"unbekannt\",\"loeschmarke\":null}}\n"
        );
        assert_eq!(
            loeschmarken(z.as_bytes()).into_iter().collect::<Vec<_>>(),
            vec![m]
        );
    }
}

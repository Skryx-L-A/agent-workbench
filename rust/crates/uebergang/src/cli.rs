//! The four commands `plan`, `apply`, `check`, `rollback` and the exit codes (contract, section 5).
//!
//! Order of the checks in every command: exit 2, then exit 6, then exit 3 (all inputs read and checked for form), then
//! exit 5 (first the content of the class file, then the findings). No environment variable is read.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use formate::kette::sha256_hex;
use serde_json::{Map, Value};

use crate::Fehler;
use crate::ausgabe::{
    Bericht, DateiZeile, Protokollzeile, Schritt, bericht_zahlen, check_ausgabe, json_bytes,
    plan_ausgabe, rollback_ausgabe, rueckweg_bericht,
};
use crate::eingabe::{ALTKLASSEN, Eintrag, IstStand, Klassendatei, ist_lesen, klassendatei_lesen};
use crate::journal::{Datei, Journal, Lauf, Zustand, atomar_schreiben};
use crate::klassen::Klassen;
use crate::pruefung::pruefen;
use crate::rechnung::{Klassenstand, Rechnung, Regeldatei, rechnen};
use crate::vault;

/// A parsed call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Befehl {
    /// `plan <vault> --vorgabe V --klassen K [--ist I] [--regeln R] [--stand S]`.
    Plan {
        /// The vault.
        vault: PathBuf,
        /// The settings.
        vorgabe: PathBuf,
        /// The class file.
        klassen: PathBuf,
        /// The old state.
        ist: Option<PathBuf>,
        /// The rule file, only for `dateien[].vorher`.
        regeln: Option<PathBuf>,
        /// The stamps, only for `dateien[].vorher`.
        stand: Option<PathBuf>,
    },
    /// `apply <vault> --vorgabe V --klassen K --regeln R --stand S --journal J [--ist I]`.
    Apply {
        /// The vault.
        vault: PathBuf,
        /// The settings.
        vorgabe: PathBuf,
        /// The class file.
        klassen: PathBuf,
        /// The old state.
        ist: Option<PathBuf>,
        /// The rule file to write.
        regeln: PathBuf,
        /// The stamps to write.
        stand: PathBuf,
        /// The journal folder.
        journal: PathBuf,
    },
    /// `check <vault> --vorgabe V --regeln R --stand S --journal J [--ist I]`.
    Check {
        /// The vault.
        vault: PathBuf,
        /// The settings.
        vorgabe: PathBuf,
        /// The rule file.
        regeln: PathBuf,
        /// The stamps.
        stand: PathBuf,
        /// The journal folder.
        journal: PathBuf,
        /// A fresh old state for `unter_ist`.
        ist: Option<PathBuf>,
    },
    /// `rollback <vault> --regeln R --stand S --journal J`.
    Rollback {
        /// The vault.
        vault: PathBuf,
        /// The rule file.
        regeln: PathBuf,
        /// The stamps.
        stand: PathBuf,
        /// The journal folder.
        journal: PathBuf,
    },
}

/// A wrong call with the reason for stderr.
fn aufruf(text: &str) -> Fehler {
    Fehler::Aufruf(text.to_owned())
}

/// The vault and the long options of a call; `erlaubt` names the options of the command (without `--`).
#[allow(clippy::similar_names, reason = "wort is the option, wert its value")]
fn zerlegen(
    rest: &[String],
    erlaubt: &[&str],
) -> Result<(PathBuf, BTreeMap<String, PathBuf>), Fehler> {
    let mut vault: Option<PathBuf> = None;
    let mut werte: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut i = 0;
    while i < rest.len() {
        let wort = &rest[i];
        if let Some(name) = wort.strip_prefix("--") {
            if !erlaubt.contains(&name) {
                return Err(Fehler::Aufruf(format!("unknown option {wort}")));
            }
            let Some(wert) = rest.get(i + 1) else {
                return Err(Fehler::Aufruf(format!("option {wort} has no value")));
            };
            if wert.is_empty() || wert.starts_with('-') {
                return Err(Fehler::Aufruf(format!("option {wort} has no value")));
            }
            if werte.insert(name.to_owned(), PathBuf::from(wert)).is_some() {
                return Err(Fehler::Aufruf(format!("option {wort} is repeated")));
            }
            i += 2;
        } else if wort.starts_with('-') {
            return Err(Fehler::Aufruf(format!(
                "only long options are known, not {wort}"
            )));
        } else {
            if wort.is_empty() || vault.is_some() {
                return Err(aufruf("exactly one vault is expected"));
            }
            vault = Some(PathBuf::from(wort));
            i += 1;
        }
    }
    let vault = vault.ok_or_else(|| aufruf("the vault is missing"))?;
    Ok((vault, werte))
}

/// A required option.
fn pflicht(werte: &mut BTreeMap<String, PathBuf>, name: &str) -> Result<PathBuf, Fehler> {
    werte
        .remove(name)
        .ok_or_else(|| Fehler::Aufruf(format!("option --{name} is missing")))
}

/// Parses the arguments; only long options, each at most once.
///
/// # Errors
///
/// [`Fehler::Aufruf`] for an unknown command or option, a short form, a missing or repeated argument.
pub fn befehl_lesen(args: &[String]) -> Result<Befehl, Fehler> {
    let Some((kommando, rest)) = args.split_first() else {
        return Err(aufruf(
            "a command is missing: plan, apply, check or rollback",
        ));
    };
    match kommando.as_str() {
        "plan" => {
            let (vault, mut w) = zerlegen(rest, &["vorgabe", "klassen", "ist", "regeln", "stand"])?;
            Ok(Befehl::Plan {
                vault,
                vorgabe: pflicht(&mut w, "vorgabe")?,
                klassen: pflicht(&mut w, "klassen")?,
                ist: w.remove("ist"),
                regeln: w.remove("regeln"),
                stand: w.remove("stand"),
            })
        }
        "apply" => {
            let (vault, mut w) = zerlegen(
                rest,
                &["vorgabe", "klassen", "ist", "regeln", "stand", "journal"],
            )?;
            Ok(Befehl::Apply {
                vault,
                vorgabe: pflicht(&mut w, "vorgabe")?,
                klassen: pflicht(&mut w, "klassen")?,
                regeln: pflicht(&mut w, "regeln")?,
                stand: pflicht(&mut w, "stand")?,
                journal: pflicht(&mut w, "journal")?,
                ist: w.remove("ist"),
            })
        }
        "check" => {
            let (vault, mut w) = zerlegen(rest, &["vorgabe", "ist", "regeln", "stand", "journal"])?;
            Ok(Befehl::Check {
                vault,
                vorgabe: pflicht(&mut w, "vorgabe")?,
                regeln: pflicht(&mut w, "regeln")?,
                stand: pflicht(&mut w, "stand")?,
                journal: pflicht(&mut w, "journal")?,
                ist: w.remove("ist"),
            })
        }
        "rollback" => {
            let (vault, mut w) = zerlegen(rest, &["regeln", "stand", "journal"])?;
            Ok(Befehl::Rollback {
                vault,
                regeln: pflicht(&mut w, "regeln")?,
                stand: pflicht(&mut w, "stand")?,
                journal: pflicht(&mut w, "journal")?,
            })
        }
        andere => Err(Fehler::Aufruf(format!("unknown command {andere}"))),
    }
}

// ---- Reading inputs ---------------------------------------------------------------------------------------------------

/// The bytes of an input file; any failure is exit 3 with the name of the input.
fn lesen(pfad: &Path, name: &'static str) -> Result<Vec<u8>, Fehler> {
    fs::read(pfad).map_err(|_| Fehler::Unlesbar(name))
}

/// The bytes of a file that may be missing.
fn lesen_oder_fehlt(pfad: &Path, name: &'static str) -> Result<Option<Vec<u8>>, Fehler> {
    match fs::read(pfad) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Fehler::Unlesbar(name)),
    }
}

/// Whether any JSON object in the (already valid) text has a repeated key, compared after decoding.
fn hat_doppelten_schluessel(text: &str) -> bool {
    // One key set per open object; `None` for an open list.
    let mut stapel: Vec<Option<BTreeSet<String>>> = Vec::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' => {
                stapel.push(Some(BTreeSet::new()));
                i += 1;
            }
            b'[' => {
                stapel.push(None);
                i += 1;
            }
            b'}' | b']' => {
                stapel.pop();
                i += 1;
            }
            b'"' => {
                let anfang = i;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                let ende = i.min(b.len().saturating_sub(1));
                i += 1;
                let mut j = i;
                while j < b.len() && matches!(b[j], b' ' | b'\t' | b'\n' | b'\r') {
                    j += 1;
                }
                if j < b.len()
                    && b[j] == b':'
                    && let Some(Some(menge)) = stapel.last_mut()
                {
                    match serde_json::from_str::<String>(&text[anfang..=ende]) {
                        Ok(schluessel) => {
                            if !menge.insert(schluessel) {
                                return true;
                            }
                        }
                        Err(_) => return true,
                    }
                }
            }
            _ => i += 1,
        }
    }
    false
}

/// Only keys of the list in an object.
fn nur_diese(objekt: &Map<String, Value>, erlaubt: &[&str]) -> Option<()> {
    objekt
        .keys()
        .all(|k| erlaubt.contains(&k.as_str()))
        .then_some(())
}

/// A text value.
fn text(wert: &Value) -> Option<String> {
    wert.as_str().map(str::to_owned)
}

/// A list of texts.
fn texte(wert: &Value) -> Option<Vec<String>> {
    wert.as_array()?.iter().map(text).collect()
}

/// A list of texts that may be missing.
fn texte_oder_leer(objekt: &Map<String, Value>, name: &str) -> Option<Vec<String>> {
    match objekt.get(name) {
        None => Some(Vec::new()),
        Some(w) => texte(w),
    }
}

/// One route of the settings.
fn route_lesen(wert: &Value) -> Option<datentor::Route> {
    let o = wert.as_object()?;
    nur_diese(o, &["schluessel", "art", "klasse"])?;
    let art = match o.get("art")?.as_str()? {
        "cloud" => datentor::Art::Cloud,
        "lokal" => datentor::Art::Lokal,
        _ => return None,
    };
    let klasse = match o.get("klasse") {
        None | Some(Value::Null) => None,
        Some(k) => Some(text(k)?),
    };
    Some(datentor::Route {
        schluessel: text(o.get("schluessel")?)?,
        art,
        klasse,
    })
}

/// One customer of the settings.
fn kunde_lesen(wert: &Value) -> Option<datentor::Kunde> {
    let o = wert.as_object()?;
    nur_diese(o, &["schluessel", "erlaubt", "verboten"])?;
    Some(datentor::Kunde {
        schluessel: text(o.get("schluessel")?)?,
        erlaubt: texte_oder_leer(o, "erlaubt")?,
        verboten: texte_oder_leer(o, "verboten")?,
    })
}

/// One release of the settings.
fn freigabe_lesen(wert: &Value) -> Option<datentor::Freigabe> {
    let o = wert.as_object()?;
    nur_diese(o, &["route", "kunde"])?;
    Some(datentor::Freigabe {
        route: text(o.get("route")?)?,
        kunde: text(o.get("kunde")?)?,
    })
}

/// One entry of the block `modellklassen`.
fn modellklassen_lesen(wert: &Value) -> Option<datentor::Modellklassen> {
    let o = wert.as_object()?;
    nur_diese(o, &["anbieter", "modell", "klassen"])?;
    let modell = match o.get("modell") {
        None => None,
        Some(m) => Some(text(m)?),
    };
    Some(datentor::Modellklassen {
        anbieter: text(o.get("anbieter")?)?,
        modell,
        klassen: texte(o.get("klassen")?)?,
    })
}

/// The settings of contract 3, section 2, checked through `datentor::Vorgabe::neu`; the same reading as the program
/// `datentor`, whose reader is private to that program.
fn vorgabe_aus_wert(wert: &Value) -> Option<datentor::Vorgabe> {
    let v = wert.as_object()?;
    nur_diese(
        v,
        &[
            "klassen",
            "vorgabestufe",
            "routen",
            "kunden",
            "kundendaten_an_cloud",
            "modellklassen",
        ],
    )?;
    let klassen = texte(v.get("klassen")?)?;
    let stufe = match v.get("vorgabestufe") {
        None => None,
        Some(s) => Some(text(s)?),
    };
    let routen = v
        .get("routen")?
        .as_array()?
        .iter()
        .map(route_lesen)
        .collect::<Option<Vec<_>>>()?;
    let kunden = v
        .get("kunden")?
        .as_array()?
        .iter()
        .map(kunde_lesen)
        .collect::<Option<Vec<_>>>()?;
    let freigaben = match v.get("kundendaten_an_cloud") {
        None => Vec::new(),
        Some(k) => {
            let o = k.as_object()?;
            nur_diese(o, &["vorgabe", "freigaben"])?;
            if o.get("vorgabe")?.as_str()? != "nie" {
                return None;
            }
            match o.get("freigaben") {
                None => Vec::new(),
                Some(l) => l
                    .as_array()?
                    .iter()
                    .map(freigabe_lesen)
                    .collect::<Option<Vec<_>>>()?,
            }
        }
    };
    let modellklassen = match v.get("modellklassen") {
        None => Vec::new(),
        Some(m) => m
            .as_array()?
            .iter()
            .map(modellklassen_lesen)
            .collect::<Option<Vec<_>>>()?,
    };
    datentor::Vorgabe::neu(klassen, stufe, routen, kunden, freigaben)
        .ok()?
        .mit_modellklassen(modellklassen)
        .ok()
}

/// Reads the settings file: the classes, the default class and the customers, and the hash of the bytes.
fn vorgabe_laden(pfad: &Path) -> Result<(Klassen, String), Fehler> {
    let bytes = lesen(pfad, "vorgabe")?;
    let unlesbar = || Fehler::Unlesbar("vorgabe");
    let roh = std::str::from_utf8(&bytes).map_err(|_| unlesbar())?;
    let wert: Value = serde_json::from_str(roh).map_err(|_| unlesbar())?;
    if hat_doppelten_schluessel(roh) {
        return Err(unlesbar());
    }
    let vorgabe = vorgabe_aus_wert(&wert).ok_or_else(unlesbar)?;
    Ok((Klassen::aus_vorgabe(&vorgabe), sha256_hex(&bytes)))
}

/// A class file that never fails a check, only to read the old state for its form when the real class file is invalid.
fn neutrale_klassendatei(klassen: &Klassen) -> Klassendatei {
    Klassendatei {
        sha256: String::new(),
        altklassen: ALTKLASSEN
            .iter()
            .map(|name| ((*name).to_owned(), klassen.hoechste().to_owned()))
            .collect(),
        altkunden: BTreeMap::new(),
        vorgabe: klassen.stufe.clone(),
        ordner: BTreeMap::new(),
    }
}

/// The class file and the old state. An invalid class file does not hide an old state of the wrong form: exit 3 goes first.
fn klassendatei_und_ist(
    klassen: &Klassen,
    kd_bytes: &[u8],
    ist_bytes: Option<&[u8]>,
) -> Result<(Klassendatei, Option<IstStand>), Fehler> {
    match klassendatei_lesen(kd_bytes, klassen) {
        Ok(kd) => {
            let ist = match ist_bytes {
                None => None,
                Some(b) => Some(ist_lesen(b, klassen, &kd)?),
            };
            Ok((kd, ist))
        }
        Err(Fehler::KlassendateiUngueltig(grund)) => {
            if let Some(b) = ist_bytes {
                ist_lesen(b, klassen, &neutrale_klassendatei(klassen))?;
            }
            Err(Fehler::KlassendateiUngueltig(grund))
        }
        Err(andere) => Err(andere),
    }
}

/// The class file as the rule file carries it, for the translation of a fresh old state in `check`.
fn klassendatei_aus_regeln(regeln: &Regeldatei) -> Klassendatei {
    Klassendatei {
        sha256: regeln.klassen_sha256.clone(),
        altklassen: regeln.altklassen.clone(),
        altkunden: regeln.altkunden.clone(),
        vorgabe: regeln.vorgabe.clone(),
        ordner: regeln
            .ordner
            .iter()
            .map(|(pfad, regel)| {
                (
                    pfad.clone(),
                    Eintrag {
                        klasse: regel.klasse.clone(),
                        kunden: regel.kunden.clone(),
                        senken: regel.senken,
                    },
                )
            })
            .collect(),
    }
}

// ---- Exit 2 -----------------------------------------------------------------------------------------------------------

/// Exit 2 when one of the paths lies inside the vault. A vault that cannot be resolved is left to the exit 3 of the read.
fn nicht_im_vault(vault: &Path, pfade: &[(&str, &Path)]) -> Result<(), Fehler> {
    for (name, pfad) in pfade {
        if matches!(vault::liegt_im_vault(vault, pfad), Ok(true)) {
            return Err(Fehler::Aufruf(format!("{name} lies inside the vault")));
        }
    }
    Ok(())
}

/// Exit 2 when the outputs of `apply` are not distinct from each other, from the journal and from the inputs.
fn ausgaben_getrennt(
    regeln: &Path,
    stand: &Path,
    journal: &Path,
    eingaben: &[&Path],
) -> Result<(), Fehler> {
    let r = vault::aufloesen(regeln);
    let s = vault::aufloesen(stand);
    let j = vault::aufloesen(journal);
    if r == s {
        return Err(aufruf("--regeln and --stand name the same file"));
    }
    if r.starts_with(&j) || s.starts_with(&j) {
        return Err(aufruf("--regeln and --stand lie inside the journal folder"));
    }
    for e in eingaben {
        let e = vault::aufloesen(e);
        if e == r || e == s || e.starts_with(&j) {
            return Err(aufruf(
                "an input is also an output or lies inside the journal folder",
            ));
        }
    }
    Ok(())
}

// ---- The commands -----------------------------------------------------------------------------------------------------

/// The hash of the bytes of a file, `None` when it is missing.
fn hash_von(bytes: Option<&[u8]>) -> Option<String> {
    bytes.map(sha256_hex)
}

/// The files that change: name as given, hash before and hash after; a file that stays equal is not listed.
fn datei_zeilen(
    r: &Rechnung,
    regeln: (&str, Option<&[u8]>),
    stand: (&str, Option<&[u8]>),
) -> Vec<DateiZeile> {
    let kandidaten = [
        (regeln, r.regeldatei.bytes()),
        (stand, r.klassenstand.bytes()),
    ];
    let mut zeilen = Vec::new();
    for ((name, vorher), neu) in kandidaten {
        let nachher = sha256_hex(&neu);
        let vorher_hash = hash_von(vorher);
        if vorher_hash.as_deref() != Some(nachher.as_str()) {
            zeilen.push((name.to_owned(), vorher_hash, nachher));
        }
    }
    zeilen
}

/// The result of a calculation from the inputs of `plan` and `apply`.
struct Gerechnet {
    klassendatei: Klassendatei,
    rechnung: Rechnung,
    vorgabe_sha: String,
    ist_sha: Option<String>,
    einheiten: Vec<crate::rechnung::Einheit>,
}

/// Reads and checks every input, then calculates. The order is the one of the contract: all reads and forms (exit 3), then
/// the content of the class file (exit 5).
fn rechnen_aus(
    vault: &Path,
    vorgabe: &Path,
    klassen: &Path,
    ist: Option<&Path>,
) -> Result<Gerechnet, Fehler> {
    let (k, vorgabe_sha) = vorgabe_laden(vorgabe)?;
    let kd_bytes = lesen(klassen, "klassendatei")?;
    let ist_bytes = match ist {
        None => None,
        Some(p) => Some(lesen(p, "ist")?),
    };
    let kd_und_ist = klassendatei_und_ist(&k, &kd_bytes, ist_bytes.as_deref());
    let einheiten = vault::einheiten(vault)?;
    let (kd, ist_stand) = kd_und_ist?;
    let rechnung = rechnen(&k, &kd, ist_stand.as_ref(), &einheiten);
    Ok(Gerechnet {
        klassendatei: kd,
        rechnung,
        vorgabe_sha,
        ist_sha: ist_bytes.as_deref().map(sha256_hex),
        einheiten,
    })
}

/// `plan`: the same calculation as `apply`, nothing written anywhere.
fn plan(
    vault: &Path,
    vorgabe: &Path,
    klassen: &Path,
    ist: Option<&Path>,
    regeln: Option<&Path>,
    stand: Option<&Path>,
) -> Result<(u8, Value), Fehler> {
    let mut ausgaben: Vec<(&str, &Path)> = Vec::new();
    if let Some(p) = regeln {
        ausgaben.push(("--regeln", p));
    }
    if let Some(p) = stand {
        ausgaben.push(("--stand", p));
    }
    nicht_im_vault(vault, &ausgaben)?;
    let g = rechnen_aus(vault, vorgabe, klassen, ist)?;
    let vorher_r = match regeln {
        None => None,
        Some(p) => lesen_oder_fehlt(p, "regeln")?,
    };
    let vorher_s = match stand {
        None => None,
        Some(p) => lesen_oder_fehlt(p, "stand")?,
    };
    let name_r = regeln.map_or_else(|| "regeln".to_owned(), |p| p.to_string_lossy().into_owned());
    let name_s = stand.map_or_else(|| "stand".to_owned(), |p| p.to_string_lossy().into_owned());
    let zeilen = datei_zeilen(
        &g.rechnung,
        (&name_r, vorher_r.as_deref()),
        (&name_s, vorher_s.as_deref()),
    );
    let code = if g.rechnung.blockiert() { 5 } else { 0 };
    Ok((
        code,
        plan_ausgabe(&g.rechnung, !zeilen.is_empty(), false, &zeilen),
    ))
}

/// The folders on the way to `pfad` that do not exist yet, the shallowest first.
fn fehlende_ordner(pfad: &Path) -> Vec<PathBuf> {
    let mut fehlt = Vec::new();
    let mut stufe = pfad.parent();
    while let Some(p) = stufe {
        if p.as_os_str().is_empty() || p.exists() {
            break;
        }
        fehlt.push(p.to_path_buf());
        stufe = p.parent();
    }
    fehlt.reverse();
    fehlt
}

/// The text of a path for the output.
fn pfad_text(pfad: &Path) -> String {
    pfad.to_string_lossy().into_owned()
}

/// `apply`: calculates, then writes stamps, rule file, report and log line with lock and stack.
fn apply(
    vault: &Path,
    vorgabe: &Path,
    klassen: &Path,
    ist: Option<&Path>,
    regeln: &Path,
    stand: &Path,
    journal_pfad: &Path,
) -> Result<(u8, Value), Fehler> {
    nicht_im_vault(
        vault,
        &[
            ("--regeln", regeln),
            ("--stand", stand),
            ("--journal", journal_pfad),
        ],
    )?;
    let mut eingaben = vec![vorgabe, klassen];
    eingaben.extend(ist);
    ausgaben_getrennt(regeln, stand, journal_pfad, &eingaben)?;
    let mut journal = Journal::lesen(journal_pfad)?;
    if journal.zustand_text() == "offen" {
        return Err(Fehler::JournalOffen);
    }
    let g = rechnen_aus(vault, vorgabe, klassen, ist)?;
    let regeln_pfad = vault::aufloesen(regeln);
    let stand_pfad = vault::aufloesen(stand);
    let vorher_r = lesen_oder_fehlt(&regeln_pfad, "regeln")?;
    let vorher_s = lesen_oder_fehlt(&stand_pfad, "stand")?;
    let zeilen = datei_zeilen(
        &g.rechnung,
        (&pfad_text(regeln), vorher_r.as_deref()),
        (&pfad_text(stand), vorher_s.as_deref()),
    );
    let geaendert = !zeilen.is_empty();
    if g.rechnung.blockiert() {
        return Ok((5, plan_ausgabe(&g.rechnung, geaendert, false, &zeilen)));
    }
    if !geaendert {
        return Ok((0, plan_ausgabe(&g.rechnung, false, true, &zeilen)));
    }
    schreiben_und_abschliessen(
        vault,
        &mut journal,
        &g,
        [(stand_pfad, vorher_s), (regeln_pfad, vorher_r)],
    )?;
    Ok((0, plan_ausgabe(&g.rechnung, true, true, &zeilen)))
}

/// The write part of `apply`: lock, run `begonnen`, the files, report and log line, run `fertig`.
fn schreiben_und_abschliessen(
    vault: &Path,
    journal: &mut Journal,
    g: &Gerechnet,
    ziele: [(PathBuf, Option<Vec<u8>>); 2],
) -> Result<(), Fehler> {
    let sperre = journal.sperren()?;
    journal.neu_laden(&sperre)?;
    if journal.zustand_text() == "offen" {
        return Err(Fehler::JournalOffen);
    }
    let manifest = vault::manifest(vault)?;
    // A note that changed between the first read and now would make the units and the manifest disagree.
    if g.einheiten
        .iter()
        .any(|e| manifest.get(&e.rel) != Some(&e.sha256))
    {
        return Err(Fehler::Unlesbar("vault"));
    }
    let neu = [
        g.rechnung.klassenstand.bytes(),
        g.rechnung.regeldatei.bytes(),
    ];
    let mut dateien = Vec::new();
    let mut schreiben: Vec<(PathBuf, &[u8])> = Vec::new();
    let mut angelegt: Vec<PathBuf> = Vec::new();
    for ((pfad, vorher), bytes) in ziele.into_iter().zip(&neu) {
        if vorher.as_deref() == Some(bytes.as_slice()) {
            continue;
        }
        angelegt.extend(fehlende_ordner(&pfad));
        dateien.push(Datei {
            pfad: pfad.clone(),
            vorher,
            nachher: sha256_hex(bytes),
        });
        schreiben.push((pfad, bytes.as_slice()));
    }
    angelegt.sort_by_key(|p| p.components().count());
    angelegt.dedup();
    let nummer = journal.naechste_nummer();
    let lauf = Lauf {
        nummer,
        zustand: Zustand::Begonnen,
        dateien,
        angelegt,
        einheiten: g
            .einheiten
            .iter()
            .map(|e| (e.rel.clone(), e.sha256.clone()))
            .collect(),
        manifest,
    };
    journal.beginnen(lauf, &sperre)?;
    for (pfad, bytes) in &schreiben {
        if let Some(eltern) = pfad.parent() {
            fs::create_dir_all(eltern).map_err(|_| Fehler::SchreibenFehlgeschlagen)?;
        }
        atomar_schreiben(pfad, bytes)?;
    }
    let eingaben_sha = [
        Some(g.klassendatei.sha256.clone()),
        Some(g.vorgabe_sha.clone()),
        g.ist_sha.clone(),
    ];
    let bericht = Bericht::aus_rechnung(nummer, &g.klassendatei, eingaben_sha, &g.rechnung);
    let zeile = Protokollzeile {
        schritt: Schritt::Apply,
        lauf: nummer,
        klassen_sha256: Some(g.klassendatei.sha256.clone()),
        regeln_sha256: bericht.regeln_sha256.clone(),
        stand_sha256: bericht.stand_sha256.clone(),
        bericht_sha256: sha256_hex(&bericht.bytes()),
        einheiten: bericht.einheiten,
        befunde: g.rechnung.befunde.len(),
    };
    journal.abschliessen(&bericht, &zeile, &sperre)
}

/// `check`: reads only; compares the transferred state with the units of the last finished run.
fn check(
    vault: &Path,
    vorgabe: &Path,
    regeln: &Path,
    stand: &Path,
    journal_pfad: &Path,
    ist: Option<&Path>,
) -> Result<(u8, Value), Fehler> {
    nicht_im_vault(
        vault,
        &[
            ("--regeln", regeln),
            ("--stand", stand),
            ("--journal", journal_pfad),
        ],
    )?;
    let journal = Journal::lesen(journal_pfad)?;
    if journal.zustand_text() == "offen" {
        return Err(Fehler::JournalOffen);
    }
    let (k, _) = vorgabe_laden(vorgabe)?;
    let regeldatei = Regeldatei::lesen(&lesen(regeln, "regeln")?, &k)?;
    let klassenstand = Klassenstand::lesen(&lesen(stand, "stand")?, &k)?;
    let ist_stand = match ist {
        None => None,
        Some(p) => Some(ist_lesen(
            &lesen(p, "ist")?,
            &k,
            &klassendatei_aus_regeln(&regeldatei),
        )?),
    };
    let jetzt = vault::einheiten(vault)?;
    let alt: BTreeMap<String, String> = match journal.letzter_offener() {
        Some(l) if l.zustand == Zustand::Fertig => l.einheiten.clone(),
        _ => BTreeMap::new(),
    };
    let p = pruefen(
        &k,
        &alt,
        &jetzt,
        &regeldatei,
        &klassenstand,
        ist_stand.as_ref(),
    );
    let zustand = journal.zustand_text();
    let gruen = p.gruen() && zustand == "fertig";
    Ok((if gruen { 0 } else { 7 }, check_ausgabe(&p, zustand)))
}

/// The paths of the vault whose file differs from the manifest of the run, is missing or is new.
fn abweichungen(alt: &BTreeMap<String, String>, jetzt: &BTreeMap<String, String>) -> Vec<String> {
    let mut liste = Vec::new();
    for (pfad, hash) in alt {
        if jetzt.get(pfad) != Some(hash) {
            liste.push(pfad.clone());
        }
    }
    for pfad in jetzt.keys() {
        if !alt.contains_key(pfad) {
            liste.push(pfad.clone());
        }
    }
    liste.sort();
    liste
}

/// `rollback`: restores the outputs of the last run, then compares the vault with its manifest.
fn rollback(
    vault: &Path,
    regeln: &Path,
    stand: &Path,
    journal_pfad: &Path,
) -> Result<(u8, Value), Fehler> {
    nicht_im_vault(
        vault,
        &[
            ("--regeln", regeln),
            ("--stand", stand),
            ("--journal", journal_pfad),
        ],
    )?;
    let mut journal = Journal::lesen(journal_pfad)?;
    if journal.letzter_offener().is_none() {
        return Ok((0, rollback_ausgabe(&[], &[])));
    }
    let regeln_pfad = vault::aufloesen(regeln);
    let stand_pfad = vault::aufloesen(stand);
    let jetzt = vault::manifest(vault)?;
    let sperre = journal.sperren()?;
    journal.neu_laden(&sperre)?;
    let Some(lauf) = journal.letzter_offener().cloned() else {
        return Ok((0, rollback_ausgabe(&[], &[])));
    };
    if lauf
        .dateien
        .iter()
        .any(|d| d.pfad != regeln_pfad && d.pfad != stand_pfad)
    {
        return Err(aufruf(
            "--regeln and --stand do not name the files of the run",
        ));
    }
    let alter_bericht = journal.bericht_lesen(lauf.nummer);
    let wieder = journal.zuruecknehmen(&sperre)?.unwrap_or_default();
    let abweichend = abweichungen(&lauf.manifest, &jetzt);
    let vault_gleich = abweichend.is_empty();
    let regeln_sha = lesen_oder_fehlt(&regeln_pfad, "regeln")?
        .as_deref()
        .map(sha256_hex);
    let stand_sha = lesen_oder_fehlt(&stand_pfad, "stand")?
        .as_deref()
        .map(sha256_hex);
    let bericht = rueckweg_bericht(
        alter_bericht.as_ref(),
        lauf.nummer,
        regeln_sha.as_deref(),
        stand_sha.as_deref(),
        vault_gleich,
    );
    let bericht_bytes = json_bytes(&bericht);
    let (einheiten, befunde) = bericht_zahlen(&bericht);
    let zeile = Protokollzeile {
        schritt: Schritt::Rollback,
        lauf: lauf.nummer,
        klassen_sha256: bericht["eingaben"]["klassen_sha256"]
            .as_str()
            .map(str::to_owned),
        regeln_sha256: regeln_sha,
        stand_sha256: stand_sha,
        bericht_sha256: sha256_hex(&bericht_bytes),
        einheiten,
        befunde,
    };
    journal.rueckweg_schreiben(lauf.nummer, &bericht_bytes, &zeile, &sperre)?;
    let mut liste: Vec<(String, Option<String>)> = wieder
        .iter()
        .map(|(pfad, nach)| (pfad_text(pfad), nach.clone()))
        .collect();
    liste.sort();
    Ok((
        if vault_gleich { 0 } else { 7 },
        rollback_ausgabe(&liste, &abweichend),
    ))
}

/// Runs a parsed call.
fn ausfuehren(args: &[String]) -> Result<(u8, Value), Fehler> {
    match befehl_lesen(args)? {
        Befehl::Plan {
            vault,
            vorgabe,
            klassen,
            ist,
            regeln,
            stand,
        } => plan(
            &vault,
            &vorgabe,
            &klassen,
            ist.as_deref(),
            regeln.as_deref(),
            stand.as_deref(),
        ),
        Befehl::Apply {
            vault,
            vorgabe,
            klassen,
            ist,
            regeln,
            stand,
            journal,
        } => apply(
            &vault,
            &vorgabe,
            &klassen,
            ist.as_deref(),
            &regeln,
            &stand,
            &journal,
        ),
        Befehl::Check {
            vault,
            vorgabe,
            regeln,
            stand,
            journal,
            ist,
        } => check(&vault, &vorgabe, &regeln, &stand, &journal, ist.as_deref()),
        Befehl::Rollback {
            vault,
            regeln,
            stand,
            journal,
        } => rollback(&vault, &regeln, &stand, &journal),
    }
}

/// The text of an error for stderr; it names the input, never its content.
fn meldung(fehler: &Fehler) -> String {
    match fehler {
        Fehler::Aufruf(grund) => format!("wrong call: {grund}"),
        Fehler::Unlesbar(name) => format!("input unreadable or of the wrong form: {name}"),
        Fehler::SchreibenFehlgeschlagen => {
            "a write step failed; the run stays open in the journal".to_owned()
        }
        Fehler::KlassendateiUngueltig(grund) => {
            format!("the class file is invalid: {}", grund.code())
        }
        Fehler::GeaendertSeitApply => {
            "a file written by the run was changed since; nothing was restored".to_owned()
        }
        Fehler::JournalOffen => "the journal is locked or a run is open".to_owned(),
    }
}

/// Runs one call: one JSON line on `out` for exit 0, 3, 5, 6 and 7, human text on `err`; returns the exit code.
pub fn run<O: Write, E: Write>(args: &[String], out: &mut O, err: &mut E) -> u8 {
    match ausfuehren(args) {
        Ok((code, wert)) => {
            // A closed pipe is the reader's decision; the exit code still tells the result.
            let _ = writeln!(out, "{wert}");
            code
        }
        Err(fehler) => {
            let _ = writeln!(err, "uebergang: {}", meldung(&fehler));
            if let Some(wert) = fehler.als_json() {
                let _ = writeln!(out, "{wert}");
            }
            fehler.code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(teile: &[&str]) -> Vec<String> {
        teile.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn plan_nimmt_vault_und_pflichtoptionen() {
        let b = befehl_lesen(&args(&[
            "plan",
            "v",
            "--vorgabe",
            "v.json",
            "--klassen",
            "k.json",
        ]))
        .expect("plan");
        assert_eq!(
            b,
            Befehl::Plan {
                vault: PathBuf::from("v"),
                vorgabe: PathBuf::from("v.json"),
                klassen: PathBuf::from("k.json"),
                ist: None,
                regeln: None,
                stand: None,
            }
        );
        // The vault may stand anywhere among the options.
        assert!(
            befehl_lesen(&args(&[
                "plan",
                "--vorgabe",
                "v.json",
                "v",
                "--klassen",
                "k.json"
            ]))
            .is_ok()
        );
    }

    #[test]
    fn jede_form_des_aufrufs_fehlers_ist_exit_2() {
        let falsch: [&[&str]; 11] = [
            &[],
            &["unbekannt"],
            &["plan", "v", "-k", "k.json"],
            &["plan", "v", "--vorgabe", "v.json"],
            &["plan", "--vorgabe", "v.json", "--klassen", "k.json"],
            &[
                "plan",
                "v",
                "w",
                "--vorgabe",
                "v.json",
                "--klassen",
                "k.json",
            ],
            &[
                "plan",
                "v",
                "--vorgabe",
                "v.json",
                "--vorgabe",
                "x.json",
                "--klassen",
                "k.json",
            ],
            &[
                "plan",
                "v",
                "--vorgabe",
                "v.json",
                "--klassen",
                "k.json",
                "--journal",
                "j",
            ],
            &["plan", "v", "--vorgabe=v.json", "--klassen", "k.json"],
            &["plan", "v", "--vorgabe", "--klassen", "k.json"],
            &["rollback", "v", "--regeln", "r", "--stand", "s"],
        ];
        for a in falsch {
            let fehler = befehl_lesen(&args(a)).expect_err("must be refused");
            assert_eq!(fehler.code(), 2, "{a:?}");
        }
    }

    #[test]
    fn ein_aufruffehler_laesst_stdout_leer() {
        let mut aus = Vec::new();
        let mut fehl = Vec::new();
        let code = run(&args(&["plan", "v", "-k", "k.json"]), &mut aus, &mut fehl);
        assert_eq!(code, 2);
        assert_eq!(aus, [] as [u8; 0]);
        assert_ne!(fehl, [] as [u8; 0]);
    }

    #[test]
    fn doppelter_schluessel_wird_auf_jeder_ebene_erkannt() {
        assert!(hat_doppelten_schluessel(r#"{"a":1,"a":2}"#));
        assert!(hat_doppelten_schluessel(r#"{"x":{"a":[{"b":1,"b":2}]}}"#));
        assert!(hat_doppelten_schluessel("{\"a\":1,\"\\u0061\":2}"));
        assert!(!hat_doppelten_schluessel(
            r#"{"a":{"a":1},"b":["a","a"],"c":"a:b"}"#
        ));
        assert!(!hat_doppelten_schluessel(r#"["a","a"]"#));
        assert!(!hat_doppelten_schluessel(r#"{"a":"x\"a\":","b":1}"#));
    }

    #[test]
    fn vorgabe_wird_wie_im_tor_gelesen_und_geprueft() {
        let gut = json!({"klassen": ["oeffentlich", "intern"], "routen": [], "kunden": [{"schluessel": "k-brot"}],
                         "vorgabestufe": "intern"});
        assert!(vorgabe_aus_wert(&gut).is_some());
        let ohne_routen = json!({"klassen": ["intern"], "kunden": []});
        assert!(
            vorgabe_aus_wert(&ohne_routen).is_none(),
            "routen is required"
        );
        let fremd = json!({"klassen": ["intern"], "routen": [], "kunden": [], "kommentar": "x"});
        assert!(vorgabe_aus_wert(&fremd).is_none());
        let stufe =
            json!({"klassen": ["intern"], "routen": [], "kunden": [], "vorgabestufe": "geheim"});
        assert!(vorgabe_aus_wert(&stufe).is_none());
        let route = json!({"klassen": ["intern"], "kunden": [],
                           "routen": [{"schluessel": "r", "art": "cloud", "klasse": "nirgends"}]});
        assert!(vorgabe_aus_wert(&route).is_none());
    }

    #[test]
    fn abweichungen_nennen_geaenderte_fehlende_und_neue_dateien() {
        let alt = BTreeMap::from([
            ("a".to_owned(), "1".to_owned()),
            ("b".to_owned(), "2".to_owned()),
            ("c".to_owned(), "3".to_owned()),
        ]);
        let jetzt = BTreeMap::from([
            ("a".to_owned(), "1".to_owned()),
            ("b".to_owned(), "9".to_owned()),
            ("d".to_owned(), "4".to_owned()),
        ]);
        assert_eq!(abweichungen(&alt, &jetzt), ["b", "c", "d"]);
        assert_eq!(abweichungen(&alt, &alt), [] as [String; 0]);
    }
}

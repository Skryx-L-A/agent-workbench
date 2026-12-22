//! The cases of the setup on every system: the call, the codes, SDDL, the entries of the filter engine, and both modes over a
//! stand-in of the system that keeps folders, files, services and the six objects of the filter engine in memory.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::*;

const HALTER: &str = "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801";
const PLATTFORM: &str = "S-1-5-80-1-2-3-4-5";
const STELLE: &str = "S-1-5-80-6-7-8-9-10";
const MODELLWEG: &str = "S-1-5-80-11-12-13-14-15";
/// The former list of `halter.json` with the holder as its one reader ([`halter_json_sddl_alt`] of [`HALTER`]).
const ALTE_JSON_LISTE: &str = "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801)";
/// The former list of `halter\` with the holder as its one reader ([`halter_ordner_sddl_alt`] of [`HALTER`]).
const ALTE_ORDNER_LISTE: &str = "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801)";

/// The DACL of an object of the filter engine as a fresh system might show it: one explicit and one inherited entry.
const FILTER_ROH: &str = "D:(A;;CCLCSWRPWPDTLOCRRC;;;BA)(A;ID;0x1;;;SY)";

/// A stand-in of the system. `fehler` makes the named step fail with the given error; `protokoll` records the changes.
/// Each flag stands for one object of the system that exists or not; a state machine would hide which object a test sets.
#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct Attrappe {
    nutzer: String,
    laufzeit: Option<Befund>,
    ordner: BTreeMap<PathBuf, String>,
    umgelenkt: Vec<PathBuf>,
    dateien: BTreeMap<PathBuf, (String, Vec<u8>)>,
    dienste: BTreeMap<String, String>,
    rahmen: BTreeMap<String, Rahmen>,
    rahmen_falsch: Option<Rahmen>,
    /// The one service for which the system keeps `rahmen_falsch`; `None` for every service.
    rahmen_falsch_nur: Option<&'static str>,
    filter: BTreeMap<&'static str, String>,
    filter_taub: bool,
    /// The own sublayer of the filter engine (Schritt N1): whether it exists.
    wfp_sublayer: bool,
    /// The own provider of the filter engine: whether it exists.
    wfp_provider: bool,
    /// The filters of the own sublayer, by an arbitrary key; `true` marks one that cannot be removed (a foreign filter in
    /// the own sublayer, or one the engine otherwise refuses this caller to delete).
    wfp_filter: BTreeMap<String, bool>,
    leer_nicht: Vec<PathBuf>,
    /// Reparse points (junctions, links) with their list; the target lies elsewhere and is never touched.
    verweise: BTreeMap<PathBuf, String>,
    /// The list the system writes instead of the given one at the creation of a folder, or of a file.
    ordner_anders: Option<&'static str>,
    datei_anders: Option<&'static str>,
    fehler: BTreeMap<&'static str, Fehler>,
    /// A system without the setter of the readers: [`System::liste_tauschen`] writes nothing and names the list as read.
    tausch_aus: bool,
    /// The list the system keeps instead of the given one when [`System::liste_tauschen`] writes (a read back that differs).
    tausch_anders: Option<&'static str>,
    protokoll: Vec<String>,
    /// Whether the entries of the capability on `C:\` and `C:\Users` stand, and how often they were set and taken out.
    einschluss: bool,
    einschluss_gesetzt: u32,
    einschluss_entfernt: u32,
}

fn pd() -> PathBuf {
    PathBuf::from(r"C:\ProgramData")
}

impl Attrappe {
    fn neu() -> Self {
        let mut a = Self {
            nutzer: SYSTEM_SID.to_owned(),
            ..Self::default()
        };
        a.dienste.insert("wb-plattform".into(), PLATTFORM.into());
        a.dienste.insert("wb-halter".into(), HALTER.into());
        a.dienste.insert("wb-stelle".into(), STELLE.into());
        a.dienste.insert("wb-modellweg".into(), MODELLWEG.into());
        for o in Objekt::ALLE {
            a.filter.insert(o.wort(), FILTER_ROH.to_owned());
        }
        a
    }

    fn pruefe(&self, schritt: &'static str) -> Result<(), Fehler> {
        self.fehler.get(schritt).map_or(Ok(()), |f| Err(*f))
    }

    /// The same lists as the system writes them: `AI` set, the group left out, `FA` as letters and `0x…` in lower case.
    fn wie_system(sddl: &str) -> String {
        let ohne_gruppe = match (sddl.find("G:"), sddl.find("D:")) {
            (Some(g), Some(d)) if g < d => format!("{}{}", &sddl[..g], &sddl[d..]),
            _ => sddl.to_owned(),
        };
        ohne_gruppe.replacen("D:P(", "D:PAI(", 1)
    }

    /// A run of `--erst` that has not gone through: the mark stands.
    fn erst_offen() -> Self {
        let mut a = Self::neu();
        assert_eq!(ausfuehren(&mut a, Modus::Einrichten { erst: true }).code, 0);
        assert!(a.ordner.contains_key(&marke_pfad(&pd())));
        a.protokoll.clear();
        a
    }

    /// An installation that went through: `--erst`, then the commit action `--einrichten`, which removes the mark.
    fn eingerichtet() -> Self {
        let mut a = Self::erst_offen();
        assert_eq!(
            ausfuehren(&mut a, Modus::Einrichten { erst: false }).code,
            0
        );
        assert!(!a.ordner.contains_key(&marke_pfad(&pd())));
        a.protokoll.clear();
        a
    }

    /// `eingerichtet` with the own provider, the own sublayer and two of its own filters as well, as a run of `projekt_neu`
    /// would leave them (Schritt N1).
    fn mit_wfp() -> Self {
        let mut a = Self::eingerichtet();
        a.wfp_provider = true;
        a.wfp_sublayer = true;
        a.wfp_filter.insert("f1".to_owned(), false);
        a.wfp_filter.insert("f2".to_owned(), false);
        a
    }
}

impl System for Attrappe {
    fn nutzer_sid(&mut self) -> Result<String, Fehler> {
        self.pruefe("nutzer")?;
        Ok(self.nutzer.clone())
    }

    fn laufzeit(&mut self) -> Result<(), Befund> {
        self.laufzeit.clone().map_or(Ok(()), Err)
    }

    fn programmdaten(&mut self) -> Result<PathBuf, Fehler> {
        self.pruefe("programmdaten")?;
        Ok(pd())
    }

    fn dienst_sid(&mut self, name: &str) -> Result<String, Fehler> {
        if name == "wb-plattform" {
            self.pruefe("dienst_plattform")?;
        }
        self.dienste
            .get(name)
            .cloned()
            .ok_or(Fehler::Os(DIENST_FEHLT))
    }

    fn ordner_anlegen(&mut self, pfad: &Path, sddl: &str) -> Result<(), Fehler> {
        self.pruefe("anlegen")?;
        if self.ordner.contains_key(pfad) || self.umgelenkt.iter().any(|p| p == pfad) {
            return Err(Fehler::Besteht);
        }
        self.protokoll.push(format!("anlegen {}", pfad.display()));
        let sddl = self.ordner_anders.unwrap_or(sddl);
        self.ordner.insert(pfad.to_owned(), Self::wie_system(sddl));
        Ok(())
    }

    fn ebene_halten(&mut self, pfad: &Path) -> Result<String, Fehler> {
        self.pruefe("ebene")?;
        self.ordner_lesen(pfad)
    }

    fn ebene_pruefen(&mut self, pfad: &Path) -> Result<(), Fehler> {
        self.pruefe("ebene")?;
        self.ordner_lesen(pfad).map(drop)
    }

    fn eintrag_da(&mut self, pfad: &Path) -> Result<bool, Fehler> {
        self.pruefe("da")?;
        Ok(self.dateien.contains_key(pfad) || self.ordner.contains_key(pfad))
    }

    fn ordner_lesen(&mut self, pfad: &Path) -> Result<String, Fehler> {
        if self.umgelenkt.iter().any(|p| p == pfad) {
            return Err(Fehler::Umgelenkt);
        }
        self.ordner.get(pfad).cloned().ok_or(Fehler::Fehlt)
    }

    fn datei_anlegen(&mut self, pfad: &Path, sddl: &str, inhalt: &[u8]) -> Result<bool, Fehler> {
        self.pruefe("datei")?;
        if self.dateien.contains_key(pfad) {
            return Ok(false);
        }
        self.protokoll.push(format!("datei {}", pfad.display()));
        let sddl = self.datei_anders.unwrap_or(sddl);
        self.dateien
            .insert(pfad.to_owned(), (Self::wie_system(sddl), inhalt.to_vec()));
        Ok(true)
    }

    fn datei_lesen(&mut self, pfad: &Path, leser: &[&str]) -> Result<String, Fehler> {
        assert!(
            leser == [HALTER, MODELLWEG] || leser == [STELLE],
            "{leser:?}"
        );
        if self.umgelenkt.iter().any(|p| p == pfad) {
            return Err(Fehler::Umgelenkt);
        }
        let (sddl, _) = self.dateien.get(pfad).ok_or(Fehler::Fehlt)?;
        // the rule of the holder in short: the file gives no reader more than reading
        if leser
            .iter()
            .any(|l| sddl.contains(&format!("(A;;FA;;;{l})")))
        {
            return Err(Fehler::Offen);
        }
        Ok(sddl.clone())
    }

    /// One handle in memory: a redirected entry and the wrong art are refused before the list is read; the write is recorded as
    /// `setzen <path>` and only happens when `wenn` holds for the list as it stands.
    fn liste_tauschen(
        &mut self,
        pfad: &Path,
        ordner: bool,
        wenn: &dyn Fn(&str) -> bool,
        neu: &str,
    ) -> Result<Getauscht, Fehler> {
        self.pruefe("tauschen")?;
        if self.umgelenkt.iter().any(|p| p == pfad) || self.verweise.contains_key(pfad) {
            return Err(Fehler::Umgelenkt);
        }
        let (ist, anders) = if ordner {
            (
                self.ordner.get(pfad).cloned(),
                self.dateien.contains_key(pfad),
            )
        } else {
            (
                self.dateien.get(pfad).map(|d| d.0.clone()),
                self.ordner.contains_key(pfad),
            )
        };
        if anders {
            return Err(Fehler::Art);
        }
        let ist = ist.ok_or(Fehler::Fehlt)?;
        if self.tausch_aus || !wenn(&ist) {
            return Ok(Getauscht::Nein(ist));
        }
        self.protokoll.push(format!("setzen {}", pfad.display()));
        let neu = Self::wie_system(self.tausch_anders.unwrap_or(neu));
        if ordner {
            self.ordner.insert(pfad.to_owned(), neu.clone());
        } else if let Some(d) = self.dateien.get_mut(pfad) {
            d.0.clone_from(&neu);
        }
        Ok(Getauscht::Ja(neu))
    }

    fn rahmen_setzen(&mut self, name: &str, rechte: &[&str]) -> Result<(), Fehler> {
        self.pruefe("rahmen")?;
        self.protokoll.push(format!("rahmen {name}"));
        // the system keeps the privileges it was given, in their order
        let falsch = self
            .rahmen_falsch
            .clone()
            .filter(|_| self.rahmen_falsch_nur.is_none_or(|n| n == name));
        let r = falsch.unwrap_or_else(|| Rahmen {
            rechte: rechte.iter().map(|&r| r.to_owned()).collect(),
            ruecksetzen_s: konfig::RUECKSETZEN_S,
            aktionen: konfig::aktionen().to_vec(),
            auch_ohne_absturz: false,
            sid_typ: SID_UNBESCHRAENKT,
        });
        self.rahmen.insert(name.to_owned(), r);
        Ok(())
    }

    fn rahmen_lesen(&mut self, name: &str) -> Result<Rahmen, Fehler> {
        self.rahmen.get(name).cloned().ok_or(Fehler::Os(5))
    }

    fn filter_lesen(&mut self, objekt: Objekt) -> Result<String, Fehler> {
        self.pruefe("filter")?;
        Ok(self.filter[objekt.wort()].clone())
    }

    fn filter_setzen(&mut self, objekt: Objekt, dacl: &str) -> Result<(), Fehler> {
        self.protokoll.push(format!("filter {}", objekt.wort()));
        self.pruefe("filter_setzen")?;
        if !self.filter_taub {
            self.filter.insert(objekt.wort(), dacl.to_owned());
        }
        Ok(())
    }

    fn ordner_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
    ) -> Result<Entfernt, Fehler> {
        self.pruefe("entfernen")?;
        if self.umgelenkt.iter().any(|p| p == pfad) {
            return Err(Fehler::Umgelenkt);
        }
        let Some(sddl) = self.ordner.get(pfad) else {
            return Ok(Entfernt::Fehlt);
        };
        if !eigen(sddl) {
            return Ok(Entfernt::Fremd);
        }
        let leer = !self.leer_nicht.iter().any(|p| p == pfad)
            && !self.ordner.keys().any(|k| k != pfad && k.starts_with(pfad))
            && !self.dateien.keys().any(|k| k.starts_with(pfad))
            && !self.verweise.keys().any(|k| k.starts_with(pfad));
        if !leer {
            return Ok(Entfernt::NichtLeer);
        }
        self.ordner.remove(pfad);
        self.protokoll.push(format!("entfernt {}", pfad.display()));
        Ok(Entfernt::Ja)
    }

    fn datei_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
        inhalt: Option<&[u8]>,
    ) -> Result<Entfernt, Fehler> {
        self.pruefe("datei_entfernen")?;
        let Some((sddl, ist)) = self.dateien.get(pfad) else {
            return Ok(Entfernt::Fehlt);
        };
        if !eigen(sddl) || inhalt.is_some_and(|i| ist.as_slice() != i) {
            return Ok(Entfernt::Fremd);
        }
        self.dateien.remove(pfad);
        self.protokoll.push(format!("entfernt {}", pfad.display()));
        Ok(Entfernt::Ja)
    }

    /// The names of the folders, files and reparse points right below `pfad`.
    fn namen_lesen(&mut self, pfad: &Path) -> Result<Vec<String>, Fehler> {
        self.pruefe("namen")?;
        if self.umgelenkt.iter().any(|p| p == pfad) || self.verweise.contains_key(pfad) {
            return Err(Fehler::Umgelenkt);
        }
        let mut namen: Vec<String> = self
            .ordner
            .keys()
            .chain(self.dateien.keys())
            .chain(self.verweise.keys())
            .filter(|k| k.parent() == Some(pfad))
            .filter_map(|k| k.file_name()?.to_str().map(str::to_owned))
            .collect();
        namen.sort();
        Ok(namen)
    }

    /// The tree in memory: folders and files below `pfad`, and reparse points (`verweise`), which are entries and never
    /// followed; their target stays. Every entry is checked before anything goes; then the deepest go first.
    type Baum = ProbeBaum;

    fn baum_pruefen(
        &mut self,
        pfad: &Path,
        wurzel: &dyn Fn(&str) -> bool,
        eintrag: &dyn Fn(&str) -> bool,
    ) -> Result<Geprueft<ProbeBaum>, Fehler> {
        self.pruefe("baum")?;
        if self.umgelenkt.iter().any(|p| p == pfad) || self.verweise.contains_key(pfad) {
            return Err(Fehler::Umgelenkt);
        }
        if self.dateien.contains_key(pfad) {
            return Err(Fehler::Art);
        }
        let Some(sddl) = self.ordner.get(pfad) else {
            return Ok(Geprueft::Fehlt);
        };
        if !wurzel(sddl) {
            return Ok(Geprueft::Fremd);
        }
        let unter = |k: &PathBuf| k != pfad && k.starts_with(pfad);
        let alle: Vec<(PathBuf, String)> = self
            .ordner
            .iter()
            .filter(|(k, _)| unter(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .chain(
                self.dateien
                    .iter()
                    .filter(|(k, _)| unter(k))
                    .map(|(k, v)| (k.clone(), v.0.clone())),
            )
            .chain(
                self.verweise
                    .iter()
                    .filter(|(k, _)| unter(k))
                    .map(|(k, v)| (k.clone(), v.clone())),
            )
            .collect();
        if alle.len() > BAUM_HOECHSTENS {
            return Err(Fehler::Os(ZU_VIELE));
        }
        if !alle.iter().all(|(_, s)| eintrag(s)) {
            return Ok(Geprueft::Fremd);
        }
        Ok(Geprueft::Bereit {
            zahl: alle.len(),
            baum: ProbeBaum {
                wurzel: pfad.to_path_buf(),
                eintraege: alle.into_iter().map(|(k, _)| k).collect(),
            },
        })
    }

    fn baum_loeschen(&mut self, baum: ProbeBaum) -> Result<Entfernt, Fehler> {
        self.pruefe("baum_loeschen")?;
        if self.leer_nicht.contains(&baum.wurzel) {
            return Ok(Entfernt::NichtLeer);
        }
        let mut alle = baum.eintraege;
        // the deepest first, the root last
        alle.sort_by_key(|k| std::cmp::Reverse(k.components().count()));
        for k in alle {
            self.ordner.remove(&k);
            self.dateien.remove(&k);
            self.verweise.remove(&k);
        }
        self.ordner.remove(&baum.wurzel);
        self.protokoll
            .push(format!("baum {}", baum.wurzel.display()));
        Ok(Entfernt::Ja)
    }

    fn einschluss_eintraege(&mut self, setzen: bool) -> Result<(), Fehler> {
        self.pruefe(if setzen {
            "einschluss_setzen"
        } else {
            "einschluss_entfernen"
        })?;
        if setzen {
            self.einschluss_gesetzt += 1;
        } else {
            self.einschluss_entfernt += 1;
        }
        self.einschluss = setzen;
        Ok(())
    }

    fn loeschen_melden(&mut self, daten: &[u8; 12]) -> Result<(), Fehler> {
        self.pruefe("ereignis")?;
        let zahl = |i: usize| u32::from_le_bytes(daten[i..i + 4].try_into().expect("4 bytes"));
        self.protokoll.push(format!(
            "ereignis {LOESCHEN_ID} {} {} {}",
            zahl(0),
            zahl(4),
            zahl(8)
        ));
        Ok(())
    }

    fn wfp_filter_austragen(&mut self) -> Result<Entfernt, Fehler> {
        self.pruefe("wfp_filter")?;
        if !self.wfp_sublayer {
            return Ok(Entfernt::Fehlt);
        }
        let alt = std::mem::take(&mut self.wfp_filter);
        let mut rest = false;
        for (schluessel, fremd) in alt {
            if fremd {
                rest = true;
                self.wfp_filter.insert(schluessel, true);
            } else {
                self.protokoll.push(format!("wfp_filter {schluessel}"));
            }
        }
        Ok(if rest {
            Entfernt::NichtLeer
        } else {
            Entfernt::Ja
        })
    }

    fn wfp_sublayer_austragen(&mut self) -> Result<Entfernt, Fehler> {
        self.pruefe("wfp_sublayer")?;
        if !self.wfp_sublayer {
            return Ok(Entfernt::Fehlt);
        }
        if !self.wfp_filter.is_empty() {
            return Ok(Entfernt::NichtLeer);
        }
        self.wfp_sublayer = false;
        self.protokoll.push("wfp_sublayer".to_owned());
        Ok(Entfernt::Ja)
    }

    fn wfp_provider_austragen(&mut self) -> Result<Entfernt, Fehler> {
        self.pruefe("wfp_provider")?;
        if !self.wfp_provider {
            return Ok(Entfernt::Fehlt);
        }
        if self.wfp_sublayer {
            return Ok(Entfernt::NichtLeer);
        }
        self.wfp_provider = false;
        self.protokoll.push("wfp_provider".to_owned());
        Ok(Entfernt::Ja)
    }
}

/// A tree the stand-in checked: its root and every entry below it, taken by [`System::baum_loeschen`].
#[derive(Debug, PartialEq, Eq)]
struct ProbeBaum {
    wurzel: PathBuf,
    eintraege: Vec<PathBuf>,
}

fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(OsString::from).collect()
}

const EINRICHTEN: Modus = Modus::Einrichten { erst: false };
const ROLLBACK: Modus = Modus::Entfernen {
    art: Entfernung::Rollback,
};
const ERST: Modus = Modus::Einrichten { erst: true };
const ENTFERNEN: Modus = Modus::Entfernen {
    art: Entfernung::Einfach,
};
const ALLES: Modus = Modus::Entfernen {
    art: Entfernung::Alles,
};

// ---- the call and the codes ----------------------------------------------------------------------------------------------

#[test]
fn aufruf_nur_die_fuenf_formen() {
    assert_eq!(aufruf(&args(&[])), Aufruf::Dienst);
    assert_eq!(
        aufruf(&args(&["--einrichten"])),
        Aufruf::Einrichtung(EINRICHTEN)
    );
    assert_eq!(
        aufruf(&args(&["--einrichten", "--erst"])),
        Aufruf::Einrichtung(ERST)
    );
    assert_eq!(
        aufruf(&args(&["--entfernen"])),
        Aufruf::Einrichtung(ENTFERNEN)
    );
    assert_eq!(
        aufruf(&args(&["--entfernen", "--rollback"])),
        Aufruf::Einrichtung(ROLLBACK)
    );
    for falsch in [
        &["--konsole"][..],
        &["--erst"],
        &["--rollback"],
        &["--erst", "--einrichten"],
        &["--einrichten", "--rollback"],
        &["--entfernen", "--erst"],
        &["--einrichten", "--erst", "--erst"],
        &["--einrichten", "--einrichten"],
        &["--entfernen", "--rollback", "x"],
        &["--EINRICHTEN"],
        &["einrichten"],
        &["--einrichten="],
        &[""],
    ] {
        assert_eq!(aufruf(&args(falsch)), Aufruf::Falsch, "{falsch:?}");
    }
}

#[cfg(unix)]
#[test]
fn aufruf_ohne_utf8_ist_falsch() {
    use std::os::unix::ffi::OsStringExt as _;
    let a = vec![OsString::from_vec(vec![b'-', b'-', 0xff])];
    assert_eq!(aufruf(&a), Aufruf::Falsch);
    let b = vec![
        OsString::from("--einrichten"),
        OsString::from_vec(vec![0xff]),
    ];
    assert_eq!(aufruf(&b), Aufruf::Falsch);
}

#[test]
fn codes_je_eine_bedeutung() {
    let codes = [
        0,
        1,
        5,
        crate::AUFRUF,
        crate::sys::NICHT_WINDOWS,
        SYSTEMAUFRUF,
        ORT,
        BESTEHT,
        FILTER,
        NICHT_SYSTEM,
        crate::sys::LAUFZEIT_FREMD,
    ];
    assert_eq!(codes, [0, 1, 5, 64, 69, 70, 71, 73, 74, 77, 78]);
    let mut v = codes.to_vec();
    v.dedup();
    assert_eq!(v.len(), codes.len());
}

#[test]
fn code_von_jedem_fehler() {
    assert_eq!(code_von(Fehler::Besteht), (73, 183));
    for f in [
        Fehler::Fehlt,
        Fehler::Umgelenkt,
        Fehler::Volume,
        Fehler::Fremd,
        Fehler::Offen,
        Fehler::Art,
    ] {
        assert_eq!(code_von(f), (71, 0), "{f:?}");
    }
    assert_eq!(code_von(Fehler::Os(1060)), (71, 1060));
    assert_eq!(code_von(Fehler::Os(1332)), (71, 1332));
    assert_eq!(code_von(Fehler::Os(5)), (70, 5));
    assert_eq!(code_von(Fehler::Os(-1)), (70, u32::MAX));
    for f in [
        Fehler::System,
        Fehler::Form,
        Fehler::Zurueckgelesen,
        Fehler::Job,
    ] {
        assert_eq!(code_von(f), (70, 0), "{f:?}");
    }
}

#[test]
fn zeile_und_ereignis() {
    let e = Ende::mit(71, "ebene", 0);
    assert_eq!(
        e.zeile(ERST).as_deref(),
        Some("wb-plattform --einrichten --erst: 71 plattform.einrichten_ebene (Fehler 0)")
    );
    assert_eq!(Ende::ok().zeile(EINRICHTEN), None);
    assert_eq!(
        ereignisdaten(ROLLBACK, 0x0102_0304),
        [4, 3, 2, 1, 4, 0, 0, 0]
    );
    let nummern: Vec<u32> = [EINRICHTEN, ERST, ENTFERNEN, ROLLBACK]
        .iter()
        .map(|m| m.nummer())
        .collect();
    assert_eq!(nummern, [1, 2, 3, 4]);
}

/// `protokoll\` is a folder of the level next to `lauf\`: `--erst` makes it right after `lauf\`, `--einrichten` checks its list,
/// and `--entfernen` removes it right before `lauf\`. Its path is `protokoll` below the level, its list the one of `lauf\`.
#[test]
fn protokoll_steht_in_der_ebene_neben_lauf() {
    let names: Vec<&str> = Teil::ANLEGEN.iter().map(|t| t.wort()).collect();
    assert_eq!(names, ["ebene", "lauf", "protokoll", "halter", "admin"]);
    let weg: Vec<&str> = Teil::ENTFERNEN.iter().map(|t| t.wort()).collect();
    assert_eq!(weg, ["admin", "protokoll", "lauf", "halter", "ebene"]);
    let p = pd();
    let protokoll = p.join("agent-workbench").join("protokoll");
    assert!(Teil::ANLEGEN.iter().any(|t| t.pfad(&p) == protokoll));
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
    assert!(sddl_gleich(&a.ordner[&protokoll], LAUF_SDDL));
}

#[test]
fn pfade_und_listen_der_ebene() {
    let p = pd();
    assert_eq!(Teil::Ebene.pfad(&p), p.join("agent-workbench"));
    assert_eq!(Teil::Lauf.pfad(&p), p.join("agent-workbench").join("lauf"));
    assert_eq!(
        Teil::Halter.pfad(&p),
        p.join("agent-workbench").join("halter")
    );
    assert_eq!(
        Teil::Admin.pfad(&p),
        p.join("agent-workbench").join("admin")
    );
    assert_eq!(
        halter_json_pfad(&p),
        p.join("agent-workbench").join("halter").join("halter.json")
    );
    // the holder and the service part of the model route as readers (contract modellweg, 17a.10, point 3, step 2)
    assert_eq!(
        Teil::Halter.sddl(HALTER, MODELLWEG),
        format!(
            "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})(A;;0x1200a9;;;{MODELLWEG})"
        )
    );
    assert_eq!(
        halter_json_sddl(HALTER, MODELLWEG),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{HALTER})(A;;FR;;;{MODELLWEG})")
    );
    // the former lists with the holder alone; the stelle keeps that form with its own SID
    assert_eq!(
        halter_ordner_sddl_alt(HALTER),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})")
    );
    assert_eq!(
        halter_json_sddl_alt(HALTER),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{HALTER})")
    );
    assert_eq!(
        stelle_datei_sddl(STELLE),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{STELLE})")
    );
    assert!(!sddl_gleich(
        &halter_json_sddl(HALTER, MODELLWEG),
        &halter_json_sddl_alt(HALTER)
    ));
    // the values of the package (rust/paket/bau.py), word for word
    assert_eq!(
        EBENE_SDDL,
        "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)"
    );
    assert_eq!(
        LAUF_SDDL,
        "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x100020;;;BU)"
    );
    for t in Teil::ANLEGEN {
        assert!(sddl_lesen(&t.sddl(HALTER, MODELLWEG)).is_some(), "{t:?}");
        assert!(
            sddl_gleich(&t.sddl(HALTER, MODELLWEG), &t.sddl(HALTER, MODELLWEG)),
            "{t:?}"
        );
    }
}

/// The first `halter.json` is the start form word for word: version 1 and five empty objects, nothing else, UTF-8 without BOM
/// and without a line end.
#[test]
fn erste_halter_json_ist_die_startform() {
    assert_eq!(
        HALTER_JSON,
        r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#
    );
    let v: serde_json::Value = serde_json::from_str(HALTER_JSON).expect("JSON");
    let o = v.as_object().expect("object");
    assert_eq!(o.len(), 6);
    assert_eq!(o["fassung"], 1);
    for k in ["konten", "rollen", "ziele", "server", "kids"] {
        assert_eq!(o[k].as_object().map(serde_json::Map::len), Some(0), "{k}");
    }
    assert_eq!(ADMIN_SDDL, EBENE_SDDL);
}

// ---- SDDL -----------------------------------------------------------------------------------------------------------------

#[test]
fn maske_aus_buchstaben_und_zahl() {
    assert_eq!(maske("FA"), Some(0x001F_01FF));
    assert_eq!(maske("FR"), Some(0x0012_0089));
    assert_eq!(maske("0x1200a9"), Some(0x0012_00A9));
    assert_eq!(maske("0x1200A9"), Some(0x0012_00A9));
    assert_eq!(maske("LCSW"), Some(0xC));
    assert_eq!(maske("CCWP"), Some(0x21));
    assert_eq!(maske("DC"), Some(0x2));
    assert_eq!(maske("CCLCSWRPWPDTLOCRRC"), Some(0x2_01FD));
    for falsch in ["", "F", "ZZ", "0x", "0xg", "0x100000000", "fa"] {
        assert_eq!(maske(falsch), None, "{falsch}");
    }
}

#[test]
fn sddl_lesen_teile() {
    let b =
        sddl_lesen("O:BAG:SYD:PAI(A;OICI;FA;;;SY)(A;ID;0x1;;;S-1-5-80-1-2-3-4-5)").expect("form");
    assert_eq!(b.besitzer.as_deref(), Some("BA"));
    assert_eq!(b.gruppe.as_deref(), Some("SY"));
    assert_eq!(b.schalter, Some(vec!["AI".to_owned(), "P".to_owned()]));
    assert_eq!(b.eintraege.len(), 2);
    assert_eq!(b.eintraege[0].schalter, ["CI", "OI"]);
    assert!(b.eintraege[1].geerbt());
    assert_eq!(b.eintraege[1].sid, "S-1-5-80-1-2-3-4-5");
    // owner as a SID, an alias that ends in a letter of a field, a SACL that ends the reading, a conditional entry
    let c =
        sddl_lesen("O:S-1-5-32-544D:(XA;;FX;;;S-1-1-0;(@User.Title==\"x;y\"))S:(AU;SA;FA;;;WD)")
            .expect("form");
    assert_eq!(c.besitzer.as_deref(), Some("S-1-5-32-544"));
    assert_eq!(c.eintraege.len(), 1);
    assert_eq!(c.eintraege[0].art, "XA");
    let d = sddl_lesen("O:BGG:RDD:P").expect("form");
    assert_eq!(
        (d.besitzer.as_deref(), d.gruppe.as_deref()),
        (Some("BG"), Some("RD"))
    );
    assert_eq!(d.eintraege, Vec::<Eintrag>::new());
    // an owner that ends the text with a letter of a field
    assert_eq!(
        sddl_lesen("O:BG").and_then(|b| b.besitzer).as_deref(),
        Some("BG")
    );
    assert_eq!(
        sddl_lesen("O:SYD:P").and_then(|b| b.besitzer).as_deref(),
        Some("SY")
    );
    // `;` inside brackets does not split a field; after the bracket it splits again
    let e = sddl_lesen("D:(A;(xy);FA;;;SY)").expect("form");
    assert_eq!(e.eintraege[0].schalter, ["(x", "y)"]);
    assert_eq!(e.eintraege[0].sid, "SY");
    assert_eq!(sddl_lesen("D:(A;(x;y;z;w);FA)"), None);
    for falsch in [
        "X:BA",
        "O:",
        "O:BAD:P(A;;FA;;;SY",
        "D:P(A;;FA;;SY)",
        "D:Q(A;;FA;;;SY)",
        "D:P(A;O;FA;;;SY)",
        "D:P x",
    ] {
        assert_eq!(sddl_lesen(falsch), None, "{falsch}");
    }
}

#[test]
fn sddl_gleich_wie_das_system_schreibt() {
    let soll = EBENE_SDDL;
    // the system: no group (not read), AI set, the mask as a number, the flags in another order
    assert!(sddl_gleich(
        "O:BAD:PAI(A;CIOI;0x1f01ff;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        soll
    ));
    assert!(sddl_gleich(
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200A9;;;BU)",
        soll
    ));
    let falsch = [
        // another owner
        "O:SYD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // no owner
        "D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // not protected
        "O:BAD:AI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // AR in addition
        "O:BAD:PAR(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // one entry more
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;;FR;;;WD)",
        // one entry less
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)",
        // another order
        "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)",
        // another mask
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1201bf;;;BU)",
        // another flag
        "O:BAD:P(A;OI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // inherited
        "O:BAD:P(A;OICIID;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // deny instead of allow
        "O:BAD:P(D;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        // another SID
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;AU)",
        // an unknown right
        "O:BAD:P(A;OICI;ZZ;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)",
        "",
    ];
    for f in falsch {
        assert!(!sddl_gleich(f, soll), "{f}");
    }
    // a soll without protection never makes an ist equal
    assert!(!sddl_gleich("O:BAD:(A;;FA;;;SY)", "O:BAD:(A;;FA;;;SY)"));
}

#[test]
fn eintrag_der_filter_engine() {
    let neu = eintrag_setzen(FILTER_ROH, PLATTFORM, 0xC).expect("form");
    assert_eq!(
        neu,
        format!("D:(A;;CCLCSWRPWPDTLOCRRC;;;BA)(A;;0xc;;;{PLATTFORM})(A;ID;0x1;;;SY)")
    );
    assert_eq!(eintrag_genau(&neu, PLATTFORM, 0xC), Some(true));
    assert_eq!(eintrag_genau(&neu, PLATTFORM, 0x21), Some(false));
    assert_eq!(eintrag_genau(FILTER_ROH, PLATTFORM, 0xC), Some(false));
    // the system shows the mask as letters
    let gezeigt = format!("D:(A;;CCLCSWRPWPDTLOCRRC;;;BA)(A;;LCSW;;;{PLATTFORM})(A;ID;0x1;;;SY)");
    assert_eq!(eintrag_genau(&gezeigt, PLATTFORM, 0xC), Some(true));
    // an old entry of the SID goes, a deny of it as well; an inherited one stays and does not count
    let alt = format!(
        "D:P(D;;0x1;;;{PLATTFORM})(A;;0x21;;;{PLATTFORM})(A;;RC;;;BA)(A;ID;0x2;;;{PLATTFORM})"
    );
    assert_eq!(eintrag_genau(&alt, PLATTFORM, 0xC), Some(false));
    let neu = eintrag_setzen(&alt, PLATTFORM, 0xC).expect("form");
    assert_eq!(
        neu,
        format!("D:P(A;;RC;;;BA)(A;;0xc;;;{PLATTFORM})(A;ID;0x2;;;{PLATTFORM})")
    );
    assert_eq!(eintrag_genau(&neu, PLATTFORM, 0xC), Some(true));
    // two own entries, or one with a flag, are not exact
    let zwei = format!("D:(A;;0xc;;;{PLATTFORM})(A;;0xc;;;{PLATTFORM})");
    assert_eq!(eintrag_genau(&zwei, PLATTFORM, 0xC), Some(false));
    let vererbbar = format!("D:(A;CI;0xc;;;{PLATTFORM})");
    assert_eq!(eintrag_genau(&vererbbar, PLATTFORM, 0xC), Some(false));
    // an empty DACL, flags kept, the SID compared without regard to case
    assert_eq!(
        eintrag_setzen("D:PAI", "s-1-5-80-1-2-3-4-5", 2).as_deref(),
        Some("D:PAI(A;;0x2;;;s-1-5-80-1-2-3-4-5)")
    );
    assert_eq!(
        eintrag_genau("D:(A;;0x2;;;s-1-5-80-1-2-3-4-5)", PLATTFORM, 2),
        Some(true)
    );
    // no DACL, or no form
    assert_eq!(eintrag_setzen("O:BA", PLATTFORM, 2), None);
    assert_eq!(eintrag_setzen("D:(A;;", PLATTFORM, 2), None);
    assert_eq!(eintrag_genau("D:(A;;", PLATTFORM, 2), None);
}

#[test]
fn masken_der_sechs_objekte() {
    let m: Vec<(&str, u32)> = Objekt::ALLE.iter().map(|o| (o.wort(), o.maske())).collect();
    assert_eq!(
        m,
        [
            ("engine", 0xC),
            ("providers", 0x21),
            ("sublayers", 0x21),
            ("filters", 0x21),
            ("connect_v4", 0x2),
            ("connect_v6", 0x2)
        ]
    );
}

/// The container of the providers gets the entry `0x21` of the platform service with the setup and loses it with the removal; a
/// list of it that cannot be read stops both (W16 run 3: without the entry `projekt_neu` failed in step `provider` with `0x5`).
#[test]
fn der_behaelter_der_provider_bekommt_den_eintrag_und_verliert_ihn() {
    let mut a = Attrappe::neu();
    assert_eq!(
        eintrag_genau(&a.filter["providers"], PLATTFORM, 0x21),
        Some(false)
    );
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
    assert_eq!(
        eintrag_genau(&a.filter["providers"], PLATTFORM, 0x21),
        Some(true)
    );
    assert_eq!(
        a.filter["providers"],
        eintrag_setzen(FILTER_ROH, PLATTFORM, 0x21).expect("form")
    );
    for modus in [ENTFERNEN, ALLES] {
        let mut b = Attrappe::eingerichtet();
        assert_eq!(ausfuehren(&mut b, modus), Ende::ok(), "{modus:?}");
        assert_eq!(b.filter["providers"], FILTER_ROH, "{modus:?}");
    }
    let mut a = Attrappe::neu();
    a.filter.insert("providers", "D:(A;;".to_owned());
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(70, "filter_providers_form", 0)
    );
    let mut a = Attrappe::eingerichtet();
    a.filter.insert("providers", "D:(A;;".to_owned());
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(74, "filter_providers_austragen_form", 0)
    );
}

#[test]
fn rahmen_wie_der_vertrag() {
    let gut = Rahmen {
        rechte: vec!["SeChangeNotifyPrivilege".into()],
        ruecksetzen_s: 86_400,
        aktionen: konfig::aktionen().to_vec(),
        auch_ohne_absturz: false,
        sid_typ: 1,
    };
    // both services: SeChangeNotifyPrivilege alone; the list of the frame is a deviation there, in any order
    let mut alt = gut.clone();
    alt.rechte = vec![
        "SeImpersonatePrivilege".into(),
        "SeChangeNotifyPrivilege".into(),
    ];
    let mut alt_umgekehrt = alt.clone();
    alt_umgekehrt.rechte.reverse();
    for dienst in DIENSTE {
        assert!(rahmen_gleich(dienst, &gut), "{dienst}");
        assert!(!rahmen_gleich(dienst, &alt), "{dienst}");
        assert!(!rahmen_gleich(dienst, &alt_umgekehrt), "{dienst}");
    }
    // a service outside the setup keeps the list of the frame, in any order (alt: wb-modellweg as the example, before it joined
    // the setup)
    assert!(!DIENSTE.contains(&"wb-hub"));
    assert!(rahmen_gleich("wb-hub", &alt));
    assert!(rahmen_gleich("wb-hub", &alt_umgekehrt));
    assert!(!rahmen_gleich("wb-hub", &gut));
    let p = gut.clone();
    let falsch: [fn(&mut Rahmen); 7] = [
        |r| r.rechte.push("SeDebugPrivilege".into()),
        |r| {
            r.rechte.pop();
        },
        |r| r.ruecksetzen_s = 0,
        |r| {
            r.aktionen.pop();
        },
        |r| r.aktionen[0].warten_ms = 1,
        |r| r.auch_ohne_absturz = true,
        |r| r.sid_typ = 3,
    ];
    for (dienst, basis) in [
        ("wb-halter", &gut),
        ("wb-plattform", &p),
        ("wb-stelle", &gut),
        ("wb-modellweg", &gut),
    ] {
        for f in falsch {
            let mut r = basis.clone();
            f(&mut r);
            assert!(!rahmen_gleich(dienst, &r), "{dienst} {r:?}");
        }
    }
    for dienst in DIENSTE {
        let mut leer = p.clone();
        leer.rechte.clear();
        assert!(!rahmen_gleich(dienst, &leer), "{dienst}");
        let mut doppelt = p.clone();
        doppelt.rechte.push("SeChangeNotifyPrivilege".into());
        assert!(!rahmen_gleich(dienst, &doppelt), "{dienst}");
        let mut nur_imp = p.clone();
        nur_imp.rechte = vec!["SeImpersonatePrivilege".into()];
        assert!(!rahmen_gleich(dienst, &nur_imp), "{dienst}");
    }
}

#[test]
fn rechte_je_dienst() {
    assert_eq!(rechte_von("wb-plattform"), ["SeChangeNotifyPrivilege"]);
    assert_eq!(rechte_von("wb-halter"), ["SeChangeNotifyPrivilege"]);
    assert_eq!(rechte_von("wb-stelle"), ["SeChangeNotifyPrivilege"]);
    assert_eq!(rechte_von("wb-modellweg"), ["SeChangeNotifyPrivilege"]);
    for dienst in DIENSTE {
        assert!(!rechte_von(dienst).contains(&"SeImpersonatePrivilege"));
    }
    // a service outside the setup, and the list of the frame, are unchanged (alt: wb-modellweg as the example)
    assert_eq!(rechte_von("wb-hub"), konfig::RECHTE);
    assert_eq!(
        konfig::RECHTE,
        ["SeImpersonatePrivilege", "SeChangeNotifyPrivilege"]
    );
}

#[test]
fn einrichten_setzt_die_rechte_je_dienst() {
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
    for dienst in DIENSTE {
        assert_eq!(a.rahmen[dienst].rechte, ["SeChangeNotifyPrivilege"]);
        assert!(rahmen_gleich(dienst, &a.rahmen[dienst]));
    }
    // the stelle by name (a loop over DIENSTE would not notice that it was left out): the privilege alone, the SID type of the
    // holder, the same restart (contract stelle, 16.2)
    assert_eq!(
        DIENSTE,
        ["wb-plattform", "wb-halter", "wb-stelle", "wb-modellweg"],
        "the services of the setup"
    );
    let stelle = &a.rahmen["wb-stelle"];
    assert_eq!(stelle.rechte, ["SeChangeNotifyPrivilege"]);
    assert_eq!(stelle.sid_typ, SID_UNBESCHRAENKT);
    assert_eq!(stelle.aktionen.as_slice(), konfig::aktionen().as_slice());
    assert_eq!(stelle.ruecksetzen_s, konfig::RUECKSETZEN_S);
    assert_eq!(a.rahmen["wb-halter"].sid_typ, stelle.sid_typ);
    // the service part of the model route by name (contract modellweg, 17a.10, point 3, "Rechte"): the privilege alone, the SID
    // type unrestricted (its SID must stand in its token for the lists of halter\ and halter.json), the restart of the holder
    let modellweg = &a.rahmen["wb-modellweg"];
    assert_eq!(modellweg.rechte, ["SeChangeNotifyPrivilege"]);
    assert_eq!(modellweg.sid_typ, SID_UNBESCHRAENKT);
    assert_eq!(modellweg.aktionen.as_slice(), konfig::aktionen().as_slice());
    assert_eq!(modellweg.ruecksetzen_s, konfig::RUECKSETZEN_S);
    assert!(!modellweg.auch_ohne_absturz);
}

#[test]
fn zuruecklesen_der_alten_rechte_ist_70() {
    // a system that keeps the list of the frame for every service (the old setup): wb-plattform differs first
    let mut a = Attrappe::eingerichtet();
    let mut alt = a.rahmen["wb-halter"].clone();
    alt.rechte = konfig::RECHTE.iter().map(|&r| r.to_owned()).collect();
    a.rahmen_falsch = Some(alt.clone());
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "rahmen_zurueck_wb-plattform", 0)
    );
    assert_eq!(a.protokoll, ["rahmen wb-plattform"]);
    // the old list for wb-halter alone: wb-plattform passes, wb-halter differs
    let mut a = Attrappe::eingerichtet();
    a.rahmen_falsch = Some(alt);
    a.rahmen_falsch_nur = Some("wb-halter");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "rahmen_zurueck_wb-halter", 0)
    );
    assert_eq!(a.protokoll, ["rahmen wb-plattform", "rahmen wb-halter"]);
    // the old list for wb-stelle alone: the other two pass, wb-stelle differs
    let mut a = Attrappe::eingerichtet();
    let mut alt = a.rahmen["wb-stelle"].clone();
    alt.rechte = konfig::RECHTE.iter().map(|&r| r.to_owned()).collect();
    a.rahmen_falsch = Some(alt);
    a.rahmen_falsch_nur = Some("wb-stelle");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "rahmen_zurueck_wb-stelle", 0)
    );
    assert_eq!(
        a.protokoll,
        [
            "rahmen wb-plattform",
            "rahmen wb-halter",
            "rahmen wb-stelle"
        ]
    );
    // the old list for wb-plattform alone
    let mut a = Attrappe::eingerichtet();
    let mut alt = a.rahmen["wb-plattform"].clone();
    alt.rechte = konfig::RECHTE.iter().map(|&r| r.to_owned()).collect();
    a.rahmen_falsch = Some(alt);
    a.rahmen_falsch_nur = Some("wb-plattform");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "rahmen_zurueck_wb-plattform", 0)
    );
}

#[test]
fn mehrfachtext_lesen() {
    let t = konfig::mehrfachtext(&konfig::RECHTE);
    assert_eq!(
        mehrfach_lesen(&t),
        Some(vec![
            "SeImpersonatePrivilege".to_owned(),
            "SeChangeNotifyPrivilege".to_owned()
        ])
    );
    assert_eq!(mehrfach_lesen(&[0]), Some(vec![]));
    assert_eq!(mehrfach_lesen(&[97, 0, 0, 98]), Some(vec!["a".to_owned()]));
    assert_eq!(mehrfach_lesen(&[97, 0, 98]), None);
    assert_eq!(mehrfach_lesen(&[97, 0, 98, 0]), None);
    assert_eq!(mehrfach_lesen(&[]), None);
    assert_eq!(mehrfach_lesen(&[0xD800, 0, 0]), None);
}

// ---- the course -----------------------------------------------------------------------------------------------------------

#[test]
fn erst_legt_alles_an() {
    let mut a = Attrappe::neu();
    let e = ausfuehren(&mut a, ERST);
    assert_eq!(e, Ende::ok());
    let ebene = pd().join("agent-workbench");
    assert_eq!(
        a.protokoll,
        [
            format!("anlegen {}", ebene.display()),
            format!("anlegen {}", ebene.join("erst-offen").display()),
            format!("anlegen {}", ebene.join("lauf").display()),
            format!("anlegen {}", ebene.join("protokoll").display()),
            format!("anlegen {}", ebene.join("halter").display()),
            format!("anlegen {}", ebene.join("admin").display()),
            format!(
                "datei {}",
                ebene.join("halter").join("halter.json").display()
            ),
            format!("anlegen {}", ebene.join("stelle").display()),
            format!(
                "datei {}",
                ebene.join("stelle").join("stelle.json").display()
            ),
            format!(
                "datei {}",
                ebene.join("stelle").join("einstellungen.json").display()
            ),
            "rahmen wb-plattform".to_owned(),
            "rahmen wb-halter".to_owned(),
            "rahmen wb-stelle".to_owned(),
            "rahmen wb-modellweg".to_owned(),
            "filter engine".to_owned(),
            "filter providers".to_owned(),
            "filter sublayers".to_owned(),
            "filter filters".to_owned(),
            "filter connect_v4".to_owned(),
            "filter connect_v6".to_owned(),
        ]
    );
    let (sddl, inhalt) = &a.dateien[&halter_json_pfad(&pd())];
    assert_eq!(inhalt.as_slice(), HALTER_JSON.as_bytes());
    assert!(sddl_gleich(sddl, &halter_json_sddl(HALTER, MODELLWEG)));
    assert_eq!(
        a.ordner[&Teil::Halter.pfad(&pd())],
        format!(
            "O:BAD:PAI(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})(A;;0x1200a9;;;{MODELLWEG})"
        )
    );
    for o in Objekt::ALLE {
        assert_eq!(
            eintrag_genau(&a.filter[o.wort()], PLATTFORM, o.maske()),
            Some(true)
        );
    }
}

#[test]
fn zweiter_lauf_ohne_erst_ist_gleich() {
    let mut a = Attrappe::eingerichtet();
    let ordner = a.ordner.clone();
    let dateien = a.dateien.clone();
    let filter = a.filter.clone();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    // only the frame is set again; folders, file and the entries of the filter engine stay untouched
    assert_eq!(
        a.protokoll,
        [
            "rahmen wb-plattform",
            "rahmen wb-halter",
            "rahmen wb-stelle",
            "rahmen wb-modellweg",
            "rahmen wb-plattform",
            "rahmen wb-halter",
            "rahmen wb-stelle",
            "rahmen wb-modellweg"
        ]
    );
    assert_eq!((a.ordner, a.dateien, a.filter), (ordner, dateien, filter));
}

#[test]
fn vorhandene_halter_json_bleibt() {
    let mut a = Attrappe::eingerichtet();
    let p = halter_json_pfad(&pd());
    a.dateien.get_mut(&p).expect("file").1 = b"vom Administrator".to_vec();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(a.dateien[&p].1, b"vom Administrator");
    // an existing file with another list that the rule of the holder allows is 71 and stays unchanged (alt: it stayed with 0;
    // the service part of the model route needs exactly the list of halter_json_sddl)
    let anders = format!("O:SYD:P(A;;FA;;;SY)(A;;FR;;;{HALTER})");
    a.dateien.get_mut(&p).expect("file").0.clone_from(&anders);
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "halter_json_liste", 0)
    );
    assert_eq!(a.dateien[&p], (anders, b"vom Administrator".to_vec()));
    // one that the rule refuses ends with 71
    a.dateien.get_mut(&p).expect("file").0 = format!("O:BAD:P(A;;FA;;;{HALTER})");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "halter_json", 0)
    );
}

#[test]
fn halter_json_neu_mit_anderer_liste_ist_70() {
    // a file made right now whose list reads back otherwise (the system wrote another one)
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    a.datei_anders = Some("O:BAD:P(A;;FA;;;BA)");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "halter_json_liste", 0)
    );
}

#[test]
fn nicht_system_ist_77_und_tut_nichts() {
    for m in [EINRICHTEN, ERST, ENTFERNEN, ROLLBACK] {
        let mut a = Attrappe::neu();
        a.nutzer = "S-1-5-21-1-2-3-1001".to_owned();
        assert_eq!(ausfuehren(&mut a, m), Ende::mit(77, "nicht_system", 0));
        assert!(a.protokoll.is_empty() && a.ordner.is_empty());
    }
    // a token that cannot be read is no SYSTEM either
    let mut a = Attrappe::neu();
    a.fehler.insert("nutzer", Fehler::Os(5));
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(70, "token", 5));
    assert_eq!(a.protokoll, Vec::<String>::new());
}

#[test]
fn ladepruefung_rot_ist_78_vor_allem_anderen() {
    for (b, schritt, zahl) in [
        (
            Befund::Fremd {
                modul: "vcruntime140.dll",
            },
            "laufzeit_fremd_vcruntime140.dll",
            0,
        ),
        (
            Befund::Fehlt {
                modul: "ucrtbase.dll",
            },
            "laufzeit_fehlt_ucrtbase.dll",
            0,
        ),
        (
            Befund::Abfrage {
                schritt: "EnumProcessModules",
                code: 6,
            },
            "laufzeit_abfrage_EnumProcessModules",
            6,
        ),
    ] {
        let mut a = Attrappe::neu();
        a.laufzeit = Some(b);
        assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(78, schritt, zahl));
        assert_eq!(a.protokoll, Vec::<String>::new());
    }
}

#[test]
fn erst_gegen_vorhandenes_ist_73() {
    for t in Teil::ANLEGEN {
        let mut a = Attrappe::neu();
        a.ordner
            .insert(t.pfad(&pd()), "O:SYD:P(A;;FA;;;SY)".to_owned());
        let e = ausfuehren(&mut a, ERST);
        // an existing level of another owner is no kept own level: 71 at its list (decision of the orchestrator, 18.12.2026;
        // alt: 73 ebene_anlegen); a folder in a level made here stays 73
        let soll = if t == Teil::Ebene {
            Ende::mit(71, "ebene_liste", 0)
        } else {
            Ende::mit(73, format!("{}_anlegen", t.wort()), 183)
        };
        assert_eq!(e, soll, "{t:?}");
        // nothing after the folder that exists: no file, no frame, no filter
        assert!(
            a.protokoll.iter().all(|p| p.starts_with("anlegen ")),
            "{:?}",
            a.protokoll
        );
        assert!(a.dateien.is_empty() && a.rahmen.is_empty());
    }
    // a junction made before at the place of the level: 71 at the check of the level (alt: 73 ebene_anlegen)
    let mut a = Attrappe::neu();
    a.umgelenkt.push(Teil::Ebene.pfad(&pd()));
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(71, "ebene", 0));
    assert_eq!(a.protokoll, Vec::<String>::new());
}

#[test]
fn ohne_erst_wird_nichts_angelegt_und_nichts_repariert() {
    // no level: 71, nothing made
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "ebene", 0));
    assert!(a.protokoll.is_empty() && a.ordner.is_empty());
    // a folder missing: 71; `protokoll\` is the one exception (decision of the orchestrator, 05.12.2026; its own test below).
    // alt: `protokoll\` missing was 71 as well
    for t in [Teil::Lauf, Teil::Halter, Teil::Admin] {
        let mut a = Attrappe::eingerichtet();
        a.ordner.remove(&t.pfad(&pd()));
        a.dateien.clear();
        assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, t.wort(), 0));
        assert_eq!(a.protokoll, Vec::<String>::new(), "{t:?}");
    }
    // a list that differs, a redirection, a check of the level that fails: 71, nothing changed
    for t in Teil::ANLEGEN {
        let mut a = Attrappe::eingerichtet();
        let p = t.pfad(&pd());
        let alt = a.ordner[&p].clone();
        a.ordner
            .insert(p.clone(), alt.replace("FA;;;BA", "FA;;;BU"));
        let wort = format!("{}_liste", t.wort());
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, wort, 0),
            "{t:?}"
        );
        assert_eq!(a.protokoll, Vec::<String>::new());
        assert_ne!(a.ordner[&p], alt);
        let mut a = Attrappe::eingerichtet();
        a.umgelenkt.push(p);
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, t.wort(), 0),
            "{t:?}"
        );
        assert_eq!(a.protokoll, Vec::<String>::new());
    }
    for f in [
        Fehler::Volume,
        Fehler::Fremd,
        Fehler::Offen,
        Fehler::Umgelenkt,
    ] {
        let mut a = Attrappe::eingerichtet();
        a.fehler.insert("ebene", f);
        assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "ebene", 0));
    }
}

/// The update of an installed version without `protokoll\`: `--einrichten` without `--erst` makes it with exactly its list at
/// the creation and names it in the end (decision of the orchestrator, 05.12.2026, conditions 2 to 5). A second run is ok again.
#[test]
fn update_legt_fehlendes_protokoll_an() {
    let p = Teil::Protokoll.pfad(&pd());
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    let vorher = a.ordner.clone();
    let e = ausfuehren(&mut a, EINRICHTEN);
    assert_eq!(e, Ende::mit(0, "protokoll_angelegt", 2));
    assert_eq!(
        e.zeile(EINRICHTEN).as_deref(),
        Some("wb-plattform --einrichten: 0 plattform.einrichten_protokoll_angelegt (Fehler 2)")
    );
    assert_eq!(
        a.protokoll,
        [
            format!("anlegen {}", p.display()),
            "rahmen wb-plattform".to_owned(),
            "rahmen wb-halter".to_owned(),
            "rahmen wb-stelle".to_owned(),
            "rahmen wb-modellweg".to_owned()
        ]
    );
    assert_eq!(a.ordner[&p], Attrappe::wie_system(PROTOKOLL_SDDL));
    assert!(sddl_gleich(&a.ordner[&p], LAUF_SDDL));
    // every other folder stays as it was
    a.ordner.remove(&p);
    assert_eq!(a.ordner, vorher);
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).code, 0);
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(
        a.protokoll,
        [
            "rahmen wb-plattform",
            "rahmen wb-halter",
            "rahmen wb-stelle",
            "rahmen wb-modellweg"
        ]
    );
}

/// An existing `protokoll\` with another list is 71 and stays unchanged; a level with another list is 71 before anything is
/// made (conditions 1, 2 and 4).
#[test]
fn update_aendert_kein_vorhandenes_protokoll() {
    let p = Teil::Protokoll.pfad(&pd());
    let mut a = Attrappe::eingerichtet();
    let falsch = a.ordner[&p].replace("FA;;;BA", "FA;;;BU");
    a.ordner.insert(p.clone(), falsch.clone());
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "protokoll_liste", 0)
    );
    assert_eq!(a.protokoll, Vec::<String>::new());
    assert_eq!(a.ordner[&p], falsch);
    // the level with another list: 71, `protokoll\` not made
    let e = Teil::Ebene.pfad(&pd());
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    let ebene = a.ordner[&e].replace("FA;;;BA", "FA;;;BU");
    a.ordner.insert(e, ebene);
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "ebene_liste", 0)
    );
    assert_eq!(a.protokoll, Vec::<String>::new());
    assert!(!a.ordner.contains_key(&p));
    // a redirected `protokoll\` is no missing one: 71, nothing made
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.umgelenkt.push(p.clone());
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "protokoll", 0)
    );
    assert_eq!(a.protokoll, Vec::<String>::new());
}

/// The creation in the update fails closed: the system writes another list (70, read back), the creation fails (70 with its
/// code), an entry of that name appears meanwhile (checked as an existing one), and a later error takes precedence over the
/// note.
#[test]
fn update_anlegen_scheitert_geschlossen() {
    let p = Teil::Protokoll.pfad(&pd());
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.ordner_anders = Some("O:BAD:P(A;;FA;;;SY)");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "protokoll_liste", 0)
    );
    assert_eq!(a.protokoll, [format!("anlegen {}", p.display())]);
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.fehler.insert("anlegen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "protokoll_anlegen", 5)
    );
    assert_eq!(a.protokoll, Vec::<String>::new());
    // ERROR_ALREADY_EXISTS: no note, the entry is read as it is (here it is still missing: 71)
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.fehler.insert("anlegen", Fehler::Besteht);
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "protokoll", 0)
    );
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.fehler.insert("rahmen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "rahmen_wb-plattform", 5)
    );
    assert!(a.ordner.contains_key(&p));
    // only `protokoll\` is made in an update
    assert_eq!(Teil::NACHHOLEN, [Teil::Protokoll]);
}

#[test]
fn erst_mit_anderer_liste_danach_ist_70() {
    // the system writes another list than the one given at the creation: right after `--erst` that is a value read back
    let mut a = Attrappe::neu();
    a.ordner_anders = Some("O:SYD:P(A;;FA;;;SY)");
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(70, "ebene_liste", 0));
    assert!(a.dateien.is_empty() && a.rahmen.is_empty());
}

#[test]
fn dienst_stelle_fehlt_ist_71_vor_jedem_ordner() {
    // by name, apart from the loop over DIENSTE: the check of the stelle stands before the first folder
    for m in [ERST, EINRICHTEN] {
        let mut a = Attrappe::neu();
        a.dienste.remove("wb-stelle");
        assert_eq!(
            ausfuehren(&mut a, m),
            Ende::mit(71, "dienst_wb-stelle", 1060)
        );
        assert!(a.protokoll.is_empty() && a.ordner.is_empty());
    }
}

#[test]
fn dienst_modellweg_fehlt_ist_71_vor_jedem_ordner() {
    // by name, apart from the loop over DIENSTE: the service part of the model route is the second reader of halter\, so its
    // entry is checked before the first folder
    for m in [ERST, EINRICHTEN] {
        let mut a = Attrappe::neu();
        a.dienste.remove("wb-modellweg");
        assert_eq!(
            ausfuehren(&mut a, m),
            Ende::mit(71, "dienst_wb-modellweg", 1060)
        );
        assert!(a.protokoll.is_empty() && a.ordner.is_empty() && a.dateien.is_empty());
    }
}

/// The counter-check of the raise of the readers (decision of the orchestrator, 08.12.2026; alt: "No path of an update of the
/// readers: an installation whose `halter\` or `halter.json` carries the former list with the holder alone ends `--einrichten`
/// with 71, and nothing changes"): without the setter ([`Attrappe::tausch_aus`]) the former list is still 71 and stays as it
/// is, no list is written. The new list goes through without a write; every other list is 71 with nothing made or written. After
/// `--erst` the same lists are 70.
#[test]
fn update_mit_der_alten_leserliste_ohne_setzer_ist_71() {
    let halter = Teil::Halter.pfad(&pd());
    let json = halter_json_pfad(&pd());
    // the new lists go through (a second run changes nothing)
    let mut a = Attrappe::eingerichtet();
    assert!(sddl_gleich(
        &a.ordner[&halter],
        &halter_ordner_sddl(HALTER, MODELLWEG)
    ));
    assert!(sddl_gleich(
        &a.dateien[&json].0,
        &halter_json_sddl(HALTER, MODELLWEG)
    ));
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    // the former list of halter\ without the setter: 71 before halter.json, the frame and the filter engine
    let mut a = Attrappe::eingerichtet();
    a.tausch_aus = true;
    a.ordner.insert(
        halter.clone(),
        Attrappe::wie_system(&halter_ordner_sddl_alt(HALTER)),
    );
    let vorher = (a.ordner[&halter].clone(), a.dateien.clone());
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "halter_liste", 0)
    );
    assert_eq!((a.ordner[&halter].clone(), a.dateien.clone()), vorher);
    assert!(!a.protokoll.iter().any(|z| z.starts_with("setzen")));
    assert!(!a.protokoll.iter().any(|z| z.starts_with("rahmen")));
    // the former list of halter.json without the setter: 71, the file stays with its list and content
    let mut a = Attrappe::eingerichtet();
    a.tausch_aus = true;
    a.dateien.get_mut(&json).expect("file").0 = Attrappe::wie_system(&halter_json_sddl_alt(HALTER));
    let vorher = a.dateien.clone();
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "halter_json_liste", 0)
    );
    assert_eq!(a.dateien, vorher);
    assert!(!a.protokoll.iter().any(|z| z.starts_with("setzen")));
    // every other list of halter\: 71, nothing made or written, also with the setter
    for (liste, art) in [
        (
            format!(
                "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})(A;;0x1200ad;;;{MODELLWEG})"
            ),
            "modellweg legt an",
        ),
        (
            format!(
                "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200a9;;;{MODELLWEG})(A;;0x1200ad;;;{HALTER})"
            ),
            "andere Folge",
        ),
    ] {
        let mut a = Attrappe::eingerichtet();
        a.ordner
            .insert(halter.clone(), Attrappe::wie_system(&liste));
        let vorher = (a.ordner.clone(), a.dateien.clone());
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, "halter_liste", 0),
            "{art}"
        );
        assert_eq!((a.ordner, a.dateien), vorher, "{art}");
        assert!(a.protokoll.is_empty(), "{art}");
    }
    // every other list of halter.json: 71, the file stays with its list and content
    for (liste, art) in [
        (
            format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{MODELLWEG})"),
            "nur modellweg",
        ),
        (
            format!(
                "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{HALTER})(A;;FR;;;{MODELLWEG})(A;;FR;;;{STELLE})"
            ),
            "dritter Leser",
        ),
    ] {
        let mut a = Attrappe::eingerichtet();
        a.dateien.get_mut(&json).expect("file").0 = Attrappe::wie_system(&liste);
        let vorher = a.dateien.clone();
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, "halter_json_liste", 0),
            "{art}"
        );
        assert_eq!(a.dateien, vorher, "{art}");
        assert!(a.protokoll.is_empty(), "{art}");
    }
    // a system that writes the former list at the creation: right after `--erst` that is 70, and nothing is raised
    let mut a = Attrappe::neu();
    a.datei_anders = Some(ALTE_JSON_LISTE);
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(70, "halter_json_liste", 0)
    );
    assert!(!a.protokoll.iter().any(|z| z.starts_with("setzen")));
    let mut a = Attrappe::neu();
    a.ordner_anders = Some(ALTE_ORDNER_LISTE);
    assert_eq!(ausfuehren(&mut a, ERST).code, 70);
    assert!(!a.protokoll.iter().any(|z| z.starts_with("setzen")));
}

/// An installation that went through, with the former list at `halter\` (`ordner`) and at `halter.json` (`datei`).
fn mit_alten_listen(ordner: bool, datei: bool) -> Attrappe {
    let mut a = Attrappe::eingerichtet();
    if ordner {
        a.ordner.insert(
            Teil::Halter.pfad(&pd()),
            Attrappe::wie_system(&halter_ordner_sddl_alt(HALTER)),
        );
    }
    if datei {
        a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 =
            Attrappe::wie_system(&halter_json_sddl_alt(HALTER));
    }
    a
}

/// The raise of the readers (decision of the orchestrator, 08.12.2026; contract modellweg, OPEN 55): exactly the former list of
/// `halter\` and of `halter.json` becomes the new one, each after its mark and on one handle; the end names the step
/// `leser_angehoben` with the bits of the raised places. The marks stay for the rollback; the commit action (`--einrichten` again)
/// raises nothing, writes nothing and removes them.
#[test]
fn update_hebt_die_alte_leserliste_an() {
    let pd = pd();
    let halter = Teil::Halter.pfad(&pd);
    let json = halter_json_pfad(&pd);
    let mut a = mit_alten_listen(true, true);
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(0, "leser_angehoben", 3)
    );
    assert!(sddl_gleich(
        &a.ordner[&halter],
        &halter_ordner_sddl(HALTER, MODELLWEG)
    ));
    assert!(sddl_gleich(
        &a.dateien[&json].0,
        &halter_json_sddl(HALTER, MODELLWEG)
    ));
    // the content of halter.json stays
    assert_eq!(a.dateien[&json].1, HALTER_JSON.as_bytes());
    // the order: the mark, then the write, each place on its own, before the frame
    let leser: Vec<&str> = a
        .protokoll
        .iter()
        .map(String::as_str)
        .take_while(|z| !z.starts_with("rahmen"))
        .collect();
    assert_eq!(
        leser,
        [
            format!("anlegen {}", Leserteil::Ordner.marke(&pd).display()),
            format!("setzen {}", halter.display()),
            format!("anlegen {}", Leserteil::Datei.marke(&pd).display()),
            format!("setzen {}", json.display()),
        ]
    );
    for t in Leserteil::ALLE {
        assert!(sddl_gleich(&a.ordner[&t.marke(&pd)], MARKE_SDDL), "{t:?}");
    }
    assert_eq!(
        Ende::mit(0, "leser_angehoben", 3)
            .zeile(EINRICHTEN)
            .as_deref(),
        Some("wb-plattform --einrichten: 0 plattform.einrichten_leser_angehoben (Fehler 3)")
    );
    // the commit action: nothing raised, nothing written, the marks go
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert!(!a.protokoll.iter().any(|z| z.starts_with("setzen")));
    for t in Leserteil::ALLE {
        assert!(!a.ordner.contains_key(&t.marke(&pd)), "{t:?}");
    }
    // idempotent: a further run changes nothing
    a.protokoll.clear();
    let vorher = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!((a.ordner, a.dateien), vorher);
    assert!(
        !a.protokoll
            .iter()
            .any(|z| z.starts_with("setzen") || z.starts_with("anlegen"))
    );
}

/// Each place on its own: only the place of the former list is raised, the place of the new list stays, with its own bit and
/// its own mark.
#[test]
fn update_hebt_nur_den_alten_teil_an() {
    let pd = pd();
    for (ordner, datei, bit, teil) in [
        (true, false, 1, Leserteil::Ordner),
        (false, true, 2, Leserteil::Datei),
    ] {
        let mut a = mit_alten_listen(ordner, datei);
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(0, "leser_angehoben", bit),
            "{teil:?}"
        );
        let gesetzt: Vec<&String> = a
            .protokoll
            .iter()
            .filter(|z| z.starts_with("setzen"))
            .collect();
        assert_eq!(
            gesetzt,
            [&format!("setzen {}", teil.pfad(&pd).display())],
            "{teil:?}"
        );
        for t in Leserteil::ALLE {
            assert_eq!(a.ordner.contains_key(&t.marke(&pd)), t == teil, "{t:?}");
        }
        assert!(sddl_gleich(
            &a.ordner[&Teil::Halter.pfad(&pd)],
            &halter_ordner_sddl(HALTER, MODELLWEG)
        ));
        assert!(sddl_gleich(
            &a.dateien[&halter_json_pfad(&pd)].0,
            &halter_json_sddl(HALTER, MODELLWEG)
        ));
    }
}

/// Every deviation from exactly the former list is 71: a foreign reader, another owner, a reparse point, `0x1200ad` by hand for
/// a further reader (OPEN 57 of the contract modellweg), a missing protection, an additional entry. The list stays, no mark is
/// made, nothing is written; for `halter\` and for `halter.json`.
#[test]
fn update_mit_abweichender_alter_liste_ist_71() {
    let pd = pd();
    let alt_o = halter_ordner_sddl_alt(HALTER);
    let alt_d = halter_json_sddl_alt(HALTER);
    let ordner_faelle = [
        (format!("{alt_o}(A;;0x1200a9;;;{STELLE})"), "fremder Leser"),
        (alt_o.replacen("O:BA", "O:SY", 1), "anderer Besitzer"),
        (
            format!("{alt_o}(A;;0x1200ad;;;{MODELLWEG})"),
            "0x1200ad von Hand",
        ),
        (alt_o.replacen("D:P(", "D:(", 1), "ohne Schutz"),
        (format!("{alt_o}(A;;0x1200a9;;;BU)"), "weiterer Eintrag"),
        (
            format!("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200ad;;;{HALTER})"),
            "andere Folge",
        ),
    ];
    for (liste, art) in ordner_faelle {
        let mut a = mit_alten_listen(false, false);
        a.ordner
            .insert(Teil::Halter.pfad(&pd), Attrappe::wie_system(&liste));
        let vorher = (a.ordner.clone(), a.dateien.clone());
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, "halter_liste", 0),
            "{art}"
        );
        assert_eq!((a.ordner, a.dateien), vorher, "{art}");
        assert!(a.protokoll.is_empty(), "{art}");
    }
    let datei_faelle = [
        (format!("{alt_d}(A;;FR;;;{STELLE})"), "fremder Leser"),
        (alt_d.replacen("O:BA", "O:SY", 1), "anderer Besitzer"),
        (
            format!("{alt_d}(A;;0x1200ad;;;{MODELLWEG})"),
            "0x1200ad von Hand",
        ),
        (alt_d.replacen("D:P(", "D:(", 1), "ohne Schutz"),
        (format!("{alt_d}(A;;FR;;;BU)"), "weiterer Eintrag"),
    ];
    for (liste, art) in datei_faelle {
        let mut a = mit_alten_listen(false, false);
        a.dateien.get_mut(&halter_json_pfad(&pd)).expect("file").0 = Attrappe::wie_system(&liste);
        let vorher = (a.ordner.clone(), a.dateien.clone());
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, "halter_json_liste", 0),
            "{art}"
        );
        assert_eq!((a.ordner, a.dateien), vorher, "{art}");
        assert!(a.protokoll.is_empty(), "{art}");
    }
    // a reparse point at the place of the former list: 71 at the reading, before any mark or write
    for (ordner, schritt) in [(true, "halter"), (false, "halter_json")] {
        let mut a = mit_alten_listen(ordner, !ordner);
        let p = if ordner {
            Teil::Halter.pfad(&pd)
        } else {
            halter_json_pfad(&pd)
        };
        a.umgelenkt.push(p);
        let vorher = (a.ordner.clone(), a.dateien.clone());
        assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, schritt, 0));
        assert_eq!((a.ordner, a.dateien), vorher, "{schritt}");
        assert!(a.protokoll.is_empty(), "{schritt}");
    }
}

/// The setter itself: a list read back other than the new one is 71 `<word>_anheben`; a place that is no longer of the former
/// list at the handle (changed between the reading and the setter) is 71 `<word>_liste` without a write; a foreign mark is 71
/// `<word>_marke` before the write; a failed write is its code at `<word>_anheben`.
#[test]
fn der_setzer_prueft_am_griff_und_liest_zurueck() {
    let pd = pd();
    for teil in Leserteil::ALLE {
        let (o, d) = (teil == Leserteil::Ordner, teil == Leserteil::Datei);
        let w = teil.wort();
        // read back differs
        let mut a = mit_alten_listen(o, d);
        a.tausch_anders = Some("O:BAD:P(A;;FA;;;BA)");
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, format!("{w}_anheben"), 0),
            "{teil:?}"
        );
        // the handle shows another list than the first reading: nothing is written
        let mut a = mit_alten_listen(o, d);
        a.tausch_aus = true;
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, format!("{w}_liste"), 0),
            "{teil:?}"
        );
        assert!(
            !a.protokoll.iter().any(|z| z.starts_with("setzen")),
            "{teil:?}"
        );
        // a foreign mark of that name
        let mut a = mit_alten_listen(o, d);
        a.ordner.insert(
            teil.marke(&pd),
            Attrappe::wie_system("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;BU)"),
        );
        let vorher = a.dateien.clone();
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(71, format!("{w}_marke"), 0),
            "{teil:?}"
        );
        assert!(
            !a.protokoll.iter().any(|z| z.starts_with("setzen")),
            "{teil:?}"
        );
        assert_eq!(a.dateien, vorher, "{teil:?}");
        // an own mark left from an earlier run is taken as it is
        let mut a = mit_alten_listen(o, d);
        a.ordner
            .insert(teil.marke(&pd), Attrappe::wie_system(MARKE_SDDL));
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(0, "leser_angehoben", teil.bit()),
            "{teil:?}"
        );
        // the write fails
        let mut a = mit_alten_listen(o, d);
        a.fehler.insert("tauschen", Fehler::Os(5));
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(70, format!("{w}_anheben"), 5),
            "{teil:?}"
        );
        // the mark cannot be made
        let mut a = mit_alten_listen(o, d);
        a.fehler.insert("anlegen", Fehler::Os(5));
        assert_eq!(
            ausfuehren(&mut a, EINRICHTEN),
            Ende::mit(70, format!("{w}_marke"), 5),
            "{teil:?}"
        );
        assert!(
            !a.protokoll.iter().any(|z| z.starts_with("setzen")),
            "{teil:?}"
        );
    }
    // a foreign or full mark at the end of a run that raised nothing: 71
    let mut a = Attrappe::eingerichtet();
    a.ordner.insert(
        Leserteil::Datei.marke(&pd),
        Attrappe::wie_system("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;BU)"),
    );
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "halter_json_marke", 0)
    );
    let mut a = Attrappe::eingerichtet();
    a.ordner.insert(
        Leserteil::Ordner.marke(&pd),
        Attrappe::wie_system(MARKE_SDDL),
    );
    a.leer_nicht.push(Leserteil::Ordner.marke(&pd));
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "halter_marke", 0)
    );
}

/// The rollback of an update (`--entfernen --rollback` without the mark of `--erst`; decision of the owner of the contract
/// modellweg, 08.12.2026): a place raised by the run, with its mark, goes back to the former list, and the mark goes; the end
/// names `leser_zurueck` with the bits. Counter-check: after the commit action (marks gone) the rollback writes nothing and the
/// new lists stay.
#[test]
fn rollback_stellt_die_alte_leserliste_wieder_her() {
    let pd = pd();
    let halter = Teil::Halter.pfad(&pd);
    let json = halter_json_pfad(&pd);
    let mut a = mit_alten_listen(true, true);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    a.protokoll.clear();
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(0, "leser_zurueck", 3)
    );
    assert!(sddl_gleich(
        &a.ordner[&halter],
        &halter_ordner_sddl_alt(HALTER)
    ));
    assert!(sddl_gleich(
        &a.dateien[&json].0,
        &halter_json_sddl_alt(HALTER)
    ));
    for t in Leserteil::ALLE {
        assert!(!a.ordner.contains_key(&t.marke(&pd)), "{t:?}");
    }
    // the level and everything else stay
    assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd)));
    assert!(a.ordner.contains_key(&Teil::Lauf.pfad(&pd)));
    // the next update raises again
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(0, "leser_angehoben", 3)
    );
    // counter-check: after the commit action nothing goes back
    let mut a = mit_alten_listen(true, true);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    a.protokoll.clear();
    let vorher = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!((a.ordner, a.dateien), vorher);
    assert!(a.protokoll.is_empty(), "{:?}", a.protokoll);
    // only the raised place goes back
    let mut a = mit_alten_listen(false, true);
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(0, "leser_angehoben", 2)
    );
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(0, "leser_zurueck", 2)
    );
    assert!(sddl_gleich(
        &a.ordner[&halter],
        &halter_ordner_sddl(HALTER, MODELLWEG)
    ));
    assert!(sddl_gleich(
        &a.dateien[&json].0,
        &halter_json_sddl_alt(HALTER)
    ));
}

/// The rollback of the readers in its other states: a mark whose place is still of the former list (the run ended between the
/// mark and the write) only takes the mark; a place of another list keeps the list and the mark (71 `<word>_zurueck`); a list
/// read back other than the former one is 71; a foreign mark is not own and keeps the list; without the account of the service
/// part nothing goes back (71). One place that fails does not keep the other.
#[test]
fn rollback_der_leser_nur_mit_eigener_marke_und_neuer_liste() {
    let pd = pd();
    let halter = Teil::Halter.pfad(&pd);
    let json = halter_json_pfad(&pd);
    let marke_o = Leserteil::Ordner.marke(&pd);
    let marke_d = Leserteil::Datei.marke(&pd);
    // the mark without a write: the former list stays, the mark goes
    let mut a = mit_alten_listen(true, false);
    a.ordner
        .insert(marke_o.clone(), Attrappe::wie_system(MARKE_SDDL));
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(!a.ordner.contains_key(&marke_o));
    assert!(sddl_gleich(
        &a.ordner[&halter],
        &halter_ordner_sddl_alt(HALTER)
    ));
    assert!(!a.protokoll.iter().any(|z| z.starts_with("setzen")));
    // another list with the mark: 71, list and mark stay; the other place still goes back
    let mut a = mit_alten_listen(false, true);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    let fremd = Attrappe::wie_system(&format!(
        "{}(A;;0x1200a9;;;{STELLE})",
        halter_ordner_sddl(HALTER, MODELLWEG)
    ));
    a.ordner.insert(halter.clone(), fremd.clone());
    a.ordner
        .insert(marke_o.clone(), Attrappe::wie_system(MARKE_SDDL));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "halter_zurueck", 0)
    );
    assert_eq!(a.ordner[&halter], fremd);
    assert!(a.ordner.contains_key(&marke_o));
    assert!(!a.ordner.contains_key(&marke_d));
    assert!(sddl_gleich(
        &a.dateien[&json].0,
        &halter_json_sddl_alt(HALTER)
    ));
    // read back differs: 71, the mark stays
    let mut a = mit_alten_listen(true, true);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    a.tausch_anders = Some("O:BAD:P(A;;FA;;;BA)");
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "halter_zurueck", 0)
    );
    assert!(a.ordner.contains_key(&marke_o) && a.ordner.contains_key(&marke_d));
    // a foreign mark: not own, nothing goes back
    let mut a = Attrappe::eingerichtet();
    a.ordner.insert(
        marke_o.clone(),
        Attrappe::wie_system("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;BU)"),
    );
    let vorher = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!((a.ordner, a.dateien), vorher);
    // without the account of the service part: 71, list and mark stay
    let mut a = mit_alten_listen(true, false);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    a.dienste.remove("wb-modellweg");
    let vorher = a.ordner[&halter].clone();
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "halter_zurueck", 0)
    );
    assert_eq!(a.ordner[&halter], vorher);
    assert!(a.ordner.contains_key(&marke_o));
    // a missing place with its mark: 71
    let mut a = mit_alten_listen(true, false);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    a.fehler.insert("tauschen", Fehler::Fehlt);
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "halter_zurueck", 0)
    );
    // the mark cannot be removed: 71 at the mark, after the list went back
    let mut a = mit_alten_listen(true, false);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "leser_angehoben");
    a.leer_nicht.push(marke_o.clone());
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "halter_marke", 0)
    );
    assert!(sddl_gleich(
        &a.ordner[&halter],
        &halter_ordner_sddl_alt(HALTER)
    ));
}

/// A removal takes `halter\` and `halter.json` as own with the new list and with the former one (an installation made before the
/// service part of the model route was a reader); without the account of the service part only with the former one.
#[test]
fn entfernen_nimmt_die_neue_und_die_alte_leserliste() {
    let halter = Teil::Halter.pfad(&pd());
    let json = halter_json_pfad(&pd());
    for alt in [false, true] {
        let mut a = Attrappe::eingerichtet();
        if alt {
            a.ordner.insert(
                halter.clone(),
                Attrappe::wie_system(&halter_ordner_sddl_alt(HALTER)),
            );
            a.dateien.get_mut(&json).expect("file").0 =
                Attrappe::wie_system(&halter_json_sddl_alt(HALTER));
        }
        assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok(), "alt {alt}");
        assert!(a.ordner.is_empty() && a.dateien.is_empty(), "alt {alt}");
        // the rollback of an open run of `--erst` as well
        let mut a = Attrappe::erst_offen();
        if alt {
            a.ordner.insert(
                halter.clone(),
                Attrappe::wie_system(&halter_ordner_sddl_alt(HALTER)),
            );
            a.dateien.get_mut(&json).expect("file").0 =
                Attrappe::wie_system(&halter_json_sddl_alt(HALTER));
        }
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok(), "alt {alt}");
        assert!(a.ordner.is_empty() && a.dateien.is_empty(), "alt {alt}");
    }
    // without the account of the service part the new lists are not own: halter.json, halter\ and the level stay
    let mut a = Attrappe::eingerichtet();
    a.dienste.remove("wb-modellweg");
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::mit(71, "ebene_bleibt", 0));
    assert!(a.ordner.contains_key(&halter) && a.dateien.contains_key(&json));
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    a.dienste.remove("wb-modellweg");
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(a.ordner.contains_key(&halter));
    // a list with a third reader is never own
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    a.ordner.insert(
        halter.clone(),
        Attrappe::wie_system(&format!(
            "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})(A;;0x1200a9;;;{MODELLWEG})(A;;0x1200a9;;;{STELLE})"
        )),
    );
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(a.ordner.contains_key(&halter));
}

#[test]
fn dienst_fehlt_ist_71_vor_jedem_ordner() {
    for d in DIENSTE {
        for m in [ERST, EINRICHTEN] {
            let mut a = Attrappe::neu();
            a.dienste.remove(d);
            assert_eq!(
                ausfuehren(&mut a, m),
                Ende::mit(71, format!("dienst_{d}"), 1060)
            );
            assert!(a.protokoll.is_empty() && a.ordner.is_empty());
        }
    }
}

#[test]
fn systemaufrufe_scheitern_mit_70_und_code() {
    for (schritt, f, wort, zahl) in [
        ("programmdaten", Fehler::Os(5), "programmdaten", 5),
        ("anlegen", Fehler::Os(5), "ebene_anlegen", 5),
        ("datei", Fehler::Os(5), "halter_json_anlegen", 5),
        ("rahmen", Fehler::Os(5), "rahmen_wb-plattform", 5),
        (
            "filter",
            Fehler::Os(0x8032_0009_u32.cast_signed()),
            "filter_engine",
            0x8032_0009,
        ),
    ] {
        let mut a = Attrappe::neu();
        a.fehler.insert(schritt, f);
        assert_eq!(
            ausfuehren(&mut a, ERST),
            Ende::mit(70, wort, zahl),
            "{schritt}"
        );
    }
}

#[test]
fn zuruecklesen_anders_ist_70() {
    let mut a = Attrappe::eingerichtet();
    let mut r = a.rahmen["wb-plattform"].clone();
    r.sid_typ = 0;
    a.rahmen_falsch = Some(r);
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "rahmen_zurueck_wb-plattform", 0)
    );
    // the filter engine takes the list but shows the old one
    let mut a = Attrappe::neu();
    a.filter_taub = true;
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(70, "filter_engine_zurueck", 0)
    );
    // a DACL of the filter engine that cannot be read
    let mut a = Attrappe::neu();
    a.filter.insert("sublayers", "D:(A;;".to_owned());
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(70, "filter_sublayers_form", 0)
    );
}

#[test]
fn entfernen_nur_leere_eigene_ordner() {
    // a fresh setup without halter.json (as after a rollback before the file): every folder goes, the level last
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    let ebene = pd().join("agent-workbench");
    assert_eq!(
        ohne_filter(&a),
        [
            format!("entfernt {}", ebene.join("admin").display()),
            format!("entfernt {}", ebene.join("protokoll").display()),
            format!("entfernt {}", ebene.join("lauf").display()),
            format!("entfernt {}", ebene.join("halter").display()),
            format!("entfernt {}", ebene.join("stelle").display()),
            format!("entfernt {}", ebene.display()),
        ]
    );
    assert!(a.ordner.is_empty());
    // with halter.json the folder of the holder and the level stay; the empty folders go, and the level gets the mark of a
    // kept level last (alt: three steps, no mark)
    let mut a = Attrappe::eingerichtet();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(ohne_filter(&a).len(), 4);
    assert_eq!(
        ohne_filter(&a).last(),
        Some(&format!("anlegen {}", behalten_pfad(&pd()).display()))
    );
    assert!(a.ordner.contains_key(&Teil::Halter.pfad(&pd())));
    assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd())));
    // a folder with another list is not own and stays; a second run finds nothing more to do
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    let lauf = Teil::Lauf.pfad(&pd());
    a.ordner
        .insert(lauf.clone(), "O:BAD:P(A;;FA;;;BA)".to_owned());
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(
        a.ordner.keys().collect::<Vec<_>>(),
        [&Teil::Ebene.pfad(&pd()), &behalten_pfad(&pd()), &lauf]
    );
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(a.protokoll, Vec::<String>::new());
    // without the account of the holder its folder is not touched
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    a.dienste.remove("wb-halter");
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(a.ordner.contains_key(&Teil::Halter.pfad(&pd())));
    // the other folders go as usual; the level stays with the folder of the holder in it
    assert_eq!(
        a.ordner.keys().collect::<Vec<_>>(),
        [
            &Teil::Ebene.pfad(&pd()),
            &behalten_pfad(&pd()),
            &Teil::Halter.pfad(&pd())
        ]
    );
    // nothing there at all
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(a.protokoll, Vec::<String>::new());
}

#[test]
fn entfernen_fehler() {
    let mut a = Attrappe::eingerichtet();
    a.umgelenkt.push(Teil::Admin.pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(71, "admin_entfernen", 0)
    );
    let mut a = Attrappe::eingerichtet();
    a.fehler.insert("entfernen", Fehler::Os(32));
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(70, "admin_entfernen", 32)
    );
    let mut a = Attrappe::eingerichtet();
    a.fehler.insert("programmdaten", Fehler::Form);
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(70, "programmdaten", 0)
    );
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    a.leer_nicht.push(Teil::Lauf.pfad(&pd()));
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(a.ordner.contains_key(&Teil::Lauf.pfad(&pd())));
}

#[test]
fn fehlender_pfad_ist_71_mit_seinem_code() {
    assert_eq!(code_von(Fehler::Os(DATEI_FEHLT)), (71, 2));
    assert_eq!(code_von(Fehler::Os(WEG_FEHLT)), (71, 3));
    // `%ProgramData%` missing at `--erst`: the line and the event name 3, the exit code stays 71
    let mut a = Attrappe::neu();
    a.fehler.insert("anlegen", Fehler::Os(WEG_FEHLT));
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(71, "ebene_anlegen", 3));
    let mut a = Attrappe::eingerichtet();
    a.fehler.insert("ebene", Fehler::Os(DATEI_FEHLT));
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "ebene", 2));
    assert_eq!(
        Ende::mit(71, "ebene", 2).zeile(EINRICHTEN).as_deref(),
        Some("wb-plattform --einrichten: 71 plattform.einrichten_ebene (Fehler 2)")
    );
}

#[test]
fn endpfad_code_ist_nie_null() {
    assert_eq!(endpfad_code(Fehler::Os(5)), 5);
    assert_eq!(endpfad_code(Fehler::Os(-1)), u32::MAX);
    assert_eq!(endpfad_code(Fehler::Os(0)), UNGUELTIGE_DATEN);
    assert_eq!(endpfad_code(Fehler::Form), KEIN_UNICODE);
    for f in [Fehler::System, Fehler::Fehlt, Fehler::Umgelenkt] {
        assert_eq!(endpfad_code(f), UNGUELTIGE_DATEN, "{f:?}");
    }
    assert_eq!((UNGUELTIGE_DATEN, KEIN_UNICODE), (13, 1113));
}

/// The rollback of `--erst` (package contract, part B4, OPEN 42): a first installation that failed after `--erst` leaves
/// nothing, also not `halter.json`, so that the next first installation finds no level.
#[test]
fn rollback_nimmt_alles_was_ein_offener_lauf_von_erst_anlegte() {
    let ebene = pd().join("agent-workbench");
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(
        ohne_filter(&a),
        [
            format!(
                "entfernt {}",
                ebene.join("halter").join("halter.json").display()
            ),
            format!("entfernt {}", ebene.join("admin").display()),
            format!("entfernt {}", ebene.join("protokoll").display()),
            format!("entfernt {}", ebene.join("lauf").display()),
            format!("entfernt {}", ebene.join("halter").display()),
            format!("entfernt {}", stelle_json_pfad(&pd()).display()),
            format!("entfernt {}", stelle_einstellungen_pfad(&pd()).display()),
            format!("entfernt {}", ebene.join("stelle").display()),
            format!("entfernt {}", ebene.join("erst-offen").display()),
            format!("entfernt {}", ebene.display()),
        ]
    );
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    // the next first installation goes through again, and a second rollback finds nothing
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.protokoll, Vec::<String>::new());
}

#[test]
fn rollback_nach_einem_abbruch_mitten_in_erst() {
    // `--erst` ended after a folder (each step of the making in turn): everything it made goes, the level last
    for nach in 1..=5 {
        let mut a = Attrappe::erst_offen();
        a.dateien.clear();
        let weg: Vec<PathBuf> = [Teil::Admin, Teil::Halter, Teil::Protokoll, Teil::Lauf]
            .into_iter()
            .take(5 - nach)
            .map(|t| t.pfad(&pd()))
            .collect();
        for p in &weg {
            a.ordner.remove(p);
        }
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok(), "{nach}");
        assert!(a.ordner.is_empty(), "{nach}");
    }
    // a run that ended between the level and its mark: the own empty level goes
    let mut a = Attrappe::neu();
    a.ordner
        .insert(Teil::Ebene.pfad(&pd()), Attrappe::wie_system(EBENE_SDDL));
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(a.ordner.is_empty());
    // a run that ended before the level (73 on it, a service missing, not SYSTEM): there is no level, nothing to do
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.protokoll, Vec::<String>::new());
}

/// The rollback never takes a folder of an existing installation: after a failed update, a repair or an older installation it
/// finds no mark; a level that `--erst` found (73) is not of this run.
#[test]
fn rollback_nimmt_einer_bestehenden_installation_nichts() {
    let bestehend = |a: &mut Attrappe| {
        let (ordner, dateien) = (a.ordner.clone(), a.dateien.clone());
        assert_eq!(ausfuehren(a, ROLLBACK), Ende::ok());
        assert_eq!(a.protokoll, Vec::<String>::new());
        assert_eq!((&a.ordner, &a.dateien), (&ordner, &dateien));
    };
    // an installation that went through (the commit action removed the mark), still in the start form
    let mut a = Attrappe::eingerichtet();
    bestehend(&mut a);
    // a failed update or repair: `--einrichten` ran or not, and the rollback is called anyway
    let mut a = Attrappe::eingerichtet();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    a.protokoll.clear();
    bestehend(&mut a);
    // a used installation: a configured halter.json, files in lauf\ and admin\
    let mut a = Attrappe::eingerichtet();
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").1 =
        b"{\"fassung\":1,\"konten\":{\"a\":{}}}".to_vec();
    bestehend(&mut a);
    // a first installation that found a level without the mark of a kept level (71; alt: 73): the existing one stays as it is
    let mut a = Attrappe::eingerichtet();
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(71, "behalten", 0));
    a.protokoll.clear();
    bestehend(&mut a);
    // even with all its folders empty and without halter.json (the file deleted by hand)
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    bestehend(&mut a);
}

/// A mark that is not own does not count: only an administrator or `SYSTEM` can make a folder of that owner and list in the
/// level. A level of another owner (made by a standard account before the installation) is never touched.
#[test]
fn rollback_fremde_marke_und_fremde_ebene() {
    let marke = marke_pfad(&pd());
    // a mark of another owner or list in an existing installation
    for liste in [
        "O:S-1-5-21-1-2-3-1001D:P(A;;FA;;;SY)(A;;FA;;;BA)",
        "O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;BU)",
        "O:BAD:AI(A;;FA;;;SY)(A;;FA;;;BA)",
    ] {
        let mut a = Attrappe::eingerichtet();
        a.ordner.insert(marke.clone(), liste.to_owned());
        let (ordner, dateien) = (a.ordner.clone(), a.dateien.clone());
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok(), "{liste}");
        assert_eq!((a.ordner, a.dateien), (ordner, dateien), "{liste}");
    }
    // a level of another owner, also with a mark of its own: not own, nothing goes; a list that gives others deletion as well
    for f in [Fehler::Fremd, Fehler::Offen] {
        let mut a = Attrappe::erst_offen();
        a.fehler.insert("ebene", f);
        let ordner = a.ordner.clone();
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok(), "{f:?}");
        assert_eq!(a.ordner, ordner, "{f:?}");
    }
    // a redirected level or mark ends the run without removing anything
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("ebene", Fehler::Umgelenkt);
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "ebene_entfernen", 0)
    );
    let mut a = Attrappe::erst_offen();
    a.umgelenkt.push(marke.clone());
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "rollback_marke", 0)
    );
    assert_eq!(a.protokoll, Vec::<String>::new());
}

/// Within an open run of `--erst`: a `halter.json` of another list or content keeps everything; a folder that is not own or
/// not empty stays, and with it the mark and the level (a second rollback can go on).
#[test]
fn rollback_behaelt_was_nicht_von_diesem_lauf_ist() {
    let json = halter_json_pfad(&pd());
    let mut a = Attrappe::erst_offen();
    a.dateien.get_mut(&json).expect("file").1 = b"{}".to_vec();
    let ordner = a.ordner.clone();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.ordner, ordner);
    assert!(a.dateien.contains_key(&json));
    let mut a = Attrappe::erst_offen();
    a.dateien.get_mut(&json).expect("file").0 = "O:BAD:P(A;;FA;;;BA)".to_owned();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(ohne_filter(&a), Vec::<String>::new());
    // without the account of the holder neither halter.json nor halter\ is own
    let mut a = Attrappe::erst_offen();
    a.dienste.remove("wb-halter");
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(ohne_filter(&a), Vec::<String>::new());
    let mut a = Attrappe::erst_offen();
    a.dateien.clear();
    a.dienste.remove("wb-halter");
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    // `admin\` and `lauf\` go; `halter\`, the mark and the level stay
    assert_eq!(
        a.ordner.keys().collect::<Vec<_>>(),
        [
            &Teil::Ebene.pfad(&pd()),
            &marke_pfad(&pd()),
            &Teil::Halter.pfad(&pd())
        ]
    );
    // a folder that is not empty: the others go, the mark and the level stay; once it is empty a second rollback ends the work
    let mut a = Attrappe::erst_offen();
    let lauf = Teil::Lauf.pfad(&pd());
    a.leer_nicht.push(lauf.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(
        a.ordner.keys().collect::<Vec<_>>(),
        [&Teil::Ebene.pfad(&pd()), &marke_pfad(&pd()), &lauf]
    );
    a.leer_nicht.clear();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(a.ordner.is_empty());
    // the system fails: the code names the step, the mark stays
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("datei_entfernen", Fehler::Os(32));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "halter_json_entfernen", 32)
    );
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("entfernen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "admin_entfernen", 5)
    );
    assert!(a.ordner.contains_key(&marke_pfad(&pd())));
}

/// `--einrichten` without `--erst` removes the own mark at the end (the commit action, an update, a repair); a mark that is not
/// own or not empty is a place not as the contract says (71), and a failed run keeps it.
#[test]
fn einrichten_ohne_erst_nimmt_die_marke() {
    let marke = marke_pfad(&pd());
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(
        a.protokoll.last().map(String::as_str),
        Some(format!("entfernt {}", marke.display()).as_str())
    );
    assert!(!a.ordner.contains_key(&marke));
    let mut a = Attrappe::erst_offen();
    a.ordner
        .insert(marke.clone(), "O:BAD:P(A;;FA;;;BU)".to_owned());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "marke", 0));
    let mut a = Attrappe::erst_offen();
    a.leer_nicht.push(marke.clone());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "marke", 0));
    let mut a = Attrappe::erst_offen();
    a.umgelenkt.push(marke.clone());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "marke", 0));
    let mut a = Attrappe::erst_offen();
    a.filter_taub = true;
    a.filter.insert("engine", FILTER_ROH.to_owned());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).code, 70);
    assert!(a.ordner.contains_key(&marke));
    // `--erst` keeps its mark; a mark that exists already is 73 as every folder is
    let mut a = Attrappe::neu();
    a.ordner.insert(marke.clone(), MARKE_SDDL.to_owned());
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(73, "marke_anlegen", 183)
    );
    assert_eq!(
        (MARKE, MARKE_SDDL),
        ("erst-offen", "O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)")
    );
    assert_eq!(marke, pd().join("agent-workbench").join("erst-offen"));
}

/// `--entfernen` takes an own mark as well, so that the level can go.
#[test]
fn entfernen_nimmt_auch_die_marke() {
    let mut a = Attrappe::erst_offen();
    a.dateien.clear();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(a.ordner.is_empty());
    let mut a = Attrappe::erst_offen();
    a.dateien.clear();
    a.ordner
        .insert(marke_pfad(&pd()), "O:BAD:P(A;;FA;;;BU)".to_owned());
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    // the level stays with the foreign mark and gets the mark of a kept level; a first installation over it ends with 71 marke
    assert_eq!(
        a.ordner.keys().collect::<Vec<_>>(),
        [
            &Teil::Ebene.pfad(&pd()),
            &behalten_pfad(&pd()),
            &marke_pfad(&pd())
        ]
    );
    let mut a = Attrappe::erst_offen();
    a.dateien.clear();
    a.umgelenkt.push(marke_pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(71, "marke_entfernen", 0)
    );
}

#[test]
fn entfernen_prueft_die_ebene_wie_einrichten() {
    let ebene = Teil::Ebene.pfad(&pd());
    // redirected, on another volume, or a call that fails: the run ends with the step of the level, after the folders below
    for (f, code, zahl) in [
        (Fehler::Volume, 71, 0),
        (Fehler::Umgelenkt, 71, 0),
        (Fehler::Art, 71, 0),
        (Fehler::Os(5), 70, 5),
    ] {
        let mut a = Attrappe::eingerichtet();
        a.dateien.clear();
        a.fehler.insert("ebene", f);
        assert_eq!(
            ausfuehren(&mut a, ENTFERNEN),
            Ende::mit(code, "ebene_entfernen", zahl),
            "{f:?}"
        );
        // admin, protokoll, lauf, halter and stelle went before the level
        assert_eq!(ohne_filter(&a).len(), 5, "{f:?}");
        assert_eq!(a.ordner.keys().collect::<Vec<_>>(), [&ebene], "{f:?}");
    }
    // missing, of another owner, or a list that gives others deletion: not own, it stays without an error
    for f in [
        Fehler::Fehlt,
        Fehler::Os(DATEI_FEHLT),
        Fehler::Os(WEG_FEHLT),
        Fehler::Fremd,
        Fehler::Offen,
    ] {
        let mut a = Attrappe::eingerichtet();
        a.dateien.clear();
        a.fehler.insert("ebene", f);
        assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok(), "{f:?}");
        assert_eq!(a.ordner.keys().collect::<Vec<_>>(), [&ebene], "{f:?}");
    }
}

#[test]
fn ereignis_ids_der_einrichtung_liegen_in_200_bis_299_und_treffen_keine_id_des_dienstes() {
    // every exit code the setup can end with: 0, 1, 5, 64, 69, 70, 71, 73, 77, 78
    let codes: [u8; 10] = [
        0,
        1,
        5,
        64,
        69,
        SYSTEMAUFRUF,
        ORT,
        BESTEHT,
        NICHT_SYSTEM,
        78,
    ];
    let dienst: Vec<u32> = crate::antwort::Code::ALLE
        .iter()
        .map(|c| crate::ereignis::id(*c))
        .chain([
            crate::ereignis::ID_STUFE12,
            crate::ereignis::ID_VERGIFTET,
            crate::ereignis::ID_UNTERDRUECKT,
        ])
        .collect();
    for c in codes {
        let id = ereignis_id(c);
        assert_eq!(id, 200 + u32::from(c), "{c}");
        assert!((200..=299).contains(&id), "{c}");
        assert!(!dienst.contains(&id), "{c}");
    }
    assert_eq!(ereignis_id(SYSTEMAUFRUF), 270);
    assert_ne!(ereignis_id(SYSTEMAUFRUF), crate::ereignis::ID_VERGIFTET);
}

// ---- the data of the holder: rollback after its start, `--entfernen` and `--entfernen --alles` ------------------------------

/// The list of an entry the holder makes below its folders, as the system shows it (owner the holder, inherited entry).
fn vom_halter() -> String {
    format!("O:{HALTER}D:AI(A;ID;FA;;;{HALTER})")
}

fn halter_ordner(name: &str) -> PathBuf {
    Teil::Halter.pfad(&pd()).join(name)
}

impl Attrappe {
    /// What the start of the holder makes (step 3): `geheim\` and `protokoll\` with the list of `winsys::eigen_anlegen`, a
    /// secret of the machine, a folder of an account with a secret, the chain and its probe.
    fn halter_lief(&mut self) {
        for name in HALTER_DATEN_ROLLBACK {
            self.ordner.insert(
                halter_ordner(name),
                Self::wie_system(&halter_daten_sddl(HALTER)),
            );
        }
        let konto = halter_ordner("geheim").join("S-1-5-21-1-2-3-1001");
        self.ordner.insert(konto.clone(), vom_halter());
        for d in [
            halter_ordner("geheim").join("modell.anthropic"),
            konto.join("anmeldung.copilot"),
            halter_ordner("protokoll").join("halter-1.jsonl"),
            halter_ordner("protokoll").join(".halter-schreibprobe"),
        ] {
            self.dateien.insert(d, (vom_halter(), b"x\n".to_vec()));
        }
    }

    /// The list of models, written by the holder on its first write (not at the start).
    fn modellwahl(&mut self) {
        self.ordner.insert(
            halter_ordner("modellwahl"),
            Self::wie_system(&halter_daten_sddl(HALTER)),
        );
        let konto = halter_ordner("modellwahl").join("S-1-5-21-1-2-3-1001");
        self.ordner.insert(
            konto.clone(),
            format!("O:{HALTER}D:PAI(A;OICI;FA;;;{HALTER})(A;;0x1200a9;;;S-1-5-21-1-2-3-1001)"),
        );
        self.dateien
            .insert(konto.join("copilot.json"), (vom_halter(), b"{}".to_vec()));
    }

    fn unter(&self, wurzel: &Path) -> usize {
        self.ordner.keys().filter(|k| k.starts_with(wurzel)).count()
            + self
                .dateien
                .keys()
                .filter(|k| k.starts_with(wurzel))
                .count()
            + self
                .verweise
                .keys()
                .filter(|k| k.starts_with(wurzel))
                .count()
    }
}

#[test]
fn der_dritte_modus_entfernen_alles() {
    assert_eq!(
        aufruf(&args(&["--entfernen", "--alles"])),
        Aufruf::Einrichtung(ALLES)
    );
    assert_eq!(ALLES.nummer(), 5);
    assert_eq!(ALLES.wort(), "--entfernen --alles");
    assert_eq!(ereignisdaten(ALLES, 2), [2, 0, 0, 0, 5, 0, 0, 0]);
    assert_eq!(
        Ende::mit(71, "ebene_bleibt", 0).zeile(ALLES).as_deref(),
        Some("wb-plattform --entfernen --alles: 71 plattform.einrichten_ebene_bleibt (Fehler 0)")
    );
    for falsch in [
        &["--alles"][..],
        &["--alles", "--entfernen"],
        &["--einrichten", "--alles"],
        &["--entfernen", "--alles", "--alles"],
        &["--entfernen", "--alles", "--rollback"],
        &["--entfernen", "--rollback", "--alles"],
        &["--entfernen", "--ALLES"],
        &["--entfernen", "--purge"],
    ] {
        assert_eq!(aufruf(&args(falsch)), Aufruf::Falsch, "{falsch:?}");
    }
    assert_eq!(
        FALSCH_ZEILE,
        "wb-plattform: unbekannter Aufruf; erlaubt sind kein Argument (Dienst), --einrichten [--erst] und --entfernen \
         [--rollback | --alles]"
    );
}

#[test]
fn listen_und_besitzer_der_daten_des_halters() {
    assert_eq!(
        halter_daten_sddl(HALTER),
        format!("O:{HALTER}D:P(A;OICI;FA;;;{HALTER})")
    );
    assert!(sddl_gleich(
        &Attrappe::wie_system(&halter_daten_sddl(HALTER)),
        &halter_daten_sddl(HALTER)
    ));
    assert_eq!(HALTER_DATEN, ["geheim", "protokoll", "modellwahl"]);
    assert_eq!(HALTER_DATEN_ROLLBACK, ["geheim", "protokoll"]);
    assert!(besitzer_ist(&vom_halter(), HALTER));
    assert!(besitzer_ist(
        &format!("O:{}D:P(A;;FA;;;BA)", HALTER.to_lowercase()),
        HALTER
    ));
    assert!(!besitzer_ist(&vom_halter(), PLATTFORM));
    assert!(!besitzer_ist("O:BAD:P(A;;FA;;;BA)", HALTER));
    assert!(!besitzer_ist(&format!("D:P(A;;FA;;;{HALTER})"), HALTER));
    assert!(!besitzer_ist("kein SDDL", HALTER));
    assert!(!besitzer_ist(&format!("O:{HALTER}X"), HALTER));
}

#[test]
fn absteigen_nur_in_einen_ordner_ohne_umlenkung() {
    assert!(absteigen(ATTR_ORDNER));
    assert!(absteigen(ATTR_ORDNER | 0x20));
    assert!(!absteigen(ATTR_ORDNER | ATTR_UMLENKUNG));
    assert!(!absteigen(ATTR_UMLENKUNG));
    assert!(!absteigen(0x20));
    assert!(!absteigen(0));
    assert_eq!((ATTR_ORDNER, ATTR_UMLENKUNG), (0x10, 0x400));
}

#[test]
fn ein_name_ist_genau_ein_eintrag() {
    let w = |t: &str| t.encode_utf16().collect::<Vec<u16>>();
    for gut in [
        "a",
        "halter-1.jsonl",
        ".halter-schreibprobe",
        "...",
        "a.b",
        "ä",
    ] {
        assert!(name_gut(&w(gut)), "{gut}");
    }
    for schlecht in ["", ".", "..", "a\\b", "a/b", "a:b", "\\", "x\0"] {
        assert!(!name_gut(&w(schlecht)), "{schlecht:?}");
    }
    // a name that is no valid UTF-16 is one entry as well
    assert!(name_gut(&[0xd800]));
}

/// One record `FILE_FULL_DIR_INFO` with the name `name`, the attributes and the offset to the next (0 for the last), padded to
/// 8 bytes.
fn satz(name: &[u16], attribute: u32, letzter: bool) -> Vec<u8> {
    let einheiten: Vec<u8> = name.iter().flat_map(|u| u.to_le_bytes()).collect();
    let mut s = vec![0_u8; 68];
    s[56..60].copy_from_slice(&attribute.to_le_bytes());
    let n = u32::try_from(einheiten.len()).expect("short");
    s[60..64].copy_from_slice(&n.to_le_bytes());
    s.extend_from_slice(&einheiten);
    while !s.len().is_multiple_of(8) {
        s.push(0);
    }
    let weiter = if letzter {
        0
    } else {
        u32::try_from(s.len()).expect("short")
    };
    s[0..4].copy_from_slice(&weiter.to_le_bytes());
    s
}

#[test]
fn verzeichnis_lesen_gibt_jeden_namen_ausser_punkt_und_punktpunkt() {
    let w = |t: &str| t.encode_utf16().collect::<Vec<u16>>();
    let mut p = satz(&w("."), ATTR_ORDNER, false);
    p.extend(satz(&w(".."), ATTR_ORDNER, false));
    p.extend(satz(&w("S-1-5-21-1"), ATTR_ORDNER, false));
    p.extend(satz(&w("modell.x"), 0x20, false));
    p.extend(satz(&[0xd800], ATTR_UMLENKUNG, true));
    assert_eq!(
        verzeichnis_lesen(&p),
        Some(vec![
            (w("S-1-5-21-1"), ATTR_ORDNER),
            (w("modell.x"), 0x20),
            (vec![0xd800], ATTR_UMLENKUNG),
        ])
    );
    // a single record, also a last one without a name
    assert_eq!(
        verzeichnis_lesen(&satz(&w("a"), 0, true)),
        Some(vec![(w("a"), 0)])
    );
    assert_eq!(verzeichnis_lesen(&satz(&w(".."), 0, true)), Some(vec![]));
    // an offset of exactly the fixed part (a record without a name) is the shortest valid one
    let mut knapp = vec![0_u8; 68];
    knapp[0..4].copy_from_slice(&68u32.to_le_bytes());
    knapp.extend(satz(&w("b"), 0, true));
    assert_eq!(
        verzeichnis_lesen(&knapp),
        Some(vec![(vec![], 0), (w("b"), 0)])
    );
}

#[test]
fn verzeichnis_lesen_verwirft_einen_kaputten_puffer() {
    let w = |t: &str| t.encode_utf16().collect::<Vec<u16>>();
    let gut = satz(&w("abc"), 0, true);
    // too short for the fixed part, a name that leaves the buffer, an odd length
    assert_eq!(verzeichnis_lesen(&gut[..60]), None);
    assert_eq!(verzeichnis_lesen(&gut[..67]), None);
    assert_eq!(verzeichnis_lesen(&gut[..72]), None);
    let mut ungerade = gut.clone();
    ungerade[60..64].copy_from_slice(&5u32.to_le_bytes());
    assert_eq!(verzeichnis_lesen(&ungerade), None);
    // an offset into the fixed part, and an offset that points behind the buffer
    let mut kurz = satz(&w("a"), 0, false);
    kurz[0..4].copy_from_slice(&67u32.to_le_bytes());
    kurz.extend(satz(&w("b"), 0, true));
    assert_eq!(verzeichnis_lesen(&kurz), None);
    let mut weg = satz(&w("a"), 0, false);
    weg[0..4].copy_from_slice(&4096u32.to_le_bytes());
    assert_eq!(verzeichnis_lesen(&weg), None);
    assert_eq!(verzeichnis_lesen(&[]), None);
}

/// OPEN 42 (a): the holder ran before the installation failed. With the own mark `geheim\` and `protokoll\` go with everything in
/// them, then `halter\`, the mark and the level; the next first installation goes through.
#[test]
fn rollback_nimmt_die_daten_eines_halters_der_schon_lief() {
    let ebene = Teil::Ebene.pfad(&pd());
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(
        ohne_filter(&a),
        [
            format!("entfernt {}", halter_json_pfad(&pd()).display()),
            "ereignis 299 3 1 4".to_owned(),
            format!("baum {}", halter_ordner("geheim").display()),
            "ereignis 299 2 2 4".to_owned(),
            format!("baum {}", halter_ordner("protokoll").display()),
            format!("entfernt {}", ebene.join("admin").display()),
            format!("entfernt {}", ebene.join("protokoll").display()),
            format!("entfernt {}", ebene.join("lauf").display()),
            format!("entfernt {}", ebene.join("halter").display()),
            format!("entfernt {}", stelle_json_pfad(&pd()).display()),
            format!("entfernt {}", stelle_einstellungen_pfad(&pd()).display()),
            format!("entfernt {}", stelle_pfad(&pd()).display()),
            format!("entfernt {}", marke_pfad(&pd()).display()),
            format!("entfernt {}", ebene.display()),
        ]
    );
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
    // only one of the two: the other is missing and the run goes on
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.ordner
        .retain(|k, _| !k.starts_with(halter_ordner("protokoll")));
    a.dateien
        .retain(|k, _| !k.starts_with(halter_ordner("protokoll")));
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
}

/// Without the own mark the rollback takes nothing of the holder: an installation that went through keeps its data.
#[test]
fn rollback_ohne_marke_laesst_die_daten_des_halters() {
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    let (ordner, dateien) = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!((a.ordner, a.dateien), (ordner, dateien));
    assert_eq!(a.protokoll, Vec::<String>::new());
}

/// A reparse point inside `geheim\` is one entry: it goes as itself, its target stays. A reparse point of another owner keeps
/// the whole folder.
#[test]
fn rollback_folgt_keinem_verweis_in_den_daten() {
    let ziel = PathBuf::from(r"C:\Users\beispiel\wichtig");
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.ordner.insert(
        ziel.clone(),
        "O:S-1-5-21-1-2-3-1001D:P(A;;FA;;;BU)".to_owned(),
    );
    a.verweise
        .insert(halter_ordner("geheim").join("link"), vom_halter());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.ordner.keys().collect::<Vec<_>>(), [&ziel]);
    assert!(a.verweise.is_empty() && a.dateien.is_empty());
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.verweise.insert(
        halter_ordner("geheim")
            .join("S-1-5-21-1-2-3-1001")
            .join("link"),
        "O:BAD:P(A;;FA;;;BA)".to_owned(),
    );
    let geheim = a.unter(&halter_ordner("geheim"));
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.unter(&halter_ordner("geheim")), geheim);
    assert_eq!(a.unter(&halter_ordner("protokoll")), 0);
    assert!(a.ordner.contains_key(&Teil::Halter.pfad(&pd())));
    assert!(a.ordner.contains_key(&marke_pfad(&pd())));
    // `geheim\` itself a reparse point (or redirected): the run ends, nothing of it goes
    for umgelenkt in [true, false] {
        let mut a = Attrappe::erst_offen();
        a.halter_lief();
        let p = halter_ordner("geheim");
        if umgelenkt {
            a.umgelenkt.push(p.clone());
        } else {
            a.ordner.remove(&p);
            a.verweise.insert(p.clone(), vom_halter());
        }
        let vorher = a.unter(&p);
        assert_eq!(
            ausfuehren(&mut a, ROLLBACK),
            Ende::mit(71, "halter_geheim_entfernen", 0)
        );
        assert_eq!(a.unter(&p), vorher);
        assert_eq!(a.unter(&halter_ordner("protokoll")), 3);
    }
}

/// A folder of the data of another owner or list, an entry of another owner in it, an own `halter\` that is not own, a missing
/// account of the holder and a foreign level: the data stay.
#[test]
fn rollback_behaelt_fremde_daten_des_halters() {
    let geheim = halter_ordner("geheim");
    // the folder of another list (the administrators) or of another owner with the same entry
    for liste in [
        "O:BAD:PAI(A;OICI;FA;;;BA)".to_owned(),
        format!("O:{PLATTFORM}D:PAI(A;OICI;FA;;;{HALTER})"),
        format!("O:{HALTER}D:PAI(A;OICI;FA;;;{HALTER})(A;OICI;FA;;;BU)"),
    ] {
        let mut a = Attrappe::erst_offen();
        a.halter_lief();
        a.ordner.insert(geheim.clone(), liste.clone());
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok(), "{liste}");
        assert_eq!(a.unter(&geheim), 4, "{liste}");
        assert_eq!(a.unter(&halter_ordner("protokoll")), 0, "{liste}");
        assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd())), "{liste}");
    }
    // one file of another owner keeps the whole folder
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.dateien.insert(
        geheim.join("fremd"),
        ("O:BAD:AI(A;ID;FA;;;BA)".to_owned(), b"x".to_vec()),
    );
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.unter(&geheim), 5);
    // `halter\` with another list: nothing below it goes
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.ordner
        .insert(Teil::Halter.pfad(&pd()), "O:BAD:PAI(A;;FA;;;BA)".to_owned());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.unter(&geheim), 4);
    assert_eq!(a.unter(&halter_ordner("protokoll")), 3);
    // without the account of the holder: nothing of it, and halter.json stays as well
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.dienste.remove("wb-halter");
    let (ordner, dateien) = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!((a.ordner, a.dateien), (ordner, dateien));
    // a level of another owner: nothing at all
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.fehler.insert("ebene", Fehler::Fremd);
    let (ordner, dateien) = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!((a.ordner, a.dateien), (ordner, dateien));
}

#[test]
fn rollback_fehler_beim_loeschen_der_daten() {
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.fehler.insert("baum", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "halter_geheim_entfernen", 5)
    );
    assert_eq!(a.unter(&halter_ordner("geheim")), 4);
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.fehler.insert("baum", Fehler::Os(ZU_VIELE));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "halter_geheim_entfernen", 4)
    );
    // `halter\` that cannot be read ends the run before anything of the holder goes
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.umgelenkt.push(Teil::Halter.pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "halter_entfernen", 0)
    );
    assert_eq!(a.unter(&halter_ordner("geheim")), 4);
    // a folder that got an entry meanwhile stays, and with it `halter\`, the mark and the level
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.leer_nicht.push(halter_ordner("protokoll"));
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(a.ordner.contains_key(&marke_pfad(&pd())));
    // the holder without its folders: halter\ empty after halter.json, as before
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("baum", Fehler::Os(5));
    a.dateien.clear();
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "halter_geheim_entfernen", 5)
    );
}

/// OPEN 42 (b), `msiexec /x` without `PURGE`: `lauf\`, `admin\` and the mark go; `halter.json`, the data of the holder,
/// `halter\` and the level stay, the level with the mark [`BEHALTEN`] (alt: without it).
#[test]
fn entfernen_laesst_die_daten_des_halters() {
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.modellwahl();
    let halter = Teil::Halter.pfad(&pd());
    let vorher = a.unter(&halter);
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(a.unter(&halter), vorher);
    assert!(a.dateien.contains_key(&halter_json_pfad(&pd())));
    assert_eq!(
        a.ordner
            .keys()
            .filter(|k| !k.starts_with(&halter))
            .collect::<Vec<_>>(),
        [
            &Teil::Ebene.pfad(&pd()),
            &behalten_pfad(&pd()),
            &stelle_pfad(&pd())
        ]
    );
}

/// OPEN 42 (b), `msiexec /x` with `PURGE=1`: in an own level everything goes, also a `halter.json` an administrator changed,
/// the list of models and the level.
#[test]
fn entfernen_alles_nimmt_auch_die_daten_und_die_ebene() {
    let ebene = Teil::Ebene.pfad(&pd());
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    a.modellwahl();
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").1 = b"{\"fassung\":1}".to_vec();
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    assert_eq!(
        ohne_filter(&a),
        [
            format!("entfernt {}", ebene.join("admin").display()),
            format!("entfernt {}", ebene.join("protokoll").display()),
            format!("entfernt {}", ebene.join("lauf").display()),
            format!("entfernt {}", halter_json_pfad(&pd()).display()),
            "ereignis 299 3 1 5".to_owned(),
            format!("baum {}", halter_ordner("geheim").display()),
            "ereignis 299 2 2 5".to_owned(),
            format!("baum {}", halter_ordner("protokoll").display()),
            "ereignis 299 2 3 5".to_owned(),
            format!("baum {}", halter_ordner("modellwahl").display()),
            format!("entfernt {}", ebene.join("halter").display()),
            format!("entfernt {}", stelle_json_pfad(&pd()).display()),
            format!("entfernt {}", stelle_einstellungen_pfad(&pd()).display()),
            format!("entfernt {}", stelle_pfad(&pd()).display()),
            format!("entfernt {}", ebene.display()),
        ]
    );
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    // an open run of `--erst` (the mark), and nothing at all
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    assert_eq!(a.protokoll, Vec::<String>::new());
}

/// `--alles` takes the data only in an own level; whatever stays leaves the level, and the run names it (71 `ebene_bleibt`).
#[test]
fn entfernen_alles_nur_in_der_eigenen_ebene() {
    let ebene = Teil::Ebene.pfad(&pd());
    let halter = Teil::Halter.pfad(&pd());
    let bleibt = Ende::mit(71, "ebene_bleibt", 0);
    // a level of another owner or a list that gives others deletion: the data of the holder stay
    for f in [Fehler::Fremd, Fehler::Offen] {
        let mut a = Attrappe::eingerichtet();
        a.halter_lief();
        let vorher = a.unter(&halter);
        a.fehler.insert("ebene", f);
        assert_eq!(ausfuehren(&mut a, ALLES), bleibt, "{f:?}");
        assert_eq!(a.unter(&halter), vorher, "{f:?}");
    }
    // a redirected level ends the run before anything goes
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    a.fehler.insert("ebene", Fehler::Umgelenkt);
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(71, "ebene_entfernen", 0)
    );
    assert_eq!(ohne_filter(&a), Vec::<String>::new());
    // halter.json of another list, an entry of another owner in the chain, the account of the holder missing: the level stays
    let mut a = Attrappe::eingerichtet();
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 = "O:BAD:P(A;;FA;;;BA)".to_owned();
    assert_eq!(ausfuehren(&mut a, ALLES), bleibt);
    assert!(a.dateien.contains_key(&halter_json_pfad(&pd())));
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    a.dateien.insert(
        halter_ordner("protokoll").join("fremd.jsonl"),
        ("O:BAD:AI(A;ID;FA;;;BA)".to_owned(), b"x".to_vec()),
    );
    assert_eq!(ausfuehren(&mut a, ALLES), bleibt);
    assert_eq!(a.unter(&halter_ordner("protokoll")), 4);
    assert_eq!(a.unter(&halter_ordner("geheim")), 0);
    let mut a = Attrappe::eingerichtet();
    a.dienste.remove("wb-halter");
    assert_eq!(ausfuehren(&mut a, ALLES), bleibt);
    assert!(a.ordner.contains_key(&ebene));
    // a redirected folder of the data ends the run with its step
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    a.umgelenkt.push(halter_ordner("protokoll"));
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(71, "halter_protokoll_entfernen", 0)
    );
    // a halter.json that cannot be opened
    let mut a = Attrappe::eingerichtet();
    a.fehler.insert("datei_entfernen", Fehler::Umgelenkt);
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(71, "halter_json_entfernen", 0)
    );
}

// ---- the folders of the persons at `--entfernen --alles` ------------------------------------------------------------------

/// A person with a run folder and a log folder.
const PERSON: &str = "S-1-5-21-1-2-3-1001";

fn lauf_person(sid: &str) -> PathBuf {
    Teil::Lauf.pfad(&pd()).join(sid)
}

fn protokoll_person(sid: &str) -> PathBuf {
    Teil::Protokoll.pfad(&pd()).join(sid)
}

/// The list of a file of the chain in the log folder of `person`, with the owner `besitzer`, as the system writes it.
fn kettendatei(besitzer: &str, person: &str) -> String {
    let dienst = winsys::dienst_sid(winsys::MODELLWEG_DIENST).text();
    format!(
        "O:{besitzer}D:AI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;0x1301bf;;;{person})(A;ID;0x1301bf;;;{dienst})"
    )
}

impl Attrappe {
    /// What `wb laufordner anlegen` makes for `sid`: the run folder and the log folder with their lists; with `dateien` also
    /// the four run files and two files of the chain (one of the person, one of the service of the model route).
    fn person_angelegt(&mut self, sid: &str, dateien: bool) {
        let person = winsys::Sid::aus_text(sid).expect("SID");
        self.ordner
            .insert(lauf_person(sid), Self::wie_system(&lauf_person_sddl(sid)));
        self.ordner.insert(
            protokoll_person(sid),
            Self::wie_system(&winsys::protokoll_sddl(&person)),
        );
        if !dateien {
            return;
        }
        for name in ["lauf.json", "vorgabe.json", "einschluss.json", "kern.json"] {
            self.dateien.insert(
                lauf_person(sid).join(name),
                (Self::wie_system(&lauf_datei_sddl(sid)), b"{}".to_vec()),
            );
        }
        let dienst = winsys::dienst_sid(winsys::MODELLWEG_DIENST).text();
        self.dateien.insert(
            protokoll_person(sid).join("vorgabe-2026-12.jsonl"),
            (kettendatei(sid, sid), b"x".to_vec()),
        );
        self.dateien.insert(
            protokoll_person(sid).join("vorgabe.anker.jsonl"),
            (kettendatei(&dienst, sid), b"x".to_vec()),
        );
    }
}

/// `PURGE=1` after `wb laufordner anlegen` ended before its files: the empty folders of the person go before `protokoll\` and
/// `lauf\`, each with its event, and the level goes. alt: both stayed, and with them the level (71 `ebene_bleibt`).
#[test]
fn alles_nimmt_die_leeren_ordner_der_personen() {
    let ebene = Teil::Ebene.pfad(&pd());
    let mut a = Attrappe::eingerichtet();
    a.person_angelegt(PERSON, false);
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    let schritte = ohne_filter(&a);
    let von = |s: &str| schritte.iter().position(|p| p == s).expect(s);
    let protokoll_baum = format!("baum {}", protokoll_person(PERSON).display());
    let lauf_baum = format!("baum {}", lauf_person(PERSON).display());
    assert_eq!(schritte[von(&protokoll_baum) - 1], "ereignis 299 0 8 5");
    assert_eq!(schritte[von(&lauf_baum) - 1], "ereignis 299 0 7 5");
    assert!(von(&protokoll_baum) < von(&format!("entfernt {}", ebene.join("protokoll").display())));
    assert!(von(&lauf_baum) < von(&format!("entfernt {}", ebene.join("lauf").display())));
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
}

/// `PURGE=1` with the run files and the files of the chain: every entry belongs to the package, so both folders go whole.
#[test]
fn alles_nimmt_die_ordner_der_personen_mit_ihren_dateien() {
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    a.person_angelegt(PERSON, true);
    a.person_angelegt("S-1-12-1-4-5-6-7", true);
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    let e = ereignisse(&a);
    assert_eq!(e.iter().filter(|x| **x == "ereignis 299 2 8 5").count(), 2);
    assert_eq!(e.iter().filter(|x| **x == "ereignis 299 4 7 5").count(), 2);
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
}

/// One change of [`Attrappe::person_angelegt`] that the package cannot prove its own, and the entry that must stay.
type Fremd = Box<dyn Fn(&mut Attrappe) -> PathBuf>;

/// Another person than [`PERSON`].
const ANDERER: &str = "S-1-5-21-1-2-3-1002";

/// The cases of [`fremde_ordner_der_personen_halten_die_ebene`]: another list of the folder or of one entry, a name that is no
/// SID or not the SID of the list, a subfolder, an entry of another owner.
fn fremde_faelle() -> Vec<(&'static str, Fremd)> {
    let anderer = ANDERER;
    vec![
        (
            "liste des laufordners",
            Box::new(|a: &mut Attrappe| {
                let p = lauf_person(PERSON);
                a.ordner
                    .insert(p.clone(), "O:BAD:AI(A;ID;FA;;;BA)".to_owned());
                p
            }),
        ),
        (
            "leser einer laufdatei",
            Box::new(move |a: &mut Attrappe| {
                let p = lauf_person(PERSON).join("lauf.json");
                a.dateien.get_mut(&p).expect("file").0 =
                    Attrappe::wie_system(&lauf_datei_sddl(anderer));
                p
            }),
        ),
        (
            "unterordner im laufordner",
            Box::new(|a: &mut Attrappe| {
                let p = lauf_person(PERSON).join("fremd");
                a.ordner
                    .insert(p.clone(), Attrappe::wie_system(&lauf_person_sddl(PERSON)));
                p
            }),
        ),
        (
            "name ohne sid",
            Box::new(|a: &mut Attrappe| {
                let p = Teil::Lauf.pfad(&pd()).join("fremd");
                a.ordner
                    .insert(p.clone(), Attrappe::wie_system(&lauf_person_sddl(PERSON)));
                p
            }),
        ),
        (
            "name einer anderen sid",
            Box::new(move |a: &mut Attrappe| {
                let p = lauf_person(anderer);
                a.ordner
                    .insert(p.clone(), Attrappe::wie_system(&lauf_person_sddl(PERSON)));
                p
            }),
        ),
        (
            "liste des protokollordners",
            Box::new(|a: &mut Attrappe| {
                let p = protokoll_person(PERSON);
                a.ordner
                    .insert(p.clone(), Attrappe::wie_system(&lauf_person_sddl(PERSON)));
                p
            }),
        ),
        (
            "besitzer einer kettendatei",
            Box::new(move |a: &mut Attrappe| {
                let p = protokoll_person(PERSON).join("vorgabe-2026-12.jsonl");
                a.dateien.get_mut(&p).expect("file").0 = kettendatei(anderer, PERSON);
                p
            }),
        ),
        (
            "geschuetzte liste einer kettendatei",
            Box::new(|a: &mut Attrappe| {
                let p = protokoll_person(PERSON).join("vorgabe.anker.jsonl");
                a.dateien.get_mut(&p).expect("file").0 =
                    kettendatei(PERSON, PERSON).replace("D:AI(", "D:PAI(");
                p
            }),
        ),
    ]
}

/// A folder of a person that the package cannot prove its own stays whole and keeps the level (71 `ebene_bleibt`).
#[test]
fn fremde_ordner_der_personen_halten_die_ebene() {
    let bleibt = Ende::mit(71, "ebene_bleibt", 0);
    for (fall, setzen) in fremde_faelle() {
        let mut a = Attrappe::eingerichtet();
        a.person_angelegt(PERSON, true);
        let p = setzen(&mut a);
        assert_eq!(ausfuehren(&mut a, ALLES), bleibt, "{fall}");
        assert!(
            a.ordner.contains_key(&p) || a.dateien.contains_key(&p),
            "{fall}"
        );
        assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd())), "{fall}");
    }
    // a `lauf\` of another list: nothing below it is looked at
    let mut a = Attrappe::eingerichtet();
    a.person_angelegt(PERSON, true);
    a.ordner.insert(
        Teil::Lauf.pfad(&pd()),
        "O:BAD:PAI(A;OICI;FA;;;BA)".to_owned(),
    );
    assert_eq!(ausfuehren(&mut a, ALLES), bleibt);
    assert_eq!(a.unter(&lauf_person(PERSON)), 5);
    // a redirected folder of a person ends the run with its step
    let mut a = Attrappe::eingerichtet();
    a.person_angelegt(PERSON, true);
    a.umgelenkt.push(lauf_person(PERSON));
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(71, "lauf_person_entfernen", 0)
    );
    // an event that cannot be written: nothing of that folder goes
    let mut a = Attrappe::eingerichtet();
    a.person_angelegt(PERSON, true);
    a.fehler.insert("ereignis", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(70, "protokoll_person_ereignis", 5)
    );
    assert_eq!(a.unter(&protokoll_person(PERSON)), 3);
    assert_eq!(a.unter(&lauf_person(PERSON)), 5);
}

/// Without `--alles` (`msiexec /x` without `PURGE`) the folders of the persons stay with everything in them, as before.
#[test]
fn ohne_alles_bleiben_die_ordner_der_personen() {
    let mut a = Attrappe::eingerichtet();
    a.person_angelegt(PERSON, true);
    let vorher = (
        a.unter(&lauf_person(PERSON)),
        a.unter(&protokoll_person(PERSON)),
    );
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(
        (
            a.unter(&lauf_person(PERSON)),
            a.unter(&protokoll_person(PERSON))
        ),
        vorher
    );
    assert_eq!(vorher, (5, 3));
    assert_eq!(ereignisse(&a), Vec::<&str>::new());
    assert!(a.ordner.contains_key(&Teil::Lauf.pfad(&pd())));
    assert!(a.ordner.contains_key(&Teil::Protokoll.pfad(&pd())));
}

#[test]
fn listen_der_personen_wie_das_paket_sie_setzt() {
    assert_eq!(
        lauf_person_sddl(PERSON),
        format!(
            "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;{PERSON})(A;OIIO;FR;;;{PERSON})"
        )
    );
    assert_eq!(
        lauf_datei_sddl(PERSON),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{PERSON})")
    );
    let dienst = winsys::dienst_sid(winsys::MODELLWEG_DIENST).text();
    for besitzer in [PERSON, dienst.as_str(), "BA", "SY"] {
        assert!(
            protokoll_datei_eigen(&kettendatei(besitzer, PERSON), PERSON),
            "{besitzer}"
        );
    }
    assert!(!protokoll_datei_eigen(&kettendatei("BU", PERSON), PERSON));
    assert!(!protokoll_datei_eigen(
        &kettendatei(PERSON, "S-1-5-21-9"),
        PERSON
    ));
    // a subfolder inherits `OICI` as well
    assert!(!protokoll_datei_eigen(
        &kettendatei(PERSON, PERSON).replace(";ID;", ";OICIID;"),
        PERSON
    ));
    assert!(!protokoll_datei_eigen("kaputt", PERSON));
    assert_eq!(
        person_aus_name(PERSON).as_ref().map(winsys::Sid::text),
        Some(PERSON.to_owned())
    );
    for name in [
        "fremd",
        "S-1-5-32-544",
        "S-1-5-18",
        "S-1-05-21-1",
        "s-1-5-21-1-2-3-1001",
        "",
    ] {
        assert!(person_aus_name(name).is_none(), "{name}");
    }
    assert!(person_aus_name(&winsys::dienst_sid(winsys::MODELLWEG_DIENST).text()).is_none());
}

// ---- the event before the data of the holder go (decision of the orchestrator, 03.12.2026) ---------------------------------

fn ereignisse(a: &Attrappe) -> Vec<&str> {
    a.protokoll
        .iter()
        .filter(|p| p.starts_with("ereignis "))
        .map(String::as_str)
        .collect()
}

#[test]
fn kennung_und_daten_des_ereignisses_vor_dem_loeschen() {
    assert_eq!(LOESCHEN_ID, 299);
    assert_eq!(LOESCHEN_ID, ereignis_id(99));
    assert_eq!(
        HALTER_DATEN.map(daten_nummer),
        [1, 2, 3],
        "geheim, protokoll, modellwahl"
    );
    assert_eq!(daten_nummer("halter"), 0);
    assert_eq!(daten_nummer(""), 0);
    assert_eq!(
        loeschdaten(ROLLBACK, 2, 4097),
        [1, 16, 0, 0, 2, 0, 0, 0, 4, 0, 0, 0]
    );
    assert_eq!(
        loeschdaten(ALLES, 3, 0),
        [0, 0, 0, 0, 3, 0, 0, 0, 5, 0, 0, 0]
    );
    let gross = usize::try_from(u64::from(u32::MAX) + 1).unwrap_or(usize::MAX);
    assert_eq!(loeschdaten(ALLES, 1, gross)[..4], [0xff; 4]);
}

/// The number is that of the check of the whole tree, and the event of a folder comes after its check and before its first
/// entry goes.
#[test]
fn das_ereignis_kommt_mit_der_zahl_vor_dem_ersten_loeschen() {
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    let geheim = halter_ordner("geheim");
    a.ordner.insert(geheim.join("leer"), vom_halter());
    a.verweise.insert(geheim.join("link"), vom_halter());
    let zahl = a.unter(&geheim) - 1;
    assert_eq!(zahl, 5);
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    let erstes = a
        .protokoll
        .iter()
        .position(|p| p.starts_with("baum "))
        .expect("a tree went");
    assert_eq!(a.protokoll[erstes - 1], "ereignis 299 5 1 4");
    assert_eq!(ereignisse(&a), ["ereignis 299 5 1 4", "ereignis 299 2 2 4"]);
    // an empty folder of the data goes as well, with the number 0
    let mut a = Attrappe::eingerichtet();
    a.ordner.insert(
        halter_ordner("modellwahl"),
        Attrappe::wie_system(&halter_daten_sddl(HALTER)),
    );
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    assert_eq!(ereignisse(&a), ["ereignis 299 0 3 5"]);
}

/// An event that cannot be written ends the run before anything of that folder goes; what went before stays gone.
#[test]
fn ohne_ereignis_geht_nichts_von_dem_ordner() {
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.fehler.insert("ereignis", Fehler::Os(1502));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "halter_geheim_ereignis", 1502)
    );
    assert_eq!(a.unter(&halter_ordner("geheim")), 4);
    assert_eq!(a.unter(&halter_ordner("protokoll")), 3);
    assert!(!a.protokoll.iter().any(|p| p.starts_with("baum ")));
    // an error of the second phase names the step of the folder
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    a.fehler.insert("baum_loeschen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(70, "halter_geheim_entfernen", 5)
    );
    assert_eq!(ereignisse(&a), ["ereignis 299 3 1 5"]);
}

/// Without a delete there is no event: a missing folder, one of another owner or list, one with an entry of another owner, a
/// redirected one, an error of the check, and every run without the rollback or `--alles`.
#[test]
fn ohne_loeschen_kein_ereignis() {
    let geheim = halter_ordner("geheim");
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(ereignisse(&a), Vec::<&str>::new());
    let mut a = Attrappe::erst_offen();
    a.halter_lief();
    a.ordner
        .insert(geheim.clone(), "O:BAD:PAI(A;OICI;FA;;;BA)".to_owned());
    a.dateien.insert(
        halter_ordner("protokoll").join("fremd"),
        ("O:BAD:AI(A;ID;FA;;;BA)".to_owned(), b"x".to_vec()),
    );
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(ereignisse(&a), Vec::<&str>::new());
    for (schritt, fehler) in [("baum", Fehler::Os(5)), ("baum", Fehler::Umgelenkt)] {
        let mut a = Attrappe::eingerichtet();
        a.halter_lief();
        a.fehler.insert(schritt, fehler);
        assert_ne!(ausfuehren(&mut a, ALLES), Ende::ok());
        assert_eq!(ereignisse(&a), Vec::<&str>::new(), "{fehler:?}");
    }
    for modus in [ENTFERNEN, EINRICHTEN] {
        let mut a = Attrappe::eingerichtet();
        a.halter_lief();
        a.modellwahl();
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok());
        assert_eq!(ereignisse(&a), Vec::<&str>::new(), "{modus:?}");
    }
}

// ---- the entries of the filter engine at the removal (contract windows-einschluss, point 9) -----------------------------

/// The protocol without the writes of the filter engine: the steps of the folders and files.
fn ohne_filter(a: &Attrappe) -> Vec<String> {
    a.protokoll
        .iter()
        .filter(|p| !p.starts_with("filter "))
        .cloned()
        .collect()
}

/// The writes of the filter engine in the protocol.
fn filterschritte(a: &Attrappe) -> Vec<&str> {
    a.protokoll
        .iter()
        .filter(|p| p.starts_with("filter "))
        .map(String::as_str)
        .collect()
}

const SECHS: [&str; 6] = [
    "filter engine",
    "filter providers",
    "filter sublayers",
    "filter filters",
    "filter connect_v4",
    "filter connect_v6",
];

/// Whether no object of the filter engine holds an entry of the platform service that is not inherited.
fn ohne_eintraege(a: &Attrappe) -> bool {
    Objekt::ALLE
        .iter()
        .all(|o| eigener_eintrag_da(&a.filter[o.wort()], PLATTFORM) == Some(false))
}

#[test]
fn eintrag_entfernen_nimmt_nur_die_eigenen() {
    let mit = eintrag_setzen(FILTER_ROH, PLATTFORM, 0xC).expect("form");
    assert_eq!(eigener_eintrag_da(&mit, PLATTFORM), Some(true));
    assert_eq!(
        eintrag_entfernen(&mit, PLATTFORM).as_deref(),
        Some(FILTER_ROH)
    );
    assert_eq!(eigener_eintrag_da(FILTER_ROH, PLATTFORM), Some(false));
    // every entry of the SID that is not inherited goes, of any type, mask or flag, the SID without regard to case; an
    // inherited one, the flags of the list and every entry of another SID stay in their order
    let viele = format!(
        "D:PAI(D;;0x1;;;{PLATTFORM})(A;;RC;;;BA)(A;CI;0xc;;;s-1-5-80-1-2-3-4-5)(A;;0x2;;;S-1-5-80-9)(A;ID;0x2;;;{PLATTFORM})"
    );
    assert_eq!(eigener_eintrag_da(&viele, PLATTFORM), Some(true));
    let ohne = eintrag_entfernen(&viele, PLATTFORM).expect("form");
    assert_eq!(
        ohne,
        format!("D:PAI(A;;RC;;;BA)(A;;0x2;;;S-1-5-80-9)(A;ID;0x2;;;{PLATTFORM})")
    );
    assert_eq!(eigener_eintrag_da(&ohne, PLATTFORM), Some(false));
    // a SID that only begins like the own one is another SID
    let aehnlich = format!("D:(A;;0xc;;;{PLATTFORM}0)");
    assert_eq!(eigener_eintrag_da(&aehnlich, PLATTFORM), Some(false));
    assert_eq!(
        eintrag_entfernen(&aehnlich, PLATTFORM).as_deref(),
        Some(aehnlich.as_str())
    );
    // the only entry goes: an empty DACL with its flags
    assert_eq!(
        eintrag_entfernen(&format!("D:P(A;;0x2;;;{PLATTFORM})"), PLATTFORM).as_deref(),
        Some("D:P")
    );
    // no DACL, or no form
    assert_eq!(eintrag_entfernen("O:BA", PLATTFORM), None);
    assert_eq!(eintrag_entfernen("D:(A;;", PLATTFORM), None);
    assert_eq!(eigener_eintrag_da("D:(A;;", PLATTFORM), None);
}

#[test]
fn entfernen_nimmt_die_eintraege_der_filter_engine() {
    for modus in [ENTFERNEN, ALLES] {
        let mut a = Attrappe::eingerichtet();
        assert!(!ohne_eintraege(&a));
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok(), "{modus:?}");
        assert!(ohne_eintraege(&a), "{modus:?}");
        // every other entry stays as it stood before the setup
        for o in Objekt::ALLE {
            assert_eq!(a.filter[o.wort()], FILTER_ROH, "{modus:?} {}", o.wort());
        }
        // the entries go first, before any folder
        assert_eq!(&a.protokoll[..6], SECHS, "{modus:?}");
        assert_eq!(filterschritte(&a), SECHS, "{modus:?}");
        // a second run finds no entry and writes nothing to the engine
        a.protokoll.clear();
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok(), "{modus:?}");
        assert_eq!(filterschritte(&a), Vec::<&str>::new(), "{modus:?}");
    }
}

#[test]
fn entfernen_ohne_eintraege_ist_kein_fehler() {
    // nothing set up: no entry, no write, no error
    for modus in [ENTFERNEN, ALLES, ROLLBACK] {
        let mut a = Attrappe::neu();
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok(), "{modus:?}");
        assert_eq!(filterschritte(&a), Vec::<&str>::new(), "{modus:?}");
    }
    // without the account of the platform service its entries cannot be named: they stay, the folders go, and the end names
    // the missing service with 1060 (exit code 0, not silent)
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    a.dienste.remove("wb-plattform");
    let ende = ausfuehren(&mut a, ENTFERNEN);
    assert_eq!(ende, Ende::mit(0, OHNE_DIENST, 1060));
    assert_eq!(filterschritte(&a), Vec::<&str>::new());
    assert!(!ohne_eintraege(&a));
    assert!(a.ordner.is_empty());
}

#[test]
fn ohne_dienst_der_plattform_endet_0_mit_1060_in_zeile_und_ereignis() {
    for modus in [ENTFERNEN, ALLES] {
        let mut a = Attrappe::eingerichtet();
        a.dienste.remove("wb-plattform");
        let ende = ausfuehren(&mut a, modus);
        assert_eq!(ende, Ende::mit(0, "filter_ohne_dienst", 1060), "{modus:?}");
        assert_eq!(ende.code, 0, "{modus:?}");
        assert_eq!(filterschritte(&a), Vec::<&str>::new(), "{modus:?}");
        assert!(!ohne_eintraege(&a), "{modus:?}");
        // the event of the run carries the Win32 code 1060 instead of 0
        assert_eq!(
            ereignisdaten(modus, ende.zahl)[..4],
            1060u32.to_le_bytes(),
            "{modus:?}"
        );
        assert_eq!(ereignis_id(ende.code), 200, "{modus:?}");
    }
    assert_eq!(
        Ende::mit(0, OHNE_DIENST, 1060).zeile(ENTFERNEN).as_deref(),
        Some("wb-plattform --entfernen: 0 plattform.einrichten_filter_ohne_dienst (Fehler 1060)")
    );
    // a rollback under the own mark names it as well; its folders go as before
    let mut a = Attrappe::erst_offen();
    a.dienste.remove("wb-plattform");
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(0, OHNE_DIENST, 1060)
    );
    assert!(a.ordner.is_empty());
    // a rollback without the own mark never asks for the service and stays silent with 0
    let mut a = Attrappe::eingerichtet();
    a.dienste.remove("wb-plattform");
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    // a setup without the service stays 71, as before
    let mut a = Attrappe::neu();
    a.dienste.remove("wb-plattform");
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(71, "dienst_wb-plattform", 1060)
    );
}

#[test]
fn anderer_fehler_der_kontoabfrage_ist_74_und_die_ordner_gehen() {
    for (f, zahl) in [
        (Fehler::Os(KONTO_FEHLT), 1332),
        (Fehler::Os(5), 5),
        (Fehler::Os(1722), 1722),
        (Fehler::System, 0),
        (Fehler::Fehlt, 0),
    ] {
        for modus in [ENTFERNEN, ALLES] {
            let mut a = Attrappe::eingerichtet();
            a.dateien.clear();
            a.fehler.insert("dienst_plattform", f);
            assert_eq!(
                ausfuehren(&mut a, modus),
                Ende::mit(74, "filter_konto", zahl),
                "{f:?} {modus:?}"
            );
            assert_eq!(filterschritte(&a), Vec::<&str>::new(), "{f:?} {modus:?}");
            assert!(a.ordner.is_empty(), "{f:?} {modus:?}");
        }
    }
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("dienst_plattform", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(74, "filter_konto", 5)
    );
    assert!(a.ordner.is_empty());
    assert_eq!(
        Ende::mit(74, "filter_konto", 5).zeile(ENTFERNEN).as_deref(),
        Some("wb-plattform --entfernen: 74 plattform.einrichten_filter_konto (Fehler 5)")
    );
}

#[test]
fn ein_fehler_der_ordner_geht_vor_dem_fehlenden_dienst() {
    let mut a = Attrappe::eingerichtet();
    a.dienste.remove("wb-plattform");
    a.fehler.insert("ebene", Fehler::Os(5));
    let ende = ausfuehren(&mut a, ENTFERNEN);
    assert_ne!(ende.code, 0, "{ende:?}");
    assert_ne!(ende.schritt, OHNE_DIENST);
}

#[test]
fn entfernen_laesst_fremde_eintraege_der_filter_engine() {
    let mut a = Attrappe::eingerichtet();
    let fremd = "(A;;0xc;;;S-1-5-80-9-8-7)";
    let geerbt = format!("(A;ID;0x2;;;{PLATTFORM})");
    let engine = a.filter["engine"].replacen("D:", &format!("D:{fremd}"), 1) + &geerbt;
    a.filter.insert("engine", engine);
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(
        a.filter["engine"],
        format!("D:{fremd}(A;;CCLCSWRPWPDTLOCRRC;;;BA)(A;ID;0x1;;;SY){geerbt}")
    );
    assert!(ohne_eintraege(&a));
}

#[test]
fn fehler_der_filter_engine_ist_74_und_die_ordner_gehen() {
    let fwp = 0x8032_0009_u32;
    for (schritt, f, wort, zahl) in [
        (
            "filter",
            Fehler::Os(fwp.cast_signed()),
            "filter_engine_austragen",
            fwp,
        ),
        (
            "filter_setzen",
            Fehler::Os(5),
            "filter_engine_austragen_setzen",
            5,
        ),
        (
            "filter_setzen",
            Fehler::Form,
            "filter_engine_austragen_setzen",
            0,
        ),
    ] {
        for modus in [ENTFERNEN, ALLES] {
            let mut a = Attrappe::eingerichtet();
            a.dateien.clear();
            a.fehler.insert(schritt, f);
            let ende = ausfuehren(&mut a, modus);
            assert_eq!(ende, Ende::mit(74, wort, zahl), "{schritt} {modus:?}");
            // the folders went regardless
            assert!(a.ordner.is_empty(), "{schritt} {modus:?}");
        }
    }
    // each object is tried, the first error is named
    let mut a = Attrappe::eingerichtet();
    a.filter.insert("engine", "D:(A;;".to_owned());
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(74, "filter_engine_austragen_form", 0)
    );
    assert_eq!(filterschritte(&a), SECHS[1..]);
    assert!(
        Objekt::ALLE[1..]
            .iter()
            .all(|o| eigener_eintrag_da(&a.filter[o.wort()], PLATTFORM) == Some(false))
    );
    // the engine takes the list but shows the old one
    let mut a = Attrappe::eingerichtet();
    a.filter_taub = true;
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(74, "filter_engine_austragen_zurueck", 0)
    );
    assert_eq!(filterschritte(&a), SECHS);
    // line and event of the run: 274 with the Win32 code and the mode
    let ende = Ende::mit(74, "filter_engine_austragen", fwp);
    assert_eq!(
        ende.zeile(ENTFERNEN).as_deref(),
        Some(
            "wb-plattform --entfernen: 74 plattform.einrichten_filter_engine_austragen (Fehler 2150760457)"
        )
    );
    assert_eq!(ereignis_id(ende.code), 274);
    assert_eq!(
        ereignisdaten(ALLES, ende.zahl),
        [0x09, 0x00, 0x32, 0x80, 5, 0, 0, 0]
    );
}

#[test]
fn ein_fehler_der_ordner_geht_dem_der_filter_engine_vor() {
    let mut a = Attrappe::eingerichtet();
    a.umgelenkt.push(Teil::Admin.pfad(&pd()));
    a.fehler.insert("filter_setzen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(71, "admin_entfernen", 0)
    );
    // the entries were tried before the folders
    assert_eq!(filterschritte(&a), SECHS);
    // a folder that ends the run does not keep the entries
    let mut a = Attrappe::eingerichtet();
    a.umgelenkt.push(Teil::Ebene.pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(71, "ebene_entfernen", 0)
    );
    assert!(ohne_eintraege(&a));
    assert_eq!(ohne_filter(&a), Vec::<String>::new());
}

#[test]
fn einrichten_laesst_die_eintraege_der_filter_engine() {
    // an update or a repair runs `--einrichten`, never `--entfernen`: the entries stay exactly
    let mut a = Attrappe::eingerichtet();
    let vorher = a.filter.clone();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(a.filter, vorher);
    assert_eq!(filterschritte(&a), Vec::<&str>::new());
    assert!(
        Objekt::ALLE
            .iter()
            .all(|o| eintrag_genau(&a.filter[o.wort()], PLATTFORM, o.maske()) == Some(true))
    );
}

#[test]
fn rollback_nimmt_die_eintraege_nur_mit_marke() {
    // a run of `--erst` that has not gone through: its entries go with the rest
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(ohne_eintraege(&a));
    assert!(a.ordner.is_empty());
    // also when the rollback keeps the folders (a halter.json of another list)
    let mut a = Attrappe::erst_offen();
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 = "O:BAD:P(A;;FA;;;BA)".to_owned();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(ohne_eintraege(&a));
    assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd())));
    // an error of the engine is 74, and the folders go regardless
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("filter_setzen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(74, "filter_engine_austragen_setzen", 5)
    );
    assert!(a.ordner.is_empty());
    // an installation that went through (no mark) keeps its entries, also without halter.json
    for ohne_json in [false, true] {
        let mut a = Attrappe::eingerichtet();
        if ohne_json {
            a.dateien.clear();
        }
        let vorher = a.filter.clone();
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
        assert_eq!(a.filter, vorher, "{ohne_json}");
        assert_eq!(filterschritte(&a), Vec::<&str>::new(), "{ohne_json}");
    }
    // a level that is not own: nothing, also not the entries
    let mut a = Attrappe::erst_offen();
    a.umgelenkt.push(Teil::Ebene.pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "ebene_entfernen", 0)
    );
    assert!(!ohne_eintraege(&a));
}

// ---- the entries of the capability of the enclosure on the folder of the profiles and its drive root -------------------------

/// `--einrichten` sets the entries of the capability (`C:\`, `C:\Users`) in every form, also again on an upgrade or a repair;
/// `--entfernen` and `--entfernen --alles` take them out; the rollback of a run of `--erst` takes them out under the own mark
/// only. The masks themselves are checked by hand in winsys (`freigabe::tests::rechte_des_vertrags`).
#[test]
fn eintraege_der_faehigkeit_kommen_und_gehen() {
    let a = Attrappe::erst_offen();
    assert!(a.einschluss, "--erst sets them");
    let mut a = Attrappe::eingerichtet();
    assert!(a.einschluss);
    assert_eq!(a.einschluss_gesetzt, 2, "--erst and the commit action");
    // repeatable: an upgrade or a repair runs --einrichten again
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert!(a.einschluss);
    assert_eq!(a.einschluss_gesetzt, 3);
    assert_eq!(a.einschluss_entfernt, 0, "setting never takes them out");
    for modus in [ENTFERNEN, ALLES] {
        let mut a = Attrappe::eingerichtet();
        assert_eq!(ausfuehren(&mut a, modus).code, 0, "{modus:?}");
        assert!(!a.einschluss, "{modus:?}");
        assert_eq!(a.einschluss_entfernt, 1, "{modus:?}");
        // repeatable
        assert_eq!(ausfuehren(&mut a, modus).code, 0, "{modus:?}");
        assert!(!a.einschluss);
    }
    // the rollback of an open run of --erst takes them out; of an installation that went through, never
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, ROLLBACK).code, 0);
    assert!(!a.einschluss);
    let mut a = Attrappe::eingerichtet();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(a.einschluss, "an installation that went through keeps them");
    assert_eq!(a.einschluss_entfernt, 0);
}

/// A failure to set ends --einrichten with its code in the step `einschluss_eintraege`, before the commit action removes the
/// mark (the rollback can still take the run). A failure to remove ends --entfernen with its code after the folders went; an
/// error of the folders takes precedence.
#[test]
fn eintraege_der_faehigkeit_fehler() {
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("einschluss_setzen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "einschluss_eintraege", 5)
    );
    assert!(a.ordner.contains_key(&marke_pfad(&pd())), "the mark stays");
    let mut a = Attrappe::neu();
    a.fehler.insert("einschluss_setzen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(70, "einschluss_eintraege", 5)
    );
    // removing: the folders go, the code names the step
    let mut a = Attrappe::eingerichtet();
    a.fehler.insert("einschluss_entfernen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(70, "einschluss_entfernen", 5)
    );
    assert!(
        !a.ordner.contains_key(&Teil::Lauf.pfad(&pd())),
        "the folders went"
    );
    assert!(a.einschluss, "the stand-in kept them");
    // an error of the folders takes precedence over the entries
    let mut a = Attrappe::eingerichtet();
    a.fehler.insert("einschluss_entfernen", Fehler::Os(5));
    a.fehler.insert("entfernen", Fehler::Os(32));
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(70, "admin_entfernen", 32)
    );
    // the rollback under the own mark: the same order
    let mut a = Attrappe::erst_offen();
    a.fehler.insert("einschluss_entfernen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(70, "einschluss_entfernen", 5)
    );
}

// ---- the own objects of the filter engine at the removal (Schritt N1; contract windows-einschluss, Nachtrag "Netzgrenze je
// AppContainer-SID", point 7) ---------------------------------------------------------------------------------------------

#[test]
fn wfp_guids_sind_rfc4122_v4_und_verschieden() {
    for g in [WFP_PROVIDER, WFP_SUBLAYER] {
        assert_eq!(g.len(), 36, "{g}");
        assert_eq!(g.as_bytes()[14], b'4', "{g}");
        assert!(matches!(g.as_bytes()[19], b'8'..=b'b'), "{g}");
    }
    assert_ne!(WFP_PROVIDER, WFP_SUBLAYER);
}

#[test]
fn wfp_reihenfolge_filter_dann_sublayer_dann_provider() {
    for modus in [ENTFERNEN, ALLES] {
        let mut a = Attrappe::mit_wfp();
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok(), "{modus:?}");
        assert!(!a.wfp_sublayer, "{modus:?}");
        assert!(!a.wfp_provider, "{modus:?}");
        assert!(a.wfp_filter.is_empty(), "{modus:?}");
        let wfp: Vec<&str> = a
            .protokoll
            .iter()
            .filter(|p| p.starts_with("wfp_"))
            .map(String::as_str)
            .collect();
        assert_eq!(
            wfp,
            [
                "wfp_filter f1",
                "wfp_filter f2",
                "wfp_sublayer",
                "wfp_provider"
            ],
            "{modus:?}"
        );
        // a second run finds nothing left and writes nothing more
        a.protokoll.clear();
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok(), "{modus:?}");
        assert!(
            a.protokoll.iter().all(|p| !p.starts_with("wfp_")),
            "{modus:?}"
        );
    }
}

#[test]
fn wfp_fehlender_sublayer_und_provider_ist_erfolg_und_wiederholbar() {
    for modus in [ENTFERNEN, ALLES, ROLLBACK] {
        let mut a = Attrappe::neu();
        assert_eq!(ausfuehren(&mut a, modus), Ende::ok(), "{modus:?}");
        assert!(
            a.protokoll.iter().all(|p| !p.starts_with("wfp_")),
            "{modus:?}"
        );
    }
}

#[test]
fn wfp_fremder_filter_im_eigenen_sublayer_laesst_alles_stehen() {
    let mut a = Attrappe::mit_wfp();
    a.dateien.clear();
    a.wfp_filter.insert("fremd".to_owned(), true);
    let ende = ausfuehren(&mut a, ENTFERNEN);
    assert_eq!(ende, Ende::mit(74, "wfp_filter", 0));
    // the own, deletable filter went; the foreign one, the sublayer and the provider stay
    assert_eq!(
        a.wfp_filter.keys().collect::<Vec<_>>(),
        vec!["fremd"],
        "only the foreign filter is left"
    );
    assert!(a.wfp_sublayer);
    assert!(a.wfp_provider);
    assert!(a.protokoll.contains(&"wfp_filter f1".to_owned()));
    assert!(a.protokoll.contains(&"wfp_filter f2".to_owned()));
    // the folders went regardless of the remnant
    assert!(a.ordner.is_empty());
}

#[test]
fn wfp_fehler_der_engine_ist_74_und_die_ordner_gehen() {
    for (schritt, zahl) in [("wfp_filter", 5), ("wfp_sublayer", 7), ("wfp_provider", 9)] {
        let mut a = Attrappe::mit_wfp();
        a.dateien.clear();
        a.fehler.insert(schritt, Fehler::Os(zahl));
        let ende = ausfuehren(&mut a, ENTFERNEN);
        assert_eq!(
            ende,
            Ende::mit(74, schritt, zahl.cast_unsigned()),
            "{schritt}"
        );
        assert!(a.ordner.is_empty(), "{schritt}");
    }
}

#[test]
fn wfp_ein_fehler_der_ordner_geht_den_eigenen_objekten_vor() {
    let mut a = Attrappe::mit_wfp();
    a.umgelenkt.push(Teil::Admin.pfad(&pd()));
    let ende = ausfuehren(&mut a, ENTFERNEN);
    assert_eq!(ende, Ende::mit(71, "admin_entfernen", 0));
    // the own objects were tried before the folders, and went despite the later folder error
    assert!(!a.wfp_sublayer);
    assert!(!a.wfp_provider);
    assert!(a.wfp_filter.is_empty());
}

#[test]
fn einrichten_laesst_die_eigenen_wfp_objekte_stehen() {
    for modus in [EINRICHTEN, ERST] {
        let mut a = if modus == ERST {
            Attrappe::neu()
        } else {
            Attrappe::mit_wfp()
        };
        let (sublayer, provider, filter) = (a.wfp_sublayer, a.wfp_provider, a.wfp_filter.clone());
        assert_eq!(ausfuehren(&mut a, modus).code, 0, "{modus:?}");
        assert_eq!(a.wfp_sublayer, sublayer, "{modus:?}");
        assert_eq!(a.wfp_provider, provider, "{modus:?}");
        assert_eq!(a.wfp_filter, filter, "{modus:?}");
        assert!(
            a.protokoll.iter().all(|p| !p.starts_with("wfp_")),
            "{modus:?}"
        );
    }
}

#[test]
fn rollback_nimmt_die_eigenen_wfp_objekte_nur_mit_marke() {
    // a run of `--erst` that has not gone through: its own objects go with the rest
    let mut a = Attrappe::erst_offen();
    a.wfp_provider = true;
    a.wfp_sublayer = true;
    a.wfp_filter.insert("f1".to_owned(), false);
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(!a.wfp_sublayer);
    assert!(!a.wfp_provider);
    assert!(a.wfp_filter.is_empty());
    // an installation that went through (no mark) keeps them
    let mut a = Attrappe::mit_wfp();
    let (sublayer, provider, filter) = (a.wfp_sublayer, a.wfp_provider, a.wfp_filter.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.wfp_sublayer, sublayer);
    assert_eq!(a.wfp_provider, provider);
    assert_eq!(a.wfp_filter, filter);
    // an engine error under the mark is 74, and the folders go regardless
    let mut a = Attrappe::erst_offen();
    a.wfp_provider = true;
    a.wfp_sublayer = true;
    a.fehler.insert("wfp_sublayer", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(74, "wfp_sublayer", 5)
    );
    assert!(a.ordner.is_empty());
}

#[test]
fn kombination_der_eintraege_und_der_eigenen_wfp_objekte() {
    // an error of the five entries wins, even over a later error of the own objects
    assert_eq!(
        filter_und_wfp(
            Err(Ende::mit(74, "filter_konto", 5)),
            Err(Ende::mit(74, "wfp_filter", 0))
        ),
        Err(Ende::mit(74, "filter_konto", 5))
    );
    // the entries went (or stayed silently with the hint of a missing service): an error of the own objects then surfaces
    let hinweis = Some(Ende::mit(0, OHNE_DIENST, 1060));
    assert_eq!(
        filter_und_wfp(Ok(hinweis.clone()), Err(Ende::mit(74, "wfp_filter", 0))),
        Err(Ende::mit(74, "wfp_filter", 0))
    );
    assert_eq!(filter_und_wfp(Ok(None), Ok(())), Ok(None));
    assert_eq!(filter_und_wfp(Ok(hinweis.clone()), Ok(())), Ok(hinweis));
}

// ---- the stelle: `stelle\`, `stelle.json` and its settings (contract stelle, 16.4 and 16.5; decision of 05.12.2026) ------------

fn stelle_ordner(name: &str) -> PathBuf {
    stelle_pfad(&pd()).join(name)
}

fn von_der_stelle() -> String {
    format!("O:{STELLE}D:AI(A;ID;FA;;;{STELLE})")
}

impl Attrappe {
    /// What the start of the stelle in its start form makes (16.8, steps 6, 8 and 9): its three own folders with the list of
    /// `winsys::eigen_anlegen`, the key `h1`, the files of the store and a file of the chain.
    fn stelle_lief(&mut self) {
        for (name, _) in STELLE_DATEN {
            self.ordner.insert(
                stelle_ordner(name),
                Self::wie_system(&halter_daten_sddl(STELLE)),
            );
        }
        for d in [
            stelle_ordner("geheim").join("h1"),
            stelle_ordner("personen").join("schluessel.json"),
            stelle_ordner("personen").join("zuordnung.json"),
            stelle_ordner("protokoll").join("stelle-2026-12.jsonl"),
        ] {
            self.dateien.insert(d, (von_der_stelle(), b"x\n".to_vec()));
        }
    }
}

#[test]
fn erst_legt_die_stelle_in_der_startform_an() {
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
    assert_eq!(
        a.ordner[&stelle_pfad(&pd())],
        format!("O:BAD:PAI(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{STELLE})")
    );
    let (sddl, inhalt) = &a.dateien[&stelle_json_pfad(&pd())];
    assert!(sddl_gleich(sddl, &stelle_datei_sddl(STELLE)));
    assert!(sddl_gleich(
        sddl,
        &format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{STELLE})")
    ));
    let json: serde_json::Value = serde_json::from_slice(inhalt).expect("json");
    let ort = |n: &str| format!(r"C:\ProgramData\agent-workbench\stelle\{n}");
    assert_eq!(
        json,
        serde_json::json!({
            "fassung": 1,
            "erlaubt": {"kern": [], "hub": [], "mensch": []},
            "einstellungen": ort("einstellungen.json"),
            "schluessel_h1": ort(r"geheim\h1"),
            "protokoll": ort("protokoll"),
            "personenbezug": ort("personen"),
            "vorgabe": ort("vorgabe.json"),
        })
    );
    assert_eq!(inhalt.as_slice(), stelle_json(&pd()).as_bytes());
    // a trailing separator of %ProgramData% changes nothing
    assert_eq!(
        stelle_json(Path::new(r"C:\ProgramData\")),
        stelle_json(&pd())
    );
    let (sddl, inhalt) = &a.dateien[&stelle_einstellungen_pfad(&pd())];
    assert!(sddl_gleich(sddl, &stelle_datei_sddl(STELLE)));
    assert_eq!(inhalt.as_slice(), STELLE_EINSTELLUNGEN.as_bytes());
    assert_eq!(
        stelle_einstellungen_pfad(&pd()),
        stelle_pfad(&pd()).join("einstellungen.json")
    );
    assert_eq!(
        stelle_pfad(&pd()),
        pd().join("agent-workbench").join("stelle")
    );
}

/// The default form of the settings is a file that the reader of contract 2 takes, as the stelle loads it at step 7.
#[test]
fn die_vorgabeform_der_einstellungen_ist_gueltig() {
    assert!(einstellungen::lesen(STELLE_EINSTELLUNGEN.as_bytes()).is_ok());
    let wert: serde_json::Value = serde_json::from_str(STELLE_EINSTELLUNGEN).expect("json");
    assert_eq!(wert["kunden"], serde_json::json!([]));
    assert_eq!(
        wert["kundendaten_an_cloud"],
        serde_json::json!({"vorgabe": "nie", "freigaben": []})
    );
}

/// Nothing of the stelle that exists is overwritten: a configured `stelle.json` and changed settings stay at every run; a run
/// without `--erst` makes what is missing (an update from a version without the stelle).
#[test]
fn die_stelle_wird_nur_angelegt_was_fehlt() {
    let mut a = Attrappe::eingerichtet();
    let json = stelle_json_pfad(&pd());
    let einst = stelle_einstellungen_pfad(&pd());
    a.dateien.get_mut(&json).expect("file").1 = b"{\"fassung\":1,\"erlaubt\":{}}".to_vec();
    a.dateien.get_mut(&einst).expect("file").1 = b"{}".to_vec();
    let vorher = a.dateien.clone();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(a.dateien, vorher);
    assert!(
        !a.protokoll
            .iter()
            .any(|p| p.starts_with("datei ") || p.starts_with("anlegen ")),
        "{:?}",
        a.protokoll
    );
    // an update from a version without the stelle: the folder and both files are made, nothing else
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&stelle_pfad(&pd()));
    a.dateien.retain(|k, _| !k.starts_with(stelle_pfad(&pd())));
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(
        a.protokoll[..3],
        [
            format!("anlegen {}", stelle_pfad(&pd()).display()),
            format!("datei {}", json.display()),
            format!("datei {}", einst.display()),
        ]
    );
    // only one file missing: only that one is made
    let mut a = Attrappe::eingerichtet();
    a.dateien.remove(&einst);
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert_eq!(a.protokoll[0], format!("datei {}", einst.display()));
}

/// The folder and the files of the stelle fail closed as those of the holder.
#[test]
fn die_stelle_scheitert_geschlossen() {
    // an existing `stelle\` of another list: 71 without `--erst`, nothing changed and no frame set
    let mut a = Attrappe::eingerichtet();
    let p = stelle_pfad(&pd());
    let falsch = a.ordner[&p].replace("FA;;;BA", "FA;;;BU");
    a.ordner.insert(p.clone(), falsch.clone());
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(71, "stelle_liste", 0)
    );
    assert_eq!(a.ordner[&p], falsch);
    assert_eq!(a.protokoll, Vec::<String>::new());
    // a redirected `stelle\`: 71 with its step
    let mut a = Attrappe::eingerichtet();
    a.umgelenkt.push(p.clone());
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "stelle", 0));
    // made with another list read back: 70
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.dateien.retain(|k, _| !k.starts_with(&p));
    a.ordner_anders = Some("O:BAD:P(A;;FA;;;SY)");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "stelle_liste", 0)
    );
    // the creation fails: 70 with its code
    let mut a = Attrappe::eingerichtet();
    a.ordner.remove(&p);
    a.dateien.retain(|k, _| !k.starts_with(&p));
    a.fehler.insert("anlegen", Fehler::Os(5));
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "stelle_anlegen", 5)
    );
    // a file made with another list: 70 with the word of the file
    let mut a = Attrappe::eingerichtet();
    a.dateien.retain(|k, _| !k.starts_with(&p));
    a.datei_anders = Some("O:BAD:P(A;;FA;;;BA)");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "stelle_json_liste", 0)
    );
    let mut a = Attrappe::eingerichtet();
    a.dateien.remove(&stelle_einstellungen_pfad(&pd()));
    a.datei_anders = Some("O:BAD:P(A;;FA;;;BA)");
    assert_eq!(
        ausfuehren(&mut a, EINRICHTEN),
        Ende::mit(70, "stelle_einstellungen_liste", 0)
    );
    // an existing file that gives the stelle more than reading
    let mut a = Attrappe::eingerichtet();
    a.dateien.get_mut(&stelle_json_pfad(&pd())).expect("file").0 =
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;{STELLE})");
    assert_eq!(ausfuehren(&mut a, EINRICHTEN).schritt, "stelle_json");
    // an existing file of another list that gives the stelle only reading stays and passes
    let mut a = Attrappe::eingerichtet();
    a.dateien
        .get_mut(&stelle_einstellungen_pfad(&pd()))
        .expect("file")
        .0 = format!("O:BAD:P(A;;FA;;;SY)(A;;FR;;;{STELLE})");
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
}

/// The rollback of a first installation after the stelle ran in its start form: its files, its three folders (events 4, 5 and 6
/// with the mode 4) and `stelle\` go, then the mark and the level.
#[test]
fn rollback_nimmt_die_daten_einer_stelle_die_schon_lief() {
    let mut a = Attrappe::erst_offen();
    a.stelle_lief();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    let p = ohne_filter(&a);
    let erste = format!("entfernt {}", stelle_json_pfad(&pd()).display());
    let ab = p.iter().position(|z| *z == erste).expect("stelle.json");
    assert_eq!(
        p[ab..],
        [
            erste.clone(),
            format!("entfernt {}", stelle_einstellungen_pfad(&pd()).display()),
            "ereignis 299 1 4 4".to_owned(),
            format!("baum {}", stelle_ordner("protokoll").display()),
            "ereignis 299 2 5 4".to_owned(),
            format!("baum {}", stelle_ordner("personen").display()),
            "ereignis 299 1 6 4".to_owned(),
            format!("baum {}", stelle_ordner("geheim").display()),
            format!("entfernt {}", stelle_pfad(&pd()).display()),
            format!("entfernt {}", marke_pfad(&pd()).display()),
            format!("entfernt {}", Teil::Ebene.pfad(&pd()).display()),
        ]
    );
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    assert_eq!(ausfuehren(&mut a, ERST), Ende::ok());
}

/// The rollback keeps what is not of this run: a `stelle.json` that is no longer the start form or settings that are no longer
/// the default form keep `stelle\` whole, and so the mark and the level; a folder of another owner stays; without the mark,
/// or without the account of the stelle, nothing of it goes.
#[test]
fn rollback_behaelt_was_nicht_von_der_stelle_dieses_laufs_ist() {
    for datei in [stelle_json_pfad(&pd()), stelle_einstellungen_pfad(&pd())] {
        let mut a = Attrappe::erst_offen();
        a.stelle_lief();
        a.dateien.get_mut(&datei).expect("file").1 = b"{}".to_vec();
        let vorher = a.unter(&stelle_pfad(&pd()));
        assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
        // `stelle.json` in the start form goes before changed settings are found; everything else of the stelle stays
        let weniger = usize::from(datei == stelle_einstellungen_pfad(&pd()));
        assert_eq!(
            a.unter(&stelle_pfad(&pd())),
            vorher - weniger,
            "{}",
            datei.display()
        );
        assert!(a.ordner.contains_key(&marke_pfad(&pd())));
        // the folders of the level go as usual
        assert!(!a.ordner.contains_key(&Teil::Lauf.pfad(&pd())));
    }
    // a folder of the data of another owner stays; the others go
    let mut a = Attrappe::erst_offen();
    a.stelle_lief();
    a.ordner.insert(
        stelle_ordner("geheim"),
        format!("O:{PLATTFORM}D:PAI(A;OICI;FA;;;{STELLE})"),
    );
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.unter(&stelle_ordner("geheim")), 2);
    assert_eq!(a.unter(&stelle_ordner("personen")), 0);
    assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd())));
    // `stelle\` of another list: its data stay
    let mut a = Attrappe::erst_offen();
    a.stelle_lief();
    a.ordner
        .insert(stelle_pfad(&pd()), "O:BAD:PAI(A;;FA;;;BA)".to_owned());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.unter(&stelle_ordner("protokoll")), 2);
    // without the account of the stelle: nothing of it
    let mut a = Attrappe::erst_offen();
    a.stelle_lief();
    a.dienste.remove("wb-stelle");
    let vorher = a.unter(&stelle_pfad(&pd()));
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.unter(&stelle_pfad(&pd())), vorher);
    // an installation that went through: no mark, nothing
    let mut a = Attrappe::eingerichtet();
    a.stelle_lief();
    let (ordner, dateien) = (a.ordner.clone(), a.dateien.clone());
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!((a.ordner, a.dateien), (ordner, dateien));
    // a redirected folder of the data ends the run with its step
    let mut a = Attrappe::erst_offen();
    a.stelle_lief();
    a.umgelenkt.push(stelle_ordner("personen"));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "stelle_personen_entfernen", 0)
    );
    // `stelle\` that cannot be read ends the run
    let mut a = Attrappe::erst_offen();
    a.stelle_lief();
    a.umgelenkt.push(stelle_pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ROLLBACK),
        Ende::mit(71, "stelle_entfernen", 0)
    );
}

/// Plain `--entfernen` keeps everything of the stelle; `--alles` takes it in an own level, also a configured `stelle.json`, with
/// the mode 5 in the events.
#[test]
fn entfernen_und_alles_bei_der_stelle() {
    let mut a = Attrappe::eingerichtet();
    a.stelle_lief();
    let vorher = a.unter(&stelle_pfad(&pd()));
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(a.unter(&stelle_pfad(&pd())), vorher);
    assert!(a.ordner.contains_key(&Teil::Ebene.pfad(&pd())));
    let mut a = Attrappe::eingerichtet();
    a.stelle_lief();
    a.dateien.get_mut(&stelle_json_pfad(&pd())).expect("file").1 = b"{}".to_vec();
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    assert_eq!(
        ereignisse(&a),
        [
            "ereignis 299 1 4 5",
            "ereignis 299 2 5 5",
            "ereignis 299 1 6 5"
        ]
    );
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    // a file of the stelle of another list keeps `stelle\` and the level
    let mut a = Attrappe::eingerichtet();
    a.dateien.get_mut(&stelle_json_pfad(&pd())).expect("file").0 = "O:BAD:P(A;;FA;;;BA)".to_owned();
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::mit(71, "ebene_bleibt", 0));
    assert!(a.dateien.contains_key(&stelle_json_pfad(&pd())));
    // without the account of the stelle: its folder stays, and so the level
    let mut a = Attrappe::eingerichtet();
    a.dienste.remove("wb-stelle");
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::mit(71, "ebene_bleibt", 0));
    assert!(a.ordner.contains_key(&stelle_pfad(&pd())));
}

#[test]
fn nummern_der_daten_der_stelle() {
    assert_eq!(
        STELLE_DATEN,
        [("protokoll", 4), ("personen", 5), ("geheim", 6)]
    );
    // no number of the stelle is one of the holder
    for (_, n) in STELLE_DATEN {
        assert!(!HALTER_DATEN.map(daten_nummer).contains(&n));
    }
}

// ---- a first installation over a kept own level (decision of the orchestrator, 18.12.2026) ---------------------------------

/// The folders and the files of the stand-in with their lists (and the content of each file).
type Abbild = (
    BTreeMap<PathBuf, String>,
    BTreeMap<PathBuf, (String, Vec<u8>)>,
);

impl Attrappe {
    /// A used installation removed by `msiexec /x` without `PURGE`: the holder and the stelle ran, a configured `halter.json`,
    /// then `--entfernen`, which leaves the data and the mark of a kept level.
    fn behalten() -> Self {
        let mut a = Self::eingerichtet();
        a.halter_lief();
        a.modellwahl();
        a.stelle_lief();
        a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").1 =
            b"{\"fassung\":1,\"konten\":{\"a\":{}}}".to_vec();
        assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
        assert!(a.ordner.contains_key(&behalten_pfad(&pd())));
        a.protokoll.clear();
        a
    }

    /// Every folder and file with its list and content, to compare a state before and after a run.
    fn stand(&self) -> Abbild {
        (self.ordner.clone(), self.dateien.clone())
    }
}

#[test]
fn entfernen_setzt_die_marke_einer_behaltenen_ebene() {
    let mut a = Attrappe::eingerichtet();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    // the level stays with `halter\` and `stelle\`; the mark is made with its list at the creation, as the last step
    assert_eq!(
        a.ordner.get(&behalten_pfad(&pd())).map(String::as_str),
        Some(Attrappe::wie_system(MARKE_SDDL).as_str())
    );
    assert_eq!(
        ohne_filter(&a).last().map(String::as_str),
        Some(format!("anlegen {}", behalten_pfad(&pd()).display()).as_str())
    );
    // a second run keeps the mark and makes nothing
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(ohne_filter(&a), Vec::<String>::new());
    assert!(a.ordner.contains_key(&behalten_pfad(&pd())));
    // a level that goes whole gets none
    let mut a = Attrappe::eingerichtet();
    a.dateien.clear();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(a.ordner.is_empty());
    // `--alles` in an own level: everything goes, the mark of an earlier removal as well
    let mut a = Attrappe::behalten();
    assert_eq!(ausfuehren(&mut a, ALLES), Ende::ok());
    assert!(a.ordner.is_empty() && a.dateien.is_empty());
    // a level that is not own gets no mark
    for f in [Fehler::Fremd, Fehler::Offen] {
        let mut a = Attrappe::eingerichtet();
        a.fehler.insert("ebene", f);
        assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok(), "{f:?}");
        assert!(!a.ordner.contains_key(&behalten_pfad(&pd())), "{f:?}");
    }
    let mut a = Attrappe::eingerichtet();
    a.ordner.insert(
        Teil::Ebene.pfad(&pd()),
        "O:SYD:P(A;OICI;FA;;;SY)".to_owned(),
    );
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert!(!a.ordner.contains_key(&behalten_pfad(&pd())));
}

#[test]
fn entfernen_mit_fremder_marke_endet_mit_71() {
    // a folder of that name with another list: the removal names it and makes nothing of its own
    let mut a = Attrappe::eingerichtet();
    a.ordner
        .insert(behalten_pfad(&pd()), "O:BAD:P(A;;FA;;;BU)".to_owned());
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(71, "behalten_liste", 0)
    );
    // a mark the system writes with another list: 70
    let mut a = Attrappe::eingerichtet();
    a.ordner_anders = Some("O:BAD:P(A;;FA;;;BU)");
    assert_eq!(
        ausfuehren(&mut a, ENTFERNEN),
        Ende::mit(70, "behalten_liste", 0)
    );
    // a junction at its place: never followed, 71
    let mut a = Attrappe::eingerichtet();
    a.umgelenkt.push(behalten_pfad(&pd()));
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::mit(71, "behalten", 0));
    // with `--alles` the removal of the mark meets it first
    let mut a = Attrappe::eingerichtet();
    a.umgelenkt.push(behalten_pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ALLES),
        Ende::mit(71, "behalten_entfernen", 0)
    );
}

#[test]
fn erst_uebernimmt_eine_behaltene_eigene_ebene() {
    let mut a = Attrappe::behalten();
    let (ordner_vorher, dateien_vorher) = a.stand();
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(0, "ebene_uebernommen", 183)
    );
    assert_eq!(
        Ende::mit(0, "ebene_uebernommen", 183)
            .zeile(ERST)
            .as_deref(),
        Some(
            "wb-plattform --einrichten --erst: 0 plattform.einrichten_ebene_uebernommen (Fehler 183)"
        )
    );
    // nothing that existed changed: every folder and file of before with its list and content, the data of the holder and of
    // the stelle among them
    for (p, sddl) in &ordner_vorher {
        assert_eq!(a.ordner.get(p), Some(sddl), "{}", p.display());
    }
    assert_eq!(a.dateien, dateien_vorher);
    // the folders the removal took are made again, with their lists; no mark of `--erst`, the mark of the kept level stays
    let neu: Vec<&PathBuf> = a
        .ordner
        .keys()
        .filter(|k| !ordner_vorher.contains_key(*k))
        .collect();
    assert_eq!(
        neu,
        [
            &Teil::Admin.pfad(&pd()),
            &Teil::Lauf.pfad(&pd()),
            &Teil::Protokoll.pfad(&pd()),
        ]
    );
    for t in [Teil::Lauf, Teil::Protokoll, Teil::Admin] {
        assert!(
            sddl_gleich(&a.ordner[&t.pfad(&pd())], &t.sddl(HALTER, MODELLWEG)),
            "{t:?}"
        );
    }
    assert!(!a.ordner.contains_key(&marke_pfad(&pd())));
    assert!(a.ordner.contains_key(&behalten_pfad(&pd())));
    // nothing was removed; the frame of every service and the entries are set
    assert!(
        a.protokoll.iter().all(|p| !p.starts_with("entfernt")),
        "{:?}",
        a.protokoll
    );
    assert_eq!(a.rahmen.len(), DIENSTE.len());
    assert!(a.einschluss);
    // the commit action removes the mark of the kept level; the installation is then as any other
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert!(!a.ordner.contains_key(&behalten_pfad(&pd())));
    assert_eq!(
        ohne_filter(&a)
            .iter()
            .filter(|p| p.starts_with("entfernt"))
            .collect::<Vec<_>>(),
        [&format!("entfernt {}", behalten_pfad(&pd()).display())]
    );
    assert_eq!(a.dateien, dateien_vorher);
    // a second commit finds nothing more to do
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    assert!(
        a.protokoll
            .iter()
            .all(|p| !p.starts_with("entfernt") && !p.starts_with("anlegen"))
    );
}

#[test]
fn erst_hebt_in_der_behaltenen_ebene_die_alte_leserliste_an() {
    // a level kept by a version before the second reader: `halter\` and `halter.json` of the former list are raised, each with
    // its mark for the rollback, as at an update
    let mut a = Attrappe::behalten();
    a.ordner
        .insert(Teil::Halter.pfad(&pd()), ALTE_ORDNER_LISTE.to_owned());
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 = ALTE_JSON_LISTE.to_owned();
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(0, "ebene_uebernommen", 183)
    );
    assert!(sddl_gleich(
        &a.ordner[&Teil::Halter.pfad(&pd())],
        &halter_ordner_sddl(HALTER, MODELLWEG)
    ));
    assert!(sddl_gleich(
        &a.dateien[&halter_json_pfad(&pd())].0,
        &halter_json_sddl(HALTER, MODELLWEG)
    ));
    for t in Leserteil::ALLE {
        assert!(a.ordner.contains_key(&t.marke(&pd())), "{t:?}");
    }
    // a failed installation: the rollback lowers both back and keeps the level with its data and its mark
    let mut b = Attrappe::behalten();
    b.ordner
        .insert(Teil::Halter.pfad(&pd()), ALTE_ORDNER_LISTE.to_owned());
    b.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 = ALTE_JSON_LISTE.to_owned();
    let daten = b.unter(&Teil::Halter.pfad(&pd()));
    assert_eq!(ausfuehren(&mut b, ERST).code, 0);
    assert_eq!(
        ausfuehren(&mut b, ROLLBACK),
        Ende::mit(0, "leser_zurueck", 3)
    );
    assert!(sddl_gleich(
        &b.ordner[&Teil::Halter.pfad(&pd())],
        ALTE_ORDNER_LISTE
    ));
    assert!(sddl_gleich(
        &b.dateien[&halter_json_pfad(&pd())].0,
        ALTE_JSON_LISTE
    ));
    assert_eq!(b.unter(&Teil::Halter.pfad(&pd())), daten);
    assert!(b.ordner.contains_key(&behalten_pfad(&pd())));
    // the commit removes the marks of the readers and of the kept level
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
    for t in Leserteil::ALLE {
        assert!(!a.ordner.contains_key(&t.marke(&pd())), "{t:?}");
    }
    assert!(!a.ordner.contains_key(&behalten_pfad(&pd())));
}

#[test]
fn rollback_einer_uebernahme_laesst_die_ebene_fuer_die_naechste() {
    // the installation fails after `--erst` over a kept level: the rollback takes nothing of the data, and the mark stays, so
    // that the next first installation takes the level over again
    let mut a = Attrappe::behalten();
    let halter = Teil::Halter.pfad(&pd());
    let daten_halter = a.unter(&halter);
    let daten_stelle = a.unter(&stelle_pfad(&pd()));
    let json = a.dateien[&halter_json_pfad(&pd())].clone();
    assert_eq!(ausfuehren(&mut a, ERST).code, 0);
    a.protokoll.clear();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert!(
        a.protokoll.iter().all(|p| !p.starts_with("entfernt")),
        "{:?}",
        a.protokoll
    );
    assert_eq!(a.unter(&halter), daten_halter);
    assert_eq!(a.unter(&stelle_pfad(&pd())), daten_stelle);
    assert_eq!(a.dateien[&halter_json_pfad(&pd())], json);
    assert!(a.ordner.contains_key(&behalten_pfad(&pd())));
    // the folders made by the failed run are own and empty: the next run takes them as they are
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(0, "ebene_uebernommen", 183)
    );
}

/// `--erst` over an existing level that is not a kept own one: 71 with its step, and nothing made, written or removed.
fn fremd(a: &mut Attrappe, schritt: &str, zahl: u32) {
    let vorher = a.stand();
    let rahmen = a.rahmen.clone();
    assert_eq!(
        ausfuehren(a, ERST),
        Ende::mit(71, schritt, zahl),
        "{schritt}"
    );
    assert_eq!(a.protokoll, Vec::<String>::new(), "{schritt}");
    assert_eq!(a.stand(), vorher, "{schritt}");
    assert_eq!(a.rahmen, rahmen, "{schritt}");
}

#[test]
fn erst_ueber_fremder_ebene_ist_71_vor_jedem_schritt() {
    // no mark: an installation that went through, never removed (alt: 73 ebene_anlegen)
    fremd(&mut Attrappe::eingerichtet(), "behalten", 0);
    // the mark missing after a removal (a version before the mark, or deleted by hand)
    let mut a = Attrappe::behalten();
    a.ordner.remove(&behalten_pfad(&pd()));
    fremd(&mut a, "behalten", 0);
    // the wrong owner of the level: as the system part refuses it, and as a list of another owner
    let mut a = Attrappe::behalten();
    a.fehler.insert("ebene", Fehler::Fremd);
    fremd(&mut a, "ebene", 0);
    let mut a = Attrappe::behalten();
    a.ordner.insert(
        Teil::Ebene.pfad(&pd()),
        EBENE_SDDL.replace("O:BA", &format!("O:{STELLE}")),
    );
    fremd(&mut a, "ebene_liste", 0);
    // a list of the level that gives others more, or one entry more
    let mut a = Attrappe::behalten();
    a.fehler.insert("ebene", Fehler::Offen);
    fremd(&mut a, "ebene", 0);
    let mut a = Attrappe::behalten();
    a.ordner.insert(
        Teil::Ebene.pfad(&pd()),
        format!("{EBENE_SDDL}(A;OICI;0x1301bf;;;AU)"),
    );
    fremd(&mut a, "ebene_liste", 0);
    // a junction at the place of the level, or the level on another volume
    let mut a = Attrappe::behalten();
    a.umgelenkt.push(Teil::Ebene.pfad(&pd()));
    fremd(&mut a, "ebene", 0);
    let mut a = Attrappe::behalten();
    a.fehler.insert("ebene", Fehler::Volume);
    fremd(&mut a, "ebene", 0);
    // the mark of another list, of another owner, or a junction at its place
    let mut a = Attrappe::behalten();
    a.ordner.insert(
        behalten_pfad(&pd()),
        "O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;BU)".to_owned(),
    );
    fremd(&mut a, "behalten_liste", 0);
    let mut a = Attrappe::behalten();
    a.ordner.insert(
        behalten_pfad(&pd()),
        MARKE_SDDL.replace("O:BA", &format!("O:{STELLE}")),
    );
    fremd(&mut a, "behalten_liste", 0);
    let mut a = Attrappe::behalten();
    a.ordner.remove(&behalten_pfad(&pd()));
    a.umgelenkt.push(behalten_pfad(&pd()));
    fremd(&mut a, "behalten", 0);
    // the mark of `--erst` beside it: its rollback would take the data of the holder
    let mut a = Attrappe::behalten();
    a.ordner.insert(marke_pfad(&pd()), MARKE_SDDL.to_owned());
    fremd(&mut a, "marke", 0);
}

#[test]
fn erst_ueber_ebene_mit_abweichendem_ort_ist_71_vor_jedem_schritt() {
    // a folder of the contract of another list, checked before `lauf\` and the others are made
    for (pfad, schritt) in [
        (Teil::Halter.pfad(&pd()), "halter_liste"),
        (stelle_pfad(&pd()), "stelle_liste"),
    ] {
        let mut a = Attrappe::behalten();
        a.ordner.insert(
            pfad.clone(),
            "O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FA;;;BU)".to_owned(),
        );
        fremd(&mut a, schritt, 0);
        // the same folder as a junction
        let mut a = Attrappe::behalten();
        a.umgelenkt.push(pfad);
        fremd(&mut a, schritt.trim_end_matches("_liste"), 0);
    }
    // a folder the removal leaves only when it is not own: `lauf\` of another list
    let mut a = Attrappe::behalten();
    a.ordner
        .insert(Teil::Lauf.pfad(&pd()), "O:BAD:P(A;;FA;;;BA)".to_owned());
    fremd(&mut a, "lauf_liste", 0);
    // `halter.json` of another list, a reader with more than reading, or a junction
    let mut a = Attrappe::behalten();
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 =
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{HALTER})(A;;FR;;;{STELLE})");
    fremd(&mut a, "halter_json_liste", 0);
    let mut a = Attrappe::behalten();
    a.dateien.get_mut(&halter_json_pfad(&pd())).expect("file").0 =
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FA;;;{HALTER})");
    fremd(&mut a, "halter_json", 0);
    let mut a = Attrappe::behalten();
    a.umgelenkt.push(halter_json_pfad(&pd()));
    fremd(&mut a, "halter_json", 0);
    // a file of the stelle that gives the stelle more than reading
    let mut a = Attrappe::behalten();
    a.dateien.get_mut(&stelle_json_pfad(&pd())).expect("file").0 =
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FA;;;{STELLE})");
    fremd(&mut a, "stelle_json", 0);
    // a call that fails while the level is checked is 70 with its code, and nothing is made
    let mut a = Attrappe::behalten();
    a.fehler.insert("da", Fehler::Os(5));
    let vorher = a.stand();
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(70, "marke", 5));
    assert_eq!(a.stand(), vorher);
}

#[test]
fn eine_fremde_ebene_bleibt_nach_dem_rollback_wie_sie_war() {
    // the MSI rolls back after the 71 of `--erst`: the rollback finds no mark of `--erst` and takes nothing
    let mut a = Attrappe::eingerichtet();
    a.halter_lief();
    assert_eq!(ausfuehren(&mut a, ERST).code, 71);
    let vorher = a.stand();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.stand(), vorher);
}

//! The cases of the setup on every system: the call, the codes, SDDL, the entries of the filter engine, and both modes over a
//! stand-in of the system that keeps folders, files, services and the five objects of the filter engine in memory.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::*;

const HALTER: &str = "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801";
const PLATTFORM: &str = "S-1-5-80-1-2-3-4-5";

/// The DACL of an object of the filter engine as a fresh system might show it: one explicit and one inherited entry.
const FILTER_ROH: &str = "D:(A;;CCLCSWRPWPDTLOCRRC;;;BA)(A;ID;0x1;;;SY)";

/// A stand-in of the system. `fehler` makes the named step fail with the given error; `protokoll` records the changes.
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
    leer_nicht: Vec<PathBuf>,
    /// The list the system writes instead of the given one at the creation of a folder, or of a file.
    ordner_anders: Option<&'static str>,
    datei_anders: Option<&'static str>,
    fehler: BTreeMap<&'static str, Fehler>,
    protokoll: Vec<String>,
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

    fn datei_lesen(&mut self, pfad: &Path, leser: &str) -> Result<String, Fehler> {
        assert_eq!(leser, HALTER);
        let (sddl, _) = self.dateien.get(pfad).ok_or(Fehler::Fehlt)?;
        // the rule of the holder in short: the file gives the reader no more than reading
        if sddl.contains(&format!("(A;;FA;;;{leser})")) {
            return Err(Fehler::Offen);
        }
        Ok(sddl.clone())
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
            && !self.dateien.keys().any(|k| k.starts_with(pfad));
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
        inhalt: &[u8],
    ) -> Result<Entfernt, Fehler> {
        self.pruefe("datei_entfernen")?;
        let Some((sddl, ist)) = self.dateien.get(pfad) else {
            return Ok(Entfernt::Fehlt);
        };
        if !eigen(sddl) || ist.as_slice() != inhalt {
            return Ok(Entfernt::Fremd);
        }
        self.dateien.remove(pfad);
        self.protokoll.push(format!("entfernt {}", pfad.display()));
        Ok(Entfernt::Ja)
    }
}

fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(OsString::from).collect()
}

const EINRICHTEN: Modus = Modus::Einrichten { erst: false };
const ERST: Modus = Modus::Einrichten { erst: true };
const ENTFERNEN: Modus = Modus::Entfernen { rollback: false };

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
        Aufruf::Einrichtung(Modus::Entfernen { rollback: true })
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
        NICHT_SYSTEM,
        crate::sys::LAUFZEIT_FREMD,
    ];
    assert_eq!(codes, [0, 1, 5, 64, 69, 70, 71, 73, 77, 78]);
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
        ereignisdaten(Modus::Entfernen { rollback: true }, 0x0102_0304),
        [4, 3, 2, 1, 4, 0, 0, 0]
    );
    let nummern: Vec<u32> = [
        EINRICHTEN,
        ERST,
        ENTFERNEN,
        Modus::Entfernen { rollback: true },
    ]
    .iter()
    .map(|m| m.nummer())
    .collect();
    assert_eq!(nummern, [1, 2, 3, 4]);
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
    assert_eq!(
        Teil::Halter.sddl(HALTER),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})")
    );
    assert_eq!(
        halter_json_sddl(HALTER),
        format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;{HALTER})")
    );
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
        assert!(sddl_lesen(&t.sddl(HALTER)).is_some(), "{t:?}");
        assert!(sddl_gleich(&t.sddl(HALTER), &t.sddl(HALTER)), "{t:?}");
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
fn masken_der_fuenf_objekte() {
    let m: Vec<(&str, u32)> = Objekt::ALLE.iter().map(|o| (o.wort(), o.maske())).collect();
    assert_eq!(
        m,
        [
            ("engine", 0xC),
            ("sublayers", 0x21),
            ("filters", 0x21),
            ("connect_v4", 0x2),
            ("connect_v6", 0x2)
        ]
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
    // a service outside the setup keeps the list of the frame, in any order
    assert!(rahmen_gleich("wb-modellweg", &alt));
    assert!(rahmen_gleich("wb-modellweg", &alt_umgekehrt));
    assert!(!rahmen_gleich("wb-modellweg", &gut));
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
    for (dienst, basis) in [("wb-halter", &gut), ("wb-plattform", &p)] {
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
    for dienst in DIENSTE {
        assert!(!rechte_von(dienst).contains(&"SeImpersonatePrivilege"));
    }
    // a service outside the setup, and the list of the frame, are unchanged
    assert_eq!(rechte_von("wb-modellweg"), konfig::RECHTE);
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
            format!("anlegen {}", ebene.join("halter").display()),
            format!("anlegen {}", ebene.join("admin").display()),
            format!(
                "datei {}",
                ebene.join("halter").join("halter.json").display()
            ),
            "rahmen wb-plattform".to_owned(),
            "rahmen wb-halter".to_owned(),
            "filter engine".to_owned(),
            "filter sublayers".to_owned(),
            "filter filters".to_owned(),
            "filter connect_v4".to_owned(),
            "filter connect_v6".to_owned(),
        ]
    );
    let (sddl, inhalt) = &a.dateien[&halter_json_pfad(&pd())];
    assert_eq!(inhalt.as_slice(), HALTER_JSON.as_bytes());
    assert!(sddl_gleich(sddl, &halter_json_sddl(HALTER)));
    assert_eq!(
        a.ordner[&Teil::Halter.pfad(&pd())],
        format!("O:BAD:PAI(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;{HALTER})")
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
            "rahmen wb-plattform",
            "rahmen wb-halter"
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
    // an existing file with another list that the rule of the holder allows stays as well
    a.dateien.get_mut(&p).expect("file").0 = format!("O:SYD:P(A;;FA;;;SY)(A;;FR;;;{HALTER})");
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::ok());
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
    for m in [
        EINRICHTEN,
        ERST,
        ENTFERNEN,
        Modus::Entfernen { rollback: true },
    ] {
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
        assert_eq!(
            e,
            Ende::mit(73, format!("{}_anlegen", t.wort()), 183),
            "{t:?}"
        );
        // nothing after the folder that exists: no file, no frame, no filter
        assert!(
            a.protokoll.iter().all(|p| p.starts_with("anlegen ")),
            "{:?}",
            a.protokoll
        );
        assert!(a.dateien.is_empty() && a.rahmen.is_empty());
    }
    // a junction made before at the place of the level
    let mut a = Attrappe::neu();
    a.umgelenkt.push(Teil::Ebene.pfad(&pd()));
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(73, "ebene_anlegen", 183)
    );
    assert_eq!(a.protokoll, Vec::<String>::new());
}

#[test]
fn ohne_erst_wird_nichts_angelegt_und_nichts_repariert() {
    // no level: 71, nothing made
    let mut a = Attrappe::neu();
    assert_eq!(ausfuehren(&mut a, EINRICHTEN), Ende::mit(71, "ebene", 0));
    assert!(a.protokoll.is_empty() && a.ordner.is_empty());
    // a folder missing: 71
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

#[test]
fn erst_mit_anderer_liste_danach_ist_70() {
    // the system writes another list than the one given at the creation: right after `--erst` that is a value read back
    let mut a = Attrappe::neu();
    a.ordner_anders = Some("O:SYD:P(A;;FA;;;SY)");
    assert_eq!(ausfuehren(&mut a, ERST), Ende::mit(70, "ebene_liste", 0));
    assert!(a.dateien.is_empty() && a.rahmen.is_empty());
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
        a.protokoll,
        [
            format!("entfernt {}", ebene.join("admin").display()),
            format!("entfernt {}", ebene.join("lauf").display()),
            format!("entfernt {}", ebene.join("halter").display()),
            format!("entfernt {}", ebene.display()),
        ]
    );
    assert!(a.ordner.is_empty());
    // with halter.json the folder of the holder and the level stay; the empty folders go
    let mut a = Attrappe::eingerichtet();
    assert_eq!(ausfuehren(&mut a, ENTFERNEN), Ende::ok());
    assert_eq!(a.protokoll.len(), 2);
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
        [&Teil::Ebene.pfad(&pd()), &lauf]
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
        [&Teil::Ebene.pfad(&pd()), &Teil::Halter.pfad(&pd())]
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

const ROLLBACK: Modus = Modus::Entfernen { rollback: true };

/// The rollback of `--erst` (package contract, part B4, OPEN 42): a first installation that failed after `--erst` leaves
/// nothing, also not `halter.json`, so that the next first installation finds no level.
#[test]
fn rollback_nimmt_alles_was_ein_offener_lauf_von_erst_anlegte() {
    let ebene = pd().join("agent-workbench");
    let mut a = Attrappe::erst_offen();
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(
        a.protokoll,
        [
            format!(
                "entfernt {}",
                ebene.join("halter").join("halter.json").display()
            ),
            format!("entfernt {}", ebene.join("admin").display()),
            format!("entfernt {}", ebene.join("lauf").display()),
            format!("entfernt {}", ebene.join("halter").display()),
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
    for nach in 1..=4 {
        let mut a = Attrappe::erst_offen();
        a.dateien.clear();
        let weg: Vec<PathBuf> = [Teil::Admin, Teil::Halter, Teil::Lauf]
            .into_iter()
            .take(4 - nach)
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
    // a first installation that found the level (73): the existing one stays as it is
    let mut a = Attrappe::eingerichtet();
    assert_eq!(
        ausfuehren(&mut a, ERST),
        Ende::mit(73, "ebene_anlegen", 183)
    );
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
    assert_eq!(a.protokoll, Vec::<String>::new());
    // without the account of the holder neither halter.json nor halter\ is own
    let mut a = Attrappe::erst_offen();
    a.dienste.remove("wb-halter");
    assert_eq!(ausfuehren(&mut a, ROLLBACK), Ende::ok());
    assert_eq!(a.protokoll, Vec::<String>::new());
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
    assert_eq!(
        a.ordner.keys().collect::<Vec<_>>(),
        [&Teil::Ebene.pfad(&pd()), &marke_pfad(&pd())]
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
        assert_eq!(a.protokoll.len(), 3, "{f:?}");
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

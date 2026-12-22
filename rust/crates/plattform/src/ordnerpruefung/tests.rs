//! Tests of the pure part of `wb-ordner`, on every system: the call, the paths, SDDL and the three checks of a descriptor, the
//! manifest, SHA-256, and the course of the three modes over a stand-in of the system part.

#![allow(
    clippy::many_single_char_names,
    reason = "the cases compare stand-ins a, b, c side by side"
)]

use super::*;

// ---- the stand-in ---------------------------------------------------------------------------------------------------------

/// The drive as Windows writes its list (owner `SYSTEM`, the authenticated users may make folders and change below, inherit only).
const LAUFWERK: &str = "O:SYG:SYD:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICIIO;SDGXGWGR;;;AU)(A;;LC;;;AU)(A;OICI;0x1200a9;;;BU)";
/// `Program Files` as Windows writes it (owner `TrustedInstaller`).
const PROGRAMME: &str = "O:S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464G:S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464D:PAI(A;;FA;;;S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464)(A;CIIO;GA;;;S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464)(A;;0x1301bf;;;SY)(A;OICIIO;GA;;;SY)(A;;0x1301bf;;;BA)(A;OICIIO;GA;;;BA)(A;;0x1200a9;;;BU)(A;OICIIO;GXGR;;;BU)(A;OICIIO;GA;;;CO)(A;;0x1200a9;;;AC)(A;OICIIO;GXGR;;;AC)";
/// The product folder as the system writes its list back (with `AI`).
const WURZEL: &str = "O:BAG:SYD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)";
/// A folder below it, its entries inherited.
const KIND_ORDNER: &str = "O:BAG:SYD:AI(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)(A;OICIID;0x1200a9;;;OW)(A;OICIID;0x1200a9;;;AC)(A;OICIID;0x1200a9;;;S-1-15-2-2)";
/// A file below it, its entries inherited.
const KIND_DATEI: &str = "O:SYG:SYD:AI(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;OW)(A;ID;0x1200a9;;;AC)(A;ID;0x1200a9;;;S-1-15-2-2)";
/// The lists of the product folder, of a folder and of a file below it before the two entries of the app containers (the
/// installation of an older version).
const ALT_WURZEL: &str =
    "O:BAG:SYD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)";
const ALT_ORDNER: &str = "O:BAG:SYD:AI(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)(A;OICIID;0x1200a9;;;OW)";
const ALT_DATEI: &str =
    "O:SYG:SYD:AI(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;OW)";
/// The SID of a person.
const PERSON: &str = "S-1-5-21-1-2-3-1001";
/// `TrustedInstaller`.
const TI: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

#[derive(Debug, Clone)]
struct Knoten {
    attribute: u32,
    sddl: String,
    daten: Vec<u8>,
    groesse: Option<u64>,
    verweise: u32,
    /// The attributes the listing of the parent shows, when they differ from `attribute`.
    liste_attribute: Option<u32>,
    kinder: BTreeMap<Vec<u16>, Knoten>,
}

fn ordner_knoten(sddl: &str) -> Knoten {
    Knoten {
        attribute: ATTR_ORDNER,
        sddl: sddl.to_owned(),
        daten: Vec::new(),
        groesse: None,
        verweise: 1,
        liste_attribute: None,
        kinder: BTreeMap::new(),
    }
}

fn datei_knoten(daten: &[u8]) -> Knoten {
    Knoten {
        attribute: 0x20,
        sddl: KIND_DATEI.to_owned(),
        daten: daten.to_vec(),
        groesse: None,
        verweise: 1,
        liste_attribute: None,
        kinder: BTreeMap::new(),
    }
}

fn w(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

/// The stand-in: drives with their trees; a handle is the path of names from the drive; `fehler` makes one call on one path
/// fail with a code.
#[derive(Debug, Default)]
struct Attrappe {
    laufwerke: BTreeMap<u8, Knoten>,
    fehler: Vec<(&'static str, String, u32)>,
    /// The descriptor `anlegen` stores instead of the one it is given.
    verfaelschen: Option<String>,
    /// The attributes `anlegen` gives the new folder.
    neu_attribute: Option<u32>,
    angelegt: Vec<String>,
    /// The entries opened as a file ([`System::oeffnen_datei`]).
    als_datei: Vec<String>,
    geloescht: Vec<String>,
    /// The entries removed over their handle ([`System::verwerfen`]).
    verworfen: Vec<String>,
    /// The entries opened to change their descriptor ([`System::oeffnen_setzen`]), with the kind the caller gave.
    zum_setzen: Vec<(String, bool)>,
    /// Every descriptor set ([`System::setzen`]), in the order of the calls: path, text, `wurzel`.
    gesetzt: Vec<(String, String, bool)>,
    /// The descriptor `setzen` stores at one path instead of the one it is given.
    setzen_verfaelschen: Option<(String, String)>,
    /// The reading and setting calls in their order: `lesen`, `hash` and `setzen` with the path.
    folge: Vec<String>,
    /// At the first [`System::setzen`], the data of the file at this path change (a write between two checks).
    beim_setzen: Option<(String, Vec<u8>)>,
    /// At the first [`System::setzen`], this entry appears at this path (a new entry between two checks).
    beim_setzen_neu: Option<(String, Knoten)>,
}

type G = (u8, Vec<Vec<u16>>);

fn text(g: &G) -> String {
    let mut s = format!("{}:", char::from(g.0));
    for n in &g.1 {
        s.push('\\');
        s.push_str(&String::from_utf16_lossy(n));
    }
    s
}

impl Attrappe {
    fn knoten(&self, g: &G) -> &Knoten {
        let mut k = &self.laufwerke[&g.0];
        for n in &g.1 {
            k = &k.kinder[n];
        }
        k
    }

    fn knoten_mut(&mut self, g: &G) -> &mut Knoten {
        let mut k = self.laufwerke.get_mut(&g.0).expect("drive");
        for n in &g.1 {
            k = k.kinder.get_mut(n).expect("entry");
        }
        k
    }

    fn fall(&self, art: &str, g: &G) -> Result<(), u32> {
        let t = text(g);
        match self.fehler.iter().find(|(a, p, _)| *a == art && *p == t) {
            Some((_, _, c)) => Err(*c),
            None => Ok(()),
        }
    }

    /// The node at the path `pfad` (`C:\a\b`).
    fn bei(&mut self, pfad: &str) -> &mut Knoten {
        let mut teile = pfad.split('\\');
        let lw = teile.next().expect("drive").as_bytes()[0];
        let namen: Vec<Vec<u16>> = teile.map(w).collect();
        self.knoten_mut(&(lw, namen))
    }

    fn setzen(&mut self, pfad: &str, knoten: Knoten) {
        let (eltern, name) = pfad.rsplit_once('\\').expect("parent");
        self.bei(eltern).kinder.insert(w(name), knoten);
    }

    fn weg(&mut self, pfad: &str) {
        let (eltern, name) = pfad.rsplit_once('\\').expect("parent");
        self.bei(eltern).kinder.remove(&w(name)).expect("there");
    }
}

impl System for Attrappe {
    type Griff = G;

    fn laufwerk(&mut self, laufwerk: u8) -> Result<G, u32> {
        if self.laufwerke.contains_key(&laufwerk) {
            Ok((laufwerk, Vec::new()))
        } else {
            Err(FEHLT_WEG)
        }
    }

    fn oeffnen(&mut self, ordner: &G, name: &str) -> Result<G, u32> {
        let mut neu = ordner.clone();
        neu.1.push(w(name));
        self.fall("oeffnen", &neu)?;
        if self.knoten(ordner).kinder.contains_key(&w(name)) {
            Ok(neu)
        } else {
            Err(FEHLT_DATEI)
        }
    }

    fn oeffnen_datei(&mut self, ordner: &G, name: &str) -> Result<G, u32> {
        let neu = self.oeffnen(ordner, name)?;
        self.fall("oeffnen_datei", &neu)?;
        self.als_datei.push(text(&neu));
        Ok(neu)
    }

    fn anlegen(&mut self, ordner: &G, name: &str, sddl: &str) -> Result<G, u32> {
        let mut neu = ordner.clone();
        neu.1.push(w(name));
        self.fall("anlegen", &neu)?;
        if self.knoten(ordner).kinder.contains_key(&w(name)) {
            return Err(BESTEHT_ZAHL);
        }
        let mut k = ordner_knoten(self.verfaelschen.as_deref().unwrap_or(sddl));
        if let Some(a) = self.neu_attribute {
            k.attribute = a;
        }
        self.knoten_mut(ordner).kinder.insert(w(name), k);
        self.angelegt.push(text(&neu));
        Ok(neu)
    }

    fn info(&mut self, griff: &G) -> Result<Info, u32> {
        self.fall("info", griff)?;
        let k = self.knoten(griff);
        Ok(Info {
            attribute: k.attribute,
            groesse: k
                .groesse
                .unwrap_or(u64::try_from(k.daten.len()).expect("size")),
            verweise: k.verweise,
        })
    }

    fn eintraege(&mut self, griff: &G) -> Result<Vec<(Vec<u16>, u32)>, u32> {
        self.fall("eintraege", griff)?;
        Ok(self
            .knoten(griff)
            .kinder
            .iter()
            .map(|(n, k)| (n.clone(), k.liste_attribute.unwrap_or(k.attribute)))
            .collect())
    }

    fn sddl(&mut self, griff: &G) -> Result<String, u32> {
        self.fall("sddl", griff)?;
        Ok(self.knoten(griff).sddl.clone())
    }

    fn lesen(&mut self, griff: &G, hoechstens: u64) -> Result<Vec<u8>, u32> {
        self.fall("lesen", griff)?;
        self.folge.push(format!("lesen {}", text(griff)));
        let d = &self.knoten(griff).daten;
        let n = usize::try_from(hoechstens + 1).expect("limit").min(d.len());
        Ok(d[..n].to_vec())
    }

    fn hash(&mut self, griff: &G) -> Result<[u8; 32], u32> {
        self.fall("hash", griff)?;
        self.folge.push(format!("hash {}", text(griff)));
        let mut h = Sha256::default();
        h.dazu(&self.knoten(griff).daten);
        Ok(h.ende())
    }

    fn loeschen(&mut self, ordner: &G, name: &str) -> Result<(), u32> {
        let mut neu = ordner.clone();
        neu.1.push(w(name));
        self.fall("loeschen", &neu)?;
        let k = self.knoten_mut(ordner);
        if !k.kinder.get(&w(name)).expect("there").kinder.is_empty() {
            return Err(145);
        }
        k.kinder.remove(&w(name));
        self.geloescht.push(text(&neu));
        Ok(())
    }
    fn oeffnen_setzen(&mut self, ordner: &G, name: &str, ist_ordner: bool) -> Result<G, u32> {
        let mut neu = ordner.clone();
        neu.1.push(w(name));
        self.fall("oeffnen_setzen", &neu)?;
        if !self.knoten(ordner).kinder.contains_key(&w(name)) {
            return Err(FEHLT_DATEI);
        }
        self.zum_setzen.push((text(&neu), ist_ordner));
        Ok(neu)
    }

    fn setzen(&mut self, griff: &G, sddl: &str, wurzel: bool) -> Result<(), u32> {
        self.fall("setzen", griff)?;
        let pfad = text(griff);
        self.gesetzt.push((pfad.clone(), sddl.to_owned(), wurzel));
        self.folge.push(format!("setzen {pfad}"));
        if let Some((p, d)) = self.beim_setzen.take() {
            self.bei(&p).daten = d;
        }
        if let Some((p, k)) = self.beim_setzen_neu.take() {
            self.setzen(&p, k);
        }
        let neu = match &self.setzen_verfaelschen {
            Some((p, s)) if *p == pfad => s.clone(),
            _ => sddl.to_owned(),
        };
        let k = self.knoten_mut(griff);
        // as the system: with `wurzel` owner, group and DACL from the text, otherwise the DACL only, owner and group stay
        k.sddl = if wurzel {
            neu
        } else {
            let kopf = k.sddl.split("D:").next().unwrap_or("").to_owned();
            kopf + &neu
        };
        Ok(())
    }

    fn verwerfen(&mut self, griff: G) -> Result<(), u32> {
        self.fall("verwerfen", &griff)?;
        let (eltern, name) = {
            let mut e = griff.clone();
            let n = e.1.pop().expect("a name");
            (e, n)
        };
        let k = self.knoten_mut(&eltern);
        if !k.kinder.get(&name).expect("there").kinder.is_empty() {
            return Err(145);
        }
        k.kinder.remove(&name);
        self.verworfen.push(text(&griff));
        Ok(())
    }
}

const PF: &str = "C:\\Program Files";
const AW: &str = "C:\\Program Files\\agent-workbench";

fn hex(d: &[u8]) -> String {
    let mut h = Sha256::default();
    h.dazu(d);
    lesbar(&h.ende())
}

/// The bytes as lower-case hex digits.
fn lesbar(d: &[u8]) -> String {
    use std::fmt::Write as _;
    d.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// A manifest for the files `dateien` (path, data).
fn manifest_text(dateien: &[(&str, &[u8])]) -> String {
    let liste: Vec<String> = dateien
        .iter()
        .map(|(p, d)| {
            format!(
                "{{\"pfad\":\"{p}\",\"groesse\":{},\"sha256\":\"{}\",\"art\":\"daten\"}}",
                d.len(),
                hex(d)
            )
        })
        .collect();
    format!(
        "{{\"fassung\":1,\"paket\":\"werkbank\",\"version\":\"1.0.0\",\"plattform\":\"windows-x64\",\"bau\":\"test\",\"dateien\":[{}]}}",
        liste.join(",")
    )
}

/// `C:\` and `C:\Program Files`, without the product folder.
fn leer() -> Attrappe {
    let mut a = Attrappe::default();
    a.laufwerke.insert(b'C', ordner_knoten(LAUFWERK));
    a.setzen(PF, ordner_knoten(PROGRAMME));
    a
}

/// [`DATEIEN`] with a script below `lib\` in a folder of its own, for the check of `bin\` and `lib\` at `--angleichen`.
const DATEIEN_MIT_LIB: [(&str, &[u8]); 4] = [
    ("bin/wb.exe", b"programm wb"),
    ("bin/wb-plattform.exe", b"programm plattform"),
    ("lib/gate/wb-gate.js", b"skript"),
    ("lizenzen/sbom.cdx.json", b"{}"),
];

const DATEIEN: [(&str, &[u8]); 3] = [
    ("bin/wb.exe", b"programm wb"),
    ("bin/wb-plattform.exe", b"programm plattform"),
    ("lizenzen/sbom.cdx.json", b"{}"),
];

/// The product folder after a good installation of [`DATEIEN`].
fn installiert() -> Attrappe {
    installiert_mit(&DATEIEN)
}

fn installiert_mit(dateien: &[(&str, &[u8])]) -> Attrappe {
    let mut a = leer();
    a.setzen(AW, ordner_knoten(WURZEL));
    for (p, d) in dateien {
        let teile: Vec<&str> = p.split('/').collect();
        let mut pfad = AW.to_owned();
        for t in &teile[..teile.len() - 1] {
            let neu = format!("{pfad}\\{t}");
            if !pfad_da(&mut a, &neu) {
                a.setzen(&neu, ordner_knoten(KIND_ORDNER));
            }
            pfad = neu;
        }
        a.setzen(
            &format!("{pfad}\\{}", teile[teile.len() - 1]),
            datei_knoten(d),
        );
    }
    let m = manifest_text(dateien);
    a.setzen(&format!("{AW}\\manifest.json"), datei_knoten(m.as_bytes()));
    a
}

fn pfad_da(a: &mut Attrappe, pfad: &str) -> bool {
    let (eltern, name) = pfad.rsplit_once('\\').expect("parent");
    a.bei(eltern).kinder.contains_key(&w(name))
}

fn z() -> Ziel {
    ziel("C:\\Program Files\\agent-workbench\\").expect("target")
}

fn fehler(code: u8, schritt: &'static str, zahl: u32, pfad: Option<&str>) -> Fehler {
    Fehler {
        code,
        schritt,
        zahl,
        pfad: pfad.map(str::to_owned),
    }
}

// ---- the call -------------------------------------------------------------------------------------------------------------

#[test]
fn ein_ziel_hat_laufwerk_stufen_und_genau_einen_schraegstrich_am_ende() {
    assert_eq!(
        z(),
        Ziel {
            laufwerk: b'C',
            stufen: vec!["Program Files".to_owned(), "agent-workbench".to_owned()]
        }
    );
    assert_eq!(ziel("d:\\x\\").expect("small drive").laufwerk, b'D');
    for falsch in [
        "C:\\x",
        "C:\\",
        "C:",
        "",
        "C:\\x\\\\",
        "C:\\\\x\\",
        "1:\\x\\",
        "\\\\?\\C:\\x\\",
        "\\\\server\\share\\",
        "C:/x/",
        "C;\\x\\",
        "C:x\\",
        "C:\\.\\",
        "C:\\..\\",
        "C:\\a.\\",
        "C:\\a \\",
        "C:\\a:b\\",
        "C:\\a*\\",
        "C:\\a?\\",
        "C:\\a\"\\",
        "C:\\a<\\",
        "C:\\a>\\",
        "C:\\a|\\",
        "C:\\a/b\\",
        "C:\\a\u{1}\\",
    ] {
        assert_eq!(ziel(falsch), None, "{falsch:?}");
    }
    let lang32 = format!("C:\\{}", "a\\".repeat(32));
    assert_eq!(ziel(&lang32).expect("32 steps").stufen.len(), 32);
    let lang33 = format!("C:\\{}", "a\\".repeat(33));
    assert_eq!(ziel(&lang33), None);
    assert!(stufe_gut("a b.c"));
    assert!(!stufe_gut("\u{1f}a"));
    assert!(stufe_gut(" a"));
}

#[test]
fn der_aufruf_kennt_drei_modi_mit_genau_einem_ordner() {
    let a = |t: &[&str]| aufruf(&t.iter().map(OsString::from).collect::<Vec<_>>());
    assert_eq!(
        a(&["--anlegen", "C:\\x\\"]).map(|(m, _)| m),
        Some(Modus::Anlegen)
    );
    assert_eq!(
        a(&["--pruefen", "C:\\x\\"]).map(|(m, _)| m),
        Some(Modus::Pruefen)
    );
    assert_eq!(
        a(&["--zurueck", "C:\\x\\"]).map(|(m, _)| m),
        Some(Modus::Zurueck)
    );
    assert_eq!(
        a(&["--pruefen", "C:\\x\\"]).map(|(_, z)| z.stufen),
        Some(vec!["x".to_owned()])
    );
    for falsch in [
        &[][..],
        &["--pruefen"],
        &["--pruefen", "C:\\x"],
        &["--pruefen", "C:\\x\\", "y"],
        &["--ordner-pruefen", "C:\\x\\"],
        &["C:\\x\\", "--pruefen"],
    ] {
        assert_eq!(a(falsch), None, "{falsch:?}");
    }
}

#[cfg(unix)]
#[test]
fn ein_argument_ohne_utf8_ist_kein_aufruf() {
    use std::os::unix::ffi::OsStringExt as _;
    let roh = OsString::from_vec(vec![b'C', b':', b'\\', 0xff, b'\\']);
    assert_eq!(aufruf(&[OsString::from("--pruefen"), roh]), None);
    assert_eq!(
        aufruf(&[OsString::from_vec(vec![0xff]), OsString::from("C:\\x\\")]),
        None
    );
}

#[test]
fn das_programm_antwortet_auf_einen_falschen_aufruf_mit_64() {
    let ende = programm([OsString::from("--konsole")].into_iter());
    assert_eq!(format!("{ende:?}"), format!("{:?}", ExitCode::from(AUFRUF)));
}

#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_endet_jeder_modus_mit_69() {
    for m in ["--anlegen", "--pruefen", "--zurueck"] {
        let ende = programm([OsString::from(m), OsString::from("C:\\x\\")].into_iter());
        assert_eq!(
            format!("{ende:?}"),
            format!("{:?}", ExitCode::from(NICHT_WINDOWS)),
            "{m}"
        );
    }
}

#[test]
fn zeile_und_ereignis_nennen_code_ursache_und_zahl() {
    let f = fehler(ORT, "zusatz", 0, Some("bin/x.dll"));
    assert_eq!(
        f.zeile(Modus::Pruefen),
        "wb-ordner --pruefen: 71 ordner.zusatz bin/x.dll (Fehler 0)"
    );
    assert_eq!(
        f.ereignis_text(Modus::Pruefen),
        "wb-ordner --pruefen: 71 ordner.zusatz (Fehler 0)"
    );
    assert_eq!(f.ereignis_id(), 271);
    let g = fehler(BESTEHT, "besteht", 183, Some(""));
    assert_eq!(
        g.zeile(Modus::Anlegen),
        "wb-ordner --anlegen: 73 ordner.besteht . (Fehler 183)"
    );
    assert_eq!(g.ereignis_id(), 273);
    let h = Fehler::system("loeschen", 5);
    assert_eq!(h, fehler(SYSTEMAUFRUF, "loeschen", 5, None));
    assert_eq!(
        h.zeile(Modus::Zurueck),
        "wb-ordner --zurueck: 70 ordner.loeschen (Fehler 5)"
    );
    assert_eq!(
        h.ereignis_text(Modus::Anlegen),
        "wb-ordner --anlegen: 70 ordner.loeschen (Fehler 5)"
    );
    assert_eq!(
        Fehler::ort("liste", "a b"),
        fehler(ORT, "liste", 0, Some("a?b"))
    );
}

#[test]
fn die_anzeige_laesst_nur_einfache_zeichen_und_hoechstens_200() {
    assert_eq!(anzeige("Bin/x_1.dll-2"), "Bin/x_1.dll-2");
    assert_eq!(anzeige("a b\\c:d"), "a?b?c?d");
    assert_eq!(anzeige("a\nb\u{1b}c\u{e9}"), "a?b?c?");
    assert_eq!(anzeige(&"x".repeat(250)).len(), 200);
}

// ---- SDDL -----------------------------------------------------------------------------------------------------------------

#[test]
fn masken_aus_buchstaben_und_zahlen() {
    assert_eq!(maske("FA"), Some(0x001F_01FF));
    assert_eq!(maske("0x1200a9"), Some(0x0012_00A9));
    assert_eq!(maske("0X10"), Some(0x10));
    assert_eq!(
        maske("SDGXGWGR"),
        Some(0x0001_0000 | 0x2000_0000 | 0x4000_0000 | 0x8000_0000)
    );
    assert_eq!(maske("LC"), Some(0x4));
    for falsch in ["", "F", "ZZ", "0xZZ", "0x1_0000_0000", "\u{e9}", "FAX"] {
        assert_eq!(maske(falsch), None, "{falsch:?}");
    }
}

#[test]
fn sids_in_kurzer_form() {
    assert_eq!(sid_kurz("S-1-5-18"), "SY");
    assert_eq!(sid_kurz("s-1-5-32-544"), "BA");
    assert_eq!(sid_kurz("S-1-5-32-545"), "BU");
    assert_eq!(sid_kurz("S-1-3-4"), "OW");
    assert_eq!(sid_kurz("S-1-3-0"), "CO");
    assert_eq!(sid_kurz("S-1-15-2-1"), "AC");
    assert_eq!(sid_kurz("S-1-15-2-2"), "S-1-15-2-2");
    assert_eq!(sid_kurz("ba"), "BA");
    assert_eq!(sid_kurz(PERSON), PERSON);
}

#[test]
fn sddl_wird_gelesen() {
    let sd = sddl_lesen(WURZEL).expect("read");
    assert_eq!(sd.besitzer.as_deref(), Some("BA"));
    assert_eq!(sd.gruppe.as_deref(), Some("SY"));
    assert_eq!(sd.schalter, vec!["AI".to_owned(), "P".to_owned()]);
    assert_eq!(sd.aces.len(), 6);
    assert_eq!(
        sd.aces[3],
        Ace {
            art: "A".to_owned(),
            schalter: vec!["CI".to_owned(), "OI".to_owned()],
            maske: 0x0012_00A9,
            sid: "OW".to_owned()
        }
    );
    let voll =
        sddl_lesen(&format!("O:{PERSON}G:S-1-5-18D:(A;IDOI;FA;;;S-1-5-18)")).expect("full SIDs");
    assert_eq!(voll.besitzer.as_deref(), Some(PERSON));
    assert_eq!(voll.aces[0].sid, "SY");
    assert_eq!(
        voll.aces[0].schalter,
        vec!["ID".to_owned(), "OI".to_owned()]
    );
    let ohne_besitzer = sddl_lesen("D:P(A;;FA;;;SY)S:(AU;SA;FA;;;WD)").expect("SACL ends");
    assert_eq!(ohne_besitzer.besitzer, None);
    assert_eq!(ohne_besitzer.aces.len(), 1);
    assert_eq!(
        sddl_lesen("D:PS:").expect("empty").schalter,
        vec!["P".to_owned()]
    );
    assert_eq!(
        sddl_lesen("D:ARAIP").expect("flags").schalter,
        vec!["AI", "AR", "P"]
    );
    for falsch in [
        "O:BA",
        "O:G:SYD:P",
        "O:BAG:D:P",
        "X:BAD:P",
        "D:PX",
        "D:P(A;;FA;;SY)",
        "D:P(A;;FA;;;;SY)",
        "D:P(;;FA;;;SY)",
        "D:P(A;;FA;;;)",
        "D:P(OA;;FA;00000000-0000-0000-0000-000000000000;;SY)",
        "D:P(OA;;FA;;00000000-0000-0000-0000-000000000000;SY)",
        "D:P(A;;FA;;;SY",
        "D:P(XA;;FA;;;(Member_of {SID(BA)}))",
        "D:P(A;O;FA;;;SY)",
        "D:P(A;\u{e9};FA;;;SY)",
        "D:P(A;;QQ;;;SY)",
        "O",
    ] {
        assert_eq!(sddl_lesen(falsch), None, "{falsch:?}");
    }
}

#[test]
fn die_wurzel_hat_genau_die_liste_des_vertrags() {
    assert_eq!(wurzel_pruefen(ORDNER_RECHTE), Ok(()));
    assert_eq!(wurzel_pruefen(WURZEL), Ok(()));
    // another order and the long forms of the SIDs and of the mask are the same list
    assert_eq!(
        wurzel_pruefen(
            "O:S-1-5-32-544G:S-1-5-18D:P(A;OICI;0x1200a9;;;S-1-15-2-2)(A;CIOI;0x1200a9;;;S-1-3-4)(A;OICI;0x1f01ff;;;S-1-5-32-544)(A;OICI;0x1200a9;;;S-1-15-2-1)(A;OICI;0x1200a9;;;BU)(A;OICI;FA;;;SY)"
        ),
        Ok(())
    );
    for (falsch, grund) in [
        // the owner is exactly the administrators, the group exactly SYSTEM (decision O:BAG:SY), also in long form
        (ORDNER_RECHTE.replace("O:BA", "O:SY"), "besitzer"),
        (ORDNER_RECHTE.replace("O:BA", "O:S-1-5-18"), "besitzer"),
        (ORDNER_RECHTE.replace("G:SY", "G:BA"), "gruppe"),
        (ORDNER_RECHTE.replace("G:SY", "G:S-1-5-32-544"), "gruppe"),
        (
            ORDNER_RECHTE.replace("G:SY", &format!("G:{PERSON}")),
            "gruppe",
        ),
        (ORDNER_RECHTE.replace("G:SY", ""), "gruppe"),
        (ORDNER_RECHTE.replace("O:BA", "O:BU"), "besitzer"),
        (
            ORDNER_RECHTE.replace("O:BA", &format!("O:{PERSON}")),
            "besitzer",
        ),
        (ORDNER_RECHTE.replace("O:BAG:SY", ""), "besitzer"),
        (ORDNER_RECHTE.replace("D:P", "D:"), "liste"),
        (ORDNER_RECHTE.replace("D:P", "D:PAR"), "liste"),
        (ORDNER_RECHTE.replace("(A;OICI;0x1200a9;;;OW)", ""), "liste"),
        (ORDNER_RECHTE.replace("(A;OICI;0x1200a9;;;AC)", ""), "liste"),
        (
            ORDNER_RECHTE.replace("(A;OICI;0x1200a9;;;S-1-15-2-2)", ""),
            "liste",
        ),
        (
            ORDNER_RECHTE.replace("0x1200a9;;;AC", "0x1301bf;;;AC"),
            "liste",
        ),
        (ALT_WURZEL.to_owned(), "liste"),
        (format!("{ORDNER_RECHTE}(A;OICI;0x1200a9;;;AU)"), "liste"),
        (
            ORDNER_RECHTE.replace("0x1200a9;;;BU", "0x1301bf;;;BU"),
            "liste",
        ),
        (
            ORDNER_RECHTE.replace("(A;OICI;FA;;;SY)", "(A;OICIID;FA;;;SY)"),
            "liste",
        ),
        (
            ORDNER_RECHTE.replace("(A;OICI;FA;;;SY)", "(D;OICI;FA;;;SY)"),
            "liste",
        ),
        (
            ORDNER_RECHTE.replace("(A;OICI;FA;;;SY)", "(A;OI;FA;;;SY)"),
            "liste",
        ),
        ("kein sddl".to_owned(), "liste"),
    ] {
        assert_eq!(wurzel_pruefen(&falsch), Err(grund), "{falsch}");
    }
}

/// Decision of the orchestrator, 11.12.2026: the entries of the app containers act on the product folder itself (no `IO`) and are
/// inherited by folders and files; every entry below carries them as inherited ones (`ID`), and none below is protected (`P`).
#[test]
fn die_eintraege_der_app_container_wirken_auf_den_ordner_und_werden_geerbt() {
    let sd = sddl_lesen(ORDNER_RECHTE).expect("read");
    for sid in ["AC", "S-1-15-2-2"] {
        let treffer: Vec<&Ace> = sd.aces.iter().filter(|a| a.sid == sid).collect();
        assert_eq!(
            treffer,
            vec![&Ace {
                art: "A".to_owned(),
                schalter: vec!["CI".to_owned(), "OI".to_owned()],
                maske: 0x0012_00A9,
                sid: sid.to_owned(),
            }],
            "{sid}"
        );
        // only on what lies below (IO) is another list
        let nur_darunter = ORDNER_RECHTE.replace(
            &format!("(A;OICI;0x1200a9;;;{sid})"),
            &format!("(A;OICIIO;0x1200a9;;;{sid})"),
        );
        assert_eq!(wurzel_pruefen(&nur_darunter), Err("liste"), "{sid}");
        // below: inherited, never explicit, never missing
        for (kind, ordner, schalter) in [(KIND_ORDNER, true, "OICI"), (KIND_DATEI, false, "")] {
            let geerbt = format!("(A;{schalter}ID;0x1200a9;;;{sid})");
            assert!(kind.contains(&geerbt), "{kind}");
            let explizit = kind.replace(&geerbt, &format!("(A;{schalter};0x1200a9;;;{sid})"));
            assert_eq!(kind_pruefen(&explizit, ordner), Err("liste"), "{sid}");
            assert_eq!(
                kind_pruefen(&kind.replace(&geerbt, ""), ordner),
                Err("liste"),
                "{sid}"
            );
        }
    }
    // no entry below is protected: the list `--angleichen` sets has no P, and a protected folder below is refused
    for ordner in [true, false] {
        let t = kind_sddl(ordner).expect("text");
        assert!(t.starts_with("D:AI("), "{t}");
    }
    assert_eq!(
        kind_pruefen(&KIND_ORDNER.replace("D:AI", "D:PAI"), true),
        Err("liste")
    );
}

#[test]
fn ein_eintrag_darunter_erbt_nur() {
    assert_eq!(kind_pruefen(KIND_ORDNER, true), Ok(()));
    assert_eq!(kind_pruefen(KIND_DATEI, false), Ok(()));
    assert_eq!(
        kind_pruefen(
            &KIND_DATEI.replace("O:SY", "O:BA").replace("D:AI", "D:"),
            false
        ),
        Ok(())
    );
    for (falsch, ordner, grund) in [
        (KIND_ORDNER.to_owned(), false, "liste"),
        (KIND_DATEI.to_owned(), true, "liste"),
        (KIND_DATEI.replace("D:AI", "D:PAI"), false, "liste"),
        (KIND_DATEI.replace("D:AI", "D:AR"), false, "liste"),
        (
            KIND_DATEI.replace("(A;ID;FA;;;SY)", "(A;;FA;;;SY)"),
            false,
            "liste",
        ),
        (format!("{KIND_DATEI}(A;ID;0x1301bf;;;AU)"), false, "liste"),
        (
            KIND_DATEI.replace("(A;ID;0x1200a9;;;OW)", ""),
            false,
            "liste",
        ),
        (
            KIND_DATEI.replace("(A;ID;0x1200a9;;;AC)", ""),
            false,
            "liste",
        ),
        (
            KIND_DATEI.replace("(A;ID;0x1200a9;;;S-1-15-2-2)", ""),
            false,
            "liste",
        ),
        (ALT_DATEI.to_owned(), false, "liste"),
        (ALT_ORDNER.to_owned(), true, "liste"),
        (
            KIND_DATEI.replace("O:SY", &format!("O:{PERSON}")),
            false,
            "besitzer",
        ),
        (KIND_DATEI.replace("O:SYG:SY", ""), false, "besitzer"),
        ("x".to_owned(), false, "liste"),
    ] {
        assert_eq!(
            kind_pruefen(&falsch, ordner),
            Err(grund),
            "{falsch} {ordner}"
        );
    }
}

#[test]
fn ein_ordner_auf_dem_weg_gibt_niemand_sonst_loeschen_oder_rechte() {
    assert_eq!(eltern_pruefen(LAUFWERK), Ok(()));
    assert_eq!(eltern_pruefen(PROGRAMME), Ok(()));
    for besitzer in ["SY", "BA", TI] {
        assert_eq!(
            eltern_pruefen(&format!("O:{besitzer}D:PAI(A;;FA;;;BA)")),
            Ok(()),
            "{besitzer}"
        );
    }
    for sid in ["SY", "BA", "OW", TI] {
        assert_eq!(
            eltern_pruefen(&format!("O:SYD:(A;;FA;;;{sid})")),
            Ok(()),
            "{sid}"
        );
    }
    assert_eq!(
        eltern_pruefen(&format!("O:{PERSON}D:(A;;FA;;;BA)")),
        Err("eltern_besitzer")
    );
    assert_eq!(eltern_pruefen("O:BUD:(A;;FA;;;BA)"), Err("eltern_besitzer"));
    assert_eq!(eltern_pruefen("D:(A;;FA;;;BA)"), Err("eltern_besitzer"));
    for recht in [
        "0x10000",
        "0x40000",
        "0x80000",
        "0x40",
        "0x10000000",
        "0x1301bf",
        "FA",
        "SD",
        "WD",
        "WO",
        "DT",
        "GA",
    ] {
        assert_eq!(
            eltern_pruefen(&format!("O:SYD:(A;;{recht};;;AU)")),
            Err("eltern_liste"),
            "{recht}"
        );
        assert_eq!(
            eltern_pruefen(&format!("O:SYD:(A;OICIIO;{recht};;;AU)")),
            Ok(()),
            "{recht} inherit only"
        );
        assert_eq!(
            eltern_pruefen(&format!("O:SYD:(D;;{recht};;;AU)")),
            Ok(()),
            "{recht} denied"
        );
        assert_eq!(
            eltern_pruefen(&format!("O:SYD:(XA;;{recht};;;{PERSON})")),
            Err("eltern_liste"),
            "{recht} other type"
        );
    }
    for harmlos in ["0x4", "0x1200a9", "GW", "GR", "GX", "LC"] {
        assert_eq!(
            eltern_pruefen(&format!("O:SYD:(A;;{harmlos};;;AU)")),
            Ok(()),
            "{harmlos}"
        );
    }
    assert_eq!(eltern_pruefen("x"), Err("eltern_liste"));
}

// ---- the manifest ---------------------------------------------------------------------------------------------------------

#[test]
fn pfade_des_manifests() {
    for gut in [
        "bin/wb.exe",
        "a",
        "0-9_x.y",
        "bin/manifest.json",
        "console",
        "comx",
        "lizenzen/a.b.c",
    ] {
        assert!(pfad_gut(gut), "{gut}");
    }
    let p200 = format!("{}/x", "a".repeat(198));
    assert!(pfad_gut(&p200));
    assert!(!pfad_gut(&format!("{p200}x")));
    for falsch in [
        "manifest.json",
        "Bin/wb.exe",
        "bin\\wb.exe",
        "../x",
        "bin/../x",
        "./x",
        "a/./b",
        "a.",
        "a//b",
        "/a",
        "a/",
        "",
        "con",
        "nul.txt",
        "bin/com1.dll",
        "lpt9",
        "aux.x.y",
        "prn",
        "a b",
        "a+b",
    ] {
        assert!(!pfad_gut(falsch), "{falsch:?}");
    }
}

#[test]
fn hex_mit_kleinen_ziffern() {
    let mut s = String::new();
    for i in 0..32u8 {
        s.push_str(&lesbar(&[i.wrapping_mul(37).wrapping_add(11)]));
    }
    let b = hex_lesen(&s).expect("hex");
    for (i, x) in b.iter().enumerate() {
        assert_eq!(
            *x,
            u8::try_from(i)
                .expect("i")
                .wrapping_mul(37)
                .wrapping_add(11)
        );
    }
    assert_eq!(hex_lesen(&"f".repeat(64)), Some([0xff; 32]));
    assert_eq!(hex_lesen(&"0".repeat(64)), Some([0; 32]));
    assert_eq!(hex_lesen(&"F".repeat(64)), None);
    assert_eq!(hex_lesen(&"g".repeat(64)), None);
    assert_eq!(hex_lesen(&"a".repeat(63)), None);
    assert_eq!(hex_lesen(&"a".repeat(65)), None);
}

fn datei_json(pfad: &str, groesse: &str, sha: &str, art: &str) -> String {
    format!("{{\"pfad\":\"{pfad}\",\"groesse\":{groesse},\"sha256\":\"{sha}\",\"art\":\"{art}\"}}")
}

fn mit(dateien: &[String]) -> Vec<u8> {
    format!(
        "{{\"plattform\":\"windows-x64\",\"dateien\":[{}]}}",
        dateien.join(",")
    )
    .into_bytes()
}

#[test]
fn das_manifest_wird_streng_gelesen() {
    let sha = "a".repeat(64);
    let d = |p: &str| datei_json(p, "3", &sha, "programm");
    let gut = manifest_lesen(&mit(&[d("bin/wb.exe"), d("lib/x")])).expect("good");
    assert_eq!(gut.len(), 2);
    assert_eq!(gut["bin/wb.exe"], (3, [0xaa; 32]));
    assert_eq!(
        ordner_von(&gut),
        ["bin", "lib"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>()
    );
    for art in ["programm", "dienst", "daten", "lizenz"] {
        assert!(
            manifest_lesen(&mit(&[datei_json("a", "0", &sha, art)])).is_ok(),
            "{art}"
        );
    }
    assert!(manifest_lesen(&mit(&[datei_json("a", "2147483647", &sha, "daten")])).is_ok());
    let viele: Vec<String> = (0..2000).map(|i| d(&format!("f{i}"))).collect();
    assert!(manifest_lesen(&mit(&viele)).is_ok());
    let zu_viele: Vec<String> = (0..2001).map(|i| d(&format!("f{i}"))).collect();
    assert!(manifest_lesen(&mit(&zu_viele)).is_err());
    for falsch in [
        mit(&[]),
        mit(&[d("bin/wb.exe"), d("bin/wb.exe")]),
        mit(&[d("bin"), d("bin/x")]),
        mit(&[d("../x")]),
        mit(&[d("Bin/x")]),
        mit(&[d("manifest.json")]),
        mit(&[datei_json("a", "2147483648", &sha, "daten")]),
        mit(&[datei_json("a", "-1", &sha, "daten")]),
        mit(&[datei_json("a", "1.0", &sha, "daten")]),
        mit(&[datei_json("a", "1", &"A".repeat(64), "daten")]),
        mit(&[datei_json("a", "1", &sha, "andere")]),
        mit(&["{\"pfad\":\"a\",\"groesse\":1,\"sha256\":\"x\"}".to_owned()]),
        mit(&[format!(
            "{{\"pfad\":\"a\",\"groesse\":1,\"sha256\":\"{sha}\",\"art\":\"daten\",\"x\":1}}"
        )]),
        mit(&[format!(
            "{{\"pfad\":\"a\",\"groesse\":1,\"sha256\":\"{sha}\",\"x\":1}}"
        )]),
        mit(&["1".to_owned()]),
        b"{\"plattform\":\"ubuntu-26.04-x64\",\"dateien\":[]}".to_vec(),
        format!("{{\"dateien\":[{}]}}", d("a")).into_bytes(),
        b"{\"plattform\":\"windows-x64\"}".to_vec(),
        b"{\"plattform\":\"windows-x64\",\"dateien\":{}}".to_vec(),
        b"nicht json".to_vec(),
    ] {
        assert!(
            manifest_lesen(&falsch).is_err(),
            "{}",
            String::from_utf8_lossy(&falsch)
        );
    }
    // the limit of the size
    let mut gross = mit(&[d("a")]);
    let platz = usize::try_from(MANIFEST_HOECHSTENS).expect("limit") - gross.len();
    gross.splice(1..1, std::iter::repeat_n(b' ', platz));
    assert!(manifest_lesen(&gross).is_ok());
    gross.insert(1, b' ');
    assert!(manifest_lesen(&gross).is_err());
}

// ---- SHA-256 --------------------------------------------------------------------------------------------------------------

#[test]
fn sha256_nach_fips_auch_in_stuecken() {
    let faelle: [(&[u8], &str); 4] = [
        (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
        ),
    ];
    for (d, h) in faelle {
        assert_eq!(hex(d), h);
    }
    for (n, h) in [
        (
            55,
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
        ),
        (
            56,
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
        ),
        (
            63,
            "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
        ),
        (
            64,
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
        ),
        (
            65,
            "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0",
        ),
    ] {
        assert_eq!(hex(&vec![b'a'; n]), h, "length {n}");
    }
    // a million `a` in pieces of 1, 63, 64, 65 and 1000 bytes
    for stueck in [1, 63, 64, 65, 1000] {
        let mut s = Sha256::default();
        let mut rest = 1_000_000usize;
        while rest > 0 {
            let n = stueck.min(rest);
            s.dazu(&vec![b'a'; n]);
            rest -= n;
        }
        let h = lesbar(&s.ende());
        assert_eq!(
            h, "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
            "pieces of {stueck}"
        );
    }
}

// ---- the course of the modes ----------------------------------------------------------------------------------------------

#[test]
fn anlegen_legt_den_ordner_mit_seiner_liste_an() {
    let mut a = leer();
    assert_eq!(ausfuehren(&mut a, Modus::Anlegen, &z()), Ok(()));
    assert_eq!(a.angelegt, vec![AW.to_owned()]);
    assert_eq!(a.bei(AW).sddl, ORDNER_RECHTE);
}

#[test]
fn anlegen_bricht_bei_einem_vorhandenen_ordner_ab() {
    let mut a = leer();
    a.setzen(AW, ordner_knoten(WURZEL));
    assert_eq!(
        anlegen(&mut a, &z()),
        Err(fehler(BESTEHT, "besteht", 183, Some("")))
    );
    // also an empty file or a link at that name
    let mut b = leer();
    b.setzen(AW, datei_knoten(b""));
    assert_eq!(anlegen(&mut b, &z()).map_err(|f| f.code), Err(BESTEHT));
    assert_eq!(b.angelegt, Vec::<String>::new());
    // a junction (a folder with a reparse point) exactly at the product name: 73, nothing made, the junction stays and is
    // neither followed nor removed (the rollback is not yet in the script)
    for ziel_der_umleitung in [WURZEL, ORDNER_RECHTE] {
        let mut c = leer();
        let mut knoten = ordner_knoten(ziel_der_umleitung);
        knoten.attribute = ATTR_ORDNER | ATTR_UMLENKUNG;
        c.setzen(AW, knoten);
        assert_eq!(
            anlegen(&mut c, &z()),
            Err(fehler(BESTEHT, "besteht", 183, Some("")))
        );
        assert_eq!(c.angelegt, Vec::<String>::new());
        assert_eq!(c.verworfen, Vec::<String>::new());
        assert_eq!(c.geloescht, Vec::<String>::new());
        assert_eq!(c.bei(AW).attribute, ATTR_ORDNER | ATTR_UMLENKUNG);
    }
}

#[test]
fn anlegen_legt_keinen_elternordner_an() {
    let mut a = leer();
    let tief = ziel("C:\\Firma\\Programme\\agent-workbench\\").expect("target");
    assert_eq!(
        anlegen(&mut a, &tief),
        Err(fehler(ORT, "eltern_fehlt", FEHLT_DATEI, None))
    );
    a.fehler
        .push(("oeffnen", "C:\\Firma".to_owned(), FEHLT_WEG));
    assert_eq!(
        anlegen(&mut a, &tief),
        Err(fehler(ORT, "eltern_fehlt", FEHLT_WEG, None))
    );
    assert_eq!(a.angelegt, Vec::<String>::new());
    let mut b = leer();
    let fremd = ziel("D:\\agent-workbench\\").expect("target");
    assert_eq!(
        anlegen(&mut b, &fremd),
        Err(fehler(SYSTEMAUFRUF, "laufwerk", FEHLT_WEG, None))
    );
}

#[test]
fn anlegen_prueft_jeden_ordner_auf_dem_weg() {
    // a parent of a person (an own path below C:\, made by a user): stop, nothing made
    let mut a = leer();
    a.bei(PF).sddl = format!("O:{PERSON}D:PAI(A;OICI;FA;;;BA)");
    assert_eq!(
        anlegen(&mut a, &z()),
        Err(fehler(ORT, "eltern_besitzer", 1, None))
    );
    assert_eq!(a.angelegt, Vec::<String>::new());
    // a parent that inherits "Authenticated Users: change" from the drive
    let mut b = leer();
    b.bei(PF).sddl = "O:BAD:AI(A;OICIID;0x1301bf;;;AU)(A;OICIID;FA;;;SY)".to_owned();
    assert_eq!(
        anlegen(&mut b, &z()),
        Err(fehler(ORT, "eltern_liste", 1, None))
    );
    // the drive itself
    let mut c = leer();
    c.bei("C:").sddl = "O:SYD:(A;;FA;;;WD)".to_owned();
    assert_eq!(
        anlegen(&mut c, &z()),
        Err(fehler(ORT, "eltern_liste", 0, None))
    );
    // a junction on the way, and a file on the way
    let mut d = leer();
    d.bei(PF).attribute = ATTR_ORDNER | ATTR_UMLENKUNG;
    assert_eq!(
        anlegen(&mut d, &z()),
        Err(fehler(ORT, "eltern_umgelenkt", 1, None))
    );
    let mut e = leer();
    e.bei(PF).attribute = 0x20;
    assert_eq!(
        anlegen(&mut e, &z()),
        Err(fehler(ORT, "eltern_art", 1, None))
    );
    for (art, schritt) in [("info", "info"), ("sddl", "sddl")] {
        let mut f = leer();
        f.fehler.push((art, PF.to_owned(), 5));
        assert_eq!(
            anlegen(&mut f, &z()),
            Err(fehler(SYSTEMAUFRUF, schritt, 5, None)),
            "{art}"
        );
    }
    let mut g = leer();
    g.fehler.push(("oeffnen", PF.to_owned(), 5));
    assert_eq!(
        anlegen(&mut g, &z()),
        Err(fehler(SYSTEMAUFRUF, "oeffnen", 5, None))
    );
}

#[test]
fn anlegen_liest_den_neuen_ordner_zurueck() {
    let mut a = leer();
    a.fehler.push(("anlegen", AW.to_owned(), 5));
    assert_eq!(
        anlegen(&mut a, &z()),
        Err(fehler(SYSTEMAUFRUF, "anlegen", 5, None))
    );
    let mut b = leer();
    b.verfaelschen = Some(KIND_ORDNER.to_owned());
    assert_eq!(
        anlegen(&mut b, &z()),
        Err(fehler(ORT, "liste", 0, Some("")))
    );
    let mut c = leer();
    c.verfaelschen = Some(ORDNER_RECHTE.replace("O:BA", &format!("O:{PERSON}")));
    assert_eq!(
        anlegen(&mut c, &z()),
        Err(fehler(ORT, "besitzer", 0, Some("")))
    );
    let mut d = leer();
    d.neu_attribute = Some(ATTR_ORDNER | ATTR_UMLENKUNG);
    assert_eq!(
        anlegen(&mut d, &z()),
        Err(fehler(ORT, "umgelenkt", 0, Some("")))
    );
    let mut e = leer();
    e.neu_attribute = Some(0x20);
    assert_eq!(anlegen(&mut e, &z()), Err(fehler(ORT, "art", 0, Some(""))));
    // the folder of a failed read-back goes again over its held handle (never over a path), its error stays the error; a folder
    // that could not be made is not touched
    for x in [&b, &c, &d, &e] {
        assert_eq!(x.verworfen, x.angelegt);
        assert_eq!(x.angelegt.len(), 1);
        assert_eq!(x.geloescht, Vec::<String>::new());
    }
    assert_eq!(a.verworfen, Vec::<String>::new());
    // a failed call after the creation (here the read of the attributes) removes it too; an error of that removal leaves the
    // first error
    let mut f = leer();
    f.fehler.push(("info", AW.to_owned(), 5));
    assert_eq!(
        anlegen(&mut f, &z()),
        Err(fehler(SYSTEMAUFRUF, "info", 5, None))
    );
    assert_eq!(f.verworfen, vec![AW.to_owned()]);
    let mut h = leer();
    h.fehler.push(("sddl", AW.to_owned(), 5));
    h.fehler.push(("verwerfen", AW.to_owned(), 32));
    assert_eq!(
        anlegen(&mut h, &z()),
        Err(fehler(SYSTEMAUFRUF, "sddl", 5, None))
    );
    assert_eq!(h.verworfen, Vec::<String>::new());
    // a good folder stays
    let mut g = leer();
    assert_eq!(anlegen(&mut g, &z()), Ok(()));
    assert_eq!(g.verworfen, Vec::<String>::new());
    assert_eq!(g.geloescht, Vec::<String>::new());
}

#[test]
fn pruefen_nimmt_eine_gute_installation_an() {
    let mut a = installiert();
    assert_eq!(ausfuehren(&mut a, Modus::Pruefen, &z()), Ok(()));
    // the manifest and every file go over the open that shares only reading, no folder does
    let mut erwartet: Vec<String> = DATEIEN
        .iter()
        .map(|(p, _)| format!("{AW}\\{}", p.replace('/', "\\")))
        .collect();
    erwartet.push(format!("{AW}\\manifest.json"));
    erwartet.sort();
    let mut gesehen = a.als_datei.clone();
    gesehen.sort();
    assert_eq!(gesehen, erwartet);
}

#[test]
fn das_soll_der_wurzel_ist_nie_leer() {
    // fail closed: the list of ORDNER_RECHTE is read and has its six entries; a protected DACL without entries is no match
    assert_eq!(soll().map(|s| s.len()), Ok(6));
    assert_eq!(soll_aus("O:BAG:SYD:P"), Err("liste"));
    assert_eq!(soll_aus("O:BAG:SY"), Err("liste"));
    assert_eq!(soll_aus("D:P(A;;FA;;;SY)").map(|s| s.len()), Ok(1));
    assert_eq!(wurzel_pruefen("O:BAG:SYD:P"), Err("liste"));
    assert_eq!(kind_pruefen("O:BAG:SYD:AI", true), Err("liste"));
}

fn pruefe(a: &mut Attrappe) -> Result<(), Fehler> {
    pruefen(a, &z())
}

#[test]
fn pruefen_findet_jeden_zusatz() {
    let mut a = installiert();
    a.setzen(&format!("{AW}\\bin\\version.dll"), datei_knoten(b"x"));
    assert_eq!(
        pruefe(&mut a),
        Err(fehler(ORT, "zusatz", 0, Some("bin/version.dll")))
    );
    let mut b = installiert();
    b.setzen(&format!("{AW}\\leer"), ordner_knoten(KIND_ORDNER));
    assert_eq!(pruefe(&mut b), Err(fehler(ORT, "zusatz", 0, Some("leer"))));
    // a folder with the name of a file of the manifest, and a file with the name of a folder
    let mut c = installiert();
    c.weg(&format!("{AW}\\bin\\wb.exe"));
    c.setzen(&format!("{AW}\\bin\\wb.exe"), ordner_knoten(KIND_ORDNER));
    assert_eq!(
        pruefe(&mut c),
        Err(fehler(ORT, "zusatz", 0, Some("bin/wb.exe")))
    );
    let mut d = installiert_mit(&[("a", b"1")]);
    d.setzen(&format!("{AW}\\lizenzen"), datei_knoten(b""));
    assert_eq!(
        pruefe(&mut d),
        Err(fehler(ORT, "zusatz", 0, Some("lizenzen")))
    );
    // spelling: `BIN` is not `bin`
    let mut e = installiert_mit(&[("bin/x", b"1")]);
    let k = e.bei(AW).kinder.remove(&w("bin")).expect("bin");
    e.bei(AW).kinder.insert(w("BIN"), k);
    assert_eq!(pruefe(&mut e), Err(fehler(ORT, "zusatz", 0, Some("BIN"))));
    // a name that is no UTF-16, and a name with a stream
    let mut f = installiert();
    let mut roh = w("x");
    roh.push(0xd800);
    f.bei(AW).kinder.insert(roh, datei_knoten(b""));
    assert_eq!(
        pruefe(&mut f).map_err(|x| (x.schritt, x.code)),
        Err(("zusatz", ORT))
    );
    let mut g = installiert();
    g.bei(AW).kinder.insert(w("a:b"), datei_knoten(b""));
    assert_eq!(pruefe(&mut g), Err(fehler(ORT, "zusatz", 0, Some("a?b"))));
    // a `manifest.json` below the root is no manifest
    let mut h = installiert();
    h.setzen(&format!("{AW}\\bin\\manifest.json"), datei_knoten(b""));
    assert_eq!(
        pruefe(&mut h),
        Err(fehler(ORT, "zusatz", 0, Some("bin/manifest.json")))
    );
}

#[test]
fn pruefen_findet_fehlende_und_falsche_dateien() {
    let mut a = installiert();
    a.weg(&format!("{AW}\\lizenzen\\sbom.cdx.json"));
    assert_eq!(
        pruefe(&mut a),
        Err(fehler(ORT, "fehlt", 0, Some("lizenzen/sbom.cdx.json")))
    );
    let mut b = installiert();
    b.bei(&format!("{AW}\\bin\\wb.exe")).daten = b"programm WB".to_vec();
    assert_eq!(
        pruefe(&mut b),
        Err(fehler(ORT, "hash", 0, Some("bin/wb.exe")))
    );
    let mut c = installiert();
    c.bei(&format!("{AW}\\bin\\wb.exe")).groesse = Some(12);
    assert_eq!(
        pruefe(&mut c),
        Err(fehler(ORT, "hash", 0, Some("bin/wb.exe")))
    );
    let mut d = installiert();
    d.bei(&format!("{AW}\\bin\\wb.exe")).verweise = 2;
    assert_eq!(
        pruefe(&mut d),
        Err(fehler(ORT, "verweis", 0, Some("bin/wb.exe")))
    );
    let mut e = installiert();
    e.bei(&format!("{AW}\\bin\\wb.exe")).verweise = 0;
    assert_eq!(
        pruefe(&mut e),
        Err(fehler(ORT, "verweis", 0, Some("bin/wb.exe")))
    );
}

#[test]
fn pruefen_folgt_keinem_reparse_punkt() {
    // the listing shows it
    let mut a = installiert();
    a.bei(&format!("{AW}\\bin")).liste_attribute = Some(ATTR_ORDNER | ATTR_UMLENKUNG);
    assert_eq!(
        pruefe(&mut a),
        Err(fehler(ORT, "umgelenkt", 0, Some("bin")))
    );
    // only the open handle shows it
    let mut b = installiert();
    let k = b.bei(&format!("{AW}\\bin\\wb.exe"));
    k.liste_attribute = Some(0x20);
    k.attribute = 0x20 | ATTR_UMLENKUNG;
    assert_eq!(
        pruefe(&mut b),
        Err(fehler(ORT, "umgelenkt", 0, Some("bin/wb.exe")))
    );
    // the root
    let mut c = installiert();
    c.bei(AW).attribute = ATTR_ORDNER | ATTR_UMLENKUNG;
    assert_eq!(pruefe(&mut c), Err(fehler(ORT, "umgelenkt", 0, Some(""))));
    // listing and handle disagree on the kind
    let mut d = installiert();
    let k = d.bei(&format!("{AW}\\bin\\wb.exe"));
    k.attribute = ATTR_ORDNER;
    k.liste_attribute = Some(0x20);
    assert_eq!(
        pruefe(&mut d),
        Err(fehler(ORT, "art", 0, Some("bin/wb.exe")))
    );
    let mut e = installiert();
    e.bei(AW).attribute = 0x20;
    assert_eq!(pruefe(&mut e), Err(fehler(ORT, "art", 0, Some(""))));
}

#[test]
fn pruefen_prueft_besitzer_und_liste_jedes_eintrags() {
    let mut a = installiert();
    a.bei(AW).sddl = "O:BAG:SYD:AI(A;OICIID;0x1301bf;;;AU)".to_owned();
    assert_eq!(pruefe(&mut a), Err(fehler(ORT, "liste", 0, Some(""))));
    let mut b = installiert();
    b.bei(&format!("{AW}\\bin")).sddl = format!("O:{PERSON}D:P(A;OICI;FA;;;{PERSON})");
    assert_eq!(pruefe(&mut b), Err(fehler(ORT, "besitzer", 0, Some("bin"))));
    let mut c = installiert();
    c.bei(&format!("{AW}\\bin")).sddl = "O:BAD:P(A;OICI;FA;;;SY)".to_owned();
    assert_eq!(pruefe(&mut c), Err(fehler(ORT, "liste", 0, Some("bin"))));
    let mut d = installiert();
    d.bei(&format!("{AW}\\bin\\wb.exe")).sddl = format!("{KIND_DATEI}(A;;FA;;;BU)");
    assert_eq!(
        pruefe(&mut d),
        Err(fehler(ORT, "liste", 0, Some("bin/wb.exe")))
    );
    let mut e = installiert();
    e.bei(&format!("{AW}\\manifest.json")).sddl =
        KIND_DATEI.replace("O:SY", &format!("O:{PERSON}"));
    assert_eq!(
        pruefe(&mut e),
        Err(fehler(ORT, "besitzer", 0, Some("manifest.json")))
    );
}

#[test]
fn pruefen_braucht_ein_gutes_manifest() {
    let mut a = installiert();
    a.weg(&format!("{AW}\\manifest.json"));
    assert_eq!(
        pruefe(&mut a),
        Err(fehler(ORT, "fehlt", 0, Some("manifest.json")))
    );
    let mut b = installiert();
    b.bei(&format!("{AW}\\manifest.json")).daten = b"{}".to_vec();
    assert_eq!(
        pruefe(&mut b),
        Err(fehler(ORT, "manifest", 0, Some("manifest.json")))
    );
    let mut c = installiert();
    c.bei(&format!("{AW}\\manifest.json")).verweise = 2;
    assert_eq!(
        pruefe(&mut c),
        Err(fehler(ORT, "verweis", 0, Some("manifest.json")))
    );
    let mut d = installiert();
    d.bei(&format!("{AW}\\manifest.json")).groesse = Some(MANIFEST_HOECHSTENS + 1);
    assert_eq!(
        pruefe(&mut d),
        Err(fehler(ORT, "manifest", 0, Some("manifest.json")))
    );
    let mut e = installiert();
    e.bei(&format!("{AW}\\manifest.json")).groesse = Some(MANIFEST_HOECHSTENS);
    assert_eq!(pruefe(&mut e), Ok(()));
    let mut f = installiert();
    f.weg(&format!("{AW}\\manifest.json"));
    f.setzen(&format!("{AW}\\manifest.json"), ordner_knoten(KIND_ORDNER));
    assert_eq!(
        pruefe(&mut f),
        Err(fehler(ORT, "art", 0, Some("manifest.json")))
    );
    // the manifest names a file outside the folder
    let mut g = installiert();
    g.bei(&format!("{AW}\\manifest.json")).daten = manifest_text(&[("../x", b"1")]).into_bytes();
    assert_eq!(
        pruefe(&mut g),
        Err(fehler(ORT, "manifest", 0, Some("manifest.json")))
    );
}

#[test]
fn pruefen_ohne_ordner_bricht_ab() {
    let mut a = leer();
    assert_eq!(
        pruefe(&mut a),
        Err(fehler(ORT, "fehlt", FEHLT_DATEI, Some("")))
    );
    let mut b = installiert();
    b.fehler.push(("oeffnen", AW.to_owned(), FEHLT_WEG));
    assert_eq!(
        pruefe(&mut b),
        Err(fehler(ORT, "fehlt", FEHLT_WEG, Some("")))
    );
}

#[test]
fn pruefen_bricht_bei_jedem_gescheiterten_aufruf_ab() {
    let bin = format!("{AW}\\bin");
    let exe = format!("{AW}\\bin\\wb.exe");
    let m = format!("{AW}\\manifest.json");
    for (art, pfad, schritt) in [
        ("eintraege", bin.as_str(), "liste"),
        ("eintraege", AW, "liste"),
        ("sddl", exe.as_str(), "sddl"),
        ("sddl", AW, "sddl"),
        ("info", exe.as_str(), "info"),
        ("info", AW, "info"),
        ("hash", exe.as_str(), "hash"),
        ("lesen", m.as_str(), "lesen"),
        ("oeffnen", exe.as_str(), "oeffnen"),
        ("oeffnen", m.as_str(), "oeffnen"),
        ("oeffnen", AW, "oeffnen"),
    ] {
        let mut a = installiert();
        a.fehler.push((art, pfad.to_owned(), 1117));
        assert_eq!(
            pruefe(&mut a),
            Err(fehler(SYSTEMAUFRUF, schritt, 1117, None)),
            "{art} {pfad}"
        );
    }
}

/// A chain of `tiefe` folders below the root with one file at its end, as a path of the manifest.
fn kette(name: &str, tiefe: usize) -> String {
    let mut p = String::new();
    for i in 0..tiefe {
        p = p + name + &i.to_string() + "/";
    }
    p.push('f');
    p
}

#[test]
fn pruefen_hat_eine_grenze_der_tiefe() {
    let p15 = kette("d", 15);
    let mut a = installiert_mit(&[(p15.as_str(), b"1")]);
    assert_eq!(pruefe(&mut a), Ok(()));
    let p16 = kette("d", 16);
    let mut b = installiert_mit(&[(p16.as_str(), b"1")]);
    let r = pruefe(&mut b).map_err(|f| (f.code, f.schritt));
    assert_eq!(r, Err((ORT, "zu_viele")));
}

#[test]
fn pruefen_hat_eine_grenze_der_eintraege() {
    // 273 chains of 14 folders and a file are 4095 entries, with manifest.json 4096
    let pfade: Vec<String> = (0..273).map(|i| kette(&format!("k{i}x"), 14)).collect();
    let dateien: Vec<(&str, &[u8])> = pfade.iter().map(|p| (p.as_str(), &b"1"[..])).collect();
    let mut a = installiert_mit(&dateien);
    assert_eq!(pruefe(&mut a), Ok(()));
    let mut mehr = dateien.clone();
    mehr.push(("z", b"1"));
    let mut b = installiert_mit(&mehr);
    assert_eq!(
        pruefe(&mut b).map_err(|f| (f.code, f.schritt)),
        Err((ORT, "zu_viele"))
    );
}

#[test]
fn zurueck_nimmt_nur_den_eigenen_leeren_ordner() {
    // nothing there: success
    let mut a = leer();
    assert_eq!(ausfuehren(&mut a, Modus::Zurueck, &z()), Ok(()));
    assert_eq!(a.geloescht, Vec::<String>::new());
    // the own empty folder goes
    let mut b = leer();
    assert_eq!(anlegen(&mut b, &z()), Ok(()));
    assert_eq!(zurueck(&mut b, &z()), Ok(()));
    assert_eq!(b.geloescht, vec![AW.to_owned()]);
    assert!(!pfad_da(&mut b, AW));
    // a folder with content stays
    let mut c = installiert();
    assert_eq!(
        zurueck(&mut c, &z()),
        Err(fehler(ORT, "nicht_leer", 0, Some("")))
    );
    assert_eq!(c.geloescht, Vec::<String>::new());
    // a folder with another list stays, also an empty one
    let mut d = leer();
    d.setzen(AW, ordner_knoten(KIND_ORDNER));
    assert_eq!(
        zurueck(&mut d, &z()),
        Err(fehler(ORT, "liste", 0, Some("")))
    );
    // the list of an older version (without the entries of the app containers) is another list: `--anlegen` of this build
    // never made that folder
    let mut d2 = leer();
    d2.setzen(AW, ordner_knoten(ALT_WURZEL));
    assert_eq!(
        zurueck(&mut d2, &z()),
        Err(fehler(ORT, "liste", 0, Some("")))
    );
    assert_eq!(d2.geloescht, Vec::<String>::new());
    let mut e = leer();
    e.setzen(
        AW,
        ordner_knoten(&ORDNER_RECHTE.replace("O:BA", &format!("O:{PERSON}"))),
    );
    assert_eq!(
        zurueck(&mut e, &z()),
        Err(fehler(ORT, "besitzer", 0, Some("")))
    );
    // a junction stays
    let mut f = leer();
    let mut k = ordner_knoten(ORDNER_RECHTE);
    k.attribute |= ATTR_UMLENKUNG;
    f.setzen(AW, k);
    assert_eq!(
        zurueck(&mut f, &z()),
        Err(fehler(ORT, "umgelenkt", 0, Some("")))
    );
    assert_eq!(f.geloescht, Vec::<String>::new());
    // a missing parent is no success
    let mut g = leer();
    let tief = ziel("C:\\Firma\\agent-workbench\\").expect("target");
    assert_eq!(
        zurueck(&mut g, &tief),
        Err(fehler(ORT, "eltern_fehlt", FEHLT_DATEI, None))
    );
    // failed calls
    let mut h = leer();
    h.setzen(AW, ordner_knoten(ORDNER_RECHTE));
    h.fehler.push(("loeschen", AW.to_owned(), 5));
    assert_eq!(
        zurueck(&mut h, &z()),
        Err(fehler(SYSTEMAUFRUF, "loeschen", 5, None))
    );
    let mut i = leer();
    i.setzen(AW, ordner_knoten(ORDNER_RECHTE));
    i.fehler.push(("eintraege", AW.to_owned(), 5));
    assert_eq!(
        zurueck(&mut i, &z()),
        Err(fehler(SYSTEMAUFRUF, "liste", 5, None))
    );
    let mut j = leer();
    j.setzen(AW, ordner_knoten(ORDNER_RECHTE));
    j.fehler.push(("oeffnen", AW.to_owned(), 5));
    assert_eq!(
        zurueck(&mut j, &z()),
        Err(fehler(SYSTEMAUFRUF, "oeffnen", 5, None))
    );
}

// ---- the listing of a folder ----------------------------------------------------------------------------------------------

/// One record `FILE_FULL_DIR_INFO` with `weiter` as `NextEntryOffset`, the attributes and the name, padded to `laenge` bytes.
fn satz(weiter: u32, attribute: u32, name: &[u16], laenge: usize) -> Vec<u8> {
    let mut b = vec![0u8; 68];
    b[..4].copy_from_slice(&weiter.to_le_bytes());
    b[56..60].copy_from_slice(&attribute.to_le_bytes());
    let n = u32::try_from(name.len() * 2).expect("length");
    b[60..64].copy_from_slice(&n.to_le_bytes());
    for u in name {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b.resize(laenge.max(b.len()), 0);
    b
}

#[test]
fn das_verzeichnis_wird_aus_den_saetzen_gelesen() {
    let mut puffer = satz(80, ATTR_ORDNER, &w("."), 80);
    puffer.extend(satz(80, ATTR_ORDNER, &w(".."), 80));
    puffer.extend(satz(88, ATTR_ORDNER | ATTR_UMLENKUNG, &w("bin"), 88));
    puffer.extend(satz(80, 0x20, &w("..."), 80));
    puffer.extend(satz(0, 0x20, &w("x.dll"), 0));
    assert_eq!(
        verzeichnis_lesen(&puffer),
        Some(vec![
            (w("bin"), ATTR_ORDNER | ATTR_UMLENKUNG),
            (w("..."), 0x20),
            (w("x.dll"), 0x20)
        ])
    );
    // a record of exactly the fixed part, with an empty name
    let mut genau = satz(68, 0x20, &[], 68);
    genau.extend(satz(0, 0x20, &w("a"), 0));
    assert_eq!(
        verzeichnis_lesen(&genau),
        Some(vec![(Vec::new(), 0x20), (w("a"), 0x20)])
    );
    // an offset into the fixed part, a name beyond the buffer, an odd length, a record beyond the buffer
    let mut kurz = satz(67, 0x20, &[], 80);
    kurz.extend(satz(0, 0x20, &w("a"), 0));
    assert_eq!(verzeichnis_lesen(&kurz), None);
    let mut lang = satz(0, 0x20, &w("abc"), 0);
    lang.truncate(lang.len() - 1);
    assert_eq!(verzeichnis_lesen(&lang), None);
    let mut ungerade = satz(0, 0x20, &w("ab"), 0);
    ungerade[60..64].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(verzeichnis_lesen(&ungerade), None);
    assert_eq!(verzeichnis_lesen(&satz(200, 0x20, &w("a"), 80)), None);
    assert_eq!(verzeichnis_lesen(&[0u8; 60]), None);
    assert_eq!(verzeichnis_lesen(&[]), None);
}

#[test]
fn die_gefaehrlichen_rechte_sind_genau_fuenf_bits() {
    // DELETE, WRITE_DAC, WRITE_OWNER, FILE_DELETE_CHILD, GENERIC_ALL
    assert_eq!(
        GEFAEHRLICH,
        0x0001_0000 + 0x0004_0000 + 0x0008_0000 + 0x40 + 0x1000_0000
    );
    assert_eq!(GEFAEHRLICH.count_ones(), 5);
}

// ---- --angleichen ---------------------------------------------------------------------------------------------------------

/// The sha256 of the manifest of `a`, as the MSI gives it in the call.
fn manifest_sha(a: &mut Attrappe) -> [u8; 32] {
    let mut h = Sha256::default();
    h.dazu(&a.bei(&format!("{AW}\\manifest.json")).daten);
    h.ende()
}

/// `--angleichen` on `a` with the sha256 of its own manifest.
fn gleiche(a: &mut Attrappe) -> Result<(), Fehler> {
    let sha = manifest_sha(a);
    ausfuehren(a, Modus::Angleichen(sha), &z())
}

/// A folder below the product folder after the installer set the list of the folder at an upgrade from a version with the
/// list of the drive: the old entries, protected, as a copy (measured in the Windows VM, 08.12.2026).
const KOPIE_ORDNER: &str = "O:SYG:SYD:P(A;OICIIO;SDGXGWGR;;;AU)(A;;0x1301bf;;;AU)(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
/// A file in such a folder: it inherits the change of the authenticated users.
const KOPIE_DATEI: &str =
    "O:SYG:SYD:AI(A;ID;0x1301bf;;;AU)(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)";

/// The product folder after `InstallFiles` of an upgrade from such a version: the folder with its list, the folders below as
/// protected copies, every file with the change of the authenticated users, and a file of the older version that the manifest
/// does not name, outside `bin\` and `lib\` (alt: `bin\alt.exe`; below `bin\` and `lib\` such a file stops the upgrade since
/// the decision of the orchestrator, 18.12.2026, point 3).
fn nach_upgrade() -> Attrappe {
    let mut a = installiert();
    a.setzen(
        &format!("{AW}\\lizenzen\\alt.txt"),
        datei_knoten(b"alte fassung"),
    );
    for p in ["bin", "lizenzen"] {
        a.bei(&format!("{AW}\\{p}")).sddl = KOPIE_ORDNER.to_owned();
    }
    for p in [
        "bin\\wb.exe",
        "bin\\wb-plattform.exe",
        "lizenzen\\alt.txt",
        "lizenzen\\sbom.cdx.json",
        "manifest.json",
    ] {
        a.bei(&format!("{AW}\\{p}")).sddl = KOPIE_DATEI.to_owned();
    }
    a
}

/// Every descriptor below the product folder (path, SDDL), the folder itself first.
fn alle_listen(a: &Attrappe) -> Vec<(String, String)> {
    fn sammeln(k: &Knoten, pfad: &str, aus: &mut Vec<(String, String)>) {
        aus.push((pfad.to_owned(), k.sddl.clone()));
        for (n, kind) in &k.kinder {
            sammeln(
                kind,
                &format!("{pfad}\\{}", String::from_utf16_lossy(n)),
                aus,
            );
        }
    }
    let mut aus = Vec::new();
    let pf = &a.laufwerke[&b'C'].kinder[&w("Program Files")];
    sammeln(&pf.kinder[&w("agent-workbench")], AW, &mut aus);
    aus
}

#[test]
fn angleichen_wird_mit_ordner_und_sha256_aufgerufen() {
    let a = |t: &[&str]| aufruf(&t.iter().map(OsString::from).collect::<Vec<_>>());
    let sha = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let gross = sha.to_uppercase();
    let lang = format!("{sha}0");
    let (m, zz) = a(&["--angleichen", "C:\\x\\", sha]).expect("a call");
    assert_eq!(m, Modus::Angleichen(hex_lesen(sha).expect("hex")));
    assert_eq!(zz.stufen, vec!["x".to_owned()]);
    assert_eq!(m.wort(), "--angleichen");
    // the hex digits in lower case only, exactly 64; without the third argument, or with it on another mode, no call (64)
    for falsch in [
        &["--angleichen", "C:\\x\\"][..],
        &["--angleichen", "C:\\x\\", gross.as_str()],
        &["--angleichen", "C:\\x\\", &sha[..63]],
        &["--angleichen", "C:\\x\\", lang.as_str()],
        &["--angleichen", "C:\\x\\", ""],
        &["--angleichen", "C:\\x", sha],
        &["--pruefen", "C:\\x\\", sha],
        &["--anlegen", "C:\\x\\", sha],
        &["--zurueck", "C:\\x\\", sha],
        &["--angleichen", "C:\\x\\", sha, sha],
    ] {
        assert_eq!(a(falsch), None, "{falsch:?}");
        let ende = programm(falsch.iter().map(OsString::from));
        assert_eq!(
            format!("{ende:?}"),
            format!("{:?}", ExitCode::from(AUFRUF)),
            "{falsch:?}"
        );
    }
}

#[cfg(not(windows))]
#[test]
fn angleichen_endet_ausserhalb_von_windows_mit_69() {
    let sha = "00".repeat(32);
    let ende = programm(
        [
            OsString::from("--angleichen"),
            OsString::from("C:\\x\\"),
            OsString::from(sha),
        ]
        .into_iter(),
    );
    assert_eq!(
        format!("{ende:?}"),
        format!("{:?}", ExitCode::from(NICHT_WINDOWS))
    );
}

#[test]
fn das_ereignis_von_angleichen_nennt_den_pfad() {
    let m = Modus::Angleichen([0; 32]);
    let f = fehler(ORT, "besitzer", 0, Some("lib/fremd.txt"));
    assert_eq!(
        f.ereignis_text(m),
        "wb-ordner --angleichen: 71 ordner.besitzer lib/fremd.txt (Fehler 0)"
    );
    assert_eq!(f.ereignis_text(m), f.zeile(m));
    assert_eq!(f.ereignis_id(), 271);
    // the other modes keep the event without the path
    assert_eq!(
        f.ereignis_text(Modus::Pruefen),
        "wb-ordner --pruefen: 71 ordner.besitzer (Fehler 0)"
    );
}

#[test]
fn die_liste_eines_kindes_ist_die_geerbte_des_ordners() {
    assert_eq!(
        kind_sddl(true),
        Ok("D:AI(A;CIOIID;0x1f01ff;;;SY)(A;CIOIID;0x1f01ff;;;BA)(A;CIOIID;0x1200a9;;;BU)(A;CIOIID;0x1200a9;;;OW)(A;CIOIID;0x1200a9;;;AC)(A;CIOIID;0x1200a9;;;S-1-15-2-2)".to_owned())
    );
    assert_eq!(
        kind_sddl(false),
        Ok(
            "D:AI(A;ID;0x1f01ff;;;SY)(A;ID;0x1f01ff;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;OW)(A;ID;0x1200a9;;;AC)(A;ID;0x1200a9;;;S-1-15-2-2)"
                .to_owned()
        )
    );
    for ordner in [true, false] {
        let t = kind_sddl(ordner).expect("text");
        assert_eq!(kind_pruefen(&format!("O:SYG:SY{t}"), ordner), Ok(()));
        assert_eq!(kind_pruefen(&format!("O:BAG:SY{t}"), ordner), Ok(()));
        assert_eq!(kind_pruefen(&format!("O:SYG:SY{t}"), !ordner), Err("liste"));
    }
}

#[test]
fn der_besitzer_eines_kindes_ist_system_oder_die_administratoren() {
    assert!(besitzer_pruefen(KIND_DATEI).is_ok());
    assert!(besitzer_pruefen(KIND_ORDNER).is_ok());
    assert_eq!(
        besitzer_pruefen(&format!("O:{PERSON}D:AI(A;ID;FA;;;SY)")).map(|_| ()),
        Err("besitzer")
    );
    assert_eq!(
        besitzer_pruefen("D:AI(A;ID;FA;;;SY)").map(|_| ()),
        Err("besitzer")
    );
    assert_eq!(besitzer_pruefen("O:BA").map(|_| ()), Err("liste"));
}

#[test]
fn angleichen_macht_den_baum_nach_dem_upgrade_gleich() {
    let mut a = nach_upgrade();
    assert_eq!(gleiche(&mut a), Ok(()));
    // the folder carries ORDNER_RECHTE, every entry below only the inherited list; no entry of the authenticated users is left
    let listen = alle_listen(&a);
    assert_eq!(listen[0], (AW.to_owned(), ORDNER_RECHTE.to_owned()));
    for (pfad, sddl) in &listen[1..] {
        assert!(!sddl.contains("AU"), "{pfad} {sddl}");
        let ordner = a.bei(pfad).attribute & ATTR_ORDNER != 0;
        assert_eq!(kind_pruefen(sddl, ordner), Ok(()), "{pfad}");
    }
    assert_eq!(listen.len(), 8);
    // the folder first, with owner and group, then each folder before its entries; every entry once, by its handle
    let gesetzt: Vec<(String, bool)> = a
        .gesetzt
        .iter()
        .map(|(p, _, wz)| (p.clone(), *wz))
        .collect();
    let n = |p: &str| (format!("{AW}{p}"), p.is_empty());
    assert_eq!(
        gesetzt,
        vec![
            n(""),
            n("\\bin"),
            n("\\bin\\wb-plattform.exe"),
            n("\\bin\\wb.exe"),
            n("\\lizenzen"),
            n("\\lizenzen\\alt.txt"),
            n("\\lizenzen\\sbom.cdx.json"),
            n("\\manifest.json"),
        ]
    );
    let soll_ordner = kind_sddl(true).expect("folder");
    let soll_datei = kind_sddl(false).expect("file");
    assert_eq!(a.zum_setzen.len(), 8);
    for (p, s, wz) in a.gesetzt.clone() {
        let erwartet = if wz {
            ORDNER_RECHTE
        } else if a.bei(&p).attribute & ATTR_ORDNER != 0 {
            &soll_ordner
        } else {
            &soll_datei
        };
        assert_eq!(s, erwartet, "{p}");
    }
    // the opens for the change name the kind of the listing
    assert!(a.zum_setzen.contains(&(AW.to_owned(), true)));
    assert!(a.zum_setzen.contains(&(format!("{AW}\\bin"), true)));
    assert!(
        a.zum_setzen
            .contains(&(format!("{AW}\\bin\\wb.exe"), false))
    );
    // the content: the manifest and each file of it over the open that shares only reading; the old file is not hashed
    assert!(a.als_datei.contains(&format!("{AW}\\bin\\wb.exe")));
    assert!(a.als_datei.contains(&format!("{AW}\\manifest.json")));
    assert!(!a.als_datei.contains(&format!("{AW}\\lizenzen\\alt.txt")));
}

#[test]
fn angleichen_gibt_einer_alten_installation_die_neue_liste() {
    // an upgrade from a version before the two entries of the app containers: every list of the old version, the walk before
    // passes (owners only), and the folder and every entry below it carry the new lists afterwards
    let mut a = installiert();
    for (pfad, _) in alle_listen(&a) {
        let ordner = a.bei(&pfad).attribute & ATTR_ORDNER != 0;
        a.bei(&pfad).sddl = if pfad == AW {
            ALT_WURZEL
        } else if ordner {
            ALT_ORDNER
        } else {
            ALT_DATEI
        }
        .to_owned();
    }
    assert_eq!(pruefe(&mut a), Err(fehler(ORT, "liste", 0, Some(""))));
    assert_eq!(gleiche(&mut a), Ok(()));
    let listen = alle_listen(&a);
    assert_eq!(listen[0], (AW.to_owned(), ORDNER_RECHTE.to_owned()));
    for (pfad, sddl) in &listen[1..] {
        assert!(
            sddl.contains("AC)") && sddl.contains("S-1-15-2-2)"),
            "{pfad} {sddl}"
        );
        assert!(!sddl.contains("D:P"), "{pfad} {sddl}");
        let ordner = a.bei(pfad).attribute & ATTR_ORDNER != 0;
        assert_eq!(kind_pruefen(sddl, ordner), Ok(()), "{pfad}");
    }
}

#[test]
fn angleichen_ist_bei_einem_gleichen_baum_ohne_fehler() {
    // a later upgrade: the tree has the lists already
    let mut a = installiert();
    assert_eq!(gleiche(&mut a), Ok(()));
    let erst = alle_listen(&a);
    assert_eq!(gleiche(&mut a), Ok(()));
    assert_eq!(alle_listen(&a), erst);
    // the same after the measured case
    let mut b = nach_upgrade();
    assert_eq!(gleiche(&mut b), Ok(()));
    let erst = alle_listen(&b);
    assert_eq!(gleiche(&mut b), Ok(()));
    assert_eq!(alle_listen(&b), erst);
}

#[test]
fn angleichen_aendert_nichts_bei_einem_fremden_eintrag() {
    let fall = |vorbereiten: &dyn Fn(&mut Attrappe), schritt: &'static str, pfad: &str| {
        let mut a = nach_upgrade();
        vorbereiten(&mut a);
        let vorher = alle_listen(&a);
        assert_eq!(
            gleiche(&mut a),
            Err(fehler(ORT, schritt, 0, Some(pfad))),
            "{schritt} {pfad}"
        );
        assert_eq!(a.gesetzt, Vec::new(), "{schritt} {pfad}");
        assert_eq!(alle_listen(&a), vorher, "{schritt} {pfad}");
    };
    // a junction, seen in the listing
    fall(
        &|a| {
            let mut j = ordner_knoten(KOPIE_ORDNER);
            j.attribute = ATTR_ORDNER | ATTR_UMLENKUNG;
            a.setzen(&format!("{AW}\\bin\\j"), j);
        },
        "umgelenkt",
        "bin/j",
    );
    // a reparse point seen only at the open handle
    fall(
        &|a| {
            let k = a.bei(&format!("{AW}\\lizenzen\\alt.txt"));
            k.liste_attribute = Some(0x20);
            k.attribute = 0x20 | ATTR_UMLENKUNG;
        },
        "umgelenkt",
        "lizenzen/alt.txt",
    );
    // a hard link: a file with a second name
    fall(
        &|a| a.bei(&format!("{AW}\\lizenzen\\alt.txt")).verweise = 2,
        "verweis",
        "lizenzen/alt.txt",
    );
    // a file of a person
    fall(
        &|a| {
            a.bei(&format!("{AW}\\lizenzen\\alt.txt")).sddl =
                KOPIE_DATEI.replace("O:SY", &format!("O:{PERSON}"));
        },
        "besitzer",
        "lizenzen/alt.txt",
    );
    // a folder of a person, deeper
    fall(
        &|a| {
            let mut k = ordner_knoten(&KOPIE_ORDNER.replace("O:SY", &format!("O:{PERSON}")));
            k.kinder.insert(w("x"), datei_knoten(b"x"));
            a.setzen(&format!("{AW}\\lizenzen\\tief"), k);
        },
        "besitzer",
        "lizenzen/tief",
    );
    // listing and handle disagree on the kind
    fall(
        &|a| {
            let k = a.bei(&format!("{AW}\\lizenzen\\alt.txt"));
            k.attribute = ATTR_ORDNER;
            k.liste_attribute = Some(0x20);
        },
        "art",
        "lizenzen/alt.txt",
    );
    // a name the program never opens
    fall(
        &|a| a.setzen(&format!("{AW}\\bin\\a:b"), datei_knoten(b"x")),
        "name",
        "bin/a?b",
    );
    fall(
        &|a| {
            a.bei(&format!("{AW}\\bin"))
                .kinder
                .insert(vec![0xD800], datei_knoten(b"x"));
        },
        "name",
        "bin/?",
    );
}

#[test]
fn angleichen_braucht_den_ordner() {
    let mut a = leer();
    assert_eq!(
        ausfuehren(&mut a, Modus::Angleichen([0; 32]), &z()),
        Err(fehler(ORT, "fehlt", FEHLT_DATEI, Some("")))
    );
    let mut b = nach_upgrade();
    b.bei(AW).attribute = ATTR_ORDNER | ATTR_UMLENKUNG;
    assert_eq!(gleiche(&mut b), Err(fehler(ORT, "umgelenkt", 0, Some(""))));
    assert_eq!(b.gesetzt, Vec::new());
    let mut c = nach_upgrade();
    c.bei(AW).attribute = 0x20;
    assert_eq!(gleiche(&mut c), Err(fehler(ORT, "art", 0, Some(""))));
    assert_eq!(c.gesetzt, Vec::new());
    // the folders on the way are checked as by every mode
    let mut d = nach_upgrade();
    d.bei(PF).sddl = format!("O:{PERSON}D:(A;OICI;FA;;;{PERSON})");
    assert_eq!(
        gleiche(&mut d).map_err(|f| f.schritt),
        Err("eltern_besitzer")
    );
}

#[test]
fn angleichen_bricht_bei_jedem_gescheiterten_aufruf_ab() {
    let bin = format!("{AW}\\bin");
    let exe = format!("{AW}\\bin\\wb.exe");
    let m = format!("{AW}\\manifest.json");
    for (art, pfad, schritt) in [
        ("oeffnen_setzen", AW, "oeffnen"),
        ("oeffnen_setzen", bin.as_str(), "oeffnen"),
        ("oeffnen_setzen", exe.as_str(), "oeffnen"),
        ("setzen", AW, "setzen"),
        ("setzen", bin.as_str(), "setzen"),
        ("setzen", exe.as_str(), "setzen"),
        ("eintraege", AW, "liste"),
        ("eintraege", bin.as_str(), "liste"),
        ("info", AW, "info"),
        ("info", exe.as_str(), "info"),
        ("sddl", exe.as_str(), "sddl"),
        ("sddl", AW, "sddl"),
        ("oeffnen", exe.as_str(), "oeffnen"),
        ("oeffnen", bin.as_str(), "oeffnen"),
        ("hash", exe.as_str(), "hash"),
        ("lesen", m.as_str(), "lesen"),
    ] {
        let mut a = nach_upgrade();
        a.fehler.push((art, pfad.to_owned(), 1117));
        assert_eq!(
            gleiche(&mut a),
            Err(fehler(SYSTEMAUFRUF, schritt, 1117, None)),
            "{art} {pfad}"
        );
    }
}

#[test]
fn angleichen_prueft_das_ergebnis() {
    // the system keeps another list than the one set: the check after the change stops
    let mut a = nach_upgrade();
    a.setzen_verfaelschen = Some((
        format!("{AW}\\bin\\wb.exe"),
        KOPIE_DATEI
            .split("D:")
            .nth(1)
            .map(|d| format!("D:{d}"))
            .expect("dacl"),
    ));
    assert_eq!(
        gleiche(&mut a),
        Err(fehler(ORT, "liste", 0, Some("bin/wb.exe")))
    );
    let mut b = nach_upgrade();
    b.setzen_verfaelschen = Some((format!("{AW}\\lizenzen"), "D:P(A;OICI;FA;;;SY)".to_owned()));
    assert_eq!(
        gleiche(&mut b),
        Err(fehler(ORT, "liste", 0, Some("lizenzen")))
    );
    let mut c = nach_upgrade();
    c.setzen_verfaelschen = Some((AW.to_owned(), "O:SYG:SYD:P(A;OICI;FA;;;SY)".to_owned()));
    assert_eq!(gleiche(&mut c), Err(fehler(ORT, "besitzer", 0, Some(""))));
}

#[test]
fn angleichen_prueft_den_inhalt_gegen_die_msi() {
    // the manifest is not the one of the MSI (a user changed it under the older version)
    let mut a = nach_upgrade();
    let mut sha = manifest_sha(&mut a);
    sha[31] ^= 1;
    assert_eq!(
        ausfuehren(&mut a, Modus::Angleichen(sha), &z()),
        Err(fehler(ORT, "hash", 0, Some("manifest.json")))
    );
    // a file of the manifest that the installer left (changed in place, a higher version)
    let mut b = nach_upgrade();
    b.bei(&format!("{AW}\\bin\\wb.exe")).daten = b"programm wB".to_vec();
    assert_eq!(
        gleiche(&mut b),
        Err(fehler(ORT, "hash", 0, Some("bin/wb.exe")))
    );
    // the same size check
    let mut c = nach_upgrade();
    c.bei(&format!("{AW}\\bin\\wb.exe")).groesse = Some(1);
    assert_eq!(
        gleiche(&mut c),
        Err(fehler(ORT, "hash", 0, Some("bin/wb.exe")))
    );
    // a file of the manifest is missing, also with its folder
    let mut d = nach_upgrade();
    d.weg(&format!("{AW}\\bin\\wb.exe"));
    assert_eq!(
        gleiche(&mut d),
        Err(fehler(ORT, "fehlt", 0, Some("bin/wb.exe")))
    );
    let mut e = nach_upgrade();
    e.weg(&format!("{AW}\\lizenzen\\sbom.cdx.json"));
    e.weg(&format!("{AW}\\lizenzen"));
    assert_eq!(
        gleiche(&mut e),
        Err(fehler(ORT, "fehlt", 0, Some("lizenzen/sbom.cdx.json")))
    );
    // a folder at the path of a file
    let mut f = nach_upgrade();
    f.weg(&format!("{AW}\\bin\\wb.exe"));
    f.setzen(&format!("{AW}\\bin\\wb.exe"), ordner_knoten(KOPIE_ORDNER));
    assert_eq!(
        gleiche(&mut f),
        Err(fehler(ORT, "art", 0, Some("bin/wb.exe")))
    );
    // the manifest itself
    let mut g = nach_upgrade();
    g.weg(&format!("{AW}\\manifest.json"));
    assert_eq!(
        gleiche_mit(&mut g, [0; 32]),
        Err(fehler(ORT, "fehlt", 0, Some("manifest.json")))
    );
    let mut h = nach_upgrade();
    h.bei(&format!("{AW}\\manifest.json")).daten = b"{}".to_vec();
    let sha = manifest_sha(&mut h);
    assert_eq!(
        gleiche_mit(&mut h, sha),
        Err(fehler(ORT, "manifest", 0, Some("manifest.json")))
    );
}

fn gleiche_mit(a: &mut Attrappe, sha: [u8; 32]) -> Result<(), Fehler> {
    ausfuehren(a, Modus::Angleichen(sha), &z())
}

#[test]
fn angleichen_hat_die_grenzen_von_pruefen() {
    let p15 = kette("d", 15);
    let mut a = installiert_mit(&[(p15.as_str(), b"1")]);
    assert_eq!(gleiche(&mut a), Ok(()));
    let p16 = kette("d", 16);
    let mut b = installiert_mit(&[(p16.as_str(), b"1")]);
    assert_eq!(
        gleiche(&mut b).map_err(|f| (f.code, f.schritt)),
        Err((ORT, "zu_viele"))
    );
    let pfade: Vec<String> = (0..273).map(|i| kette(&format!("k{i}x"), 14)).collect();
    let dateien: Vec<(&str, &[u8])> = pfade.iter().map(|p| (p.as_str(), &b"1"[..])).collect();
    let mut c = installiert_mit(&dateien);
    assert_eq!(gleiche(&mut c), Ok(()));
    let mut mehr = dateien.clone();
    mehr.push(("z", b"1"));
    let mut d = installiert_mit(&mehr);
    assert_eq!(
        gleiche(&mut d).map_err(|f| (f.code, f.schritt)),
        Err((ORT, "zu_viele"))
    );
}

/// `--angleichen` on `a` with `sha` that must end before any list is set: no `setzen` call and every list as before.
fn ohne_setzen(a: &mut Attrappe, sha: [u8; 32]) -> Result<(), Fehler> {
    let vorher = alle_listen(a);
    let aus = gleiche_mit(a, sha);
    assert_eq!(a.gesetzt, Vec::new());
    assert_eq!(alle_listen(a), vorher);
    assert!(!a.folge.iter().any(|f| f.starts_with("setzen")));
    aus
}

#[test]
fn angleichen_prueft_den_inhalt_vor_jedem_setzen() {
    // the measured case: manifest.json changed under the older version; nothing is set, every list stays as it was
    let mut a = nach_upgrade();
    let mut sha = manifest_sha(&mut a);
    sha[0] ^= 0x80;
    assert_eq!(
        ohne_setzen(&mut a, sha),
        Err(fehler(ORT, "hash", 0, Some("manifest.json")))
    );
    assert_eq!(a.folge, vec![format!("lesen {AW}\\manifest.json")]);
    // a file of the manifest changed in place (a higher version the installer left), or with another size
    let mut b = nach_upgrade();
    b.bei(&format!("{AW}\\bin\\wb-plattform.exe")).daten = b"programm Plattform".to_vec();
    let sha = manifest_sha(&mut b);
    assert_eq!(
        ohne_setzen(&mut b, sha),
        Err(fehler(ORT, "hash", 0, Some("bin/wb-plattform.exe")))
    );
    assert_eq!(
        b.folge,
        vec![
            format!("lesen {AW}\\manifest.json"),
            format!("hash {AW}\\bin\\wb-plattform.exe"),
        ]
    );
    let mut c = nach_upgrade();
    c.bei(&format!("{AW}\\lizenzen\\sbom.cdx.json")).groesse = Some(3);
    let sha = manifest_sha(&mut c);
    assert_eq!(
        ohne_setzen(&mut c, sha),
        Err(fehler(ORT, "hash", 0, Some("lizenzen/sbom.cdx.json")))
    );
    // a file of the manifest is missing, a folder stands at its path, the manifest is missing or unreadable
    let mut d = nach_upgrade();
    d.weg(&format!("{AW}\\bin\\wb.exe"));
    let sha = manifest_sha(&mut d);
    assert_eq!(
        ohne_setzen(&mut d, sha),
        Err(fehler(ORT, "fehlt", 0, Some("bin/wb.exe")))
    );
    let mut e = nach_upgrade();
    e.weg(&format!("{AW}\\bin\\wb.exe"));
    e.setzen(&format!("{AW}\\bin\\wb.exe"), ordner_knoten(KOPIE_ORDNER));
    let sha = manifest_sha(&mut e);
    assert_eq!(
        ohne_setzen(&mut e, sha),
        Err(fehler(ORT, "art", 0, Some("bin/wb.exe")))
    );
    let mut f = nach_upgrade();
    f.weg(&format!("{AW}\\manifest.json"));
    assert_eq!(
        ohne_setzen(&mut f, [0; 32]),
        Err(fehler(ORT, "fehlt", 0, Some("manifest.json")))
    );
    let mut g = nach_upgrade();
    g.bei(&format!("{AW}\\manifest.json")).daten = b"{}".to_vec();
    let sha = manifest_sha(&mut g);
    assert_eq!(
        ohne_setzen(&mut g, sha),
        Err(fehler(ORT, "manifest", 0, Some("manifest.json")))
    );
    // a file of the manifest that cannot be opened, hashed or read ends the call; nothing is skipped
    let exe = format!("{AW}\\bin\\wb.exe");
    let m = format!("{AW}\\manifest.json");
    for (art, pfad, schritt) in [
        ("oeffnen_datei", exe.as_str(), "oeffnen"),
        ("oeffnen_datei", m.as_str(), "oeffnen"),
        ("hash", exe.as_str(), "hash"),
        ("lesen", m.as_str(), "lesen"),
    ] {
        let mut h = nach_upgrade();
        h.fehler.push((art, pfad.to_owned(), 5));
        let sha = manifest_sha(&mut h);
        assert_eq!(
            ohne_setzen(&mut h, sha),
            Err(fehler(SYSTEMAUFRUF, schritt, 5, None)),
            "{art} {pfad}"
        );
    }
}

#[test]
fn angleichen_liest_vor_dem_setzen_und_danach_noch_einmal() {
    let mut a = nach_upgrade();
    assert_eq!(gleiche(&mut a), Ok(()));
    let lesend = || {
        vec![
            format!("lesen {AW}\\manifest.json"),
            format!("hash {AW}\\bin\\wb-plattform.exe"),
            format!("hash {AW}\\bin\\wb.exe"),
            format!("hash {AW}\\lizenzen\\sbom.cdx.json"),
        ]
    };
    let gesetzt: Vec<String> = a
        .gesetzt
        .iter()
        .map(|(p, _, _)| format!("setzen {p}"))
        .collect();
    assert_eq!(gesetzt.len(), 8);
    let mut erwartet = lesend();
    erwartet.extend(gesetzt);
    erwartet.extend(lesend());
    assert_eq!(a.folge, erwartet);
}

#[test]
fn angleichen_prueft_den_inhalt_auch_nach_dem_setzen() {
    // a write between the first check and the setting: the check after the setting finds it
    let mut a = nach_upgrade();
    a.beim_setzen = Some((format!("{AW}\\bin\\wb.exe"), b"programm wB".to_vec()));
    assert_eq!(
        gleiche(&mut a),
        Err(fehler(ORT, "hash", 0, Some("bin/wb.exe")))
    );
    assert_eq!(a.gesetzt.len(), 8);
    assert_eq!(a.folge.last(), Some(&format!("hash {AW}\\bin\\wb.exe")));
}

#[test]
fn eine_datei_des_manifests_wird_am_griff_geprueft() {
    let wurzel: G = (b'C', vec![w("Program Files"), w("agent-workbench")]);
    let (groesse, sha) = (11, {
        let mut h = Sha256::default();
        h.dazu(b"programm wb");
        h.ende()
    });
    let mut a = installiert();
    assert_eq!(
        datei_pruefen(&mut a, &wurzel, "bin/wb.exe", groesse, &sha),
        Ok(())
    );
    assert_eq!(a.folge, vec![format!("hash {AW}\\bin\\wb.exe")]);
    // a reparse point at the handle of a folder on the way or of the file: umgelenkt, with the path of the step, never followed
    let mut b = installiert();
    b.bei(&format!("{AW}\\bin")).attribute = ATTR_ORDNER | ATTR_UMLENKUNG;
    assert_eq!(
        datei_pruefen(&mut b, &wurzel, "bin/wb.exe", groesse, &sha),
        Err(fehler(ORT, "umgelenkt", 0, Some("bin")))
    );
    assert_eq!(b.als_datei, Vec::<String>::new());
    let mut c = installiert();
    c.bei(&format!("{AW}\\bin\\wb.exe")).attribute = 0x20 | ATTR_UMLENKUNG;
    assert_eq!(
        datei_pruefen(&mut c, &wurzel, "bin/wb.exe", groesse, &sha),
        Err(fehler(ORT, "umgelenkt", 0, Some("bin/wb.exe")))
    );
    assert_eq!(c.folge, Vec::<String>::new());
    // a file on the way where a folder belongs, a file with a second name
    let mut d = installiert();
    d.bei(&format!("{AW}\\bin")).attribute = 0x20;
    assert_eq!(
        datei_pruefen(&mut d, &wurzel, "bin/wb.exe", groesse, &sha),
        Err(fehler(ORT, "art", 0, Some("bin")))
    );
    let mut e = installiert();
    e.bei(&format!("{AW}\\bin\\wb.exe")).verweise = 2;
    assert_eq!(
        datei_pruefen(&mut e, &wurzel, "bin/wb.exe", groesse, &sha),
        Err(fehler(ORT, "verweis", 0, Some("bin/wb.exe")))
    );
    assert_eq!(e.folge, Vec::<String>::new());
    // a folder on the way that cannot be looked at
    let mut f = installiert();
    f.fehler.push(("info", format!("{AW}\\bin"), 5));
    assert_eq!(
        datei_pruefen(&mut f, &wurzel, "bin/wb.exe", groesse, &sha),
        Err(fehler(SYSTEMAUFRUF, "info", 5, None))
    );
}

#[test]
fn der_inhalt_wird_vor_dem_setzen_auch_bei_alter_liste_gelesen() {
    // the manifest still has the list of the older version: the first check reads it, the walk after the setting checks it
    let mut a = nach_upgrade();
    assert!(
        a.bei(&format!("{AW}\\manifest.json"))
            .sddl
            .contains("0x1301bf;;;AU")
    );
    assert_eq!(gleiche(&mut a), Ok(()));
    // a reparse point at the manifest: umgelenkt in the walk before, nothing set
    let mut b = nach_upgrade();
    let k = b.bei(&format!("{AW}\\manifest.json"));
    k.liste_attribute = Some(0x20);
    k.attribute = 0x20 | ATTR_UMLENKUNG;
    let sha = manifest_sha(&mut b);
    assert_eq!(
        ohne_setzen(&mut b, sha),
        Err(fehler(ORT, "umgelenkt", 0, Some("manifest.json")))
    );
}

/// A folder below the product folder after an abort in the check after the setting (measured in the Windows VM, 08.12.2026): the
/// inherited entries of `ORDNER_RECHTE`, which the folder of the drive no longer explains.
const GEMISCHT_ORDNER: &str = "O:SYG:SYD:(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)(A;OICIID;0x1200a9;;;OW)";
/// A file after that abort: protected, the old entries explicit.
const GEMISCHT_DATEI: &str =
    "O:SYG:SYD:P(A;;0x1301bf;;;AU)(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;BU)";
/// The folder itself after the rollback of the MSI: the list of the drive again.
const GEMISCHT_WURZEL: &str = "O:SYG:SYD:(A;OICIID;FA;;;BA)(A;OICIID;FA;;;SY)(A;OICIID;0x1200a9;;;BU)(A;ID;0x1301bf;;;AU)(A;OICIIOID;SDGXGWGR;;;AU)";

#[test]
fn angleichen_gleicht_den_gemischten_stand_an() {
    // the next upgrade after such an abort: the owners are SYSTEM, the walk before passes, every list is set again
    let mut a = installiert();
    a.bei(AW).sddl = GEMISCHT_WURZEL.to_owned();
    a.bei(&format!("{AW}\\bin")).sddl = GEMISCHT_ORDNER.to_owned();
    a.bei(&format!("{AW}\\lizenzen")).sddl = GEMISCHT_ORDNER.to_owned();
    for p in [
        "bin\\wb.exe",
        "bin\\wb-plattform.exe",
        "lizenzen\\sbom.cdx.json",
    ] {
        a.bei(&format!("{AW}\\{p}")).sddl = GEMISCHT_DATEI.to_owned();
    }
    a.bei(&format!("{AW}\\manifest.json")).sddl = GEMISCHT_ORDNER.replace("OICIID", "ID");
    assert_eq!(gleiche(&mut a), Ok(()));
    let listen = alle_listen(&a);
    assert_eq!(listen[0], (AW.to_owned(), ORDNER_RECHTE.to_owned()));
    for (pfad, sddl) in &listen[1..] {
        assert!(!sddl.contains("AU"), "{pfad} {sddl}");
        assert!(!sddl.contains("D:P"), "{pfad} {sddl}");
        let ordner = a.bei(pfad).attribute & ATTR_ORDNER != 0;
        assert_eq!(kind_pruefen(sddl, ordner), Ok(()), "{pfad}");
    }
    assert_eq!(a.gesetzt.len(), listen.len());
}

#[test]
fn angleichen_haelt_bei_einer_fremden_datei_in_bin_und_lib() {
    // decision of the orchestrator, 18.12.2026, point 3: an entry below `bin\` or `lib\` that the manifest does not name stops the
    // upgrade with 71 before anything is set, whoever owns it (SYSTEM, the administrators); the lists stay as they were
    let fall = |vorbereiten: &dyn Fn(&mut Attrappe), pfad: &str| {
        let mut a = installiert_mit(&DATEIEN_MIT_LIB);
        vorbereiten(&mut a);
        let vorher = alle_listen(&a);
        assert_eq!(
            gleiche(&mut a),
            Err(fehler(ORT, "zusatz", 0, Some(pfad))),
            "{pfad}"
        );
        assert_eq!(a.gesetzt, Vec::new(), "{pfad}");
        assert_eq!(alle_listen(&a), vorher, "{pfad}");
    };
    // a library the package does not know, beside the programs, owner SYSTEM
    fall(
        &|a| a.setzen(&format!("{AW}\\bin\\version.dll"), datei_knoten(b"fremd")),
        "bin/version.dll",
    );
    // the same, owner the administrators
    fall(
        &|a| {
            let mut k = datei_knoten(b"fremd");
            k.sddl = KIND_DATEI.replace("O:SY", "O:BA");
            a.setzen(&format!("{AW}\\bin\\version.dll"), k);
        },
        "bin/version.dll",
    );
    // deeper below `lib\`, beside a script of the manifest
    fall(
        &|a| {
            a.setzen(
                &format!("{AW}\\lib\\gate\\fremd.js"),
                datei_knoten(b"fremd"),
            );
        },
        "lib/gate/fremd.js",
    );
    // a folder the manifest does not need, empty or not
    fall(
        &|a| a.setzen(&format!("{AW}\\bin\\neu"), ordner_knoten(KIND_ORDNER)),
        "bin/neu",
    );
    fall(
        &|a| {
            let mut k = ordner_knoten(KIND_ORDNER);
            k.kinder.insert(w("x.dll"), datei_knoten(b"x"));
            a.setzen(&format!("{AW}\\lib\\neu"), k);
        },
        "lib/neu",
    );
    // `lib\` itself, when the manifest names no file below it
    let mut a = installiert();
    a.setzen(&format!("{AW}\\lib"), ordner_knoten(KIND_ORDNER));
    assert_eq!(gleiche(&mut a), Err(fehler(ORT, "zusatz", 0, Some("lib"))));
    assert_eq!(a.gesetzt, Vec::new());
}

#[test]
fn angleichen_haelt_bei_einer_fremden_datei_nach_dem_setzen() {
    // a library put into `bin\` between the first check and the setting: the check after the setting finds it
    let mut a = installiert_mit(&DATEIEN_MIT_LIB);
    a.beim_setzen_neu = Some((format!("{AW}\\bin\\version.dll"), datei_knoten(b"fremd")));
    assert_eq!(
        gleiche(&mut a),
        Err(fehler(ORT, "zusatz", 0, Some("bin/version.dll")))
    );
    assert_ne!(a.gesetzt.len(), 0);
}

#[test]
fn angleichen_laesst_fremdes_ausserhalb_von_bin_und_lib() {
    // a file of the older version outside `bin\` and `lib\` stays allowed: the installer removes that version after the action
    let mut a = installiert_mit(&DATEIEN_MIT_LIB);
    a.setzen(&format!("{AW}\\lizenzen\\alt.txt"), datei_knoten(b"alt"));
    assert_eq!(gleiche(&mut a), Ok(()));
    // the tree of the manifest alone passes, with `lib\` and its folder
    let mut b = installiert_mit(&DATEIEN_MIT_LIB);
    assert_eq!(gleiche(&mut b), Ok(()));
    // `--pruefen` of a first installation refuses the same entry, as before
    let mut c = installiert_mit(&DATEIEN_MIT_LIB);
    c.setzen(&format!("{AW}\\bin\\version.dll"), datei_knoten(b"fremd"));
    assert_eq!(
        pruefe(&mut c),
        Err(fehler(ORT, "zusatz", 0, Some("bin/version.dll")))
    );
}

/// The check of `bin\` and `lib\` ([`zusatz_pruefen`]) called directly on the product folder of `a`, with the files `pfade` as the
/// manifest: the walks of `--angleichen` meet the same limits first, so only a direct call reaches its own.
fn zusatz_direkt(a: &mut Attrappe, pfade: &[String]) -> Result<(), (u8, &'static str)> {
    let griff: G = (b'C', vec![w("Program Files"), w("agent-workbench")]);
    let dateien: Dateien = pfade.iter().map(|p| (p.clone(), (1, [0; 32]))).collect();
    zusatz_pruefen(a, &griff, &dateien).map_err(|f| (f.code, f.schritt))
}

#[test]
fn zusatz_pruefen_hat_die_grenze_der_tiefe() {
    // `bin\` and 14 folders below it are 15 folders on the way to the file, as at --pruefen; one more is too deep
    let pfade = [format!("bin/{}", kette("d", 14))];
    let mut a = installiert_mit(&[(pfade[0].as_str(), b"1")]);
    assert_eq!(zusatz_direkt(&mut a, &pfade), Ok(()));
    let pfade = [format!("bin/{}", kette("d", 15))];
    let mut b = installiert_mit(&[(pfade[0].as_str(), b"1")]);
    assert_eq!(zusatz_direkt(&mut b, &pfade), Err((ORT, "zu_viele")));
}

#[test]
fn zusatz_pruefen_hat_die_grenze_der_eintraege() {
    // 4096 entries below `bin\` and `lib\` together pass, one more is too many
    let mut pfade: Vec<String> = (0..2048).map(|i| format!("bin/f{i}")).collect();
    pfade.extend((0..2048).map(|i| format!("lib/f{i}")));
    let dateien: Vec<(&str, &[u8])> = pfade.iter().map(|p| (p.as_str(), &b"1"[..])).collect();
    let mut a = installiert_mit(&dateien);
    assert_eq!(zusatz_direkt(&mut a, &pfade), Ok(()));
    pfade.push("lib/z".to_owned());
    let dateien: Vec<(&str, &[u8])> = pfade.iter().map(|p| (p.as_str(), &b"1"[..])).collect();
    let mut b = installiert_mit(&dateien);
    assert_eq!(zusatz_direkt(&mut b, &pfade), Err((ORT, "zu_viele")));
}

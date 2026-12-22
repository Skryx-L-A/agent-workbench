use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::huelle;
use crate::huelle::Stelle;

const PD: &str = "C:\\ProgramData";
const STELLE: &str = "C:\\ProgramData\\agent-workbench\\stelle";
const PERSON: &str = "S-1-5-21-1-2-3-1001";

fn einstellungen() -> Vec<u8> {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": []}],
        "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "mcp": {"tickets": {"inventar_freigegeben": true, "lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000, "einloesefrist_ms": 30000}}
    })
    .to_string()
    .into_bytes()
}

fn konfig(personen: &[&str]) -> Vec<u8> {
    let e: Vec<_> = personen
        .iter()
        .map(|s| json!({"sid": s, "appcontainer_sid": null}))
        .collect();
    json!({"fassung": 1, "erlaubt": {"kern": e, "hub": [], "mensch": e},
           "einstellungen": format!("{STELLE}\\einstellungen.json"), "schluessel_h1": format!("{STELLE}\\geheim\\h1"),
           "protokoll": format!("{STELLE}\\protokoll"), "personenbezug": format!("{STELLE}\\personen"),
           "vorgabe": format!("{STELLE}\\vorgabe.json")})
    .to_string()
    .into_bytes()
}

/// A store that gives one pseudonym for every person.
struct Fest;

impl Personenspeicher for Fest {
    fn pseudonym(&self, _kennung: &str, _jetzt_ms: i64) -> Option<String> {
        Some(format!("ps_{}", "ab".repeat(16)))
    }
}

/// The system of the tests: the calls in order, errors per call (`<name>` or `<name>:<path>`), the files by path, the own
/// folders that exist.
struct Probe {
    eigen: Sid,
    aufrufe: Mutex<Vec<String>>,
    fehler: BTreeMap<String, Fehler>,
    dateien: Mutex<BTreeMap<String, Vec<u8>>>,
    ordner: Mutex<BTreeSet<String>>,
    namen: Vec<String>,
    zufall: Option<[u8; 32]>,
    speicher_fehler: Option<&'static str>,
}

impl Probe {
    fn neu() -> Self {
        let mut dateien = BTreeMap::new();
        dateien.insert(format!("{STELLE}\\stelle.json"), konfig(&[PERSON]));
        dateien.insert(format!("{STELLE}\\einstellungen.json"), einstellungen());
        let ordner = [
            format!("{STELLE}\\protokoll"),
            format!("{STELLE}\\personen"),
            format!("{STELLE}\\geheim"),
        ];
        Self {
            eigen: Sid::aus_text(peerkanal::Sid::dienst("wb-stelle").expect("sid").als_str())
                .expect("sid"),
            aufrufe: Mutex::new(Vec::new()),
            fehler: BTreeMap::new(),
            dateien: Mutex::new(dateien),
            ordner: Mutex::new(ordner.into_iter().collect()),
            namen: Vec::new(),
            zufall: Some([5; 32]),
            speicher_fehler: None,
        }
    }

    fn mit_fehler(mut self, wo: &str, f: Fehler) -> Self {
        self.fehler.insert(wo.to_owned(), f);
        self
    }

    fn datei(self, pfad: &str, bytes: &[u8]) -> Self {
        self.dateien
            .lock()
            .expect("lock")
            .insert(pfad.to_owned(), bytes.to_vec());
        self
    }

    /// Records the call and gives its error, if one is set for the name or for the name with this path.
    fn ruf(&self, name: &str, pfad: Option<&Path>) -> Result<(), Fehler> {
        let mit = pfad.map(|p| format!("{name}:{}", p.to_string_lossy()));
        self.aufrufe
            .lock()
            .expect("lock")
            .push(mit.clone().unwrap_or_else(|| name.to_owned()));
        if let Some(f) = mit.as_ref().and_then(|m| self.fehler.get(m)) {
            return Err(*f);
        }
        self.fehler.get(name).map_or(Ok(()), |f| Err(*f))
    }

    fn lesen(&self, name: &str, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler> {
        self.ruf(name, Some(pfad))?;
        let mut b = self
            .dateien
            .lock()
            .expect("lock")
            .get(&pfad.to_string_lossy().into_owned())
            .cloned()
            .ok_or(Fehler::Fehlt)?;
        b.truncate(max + 1);
        Ok(b)
    }

    fn aufrufe(&self) -> Vec<String> {
        self.aufrufe.lock().expect("lock").clone()
    }
}

impl System for Probe {
    fn eigene_sid(&self) -> Result<Sid, Fehler> {
        self.ruf("eigene_sid", None)?;
        Ok(self.eigen.clone())
    }

    fn eltern(&self, pfad: &Path) -> Result<(), Fehler> {
        self.ruf("eltern", Some(pfad))
    }

    fn verwaltet_ordner(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
        assert_eq!(*leser, self.eigen);
        self.ruf("verwaltet_ordner", Some(pfad))
    }

    fn verwaltet_lesen(&self, pfad: &Path, leser: &Sid, max: usize) -> Result<Vec<u8>, Fehler> {
        assert_eq!(*leser, self.eigen);
        self.lesen("verwaltet_lesen", pfad, max)
    }

    fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
        assert_eq!(art, Art::Ordner);
        self.ruf("eigen", Some(pfad))?;
        let da = self
            .ordner
            .lock()
            .expect("lock")
            .contains(&pfad.to_string_lossy().into_owned());
        if da { Ok(()) } else { Err(Fehler::Fehlt) }
    }

    fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
        assert_eq!(art, Art::Ordner);
        // `Besteht` stands for a folder made between by another call: it exists afterwards
        let r = self.ruf("anlegen", Some(pfad));
        if matches!(r, Ok(()) | Err(Fehler::Besteht)) {
            self.ordner
                .lock()
                .expect("lock")
                .insert(pfad.to_string_lossy().into_owned());
        }
        r
    }

    fn eigen_lesen(&self, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler> {
        self.lesen("eigen_lesen", pfad, max)
    }

    fn eigen_schreiben(&self, pfad: &Path, bytes: &[u8]) -> Result<(), Fehler> {
        self.ruf("eigen_schreiben", Some(pfad))?;
        self.dateien
            .lock()
            .expect("lock")
            .insert(pfad.to_string_lossy().into_owned(), bytes.to_vec());
        Ok(())
    }

    fn zufall(&self) -> Zufall {
        let z = self.zufall;
        Box::new(move || z)
    }

    fn speicher(
        &self,
        ordner: &Path,
        zufall: Zufall,
        jetzt_ms: i64,
    ) -> Result<Arc<dyn Personenspeicher>, &'static str> {
        assert_eq!(zufall(), self.zufall);
        assert_eq!(jetzt_ms, LADEN);
        self.ruf("speicher", Some(ordner)).map_err(|_| "x")?;
        match self.speicher_fehler {
            Some(f) => Err(f),
            None => Ok(Arc::new(Fest)),
        }
    }

    fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler> {
        self.ruf("namen", Some(pfad))?;
        Ok(self.namen.clone())
    }

    fn kette_datei(&self, pfad: &Path, eigen: &Sid) -> Result<(), Fehler> {
        assert_eq!(*eigen, self.eigen);
        self.ruf("kette_datei", Some(pfad))
    }
}

const LADEN: i64 = 1_795_179_540_000;

fn start(p: &Probe) -> Result<Geladen, Abbruch> {
    starten(p, &Orte::unter(PD), LADEN)
}

#[test]
fn die_orte_liegen_unter_programmdaten() {
    for pd in [PD, "C:\\ProgramData\\"] {
        let o = Orte::unter(pd);
        assert_eq!(o.eltern, PathBuf::from("C:\\ProgramData\\agent-workbench"));
        assert_eq!(o.stelle, PathBuf::from(STELLE));
        assert_eq!(o.konfig(), PathBuf::from(format!("{STELLE}\\stelle.json")));
    }
}

#[test]
fn ein_guter_start_geht_die_schritte_in_ihrer_reihenfolge() {
    let mut p = Probe::new_mit_kette();
    p.namen.push("notiz.txt".to_owned());
    let g = start(&p).expect("start");
    assert!(!g.konfig.startform());
    assert_eq!(
        p.aufrufe(),
        [
            "eigene_sid".to_owned(),
            "eltern:C:\\ProgramData\\agent-workbench".to_owned(),
            format!("verwaltet_ordner:{STELLE}"),
            format!("verwaltet_lesen:{STELLE}\\stelle.json"),
            format!("eigen:{STELLE}\\protokoll"),
            format!("eigen:{STELLE}\\personen"),
            format!("eigen:{STELLE}\\geheim"),
            format!("verwaltet_lesen:{STELLE}\\einstellungen.json"),
            format!("eigen_lesen:{STELLE}\\geheim\\h1"),
            format!("eigen_schreiben:{STELLE}\\geheim\\h1"),
            format!("speicher:{STELLE}\\personen"),
            format!("verwaltet_lesen:{STELLE}\\vorgabe.json"),
            format!("namen:{STELLE}\\protokoll"),
            format!("kette_datei:{STELLE}\\protokoll\\stelle-2026-12.jsonl"),
            format!("kette_datei:{STELLE}\\protokoll\\STELLE.anker.JSONL"),
        ]
    );
    // the new key holds the randomness of the system
    assert_eq!(
        p.dateien
            .lock()
            .expect("lock")
            .get(&format!("{STELLE}\\geheim\\h1")),
        Some(&vec![5; 32])
    );
    // the state carries the store: a pseudonym comes from it
    let ordner = std::env::temp_dir().join(format!("swst{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("dir");
    let mut s = Stelle::neu(g.zustand, &ordner).expect("point");
    let a = s.ereignis(
        Aufrufer::Kern,
        huelle::rahmen_lesen(
            json!({"vorgang": "person.pseudonym", "eingabe": {"kennung": "sid-s-1-5-21-1-2-3-1001"}})
                .to_string()
                .as_bytes(),
        )
        .expect("frame"),
        LADEN + 1,
    );
    let a: serde_json::Value = serde_json::from_slice(&a).expect("answer");
    assert_eq!(a["pseudonym"], format!("ps_{}", "ab".repeat(16)));
    let _ = std::fs::remove_dir_all(&ordner);
}

impl Probe {
    fn new_mit_kette() -> Self {
        let mut p = Self::neu();
        p.namen = vec![
            "stelle-2026-12.jsonl".to_owned(),
            "STELLE.anker.JSONL".to_owned(),
        ];
        p
    }
}

#[test]
fn jeder_schritt_endet_mit_seinem_code() {
    let f = |wo: &str, fehler: Fehler| start(&Probe::neu().mit_fehler(wo, fehler)).err();
    let unsicher = Some((78, "konfig_unsicher"));
    assert_eq!(f("eigene_sid", Fehler::System), unsicher);
    assert_eq!(f("eltern", Fehler::Offen), unsicher);
    assert_eq!(f("verwaltet_ordner", Fehler::Fremd), unsicher);
    assert_eq!(
        f(
            &format!("verwaltet_lesen:{STELLE}\\stelle.json"),
            Fehler::Offen
        ),
        unsicher
    );
    let ordner = Some((78, "ordner_unsicher"));
    for o in ["protokoll", "personen", "geheim"] {
        assert_eq!(
            f(&format!("eigen:{STELLE}\\{o}"), Fehler::Offen),
            ordner,
            "{o}"
        );
    }
    assert_eq!(
        f(
            &format!("verwaltet_lesen:{STELLE}\\einstellungen.json"),
            Fehler::Offen
        ),
        Some((78, "datei_unsicher"))
    );
    let schluessel = Some((78, "schluessel_ungueltig"));
    assert_eq!(f("eigen_lesen", Fehler::Offen), schluessel);
    assert_eq!(f("eigen_schreiben", Fehler::Besteht), schluessel);
    assert_eq!(f("namen", Fehler::Os(5)), Some((78, "protokoll_gebrochen")));
    // the default of the admins ends nothing: without it there are no rules
    assert!(
        start(&Probe::neu().mit_fehler(
            &format!("verwaltet_lesen:{STELLE}\\vorgabe.json"),
            Fehler::Offen
        ))
        .is_ok()
    );
    // a file of the chain with another list
    let p = Probe::new_mit_kette().mit_fehler(
        &format!("kette_datei:{STELLE}\\protokoll\\STELLE.anker.JSONL"),
        Fehler::Offen,
    );
    assert_eq!(start(&p).err(), Some((78, "protokoll_gebrochen")));
    // the store gives its own code
    let mut p = Probe::neu();
    p.speicher_fehler = Some("speicher_im_repo");
    assert_eq!(start(&p).err(), Some((78, "speicher_im_repo")));
}

#[test]
fn konfiguration_und_einstellungen_in_ihrer_form() {
    let k = format!("{STELLE}\\stelle.json");
    // the form of 16.4
    let p = Probe::neu().datei(&k, b"{}");
    assert_eq!(start(&p).err(), Some((78, "konfig_ungueltig")));
    // one byte past the limit is not read
    let mut lang = konfig(&[PERSON]);
    lang.resize(KONFIG_MAX + 1, b' ');
    assert_eq!(
        start(&Probe::neu().datei(&k, &lang)).err(),
        Some((78, "konfig_ungueltig"))
    );
    // an own folder outside `stelle`
    let mut v: serde_json::Value = serde_json::from_slice(&konfig(&[PERSON])).expect("json");
    v["protokoll"] = json!("C:\\ProgramData\\agent-workbench\\protokoll");
    let p = Probe::neu().datei(&k, v.to_string().as_bytes());
    assert_eq!(start(&p).err(), Some((78, "konfig_ungueltig")));
    // invalid settings give the code of `laden`
    let e = format!("{STELLE}\\einstellungen.json");
    let erwartet = laden(b"{}", LADEN, Box::new(PrueferH1::neu([0; 32])))
        .err()
        .map(|c| (78, Code::code(c)));
    assert!(erwartet.is_some());
    assert_eq!(start(&Probe::neu().datei(&e, b"{}")).err(), erwartet);
    // settings one byte past their limit
    let mut gross = einstellungen();
    gross.resize(EINSTELLUNGEN_MAX + 1, b' ');
    assert_eq!(
        start(&Probe::neu().datei(&e, &gross)).err(),
        Some((78, "datei_unsicher"))
    );
    // exactly the limit is read and reaches `laden`, which has its own smaller limit
    let mut genau = einstellungen();
    genau.resize(EINSTELLUNGEN_MAX, b' ');
    let erwartet = laden(&genau, LADEN, Box::new(PrueferH1::neu([0; 32])))
        .err()
        .map(|c| (78, Code::code(c)));
    assert!(erwartet.is_some_and(|e| e.1 != "datei_unsicher"));
    assert_eq!(start(&Probe::neu().datei(&e, &genau)).err(), erwartet);
    // the start form loads too
    let p = Probe::neu().datei(&k, &konfig(&[]));
    assert!(start(&p).expect("start form").konfig.startform());
}

#[test]
fn der_schluessel_ist_genau_32_byte_oder_wird_neu_angelegt() {
    let h1 = format!("{STELLE}\\geheim\\h1");
    // an existing key is read and not written again
    let p = Probe::neu().datei(&h1, &[7; 32]);
    assert!(start(&p).is_ok());
    assert!(!p.aufrufe().iter().any(|a| a.starts_with("eigen_schreiben")));
    assert_eq!(schluessel(&p, Path::new(&h1)), Ok([7; 32]));
    for n in [31, 33] {
        let p = Probe::neu().datei(&h1, &vec![7; n]);
        assert_eq!(start(&p).err(), Some((78, "schluessel_ungueltig")), "{n}");
    }
    // no randomness, no key
    let mut p = Probe::neu();
    p.zufall = None;
    assert_eq!(start(&p).err(), Some((78, "schluessel_ungueltig")));
}

#[test]
fn ein_fehlender_eigener_ordner_wird_angelegt() {
    let p = Probe::neu();
    p.ordner.lock().expect("lock").clear();
    assert!(start(&p).is_ok());
    let a = p.aufrufe();
    for o in ["protokoll", "personen", "geheim"] {
        let pfad = format!("{STELLE}\\{o}");
        let eigen = format!("eigen:{pfad}");
        let anlegen = format!("anlegen:{pfad}");
        assert_eq!(a.iter().filter(|x| **x == eigen).count(), 2, "{o}");
        assert_eq!(a.iter().filter(|x| **x == anlegen).count(), 1, "{o}");
    }
    // an entry made between is no error; any other error of the making is
    let p = Probe::neu().mit_fehler("anlegen", Fehler::Besteht);
    p.ordner.lock().expect("lock").clear();
    assert!(start(&p).is_ok());
    // the second check counts: a folder that is not own after the making ends the start
    let p = Probe::neu().mit_fehler(&format!("eigen:{STELLE}\\personen"), Fehler::Fehlt);
    assert_eq!(start(&p).err(), Some((78, "ordner_unsicher")));
    let p = Probe::neu().mit_fehler("anlegen", Fehler::Os(5));
    p.ordner.lock().expect("lock").clear();
    assert_eq!(start(&p).err(), Some((78, "ordner_unsicher")));
}

#[test]
fn eigene_ordner_liegen_direkt_in_stelle() {
    let lies = |aendern: &dyn Fn(&mut serde_json::Value)| {
        let mut v: serde_json::Value = serde_json::from_slice(&konfig(&[PERSON])).expect("json");
        aendern(&mut v);
        let k = konfig_lesen_windows(v.to_string().as_bytes()).expect("form");
        eigene_ordner(&k, Path::new(STELLE))
    };
    assert_eq!(
        lies(&|_| {}),
        Ok([
            PathBuf::from(format!("{STELLE}\\protokoll")),
            PathBuf::from(format!("{STELLE}\\personen")),
            PathBuf::from(format!("{STELLE}\\geheim")),
        ])
    );
    // the comparison does not tell case apart
    assert!(
        lies(&|v| v["protokoll"] = json!("C:\\PROGRAMDATA\\Agent-Workbench\\STELLE\\p")).is_ok()
    );
    for (k, w) in [
        (
            "protokoll",
            "C:\\ProgramData\\agent-workbench\\stelle\\a\\protokoll",
        ),
        (
            "personenbezug",
            "C:\\ProgramData\\agent-workbench\\personen",
        ),
        (
            "schluessel_h1",
            "C:\\ProgramData\\agent-workbench\\stelle\\h1",
        ),
        (
            "schluessel_h1",
            "C:\\ProgramData\\agent-workbench\\stelle\\a\\b\\h1",
        ),
    ] {
        assert_eq!(
            lies(&|v| v[k] = json!(w)).err(),
            Some("konfig_ungueltig"),
            "{k} {w}"
        );
    }
}

#[test]
fn nur_dateien_der_kette_zaehlen() {
    for gut in [
        "stelle-2026-12.jsonl",
        "stelle.anker.jsonl",
        "STELLE-1.JSONL",
    ] {
        assert!(kettendatei(gut), "{gut}");
    }
    for nein in [
        "stelle-2026-12.json",
        "halter.jsonl",
        "xstelle.jsonl",
        "stelle.jsonl.neu",
    ] {
        assert!(!kettendatei(nein), "{nein}");
    }
    assert_eq!(hoechstens(vec![1; 3], 3), Some(vec![1; 3]));
    assert_eq!(hoechstens(vec![1; 4], 3), None);
}

#[test]
fn jede_pipe_ohne_prozesspflicht_und_ohne_unix_ort() {
    let mut v: serde_json::Value = serde_json::from_slice(&konfig(&[PERSON])).expect("json");
    v["erlaubt"]["hub"] = json!([{"sid": "S-1-5-80-1-2-3-4-5", "appcontainer_sid": null}]);
    let k = konfig_lesen_windows(v.to_string().as_bytes()).expect("form");
    let vs = vorgaben(&k).expect("pipes");
    let namen: Vec<(Aufrufer, &str)> = vs.iter().map(|(a, n, _)| (*a, *n)).collect();
    assert_eq!(
        namen,
        [
            (Aufrufer::Kern, "stelle-kern"),
            (Aufrufer::Hub, "stelle-hub"),
            (Aufrufer::Mensch, "stelle-mensch")
        ]
    );
    for (i, (_, name, v)) in vs.iter().enumerate() {
        assert_eq!(v.name.als_str(), *name);
        assert!(!v.prozess_pflicht, "{name}");
        assert_eq!(v.instanzen, 8);
        assert_eq!(v.hallo_frist, Duration::from_secs(2));
        assert!(v.job.is_none() && v.unix.is_none());
        assert_eq!(v.erlaubt, k.erlaubnisse(i).expect("permissions"));
    }
    // without hub there is no pipe `stelle-hub`; the start form has none
    let k = konfig_lesen_windows(&konfig(&[PERSON])).expect("form");
    assert_eq!(vorgaben(&k).expect("pipes").len(), 2);
    let k = konfig_lesen_windows(&konfig(&[])).expect("form");
    assert!(vorgaben(&k).expect("pipes").is_empty());
    assert!(vorgabe("Kein Name", Vec::new()).is_err());
}

#[test]
fn die_firmenvorgabe_liegt_unter_admin_der_ebene() {
    assert_eq!(
        Orte::unter(PD).firmenvorgabe(),
        PathBuf::from("C:\\ProgramData\\agent-workbench\\admin\\firmenvorgabe.json")
    );
}

#[test]
fn die_aufbewahrung_unter_windows_folgt_der_firmenvorgabe() {
    use regelebenen::vorgabe::{Vorgabefehler, laden};
    let vorgabe = |werte: serde_json::Value| {
        laden(
            serde_json::to_vec(
                &json!({"admins": ["konto-admin"], "leseklassen": [], "werte": werte}),
            )
            .expect("bytes")
            .as_slice(),
        )
        .expect("form")
    };
    // no file: the default; a file that is not safe or not in form: 0, nothing goes
    assert_eq!(aufbewahrung_aus(Ok(None)), 365);
    assert_eq!(aufbewahrung_aus(Err(Vorgabefehler::DateiUnsicher)), 0);
    assert_eq!(aufbewahrung_aus(Err(Vorgabefehler::Ladefehler)), 0);
    // the value of the company, else the default
    assert_eq!(aufbewahrung_aus(Ok(Some(vorgabe(json!({}))))), 365);
    assert_eq!(
        aufbewahrung_aus(Ok(Some(vorgabe(
            json!({"protokoll.aufbewahrung_tage": 30})
        )))),
        30
    );
    assert_eq!(
        aufbewahrung_aus(Ok(Some(vorgabe(json!({"protokoll.aufbewahrung_tage": 0}))))),
        0
    );
}

#[test]
fn ein_wert_ausserhalb_der_grenze_loescht_nichts() {
    use serde_json::Value;
    assert_eq!(huelle::aufbewahrung_wert(None), 365);
    assert_eq!(huelle::aufbewahrung_wert(Some(&json!(36_500))), 36_500);
    assert_eq!(huelle::aufbewahrung_wert(Some(&json!(36_501))), 0);
    assert_eq!(huelle::aufbewahrung_wert(Some(&json!(-1))), 0);
    assert_eq!(huelle::aufbewahrung_wert(Some(&json!("30"))), 0);
    assert_eq!(huelle::aufbewahrung_wert(Some(&Value::Null)), 0);
}

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

use super::*;

/// A folder in memory: the files by name, the names of the writes in order, the count of taken locks, and errors to give.
#[derive(Default)]
struct Probe {
    dateien: Mutex<BTreeMap<String, Vec<u8>>>,
    neue: Mutex<Vec<String>>,
    sperren: AtomicUsize,
    sperre_da: Mutex<bool>,
    lesen_fehler: Option<&'static str>,
    ersetzen_fehler: Option<&'static str>,
    sperre_fehler: Option<&'static str>,
}

impl Probe {
    fn datei(&self, name: &str) -> Option<Vec<u8>> {
        self.dateien.lock().expect("lock").get(name).cloned()
    }

    fn setzen(&self, name: &str, bytes: &[u8]) {
        self.dateien
            .lock()
            .expect("lock")
            .insert(name.to_owned(), bytes.to_vec());
    }
}

impl Ablage for Arc<Probe> {
    type Sperre = ();

    fn lesen(&self, name: &str, max: usize) -> Result<Option<Vec<u8>>, &'static str> {
        if let Some(f) = self.lesen_fehler {
            return Err(f);
        }
        // the stand-in gives at most max + 1 bytes, as the system part does
        Ok(self.datei(name).map(|mut b| {
            b.truncate(max + 1);
            b
        }))
    }

    fn ersetzen(&self, name: &str, neu: &str, bytes: &[u8]) -> Result<(), &'static str> {
        if let Some(f) = self.ersetzen_fehler {
            return Err(f);
        }
        self.neue.lock().expect("lock").push(neu.to_owned());
        self.setzen(name, bytes);
        Ok(())
    }

    fn sperre_anlegen(&self) -> Result<(), &'static str> {
        if let Some(f) = self.sperre_fehler {
            return Err(f);
        }
        *self.sperre_da.lock().expect("lock") = true;
        Ok(())
    }

    fn sperren(&self) -> Result<(), &'static str> {
        if !*self.sperre_da.lock().expect("lock") {
            return Err(fehler::UNSICHER);
        }
        self.sperren.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// A valid canonical `zuordnung.json` of exactly `laenge` bytes: one person `x` with one text of `y`.
fn zuordnung_der_laenge(laenge: usize) -> Vec<u8> {
    let kopf = format!(
        "{{\"fassung\":1,\"personen\":{{\"x\":{{\"geheimnis\":\"{}\",\"seit_ms\":1,\"texte\":{{\"t\":\"",
        "0a".repeat(32)
    );
    let fuss = "\"}}}}\n";
    let mut t = kopf.into_bytes();
    t.resize(laenge - fuss.len(), b'y');
    t.extend_from_slice(fuss.as_bytes());
    t
}

fn zaehlend() -> Zufall {
    let n = Arc::new(AtomicU8::new(1));
    Box::new(move || Some([n.fetch_add(1, Ordering::SeqCst); 32]))
}

fn fest(wert: u8) -> Zufall {
    Box::new(move || Some([wert; 32]))
}

#[test]
fn ein_neuer_speicher_bekommt_schluessel_und_leere_zuordnung() {
    let p = Arc::new(Probe::default());
    let s = SpeicherAuf::oeffnen(Arc::clone(&p), zaehlend(), 1000).expect("open");
    let schluessel = p.datei("schluessel.json").expect("key file");
    let wert = "01".repeat(32);
    assert_eq!(
        schluessel,
        format!("{{\"fassung\":1,\"schluessel\":[{{\"ab_ms\":1000,\"wert\":\"{wert}\"}}]}}\n")
            .into_bytes()
    );
    assert_eq!(
        p.datei("zuordnung.json"),
        Some(b"{\"fassung\":1,\"personen\":{}}\n".to_vec())
    );
    // each write through a new file `.<name>.<16 hex>` of fresh randomness
    assert_eq!(
        *p.neue.lock().expect("lock"),
        [
            ".schluessel.json.0202020202020202",
            ".zuordnung.json.0303030303030303"
        ]
    );
    assert!(*p.sperre_da.lock().expect("lock"));
    // the first person is new, the second call finds it; each under the lock
    let (ps, neu) = s.person("sid-s-1-5-21-1-2-3-4", 2000).expect("person");
    assert!(neu);
    assert_eq!(ps, pseudonym(&[1; 32], &[4; 32]));
    assert_eq!(
        s.person("sid-s-1-5-21-1-2-3-4", 3000),
        Ok((ps.clone(), false))
    );
    assert_eq!(p.sperren.load(Ordering::SeqCst), 2);
    assert_eq!(s.pseudonym("sid-s-1-5-21-1-2-3-4", 4000), Some(ps));
    let z = String::from_utf8(p.datei("zuordnung.json").expect("file")).expect("utf8");
    assert!(z.contains("\"seit_ms\":2000"), "{z}");
    // a second store over the same folder reads the same key
    let zweiter = SpeicherAuf::oeffnen(Arc::clone(&p), zaehlend(), 5000).expect("open again");
    assert_eq!(zweiter.schluessel, [1; 32]);
    assert_eq!(s.pseudonym("kein platz", 1), None);
}

#[test]
fn eine_datei_allein_oder_eine_ungueltige_startet_nicht() {
    let gut = Arc::new(Probe::default());
    drop(SpeicherAuf::oeffnen(Arc::clone(&gut), zaehlend(), 1).expect("open"));
    let schluessel = gut.datei("schluessel.json").expect("key");
    let zuordnung = gut.datei("zuordnung.json").expect("map");
    let mit = |s: Option<&[u8]>, z: Option<&[u8]>| {
        let p = Arc::new(Probe::default());
        if let Some(s) = s {
            p.setzen("schluessel.json", s);
        }
        if let Some(z) = z {
            p.setzen("zuordnung.json", z);
        }
        SpeicherAuf::oeffnen(p, zaehlend(), 1).err()
    };
    let leer: &[u8] = b"{}\n";
    assert_eq!(
        mit(None, Some(zuordnung.as_slice())),
        Some(fehler::SCHLUESSEL_FEHLT)
    );
    assert_eq!(
        mit(Some(schluessel.as_slice()), None),
        Some(fehler::ZUORDNUNG_FEHLT)
    );
    assert_eq!(
        mit(Some(schluessel.as_slice()), Some(zuordnung.as_slice())),
        None
    );
    assert_eq!(
        mit(Some(leer), Some(zuordnung.as_slice())),
        Some(fehler::UNGUELTIG)
    );
    assert_eq!(
        mit(Some(schluessel.as_slice()), Some(leer)),
        Some(fehler::UNGUELTIG)
    );
    // a valid assignment of exactly the limit is read; one byte more is invalid
    let genau = zuordnung_der_laenge(ZUORDNUNG_MAX);
    assert_eq!(
        mit(Some(schluessel.as_slice()), Some(genau.as_slice())),
        None
    );
    let lang = zuordnung_der_laenge(ZUORDNUNG_MAX + 1);
    assert_eq!(
        mit(Some(schluessel.as_slice()), Some(lang.as_slice())),
        Some(fehler::UNGUELTIG)
    );
    let mut lang = schluessel.clone();
    lang.resize(SCHLUESSEL_MAX + 1, b' ');
    assert_eq!(
        mit(Some(lang.as_slice()), Some(zuordnung.as_slice())),
        Some(fehler::UNGUELTIG)
    );
}

#[test]
fn jeder_fehler_der_ablage_kommt_durch() {
    let mit = |p: Probe| SpeicherAuf::oeffnen(Arc::new(p), zaehlend(), 1).err();
    assert_eq!(
        mit(Probe {
            lesen_fehler: Some(fehler::UNSICHER),
            ..Probe::default()
        }),
        Some(fehler::UNSICHER)
    );
    assert_eq!(
        mit(Probe {
            ersetzen_fehler: Some(fehler::IO),
            ..Probe::default()
        }),
        Some(fehler::IO)
    );
    assert_eq!(
        mit(Probe {
            sperre_fehler: Some(fehler::UNSICHER),
            ..Probe::default()
        }),
        Some(fehler::UNSICHER)
    );
    // no randomness: no key
    let p = Arc::new(Probe::default());
    assert_eq!(
        SpeicherAuf::oeffnen(p, Box::new(|| None), 1).err(),
        Some(fehler::IO)
    );
}

#[test]
fn eine_neue_person_braucht_ein_neues_geheimnis_und_platz() {
    // the randomness gives the key's value again as the secret of the person: that secret is new, so it passes
    let p = Arc::new(Probe::default());
    let s = SpeicherAuf::oeffnen(Arc::clone(&p), fest(7), 1).expect("open");
    let (a, neu) = s.person("a", 2).expect("first");
    assert!(neu);
    // the same randomness for a second person gives a secret that exists
    assert_eq!(s.person("b", 3), Err("geheimnis_doppelt"));
    assert_eq!(s.person("a", 4), Ok((a, false)));
    // a wrong identifier is refused before the lock
    let vorher = p.sperren.load(Ordering::SeqCst);
    assert_eq!(s.person("A B", 5), Err("feld_ungueltig:kennung"));
    assert_eq!(p.sperren.load(Ordering::SeqCst), vorher);
    // the assignment is gone: no pseudonym
    p.dateien.lock().expect("lock").remove("zuordnung.json");
    assert_eq!(s.person("a", 6), Err(fehler::ZUORDNUNG_FEHLT));
    // a full store takes nobody new
    let p = Arc::new(Probe::default());
    let s = SpeicherAuf::oeffnen(Arc::clone(&p), zaehlend(), 1).expect("open");
    // the new person adds 110 bytes: 109 bytes of room are too few, 110 are enough
    p.setzen("zuordnung.json", &zuordnung_der_laenge(ZUORDNUNG_MAX - 109));
    assert_eq!(s.person("neu", 2), Err(fehler::VOLL));
    p.setzen("zuordnung.json", &zuordnung_der_laenge(ZUORDNUNG_MAX - 110));
    assert!(s.person("neu", 2).expect("room").1);
    assert_eq!(
        p.datei("zuordnung.json").map(|b| b.len()),
        Some(ZUORDNUNG_MAX)
    );
    // no randomness for the secret
    let p = Arc::new(Probe::default());
    let n = Arc::new(AtomicU8::new(0));
    let zufall: Zufall =
        Box::new(move || (n.fetch_add(1, Ordering::SeqCst) < 3).then_some([9; 32]));
    let s = SpeicherAuf::oeffnen(Arc::clone(&p), zufall, 1).expect("open");
    assert_eq!(s.person("a", 2), Err(fehler::IO));
}

#[test]
fn ohne_sperre_gibt_es_kein_pseudonym() {
    let p = Arc::new(Probe::default());
    let s = SpeicherAuf::oeffnen(Arc::clone(&p), zaehlend(), 1).expect("open");
    *p.sperre_da.lock().expect("lock") = false;
    assert_eq!(s.person("a", 2), Err(fehler::UNSICHER));
}

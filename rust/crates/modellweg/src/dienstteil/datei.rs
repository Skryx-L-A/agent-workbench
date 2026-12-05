//! The files of the chain that the service part writes under Windows (contract 8, section 17a.10, point 7, and 17a.9, question 3):
//! the person may write into the same folder, so every file is taken over a check that follows no reparse point and looks at the
//! open handle (the file is inside the folder, not redirected, with exactly one link). The checks themselves are calls of the
//! system (`winsys::protokoll_datei_oeffnen` and `protokoll_datei_anlegen`, which [`Dienstoeffner`] gets as two functions); this
//! module holds the order around them, the way into the writer of contract 5 (`formate::kette::Oeffner`), the mapping of the
//! errors of `winsys` ([`lage`]) and of a refusal, and is pure.
//!
//! The anchor file (the lock): open the existing file; if it is missing, make it with `CREATE_NEW`; if that fails because it
//! exists meanwhile, open it once more. A month file: made with `CREATE_NEW` when the writer finds none (and opened when it
//! exists meanwhile), else opened. A missing file or folder ends the write as `mw.protokoll_fehlt`; every other refusal of the two
//! functions ends it before a byte is written, as `mw.protokoll_fremd` (fail closed).

use std::cell::Cell;
use std::fs::File;
use std::io;
use std::path::Path;

use formate::kette::{self, Oeffner};
use serde_json::Value;
use winsys::Zugriff;

use super::verbindung::Schreibfehler;
use crate::protokoll::{KopfZeile, QUELLE, zeile_kopf};

/// The outcome of one call of the system on a file of the chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dateilage {
    /// The file does not exist.
    Fehlt,
    /// The file exists (only when it is made with `CREATE_NEW`).
    Besteht,
    /// A reparse point, a final path outside the folder, or more than one link.
    Umgelenkt,
    /// Another owner or another list.
    Fremd,
    /// Any other fault.
    Fehler,
}

/// The outcome of a call of `winsys` on a file of the chain: `Fehlt` and `Besteht` steer the order, `Umgelenkt`, `Fremd` and
/// `Offen` (another list) are refusals, every other error closes as a fault of the system.
#[must_use]
pub fn lage(fehler: winsys::Fehler) -> Dateilage {
    match fehler {
        winsys::Fehler::Fehlt => Dateilage::Fehlt,
        winsys::Fehler::Besteht => Dateilage::Besteht,
        winsys::Fehler::Umgelenkt => Dateilage::Umgelenkt,
        winsys::Fehler::Fremd | winsys::Fehler::Offen => Dateilage::Fremd,
        _ => Dateilage::Fehler,
    }
}

/// One file that may be missing: `oeffnen`, then for a missing file `anlegen`, then for a file made meanwhile `oeffnen` once more.
///
/// # Errors
/// The first outcome that is no handle and not one of these steps.
pub fn nehmen<G>(
    oeffnen: impl Fn() -> Result<G, Dateilage>,
    anlegen: impl FnOnce() -> Result<G, Dateilage>,
) -> Result<G, Dateilage> {
    match oeffnen() {
        Err(Dateilage::Fehlt) => match anlegen() {
            Err(Dateilage::Besteht) => oeffnen(),
            anders => anders,
        },
        anders => anders,
    }
}

/// The way of opening of the service: `oeffnen` opens an existing file of the chain, `anlegen` makes a new one with `CREATE_NEW`;
/// both get the rights the file is opened with and check the open file. It remembers whether it refused a file.
pub struct Dienstoeffner<O, A> {
    oeffnen: O,
    anlegen: A,
    abgelehnt: Cell<bool>,
}

impl<O, A> Dienstoeffner<O, A>
where
    O: Fn(&Path, Zugriff) -> Result<File, Dateilage>,
    A: Fn(&Path, Zugriff) -> Result<File, Dateilage>,
{
    /// The way with the two calls of the system.
    #[must_use]
    pub fn neu(oeffnen: O, anlegen: A) -> Self {
        Self {
            oeffnen,
            anlegen,
            abgelehnt: Cell::new(false),
        }
    }

    /// Whether a file was refused since the start (a missing file is no refusal).
    #[must_use]
    pub fn abgelehnt(&self) -> bool {
        self.abgelehnt.get()
    }

    fn ergebnis(&self, r: Result<File, Dateilage>) -> io::Result<File> {
        r.map_err(|lage| {
            if lage == Dateilage::Fehlt {
                // a missing file or folder is a fault of writing, no refusal
                return io::Error::from(io::ErrorKind::NotFound);
            }
            self.abgelehnt.set(true);
            io::Error::other(format!("{lage:?}"))
        })
    }
}

impl<O, A> Oeffner for Dienstoeffner<O, A>
where
    O: Fn(&Path, Zugriff) -> Result<File, Dateilage>,
    A: Fn(&Path, Zugriff) -> Result<File, Dateilage>,
{
    fn sperre(&self, pfad: &Path) -> io::Result<File> {
        self.ergebnis(nehmen(
            || (self.oeffnen)(pfad, Zugriff::Sperre),
            || (self.anlegen)(pfad, Zugriff::Sperre),
        ))
    }

    fn monat_anhaengen(&self, pfad: &Path, neu: bool) -> io::Result<File> {
        // a new month file that exists meanwhile is opened, with the same checks
        self.ergebnis(if neu {
            match (self.anlegen)(pfad, Zugriff::Anhaengen) {
                Err(Dateilage::Besteht) => (self.oeffnen)(pfad, Zugriff::Anhaengen),
                anders => anders,
            }
        } else {
            (self.oeffnen)(pfad, Zugriff::Anhaengen)
        })
    }

    fn monat_lesen(&self, pfad: &Path) -> io::Result<File> {
        self.ergebnis((self.oeffnen)(pfad, Zugriff::Lesen))
    }

    fn laenge(&self, pfad: &Path) -> io::Result<u64> {
        // from the checked handle, never from the path: a redirection would give the length of another file
        Ok(self.monat_lesen(pfad)?.metadata()?.len())
    }
}

/// Appends the line `z` of mode 2 to the chain in `ordner` with the way of opening `oeffner` (the same line as
/// `protokoll::anhaengen_kopf`).
///
/// # Errors
/// [`Schreibfehler::Fremd`] when `oeffner` refused a file, [`Schreibfehler::Fehlt`] for every other fault (also a missing file or
/// folder).
pub fn kopf_anhaengen<O, A>(
    oeffner: &Dienstoeffner<O, A>,
    ordner: &Path,
    z: &KopfZeile,
) -> Result<(), Schreibfehler>
where
    O: Fn(&Path, Zugriff) -> Result<File, Dateilage>,
    A: Fn(&Path, Zugriff) -> Result<File, Dateilage>,
{
    // the closed object of the line: the line with every check of the fields, without the three fields the writer sets
    let zeile = zeile_kopf(z, kette::NULL_HASH).map_err(|_| Schreibfehler::Fehlt)?;
    let Ok(Value::Object(mut objekt)) = serde_json::from_str::<Value>(&zeile) else {
        return Err(Schreibfehler::Fehlt);
    };
    for feld in ["fassung", "vorher", "zeit"] {
        objekt.remove(feld);
    }
    match kette::anhaengen_zeile_mit(oeffner, ordner, QUELLE, z.zeit_ms, &Value::Object(objekt)) {
        Ok(_) => Ok(()),
        Err(_) if oeffner.abgelehnt() => Err(Schreibfehler::Fremd),
        Err(_) => Err(Schreibfehler::Fehlt),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs::{self, OpenOptions};
    use std::path::PathBuf;

    use super::*;
    use crate::protokoll::anhaengen_kopf;

    /// `oeffnen` gives its outcomes in turn and counts its calls; `anlegen` gives one outcome.
    fn lauf(
        oeffnen: &[Result<u8, Dateilage>],
        anlegen: Result<u8, Dateilage>,
    ) -> (Result<u8, Dateilage>, usize, bool) {
        let n = Cell::new(0);
        let angelegt = Cell::new(false);
        let ergebnis = nehmen(
            || {
                let i = n.get();
                n.set(i + 1);
                oeffnen[i]
            },
            || {
                angelegt.set(true);
                anlegen
            },
        );
        (ergebnis, n.get(), angelegt.get())
    }

    #[test]
    fn vorhandene_datei_wird_geoeffnet() {
        assert_eq!(lauf(&[Ok(1)], Err(Dateilage::Fehler)), (Ok(1), 1, false));
    }

    #[test]
    fn fehlende_datei_wird_angelegt() {
        assert_eq!(lauf(&[Err(Dateilage::Fehlt)], Ok(2)), (Ok(2), 1, true));
    }

    #[test]
    fn inzwischen_angelegte_datei_wird_geoeffnet() {
        assert_eq!(
            lauf(&[Err(Dateilage::Fehlt), Ok(3)], Err(Dateilage::Besteht)),
            (Ok(3), 2, true)
        );
        // the second open is checked as well
        assert_eq!(
            lauf(
                &[Err(Dateilage::Fehlt), Err(Dateilage::Umgelenkt)],
                Err(Dateilage::Besteht)
            ),
            (Err(Dateilage::Umgelenkt), 2, true)
        );
    }

    #[test]
    fn jede_andere_lage_endet() {
        for lage in [
            Dateilage::Umgelenkt,
            Dateilage::Fremd,
            Dateilage::Fehler,
            Dateilage::Besteht,
        ] {
            // when opening: nothing is made
            assert_eq!(lauf(&[Err(lage)], Ok(9)), (Err(lage), 1, false));
        }
        for lage in [
            Dateilage::Umgelenkt,
            Dateilage::Fremd,
            Dateilage::Fehler,
            Dateilage::Fehlt,
        ] {
            // when making: no second open
            assert_eq!(
                lauf(&[Err(Dateilage::Fehlt)], Err(lage)),
                (Err(lage), 1, true)
            );
        }
    }

    /// A throw-away folder below the temp folder of the system.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("mw-datei-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir(&p).expect("Ordner");
            Self(p)
        }

        fn inhalt(&self) -> BTreeMap<String, Vec<u8>> {
            fs::read_dir(&self.0)
                .expect("lesen")
                .map(|e| {
                    let e = e.expect("Eintrag");
                    (
                        e.file_name().to_string_lossy().into_owned(),
                        fs::read(e.path()).expect("Datei"),
                    )
                })
                .collect()
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn zeile(zeit_ms: i64) -> KopfZeile {
        KopfZeile {
            zeit_ms,
            betriebsart: "kopf-einsetzen".to_owned(),
            route: "r-1".to_owned(),
            sitzung: "s-1".to_owned(),
            ziel: Some("plan".to_owned()),
            methode: Some("GET".to_owned()),
            pfadregel: Some("/*".to_owned()),
            kopf: None,
            ergebnis: "abgelehnt".to_owned(),
            grund: Some("mw.pfad_nicht_erlaubt".to_owned()),
            status: Some(403),
            pfad: None,
            host: Some("a.beispiel.invalid".to_owned()),
        }
    }

    /// The opens of the system as a stand-in: plain opens, and a file with `links` links counts as redirected when there are
    /// more than one (the check the call of the system makes on the handle).
    fn oeffnen(links: u64) -> impl Fn(&Path, Zugriff) -> Result<File, Dateilage> {
        move |p, _| {
            if links != 1 {
                return Err(Dateilage::Umgelenkt);
            }
            OpenOptions::new()
                .read(true)
                .append(true)
                .open(p)
                .map_err(|e| match e.kind() {
                    io::ErrorKind::NotFound => Dateilage::Fehlt,
                    _ => Dateilage::Fehler,
                })
        }
    }

    fn anlegen(p: &Path, _: Zugriff) -> Result<File, Dateilage> {
        OpenOptions::new()
            .read(true)
            .append(true)
            .create_new(true)
            .open(p)
            .map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => Dateilage::Besteht,
                io::ErrorKind::NotFound => Dateilage::Fehlt,
                _ => Dateilage::Fehler,
            })
    }

    /// 2026-11-20 and 2026-12-20: the second line closes November.
    const NOV: i64 = 1_795_179_600_000;
    const DEZ: i64 = 1_797_771_600_000;

    #[test]
    fn dieselben_bytes_wie_ohne_pruefung() {
        let ohne = Ordner::neu("ohne");
        let mit = Ordner::neu("mit");
        let o = Dienstoeffner::neu(oeffnen(1), anlegen);
        for zeit in [NOV, NOV, DEZ] {
            anhaengen_kopf(&ohne.0, &zeile(zeit)).expect("ohne");
            assert_eq!(kopf_anhaengen(&o, &mit.0, &zeile(zeit)), Ok(()));
        }
        assert!(!o.abgelehnt());
        let inhalt = mit.inhalt();
        assert_eq!(inhalt.len(), 3, "{:?}", inhalt.keys());
        assert_eq!(inhalt, ohne.inhalt());
    }

    #[test]
    fn zwei_links_sind_fremd_und_keine_zeile() {
        let ordner = Ordner::neu("links");
        // a first line with one link
        let eins = Dienstoeffner::neu(oeffnen(1), anlegen);
        assert_eq!(kopf_anhaengen(&eins, &ordner.0, &zeile(NOV)), Ok(()));
        let vorher = ordner.inhalt();
        let zwei = Dienstoeffner::neu(oeffnen(2), anlegen);
        assert_eq!(
            kopf_anhaengen(&zwei, &ordner.0, &zeile(NOV)),
            Err(Schreibfehler::Fremd)
        );
        assert!(zwei.abgelehnt());
        assert_eq!(ordner.inhalt(), vorher);
    }

    #[test]
    fn fehler_ohne_ablehnung_ist_fehlt() {
        let ordner = Ordner::neu("fehlt");
        let o = Dienstoeffner::neu(oeffnen(1), anlegen);
        // a line with a field of a wrong form is no line, and no file was refused
        let mut z = zeile(NOV);
        z.route = "Route".to_owned();
        assert_eq!(kopf_anhaengen(&o, &ordner.0, &z), Err(Schreibfehler::Fehlt));
        // a folder that is missing: the opens and the making give `Fehlt`, a fault of writing and no refusal
        let weg = ordner.0.join("weg");
        assert_eq!(
            kopf_anhaengen(&o, &weg, &zeile(NOV)),
            Err(Schreibfehler::Fehlt)
        );
        assert!(!o.abgelehnt());
        assert!(ordner.inhalt().is_empty());
        // the same folder with a making that refuses: `mw.protokoll_fremd`
        let fehler = Dienstoeffner::neu(oeffnen(1), |_: &Path, _: Zugriff| Err(Dateilage::Fehler));
        assert_eq!(
            kopf_anhaengen(&fehler, &weg, &zeile(NOV)),
            Err(Schreibfehler::Fremd)
        );
        assert!(fehler.abgelehnt());
    }

    #[test]
    fn fehler_der_kette_ohne_ablehnung_ist_fehlt() {
        let ordner = Ordner::neu("rueckwaerts");
        let o = Dienstoeffner::neu(oeffnen(1), anlegen);
        assert_eq!(kopf_anhaengen(&o, &ordner.0, &zeile(DEZ)), Ok(()));
        let vorher = ordner.inhalt();
        // every file opens, but the writer refuses a time before December: a fault of writing, no refusal
        assert_eq!(
            kopf_anhaengen(&o, &ordner.0, &zeile(NOV)),
            Err(Schreibfehler::Fehlt)
        );
        assert!(!o.abgelehnt());
        assert_eq!(ordner.inhalt(), vorher);
    }

    #[test]
    fn neue_monatsdatei_wird_angelegt_nicht_geoeffnet() {
        let ordner = Ordner::neu("neu");
        // `oeffnen` refuses every file but the anchor: the new month file must come from `anlegen`
        let anker = ordner.0.join("gateway.anker.jsonl");
        let nur_anker = {
            let anker = anker.clone();
            move |p: &Path, z: Zugriff| {
                if p == anker {
                    oeffnen(1)(p, z)
                } else {
                    Err(Dateilage::Fremd)
                }
            }
        };
        let o = Dienstoeffner::neu(nur_anker, anlegen);
        assert_eq!(kopf_anhaengen(&o, &ordner.0, &zeile(NOV)), Ok(()));
        assert!(!o.abgelehnt());
        assert!(anker.exists());
    }

    #[test]
    fn monatsdatei_die_besteht_wird_geoeffnet() {
        let ordner = Ordner::neu("besteht");
        let pfad = ordner.0.join("gateway-2026-11.jsonl");
        fs::write(&pfad, "").expect("Datei");
        let geoeffnet = Cell::new(0);
        let o = Dienstoeffner::neu(
            |p: &Path, z: Zugriff| {
                geoeffnet.set(geoeffnet.get() + 1);
                oeffnen(1)(p, z)
            },
            |_: &Path, _: Zugriff| Err(Dateilage::Besteht),
        );
        assert!(o.monat_anhaengen(&pfad, true).is_ok());
        assert_eq!(geoeffnet.get(), 1);
        assert!(!o.abgelehnt());
        // an existing file that is not new is opened directly
        assert!(o.monat_anhaengen(&pfad, false).is_ok());
        assert_eq!(geoeffnet.get(), 2);
        // a refusal of the second open is a refusal
        let zwei = Dienstoeffner::neu(oeffnen(2), |_: &Path, _: Zugriff| Err(Dateilage::Besteht));
        assert!(zwei.monat_anhaengen(&pfad, true).is_err());
        assert!(zwei.abgelehnt());
        // any other fault of the making ends without an open
        let fehler = Dienstoeffner::neu(
            |_: &Path, _: Zugriff| -> Result<File, Dateilage> { panic!("no open") },
            |_: &Path, _: Zugriff| Err(Dateilage::Fehler),
        );
        assert!(fehler.monat_anhaengen(&pfad, true).is_err());
        assert!(fehler.abgelehnt());
    }

    #[test]
    fn laenge_vom_griff_nicht_vom_pfad() {
        let ordner = Ordner::neu("laenge");
        let pfad = ordner.0.join("gateway-2026-11.jsonl");
        let anders = ordner.0.join("anders");
        fs::write(&pfad, "eins\n").expect("Datei");
        fs::write(&anders, "eine andere Laenge\n").expect("Datei");
        // the handle of the check is another file than the one the path names now
        let o = Dienstoeffner::neu(
            |_: &Path, _: Zugriff| File::open(&anders).map_err(|_| Dateilage::Fehler),
            |_: &Path, _: Zugriff| Err(Dateilage::Fehler),
        );
        assert_eq!(o.laenge(&pfad).expect("Laenge"), 19);
        assert!(!o.abgelehnt());
        // a refused handle has no length
        let zwei = Dienstoeffner::neu(oeffnen(2), anlegen);
        assert!(zwei.laenge(&pfad).is_err());
        assert!(zwei.abgelehnt());
    }

    #[test]
    fn lage_der_fehler_von_winsys() {
        use winsys::Fehler;
        assert_eq!(lage(Fehler::Fehlt), Dateilage::Fehlt);
        assert_eq!(lage(Fehler::Besteht), Dateilage::Besteht);
        assert_eq!(lage(Fehler::Umgelenkt), Dateilage::Umgelenkt);
        assert_eq!(lage(Fehler::Fremd), Dateilage::Fremd);
        assert_eq!(lage(Fehler::Offen), Dateilage::Fremd);
        for anders in [
            Fehler::System,
            Fehler::Art,
            Fehler::Volume,
            Fehler::Form,
            Fehler::Os(5),
            Fehler::Os(32),
        ] {
            assert_eq!(lage(anders), Dateilage::Fehler, "{anders:?}");
        }
    }

    #[test]
    fn jede_datei_mit_ihren_rechten() {
        use std::cell::RefCell;
        let ordner = Ordner::neu("rechte");
        let aufrufe: RefCell<Vec<(&str, String, Zugriff)>> = RefCell::new(Vec::new());
        let name = |p: &Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let o = Dienstoeffner::neu(
            |p: &Path, z: Zugriff| {
                aufrufe.borrow_mut().push(("oeffnen", name(p), z));
                oeffnen(1)(p, z)
            },
            |p: &Path, z: Zugriff| {
                aufrufe.borrow_mut().push(("anlegen", name(p), z));
                anlegen(p, z)
            },
        );
        assert_eq!(kopf_anhaengen(&o, &ordner.0, &zeile(NOV)), Ok(()));
        assert_eq!(kopf_anhaengen(&o, &ordner.0, &zeile(DEZ)), Ok(()));
        let (anker, nov, dez) = (
            "gateway.anker.jsonl".to_owned(),
            "gateway-2026-11.jsonl".to_owned(),
            "gateway-2026-12.jsonl".to_owned(),
        );
        let ist = aufrufe.borrow().clone();
        // the lock: open, missing, made; then opened again for December
        assert_eq!(
            ist.iter()
                .filter(|(_, n, _)| *n == anker)
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                ("oeffnen", anker.clone(), Zugriff::Sperre),
                ("anlegen", anker.clone(), Zugriff::Sperre),
                ("oeffnen", anker.clone(), Zugriff::Sperre),
            ]
        );
        // November: made to append, then in December only read (its length and its anchor)
        let november: Vec<_> = ist.iter().filter(|(_, n, _)| *n == nov).cloned().collect();
        assert_eq!(november[0], ("anlegen", nov.clone(), Zugriff::Anhaengen));
        assert!(november.len() > 1);
        assert!(
            november[1..]
                .iter()
                .all(|a| *a == ("oeffnen", nov.clone(), Zugriff::Lesen)),
            "{november:?}"
        );
        assert_eq!(
            ist.iter()
                .filter(|(_, n, _)| *n == dez)
                .cloned()
                .collect::<Vec<_>>(),
            vec![("anlegen", dez.clone(), Zugriff::Anhaengen)]
        );
    }
}

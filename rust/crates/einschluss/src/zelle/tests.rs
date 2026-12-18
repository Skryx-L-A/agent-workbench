use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::*;

/// A file tree in memory: each path with its kind and device/inode. Folders list their direct entries.
#[derive(Default)]
struct Baum {
    eintraege: BTreeMap<PathBuf, (Art, Kennung)>,
    /// Folders whose listing fails.
    gesperrt: Vec<PathBuf>,
    /// The probe answers by file; every other file of the tree opens.
    proben: Vec<(PathBuf, Probe)>,
    /// Swaps of the tree, applied by [`Tauscher`] at the restriction: (path, new device/inode or gone).
    nachher: Vec<(PathBuf, Option<(Art, Kennung)>)>,
    /// Links for [`Dateisystem::aufloesen`]: (link, target); every other path of the tree resolves to itself.
    verweise: Vec<(PathBuf, PathBuf)>,
    naechste: u64,
}

impl Baum {
    fn neu(pfade: &[(&str, Art)]) -> Baum {
        let mut b = Baum::default();
        b.setzen("/", Art::Ordner);
        for (p, a) in pfade {
            b.setzen(p, *a);
        }
        b
    }

    fn setzen(&mut self, pfad: &str, art: Art) {
        self.naechste += 1;
        let kennung = (1, self.naechste);
        self.eintraege.insert(PathBuf::from(pfad), (art, kennung));
    }

    fn kennung_von(&self, pfad: &str) -> Kennung {
        self.eintraege[Path::new(pfad)].1
    }

    fn listeneintrag(&self, pfad: &str) -> Eintrag {
        Eintrag {
            pfad: PathBuf::from(pfad),
            kennung: self.kennung_von(pfad),
        }
    }
}

impl Dateisystem for Baum {
    fn auflisten(&mut self, ordner: &Path) -> io::Result<Vec<(OsString, Art)>> {
        if self.gesperrt.iter().any(|g| g == ordner) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        match self.eintraege.get(ordner) {
            Some((Art::Ordner, _)) => {}
            _ => return Err(io::Error::from(io::ErrorKind::NotFound)),
        }
        // listed in reverse, so the plan must sort itself
        Ok(self
            .eintraege
            .iter()
            .rev()
            .filter(|(p, _)| p.parent() == Some(ordner))
            .filter_map(|(p, (a, _))| Some((p.file_name()?.to_owned(), *a)))
            .collect())
    }

    fn eintrag(&mut self, pfad: &Path) -> Option<(Art, Kennung)> {
        self.eintraege.get(pfad).copied()
    }

    fn probe(&mut self, datei: &Path) -> Probe {
        match self.proben.iter().find(|(p, _)| p == datei) {
            Some((_, probe)) => *probe,
            None if self.eintraege.contains_key(datei) => Probe::Offen,
            None => Probe::Anders,
        }
    }

    fn aufloesen(&mut self, pfad: &Path) -> Option<PathBuf> {
        if let Some((_, ziel)) = self.verweise.iter().find(|(v, _)| v == pfad) {
            return Some(ziel.clone());
        }
        self.eintraege
            .contains_key(pfad)
            .then(|| pfad.to_path_buf())
    }
}

/// A tree the kernel part of a test shares with the driver.
#[derive(Clone)]
struct Geteilt(Rc<RefCell<Baum>>);

impl Dateisystem for Geteilt {
    fn auflisten(&mut self, ordner: &Path) -> io::Result<Vec<(OsString, Art)>> {
        self.0.borrow_mut().auflisten(ordner)
    }

    fn eintrag(&mut self, pfad: &Path) -> Option<(Art, Kennung)> {
        Dateisystem::eintrag(&mut *self.0.borrow_mut(), pfad)
    }

    fn probe(&mut self, datei: &Path) -> Probe {
        self.0.borrow_mut().probe(datei)
    }

    fn aufloesen(&mut self, pfad: &Path) -> Option<PathBuf> {
        self.0.borrow_mut().aufloesen(pfad)
    }
}

/// The record of the kernel part: every call in order, and what it answers.
#[derive(Default)]
struct Protokoll {
    aufrufe: Vec<String>,
    ohne_landlock: bool,
    regel_abgelehnt: Option<PathBuf>,
    einschraenken_abgelehnt: bool,
}

impl Landlock for Protokoll {
    type Satz = Vec<Regel>;

    fn anlegen(&mut self) -> Result<Vec<Regel>, ZelleFehler> {
        self.aufrufe.push("anlegen".to_owned());
        if self.ohne_landlock {
            return Err(ZelleFehler::LandlockFehlt);
        }
        Ok(Vec::new())
    }

    fn regel(
        &mut self,
        satz: &mut Vec<Regel>,
        regel: &Regel,
    ) -> Result<Option<Kennung>, ZelleFehler> {
        self.aufrufe.push(format!("regel {}", regel.pfad.display()));
        if self.regel_abgelehnt.as_ref() == Some(&regel.pfad) {
            return Err(ZelleFehler::LandlockAbgelehnt("rule"));
        }
        satz.push(regel.clone());
        // the record answers with a device/inode derived from the path; the swap tests set their own
        Ok(Some(kennung_aus(&regel.pfad)))
    }

    fn einschraenken(&mut self, satz: Vec<Regel>) -> Result<(), ZelleFehler> {
        self.aufrufe.push(format!("einschraenken {}", satz.len()));
        if self.einschraenken_abgelehnt {
            return Err(ZelleFehler::LandlockAbgelehnt("restrict"));
        }
        Ok(())
    }
}

/// The device/inode the record gives a rule: device 2, so it never meets a place of a [`Baum`] (device 1) unless a test
/// puts it there.
fn kennung_aus(pfad: &Path) -> Kennung {
    (2, pfad.as_os_str().len() as u64)
}

fn pfade(liste: &[&str]) -> Vec<PathBuf> {
    liste.iter().map(PathBuf::from).collect()
}

fn regel(pfad: &str, rechte: &[Recht]) -> Regel {
    Regel {
        pfad: PathBuf::from(pfad),
        rechte: rechte.to_vec(),
    }
}

const ALLES: [Recht; 4] = BEHANDELT;
const DATEI: [Recht; 2] = DATEI_RECHTE;
const LISTE: [Recht; 1] = [Recht::Auflisten];

/// A small host: `/usr` with `bin` (a shell, a node) and `lib/node_modules` with two packages, `/home/u` with a work
/// folder, `/bin` a link, a file at the root.
fn host() -> Baum {
    use Art::{Datei, Ordner, Verweis};
    Baum::neu(&[
        ("/bin", Verweis),
        ("/etc", Ordner),
        ("/home", Ordner),
        ("/home/u", Ordner),
        ("/home/u/arbeit", Ordner),
        ("/usr", Ordner),
        ("/usr/bin", Ordner),
        ("/usr/bin/bash", Datei),
        ("/usr/bin/node", Datei),
        ("/usr/bin/pi", Verweis),
        ("/usr/lib", Ordner),
        ("/usr/lib/node_modules", Ordner),
        ("/usr/lib/node_modules/@scope", Ordner),
        ("/usr/lib/node_modules/@scope/pi", Ordner),
        ("/usr/lib/node_modules/@scope/pi/dist", Ordner),
        ("/usr/lib/node_modules/@scope/pi/dist/cli.js", Datei),
        ("/usr/lib/node_modules/@scope/pi/package.json", Datei),
        ("/usr/lib/node_modules/@scope/andere", Ordner),
        ("/usr/lib/node_modules/npm", Ordner),
        ("/vmlinuz", Datei),
    ])
}

#[test]
fn plan_gibt_den_geschwistern_alles_und_der_kette_nur_das_auflisten() {
    let mut fs = host();
    let plan = regelplan(&pfade(&["/usr/lib/node_modules/@scope/pi"]), &mut fs).expect("plan");
    let soll = vec![
        regel("/etc", &ALLES),
        regel("/home", &ALLES),
        regel("/vmlinuz", &DATEI),
        regel("/usr/bin", &ALLES),
        regel("/usr/lib/node_modules/npm", &ALLES),
        regel("/usr/lib/node_modules/@scope/andere", &ALLES),
        regel("/", &LISTE),
        regel("/usr", &LISTE),
        regel("/usr/lib", &LISTE),
        regel("/usr/lib/node_modules", &LISTE),
        regel("/usr/lib/node_modules/@scope", &LISTE),
    ];
    assert_eq!(plan, soll);
}

#[test]
fn plan_laesst_verweise_aus() {
    // `/bin` and `/usr/bin/pi` are links: no rule, Landlock checks the place they resolve to
    let mut fs = host();
    let plan = regelplan(&pfade(&["/usr/lib/node_modules/@scope/pi"]), &mut fs).expect("plan");
    assert!(!plan.iter().any(|r| r.pfad == Path::new("/bin")));
    let plan = regelplan(&pfade(&["/usr/bin/node"]), &mut fs).expect("plan");
    assert!(!plan.iter().any(|r| r.pfad == Path::new("/usr/bin/pi")));
    assert!(plan.contains(&regel("/usr/bin/bash", &DATEI)));
    assert!(!plan.iter().any(|r| r.pfad == Path::new("/usr/bin/node")));
}

#[test]
fn plan_mit_zwei_orten_teilt_die_kette() {
    let mut fs = host();
    let plan = regelplan(
        &pfade(&[
            "/usr/lib/node_modules/npm",
            "/usr/lib/node_modules/@scope/pi",
        ]),
        &mut fs,
    )
    .expect("plan");
    assert!(plan.contains(&regel("/usr/lib/node_modules/@scope/andere", &ALLES)));
    assert!(
        !plan
            .iter()
            .any(|r| r.pfad == Path::new("/usr/lib/node_modules/npm"))
    );
    assert!(
        !plan
            .iter()
            .any(|r| r.pfad == Path::new("/usr/lib/node_modules/@scope/pi"))
    );
    let ketten: Vec<_> = plan.iter().filter(|r| r.rechte == LISTE).collect();
    assert_eq!(ketten.len(), 5, "each folder of the chain once: {ketten:?}");
}

#[test]
fn plan_ein_ort_unter_einem_anderen_zaehlt_nicht() {
    // a forbidden place below another one would hand the rights of its siblings to the outer package
    let mut fs = host();
    let innen = regelplan(
        &pfade(&[
            "/usr/lib/node_modules/@scope/pi",
            "/usr/lib/node_modules/@scope/pi/dist",
        ]),
        &mut fs,
    )
    .expect("plan");
    let allein = regelplan(&pfade(&["/usr/lib/node_modules/@scope/pi"]), &mut fs).expect("plan");
    assert_eq!(innen, allein);
    assert!(
        !innen
            .iter()
            .any(|r| r.pfad.starts_with("/usr/lib/node_modules/@scope/pi"))
    );
}

#[test]
fn plan_doppelter_ort_wie_einfacher() {
    let mut fs = host();
    let doppelt = regelplan(&pfade(&["/usr/bin/node", "/usr/bin/node"]), &mut fs).expect("plan");
    let einfach = regelplan(&pfade(&["/usr/bin/node"]), &mut fs).expect("plan");
    assert_eq!(doppelt, einfach);
}

#[test]
fn plan_fehlender_ort_bekommt_keine_regel() {
    let mut fs = host();
    let plan = regelplan(&pfade(&["/usr/lib/fehlt"]), &mut fs).expect("plan");
    assert!(plan.contains(&regel("/usr/lib/node_modules", &ALLES)));
    assert!(!plan.iter().any(|r| r.pfad == Path::new("/usr/lib/fehlt")));
}

#[test]
fn plan_ist_geschlossen_bei_fehlern() {
    let mut fs = host();
    assert_eq!(regelplan(&[], &mut fs), Err(ZelleFehler::ListeUngueltig));
    for schlecht in ["usr/lib", "/usr/../etc", "/", "/usr/lib/"] {
        assert_eq!(
            regelplan(&pfade(&["/usr/bin/node", schlecht]), &mut fs),
            Err(ZelleFehler::ListeUngueltig),
            "{schlecht}"
        );
    }
    fs.gesperrt.push(PathBuf::from("/usr/lib"));
    assert_eq!(
        regelplan(&pfade(&["/usr/lib/node_modules/npm"]), &mut fs),
        Err(ZelleFehler::NichtLesbar(PathBuf::from("/usr/lib")))
    );
    // a missing folder of the chain cannot be listed either
    assert_eq!(
        regelplan(&pfade(&["/opt/x/y"]), &mut fs),
        Err(ZelleFehler::NichtLesbar(PathBuf::from("/opt")))
    );
}

#[test]
fn liste_liest_und_schreibt_dieselben_zeilen() {
    let liste = vec![
        Eintrag {
            pfad: PathBuf::from("/usr/lib/node_modules/@scope/pi"),
            kennung: (2049, 131_074),
        },
        Eintrag {
            pfad: PathBuf::from("/home/u/.cache/copilot/pkg/linux-x64/1.0.116"),
            kennung: (0, 7),
        },
    ];
    let text = verboten_schreiben(&liste).expect("text");
    assert_eq!(
        text,
        "2049 131074 /usr/lib/node_modules/@scope/pi\n0 7 /home/u/.cache/copilot/pkg/linux-x64/1.0.116\n"
    );
    assert_eq!(verboten_lesen(text.as_bytes()), Ok(liste));
    assert_eq!(verboten_lesen(b""), Ok(Vec::new()));
    assert_eq!(verboten_schreiben(&[]), Ok(String::new()));
    // a path with a space keeps it: the path is the rest of the line
    let leer = verboten_lesen(b"1 2 /opt/mit leer\n").expect("space");
    assert_eq!(leer[0].pfad, Path::new("/opt/mit leer"));
}

#[test]
fn liste_weist_jede_falsche_form_ab() {
    let schlecht: [&[u8]; 16] = [
        b"1 2 /a",
        b"1 2 /a\n\n",
        b"\n",
        b"1 2 a\n",
        b"1 2 /\n",
        b"1 2 /a/../b\n",
        b"1 2 /a/\n",
        b"1 /a\n",
        b"x 2 /a\n",
        b"1 -2 /a\n",
        b"01 2 /a\n",
        b"1 +2 /a\n",
        b"1 18446744073709551616 /a\n",
        b"1 2 /a\n3 4 /a\n",
        b"1  2 /a\n",
        b"1 2 /\xff\n",
    ];
    for s in schlecht {
        assert_eq!(
            verboten_lesen(s),
            Err(ZelleFehler::ListeUngueltig),
            "{}",
            String::from_utf8_lossy(s)
        );
    }
    assert_eq!(
        verboten_lesen(b"0 0 /a\n").map(|l| l[0].kennung),
        Ok((0, 0))
    );
    assert_eq!(
        verboten_lesen(b"18446744073709551615 1 /a\n").map(|l| l[0].kennung),
        Ok((u64::MAX, 1))
    );
}

#[test]
fn liste_grenzen() {
    let zeilen = |n: usize| -> String {
        let mut s = String::new();
        for i in 0..n {
            let _ = writeln!(s, "1 {i} /o/{i}");
        }
        s
    };
    assert_eq!(
        verboten_lesen(zeilen(VERBOTEN_MAX).as_bytes()).map(|l| l.len()),
        Ok(VERBOTEN_MAX)
    );
    assert_eq!(
        verboten_lesen(zeilen(VERBOTEN_MAX + 1).as_bytes()),
        Err(ZelleFehler::ListeUngueltig)
    );
    let lang = format!("1 2 /{}\n", "a".repeat(VERBOTEN_BYTES - 6));
    assert_eq!(lang.len(), VERBOTEN_BYTES);
    assert!(verboten_lesen(lang.as_bytes()).is_ok());
    // the reader takes the whole list of the limit, and sees the byte after it
    assert!(liste_lesen(lang.as_bytes()).is_ok());
    assert_eq!(
        liste_lesen(format!("{lang}x").as_bytes()),
        Err(ZelleFehler::ListeUngueltig)
    );
    let zu_lang = format!("1 2 /{}\n", "a".repeat(VERBOTEN_BYTES - 5));
    assert_eq!(
        verboten_lesen(zu_lang.as_bytes()),
        Err(ZelleFehler::ListeUngueltig)
    );
    let doppelt = vec![
        Eintrag {
            pfad: PathBuf::from("/a"),
            kennung: (1, 1),
        },
        Eintrag {
            pfad: PathBuf::from("/a"),
            kennung: (1, 2),
        },
    ];
    assert_eq!(
        verboten_schreiben(&doppelt),
        Err(ZelleFehler::ListeUngueltig)
    );
}

#[test]
fn pruefdatei_ist_die_erste_datei_unter_dem_ersten_ort() {
    let mut fs = host();
    let erster = pfade(&[
        "/usr/lib/node_modules/@scope/pi",
        "/usr/lib/node_modules/npm",
    ]);
    assert_eq!(
        pruefdatei(&erster, &mut fs),
        Some(PathBuf::from("/usr/lib/node_modules/@scope/pi/dist/cli.js"))
    );
    assert_eq!(
        pruefdatei(&pfade(&["/usr/bin/node"]), &mut fs),
        Some(PathBuf::from("/usr/bin/node"))
    );
    // an empty package, a link and a missing place have none
    assert_eq!(
        pruefdatei(&pfade(&["/usr/lib/node_modules/npm"]), &mut fs),
        None
    );
    assert_eq!(pruefdatei(&pfade(&["/usr/bin/pi"]), &mut fs), None);
    assert_eq!(pruefdatei(&pfade(&["/usr/lib/fehlt"]), &mut fs), None);
    assert_eq!(pruefdatei(&[], &mut fs), None);
}

#[test]
fn pruefdatei_grenzen_der_suche() {
    let mut tief = Baum::neu(&[("/p", Art::Ordner)]);
    let mut pfad = String::from("/p");
    for i in 0..PRUEF_TIEFE {
        let _ = write!(pfad, "/{i}");
        tief.setzen(&pfad, Art::Ordner);
    }
    tief.setzen(&format!("{pfad}/datei"), Art::Datei);
    assert_eq!(
        pruefdatei(&pfade(&["/p"]), &mut tief),
        None,
        "deeper than the limit"
    );
    let mut flach = Baum::neu(&[("/p", Art::Ordner)]);
    let mut pfad = String::from("/p");
    for i in 0..PRUEF_TIEFE - 1 {
        let _ = write!(pfad, "/{i}");
        flach.setzen(&pfad, Art::Ordner);
    }
    flach.setzen(&format!("{pfad}/datei"), Art::Datei);
    assert_eq!(
        pruefdatei(&pfade(&["/p"]), &mut flach),
        Some(PathBuf::from(format!("{pfad}/datei")))
    );
    let mut breit = Baum::neu(&[("/p", Art::Ordner)]);
    for i in 0..PRUEF_EINTRAEGE {
        breit.setzen(&format!("/p/o{i:05}"), Art::Ordner);
    }
    breit.setzen("/p/z", Art::Datei);
    assert_eq!(
        pruefdatei(&pfade(&["/p"]), &mut breit),
        None,
        "more entries than the limit"
    );
    breit.eintraege.remove(Path::new("/p/o00000"));
    assert_eq!(
        pruefdatei(&pfade(&["/p"]), &mut breit),
        Some(PathBuf::from("/p/z"))
    );
}

#[test]
fn anwenden_legt_die_regeln_der_geschwister_vor_denen_der_kette() {
    let mut fs = host();
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    let mut ll = Protokoll::default();
    let plan = regelplan(&pfade(&["/usr/lib/node_modules/@scope/pi"]), &mut fs).expect("plan");
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ll),
        Ok(Anwendung::Eingeschraenkt(plan.len()))
    );
    let mut soll = vec!["anlegen".to_owned()];
    soll.extend(plan.iter().map(|r| format!("regel {}", r.pfad.display())));
    soll.push(format!("einschraenken {}", plan.len()));
    assert_eq!(ll.aufrufe, soll);
}

#[test]
fn anwenden_ohne_liste_tut_nichts() {
    let mut fs = host();
    let mut ll = Protokoll::default();
    assert_eq!(anwenden(&[], &mut fs, &mut ll), Ok(Anwendung::Nichts));
    assert_eq!(ll.aufrufe, Vec::<String>::new());
}

#[test]
fn anwenden_in_der_zelle_legt_keine_schicht() {
    let probe = PathBuf::from("/usr/lib/node_modules/@scope/pi/dist/cli.js");
    let mut fs = host();
    fs.proben = vec![(probe, Probe::Verweigert)];
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    let mut ll = Protokoll::default();
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ll),
        Ok(Anwendung::SchonInDerZelle)
    );
    assert_eq!(ll.aufrufe, Vec::<String>::new());
    // a probe that cannot tell restricts
    fs.proben[0].1 = Probe::Anders;
    assert!(matches!(
        anwenden(&liste, &mut fs, &mut ll),
        Ok(Anwendung::Eingeschraenkt(_))
    ));
    // a package without a file has no probe: the cell restricts every time
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/npm")];
    assert!(matches!(
        anwenden(&liste, &mut fs, &mut ll),
        Ok(Anwendung::Eingeschraenkt(_))
    ));
}

#[test]
fn anwenden_geschlossen_bei_fehlern_des_kerns() {
    let mut fs = host();
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    let mut ohne = Protokoll {
        ohne_landlock: true,
        ..Protokoll::default()
    };
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ohne),
        Err(ZelleFehler::LandlockFehlt)
    );
    let mut regel = Protokoll {
        regel_abgelehnt: Some(PathBuf::from("/usr")),
        ..Protokoll::default()
    };
    assert_eq!(
        anwenden(&liste, &mut fs, &mut regel),
        Err(ZelleFehler::LandlockAbgelehnt("rule"))
    );
    assert!(!regel.aufrufe.iter().any(|a| a.starts_with("einschraenken")));
    let mut ende = Protokoll {
        einschraenken_abgelehnt: true,
        ..Protokoll::default()
    };
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ende),
        Err(ZelleFehler::LandlockAbgelehnt("restrict"))
    );
    fs.gesperrt.push(PathBuf::from("/usr/lib/node_modules"));
    let mut ll = Protokoll::default();
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ll),
        Err(ZelleFehler::NichtLesbar(PathBuf::from(
            "/usr/lib/node_modules"
        )))
    );
    assert_eq!(ll.aufrufe, Vec::<String>::new());
}

#[test]
fn anwenden_vertauschter_oder_fehlender_ort_vorher() {
    let mut fs = host();
    let mut ll = Protokoll::default();
    let mut falsch = fs.listeneintrag("/usr/lib/node_modules/@scope/pi");
    falsch.kennung.1 += 1000;
    assert_eq!(
        anwenden(&[falsch], &mut fs, &mut ll),
        Err(ZelleFehler::Vertauscht(PathBuf::from(
            "/usr/lib/node_modules/@scope/pi"
        )))
    );
    let fehlt = Eintrag {
        pfad: PathBuf::from("/usr/lib/fehlt"),
        kennung: (1, 1),
    };
    assert_eq!(
        anwenden(&[fehlt], &mut fs, &mut ll),
        Err(ZelleFehler::Vertauscht(PathBuf::from("/usr/lib/fehlt")))
    );
    assert_eq!(ll.aufrufe, Vec::<String>::new());
}

/// A kernel part that swaps the tree while the rules are laid: it answers each rule with the device/inode the tree has
/// at that moment, and after the restriction it applies the swaps of the tree.
struct Tauscher(Geteilt);

impl Landlock for Tauscher {
    type Satz = ();

    fn anlegen(&mut self) -> Result<(), ZelleFehler> {
        Ok(())
    }

    fn regel(&mut self, (): &mut (), regel: &Regel) -> Result<Option<Kennung>, ZelleFehler> {
        Ok(self
            .0
            .0
            .borrow()
            .eintraege
            .get(&regel.pfad)
            .map(|(_, k)| *k))
    }

    fn einschraenken(&mut self, (): ()) -> Result<(), ZelleFehler> {
        let mut baum = self.0.0.borrow_mut();
        for (pfad, neu) in std::mem::take(&mut baum.nachher) {
            match neu {
                Some(e) => {
                    baum.eintraege.insert(pfad, e);
                }
                None => {
                    baum.eintraege.remove(&pfad);
                }
            }
        }
        Ok(())
    }
}

/// Runs the cell over `baum` with the kernel part [`Tauscher`].
fn mit_tausch(baum: Baum, liste: &[Eintrag]) -> Result<Anwendung, ZelleFehler> {
    let geteilt = Geteilt(Rc::new(RefCell::new(baum)));
    anwenden(liste, &mut geteilt.clone(), &mut Tauscher(geteilt))
}

#[test]
fn anwenden_tausch_waehrend_der_regeln() {
    let ort = "/usr/lib/node_modules/@scope/pi";
    // the package was swapped for a sibling that got all rights
    let mut fs = host();
    let liste = vec![fs.listeneintrag(ort)];
    let andere = fs.kennung_von("/usr/lib/node_modules/@scope/andere");
    fs.nachher
        .push((PathBuf::from(ort), Some((Art::Ordner, andere))));
    assert_eq!(
        mit_tausch(fs, &liste),
        Err(ZelleFehler::Vertauscht(PathBuf::from(ort)))
    );
}

#[test]
fn anwenden_kette_mit_eigener_regel() {
    // a folder of the chain was swapped for a sibling with all rights; the place itself stays the same inode
    let mut fs = host();
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    let andere = fs.kennung_von("/usr/lib/node_modules/npm");
    fs.nachher.push((
        PathBuf::from("/usr/lib/node_modules/@scope"),
        Some((Art::Ordner, andere)),
    ));
    assert_eq!(
        mit_tausch(fs, &liste),
        Err(ZelleFehler::Vertauscht(PathBuf::from(
            "/usr/lib/node_modules/@scope"
        )))
    );
}

#[test]
fn anwenden_verweis_in_der_kette_vorher() {
    // the agent moved a folder of the chain away and left a link with the old name: the inode of the place behind the
    // link is right, but the real folders above it would be siblings with all rights
    let ort = "/usr/lib/node_modules/@scope/pi";
    let mut fs = host();
    let liste = vec![fs.listeneintrag(ort)];
    let k = fs.kennung_von("/usr/lib/node_modules/@scope");
    fs.eintraege.insert(
        PathBuf::from("/usr/lib/node_modules/@scope"),
        (Art::Verweis, k),
    );
    let mut ll = Protokoll::default();
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ll),
        Err(ZelleFehler::Vertauscht(PathBuf::from(
            "/usr/lib/node_modules/@scope"
        )))
    );
    assert_eq!(ll.aufrufe, Vec::<String>::new());
    // the place itself a link with the right inode
    let mut fs = host();
    let liste = vec![fs.listeneintrag(ort)];
    let k = fs.kennung_von(ort);
    fs.eintraege.insert(PathBuf::from(ort), (Art::Verweis, k));
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ll),
        Err(ZelleFehler::Vertauscht(PathBuf::from(ort)))
    );
    // a missing folder of the chain
    let mut fs = host();
    let liste = vec![fs.listeneintrag(ort)];
    fs.eintraege.remove(Path::new("/usr/lib"));
    assert_eq!(
        anwenden(&liste, &mut fs, &mut ll),
        Err(ZelleFehler::Vertauscht(PathBuf::from("/usr/lib")))
    );
}

#[test]
fn anwenden_verweis_in_der_kette_nachher() {
    let mut fs = host();
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    let k = fs.kennung_von("/usr/lib");
    fs.nachher
        .push((PathBuf::from("/usr/lib"), Some((Art::Verweis, k))));
    assert_eq!(
        mit_tausch(fs, &liste),
        Err(ZelleFehler::Vertauscht(PathBuf::from("/usr/lib")))
    );
    let mut fs = host();
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    fs.nachher
        .push((PathBuf::from("/usr/lib/node_modules/@scope/pi"), None));
    assert_eq!(
        mit_tausch(fs, &liste),
        Err(ZelleFehler::Vertauscht(PathBuf::from(
            "/usr/lib/node_modules/@scope/pi"
        )))
    );
}

#[test]
fn anwenden_ohne_tausch_mit_echten_kennungen() {
    // the counter probe of the two swap cases: the same kernel part without a swap restricts
    let fs = host();
    let liste = vec![fs.listeneintrag("/usr/lib/node_modules/@scope/pi")];
    let ergebnis = mit_tausch(fs, &liste);
    assert!(
        matches!(ergebnis, Ok(Anwendung::Eingeschraenkt(_))),
        "{ergebnis:?}"
    );
}

#[test]
fn echte_shell_nur_fuer_bekannte_orte() {
    assert_eq!(
        echte_shell(Path::new("/usr/bin/bash")),
        Ok(PathBuf::from("/run/wb-zelle/usr/bin/bash"))
    );
    assert_eq!(
        echte_shell(Path::new("/usr/bin/sh")),
        Ok(PathBuf::from(ANKER_SHELL))
    );
    assert_eq!(
        echte_shell(Path::new("/usr/bin/dash")),
        Ok(PathBuf::from(ANKER_SHELL))
    );
    for git in [
        "/usr/bin/git",
        "/usr/lib/git-core/git",
        "/opt/werkzeug/bin/git",
    ] {
        assert!(ist_git(git), "{git}");
        assert_eq!(
            echte_shell(Path::new(git)),
            Ok(PathBuf::from(format!("/run/wb-zelle{git}")))
        );
    }
    for fremd in [
        "/usr/bin/git2",
        "/usr/bin/.git",
        "/usr/lib/git-core/git-status",
        "/usr/bin/git/",
        "/usr/bin/../bin/git",
        "git",
        "/usr/local/bin/bash",
        "/usr/bin/bash/",
        "/usr/bin//bash",
        "/usr/bin/zsh",
        "/bin/bash",
        "/usr/bin/sub/bash",
        "/usr/lib/werkbank/werkbank-zelle",
        "/run/wb-zelle/usr/bin/bash",
        "bash",
        "/usr/bin",
        "/usr/bin/",
    ] {
        assert_eq!(
            echte_shell(Path::new(fremd)),
            Err(ZelleFehler::ShellUnbekannt),
            "{fremd}"
        );
    }
}

#[cfg(feature = "pruefbau")]
#[test]
fn nur_ein_gelistetes_programm_als_datei_ausserhalb_jeder_domaene_ist_der_start_des_harness() {
    let mut fs = host();
    fs.setzen("/opt", Art::Ordner);
    fs.setzen("/opt/pi", Art::Datei);
    let liste = vec![
        fs.listeneintrag("/opt/pi"),
        fs.listeneintrag("/usr/lib/node_modules/@scope/pi"),
    ];
    let mut ll = Protokoll::default();
    // the harness program itself, outside every domain (its probe file opens): no domain, no call of the kernel part
    assert_eq!(
        anwenden_mit(&liste, Some(Path::new("/opt/pi")), &[], &mut fs, &mut ll),
        Ok(Anwendung::Harness)
    );
    // and through a link to it
    fs.verweise = vec![(PathBuf::from("/usr/bin/pi"), PathBuf::from("/opt/pi"))];
    assert_eq!(
        anwenden_mit(
            &liste,
            Some(Path::new("/usr/bin/pi")),
            &[],
            &mut fs,
            &mut ll
        ),
        Ok(Anwendung::Harness)
    );
    assert_eq!(ll.aufrufe, Vec::<String>::new());
    // counter probes: a script below a listed folder (an npm package), the listed folder itself, the folder above the
    // program, a place outside the list, a first argument that does not resolve, an option, none: the cell restricts
    for s in [
        Some("/usr/lib/node_modules/@scope/pi/dist/cli.js"),
        Some("/usr/lib/node_modules/@scope/pi"),
        Some("/opt"),
        Some("/usr/bin/node"),
        Some("/opt/pi-zwei"),
        Some("-c"),
        None,
    ] {
        let mut ll = Protokoll::default();
        assert!(
            matches!(
                anwenden_mit(&liste, s.map(Path::new), &[], &mut fs, &mut ll),
                Ok(Anwendung::Eingeschraenkt(_))
            ),
            "{s:?}"
        );
    }
}

#[cfg(feature = "pruefbau")]
#[test]
fn ein_gelistetes_programm_in_der_domaene_oder_ohne_beweis_bleibt_gesperrt() {
    let mut fs = host();
    fs.setzen("/opt", Art::Ordner);
    fs.setzen("/opt/pi", Art::Datei);
    let liste = vec![fs.listeneintrag("/opt/pi")];
    let pi = Some(Path::new("/opt/pi"));
    // inside the domain the shell gets no exception: it runs in the domain, and the program stays closed
    fs.proben = vec![(PathBuf::from("/opt/pi"), Probe::Verweigert)];
    let mut ll = Protokoll::default();
    assert_eq!(
        anwenden_mit(&liste, pi, &[], &mut fs, &mut ll),
        Ok(Anwendung::SchonInDerZelle)
    );
    // a probe that cannot tell (no right to open, not readable for all) is no proof of the outside: the cell restricts
    fs.proben[0].1 = Probe::Anders;
    assert!(matches!(
        anwenden_mit(&liste, pi, &[], &mut fs, &mut ll),
        Ok(Anwendung::Eingeschraenkt(_))
    ));
    // no probe file at all (the first place is a package without a file): no proof either
    fs.setzen("/zz", Art::Ordner);
    fs.setzen("/zz/pi", Art::Datei);
    let liste = vec![
        fs.listeneintrag("/usr/lib/node_modules/npm"),
        fs.listeneintrag("/zz/pi"),
    ];
    assert_eq!(
        pruefdatei(
            &[
                PathBuf::from("/usr/lib/node_modules/npm"),
                PathBuf::from("/zz/pi")
            ],
            &mut fs
        ),
        None
    );
    assert!(matches!(
        anwenden_mit(&liste, Some(Path::new("/zz/pi")), &[], &mut fs, &mut ll),
        Ok(Anwendung::Eingeschraenkt(_))
    ));
}

#[cfg(feature = "pruefbau")]
#[test]
fn eine_variable_die_die_shell_beim_start_liest_hebt_die_ausnahme_auf() {
    let mut fs = host();
    fs.setzen("/opt", Art::Ordner);
    fs.setzen("/opt/pi", Art::Datei);
    let liste = vec![fs.listeneintrag("/opt/pi")];
    let pi = Some(Path::new("/opt/pi"));
    // counter probe: other variables keep the exception
    let mut ll = Protokoll::default();
    let andere = [
        OsString::from("PATH"),
        OsString::from("HOME"),
        OsString::from("BASH"),
    ];
    assert_eq!(
        anwenden_mit(&liste, pi, &andere, &mut fs, &mut ll),
        Ok(Anwendung::Harness)
    );
    for name in [
        "BASH_ENV",
        "ENV",
        "SHELLOPTS",
        "BASHOPTS",
        "PS4",
        "BASH_FUNC_dirname%%",
        "BASH_FUNC_x",
    ] {
        let mut ll = Protokoll::default();
        let umgebung = [OsString::from("PATH"), OsString::from(name)];
        assert!(
            matches!(
                anwenden_mit(&liste, pi, &umgebung, &mut fs, &mut ll),
                Ok(Anwendung::Eingeschraenkt(_))
            ),
            "{name}"
        );
    }
    // a name that is not UTF-8 counts too (under Windows a name with an unpaired surrogate, which `to_str` refuses as well)
    {
        #[cfg(unix)]
        let fremd = {
            use std::os::unix::ffi::OsStringExt as _;
            OsString::from_vec(vec![0x42, 0xff])
        };
        #[cfg(windows)]
        let fremd = {
            use std::os::windows::ffi::OsStringExt as _;
            OsString::from_wide(&[0x42, 0xD800])
        };
        let mut ll = Protokoll::default();
        let umgebung = [fremd];
        assert!(matches!(
            anwenden_mit(&liste, pi, &umgebung, &mut fs, &mut ll),
            Ok(Anwendung::Eingeschraenkt(_))
        ));
    }
}

#[test]
fn die_zelle_entfernt_die_startvariablen_der_shell() {
    let namen: Vec<OsString> = [
        "PATH",
        "BASH_ENV",
        "HOME",
        "ENV",
        "SHELLOPTS",
        "BASHOPTS",
        "PS4",
        "BASH_FUNC_x%%",
        "BASH_FUNC_",
        "MY_BASH_ENV",
        "PS1",
        "ENVIRONMENT",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    let weg: Vec<&str> = ohne_start_variablen(&namen)
        .into_iter()
        .filter_map(|n| n.to_str())
        .collect();
    assert_eq!(
        weg,
        [
            "BASH_ENV",
            "ENV",
            "SHELLOPTS",
            "BASHOPTS",
            "PS4",
            "BASH_FUNC_x%%",
            "BASH_FUNC_"
        ]
    );
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let roh = vec![OsString::from_vec(vec![0xff, b'A'])];
        assert_eq!(ohne_start_variablen(&roh).len(), 1);
    }
}

/// The probe of the real file system opens without following a link and without blocking: a readable file opens, a link
/// to it is something else, a missing name too. Outside every domain, as the test runs.
#[cfg(target_os = "linux")]
#[test]
fn die_echte_probe_folgt_keinem_verweis() {
    use std::os::unix::fs::PermissionsExt;
    let o = std::env::temp_dir().join(format!("einschluss-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("folder");
    let datei = o.join("datei");
    std::fs::write(&datei, b"x").expect("file");
    std::os::unix::fs::symlink(&datei, o.join("link")).expect("link");
    let mut e = linux::Echt;
    assert_eq!(e.probe(&datei), Probe::Offen);
    assert_eq!(e.probe(&o.join("link")), Probe::Anders);
    assert_eq!(e.probe(&o.join("fehlt")), Probe::Anders);
    // a pipe opens at once, without a writer (without `O_NONBLOCK` the probe would wait for one)
    let rohr = o.join("rohr");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &rohr,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o644),
        0,
    )
    .expect("pipe");
    assert_eq!(e.probe(&rohr), Probe::Offen);
    // refused by its mode (the test does not run as root): a file the others may read counts as refused, a file nobody
    // may read is something else
    for (modus, erwartet) in [(0o004, Probe::Verweigert), (0o000, Probe::Anders)] {
        let f = o.join(format!("modus-{modus:o}"));
        std::fs::write(&f, b"x").expect("file");
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(modus)).expect("mode");
        assert_eq!(e.probe(&f), erwartet, "{modus:o}");
    }
    std::fs::remove_dir_all(&o).expect("clean");
}

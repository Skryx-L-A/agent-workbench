//! The way of opening of the writer of a source (`Oeffner`): the default writes the same bytes as the functions without it, and
//! a way that refuses ends the write with an error and without a line.

mod gemeinsam;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use formate::kette::{
    Fehler, NULL_HASH, Oeffner, Vorgabe, anhaengen_zeile, anhaengen_zeile_mit, pruefe_quelle,
};
use gemeinsam::Wegwerf;
use serde_json::{Value, json};

/// November and December 2026: the second write closes November and reads its month file.
const NOV: i64 = 1_794_744_000_000;
const DEZ: i64 = 1_796_083_200_000;

/// A closed line `suche.rueckfall`; `sitzung` tells the lines apart.
fn objekt(sitzung: &str) -> Value {
    json!({"aktionsname": "suche.rueckfall", "ergebnis": "lexikalisch", "grund": "frist", "route": "cloud-beispiel",
        "sitzung": sitzung})
}

/// The files of a folder: name to content.
fn inhalt(ordner: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(ordner)
        .expect("read the folder")
        .map(|e| {
            let e = e.expect("an entry");
            (
                e.file_name().to_string_lossy().into_owned(),
                fs::read(e.path()).expect("read"),
            )
        })
        .collect()
}

/// The month files of a folder, without the anchor file.
fn monate(ordner: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut m = inhalt(ordner);
    m.retain(|name, _| !name.contains(".anker."));
    m
}

#[test]
fn vorgabe_schreibt_dieselben_bytes() {
    let ohne = Wegwerf::neu("oeffner-ohne");
    let mit = Wegwerf::neu("oeffner-mit");
    for (zeit, grund) in [(NOV, "a"), (NOV, "b"), (DEZ, "c"), (DEZ, "d")] {
        let a = anhaengen_zeile(ohne.ordner(), "brain", zeit, &objekt(grund));
        let b = anhaengen_zeile_mit(&Vorgabe, mit.ordner(), "brain", zeit, &objekt(grund));
        assert_eq!(a, b, "{grund}");
        assert!(a.is_ok(), "{a:?}");
    }
    let (a, b) = (inhalt(ohne.ordner()), inhalt(mit.ordner()));
    // two month files and the anchor of November
    assert_eq!(a.len(), 3, "{:?}", a.keys());
    assert_eq!(a, b);
}

/// Which way of opening refuses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Art {
    Sperre,
    Anhaengen,
    Lesen,
    Laenge,
}

/// The default, except that one way refuses; counts the refusals.
struct Ablehnend {
    art: Art,
    abgelehnt: Cell<usize>,
}

impl Ablehnend {
    fn neu(art: Art) -> Self {
        Self {
            art,
            abgelehnt: Cell::new(0),
        }
    }

    fn oder<T>(&self, art: Art, f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        if art == self.art {
            self.abgelehnt.set(self.abgelehnt.get() + 1);
            return Err(io::Error::other("abgelehnt"));
        }
        f()
    }
}

impl Oeffner for Ablehnend {
    fn sperre(&self, pfad: &Path) -> io::Result<File> {
        self.oder(Art::Sperre, || Vorgabe.sperre(pfad))
    }
    fn monat_anhaengen(&self, pfad: &Path, neu: bool) -> io::Result<File> {
        self.oder(Art::Anhaengen, || Vorgabe.monat_anhaengen(pfad, neu))
    }
    fn monat_lesen(&self, pfad: &Path) -> io::Result<File> {
        self.oder(Art::Lesen, || Vorgabe.monat_lesen(pfad))
    }
    fn laenge(&self, pfad: &Path) -> io::Result<u64> {
        self.oder(Art::Laenge, || Vorgabe.laenge(pfad))
    }
}

#[test]
fn ablehnung_gibt_fehler_und_keine_zeile() {
    for art in [Art::Sperre, Art::Anhaengen, Art::Lesen, Art::Laenge] {
        let o = Wegwerf::neu("oeffner-ab");
        // a first line of November with the default
        anhaengen_zeile(o.ordner(), "brain", NOV, &objekt("a")).expect("first line");
        let vorher = monate(o.ordner());
        let a = Ablehnend::neu(art);
        // in November the month file is read for `vorher`; in December November is read for its anchor
        for zeit in [NOV, DEZ] {
            let r = anhaengen_zeile_mit(&a, o.ordner(), "brain", zeit, &objekt("b"));
            assert_eq!(
                r,
                Err(Fehler::EinAusgabe("abgelehnt".to_owned())),
                "{art:?}"
            );
            // no line in a month file; the anchor of a closed November is written before the month file of December is
            // opened, as with the default
            assert_eq!(monate(o.ordner()), vorher, "{art:?}");
        }
        assert_eq!(a.abgelehnt.get(), 2, "{art:?}");
    }
}

/// A new month file that exists meanwhile is `abschnitt_vorhanden`, as with the default.
struct Besteht;

impl Oeffner for Besteht {
    fn sperre(&self, pfad: &Path) -> io::Result<File> {
        Vorgabe.sperre(pfad)
    }
    fn monat_anhaengen(&self, _pfad: &Path, _neu: bool) -> io::Result<File> {
        Err(io::ErrorKind::AlreadyExists.into())
    }
    fn monat_lesen(&self, pfad: &Path) -> io::Result<File> {
        Vorgabe.monat_lesen(pfad)
    }
    fn laenge(&self, pfad: &Path) -> io::Result<u64> {
        Vorgabe.laenge(pfad)
    }
}

#[test]
fn neue_monatsdatei_die_besteht() {
    let o = Wegwerf::neu("oeffner-besteht");
    assert_eq!(
        anhaengen_zeile_mit(&Besteht, o.ordner(), "brain", NOV, &objekt("a")),
        Err(Fehler::AbschnittVorhanden)
    );
}

/// The whole chain of the source in the folder: green, with its number of lines and its last hash.
fn kette(ordner: &Path) -> (bool, u64, Option<String>) {
    let p = pruefe_quelle(ordner, "brain", NULL_HASH, None).expect("source");
    (p.ok(), p.zeilen, p.letzte)
}

#[test]
fn abgelehnter_neuer_monat_laesst_die_kette_gueltig() {
    let o = Wegwerf::neu("oeffner-anker");
    anhaengen_zeile(o.ordner(), "brain", NOV, &objekt("a")).expect("first line");
    let erste = kette(o.ordner());
    assert_eq!((erste.0, erste.1), (true, 1));
    // December: the anchor of November is written, then the new month file is refused
    let a = Ablehnend::neu(Art::Anhaengen);
    assert!(anhaengen_zeile_mit(&a, o.ordner(), "brain", DEZ, &objekt("b")).is_err());
    assert!(
        inhalt(o.ordner()).contains_key("brain.anker.jsonl"),
        "the anchor is written before the month file"
    );
    assert_eq!(kette(o.ordner()), erste);
    // the next write that succeeds continues the chain
    let hash = anhaengen_zeile(o.ordner(), "brain", DEZ, &objekt("c")).expect("second line");
    assert_eq!(kette(o.ordner()), (true, 2, Some(hash.clone())));
    let ohne = Wegwerf::neu("oeffner-anker-ohne");
    anhaengen_zeile(ohne.ordner(), "brain", NOV, &objekt("a")).expect("first line");
    let gleich = anhaengen_zeile(ohne.ordner(), "brain", DEZ, &objekt("c")).expect("second line");
    assert_eq!(hash, gleich);
    assert_eq!(inhalt(o.ordner()), inhalt(ohne.ordner()));
}

/// The default, except that every month file has the length 0, as a handle to another, empty file would have it.
struct Leer {
    gefragt: Cell<usize>,
}

impl Oeffner for Leer {
    fn sperre(&self, pfad: &Path) -> io::Result<File> {
        Vorgabe.sperre(pfad)
    }
    fn monat_anhaengen(&self, pfad: &Path, neu: bool) -> io::Result<File> {
        Vorgabe.monat_anhaengen(pfad, neu)
    }
    fn monat_lesen(&self, pfad: &Path) -> io::Result<File> {
        Vorgabe.monat_lesen(pfad)
    }
    fn laenge(&self, _pfad: &Path) -> io::Result<u64> {
        self.gefragt.set(self.gefragt.get() + 1);
        Ok(0)
    }
}

#[test]
fn die_laenge_kommt_vom_oeffner() {
    let mit = Wegwerf::neu("oeffner-laenge");
    let ohne = Wegwerf::neu("oeffner-laenge-ohne");
    for o in [&mit, &ohne] {
        anhaengen_zeile(o.ordner(), "brain", NOV, &objekt("a")).expect("first line");
    }
    let leer = Leer {
        gefragt: Cell::new(0),
    };
    let a = anhaengen_zeile_mit(&leer, mit.ordner(), "brain", DEZ, &objekt("b")).expect("mit");
    let b = anhaengen_zeile(ohne.ordner(), "brain", DEZ, &objekt("b")).expect("ohne");
    // the writer asked the way for the length of November and saw an empty month: no anchor line, `vorher` from the start
    // (the anchor file itself is the lock and exists in both folders)
    assert_eq!(leer.gefragt.get(), 1);
    assert_ne!(a, b);
    assert_eq!(inhalt(mit.ordner())["brain.anker.jsonl"], Vec::<u8>::new());
    assert_ne!(inhalt(ohne.ordner())["brain.anker.jsonl"], Vec::<u8>::new());
}

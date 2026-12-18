//! Tests of the service and its store (contract section 10.6). Every test works in its own folder with mode 0700
//! below the temporary folder of the system, never in the working tree; that folder is the fixed root of the
//! service, and its owner is the account the test runs under.

mod ablage;
mod eltern;
mod json;
mod schutz;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use welt::{
    AbnahmeGrund, Akteur, Art, Handlung, Neu, Risiko, RisikoAbnahme, Stufe, Urteil, Weckbedingung,
    Wirkung, Ziel,
};

use crate::{AblageCode, Fehler, Weltdienst};

/// The human of every test world.
pub(super) const MENSCH: &str = "lena";

/// A child process of a test (`mkfifo`) and the opening of a world take turns. A child started while a world is open
/// holds a copy of the file of its history until the child ends, and the lock with it; a test that closes its world
/// and opens it again in that time would find the history held (`ablage_belegt`).
static KIND: Mutex<()> = Mutex::new(());

/// Runs `f` while no child process of a test runs.
pub(super) fn ohne_kind<T>(f: impl FnOnce() -> T) -> T {
    let _sperre = KIND.lock().unwrap_or_else(PoisonError::into_inner);
    f()
}

/// A folder with mode 0700 for one test, the root of the service; removed at the end.
pub(super) struct Testordner(PathBuf);

impl Testordner {
    pub(super) fn neu() -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let tmp = fs::canonicalize(std::env::temp_dir()).expect("temporary folder exists");
        let baum = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .and_then(|b| fs::canonicalize(b).ok())
            .expect("working tree exists");
        assert!(
            !tmp.starts_with(&baum),
            "TMPDIR {} liegt im Arbeitsbaum {}",
            tmp.display(),
            baum.display()
        );
        let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let pfad = tmp.join(format!("weltdienst-test-{}-{n}", std::process::id()));
        if pfad.exists() {
            fs::remove_dir_all(&pfad).expect("old test folder is removed");
        }
        fs::create_dir(&pfad).expect("test folder is created");
        fs::set_permissions(&pfad, fs::Permissions::from_mode(0o700))
            .expect("mode of the test folder");
        Self(pfad)
    }

    /// The folder of the test itself, the root of the service.
    pub(super) fn pfad(&self) -> &Path {
        &self.0
    }

    /// The store folder of the world.
    pub(super) fn welt(&self) -> PathBuf {
        self.0.join("welt")
    }

    /// The uid of this process, read from the folder it created.
    pub(super) fn eigner(&self) -> u32 {
        fs::metadata(&self.0).expect("test folder exists").uid()
    }

    /// A new world `w1` with main agent `haupt`.
    pub(super) fn anlegen(&self) -> Weltdienst {
        Weltdienst::anlegen(
            self.pfad(),
            &self.welt(),
            self.eigner(),
            "w1",
            "Testwelt",
            MENSCH,
            "haupt",
        )
        .expect("world is created")
    }

    pub(super) fn oeffnen(&self) -> Result<Weltdienst, Fehler> {
        ohne_kind(|| Weltdienst::oeffnen(self.pfad(), &self.welt(), self.eigner()))
    }

    /// Every file below the store folder with its bytes.
    pub(super) fn abbild(&self) -> BTreeMap<String, Vec<u8>> {
        let mut aus = BTreeMap::new();
        sammeln(&self.welt(), "", &mut aus);
        aus
    }
}

fn sammeln(ordner: &Path, vorne: &str, aus: &mut BTreeMap<String, Vec<u8>>) {
    for eintrag in fs::read_dir(ordner).expect("folder is read") {
        let eintrag = eintrag.expect("entry is read");
        let name = eintrag.file_name().into_string().expect("name is UTF-8");
        let rel = format!("{vorne}{name}");
        if eintrag.file_type().expect("type is read").is_dir() {
            sammeln(&eintrag.path(), &format!("{rel}/"), aus);
        } else {
            aus.insert(rel, fs::read(eintrag.path()).expect("file is read"));
        }
    }
}

impl Drop for Testordner {
    fn drop(&mut self) {
        // A test may have taken the rights of a level away; give them back so that the folder can be removed.
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn mensch() -> Akteur {
    Akteur::Mensch(MENSCH.to_owned())
}

pub(super) fn agent(kennung: &str) -> Akteur {
    Akteur::Agent(kennung.to_owned())
}

pub(super) fn tun(d: &mut Weltdienst, a: &Akteur, h: Handlung) -> Vec<Wirkung> {
    d.handeln(a, h, None).expect("action is accepted")
}

/// The code of an error of the store.
pub(super) fn ablage_code<T>(ergebnis: Result<T, Fehler>) -> AblageCode {
    match ergebnis {
        Err(Fehler::Ablage(f)) => f.code,
        Err(Fehler::Abgelehnt(a)) => panic!("expected an error of the store, got a refusal: {a}"),
        Ok(_) => panic!("expected an error of the store, got success"),
    }
}

pub(super) fn neu(kennung: &str, an: &[&str], risiko: &[Risiko]) -> Handlung {
    Handlung::Anlegen(Box::new(Neu {
        kennung: kennung.to_owned(),
        titel: format!("Titel {kennung}"),
        ziel: "Ziel".to_owned(),
        art: Art::Auftrag,
        adressaten: an.iter().map(|k| (*k).to_owned()).collect(),
        team: None,
        eltern: None,
        abhaengigkeiten: Vec::new(),
        risiko: risiko.iter().copied().collect::<BTreeSet<_>>(),
    }))
}

/// A world that fills every kind of file: agents, a definition of done and a setting in `welt.json`; tickets with
/// result, review, approval, rest, parking, risk and return target; an answered question; the channel; a direct chat.
pub(super) fn reiche_welt(d: &mut Weltdienst) {
    for (kennung, stufe) in [
        ("leiter", Stufe::Teamleiter),
        ("ada", Stufe::Mitglied),
        ("bob", Stufe::Mitglied),
    ] {
        let h = Handlung::AgentAnlegen {
            kennung: kennung.to_owned(),
            stufe,
            team: Some("t1".to_owned()),
        };
        tun(d, &mensch(), h);
    }
    // t1: result, review, partial approval with a rest ticket.
    tun(d, &mensch(), neu("t1", &["ada"], &[]));
    tun(d, &agent("ada"), uebernehmen("t1"));
    let ergebnis = Handlung::Ergebnis {
        ticket: "t1".to_owned(),
        text: "fertig".to_owned(),
        commit: Some("abc1234".to_owned()),
    };
    tun(d, &agent("ada"), ergebnis);
    let pruefung = Handlung::PruefungAnfordern {
        ticket: "t1".to_owned(),
        pruefer: "bob".to_owned(),
    };
    tun(d, &mensch(), pruefung);
    let notiz = Handlung::Pruefnotiz {
        ticket: "t1".to_owned(),
        urteil: Urteil::Bestanden,
        notiz: "geprueft".to_owned(),
    };
    tun(d, &agent("bob"), notiz);
    let abnahme = Handlung::Abnehmen {
        ticket: "t1".to_owned(),
        grund: AbnahmeGrund::Teilweise,
        bemerkung: Some("Rest folgt".to_owned()),
        dod_bestaetigt: false,
    };
    tun(d, &mensch(), abnahme);
    // t2: a risk, parked until a time.
    tun(d, &mensch(), neu("t2", &["bob"], &[Risiko::Datenaufbau]));
    tun(d, &agent("bob"), uebernehmen("t2"));
    let parken = Handlung::Parken {
        ticket: "t2".to_owned(),
        grund: "wartet auf Termin".to_owned(),
        bedingung: Weckbedingung::Zeit(500),
    };
    tun(d, &agent("bob"), parken);
    // t3: a question, answered; the ticket goes back to its return target.
    tun(d, &mensch(), neu("t3", &["leiter"], &[]));
    tun(d, &agent("leiter"), uebernehmen("t3"));
    let frage = Handlung::FrageStellen {
        kennung: "f1".to_owned(),
        text: "Welche Farbe?".to_owned(),
    };
    tun(d, &agent("leiter"), frage);
    let braucht = Handlung::BrauchtDich {
        ticket: "t3".to_owned(),
        frage: "f1".to_owned(),
    };
    tun(d, &agent("haupt"), braucht);
    let antwort = Handlung::FrageBeantworten {
        frage: "f1".to_owned(),
        antwort: "Blau".to_owned(),
    };
    tun(d, &mensch(), antwort);
    // Messages, definition of done, setting.
    let kanal = Handlung::Senden {
        ziel: Ziel::Kanal(vec!["ada".to_owned()]),
        text: "Hallo".to_owned(),
    };
    tun(d, &mensch(), kanal);
    let direkt = Handlung::Senden {
        ziel: Ziel::Direkt("bob".to_owned()),
        text: "Hi".to_owned(),
    };
    tun(d, &agent("ada"), direkt);
    let dod = Handlung::DodSetzen {
        punkte: vec!["Tests gruen".to_owned()],
    };
    tun(d, &mensch(), dod);
    let einstellung = Handlung::RisikoAbnahmeSetzen {
        wert: RisikoAbnahme::Mensch,
    };
    tun(d, &Akteur::Admin("betrieb".to_owned()), einstellung);
}

pub(super) fn uebernehmen(ticket: &str) -> Handlung {
    Handlung::Uebernehmen {
        ticket: ticket.to_owned(),
    }
}

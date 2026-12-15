//! Tests of the programs at places under a folder of the test, with the own uid in the role of root. The cases with
//! two real accounts (the service under its own account, start step 4) run in a throwaway machine, not here.

#![allow(
    clippy::many_single_char_names,
    reason = "short names for the paths, streams and answers of one test"
)]

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use super::super::endpunkt::{self, Endpunkt, Gelesen, Leser};
use super::super::tests::{ModusBis, Ordner, eigene_uid};
use super::super::{Orte, Unix, name_von_uid};
use super::{
    AusrollerUnix, ClientUnix, Dienstlage, KettenOeffner, anker_unter, ausrollen_unter,
    ausroller_zustand_lesen, dienen, dienst_zustand_lesen, einrichtung_orte, freigabe_unter,
    hook_befehl, kette, nach_dem_lauf, pruefen_ergebnis, rueckmeldung_lesen, schluessel_laden,
    verbindung,
};
use crate::ausroller::{self, Aufruf, Plattform as _, Schritt};
use crate::client::Plattform as _;
use crate::codes::Code;
use crate::dienst::Peer;
use crate::json::{kanon, lies_streng};
use crate::orte::{self, System};
use crate::rechte::{Konten, KontoArt};
use crate::signatur::{Ed25519, Ed25519Signierer, Signierer, signiert, unterschreiben};
use crate::stamm::{self, Stamm};
use crate::zeilen::{Stelle, Zeile};
use crate::zustand::{Ausroller, Dienst, Kurzstand, Stand};

const T: &str = "da69ca9ef0fa6bb0fe560f7b12c99b6675a2e4deb269f79153ce43434abea520";
const Q: &str = "12563345c1b77295454eb52fdd89282c215cf4fc";

fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(OsString::from).collect()
}

fn bau() -> Ed25519Signierer {
    Ed25519Signierer::aus_seed("bau-1", [7; 32])
}

fn anker_schluessel() -> Ed25519Signierer {
    Ed25519Signierer::aus_seed("anker-1", [9; 32])
}

fn sha(t: &str) -> String {
    formate::kette::sha256_hex(t.as_bytes())
}

fn bauschein(fassung: u64, inhalt: &str) -> Value {
    let mut d = Map::new();
    for (k, v) in [
        ("art", json!("bauschein")),
        ("fassung", json!(1)),
        ("quelle", json!(Q)),
        ("zweig", json!("main")),
        ("plattform", json!(super::super::system().text())),
        ("kern_fassung", json!(fassung)),
        ("paket_sha256", json!(sha(inhalt))),
        ("anker_teile_sha256", json!(T)),
    ] {
        d.insert(k.to_owned(), v);
    }
    unterschreiben(d, &bau()).expect("signed")
}

fn stand(fassung: u64, inhalt: &str) -> Stand {
    Stand {
        paket_sha256: sha(inhalt),
        kern_fassung: fassung,
        anker_teile_sha256: T.to_owned(),
        bauschein: bauschein(fassung, inhalt),
    }
}

fn dienst_zustand() -> Dienst {
    Dienst {
        hoechste_fassung: 41,
        laufend: stand(41, "kern 41"),
        vorgaenger: Some(stand(40, "kern 40")),
        archiv: Vec::new(),
        nonces: Vec::new(),
        geraete_zaehler: std::collections::BTreeMap::new(),
        freigaben: Vec::new(),
        schein_zaehler: 0,
        scheine: Vec::new(),
        abbrueche: Vec::new(),
        nonce_zaehler: 0,
        offene_nonces: Vec::new(),
        bestaetigt_teile: None,
    }
}

/// Every account is "another account": the stand-in for a root file whose orchestrator is the own account.
struct AlleAndere;

impl Konten for AlleAndere {
    fn art(&self, _name: &str) -> KontoArt {
        KontoArt::Andere
    }
}

fn stamm_wert(anker: &str, orchestrator: &str) -> Value {
    use base64::Engine;
    let b64 =
        |s: &Ed25519Signierer| base64::engine::general_purpose::STANDARD.encode(s.oeffentlich());
    json!({
        "fassung": 1, "plattform": super::super::system().text(), "hauptzweig": "main", "anker_konto": anker,
        "orchestrator_konto": orchestrator, "orchestrator_bestaetigt": true,
        "orchestrator_arten": ["werkzeug.befehl"], "freigabe_arten": ["werkzeug.befehl"],
        "schluessel": {"bau": {"bau-1": b64(&bau())}, "anker": {"anker-1": b64(&anker_schluessel())}},
        "geraete": {}, "gesperrt": [], "wartefrist_ms": 0, "schein_frist_ms": 900_000,
        "rp_id": "werkbank.localhost", "origin": "https://werkbank.localhost"
    })
}

/// A world under a folder of the test: the folders of the service with mode 0755 (0700 for the state).
struct Welt {
    t: Ordner,
    orte: Orte,
}

impl Welt {
    fn neu(name: &str) -> Welt {
        let t = Ordner::neu(name);
        let orte = Orte::unter(&t.0, eigene_uid());
        let s = orte.system();
        for f in [
            orte::zustand(s),
            orte::protokoll(s),
            orte::eingang(s),
            orte::ausrollen(s),
            orte::rueckmeldung(s),
            orte::ausroller(s),
            orte::schluessel(s),
        ] {
            std::fs::create_dir_all(orte.pfad(f)).expect("folder");
        }
        let w = Welt { t, orte };
        w.modus_bis_wurzel(w.p(orte::stamm(s)).parent().expect("parent"));
        for f in [orte::zustand(s), orte::ausroller(s), orte::schluessel(s)] {
            std::fs::set_permissions(w.p(f), std::fs::Permissions::from_mode(0o700)).expect("mode");
        }
        w
    }

    fn p(&self, fest: &str) -> PathBuf {
        self.orte.pfad(fest)
    }

    fn s(&self) -> System {
        self.orte.system()
    }

    fn modus_bis_wurzel(&self, ordner: &Path) {
        std::fs::create_dir_all(ordner).expect("folders");
        for a in ordner.ancestors() {
            std::fs::set_permissions(a, std::fs::Permissions::from_mode(0o755)).expect("mode");
            if a == self.t.0 {
                break;
            }
        }
    }

    fn stamm_ablegen(&self, wert: &Value) {
        std::fs::write(
            self.p(orte::stamm(self.s())),
            serde_json::to_vec(wert).expect("json"),
        )
        .expect("root file");
    }

    fn lage(&self, orchestrator: &str) -> Dienstlage {
        let bytes = serde_json::to_vec(&stamm_wert("anker", orchestrator)).expect("json");
        let stamm: Stamm = stamm::lies(&bytes, &AlleAndere).expect("root file");
        let z = dienst_zustand();
        let ordner = self.p(orte::zustand(self.s()));
        std::fs::write(
            ordner.join(orte::DIENST_ZUSTAND),
            serde_json::to_vec(&z).expect("json"),
        )
        .expect("state");
        let pakete = ordner.join("pakete");
        std::fs::create_dir_all(&pakete).expect("packages");
        for i in ["kern 40", "kern 41"] {
            std::fs::write(pakete.join(sha(i)), i).expect("package");
        }
        Dienstlage {
            orte: self.orte.clone(),
            stamm,
            signierer: anker_schluessel(),
            laden_ms: 1_799_999_000_000,
            zustand: Mutex::new(z),
        }
    }

    fn kette_text(fest: &Path, quelle: &str) -> String {
        let mut alles = String::new();
        for e in std::fs::read_dir(fest).expect("chain folder") {
            let p = e.expect("entry").path();
            let name = p.file_name().expect("name").to_string_lossy().into_owned();
            if name.starts_with(&format!("{quelle}-")) {
                alles.push_str(&std::fs::read_to_string(&p).expect("chain"));
            }
        }
        alles
    }
}

fn ich() -> String {
    name_von_uid(eigene_uid())
}

/// An account of this machine that is free for the root file and not `nobody` (a member of `adm`, such as `daemon` on
/// some Linux machines, is not free).
fn frei_ausser_nobody() -> String {
    let u = Unix { orte: Orte::fest() };
    ["daemon", "bin", "_www", "www-data", "sys"]
        .into_iter()
        .find(|n| u.frei(n))
        .expect("a free account")
        .to_owned()
}

fn peer(konto: &str) -> Peer {
    Peer {
        konto: Some(konto.to_owned()),
        eingeschlossen: false,
    }
}

fn wert(antwort: &str) -> Value {
    lies_streng(antwort.as_bytes()).expect("json answer")
}

fn zeile(v: &Value) -> Vec<u8> {
    kanon(v).expect("canonical").into_bytes()
}

// ------------------------------------------------------------------ service

#[test]
fn stand_and_challenge() {
    let w = Welt::neu("stand");
    let l = w.lage(&ich());
    let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
    assert_eq!(a["kern_fassung"], 41);
    assert_eq!(a["paket_sha256"], sha("kern 41"));
    let r = json!({"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": "x"});
    let a = wert(&l.bearbeite(&peer("jemand"), &zeile(&r)));
    let n1 = a["nonce"].as_str().expect("nonce").to_owned();
    let a = wert(&l.bearbeite(&peer("jemand"), &zeile(&r)));
    assert!(crate::json::ist_hex(&n1, 32));
    assert_ne!(a["nonce"], json!(n1));
    // the challenges are in the state file
    let z = dienst_zustand_lesen(&w.orte).expect("state");
    assert_eq!(z.offene_nonces.len(), 2);
    assert_eq!(z.offene_nonces[0].nonce, n1);
    // before stage 4 no line, nothing written
    let a = wert(&l.bearbeite(&peer("jemand"), b"{ }"));
    assert_eq!(a["code"], "anker.nicht_kanonisch");
}

fn bestaetigen(name: &str, fassung: u64, inhalt: &str) -> Vec<u8> {
    zeile(
        &json!({"op": "kern.bestaetigen", "paket": name, "bauschein": bauschein(fassung, inhalt),
                  "begruendung": "Test"}),
    )
}

#[test]
fn a_worker_is_refused_into_the_chain() {
    let w = Welt::neu("worker");
    let l = w.lage(&ich());
    std::fs::write(w.p(orte::eingang(w.s())).join("kern-42.deb"), "kern 42").expect("package");
    let a = wert(&l.bearbeite(&peer("jemand"), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.nachweis_fehlt");
    let protokoll = w.p(orte::protokoll(w.s()));
    let k = Welt::kette_text(&protokoll, "anker");
    assert!(k.contains("\"aktionsname\":\"kern.abgelehnt\""), "{k}");
    assert!(k.contains("anker.nachweis_fehlt"));
    // the chain is readable for every account
    for e in std::fs::read_dir(&protokoll).expect("folder") {
        let m = e.expect("entry").metadata().expect("meta");
        assert_eq!(m.permissions().mode() & 0o777, 0o644);
    }
    let p = formate::kette::pruefe_quelle(&protokoll, "anker", formate::kette::NULL_HASH, None)
        .expect("source");
    assert!(p.ok(), "{}", p.ausgabe());
    // a refusal changes no state and lays no slip
    assert_eq!(dienst_zustand_lesen(&w.orte), Some(dienst_zustand()));
    assert!(!w.p(orte::ausrollen(w.s())).join(orte::SCHEIN).exists());
    // a path is no name of the inbox: the core refuses its form
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("../kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.eingabe_ungueltig");
    // a name the core allows but the platform does not copy (a leading dot) is unreadable
    std::fs::write(w.p(orte::eingang(w.s())).join(".kern-42.deb"), "kern 42").expect("package");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen(".kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.paket_unlesbar");
}

/// Without a proof a caller that is not the orchestrator is refused before the package is copied: no copy lands in the
/// state of the service (finding N1 of the review of the platform; before, every refused request left one).
#[test]
fn a_refused_caller_leaves_no_copy() {
    let w = Welt::neu("kopien");
    let l = w.lage(&ich());
    let s = w.s();
    let pakete = w.p(orte::zustand(s)).join("pakete");
    let vorher = std::fs::read_dir(&pakete).expect("folder").count();
    for i in 0..5 {
        let name = format!("p{i}.deb");
        std::fs::write(w.p(orte::eingang(s)).join(&name), format!("inhalt {i}")).expect("package");
        let a = wert(&l.bearbeite(&peer("jemand"), &bestaetigen(&name, 42, "kern 42")));
        assert_eq!(a["code"], "anker.nachweis_fehlt");
    }
    assert_eq!(std::fs::read_dir(&pakete).expect("folder").count(), vorher);
    // the orchestrator still gets its copy
    std::fs::write(w.p(orte::eingang(s)).join("kern-42.deb"), "kern 42").expect("package");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["ergebnis"], "bestaetigt", "{a}");
    assert_eq!(
        std::fs::read_dir(&pakete).expect("folder").count(),
        vorher + 1
    );
}

/// After every request the service keeps only the copies it still needs: running version, predecessor, packages of the
/// slips it holds (section 8.4, OPEN 25). Folders stay, a link goes without touching its target.
#[test]
fn copies_the_service_no_longer_needs_go() {
    let w = Welt::neu("ausduennen");
    let l = w.lage(&ich());
    let s = w.s();
    let pakete = w.p(orte::zustand(s)).join("pakete");
    std::fs::write(pakete.join(sha("kern 39")), "kern 39").expect("archive copy");
    std::fs::write(pakete.join("rest"), "rest").expect("rest");
    std::fs::create_dir(pakete.join("ordner")).expect("folder");
    let ziel = w.t.0.join("ziel");
    std::fs::write(&ziel, "ziel").expect("target");
    symlink(&ziel, pakete.join("verweis")).expect("link");
    let namen = |p: &Path| {
        let mut n: Vec<String> = std::fs::read_dir(p)
            .expect("folder")
            .map(|e| e.expect("entry").file_name().into_string().expect("name"))
            .collect();
        n.sort();
        n
    };
    // a refusal cleans up as well
    let a = wert(&l.bearbeite(&peer("jemand"), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.nachweis_fehlt");
    let mut soll = vec![sha("kern 40"), sha("kern 41"), "ordner".to_owned()];
    soll.sort();
    assert_eq!(namen(&pakete), soll);
    assert_eq!(std::fs::read(&ziel).expect("target"), b"ziel");
    // a new slip keeps its package
    std::fs::write(w.p(orte::eingang(s)).join("kern-42.deb"), "kern 42").expect("package");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["ergebnis"], "bestaetigt", "{a}");
    assert!(pakete.join(sha("kern 42")).exists());
    // the rollout reports 40 as running without a predecessor: 41 goes to the archive and its copy goes
    let rueck = json!({"hoechste_fassung": 42,
        "laufend": {"paket_sha256": sha("kern 40"), "kern_fassung": 40}, "vorgaenger": null});
    std::fs::write(
        w.p(orte::rueckmeldung(s)).join(orte::STAND),
        rueck.to_string(),
    )
    .expect("report");
    let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
    assert_eq!(a["kern_fassung"], 40, "{a}");
    assert!(!pakete.join(sha("kern 41")).exists());
    assert!(pakete.join(sha("kern 40")).exists());
    assert!(pakete.join(sha("kern 42")).exists());
    // without the folder of the copies nothing fails
    std::fs::remove_dir_all(&pakete).expect("remove");
    let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
    assert_eq!(a["kern_fassung"], 40, "{a}");
}

#[test]
fn the_orchestrator_confirms_and_the_rollout_reports_back() {
    let w = Welt::neu("bestaetigen");
    let l = w.lage(&ich());
    let s = w.s();
    std::fs::write(w.p(orte::eingang(s)).join("kern-42.deb"), "kern 42").expect("package");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["ergebnis"], "bestaetigt", "{a}");
    let kennung = a["kennung"].as_str().expect("id").to_owned();
    assert_eq!(kennung, "as-1799999000000-1");
    // slip and package in ausrollen/, the slip signed by the key of the service
    let ordner = w.p(orte::ausrollen(s));
    let schein =
        lies_streng(&std::fs::read(ordner.join(orte::SCHEIN)).expect("slip")).expect("json");
    let mut liste = std::collections::BTreeMap::new();
    liste.insert("anker-1".to_owned(), anker_schluessel().oeffentlich());
    assert!(signiert(&schein, &liste, &Ed25519));
    assert_eq!(schein["daten"]["kennung"], json!(kennung));
    assert_eq!(
        std::fs::read(ordner.join(orte::PAKET)).expect("package"),
        b"kern 42"
    );
    // the copy of the inbox lies in the state, the state file holds the slip
    let pakete = w.p(orte::zustand(s)).join("pakete");
    assert_eq!(
        std::fs::read(pakete.join(sha("kern 42"))).expect("copy"),
        b"kern 42"
    );
    let z = dienst_zustand_lesen(&w.orte).expect("state");
    assert_eq!(z.hoechste_fassung, 42);
    assert_eq!(z.scheine.len(), 1);
    assert_eq!(z.scheine[0].bauschein, Some(bauschein(42, "kern 42")));
    // the slip sets the confirmed anchor parts
    assert_eq!(z.bestaetigt_teile.as_deref(), Some(T));
    let k = Welt::kette_text(&w.p(orte::protokoll(s)), "anker");
    assert!(k.contains("\"aktionsname\":\"kern.bestaetigt\""), "{k}");
    // the rollout reports 42 as running: the next request takes it over and keeps it
    let rueck = json!({"hoechste_fassung": 42,
        "laufend": {"paket_sha256": sha("kern 42"), "kern_fassung": 42},
        "vorgaenger": {"paket_sha256": sha("kern 41"), "kern_fassung": 41}});
    std::fs::write(
        w.p(orte::rueckmeldung(s)).join(orte::STAND),
        rueck.to_string(),
    )
    .expect("report");
    let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
    assert_eq!(a["kern_fassung"], 42);
    let z = dienst_zustand_lesen(&w.orte).expect("state");
    assert_eq!(z.laufend, stand(42, "kern 42"));
    assert_eq!(z.vorgaenger, Some(stand(41, "kern 41")));
    assert_eq!(z.archiv, [stand(40, "kern 40")]);
    // a second confirmation replaces the slip
    std::fs::write(w.p(orte::eingang(s)).join("kern-43.deb"), "kern 43").expect("package");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-43.deb", 43, "kern 43")));
    assert_eq!(a["kennung"], "as-1799999000000-2");
    assert_eq!(
        std::fs::read(ordner.join(orte::PAKET)).expect("package"),
        b"kern 43"
    );
    // the way back lays the package of the predecessor
    let r = json!({"op": "kern.zurueck", "ziel_paket_sha256": sha("kern 41"), "begruendung": "zurueck"});
    let a = wert(&l.bearbeite(&peer(&ich()), &zeile(&r)));
    assert_eq!(a["ergebnis"], "bestaetigt", "{a}");
    assert_eq!(
        std::fs::read(ordner.join(orte::PAKET)).expect("package"),
        b"kern 41"
    );
    // the slip of the way back starts from the running version the rollout reported, not from the one of the first state
    let schein =
        lies_streng(&std::fs::read(ordner.join(orte::SCHEIN)).expect("slip")).expect("json");
    assert_eq!(schein["daten"]["von_paket_sha256"], json!(sha("kern 42")));
}

#[test]
fn no_slip_no_state() {
    let w = Welt::neu("ohne-schein");
    let l = w.lage(&ich());
    let s = w.s();
    std::fs::write(w.p(orte::eingang(s)).join("kern-42.deb"), "kern 42").expect("package");
    std::fs::remove_dir(w.p(orte::ausrollen(s))).expect("remove");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.intern");
    assert_eq!(dienst_zustand_lesen(&w.orte), Some(dienst_zustand()));
    assert_eq!(*l.zustand.lock().expect("lock"), dienst_zustand());
    // without the chain: no slip, no state, and a refusal is internal as well
    std::fs::create_dir(w.p(orte::ausrollen(s))).expect("folder");
    std::fs::remove_dir_all(w.p(orte::protokoll(s))).expect("remove");
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.intern");
    assert!(!w.p(orte::ausrollen(s)).join(orte::SCHEIN).exists());
    assert_eq!(dienst_zustand_lesen(&w.orte), Some(dienst_zustand()));
    let a = wert(&l.bearbeite(&peer("jemand"), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["code"], "anker.intern");
    let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
    assert_eq!(a["kern_fassung"], 41);
    std::fs::create_dir(w.p(orte::protokoll(s))).expect("folder");
    std::fs::remove_dir(w.p(orte::ausrollen(s))).expect("remove");
    // a state that cannot be written: the answer is internal, no slip, the state in memory stays
    std::fs::create_dir(w.p(orte::ausrollen(s))).expect("folder");
    let zustand = w.p(orte::zustand(s));
    let gesperrt = ModusBis::setzen(&zustand, 0o500);
    let a = wert(&l.bearbeite(&peer(&ich()), &bestaetigen("kern-42.deb", 42, "kern 42")));
    drop(gesperrt);
    assert_eq!(a["code"], "anker.intern");
    assert!(!w.p(orte::ausrollen(s)).join(orte::SCHEIN).exists());
    assert_eq!(*l.zustand.lock().expect("lock"), dienst_zustand());
    assert_eq!(dienst_zustand_lesen(&w.orte), Some(dienst_zustand()));
}

#[test]
fn reports_only_from_root() {
    let w = Welt::neu("rueck");
    let ordner = w.p(orte::rueckmeldung(w.s()));
    let rueck = json!({"hoechste_fassung": 1,
        "laufend": {"paket_sha256": sha("a"), "kern_fassung": 1}, "vorgaenger": null});
    std::fs::write(ordner.join(orte::STAND), rueck.to_string()).expect("report");
    assert!(rueckmeldung_lesen(&w.orte).is_some());
    assert!(rueckmeldung_lesen(&Orte::unter(&w.t.0, eigene_uid() + 1)).is_none());
    std::fs::remove_file(ordner.join(orte::STAND)).expect("remove");
    symlink(w.t.0.join("x"), ordner.join(orte::STAND)).expect("link");
    std::fs::write(w.t.0.join("x"), rueck.to_string()).expect("target");
    assert!(rueckmeldung_lesen(&w.orte).is_none());
}

#[test]
fn a_connection_line_by_line() {
    let w = Welt::neu("verbindung");
    let l = w.lage(&ich());
    let (mut a, b) = UnixStream::pair().expect("pair");
    let faden = std::thread::spawn(move || verbindung(&l, &b));
    a.write_all(b"{\"op\":\"kern.stand\"}\n{\"op\":\"x\"}\n")
        .expect("write");
    let mut leser = Leser::default();
    let eins = leser.zeile(&a, Duration::from_secs(5));
    let zwei = leser.zeile(&a, Duration::from_secs(5));
    let Gelesen::Zeile(eins) = eins else {
        panic!("{eins:?}")
    };
    assert_eq!(wert(&String::from_utf8_lossy(&eins))["kern_fassung"], 41);
    assert_eq!(
        zwei,
        Gelesen::Zeile(
            br#"{"code":"anker.op_unbekannt","grund":"Vorgang unbekannt","ok":false}"#.to_vec()
        )
    );
    // a line over the limit: one answer, then the end
    let gross = vec![b'x'; crate::dienst::ZEILE_GRENZE + 2];
    let schreiber = nebenher(&a, gross);
    let drei = leser.zeile(&a, Duration::from_secs(5));
    assert_eq!(
        drei,
        Gelesen::Zeile(
            br#"{"code":"anker.zu_gross","grund":"Zeile zu gross","ok":false}"#.to_vec()
        )
    );
    assert_eq!(leser.zeile(&a, Duration::from_secs(5)), Gelesen::Ende);
    // the service may close before the last bytes are written
    let _ = schreiber.join().expect("writer");
    faden.join().expect("thread");
}

#[test]
fn reading_lines() {
    let (mut a, b) = UnixStream::pair().expect("pair");
    let mut l = Leser::default();
    a.write_all(b"eins\nzw").expect("write");
    assert_eq!(
        l.zeile(&b, Duration::from_secs(5)),
        Gelesen::Zeile(b"eins".to_vec())
    );
    let start = Instant::now();
    assert_eq!(l.zeile(&b, Duration::from_millis(200)), Gelesen::Ende);
    assert!(start.elapsed() < Duration::from_secs(5));
    a.write_all(b"ei\n\n").expect("write");
    assert_eq!(
        l.zeile(&b, Duration::from_secs(5)),
        Gelesen::Zeile(b"zwei".to_vec())
    );
    assert_eq!(
        l.zeile(&b, Duration::from_secs(5)),
        Gelesen::Zeile(Vec::new())
    );
    // exactly the limit is a line, one byte more is too big
    let mut genau = vec![b'a'; crate::dienst::ZEILE_GRENZE];
    genau.push(b'\n');
    let schreiber = nebenher(&a, genau);
    let Gelesen::Zeile(z) = l.zeile(&b, Duration::from_secs(5)) else {
        panic!("line")
    };
    assert_eq!(z.len(), crate::dienst::ZEILE_GRENZE);
    let mut zu = vec![b'a'; crate::dienst::ZEILE_GRENZE + 1];
    zu.push(b'\n');
    schreiber.join().expect("writer").expect("write");
    let schreiber = nebenher(&a, zu);
    let Gelesen::ZuGross(z) = l.zeile(&b, Duration::from_secs(5)) else {
        panic!("too big")
    };
    // the reader stops after the limit; the rest stays unread, so the writer ends with the stream
    drop(l);
    drop(b);
    let _ = schreiber.join().expect("writer");
    assert_eq!(z.len(), crate::dienst::ZEILE_GRENZE + 1);
    endpunkt::schreiben(&a, b"x", Duration::from_secs(1)).expect_err("closed");
    let (a, b) = UnixStream::pair().expect("pair");
    drop(a);
    assert_eq!(
        Leser::default().zeile(&b, Duration::from_secs(5)),
        Gelesen::Ende
    );
}

/// Writes `bytes` from a thread of its own: a socket pair holds less than a long line (macOS: 8 KiB).
fn nebenher(a: &UnixStream, bytes: Vec<u8>) -> std::thread::JoinHandle<std::io::Result<()>> {
    let mut a = a.try_clone().expect("clone");
    std::thread::spawn(move || a.write_all(&bytes))
}

#[test]
fn the_endpoint_serves_and_measures() {
    let w = Welt::neu("endpunkt");
    let lage = Arc::new(w.lage(&ich()));
    let pfad = w.t.0.join("a.sock");
    let e = Endpunkt::anlegen(&pfad).expect("endpoint");
    let m = std::fs::symlink_metadata(&pfad).expect("socket");
    assert_eq!(m.permissions().mode() & 0o777, 0o666);
    // exclusive: a second one, an orphan, a file or a link at the path is refused
    assert!(Endpunkt::anlegen(&pfad).is_none());
    std::fs::write(w.t.0.join("f"), b"").expect("file");
    assert!(Endpunkt::anlegen(&w.t.0.join("f")).is_none());
    symlink(w.t.0.join("fehlt"), w.t.0.join("v")).expect("link");
    assert!(Endpunkt::anlegen(&w.t.0.join("v")).is_none());
    assert!(Endpunkt::anlegen(&w.t.0.join("fehlt/a.sock")).is_none());
    let e = Arc::new(e);
    let (e2, l2) = (Arc::clone(&e), Arc::clone(&lage));
    std::thread::spawn(move || dienen(&e2, &l2));
    // the client measures the server before the first byte
    let (s, uid) = endpunkt::verbinden(&pfad).expect("connect");
    assert_eq!(uid, Some(eigene_uid()));
    endpunkt::schreiben(&s, br#"{"op":"kern.stand"}"#, Duration::from_secs(5)).expect("write");
    let Gelesen::Zeile(a) = Leser::default().zeile(&s, Duration::from_secs(10)) else {
        panic!("answer")
    };
    assert_eq!(wert(&String::from_utf8_lossy(&a))["kern_fassung"], 41);
    drop(s);
    // the client of the program against the same endpoint, at a place of the test
    let mut c = ClientUnix {
        u: Unix {
            orte: w.orte.clone(),
        },
        strom: None,
    };
    assert_eq!(c.senden("x"), None);
    c.strom = Some(UnixStream::connect(&pfad).expect("connect"));
    let a = c.senden(r#"{"op":"kern.stand"}"#).expect("answer");
    assert_eq!(wert(&String::from_utf8_lossy(&a))["kern_fassung"], 41);
    // at most JE_KONTO of one account at once: the next one is closed without an answer. The places of the earlier
    // connections (`c` and the dropped one) are given back by their threads, a moment after the close; so the places are
    // filled until JE_KONTO connections each got an answer, which proves that they are the ones that hold them
    c.strom = None;
    let offen = konto_fuellen(&pfad);
    let mut zu_viel = UnixStream::connect(&pfad).expect("connect");
    // below LESEFRIST: a connection that was held and ended by the time limit of the line would end later than this
    zu_viel
        .set_read_timeout(Some(Duration::from_secs(8)))
        .expect("timeout");
    let start = Instant::now();
    let mut b = [0u8; 1];
    assert_eq!(zu_viel.read(&mut b).expect("end"), 0);
    assert!(start.elapsed() < Duration::from_secs(8));
    drop(offen);
    // once they are gone, a new one is served again: their places come back as their threads end, so the client
    // tries again until it is served, at most 20 s
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let (s, _) = endpunkt::verbinden(&pfad).expect("connect");
        let geschrieben =
            endpunkt::schreiben(&s, br#"{"op":"kern.stand"}"#, Duration::from_secs(5)).is_ok();
        if geschrieben
            && matches!(
                Leser::default().zeile(&s, Duration::from_secs(10)),
                Gelesen::Zeile(_)
            )
        {
            break;
        }
        assert!(Instant::now() < ende, "not served again");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `JE_KONTO` connections of this account that each got an answer, so the account holds all its places. A connection
/// without a place is closed by the endpoint; then the round starts again, because the places of earlier connections
/// are given back a moment after they closed. At most 30 s.
fn konto_fuellen(pfad: &Path) -> Vec<UnixStream> {
    let ende = Instant::now() + Duration::from_secs(30);
    loop {
        let mut offen = Vec::new();
        while offen.len() < super::JE_KONTO {
            let (s, _) = endpunkt::verbinden(pfad).expect("connect");
            let bedient =
                endpunkt::schreiben(&s, br#"{"op":"kern.stand"}"#, Duration::from_secs(5)).is_ok()
                    && matches!(
                        Leser::default().zeile(&s, Duration::from_secs(10)),
                        Gelesen::Zeile(_)
                    );
            if !bedient {
                break;
            }
            offen.push(s);
        }
        if offen.len() == super::JE_KONTO {
            return offen;
        }
        drop(offen);
        assert!(Instant::now() < ende, "the places were not given back");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The places of the endpoint: at most `JE_KONTO` per account; all other accounts together hold at most
/// `VERBINDUNGEN - 2 * JE_KONTO`, so the orchestrator and root keep their places; a place given back is free again.
#[test]
fn places_per_account_and_for_the_orchestrator() {
    use super::{Belegung, JE_KONTO, VERBINDUNGEN};
    let mut b = Belegung::default();
    let fremde = VERBINDUNGEN - 2 * JE_KONTO;
    // other accounts fill their places, JE_KONTO each
    for i in 0..fremde {
        let uid = 1000 + u32::try_from(i / JE_KONTO).expect("uid");
        assert!(b.nehmen(uid, false), "{i}");
    }
    assert!(!b.nehmen(1000, false));
    assert!(!b.nehmen(2000, false));
    // the orchestrator and root still get theirs, JE_KONTO each, not more
    for _ in 0..JE_KONTO {
        assert!(b.nehmen(7, true));
        assert!(b.nehmen(0, true));
    }
    assert!(!b.nehmen(7, true));
    assert!(!b.nehmen(0, true));
    // a place given back is free again, for the same kind
    b.geben(1000, false);
    assert!(b.nehmen(2000, false));
    assert!(!b.nehmen(2001, false));
    b.geben(7, true);
    assert!(!b.nehmen(2001, false));
    assert!(b.nehmen(7, true));
    assert!(!b.nehmen(7, true));
    // an account that gave back all its places starts from zero
    for _ in 0..JE_KONTO {
        b.geben(0, true);
    }
    for _ in 0..JE_KONTO {
        assert!(b.nehmen(0, true));
    }
    assert!(!b.nehmen(0, true));
    // root and the measured orchestrator have places of their own, nobody else
    assert!(super::vorrang(0, 0, Some(7)));
    assert!(super::vorrang(7, 0, Some(7)));
    assert!(!super::vorrang(8, 0, Some(7)));
    assert!(!super::vorrang(8, 0, None));
    assert!(super::vorrang(0, 0, None));
}

/// Slow clients of one account (a line every 300 ms, within the time for a line) do not hold the endpoint: one account
/// gets at most `JE_KONTO` places, and each connection ends after the longest time (here 2 s). Then a new client is
/// served (finding M2 of the review of the platform; before, 16 such clients held it for good).
#[test]
fn slow_clients_do_not_hold_the_endpoint() {
    let w = Welt::neu("voll");
    let lage = Arc::new(w.lage(&ich()));
    let pfad = w.t.0.join("a.sock");
    let e = Arc::new(Endpunkt::anlegen(&pfad).expect("endpoint"));
    let (e2, l2) = (Arc::clone(&e), Arc::clone(&lage));
    std::thread::spawn(move || super::dienen_bis(&e2, &l2, Duration::from_secs(2)));
    let start = Instant::now();
    let halter: Vec<_> = (0..super::VERBINDUNGEN)
        .map(|_| {
            let s = UnixStream::connect(&pfad).expect("connect");
            std::thread::spawn(move || {
                let (mut antworten, mut letzte) = (0u32, None);
                while start.elapsed() < Duration::from_secs(6) {
                    if endpunkt::schreiben(&s, br#"{"op":"kern.stand"}"#, Duration::from_secs(2))
                        .is_err()
                    {
                        break;
                    }
                    if !matches!(
                        Leser::default().zeile(&s, Duration::from_secs(2)),
                        Gelesen::Zeile(_)
                    ) {
                        break;
                    }
                    antworten += 1;
                    letzte = Some(start.elapsed());
                    std::thread::sleep(Duration::from_millis(300));
                }
                (antworten, letzte)
            })
        })
        .collect();
    let ergebnisse: Vec<(u32, Option<Duration>)> = halter
        .into_iter()
        .map(|h| h.join().expect("join"))
        .collect();
    // JE_KONTO of them were served, the others closed without an answer
    let bedient = ergebnisse.iter().filter(|(a, _)| *a > 0).count();
    assert_eq!(bedient, super::JE_KONTO, "{ergebnisse:?}");
    // no connection got an answer after its longest time (2 s and the time of one round)
    for (_, letzte) in &ergebnisse {
        assert!(
            letzte.is_none_or(|t| t < Duration::from_secs(3)),
            "{ergebnisse:?}"
        );
    }
    // then a new client is served
    let (s, _) = endpunkt::verbinden(&pfad).expect("connect");
    endpunkt::schreiben(&s, br#"{"op":"kern.stand"}"#, Duration::from_secs(5)).expect("write");
    assert!(matches!(
        Leser::default().zeile(&s, Duration::from_secs(10)),
        Gelesen::Zeile(_)
    ));
}

/// The mode of the socket is set without following a link, and only on the socket that was bound: a link at the path
/// or another socket is refused, and the target of the link keeps its mode (finding N4 of the review of the platform).
#[test]
fn the_mode_of_the_socket_follows_no_link() {
    use std::os::unix::fs::MetadataExt;
    let t = Ordner::neu("modus");
    let pfad = t.0.join("a.sock");
    let hoerer = std::os::unix::net::UnixListener::bind(&pfad).expect("bind");
    let m = std::fs::symlink_metadata(&pfad).expect("socket");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600)).expect("mode");
    // another inode or device: refused
    assert!(endpunkt::socket_modus(&pfad, m.dev(), m.ino() + 1).is_err());
    assert!(endpunkt::socket_modus(&pfad, m.dev() + 1, m.ino()).is_err());
    // the bound socket: 0666
    endpunkt::socket_modus(&pfad, m.dev(), m.ino()).expect("mode");
    let n = std::fs::symlink_metadata(&pfad).expect("socket");
    assert_eq!(n.permissions().mode() & 0o777, 0o666);
    // the socket swapped for a link to a file: refused, the file keeps its mode
    let ziel = t.0.join("zustand.json");
    std::fs::write(&ziel, b"{}").expect("file");
    std::fs::set_permissions(&ziel, std::fs::Permissions::from_mode(0o600)).expect("mode");
    std::fs::remove_file(&pfad).expect("remove");
    symlink(&ziel, &pfad).expect("link");
    let v = std::fs::symlink_metadata(&pfad).expect("link");
    assert!(endpunkt::socket_modus(&pfad, v.dev(), v.ino()).is_err());
    assert!(endpunkt::socket_modus(&pfad, m.dev(), m.ino()).is_err());
    let z = std::fs::metadata(&ziel).expect("file");
    assert_eq!(z.permissions().mode() & 0o777, 0o600);
    // a file at the path: refused, its mode stays
    std::fs::remove_file(&pfad).expect("remove");
    std::fs::write(&pfad, b"").expect("file");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let f = std::fs::symlink_metadata(&pfad).expect("file");
    assert!(endpunkt::socket_modus(&pfad, f.dev(), f.ino()).is_err());
    let f = std::fs::symlink_metadata(&pfad).expect("file");
    assert_eq!(f.permissions().mode() & 0o777, 0o600);
    // nothing at the path: an error
    std::fs::remove_file(&pfad).expect("remove");
    assert!(endpunkt::socket_modus(&pfad, f.dev(), f.ino()).is_err());
    drop(hoerer);
}

#[test]
fn the_endpoint_is_removed_only_if_still_its_own() {
    let t = Ordner::neu("ende");
    let pfad = t.0.join("a.sock");
    drop(Endpunkt::anlegen(&pfad).expect("endpoint"));
    assert!(!pfad.exists());
    let e = Endpunkt::anlegen(&pfad).expect("endpoint");
    std::fs::remove_file(&pfad).expect("remove");
    std::fs::write(&pfad, b"fremd").expect("file");
    drop(e);
    assert_eq!(std::fs::read(&pfad).expect("stays"), b"fremd");
    // a missing endpoint is no connection
    assert!(endpunkt::verbinden(&t.0.join("fehlt.sock")).is_none());
    let mut c = ClientUnix {
        u: Unix {
            orte: Orte::unter(&t.0, eigene_uid()),
        },
        strom: None,
    };
    assert_eq!(c.verbinden(), None);
    // the client asks the question of the root file like the platform
    assert!(!c.frei("kein-konto-dieses-namens"));
    assert!(c.frei("nobody"));
}

// ------------------------------------------------------------------ start, key, chain

#[test]
fn start_at_the_places_of_the_test() {
    let w = Welt::neu("start");
    let s = w.s();
    assert_eq!(anker_unter(&w.orte, &args(&["x"])), 64);
    assert_eq!(anker_unter(&w.orte, &[]), 78);
    // the own account is root at these places, so it can never be the account of the service: invalid
    w.stamm_ablegen(&stamm_wert(&ich(), "daemon"));
    assert_eq!(anker_unter(&w.orte, &[]), 78);
    assert!(!w.p(orte::endpunkt(s)).exists());
}

/// The start measures the stores at their fixed places: the mode without following a link, and every entry below with
/// a path that the measuring of rights takes.
#[test]
fn the_start_measures_the_stores() {
    use crate::stamm::Ablage as _;
    use crate::start::{Eintrag, Plattform as _};
    // a short name: the path of a socket has at most 104 bytes under macOS
    let w = Welt::neu("ab");
    let s = w.s();
    let mut p = super::StartUnix {
        u: Unix {
            orte: w.orte.clone(),
        },
        endpunkt: None,
        abschirmen: kernabbild::abschirmen,
    };
    // the root file through the start platform, and the own account
    w.stamm_ablegen(&json!({"x": 1}));
    assert_eq!(
        p.lies(orte::stamm(s), 100).as_deref(),
        Some(&br#"{"x":1}"#[..])
    );
    assert_eq!(p.lies("/fehlt", 100), None);
    assert_eq!(
        p.eigenes_konto(),
        name_von_uid(rustix::process::geteuid().as_raw())
    );
    // the endpoint once, then never over something that is there
    std::fs::create_dir_all(w.p(orte::endpunkt(s)).parent().expect("folder")).expect("folder");
    assert!(p.endpunkt_anlegen());
    assert!(p.endpunkt.is_some());
    let mut zweiter = super::StartUnix {
        u: Unix {
            orte: w.orte.clone(),
        },
        endpunkt: None,
        abschirmen: kernabbild::abschirmen,
    };
    assert!(!zweiter.endpunkt_anlegen());
    assert!(zweiter.endpunkt.is_none());
    // the start asks the question of the root file like the platform
    assert!(!zweiter.frei("kein-konto-dieses-namens"));
    assert!(zweiter.frei("nobody"));
    // a refused shield stops the start, a shield with a note does not
    zweiter.abschirmen = || Err(kernabbild::Abbruch::MusterPipe);
    assert!(!zweiter.kernabbild_abschirmen());
    zweiter.abschirmen = || Ok(kernabbild::Abgeschirmt { hinweis: None });
    assert!(zweiter.kernabbild_abschirmen());
    let zustand = orte::zustand(s);
    assert_eq!(p.modus(zustand), Some(0o700));
    assert_eq!(p.eintraege(zustand), Some(Vec::new()));
    let ordner = w.p(zustand);
    std::fs::create_dir(ordner.join("pakete")).expect("folder");
    std::fs::write(ordner.join("pakete").join("a"), b"").expect("file");
    std::fs::set_permissions(
        ordner.join("pakete").join("a"),
        std::fs::Permissions::from_mode(0o640),
    )
    .expect("mode");
    let e = p.eintraege(zustand).expect("entries");
    assert_eq!(
        e,
        vec![
            Eintrag {
                pfad: format!("{zustand}/pakete"),
                ordner: true,
            },
            Eintrag {
                pfad: format!("{zustand}/pakete/a"),
                ordner: false,
            },
        ]
    );
    assert_eq!(p.modus(&e[1].pfad), Some(0o640));
    assert_eq!(p.rechte(&e[1].pfad).expect("rights").besitzer, ich());
    // a trailing slash of the store changes no path
    assert_eq!(p.eintraege(&format!("{zustand}/")), Some(e));
    // nothing to measure: a missing place, a file as store
    assert_eq!(p.modus("/fehlt"), None);
    assert_eq!(p.eintraege("/fehlt"), None);
    assert_eq!(p.eintraege(&format!("{zustand}/pakete/a")), None);
}

/// A report of the rollout that cannot be written ends the request internal, and the state stays as it was.
#[test]
fn a_report_that_cannot_be_written() {
    let w = Welt::neu("rueckmeldung");
    let l = w.lage(&ich());
    let s = w.s();
    let rueck = json!({"hoechste_fassung": 41,
        "laufend": {"paket_sha256": sha("kern 40"), "kern_fassung": 40}, "vorgaenger": null});
    std::fs::write(
        w.p(orte::rueckmeldung(s)).join(orte::STAND),
        rueck.to_string(),
    )
    .expect("report");
    let ordner = w.p(orte::zustand(s));
    let sperre = ModusBis::setzen(&ordner, 0o500);
    let gesperrt = std::fs::write(ordner.join("probe"), b"").is_err();
    if gesperrt {
        let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
        assert_eq!(a["code"], "anker.intern", "{a}");
        assert_eq!(*l.zustand.lock().expect("lock"), dienst_zustand());
    }
    drop(sperre);
    let a = wert(&l.bearbeite(&peer("jemand"), br#"{"op":"kern.stand"}"#));
    assert_eq!(a["kern_fassung"], 40, "{a}");
    assert_eq!(
        dienst_zustand_lesen(&w.orte).map(|z| z.laufend),
        Some(stand(40, "kern 40"))
    );
}

/// The client at the places of the test, against a valid root file: without an endpoint the service is not reachable;
/// an endpoint of another account than `anker_konto` is not genuine.
#[test]
fn the_client_measures_root_file_and_server() {
    // a short name: the path of a socket has at most 104 bytes under macOS
    let w = Welt::neu("ce");
    let s = w.s();
    w.stamm_ablegen(&stamm_wert("nobody", &frei_ausser_nobody()));
    let lauf = |w: &Welt| {
        let mut c = ClientUnix {
            u: Unix {
                orte: w.orte.clone(),
            },
            strom: None,
        };
        crate::client::client(&mut c, &args(&[r#"{"op":"kern.stand"}"#])).code
    };
    assert_eq!(lauf(&w).as_deref(), Some("anker.nicht_erreichbar"));
    let pfad = w.p(orte::endpunkt(s));
    std::fs::create_dir_all(pfad.parent().expect("folder")).expect("folder");
    let _e = Endpunkt::anlegen(&pfad).expect("endpoint");
    assert_eq!(lauf(&w).as_deref(), Some("anker.dienst_unecht"));
}

#[test]
fn the_key_of_the_service() {
    let w = Welt::neu("schluessel");
    let datei = w.p(orte::schluessel(w.s())).join(orte::SCHLUESSEL_DATEI);
    assert_eq!(
        schluessel_laden(&w.orte).err(),
        Some(Code::SchluesselRechte)
    );
    let seed = {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode([9u8; 32])
    };
    std::fs::write(&datei, json!({"kid": "anker-1", "seed": seed}).to_string()).expect("key");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let k = schluessel_laden(&w.orte).expect("key");
    assert_eq!(k.kid(), "anker-1");
    assert_eq!(k.oeffentlich(), anker_schluessel().oeffentlich());
    for m in [0o640, 0o604, 0o610] {
        std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(m)).expect("mode");
        assert_eq!(
            schluessel_laden(&w.orte).err(),
            Some(Code::SchluesselRechte),
            "{m:o}"
        );
    }
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
    // a folder in the place of the key, of the own account and without bits for others, is no key
    let aussen = w.t.0.join("schluessel-alt");
    std::fs::rename(&datei, &aussen).expect("move");
    std::fs::create_dir(&datei).expect("folder");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o700)).expect("mode");
    assert_eq!(
        schluessel_laden(&w.orte).err(),
        Some(Code::SchluesselRechte)
    );
    std::fs::remove_dir(&datei).expect("folder");
    std::fs::rename(&aussen, &datei).expect("move");
    for falsch in [
        json!({"kid": "a", "seed": "AA=="}),
        json!({"kid": "a", "seed": seed, "x": 1}),
        json!({"kid": "a"}),
    ] {
        std::fs::write(&datei, falsch.to_string()).expect("key");
        assert_eq!(
            schluessel_laden(&w.orte).err(),
            Some(Code::Intern),
            "{falsch}"
        );
    }
    std::fs::remove_file(&datei).expect("remove");
    symlink(w.t.0.join("k"), &datei).expect("link");
    std::fs::write(
        w.t.0.join("k"),
        json!({"kid": "a", "seed": seed}).to_string(),
    )
    .expect("key");
    assert_eq!(
        schluessel_laden(&w.orte).err(),
        Some(Code::SchluesselRechte)
    );
    std::fs::remove_file(&datei).expect("remove");
    std::fs::create_dir(&datei).expect("folder");
    assert_eq!(
        schluessel_laden(&w.orte).err(),
        Some(Code::SchluesselRechte)
    );
}

#[test]
fn chain_files() {
    let t = Ordner::neu("kette");
    let z = Zeile::Abgelehnt {
        code: Code::Gesperrt,
        kennung: None,
        stelle: Stelle::Dienst,
        vorgang: "kern.bestaetigen".into(),
    };
    assert!(kette(
        &t.0,
        "anker",
        0o644,
        1_797_000_000_000,
        &[z.clone(), z.clone()]
    ));
    let datei = t.0.join("anker-2026-12.jsonl");
    assert_eq!(
        std::fs::metadata(&datei)
            .expect("chain")
            .permissions()
            .mode()
            & 0o777,
        0o644
    );
    assert_eq!(
        std::fs::read_to_string(&datei)
            .expect("chain")
            .lines()
            .count(),
        2
    );
    assert!(!kette(
        &t.0,
        "fremd",
        0o644,
        1_797_000_000_000,
        std::slice::from_ref(&z)
    ));
    assert!(kette(&t.0, "fremd", 0o644, 1_797_000_000_000, &[]));
    // a month file that is a link is refused
    std::fs::write(t.0.join("ziel"), b"").expect("file");
    symlink(t.0.join("ziel"), t.0.join("ausrollen-2026-12.jsonl")).expect("link");
    assert!(!kette(&t.0, "ausrollen", 0o600, 1_797_000_000_000, &[z]));
    assert_eq!(std::fs::read(t.0.join("ziel")).expect("target"), b"");
    let o = KettenOeffner { modus: 0o600 };
    assert_eq!(
        formate::kette::Oeffner::laenge(&o, &datei).expect("length"),
        std::fs::metadata(&datei).expect("meta").len()
    );
}

// ------------------------------------------------------------------ check command

#[test]
fn the_check_command() {
    let w = Welt::neu("pruefen");
    let s = w.s();
    assert_eq!(anker_unter(&w.orte, &args(&["pruefen", "x"])), 64);
    assert_eq!(anker_unter(&w.orte, &args(&["pruefen"])), 1);
    assert_eq!(
        hook_codes(&w),
        [Code::HarnessUngebunden, Code::HookUngebunden]
    );
    let orte4 = einrichtung_orte(s);
    let ordner = orte4[0].rsplit_once('/').expect("folder").0;
    for p in orte4 {
        let p = w.p(p);
        w.modus_bis_wurzel(p.parent().expect("parent"));
        std::fs::write(&p, b"").expect("file");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
    }
    let eintrag = |befehl: &str| {
        json!({"hooks": {"PreToolUse": [{"matcher": "*", "hooks": [{"type": "command", "command": befehl}]}]}})
            .to_string()
    };
    std::fs::write(w.p(orte4[2]), eintrag(orte4[0])).expect("entry");
    assert_eq!(hook_codes(&w), []);
    // hook and harness bound: the only finding is the account (section 9.4), here without a root file
    let alle = pruefen_ergebnis(&w.orte, &args(&["pruefen"]));
    assert_eq!((alle.exit, alle.codes), (1, vec![konto_ohne_stamm()]));
    assert_eq!(anker_unter(&w.orte, &args(&["pruefen"])), 1);
    std::fs::write(w.p(orte4[2]), eintrag("werkbank-gate")).expect("entry");
    assert_eq!(hook_codes(&w), [Code::HookUngebunden]);
    // the program is measured where the command points: a link, a dot or a missing file is unbound
    let gate = w.p(orte4[0]);
    let anderes = gate.with_file_name("anderes-gate");
    std::fs::write(&anderes, b"").expect("file");
    std::fs::set_permissions(&anderes, std::fs::Permissions::from_mode(0o757)).expect("mode");
    std::fs::write(w.p(orte4[2]), eintrag(&format!("{ordner}/anderes-gate"))).expect("entry");
    assert_eq!(hook_codes(&w), [Code::HookUngebunden]);
    std::fs::set_permissions(&anderes, std::fs::Permissions::from_mode(0o755)).expect("mode");
    assert_eq!(hook_codes(&w), []);
    symlink(&gate, gate.with_file_name("verweis")).expect("link");
    for befehl in [
        format!("{ordner}/verweis"),
        format!("{ordner}/./werkbank-gate"),
        format!("{ordner}/../bin/werkbank-gate"),
        format!("{ordner}/fehlt"),
        format!("{ordner}/fehlt --x"),
        format!("{ordner}/verweis --x"),
        format!("{} $HOME", orte4[0]),
    ] {
        std::fs::write(w.p(orte4[2]), eintrag(&befehl)).expect("entry");
        assert_eq!(hook_codes(&w), [Code::HookUngebunden], "{befehl}");
    }
    // an argument is measured at the program before it
    std::fs::write(w.p(orte4[2]), eintrag(&format!("{} --x", orte4[0]))).expect("entry");
    assert_eq!(hook_codes(&w), []);
    std::fs::set_permissions(&gate, std::fs::Permissions::from_mode(0o757)).expect("mode");
    assert_eq!(hook_codes(&w), [Code::HookUngebunden]);
    std::fs::set_permissions(&gate, std::fs::Permissions::from_mode(0o755)).expect("mode");
    std::fs::write(w.p(orte4[2]), eintrag(orte4[0])).expect("entry");
    assert_eq!(hook_codes(&w), []);
    std::fs::set_permissions(w.p(orte4[3]), std::fs::Permissions::from_mode(0o757)).expect("mode");
    assert_eq!(hook_codes(&w), [Code::HarnessUngebunden]);
}

/// The codes of the check command at the places of `w` about hook and harness; the account has tests of its own.
fn hook_codes(w: &Welt) -> Vec<Code> {
    pruefen_ergebnis(&w.orte, &args(&["pruefen"]))
        .codes
        .into_iter()
        .filter(|c| matches!(c, Code::HookUngebunden | Code::HarnessUngebunden))
        .collect()
}

/// The finding of the account without a root file: under Linux the code of the root file, under macOS "not built".
fn konto_ohne_stamm() -> Code {
    if cfg!(target_os = "linux") {
        Code::StammRechte
    } else {
        Code::KontoNichtGebaut
    }
}

/// The check command reads the account of the orchestrator from the root file (section 9.4): a free account of this
/// machine whose home and run folder are missing below the folder of the test, so both count as open for every
/// account; its groups decide `anker.konto_admin` as `id -Gn` shows them. A root file with an account that is not free
/// is `anker.stamm_ungueltig`.
#[cfg(target_os = "linux")]
#[test]
fn the_check_command_reads_the_account() {
    let w = Welt::neu("pruefen-konto");
    let orchestrator = frei_ausser_nobody();
    w.stamm_ablegen(&stamm_wert("nobody", &orchestrator));
    let aus = std::process::Command::new("/usr/bin/id")
        .arg("-Gn")
        .arg(&orchestrator)
        .env_clear()
        .output()
        .expect("id");
    assert!(aus.status.success());
    let admin = String::from_utf8(aus.stdout)
        .expect("UTF-8")
        .split_whitespace()
        .any(|g| crate::pruefbefehl::ADMIN_GRUPPEN.contains(&g));
    let mut erwartet = vec![Code::HarnessUngebunden, Code::HookUngebunden];
    if admin {
        erwartet.push(Code::KontoAdmin);
    }
    erwartet.extend([Code::KontoLesbar, Code::KontoSchreibbar]);
    let r = pruefen_ergebnis(&w.orte, &args(&["pruefen"]));
    assert_eq!((r.exit, r.codes), (1, erwartet), "{orchestrator}");
    w.stamm_ablegen(&stamm_wert("nobody", "kein-konto-dieses-namens"));
    let r = pruefen_ergebnis(&w.orte, &args(&["pruefen"]));
    assert_eq!(
        r.codes,
        [
            Code::HarnessUngebunden,
            Code::HookUngebunden,
            Code::StammUngueltig
        ]
    );
}

/// Under macOS the check of the account is not built: `anker.konto_nicht_gebaut`, never green.
#[cfg(not(target_os = "linux"))]
#[test]
fn the_check_of_the_account_is_not_built_here() {
    let w = Welt::neu("pruefen-konto");
    w.stamm_ablegen(&stamm_wert("nobody", &frei_ausser_nobody()));
    let r = pruefen_ergebnis(&w.orte, &args(&["pruefen"]));
    assert!(r.codes.contains(&Code::KontoNichtGebaut), "{:?}", r.codes);
}

/// What cannot be measured is never "measured: nobody": no empty lists, `None` from the storage.
#[test]
fn unmeasured_is_never_nobody() {
    use crate::stamm::Ablage as _;
    let f = super::fehlt();
    assert!(!f.schreibbar.is_empty() && !f.lesbar.is_empty());
    assert!(f.verweis && !f.vorfahren_ok && f.besitzer.is_empty());
    let w = Welt::neu("ungemessen");
    let u = Unix {
        orte: w.orte.clone(),
    };
    assert_eq!(u.rechte("/fehlt/ganz"), None);
    let r = u.rechte(orte::zustand(w.s())).expect("measured");
    assert!(!r.schreibbar.is_empty() && !r.lesbar.is_empty());
    assert_eq!(super::hook_programm(&u, ""), f);
    assert_eq!(super::hook_programm(&u, "gate"), f);
}

#[test]
fn commands_of_the_hooks() {
    let e = |befehle: &[&str]| {
        let hooks: Vec<Value> = befehle
            .iter()
            .map(|b| json!({"type": "command", "command": b}))
            .collect();
        json!({"hooks": {"PreToolUse": [{"hooks": hooks}], "Stop": [{"hooks": [{"type": "x"}]}]}})
    };
    let l = System::Linux;
    let z = "/usr/lib/werkbank/z";
    let a = "/usr/lib/werkbank/a";
    let eins = |b: &[&str]| {
        let hooks: Vec<Value> = b.iter().map(|b| json!({"command": b})).collect();
        json!({"hooks": {"A": [{"hooks": hooks}]}})
    };
    assert_eq!(hook_befehl(l, &json!({})), "");
    assert_eq!(hook_befehl(l, &eins(&["/b"])), "/b");
    // the first command that is not bound wins, else the first one
    assert_eq!(hook_befehl(l, &e(&[z, a])), "");
    assert_eq!(hook_befehl(l, &eins(&[z, a])), a);
    assert_eq!(hook_befehl(l, &eins(&[z, "gate"])), "gate");
    assert_eq!(
        hook_befehl(l, &eins(&[z, "/usr/bin/nohup x"])),
        "/usr/bin/nohup x"
    );
    assert_eq!(
        hook_befehl(l, &eins(&[a, "/usr/bin/env x"])),
        "/usr/bin/env x"
    );
    // the rule follows the system: the core folder of Linux is not bound under macOS
    assert_eq!(hook_befehl(System::Macos, &eins(&[a])), a);
    let m = "/Library/Werkbank/bin/m";
    assert_eq!(hook_befehl(System::Macos, &eins(&[m, a])), a);
    assert!(
        einrichtung_orte(System::Linux)
            .iter()
            .all(|p| p.starts_with('/'))
    );
    assert!(
        einrichtung_orte(System::Macos)
            .iter()
            .all(|p| p.starts_with('/'))
    );
    assert_ne!(
        einrichtung_orte(System::Linux),
        einrichtung_orte(System::Macos)
    );
    assert_eq!(
        einrichtung_orte(System::Windows),
        einrichtung_orte(System::Linux)
    );
}

// ------------------------------------------------------------------ rollout

fn ausroller_zustand() -> Ausroller {
    Ausroller {
        hoechste_fassung: 41,
        laufend: Kurzstand {
            paket_sha256: sha("kern 41"),
            kern_fassung: 41,
        },
        vorgaenger: None,
        archiv: Vec::new(),
        verbraucht: Vec::new(),
    }
}

#[test]
fn the_rollout_at_the_places_of_the_test() {
    let w = Welt::neu("ausrollen");
    let s = w.s();
    assert_eq!(ausrollen_unter(&w.orte, &args(&["x"])), 64);
    assert_eq!(ausrollen_unter(&w.orte, &[]), 78);
    w.stamm_ablegen(&stamm_wert("nobody", &frei_ausser_nobody()));
    // an account without an entry is not free: an invalid root file
    let w2 = Welt::neu("ohnekonto");
    w2.stamm_ablegen(&stamm_wert("kein-konto-dieses-namens", "nobody"));
    assert_eq!(ausrollen_unter(&w2.orte, &[]), 78);
    // past A1 and A2 a missing state is internal
    assert_eq!(ausrollen_unter(&w.orte, &[]), 70);
    assert_eq!(ausrollen_unter(&w.orte, &args(&["x"])), 64);
    let ordner = w.p(orte::ausroller(s));
    std::fs::write(
        ordner.join(orte::AUSROLLER_ZUSTAND),
        serde_json::to_vec(&ausroller_zustand()).expect("json"),
    )
    .expect("state");
    assert_eq!(ausroller_zustand_lesen(&w.orte), Some(ausroller_zustand()));
    // no slip: A3, a line in the own chain
    assert_eq!(ausrollen_unter(&w.orte, &[]), 1);
    let k = Welt::kette_text(&ordner.join("protokoll"), "ausrollen");
    assert!(k.contains("anker.schein_form"), "{k}");
    // a slip of the own account: not the account of the service
    std::fs::write(w.p(orte::ausrollen(s)).join(orte::SCHEIN), b"{}").expect("slip");
    assert_eq!(ausrollen_unter(&w.orte, &[]), 1);
    assert!(Welt::kette_text(&ordner.join("protokoll"), "ausrollen").contains("anker.besitzer"));
    // the state folder open for others: no state
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o750)).expect("mode");
    assert_eq!(ausroller_zustand_lesen(&w.orte), None);
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    assert!(ausroller_zustand_lesen(&Orte::unter(&w.t.0, eigene_uid() + 1)).is_none());
}

#[test]
fn after_the_run() {
    let w = Welt::neu("nachher");
    let s = w.s();
    let mut z = ausroller_zustand();
    z.vorgaenger = Some(z.laufend.clone());
    z.laufend = Kurzstand {
        paket_sha256: sha("kern 42"),
        kern_fassung: 42,
    };
    z.hoechste_fassung = 42;
    let zeile = Zeile::Ausgerollt {
        aktion: "ausrollen".into(),
        alt_paket_sha256: sha("kern 41"),
        kennung: "as-1-1".into(),
        kern_fassung: 42,
        paket_sha256: sha("kern 42"),
    };
    let gut = ausroller::Ergebnis {
        exit: 0,
        code: None,
        schritt: Schritt::Fertig,
        zeilen: vec![zeile],
        zustand: Some(z.clone()),
    };
    let vorher = ausroller_zustand();
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &gut, 1_797_000_000_000),
        0
    );
    let ordner = w.p(orte::ausroller(s));
    assert_eq!(ausroller_zustand_lesen(&w.orte), Some(z.clone()));
    let m = std::fs::metadata(ordner.join(orte::AUSROLLER_ZUSTAND)).expect("state");
    assert_eq!(m.permissions().mode() & 0o777, 0o600);
    let rueck = w.p(orte::rueckmeldung(s)).join(orte::STAND);
    let m = std::fs::metadata(&rueck).expect("report");
    assert_eq!(m.permissions().mode() & 0o777, 0o644);
    assert_eq!(rueckmeldung_lesen(&w.orte), Some(z.rueckmeldung()));
    let k = Welt::kette_text(&ordner.join("protokoll"), "ausrollen");
    assert!(k.contains("\"aktionsname\":\"kern.ausgerollt\""), "{k}");
    // a refusal before A10: its code, the state as it was (not written)
    let mut rot = gut.clone();
    rot.exit = 1;
    rot.code = Some(Code::Gesperrt);
    rot.zeilen = Vec::new();
    rot.zustand = Some(vorher.clone());
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &rot, 1_797_000_000_000),
        1
    );
    assert_eq!(ausroller_zustand_lesen(&w.orte), Some(z.clone()));
    rot.code = None;
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &rot, 1_797_000_000_000),
        70
    );
    // without a state before: the code, nothing written
    rot.code = Some(Code::Intern);
    rot.exit = 70;
    rot.zustand = None;
    assert_eq!(nach_dem_lauf(&w.orte, None, &rot, 1_797_000_000_000), 70);
    assert_eq!(ausroller_zustand_lesen(&w.orte), Some(z.clone()));
    // without a state, with a line: the line reaches the chain, still nothing written
    rot.code = Some(Code::ScheinForm);
    rot.exit = Code::ScheinForm.programm_exit();
    rot.zeilen = vec![Zeile::Abgelehnt {
        code: Code::ScheinForm,
        kennung: None,
        stelle: Stelle::Ausroller,
        vorgang: "ausrollen".into(),
    }];
    assert_eq!(
        nach_dem_lauf(&w.orte, None, &rot, 1_797_000_000_000),
        Code::ScheinForm.programm_exit()
    );
    let k = Welt::kette_text(&ordner.join("protokoll"), "ausrollen");
    assert!(k.contains("anker.schein_form"), "{k}");
    assert_eq!(ausroller_zustand_lesen(&w.orte), Some(z.clone()));
    // the report never lands in the folder the unit watches (section 8.4, OPEN 26)
    assert!(!w.p(orte::ausrollen(s)).join(orte::STAND).exists());
    // without the folder of the report: the rollout lays it, root and 0755
    let rueck_ordner = w.p(orte::rueckmeldung(s));
    std::fs::remove_dir_all(&rueck_ordner).expect("remove");
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &gut, 1_797_000_000_000),
        0
    );
    let m = std::fs::symlink_metadata(&rueck_ordner).expect("folder");
    assert!(m.is_dir());
    assert_eq!(m.permissions().mode() & 0o777, 0o755);
    assert_eq!(rueckmeldung_lesen(&w.orte), Some(z.rueckmeldung()));
    // a folder of another owner than root: no report, internal
    let fremd = Orte::unter(&w.t.0, eigene_uid() + 1);
    assert_eq!(
        nach_dem_lauf(&fremd, Some(&vorher), &gut, 1_797_000_000_000),
        70
    );
    // a link in place of the folder: no report, internal, and nothing written through the link
    std::fs::remove_dir_all(&rueck_ordner).expect("remove");
    let ziel = w.t.0.join("anderswo");
    std::fs::create_dir(&ziel).expect("target");
    symlink(&ziel, &rueck_ordner).expect("link");
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &gut, 1_797_000_000_000),
        70
    );
    assert_eq!(std::fs::read_dir(&ziel).expect("target").count(), 0);
}

/// The platform of the rollout with a red installer, and the account of the service as the owner of the slip: at the
/// places of the test the own account is root, so the slip of the service could not have another owner.
struct RoterInstaller(AusrollerUnix);

impl Konten for RoterInstaller {
    fn art(&self, name: &str) -> KontoArt {
        if name == "anker" || name == "orch" {
            KontoArt::Andere
        } else {
            self.0.art(name)
        }
    }
}

impl stamm::Ablage for RoterInstaller {
    fn system(&self) -> System {
        self.0.system()
    }
    fn rechte(&self, pfad: &str) -> Option<crate::rechte::Rechte> {
        self.0.rechte(pfad)
    }
    fn lies(&self, pfad: &str, grenze: usize) -> Option<Vec<u8>> {
        self.0.lies(pfad, grenze)
    }
}

impl ausroller::Plattform for RoterInstaller {
    fn jetzt_ms(&self) -> u64 {
        self.0.jetzt_ms()
    }
    fn schein_oeffnen(&mut self) -> Option<ausroller::ScheinDatei> {
        self.0.schein_oeffnen().map(|mut d| {
            d.besitzer = "anker".into();
            d
        })
    }
    fn abgebrochen(&self, kennung: &str) -> bool {
        self.0.abgebrochen(kennung)
    }
    fn paket_kopieren(&mut self, paket_sha256: &str) -> Option<String> {
        self.0.paket_kopieren(paket_sha256)
    }
    fn kopie_pfad(&self, paket_sha256: &str) -> String {
        self.0.kopie_pfad(paket_sha256)
    }
    fn starte(&mut self, _a: &Aufruf) -> i32 {
        1
    }
}

/// A slip of the service, a red installer in A10: exit 70 and the used id on the disk; a second run with the same slip
/// is `anker.schein_verbraucht` (section 7.4, A10; finding M5 of the first review on the platform).
#[test]
fn the_same_slip_after_a_red_installer_is_used() {
    let w = Welt::neu("zweimal");
    let s = w.s();
    let l = w.lage("orch");
    std::fs::write(w.p(orte::eingang(s)).join("kern-42.deb"), "kern 42").expect("package");
    let a = wert(&l.bearbeite(&peer("orch"), &bestaetigen("kern-42.deb", 42, "kern 42")));
    assert_eq!(a["ergebnis"], "bestaetigt", "{a}");
    let kennung = a["kennung"].as_str().expect("id").to_owned();
    w.stamm_ablegen(&stamm_wert("anker", "orch"));
    let ordner = w.p(orte::ausroller(s));
    std::fs::write(
        ordner.join(orte::AUSROLLER_ZUSTAND),
        serde_json::to_vec(&ausroller_zustand()).expect("json"),
    )
    .expect("state");
    let mut p = RoterInstaller(AusrollerUnix {
        u: Unix {
            orte: w.orte.clone(),
        },
    });
    let vorher = ausroller_zustand_lesen(&w.orte).expect("state");
    let e = ausroller::ausrollen(&mut p, &Ed25519, &[], Some(&vorher));
    assert_eq!(e.code, Some(Code::Installation), "{e:?}");
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &e, 1_797_000_000_000),
        70
    );
    let gelesen = ausroller_zustand_lesen(&w.orte).expect("state");
    assert_eq!(gelesen.verbraucht, [kennung]);
    assert_eq!(gelesen.laufend, vorher.laufend);
    let e2 = ausroller::ausrollen(&mut p, &Ed25519, &[], Some(&gelesen));
    assert_eq!(e2.code, Some(Code::ScheinVerbraucht), "{e2:?}");
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&gelesen), &e2, 1_797_000_000_000),
        1
    );
    let k = Welt::kette_text(&ordner.join("protokoll"), "ausrollen");
    assert!(k.contains("anker.installation"), "{k}");
    assert!(k.contains("anker.schein_verbraucht"), "{k}");
}

/// A red run after A10 started the installer: the used id is on the disk (section 7.4, A10), whatever the code. A
/// state that cannot be written is `anker.intern`.
#[test]
fn a_red_run_after_a10_writes_the_used_id() {
    let w = Welt::neu("a10");
    let ordner = w.p(orte::ausroller(w.s()));
    let vorher = ausroller_zustand();
    let mut nachher = vorher.clone();
    nachher.verbraucht.push("as-1-1".into());
    for code in [Code::Installation, Code::Nachpruefung, Code::Intern] {
        std::fs::write(
            ordner.join(orte::AUSROLLER_ZUSTAND),
            serde_json::to_vec(&vorher).expect("json"),
        )
        .expect("state");
        let rot = ausroller::Ergebnis {
            exit: code.programm_exit(),
            code: Some(code),
            schritt: Schritt::A10,
            zeilen: Vec::new(),
            zustand: Some(nachher.clone()),
        };
        let exit = nach_dem_lauf(&w.orte, Some(&vorher), &rot, 1_797_000_000_000);
        assert_eq!(exit, code.programm_exit(), "{}", code.text());
        assert_eq!(
            ausroller_zustand_lesen(&w.orte),
            Some(nachher.clone()),
            "{}",
            code.text()
        );
    }
    // the state cannot be written (a folder at the place of its file): internal, whatever the code
    std::fs::remove_file(ordner.join(orte::AUSROLLER_ZUSTAND)).expect("remove");
    std::fs::create_dir(ordner.join(orte::AUSROLLER_ZUSTAND)).expect("folder");
    let rot = ausroller::Ergebnis {
        exit: 1,
        code: Some(Code::Nachpruefung),
        schritt: Schritt::A11,
        zeilen: Vec::new(),
        zustand: Some(nachher),
    };
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &rot, 1_797_000_000_000),
        70
    );
}

/// A successful run whose line of the chain cannot be written: the state is written (the installation happened), the
/// exit is `anker.intern`.
#[test]
fn a_rollout_without_its_chain_line_is_internal() {
    let w = Welt::neu("ohnekette");
    let ordner = w.p(orte::ausroller(w.s()));
    // the chain folder cannot be created: a file sits at its path
    std::fs::write(ordner.join("protokoll"), b"x").expect("file");
    let vorher = ausroller_zustand();
    let mut z = vorher.clone();
    z.verbraucht.push("as-1-1".into());
    let gut = ausroller::Ergebnis {
        exit: 0,
        code: None,
        schritt: Schritt::Fertig,
        zeilen: vec![Zeile::Ausgerollt {
            aktion: "ausrollen".into(),
            alt_paket_sha256: sha("kern 41"),
            kennung: "as-1-1".into(),
            kern_fassung: 42,
            paket_sha256: sha("kern 42"),
        }],
        zustand: Some(z.clone()),
    };
    assert_eq!(
        nach_dem_lauf(&w.orte, Some(&vorher), &gut, 1_797_000_000_000),
        70
    );
    assert_eq!(ausroller_zustand_lesen(&w.orte), Some(z));
}

#[test]
fn the_platform_of_the_rollout() {
    let w = Welt::neu("ausroller");
    let s = w.s();
    let mut p = AusrollerUnix {
        u: Unix {
            orte: w.orte.clone(),
        },
    };
    let ordner = w.p(orte::ausrollen(s));
    assert_eq!(p.schein_oeffnen(), None);
    std::fs::write(ordner.join(orte::SCHEIN), b"12345").expect("slip");
    let d = p.schein_oeffnen().expect("slip");
    assert_eq!(
        (d.besitzer.as_str(), d.regulaer, d.verweis, d.groesse),
        (ich().as_str(), true, false, 5)
    );
    assert_eq!(d.bytes, b"12345");
    std::fs::remove_file(ordner.join(orte::SCHEIN)).expect("remove");
    symlink(w.t.0.join("x"), ordner.join(orte::SCHEIN)).expect("link");
    let d = p.schein_oeffnen().expect("link");
    assert!(d.verweis && !d.regulaer);
    std::fs::remove_file(ordner.join(orte::SCHEIN)).expect("remove");
    std::fs::create_dir(ordner.join(orte::SCHEIN)).expect("folder");
    // a folder: not opened at all, or not regular (fail closed either way)
    assert!(p.schein_oeffnen().is_none_or(|d| !d.regulaer));
    // aborted: an unreadable state of the service counts as aborted
    assert!(p.abgebrochen("as-1-1"));
    let mut z = dienst_zustand();
    z.abbrueche.push("as-1-1".into());
    std::fs::write(
        w.p(orte::zustand(s)).join(orte::DIENST_ZUSTAND),
        serde_json::to_vec(&z).expect("json"),
    )
    .expect("state");
    assert!(p.abgebrochen("as-1-1"));
    assert!(!p.abgebrochen("as-1-2"));
    // the copy of the package
    assert_eq!(p.paket_kopieren("x"), None);
    std::fs::write(ordner.join(orte::PAKET), b"kern 42").expect("package");
    assert_eq!(p.paket_kopieren("x"), Some(sha("kern 42")));
    let kopie = p.kopie_pfad(&sha("kern 42"));
    let endung = if s == System::Macos { ".pkg" } else { ".deb" };
    assert!(
        kopie.ends_with(&format!("pakete/{}{endung}", sha("kern 42"))),
        "{kopie}"
    );
    assert_eq!(std::fs::read(&kopie).expect("copy"), b"kern 42");
    // the installer at its fixed place under the root of the test, with the fixed environment only
    let installer = w.p(orte::installer(s));
    std::fs::create_dir_all(installer.parent().expect("parent")).expect("folder");
    let spur = w.t.0.join("spur");
    std::fs::write(
        &installer,
        format!(
            "#!/bin/sh\necho \"$LANG|$PATH|${{HOME-ohne}}|$*\" > {}\nexit 7\n",
            spur.display()
        ),
    )
    .expect("stand-in");
    std::fs::set_permissions(&installer, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let a = Aufruf {
        programm: orte::installer(s),
        argumente: vec!["a".into(), "b".into()],
        umgebung: orte::umgebung(s),
    };
    assert_eq!(p.starte(&a), 7);
    let fest: Vec<(&str, &str)> = super::super::umgebung_text(orte::umgebung(s)).expect("fixed");
    let erwartet = format!("{}|{}|ohne|a b\n", fest[0].1, fest[1].1);
    assert_eq!(std::fs::read_to_string(&spur).expect("trace"), erwartet);
    let windows = Aufruf {
        programm: orte::installer(s),
        argumente: Vec::new(),
        umgebung: orte::umgebung(System::Windows),
    };
    assert_eq!(p.starte(&windows), -1);
    assert!(p.jetzt_ms() > 1_700_000_000_000);
}

#[test]
fn the_client_at_the_places_of_the_test() {
    let w = Welt::neu("client");
    assert_eq!(freigabe_unter(&w.orte, &[]), 64);
    // without a valid root file the service is not genuine
    assert_eq!(
        freigabe_unter(&w.orte, &args(&[r#"{"op":"kern.stand"}"#])),
        69
    );
}

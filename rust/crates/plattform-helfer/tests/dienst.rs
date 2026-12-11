//! The cases of the admin helper beyond the line (contract `rust/spec/windows-einschluss/README.md`, section "Admin-Helfer"):
//! the access list of its pipe, stage 1 (the double check of the caller), stage 6 (`ohne_sperre`), stage 7, the read and
//! write-back of the list, and the one entry on `\\.\MountPointManager`.

use std::cell::RefCell;
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use plattform_helfer::dienst::{
    self, Antwort, Ausgang, Ausnahme, Eintrag, Helferverbindung, Lage, Sperren, bedienen,
    entscheiden,
};
use plattform_helfer::zeile::{Ablehnung, Sid, Verb};

const SID: &str =
    "S-1-15-2-1111111111-2222222222-3333333333-1444444444-1555555555-3666666666-2777777777";
const ANDERE: &str = "S-1-15-2-9-9-9-9-9-9-9";
/// The SID of `NT SERVICE\wb-plattform` as the tests use it.
const PLATTFORM: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
const FREMD: &str = "S-1-5-21-1-2-3-1001";

fn sid(s: &str) -> Sid {
    Sid::aus_text(s).expect("Form")
}

/// The list as the tests write it: SIDs without an attribute.
fn liste_von(sids: &[&str]) -> Vec<Ausnahme> {
    sids.iter().map(|s| Ausnahme::neu(s)).collect()
}

/// `n` lasting blocks, spread over the two layers the way the engine would find them: one of them is the V4 block alone,
/// two are the pair of the contract, three are the pair plus one more at V4.
fn sperren_von_zahl(n: usize) -> Sperren {
    match n {
        0 => Sperren { v4: 0, v6: 0 },
        1 => Sperren { v4: 1, v6: 0 },
        2 => Sperren { v4: 1, v6: 1 },
        _ => Sperren { v4: n - 1, v6: 1 },
    }
}

/// The state of the system as one request sees it.
struct Attrappe {
    sperren: Option<Sperren>,
    liste: Option<Vec<Ausnahme>>,
    schreibt: bool,
    geschrieben: RefCell<Vec<Vec<Ausnahme>>>,
}

impl Attrappe {
    fn neu(sperren: usize, liste: &[&str]) -> Self {
        Self {
            sperren: Some(sperren_von_zahl(sperren)),
            liste: Some(liste_von(liste)),
            schreibt: true,
            geschrieben: RefCell::new(Vec::new()),
        }
    }
}

impl Lage for Attrappe {
    fn sperren(&self, _sid: &Sid) -> Option<Sperren> {
        self.sperren
    }
    fn liste(&self) -> Option<Vec<Ausnahme>> {
        self.liste.clone()
    }
    fn schreiben(&self, liste: &[Ausnahme]) -> bool {
        self.geschrieben.borrow_mut().push(liste.to_vec());
        self.schreibt
    }
}

/// Stage 6: `SETZE` needs both lasting blocks of the SID in the own sublayer. One of them is not enough, and more is no
/// state of this product either.
#[test]
fn stufe_6_setze_nur_mit_der_sperre() {
    let s = sid(SID);
    assert_eq!(dienst::SPERREN_JE_SID, 2);
    for sperren in [0, 1, 3] {
        let a = Attrappe::neu(sperren, &[]);
        let antwort = dienst::antworten(Verb::Setze, &s, &a);
        assert_eq!(antwort, Antwort::OhneSperre, "{sperren}");
        assert_eq!(antwort.stufe(), Some(6));
        assert_eq!(antwort.zeile(), b"ABGELEHNT ohne_sperre\n");
        // the list is not even read, let alone written
        assert!(a.geschrieben.borrow().is_empty(), "{sperren}");
    }
    let a = Attrappe::neu(2, &[]);
    assert_eq!(
        dienst::antworten(Verb::Setze, &s, &a),
        Antwort::Gesetzt { vorher: false }
    );
    assert_eq!(*a.geschrieben.borrow(), [vec![Ausnahme::neu(SID)]]);
}

/// Stage 6 decides before stage 7: a list that cannot be read changes nothing about `ohne_sperre`.
#[test]
fn stufe_6_vor_stufe_7() {
    let s = sid(SID);
    let mut a = Attrappe::neu(0, &[]);
    a.liste = None;
    assert_eq!(dienst::antworten(Verb::Setze, &s, &a), Antwort::OhneSperre);
}

/// `ENTFERNE` never asks for the block: a list without its block must become empty again.
#[test]
fn entferne_fragt_die_sperre_nicht() {
    let s = sid(SID);
    for sperren in [0, 1, 2, 3] {
        let a = Attrappe::neu(sperren, &[SID]);
        assert_eq!(
            dienst::antworten(Verb::Entferne, &s, &a),
            Antwort::Entfernt { vorher: true },
            "{sperren}"
        );
        assert_eq!(
            *a.geschrieben.borrow(),
            [Vec::<Ausnahme>::new()],
            "{sperren}"
        );
    }
}

/// The list is read and written back with exactly one change; every other SID keeps its place.
#[test]
fn eine_aenderung_und_jede_andere_sid_bleibt() {
    let s = sid(SID);
    let andere = ["S-1-15-2-1-1-1-1-1-1-1", ANDERE, "S-1-15-2-5-5-5-5-5-5-5"];
    let mut liste = liste_von(&andere);
    // the attribute of a foreign entry is kept; 7 is no value this product writes
    liste[1].merkmale = 7;
    let (antwort, neu) = entscheiden(Verb::Setze, &s, &liste);
    assert_eq!(antwort, Antwort::Gesetzt { vorher: false });
    let mit = neu.expect("geschrieben");
    let mut soll = liste.clone();
    soll.push(Ausnahme::neu(SID));
    assert_eq!(mit, soll);
    // and back: the same three stay, in the same order and with their attributes
    let (antwort, neu) = entscheiden(Verb::Entferne, &s, &mit);
    assert_eq!(antwort, Antwort::Entfernt { vorher: true });
    assert_eq!(neu.expect("geschrieben"), liste);
}

/// An idempotent request answers `vorher=1` and writes nothing: the list is already as it should be.
#[test]
fn wiederholung_schreibt_nicht() {
    let s = sid(SID);
    let (antwort, neu) = entscheiden(Verb::Setze, &s, &liste_von(&[SID]));
    assert_eq!(antwort, Antwort::Gesetzt { vorher: true });
    assert_eq!(neu, None);
    assert_eq!(antwort.zeile(), b"OK gesetzt vorher=1\n");
    let (antwort, neu) = entscheiden(Verb::Entferne, &s, &liste_von(&[ANDERE]));
    assert_eq!(antwort, Antwort::Entfernt { vorher: false });
    assert_eq!(neu, None);
    assert_eq!(antwort.zeile(), b"OK entfernt vorher=0\n");
    // the helper never calls the write of the system for them
    let a = Attrappe::neu(2, &[SID]);
    assert_eq!(
        dienst::antworten(Verb::Setze, &s, &a),
        Antwort::Gesetzt { vorher: true }
    );
    assert!(a.geschrieben.borrow().is_empty());
}

/// Stage 7: every other error. The list stays as it is.
#[test]
fn stufe_7_bei_jedem_anderen_fehler() {
    let s = sid(SID);
    // the sublayer cannot be read
    let mut a = Attrappe::neu(2, &[]);
    a.sperren = None;
    assert_eq!(dienst::antworten(Verb::Setze, &s, &a), Antwort::Intern);
    assert!(a.geschrieben.borrow().is_empty());
    // the list cannot be read
    let mut a = Attrappe::neu(2, &[]);
    a.liste = None;
    assert_eq!(dienst::antworten(Verb::Setze, &s, &a), Antwort::Intern);
    assert_eq!(dienst::antworten(Verb::Entferne, &s, &a), Antwort::Intern);
    assert!(a.geschrieben.borrow().is_empty());
    // the write-back fails
    let mut a = Attrappe::neu(2, &[]);
    a.schreibt = false;
    let antwort = dienst::antworten(Verb::Setze, &s, &a);
    assert_eq!(antwort, Antwort::Intern);
    assert_eq!(antwort.stufe(), Some(7));
    assert_eq!(antwort.zeile(), b"ABGELEHNT intern\n");
    assert_eq!(a.geschrieben.borrow().len(), 1);
    // `ENTFERNE` does not need the sublayer at all
    let mut a = Attrappe::neu(2, &[SID]);
    a.sperren = None;
    assert_eq!(
        dienst::antworten(Verb::Entferne, &s, &a),
        Antwort::Entfernt { vorher: true }
    );
}

/// Stage 1: both measurements must give the SID of the platform service.
#[test]
fn stufe_1_prueft_den_aufrufer_doppelt() {
    assert!(dienst::aufrufer_ok(
        Some(PLATTFORM),
        Some(PLATTFORM),
        PLATTFORM
    ));
    for (token, prozess) in [
        (Some(FREMD), Some(PLATTFORM)),
        (Some(PLATTFORM), Some(FREMD)),
        (Some(FREMD), Some(FREMD)),
        (None, Some(PLATTFORM)),
        (Some(PLATTFORM), None),
        (None, None),
    ] {
        assert!(
            !dienst::aufrufer_ok(token, prozess, PLATTFORM),
            "{token:?} {prozess:?}"
        );
    }
    // SYSTEM is not the platform service either: only its own service SID passes
    assert!(!dienst::aufrufer_ok(
        Some("S-1-5-18"),
        Some("S-1-5-18"),
        PLATTFORM
    ));
}

/// The access list of the pipe allows exactly `SYSTEM` and the service SID of the platform service.
#[test]
fn dacl_nur_system_und_der_plattformdienst() {
    let d = dienst::sddl("S-1-5-18", PLATTFORM);
    assert_eq!(
        d,
        format!("O:S-1-5-18G:S-1-5-18D:P(A;;GA;;;SY)(A;;0x12019b;;;{PLATTFORM})")
    );
    let dacl = d.split_once("D:").expect("DACL").1;
    assert!(dacl.starts_with("P("), "{dacl}");
    let eintraege: Vec<&str> = dacl[1..]
        .split(')')
        .filter(|e| !e.is_empty())
        .map(|e| e.trim_start_matches('('))
        .collect();
    assert_eq!(eintraege.len(), 2, "{eintraege:?}");
    let wem: Vec<&str> = eintraege
        .iter()
        .map(|e| e.rsplit(';').next().expect("SID"))
        .collect();
    assert_eq!(wem, ["SY", PLATTFORM]);
    for e in &eintraege {
        assert!(e.starts_with("A;;"), "{e}");
        let sid = e.rsplit(';').next().expect("SID");
        // no interactive user, no authenticated user, no administrators, no package and no capability
        assert!(
            !["IU", "AU", "BA", "WD", "AC", "BU", "RC"].contains(&sid)
                && !sid.starts_with("S-1-15-"),
            "{e}"
        );
    }
    // the platform service may read and write, but never add an instance of the pipe
    assert_eq!(
        dienst::RECHTE_DIENST,
        (0x0012_0089 | 0x0012_0116) & !dienst::FILE_CREATE_PIPE_INSTANCE
    );
    assert_eq!(dienst::RECHTE_DIENST & dienst::FILE_CREATE_PIPE_INSTANCE, 0);
    // no WRITE_DAC, WRITE_OWNER or DELETE
    assert_eq!(
        dienst::RECHTE_DIENST & (0x0004_0000 | 0x0008_0000 | 0x0001_0000),
        0
    );
}

/// The name of the service and of its pipe, and the read limit of one line.
#[test]
fn der_name_und_die_frist() {
    assert_eq!(dienst::NAME, "wb-helfer");
    assert_eq!(dienst::PIPE, r"\\.\pipe\wb-helfer");
    assert_eq!(dienst::LESEFRIST, Duration::from_secs(3));
}

/// The one entry on `\\.\MountPointManager`: only when no allowing `FR` of the capability stands on the device.
#[test]
fn der_eintrag_des_geraets_nur_wenn_er_fehlt() {
    const KAP: &str = "S-1-15-3-1024-1-2-3-4-5-6-7-8";
    assert_eq!(dienst::GERAET, r"\\.\MountPointManager");
    assert_eq!(dienst::FAEHIGKEIT, "werkbankEinschluss");
    assert_eq!(dienst::FR, 0x0012_0089);
    let eintrag = |sid: &str, maske: u32, erlaubt: bool| Eintrag {
        sid: sid.to_owned(),
        maske,
        erlaubt,
    };
    // the measured list of the device: O:BAD:(A;;FX;;;WD)(A;;FA;;;SY)(A;;FA;;;BA)(A;;FX;;;RC)
    let gemessen = [
        eintrag("S-1-1-0", 0x0012_00A9, true),
        eintrag("S-1-5-18", 0x001F_01FF, true),
        eintrag("S-1-5-32-544", 0x001F_01FF, true),
        eintrag("S-1-5-12", 0x0012_00A9, true),
    ];
    assert!(dienst::eintrag_fehlt(&gemessen, KAP));
    assert!(dienst::eintrag_fehlt(&[], KAP));
    // the entry stands: FILE_GENERIC_READ, allowing, for the capability
    let mut mit = gemessen.to_vec();
    mit.push(eintrag(KAP, dienst::FR, true));
    assert!(!dienst::eintrag_fehlt(&mit, KAP));
    // full access covers FR as well
    let mut voll = gemessen.to_vec();
    voll.push(eintrag(KAP, 0x001F_01FF, true));
    assert!(!dienst::eintrag_fehlt(&voll, KAP));
    // a denying entry, a smaller mask, or another SID is no entry of the helper
    for e in [
        eintrag(KAP, dienst::FR, false),
        eintrag(KAP, dienst::FR & !0x1, true),
        eintrag(KAP, 0, true),
        eintrag("S-1-15-3-1024-9-9-9-9-9-9-9-9", dienst::FR, true),
    ] {
        let mut liste = gemessen.to_vec();
        liste.push(e);
        assert!(dienst::eintrag_fehlt(&liste, KAP), "{liste:?}");
    }
}

/// A connection that replays pieces and behaves like an instance under Windows: the caller exists only once a byte was read.
struct Leitung {
    stuecke: Vec<dienst::Lesen>,
    daten: Vec<Vec<u8>>,
    gelesen: usize,
    schritte: Vec<&'static str>,
    geschrieben: Vec<u8>,
    token: Option<String>,
    prozess: Option<String>,
    /// The deadline every read was given.
    fristen: Vec<Instant>,
}

impl Leitung {
    fn neu(stuecke: &[&[u8]]) -> Self {
        Self {
            stuecke: stuecke
                .iter()
                .map(|s| dienst::Lesen::Stueck(s.len()))
                .collect(),
            daten: stuecke.iter().map(|s| s.to_vec()).collect(),
            gelesen: 0,
            schritte: Vec::new(),
            geschrieben: Vec::new(),
            token: Some(PLATTFORM.to_owned()),
            prozess: Some(PLATTFORM.to_owned()),
            fristen: Vec::new(),
        }
    }

    fn mit_ende(mut self, l: dienst::Lesen) -> Self {
        self.stuecke.push(l);
        self.daten.push(Vec::new());
        self
    }
}

impl dienst::Verbindung for Leitung {
    fn lesen(&mut self, puffer: &mut [u8], bis: Instant) -> dienst::Lesen {
        self.schritte.push("lesen");
        self.fristen.push(bis);
        if self.stuecke.is_empty() {
            return dienst::Lesen::Ende;
        }
        let l = self.stuecke.remove(0);
        let d = self.daten.remove(0);
        puffer[..d.len()].copy_from_slice(&d);
        if let dienst::Lesen::Stueck(n) = l {
            self.gelesen += n;
        }
        l
    }

    fn aufrufer(&mut self) -> Result<dienst::Aufrufer, dienst::OhneAufrufer> {
        Err(dienst::OhneAufrufer)
    }

    fn schreiben(&mut self, zeile: &[u8]) -> bool {
        self.schritte.push("schreiben");
        self.geschrieben.extend_from_slice(zeile);
        true
    }
}

impl Helferverbindung for Leitung {
    fn token_sid(&mut self) -> Option<String> {
        self.schritte.push("token");
        // Windows: `ImpersonateNamedPipeClient` before the first read fails with error 1368
        (self.gelesen > 0).then(|| self.token.clone()).flatten()
    }
    fn prozess_sid(&mut self) -> Option<String> {
        self.schritte.push("prozess");
        (self.gelesen > 0).then(|| self.prozess.clone()).flatten()
    }
}

fn mit_lf(text: &str) -> Vec<u8> {
    format!("{text}\n").into_bytes()
}

/// The course of one connection: read first, then the caller twice, then one answer.
#[test]
fn erst_lesen_dann_der_aufrufer_doppelt() {
    let zeile = mit_lf(&format!("SETZE {SID}"));
    let (a, b) = zeile.split_at(10);
    let mut v = Leitung::neu(&[a, b]);
    let lage = Attrappe::neu(2, &[]);
    let aus = bedienen(&mut v, &lage, PLATTFORM, Instant::now());
    assert_eq!(
        v.schritte,
        ["lesen", "lesen", "token", "prozess", "schreiben"]
    );
    assert_eq!(v.geschrieben, b"OK gesetzt vorher=0\n");
    assert_eq!(
        aus,
        Ausgang::Beantwortet {
            antwort: Antwort::Gesetzt { vorher: false },
            geschrieben: true,
        }
    );
    assert_eq!(*lage.geschrieben.borrow(), [vec![Ausnahme::neu(SID)]]);
}

/// Every read of one connection gets the same deadline, and it is the beginning plus the read limit of the contract.
#[test]
fn jedes_lesen_bekommt_die_lesefrist() {
    let zeile = mit_lf(&format!("SETZE {SID}"));
    let (a, b) = zeile.split_at(4);
    let mut v = Leitung::neu(&[a, b]);
    let lage = Attrappe::neu(2, &[]);
    let beginn = Instant::now();
    let aus = bedienen(&mut v, &lage, PLATTFORM, beginn);
    assert_eq!(
        aus,
        Ausgang::Beantwortet {
            antwort: Antwort::Gesetzt { vorher: false },
            geschrieben: true,
        }
    );
    assert_eq!(v.fristen.len(), 2);
    assert!(v.fristen.iter().all(|f| *f == beginn + dienst::LESEFRIST));
    // the deadline lies after the beginning, by exactly the read limit
    assert_eq!(
        v.fristen[0].duration_since(beginn),
        Duration::from_secs(3),
        "{:?}",
        v.fristen
    );
}

/// Stage 1 comes before the stages 2 to 6: a foreign caller gets `aufrufer`, whatever its line says.
#[test]
fn ein_fremder_aufrufer_bekommt_stufe_1() {
    for text in [
        format!("SETZE {SID}"),
        format!("ENTFERNE {SID}"),
        "setze x".to_owned(),
        "LOESCHE".to_owned(),
        format!("SETZE {ANDERE}x"),
    ] {
        for (token, prozess) in [
            (Some(FREMD), Some(PLATTFORM)),
            (Some(PLATTFORM), Some(FREMD)),
            (None, None),
        ] {
            let mut v = Leitung::neu(&[&mit_lf(&text)]);
            v.token = token.map(str::to_owned);
            v.prozess = prozess.map(str::to_owned);
            let lage = Attrappe::neu(2, &[]);
            let aus = bedienen(&mut v, &lage, PLATTFORM, Instant::now());
            assert_eq!(
                aus,
                Ausgang::Beantwortet {
                    antwort: Antwort::Aufrufer,
                    geschrieben: true,
                },
                "{text} {token:?} {prozess:?}"
            );
            assert_eq!(v.geschrieben, b"ABGELEHNT aufrufer\n");
            assert_eq!(Antwort::Aufrufer.stufe(), Some(1));
            // the list stays untouched
            assert!(lage.geschrieben.borrow().is_empty());
        }
    }
}

/// A line that breaks a stage from 2 to 5 is answered with its stage, and the list stays as it is.
#[test]
fn eine_ablehnung_laesst_die_liste_gleich() {
    for (text, soll) in [
        ("SETZE s", Ablehnung::AnfrageForm),
        ("LOESCHE S-1", Ablehnung::AnfrageUnbekannt),
        ("SETZE S-1-15-2-1", Ablehnung::SidForm),
    ] {
        let mut v = Leitung::neu(&[&mit_lf(text)]);
        let lage = Attrappe::neu(2, &[SID]);
        let aus = bedienen(&mut v, &lage, PLATTFORM, Instant::now());
        assert_eq!(
            aus,
            Ausgang::Beantwortet {
                antwort: Antwort::Zeile(soll),
                geschrieben: true,
            },
            "{text}"
        );
        assert_eq!(v.geschrieben, soll.antwort());
        assert!(lage.geschrieben.borrow().is_empty(), "{text}");
    }
    // too long: the refusal comes without waiting for a LF
    let mut v = Leitung::neu(&[&vec![b'A'; 512]]);
    let lage = Attrappe::neu(2, &[SID]);
    let aus = bedienen(&mut v, &lage, PLATTFORM, Instant::now());
    assert_eq!(
        aus,
        Ausgang::Beantwortet {
            antwort: Antwort::Zeile(Ablehnung::ZuLang),
            geschrieben: true,
        }
    );
    assert!(lage.geschrieben.borrow().is_empty());
}

/// Without a LF the connection closes without an answer; a client that goes away gets none either.
#[test]
fn ohne_zeilenende_keine_antwort() {
    let lage = Attrappe::neu(2, &[]);
    let mut v = Leitung::neu(&[b"SETZE "]).mit_ende(dienst::Lesen::Frist);
    assert_eq!(
        bedienen(&mut v, &lage, PLATTFORM, Instant::now()),
        Ausgang::Frist
    );
    assert_eq!(v.geschrieben, b"");
    for ende in [dienst::Lesen::Ende, dienst::Lesen::Fehler] {
        let mut v = Leitung::neu(&[b"SETZE "]).mit_ende(ende);
        assert_eq!(
            bedienen(&mut v, &lage, PLATTFORM, Instant::now()),
            Ausgang::Abbruch
        );
        assert_eq!(v.geschrieben, b"");
    }
    assert!(lage.geschrieben.borrow().is_empty());
}

/// Stage 6 asks for the pair of the contract, one lasting block per layer, and not for a number of two.
///
/// The three situations of the finding S-1 of the review of 04.12.2026 all end as `ohne_sperre`: two blocks of the same
/// layer, a block whose condition names another address, and a block of another provider. The last two reach the helper as
/// a layer without a block at all, because [`sperre_von`](plattform_helfer) does not count them; this test holds the answer
/// for every such state. Which filter counts is the test `die_merkmale_einer_sperre` of `sys::windows`, which only a
/// Windows build runs.
#[test]
fn stufe_6_verlangt_je_schicht_eine_sperre() {
    let s = sid(SID);
    assert_eq!(dienst::SPERREN_JE_SCHICHT, 1);
    for (name, sperren) in [
        ("zweimal_v4", Sperren { v4: 2, v6: 0 }),
        ("zweimal_v6", Sperren { v4: 0, v6: 2 }),
        ("falsche_adresse_v6", Sperren { v4: 1, v6: 0 }),
        ("falsche_adresse_v4", Sperren { v4: 0, v6: 1 }),
        ("fremder_provider", Sperren { v4: 0, v6: 0 }),
        ("eine_zu_viel", Sperren { v4: 2, v6: 1 }),
    ] {
        let mut a = Attrappe::neu(0, &[]);
        a.sperren = Some(sperren);
        let antwort = dienst::antworten(Verb::Setze, &s, &a);
        assert_eq!(antwort, Antwort::OhneSperre, "{name}");
        assert_eq!(antwort.zeile(), b"ABGELEHNT ohne_sperre\n", "{name}");
        // the list is not even read, let alone written
        assert!(a.geschrieben.borrow().is_empty(), "{name}");
    }
    // two blocks of the same layer reach the number of the contract and are still refused
    let zwei = Sperren { v4: 2, v6: 0 };
    assert_eq!(zwei.v4 + zwei.v6, dienst::SPERREN_JE_SID);
    // only the pair passes
    let mut a = Attrappe::neu(0, &[]);
    a.sperren = Some(Sperren { v4: 1, v6: 1 });
    assert_eq!(
        dienst::antworten(Verb::Setze, &s, &a),
        Antwort::Gesetzt { vorher: false }
    );
}

/// The list the overlapping requests share: a state behind one lock, as the system is.
struct GeteiltAttrappe {
    liste: Mutex<Vec<Ausnahme>>,
}

impl Lage for GeteiltAttrappe {
    fn sperren(&self, _sid: &Sid) -> Option<Sperren> {
        Some(Sperren { v4: 1, v6: 1 })
    }
    fn liste(&self) -> Option<Vec<Ausnahme>> {
        Some(self.liste.lock().expect("Sperre").clone())
    }
    fn schreiben(&self, liste: &[Ausnahme]) -> bool {
        // a write of the system is one call that replaces the whole list; a slow one makes the window of S-2 visible
        std::thread::sleep(Duration::from_millis(20));
        *self.liste.lock().expect("Sperre") = liste.to_vec();
        true
    }
}

/// Two overlapping requests do not overwrite each other: `bedienen_einzeln` serves one at a time, so the `ENTFERNE` of the
/// one and the `SETZE` of the other both stand in the list afterwards (finding S-2 of the review of 04.12.2026).
#[test]
fn zwei_anfragen_ueberschreiben_sich_nicht() {
    let lage = Arc::new(GeteiltAttrappe {
        liste: Mutex::new(liste_von(&[SID])),
    });
    let sperre = Arc::new(Mutex::new(()));
    // both threads enter at the same moment
    let tor = Arc::new(Barrier::new(2));
    let mut faeden = Vec::new();
    for text in [format!("ENTFERNE {SID}"), format!("SETZE {ANDERE}")] {
        let (lage, sperre, tor) = (Arc::clone(&lage), Arc::clone(&sperre), Arc::clone(&tor));
        faeden.push(std::thread::spawn(move || {
            let mut v = Leitung::neu(&[&mit_lf(&text)]);
            tor.wait();
            let aus = dienst::bedienen_einzeln(&mut v, &*lage, PLATTFORM, &sperre);
            (aus, v.geschrieben)
        }));
    }
    let mut zeilen: Vec<String> = Vec::new();
    for f in faeden {
        let (aus, geschrieben) = f.join().expect("Faden");
        assert!(
            matches!(aus, Ausgang::Beantwortet { .. }),
            "{aus:?} statt einer Antwort"
        );
        zeilen.push(String::from_utf8(geschrieben).expect("ASCII"));
    }
    zeilen.sort();
    assert_eq!(
        zeilen,
        ["OK entfernt vorher=1\n", "OK gesetzt vorher=0\n"],
        "beide Anfragen werden beantwortet"
    );
    // the one SID is gone and the other stands there: no change was lost
    let ende = lage.liste.lock().expect("Sperre").clone();
    assert_eq!(ende, liste_von(&[ANDERE]), "eine Aenderung ging verloren");
}

/// A poisoned lock gives stage 7, never an allowance, and the list is not touched.
#[test]
fn eine_vergiftete_sperre_gibt_stufe_7() {
    let sperre = Mutex::new(());
    let gift = std::thread::scope(|r| {
        r.spawn(|| {
            let _halt = sperre.lock().expect("Sperre");
            panic!("absichtlich, um die Sperre zu vergiften");
        })
        .join()
    });
    assert!(gift.is_err(), "der Faden muss panisch enden");
    assert!(sperre.is_poisoned());
    let lage = Attrappe::neu(2, &[]);
    let mut v = Leitung::neu(&[&mit_lf(&format!("SETZE {SID}"))]);
    let aus = dienst::bedienen_einzeln(&mut v, &lage, PLATTFORM, &sperre);
    assert_eq!(
        aus,
        Ausgang::Beantwortet {
            antwort: Antwort::Intern,
            geschrieben: true,
        }
    );
    assert_eq!(v.geschrieben, b"ABGELEHNT intern\n");
    assert_eq!(Antwort::Intern.stufe(), Some(7));
    // nothing was read and nothing written
    assert!(lage.geschrieben.borrow().is_empty());
    assert_eq!(v.schritte, ["schreiben"]);
}

/// The access list of the helper is the one of the case `dacl-helfer` of the contract (point 19): the rule of the form
/// `dacl` (`FILE_CREATE_PIPE_INSTANCE` only for `SYSTEM`) is checked by `pruefen.py` on that case, so the code must give
/// the same text. The owner `SY` and the example service SID are the ones of the case.
#[test]
fn dacl_gleich_dem_fall_dacl_helfer_des_vertrags() {
    let ordner =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss");
    let lesen = |teil: &str| -> serde_json::Value {
        let pfad = ordner.join(teil).join("dacl-helfer.json");
        let text = std::fs::read_to_string(&pfad).expect("case of the contract");
        serde_json::from_str(&text).expect("JSON of the case")
    };
    let fall = lesen("faelle");
    assert_eq!(fall["form"], "dacl");
    assert_eq!(lesen("erwartet")["gueltig"], true);
    let im_fall = fall["sddl"].as_str().expect("sddl");
    let teile: Vec<&str> = im_fall.rsplit(";;;").collect();
    let plattform = teile[0].trim_end_matches(')');
    assert_eq!(dienst::sddl("SY", plattform), im_fall);
    assert_eq!(dienst::RECHTE_DIENST & dienst::FILE_CREATE_PIPE_INSTANCE, 0);
}

//! Tests of the folder mark under Windows: the cases of the Unix tests (`marke/tests.rs`) in the Windows spelling, the
//! comparison without regard to case, and the order of the file under the lock with real files through `std` on every
//! system (the lock of `std::fs::File::try_lock`, the rename of `std::fs::rename`).

use std::cell::{Cell, RefCell};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering as Folge};
use std::time::{Duration, Instant};

use super::*;
use crate::marke_regel::{ANZAHL_MAX, hex};

fn klassen() -> Vec<String> {
    ["oeffentlich", "intern", "kundendaten"]
        .map(str::to_owned)
        .to_vec()
}

const W: Schreibung = Schreibung::Windows;

/// A key derived from the folder: distinct folders of the tests get distinct keys.
fn k(ordner: &str) -> String {
    let hex = format!("{:0>32}", hex(ordner.as_bytes()));
    hex[hex.len() - 32..].to_owned()
}

/// The randomness of the tests: 1, 2, 3, ... as keys.
fn zz() -> impl FnMut() -> Option<String> {
    let mut n = 0u32;
    move || {
        n += 1;
        Some(format!("{n:032x}"))
    }
}

fn m(ordner: &str, kunde: Option<&str>, klasse: &str) -> Marke {
    Marke {
        ordner: ordner.to_owned(),
        kennung: k(ordner),
        kunde: kunde.map(str::to_owned),
        klasse_hoch: klasse.to_owned(),
    }
}

fn a<'a>(ordner: &'a str, kunde: Option<&'a str>, klasse: &'a str) -> Anfrage<'a> {
    Anfrage {
        ordner,
        kunde,
        klasse,
    }
}

fn ent(marken: Vec<Marke>, anfrage: Anfrage<'_>) -> Result<Option<Vec<Marke>>, Fehler> {
    entscheiden_mit(marken, anfrage, &klassen(), &mut zz(), W)
}

// ---- the rules in the Windows spelling --------------------------------------------------------------------------------

#[test]
fn related_means_the_same_folder_an_ancestor_or_a_descendant_by_whole_segments_at_the_backslash() {
    assert!(W.verwandt(r"C:\a\b", r"C:\a\b"));
    assert!(W.verwandt(r"C:\a", r"C:\a\b"));
    assert!(W.verwandt(r"C:\a\b\c", r"C:\a\b"));
    assert!(!W.verwandt(r"C:\a\bc", r"C:\a\b"));
    assert!(!W.verwandt(r"C:\a\b", r"C:\a\bc"));
    assert!(!W.verwandt(r"C:\x", r"C:\a"));
    assert!(!W.verwandt(r"C:\a", r"D:\a"));
    // the slash is no separator under Windows (and no character of a Windows path)
    assert!(!W.verwandt(r"C:\a", "C:\\a/b"));
}

#[test]
fn related_and_the_same_folder_take_no_regard_to_case() {
    for (x, y) in [
        (r"C:\Heim\Projekt", r"c:\heim\projekt"),
        (r"C:\HEIM\ÄRGER", r"C:\heim\ärger"),
        // KELVIN SIGN and K: equal by the lower case, so related (a wrong guess refuses more)
        ("C:\\heim\\\u{212a}", r"C:\heim\k"),
    ] {
        assert!(W.gleich(x, y), "{x} {y}");
        assert!(W.verwandt(x, y), "{x} {y}");
        assert!(W.innerhalb(&format!(r"{x}\unter"), y), "{x} {y}");
    }
    // ß is no SS (each character maps to one character)
    assert!(!W.gleich(r"C:\straße", r"C:\STRASSE"));
    // the Unix spelling counts case and the slash
    assert!(!Schreibung::Unix.gleich("/Heim", "/heim"));
    assert!(Schreibung::Unix.verwandt("/a", "/a/b"));
    assert!(!Schreibung::Unix.verwandt("/a", "/A/b"));
}

#[test]
fn the_form_of_a_folder_is_the_windows_path_of_the_contract() {
    assert!(W.form(r"C:\heim\beispiel"));
    for schlecht in [
        "/heim/beispiel",
        r"C:\",
        r"C:\heim\",
        r"\\server\share\x",
        r"\\?\C:\heim",
        r"C:heim",
        r"C:\heim\NUL",
        "",
    ] {
        assert!(!W.form(schlecht), "{schlecht:?}");
    }
    assert!(Schreibung::Unix.form("/heim/beispiel"));
    assert!(!Schreibung::Unix.form(r"C:\heim\beispiel"));
}

#[test]
fn a_new_folder_gets_the_customer_and_the_class_of_the_route() {
    let neu = ent(Vec::new(), a(r"C:\p", Some("k"), "intern")).expect("ok");
    let mut soll = m(r"C:\p", Some("k"), "intern");
    soll.kennung = format!("{:032x}", 1);
    assert_eq!(neu, Some(vec![soll]));
}

#[test]
fn the_mark_rises_and_never_sinks_also_in_another_spelling() {
    let alt = vec![m(r"C:\P", Some("k"), "intern")];
    // the same folder in another spelling: the mark keeps its text and its key, the class rises
    assert_eq!(
        ent(alt.clone(), a(r"c:\p", Some("k"), "kundendaten")),
        Ok(Some(vec![m(r"C:\P", Some("k"), "kundendaten")]))
    );
    assert_eq!(ent(alt.clone(), a(r"C:\p", Some("k"), "intern")), Ok(None));
    assert_eq!(
        ent(
            vec![m(r"C:\P", Some("k"), "kundendaten")],
            a(r"c:\p", Some("k"), "intern")
        ),
        Err(Fehler::OrdnerHoeherMarkiert)
    );
}

#[test]
fn the_strictest_related_mark_counts_for_ancestors_and_descendants_in_any_spelling() {
    for ordner in [r"C:\p", r"C:\P", r"C:\p\Unter", r"c:\P\UNTER\tief"] {
        let marken = vec![m(r"C:\p\unter", Some("k"), "kundendaten")];
        assert_eq!(
            ent(marken, a(ordner, Some("k"), "intern")),
            Err(Fehler::OrdnerHoeherMarkiert),
            "{ordner}"
        );
    }
    // a sibling is not related
    let marken = vec![m(r"C:\p\unter", Some("k"), "kundendaten")];
    assert!(matches!(
        ent(marken, a(r"C:\p\unterx", Some("k"), "intern")),
        Ok(Some(_))
    ));
    let marken = vec![
        m(r"C:\p", Some("k"), "oeffentlich"),
        m(r"C:\p\u", Some("k"), "kundendaten"),
    ];
    assert_eq!(
        ent(marken, a(r"C:\P", Some("k"), "intern")),
        Err(Fehler::OrdnerHoeherMarkiert)
    );
}

#[test]
fn another_customer_is_refused_before_the_class_and_null_is_a_value() {
    let marken = vec![m(r"C:\p", Some("k1"), "kundendaten")];
    assert_eq!(
        ent(marken.clone(), a(r"C:\P", Some("k2"), "kundendaten")),
        Err(Fehler::OrdnerAndererKunde)
    );
    assert_eq!(
        ent(marken.clone(), a(r"C:\p\x", Some("k2"), "intern")),
        Err(Fehler::OrdnerAndererKunde)
    );
    assert_eq!(
        ent(marken, a(r"c:\p", None, "kundendaten")),
        Err(Fehler::OrdnerAndererKunde)
    );
    assert_eq!(
        ent(vec![m(r"C:\p", None, "intern")], a(r"C:\p", None, "intern")),
        Ok(None)
    );
}

#[test]
fn an_unknown_class_of_the_route_or_a_full_list_is_broken() {
    assert_eq!(
        ent(Vec::new(), a(r"C:\p", None, "geheim")),
        Err(Fehler::OrdnerMarkeKaputt)
    );
    let voll: Vec<Marke> = (0..ANZAHL_MAX)
        .map(|i| m(&format!(r"C:\x\{i}"), None, "intern"))
        .collect();
    assert_eq!(
        ent(voll.clone(), a(r"C:\neu", None, "intern")),
        Err(Fehler::OrdnerMarkeKaputt)
    );
    let mut fast = voll;
    fast.pop();
    assert!(matches!(
        ent(fast, a(r"C:\neu", None, "intern")),
        Ok(Some(l)) if l.len() == ANZAHL_MAX
    ));
}

fn lesen_w(text: &str) -> Result<Vec<Marke>, Fehler> {
    lesen_marken_mit(text.as_bytes(), &klassen(), W)
}

#[test]
fn the_file_form_is_closed_and_round_trips_in_the_windows_spelling() {
    let marken = vec![
        m(r"C:\p", Some("k"), "intern"),
        m(r"D:\q x\ärger", None, "kundendaten"),
    ];
    let text = schreiben_marken(&marken);
    assert_eq!(lesen_w(&text), Ok(marken));
    assert_eq!(lesen_w("{\"fassung\":1,\"marken\":[]}"), Ok(Vec::new()));
    let eintrag = |ordner: &str| {
        format!(
            "{{\"fassung\":1,\"marken\":[{{\"ordner\":{},\"kennung\":\"{}\",\"kunde\":null,\"klasse_hoch\":\"intern\"}}]}}",
            einstellungen::json::text_schreiben(ordner),
            "a".repeat(32)
        )
    };
    assert!(lesen_w(&eintrag(r"C:\p")).is_ok());
    // a folder of the Unix form, a share, a device path, a drive root: broken
    for schlecht in ["/p", r"\\server\share\p", r"\\?\C:\p", r"C:\", r"C:\p\"] {
        assert_eq!(
            lesen_w(&eintrag(schlecht)),
            Err(Fehler::OrdnerMarkeKaputt),
            "{schlecht}"
        );
    }
    // the same folder twice in another spelling is a folder twice
    let doppelt = schreiben_marken(&[m(r"C:\p", None, "intern"), m(r"c:\P", None, "intern")]);
    assert_eq!(lesen_w(&doppelt), Err(Fehler::OrdnerMarkeKaputt));
    // the Unix reader refuses the Windows spelling, and the other way round
    assert_eq!(
        lesen_marken_mit(
            schreiben_marken(&[m(r"C:\p", None, "intern")]).as_bytes(),
            &klassen(),
            Schreibung::Unix
        ),
        Err(Fehler::OrdnerMarkeKaputt)
    );
    let gross = format!("{{\"fassung\":1,\"marken\":[]}}{}", " ".repeat(1024 * 1024));
    assert_eq!(lesen_w(&gross), Err(Fehler::OrdnerMarkeKaputt));
}

#[test]
fn a_missing_wrong_or_double_key_of_any_mark_is_its_own_code_after_the_form() {
    let eintrag = |ordner: &str, kennung: &str| {
        format!(
            "{{\"ordner\":{},{kennung}\"kunde\":null,\"klasse_hoch\":\"intern\"}}",
            einstellungen::json::text_schreiben(ordner)
        )
    };
    let datei = |marken: &[String]| format!("{{\"fassung\":1,\"marken\":[{}]}}", marken.join(","));
    let gut = format!("\"kennung\":\"{}\",", "a".repeat(32));
    for falsch in [
        String::new(),
        format!("\"kennung\":\"{}\",", "A".repeat(32)),
        "\"kennung\":null,".to_owned(),
    ] {
        let t = datei(&[eintrag(r"C:\p", &gut), eintrag(r"C:\fern", &falsch)]);
        assert_eq!(lesen_w(&t), Err(Fehler::OrdnerMarkeKennung), "{falsch}");
    }
    let t = datei(&[eintrag(r"C:\p", &gut), eintrag(r"C:\q", &gut)]);
    assert_eq!(lesen_w(&t), Err(Fehler::OrdnerMarkeKennung));
}

#[test]
fn a_new_key_is_drawn_again_while_another_mark_carries_it() {
    let mut alt = m(r"C:\a", None, "intern");
    alt.kennung = format!("{:032x}", 1);
    let neu = ent(vec![alt], a(r"C:\b", None, "intern"))
        .expect("ok")
        .expect("changed");
    assert_eq!(neu[1].kennung, format!("{:032x}", 2));
    assert_eq!(
        entscheiden_mit(
            Vec::new(),
            a(r"C:\b", None, "intern"),
            &klassen(),
            &mut || None,
            W
        ),
        Err(Fehler::Intern)
    );
}

#[test]
fn the_names_and_the_time_limit_are_those_of_unix() {
    assert_eq!(MARKEN_DATEI, "ordnermarken.json");
    assert_eq!(SPERR_DATEI, "ordnermarken.lock");
    assert_eq!(SPERR_FRIST, Duration::from_secs(5));
}

// ---- the file under the lock, with real files through std --------------------------------------------------------------

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A folder of the test, removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu() -> Ordner {
        let n = ZAEHLER.fetch_add(1, Folge::SeqCst);
        let p = std::env::temp_dir().join(format!("lauf-marke-win-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("folder");
        Ordner(p)
    }

    fn liste(&self) -> Vec<Marke> {
        let t = std::fs::read(self.0.join(MARKEN_DATEI)).expect("file");
        lesen_marken_mit(&t, &klassen(), W).expect("valid")
    }

    fn namen(&self) -> Vec<String> {
        let mut n: Vec<String> = std::fs::read_dir(&self.0)
            .expect("list")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What runs in [`Ablage::anlegen`] after the new file is made: the place between the two holds.
type Zwischen = Box<dyn FnOnce(&Path)>;

/// The store of the tests through `std`, with the faults a test asks for.
struct StdAblage {
    ordner: PathBuf,
    zwischen: RefCell<Option<Zwischen>>,
    kaputt: Option<Stelle>,
    vergeben: Cell<usize>,
    angelegt: Cell<usize>,
}

/// The call of the store that fails in a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stelle {
    Sperre,
    Liste,
    Anlegen,
    Umbenennen,
}

impl StdAblage {
    fn neu(o: &Ordner) -> StdAblage {
        StdAblage {
            ordner: o.0.clone(),
            zwischen: RefCell::new(None),
            kaputt: None,
            vergeben: Cell::new(0),
            angelegt: Cell::new(0),
        }
    }

    /// Fails at `stelle` when the test asks for it.
    fn pruefe(&self, stelle: Stelle) -> std::io::Result<()> {
        if self.kaputt == Some(stelle) {
            return Err(std::io::Error::other("kaputt"));
        }
        Ok(())
    }
}

impl Ablage for StdAblage {
    fn sperrdatei(&self) -> std::io::Result<File> {
        self.pruefe(Stelle::Sperre)?;
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.ordner.join(SPERR_DATEI))
    }

    fn liste(&self) -> std::io::Result<Option<File>> {
        self.pruefe(Stelle::Liste)?;
        match File::open(self.ordner.join(MARKEN_DATEI)) {
            Ok(d) => Ok(Some(d)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn anlegen(&self, name: &str) -> std::io::Result<Option<File>> {
        self.pruefe(Stelle::Anlegen)?;
        // the first names a test asks for are taken
        if self.vergeben.get() > 0 {
            self.vergeben.set(self.vergeben.get() - 1);
            std::fs::write(self.ordner.join(name), b"fremd").expect("taken");
            return Ok(None);
        }
        let d = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.ordner.join(name))?;
        self.angelegt.set(self.angelegt.get() + 1);
        if let Some(z) = self.zwischen.borrow_mut().take() {
            z(&self.ordner);
        }
        Ok(Some(d))
    }

    fn umbenennen(&self, name: &str) -> std::io::Result<()> {
        self.pruefe(Stelle::Umbenennen)?;
        std::fs::rename(self.ordner.join(name), self.ordner.join(MARKEN_DATEI))
    }

    fn weg(&self, name: &str) {
        let _ = std::fs::remove_file(self.ordner.join(name));
    }
}

fn markieren(
    ablage: &StdAblage,
    ordner: &str,
    kunde: Option<&str>,
    klasse: &str,
) -> Result<(), Fehler> {
    pruefen_und_markieren(
        ablage,
        a(ordner, kunde, klasse),
        &klassen(),
        Duration::from_millis(300),
        &mut zz(),
    )
}

#[test]
fn the_file_is_made_and_the_mark_rises_through_it() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    assert_eq!(markieren(&ablage, r"C:\p", Some("k"), "intern"), Ok(()));
    let mut soll = m(r"C:\p", Some("k"), "intern");
    soll.kennung = format!("{:032x}", 1);
    assert_eq!(o.liste(), vec![soll.clone()]);
    // only the list and the lock are left, no new file
    assert_eq!(o.namen(), vec![MARKEN_DATEI, SPERR_DATEI]);
    // the same class in another spelling: nothing is written
    assert_eq!(markieren(&ablage, r"c:\P", Some("k"), "intern"), Ok(()));
    assert_eq!(ablage.angelegt.get(), 1);
    // a higher class in another spelling: the mark rises, keeps text and key
    assert_eq!(
        markieren(&ablage, r"C:\P", Some("k"), "kundendaten"),
        Ok(())
    );
    soll.klasse_hoch = "kundendaten".to_owned();
    assert_eq!(o.liste(), vec![soll]);
    // a second mark in another spelling below the marked folder with a lower class: 77
    let f = markieren(&ablage, r"c:\P\unter", Some("k"), "intern");
    assert_eq!(f, Err(Fehler::OrdnerHoeherMarkiert));
    assert_eq!(f.map_err(|f| f.exitcode()), Err(77));
    assert_eq!(
        markieren(&ablage, r"C:\p", Some("anderer"), "kundendaten"),
        Err(Fehler::OrdnerAndererKunde)
    );
    assert_eq!(o.liste().len(), 1);
}

#[test]
fn a_held_lock_ends_the_start_after_the_time_limit_with_78() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    let halter = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(o.0.join(SPERR_DATEI))
        .expect("lock file");
    halter.lock().expect("held");
    let beginn = Instant::now();
    let f = markieren(&ablage, r"C:\p", None, "intern");
    let dauer = beginn.elapsed();
    assert_eq!(f, Err(Fehler::OrdnerMarkeKaputt));
    assert_eq!(f.map_err(|f| f.exitcode()), Err(78));
    assert!(dauer >= Duration::from_millis(300), "{dauer:?}");
    assert!(!o.0.join(MARKEN_DATEI).exists());
    // given back, the same start passes
    halter.unlock().expect("given back");
    assert_eq!(markieren(&ablage, r"C:\p", None, "intern"), Ok(()));
}

#[test]
fn every_fault_of_the_lock_the_list_or_the_new_file_is_fail_closed() {
    let o = Ordner::neu();
    for stelle in [
        Stelle::Sperre,
        Stelle::Liste,
        Stelle::Anlegen,
        Stelle::Umbenennen,
    ] {
        let mut ablage = StdAblage::neu(&o);
        ablage.kaputt = Some(stelle);
        assert_eq!(
            markieren(&ablage, r"C:\p", None, "intern"),
            Err(Fehler::OrdnerMarkeKaputt),
            "{stelle:?}"
        );
    }
    // no list was written and every new file is gone again
    assert_eq!(o.namen(), vec![SPERR_DATEI]);
    // a broken list and a list one byte too long are broken, and stay as they are
    for inhalt in [
        b"{\"fassung\":2,\"marken\":[]}".to_vec(),
        [
            &b"{\"fassung\":1,\"marken\":[]}"[..],
            &vec![b' '; 1024 * 1024],
        ]
        .concat(),
    ] {
        std::fs::write(o.0.join(MARKEN_DATEI), &inhalt).expect("write");
        assert_eq!(
            markieren(&StdAblage::neu(&o), r"C:\p", None, "intern"),
            Err(Fehler::OrdnerMarkeKaputt)
        );
        assert_eq!(std::fs::read(o.0.join(MARKEN_DATEI)).expect("read"), inhalt);
    }
    // a list of exactly one mebibyte is read
    let rand = "{\"fassung\":1,\"marken\":[]}";
    let genau = format!("{rand}{}", " ".repeat(1024 * 1024 - rand.len()));
    std::fs::write(o.0.join(MARKEN_DATEI), &genau).expect("write");
    assert_eq!(
        markieren(&StdAblage::neu(&o), r"C:\p", None, "intern"),
        Ok(())
    );
}

#[test]
fn a_taken_name_of_a_new_file_is_left_alone_and_the_next_one_is_drawn() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    ablage.vergeben.set(2);
    assert_eq!(markieren(&ablage, r"C:\p", None, "intern"), Ok(()));
    assert_eq!(o.liste().len(), 1);
    // the two taken names stay with their content
    let fremde: Vec<String> = o
        .namen()
        .into_iter()
        .filter(|n| Path::new(n).extension() == Some(std::ffi::OsStr::new("neu")))
        .collect();
    assert_eq!(fremde.len(), 2);
    for n in fremde {
        assert_eq!(std::fs::read(o.0.join(n)).expect("read"), b"fremd");
    }
    // every name taken: broken, nothing written
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    ablage.vergeben.set(usize::MAX);
    assert_eq!(
        markieren(&ablage, r"C:\p", None, "intern"),
        Err(Fehler::OrdnerMarkeKaputt)
    );
    assert!(!o.0.join(MARKEN_DATEI).exists());
}

#[test]
fn a_list_changed_between_the_two_holds_is_decided_again_and_no_mark_is_lost() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    // another start marks C:\q while this one writes its new file
    let andere = schreiben_marken(&[m(r"C:\q", None, "intern")]);
    *ablage.zwischen.borrow_mut() = Some(Box::new(move |ordner: &Path| {
        std::fs::write(ordner.join(MARKEN_DATEI), andere).expect("other start");
    }));
    assert_eq!(markieren(&ablage, r"C:\p", None, "intern"), Ok(()));
    let liste = o.liste();
    assert_eq!(liste.len(), 2, "{liste:?}");
    assert_eq!(liste[0].ordner, r"C:\q");
    assert_eq!(liste[1].ordner, r"C:\p");
    // two new files were made, the first one is gone
    assert_eq!(ablage.angelegt.get(), 2);
    assert_eq!(o.namen(), vec![MARKEN_DATEI, SPERR_DATEI]);
}

#[test]
fn a_list_changed_in_between_to_a_refusal_refuses_and_writes_nothing() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    let andere = schreiben_marken(&[m(r"C:\P", Some("fremd"), "kundendaten")]);
    let andere_text = andere.clone();
    *ablage.zwischen.borrow_mut() = Some(Box::new(move |ordner: &Path| {
        std::fs::write(ordner.join(MARKEN_DATEI), andere).expect("other start");
    }));
    assert_eq!(
        markieren(&ablage, r"c:\p", None, "intern"),
        Err(Fehler::OrdnerAndererKunde)
    );
    assert_eq!(
        std::fs::read_to_string(o.0.join(MARKEN_DATEI)).expect("read"),
        andere_text
    );
    assert_eq!(o.namen(), vec![MARKEN_DATEI, SPERR_DATEI]);
}

#[test]
fn a_list_changed_in_between_to_the_same_mark_writes_nothing_more() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    let andere = schreiben_marken(&[m(r"C:\P", None, "intern")]);
    let andere_text = andere.clone();
    *ablage.zwischen.borrow_mut() = Some(Box::new(move |ordner: &Path| {
        std::fs::write(ordner.join(MARKEN_DATEI), andere).expect("other start");
    }));
    assert_eq!(markieren(&ablage, r"C:\p", None, "intern"), Ok(()));
    assert_eq!(
        std::fs::read_to_string(o.0.join(MARKEN_DATEI)).expect("read"),
        andere_text
    );
    assert_eq!(ablage.angelegt.get(), 1);
}

#[test]
fn a_list_broken_in_between_is_fail_closed_and_the_new_file_is_gone() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    *ablage.zwischen.borrow_mut() = Some(Box::new(|ordner: &Path| {
        std::fs::write(ordner.join(MARKEN_DATEI), b"kaputt").expect("broken");
    }));
    assert_eq!(
        markieren(&ablage, r"C:\p", None, "intern"),
        Err(Fehler::OrdnerMarkeKaputt)
    );
    assert_eq!(o.namen(), vec![MARKEN_DATEI, SPERR_DATEI]);
}

#[test]
fn a_lock_held_between_the_two_holds_removes_the_new_file() {
    let o = Ordner::neu();
    let ablage = StdAblage::neu(&o);
    let halter: std::rc::Rc<RefCell<Option<File>>> = std::rc::Rc::default();
    let h = std::rc::Rc::clone(&halter);
    *ablage.zwischen.borrow_mut() = Some(Box::new(move |ordner: &Path| {
        let d = OpenOptions::new()
            .read(true)
            .write(true)
            .open(ordner.join(SPERR_DATEI))
            .expect("lock file");
        d.lock().expect("held");
        *h.borrow_mut() = Some(d);
    }));
    assert_eq!(
        markieren(&ablage, r"C:\p", None, "intern"),
        Err(Fehler::OrdnerMarkeKaputt)
    );
    assert_eq!(o.namen(), vec![SPERR_DATEI]);
    drop(halter);
}

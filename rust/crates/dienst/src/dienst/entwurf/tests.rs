//! The parts of the draft marking without a service: the switch, the form of `Abnahme`, the answer of the point, the text of a
//! file, and under Unix the walk of a working folder with the marking and its removal.

use super::*;
use exporttor::kennzeichnung::MARKE;

/// A folder of its own below the temporary folder, empty at the start.
fn ordner(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("dienst-entwurf-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    p
}

fn hex(c: char) -> String {
    std::iter::repeat_n(c, 64).collect()
}

/// The place of the duty file: the test build reads `lauf.pflichten`, where a missing file is a failure; the delivered build
/// reads only the fixed place, where a missing file is off.
#[test]
fn the_duty_file_of_the_delivered_build_has_its_fixed_place() {
    let (pfad, fehlt_ist_aus) = pflichten_ort(Some("/x/p.json"));
    if cfg!(feature = "pruefbau") {
        assert_eq!((pfad, fehlt_ist_aus), (Some("/x/p.json"), false));
        assert_eq!(pflichten_ort(None), (None, false));
    } else {
        assert_eq!((pfad, fehlt_ist_aus), (Some(PFLICHTEN_ORT), true));
        assert_eq!(pflichten_ort(None), (Some(PFLICHTEN_ORT), true));
    }
    assert_eq!(PFLICHTEN_ORT, "/etc/werkbank/pflichten.json");
}

#[test]
fn only_new_or_changed_files_are_marked() {
    let mut start = BTreeMap::new();
    start.insert("a.md".to_owned(), hex('a'));
    assert!(!zu_markieren(Some(&start), "a.md", &hex('a')));
    assert!(zu_markieren(Some(&start), "a.md", &hex('b')));
    assert!(zu_markieren(Some(&start), "b.md", &hex('a')));
    assert!(
        zu_markieren(None, "a.md", &hex('a')),
        "without a start every file counts"
    );
}

#[test]
fn the_path_of_an_acceptance_is_a_file_of_the_two_kinds_below_the_folder() {
    assert!(pfad_gut("a.md"));
    assert!(pfad_gut("src/lib.rs"));
    assert!(!pfad_gut(""));
    assert!(!pfad_gut("bild.png"), "neither doku nor quelltext");
    assert!(!pfad_gut("/a.md"), "an empty member");
    assert!(!pfad_gut("a//b.md"));
    assert!(!pfad_gut("../a.md"));
    assert!(!pfad_gut("./a.md"));
    assert!(!pfad_gut(".git/a.md"), "the folder .git is no result");
    assert!(!pfad_gut("x/.git/a.md"));
    assert!(pfad_gut(".github/a.md"));
    assert!(!pfad_gut("a\0.md"));
}

#[test]
fn the_path_of_an_acceptance_has_the_limits_of_the_service() {
    let g = &crate::arbeitsordner::GRENZEN;
    let lang = |n: usize| format!("{}.md", "a".repeat(n - 3));
    assert!(pfad_gut(&lang(g.pfad_bytes)));
    assert!(!pfad_gut(&lang(g.pfad_bytes + 1)));
    let glieder = |n: usize| format!("{}a.md", "d/".repeat(n - 1));
    assert!(pfad_gut(&glieder(g.glieder)));
    assert!(!pfad_gut(&glieder(g.glieder + 1)));
}

fn abnahme(pfad: &str, inhalt: &str) -> Map<String, Value> {
    let v = json!({"art": "Abnahme", "sitzung": "s-1", "pfad": pfad, "inhalt": inhalt});
    v.as_object().expect("object").clone()
}

#[test]
fn the_form_of_an_acceptance_has_exactly_its_four_fields() {
    let gut = abnahme("a.md", &hex('a'));
    assert_eq!(
        form(&gut),
        Ok(("s-1".to_owned(), "a.md".to_owned(), hex('a')))
    );
    let mut mehr = gut.clone();
    mehr.insert("nachweis".to_owned(), json!("h1:x"));
    assert_eq!(
        form(&mehr),
        Err(FORM_UNGUELTIG),
        "the view never brings a proof"
    );
    for k in ["sitzung", "pfad", "inhalt"] {
        let mut weniger = gut.clone();
        weniger.remove(k);
        assert_eq!(form(&weniger), Err(FORM_UNGUELTIG), "{k}");
        let mut zahl = gut.clone();
        zahl.insert(k.to_owned(), json!(1));
        assert_eq!(form(&zahl), Err(FORM_UNGUELTIG), "{k}");
    }
    // `art` is a field of the form: a map without it and one more field instead is not the form
    let mut ohne_art = gut.clone();
    ohne_art.remove("art");
    ohne_art.insert("x".to_owned(), json!("Abnahme"));
    assert_eq!(form(&ohne_art), Err(FORM_UNGUELTIG));
    assert_eq!(form(&abnahme("bild.png", &hex('a'))), Err(PFAD_UNGUELTIG));
    // the whole working folder (point 4); `.` only as the whole path
    assert_eq!(
        form(&abnahme(GANZ, &hex('a'))),
        Ok(("s-1".to_owned(), ".".to_owned(), hex('a')))
    );
    for pfad in ["./a.md", "..", "./", "a/."] {
        assert_eq!(
            form(&abnahme(pfad, &hex('a'))),
            Err(PFAD_UNGUELTIG),
            "{pfad}"
        );
    }
}

#[test]
fn the_content_of_an_acceptance_is_a_sha256() {
    assert!(hex64(&hex('0')));
    assert!(hex64(&hex('9')));
    assert!(hex64(&hex('f')));
    assert!(!hex64(&hex('g')));
    assert!(!hex64(&hex('A')), "lower case only");
    assert!(!hex64(&hex('/')));
    assert!(!hex64(&hex(':')));
    assert!(!hex64(&hex('`')));
    assert!(!hex64(&hex('a')[1..]));
    assert!(!hex64(&format!("{}a", hex('a'))));
    assert_eq!(form(&abnahme("a.md", &hex('A'))), Err(FORM_UNGUELTIG));
}

fn objekt(v: &Value) -> Map<String, Value> {
    v.as_object().expect("object").clone()
}

#[test]
fn the_answer_of_the_point_has_its_fixed_form() {
    let i = hex('a');
    let gut = json!({"ok": true, "ergebnis": "abgenommen", "inhalt": i});
    assert_eq!(antwort_lesen(&objekt(&gut), &i), Ok(()));
    let ungueltig = Err(Fehlschlag::Dienst(crate::stelle::ANTWORT_UNGUELTIG));
    assert_eq!(
        antwort_lesen(&objekt(&gut), &hex('b')),
        ungueltig,
        "another content"
    );
    for (k, v) in [
        ("ok", json!(false)),
        ("ergebnis", json!("erteilt")),
        ("inhalt", json!(1)),
    ] {
        let mut a = gut.clone();
        a[k] = v;
        assert_eq!(antwort_lesen(&objekt(&a), &i), ungueltig, "{k}");
    }
    let mut mehr = gut.clone();
    mehr["x"] = json!(1);
    assert_eq!(antwort_lesen(&objekt(&mehr), &i), ungueltig);
}

#[test]
fn a_refusal_of_the_point_keeps_its_code() {
    let i = hex('a');
    let nein = json!({"ok": false, "code": "stelle.aufrufer_nicht_erlaubt", "grund": "x"});
    assert_eq!(
        antwort_lesen(&objekt(&nein), &i),
        Err(Fehlschlag::Stelle(
            "stelle.aufrufer_nicht_erlaubt".to_owned()
        ))
    );
    let ungueltig = Err(Fehlschlag::Dienst(crate::stelle::ANTWORT_UNGUELTIG));
    let falsch = [
        json!({"ok": false, "code": "et.abnahme_agent", "grund": "x"}),
        json!({"ok": true, "code": "stelle.x", "grund": "x"}),
        json!({"ok": false, "code": "stelle.x", "grund": 1}),
        json!({"ok": false, "code": "stelle.x"}),
        json!({"ok": false, "code": "stelle.x", "grund": "x", "y": 1}),
        json!({"ok": false, "code": 1, "grund": "x"}),
    ];
    for f in falsch {
        assert_eq!(antwort_lesen(&objekt(&f), &i), ungueltig, "{f}");
    }
}

#[test]
fn the_proof_of_an_acceptance_needs_a_person_and_a_key() {
    let o = ordner("nachweis");
    let datei = o.join("schluessel");
    let mut konten = BTreeMap::new();
    konten.insert(
        "uid-1".to_owned(),
        "ps_00000000000000000000000000000e01".to_owned(),
    );
    let ort = crate::stelle::Nachweisort {
        schluessel: datei.clone(),
        konten,
        eigenes: false,
    };
    assert_eq!(
        nachweis_bilden(None, "uid-1", &hex('a')),
        Err(KONTO_OHNE_PERSON)
    );
    assert_eq!(
        nachweis_bilden(Some(&ort), "uid-2", &hex('a')),
        Err(KONTO_OHNE_PERSON)
    );
    assert_eq!(
        nachweis_bilden(Some(&ort), "uid-1", &hex('a')),
        Err(SCHLUESSEL_FEHLT)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(&datei, [1u8; 32]).expect("key");
        std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
        let n = nachweis_bilden(Some(&ort), "uid-1", &hex('a')).expect("proof");
        let soll = ::stelle::nachweis_h1(
            &[1; 32],
            "ps_00000000000000000000000000000e01",
            &::stelle::herausforderung_abnahme(&hex('a')),
        );
        assert_eq!(n, soll);
    }
    let _ = std::fs::remove_dir_all(&o);
}

#[test]
fn the_text_gets_the_marking_once_and_loses_it_on_acceptance() {
    let markiert = format!("{MARKE}\nEins.\n");
    assert_eq!(neuer_text(b"Eins.\n", false), Ok(Some(markiert.clone())));
    assert_eq!(neuer_text(markiert.as_bytes(), false), Ok(None), "once");
    assert_eq!(
        neuer_text(markiert.as_bytes(), true),
        Ok(Some("Eins.\n".to_owned()))
    );
    assert_eq!(neuer_text(b"Eins.\n", true), Ok(None));
    assert_eq!(neuer_text(&[0xff, 0xfe], false), Err(KEIN_TEXT));
}

/// The form of a state file (point 1a): exactly its four fields, the identifier of the session, `laeuft` or `offen`.
#[test]
fn a_state_file_has_exactly_its_form() {
    let gut = zustand::text(
        "s-1",
        zustand::OFFEN,
        &["name".to_owned(), "grenze".to_owned()],
    );
    assert_eq!(
        zustand::form(&gut, "s-1"),
        Some((false, vec!["name".to_owned(), "grenze".to_owned()]))
    );
    assert_eq!(
        zustand::form(&zustand::text("s-1", zustand::LAEUFT, &[]), "s-1"),
        Some((true, Vec::new()))
    );
    assert_eq!(zustand::form(&gut, "s-2"), None, "another session");
    let falsch = [
        json!({"fassung": 2, "sitzung": "s-1", "zustand": "offen", "gruende": []}),
        json!({"fassung": 1, "sitzung": "s-1", "zustand": "zu", "gruende": []}),
        json!({"fassung": 1, "sitzung": "s-1", "zustand": "offen", "gruende": [1]}),
        json!({"fassung": 1, "sitzung": "s-1", "zustand": "offen", "gruende": "x"}),
        json!({"fassung": 1, "sitzung": "s-1", "zustand": "offen"}),
        json!({"fassung": 1, "sitzung": "s-1", "zustand": "offen", "gruende": [], "x": 1}),
        json!({"sitzung": "s-1", "zustand": "offen", "gruende": [], "x": 1}),
        json!({"fassung": 1, "zustand": "offen", "gruende": [], "x": 1}),
        json!(["s-1"]),
    ];
    for f in falsch {
        assert_eq!(zustand::form(f.to_string().as_bytes(), "s-1"), None, "{f}");
    }
    assert_eq!(zustand::form(b"\xff", "s-1"), None);
}

#[test]
fn a_reason_is_kept_once() {
    let mut g = vec![NAME.to_owned()];
    dazu(&mut g, GRENZE);
    dazu(&mut g, NAME);
    dazu(&mut g, GRENZE);
    assert_eq!(g, [NAME, GRENZE]);
}

#[cfg(unix)]
mod unix {
    //! The walk of a working folder, under Unix.

    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    use super::*;

    /// The duty file in its canonical form (RFC 8785) with the marking `an`.
    fn pflichten(an: bool) -> String {
        format!(
            "{{\"entwurf_sperrt\":false,\"entwurfsmarkierung\":{an},\"fassung\":1,\"ki_kennzeichnung\":{{}}}}"
        )
    }

    /// A valid duty file (marking off) of exactly `ziel` bytes: customers with a rule that is off, padded through their texts.
    fn pflichten_von(ziel: usize) -> String {
        let eintrag = |i: usize, t: usize| {
            format!(
                "\"k{i:05}\":{{\"an\":false,\"orte\":[],\"text\":\"{}\"}}",
                "a".repeat(t)
            )
        };
        let bauen = |t: &[usize]| {
            let teile: Vec<String> = t.iter().enumerate().map(|(i, t)| eintrag(i, *t)).collect();
            format!(
                "{{\"entwurf_sperrt\":false,\"entwurfsmarkierung\":false,\"fassung\":1,\"ki_kennzeichnung\":{{{}}}}}",
                teile.join(",")
            )
        };
        let leer = bauen(&[]).len();
        let je = eintrag(0, 400).len() + 1;
        let mut t = vec![400; (ziel - leer + 1) / je];
        let mut rest = ziel - bauen(&t).len();
        for x in &mut t {
            let d = rest.min(112);
            *x += d;
            rest -= d;
        }
        let text = bauen(&t);
        assert_eq!(text.len(), ziel);
        text
    }

    /// A duty file of the own account with the mode 0644.
    fn pflichtdatei(o: &Path, name: &str, text: &str) -> PathBuf {
        let p = o.join(name);
        std::fs::write(&p, text).expect("write");
        modus(&p, 0o644);
        p
    }

    fn modus(p: &Path, m: u32) {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
    }

    /// The folder of `lauf.entwurf`: the own account, mode 0711.
    fn zustandsordner(name: &str) -> PathBuf {
        let z = ordner(&format!("{name}-zustand"));
        modus(&z, 0o711);
        z
    }

    /// The state of the marking with the state folder `z`.
    fn mit_zustand(z: &Path) -> Entwuerfe {
        Entwuerfe::laden(z.to_str())
    }

    /// The state file of `kennung` as JSON; `None` without one.
    fn akte(z: &Path, kennung: &str) -> Option<Value> {
        let roh = std::fs::read(z.join(format!("{kennung}.json"))).ok()?;
        Some(serde_json::from_slice(&roh).expect("json"))
    }

    fn leer() -> BTreeMap<String, String> {
        BTreeMap::new()
    }

    #[test]
    fn without_a_duty_file_the_marking_is_off() {
        assert!(!schalter(None, false));
        assert!(!schalter(None, true));
        let o = ordner("ohne");
        let fehlt = o.join("fehlt.json");
        assert!(
            !schalter(fehlt.to_str(), true),
            "missing at the fixed place"
        );
        assert!(schalter(fehlt.to_str(), false), "named and missing");
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_duty_file_switches_the_marking() {
        let o = ordner("schalter");
        let an = pflichtdatei(&o, "an.json", &pflichten(true));
        let aus = pflichtdatei(&o, "aus.json", &pflichten(false));
        for fehlt_ist_aus in [false, true] {
            assert!(schalter(an.to_str(), fehlt_ist_aus));
            assert!(!schalter(aus.to_str(), fehlt_ist_aus));
        }
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Fail closed: a duty file that is not valid, a folder and a link switch the marking on, also at the fixed place.
    #[test]
    fn a_named_duty_file_that_is_not_valid_switches_the_marking_on() {
        let o = ordner("ungueltig");
        // the same content, but not in the canonical form
        let falsch = pflichtdatei(&o, "falsch.json", &pflichten(false).replace(':', ": "));
        let aus = pflichtdatei(&o, "aus.json", &pflichten(false));
        symlink(&aus, o.join("link.json")).expect("link");
        for fehlt_ist_aus in [false, true] {
            assert!(schalter(falsch.to_str(), fehlt_ist_aus));
            assert!(
                schalter(o.to_str(), fehlt_ist_aus),
                "a folder is no duty file"
            );
            assert!(
                schalter(o.join("link.json").to_str(), fehlt_ist_aus),
                "a link is never followed"
            );
        }
        let _ = std::fs::remove_dir_all(&o);
    }

    /// A FIFO in the place of the duty file does not block the start: it is opened without waiting for a writer and is no
    /// regular file, so the marking is on.
    #[test]
    fn a_fifo_as_duty_file_does_not_block_and_switches_the_marking_on() {
        let o = ordner("fifo");
        let fifo = o.join("pflichten.json");
        // `mkfifo` exists under Linux and macOS (`rustix::fs::mknodat` does not exist under macOS)
        let status = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo runs");
        assert!(status.success(), "FIFO");
        let (tx, rx) = std::sync::mpsc::channel();
        let pfad = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(schalter(pfad.to_str(), true));
        });
        let an = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the open of a FIFO does not wait for a writer");
        assert!(an);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Point 1 (M3): a duty file that group or others can write switches the marking on, whatever it says.
    #[test]
    fn a_duty_file_that_others_can_write_switches_the_marking_on() {
        let o = ordner("rechte");
        let aus = pflichtdatei(&o, "aus.json", &pflichten(false));
        for (m, an) in [
            (0o644, false),
            (0o600, false),
            (0o664, true),
            (0o646, true),
            (0o666, true),
        ] {
            modus(&aus, m);
            assert_eq!(schalter(aus.to_str(), true), an, "{m:o}");
        }
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_owner_of_a_duty_file_is_the_service_or_root() {
        use rustix::fs::Mode;
        let m = Mode::from_raw_mode(0o644);
        assert_eq!(pflichten_rechte(7, m, 7), Ok(()));
        assert_eq!(pflichten_rechte(0, m, 7), Ok(()), "root");
        assert_eq!(pflichten_rechte(8, m, 7), Err("besitzer"));
        assert_eq!(pflichten_rechte(8, m, 0), Err("besitzer"));
        assert_eq!(
            pflichten_rechte(7, Mode::from_raw_mode(0o664), 7),
            Err("rechte")
        );
        assert_eq!(
            pflichten_rechte(0, Mode::from_raw_mode(0o646), 7),
            Err("rechte")
        );
        assert_eq!(pflichten_rechte(7, Mode::from_raw_mode(0o755), 7), Ok(()));
    }

    /// The limit of the duty file: a valid file of exactly `PFLICHTEN_MAX` bytes is read; one byte more is not read at all (the
    /// first `PFLICHTEN_MAX` bytes of that file would be valid).
    #[test]
    fn the_duty_file_is_read_up_to_its_limit() {
        let o = ordner("grenze");
        let text = pflichten_von(usize::try_from(PFLICHTEN_MAX).expect("small"));
        let p = pflichtdatei(&o, "p.json", &text);
        assert!(
            !schalter(p.to_str(), true),
            "exactly the limit, marking off"
        );
        std::fs::write(&p, format!("{text}\n")).expect("write");
        assert!(schalter(p.to_str(), true), "one byte more: on");
        let _ = std::fs::remove_dir_all(&o);
    }

    fn lies(p: &Path) -> String {
        std::fs::read_to_string(p).expect("read")
    }

    /// No side file of the replacement stays behind.
    fn ohne_seitendateien(o: &Path) {
        for e in std::fs::read_dir(o).expect("list") {
            let name = e.expect("entry").file_name();
            assert!(
                !name.to_string_lossy().starts_with(".wb-entwurf-"),
                "{name:?}"
            );
        }
    }

    #[test]
    fn the_end_marks_new_and_changed_files_of_the_two_kinds_only() {
        let o = ordner("ende");
        std::fs::create_dir_all(o.join("src")).expect("folder");
        std::fs::create_dir_all(o.join(".git")).expect("folder");
        std::fs::write(o.join("alt.md"), "Alt.\n").expect("write");
        std::fs::write(o.join("geaendert.md"), "Vorher.\n").expect("write");
        let start = stand(&o).expect("start");
        assert_eq!(start.keys().collect::<Vec<_>>(), ["alt.md", "geaendert.md"]);
        std::fs::write(o.join("geaendert.md"), "Nachher.\n").expect("write");
        std::fs::write(o.join("neu.txt"), "Neu.\n").expect("write");
        std::fs::write(o.join("src/lib.rs"), "fn f() {}\n").expect("write");
        std::fs::write(o.join("bild.png"), "kein Text der Art\n").expect("write");
        std::fs::write(o.join(".git/HEAD.md"), "Repo.\n").expect("write");
        std::fs::set_permissions(o.join("neu.txt"), std::fs::Permissions::from_mode(0o640))
            .expect("mode");
        assert_eq!(markieren(&o, Some(&start), &leer()), Ok(Vec::new()));
        assert_eq!(lies(&o.join("alt.md")), "Alt.\n");
        assert_eq!(
            lies(&o.join("geaendert.md")),
            format!("{MARKE}\nNachher.\n")
        );
        assert_eq!(lies(&o.join("neu.txt")), format!("{MARKE}\nNeu.\n"));
        assert_eq!(
            lies(&o.join("src/lib.rs")),
            format!("{MARKE}\nfn f() {{}}\n")
        );
        assert_eq!(lies(&o.join("bild.png")), "kein Text der Art\n");
        assert_eq!(lies(&o.join(".git/HEAD.md")), "Repo.\n");
        let modus = std::fs::metadata(o.join("neu.txt"))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(modus & 0o777, 0o640, "the replacement keeps the rights");
        ohne_seitendateien(&o);
        // a second end changes nothing
        assert_eq!(markieren(&o, None, &leer()), Ok(Vec::new()));
        assert_eq!(lies(&o.join("neu.txt")), format!("{MARKE}\nNeu.\n"));
        assert_eq!(
            lies(&o.join("alt.md")),
            format!("{MARKE}\nAlt.\n"),
            "without a start every file"
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Point 3: a file with a second hard link is replaced through the side file like any other, which breaks the link for its
    /// name; the other name keeps its content. A link is never followed.
    #[test]
    fn the_end_never_follows_a_link_and_marks_a_file_with_a_second_link() {
        let o = ordner("links");
        let draussen = ordner("links-draussen");
        std::fs::write(draussen.join("ziel.md"), "Draussen.\n").expect("write");
        symlink(draussen.join("ziel.md"), o.join("link.md")).expect("link");
        symlink(&draussen, o.join("ordnerlink")).expect("link");
        std::fs::write(o.join("hart.md"), "Hart.\n").expect("write");
        std::fs::hard_link(o.join("hart.md"), draussen.join("hart.md")).expect("hard link");
        std::fs::write(o.join("binaer.md"), [0xffu8, 0xfe]).expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![KEIN_TEXT]));
        assert_eq!(lies(&draussen.join("ziel.md")), "Draussen.\n");
        assert_eq!(lies(&o.join("hart.md")), format!("{MARKE}\nHart.\n"));
        assert_eq!(
            lies(&draussen.join("hart.md")),
            "Hart.\n",
            "the other name keeps its content"
        );
        assert_eq!(
            std::fs::metadata(o.join("hart.md")).expect("meta").nlink(),
            1
        );
        ohne_seitendateien(&o);
        assert!(
            std::fs::symlink_metadata(o.join("link.md"))
                .expect("meta")
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            lesen(&o, "link.md"),
            Err(NICHT_LESBAR),
            "an acceptance never reads through a link"
        );
        assert_eq!(lesen(&o, "ordnerlink/ziel.md"), Err(NICHT_LESBAR));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&draussen);
    }

    /// Point 3 (H1 c): a name that is not UTF-8 is a reason, whatever kind of entry it is; the other files are marked.
    // macOS (APFS) refuses a file name that is not UTF-8 (EILSEQ), so the case cannot arise there
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_that_is_not_utf8_is_named() {
        use std::os::unix::ffi::OsStrExt;
        let o = ordner("name");
        let name = std::ffi::OsStr::from_bytes(b"a\xff.md");
        std::fs::write(o.join(name), "Versteckt.\n").expect("write");
        std::fs::write(o.join("b.md"), "B.\n").expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![NAME]));
        assert_eq!(lies(&o.join(name)), "Versteckt.\n");
        assert_eq!(lies(&o.join("b.md")), format!("{MARKE}\nB.\n"));
        std::fs::remove_file(o.join(name)).expect("remove");
        std::fs::create_dir(o.join(name)).expect("folder");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![NAME]), "a folder too");
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Point 3 (H1 c): a file and a folder with the mode 000 are reasons.
    #[test]
    fn a_file_or_a_folder_that_does_not_open_is_a_reason() {
        let o = ordner("modus");
        std::fs::write(o.join("zu.md"), "Zu.\n").expect("write");
        modus(&o.join("zu.md"), 0o000);
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![NICHT_LESBAR]));
        modus(&o.join("zu.md"), 0o644);
        std::fs::create_dir(o.join("unten")).expect("folder");
        std::fs::write(o.join("unten/u.md"), "Unten.\n").expect("write");
        modus(&o.join("unten"), 0o000);
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![NICHT_LESBAR]));
        // a folder that can be listed but not searched: every entry of it is a reason
        modus(&o.join("unten"), 0o400);
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![NICHT_LESBAR]));
        modus(&o.join("unten"), 0o700);
        assert_eq!(lies(&o.join("unten/u.md")), "Unten.\n");
        assert_eq!(lies(&o.join("zu.md")), format!("{MARKE}\nZu.\n"));
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Point 3 (H1 c): a folder `aaa` that fills a limit before a later file comes: the end names the limit.
    #[test]
    fn a_filler_folder_before_a_file_is_named() {
        let g = &crate::arbeitsordner::GRENZEN;
        // the entries of one folder: the whole folder is a reason, the rest is marked
        let o = ordner("fuell-eintraege");
        std::fs::create_dir(o.join("aaa")).expect("folder");
        for n in 0..=g.eintraege {
            std::fs::write(o.join(format!("aaa/{n}.bin")), "").expect("write");
        }
        std::fs::write(o.join("aaa/neu.md"), "Neu.\n").expect("write");
        std::fs::write(o.join("zzz.md"), "Z.\n").expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        assert_eq!(lies(&o.join("aaa/neu.md")), "Neu.\n");
        assert_eq!(lies(&o.join("zzz.md")), format!("{MARKE}\nZ.\n"));
        let _ = std::fs::remove_dir_all(&o);
        // the number of files: everything after the limit stays without the marking
        let o = ordner("fuell-dateien");
        let je = g.eintraege - 1;
        for n in 0..g.dateien {
            let d = o.join(format!("aaa{}", n / je));
            if n % je == 0 {
                std::fs::create_dir(&d).expect("folder");
            }
            // already marked: the walk writes none of them
            std::fs::write(d.join(format!("{n}.md")), format!("{MARKE}\n")).expect("write");
        }
        std::fs::write(o.join("zzz.md"), "Z.\n").expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        assert_eq!(lies(&o.join("zzz.md")), "Z.\n");
        let _ = std::fs::remove_dir_all(&o);
        // the bytes of the folder
        let o = ordner("fuell-bytes");
        std::fs::create_dir(o.join("aaa")).expect("folder");
        let voll = format!("{MARKE}\n{}", "a".repeat(g.datei_bytes - MARKE.len() - 1));
        for i in 0..g.gesamt_bytes / g.datei_bytes {
            std::fs::write(o.join(format!("aaa/{i:03}.md")), &voll).expect("write");
        }
        std::fs::write(o.join("zzz.md"), "Z.\n").expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        assert_eq!(lies(&o.join("zzz.md")), "Z.\n");
        let _ = std::fs::remove_dir_all(&o);
        // the depth: a file below the deepest folder
        let o = ordner("fuell-tiefe");
        let mut tief = o.join("aaa");
        for _ in 1..=g.tiefe {
            tief.push("d");
        }
        std::fs::create_dir_all(&tief).expect("folders");
        std::fs::write(tief.join("unten.md"), "Unten.\n").expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        assert_eq!(lies(&tief.join("unten.md")), "Unten.\n");
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn a_folder_that_does_not_open_is_named() {
        let o = ordner("fehlt");
        let fehlt = o.join("nicht-da");
        assert_eq!(stand(&fehlt), Err(NICHT_LESBAR));
        assert_eq!(markieren(&fehlt, None, &leer()), Err(NICHT_LESBAR));
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Fail closed above the limits: the start keeps no hashes (every file counts at the end), and the end names the limit.
    #[test]
    fn above_the_depth_limit_the_start_has_no_hashes() {
        let o = ordner("tiefe");
        let g = &crate::arbeitsordner::GRENZEN;
        let mut tief = o.clone();
        for _ in 0..g.tiefe {
            tief.push("d");
        }
        std::fs::create_dir_all(&tief).expect("folders");
        std::fs::write(tief.join("unten.md"), "Unten.\n").expect("write");
        assert_eq!(
            stand(&o).map(|h| h.len()),
            Ok(1),
            "the deepest allowed folder is read"
        );
        tief.push("d");
        std::fs::create_dir_all(&tief).expect("folder");
        assert_eq!(stand(&o), Err(GRENZE));
        std::fs::write(o.join("oben.md"), "Oben.\n").expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        assert_eq!(lies(&o.join("oben.md")), format!("{MARKE}\nOben.\n"));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn above_the_entry_limit_the_start_has_no_hashes() {
        let o = ordner("eintraege");
        let g = &crate::arbeitsordner::GRENZEN;
        for n in 0..g.eintraege {
            std::fs::write(o.join(format!("{n}.bin")), "").expect("write");
        }
        assert_eq!(stand(&o), Ok(BTreeMap::new()), "exactly the limit");
        std::fs::write(o.join("mehr.bin"), "").expect("write");
        assert_eq!(stand(&o), Err(GRENZE));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn above_the_file_limit_the_start_has_no_hashes() {
        let o = ordner("dateien");
        let g = &crate::arbeitsordner::GRENZEN;
        let je = g.eintraege - 1;
        for n in 0..g.dateien {
            let d = o.join(format!("d{}", n / je));
            if n % je == 0 {
                std::fs::create_dir(&d).expect("folder");
            }
            std::fs::write(d.join(format!("{n}.md")), "").expect("write");
        }
        assert_eq!(
            stand(&o).map(|h| h.len()),
            Ok(g.dateien),
            "exactly the limit"
        );
        std::fs::write(o.join("mehr.md"), "").expect("write");
        assert_eq!(stand(&o), Err(GRENZE));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn above_the_byte_limit_of_the_folder_the_start_has_no_hashes() {
        let o = ordner("gesamt");
        let g = &crate::arbeitsordner::GRENZEN;
        let voll = "a".repeat(g.datei_bytes);
        let n = g.gesamt_bytes / g.datei_bytes;
        for i in 0..n {
            std::fs::write(o.join(format!("{i:03}.md")), &voll).expect("write");
        }
        assert_eq!(stand(&o).map(|h| h.len()), Ok(n), "exactly the limit");
        std::fs::write(o.join("mehr.md"), "x").expect("write");
        assert_eq!(stand(&o), Err(GRENZE));
        let _ = std::fs::remove_dir_all(&o);
    }

    /// A file is read only when it is the entry that was looked at: another file under the same descriptor is refused.
    #[test]
    fn a_file_is_read_only_as_the_entry_that_was_seen() {
        use rustix::fs::{AtFlags, CWD, Mode, OFlags, openat, statat};
        use std::os::fd::AsFd;
        let o = ordner("gleich");
        std::fs::write(o.join("a.md"), "A.\n").expect("write");
        std::fs::write(o.join("b.md"), "B.\n").expect("write");
        let dir = openat(
            CWD,
            &o,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .expect("folder");
        let st = statat(&dir, "a.md", AtFlags::SYMLINK_NOFOLLOW).expect("stat");
        assert_eq!(
            fs::datei_lesen(dir.as_fd(), c"a.md", &st),
            Ok(b"A.\n".to_vec())
        );
        assert_eq!(
            fs::datei_lesen(dir.as_fd(), c"b.md", &st),
            Err(NICHT_LESBAR)
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    /// A file without the marking is held to the limit of a file; with the marking it may be longer by the marking, so it can
    /// still be accepted (point 5). Above that nothing is read.
    #[test]
    fn a_file_above_the_byte_limit_is_named() {
        let o = ordner("bytes");
        let g = &crate::arbeitsordner::GRENZEN;
        let genau = "a".repeat(g.datei_bytes);
        std::fs::write(o.join("gross.md"), &genau).expect("write");
        assert_eq!(stand(&o).map(|h| h.len()), Ok(1), "exactly the limit");
        assert_eq!(markieren(&o, None, &leer()), Ok(Vec::new()));
        let markiert = format!("{MARKE}\n{genau}");
        assert_eq!(lies(&o.join("gross.md")), markiert);
        assert_eq!(markiert.len(), fs::LESE_MAX);
        let h = sha256_hex(markiert.as_bytes());
        assert_eq!(
            entmarkieren(&o, "gross.md", &h),
            Ok(sha256_hex(genau.as_bytes()))
        );
        assert_eq!(lies(&o.join("gross.md")), genau);
        std::fs::write(o.join("gross.md"), "a".repeat(g.datei_bytes + 1)).expect("write");
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        assert_eq!(
            lies(&o.join("gross.md")).len(),
            g.datei_bytes + 1,
            "not marked"
        );
        std::fs::write(o.join("gross.md"), "a".repeat(fs::LESE_MAX)).expect("write");
        assert_eq!(stand(&o).map(|h| h.len()), Ok(1));
        std::fs::write(o.join("gross.md"), "a".repeat(fs::LESE_MAX + 1)).expect("write");
        assert_eq!(stand(&o).map(|h| h.len()), Ok(0));
        assert_eq!(lesen(&o, "gross.md"), Err(GRENZE));
        assert_eq!(markieren(&o, None, &leer()), Ok(vec![GRENZE]));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_acceptance_removes_the_marking_only_from_the_content_the_human_saw() {
        let o = ordner("ab");
        std::fs::create_dir_all(o.join("doku")).expect("folder");
        let text = format!("{MARKE}\nErgebnis.\n");
        std::fs::write(o.join("doku/e.md"), &text).expect("write");
        assert_eq!(lesen(&o, "doku/e.md"), Ok(text.clone().into_bytes()));
        assert_eq!(
            entmarkieren(&o, "doku/e.md", &hex('a')),
            Err(INHALT_GEAENDERT)
        );
        assert_eq!(lies(&o.join("doku/e.md")), text);
        let h = sha256_hex(text.as_bytes());
        let ohne = sha256_hex(b"Ergebnis.\n");
        assert_eq!(entmarkieren(&o, "doku/e.md", &h), Ok(ohne.clone()));
        assert_eq!(lies(&o.join("doku/e.md")), "Ergebnis.\n");
        ohne_seitendateien(&o.join("doku"));
        // without a marking there is nothing to take out
        assert_eq!(entmarkieren(&o, "doku/e.md", &ohne), Ok(ohne.clone()));
        assert_eq!(lies(&o.join("doku/e.md")), "Ergebnis.\n");
        assert_eq!(lesen(&o, "doku/fehlt.md"), Err(NICHT_LESBAR));
        assert_eq!(lesen(&o, "fehlt/e.md"), Err(NICHT_LESBAR));
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Point 6 (N3): a marking that stays in the first line, behind a comment character, is never an acceptance.
    #[test]
    fn a_marking_that_stays_is_named() {
        let o = ordner("bleibt");
        let text = format!("{MARKE}\n// {MARKE}\nfn f() {{}}\n");
        std::fs::write(o.join("a.rs"), &text).expect("write");
        assert_eq!(
            entmarkieren(&o, "a.rs", &sha256_hex(text.as_bytes())),
            Err(MARKE_BLEIBT)
        );
        let rest = format!("// {MARKE}\nfn f() {{}}\n");
        assert_eq!(
            lies(&o.join("a.rs")),
            rest,
            "the marking of the service is out"
        );
        assert_eq!(
            entmarkieren(&o, "a.rs", &sha256_hex(rest.as_bytes())),
            Err(MARKE_BLEIBT)
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_session_without_the_marking_marks_nothing() {
        let o = ordner("aus");
        let z = zustandsordner("aus");
        std::fs::write(o.join("a.md"), "A.\n").expect("write");
        let mut e = mit_zustand(&z);
        e.ende(Some("s-1"), Some(&o));
        assert_eq!(lies(&o.join("a.md")), "A.\n");
        e.staende.insert("s-1".to_owned(), Stand::default());
        e.ende(Some("s-2"), Some(&o));
        assert_eq!(lies(&o.join("a.md")), "A.\n", "another session");
        assert_eq!(akte(&z, "s-2"), None);
        e.ende(Some("s-1"), None);
        assert!(
            e.staende.is_empty(),
            "the end without a folder ends the session too"
        );
        assert_eq!(lies(&o.join("a.md")), "A.\n");
        assert_eq!(akte(&z, "s-1").expect("open")["gruende"], json!([ORDNER]));
        assert!(
            e.offen.contains("s-1"),
            "without a folder nothing is marked"
        );
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&z);
    }

    #[test]
    fn the_session_with_the_marking_marks_at_its_end_once() {
        let o = ordner("an");
        let z = zustandsordner("an");
        std::fs::write(o.join("alt.md"), "Alt.\n").expect("write");
        let mut e = mit_zustand(&z);
        assert_eq!(e.anfang("s-1"), Some(Vorher::Neu));
        assert_eq!(akte(&z, "s-1").expect("running")["zustand"], "laeuft");
        let modus_akte = std::fs::metadata(z.join("s-1.json")).expect("meta").mode();
        assert_eq!(modus_akte & 0o777, 0o600);
        let hashes = stand(&o).ok();
        e.staende.insert(
            "s-1".to_owned(),
            Stand {
                hashes,
                ..Stand::default()
            },
        );
        std::fs::write(o.join("neu.md"), "Neu.\n").expect("write");
        e.ende(Some("s-1"), Some(&o));
        assert_eq!(lies(&o.join("neu.md")), format!("{MARKE}\nNeu.\n"));
        assert_eq!(lies(&o.join("alt.md")), "Alt.\n");
        assert!(e.staende.is_empty());
        assert_eq!(akte(&z, "s-1"), None, "every file carries the marking");
        assert!(e.offen.is_empty());
        ohne_seitendateien(&z);
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&z);
    }

    /// Point 1a (H1 b): what stays without the marking leaves the folder open, with every reason once, until the whole folder
    /// is accepted; the list shows it.
    #[test]
    fn what_stays_without_the_marking_leaves_the_folder_open() {
        let o = ordner("offen");
        let z = zustandsordner("offen");
        let mut e = mit_zustand(&z);
        assert_eq!(e.anfang("s-1"), Some(Vorher::Neu));
        e.staende.insert("s-1".to_owned(), Stand::default());
        std::fs::write(o.join("a.md"), [0xffu8]).expect("write");
        std::fs::write(o.join("b.md"), [0xfeu8]).expect("write");
        std::fs::write(o.join("c.md"), "C.\n").expect("write");
        e.ende(Some("s-1"), Some(&o));
        assert_eq!(lies(&o.join("c.md")), format!("{MARKE}\nC.\n"));
        let offen = akte(&z, "s-1").expect("open");
        assert_eq!(
            offen,
            json!({"fassung": 1, "sitzung": "s-1", "zustand": "offen", "gruende": [KEIN_TEXT]})
        );
        let mut eintrag = json!({});
        e.listenfeld("s-1", &mut eintrag);
        assert_eq!(eintrag, json!({"entwurf": "offen"}));
        let mut fremd = json!({});
        e.listenfeld("s-2", &mut fremd);
        assert_eq!(fremd, json!({}));
        // a single file waits for the whole folder; the whole folder only with the content of the state file
        let roh = std::fs::read(z.join("s-1.json")).expect("read");
        assert_eq!(e.akte("s-1"), Ok(roh.clone()));
        assert_eq!(e.ganz_abgenommen("s-1", &hex('a')), Err(INHALT_GEAENDERT));
        assert_eq!(e.ganz_abgenommen("s-1", &sha256_hex(&roh)), Ok(()));
        assert_eq!(akte(&z, "s-1"), None);
        assert!(e.offen.is_empty());
        assert_eq!(e.akte("s-1"), Err(NICHT_LESBAR));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&z);
    }

    /// Point 1a: the whole folder cannot be accepted while the child runs.
    #[test]
    fn the_whole_folder_waits_for_the_end_of_the_child() {
        let z = zustandsordner("laeuft");
        let mut e = mit_zustand(&z);
        assert_eq!(e.anfang("s-1"), Some(Vorher::Neu));
        e.staende.insert("s-1".to_owned(), Stand::default());
        assert_eq!(e.akte("s-1"), Err(ENTWURF_LAEUFT));
        let roh = std::fs::read(z.join("s-1.json")).expect("read");
        assert_eq!(
            e.ganz_abgenommen("s-1", &sha256_hex(&roh)),
            Err(ENTWURF_LAEUFT)
        );
        assert!(z.join("s-1.json").exists());
        let _ = std::fs::remove_dir_all(&z);
    }

    /// Point 1a (M1): a state file that says `laeuft` at the start of the service comes from a service that ended without the
    /// marking: it becomes `offen` with `dienstende`. A file that is not of the form counts as open and stays as it is; a
    /// session with an earlier state stays open after its next end.
    #[test]
    fn the_start_of_the_service_opens_what_ran() {
        let o = ordner("neustart");
        let z = zustandsordner("neustart");
        std::fs::write(
            z.join("s-1.json"),
            zustand::text("s-1", zustand::LAEUFT, &[]),
        )
        .expect("write");
        std::fs::write(z.join("s-2.json"), "kaputt").expect("write");
        std::fs::write(
            z.join("s-3.json"),
            zustand::text("s-3", zustand::OFFEN, &[NAME.to_owned()]),
        )
        .expect("write");
        std::fs::write(z.join("fremd.json"), "x").expect("write");
        let mut e = mit_zustand(&z);
        assert_eq!(
            e.offen.iter().map(String::as_str).collect::<Vec<_>>(),
            ["s-1", "s-2", "s-3"]
        );
        assert_eq!(
            akte(&z, "s-1").expect("open"),
            json!({"fassung": 1, "sitzung": "s-1", "zustand": "offen", "gruende": [DIENSTENDE]})
        );
        assert_eq!(lies(&z.join("s-2.json")), "kaputt");
        assert_eq!(akte(&z, "s-3").expect("open")["gruende"], json!([NAME]));
        // the reasons of an earlier state are what the end starts from
        assert_eq!(Vorher::Neu.vorher(), None);
        assert_eq!(
            Vorher::Offen(vec![NAME.to_owned()]).vorher(),
            Some(vec![NAME.to_owned()])
        );
        // the same identifiers start again: the earlier state stays, also when everything is marked
        assert_eq!(e.anfang("s-3"), Some(Vorher::Offen(vec![NAME.to_owned()])));
        assert_eq!(
            e.anfang("s-2"),
            Some(Vorher::Offen(vec![NICHT_LESBAR.to_owned()]))
        );
        assert_eq!(
            e.anfang("s-1"),
            Some(Vorher::Offen(vec![DIENSTENDE.to_owned()]))
        );
        e.staende.insert(
            "s-3".to_owned(),
            Stand {
                vorher: Some(vec![NAME.to_owned()]),
                ..Stand::default()
            },
        );
        std::fs::write(o.join("a.md"), [0xffu8]).expect("write");
        e.ende(Some("s-3"), Some(&o));
        assert_eq!(
            akte(&z, "s-3").expect("open")["gruende"],
            json!([NAME, KEIN_TEXT])
        );
        std::fs::remove_file(o.join("a.md")).expect("remove");
        e.staende.insert(
            "s-3".to_owned(),
            Stand {
                vorher: Some(vec![NAME.to_owned()]),
                ..Stand::default()
            },
        );
        e.ende(Some("s-3"), Some(&o));
        assert_eq!(akte(&z, "s-3").expect("open")["gruende"], json!([NAME]));
        assert!(e.offen.contains("s-3"));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&z);
    }

    /// Point 1a: only a folder of the own account with exactly the mode 0711 holds the state; else no session starts, and an
    /// end that cannot remove the state file keeps the folder open.
    #[test]
    fn the_state_folder_has_its_owner_and_mode() {
        let z = zustandsordner("modus");
        for m in [0o700, 0o755, 0o751, 0o713, 0o1711] {
            modus(&z, m);
            let mut e = mit_zustand(&z);
            assert_eq!(e.anfang("s-1"), None, "{m:o}");
        }
        modus(&z, 0o711);
        let mut e = mit_zustand(&z);
        assert_eq!(e.anfang("s-9x"), None, "no identifier of the service");
        assert_eq!(
            Entwuerfe::laden(None).anfang("s-1"),
            None,
            "without the key"
        );
        assert_eq!(e.anfang("s-1"), Some(Vorher::Neu));
        e.staende.insert("s-1".to_owned(), Stand::default());
        modus(&z, 0o700);
        let o = ordner("modus-arbeit");
        e.ende(Some("s-1"), Some(&o));
        assert!(e.offen.contains("s-1"), "the file could not go");
        modus(&z, 0o711);
        assert_eq!(akte(&z, "s-1").expect("running")["zustand"], "laeuft");
        let link = ordner("modus-link").join("z");
        symlink(&z, &link).expect("link");
        assert_eq!(
            mit_zustand(&link).anfang("s-2"),
            None,
            "a link is never followed"
        );
        let _ = std::fs::remove_dir_all(&z);
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(link.parent().expect("folder"));
    }

    /// Point 3 (N4): a file a human accepted while the child ran stays without the marking with exactly that content; a later
    /// change gets it again.
    #[test]
    fn an_acceptance_while_the_child_runs_holds_for_its_content_only() {
        let o = ordner("n4");
        let z = zustandsordner("n4");
        let mut e = mit_zustand(&z);
        std::fs::write(o.join("a.md"), "A.\n").expect("write");
        std::fs::write(o.join("b.md"), "B.\n").expect("write");
        let mut abgenommen = BTreeMap::new();
        abgenommen.insert("a.md".to_owned(), sha256_hex(b"A.\n"));
        abgenommen.insert("b.md".to_owned(), sha256_hex(b"B.\n"));
        std::fs::write(o.join("b.md"), "B, danach.\n").expect("write");
        e.staende.insert(
            "s-1".to_owned(),
            Stand {
                abgenommen,
                ..Stand::default()
            },
        );
        e.ende(Some("s-1"), Some(&o));
        assert_eq!(lies(&o.join("a.md")), "A.\n");
        assert_eq!(lies(&o.join("b.md")), format!("{MARKE}\nB, danach.\n"));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&z);
    }
}

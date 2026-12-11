//! The parts of the draft marking without a service: the switch, the form of `Abnahme`, the answer of the point, the text of a
//! file, and under Unix the walk of a working folder with the marking and its removal.

use super::*;
use exporttor::kennzeichnung::MARKE;

/// The duty file in its canonical form (RFC 8785) with the marking `an`.
fn pflichten(an: bool) -> String {
    format!(
        "{{\"entwurf_sperrt\":false,\"entwurfsmarkierung\":{an},\"fassung\":1,\"ki_kennzeichnung\":{{}}}}"
    )
}

/// A folder of its own below the temporary folder, empty at the start.
fn ordner(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("dienst-entwurf-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    p
}

fn hex(c: char) -> String {
    std::iter::repeat_n(c, 64).collect()
}

#[test]
fn without_a_duty_file_the_marking_is_off() {
    assert!(!schalter(None));
}

#[test]
fn the_duty_file_switches_the_marking() {
    let o = ordner("schalter");
    let an = o.join("an.json");
    let aus = o.join("aus.json");
    std::fs::write(&an, pflichten(true)).expect("write");
    std::fs::write(&aus, pflichten(false)).expect("write");
    assert!(schalter(an.to_str()));
    assert!(!schalter(aus.to_str()));
    let _ = std::fs::remove_dir_all(&o);
}

/// Fail closed: a duty file that is named but missing, not valid or above the limit switches the marking on.
#[test]
fn a_named_duty_file_that_is_not_valid_switches_the_marking_on() {
    let o = ordner("ungueltig");
    let fehlt = o.join("fehlt.json");
    let falsch = o.join("falsch.json");
    // the same content, but not in the canonical form
    std::fs::write(&falsch, pflichten(false).replace(':', ": ")).expect("write");
    assert!(schalter(fehlt.to_str()));
    assert!(schalter(falsch.to_str()));
    assert!(schalter(o.to_str()), "a folder is no duty file");
    let _ = std::fs::remove_dir_all(&o);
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

/// The limit of the duty file: a valid file of exactly `PFLICHTEN_MAX` bytes is read; one byte more is not read at all (the
/// first `PFLICHTEN_MAX` bytes of that file would be valid).
#[test]
fn the_duty_file_is_read_up_to_its_limit() {
    let o = ordner("grenze");
    let p = o.join("p.json");
    let text = pflichten_von(usize::try_from(PFLICHTEN_MAX).expect("small"));
    std::fs::write(&p, &text).expect("write");
    assert!(!schalter(p.to_str()), "exactly the limit, marking off");
    std::fs::write(&p, format!("{text}\n")).expect("write");
    assert!(schalter(p.to_str()), "one byte more: on");
    let _ = std::fs::remove_dir_all(&o);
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

#[cfg(unix)]
mod unix {
    //! The walk of a working folder, under Unix.

    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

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
        assert_eq!(markieren(&o, Some(&start)), Ok(Vec::new()));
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
        assert_eq!(markieren(&o, None), Ok(Vec::new()));
        assert_eq!(lies(&o.join("neu.txt")), format!("{MARKE}\nNeu.\n"));
        assert_eq!(
            lies(&o.join("alt.md")),
            format!("{MARKE}\nAlt.\n"),
            "without a start every file"
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_end_never_follows_a_link_and_names_what_it_could_not_mark() {
        let o = ordner("links");
        let draussen = ordner("links-draussen");
        std::fs::write(draussen.join("ziel.md"), "Draussen.\n").expect("write");
        symlink(draussen.join("ziel.md"), o.join("link.md")).expect("link");
        symlink(&draussen, o.join("ordnerlink")).expect("link");
        std::fs::write(o.join("hart.md"), "Hart.\n").expect("write");
        std::fs::hard_link(o.join("hart.md"), draussen.join("hart.md")).expect("hard link");
        std::fs::write(o.join("binaer.md"), [0xffu8, 0xfe]).expect("write");
        assert_eq!(markieren(&o, None), Ok(vec![KEIN_TEXT, NICHT_LESBAR]));
        assert_eq!(lies(&draussen.join("ziel.md")), "Draussen.\n");
        assert_eq!(
            lies(&o.join("hart.md")),
            "Hart.\n",
            "a file with a second link is not written"
        );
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

    #[test]
    fn a_folder_that_does_not_open_is_named() {
        let o = ordner("fehlt");
        let fehlt = o.join("nicht-da");
        assert_eq!(stand(&fehlt), Err(NICHT_LESBAR));
        assert_eq!(markieren(&fehlt, None), Err(NICHT_LESBAR));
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
        assert_eq!(markieren(&o, None), Ok(vec![GRENZE]));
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

    #[test]
    fn a_file_above_the_byte_limit_is_named() {
        let o = ordner("bytes");
        let g = &crate::arbeitsordner::GRENZEN;
        std::fs::write(o.join("gross.md"), "a".repeat(g.datei_bytes)).expect("write");
        assert_eq!(stand(&o).map(|h| h.len()), Ok(1), "exactly the limit");
        std::fs::write(o.join("gross.md"), "a".repeat(g.datei_bytes + 1)).expect("write");
        assert_eq!(stand(&o).map(|h| h.len()), Ok(0));
        assert_eq!(markieren(&o, None), Ok(vec![GRENZE]));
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
        assert_eq!(entmarkieren(&o, "doku/e.md", &h), Ok(()));
        assert_eq!(lies(&o.join("doku/e.md")), "Ergebnis.\n");
        ohne_seitendateien(&o.join("doku"));
        // without a marking there is nothing to take out
        let h = sha256_hex(b"Ergebnis.\n");
        assert_eq!(entmarkieren(&o, "doku/e.md", &h), Ok(()));
        assert_eq!(lies(&o.join("doku/e.md")), "Ergebnis.\n");
        assert_eq!(lesen(&o, "doku/fehlt.md"), Err(NICHT_LESBAR));
        assert_eq!(lesen(&o, "fehlt/e.md"), Err(NICHT_LESBAR));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_session_without_the_marking_marks_nothing() {
        let o = ordner("aus");
        std::fs::write(o.join("a.md"), "A.\n").expect("write");
        let mut e = Entwuerfe::default();
        e.ende(Some("s-1"), Some(&o));
        assert_eq!(lies(&o.join("a.md")), "A.\n");
        e.staende.insert("s-1".to_owned(), Stand { hashes: None });
        e.ende(Some("s-2"), Some(&o));
        assert_eq!(lies(&o.join("a.md")), "A.\n", "another session");
        e.ende(Some("s-1"), None);
        assert!(
            e.staende.is_empty(),
            "the end without a folder ends the session too"
        );
        assert_eq!(lies(&o.join("a.md")), "A.\n");
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_session_with_the_marking_marks_at_its_end_once() {
        let o = ordner("an");
        std::fs::write(o.join("alt.md"), "Alt.\n").expect("write");
        let mut e = Entwuerfe::default();
        let hashes = stand(&o).ok();
        e.staende.insert("s-1".to_owned(), Stand { hashes });
        std::fs::write(o.join("neu.md"), "Neu.\n").expect("write");
        e.ende(Some("s-1"), Some(&o));
        assert_eq!(lies(&o.join("neu.md")), format!("{MARKE}\nNeu.\n"));
        assert_eq!(lies(&o.join("alt.md")), "Alt.\n");
        assert!(e.staende.is_empty());
        let _ = std::fs::remove_dir_all(&o);
    }
}

//! `wb protokoll`: the strict call, the frame of the kind `konsole` (no proof, no name), the answers of the point, and the check
//! of the chain before an export.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;

const ORDNER: &str = "/srv/beispiel/stelle-konsole";
const NONCE: &str = "0123456789abcdef0123456789abcdef";

/// A point of the test: records the frames and answers with a fixed line.
struct Feste {
    antwort: Result<Vec<u8>, String>,
    gesehen: Rc<RefCell<Vec<Value>>>,
}

impl Kanal for Feste {
    fn frage(&self, rahmen: &[u8]) -> Result<Vec<u8>, String> {
        assert_eq!(rahmen.last(), Some(&b'\n'), "one frame, one line");
        self.gesehen
            .borrow_mut()
            .push(serde_json::from_slice(rahmen).expect("frame"));
        self.antwort.clone()
    }
}

fn lauf(argumente: &[&str], antwort: Result<Value, String>) -> (Ergebnis, Vec<Value>) {
    let gesehen = Rc::new(RefCell::new(Vec::new()));
    let g = Rc::clone(&gesehen);
    let antwort = antwort.map(|a| a.to_string().into_bytes());
    let kanal = move |o: &Path| -> Box<dyn Kanal> {
        assert_eq!(o, Path::new(ORDNER));
        Box::new(Feste {
            antwort: antwort.clone(),
            gesehen: Rc::clone(&g),
        })
    };
    let e = ausfuehren_mit(argumente, &kanal, &|| Some(NONCE.to_owned()));
    let frames = gesehen.borrow().clone();
    (e, frames)
}

fn erlaubt(quelle: &str, zeilen: &[String]) -> Value {
    json!({"ok": true, "ergebnis": "einsicht_erlaubt", "antrag": null, "monat": "2026-11", "quelle": quelle, "zeilen": zeilen})
}

#[test]
fn der_aufruf_ist_streng() {
    for gut in [
        vec!["einsicht", "stelle", "2026-11", "--ordner", ORDNER],
        vec![
            "einsicht", "gateway", "2026-01", "--zweck", "vorfall", "--ordner", ORDNER,
        ],
        vec!["einsicht", "--ordner", ORDNER, "halter", "2026-12"],
        vec!["abholen", "an-1795179540000-1", "--ordner", ORDNER],
        vec![
            "export", "brain", "2026-11", "--zweck", "pruefung", "--ordner", ORDNER,
        ],
        vec![
            "export",
            "--antrag",
            "an-1795179540000-12",
            "--ordner",
            ORDNER,
        ],
    ] {
        assert!(lesen(&gut).is_some(), "{gut:?}");
    }
    for falsch in [
        vec![],
        vec!["einsicht"],
        vec!["einsicht", "stelle", "2026-11"],
        vec!["einsicht", "stelle", "2026-11", "--ordner", "relativ"],
        vec!["einsicht", "fremd", "2026-11", "--ordner", ORDNER],
        vec!["einsicht", "stelle", "2026-13", "--ordner", ORDNER],
        vec!["einsicht", "stelle", "2026-00", "--ordner", ORDNER],
        vec!["einsicht", "stelle", "26-11", "--ordner", ORDNER],
        vec![
            "einsicht", "stelle", "2026-11", "--zweck", "Gross", "--ordner", ORDNER,
        ],
        vec![
            "einsicht", "stelle", "2026-11", "--zweck", "a", "--zweck", "b", "--ordner", ORDNER,
        ],
        vec![
            "einsicht", "stelle", "2026-11", "--ordner", ORDNER, "--ordner", ORDNER,
        ],
        vec![
            "einsicht", "stelle", "2026-11", "--antrag", "an-1-1", "--ordner", ORDNER,
        ],
        vec![
            "einsicht", "stelle", "2026-11", "--konto", "x", "--ordner", ORDNER,
        ],
        vec!["einsicht", "stelle", "2026-11", "mehr", "--ordner", ORDNER],
        vec!["einsicht", "stelle", "2026-11", "--ordner"],
        vec!["abholen", "an-1-0", "--ordner", ORDNER],
        vec!["abholen", "mf-1-1", "--ordner", ORDNER],
        vec![
            "abholen", "an-1-1", "--zweck", "vorfall", "--ordner", ORDNER,
        ],
        vec!["abholen", "--antrag", "an-1-1", "--ordner", ORDNER],
        vec!["export", "--antrag", "an-1-1", "stelle", "--ordner", ORDNER],
        vec!["export", "an-1-1", "--ordner", ORDNER],
        vec!["anzeigen", "stelle", "2026-11", "--ordner", ORDNER],
    ] {
        assert!(lesen(&falsch).is_none(), "{falsch:?}");
        let (e, frames) = lauf(&falsch, Err("nie".to_owned()));
        assert_eq!(e.rc, 64, "{falsch:?}");
        assert!(frames.is_empty(), "a wrong call never reaches the point");
    }
}

#[test]
fn die_einsicht_schickt_den_rahmen_der_konsole_und_schreibt_die_zeilen() {
    let zeilen = vec!["{\"a\":1}".to_owned(), "{\"b\":2}".to_owned()];
    let (e, frames) = lauf(
        &["einsicht", "gateway", "2026-11", "--ordner", ORDNER],
        Ok(erlaubt("gateway", &zeilen)),
    );
    assert_eq!(
        e,
        Ergebnis {
            rc: 0,
            strom: Strom::Stdout,
            zeilen
        }
    );
    // no proof and no name: the point measures the account itself
    assert_eq!(
        frames,
        [json!({"vorgang": "einsicht.anfragen",
            "eingabe": {"monat": "2026-11", "nonce": NONCE, "quelle": "gateway", "zweck": null}})]
    );
    let (_, frames) = lauf(
        &["abholen", "an-1795179540000-3", "--ordner", ORDNER],
        Ok(erlaubt("gateway", &[])),
    );
    assert_eq!(
        frames,
        [json!({"vorgang": "antrag.ergebnis", "eingabe": {"antrag": "an-1795179540000-3"}})]
    );
    let (_, frames) = lauf(
        &[
            "export",
            "--antrag",
            "an-1795179540000-3",
            "--ordner",
            ORDNER,
        ],
        Ok(erlaubt("gateway", &[])),
    );
    assert_eq!(frames[0]["vorgang"], "antrag.ergebnis");
}

#[test]
fn die_antworten_der_stelle_haben_feste_codes() {
    let argumente = [
        "einsicht", "stelle", "2026-11", "--zweck", "vorfall", "--ordner", ORDNER,
    ];
    let (e, _) = lauf(
        &argumente,
        Ok(
            json!({"ok": true, "ergebnis": "antrag_offen", "antrag": "an-1795179540000-1", "frist_bis_ms": 1_795_180_201_001_i64}),
        ),
    );
    assert_eq!(e.rc, 75);
    assert_eq!(e.strom, Strom::Stderr);
    assert_eq!(
        e.zeilen,
        ["wb.protokoll_antrag_offen an-1795179540000-1 1795180201001"]
    );
    let (e, _) = lauf(
        &argumente,
        Ok(json!({"ok": false, "code": "stelle.rolle_fehlt", "grund": "Rolle fehlt"})),
    );
    assert_eq!(
        (e.rc, e.zeilen),
        (
            1,
            vec!["wb.protokoll_abgelehnt stelle.rolle_fehlt".to_owned()]
        )
    );
    let (e, _) = lauf(&argumente, Err("pk.nicht_erreichbar".to_owned()));
    assert_eq!(
        (e.rc, e.zeilen),
        (
            69,
            vec!["wb.protokoll_stelle_nicht_erreichbar pk.nicht_erreichbar".to_owned()]
        )
    );
    for kaputt in [
        json!({"ok": true, "ergebnis": "bestaetigt"}),
        json!({"ok": true, "ergebnis": "einsicht_erlaubt", "monat": "2026-11", "quelle": "stelle"}),
        json!({"ok": true, "ergebnis": "einsicht_erlaubt", "monat": "2026-11", "quelle": "stelle", "zeilen": [1]}),
        json!({"ok": true, "ergebnis": "einsicht_erlaubt", "monat": "11", "quelle": "stelle", "zeilen": []}),
        json!({"ok": true, "ergebnis": "antrag_offen", "antrag": "x", "frist_bis_ms": 1}),
        json!({"ok": false, "code": "fremd\nzeile"}),
        json!([]),
    ] {
        let (e, _) = lauf(&argumente, Ok(kaputt.clone()));
        assert_eq!(
            (e.rc, e.zeilen),
            (70, vec!["wb.protokoll_antwort_ungueltig".to_owned()]),
            "{kaputt}"
        );
    }
    // without a random source nothing is asked
    let e = ausfuehren_mit(
        &argumente,
        &|_| -> Box<dyn Kanal> { panic!("no question without a nonce") },
        &|| None,
    );
    assert_eq!(e.rc, 70);
}

/// A whole month of the source `stelle` as the point would send it: three lines of `formate`, chained.
fn kette() -> Vec<String> {
    let ordner = std::env::temp_dir().join(format!("wb-protokoll-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("dir");
    for i in 0..3 {
        let a = formate::kette::Abgewiesen {
            zeit_ms: 1_795_179_540_000 + i,
            grund: "pk.eingeschraenkt".to_owned(),
            kanal: "stelle".to_owned(),
            route: None,
            sitzung: None,
        };
        formate::kette::anhaengen_abgewiesen(&ordner, "stelle", &a).expect("line");
    }
    let text = std::fs::read_to_string(ordner.join("stelle-2026-11.jsonl")).expect("file");
    let _ = std::fs::remove_dir_all(&ordner);
    text.lines().map(str::to_owned).collect()
}

#[test]
fn der_export_prueft_die_kette_vor_der_ausgabe() {
    let zeilen = kette();
    assert_eq!(zeilen.len(), 3);
    let argumente = ["export", "stelle", "2026-11", "--ordner", ORDNER];
    let (e, _) = lauf(&argumente, Ok(erlaubt("stelle", &zeilen)));
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(e.zeilen, zeilen);
    // a month without lines is whole
    let (e, _) = lauf(&argumente, Ok(erlaubt("stelle", &[])));
    assert_eq!((e.rc, e.zeilen.len()), (0, 0));
    // a changed line, a missing line, a line from elsewhere: nothing goes to stdout
    let mut geaendert = zeilen.clone();
    geaendert[1] = geaendert[1].replace("pk.eingeschraenkt", "pk.sid_nicht_erlaubt");
    let mut fehlend = zeilen.clone();
    fehlend.remove(1);
    let mut fremd = zeilen.clone();
    fremd[0] = "kein json".to_owned();
    for kaputt in [geaendert, fehlend, fremd] {
        let (e, _) = lauf(&argumente, Ok(erlaubt("stelle", &kaputt)));
        assert_eq!(e.rc, 1, "{kaputt:?}");
        assert_eq!(e.strom, Strom::Stderr);
        assert_eq!(e.zeilen.len(), 1);
        assert!(
            e.zeilen[0].starts_with("wb.protokoll_kette_gebrochen "),
            "{:?}",
            e.zeilen
        );
    }
    // the same broken month without `export` is shown as it is: the look itself checks nothing
    let mut geaendert = zeilen.clone();
    geaendert[1] = geaendert[1].replace("pk.eingeschraenkt", "pk.sid_nicht_erlaubt");
    let (e, _) = lauf(
        &["einsicht", "stelle", "2026-11", "--ordner", ORDNER],
        Ok(erlaubt("stelle", &geaendert)),
    );
    assert_eq!((e.rc, e.zeilen), (0, geaendert));
}

#[cfg(unix)]
#[test]
fn der_ordner_des_sockets_darf_nur_seinem_eigner_gehoeren() {
    use std::os::unix::fs::PermissionsExt;
    let basis = std::env::temp_dir().join(format!("wb-protokoll-ordner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&basis);
    std::fs::create_dir_all(&basis).expect("dir");
    let ich = std::fs::metadata(&basis)
        .map(|m| std::os::unix::fs::MetadataExt::uid(&m))
        .expect("uid");
    let setze = |p: &Path, modus: u32| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(modus)).expect("chmod");
    };
    let gut = basis.join("gut");
    std::fs::create_dir(&gut).expect("dir");
    setze(&gut, 0o2710);
    assert_eq!(ordner_eigner(&gut), Ok(ich));
    let offen = basis.join("offen");
    std::fs::create_dir(&offen).expect("dir");
    setze(&offen, 0o777);
    let gruppe = basis.join("gruppe");
    std::fs::create_dir(&gruppe).expect("dir");
    setze(&gruppe, 0o770);
    let datei = basis.join("datei");
    std::fs::write(&datei, b"").expect("file");
    let verweis = basis.join("verweis");
    std::os::unix::fs::symlink(&gut, &verweis).expect("link");
    for p in [&offen, &gruppe, &datei, &verweis, &basis.join("fehlt")] {
        assert_eq!(
            ordner_eigner(p),
            Err("wb.protokoll_ordner_unsicher".to_owned()),
            "{}",
            p.display()
        );
    }
    // the real channel ends at the unsafe folder before any connection
    let e = Echt::neu(&offen).frage(b"{}\n");
    assert_eq!(e, Err("wb.protokoll_ordner_unsicher".to_owned()));
    setze(&gut, 0o700);
    let _ = std::fs::remove_dir_all(&basis);
}

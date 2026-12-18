use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::super::datum::text_zeit;
use super::super::monate::Vorgabe;
use super::super::{Fehler, NULL_HASH, anhaengen_zeile, pruefe_quelle};
use super::{ART, FRIST_MAX, Lage, faellig, gekuerzt_form, kuerzen};

fn ms(text: &str) -> i64 {
    text_zeit(text).expect("time")
}

fn wegwerf(name: &str) -> PathBuf {
    let pfad = std::env::temp_dir().join(format!("formate-kuerzen-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&pfad);
    fs::create_dir_all(&pfad).expect("folder");
    pfad
}

fn zeile(ordner: &Path, zeit: &str) {
    anhaengen_zeile(
        ordner,
        "stelle",
        ms(zeit),
        &json!({"aktionsname": "protokoll.einsicht", "ergebnis": "gewaehrt"}),
    )
    .expect("line");
}

/// Two lines in each of January, February and March 2026.
fn drei_monate(name: &str) -> PathBuf {
    let o = wegwerf(name);
    for monat in ["01", "02", "03"] {
        zeile(&o, &format!("2026-{monat}-05T10:00:00.000Z"));
        zeile(&o, &format!("2026-{monat}-20T10:00:00.000Z"));
    }
    o
}

fn namen(ordner: &Path) -> Vec<String> {
    let mut n: Vec<String> = fs::read_dir(ordner)
        .expect("list")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    n.sort();
    n
}

fn gruen(ordner: &Path) -> u64 {
    let p = pruefe_quelle(ordner, "stelle", NULL_HASH, None).expect("check");
    assert!(p.ok(), "{:?}", p.bruch);
    p.zeilen
}

fn grund(ordner: &Path) -> String {
    let p = pruefe_quelle(ordner, "stelle", NULL_HASH, None).expect("check");
    p.bruch.expect("break").grund
}

#[test]
fn nothing_goes_before_the_end_of_the_month_plus_the_retention() {
    let o = drei_monate("vorher");
    let vor = namen(&o);
    // January ends on 2026-02-01; with 30 days it is due on 2026-03-03 at midnight, not a millisecond earlier
    let r = kuerzen(&o, "stelle", NULL_HASH, ms("2026-03-02T23:59:59.999Z"), 30).expect("prune");
    assert_eq!(r, None);
    assert_eq!(namen(&o), vor);
    assert_eq!(gruen(&o), 6, "no line was written");
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn zero_keeps_everything_and_touches_no_file() {
    let o = wegwerf("null");
    let r = kuerzen(&o, "stelle", NULL_HASH, ms("2099-01-01T00:00:00.000Z"), 0).expect("prune");
    assert_eq!(r, None);
    assert!(namen(&o).is_empty(), "not even the anchor file is made");
    assert_eq!(
        kuerzen(&o, "stelle", NULL_HASH, ms("2099-01-01T00:00:00.000Z"), 1),
        Ok(None)
    );
    assert!(namen(&o).is_empty(), "an empty folder stays empty");
    let f = kuerzen(
        &o.join("weg"),
        "stelle",
        NULL_HASH,
        ms("2099-01-01T00:00:00.000Z"),
        1,
    )
    .expect_err("no folder");
    assert_eq!(f.code(), "ein_ausgabe");
    let o = drei_monate("null-voll");
    let vor = namen(&o);
    assert_eq!(
        kuerzen(&o, "stelle", NULL_HASH, ms("2099-01-01T00:00:00.000Z"), 0),
        Ok(None)
    );
    assert_eq!(namen(&o), vor);
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn a_due_month_goes_after_one_line_and_the_chain_checks_green() {
    let o = drei_monate("faellig");
    let jetzt = ms("2026-03-03T00:00:00.000Z");
    let r = kuerzen(&o, "stelle", NULL_HASH, jetzt, 30)
        .expect("prune")
        .expect("something went");
    assert_eq!(r.geloescht, ["stelle-2026-01.jsonl"]);
    assert_eq!(
        namen(&o),
        [
            "stelle-2026-02.jsonl",
            "stelle-2026-03.jsonl",
            "stelle.anker.jsonl"
        ]
    );
    // two lines of February, two of March and the line of the pruning
    assert_eq!(gruen(&o), 5);
    let p = pruefe_quelle(&o, "stelle", NULL_HASH, Some(&r.letzte)).expect("check");
    assert!(p.ok(), "the line of the pruning is the last line");
    let maerz = fs::read_to_string(o.join("stelle-2026-03.jsonl")).expect("read");
    let letzte: Value = serde_json::from_str(maerz.lines().last().expect("line")).expect("json");
    assert_eq!(letzte["aktionsname"], ART);
    assert_eq!(letzte["bis_monat"], "2026-01");
    assert_eq!(letzte["anzahl"], 1);
    assert_eq!(letzte["frist_tage"], 30);
    assert_eq!(letzte["ergebnis"], "geloescht");
    // the writer goes on after the pruning
    zeile(&o, "2026-03-25T10:00:00.000Z");
    zeile(&o, "2026-04-02T10:00:00.000Z");
    assert_eq!(gruen(&o), 7);
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn a_second_pruning_may_delete_the_month_of_the_first_line() {
    let o = drei_monate("zweimal");
    kuerzen(&o, "stelle", NULL_HASH, ms("2026-03-10T00:00:00.000Z"), 30)
        .expect("prune")
        .expect("january");
    zeile(&o, "2026-04-02T10:00:00.000Z");
    zeile(&o, "2026-05-01T00:00:00.000Z");
    // on 2026-05-01 February (due 2026-03-31) and March (due 2026-05-01) are due; April is not
    let r = kuerzen(&o, "stelle", NULL_HASH, ms("2026-05-01T00:00:00.000Z"), 30)
        .expect("prune")
        .expect("two months");
    assert_eq!(
        r.geloescht,
        ["stelle-2026-02.jsonl", "stelle-2026-03.jsonl"]
    );
    assert_eq!(
        namen(&o),
        [
            "stelle-2026-04.jsonl",
            "stelle-2026-05.jsonl",
            "stelle.anker.jsonl"
        ]
    );
    // April, May and the line of the pruning
    assert_eq!(gruen(&o), 3);
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn a_month_deleted_without_a_line_of_a_pruning_is_a_break() {
    let o = drei_monate("fremd");
    fs::remove_file(o.join("stelle-2026-01.jsonl")).expect("remove");
    assert_eq!(grund(&o), "anker_ohne_datei");
    // a pruning refuses to work on a broken chain and deletes nothing
    let vor = namen(&o);
    let f =
        kuerzen(&o, "stelle", NULL_HASH, ms("2026-12-01T00:00:00.000Z"), 1).expect_err("broken");
    assert_eq!(f.code(), "kette_bruch:anker_ohne_datei");
    assert_eq!(namen(&o), vor);
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn a_line_of_a_pruning_covers_only_its_months() {
    let o = drei_monate("weiter");
    kuerzen(&o, "stelle", NULL_HASH, ms("2026-03-10T00:00:00.000Z"), 30)
        .expect("prune")
        .expect("january");
    zeile(&o, "2026-04-02T10:00:00.000Z");
    gruen(&o);
    // somebody deletes February as well: the line names January only
    fs::remove_file(o.join("stelle-2026-02.jsonl")).expect("remove");
    assert_eq!(grund(&o), "anker_ohne_datei");
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn a_changed_line_in_a_due_month_stops_the_pruning() {
    let o = drei_monate("bruch");
    let pfad = o.join("stelle-2026-01.jsonl");
    let text = fs::read_to_string(&pfad).expect("read");
    fs::write(&pfad, text.replace("gewaehrt", "verwehrt")).expect("write");
    let f =
        kuerzen(&o, "stelle", NULL_HASH, ms("2026-12-01T00:00:00.000Z"), 1).expect_err("broken");
    assert!(f.code().starts_with("kette_bruch:"), "{}", f.code());
    assert!(pfad.exists(), "the evidence of the break stays");
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn the_last_file_stays_and_an_empty_closed_file_goes() {
    let o = drei_monate("ohne-anker");
    // the last file stays, so nothing is due when it is the only one
    let einzeln = wegwerf("einzeln");
    zeile(&einzeln, "2026-01-05T10:00:00.000Z");
    assert_eq!(
        kuerzen(
            &einzeln,
            "stelle",
            NULL_HASH,
            ms("2030-01-01T00:00:00.000Z"),
            1
        ),
        Ok(None)
    );
    assert_eq!(gruen(&einzeln), 1);
    let _ = fs::remove_dir_all(&einzeln);
    // an empty closed month file has no anchor and goes as well
    fs::write(o.join("stelle-2025-12.jsonl"), "").expect("empty");
    let r = kuerzen(&o, "stelle", NULL_HASH, ms("2026-03-03T00:00:00.000Z"), 30)
        .expect("prune")
        .expect("two files");
    assert_eq!(
        r.geloescht,
        ["stelle-2025-12.jsonl", "stelle-2026-01.jsonl"]
    );
    assert_eq!(gruen(&o), 5);
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn wrong_inputs_are_refused_before_any_file() {
    let o = wegwerf("eingaben");
    let jetzt = ms("2026-03-03T00:00:00.000Z");
    let code = |r: Result<_, Fehler>| r.expect_err("refused").code();
    assert_eq!(
        code(kuerzen(&o, "fremd", NULL_HASH, jetzt, 1)),
        "feld_ungueltig:quelle"
    );
    assert_eq!(
        code(kuerzen(&o, "stelle", "abc", jetzt, 1)),
        "feld_ungueltig:vorher"
    );
    assert_eq!(
        code(kuerzen(&o, "stelle", NULL_HASH, jetzt, -1)),
        "feld_ungueltig:frist_tage"
    );
    assert_eq!(
        code(kuerzen(&o, "stelle", NULL_HASH, jetzt, FRIST_MAX + 1)),
        "feld_ungueltig:frist_tage"
    );
    assert_eq!(
        code(kuerzen(&o, "stelle", NULL_HASH, -1, 1)),
        "zeit_ungueltig"
    );
    assert_eq!(namen(&o), Vec::<String>::new(), "no file is made");
    assert_eq!(
        kuerzen(&o, "stelle", NULL_HASH, jetzt, FRIST_MAX),
        Ok(None),
        "the largest retention is valid"
    );
    let _ = fs::remove_dir_all(&o);
}

fn form() -> Map<String, Value> {
    let Value::Object(m) = json!({
        "aktionsname": ART, "anzahl": 1, "bis_monat": "2026-01", "ergebnis": "geloescht", "fassung": 2,
        "frist_tage": 30, "vorher": NULL_HASH, "zeit": "2026-03-03T00:00:00.000Z"
    }) else {
        unreachable!("an object")
    };
    m
}

#[test]
fn the_line_of_a_pruning_has_exactly_its_closed_form() {
    assert!(gekuerzt_form(&form()));
    for (feld, wert) in [
        ("ergebnis", json!("geaendert")),
        ("bis_monat", json!("2026-13")),
        ("bis_monat", json!("2026-1")),
        ("anzahl", json!(0)),
        ("anzahl", json!(96_361)),
        ("anzahl", json!("1")),
        ("frist_tage", json!(0)),
        ("frist_tage", json!(36_501)),
        ("frist_tage", json!(1.5)),
        ("person", json!("ps_0123456789abcdef0123456789abcdef")),
    ] {
        let mut m = form();
        m.insert(feld.to_owned(), wert.clone());
        assert!(!gekuerzt_form(&m), "{feld}: {wert}");
    }
    let mut m = form();
    m.remove("frist_tage");
    assert!(!gekuerzt_form(&m));
    let mut m = form();
    m.insert("anzahl".to_owned(), json!(96_360));
    m.insert("frist_tage".to_owned(), json!(36_500));
    assert!(gekuerzt_form(&m));
}

#[test]
fn a_closed_month_without_its_anchor_ends_the_list() {
    // the check before a pruning finds such a month first (`anker_fehlt`); the list stops at it all the same
    let o = wegwerf("liste");
    for n in [
        "stelle-2026-01.jsonl",
        "stelle-2026-02.jsonl",
        "stelle-2026-03.jsonl",
    ] {
        fs::write(o.join(n), "x\n").expect("write");
    }
    let namen: Vec<String> = [
        "stelle-2026-01.jsonl",
        "stelle-2026-02.jsonl",
        "stelle-2026-03.jsonl",
    ]
    .map(String::from)
    .to_vec();
    let lage = Lage {
        ordner: &o,
        quelle: "stelle",
        vorher: NULL_HASH,
        jetzt_ms: ms("2026-12-01T00:00:00.000Z"),
        frist_tage: 1,
    };
    let mit = |anker: &[&str]| {
        let anker: Vec<String> = anker.iter().map(|a| (*a).to_owned()).collect();
        faellig(&Vorgabe, &lage, &namen, &anker).expect("list")
    };
    assert_eq!(
        mit(&["stelle-2026-01.jsonl", "stelle-2026-02.jsonl"]),
        ["stelle-2026-01.jsonl", "stelle-2026-02.jsonl"]
    );
    assert_eq!(mit(&["stelle-2026-02.jsonl"]), Vec::<String>::new());
    assert_eq!(mit(&["stelle-2026-01.jsonl"]), ["stelle-2026-01.jsonl"]);
    let _ = fs::remove_dir_all(&o);
}

#[test]
fn a_clock_set_forward_deletes_no_sooner_than_the_last_line() {
    let o = drei_monate("uhr");
    let vor = namen(&o);
    // the last line is of 2026-03-20; a clock in 2099 counts from there: January is due on 2026-03-03, February on 2026-03-31
    let r = kuerzen(&o, "stelle", NULL_HASH, ms("2099-01-01T00:00:00.000Z"), 30)
        .expect("prune")
        .expect("january");
    assert_eq!(r.geloescht, ["stelle-2026-01.jsonl"]);
    assert_eq!(namen(&o), vor[1..]);
    // the line of the pruning has the time of the last line, so it stands in March and not in a file of 2099
    let maerz = fs::read_to_string(o.join("stelle-2026-03.jsonl")).expect("read");
    let letzte: Value = serde_json::from_str(maerz.lines().last().expect("line")).expect("json");
    assert_eq!(letzte["aktionsname"], ART);
    assert_eq!(letzte["zeit"], "2026-03-20T10:00:00.000Z");
    assert_eq!(gruen(&o), 5);
    // with 60 days nothing is due by the chain, whatever the clock says
    let o2 = drei_monate("uhr-60");
    let vor2 = namen(&o2);
    assert_eq!(
        kuerzen(&o2, "stelle", NULL_HASH, ms("2099-01-01T00:00:00.000Z"), 60),
        Ok(None)
    );
    assert_eq!(namen(&o2), vor2);
    let _ = fs::remove_dir_all(&o);
    let _ = fs::remove_dir_all(&o2);
}

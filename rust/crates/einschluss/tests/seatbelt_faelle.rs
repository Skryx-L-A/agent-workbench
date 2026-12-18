//! The cases of the macOS contract against the pure core of the Seatbelt profile (`einschluss::seatbelt`): version 1
//! (`rust/spec/macos-einschluss`, forms `profil` and `profiltext`) and version 2 (`fassung-2`, forms `profil`, `grenze` and
//! `sockpfad`). Everything here is pure, so it runs on every host; nothing starts `sandbox-exec`.

use std::fs;
use std::path::{Path, PathBuf};

use einschluss::Fehler;
use einschluss::seatbelt::{
    MacBeschreibung, MacGit, MacUmgebung, Richtung, Sitzungsports, bauen, bauen_fassung_1, grenze,
    such_socket_pfad, text_pruefen,
};
use einstellungen::json::{self, Wert, feld};

/// The folder of the contract. The path stands alone in the string so that the mutation gate finds the crate that reads
/// it (`../../spec/macos-einschluss`); `fassung-2`, `faelle` and `erwartet` are joined after it.
fn vertrag() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/macos-einschluss")
}

fn read_json(path: &Path) -> Vec<(String, Wert)> {
    let bytes = fs::read(path).expect("case file is readable");
    match json::lesen(&bytes) {
        Ok(Wert::Objekt(felder)) => felder,
        other => panic!("{}: not a JSON object: {other:?}", path.display()),
    }
}

fn text<'a>(felder: &'a [(String, Wert)], name: &str) -> &'a str {
    match feld(felder, name) {
        Some(Wert::Text(t)) => t,
        other => panic!("field {name} is no text: {other:?}"),
    }
}

fn objekt<'a>(felder: &'a [(String, Wert)], name: &str) -> &'a [(String, Wert)] {
    match feld(felder, name) {
        Some(Wert::Objekt(o)) => o,
        other => panic!("field {name} is no object: {other:?}"),
    }
}

fn texte(felder: &[(String, Wert)], name: &str) -> Vec<String> {
    match feld(felder, name) {
        Some(Wert::Liste(l)) => l
            .iter()
            .map(|w| match w {
                Wert::Text(t) => t.clone(),
                other => panic!("{name}: an entry is no text: {other:?}"),
            })
            .collect(),
        other => panic!("field {name} is no list: {other:?}"),
    }
}

fn text_oder_null(felder: &[(String, Wert)], name: &str) -> Option<String> {
    match feld(felder, name) {
        Some(Wert::Text(t)) => Some(t.clone()),
        Some(Wert::Null) | None => None,
        other => panic!("field {name} is neither text nor null: {other:?}"),
    }
}

/// A port of the cases. A value the type cannot hold (sign, fraction, `true`) becomes 0, which the build refuses as a
/// port out of range, as the reference does.
fn port(w: Option<&Wert>) -> Option<u32> {
    match w {
        None => None,
        Some(Wert::Ganzzahl(z)) => Some(z.parse().unwrap_or(0)),
        Some(_) => Some(0),
    }
}

/// The description of a case of the form `profil` (field `eingabe`).
fn beschreibung(e: &[(String, Wert)]) -> MacBeschreibung {
    let sp = objekt(e, "sitzungsports");
    let u = objekt(e, "umgebung");
    let git = match feld(e, "git") {
        None | Some(Wert::Null) => None,
        Some(Wert::Objekt(g)) => Some(MacGit {
            repo: text(g, "repo").to_owned(),
            objekte: text_oder_null(g, "objekte"),
            hookordner: text(g, "hookordner").to_owned(),
            ausgabe: text_oder_null(g, "ausgabe"),
        }),
        Some(other) => panic!("field git is no object: {other:?}"),
    };
    MacBeschreibung {
        harness: text(e, "harness").to_owned(),
        arbeitsordner: text(e, "arbeitsordner").to_owned(),
        programmordner: texte(e, "programmordner"),
        sitzungsheim: text(e, "zustand").to_owned(),
        heim: text(e, "heim").to_owned(),
        such_socket: text(e, "such_socket").to_owned(),
        merkmal: text(e, "merkmal").to_owned(),
        sitzungsports: Sitzungsports {
            modellweg: port(feld(sp, "modellweg")),
            ausgang: port(feld(sp, "ausgang")),
        },
        umgebung: MacUmgebung {
            home: text(u, "home").to_owned(),
            path: text(u, "path").to_owned(),
            term: text(u, "term").to_owned(),
            lang: text(u, "lang").to_owned(),
            tmpdir: text(u, "tmpdir").to_owned(),
        },
        geschuetzt: texte(e, "geschuetzt"),
        argv: texte(e, "argv"),
        git,
    }
}

/// The name of the refusal as the cases write it.
fn fehlername(f: &Fehler) -> &'static str {
    match f {
        Fehler::BeschreibungUngueltig(_) => "BeschreibungUngueltig",
        Fehler::Verboten(_) => "Verboten",
        Fehler::Ueberlappt(_) => "Ueberlappt",
        _ => "anderer Fehler",
    }
}

/// One case: its name, its fields and the fields of its expectation.
type Fall = (String, Vec<(String, Wert)>, Vec<(String, Wert)>);

/// The pairs of case and expectation in a folder of cases, sorted by name.
fn faelle(ordner: &Path) -> Vec<Fall> {
    let mut namen: Vec<PathBuf> = fs::read_dir(ordner.join("faelle"))
        .expect("case folder exists")
        .map(|e| e.expect("entry is readable").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    namen
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .expect("file name")
                .to_string_lossy()
                .into_owned();
            let erw = read_json(&ordner.join("erwartet").join(&name));
            (name, read_json(&p), erw)
        })
        .collect()
}

fn bool_feld(felder: &[(String, Wert)], name: &str) -> Option<bool> {
    match feld(felder, name) {
        Some(Wert::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// One case of the form `profil` against a build; pushes every deviation.
fn profil_fall(
    name: &str,
    fall: &[(String, Wert)],
    erw: &[(String, Wert)],
    bau: fn(&MacBeschreibung) -> Result<einschluss::seatbelt::Seatbelt, Fehler>,
    fehl: &mut Vec<String>,
) {
    let b = beschreibung(objekt(fall, "eingabe"));
    match (bau(&b), bool_feld(erw, "gueltig")) {
        (Ok(p), Some(true)) => {
            if !text_pruefen(p.text(), &b.heim) {
                fehl.push(format!("{name}: the second check refuses the built text"));
            }
            for s in texte(erw, "enthaelt") {
                if !p.text().contains(&s) {
                    fehl.push(format!("{name}: missing {s:?}"));
                }
            }
            for s in texte(erw, "enthaelt_nicht") {
                if p.text().contains(&s) {
                    fehl.push(format!("{name}: holds {s:?}"));
                }
            }
        }
        (Err(f), Some(true)) => fehl.push(format!("{name}: refused with {f}, expected valid")),
        (Ok(_), _) => fehl.push(format!("{name}: built, expected {}", text(erw, "fehler"))),
        (Err(f), _) => {
            if fehlername(&f) != text(erw, "fehler") {
                fehl.push(format!(
                    "{name}: {} ({f}), expected {}",
                    fehlername(&f),
                    text(erw, "fehler")
                ));
            }
        }
    }
}

#[test]
#[allow(clippy::print_stderr)]
fn every_case_of_version_1_of_the_forms_profil_and_profiltext_holds() {
    let mut fehl = Vec::new();
    let (mut profil, mut profiltext) = (0, 0);
    for (name, fall, erw) in faelle(&vertrag()) {
        match text(&fall, "form") {
            "profil" => {
                profil += 1;
                profil_fall(&name, &fall, &erw, bauen_fassung_1, &mut fehl);
            }
            "profiltext" => {
                profiltext += 1;
                // the build, then an addition before the three last lines; the second check must refuse it (or take it
                // when "gueltig" is true)
                let b = beschreibung(objekt(&fall, "eingabe"));
                let gebaut =
                    bauen_fassung_1(&b).expect("the description of a case profiltext is valid");
                let mut zeilen: Vec<&str> = gebaut.text().lines().collect();
                let n = zeilen.len();
                zeilen.insert(n - 3, text(&fall, "einfuegen"));
                let neu = format!("{}\n", zeilen.join("\n"));
                let soll = bool_feld(&erw, "gueltig").expect("gueltig");
                if text_pruefen(&neu, &b.heim) != soll {
                    fehl.push(format!("{name}: second check, expected gueltig={soll}"));
                }
            }
            _ => {}
        }
    }
    eprintln!("macOS version 1: {profil} cases profil, {profiltext} cases profiltext");
    assert!(
        fehl.is_empty(),
        "{} failed:\n{}",
        fehl.len(),
        fehl.join("\n")
    );
    assert!(profil > 0 && profiltext > 0, "no case found");
}

#[test]
#[allow(clippy::print_stderr)]
fn every_case_of_version_2_of_the_forms_profil_grenze_and_sockpfad_holds() {
    let mut fehl = Vec::new();
    let (mut profil, mut grenzen, mut sock) = (0, 0, 0);
    for (name, fall, erw) in faelle(&vertrag().join("fassung-2")) {
        match text(&fall, "form") {
            "profil" => {
                profil += 1;
                profil_fall(&name, &fall, &erw, bauen, &mut fehl);
            }
            "grenze" => {
                grenzen += 1;
                let richtung = match text(&fall, "richtung") {
                    "freigabe" => Richtung::Freigabe,
                    "sperre" => Richtung::Sperre,
                    r => panic!("{name}: direction {r}"),
                };
                let ist = grenze(richtung, text(&fall, "oben"), text(&fall, "pfad"));
                let gut = match (feld(&erw, "ergebnis"), ist) {
                    (Some(Wert::Bool(soll)), Ok(b)) => *soll == b,
                    (Some(Wert::Text(t)), Err(_)) => t == "unaufgeloest",
                    _ => false,
                };
                if !gut {
                    fehl.push(format!("{name}: {ist:?}"));
                }
            }
            "sockpfad" => {
                sock += 1;
                match such_socket_pfad(text(&fall, "temp"), text(&fall, "sitzung")) {
                    Ok(p) => {
                        let laenge = match feld(&erw, "laenge") {
                            Some(Wert::Ganzzahl(z)) => z.parse::<usize>().ok(),
                            _ => None,
                        };
                        if feld(&erw, "pfad") != Some(&Wert::Text(p.clone()))
                            || laenge != Some(p.len())
                        {
                            fehl.push(format!("{name}: path {p}"));
                        }
                    }
                    Err(f) => {
                        if feld(&erw, "fehler") != Some(&Wert::Text(f.code().to_owned())) {
                            fehl.push(format!("{name}: {}", f.code()));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    eprintln!(
        "macOS version 2: {profil} cases profil, {grenzen} cases grenze, {sock} cases sockpfad"
    );
    assert!(
        fehl.is_empty(),
        "{} failed:\n{}",
        fehl.len(),
        fehl.join("\n")
    );
    assert!(profil > 0 && grenzen > 0 && sock > 0, "no case found");
}

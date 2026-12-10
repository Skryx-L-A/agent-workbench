//! The visible cases of the contract `rust/spec/freigabe-anker`: every case of the kinds `dienst`, `start`,
//! `ausroller`, `client` and `pruefbefehl` runs through the core with a stand-in of the platform, once with the symbolic
//! signatures of section 11.2 and once translated into real Ed25519 and `WebAuthn` signatures. The cases of the kind
//! `aussen` (x1 to x5 and the acceptance with real input) need a human or a VM and stay open here.
#![allow(
    clippy::print_stderr,
    reason = "the runner reports its standing on stderr"
)]

mod gemeinsam;

use anker::codes::{ALLE, Code};
use gemeinsam::{Krypto, abweichungen, faelle, vertrag};
use serde_json::Value;

const ZAHL: usize = 190;

#[test]
fn every_case_with_symbolic_signatures() {
    let (zahl, falsch) = abweichungen(Krypto::Symbolisch);
    assert!(
        falsch.is_empty(),
        "{} cases differ:\n{}",
        falsch.len(),
        falsch.join("\n")
    );
    assert_eq!(zahl, ZAHL);
}

#[test]
fn every_case_with_real_signatures() {
    let (zahl, falsch) = abweichungen(Krypto::Echt);
    assert!(
        falsch.is_empty(),
        "{} cases differ:\n{}",
        falsch.len(),
        falsch.join("\n")
    );
    assert_eq!(zahl, ZAHL);
}

/// `gebaut` stays false until the acceptance with real input (decision on W3); the runner says so and names the cases
/// that stay open.
#[test]
fn built_stays_false_and_outside_cases_are_named() {
    let mut aussen = Vec::new();
    let mut je = std::collections::BTreeMap::<String, usize>::new();
    for (name, f, _) in faelle() {
        assert_eq!(
            f["gebaut"],
            Value::Bool(false),
            "{name}: gebaut must stay false before the acceptance W3"
        );
        let p = f["programm"].as_str().expect("program").to_owned();
        if p == "aussen" {
            aussen.push(name);
        }
        *je.entry(p).or_default() += 1;
    }
    assert_eq!(aussen.len(), 10);
    eprintln!(
        "Laeufer: {je:?}; gebaut false in every case; offen (aussen): {}",
        aussen.join(", ")
    );
}

/// Every code of the table of section 10, with program, exit and reason, is the one of [`Code`].
#[test]
fn codes_as_in_section_10() {
    let readme = std::fs::read_to_string(vertrag().join("README.md")).expect("readme");
    let teil = readme
        .split("## 10. Codes")
        .nth(1)
        .and_then(|t| t.split("\n## ").next())
        .expect("section 10");
    let mut gesehen = Vec::new();
    for zeile in teil.lines().filter(|z| z.starts_with("| `anker.")) {
        let spalten: Vec<&str> = zeile.split('|').map(str::trim).collect();
        let name = spalten[1].trim_matches('`');
        let code = Code::aus_text(name).unwrap_or_else(|| panic!("{name} unknown"));
        let exit = match spalten[3] {
            "–" => None,
            e => Some(e.parse::<u8>().expect("exit")),
        };
        assert_eq!(code.exit(), exit, "{name}");
        assert_eq!(code.grund(), spalten[4].trim_matches('`'), "{name}");
        gesehen.push(code);
    }
    // anker.intern has no row: exit 70, reason "interner Fehler"
    assert!(teil.contains("`anker.intern` (Exit 70, „interner Fehler“)"));
    assert_eq!(Code::Intern.exit(), Some(70));
    assert_eq!(Code::Intern.grund(), "interner Fehler");
    gesehen.push(Code::Intern);
    assert_eq!(gesehen, ALLE.to_vec());
}

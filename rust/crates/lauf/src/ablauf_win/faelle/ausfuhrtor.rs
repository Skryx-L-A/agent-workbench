//! The key `ausfuhrtor` under Windows: the start ends with 69 `lauf.ausfuhrtor_windows` right after the own configuration is read,
//! before step 4 and before any process, profile, right or folder (contract windows-einschluss, addendum "Eigener Git-Ordner des
//! Agenten", "Stand des Baus"). Without the key the order is the one of every other case of this crate.

use super::{
    Attrappe, GESPRAECHE, KONFIG, START, Spur, copilot, ebene_spur, konfig_spur, konfig_text,
    opencode, os, pi, sockel,
};
use crate::ablauf_win::uebergabe::Ende;
use crate::fehler::Fehler;

/// The own configuration of the test with the key `ausfuhrtor` and the hook folder `hook` (JSON text, as written).
fn konfig_mit_tor(hook: &str) -> String {
    let text = konfig_text();
    let kopf = text.strip_suffix('}').expect("an object");
    format!(r#"{kopf},"ausfuhrtor":{{"hookordner":"{hook}"}}}}"#)
}

/// A stand-in whose start would reach the starter (the grants succeed) and whose own configuration is `konfig`.
fn mit_konfig(start: &[u8], konfig: &str) -> Attrappe {
    let mut s = Attrappe::bis_zum_starter(start);
    s.verwaltet
        .insert(KONFIG.to_owned(), Ok(Some(konfig.as_bytes().to_vec())));
    s
}

fn leer(spur: &Spur) -> bool {
    spur.borrow().is_empty()
}

/// With the key, in every form the reader takes, the start ends with 69 `lauf.ausfuhrtor_windows` for every harness. The stand-in
/// records that it saw only the start file, the level and the own configuration: no settings file, no company default, no
/// clock, no working folder, no mark, no state folder, no profile, no pipe, no grant, no helper, no starter, no conversation.
#[test]
fn with_the_key_the_start_ends_in_step_3_with_69_before_anything_is_made() {
    for hook in [r"C:\\G\\hooks", "hooks"] {
        for start in [opencode(), pi(), copilot()] {
            let s = mit_konfig(&start, &konfig_mit_tor(hook));
            let f = super::lauf(&s, &os(&[START]), ["PATH"]);
            assert_eq!(f, Fehler::AusfuhrtorWindows, "{hook}");
            assert_eq!(
                (f.exitcode(), f.code(), f.zeile()),
                (
                    69,
                    "lauf.ausfuhrtor_windows",
                    "lauf.ausfuhrtor_windows: Ausfuhrtor unter Windows noch nicht gebaut\n"
                        .to_owned()
                )
            );
            assert_eq!(
                s.spur(),
                [format!("oeffnen {START}"), ebene_spur(), konfig_spur()],
                "{hook}"
            );
            assert!(leer(&s.firma), "no company default");
            assert!(leer(&s.steuer), "no pipe, no profile");
            assert!(leer(&s.sitzung), "no grant, no helper, no starter");
            assert!(leer(&s.dateien), "no entry of the session");
            assert!(leer(&s.griffe), "no program opened");
            assert!(leer(&s.pruefungen), "no check of a program");
            assert!(leer(&s.abgleich), "no hold file");
            assert!(s.ordner_zu(), "the folder of the person is closed again");
            assert!(!s.zustand.0.exists(), "no state folder of the marks");
            assert_eq!(s.gespraeche.eintrag(GESPRAECHE), None);
            assert!(s.gespraeche.spur().is_empty(), "no conversation looked at");
        }
    }
}

/// With a connection the one line of the fault goes to the service, as for every fault of step 3, and nothing else follows it.
#[test]
fn with_the_key_and_a_report_exactly_one_line_goes_to_the_service() {
    let s = mit_konfig(&opencode(), &konfig_mit_tor(r"C:\\G\\hooks"));
    let f = super::lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::AusfuhrtorWindows);
    assert_eq!(
        s.spur(),
        [
            format!("verbinden {}", sockel()),
            format!("oeffnen {START}"),
            ebene_spur(),
            konfig_spur(),
            "zeile 69 lauf.ausfuhrtor_windows\n".to_owned(),
        ]
    );
}

/// Without the key the start runs as before: through the places, the grants and the helpers to the starter, whose exit code is
/// the end. The counter-case of the refusal: the same stand-in with the same start, only the key missing.
#[test]
fn without_the_key_the_start_runs_to_the_starter_as_before() {
    for start in [opencode(), pi()] {
        let s = Attrappe::bis_zum_starter(&start);
        assert_eq!(
            super::super::lauf(&s, &os(&[START]), ["PATH"]),
            Ende::Agent(0)
        );
        assert!(!leer(&s.steuer), "the pipe and the profile of step 6c");
        assert!(!leer(&s.sitzung), "the grants, the helpers and the starter");
        assert!(
            s.spur().contains(&"marke".to_owned()),
            "the mark of step 5b"
        );
        assert!(s.zustand.0.exists(), "the state folder of the marks");
        assert!(
            !s.firma.borrow().is_empty(),
            "the company default of step 4b"
        );
    }
}

/// The decision itself, without a system: the key makes the refusal, its absence does not. The form is the one of the reader
/// ([`crate::konfig_form::lesen_text_windows`]); a form it refuses is `lauf.konfig_kaputt` before this decision.
#[test]
fn the_refusal_follows_the_key_of_the_configuration_alone() {
    let ohne = crate::konfig_form::lesen_text_windows(konfig_text().as_bytes()).expect("valid");
    assert_eq!(super::super::ausfuhrtor_absagen(&ohne, false), Ok(()));
    for hook in [r"C:\\G\\hooks", "hooks"] {
        let mit =
            crate::konfig_form::lesen_text_windows(konfig_mit_tor(hook).as_bytes()).expect("valid");
        assert!(mit.ausfuhrtor.is_some());
        assert_eq!(
            super::super::ausfuhrtor_absagen(&mit, false),
            Err(Fehler::AusfuhrtorWindows)
        );
        // the switch alone lifts it
        assert_eq!(super::super::ausfuhrtor_absagen(&mit, true), Ok(()));
    }
    // a form the reader refuses is no key of the gate: the configuration is broken (78), the decision is not reached
    let kaputt = konfig_mit_tor("hooks").replace(r#""hookordner":"hooks""#, r#""hookordner":1"#);
    assert!(crate::konfig_form::lesen_text_windows(kaputt.as_bytes()).is_none());
    let s = mit_konfig(&opencode(), &kaputt);
    let f = super::lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!((f.exitcode(), f.code()), (78, "lauf.konfig_kaputt"));
}

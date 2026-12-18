//! The fixed version of copilot 1.0.117 under Windows (decision of the orchestrator, 16.12.2026), built as the one of
//! `opencode`: step 8 opens the program of the configuration once and wants the fixed sum of exactly that handle
//! (`COPILOT_WINDOWS_SHA256_FEST`, computed from the package of the pilot version, 16.12.2026; the start in the VM is not
//! measured yet). Another program, or no sum, does not start (fail closed, 69 `lauf.harness_fehlt`); in the tests the sum of the
//! stand-in stands in its place.

use std::path::Path;

use super::super::sitzung::{copilot_fassung_gegen, copilot_fassung_pruefen};
use super::super::uebergabe::{
    COPILOT_ATTRAPPEN_SUMME, COPILOT_WINDOWS_SHA256, COPILOT_WINDOWS_SHA256_FEST,
};
use super::{
    Attrappe, COPILOT_PROGRAMM, Ende, Fall, MODELLWEG, RANGKERN, SITZUNGSORDNER, START, copilot,
    lauf, mit_copilot, os, raeumen_ruf, sockel,
};
use crate::fehler::Fehler;

/// Step 8 opens the program of copilot once and wants [`COPILOT_WINDOWS_SHA256`] of exactly that handle. With another sum, or
/// when the program cannot be opened as a regular file within the limit (no sum), the start ends with 69 `lauf.harness_fehlt`
/// (`schritt=8.harness`, the code `opencode` gets in the same case) before the starter and before the copy of the CA; the exit
/// and the core end. Counter probe: the program of the sum starts, opened exactly once.
#[test]
fn copilot_starts_only_with_the_program_of_its_fixed_sum_under_windows() {
    let faelle: [Fall<'_>; 2] = [
        ("summe anders", &|s| {
            s.summen.insert(
                COPILOT_PROGRAMM.to_owned(),
                crate::gate::PI_HUELLE_SHA256.to_owned(),
            );
        }),
        ("nicht zu oeffnen", &|s| {
            s.summen.remove(COPILOT_PROGRAMM);
        }),
    ];
    for (name, anpassen) in faelle {
        let mut s = Attrappe::bis_zum_starter(&copilot());
        mit_copilot(&mut s);
        anpassen(&mut s);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::HarnessFehlt, "{name}");
        assert_eq!(
            (f.exitcode(), f.zeile()),
            (
                69,
                "lauf.harness_fehlt: Harness nicht startbar (schritt=8.harness)\n".to_owned()
            ),
            "{name}"
        );
        let sitzung = s.sitzung();
        // the files of the exit (7b) stand in its own folder; the copy of the CA for the harness would stand elsewhere
        let eigene = format!(r"datei {SITZUNGSORDNER}\");
        assert!(
            !sitzung.iter().any(|z| z.starts_with("starter ")
                || (z.starts_with("datei ") && !z.starts_with(&eigene))),
            "{name}: {sitzung:?}"
        );
        let mut ende = vec![format!("{MODELLWEG} zu")];
        ende.extend(raeumen_ruf());
        ende.push(format!("{RANGKERN} zu"));
        assert_eq!(
            sitzung[sitzung.len() - ende.len()..],
            ende,
            "{name}: {sitzung:?}"
        );
        assert!(
            !s.dateien().iter().any(|z| z.starts_with("sitzungsordner ")),
            "{name}"
        );
        assert_eq!(
            s.griffe.borrow().clone(),
            [format!("griff {COPILOT_PROGRAMM}")],
            "{name}"
        );
        assert_eq!(
            s.spur().last().map(String::as_str),
            Some("zeile 69 lauf.harness_fehlt\n"),
            "{name}"
        );
    }
    let mut s = Attrappe::bis_zum_starter(&copilot());
    mit_copilot(&mut s);
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    assert_eq!(
        s.griffe.borrow().clone(),
        [format!("griff {COPILOT_PROGRAMM}")]
    );
}

/// Without an entered sum copilot does not start under Windows (fail closed, 69 `lauf.harness_fehlt`): the check against `None`
/// fails and does not even open the program. Counter probe: the same program passes against its own sum. Every other harness:
/// no check, no open.
#[test]
fn copilot_without_an_entered_sum_does_not_start() {
    let pfad = Path::new(COPILOT_PROGRAMM);
    let s = Attrappe::neu(b"{}");
    assert_eq!(
        copilot_fassung_gegen(&s, "copilot", pfad, None).map(|g| g.is_some()),
        Err(Fehler::HarnessFehlt)
    );
    assert_eq!(s.griffe.borrow().len(), 0);
    assert_eq!(
        copilot_fassung_gegen(&s, "copilot", pfad, Some(COPILOT_ATTRAPPEN_SUMME))
            .map(|g| g.is_some()),
        Ok(true)
    );
    assert_eq!(s.griffe.borrow().len(), 1);
    for harness in ["opencode", "pi", "claude"] {
        let s = Attrappe::neu(b"{}");
        assert_eq!(
            copilot_fassung_gegen(&s, harness, pfad, None).map(|g| g.is_some()),
            Ok(false),
            "{harness}"
        );
        assert_eq!(
            copilot_fassung_pruefen(&s, harness, pfad).map(|g| g.is_some()),
            Ok(false),
            "{harness}"
        );
        assert_eq!(s.griffe.borrow().len(), 0, "{harness}");
    }
}

/// The fixed value of the sum is no sum yet (`None`, fail closed) or a lower-case sha256 of 64 hex characters; the stand-in
/// never passes against it, and its own sum does. In the tests [`COPILOT_WINDOWS_SHA256`] is the sum of the stand-in, so the
/// starts of copilot of the tests run through the check.
#[test]
fn the_fixed_sum_of_copilot_is_empty_or_a_sha256_and_the_stand_in_never_passes() {
    assert_eq!(COPILOT_WINDOWS_SHA256, Some(COPILOT_ATTRAPPEN_SUMME));
    assert_eq!(
        COPILOT_WINDOWS_SHA256_FEST,
        Some("2cb31175c781ab41a46ae6916c7332d9f05dca3fe298aaa29c8b71b7e11b9734")
    );
    assert_ne!(COPILOT_WINDOWS_SHA256_FEST, Some(COPILOT_ATTRAPPEN_SUMME));
    assert!(
        COPILOT_WINDOWS_SHA256_FEST.is_none_or(|s| {
            s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        }),
        "{COPILOT_WINDOWS_SHA256_FEST:?}"
    );
    assert_eq!(COPILOT_ATTRAPPEN_SUMME.len(), 64);
    let pfad = Path::new(COPILOT_PROGRAMM);
    let s = Attrappe::neu(b"{}");
    assert_eq!(
        copilot_fassung_gegen(&s, "copilot", pfad, COPILOT_WINDOWS_SHA256_FEST)
            .map(|g| g.is_some()),
        Err(Fehler::HarnessFehlt)
    );
    if let Some(fest) = COPILOT_WINDOWS_SHA256_FEST {
        let mut s = Attrappe::neu(b"{}");
        s.summen
            .insert(COPILOT_PROGRAMM.to_owned(), fest.to_owned());
        assert_eq!(
            copilot_fassung_gegen(&s, "copilot", pfad, Some(fest)).map(|g| g.is_some()),
            Ok(true)
        );
    }
}

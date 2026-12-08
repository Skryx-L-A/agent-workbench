//! The ticket of a run: its form from the bytes, the check of the form, and the variables of the check part and of each
//! harness.

use super::{
    LAENGE, MODELLWEG_VARIABLE, ZUFALL_BYTES, aus_zufall, form, harness_umgebung,
    modellweg_umgebung,
};

/// The ticket of the bytes 0 to 31 (Base64url of Python's `base64.urlsafe_b64encode`, without padding).
const FOLGE: &str = "wbs_AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";

fn folge() -> [u8; ZUFALL_BYTES] {
    std::array::from_fn(|i| u8::try_from(i).expect("below 32"))
}

#[test]
fn the_ticket_is_the_prefix_and_base64url_of_the_bytes() {
    assert_eq!(aus_zufall(&folge()), FOLGE);
    assert_eq!(
        aus_zufall(&[0; ZUFALL_BYTES]),
        format!("wbs_{}", "A".repeat(43))
    );
    assert_eq!(
        aus_zufall(&[0xff; ZUFALL_BYTES]),
        format!("wbs_{}8", "_".repeat(42))
    );
    // the sign 62 of the alphabet, `-`: the bytes fb ef be are four groups of 111110 (the sign 63, `_`, comes from 0xff above)
    let mut b = [0; ZUFALL_BYTES];
    b[..3].copy_from_slice(&[0xfb, 0xef, 0xbe]);
    assert!(aus_zufall(&b).starts_with("wbs_----"));
}

#[test]
fn every_ticket_of_bytes_has_the_form_and_the_length() {
    for b in [[0; ZUFALL_BYTES], [0xff; ZUFALL_BYTES], folge()] {
        let s = aus_zufall(&b);
        assert_eq!(s.len(), LAENGE);
        assert_eq!(LAENGE, 47);
        assert!(form(&s), "{s}");
    }
}

#[test]
fn different_bytes_give_different_tickets() {
    // every bit of the 32 bytes reaches the ticket: flipping any one of them changes it
    let grund = aus_zufall(&folge());
    let mut gesehen = std::collections::BTreeSet::from([grund.clone()]);
    for i in 0..ZUFALL_BYTES {
        for bit in 0..8 {
            let mut b = folge();
            b[i] ^= 1 << bit;
            let s = aus_zufall(&b);
            assert_ne!(s, grund, "byte {i}, bit {bit}");
            assert!(gesehen.insert(s), "byte {i}, bit {bit}");
        }
    }
    assert_eq!(gesehen.len(), 1 + ZUFALL_BYTES * 8);
}

#[test]
fn the_form_takes_exactly_the_pattern_of_the_contract() {
    assert!(form(FOLGE));
    assert!(form(&format!("wbs_{}", "-_aZ09".repeat(7) + "x")));
    for schlecht in [
        String::new(),
        "wbs_".to_owned(),
        FOLGE[..LAENGE - 1].to_owned(),
        format!("{FOLGE}A"),
        FOLGE.replacen("wbs_", "wbx_", 1),
        FOLGE.replacen("wbs_", "WBS_", 1),
        FOLGE.replacen('A', "+", 1),
        FOLGE.replacen('A', "/", 1),
        FOLGE.replacen('A', "=", 1),
        FOLGE.replacen('A', " ", 1),
        FOLGE.replacen('A', ".", 1),
        format!("wbs_{}ä", "A".repeat(41)),
        format!(" {}", &FOLGE[..LAENGE - 1]),
        format!("xwbs_{}", "A".repeat(42)),
    ] {
        assert!(!form(&schlecht), "{schlecht:?}");
    }
}

#[test]
fn the_check_part_gets_exactly_its_one_variable() {
    assert_eq!(
        modellweg_umgebung(FOLGE),
        Some(vec![(MODELLWEG_VARIABLE.to_owned(), FOLGE.to_owned())])
    );
    assert_eq!(MODELLWEG_VARIABLE, "WB_MODELLWEG_SCHEIN");
    assert_eq!(modellweg_umgebung("wbs_kurz"), None);
    assert_eq!(modellweg_umgebung(""), None);
}

fn paare(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(n, w)| ((*n).to_owned(), (*w).to_owned()))
        .collect()
}

#[test]
fn pi_and_opencode_get_the_ticket_in_both_anthropic_variables_and_the_openai_key() {
    let erwartet = paare(&[
        ("ANTHROPIC_AUTH_TOKEN", FOLGE),
        ("ANTHROPIC_API_KEY", FOLGE),
        ("OPENAI_API_KEY", FOLGE),
    ]);
    for harness in ["pi", "opencode"] {
        for konto in [false, true] {
            assert_eq!(
                harness_umgebung(harness, konto, FOLGE).as_ref(),
                Some(&erwartet),
                "{harness}, {konto}"
            );
        }
    }
}

#[test]
fn copilot_without_an_account_gets_the_ticket_as_the_key_of_its_own_provider() {
    assert_eq!(
        harness_umgebung("copilot", false, FOLGE),
        Some(paare(&[
            ("ANTHROPIC_AUTH_TOKEN", FOLGE),
            ("ANTHROPIC_API_KEY", FOLGE),
            ("COPILOT_PROVIDER_API_KEY", FOLGE),
        ]))
    );
}

#[test]
fn copilot_with_an_account_gets_no_ticket() {
    assert_eq!(harness_umgebung("copilot", true, FOLGE), Some(Vec::new()));
}

#[test]
fn another_harness_or_a_ticket_out_of_form_gets_nothing() {
    for harness in ["claude", "codex", "", "PI"] {
        assert_eq!(harness_umgebung(harness, false, FOLGE), None, "{harness}");
    }
    for harness in ["pi", "opencode", "copilot"] {
        for konto in [false, true] {
            assert_eq!(harness_umgebung(harness, konto, "wbs_kurz"), None);
            assert_eq!(harness_umgebung(harness, konto, &FOLGE[1..]), None);
        }
    }
}

#[test]
fn all_bits_set_give_the_largest_block_without_overflow() {
    // every block of three bytes 0xFF is the sum 0xFFFFFF, four signs 63 (`_`); the last block of two bytes gives `__8`
    let s = aus_zufall(&[0xff; ZUFALL_BYTES]);
    assert_eq!(s, format!("wbs_{}8", "_".repeat(42)));
    assert!(form(&s));
    // one byte 0xFF in each place of a block: the sum never carries into the next field
    for stelle in 0..3 {
        let mut b = [0; ZUFALL_BYTES];
        b[stelle] = 0xff;
        let erwartet = ["_wAA", "AP8A", "AAD_"][stelle];
        assert_eq!(&aus_zufall(&b)[4..8], erwartet, "{stelle}");
    }
}

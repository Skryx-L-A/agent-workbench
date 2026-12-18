//! Cases of the choice inside a stage (contract `modellwahl`, section 12; A29, A87).

use std::cell::Cell;
use std::collections::HashMap;

use crate::stufe::{
    CODE_STUFE_LEER, CODE_STUFE_UNBEKANNT, Preis, Stufe, StufenFehler, stufenname, waehlen,
};

fn stufe(name: &str, paare: &[(&str, &str)]) -> Stufe {
    Stufe {
        name: name.to_owned(),
        eintraege: paare
            .iter()
            .map(|(r, m)| ((*r).to_owned(), (*m).to_owned()))
            .collect(),
    }
}

fn preis(ein: u32, aus: u32) -> Preis {
    Preis { ein, aus }
}

type Preise<'a> = &'a [((&'a str, &'a str), Preis)];

/// The stages and the prices of [`s_und_tiefer`].
type StufenUndPreise = (Vec<Stufe>, [((&'static str, &'static str), Preis); 3]);

fn wahl<'a>(
    name: &str,
    stufen: &'a [Stufe],
    nach_preis: bool,
    preise: Preise<'_>,
    nicht_waehlbar: &[&str],
) -> Result<(&'a str, &'a str), StufenFehler> {
    let karte: HashMap<(&str, &str), Preis> = preise.iter().copied().collect();
    waehlen(
        name,
        stufen,
        nach_preis,
        |r, m| karte.get(&(r, m)).copied(),
        |_, m| !nicht_waehlbar.contains(&m),
    )
}

/// A87: stage S lists M1 (dear) first and M2 (free); the stage below holds M3 (cheaper than both).
fn s_und_tiefer() -> StufenUndPreise {
    (
        vec![
            stufe("s", &[("r", "m1"), ("r", "m2")]),
            stufe("tief", &[("r", "m3")]),
        ],
        [
            (("r", "m1"), preis(30, 150)),
            (("r", "m2"), preis(0, 0)),
            (("r", "m3"), preis(1, 1)),
        ],
    )
}

#[test]
fn a87_default_off_takes_the_first_pair() {
    let (stufen, preise) = s_und_tiefer();
    assert_eq!(wahl("s", &stufen, false, &preise, &[]), Ok(("r", "m1")));
}

#[test]
fn a87_on_takes_the_free_pair_of_the_stage_and_never_the_cheaper_one_below() {
    let (stufen, preise) = s_und_tiefer();
    let aufrufe_m3 = Cell::new(0_u32);
    let r = waehlen(
        "s",
        &stufen,
        true,
        |r, m| {
            if m == "m3" {
                aufrufe_m3.set(aufrufe_m3.get() + 1);
            }
            preise.iter().find(|(k, _)| *k == (r, m)).map(|(_, p)| *p)
        },
        |_, m| {
            if m == "m3" {
                aufrufe_m3.set(aufrufe_m3.get() + 1);
            }
            true
        },
    );
    assert_eq!(r, Ok(("r", "m2")));
    // the counter of A87: the pair below is neither priced nor asked about
    assert_eq!(aufrufe_m3.get(), 0);
}

#[test]
fn a87_off_never_looks_at_the_stage_below() {
    let (stufen, _) = s_und_tiefer();
    let gefragt = Cell::new(0_u32);
    let r = waehlen(
        "s",
        &stufen,
        false,
        |_, _| None,
        |_, m| {
            if m == "m3" {
                gefragt.set(gefragt.get() + 1);
            }
            true
        },
    );
    assert_eq!(r, Ok(("r", "m1")));
    assert_eq!(gefragt.get(), 0);
}

#[test]
fn an_unknown_stage_is_an_error() {
    let (stufen, preise) = s_und_tiefer();
    for nach_preis in [false, true] {
        for name in ["", "S", "s ", "stufe:s", "x"] {
            assert_eq!(
                wahl(name, &stufen, nach_preis, &preise, &[]),
                Err(StufenFehler::Unbekannt),
                "{name:?}"
            );
        }
    }
    assert_eq!(wahl("s", &[], true, &[], &[]), Err(StufenFehler::Unbekannt));
}

#[test]
fn an_empty_stage_does_not_fall_to_the_stage_below() {
    let (stufen, preise) = s_und_tiefer();
    for nach_preis in [false, true] {
        // every pair of S is not waehlbar; M3 below is waehlbar and cheap
        assert_eq!(
            wahl("s", &stufen, nach_preis, &preise, &["m1", "m2"]),
            Err(StufenFehler::Leer)
        );
        // a stage without entries (the form never lets one set, but the function must not fall either)
        let leer = [stufe("s", &[]), stufe("tief", &[("r", "m3")])];
        assert_eq!(
            wahl("s", &leer, nach_preis, &preise, &[]),
            Err(StufenFehler::Leer)
        );
    }
}

#[test]
fn a_pair_that_is_not_waehlbar_is_skipped_by_both_modes() {
    let (stufen, preise) = s_und_tiefer();
    assert_eq!(wahl("s", &stufen, false, &preise, &["m1"]), Ok(("r", "m2")));
    assert_eq!(wahl("s", &stufen, true, &preise, &["m2"]), Ok(("r", "m1")));
}

#[test]
fn the_smallest_sum_wins_when_none_is_free() {
    let stufen = [stufe("s", &[("r", "a"), ("r", "b"), ("r", "c")])];
    let preise = [
        (("r", "a"), preis(10, 10)),
        (("r", "b"), preis(1, 18)),
        (("r", "c"), preis(30, 0)),
    ];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "b")));
    // the sum counts both prices: output alone or input alone decides nothing
    let preise = [
        (("r", "a"), preis(0, 100)),
        (("r", "b"), preis(100, 0)),
        (("r", "c"), preis(50, 49)),
    ];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "c")));
}

#[test]
fn a_tie_goes_to_the_earlier_pair_of_the_list() {
    let stufen = [stufe("s", &[("r", "a"), ("r", "b"), ("r", "c")])];
    let preise = [
        (("r", "a"), preis(9, 9)),
        (("r", "b"), preis(4, 5)),
        (("r", "c"), preis(5, 4)),
    ];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "b")));
    let umgekehrt = [stufe("s", &[("r", "c"), ("r", "b"), ("r", "a")])];
    assert_eq!(wahl("s", &umgekehrt, true, &preise, &[]), Ok(("r", "c")));
    // the first of several free pairs
    let frei = [
        (("r", "a"), preis(0, 0)),
        (("r", "b"), preis(0, 0)),
        (("r", "c"), preis(0, 1)),
    ];
    assert_eq!(wahl("s", &stufen, true, &frei, &[]), Ok(("r", "a")));
}

#[test]
fn a_free_input_price_alone_is_not_free() {
    let stufen = [stufe("s", &[("r", "a"), ("r", "b")])];
    let preise = [(("r", "a"), preis(0, 5)), (("r", "b"), preis(5, 0))];
    // neither is free; the tie goes to the first
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "a")));
    let preise = [(("r", "a"), preis(1, 0)), (("r", "b"), preis(0, 0))];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "b")));
}

#[test]
fn a_pair_without_a_price_comes_after_every_pair_with_one_and_is_never_free() {
    let stufen = [stufe("s", &[("r", "ohne"), ("r", "teuer"), ("r", "frei")])];
    let preise = [
        (("r", "teuer"), preis(1_000_000, 1_000_000)),
        (("r", "frei"), preis(0, 0)),
    ];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "frei")));
    assert_eq!(
        wahl("s", &stufen, true, &preise, &["frei"]),
        Ok(("r", "teuer"))
    );
    // only unpriced pairs: the first one of the list
    let zwei = [stufe("s", &[("r", "x"), ("r", "y")])];
    assert_eq!(wahl("s", &zwei, true, &[], &[]), Ok(("r", "x")));
    assert_eq!(wahl("s", &zwei, true, &[], &["x"]), Ok(("r", "y")));
    // off: the order of the list, whatever the prices
    assert_eq!(wahl("s", &stufen, false, &preise, &[]), Ok(("r", "ohne")));
}

#[test]
fn the_price_belongs_to_the_pair_of_route_and_model() {
    let stufen = [stufe("s", &[("r1", "m"), ("r2", "m")])];
    let preise = [(("r1", "m"), preis(9, 9)), (("r2", "m"), preis(1, 1))];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r2", "m")));
}

#[test]
fn the_error_codes_are_fixed() {
    assert_eq!(StufenFehler::Unbekannt.code(), "modellwahl.stufe_unbekannt");
    assert_eq!(StufenFehler::Leer.code(), "modellwahl.stufe_leer");
    assert_eq!(CODE_STUFE_UNBEKANNT, "modellwahl.stufe_unbekannt");
    assert_eq!(CODE_STUFE_LEER, "modellwahl.stufe_leer");
}

#[test]
fn the_prefix_names_a_stage() {
    assert_eq!(stufenname("stufe:alpha"), Some("alpha"));
    assert_eq!(stufenname("stufe:"), Some(""));
    for kein in ["alpha", "Stufe:alpha", "stufe", "xstufe:a", "", "qwen3:8b"] {
        assert_eq!(stufenname(kein), None, "{kein:?}");
    }
}

#[test]
fn the_sum_of_the_largest_prices_does_not_overflow() {
    let stufen = [stufe("s", &[("r", "a"), ("r", "b")])];
    let gross = preis(u32::MAX, u32::MAX);
    let preise = [(("r", "a"), gross), (("r", "b"), preis(u32::MAX, 0))];
    assert_eq!(wahl("s", &stufen, true, &preise, &[]), Ok(("r", "b")));
}

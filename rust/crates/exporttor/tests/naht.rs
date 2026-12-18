//! `einrichtung-umstellen` in the delivered build (contract 13.7): its source reads no variable of the environment, the program
//! takes the fixed path of `lauf.json`, and the one function that takes another content stands behind
//! `#[cfg(any(test, feature = "pruefbau"))]`, also where the library exports it. `tests/faelle.rs` proves the fixed path with the
//! built program.

#[test]
fn umstellen_hat_im_auslieferbau_keine_naht() {
    let quelle = include_str!("../src/umstellen.rs");
    let marke = "#[cfg(any(test, feature = \"pruefbau\"))]\n";
    assert!(!quelle.contains("env::"), "a variable of the environment");
    assert!(quelle.contains("const LAUF_JSON: &str = \"/etc/werkbank/lauf.json\";"));
    assert_eq!(
        quelle.matches("datei_lesen(Path::new(LAUF_JSON)").count(),
        1
    );
    assert_eq!(
        quelle.matches(marke).count(),
        1,
        "one place of the test build"
    );
    assert_eq!(quelle.matches("pub fn ").count(), 1, "one public function");
    assert!(quelle.contains(&format!("{marke}#[must_use]\npub fn umstellen_mit(")));
    let lib = include_str!("../src/lib.rs");
    assert_eq!(lib.matches("umstellen_mit").count(), 1);
    assert!(lib.contains(&format!("{marke}pub use umstellen::umstellen_mit;")));
}

//! The program `werkbank-stelle`: the call, and the start that ends with the fixed reason and exit code of section 13
//! (64 for the call, 78 for the configuration), one line on stderr, nothing on stdout.
#![cfg(unix)] // the program as a process under Unix; under Windows it is a service (section 16.8)

use std::process::Command;

fn lauf(args: &[&str]) -> (Option<i32>, String, String) {
    let aus = Command::new(env!("CARGO_BIN_EXE_werkbank-stelle"))
        .args(args)
        .output()
        .expect("runs");
    (
        aus.status.code(),
        String::from_utf8_lossy(&aus.stdout).into_owned(),
        String::from_utf8_lossy(&aus.stderr).into_owned(),
    )
}

#[test]
fn der_aufruf_ist_genau_konfig_und_ein_pfad() {
    for args in [
        &[][..],
        &["--konfig"][..],
        &["--andere", "/srv/beispiel/stelle.json"][..],
        &["--konfig", "/srv/beispiel/stelle.json", "x"][..],
    ] {
        assert_eq!(
            lauf(args),
            (
                Some(64),
                String::new(),
                "werkbank-stelle: aufruf\n".to_owned()
            ),
            "{args:?}"
        );
    }
}

#[test]
fn ohne_lesbare_konfiguration_startet_die_stelle_nicht() {
    assert_eq!(
        lauf(&["--konfig", "/nicht/da/stelle.json"]),
        (
            Some(78),
            String::new(),
            "werkbank-stelle: konfig_unlesbar\n".to_owned()
        )
    );
}

/// `--schein-oeffentlich` (section 21): the kid and the public key of the seed of the slip key, one line, the seed never on
/// stdout; a file that is not the caller's 0600 file of 32 bytes is 78 `schluessel_fehlt`.
#[test]
fn der_oeffentliche_schein_schluessel_kommt_aus_dem_samen() {
    use std::os::unix::fs::PermissionsExt;
    let ordner =
        std::env::temp_dir().join(format!("stelle-schein-oeffentlich-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).expect("folder");
    let datei = ordner.join("schein.schluessel");
    std::fs::write(&datei, [7u8; 32]).expect("seed");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let pfad = datei.to_str().expect("path");
    let erwartet = stelle::Scheinschluessel::neu([7; 32], [0; 32]);
    let (code, aus, fehl) = lauf(&["--schein-oeffentlich", pfad]);
    assert_eq!(
        (code, aus, fehl),
        (
            Some(0),
            format!(
                "{{\"kid\":\"{}\",\"oeffentlich\":\"{}\"}}\n",
                erwartet.kid(),
                erwartet.oeffentlich_b64()
            ),
            String::new()
        )
    );
    assert!(erwartet.kid().starts_with("stelle-mcp-"));
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o640)).expect("mode");
    let falsch = (
        Some(78),
        String::new(),
        "werkbank-stelle: schluessel_fehlt\n".to_owned(),
    );
    assert_eq!(lauf(&["--schein-oeffentlich", pfad]), falsch);
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
    std::fs::write(&datei, [7u8; 31]).expect("short");
    assert_eq!(lauf(&["--schein-oeffentlich", pfad]), falsch);
    assert_eq!(
        lauf(&["--schein-oeffentlich", "/nicht/da/schein.schluessel"]),
        falsch
    );
    std::fs::remove_dir_all(&ordner).expect("clean");
}

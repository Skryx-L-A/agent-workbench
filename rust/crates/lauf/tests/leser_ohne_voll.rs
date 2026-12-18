//! The readers of the own configuration without the feature `voll`: `cargo test -p lauf --no-default-features --test
//! leser_ohne_voll`. In that build the crate has only `fehler`, `gate`, `konfig` (Unix) and `konfig_form`, and none of the
//! dependencies that bring openssl or native-tls. The same test also passes with the feature, since the readers are the same code.

use std::path::PathBuf;

/// A valid configuration under Unix (the form of contract 1, "Eigene Konfiguration").
const GUT_UNIX: &str = r#"{"fassung":1,"einstellungen":"/srv/beispiel/e.json","vault":"/srv/beispiel/vault","protokoll":"/srv/beispiel/log","zustand":"/srv/beispiel/zustand","laufzeit":"/run/wb","sitzungen":"/srv/beispiel/s","gespraeche":"/srv/beispiel/zustand/gespraeche","heim":"/srv/beispiel/heim","path":"/usr/bin:/bin","programme":{"rangkern":"/usr/lib/werkbank/rangkern","modellweg":"/usr/lib/werkbank/werkbank-modellweg","kind":"/usr/lib/werkbank/werkbank-lauf-kind","such_mcp":"/usr/lib/werkbank/such-mcp","weiter":"/usr/lib/werkbank/einschluss-weiter"},"harness":{"pi":"/srv/beispiel/bin/pi"},"programmordner":["/srv/beispiel/bin"],"schluessel":{"lokal":"/srv/beispiel/k/lokal"},"ca_zulassung":"offen"}"#;

/// A valid configuration under Windows: no `weiter`, the paths with drive letters.
const GUT_WINDOWS: &str = r#"{"fassung":1,"einstellungen":"C:\\heim\\e.json","vault":"C:\\heim\\vault","protokoll":"C:\\heim\\log","zustand":"C:\\heim\\zustand","laufzeit":"C:\\heim\\laufzeit","sitzungen":"C:\\heim\\sitzungen","gespraeche":"C:\\heim\\gespraeche","heim":"C:\\heim","path":"C:\\Windows\\System32","programme":{"rangkern":"C:\\wb\\rangkern.exe","modellweg":"C:\\wb\\modellweg.exe","kind":"C:\\wb\\kind.exe","such_mcp":"C:\\wb\\such-mcp.exe"},"harness":{"pi":"C:\\wb\\pi.js"},"programmordner":["C:\\wb"],"schluessel":{"lokal":"C:\\heim\\k\\lokal"},"ca_zulassung":"offen"}"#;

#[test]
fn the_text_reader_takes_a_valid_file_and_refuses_an_invalid_one() {
    let k = lauf::konfig_form::lesen_text(GUT_UNIX.as_bytes(), lauf::ordner_form).expect("valid");
    assert_eq!(k.vault, PathBuf::from("/srv/beispiel/vault"));
    assert_eq!(k.ca_zulassung, "offen");
    let unbekannt = GUT_UNIX.replacen("{\"fassung\":1", "{\"fassung\":1,\"unbekannt\":1", 1);
    assert_eq!(
        lauf::konfig_form::lesen_text(unbekannt.as_bytes(), lauf::ordner_form),
        None
    );
    let relativ = GUT_UNIX.replacen("\"/srv/beispiel/vault\"", "\"vault\"", 1);
    assert_eq!(
        lauf::konfig_form::lesen_text(relativ.as_bytes(), lauf::ordner_form),
        None
    );
    assert_eq!(lauf::konfig_form::lesen_text(b"{", lauf::ordner_form), None);
}

#[test]
fn the_windows_reader_takes_a_valid_file_and_refuses_an_invalid_one() {
    let k = lauf::konfig_form::lesen_text_windows(GUT_WINDOWS.as_bytes()).expect("valid");
    assert_eq!(k.heim, PathBuf::from(r"C:\heim"));
    assert_eq!(k.programme.weiter, PathBuf::new());
    let unix = GUT_UNIX.as_bytes();
    assert_eq!(lauf::konfig_form::lesen_text_windows(unix), None);
    let fassung = GUT_WINDOWS.replacen("\"fassung\":1", "\"fassung\":2", 1);
    assert_eq!(
        lauf::konfig_form::lesen_text_windows(fassung.as_bytes()),
        None
    );
}

#[cfg(unix)]
#[test]
fn the_file_reader_checks_the_file_and_the_form() {
    use std::os::unix::fs::PermissionsExt;
    let ordner = std::env::temp_dir().join(format!("lauf-leser-ohne-voll-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).expect("folder");
    let schreiben = |name: &str, text: &str, modus: u32| {
        let pfad = ordner.join(name);
        std::fs::write(&pfad, text).expect("write");
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(modus)).expect("mode");
        pfad
    };
    let gut = schreiben("gut.json", GUT_UNIX, 0o600);
    let schlecht = schreiben("schlecht.json", "{\"fassung\":1}", 0o600);
    let offen = schreiben("offen.json", GUT_UNIX, 0o666);
    let ergebnis = (
        lauf::konfig::lesen_datei(&gut).map(|k| k.vault),
        lauf::konfig::lesen_datei(&schlecht).err(),
        lauf::konfig::lesen_datei(&offen).err(),
        lauf::konfig::lesen_datei(&ordner.join("fehlt.json")).err(),
    );
    std::fs::remove_dir_all(&ordner).expect("remove");
    assert_eq!(ergebnis.0, Ok(PathBuf::from("/srv/beispiel/vault")));
    assert_eq!(ergebnis.1, Some(lauf::Fehler::KonfigKaputt));
    assert_eq!(ergebnis.2, Some(lauf::Fehler::KonfigKaputt));
    assert_eq!(ergebnis.3, Some(lauf::Fehler::KonfigFehlt));
}

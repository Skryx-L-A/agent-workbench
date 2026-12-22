//! `werkbank-anmelden gateway [--neu]` (contract 9, note on the gateway): the value comes from stdin only, lands as the file
//! `anmeldung.gateway` in the store of the holder, and every other form is refused with a fixed line and without a file.
//! The program runs with the seams of the test build (feature `pruefbau`); the pure parts run in both builds.
#![cfg(unix)] // the crate is Unix only (see `src/lib.rs`)

mod gemeinsam;

use std::fs;
use std::io::Cursor;

use anmelden::fehler::Fehler;
use anmelden::gateway::{WERT_MAX, anlegen, aufruf_lesen, vorab, wert_lesen};
use anmelden::lauf::{Umgebung, ablage_suchen};
use gemeinsam::{Aufbau, aufbau, eigene_uid};

const WERT: &str = "gw-Zk3_9fQxL-test-value-0123456789";

fn umgebung(a: &Aufbau) -> Umgebung {
    Umgebung {
        heim: a.heim.clone(),
        suchpfad: a.bin.clone().into_os_string(),
        echtes_copilot_heim: a.echt.clone(),
        wegwerf_wurzel: a.wegwerf.clone(),
        uid: eigene_uid(a),
        gruppe: None,
        durchreichen: Vec::new(),
    }
}

fn leser(text: &[u8]) -> Cursor<Vec<u8>> {
    Cursor::new(text.to_vec())
}

#[test]
fn only_the_two_forms_of_the_call_are_the_gateway() {
    assert_eq!(aufruf_lesen(&["gateway"]), Some(false));
    assert_eq!(aufruf_lesen(&["gateway", "--neu"]), Some(true));
    for falsch in [
        &[][..],
        &["copilot"],
        &["gateway", "wert"],
        &["gateway", "--neu", "wert"],
        &["gateway", "--uebernehmen"],
        &["gateway", "--neu", "--neu"],
        &["--neu", "gateway"],
        &["Gateway"],
    ] {
        assert_eq!(aufruf_lesen(falsch), None, "{falsch:?}");
    }
}

#[test]
fn the_value_is_one_line_of_visible_ascii() {
    let hoechst = "a".repeat(WERT_MAX);
    for gut in [
        WERT.to_owned(),
        format!("{WERT}\n"),
        "!".to_owned(),
        "~\n".to_owned(),
        hoechst.clone(),
        format!("{hoechst}\n"),
    ] {
        let t = wert_lesen(&mut leser(gut.as_bytes())).expect("accepted");
        assert_eq!(t.as_str(), gut.strip_suffix('\n').unwrap_or(&gut));
    }
    let zu_lang = "a".repeat(WERT_MAX + 1);
    let mut viele = vec![b'a'; 100_000];
    viele.push(b'\n');
    for schlecht in [
        &b""[..],
        b"\n",
        b"\n\n",
        b" ",
        b"ab cd",
        b"ab\tcd",
        b"ab\ncd",
        b"ab\ncd\n",
        b"abcd\n\n",
        b"abcd\r\n",
        b"abcd\r",
        b"ab\x7fcd",
        b"ab\x1fcd",
        "abc\u{e4}d".as_bytes(),
        b"\xff\xfe",
        b"ab\0cd",
        zu_lang.as_bytes(),
        &viele,
    ] {
        assert_eq!(
            wert_lesen(&mut leser(schlecht)).err(),
            Some(Fehler::GatewayForm),
            "{schlecht:?}"
        );
    }
    let mut mit_lf = zu_lang.clone().into_bytes();
    mit_lf.push(b'\n');
    assert_eq!(
        wert_lesen(&mut leser(&mit_lf)).err(),
        Some(Fehler::GatewayForm)
    );
}

struct Kaputt;

impl std::io::Read for Kaputt {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("broken"))
    }
}

#[test]
fn a_read_error_is_a_wrong_form() {
    assert_eq!(wert_lesen(&mut Kaputt).err(), Some(Fehler::GatewayForm));
}

#[test]
fn the_text_of_the_token_is_overwritten_after_the_write() {
    let a = aufbau();
    let umg = umgebung(&a);
    let mut t = wert_lesen(&mut leser(WERT.as_bytes())).expect("value");
    anlegen(&umg, &mut t, false).expect("stored");
    assert_eq!(t.as_str().len(), WERT.len());
    assert!(
        t.as_str().bytes().all(|b| b == 0),
        "the text stays readable"
    );
    assert_eq!(
        fs::read_to_string(a.ziel.join("anmeldung.gateway")).expect("file"),
        format!("{WERT}\n")
    );
    // A refused write overwrites it as well.
    let mut zweit = wert_lesen(&mut leser(b"zweiter-wert")).expect("value");
    assert_eq!(
        anlegen(&umg, &mut zweit, false).err(),
        Some(Fehler::DateiDa)
    );
    assert!(zweit.as_str().bytes().all(|b| b == 0));
    fs::remove_dir_all(&a.wurzel).ok();
}

#[test]
fn the_check_before_the_value_sees_an_existing_file() {
    let a = aufbau();
    let umg = umgebung(&a);
    assert_eq!(vorab(&umg, false), Ok(()));
    fs::write(a.ziel.join("anmeldung.gateway"), "alt\n").expect("file");
    assert_eq!(vorab(&umg, false), Err(Fehler::DateiDa));
    assert_eq!(vorab(&umg, true), Ok(()));
    // The file of the other key does not count.
    fs::remove_file(a.ziel.join("anmeldung.gateway")).expect("remove");
    fs::write(a.ziel.join("anmeldung.copilot"), "x\n").expect("file");
    assert_eq!(vorab(&umg, false), Ok(()));
    assert!(ablage_suchen(&umg.heim).is_some());
    fs::remove_dir_all(&a.wurzel).ok();
}

#[cfg(feature = "pruefbau")]
mod programm {
    use super::*;
    use gemeinsam::{Ausgang, ausgang, befehl, tote_pid};
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;
    use std::time::Duration;

    const ZEILE_FORM: &str =
        "werkbank-anmelden: anmelden.gateway_form: Schluessel des Gateways hat falsche Form\n";
    const ZEILE_AUFRUF: &str = "werkbank-anmelden: anmelden.aufruf: Aufruf: werkbank-anmelden copilot [--uebernehmen] [--neu] | gateway [--neu]\n";
    const ZEILE_DA: &str = "werkbank-anmelden: anmelden.datei_da: Die Schluesseldatei ist schon da. Mit --neu wird sie ersetzt.\n";

    fn datei(a: &Aufbau) -> std::path::PathBuf {
        a.ziel.join("anmeldung.gateway")
    }

    /// The program with `args`, `stdin` as its standard input (closed after the write), a deadline of 20 s.
    fn laufen(a: &Aufbau, args: &[&str], stdin: &[u8]) -> Ausgang {
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let mut c = befehl(a, &args);
        c.stdin(Stdio::piped());
        let mut kind = c.spawn().expect("spawn");
        let pid = kind.id();
        let mut zu = kind.stdin.take().expect("stdin");
        let daten = stdin.to_vec();
        std::thread::spawn(move || {
            let _ = zu.write_all(&daten);
        });
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(ausgang(kind));
        });
        let Ok(aus) = rx.recv_timeout(Duration::from_secs(20)) else {
            gemeinsam::signal_senden("KILL", pid);
            panic!("the program did not end within 20 s");
        };
        aus
    }

    fn ohne_dateien(a: &Aufbau) {
        let namen: Vec<_> = gemeinsam::dateien(&a.ziel)
            .iter()
            .map(|p| p.file_name().expect("name").to_string_lossy().into_owned())
            .collect();
        assert!(namen.is_empty(), "files in the store: {namen:?}");
    }

    #[test]
    fn the_value_from_stdin_becomes_the_key_file() {
        for eingabe in [format!("{WERT}\n"), WERT.to_owned()] {
            let a = aufbau();
            let aus = laufen(&a, &["gateway"], eingabe.as_bytes());
            assert_eq!(aus.exit, 0, "{}", aus.stderr);
            assert_eq!(aus.stdout, "Anmeldung gespeichert.\n");
            assert!(!aus.stderr.contains(WERT) && !aus.stdout.contains(WERT));
            assert_eq!(
                fs::read_to_string(datei(&a)).expect("file"),
                format!("{WERT}\n")
            );
            assert_eq!(
                fs::metadata(datei(&a)).expect("meta").permissions().mode() & 0o7777,
                0o600
            );
            assert_eq!(
                gemeinsam::dateien(&a.ziel),
                vec![datei(&a)],
                "no temp file stays"
            );
            fs::remove_dir_all(&a.wurzel).ok();
        }
    }

    #[test]
    fn an_existing_file_needs_neu_and_stays_without_it() {
        let a = aufbau();
        fs::write(datei(&a), "alt\n").expect("file");
        let aus = laufen(&a, &["gateway"], b"neuer-wert\n");
        assert_eq!((aus.exit, aus.stderr.as_str()), (15, ZEILE_DA));
        assert_eq!(fs::read_to_string(datei(&a)).expect("file"), "alt\n");
        let aus = laufen(&a, &["gateway", "--neu"], b"neuer-wert\n");
        assert_eq!(aus.exit, 0, "{}", aus.stderr);
        assert_eq!(fs::read_to_string(datei(&a)).expect("file"), "neuer-wert\n");
        assert_eq!(gemeinsam::dateien(&a.ziel), vec![datei(&a)]);
        fs::remove_dir_all(&a.wurzel).ok();
    }

    #[test]
    fn the_file_of_the_other_key_is_not_touched() {
        let a = aufbau();
        fs::write(a.ziel.join("anmeldung.copilot"), "kopie\n").expect("file");
        let aus = laufen(&a, &["gateway"], b"wert-eins\n");
        assert_eq!(aus.exit, 0, "{}", aus.stderr);
        assert_eq!(
            fs::read_to_string(a.ziel.join("anmeldung.copilot")).expect("file"),
            "kopie\n"
        );
        fs::remove_dir_all(&a.wurzel).ok();
    }

    #[test]
    fn a_value_in_the_arguments_is_refused_and_never_printed() {
        for args in [
            &["gateway", WERT][..],
            &["gateway", "--neu", WERT],
            &["gateway", WERT, "--neu"],
            &["gateway", "--uebernehmen"],
            &["gateway", "--neu", "--neu"],
        ] {
            let a = aufbau();
            let aus = laufen(&a, args, format!("{WERT}\n").as_bytes());
            assert_eq!(
                (aus.exit, aus.stderr.as_str()),
                (64, ZEILE_AUFRUF),
                "{args:?}"
            );
            assert_eq!(aus.stdout, "");
            ohne_dateien(&a);
            fs::remove_dir_all(&a.wurzel).ok();
        }
    }

    #[test]
    fn no_value_or_a_wrong_form_is_red_without_a_file() {
        let lang = "a".repeat(WERT_MAX + 1);
        for eingabe in [
            &b""[..],
            b"\n",
            b"zwei woerter\n",
            b"eins\nzwei\n",
            b"mit-cr\r\n",
            lang.as_bytes(),
        ] {
            let a = aufbau();
            let aus = laufen(&a, &["gateway"], eingabe);
            assert_eq!(
                (aus.exit, aus.stderr.as_str()),
                (65, ZEILE_FORM),
                "{eingabe:?}"
            );
            assert_eq!(aus.stdout, "");
            ohne_dateien(&a);
            // With `--neu` over an existing file: the old file stays.
            fs::write(datei(&a), "alt\n").expect("file");
            let aus = laufen(&a, &["gateway", "--neu"], eingabe);
            assert_eq!(aus.exit, 65, "{eingabe:?}");
            assert_eq!(fs::read_to_string(datei(&a)).expect("file"), "alt\n");
            fs::remove_dir_all(&a.wurzel).ok();
        }
    }

    #[test]
    fn the_value_is_not_read_from_the_environment() {
        let a = aufbau();
        let args = vec!["gateway".to_owned()];
        let mut c = befehl(&a, &args);
        c.env("WB_GATEWAY_SCHLUESSEL", WERT).stdin(Stdio::null());
        let aus = ausgang(c.spawn().expect("spawn"));
        assert_eq!((aus.exit, aus.stderr.as_str()), (65, ZEILE_FORM));
        ohne_dateien(&a);
        fs::remove_dir_all(&a.wurzel).ok();
    }

    #[test]
    fn a_left_over_temp_file_of_a_dead_run_is_cleared() {
        let a = aufbau();
        let rest = a
            .ziel
            .join(format!(".anmeldung.gateway.{}.tmp", tote_pid()));
        fs::write(&rest, "rest\n").expect("left-over");
        let aus = laufen(&a, &["gateway"], b"wert-eins\n");
        assert_eq!(aus.exit, 0, "{}", aus.stderr);
        assert!(
            aus.stderr
                .contains("Hinweis: Reste frueherer Anmeldungen wurden geloescht: 1\n"),
            "{}",
            aus.stderr
        );
        assert!(!rest.exists());
        fs::remove_dir_all(&a.wurzel).ok();
    }

    #[test]
    fn a_login_of_the_cli_in_the_real_home_is_red_after_the_key_is_stored() {
        let a = aufbau();
        let fremd = format!("gho_{}", "A".repeat(36));
        fs::write(
            a.echt.join("config.json"),
            format!("{{\"authTokens\":{{\"h\":{{\"u\":\"{fremd}\"}}}}}}"),
        )
        .expect("config");
        let aus = laufen(&a, &["gateway"], b"wert-eins\n");
        assert_eq!(aus.exit, 16, "{}", aus.stderr);
        assert!(
            aus.stderr.contains("anmelden.echte_anmeldung"),
            "{}",
            aus.stderr
        );
        assert_eq!(fs::read_to_string(datei(&a)).expect("file"), "wert-eins\n");
        fs::remove_dir_all(&a.wurzel).ok();
    }
}

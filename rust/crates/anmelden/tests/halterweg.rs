//! The way under Windows (contract 9, section 3d) without Windows: the order of the steps with a stand-in of the system, the two
//! lines to the holder and their answers, the exchange on a connection, the environment of the child, the search by `PATH` and
//! `PATHEXT`, the names of the left-overs and the console events. Runs on every system; no token of a real account is used.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use anmelden::fehler::Fehler;
use anmelden::halterweg::{
    ANTWORT_MAX, DURCHREICHEN, Gespeichert, ID_UEBERGEBEN, ID_VORHANDEN, Kindumgebung, NAME, Welt,
    ablauf, anfrage_uebergeben, anfrage_vorhanden, aufruf_lesen, base64, finde, fragen, kandidaten,
    kindumgebung, konsole_signal, pfad_ohne_gh, rest_pid, suchpfad_teile, token_aus,
    uebergeben_aus, vorhanden_aus, wegwerf_name,
};
use serde_json::Value;

/// An invented token of the measured form; built at run time, so no token stands in the source.
fn tok() -> String {
    format!("{}{}", ["gh", "o_"].concat(), "Ab9_".repeat(9))
}

/// `config.json` of the CLI with the token `t` in the measured depth (M1).
fn config(t: &str) -> Vec<u8> {
    format!(
        "// kommentar\n{{\"authTokens\":{{\"https://github.com\":{{\"attrappe\":\"{t}\"}}}}}}\n"
    )
    .into_bytes()
}

#[test]
fn the_call_has_the_four_forms_of_section_2() {
    assert_eq!(aufruf_lesen(&["copilot"]), Ok((false, false)));
    assert_eq!(aufruf_lesen(&["copilot", "--neu"]), Ok((false, true)));
    assert_eq!(
        aufruf_lesen(&["copilot", "--uebernehmen"]),
        Ok((true, false))
    );
    assert_eq!(
        aufruf_lesen(&["copilot", "--uebernehmen", "--neu"]),
        Ok((true, true))
    );
    for falsch in [
        &[][..],
        &["opencode"],
        &["--neu", "copilot"],
        &["copilot", "--neu", "--neu"],
        &["copilot", "--neu", "--uebernehmen"],
        &["copilot", "--uebernehmen", "--uebernehmen"],
        &["--uebernehmen", "copilot"],
        &["copilot", "--x"],
        &["copilot", "--uebernehmen", "--neu", "x"],
    ] {
        assert_eq!(aufruf_lesen(falsch), Err(Fehler::Aufruf), "{falsch:?}");
    }
}

#[test]
fn base64_follows_the_vectors_of_rfc_4648() {
    for (ein, aus) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(ein.as_bytes()), aus, "{ein}");
    }
    assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    assert_eq!(base64(&[0xfb]), "+w==");
    assert_eq!(base64(&[0xfb, 0xef]), "++8=");
    assert_eq!(base64(&[0, 0, 0]), "AAAA");
    assert_eq!(base64(&[0x80, 0x01, 0x3f]), "gAE/");
}

#[test]
fn the_codes_of_the_holder_way_have_their_exit_and_sentence() {
    assert_eq!(Fehler::HalterFehlt.code(), "anmelden.halter_fehlt");
    assert_eq!(Fehler::HalterFehlt.exit(), 22);
    assert_eq!(
        Fehler::HalterFehlt.zeile(),
        "werkbank-anmelden: anmelden.halter_fehlt: Der Halter ist nicht erreichbar.\n"
    );
    assert_eq!(Fehler::HalterAbgelehnt.code(), "anmelden.halter_abgelehnt");
    assert_eq!(Fehler::HalterAbgelehnt.exit(), 23);
    assert_eq!(
        Fehler::HalterAbgelehnt.zeile(),
        "werkbank-anmelden: anmelden.halter_abgelehnt: Der Halter hat die Anmeldung nicht angenommen.\n"
    );
    assert_eq!(Fehler::Abschirmung.exit(), 5);
}

#[test]
fn the_question_is_one_canonical_line() {
    assert_eq!(
        anfrage_vorhanden(),
        b"{\"fassung\":1,\"id\":1,\"name\":\"anmeldung.copilot\",\"op\":\"schluessel.vorhanden\"}\n"
    );
    assert_eq!(ID_VORHANDEN, 1);
    assert_eq!(NAME, "anmeldung.copilot");
}

#[test]
fn the_hand_over_carries_the_token_only_in_base64() {
    let t = tok();
    let token = token_aus(&config(&t)).expect("token");
    let zeile = anfrage_uebergeben(&token);
    let erwartet = format!(
        "{{\"fassung\":1,\"id\":2,\"name\":\"anmeldung.copilot\",\"op\":\"anmeldung.uebergeben\",\"wert_b64\":\"{}\"}}\n",
        base64(t.as_bytes())
    );
    assert_eq!(zeile, erwartet.as_bytes());
    assert_eq!(ID_UEBERGEBEN, 2);
    assert!(
        !zeile.windows(t.len()).any(|w| w == t.as_bytes()),
        "the token in plain text"
    );
    // the value has the form of a file of the store without the LF: 1 to 12288 characters from 0x21 to 0x7e
    let wert = base64(t.as_bytes());
    assert!((4..=16384).contains(&wert.len()));
    let Ok(Value::Object(karte)) = serde_json::from_slice::<Value>(&zeile) else {
        panic!("object");
    };
    assert_eq!(karte.len(), 5);
}

#[test]
fn only_a_successful_answer_with_a_bool_counts_for_the_question() {
    assert_eq!(
        vorhanden_aus(br#"{"art":"antwort","fassung":1,"id":1,"ok":true,"vorhanden":true}"#),
        Ok(true)
    );
    assert_eq!(
        vorhanden_aus(br#"{"art":"antwort","fassung":1,"id":1,"ok":true,"vorhanden":false}"#),
        Ok(false)
    );
    for falsch in [
        &br#"{"art":"antwort","code":"halter.peer","fassung":1,"grund":"Aufrufer nicht zugelassen","id":1,"ok":false}"#[..],
        br#"{"art":"antwort","fassung":1,"id":2,"ok":true,"vorhanden":true}"#,
        br#"{"art":"antwort","fassung":1,"id":"1","ok":true,"vorhanden":true}"#,
        br#"{"art":"antwort","fassung":1,"id":null,"ok":true,"vorhanden":true}"#,
        br#"{"art":"ende","fassung":1,"id":1,"ok":true,"vorhanden":true}"#,
        br#"{"art":"antwort","fassung":2,"id":1,"ok":true,"vorhanden":true}"#,
        br#"{"art":"antwort","fassung":1,"id":1,"ok":true}"#,
        br#"{"art":"antwort","fassung":1,"id":1,"ok":true,"vorhanden":"true"}"#,
        br#"{"art":"antwort","fassung":1,"id":1,"ok":true,"vorhanden":true,"mehr":1}"#,
        br#"{"art":"antwort","fassung":1,"id":1,"ok":"true","vorhanden":true}"#,
        br#"{"art":"antwort","fassung":1,"id":1,"vorhanden":true,"x":true}"#,
        br#"{"fassung":1,"id":1,"ok":true,"vorhanden":true,"x":"antwort"}"#,
        br"[1]",
        b"kein json",
        b"",
    ] {
        assert_eq!(
            vorhanden_aus(falsch),
            Err(Fehler::HalterAbgelehnt),
            "{}",
            String::from_utf8_lossy(falsch)
        );
    }
}

#[test]
fn only_ok_without_another_field_counts_for_the_hand_over() {
    assert_eq!(
        uebergeben_aus(br#"{"art":"antwort","fassung":1,"id":2,"ok":true}"#),
        Ok(())
    );
    for falsch in [
        &br#"{"art":"antwort","code":"halter.bereich","fassung":1,"grund":"Bereich nicht erlaubt","id":2,"ok":false}"#[..],
        br#"{"art":"antwort","fassung":1,"id":1,"ok":true}"#,
        br#"{"art":"antwort","fassung":1,"id":2,"ok":true,"vorhanden":true}"#,
        br#"{"art":"antwort","fassung":1,"id":2,"ok":false}"#,
        br#"{"art":"antwort","fassung":1,"id":2}"#,
        b"{}",
    ] {
        assert_eq!(
            uebergeben_aus(falsch),
            Err(Fehler::HalterAbgelehnt),
            "{}",
            String::from_utf8_lossy(falsch)
        );
    }
}

/// A connection in memory: what the holder answers, and what was written. `kaputt` lets every write fail; `unterbrechen` lets the
/// first read end with `Interrupted`; `lesefehler` lets the first read end with a reset of the connection, after which the
/// connection would still answer.
struct Strom {
    ein: io::Cursor<Vec<u8>>,
    aus: Vec<u8>,
    kaputt: bool,
    unterbrechen: bool,
    lesefehler: bool,
}

impl Strom {
    fn neu(antwort: &[u8]) -> Strom {
        Strom {
            ein: io::Cursor::new(antwort.to_vec()),
            aus: Vec::new(),
            kaputt: false,
            unterbrechen: false,
            lesefehler: false,
        }
    }
}

impl Read for Strom {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        if self.unterbrechen {
            self.unterbrechen = false;
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        if self.lesefehler {
            self.lesefehler = false;
            return Err(io::Error::from(io::ErrorKind::ConnectionReset));
        }
        self.ein.read(puffer)
    }
}

impl Write for Strom {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        if self.kaputt {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        self.aus.extend_from_slice(daten);
        Ok(daten.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn one_exchange_writes_the_request_and_reads_one_line() {
    let mut s = Strom::neu(b"{\"a\":1}\nrest");
    assert_eq!(fragen(&mut s, b"anfrage\n"), Ok(b"{\"a\":1}".to_vec()));
    assert_eq!(s.aus, b"anfrage\n");
    // nothing after the LF is read
    let mut rest = Vec::new();
    s.ein.read_to_end(&mut rest).expect("rest");
    assert_eq!(rest, b"rest");

    let mut s = Strom::neu(b"x\n");
    s.unterbrechen = true;
    assert_eq!(fragen(&mut s, b"a\n"), Ok(b"x".to_vec()));

    // a read error that is not `Interrupted` ends the exchange, even if the connection would answer afterwards
    let mut s = Strom::neu(b"x\n");
    s.lesefehler = true;
    assert_eq!(fragen(&mut s, b"a\n"), Err(Fehler::HalterAbgelehnt));

    let mut genau = vec![b'a'; ANTWORT_MAX];
    genau.push(b'\n');
    assert_eq!(
        fragen(&mut Strom::neu(&genau), b"a\n"),
        Ok(vec![b'a'; ANTWORT_MAX])
    );
    let mut zu_lang = vec![b'a'; ANTWORT_MAX + 1];
    zu_lang.push(b'\n');
    assert_eq!(
        fragen(&mut Strom::neu(&zu_lang), b"a\n"),
        Err(Fehler::HalterAbgelehnt)
    );
    assert_eq!(
        fragen(&mut Strom::neu(b"ohne lf"), b"a\n"),
        Err(Fehler::HalterAbgelehnt)
    );
    assert_eq!(
        fragen(&mut Strom::neu(b""), b"a\n"),
        Err(Fehler::HalterAbgelehnt)
    );
    let mut s = Strom::neu(b"x\n");
    s.kaputt = true;
    assert_eq!(fragen(&mut s, b"a\n"), Err(Fehler::HalterAbgelehnt));
    assert_eq!(s.aus, Vec::<u8>::new());
}

#[test]
fn the_token_of_the_throw_away_home_has_the_form_of_step_8() {
    let t = tok();
    assert_eq!(
        token_aus(&config(&t)).ok().map(|x| x.as_str().to_owned()),
        Some(t)
    );
    let klassisch = format!("{}{}", ["gh", "p_"].concat(), "a".repeat(36));
    assert_eq!(
        token_aus(&config(&klassisch)).err(),
        Some(Fehler::FormFalsch)
    );
    assert_eq!(token_aus(b"{}").err(), Some(Fehler::KeinToken));
    assert_eq!(token_aus(b"kein json").err(), Some(Fehler::KeinToken));
    let zwei = format!(
        "{{\"authTokens\":{{\"h\":{{\"a\":\"{}\",\"b\":\"{}\"}}}}}}",
        tok(),
        tok()
    );
    assert_eq!(token_aus(zwei.as_bytes()).err(), Some(Fehler::KeinToken));
}

#[test]
fn the_console_events_end_as_the_signals_of_the_same_meaning() {
    assert_eq!(konsole_signal(0), Some(2));
    assert_eq!(konsole_signal(1), Some(15));
    assert_eq!(konsole_signal(2), Some(1));
    assert_eq!(konsole_signal(3), None);
    assert_eq!(konsole_signal(5), None);
    assert_eq!(konsole_signal(6), None);
    assert_eq!(Fehler::Signal(2).exit(), 130);
    assert_eq!(Fehler::Signal(15).exit(), 143);
    assert_eq!(Fehler::Signal(1).exit(), 129);
}

#[test]
fn the_name_of_a_left_over_has_exactly_the_form_with_pid_and_nanos() {
    assert_eq!(wegwerf_name(42, 7), "wb-anmelden-42-7");
    assert_eq!(rest_pid(&wegwerf_name(42, 7)), Some(42));
    assert_eq!(rest_pid("wb-anmelden-4294967295-0"), Some(u32::MAX));
    for falsch in [
        "wb-anmelden-0-1",
        "wb-anmelden--1",
        "wb-anmelden-1-",
        "wb-anmelden-1",
        "wb-anmelden-1-2-3",
        "wb-anmelden-+1-2",
        "wb-anmelden-1-+2",
        "wb-anmelden-4294967296-1",
        "wb-anmelden-1-2 ",
        "Wb-anmelden-1-2",
        "xwb-anmelden-1-2",
        "wb-anmelden-\u{661}-2",
        "",
    ] {
        assert_eq!(rest_pid(falsch), None, "{falsch}");
    }
}

/// `ist_datei` of a fixed set of files.
fn dateien(liste: &[PathBuf]) -> impl Fn(&Path) -> bool + use<> {
    let menge: HashSet<PathBuf> = liste.iter().cloned().collect();
    move |p: &Path| menge.contains(p)
}

#[test]
fn the_cli_is_found_by_the_folders_of_path_and_the_extensions_of_pathext() {
    assert_eq!(
        suchpfad_teile(OsStr::new(r#"C:\a;;"C:\b c";C:\d"#)),
        vec![
            PathBuf::from(r"C:\a"),
            PathBuf::from(r"C:\b c"),
            PathBuf::from(r"C:\d")
        ]
    );
    assert_eq!(
        kandidaten("copilot", None),
        ["copilot.com", "copilot.exe", "copilot.bat", "copilot.cmd"]
    );
    assert_eq!(
        kandidaten("copilot", Some(OsStr::new(" "))),
        kandidaten("copilot", None)
    );
    assert_eq!(
        kandidaten("copilot", Some(OsStr::new(".EXE;EXE;.;.Cmd"))),
        ["copilot.exe", "copilot.cmd"]
    );
    let a = PathBuf::from(r"C:\a");
    let b = PathBuf::from(r"C:\b");
    let pfad = OsStr::new(r"C:\a;C:\b");
    let ext = Some(OsStr::new(".EXE;.CMD"));
    // the folder decides first, the extension second
    let gefunden = finde(
        pfad,
        ext,
        "copilot",
        dateien(&[b.join("copilot.exe"), a.join("copilot.cmd")]),
    );
    assert_eq!(gefunden, Some(a.join("copilot.cmd")));
    let gefunden = finde(
        pfad,
        ext,
        "copilot",
        dateien(&[a.join("copilot.cmd"), a.join("copilot.exe")]),
    );
    assert_eq!(gefunden, Some(a.join("copilot.exe")));
    // a name without an extension is no program under Windows
    assert_eq!(
        finde(pfad, ext, "copilot", dateien(&[a.join("copilot")])),
        None
    );
    assert_eq!(finde(pfad, ext, "copilot", dateien(&[])), None);
}

#[test]
fn the_path_of_the_cli_loses_every_folder_with_a_gh() {
    let a = PathBuf::from(r"C:\a");
    let c = PathBuf::from(r"C:\c");
    let ohne = pfad_ohne_gh(
        OsStr::new(r"C:\a;C:\b;C:\c;C:\d"),
        Some(OsStr::new(".EXE;.CMD")),
        dateien(&[a.join("gh.exe"), c.join("gh.cmd"), c.join("copilot.exe")]),
    );
    assert_eq!(ohne, OsString::from(r"C:\b;C:\d"));
    assert_eq!(
        pfad_ohne_gh(OsStr::new(r"C:\b"), None, dateien(&[])),
        OsString::from(r"C:\b")
    );
}

fn os(t: &str) -> OsString {
    OsString::from(t)
}

#[test]
fn the_child_gets_the_list_of_the_caller_and_the_fixed_values_last() {
    let durch = vec![
        (os("HTTPS_PROXY"), os("http://proxy.example")),
        (os("NODE_EXTRA_CA_CERTS"), os(r"C:\heim\beispiel\ca.pem")),
        (os("NODE_USE_SYSTEM_CA"), os("0")),
        (os("GH_TOKEN"), os("nie")),
        (os("PATH"), os(r"C:\falsch")),
    ];
    let heim = PathBuf::from(r"C:\heim\beispiel\w\heim");
    let copilot = PathBuf::from(r"C:\heim\beispiel\w\heim\.copilot");
    let umg = kindumgebung(Kindumgebung {
        durchreichen: &durch,
        heim: &heim,
        copilot_heim: &copilot,
        pfad: os(r"C:\b"),
        system_root: Some(os(r"C:\Windows")),
        pathext: None,
    });
    assert_eq!(
        umg,
        vec![
            (os("HTTPS_PROXY"), os("http://proxy.example")),
            (os("NODE_EXTRA_CA_CERTS"), os(r"C:\heim\beispiel\ca.pem")),
            (os("HOME"), heim.clone().into_os_string()),
            (os("USERPROFILE"), heim.into_os_string()),
            (os("COPILOT_HOME"), copilot.into_os_string()),
            (os("PATH"), os(r"C:\b")),
            (os("NODE_USE_SYSTEM_CA"), os("1")),
            (os("SystemRoot"), os(r"C:\Windows")),
        ]
    );
    assert_eq!(DURCHREICHEN.len(), 14);
    assert!(!DURCHREICHEN.contains(&"NODE_USE_SYSTEM_CA"));
}

#[test]
fn pathext_passes_when_known() {
    let heim = PathBuf::from(r"C:\h");
    let umg = kindumgebung(Kindumgebung {
        durchreichen: &[],
        heim: &heim,
        copilot_heim: &heim,
        pfad: os(""),
        system_root: None,
        pathext: Some(os(".EXE")),
    });
    assert_eq!(umg.last(), Some(&(os("PATHEXT"), os(".EXE"))));
    assert!(!umg.iter().any(|(n, _)| n == "SystemRoot"));
}

/// The stand-in of the system: every answer is set by the test; every call is noted in order.
struct Attrappe {
    schritte: Vec<&'static str>,
    anfragen: Vec<Vec<u8>>,
    hinweise: Vec<String>,
    reste: Result<usize, Fehler>,
    antworten: Vec<Result<Vec<u8>, Fehler>>,
    cli: Option<PathBuf>,
    heim: Result<(), Fehler>,
    login: Result<(), Fehler>,
    config: Result<Vec<u8>, Fehler>,
    signal: Option<i32>,
    echt: Result<bool, Fehler>,
}

fn ja(id: u64, vorhanden: bool) -> Vec<u8> {
    format!(
        "{{\"art\":\"antwort\",\"fassung\":1,\"id\":{id},\"ok\":true,\"vorhanden\":{vorhanden}}}"
    )
    .into_bytes()
}

fn ok_uebergeben() -> Vec<u8> {
    br#"{"art":"antwort","fassung":1,"id":2,"ok":true}"#.to_vec()
}

impl Attrappe {
    fn gut() -> Attrappe {
        Attrappe {
            schritte: Vec::new(),
            anfragen: Vec::new(),
            hinweise: Vec::new(),
            reste: Ok(0),
            antworten: vec![Ok(ja(1, false)), Ok(ok_uebergeben())],
            cli: Some(PathBuf::from(r"C:\a\copilot.exe")),
            heim: Ok(()),
            login: Ok(()),
            config: Ok(config(&tok())),
            signal: None,
            echt: Ok(false),
        }
    }
}

impl Welt for Attrappe {
    fn reste_raeumen(&mut self) -> Result<usize, Fehler> {
        self.schritte.push("reste");
        self.reste
    }

    fn hinweis(&mut self, zeile: &str) {
        self.hinweise.push(zeile.to_owned());
    }

    fn halter(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Fehler> {
        self.schritte.push("halter");
        self.anfragen.push(anfrage.to_vec());
        self.antworten.remove(0)
    }

    fn cli_finden(&mut self) -> Option<PathBuf> {
        self.schritte.push("cli");
        self.cli.clone()
    }

    fn heim_anlegen(&mut self) -> Result<(), Fehler> {
        self.schritte.push("heim");
        self.heim
    }

    fn login(&mut self, cli: &Path) -> Result<(), Fehler> {
        assert_eq!(Some(cli), self.cli.as_deref());
        self.schritte.push("login");
        self.login
    }

    fn config_lesen(&mut self) -> Result<Vec<u8>, Fehler> {
        self.schritte.push("config");
        self.config.clone()
    }

    fn heim_loeschen(&mut self) {
        self.schritte.push("loeschen");
    }

    fn signal(&mut self) -> Option<i32> {
        self.schritte.push("signal");
        self.signal
    }

    fn echtes_heim_pruefen(&mut self) -> Result<bool, Fehler> {
        self.schritte.push("echt");
        self.echt
    }
}

const ALLE: [&str; 10] = [
    "reste", "halter", "cli", "heim", "login", "config", "signal", "halter", "loeschen", "echt",
];

#[test]
fn a_run_takes_the_steps_of_section_3d_in_order_and_hands_the_token_over() {
    let mut w = Attrappe::gut();
    assert_eq!(
        ablauf(&mut w, false),
        Ok(Gespeichert {
            bund_geprueft: false
        })
    );
    assert_eq!(w.schritte, ALLE);
    assert_eq!(w.anfragen[0], anfrage_vorhanden());
    let t = tok();
    let token = token_aus(&config(&t)).expect("token");
    assert_eq!(w.anfragen[1], anfrage_uebergeben(&token));
    assert_eq!(w.hinweise, Vec::<String>::new());

    let mut w = Attrappe::gut();
    w.echt = Ok(true);
    assert_eq!(
        ablauf(&mut w, false),
        Ok(Gespeichert {
            bund_geprueft: true
        })
    );
}

#[test]
fn left_overs_are_counted_in_one_note_before_the_holder_is_asked() {
    let mut w = Attrappe::gut();
    w.reste = Ok(2);
    assert!(ablauf(&mut w, false).is_ok());
    assert_eq!(
        w.hinweise,
        ["Hinweis: Reste frueherer Anmeldungen wurden geloescht: 2"]
    );
    let mut w = Attrappe::gut();
    w.reste = Err(Fehler::RestNichtLoeschbar);
    assert_eq!(ablauf(&mut w, false), Err(Fehler::RestNichtLoeschbar));
    assert_eq!(w.schritte, ["reste"]);
    assert_eq!(w.hinweise, Vec::<String>::new());
}

#[test]
fn a_secret_at_the_holder_ends_without_neu_before_the_cli() {
    let mut w = Attrappe::gut();
    w.antworten = vec![Ok(ja(1, true)), Ok(ok_uebergeben())];
    assert_eq!(ablauf(&mut w, false), Err(Fehler::DateiDa));
    assert_eq!(w.schritte, ["reste", "halter"]);

    let mut w = Attrappe::gut();
    w.antworten = vec![Ok(ja(1, true)), Ok(ok_uebergeben())];
    assert!(ablauf(&mut w, true).is_ok());
    assert_eq!(w.schritte, ALLE);
}

#[test]
fn a_holder_that_is_missing_or_refuses_ends_the_run() {
    let mut w = Attrappe::gut();
    w.antworten = vec![Err(Fehler::HalterFehlt)];
    assert_eq!(ablauf(&mut w, false), Err(Fehler::HalterFehlt));
    assert_eq!(w.schritte, ["reste", "halter"]);

    let mut w = Attrappe::gut();
    w.antworten = vec![Ok(
        br#"{"art":"antwort","code":"halter.peer","fassung":1,"grund":"Aufrufer nicht zugelassen","id":1,"ok":false}"#
            .to_vec(),
    )];
    assert_eq!(ablauf(&mut w, false), Err(Fehler::HalterAbgelehnt));
    assert_eq!(w.schritte, ["reste", "halter"]);

    // a refused hand-over: the throw-away home goes, the real home is not checked
    let mut w = Attrappe::gut();
    w.antworten = vec![
        Ok(ja(1, false)),
        Ok(br#"{"art":"antwort","code":"halter.intern","fassung":1,"grund":"intern","id":2,"ok":false}"#.to_vec()),
    ];
    assert_eq!(ablauf(&mut w, false), Err(Fehler::HalterAbgelehnt));
    assert_eq!(w.schritte, ALLE[..9]);

    let mut w = Attrappe::gut();
    w.antworten = vec![Ok(ja(1, false)), Err(Fehler::HalterFehlt)];
    assert_eq!(ablauf(&mut w, false), Err(Fehler::HalterFehlt));
    assert_eq!(w.schritte, ALLE[..9]);
}

#[test]
fn without_a_cli_or_a_home_nothing_starts() {
    let mut w = Attrappe::gut();
    w.cli = None;
    assert_eq!(ablauf(&mut w, false), Err(Fehler::CliFehlt));
    assert_eq!(w.schritte, ["reste", "halter", "cli"]);

    let mut w = Attrappe::gut();
    w.heim = Err(Fehler::HeimNichtAnlegbar);
    assert_eq!(ablauf(&mut w, false), Err(Fehler::HeimNichtAnlegbar));
    assert_eq!(w.schritte, ["reste", "halter", "cli", "heim"]);
}

#[test]
fn every_error_after_the_home_was_made_deletes_it_and_hands_nothing_over() {
    let ohne_uebergabe = ["reste", "halter", "cli", "heim", "login", "loeschen"];
    for fehler in [Fehler::LoginAbgebrochen, Fehler::Signal(2)] {
        let mut w = Attrappe::gut();
        w.login = Err(fehler);
        assert_eq!(ablauf(&mut w, false), Err(fehler));
        assert_eq!(w.schritte, ohne_uebergabe);
        assert_eq!(w.anfragen.len(), 1);
    }

    let mut w = Attrappe::gut();
    w.config = Err(Fehler::KeinToken);
    assert_eq!(ablauf(&mut w, false), Err(Fehler::KeinToken));
    assert_eq!(
        w.schritte,
        [
            "reste", "halter", "cli", "heim", "login", "config", "loeschen"
        ]
    );

    let mut w = Attrappe::gut();
    w.config = Ok(config(&format!(
        "{}{}",
        ["gh", "p_"].concat(),
        "a".repeat(36)
    )));
    assert_eq!(ablauf(&mut w, false), Err(Fehler::FormFalsch));
    assert_eq!(w.anfragen.len(), 1);
    assert_eq!(w.schritte.last(), Some(&"loeschen"));

    // a console event after the login and before the hand-over: no hand-over
    let mut w = Attrappe::gut();
    w.signal = Some(15);
    assert_eq!(ablauf(&mut w, false), Err(Fehler::Signal(15)));
    assert_eq!(
        w.schritte,
        [
            "reste", "halter", "cli", "heim", "login", "config", "signal", "loeschen"
        ]
    );
    assert_eq!(w.anfragen.len(), 1);
}

#[test]
fn a_login_in_the_real_home_is_found_after_the_hand_over() {
    let mut w = Attrappe::gut();
    w.echt = Err(Fehler::EchteAnmeldung);
    assert_eq!(ablauf(&mut w, false), Err(Fehler::EchteAnmeldung));
    assert_eq!(w.schritte, ALLE);
    assert_eq!(w.anfragen.len(), 2);
}

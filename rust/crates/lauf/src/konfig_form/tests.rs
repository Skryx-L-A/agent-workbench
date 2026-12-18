//! Tests of the pure parts of step 3: the Windows form of the own configuration (every key, every path), the place under
//! Windows and the limits.

use std::io::Cursor;
use std::path::PathBuf;

use super::*;

/// The keys of the own configuration with a valid Windows value each, in JSON.
const FELDER: [(&str, &str); 15] = [
    ("fassung", "1"),
    (
        "einstellungen",
        r#""C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\einstellungen.json""#,
    ),
    ("vault", r#""C:\\heim\\beispiel\\vault""#),
    (
        "protokoll",
        r#""C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\protokoll""#,
    ),
    (
        "zustand",
        r#""C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\zustand""#,
    ),
    (
        "laufzeit",
        r#""C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\laufzeit""#,
    ),
    (
        "sitzungen",
        r#""C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\sitzungen""#,
    ),
    (
        "gespraeche",
        r#""C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\gespraeche""#,
    ),
    ("heim", r#""C:\\heim\\beispiel""#),
    ("path", r#""C:\\Windows\\System32;C:\\Windows""#),
    (
        "programme",
        r#"{"rangkern":"C:\\Programme\\Werkbank\\rangkern.exe","modellweg":"C:\\Programme\\Werkbank\\werkbank-modellweg.exe","kind":"C:\\Programme\\Werkbank\\werkbank-lauf-kind.exe","such_mcp":"C:\\Programme\\Werkbank\\such-mcp.exe","weiter":"C:\\Programme\\Werkbank\\einschluss-weiter.exe"}"#,
    ),
    (
        "harness",
        r#"{"pi":"C:\\Programme\\Werkbank\\pi\\cli.js","copilot":"C:\\Programme\\Werkbank\\copilot.exe"}"#,
    ),
    ("programmordner", r#"["C:\\Programme\\Werkbank"]"#),
    (
        "schluessel",
        r#"{"lokal":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\k\\lokal"}"#,
    ),
    ("ca_zulassung", r#""offen""#),
];

/// The text of [`FELDER`] without the key `ohne`, with the value of `ersatz` for its key and with the extra pair `dazu`.
fn text(ohne: Option<&str>, ersatz: Option<(&str, &str)>, dazu: Option<(&str, &str)>) -> String {
    let mut teile: Vec<String> = FELDER
        .iter()
        .filter(|(k, _)| Some(*k) != ohne)
        .map(|(k, v)| {
            let v = match ersatz {
                Some((e, w)) if e == *k => w,
                _ => v,
            };
            format!("\"{k}\":{v}")
        })
        .collect();
    if let Some((k, v)) = dazu {
        teile.push(format!("\"{k}\":{v}"));
    }
    format!("{{{}}}", teile.join(","))
}

fn gut() -> String {
    text(None, None, None)
}

#[test]
fn a_valid_windows_configuration_is_read_into_its_fields() {
    let k = lesen_text_windows(gut().as_bytes()).expect("valid");
    assert_eq!(
        k.einstellungen,
        PathBuf::from(r"C:\heim\beispiel\AppData\Local\agent-workbench\einstellungen.json")
    );
    assert_eq!(k.heim, PathBuf::from(r"C:\heim\beispiel"));
    assert_eq!(
        k.programme.kind,
        PathBuf::from(r"C:\Programme\Werkbank\werkbank-lauf-kind.exe")
    );
    assert_eq!(k.harness.len(), 2);
    assert_eq!(k.programmordner, [PathBuf::from(r"C:\Programme\Werkbank")]);
    assert_eq!(
        k.schluessel.get("lokal"),
        Some(&PathBuf::from(
            r"C:\heim\beispiel\AppData\Local\agent-workbench\k\lokal"
        ))
    );
    assert_eq!(k.path, r"C:\Windows\System32;C:\Windows");
    assert_eq!(k.ca_zulassung, "offen");
    assert_eq!(k.bwrap, None);
    assert_eq!(k.ohne_fortsetzen, Vec::<String>::new());
}

#[test]
fn the_wait_for_ready_is_a_key_of_the_test_build_only_and_has_bounds() {
    assert_eq!(
        lesen_text_windows(gut().as_bytes()).map(|k| k.bereit_frist),
        Some(None),
        "without the key the fixed limit"
    );
    for (wert, ms) in [
        ("10000", Some(10_000)),
        ("60000", Some(60_000)),
        ("120000", Some(120_000)),
        ("9999", None),
        ("120001", None),
        ("0", None),
        ("-1", None),
        ("60000.0", None),
        ("\"60000\"", None),
        ("18446744073709551616", None),
    ] {
        let k = lesen_text_windows(text(None, None, Some(("bereit_frist_ms", wert))).as_bytes());
        // the delivered build refuses the key with every value
        let erwartet = ms
            .filter(|_| cfg!(feature = "pruefbau"))
            .map(std::time::Duration::from_millis);
        assert_eq!(k.as_ref().and_then(|k| k.bereit_frist), erwartet, "{wert}");
        assert_eq!(k.is_some(), erwartet.is_some(), "{wert}");
    }
}

/// The key `opencode_sha256` of `gate` exists in the test build only (`cfg(test)`, feature `pruefbau`; the delivered build has
/// neither the field nor the key and refuses it as unknown) and wants the form of a sha256; without it the fixed sum of the code
/// holds.
#[test]
fn the_sum_of_opencode_is_a_key_of_the_test_build_only() {
    let gate = |dazu: &str| {
        format!(
            r#"{{"programm":"C:\\G\\gate.exe","copilot_policy":"C:\\G\\p.json","pi":"C:\\G\\pi.js","pi_sha256":"{}","opencode":"C:\\G\\oc.js"{dazu}}}"#,
            "0".repeat(64)
        )
    };
    let lesen = |g: &str| lesen_text_windows(text(None, None, Some(("gate", g))).as_bytes());
    let ohne = lesen(&gate("")).expect("valid");
    assert_eq!(ohne.gate.opencode_sha256, None);
    assert_eq!(ohne.gate.opencode_soll(), crate::gate::OPENCODE_SHA256);
    let eins = "1".repeat(64);
    let mit = lesen(&gate(&format!(r#","opencode_sha256":"{eins}""#))).expect("test build");
    assert_eq!(mit.gate.opencode_soll(), eins);
    for falsch in [
        r#""1""#.to_owned(),
        format!(r#""{}""#, "A".repeat(64)),
        format!(r#""{}""#, "1".repeat(65)),
        "1".to_owned(),
    ] {
        assert!(
            lesen(&gate(&format!(r#","opencode_sha256":{falsch}"#))).is_none(),
            "{falsch}"
        );
    }
}

/// The key `ausfuhrtor` (contract 1, section "Eigener Git-Ordner des Agenten"): optional, with the text `hookordner` as
/// written (step 6g checks it), `konto` only in the test build; every other key or form is refused.
#[test]
fn the_key_of_the_export_gate_is_optional_and_closed() {
    let lesen = |a: &str| lesen_text_windows(text(None, None, Some(("ausfuhrtor", a))).as_bytes());
    assert_eq!(
        lesen_text_windows(gut().as_bytes())
            .expect("valid")
            .ausfuhrtor,
        None
    );
    assert_eq!(
        lesen(r#"{"hookordner":"C:\\G\\hooks"}"#)
            .expect("valid")
            .ausfuhrtor,
        Some(Ausfuhrtor {
            hookordner: r"C:\G\hooks".to_owned(),
            konto: None
        })
    );
    // the reader takes the text as written; step 6g refuses one that is no absolute path
    assert_eq!(
        lesen(r#"{"hookordner":"hooks"}"#)
            .expect("valid")
            .ausfuhrtor
            .map(|a| a.hookordner),
        Some("hooks".to_owned())
    );
    let mit_konto = lesen(r#"{"hookordner":"C:\\G\\hooks","konto":1001}"#);
    assert_eq!(
        mit_konto.and_then(|k| k.ausfuhrtor).and_then(|a| a.konto),
        cfg!(feature = "pruefbau").then_some(1001)
    );
    for falsch in [
        "{}",
        r#"{"hookordner":1}"#,
        r#"{"hookordner":"C:\\G\\hooks","weiter":"x"}"#,
        r#"{"hookordner":"C:\\G\\hooks","konto":"1001"}"#,
        r#"{"hookordner":"C:\\G\\hooks","konto":-1}"#,
        r#""C:\\G\\hooks""#,
    ] {
        assert!(lesen(falsch).is_none(), "{falsch}");
    }
}

#[test]
fn every_missing_key_is_refused() {
    for (k, _) in FELDER {
        let t = text(Some(k), None, None);
        assert_eq!(lesen_text_windows(t.as_bytes()), None, "{k}");
    }
    for p in ["rangkern", "modellweg", "kind", "such_mcp", "weiter"] {
        let t = gut().replacen(&format!("\"{p}\":"), "\"anders\":", 1);
        assert_ne!(t, gut(), "{p}");
        assert_eq!(lesen_text_windows(t.as_bytes()), None, "programme.{p}");
    }
}

#[test]
fn every_unknown_key_is_refused() {
    for dazu in [
        ("unbekannt", "1"),
        ("bwrap", r#""C:\\Programme\\bwrap.exe""#),
        ("ohne_fortsetzen", "[]"),
        ("bereit_frist_ms", "60000"),
    ] {
        let t = text(None, None, Some(dazu));
        // the three keys of the test build are known only there
        let erwartet = cfg!(feature = "pruefbau") && dazu.0 != "unbekannt";
        assert_eq!(
            lesen_text_windows(t.as_bytes()).is_some(),
            erwartet,
            "{dazu:?}"
        );
    }
    let t = gut().replacen("\"weiter\":", "\"neu\":\"C:\\\\x\",\"weiter\":", 1);
    assert_eq!(lesen_text_windows(t.as_bytes()), None, "programme.neu");
}

/// A path without the Windows form, in every key that holds a path.
const SCHLECHTE_PFADE: [&str; 9] = [
    r#""/srv/beispiel/e.json""#,
    r#""\\\\server\\freigabe\\e.json""#,
    r#""\\\\?\\C:\\heim\\e.json""#,
    r#""C:\\""#,
    r#""C:heim""#,
    r#""heim\\relativ""#,
    r#""C:\\heim\\..\\e.json""#,
    r#""C:\\heim\\datei:strom""#,
    r#""C:\\heim\\""#,
];

#[test]
fn every_path_without_the_windows_form_is_refused() {
    let pfadschluessel = [
        "einstellungen",
        "vault",
        "protokoll",
        "zustand",
        "laufzeit",
        "sitzungen",
        "gespraeche",
        "heim",
    ];
    for k in pfadschluessel {
        for p in SCHLECHTE_PFADE {
            let t = text(None, Some((k, p)), None);
            assert_eq!(lesen_text_windows(t.as_bytes()), None, "{k} {p}");
        }
    }
    for p in SCHLECHTE_PFADE {
        for (k, v) in [
            (
                "programme",
                format!(
                    r#"{{"rangkern":{p},"modellweg":"C:\\m","kind":"C:\\k","such_mcp":"C:\\s","weiter":"C:\\w"}}"#
                ),
            ),
            ("harness", format!(r#"{{"pi":{p}}}"#)),
            ("programmordner", format!("[{p}]")),
            ("schluessel", format!(r#"{{"lokal":{p}}}"#)),
        ] {
            let t = text(None, Some((k, &v)), None);
            assert_eq!(lesen_text_windows(t.as_bytes()), None, "{k} {p}");
        }
    }
    // the counter probe: the same replacement with a Windows path is read
    let t = text(None, Some(("programmordner", r#"["C:\\a","D:\\b"]"#)), None);
    assert!(lesen_text_windows(t.as_bytes()).is_some());
}

#[test]
fn every_wrong_value_is_refused() {
    for (k, v) in [
        ("fassung", "2"),
        ("fassung", r#""1""#),
        ("einstellungen", "1"),
        ("path", r#""""#),
        ("path", r#""C:\\a\nC:\\b""#),
        ("path", "[]"),
        ("programme", "[]"),
        ("harness", r#"{"anderer":"C:\\x"}"#),
        ("harness", r#"{"pi":1}"#),
        ("programmordner", r#""C:\\x""#),
        ("schluessel", r#"{"Kein Schluessel":"C:\\x"}"#),
        ("ca_zulassung", r#""vielleicht""#),
        ("ca_zulassung", "true"),
    ] {
        let t = text(None, Some((k, v)), None);
        assert_eq!(lesen_text_windows(t.as_bytes()), None, "{k} {v}");
    }
    for schlecht in ["", "[]", "{", "null", "{\"fassung\":1}"] {
        assert_eq!(
            lesen_text_windows(schlecht.as_bytes()),
            None,
            "{schlecht:?}"
        );
    }
}

#[test]
fn each_harness_of_the_table_is_read() {
    for h in ["claude", "copilot", "pi", "opencode"] {
        let t = text(
            None,
            Some(("harness", &format!(r#"{{"{h}":"C:\\x\\{h}.exe"}}"#))),
            None,
        );
        assert!(lesen_text_windows(t.as_bytes()).is_some(), "{h}");
    }
}

#[test]
fn the_two_rules_of_a_path_do_not_mix() {
    // the Windows text under the Unix rule, and a Unix text under the Windows rule
    assert_eq!(lesen_text(gut().as_bytes(), crate::ordner_form), None);
    let unix = text(None, Some(("heim", r#""/srv/beispiel/heim""#)), None);
    assert_eq!(lesen_text_windows(unix.as_bytes()), None);
    assert!(lesen_text(gut().as_bytes(), winpfad::ist_windows_pfad).is_some());
}

#[test]
fn the_place_under_windows_is_one_folder_per_sid() {
    let sid = "S-1-5-21-11-22-33-1001";
    assert_eq!(
        ordner_windows(r"C:\ProgramData", sid).as_deref(),
        Some(r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-11-22-33-1001")
    );
    assert_eq!(ORDNER_WINDOWS, r"agent-workbench\lauf");
    assert_eq!(KONFIG_NAME, "lauf.json");
    assert_eq!(VORGABE_NAME, "vorgabe.json");
    assert_eq!(
        datei_windows(r"C:\ProgramData\agent-workbench\lauf\S-1-5-18", KONFIG_NAME),
        PathBuf::from(r"C:\ProgramData\agent-workbench\lauf\S-1-5-18\lauf.json")
    );
    for schlecht in [
        "",
        "S-",
        "S-1-5-21-x",
        "S-1-5\\..",
        "s-1-5-18",
        "S-1-5-18\\a",
        "..",
        "S-1-5-18 ",
        "1-5-18",
    ] {
        assert_eq!(
            ordner_windows(r"C:\ProgramData", schlecht),
            None,
            "{schlecht:?}"
        );
    }
    for schlecht in [
        "",
        "/var/lib",
        r"\\server\share",
        r"C:\",
        r"C:\ProgramData\",
    ] {
        assert_eq!(ordner_windows(schlecht, "S-1-5-18"), None, "{schlecht:?}");
    }
}

#[test]
fn reading_stops_at_the_limit() {
    for (laenge, gut) in [(0, true), (9, true), (10, true), (11, false), (30, false)] {
        let r = begrenzt_lesen(Cursor::new(vec![b'a'; laenge]), 10);
        assert_eq!(r.map(|t| t.len()), gut.then_some(laenge), "{laenge}");
    }
    assert_eq!(KONFIG_MAX, 65_536);
    assert_eq!(VORGABE_MAX, 65_536);
    assert_eq!(EINST_LESEN_MAX, 65_537);
}

struct Kaputt;

impl Read for Kaputt {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("kaputt"))
    }
}

#[test]
fn a_source_that_fails_is_no_text() {
    assert_eq!(begrenzt_lesen(Kaputt, 10), None);
    assert_eq!(einstellungen_aus(Kaputt).err(), Some(Fehler::EinstUnlesbar));
}

#[test]
fn the_settings_are_checked_after_contract_2() {
    let f = einstellungen_aus(Cursor::new(b"{}".to_vec())).err();
    assert!(matches!(f, Some(Fehler::Einst(_))), "{f:?}");
    assert_eq!(f.as_ref().map(Fehler::exitcode), Some(78));
    assert!(
        f.as_ref().is_some_and(|f| f.code().starts_with("einst.")),
        "{f:?}"
    );
    // a valid file comes back with its bytes
    let g = einstellungen_aus(Cursor::new(EINST.as_bytes().to_vec())).expect("contract 2");
    assert_eq!(g.bytes, EINST.as_bytes());
    assert_eq!(
        g.einst,
        einstellungen::lesen(EINST.as_bytes()).expect("same")
    );
}

/// A settings file of version 1 that passes contract 2.
const EINST: &str = r#"{"fassung":1,"klassen":["public","internal"],"vorgabestufe":"internal","routen":[{"schluessel":"copilot","art":"cloud","klasse":"internal"}],"kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// A source that counts the bytes it hands out.
struct Zaehler<'a> {
    quelle: Cursor<Vec<u8>>,
    gegeben: &'a std::cell::Cell<usize>,
}

impl Read for Zaehler<'_> {
    fn read(&mut self, puffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.quelle.read(puffer)?;
        self.gegeben.set(self.gegeben.get() + n);
        Ok(n)
    }
}

/// `EINST` with spaces after the value up to `laenge` bytes (whitespace after the value is allowed by contract 2).
fn aufgefuellt(laenge: usize) -> Vec<u8> {
    let mut t = EINST.as_bytes().to_vec();
    t.resize(laenge, b' ');
    t
}

#[test]
fn the_bytes_are_exactly_the_bytes_read_also_at_the_limit() {
    let grenze = usize::try_from(EINST_LESEN_MAX).expect("limit");
    // the largest file contract 2 takes: one byte below the read limit, read once and returned whole
    for laenge in [EINST.len(), grenze - 2, grenze - 1] {
        let gegeben = std::cell::Cell::new(0);
        let quelle = Zaehler {
            quelle: Cursor::new(aufgefuellt(laenge)),
            gegeben: &gegeben,
        };
        let g = einstellungen_aus(quelle).expect("contract 2");
        assert_eq!(g.bytes, aufgefuellt(laenge), "{laenge}");
        assert_eq!(gegeben.get(), laenge, "{laenge}: read once");
    }
    // at the read limit and above it the source is cut at the limit and stage 1 refuses it
    for laenge in [grenze, grenze + 1, grenze + 1000] {
        let gegeben = std::cell::Cell::new(0);
        let quelle = Zaehler {
            quelle: Cursor::new(aufgefuellt(laenge)),
            gegeben: &gegeben,
        };
        let f = einstellungen_aus(quelle).err();
        assert_eq!(
            f.as_ref().map(Fehler::code),
            Some("einst.zu_gross"),
            "{laenge}"
        );
        assert_eq!(gegeben.get(), grenze, "{laenge}: not more than the limit");
    }
}

/// The program of the tool cell is a key of the test build only (`zelle`, like `bwrap`): read there as a path, refused
/// in the delivered build; without it the field is empty and the profile keeps the fixed path of the package.
#[test]
fn the_cell_is_a_key_of_the_test_build_only() {
    assert_eq!(
        lesen_text_windows(gut().as_bytes()).expect("valid").zelle,
        None
    );
    let t = text(
        None,
        None,
        Some(("zelle", r#""C:\\Programme\\werkbank-zelle.exe""#)),
    );
    let k = lesen_text_windows(t.as_bytes());
    if cfg!(feature = "pruefbau") {
        assert_eq!(
            k.expect("valid in the test build").zelle,
            Some(PathBuf::from(r"C:\Programme\werkbank-zelle.exe"))
        );
        let falsch = text(None, None, Some(("zelle", "1")));
        assert!(lesen_text_windows(falsch.as_bytes()).is_none());
    } else {
        assert!(k.is_none());
    }
}

/// Under Windows `programme.weiter` is optional (decision of the orchestrator, 11.12.2026: the package delivers no forwarder): a
/// file without it is read, with the empty path in the field; a file with it is read and checked as before.
#[test]
fn under_windows_the_forwarder_is_optional() {
    let ohne = gut().replacen(
        r#","weiter":"C:\\Programme\\Werkbank\\einschluss-weiter.exe""#,
        "",
        1,
    );
    assert_ne!(ohne, gut());
    let k = lesen_text_windows(ohne.as_bytes()).expect("without weiter");
    assert_eq!(k.programme.weiter, PathBuf::new());
    assert_eq!(
        lesen_text_windows(gut().as_bytes()).map(|k| k.programme.weiter),
        Some(PathBuf::from(
            r"C:\Programme\Werkbank\einschluss-weiter.exe"
        ))
    );
    // a key that is there keeps its check
    let schlecht = gut().replacen(
        r#""C:\\Programme\\Werkbank\\einschluss-weiter.exe""#,
        r#""weiter\\relativ""#,
        1,
    );
    assert_ne!(schlecht, gut());
    assert_eq!(lesen_text_windows(schlecht.as_bytes()), None);
    // counter-check: the common reader (the Unix order) still requires the key, with the same rule for a path
    assert_eq!(lesen_text(ohne.as_bytes(), winpfad::ist_windows_pfad), None);
    assert!(lesen_text(gut().as_bytes(), winpfad::ist_windows_pfad).is_some());
}

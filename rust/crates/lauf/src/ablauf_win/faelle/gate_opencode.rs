//! The gate of `opencode` under Windows (contract `gate`, section 8, row "opencode, Windows"; decision of the orchestrator,
//! 16.12.2026): the gate program and the shell of the product folder are checked before any file, the shell with its fixed
//! sha256, and the shell stands as the only plugin in `OPENCODE_CONFIG_CONTENT`. Stand bis 16.12.2026: opencode started under
//! Windows without its shell.

use std::path::Path;

use super::{
    AC_SID, Attrappe, Fall, GATE, KIND, MODELLWEG, RANGKERN, START, freigaben_ruf, lauf,
    modellweg_ruf, opencode, opencode_konfig_im_starter, os, sockel, such_ruf, such_soll,
};
use crate::fehler::Fehler;

/// The shell of `opencode` in the product folder of the test: two parents above `programme.kind`.
pub(super) const HUELLE_OC: &str = r"C:\Programme\lib\gate\opencode\wb-gate.js";

/// The `file` URL of [`HUELLE_OC`] in the key `plugin`.
pub(super) const PLUGIN_URL: &str = "file:///C:/Programme/lib/gate/opencode/wb-gate.js";

/// Whether the configuration `wert` of opencode names exactly the shell of the gate as its only plugin.
pub(super) fn plugin_gesetzt(wert: &serde_json::Value) -> bool {
    wert["plugin"] == serde_json::json!([PLUGIN_URL])
}

/// The checks of the gate of a valid `opencode` start, in order: the gate program, the shell, its sum.
pub(super) fn gate_pruefungen_soll() -> Vec<String> {
    vec![
        format!("programm {GATE}"),
        format!("programm {HUELLE_OC}"),
        format!("summe {HUELLE_OC}"),
    ]
}

/// Without its gate an `opencode` start ends in step 8 with 69 `lauf.harness_fehlt` (`schritt=8.harness`, finding 6 of the
/// review of 16.12.2026; alt: the line was not checked) before the places and before any file; both helpers end and no starter
/// starts. The cases: the gate program missing, the shell missing, the shell a reparse point (the stand-in's own state
/// `umgelenkt`, answered as `sys::windows` answers a junction: no regular file and no sum; finding 8 of the review: alt: the case
/// set the same state as "huelle fehlt"), the shell without a sum (it cannot be read on its handle, as a shell that became a
/// reparse point after `programm_da`: `regulaer_lesen` refuses it on the handle) and with another sum. Counter probe: the
/// unchanged start runs to the starter.
#[test]
fn opencode_without_its_gate_ends_as_harness_missing_before_any_file() {
    let faelle: [Fall<'_>; 5] = [
        ("gate fehlt", &|s| s.fehlt.push(GATE.to_owned())),
        ("huelle fehlt", &|s| s.fehlt.push(HUELLE_OC.to_owned())),
        ("huelle reparse-punkt", &|s| {
            s.umgelenkt.push(HUELLE_OC.to_owned());
        }),
        ("summe fehlt", &|s| {
            s.summen.remove(HUELLE_OC);
        }),
        ("summe anders", &|s| {
            s.summen.insert(
                HUELLE_OC.to_owned(),
                crate::gate::PI_HUELLE_SHA256.to_owned(),
            );
        }),
    ];
    for (name, anpassen) in faelle {
        let mut s = Attrappe::bis_zum_starter(&opencode());
        anpassen(&mut s);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::HarnessFehlt, "{name}");
        assert_eq!(
            (f.exitcode(), f.code(), f.zeile()),
            (
                69,
                "lauf.harness_fehlt",
                "lauf.harness_fehlt: Harness nicht startbar (schritt=8.harness)\n".to_owned()
            ),
            "{name}"
        );
        // the shell that is a reparse point: the stand-in has it, so it differs from a missing shell, and the check of the
        // start stops at it before its sum
        if name == "huelle reparse-punkt" {
            assert!(s.umgelenkt.contains(&HUELLE_OC.to_owned()));
            assert_eq!(s.fehlt, Vec::<String>::new());
            assert_eq!(
                s.pruefungen.borrow().last(),
                Some(&format!("programm {HUELLE_OC}")),
                "{name}"
            );
            // read on its handle it has no sum either, although the right sum stands for its path
            assert!(s.summen.contains_key(HUELLE_OC), "{name}");
            assert_eq!(
                super::super::sitzung::SitzungSystem::summe(&s, Path::new(HUELLE_OC)),
                None,
                "{name}"
            );
        }
        assert_eq!(
            s.sitzung(),
            [
                freigaben_ruf(super::ARBEIT_PROGRAMM),
                format!("fenster {AC_SID}"),
                such_ruf(),
                modellweg_ruf(),
                format!("{MODELLWEG} zu"),
                format!("{RANGKERN} zu"),
            ],
            "{name}"
        );
        assert_eq!(s.dateien(), Vec::<String>::new(), "{name}");
        // the program of opencode is not opened: the gate comes first
        assert_eq!(s.griffe.borrow().len(), 0, "{name}");
        assert_eq!(
            s.spur().last().map(String::as_str),
            Some("zeile 69 lauf.harness_fehlt\n"),
            "{name}"
        );
    }
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        super::Ende::Agent(0)
    );
    assert!(plugin_gesetzt(&opencode_konfig_im_starter(&s)));
}

/// Counter probe of the plugin: the configuration as `umgebung` builds it without the gate (`opencode_konfig`) has no key
/// `plugin`, so [`plugin_gesetzt`] is false for it and the check of the start would be red if the plugin were missing; with
/// `opencode_mit_plugin` it holds, and the rest of the configuration stays byte for byte.
#[test]
fn the_check_of_the_plugin_is_red_without_the_plugin() {
    let schein = super::schein();
    let ohne =
        super::super::uebergabe::opencode_konfig("qwen3:8b", None, 40001, &schein, &such_soll())
            .expect("value of the test");
    let wert: serde_json::Value = serde_json::from_str(&ohne).expect("JSON");
    assert!(!plugin_gesetzt(&wert));
    let mit = super::super::uebergabe::opencode_mit_plugin(&ohne, PLUGIN_URL).expect("plugin");
    let mut wert_mit: serde_json::Value = serde_json::from_str(&mit).expect("JSON");
    assert!(plugin_gesetzt(&wert_mit));
    wert_mit
        .as_object_mut()
        .expect("an object")
        .remove("plugin");
    assert_eq!(wert_mit, wert);
    // a second plugin never comes in, and a text that is no object takes none
    assert_eq!(
        super::super::uebergabe::opencode_mit_plugin(&mit, PLUGIN_URL),
        None
    );
    assert_eq!(
        super::super::uebergabe::opencode_mit_plugin("[]", PLUGIN_URL),
        None
    );
}

/// `opencode_gate_pruefen` checks only `opencode`, in the order of [`gate_pruefungen_soll`], and gives the URL of the shell;
/// every other harness: no check, `None`.
#[test]
fn only_opencode_checks_the_gate_of_opencode() {
    for (harness, gerufen) in [
        ("opencode", true),
        ("pi", false),
        ("copilot", false),
        ("claude", false),
    ] {
        let s = Attrappe::bis_zum_starter(&opencode());
        assert_eq!(
            super::super::sitzung::opencode_gate_pruefen(&s, harness, Path::new(KIND)),
            Ok(gerufen.then(|| PLUGIN_URL.to_owned())),
            "{harness}"
        );
        let soll = if gerufen {
            gate_pruefungen_soll()
        } else {
            Vec::new()
        };
        assert_eq!(s.pruefungen.borrow().clone(), soll, "{harness}");
    }
}

/// The way back of the plugin (finding 7 of the review of 16.12.2026): when the configuration of `opencode` takes no plugin, as
/// for a model named exactly `plugin`, whose name then stands as the key `"plugin"` among its models (`opencode_mit_plugin` gives
/// `None`), the start ends after the files of step 8 with 69 `lauf.harness_fehlt` (`schritt=8.harness`) and no starter. Every
/// entry made below `sitzungen` goes again, the tree of the session folder last, so no file stays. Counter probe: the model of the
/// other cases reaches the starter with the plugin (`opencode_without_its_gate_ends_as_harness_missing_before_any_file`).
#[test]
fn a_configuration_without_room_for_the_plugin_ends_with_69_and_leaves_no_file() {
    use super::super::uebergabe::{opencode_konfig, opencode_mit_plugin};
    let schein = super::schein();
    let such = such_soll();
    let konfig = opencode_konfig("plugin", None, 40001, &schein, &such);
    let konfig = konfig.expect("value of the test");
    assert!(konfig.contains("\"plugin\""), "{konfig}");
    assert_eq!(opencode_mit_plugin(&konfig, PLUGIN_URL), None);
    let start = super::start_win("opencode", "plugin", "lokal-beispiel");
    // the local route of the test with the model `plugin`
    let einst = super::EINST.replacen(r#""modell":"qwen3:8b""#, r#""modell":"plugin""#, 1);
    assert_ne!(einst, super::EINST);
    let mut s = Attrappe::bis_zum_starter(&start);
    let bytes = einst.into_bytes();
    s.verwaltet
        .insert(super::VORGABE.to_owned(), Ok(Some(bytes.clone())));
    s.einst.insert(super::EINST_PFAD.to_owned(), Some(bytes));
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::HarnessFehlt);
    assert_eq!(
        (f.exitcode(), f.zeile()),
        (
            69,
            "lauf.harness_fehlt: Harness nicht startbar (schritt=8.harness)\n".to_owned()
        )
    );
    let sitzung = s.sitzung();
    assert!(
        !sitzung.iter().any(|z| z.starts_with("starter ")),
        "{sitzung:?}"
    );
    // the files were made (so the way back ran, not an earlier check), and each of them goes again
    let dateien = super::ohne_nach(s.dateien());
    let gemacht: Vec<&str> = dateien
        .iter()
        .map(String::as_str)
        .filter_map(gemachter_pfad)
        .collect();
    assert!(gemacht.contains(&super::KONFIG_T), "{dateien:?}");
    for p in &gemacht {
        assert!(
            dateien.contains(&format!("entfernen {p}")),
            "{p}: {dateien:?}"
        );
    }
    let ordner = format!("sitzungsordner {}", super::SITZUNG_T);
    assert_eq!(dateien.first(), Some(&ordner));
    let baum = format!("baum {}", super::SITZUNG_T);
    assert_eq!(dateien.last(), Some(&baum));
}

/// The path of an entry the stand-in made (`leser`, `schreiber`, `konfig`); `None` for every other line.
fn gemachter_pfad(zeile: &str) -> Option<&str> {
    let (art, rest) = zeile.split_once(' ')?;
    match art {
        "leser" | "schreiber" | "konfig" => rest.split(' ').next(),
        _ => None,
    }
}

/// The `file` URL of a Windows path: `\` becomes `/`, a space and every byte outside the plain set are percent-encoded, the
/// drive keeps its `:`; every other form has none.
#[test]
fn the_file_url_of_a_windows_path() {
    use super::super::uebergabe::datei_url;
    assert_eq!(
        datei_url(r"C:\Program Files\Werkbank\lib\gate\opencode\wb-gate.js").as_deref(),
        Some("file:///C:/Program%20Files/Werkbank/lib/gate/opencode/wb-gate.js")
    );
    assert_eq!(
        datei_url(r"D:\a#b\c%d\ü.js").as_deref(),
        Some("file:///D:/a%23b/c%25d/%C3%BC.js")
    );
    for falsch in [
        "",
        r"C:",
        r"C:\",
        r"C:a\b.js",
        r"\\?\C:\a.js",
        r"\\server\share\a.js",
        r"\a.js",
        "/usr/lib/a.js",
        r"C:\a\..\b.js",
        r"C:\a\.\b.js",
        r"C:\a\\b.js",
        r"1:\a.js",
    ] {
        assert_eq!(datei_url(falsch), None, "{falsch}");
    }
}

/// The sha256 of the shell of `opencode` is that of its source file and that of its line in the positive list of the Windows
/// package (`eigen:huellen/opencode/wb-gate.js:<sha256>`); a changed shell without a new value fails here, not at a start.
#[test]
fn the_sha256_of_the_opencode_shell_is_that_of_its_file_and_of_the_windows_list() {
    use super::super::uebergabe::OPENCODE_HUELLE_SHA256;
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let quelle = wurzel.join("huellen").join("opencode").join("wb-gate.js");
    let inhalt = std::fs::read(&quelle).unwrap_or_else(|e| panic!("{}: {e}", quelle.display()));
    assert_eq!(formate::kette::sha256_hex(&inhalt), OPENCODE_HUELLE_SHA256);
    let pfad = wurzel
        .join("paket")
        .join("windows-x64")
        .join("lieferumfang.txt");
    let text = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    let zeilen: Vec<&str> = text
        .lines()
        .filter(|z| !z.starts_with('#') && z.contains("eigen:huellen/opencode/wb-gate.js:"))
        .collect();
    assert_eq!(
        zeilen,
        [format!(
            "daten lib/gate/opencode/wb-gate.js eigen:huellen/opencode/wb-gate.js:{OPENCODE_HUELLE_SHA256}"
        )]
    );
}

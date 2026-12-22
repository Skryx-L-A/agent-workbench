//! Tests of the text form: the round trip, and one case for every refused input.

use super::*;

fn muster(cloud: bool) -> Beschreibung {
    Beschreibung {
        harness: if cloud { "copilot" } else { "claude" }.to_owned(),
        arbeitsordner: PathBuf::from("/srv/beispiel/arbeit"),
        programmordner: vec![
            PathBuf::from("/srv/beispiel/bin"),
            PathBuf::from("/srv/beispiel/lib"),
        ],
        zustand: Zustand {
            host: PathBuf::from("/srv/beispiel/zustand"),
            name: ".claude".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: PathBuf::from("/srv/beispiel/heim"),
        such_socket: PathBuf::from("/srv/beispiel/s/such.sock"),
        modell_socket: (!cloud).then(|| PathBuf::from("/srv/beispiel/s/modell.sock")),
        anfordern_socket: (!cloud).then(|| PathBuf::from("/srv/beispiel/s/anfordern.sock")),
        gate_socket: None,
        mcp_socket: None,
        lokal_weiter: None,
        dateien: Vec::new(),
        daten: Vec::new(),
        cloud: cloud.then(|| Cloud {
            weiterreicher: PathBuf::from("/srv/beispiel/s/weiter.sock"),
            weiter_programm: PathBuf::from("/srv/beispiel/weiter"),
            bundle: PathBuf::from("/srv/beispiel/bundle.pem"),
            verteilung: Verteilung::Arch,
        }),
        paket: None,
        umgebung: Umgebung {
            home: "/srv/beispiel/heim".to_owned(),
            path: "/usr/bin".to_owned(),
            term: "xterm".to_owned(),
            lang: "C.UTF-8".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: vec![PathBuf::from("/srv/beispiel/vault")],
        argv: vec!["/srv/beispiel/bin/h".to_owned(), "--x \"y\"\n".to_owned()],
        marke_vorlader: None,
        git: None,
        system: System::usr_merge(1000),
        zelle_verboten: Vec::new(),
    }
}

fn lesen_mit(text: &str) -> Option<Beschreibung> {
    beschreibung_lesen(text.as_bytes(), System::usr_merge(1000))
}

#[test]
fn the_round_trip_keeps_every_field() {
    for cloud in [false, true] {
        let b = muster(cloud);
        let text = beschreibung_schreiben(&b);
        assert_eq!(lesen_mit(&text), Some(b), "{text}");
    }
}

#[test]
fn the_ubuntu_distribution_round_trips_too() {
    let mut b = muster(true);
    if let Some(c) = b.cloud.as_mut() {
        c.verteilung = Verteilung::Ubuntu;
    }
    let text = beschreibung_schreiben(&b);
    assert!(text.contains("\"ubuntu\""), "{text}");
    assert_eq!(lesen_mit(&text), Some(b));
}

#[test]
fn the_host_part_comes_from_the_caller_and_is_not_in_the_text() {
    let text = beschreibung_schreiben(&muster(false));
    assert!(!text.contains("system"), "{text}");
    let b = beschreibung_lesen(text.as_bytes(), System::usr_merge(42)).expect("reads");
    assert_eq!(b.system.uid, 42);
}

/// `marke_vorlader` is an optional key: absent it is `None`, and it is written only when set; with a path it round
/// trips; any other type is refused.
#[test]
fn the_preloader_of_the_mark_is_an_optional_path() {
    let mut b = muster(false);
    assert!(!beschreibung_schreiben(&b).contains("marke_vorlader"));
    b.marke_vorlader = Some("/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs".into());
    let text = beschreibung_schreiben(&b);
    assert!(
        text.ends_with(",\"marke_vorlader\":\"/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs\"}"),
        "{text}"
    );
    assert_eq!(lesen_mit(&text), Some(b));
    for wert in ["null", "8", "[]", "{}"] {
        let falsch = text.replace("\"/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs\"", wert);
        assert_eq!(lesen_mit(&falsch), None, "{wert}");
    }
}

/// The text with one change: `ersetze` text of the valid base by `durch`.
fn geaendert(ersetze: &str, durch: &str) -> String {
    let basis = beschreibung_schreiben(&muster(false));
    assert!(basis.contains(ersetze), "base lacks {ersetze}: {basis}");
    basis.replacen(ersetze, durch, 1)
}

#[test]
fn not_json_and_wrong_top_level_are_refused() {
    assert_eq!(lesen_mit(""), None);
    assert_eq!(lesen_mit("nicht json"), None);
    assert_eq!(lesen_mit("null"), None);
    assert_eq!(lesen_mit("[]"), None);
    assert_eq!(lesen_mit("\"x\""), None);
    let basis = beschreibung_schreiben(&muster(false));
    assert_eq!(lesen_mit(&format!("{basis} x")), None);
    assert_eq!(lesen_mit(&format!("{basis}{basis}")), None);
    assert_eq!(lesen_mit(&basis[..basis.len() - 1]), None);
}

#[test]
fn an_unknown_key_is_refused_at_every_level() {
    assert_eq!(
        lesen_mit(&geaendert("{\"harness\"", "{\"extra\":1,\"harness\"")),
        None
    );
    assert_eq!(
        lesen_mit(&geaendert("\"name\":", "\"extra\":\"x\",\"name\":")),
        None
    );
    assert_eq!(
        lesen_mit(&geaendert("\"home\":", "\"extra\":\"x\",\"home\":")),
        None
    );
    let wolke = beschreibung_schreiben(&muster(true));
    let mit_extra = wolke.replacen("\"bundle\":", "\"extra\":\"x\",\"bundle\":", 1);
    assert_eq!(lesen_mit(&mit_extra), None);
}

#[test]
fn the_host_field_system_is_an_unknown_key() {
    let text = geaendert(
        "{\"harness\"",
        "{\"system\":{\"uid\":0,\"symlinks\":[],\"ro_binds\":[]},\"harness\"",
    );
    assert_eq!(lesen_mit(&text), None);
}

#[test]
fn a_missing_field_is_refused_for_every_field() {
    let namen = [
        "harness",
        "arbeitsordner",
        "programmordner",
        "zustand",
        "heim",
        "such_socket",
        "modell_socket",
        "anfordern_socket",
        "lokal_weiter",
        "cloud",
        "dateien",
        "umgebung",
        "geschuetzt",
        "argv",
    ];
    for name in namen {
        let basis = beschreibung_schreiben(&muster(false));
        let schluessel = format!("\"{name}\":");
        assert!(basis.contains(&schluessel), "{name}");
        // the key renamed to another one leaves the field missing and adds an unknown key; the check below removes it
        let ohne = basis.replacen(&schluessel, "\"zzz\":", 1);
        assert_eq!(lesen_mit(&ohne), None, "{name}");
    }
}

#[test]
fn a_missing_field_in_a_sub_object_is_refused() {
    let host = "\"host\":\"/srv/beispiel/zustand\",";
    assert_eq!(lesen_mit(&geaendert(host, "")), None);
    assert_eq!(lesen_mit(&geaendert(",\"name\":\".claude\"", "")), None);
    assert_eq!(
        lesen_mit(&geaendert("\"home\":\"/srv/beispiel/heim\",", "")),
        None
    );
    assert_eq!(lesen_mit(&geaendert(",\"tmpdir\":\"/tmp\"", "")), None);
    assert_eq!(lesen_mit(&geaendert("\"path\":\"/usr/bin\",", "")), None);
    assert_eq!(lesen_mit(&geaendert("\"term\":\"xterm\",", "")), None);
    assert_eq!(lesen_mit(&geaendert("\"lang\":\"C.UTF-8\",", "")), None);
    let wolke = beschreibung_schreiben(&muster(true));
    for teil in [
        "\"weiterreicher\":\"/srv/beispiel/s/weiter.sock\",",
        "\"weiter_programm\":\"/srv/beispiel/weiter\",",
        "\"bundle\":\"/srv/beispiel/bundle.pem\",",
        ",\"verteilung\":\"arch\"",
    ] {
        assert!(wolke.contains(teil), "{teil}");
        assert_eq!(lesen_mit(&wolke.replacen(teil, "", 1)), None, "{teil}");
    }
}

#[test]
fn a_wrong_type_is_refused_for_every_field() {
    let faelle = [
        ("\"harness\":\"claude\"", "\"harness\":1"),
        (
            "\"arbeitsordner\":\"/srv/beispiel/arbeit\"",
            "\"arbeitsordner\":null",
        ),
        (
            "\"programmordner\":[\"/srv/beispiel/bin\",\"/srv/beispiel/lib\"]",
            "\"programmordner\":\"/srv/beispiel/bin\"",
        ),
        (
            "\"programmordner\":[\"/srv/beispiel/bin\",\"/srv/beispiel/lib\"]",
            "\"programmordner\":[\"/srv/beispiel/bin\",1]",
        ),
        ("\"zustand\":{", "\"zustand\":[],\"x\":{"),
        ("\"host\":\"/srv/beispiel/zustand\"", "\"host\":2"),
        ("\"name\":\".claude\"", "\"name\":[]"),
        ("\"heim\":\"/srv/beispiel/heim\"", "\"heim\":{}"),
        (
            "\"such_socket\":\"/srv/beispiel/s/such.sock\"",
            "\"such_socket\":3",
        ),
        (
            "\"modell_socket\":\"/srv/beispiel/s/modell.sock\"",
            "\"modell_socket\":4",
        ),
        (
            "\"anfordern_socket\":\"/srv/beispiel/s/anfordern.sock\"",
            "\"anfordern_socket\":4",
        ),
        ("\"cloud\":null", "\"cloud\":[]"),
        ("\"cloud\":null", "\"cloud\":\"x\""),
        ("\"home\":\"/srv/beispiel/heim\"", "\"home\":5"),
        ("\"path\":\"/usr/bin\"", "\"path\":6"),
        ("\"term\":\"xterm\"", "\"term\":7"),
        ("\"lang\":\"C.UTF-8\"", "\"lang\":8"),
        ("\"tmpdir\":\"/tmp\"", "\"tmpdir\":9"),
        (
            "\"geschuetzt\":[\"/srv/beispiel/vault\"]",
            "\"geschuetzt\":[null]",
        ),
        (
            "\"geschuetzt\":[\"/srv/beispiel/vault\"]",
            "\"geschuetzt\":\"x\"",
        ),
        ("\"argv\":[", "\"argv\":[1,"),
        ("\"umgebung\":{", "\"umgebung\":[],\"x\":{"),
    ];
    for (alt, neu) in faelle {
        assert_eq!(lesen_mit(&geaendert(alt, neu)), None, "{alt} -> {neu}");
    }
}

#[test]
fn a_wrong_type_in_the_cloud_object_is_refused() {
    let wolke = beschreibung_schreiben(&muster(true));
    for (alt, neu) in [
        (
            "\"weiterreicher\":\"/srv/beispiel/s/weiter.sock\"",
            "\"weiterreicher\":1",
        ),
        (
            "\"weiter_programm\":\"/srv/beispiel/weiter\"",
            "\"weiter_programm\":1",
        ),
        ("\"bundle\":\"/srv/beispiel/bundle.pem\"", "\"bundle\":1"),
        ("\"verteilung\":\"arch\"", "\"verteilung\":1"),
        ("\"verteilung\":\"arch\"", "\"verteilung\":\"fedora\""),
        ("\"verteilung\":\"arch\"", "\"verteilung\":\"Arch\""),
    ] {
        assert!(wolke.contains(alt), "{alt}");
        assert_eq!(lesen_mit(&wolke.replacen(alt, neu, 1)), None, "{alt}");
    }
}

#[test]
fn a_key_twice_is_refused() {
    assert_eq!(
        lesen_mit(&geaendert(
            "{\"harness\":\"claude\"",
            "{\"harness\":\"claude\",\"harness\":\"claude\""
        )),
        None
    );
}

#[test]
fn the_size_limit_is_checked_before_the_reading() {
    let basis = beschreibung_schreiben(&muster(false));
    assert!(basis.len() < EINGABE_MAX);
    // a valid text padded with white space: at the limit it reads, one byte more is refused
    let mut an_der_grenze = basis.clone();
    an_der_grenze.push_str(&" ".repeat(EINGABE_MAX - basis.len()));
    assert_eq!(an_der_grenze.len(), EINGABE_MAX);
    assert!(lesen_mit(&an_der_grenze).is_some());
    an_der_grenze.push(' ');
    assert_eq!(lesen_mit(&an_der_grenze), None);
}

#[test]
fn an_empty_list_and_a_null_socket_are_allowed() {
    let mut b = muster(false);
    b.programmordner.clear();
    b.geschuetzt.clear();
    b.modell_socket = None;
    let text = beschreibung_schreiben(&b);
    assert_eq!(lesen_mit(&text), Some(b));
}

fn mit_dateien() -> Beschreibung {
    let mut b = muster(false);
    b.harness = "pi".to_owned();
    b.lokal_weiter = Some(PathBuf::from("/srv/beispiel/weiter"));
    b.dateien = vec![Datei {
        quelle: PathBuf::from("/srv/beispiel/s/models.json"),
        ziel: PathBuf::from("/srv/beispiel/heim/.pi/agent/models.json"),
    }];
    b
}

#[test]
fn the_files_and_the_local_forwarder_round_trip() {
    let b = mit_dateien();
    let text = beschreibung_schreiben(&b);
    assert!(
        text.contains("\"lokal_weiter\":\"/srv/beispiel/weiter\""),
        "{text}"
    );
    assert!(
        text.contains("\"dateien\":[{\"quelle\":\"/srv/beispiel/s/models.json\",\"ziel\":"),
        "{text}"
    );
    assert_eq!(lesen_mit(&text), Some(b));
}

#[test]
fn the_data_files_round_trip_and_the_field_is_required() {
    let mut b = muster(false);
    b.harness = "copilot".to_owned();
    b.daten = vec![Daten {
        quelle: PathBuf::from("/usr/lib/werkbank/gate/copilot.json"),
        ziel: PathBuf::from("/etc/github-copilot/policy.d/wb-gate.json"),
    }];
    let text = beschreibung_schreiben(&b);
    assert!(
        text.contains(
            "\"daten\":[{\"quelle\":\"/usr/lib/werkbank/gate/copilot.json\",\"ziel\":\
             \"/etc/github-copilot/policy.d/wb-gate.json\"}]"
        ),
        "{text}"
    );
    assert_eq!(lesen_mit(&text), Some(b.clone()));
    // the list is required, may be empty, and takes the same closed entries as `dateien`
    let ohne = text.replacen(
        ",\"daten\":[{\"quelle\":\"/usr/lib/werkbank/gate/copilot.json\",\"ziel\":\
         \"/etc/github-copilot/policy.d/wb-gate.json\"}]",
        "",
        1,
    );
    assert_ne!(ohne, text);
    assert_eq!(lesen_mit(&ohne), None);
    for (alt, neu) in [
        ("\"daten\":[{\"quelle\"", "\"daten\":[{\"x\":1,\"quelle\""),
        ("\"daten\":[", "\"daten\":[1,"),
        (
            "\"daten\":[{\"quelle\":\"/usr",
            "\"daten\":[{\"quelle\":2,\"q\":\"/usr",
        ),
        ("\"daten\":[", "\"daten\":{\"a\":["),
    ] {
        let falsch = text.replacen(alt, neu, 1);
        assert_ne!(falsch, text, "{alt}");
        assert_eq!(lesen_mit(&falsch), None, "{neu}");
    }
    b.daten.clear();
    let leer = beschreibung_schreiben(&b);
    assert!(leer.contains("\"daten\":[]"), "{leer}");
    assert_eq!(lesen_mit(&leer), Some(b));
}

#[test]
fn a_wrong_file_entry_is_refused() {
    let text = beschreibung_schreiben(&mit_dateien());
    let quelle = "{\"quelle\":\"/srv/beispiel/s/models.json\",";
    for (alt, neu) in [
        (quelle, "{"),
        (",\"ziel\":\"/srv/beispiel/heim/.pi/agent/models.json\"", ""),
        (quelle, "{\"quelle\":1,"),
        (
            quelle,
            "{\"x\":\"y\",\"quelle\":\"/srv/beispiel/s/models.json\",",
        ),
        ("\"dateien\":[", "\"dateien\":[1,"),
        (
            "\"lokal_weiter\":\"/srv/beispiel/weiter\"",
            "\"lokal_weiter\":5",
        ),
    ] {
        assert!(text.contains(alt), "{alt}");
        assert_eq!(lesen_mit(&text.replacen(alt, neu, 1)), None, "{neu}");
    }
    let liste = text.replacen("\"dateien\":[", "\"dateien\":{\"a\":", 1);
    assert_eq!(lesen_mit(&liste), None);
}

#[test]
fn the_kind_of_the_state_folder_round_trips_and_has_two_words() {
    let mut b = muster(false);
    b.zustand.fortsetzen = true;
    let text = beschreibung_schreiben(&b);
    assert!(text.contains("\"art\":\"fortsetzen\""), "{text}");
    assert_eq!(lesen_mit(&text), Some(b.clone()));
    b.zustand.fortsetzen = false;
    let text = beschreibung_schreiben(&b);
    assert!(text.contains("\"art\":\"neu\""), "{text}");
    assert_eq!(lesen_mit(&text), Some(b));
    for falsch in [
        "\"art\":\"Neu\"",
        "\"art\":\"\"",
        "\"art\":1",
        "\"art\":null",
    ] {
        assert_eq!(
            lesen_mit(&geaendert("\"art\":\"neu\"", falsch)),
            None,
            "{falsch}"
        );
    }
    assert_eq!(lesen_mit(&geaendert(",\"art\":\"neu\"", "")), None);
}

#[test]
fn the_folder_of_the_conversation_round_trips_as_a_path_or_null() {
    let mut b = muster(false);
    let text = beschreibung_schreiben(&b);
    assert!(
        text.contains("\"art\":\"neu\",\"gespraech\":null}"),
        "{text}"
    );
    b.zustand.gespraech = Some(PathBuf::from("/srv/beispiel/gespraeche/s-1/zustand"));
    b.zustand.fortsetzen = true;
    let text = beschreibung_schreiben(&b);
    assert!(
        text.contains("\"gespraech\":\"/srv/beispiel/gespraeche/s-1/zustand\"}"),
        "{text}"
    );
    assert_eq!(lesen_mit(&text), Some(b));
    for falsch in ["\"gespraech\":1", "\"gespraech\":[]", "\"gespraech\":{}"] {
        assert_eq!(
            lesen_mit(&geaendert("\"gespraech\":null", falsch)),
            None,
            "{falsch}"
        );
    }
    assert_eq!(lesen_mit(&geaendert(",\"gespraech\":null", "")), None);
}

/// Contract 1, "Meldekanal des Gate", point 2: `gate_socket` is the one field that may be missing. Without it the text
/// is the one without the channel; with it the pair stands right after `anfordern_socket`; `null` or another type is
/// refused.
#[test]
fn the_socket_of_the_gate_is_missing_without_the_channel_and_a_path_with_it() {
    for cloud in [false, true] {
        let ohne = muster(cloud);
        let text = beschreibung_schreiben(&ohne);
        assert!(!text.contains("gate_socket"), "{text}");
        assert_eq!(lesen_mit(&text), Some(ohne.clone()));
        let mut mit = ohne;
        mit.gate_socket = Some(PathBuf::from("/srv/beispiel/d/gate.sock"));
        let text_mit = beschreibung_schreiben(&mit);
        let anfordern = if cloud {
            "\"anfordern_socket\":null".to_owned()
        } else {
            "\"anfordern_socket\":\"/srv/beispiel/s/anfordern.sock\"".to_owned()
        };
        assert_eq!(
            text_mit,
            text.replacen(
                &anfordern,
                &format!("{anfordern},\"gate_socket\":\"/srv/beispiel/d/gate.sock\""),
                1
            )
        );
        assert_eq!(lesen_mit(&text_mit), Some(mit));
    }
    let basis = beschreibung_schreiben(&muster(false));
    let nach = "\"anfordern_socket\":\"/srv/beispiel/s/anfordern.sock\"";
    for falsch in ["null", "4", "[]", "{}", "true"] {
        let text = basis.replacen(nach, &format!("{nach},\"gate_socket\":{falsch}"), 1);
        assert_ne!(text, basis);
        assert_eq!(lesen_mit(&text), None, "{falsch}");
    }
    // twice is a duplicate key of the JSON rules
    let zweimal = basis.replacen(
        nach,
        &format!("{nach},\"gate_socket\":\"/a/gate.sock\",\"gate_socket\":\"/a/gate.sock\""),
        1,
    );
    assert_eq!(lesen_mit(&zweimal), None);
}

/// Contract 1, "Eigener Git-Ordner des Agenten": `git` is optional. Without it the field is missing and the text is the one
/// without it; with it the closed object `{"objekte", "hookordner", "ausgabe"}` stands at the end and round trips, with a path and with
/// `null` for a full copy; another type, a missing or an unknown key, the keys of the old form and a wrong type inside are
/// refused.
#[test]
fn the_git_folder_is_missing_without_it_and_a_closed_object_with_it() {
    let ohne = muster(false);
    let basis = beschreibung_schreiben(&ohne);
    assert!(!basis.contains("\"git\""), "{basis}");
    assert_eq!(lesen_mit(&basis), Some(ohne.clone()));
    let mut mit = ohne;
    for (objekte, wort) in [
        (None, "null"),
        (
            Some(PathBuf::from("/srv/beispiel/repo/.git/objects")),
            "\"/srv/beispiel/repo/.git/objects\"",
        ),
    ] {
        mit.git = Some(GitOrdner {
            objekte,
            hookordner: PathBuf::from("/opt/hooks"),
            ausgabe: None,
        });
        let teil = format!(
            ",\"git\":{{\"objekte\":{wort},\"hookordner\":\"/opt/hooks\",\"ausgabe\":null}}"
        );
        let text = beschreibung_schreiben(&mit);
        assert_eq!(
            text,
            format!("{}{teil}}}", basis.strip_suffix('}').expect("object"))
        );
        assert_eq!(lesen_mit(&text), Some(mit.clone()));
    }
    let text = beschreibung_schreiben(&mit);
    let objekt = "{\"objekte\":\"/srv/beispiel/repo/.git/objects\",\"hookordner\":\"/opt/hooks\",\"ausgabe\":null}";
    for falsch in [
        "null",
        "\"/srv/beispiel/repo/.git/objects\"",
        "[]",
        "{}",
        "{\"objekte\":\"/srv/beispiel/repo/.git/objects\"}",
        "{\"hookordner\":\"/opt/hooks\"}",
        "{\"objekte\":null,\"hookordner\":\"/opt/hooks\"}",
        "{\"objekte\":null,\"hookordner\":\"/opt/hooks\",\"ausgabe\":null,\"x\":1}",
        "{\"objekte\":1,\"hookordner\":\"/opt/hooks\",\"ausgabe\":null}",
        "{\"objekte\":null,\"hookordner\":null,\"ausgabe\":null}",
        "{\"objekte\":null,\"hookordner\":\"/opt/hooks\",\"ausgabe\":1}",
        "{\"ordner\":\"/srv/beispiel/repo/.git\",\"name\":\"projekt\",\"hookordner\":\"/opt/hooks\"}",
    ] {
        let schlecht = text.replacen(objekt, falsch, 1);
        assert_ne!(schlecht, text);
        assert_eq!(lesen_mit(&schlecht), None, "{falsch}");
    }
    // the folder for the bundle round trips too
    if let Some(g) = &mut mit.git {
        g.ausgabe = Some(PathBuf::from("/srv/beispiel/z/ausgabe"));
    }
    let text = beschreibung_schreiben(&mit);
    assert!(
        text.contains(",\"ausgabe\":\"/srv/beispiel/z/ausgabe\"}"),
        "{text}"
    );
    assert_eq!(lesen_mit(&text), Some(mit));
}

/// Contract `dienst`, Nachtrag "MCP-Hub je Sitzung", point 6: `mcp_socket` may be missing like `gate_socket`. Without it the text is
/// the one without the hub; with it the pair stands right after `anfordern_socket`; `null` or another type is refused.
#[test]
fn the_socket_of_the_hub_is_missing_without_a_hub_and_a_path_with_it() {
    let ohne = muster(false);
    let text = beschreibung_schreiben(&ohne);
    assert!(!text.contains("mcp_socket"), "{text}");
    let mut mit = ohne;
    mit.mcp_socket = Some(PathBuf::from("/srv/beispiel/h/mcp.sock"));
    let text_mit = beschreibung_schreiben(&mit);
    let nach = "\"anfordern_socket\":\"/srv/beispiel/s/anfordern.sock\"";
    assert_eq!(
        text_mit,
        text.replacen(
            nach,
            &format!("{nach},\"mcp_socket\":\"/srv/beispiel/h/mcp.sock\""),
            1
        )
    );
    assert_eq!(lesen_mit(&text_mit), Some(mit));
    for falsch in ["null", "4", "[]", "{}", "true"] {
        let falscher = text.replacen(nach, &format!("{nach},\"mcp_socket\":{falsch}"), 1);
        assert_ne!(falscher, text);
        assert_eq!(lesen_mit(&falscher), None, "{falsch}");
    }
}

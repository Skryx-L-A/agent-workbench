use super::*;
use crate::wb::probe::{
    HARNESS, HARNESS_DATEI, INSTALLATION, LAUF_VORLAGE, programme_liste, verwaltet,
};

fn sid(t: &str) -> Sid {
    Sid::aus_text(t).expect("sid")
}

fn werte() -> Werte {
    Werte {
        installation: INSTALLATION.to_owned(),
        daten: "C:\\Users\\beispiel\\AppData\\Local\\agent-workbench".to_owned(),
        protokoll: "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001".to_owned(),
        windows: "C:\\Windows".to_owned(),
    }
}

fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("json")
}

// ---- the call ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_call_takes_roots_and_the_answer_on_the_ca() {
    let a = aufruf(&["beispiel", "--projektwurzel", "C:\\Projekte\\a"]).expect("call");
    assert_eq!(a.konto, "beispiel");
    assert_eq!(a.projektwurzeln, vec!["C:\\Projekte\\a".to_owned()]);
    // without the option the CA stays `offen` (condition 3)
    assert_eq!(a.ca, Ca::Offen);
    let a = aufruf(&[
        "S-1-5-21-1-2-3-1001",
        "--ca-zulassung",
        "zugelassen",
        "--projektwurzel",
        "C:\\Projekte\\a",
        "--projektwurzel",
        "D:\\b",
    ])
    .expect("call");
    assert_eq!(a.ca, Ca::Zugelassen);
    assert_eq!(a.projektwurzeln.len(), 2);
    for (t, ca) in [
        ("offen", Ca::Offen),
        ("abgelehnt", Ca::Abgelehnt),
        ("zugelassen", Ca::Zugelassen),
    ] {
        let a = aufruf(&["x", "--projektwurzel", "C:\\p", "--ca-zulassung", t]).expect("call");
        assert_eq!(a.ca, ca);
        assert_eq!(a.ca.text(), t);
    }
}

#[test]
fn without_a_root_the_call_has_its_own_end() {
    assert_eq!(aufruf(&["beispiel"]), Err(Ende::ProjektwurzelFehlt));
    assert_eq!(
        aufruf(&["beispiel", "--ca-zulassung", "zugelassen"]),
        Err(Ende::ProjektwurzelFehlt)
    );
}

#[test]
fn a_call_without_form_is_64() {
    for a in [
        &[][..],
        &["beispiel", "--projektwurzel"],
        &["beispiel", "--projektwurzel", "C:\\p", "--ca-zulassung"],
        &[
            "beispiel",
            "--projektwurzel",
            "C:\\p",
            "--ca-zulassung",
            "ja",
        ],
        &[
            "beispiel",
            "--projektwurzel",
            "C:\\p",
            "--ca-zulassung",
            "Zugelassen",
        ],
        &[
            "beispiel",
            "--ca-zulassung",
            "offen",
            "--ca-zulassung",
            "zugelassen",
            "--projektwurzel",
            "C:\\p",
        ],
        &["beispiel", "--wurzel", "C:\\p"],
        &["beispiel", "C:\\p"],
    ] {
        assert_eq!(aufruf(a), Err(Ende::Aufruf), "{a:?}");
    }
}

#[test]
fn a_root_needs_the_form_and_no_double_and_at_most_sixteen() {
    for w in ["Projekte", "\\\\server\\f", "/heim/p", "C:\\", ""] {
        assert_eq!(
            aufruf(&["b", "--projektwurzel", w]),
            Err(Ende::ProjektwurzelForm),
            "{w}"
        );
    }
    assert_eq!(
        aufruf(&["b", "--projektwurzel", "C:\\P", "--projektwurzel", "c:\\p"]),
        Err(Ende::ProjektwurzelForm)
    );
    let wurzeln: Vec<String> = (0..17).map(|i| format!("C:\\p{i}")).collect();
    let mut a = vec!["b"];
    for w in &wurzeln[..16] {
        a.extend(["--projektwurzel", w.as_str()]);
    }
    assert_eq!(aufruf(&a).expect("16").projektwurzeln.len(), 16);
    a.extend(["--projektwurzel", wurzeln[16].as_str()]);
    assert_eq!(aufruf(&a), Err(Ende::ProjektwurzelForm));
}

// ---- the lists ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_template_kept_by_the_administrators_passes() {
    assert!(verwaltung_urteil(&verwaltet()));
    assert!(verwaltung_urteil(&programme_liste()));
    for besitzer in [Sid::system(), sid(TRUSTED_INSTALLER)] {
        let mut l = verwaltet();
        l.besitzer = besitzer;
        assert!(verwaltung_urteil(&l));
    }
}

#[test]
fn another_owner_or_a_right_to_write_of_another_account_is_refused() {
    // the person or the users as owner
    for besitzer in ["S-1-5-21-1-2-3-1001", "S-1-5-32-545", "S-1-3-0"] {
        let mut l = verwaltet();
        l.besitzer = sid(besitzer);
        assert!(!verwaltung_urteil(&l), "{besitzer}");
    }
    // every single right of SCHREIBEN for the users, the person, the authenticated users, also only handed down
    for bit in 0..32 {
        let maske = 1u32 << bit;
        for wer in [
            "S-1-5-32-545",
            "S-1-5-21-1-2-3-1001",
            "S-1-5-11",
            "S-1-1-0",
            "S-1-15-2-1",
        ] {
            for flags in [0u8, 0x0b] {
                let mut l = verwaltet();
                l.eintraege.push(Ace {
                    erlaubt: true,
                    flags,
                    maske,
                    sid: sid(wer),
                });
                assert_eq!(
                    verwaltung_urteil(&l),
                    maske & SCHREIBEN == 0,
                    "{wer} {maske:#x} {flags:#x}"
                );
            }
        }
    }
    // a denying entry may name anyone with any right
    let mut l = verwaltet();
    l.eintraege.push(Ace {
        erlaubt: false,
        flags: 0,
        maske: 0x1f_01ff,
        sid: sid("S-1-5-32-545"),
    });
    assert!(verwaltung_urteil(&l));
}

#[test]
fn creator_owner_counts_only_when_handed_down() {
    let mut l = verwaltet();
    l.eintraege.push(Ace {
        erlaubt: true,
        flags: 0x0b,
        maske: 0x1000_0000,
        sid: sid("S-1-3-0"),
    });
    assert!(verwaltung_urteil(&l));
    // counter-check: the same entry for the entry itself
    let mut l = verwaltet();
    l.eintraege.push(Ace {
        erlaubt: true,
        flags: 0x03,
        maske: 0x1000_0000,
        sid: sid("S-1-3-0"),
    });
    assert!(!verwaltung_urteil(&l));
}

#[test]
fn a_harness_folder_below_program_files_passes() {
    assert!(harness_urteil(&programme_liste()));
}

/// Case "Harness im Profil": the profile of the person is owned by the person, who has full control there.
#[test]
fn a_harness_folder_in_the_profile_is_refused() {
    let person = sid("S-1-5-21-1-2-3-1001");
    let profil = Liste {
        besitzer: person.clone(),
        eintraege: vec![
            Ace {
                erlaubt: true,
                flags: 0x13,
                maske: 0x1f_01ff,
                sid: Sid::system(),
            },
            Ace {
                erlaubt: true,
                flags: 0x13,
                maske: 0x1f_01ff,
                sid: Sid::administratoren(),
            },
            Ace {
                erlaubt: true,
                flags: 0x13,
                maske: 0x1f_01ff,
                sid: person.clone(),
            },
            Ace {
                erlaubt: true,
                flags: 0x10,
                maske: 0x12_00a9,
                sid: sid("S-1-15-2-1"),
            },
        ],
    };
    assert!(!harness_urteil(&profil));
    // counter-check: the owner alone, with the list of Program Files, is also refused
    let mut l = programme_liste();
    l.besitzer = person.clone();
    assert!(!harness_urteil(&l));
    // and the right of the person alone, with an owner of the installation
    let mut l = programme_liste();
    l.eintraege.push(Ace {
        erlaubt: true,
        flags: 0,
        maske: 0x0013_01bf,
        sid: person,
    });
    assert!(!harness_urteil(&l));
}

/// Case "Harness ohne AC-Recht".
#[test]
fn a_harness_folder_without_the_right_of_the_appcontainers_is_refused() {
    let ohne = |weg: &dyn Fn(&Ace) -> bool| {
        let mut l = programme_liste();
        l.eintraege.retain(|e| !weg(e));
        l
    };
    let ac = |e: &Ace| APPCONTAINER.contains(&e.sid.text().as_str());
    assert!(!harness_urteil(&ohne(&ac)));
    // one of the two groups is enough
    assert!(harness_urteil(&ohne(
        &|e: &Ace| e.sid.text() == "S-1-15-2-1"
    )));
    assert!(harness_urteil(&ohne(
        &|e: &Ace| e.sid.text() == "S-1-15-2-2"
    )));
    // only handed down: not for the folder itself
    let mut l = ohne(&|e: &Ace| ac(e) && e.flags & 0x08 == 0);
    assert!(!harness_urteil(&l));
    // a denied entry does not count, a smaller mask does not count
    l.eintraege.push(Ace {
        erlaubt: false,
        flags: 0,
        maske: 0x12_00a9,
        sid: sid("S-1-15-2-1"),
    });
    assert!(!harness_urteil(&l));
    for maske in [
        0x12_0089,
        0x12_00a0,
        0x8000_0000,
        0x2000_0000,
        0x0010_00a9,
        0x0002_00a9,
    ] {
        let mut l = ohne(&ac);
        l.eintraege.push(Ace {
            erlaubt: true,
            flags: 0,
            maske,
            sid: sid("S-1-15-2-1"),
        });
        assert!(!harness_urteil(&l), "{maske:#x}");
    }
    // the generic forms count
    for maske in [0xa000_0000, 0x1000_0000, 0x1f_01ff] {
        let mut l = ohne(&ac);
        l.eintraege.push(Ace {
            erlaubt: true,
            flags: 0,
            maske,
            sid: sid("S-1-15-2-2"),
        });
        // GENERIC_ALL for an AppContainer is a right to write: refused by the judgement of the administrators
        assert_eq!(harness_urteil(&l), maske & SCHREIBEN == 0, "{maske:#x}");
    }
    // another SID with the right does not count
    let mut l = ohne(&ac);
    l.eintraege.push(Ace {
        erlaubt: true,
        flags: 0,
        maske: 0x12_00a9,
        sid: sid("S-1-15-2-3"),
    });
    assert!(!harness_urteil(&l));
}

#[test]
fn a_harness_folder_that_users_may_change_is_refused() {
    let mut l = programme_liste();
    l.eintraege.push(Ace {
        erlaubt: true,
        flags: 0x03,
        maske: 0x0013_01bf,
        sid: sid("S-1-5-32-545"),
    });
    assert!(!harness_urteil(&l));
}

// ---- the files ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_folders_of_the_installation_are_five() {
    assert_eq!(
        programmordner("C:\\Program Files\\agent-workbench"),
        vec![
            "C:\\Program Files\\agent-workbench".to_owned(),
            "C:\\Program Files\\agent-workbench\\bin".to_owned(),
            "C:\\Program Files\\agent-workbench\\lib".to_owned(),
            "C:\\Program Files\\agent-workbench\\lib\\brain".to_owned(),
            "C:\\Program Files\\agent-workbench\\lib\\gate".to_owned(),
        ]
    );
    assert_eq!(
        vorlage_pfad("C:\\I", "lauf.json"),
        "C:\\I\\vorlage\\lauf\\lauf.json"
    );
}

#[test]
fn the_data_lie_in_the_local_app_data_of_the_profile() {
    assert_eq!(
        daten("C:\\Users\\beispiel").as_deref(),
        Some("C:\\Users\\beispiel\\AppData\\Local\\agent-workbench")
    );
    assert_eq!(daten("C:\\Users\\beispiel\\"), daten("C:\\Users\\beispiel"));
    for p in ["", "Users", "\\\\server\\profil", "/home/x"] {
        assert_eq!(daten(p), None, "{p}");
    }
}

fn harness() -> Harness {
    harness_datei(HARNESS_DATEI.as_bytes(), INSTALLATION).expect("harness")
}

#[test]
fn the_template_of_lauf_json_takes_its_placeholders() {
    let v = lauf_vorlage(LAUF_VORLAGE.as_bytes(), &werte()).expect("template");
    let mut ordner = programmordner(INSTALLATION);
    ordner.push(HARNESS.to_owned());
    let k = json(&lauf_json(&v, Ca::Offen, &harness(), &ordner).expect("bytes"));
    assert_eq!(
        k["einstellungen"],
        "C:\\Users\\beispiel\\AppData\\Local\\agent-workbench\\einstellungen.json"
    );
    assert_eq!(
        k["heim"],
        "C:\\Users\\beispiel\\AppData\\Local\\agent-workbench\\heim"
    );
    assert_eq!(
        k["protokoll"],
        "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001"
    );
    assert_eq!(k["path"], "C:\\Windows\\System32");
    assert_eq!(
        k["programme"]["kind"],
        "C:\\Program Files\\agent-workbench\\bin\\wb-dienst.exe"
    );
    // the harness from the file of the administrators; the @ inside a path stays
    assert_eq!(
        k["harness"],
        serde_json::json!({"copilot": "C:\\Program Files\\nodejs\\node_modules\\@github\\copilot\\index.js"})
    );
    assert_eq!(k["programmordner"], serde_json::json!(ordner));
    assert_eq!(k["ca_zulassung"], "offen");
    assert_eq!(k["fassung"], 1);
    assert!(k["programme"].get("weiter").is_none());
    // only the option sets another value
    let k = json(&lauf_json(&v, Ca::Zugelassen, &harness(), &ordner).expect("bytes"));
    assert_eq!(k["ca_zulassung"], "zugelassen");
}

fn mit(alt: &str, neu: &str) -> Vec<u8> {
    assert!(LAUF_VORLAGE.contains(alt), "{alt}");
    LAUF_VORLAGE.replacen(alt, neu, 1).into_bytes()
}

#[test]
fn a_template_of_another_form_is_refused() {
    let w = werte();
    for bytes in [
        // the template never allows the CA itself (condition 3)
        mit(
            r#""ca_zulassung":"offen""#,
            r#""ca_zulassung":"zugelassen""#,
        ),
        mit(r#""ca_zulassung":"offen""#, r#""ca_zulassung":"abgelehnt""#),
        mit(r#","ca_zulassung":"offen""#, ""),
        mit(r#""fassung":1"#, r#""fassung":2"#),
        mit(r#""fassung":1,"#, ""),
        // a key twice
        mit(r#""fassung":1"#, r#""fassung":1,"fassung":1"#),
        // an unknown placeholder, or one without a separator after it
        mit("@daten@\\\\vault", "@heim@\\\\vault"),
        mit("@daten@\\\\vault", "@daten@vault"),
        mit("@windows@\\\\System32", "@Windows@\\\\System32"),
        // harness and programmordner come from harness.json and the installation, never from the template
        mit(r#""schluessel":{}"#, r#""schluessel":{},"harness":{}"#),
        mit(
            r#""schluessel":{}"#,
            r#""schluessel":{},"programmordner":[]"#,
        ),
        b"[]".to_vec(),
        b"{".to_vec(),
    ] {
        assert_eq!(
            lauf_vorlage(&bytes, &w),
            Err(Ende::VorlageForm),
            "{}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

#[test]
fn a_template_too_long_is_refused() {
    let w = werte();
    let mut gross = LAUF_VORLAGE.as_bytes().to_vec();
    gross.truncate(gross.len() - 1);
    gross.extend_from_slice(br#","x":""#);
    gross.resize(DATEI_MAX, b'a');
    gross.extend_from_slice(b"\"}");
    assert_eq!(lauf_vorlage(&gross, &w), Err(Ende::VorlageForm));
    // counter-check: the same template at the limit
    let mut genau = LAUF_VORLAGE.as_bytes().to_vec();
    genau.truncate(genau.len() - 1);
    genau.extend_from_slice(br#","x":""#);
    genau.resize(DATEI_MAX - 2, b'a');
    genau.extend_from_slice(b"\"}");
    assert!(lauf_vorlage(&genau, &w).is_ok());
}

fn hd(text: &str) -> Result<Harness, Ende> {
    harness_datei(text.as_bytes(), INSTALLATION)
}

#[test]
fn the_file_of_the_harnesses_names_programs_below_their_folders() {
    let h = harness();
    assert_eq!(h.ordner, vec![HARNESS.to_owned()]);
    assert_eq!(h.harness.len(), 1);
    let zwei = r#"{"fassung":1,"harness":{"copilot":"C:\\P\\c\\c.exe","pi":"D:\\Q\\pi\\cli.js"},"programmordner":["C:\\P\\c","D:\\Q\\pi"]}"#;
    assert_eq!(hd(zwei).expect("two").ordner.len(), 2);
    // a program in a subfolder of a folder, the folder in another case
    assert!(hd(r#"{"fassung":1,"harness":{"pi":"c:\\p\\X\\dist\\cli.js"},"programmordner":["C:\\P\\x"]}"#).is_ok());
}

#[test]
fn a_file_of_the_harnesses_of_another_form_is_refused() {
    let elf: Vec<String> = (0..11).map(|i| format!("\"C:\\\\h{i}\"")).collect();
    let zwoelf: Vec<String> = (0..12).map(|i| format!("\"C:\\\\h{i}\"")).collect();
    let mit_ordner = |l: &[String]| {
        format!(
            r#"{{"fassung":1,"harness":{{"pi":"C:\\h0\\cli.js"}},"programmordner":[{}]}}"#,
            l.join(",")
        )
    };
    assert!(hd(&mit_ordner(&elf)).is_ok(), "5 + 11 = 16");
    for (text, fall) in [
        (mit_ordner(&zwoelf), "5 + 12"),
        ("{".to_owned(), "kein JSON"),
        ("[]".to_owned(), "kein Objekt"),
        (r#"{"fassung":2,"harness":{"pi":"C:\\a\\p"},"programmordner":["C:\\a"]}"#.to_owned(), "fassung 2"),
        (r#"{"harness":{"pi":"C:\\a\\p"},"programmordner":["C:\\a"]}"#.to_owned(), "fassung fehlt"),
        (r#"{"fassung":1,"fassung":1,"harness":{"pi":"C:\\a\\p"},"programmordner":["C:\\a"]}"#.to_owned(), "doppelt"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\a\\p"},"programmordner":["C:\\a"],"x":1}"#.to_owned(), "dritter Schluessel"),
        (r#"{"fassung":1,"harness":{},"programmordner":["C:\\a"]}"#.to_owned(), "kein Harness"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\a\\p"},"programmordner":[]}"#.to_owned(), "kein Ordner"),
        (r#"{"fassung":1,"harness":{"bash":"C:\\a\\p"},"programmordner":["C:\\a"]}"#.to_owned(), "unbekanntes Harness"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\b\\p"},"programmordner":["C:\\a"]}"#.to_owned(), "Programm ausserhalb"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\ab\\p"},"programmordner":["C:\\a"]}"#.to_owned(), "nur gleicher Anfang"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\a"},"programmordner":["C:\\a"]}"#.to_owned(), "Programm ist der Ordner"),
        (r#"{"fassung":1,"harness":{"pi":1},"programmordner":["C:\\a"]}"#.to_owned(), "Programm kein Text"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\a\\p"},"programmordner":["a"]}"#.to_owned(), "Ordner relativ"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\a\\p"},"programmordner":["C:\\a","c:\\A"]}"#.to_owned(), "Ordner doppelt"),
        (r#"{"fassung":1,"harness":{"pi":"C:\\a\\p"},"programmordner":"C:\\a"}"#.to_owned(), "Ordner keine Liste"),
        (
            r#"{"fassung":1,"harness":{"pi":"C:\\Program Files\\agent-workbench\\lib\\p"},"programmordner":["C:\\Program Files\\agent-workbench\\lib"]}"#.to_owned(),
            "Ordner der Installation",
        ),
        (
            r#"{"fassung":1,"harness":{"pi":"C:\\program files\\AGENT-WORKBENCH\\p"},"programmordner":["C:\\program files\\AGENT-WORKBENCH"]}"#.to_owned(),
            "die Installation selbst",
        ),
    ] {
        assert_eq!(hd(&text), Err(Ende::HarnessForm), "{fall}");
    }
    // counter-check: a folder next to the installation with the same start is no folder of it
    assert!(hd(r#"{"fassung":1,"harness":{"pi":"C:\\Program Files\\agent-workbench2\\p"},"programmordner":["C:\\Program Files\\agent-workbench2"]}"#).is_ok());
    let mut gross = HARNESS_DATEI.as_bytes().to_vec();
    gross.resize(DATEI_MAX + 1, b' ');
    assert_eq!(harness_datei(&gross, INSTALLATION), Err(Ende::HarnessForm));
}

#[test]
fn the_template_of_vorgabe_json_is_copied() {
    let b = br#"{"fassung":2,"routen":[]}"#;
    assert_eq!(vorgabe_json(b), Ok(b.to_vec()));
    for b in [&b"[]"[..], b"{", br#"{"a":1,"a":2}"#] {
        assert_eq!(vorgabe_json(b), Err(Ende::VorlageForm));
    }
    let mut gross = b"{\"a\":\"".to_vec();
    gross.resize(DATEI_MAX - 2, b'a');
    gross.extend_from_slice(b"\"}");
    assert_eq!(vorgabe_json(&gross).map(|b| b.len()), Ok(DATEI_MAX));
    gross.insert(6, b'a');
    assert_eq!(vorgabe_json(&gross), Err(Ende::VorlageForm));
}

#[test]
fn the_enclosure_file_names_roots_and_folders() {
    let ordner = programmordner(INSTALLATION);
    let w = vec!["C:\\Projekte\\a".to_owned()];
    let k = json(&einschluss_json(&w, &ordner).expect("bytes"));
    assert_eq!(
        k,
        serde_json::json!({"fassung": 1, "projektwurzeln": w, "programmordner": ordner, "shell": "powershell"})
    );
    // the limit of stage 1
    let lang: Vec<String> = (0..16)
        .map(|i| format!("C:\\{}{i}", "p".repeat(240)))
        .collect();
    assert_eq!(
        einschluss_json(&lang, &ordner),
        Err(Ende::ProjektwurzelForm)
    );
    let b = einschluss_json(&lang[..10], &ordner).expect("bytes");
    assert!(b.len() <= EINSCHLUSS_MAX);
}

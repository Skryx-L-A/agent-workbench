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

// ---- the start file of the core service (kern.json, contract dienst DI-L11; Entscheid des Orchestrators, 16.12.2026) -----------

/// The channel name comes from the text of the SID of the system, hashed unchanged (test values of the addendum DI-L11), and has the
/// form of a channel of `peerkanal`.
#[test]
fn the_channel_comes_from_the_sid_of_the_person() {
    let k = kanal(&sid("S-1-5-21-1-2-3-1001"));
    assert_eq!(k, "werkbank-fenster-c169ebe52e9c0ba4");
    assert_eq!(
        kanal(&sid("S-1-5-21-1-2-3-1002")),
        "werkbank-fenster-bf923dcfaa98b42d"
    );
    assert_eq!(k.len(), 33);
    assert!(peerkanal::Kanalname::neu(&k).is_ok());
    // a SID given in lower case is read into the same SID; its text is that of the system, so the name is the same
    let klein = Sid::aus_text(&"s-1-5-21-1-2-3-1001".to_ascii_uppercase()).expect("sid");
    assert_eq!(kanal(&klein), k);
    // counter check: a hash over the text of the argument would differ
    assert_ne!(peerkanal::kanal::fenster_windows("s-1-5-21-1-2-3-1001"), k);
}

/// The identifier of the person is `sid-` and the SID in lower case; the longest SID of a person gives 56 characters, an identifier
/// of contract 2 (`^[a-z0-9][a-z0-9._-]{0,63}$`).
#[test]
fn the_person_is_the_sid_in_lower_case() {
    assert_eq!(
        person_kennung(&sid("S-1-5-21-1-2-3-1001")),
        "sid-s-1-5-21-1-2-3-1001"
    );
    let laengste = person_kennung(&sid("S-1-5-21-4294967295-4294967295-4294967295-4294967295"));
    assert_eq!(laengste.len(), 56);
    let kennung = |t: &str| {
        (1..=64).contains(&t.len())
            && t.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && t.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    };
    assert!(kennung(&laengste));
    assert!(kennung(&person_kennung(&sid("S-1-5-21-1-2-3-1001"))));
    // the identifier differs from the text the channel hashes
    assert_ne!(
        person_kennung(&sid("S-1-5-21-1-2-3-1001")),
        "sid-S-1-5-21-1-2-3-1001"
    );
}

/// A path on the drive of Windows in the form of the start file; any other drive, a bare drive or a path with `/` has none.
#[test]
fn a_path_of_the_start_file_drops_the_drive() {
    let w = "C:\\Windows";
    assert_eq!(
        startdatei_pfad("C:\\Users\\b", w).as_deref(),
        Some("/Users/b")
    );
    assert_eq!(
        startdatei_pfad("c:\\Program Files\\x", w).as_deref(),
        Some("/Program Files/x")
    );
    for falsch in [
        "D:\\Users\\b",
        "C:\\",
        "C:",
        "C:Users",
        "C:\\a/b",
        "",
        "\\\\server\\f\\a",
        "/Users/b",
    ] {
        assert_eq!(startdatei_pfad(falsch, w), None, "{falsch}");
    }
    assert_eq!(startdatei_pfad("C:\\Users\\b", ""), None);
    assert_eq!(
        startdatei_pfad("D:\\x", "D:\\Windows").as_deref(),
        Some("/x")
    );
}

/// The whole start file of the person, with the paths of `lauf.json` in the form of the start file.
#[test]
fn the_start_file_of_the_service_has_the_values_of_the_run_folder() {
    let w = werte();
    let v = lauf_vorlage(LAUF_VORLAGE.as_bytes(), &w).expect("template");
    let k = json(&kern_json(&v, &sid("S-1-5-21-1-2-3-1001"), &w).expect("bytes"));
    let d = "/Users/beispiel/AppData/Local/agent-workbench";
    let person = "sid-s-1-5-21-1-2-3-1001";
    assert_eq!(
        k,
        serde_json::json!({
            "socket": {"ordner": format!("{d}/dienst"), "name": "dienst.sock"},
            "betrachter": {"person": person, "raum": "werkbank", "ansicht": "browser"},
            "deflate": true,
            "lokal": {"kanal": "werkbank-fenster-c169ebe52e9c0ba4"},
            "lauf": {
                "programm": "/Program Files/agent-workbench/bin/werkbank-lauf.exe",
                "env": {"TERM": "xterm-256color", "SystemRoot": "C:\\Windows"},
                "groesse": [120, 40],
                "einstellungen": format!("{d}/einstellungen.json"),
                "sitzungen": format!("{d}/sitzungen"),
                "ziellisten": format!("{d}/zustand/sitzungen"),
                "laufzeit": format!("{d}/laufzeit"),
                "gespraeche": format!("{d}/gespraeche"),
                "protokoll": "/ProgramData/agent-workbench/protokoll/S-1-5-21-1-2-3-1001",
            },
            "anfang": {"personen": {person: {"art": "mensch", "rolle": "nutzer"}}, "sitzungen": []},
        })
    );
    // no `bestand` (the service refuses it under Windows) and no marker of a trial run
    for kein in ["bestand", "marker_datei", "marker_ordner"] {
        assert!(k["lauf"].get(kein).is_none(), "{kein}");
    }
    // the socket of the local way is not the socket of the service
    assert_ne!(
        format!("{}.sock", k["lokal"]["kanal"].as_str().expect("kanal")),
        "dienst.sock"
    );
}

/// Case 13 of the addendum: data, log folder or installation on another drive than Windows give no file (`wb.ort_fremd`).
#[test]
fn a_path_on_another_drive_gives_no_start_file() {
    let v = lauf_vorlage(LAUF_VORLAGE.as_bytes(), &werte()).expect("template");
    let s = sid("S-1-5-21-1-2-3-1001");
    for aendern in [
        (|w: &mut Werte| {
            w.daten = "D:\\Users\\beispiel\\AppData\\Local\\agent-workbench".to_owned();
        }) as fn(&mut Werte),
        |w: &mut Werte| {
            w.protokoll =
                "D:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001".to_owned();
        },
        |w: &mut Werte| w.installation = "D:\\Programme\\agent-workbench".to_owned(),
    ] {
        let mut w = werte();
        aendern(&mut w);
        assert_eq!(kern_json(&v, &s, &w), Err(Ende::OrtFremd));
    }
    // the paths of lauf.json come from the template with `@daten@`: on another drive no file either
    let mut w = werte();
    w.daten = "D:\\Daten".to_owned();
    let v = lauf_vorlage(LAUF_VORLAGE.as_bytes(), &w).expect("template");
    assert_eq!(kern_json(&v, &s, &werte()), Err(Ende::OrtFremd));
}

/// The sockets of the service have at most 100 bytes (DI1): a profile name of 37 bytes passes, one of 38 gives `wb.profil_lang`
/// and no file, so the service never gets a start file it refuses (before: `dienst.sock` alone, 44 and 45 bytes).
#[test]
fn a_socket_path_over_the_limit_gives_no_start_file() {
    let kennung = sid("S-1-5-21-1-2-3-1001");
    let mit_name = |n: usize| {
        let mut w = werte();
        w.daten = format!(
            "C:\\Users\\{}\\AppData\\Local\\agent-workbench",
            "n".repeat(n)
        );
        let v = lauf_vorlage(LAUF_VORLAGE.as_bytes(), &w).expect("template");
        kern_json(&v, &kennung, &w)
    };
    // the local way is a named pipe under Windows and has no limit of 100 bytes (Entscheid des Orchestrators, 16.12.2026; alt: 17
    // characters were the longest name): the longest name, now 37 bytes for the sockets of the sessions, gets kern.json with lokal
    // (alt: a name with 40 characters, before the limit of the sessions)
    let kern = json(&mit_name(37).expect("37 characters"));
    assert_eq!(kern["lokal"]["kanal"], "werkbank-fenster-c169ebe52e9c0ba4");
    let ordner = kern["socket"]["ordner"].as_str().expect("ordner");
    assert_eq!(sitzung_socket_laenge(ordner, NUMMER_MAX), SOCKET_PFAD_MAX);
    assert_eq!(mit_name(38), Err(Ende::ProfilLang));
    // dienst.sock stays an AF_UNIX path of at most 100 bytes (DI1): 44 bytes of the name would be its longest; the sessions are stricter
    let dienst_laenge = |n: usize| {
        format!(
            "/Users/{}/AppData/Local/agent-workbench/dienst/dienst.sock",
            "n".repeat(n)
        )
        .len()
    };
    assert_eq!(
        (dienst_laenge(44), dienst_laenge(45)),
        (SOCKET_PFAD_MAX, SOCKET_PFAD_MAX + 1)
    );
    assert_eq!(mit_name(45), Err(Ende::ProfilLang));
    // a name outside ASCII counts in UTF-8 bytes: 18 times "ä" are 36 bytes, 19 times are 38 (alt: 22 and 23 for dienst.sock)
    let mit_text = |n: &str| {
        let mut w = werte();
        w.daten = format!("C:\\Users\\{n}\\AppData\\Local\\agent-workbench");
        let v = lauf_vorlage(LAUF_VORLAGE.as_bytes(), &w).expect("template");
        kern_json(&v, &kennung, &w)
    };
    assert!(mit_text(&"ä".repeat(18)).is_ok());
    assert_eq!(mit_text(&"ä".repeat(19)), Err(Ende::ProfilLang));
}

/// `kern_json` checks only the sockets of a session, because each of them is longer than `<ordner>/dienst.sock`: for every folder
/// and the smallest `nummer_max` (one digit), so the check of the sessions holds `dienst.sock` to the limit as well (DI1).
#[test]
fn every_socket_of_a_session_is_longer_than_dienst_sock() {
    for ordner in ["", "/Users/n/AppData/Local/agent-workbench/dienst"] {
        assert!(
            sitzung_socket_laenge(ordner, 1) > ordner.len() + "/dienst.sock".len(),
            "{ordner}"
        );
    }
}

/// The rule of the sockets of a session pins the longest profile name at 40 - d bytes, d the digits of `nummer_max` (Entscheid des
/// Orchestrators, 16.12.2026; the service side pins the same values): d = 1, 3, 9, and 37 without `nummer_max` (255).
#[test]
fn the_longest_profile_name_is_40_minus_the_digits_of_nummer_max() {
    let ordner = |n: usize| {
        format!(
            "/Users/{}/AppData/Local/agent-workbench/dienst",
            "n".repeat(n)
        )
    };
    for (nummer_max, d) in [(9_u64, 1_usize), (255, 3), (999_999_999, 9)] {
        assert_eq!(
            sitzung_socket_laenge(&ordner(40 - d), nummer_max),
            SOCKET_PFAD_MAX,
            "d = {d}"
        );
        assert_eq!(
            sitzung_socket_laenge(&ordner(41 - d), nummer_max),
            SOCKET_PFAD_MAX + 1,
            "d = {d}"
        );
    }
    assert_eq!(
        sitzung_socket_laenge(&ordner(37), NUMMER_MAX),
        SOCKET_PFAD_MAX
    );
    assert_eq!(SITZUNG_SOCKETS.iter().map(|s| s.len()).max(), Some(12));
}

/// A template without one of the texts the start file takes gives no file.
#[test]
fn a_template_without_a_path_of_the_start_file_is_refused() {
    let s = sid("S-1-5-21-1-2-3-1001");
    for weg in [
        "einstellungen",
        "sitzungen",
        "zustand",
        "laufzeit",
        "gespraeche",
    ] {
        let mut o: Map<String, Value> = serde_json::from_str(LAUF_VORLAGE).expect("json");
        o.remove(weg);
        let v = lauf_vorlage(&serde_json::to_vec(&o).expect("bytes"), &werte()).expect("template");
        assert_eq!(kern_json(&v, &s, &werte()), Err(Ende::VorlageForm), "{weg}");
    }
}

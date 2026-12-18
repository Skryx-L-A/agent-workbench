use std::collections::BTreeMap;

use formate::kette::sha256_hex;

use super::{HASH_A, HASH_B, einheit, kd, klassen};
use crate::Fehler;
use crate::eingabe::{IstEintrag, IstStand};
use crate::rechnung::{
    Befund, BefundArt, Herkunft, Klassenstand, Kopf, Regel, Regeldatei, Roh, Stempel, naechster,
    ordner_von, rechnen, stempel,
};

fn text(s: &str) -> Roh {
    Roh::Text(s.to_owned())
}

fn felder(datenklasse: Option<Roh>, kunde: Option<Roh>) -> Kopf {
    Kopf::Felder { datenklasse, kunde }
}

fn ist(ordner: &[(&str, &str)], vorgabe: &str) -> IstStand {
    IstStand {
        sha256: String::new(),
        ordner: ordner
            .iter()
            .map(|(o, k)| {
                (
                    (*o).to_owned(),
                    IstEintrag {
                        klasse: (*k).to_owned(),
                        kunden: Vec::new(),
                    },
                )
            })
            .collect(),
        vorgabe: IstEintrag {
            klasse: vorgabe.to_owned(),
            kunden: Vec::new(),
        },
    }
}

fn arten(befunde: &[Befund]) -> Vec<(&str, &str)> {
    befunde
        .iter()
        .map(|b| (b.art.code(), b.rel.as_str()))
        .collect()
}

/// The stamp of one unit in a rule file with the folder `f1` at `intern`.
fn stempel_von(kopf: Kopf) -> (Stempel, Vec<Befund>) {
    let regeln = rechnen(
        &klassen(),
        &kd(),
        None,
        &[einheit("f1/a.md", HASH_A, Kopf::Fehlt)],
    )
    .regeldatei;
    let mut befunde = Vec::new();
    let s = stempel(
        &klassen(),
        &regeln,
        &einheit("f1/a.md", HASH_A, kopf),
        &mut befunde,
    );
    (s, befunde)
}

#[test]
fn the_folder_of_a_note() {
    assert_eq!(ordner_von("a/b/c.md"), "a/b");
    assert_eq!(ordner_von("a/c.md"), "a");
    assert_eq!(ordner_von("c.md"), "");
    assert_eq!(ordner_von(""), "");
}

#[test]
fn the_nearest_entry_covers_by_whole_parts() {
    let karte: BTreeMap<String, u8> = ["projekte", "projekte/garten", "x"]
        .iter()
        .map(|k| ((*k).to_owned(), 0))
        .collect();
    assert_eq!(
        naechster(&karte, "projekte/garten/beet"),
        Some("projekte/garten")
    );
    assert_eq!(
        naechster(&karte, "projekte/garten"),
        Some("projekte/garten")
    );
    assert_eq!(naechster(&karte, "projekte/gartenzaun"), Some("projekte"));
    assert_eq!(naechster(&karte, "projekte"), Some("projekte"));
    assert_eq!(naechster(&karte, "x/y/z"), Some("x"));
    assert_eq!(naechster(&karte, "xx"), None);
    assert_eq!(naechster(&karte, "y"), None);
    assert_eq!(naechster(&karte, ""), None);
}

#[test]
fn the_root_entry_covers_only_the_root() {
    let karte: BTreeMap<String, u8> = [(String::new(), 0)].into_iter().collect();
    assert_eq!(naechster(&karte, ""), Some(""));
    assert_eq!(naechster(&karte, "a"), None);
    assert_eq!(naechster(&karte, "a/b"), None);
}

#[test]
fn the_order_of_the_kinds_is_the_order_of_their_codes() {
    let alle = [
        BefundArt::KopfNiedriger,
        BefundArt::KopfUnbekannt,
        BefundArt::KopfUnlesbar,
        BefundArt::KundeUnbekannt,
        BefundArt::NiedrigerAlsHeute,
        BefundArt::OhneEintrag,
    ];
    let codes: Vec<&str> = alle.iter().map(|a| a.code()).collect();
    let mut sortiert = codes.clone();
    sortiert.sort_unstable();
    assert_eq!(codes, sortiert);
    assert!(alle.is_sorted());
    let blockierend: Vec<bool> = alle.iter().map(|a| a.blockiert()).collect();
    assert_eq!(blockierend, [false, false, false, false, true, false]);
}

#[test]
fn the_codes_of_the_origins_read_back() {
    for h in [Herkunft::Zuordnung, Herkunft::IstStand, Herkunft::Vorgabe] {
        assert_eq!(Herkunft::aus_code(h.code()), Some(h));
    }
    assert_eq!(Herkunft::aus_code("x"), None);
}

fn regeldatei() -> Regeldatei {
    Regeldatei {
        klassen_sha256: HASH_A.to_owned(),
        vorgabe: "intern".to_owned(),
        altklassen: kd().altklassen,
        altkunden: BTreeMap::new(),
        ordner: BTreeMap::from([
            (
                "f1".to_owned(),
                Regel {
                    klasse: "intern".to_owned(),
                    kunden: Vec::new(),
                    herkunft: Herkunft::Zuordnung,
                    senken: false,
                },
            ),
            (
                "f2".to_owned(),
                Regel {
                    klasse: "kundendaten".to_owned(),
                    kunden: vec!["k-rad".to_owned()],
                    herkunft: Herkunft::IstStand,
                    senken: true,
                },
            ),
        ]),
    }
}

#[test]
fn the_bytes_of_the_rule_file_are_canonical() {
    let soll = format!(
        concat!(
            r#"{{"altklassen":{{"CONFIDENTIAL":"vertraulich","CUSTOMER":"kundendaten","INTERNAL":"intern","PUBLIC":"oeffentlich"}},"#,
            r#""altkunden":{{}},"fassung":1,"klassen_sha256":"{}","#,
            r#""ordner":{{"f1":{{"herkunft":"zuordnung","klasse":"intern","kunden":[]}},"#,
            r#""f2":{{"herkunft":"ist-stand","klasse":"kundendaten","kunden":["k-rad"],"senken":true}}}},"#,
            r#""vorgabe":"intern"}}"#,
            "\n"
        ),
        HASH_A
    );
    assert_eq!(
        String::from_utf8(regeldatei().bytes()).expect("utf-8"),
        soll
    );
}

#[test]
fn the_bytes_of_the_stamps_are_canonical() {
    let stand = Klassenstand {
        regeln_sha256: HASH_B.to_owned(),
        einheiten: vec![Stempel {
            rel: "f1/a.md".to_owned(),
            sha256: HASH_A.to_owned(),
            geerbt: "intern".to_owned(),
            klasse: None,
            kunden: Vec::new(),
            herkunft: Herkunft::Vorgabe,
        }],
    };
    let soll = format!(
        concat!(
            r#"{{"einheiten":[{{"geerbt":"intern","herkunft":"vorgabe","klasse":null,"kunden":[],"#,
            r#""rel":"f1/a.md","sha256":"{}"}}],"fassung":1,"regeln_sha256":"{}"}}"#,
            "\n"
        ),
        HASH_A, HASH_B
    );
    assert_eq!(String::from_utf8(stand.bytes()).expect("utf-8"), soll);
}

#[test]
fn both_files_read_back_what_they_wrote() {
    let regeln = regeldatei();
    assert_eq!(Regeldatei::lesen(&regeln.bytes(), &klassen()), Ok(regeln));
    let r = rechnen(
        &klassen(),
        &kd(),
        None,
        &[
            einheit(
                "f1/a.md",
                HASH_A,
                felder(Some(text("vertraulich")), Some(text("k-brot"))),
            ),
            einheit("f3/b.md", HASH_B, Kopf::Fehlt),
        ],
    );
    assert_eq!(
        Regeldatei::lesen(&r.regeldatei.bytes(), &klassen()),
        Ok(r.regeldatei)
    );
    assert_eq!(
        Klassenstand::lesen(&r.klassenstand.bytes(), &klassen()),
        Ok(r.klassenstand)
    );
}

#[test]
fn a_rule_file_with_a_wrong_form_is_unreadable() {
    let gut = String::from_utf8(regeldatei().bytes()).expect("utf-8");
    let schlecht = [
        gut.replace(r#""fassung":1"#, r#""fassung":2"#),
        gut.replace(r#""fassung":1,"#, ""),
        gut.replace(r#""fassung":1"#, r#""fassung":1,"extra":1"#),
        gut.replace(r#""vorgabe":"intern""#, r#""vorgabe":"nie""#),
        gut.replace(r#""senken":true"#, r#""senken":false"#),
        gut.replace(r#""herkunft":"zuordnung""#, r#""herkunft":"vorgabe""#),
        gut.replace(r#""kunden":["k-rad"]"#, r#""kunden":["k-rad","k-rad"]"#),
        gut.replace(HASH_A, "abc"),
        gut.replace(r#""f1""#, r#""f1/""#),
        gut.replace(r#""f1""#, r#"".git""#),
        gut.replace(r#""CUSTOMER":"kundendaten""#, r#""CUSTOM":"kundendaten""#),
        "[]".to_owned(),
    ];
    for text in &schlecht {
        assert_eq!(
            Regeldatei::lesen(text.as_bytes(), &klassen()),
            Err(Fehler::Unlesbar("regeldatei")),
            "{text}"
        );
    }
}

#[test]
fn stamps_that_are_not_sorted_or_wrong_are_unreadable() {
    let r = rechnen(
        &klassen(),
        &kd(),
        None,
        &[
            einheit("f1/a.md", HASH_A, Kopf::Fehlt),
            einheit("f1/b.md", HASH_B, Kopf::Fehlt),
        ],
    );
    let gut = String::from_utf8(r.klassenstand.bytes()).expect("utf-8");
    assert!(Klassenstand::lesen(gut.as_bytes(), &klassen()).is_ok());
    let schlecht = [
        gut.replace("f1/a.md", "f1/c.md"),
        gut.replace("f1/b.md", "f1/a.md"),
        gut.replace(r#""klasse":null"#, r#""klasse":"nie""#),
        gut.replace(r#""herkunft":"zuordnung""#, r#""herkunft":"x""#),
        gut.replace(r#""geerbt":"intern""#, r#""geerbt":"nie""#),
        gut.replace(r#""fassung":1"#, r#""fassung":2"#),
        gut.replace(HASH_A, "abc"),
    ];
    for text in &schlecht {
        assert_eq!(
            Klassenstand::lesen(text.as_bytes(), &klassen()),
            Err(Fehler::Unlesbar("klassenstand")),
            "{text}"
        );
    }
}

#[test]
fn a_folder_without_entry_gets_the_default_class_and_a_finding() {
    let r = rechnen(
        &klassen(),
        &kd(),
        None,
        &[
            einheit("f3/x.md", HASH_B, Kopf::Fehlt),
            einheit("f1/a.md", HASH_A, Kopf::Fehlt),
        ],
    );
    assert!(!r.blockiert());
    assert_eq!(arten(&r.befunde), [("ohne-eintrag", "f3")]);
    let zeilen: Vec<(&str, &str, Herkunft)> = r
        .ordner
        .iter()
        .map(|z| (z.rel.as_str(), z.klasse.as_str(), z.herkunft))
        .collect();
    assert_eq!(
        zeilen,
        [
            ("f1", "intern", Herkunft::Zuordnung),
            ("f3", "intern", Herkunft::Vorgabe)
        ]
    );
    let rels: Vec<&str> = r
        .klassenstand
        .einheiten
        .iter()
        .map(|s| s.rel.as_str())
        .collect();
    assert_eq!(rels, ["f1/a.md", "f3/x.md"]);
    assert_eq!(r.klassenstand.einheiten[1].herkunft, Herkunft::Vorgabe);
    assert_eq!(
        r.klassenstand.regeln_sha256,
        sha256_hex(&r.regeldatei.bytes())
    );
    assert_eq!(r.regeldatei.klassen_sha256, kd().sha256);
    assert!(!r.regeldatei.ordner.contains_key("f3"));
}

#[test]
fn an_entry_below_the_old_state_blocks_unless_it_may_lower() {
    let alt = ist(&[("f1", "vertraulich")], "intern");
    let r = rechnen(
        &klassen(),
        &kd(),
        Some(&alt),
        &[einheit("f1/a.md", HASH_A, Kopf::Fehlt)],
    );
    assert!(r.blockiert());
    assert_eq!(arten(&r.befunde), [("niedriger-als-heute", "f1")]);
    assert_eq!(r.ordner[0].klasse, "vertraulich");
    assert_eq!(r.ordner[0].ist.as_deref(), Some("vertraulich"));
    assert_eq!(r.regeldatei.ordner["f1"].klasse, "vertraulich");

    let text = KD_SENKEN;
    let kd = crate::eingabe::klassendatei_lesen(text.as_bytes(), &klassen()).expect("valid");
    let r = rechnen(
        &klassen(),
        &kd,
        Some(&alt),
        &[einheit("f1/a.md", HASH_A, Kopf::Fehlt)],
    );
    assert!(!r.blockiert());
    assert_eq!(r.befunde, [] as [Befund; 0]);
    assert_eq!(r.ordner[0].klasse, "intern");
    assert!(r.regeldatei.ordner["f1"].senken);
}

const KD_SENKEN: &str = r#"{"fassung":1,"altklassen":{"PUBLIC":"oeffentlich","INTERNAL":"intern","CONFIDENTIAL":"vertraulich","CUSTOMER":"kundendaten"},"ordner":{"f1":{"klasse":"intern","senken":true}},"vorgabe":"intern"}"#;

#[test]
fn the_old_state_lifts_a_folder_without_entry_without_a_finding() {
    let alt = ist(&[("f3", "vertraulich")], "intern");
    let r = rechnen(
        &klassen(),
        &kd(),
        Some(&alt),
        &[einheit("f3/x.md", HASH_A, Kopf::Fehlt)],
    );
    assert!(!r.blockiert());
    assert_eq!(arten(&r.befunde), [("ohne-eintrag", "f3")]);
    assert_eq!(r.ordner[0].klasse, "vertraulich");
    assert_eq!(r.ordner[0].herkunft, Herkunft::IstStand);
    assert_eq!(r.regeldatei.ordner["f3"].herkunft, Herkunft::IstStand);
    assert!(!r.regeldatei.ordner["f3"].senken);
    assert_eq!(r.klassenstand.einheiten[0].geerbt, "vertraulich");
}

#[test]
fn a_root_note_above_the_default_class_makes_an_entry_for_the_root() {
    let alt = ist(&[], "vertraulich");
    let r = rechnen(
        &klassen(),
        &kd(),
        Some(&alt),
        &[einheit("wurzel.md", HASH_A, Kopf::Fehlt)],
    );
    assert_eq!(r.regeldatei.ordner[""].klasse, "vertraulich");
    assert_eq!(r.klassenstand.einheiten[0].geerbt, "vertraulich");
    assert_eq!(
        Regeldatei::lesen(&r.regeldatei.bytes(), &klassen()),
        Ok(r.regeldatei)
    );
}

#[test]
fn the_head_only_lifts() {
    let (s, b) = stempel_von(felder(Some(text("vertraulich")), None));
    assert_eq!(s.klasse.as_deref(), Some("vertraulich"));
    assert_eq!(s.geerbt, "intern");
    assert_eq!(b, [] as [Befund; 0]);

    let (s, b) = stempel_von(felder(Some(text(" PUBLIC ")), None));
    assert_eq!(s.klasse, None);
    assert_eq!(arten(&b), [("kopf-niedriger", "f1/a.md")]);

    let (s, b) = stempel_von(felder(Some(text("INTERNAL")), None));
    assert_eq!(s.klasse, None);
    assert_eq!(b, [] as [Befund; 0]);

    let (s, b) = stempel_von(felder(Some(text("CONFIDENTIAL")), None));
    assert_eq!(s.klasse.as_deref(), Some("vertraulich"));
    assert_eq!(b, [] as [Befund; 0]);
}

#[test]
fn an_unknown_or_odd_head_class_counts_as_the_highest() {
    for wert in [
        Some(text("geheim")),
        Some(text("")),
        Some(Roh::Liste(vec!["intern".to_owned()])),
    ] {
        let (s, b) = stempel_von(felder(wert, None));
        assert_eq!(s.klasse.as_deref(), Some("kundendaten"));
        assert_eq!(arten(&b), [("kopf-unbekannt", "f1/a.md")]);
    }
}

#[test]
fn an_unreadable_head_counts_as_the_highest() {
    let (s, b) = stempel_von(Kopf::Unlesbar);
    assert_eq!(s.klasse.as_deref(), Some("kundendaten"));
    assert_eq!(arten(&b), [("kopf-unlesbar", "f1/a.md")]);
    let (s, b) = stempel_von(Kopf::Fehlt);
    assert_eq!(s.klasse, None);
    assert_eq!(b, [] as [Befund; 0]);
}

#[test]
fn the_customers_of_the_head_are_read() {
    let (s, b) = stempel_von(felder(None, Some(text(" k-rad , k-brot ,, k-rad"))));
    assert_eq!(s.kunden, ["k-brot", "k-rad"]);
    assert_eq!(b, [] as [Befund; 0]);

    let (s, b) = stempel_von(felder(None, Some(text("-"))));
    assert_eq!(s.kunden, [] as [String; 0]);
    assert_eq!(b, [] as [Befund; 0]);

    let (s, b) = stempel_von(felder(None, Some(text("k-xyz"))));
    assert_eq!(s.kunden, ["k-xyz"]);
    assert_eq!(arten(&b), [("kunde-unbekannt", "f1/a.md")]);

    let liste = Some(Roh::Liste(vec![" k-brot ".to_owned(), "a,b".to_owned()]));
    let (s, b) = stempel_von(felder(None, liste));
    assert_eq!(s.kunden, ["a,b", "k-brot"]);
    assert_eq!(arten(&b), [("kunde-unbekannt", "f1/a.md")]);

    let leer = Some(Roh::Liste(vec![String::new()]));
    let (s, b) = stempel_von(felder(None, leer));
    assert_eq!(s.kunden, [""]);
    assert_eq!(arten(&b), [("kunde-unbekannt", "f1/a.md")]);
}

#[test]
fn the_folder_customers_join_the_head_customers() {
    let r = rechnen(
        &klassen(),
        &kd(),
        None,
        &[einheit(
            "f2/c.md",
            HASH_A,
            felder(None, Some(text("k-brot"))),
        )],
    );
    assert_eq!(r.klassenstand.einheiten[0].kunden, ["k-brot", "k-rad"]);
    assert_eq!(r.ordner[0].kunden, ["k-rad"]);
}

#[test]
fn findings_are_sorted_by_note_then_kind_without_duplicates() {
    let r = rechnen(
        &klassen(),
        &kd(),
        None,
        &[
            einheit("f3/b.md", HASH_B, Kopf::Unlesbar),
            einheit(
                "f3/a.md",
                HASH_A,
                felder(Some(text("geheim")), Some(text("k-xyz,k-zzz"))),
            ),
        ],
    );
    assert_eq!(
        arten(&r.befunde),
        [
            ("ohne-eintrag", "f3"),
            ("kopf-unbekannt", "f3/a.md"),
            ("kunde-unbekannt", "f3/a.md"),
            ("kopf-unlesbar", "f3/b.md"),
        ]
    );
}

#[test]
fn the_rule_file_translates_an_old_state_like_the_class_file() {
    let regeln = regeldatei();
    let kd = regeln.als_klassendatei();
    assert_eq!(kd.altklassen, regeln.altklassen);
    assert_eq!(kd.altkunden, regeln.altkunden);
    assert_eq!(kd.vorgabe, "intern");
    assert_eq!(kd.sha256, regeln.klassen_sha256);
    assert!(kd.ordner.is_empty());
    let text = br#"{"folders":{"a":{"class":"CUSTOMER"}},"folder_default":{"class":"PUBLIC"}}"#;
    let ist = crate::eingabe::ist_lesen(text, &klassen(), &kd).expect("valid");
    assert_eq!(ist.ordner["a"].klasse, "kundendaten");
    assert_eq!(ist.vorgabe.klasse, "oeffentlich");
}

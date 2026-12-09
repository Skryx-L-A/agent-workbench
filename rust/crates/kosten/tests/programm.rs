//! The core over the file system ([`DateiUmgebung`]) with a real chain written by `formate`, and the program
//! `werkbank-kosten` itself.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use kosten::datei::{DateiUmgebung, GEAENDERT, monatsdatei};
use kosten::kern::{Ausgang, Einstellung, lauf};
use serde_json::{Value, json};

/// 2026-11-30T12:00:00.000Z and 2026-12-01T00:00:00.000Z in milliseconds.
const NOV_30: i64 = 1_796_040_000_000;
const DEZ_01: i64 = 1_796_083_200_000;

const PROGRAMM: &str = env!("CARGO_BIN_EXE_werkbank-kosten");

/// A fresh folder for one test below the target folder of the tests.
fn frisch(name: &str) -> PathBuf {
    let ordner = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("kosten-programm")
        .join(name);
    if ordner.exists() {
        fs::remove_dir_all(&ordner).expect("alter Ordner entfernt");
    }
    fs::create_dir_all(&ordner).expect("Ordner angelegt");
    ordner
}

fn einstellung() -> Einstellung {
    Einstellung {
        an: true,
        budgets: vec![kosten::kern::Budget {
            ziel: kosten::kern::Ziel::Kunde("k-eins".to_owned()),
            grenze: 8_100_000,
        }],
        kunden: BTreeMap::from([("p-eins".to_owned(), "k-eins".to_owned())]),
        waehrung: Some("EUR".to_owned()),
        einheit: Some(9),
    }
}

/// Appends a line `modell.aufruf` (contract 7) through the writer of `formate`.
fn aufruf_zeile(ordner: &Path, zeit_ms: i64, sitzung: &str, kosten: u64) {
    let zeile = json!({"aktionsname": "modell.aufruf", "anbieter": "anb-cloud-a", "einheit": 9, "ergebnis": "ok",
        "grund": null, "kosten": kosten, "kunde": null, "modell": "cloud-beispiel/modell-a", "route": "cloud-beispiel",
        "sitzung": sitzung, "status": 200, "token_aus": 1, "token_ein": 1, "waehrung": "EUR"});
    formate::kette::anhaengen_zeile(ordner, "gateway", zeit_ms, &zeile).expect("Zeile angehaengt");
}

fn args(teile: &[&str]) -> Vec<String> {
    teile.iter().map(|t| (*t).to_owned()).collect()
}

fn auswertung(protokoll: &Path, export: Option<&Path>) -> Ausgang {
    let p = protokoll.to_str().expect("Pfad");
    let mut a = args(&[
        "auswertung",
        "--protokoll",
        p,
        "--von",
        "2026-11",
        "--bis",
        "2026-12",
    ]);
    if let Some(e) = export {
        a.push("--export".to_owned());
        a.push(e.to_str().expect("Pfad").to_owned());
    }
    lauf(&a, &mut DateiUmgebung::neu(Ok(einstellung())))
}

fn json_aus(a: &Ausgang) -> Value {
    serde_json::from_str(&a.stdout).expect("stdout ist JSON")
}

#[test]
fn monatsdateien() {
    assert!(monatsdatei("gateway-2026-12.jsonl"));
    assert!(monatsdatei("gateway-2026-01.jsonl"));
    assert!(!monatsdatei("gateway-2026-13.jsonl"));
    assert!(!monatsdatei("gateway-2026-12.jsonl.bak"));
    assert!(!monatsdatei("gateway.anker.jsonl"));
    assert!(!monatsdatei("stelle-2026-12.jsonl"));
    assert!(!monatsdatei("gateway-2026-1.jsonl"));
}

#[test]
fn echte_kette_ueber_zwei_monate_mit_export() {
    let wurzel = frisch("zwei-monate");
    let protokoll = wurzel.join("protokoll");
    fs::create_dir(&protokoll).expect("Ordner");
    aufruf_zeile(&protokoll, NOV_30, "s-1", 8_100_000);
    aufruf_zeile(&protokoll, DEZ_01, "s-2", 5);
    fs::write(protokoll.join("gateway-2026-12.jsonl.bak"), "kein JSON\n").expect("fremde Datei");
    let export = wurzel.join("abrechnung.csv");
    let aus = auswertung(&protokoll, Some(&export));
    assert_eq!(aus.exit, 0, "{}", aus.stdout);
    let wert = json_aus(&aus);
    assert_eq!(wert["kostenzeilen"], json!(2));
    assert_eq!(wert["gesamt"]["summe"], json!("8100005"));
    assert_eq!(wert["je_monat"][0]["monat"], json!("2026-11"));
    assert_eq!(wert["je_monat"][1]["summe"], json!("5"));
    assert_eq!(wert["export"], json!({"zeilen": 2}));
    // contract 7 lines carry no project: they count to no customer budget
    assert_eq!(wert["warnungen"], json!([]));
    let csv = fs::read_to_string(&export).expect("Export");
    assert_eq!(
        csv,
        "monat;projekt;kunde;art;anzahl;ohne_preis;waehrung;einheit;summe;betrag\r\n\
         2026-11;;;aufruf;1;0;EUR;9;8100000;0.008100000\r\n\
         2026-12;;;aufruf;1;0;EUR;9;5;0.000000005\r\n"
    );
    assert!(!wurzel.join("abrechnung.csv.neu").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modus = fs::metadata(&export).expect("Rechte").permissions().mode() & 0o777;
        assert_eq!(modus, 0o600);
    }
}

#[test]
fn geaenderte_zeile_bricht_die_kette() {
    let protokoll = frisch("geaendert");
    aufruf_zeile(&protokoll, DEZ_01, "s-1", 3);
    aufruf_zeile(&protokoll, DEZ_01 + 1, "s-1", 4);
    let datei = protokoll.join("gateway-2026-12.jsonl");
    let text = fs::read_to_string(&datei).expect("Datei");
    fs::write(&datei, text.replacen("\"kosten\":3", "\"kosten\":2", 1)).expect("geaendert");
    let aus = auswertung(&protokoll, None);
    assert_eq!(aus.exit, 65);
    assert_eq!(
        json_aus(&aus),
        json!({"bruch": {"datei": "gateway-2026-12.jsonl", "grund": "kette_gebrochen", "zeile": 2},
            "code": "ka.kette_bruch", "ok": false})
    );
    assert_eq!(GEAENDERT, "geaendert_nach_pruefung");
}

#[test]
fn erster_fehler_je_art_zaehlt() {
    let protokoll = frisch("erster-fehler");
    aufruf_zeile(&protokoll, DEZ_01, "s-1", 1);
    aufruf_zeile(&protokoll, DEZ_01 + 1, "ps_eins", 1);
    aufruf_zeile(&protokoll, DEZ_01 + 2, "ft_zwei", 1);
    let aus = auswertung(&protokoll, None);
    assert_eq!(
        (aus.exit, json_aus(&aus)),
        (
            65,
            json!({"code": "ka.zeile_form", "datei": "gateway-2026-12.jsonl", "feld": "sitzung", "ok": false,
                "zeile": 2})
        )
    );
    let gemischt = frisch("erste-mischung");
    for (i, waehrung) in ["EUR", "USD", "CHF"].iter().enumerate() {
        let zeile = json!({"aktionsname": "modell.aufruf", "anbieter": "anb-cloud-a", "einheit": 9, "ergebnis": "ok",
            "grund": null, "kosten": 1, "kunde": null, "modell": "cloud-beispiel/modell-a", "route": "cloud-beispiel",
            "sitzung": "s-1", "status": 200, "token_aus": 1, "token_ein": 1, "waehrung": waehrung});
        let zeit = DEZ_01 + i64::try_from(i).expect("klein");
        formate::kette::anhaengen_zeile(&gemischt, "gateway", zeit, &zeile)
            .expect("Zeile angehaengt");
    }
    let aus = auswertung(&gemischt, None);
    assert_eq!(
        (aus.exit, json_aus(&aus)),
        (
            65,
            json!({"code": "ka.waehrung_gemischt", "datei": "gateway-2026-12.jsonl", "ok": false, "zeile": 2})
        )
    );
}

#[test]
fn export_ueberschreibt_nie() {
    let wurzel = frisch("export-da");
    let export = wurzel.join("abrechnung.csv");
    fs::write(&export, "alt").expect("alte Datei");
    let aus = auswertung(&wurzel, Some(&export));
    assert_eq!(
        (aus.exit, aus.stdout.as_str()),
        (73, "{\"code\":\"ka.export_vorhanden\",\"ok\":false}\n")
    );
    assert_eq!(fs::read_to_string(&export).expect("alt"), "alt");
}

#[test]
fn export_nicht_schreibbar() {
    let wurzel = frisch("export-weg");
    let export = wurzel.join("fehlt").join("abrechnung.csv");
    let aus = auswertung(&wurzel, Some(&export));
    assert_eq!(
        (aus.exit, aus.stdout.as_str()),
        (73, "{\"code\":\"ka.export_schreiben\",\"ok\":false}\n")
    );
    assert!(!export.exists());
}

#[test]
fn ordner_fehlt_und_leerer_ordner() {
    let wurzel = frisch("leer");
    let aus = auswertung(&wurzel.join("fehlt"), None);
    assert_eq!(
        (aus.exit, aus.stdout.as_str()),
        (66, "{\"code\":\"ka.protokoll_fehlt\",\"ok\":false}\n")
    );
    let aus = auswertung(&wurzel, None);
    assert_eq!(aus.exit, 0);
    let wert = json_aus(&aus);
    assert_eq!(wert["kostenzeilen"], json!(0));
    assert_eq!(
        (wert["waehrung"].clone(), wert["einheit"].clone()),
        (json!("EUR"), json!(9))
    );
    assert_eq!(wert["budgets"].as_array().map(Vec::len), Some(2));
}

#[test]
fn programm_aufruffehler() {
    let aus = Command::new(PROGRAMM).output().expect("Programm laeuft");
    assert_eq!(aus.status.code(), Some(64));
    assert_eq!(aus.stdout, b"");
    assert_eq!(aus.stderr, b"ka.aufruf\n");
}

#[test]
fn ungueltige_einstellung_meldet_vorgabe() {
    // An einheit above 9 is outside the bounds; the program does not trust the loader and ends fail closed.
    let protokoll = frisch("ungueltig");
    aufruf_zeile(&protokoll, DEZ_01, "s-1", 3);
    let mut e = einstellung();
    e.einheit = Some(10);
    let p = protokoll.to_str().expect("Pfad");
    let a = args(&[
        "auswertung",
        "--protokoll",
        p,
        "--von",
        "2026-12",
        "--bis",
        "2026-12",
    ]);
    let aus = lauf(&a, &mut DateiUmgebung::neu(Ok(e)));
    assert_eq!(aus.exit, 78);
    assert_eq!(
        json_aus(&aus),
        json!({"code": "ka.vorgabe", "grund": "kosten.einstellung_ungueltig", "ok": false})
    );
}

/// The program reads the company default of the system. On a system without its folder (every test machine) the reader
/// refuses it: `ka.vorgabe` with `firmenvorgabe.datei_unsicher`, fail closed. Where the folder exists, the program gives
/// what the library gives for the same file.
#[test]
fn programm_liest_die_firmenvorgabe_des_systems() {
    let wurzel = frisch("programm");
    let aus = Command::new(PROGRAMM)
        .args(["auswertung", "--protokoll"])
        .arg(&wurzel)
        .args(["--von", "2026-12", "--bis", "2026-12"])
        .output()
        .expect("Programm laeuft");
    let ordner_da = cfg!(unix)
        && Path::new(kosten::anschluss::FIRMENVORGABE_PFAD)
            .parent()
            .is_some_and(Path::exists);
    if ordner_da {
        let erwartet = match kosten::anschluss::einstellung() {
            Err(grund) => json!({"code": "ka.vorgabe", "grund": grund, "ok": false}),
            Ok(e) if !e.an => json!({"code": "ka.aus", "ok": false}),
            Ok(_) => return,
        };
        assert_eq!(
            serde_json::from_slice::<Value>(&aus.stdout).ok(),
            Some(erwartet)
        );
    } else {
        assert_eq!(aus.status.code(), Some(78));
        assert_eq!(
            aus.stdout,
            b"{\"code\":\"ka.vorgabe\",\"grund\":\"firmenvorgabe.datei_unsicher\",\"ok\":false}\n"
        );
    }
}

/// The reader with a company default in a test folder of the own user (test mode of `vorgabe-leser`, without parents).
#[cfg(unix)]
mod firmenvorgabe {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use kosten::anschluss::lesen;
    use kosten::kern::Ziel;
    use serde_json::json;

    /// A folder 0755 of the own user and the path of the file in it; with `inhalt` the file 0644.
    fn ort(name: &str, inhalt: Option<&serde_json::Value>) -> (String, vorgabe_leser::Eigner) {
        let ordner = super::frisch(&format!("vorgabe-{name}"));
        fs::set_permissions(&ordner, fs::Permissions::from_mode(0o755))
            .expect("Rechte des Ordners");
        let datei: PathBuf = ordner.join(vorgabe_leser::NAME);
        if let Some(i) = inhalt {
            fs::write(&datei, i.to_string()).expect("Vorgabe geschrieben");
            fs::set_permissions(&datei, fs::Permissions::from_mode(0o644))
                .expect("Rechte der Datei");
        }
        let uid = fs::metadata(&ordner).expect("Ordner").uid();
        (
            datei.to_str().expect("Pfad").to_owned(),
            vorgabe_leser::Eigner::pruefmodus(uid),
        )
    }

    #[test]
    fn gesetzte_werte() {
        let (pfad, eigner) = ort(
            "an",
            Some(&json!({"admins": [], "leseklassen": [], "werte": {
                "kosten.auswertung": true,
                "kosten.budgets": [{"projekt": "p-eins", "grenze": 10}],
                "kosten.kunden": {"p-eins": "k-eins"},
                "kosten.preise": {"waehrung": "EUR", "einheit": 9, "routen": {}}
            }})),
        );
        let e = lesen(&pfad, eigner).expect("Einstellung");
        assert!(e.an);
        assert_eq!(e.budgets.len(), 1);
        assert_eq!(e.budgets[0].ziel, Ziel::Projekt("p-eins".to_owned()));
        assert_eq!(e.budgets[0].grenze, 10);
        assert_eq!(e.kunden.get("p-eins").map(String::as_str), Some("k-eins"));
        assert_eq!((e.waehrung.as_deref(), e.einheit), (Some("EUR"), Some(9)));
    }

    #[test]
    fn fehlende_datei_ist_aus() {
        let (pfad, eigner) = ort("fehlt", None);
        let e = lesen(&pfad, eigner).expect("Einstellung");
        assert!(!e.an);
        assert!(e.budgets.is_empty() && e.kunden.is_empty());
    }

    #[test]
    fn unsichere_und_kaputte_datei() {
        let (pfad, eigner) = ort("unsicher", Some(&json!({"admins": [], "leseklassen": []})));
        fs::set_permissions(&pfad, fs::Permissions::from_mode(0o666)).expect("Rechte der Datei");
        assert_eq!(
            lesen(&pfad, eigner),
            Err("firmenvorgabe.datei_unsicher".to_owned())
        );
        let (pfad, eigner) = ort("kaputt", Some(&json!({"admins": "x"})));
        assert_eq!(
            lesen(&pfad, eigner),
            Err("firmenvorgabe.ladefehler".to_owned())
        );
        let (pfad, eigner) = ort(
            "wert",
            Some(&json!({"admins": [], "leseklassen": [], "werte": {"kosten.auswertung": 1}})),
        );
        assert_eq!(
            lesen(&pfad, eigner),
            Err("ebenen.wert_ungueltig".to_owned())
        );
        // a folder of another user is unsafe
        let (pfad, _) = ort("anderer", Some(&json!({"admins": [], "leseklassen": []})));
        let fremd = vorgabe_leser::Eigner::pruefmodus(u32::MAX - 1);
        assert!(Path::new(&pfad).exists());
        assert_eq!(
            lesen(&pfad, fremd),
            Err("firmenvorgabe.datei_unsicher".to_owned())
        );
    }
}

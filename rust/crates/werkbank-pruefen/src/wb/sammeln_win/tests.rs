//! Tests of the readers of `wb pruefen` under Windows: the decisions with their states, one counter-check per reader ("the query fails
//! -> `nicht_pruefbar`, never `ok`"), the limit of 10 s and the case "everything good -> `pruef.ok`".

use super::*;
use crate::wb::pruefen::{self, Laufzeit};
use formate::kette::sha256_hex;

/// The settings file that the package delivers; valid after contract 2.
const EINST_GUT: &str = include_str!("../../../../../spec/einstellungen/vorfuehrung.json");

const LAUF: &str = r#"{"einstellungen":"C:\\Users\\a\\AppData\\Local\\agent-workbench\\einstellungen.json","vault":"C:\\Users\\a\\AppData\\Local\\agent-workbench\\vault"}"#;

const VERSION: &str = "1.2.3";

/// The files that the manifest of the stand-in lists, with their bytes.
fn platte() -> Vec<(String, Vec<u8>)> {
    vec![
        ("bin/wb.exe".to_owned(), b"wb".to_vec()),
        ("lizenzen/sbom.cdx.json".to_owned(), b"{}".to_vec()),
    ]
}

fn manifest_bytes(bau: &str, version: &str) -> Vec<u8> {
    let dateien: Vec<serde_json::Value> = platte()
        .iter()
        .map(|(p, b)| {
            serde_json::json!({"pfad": p, "groesse": b.len(), "sha256": sha256_hex(b), "art": "programm"})
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({
        "fassung": 1, "paket": "werkbank", "version": version, "plattform": PLATTFORM,
        "bau": bau, "merkmale": [], "dateien": dateien, "bibliotheken": 1
    }))
    .expect("json")
}

/// A machine in which everything is as it should be.
#[derive(Clone)]
struct Attrappe {
    halter: Result<HalterRoh, Nein>,
    wfp: Result<WfpRoh, Nein>,
    laufordner: Result<bool, Nein>,
    lauf: Result<Vec<u8>, Nein>,
    einst: Result<Option<Vec<u8>>, Nein>,
    vault: Result<VaultBefund, Nein>,
    manifest: Result<Option<Vec<u8>>, Nein>,
    version: Result<String, Nein>,
    platte: Vec<(String, Vec<u8>)>,
    datei_fehler: bool,
    alle: Result<Vec<String>, Nein>,
    schlaf: Duration,
}

impl Attrappe {
    fn gut() -> Self {
        Attrappe {
            halter: Ok(HalterRoh {
                eingetragen: true,
                konto: Some(HALTER_KONTO.to_owned()),
                laeuft: true,
                pipe: true,
            }),
            wfp: Ok(WfpRoh {
                dienst_laeuft: true,
                gruppe: true,
                container: vec![
                    Container {
                        sperre_v4: true,
                        sperre_v6: true,
                    };
                    2
                ],
            }),
            laufordner: Ok(true),
            lauf: Ok(LAUF.as_bytes().to_vec()),
            einst: Ok(Some(EINST_GUT.as_bytes().to_vec())),
            vault: Ok(VaultBefund::Ok),
            manifest: Ok(Some(manifest_bytes("auslieferung", VERSION))),
            version: Ok(VERSION.to_owned()),
            platte: platte(),
            datei_fehler: false,
            alle: Ok(vec![
                "bin/wb.exe".to_owned(),
                "lizenzen/sbom.cdx.json".to_owned(),
                "manifest.json".to_owned(),
            ]),
            schlaf: Duration::ZERO,
        }
    }
}

impl Quelle for Attrappe {
    fn halter(&self) -> Result<HalterRoh, Nein> {
        std::thread::sleep(self.schlaf);
        self.halter.clone()
    }
    fn wfp(&self) -> Result<WfpRoh, Nein> {
        self.wfp.clone()
    }
    fn laufordner_da(&self) -> Result<bool, Nein> {
        self.laufordner
    }
    fn lauf_json(&self) -> Result<Vec<u8>, Nein> {
        self.lauf.clone()
    }
    fn einstellungen(&self, _: &str) -> Result<Option<Vec<u8>>, Nein> {
        self.einst.clone()
    }
    fn vault(&self, _: &str) -> Result<VaultBefund, Nein> {
        self.vault
    }
    fn manifest(&self) -> Result<Option<Vec<u8>>, Nein> {
        self.manifest.clone()
    }
    fn produktversion(&self) -> Result<String, Nein> {
        self.version.clone()
    }
    fn datei(&self, rel: &str) -> Result<Option<(u64, String)>, Nein> {
        if self.datei_fehler {
            return Err(Nein);
        }
        Ok(self
            .platte
            .iter()
            .find(|(p, _)| p == rel)
            .map(|(_, b)| (b.len() as u64, sha256_hex(b))))
    }
    fn alle_dateien(&self) -> Result<Vec<String>, Nein> {
        self.alle.clone()
    }
}

fn lage(a: &Attrappe) -> WinLage {
    sammeln(&Arc::new(a.clone()), &Ok(()), Duration::from_secs(5))
}

fn zeilen(l: &WinLage) -> Vec<String> {
    pruefen::bewerte(l).zeilen
}

// ---- everything good ----------------------------------------------------------------------------------------------

#[test]
fn everything_good_is_rc_0_with_all_six_checks() {
    let l = lage(&Attrappe::gut());
    assert_eq!(l.halter, Halter::Ok);
    assert_eq!(l.wfp, Wfp::Ok);
    assert_eq!(l.einstellungen, Einstellungen::Ok);
    assert_eq!(l.vault, Vault::Ok);
    assert_eq!(l.paketstand, Paketstand::Ok);
    assert_eq!(l.laufzeit, Laufzeit::Ok);
    let e = pruefen::bewerte(&l);
    assert_eq!(e.rc, 0);
    assert_eq!(
        e.zeilen,
        vec!["pruef.ok: Alle 6 Pruefungen bestanden.".to_owned()]
    );
}

// ---- halter -------------------------------------------------------------------------------------------------------

fn halter(f: impl FnOnce(&mut HalterRoh)) -> Halter {
    let mut r = Attrappe::gut().halter.expect("good");
    f(&mut r);
    halter_urteil(Ok(r))
}

#[test]
fn every_state_of_the_holder_has_its_case() {
    assert_eq!(halter(|_| {}), Halter::Ok);
    assert_eq!(halter(|r| r.eingetragen = false), Halter::Fehlt);
    assert_eq!(
        halter(|r| r.konto = Some("NT AUTHORITY\\SYSTEM".to_owned())),
        Halter::Konto
    );
    assert_eq!(
        halter(|r| r.konto = Some("nt service\\WB-HALTER".to_owned())),
        Halter::Ok,
        "the name of an account is compared without case"
    );
    assert_eq!(halter(|r| r.laeuft = false), Halter::Gestoppt);
    assert_eq!(halter(|r| r.pipe = false), Halter::Unkonfiguriert);
}

#[test]
fn the_holder_without_a_known_account_or_query_is_never_green() {
    assert_eq!(halter(|r| r.konto = None), Halter::NichtPruefbar);
    assert_eq!(halter_urteil(Err(Nein)), Halter::NichtPruefbar);
    // an unregistered service is `fehlt` even when the other fields look good
    assert_eq!(halter(|r| r.eingetragen = false), Halter::Fehlt);
    let mut a = Attrappe::gut();
    a.halter = Err(Nein);
    assert_eq!(lage(&a).halter, Halter::NichtPruefbar);
    assert_ne!(pruefen::bewerte(&lage(&a)).rc, 0);
}

// ---- wfp ----------------------------------------------------------------------------------------------------------

fn wfp(f: impl FnOnce(&mut WfpRoh)) -> Wfp {
    let mut r = Attrappe::gut().wfp.expect("good");
    f(&mut r);
    wfp_urteil(Ok(r))
}

#[test]
fn every_state_of_the_filters_has_its_case() {
    assert_eq!(wfp(|_| {}), Wfp::Ok);
    assert_eq!(wfp(|r| r.dienst_laeuft = false), Wfp::DienstFehlt);
    assert_eq!(wfp(|r| r.gruppe = false), Wfp::FilterFehlt);
    assert_eq!(wfp(|r| r.container[1].sperre_v4 = false), Wfp::SperreFehlt);
    assert_eq!(wfp(|r| r.container[0].sperre_v6 = false), Wfp::SperreFehlt);
    // no container at all: not yet applicable, never green (rc 20 with a note, decision of the orchestrator, 18.12.2026)
    assert_eq!(wfp(|r| r.container.clear()), Wfp::NochNichtAnwendbar);
    // the service is checked before the group, the group before the containers
    assert_eq!(
        wfp(|r| {
            r.dienst_laeuft = false;
            r.gruppe = false;
            r.container.clear();
        }),
        Wfp::DienstFehlt
    );
}

#[test]
fn the_filters_that_cannot_be_read_are_never_green() {
    assert_eq!(wfp_urteil(Err(Nein)), Wfp::NichtPruefbar);
    let mut a = Attrappe::gut();
    a.wfp = Err(Nein);
    assert_eq!(lage(&a).wfp, Wfp::NichtPruefbar);
    assert_eq!(pruefen::bewerte(&lage(&a)).rc, 1);
}

/// The collected machine before the first project: everything else good, no container yet: rc 20 with the note, never 0
/// (decision of the orchestrator, 18.12.2026).
#[test]
fn the_machine_before_the_first_project_gives_20() {
    let mut a = Attrappe::gut();
    if let Ok(r) = a.wfp.as_mut() {
        r.container.clear();
    }
    let l = lage(&a);
    assert_eq!(l.wfp, Wfp::NochNichtAnwendbar);
    let e = pruefen::bewerte(&l);
    assert_eq!(e.rc, 20);
    assert_eq!(e.zeilen, vec![pruefen::WFP_NOCH_NICHT_ANWENDBAR.to_owned()]);
}

// ---- before the first project (no run folder of the person) -------------------------------------------------------------

/// A machine right after the installation, before the first project: the holder runs with the start form, the engine names no
/// container, there is no run folder and so no `lauf.json`. The package is a delivery package (decision of the orchestrator,
/// 18.12.2026).
fn vor_dem_projekt() -> Attrappe {
    let mut a = Attrappe::gut();
    if let Ok(r) = a.halter.as_mut() {
        r.pipe = false;
    }
    if let Ok(r) = a.wfp.as_mut() {
        r.container.clear();
    }
    a.laufordner = Ok(false);
    a.lauf = Err(Nein);
    a
}

#[test]
fn before_the_first_project_holder_settings_and_vault_are_notes_and_the_result_is_20() {
    let l = lage(&vor_dem_projekt());
    assert_eq!(l.halter, Halter::NochNichtAnwendbar);
    assert_eq!(l.wfp, Wfp::NochNichtAnwendbar);
    assert_eq!(l.einstellungen, Einstellungen::NochNichtAnwendbar);
    assert_eq!(l.vault, Vault::NochNichtAnwendbar);
    let e = pruefen::bewerte(&l);
    assert_eq!(e.rc, 20);
    assert_eq!(
        e.zeilen,
        vec![
            pruefen::HALTER_NOCH_NICHT_ANWENDBAR.to_owned(),
            pruefen::WFP_NOCH_NICHT_ANWENDBAR.to_owned(),
            pruefen::EINST_NOCH_NICHT_ANWENDBAR.to_owned(),
            pruefen::VAULT_NOCH_NICHT_ANWENDBAR.to_owned(),
        ]
    );
}

/// The test build stays a finding before the first project (decision of the orchestrator, 18.12.2026): rc 1, one finding, the four
/// notes before `pruef.rot` and not counted.
#[test]
fn a_test_build_is_still_a_finding_before_the_first_project() {
    let mut a = vor_dem_projekt();
    a.manifest = Ok(Some(manifest_bytes("test", VERSION)));
    let e = pruefen::bewerte(&lage(&a));
    assert_eq!(e.rc, 1);
    assert_eq!(
        e.zeilen,
        vec![
            "pruef.paketstand_testbau: Das Paket ist ein Testbau.".to_owned(),
            pruefen::HALTER_NOCH_NICHT_ANWENDBAR.to_owned(),
            pruefen::WFP_NOCH_NICHT_ANWENDBAR.to_owned(),
            pruefen::EINST_NOCH_NICHT_ANWENDBAR.to_owned(),
            pruefen::VAULT_NOCH_NICHT_ANWENDBAR.to_owned(),
            "pruef.rot: 1 Befunde.".to_owned(),
        ]
    );
}

/// Counter-check 1: the run folder is there, so the three checks stay findings (the holder with the start form, `lauf.json` that
/// cannot be read).
#[test]
fn with_a_run_folder_the_three_checks_stay_findings() {
    let mut a = vor_dem_projekt();
    a.laufordner = Ok(true);
    let l = lage(&a);
    assert_eq!(l.halter, Halter::Unkonfiguriert);
    assert_eq!(l.einstellungen, Einstellungen::NichtPruefbar);
    assert_eq!(l.vault, Vault::NichtPruefbar);
    let e = pruefen::bewerte(&l);
    assert_eq!(e.rc, 1);
    assert_eq!(
        e.zeilen,
        vec![
            pruefen::HALTER_UNKONFIGURIERT.to_owned(),
            "pruef.einstellungen_nicht_pruefbar: Die Einstellungsdatei war nicht pruefbar."
                .to_owned(),
            "pruef.vault_nicht_pruefbar: Der Vault-Ordner war nicht pruefbar.".to_owned(),
            pruefen::WFP_NOCH_NICHT_ANWENDBAR.to_owned(),
            "pruef.rot: 3 Befunde.".to_owned(),
        ]
    );
}

/// Counter-check 2: an unreadable `lauf.json` in an existing run folder is a finding, whatever the cause (an unreadable file or
/// one of the wrong form), and so is a run folder whose existence cannot be told (fail closed).
#[test]
fn an_unreadable_lauf_json_or_an_unknown_run_folder_is_never_a_note() {
    for (laufordner, lauf) in [
        (Ok(true), Err(Nein)),
        (Ok(true), Ok(b"nope".to_vec())),
        (Err(Nein), Err(Nein)),
    ] {
        let mut a = vor_dem_projekt();
        a.laufordner = laufordner;
        a.lauf = lauf;
        let l = lage(&a);
        assert_eq!(
            l.einstellungen,
            Einstellungen::NichtPruefbar,
            "{laufordner:?}"
        );
        assert_eq!(l.vault, Vault::NichtPruefbar, "{laufordner:?}");
        assert_ne!(pruefen::bewerte(&l).rc, 20, "{laufordner:?}");
    }
    // the holder with the start form stays a finding when the run folder cannot be asked
    let mut a = vor_dem_projekt();
    a.laufordner = Err(Nein);
    assert_eq!(lage(&a).halter, Halter::Unkonfiguriert);
}

/// The note of the holder is made from the start form only: every other state of the holder stays, with or without a run folder.
#[test]
fn only_the_start_form_of_the_holder_becomes_a_note() {
    for h in [
        Halter::Ok,
        Halter::Fehlt,
        Halter::Konto,
        Halter::Gestoppt,
        Halter::NichtPruefbar,
    ] {
        assert_eq!(halter_vor_projekt(h, Ok(false)), h, "{h:?}");
    }
    assert_eq!(
        halter_vor_projekt(Halter::Unkonfiguriert, Ok(false)),
        Halter::NochNichtAnwendbar
    );
    assert_eq!(
        halter_vor_projekt(Halter::Unkonfiguriert, Ok(true)),
        Halter::Unkonfiguriert
    );
    assert_eq!(
        halter_vor_projekt(Halter::Unkonfiguriert, Err(Nein)),
        Halter::Unkonfiguriert
    );
    // a stopped holder before the first project is a finding as before
    let mut a = vor_dem_projekt();
    if let Ok(r) = a.halter.as_mut() {
        r.laeuft = false;
    }
    assert_eq!(lage(&a).halter, Halter::Gestoppt);
}

// ---- einstellungen ------------------------------------------------------------------------------------------------

#[test]
fn every_state_of_the_settings_has_its_case() {
    assert_eq!(
        einstellungen_urteil(Ok(Some(EINST_GUT.as_bytes().to_vec()))),
        Einstellungen::Ok
    );
    assert_eq!(einstellungen_urteil(Ok(None)), Einstellungen::Fehlt);
    assert_eq!(
        einstellungen_urteil(Ok(Some(b"nope".to_vec()))),
        Einstellungen::Ungueltig("einst.json_ungueltig".to_owned())
    );
    assert_eq!(
        einstellungen_urteil(Ok(Some(vec![b' '; EINST_MAX + 1]))),
        Einstellungen::Ungueltig("einst.zu_gross".to_owned())
    );
}

#[test]
fn an_invalid_settings_file_names_its_code_in_the_line() {
    let mut a = Attrappe::gut();
    a.einst = Ok(Some(b"{}".to_vec()));
    let z = zeilen(&lage(&a));
    assert!(
        z.iter().any(|x| x.starts_with(
            "pruef.einstellungen_ungueltig: Die Einstellungsdatei ist ungueltig (einst."
        )),
        "{z:?}"
    );
}

#[test]
fn the_settings_that_cannot_be_read_are_never_green() {
    assert_eq!(
        einstellungen_urteil(Err(Nein)),
        Einstellungen::NichtPruefbar
    );
    let mut a = Attrappe::gut();
    a.einst = Err(Nein);
    assert_eq!(lage(&a).einstellungen, Einstellungen::NichtPruefbar);
    // no `lauf.json`: the place of the file is not known
    let mut a = Attrappe::gut();
    a.lauf = Err(Nein);
    assert_eq!(lage(&a).einstellungen, Einstellungen::NichtPruefbar);
    assert_eq!(lage(&a).vault, Vault::NichtPruefbar);
}

#[test]
fn lauf_json_must_name_both_paths_as_text() {
    assert!(lauf_pfade(LAUF.as_bytes()).is_ok());
    for schlecht in [
        r#"{"vault":"C:\\v"}"#,
        r#"{"einstellungen":"C:\\e"}"#,
        r#"{"einstellungen":"C:\\e","vault":1}"#,
        r#"{"einstellungen":"","vault":"C:\\v"}"#,
        r#"{"einstellungen":"C:\\e","vault":"C:\\v","vault":"C:\\w"}"#,
        r#"["C:\\e","C:\\v"]"#,
        "nope",
    ] {
        assert_eq!(lauf_pfade(schlecht.as_bytes()), Err(Nein), "{schlecht}");
    }
    assert_eq!(lauf_pfade(&vec![b' '; LAUF_MAX + 1]), Err(Nein));
}

// ---- vault --------------------------------------------------------------------------------------------------------

#[test]
fn every_state_of_the_vault_has_its_case() {
    for (befund, soll) in [
        (VaultBefund::Ok, Vault::Ok),
        (VaultBefund::Fehlt, Vault::Fehlt),
        (VaultBefund::KeinOrdner, Vault::KeinOrdner),
        (VaultBefund::Rechte, Vault::Rechte),
    ] {
        assert_eq!(vault_urteil(Ok(befund)), soll);
    }
}

#[test]
fn the_vault_that_cannot_be_read_is_never_green() {
    assert_eq!(vault_urteil(Err(Nein)), Vault::NichtPruefbar);
    let mut a = Attrappe::gut();
    a.vault = Err(Nein);
    assert_eq!(lage(&a).vault, Vault::NichtPruefbar);
    assert_eq!(pruefen::bewerte(&lage(&a)).rc, 1);
}

// ---- paketstand ---------------------------------------------------------------------------------------------------

fn paket(a: &Attrappe) -> (Paketstand, PaketDetail) {
    paketstand_sammeln(a, Instant::now() + Duration::from_secs(5))
}

#[test]
fn a_valid_manifest_alone_is_not_green_when_the_package_differs() {
    // the manifest is valid, but the version differs: red although `Paketstand::Ok`
    let mut a = Attrappe::gut();
    a.version = Ok("9.9.9".to_owned());
    let l = lage(&a);
    assert_eq!(l.paketstand, Paketstand::Ok);
    let e = pruefen::bewerte(&l);
    assert_eq!(e.rc, 1);
    assert_eq!(
        e.zeilen[0],
        "pruef.paketstand_version: Die installierte Version weicht vom Manifest ab."
    );
}

#[test]
fn every_state_of_the_package_has_its_case() {
    let a = Attrappe::gut();
    assert_eq!(paket(&a), (Paketstand::Ok, PaketDetail::default()));

    let mut manifest = a.clone();
    manifest.manifest = Ok(None);
    assert_eq!(paket(&manifest).0, Paketstand::ManifestFehlt);
    manifest.manifest = Ok(Some(b"{}".to_vec()));
    assert_eq!(paket(&manifest).0, Paketstand::ManifestUngueltig);
    // a manifest of the Ubuntu package is no manifest of this one
    manifest.manifest = Ok(Some(
        String::from_utf8(manifest_bytes("auslieferung", VERSION))
            .expect("text")
            .replace(PLATTFORM, "ubuntu-26.04-x64")
            .into_bytes(),
    ));
    assert_eq!(paket(&manifest).0, Paketstand::ManifestUngueltig);

    let mut testpaket = a.clone();
    testpaket.manifest = Ok(Some(manifest_bytes("test", VERSION)));
    let (stand, detail) = paket(&testpaket);
    assert_eq!(stand, Paketstand::Ok);
    assert!(detail.testbau);

    let mut version = a.clone();
    version.version = Ok("1.2.4".to_owned());
    assert!(paket(&version).1.version_abweichend);

    let mut fehlend = a.clone();
    fehlend.platte.remove(0);
    assert_eq!(
        paket(&fehlend).1.dateien,
        vec![("bin/wb.exe".to_owned(), Abweichung::Fehlt)]
    );

    let mut anders = a.clone();
    anders.platte[1].1 = b"anders".to_vec();
    assert_eq!(
        paket(&anders).1.dateien,
        vec![("lizenzen/sbom.cdx.json".to_owned(), Abweichung::Abweichend)]
    );

    let mut fremd = a.clone();
    fremd
        .alle
        .as_mut()
        .expect("ok")
        .push("bin/Fremd.dll".to_owned());
    assert_eq!(
        paket(&fremd).1.dateien,
        vec![("bin/Fremd.dll".to_owned(), Abweichung::Fremd)]
    );
}

#[test]
fn the_manifest_is_never_a_foreign_file_and_names_are_compared_without_case() {
    let mut a = Attrappe::gut();
    a.alle = Ok(vec![
        "BIN/WB.EXE".to_owned(),
        "lizenzen/sbom.cdx.json".to_owned(),
        "Manifest.json".to_owned(),
    ]);
    assert_eq!(paket(&a), (Paketstand::Ok, PaketDetail::default()));
}

#[test]
fn a_foreign_file_with_a_name_that_is_not_ascii_shows_a_question_mark() {
    let mut a = Attrappe::gut();
    a.alle
        .as_mut()
        .expect("ok")
        .push("bin/\u{e4}.dll".to_owned());
    let z = zeilen(&lage(&a));
    assert!(
        z.contains(
            &"pruef.paketstand_datei_fremd: Die Datei bin/?.dll steht nicht im Manifest."
                .to_owned()
        ),
        "{z:?}"
    );
    assert!(z.iter().all(|x| x.is_ascii()));
}

#[test]
fn at_most_twenty_lines_of_files_then_the_count_of_the_rest() {
    let mut a = Attrappe::gut();
    for i in 0..25 {
        a.alle
            .as_mut()
            .expect("ok")
            .push(format!("bin/f{i:02}.dll"));
    }
    let z = zeilen(&lage(&a));
    assert_eq!(
        z.iter()
            .filter(|x| x.starts_with("pruef.paketstand_datei_fremd"))
            .count(),
        20
    );
    assert!(z.contains(&"pruef.paketstand_weitere: 5 weitere Dateien weichen ab.".to_owned()));
    assert_eq!(z.last().expect("last"), "pruef.rot: 21 Befunde.");
}

#[test]
fn the_package_that_cannot_be_read_is_never_green() {
    for aendern in [
        (|a: &mut Attrappe| a.manifest = Err(Nein)) as fn(&mut Attrappe),
        |a: &mut Attrappe| a.version = Err(Nein),
        |a: &mut Attrappe| a.datei_fehler = true,
        |a: &mut Attrappe| a.alle = Err(Nein),
    ] {
        let mut a = Attrappe::gut();
        aendern(&mut a);
        let l = lage(&a);
        assert_eq!(l.paketstand, Paketstand::NichtPruefbar);
        assert_eq!(l.paket, PaketDetail::default());
        let e = pruefen::bewerte(&l);
        assert_eq!(e.rc, 1);
        assert_eq!(
            e.zeilen[0],
            "pruef.paketstand_nicht_pruefbar: Der Paketstand war nicht pruefbar."
        );
    }
}

#[test]
fn a_passed_limit_makes_the_package_not_checkable() {
    let a = Attrappe::gut();
    let vorbei = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .expect("an instant one second ago");
    assert_eq!(
        paketstand_sammeln(&a, vorbei),
        (Paketstand::NichtPruefbar, PaketDetail::default())
    );
}

// ---- the limit of the check -----------------------------------------------------------------------------------------

#[test]
fn a_check_that_does_not_answer_in_time_is_not_checkable_and_the_others_still_count() {
    let mut a = Attrappe::gut();
    a.schlaf = Duration::from_secs(3);
    let t = Instant::now();
    let l = sammeln(&Arc::new(a), &Ok(()), Duration::from_millis(300));
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "the call waits for the limit only"
    );
    assert_eq!(l.halter, Halter::NichtPruefbar);
    assert_eq!(l.wfp, Wfp::Ok);
    assert_eq!(l.vault, Vault::Ok);
    assert_eq!(pruefen::bewerte(&l).rc, 1);
}

#[test]
fn the_load_check_decides_the_runtime_as_before() {
    let l = sammeln(
        &Arc::new(Attrappe::gut()),
        &Err(plattform::ladepfad::Befund::Abfrage {
            schritt: "x",
            code: 5,
        }),
        Duration::from_secs(5),
    );
    assert_eq!(l.laufzeit, Laufzeit::NichtPruefbar);
    assert_eq!(l.halter, Halter::Ok);
}

/// Outside Windows nothing can be read from the real machine: no check is green.
#[cfg(not(windows))]
#[test]
fn outside_windows_the_real_machine_gives_no_green_check() {
    let l = Echt;
    assert_eq!(l.halter(), Err(Nein));
    assert_eq!(l.wfp(), Err(Nein));
    assert_eq!(l.produktversion(), Err(Nein));
    assert_eq!(l.laufordner_da(), Err(Nein));
    assert_eq!(l.lauf_json(), Err(Nein));
    assert_eq!(l.manifest(), Err(Nein));
}

// ---- the raw answers of the service, filter and registry readers ------------------------------------------------------

mod leser {
    use super::*;
    use dienstrahmen::dienstlage::DienstLage;
    use plattform::wfp as engine;
    use plattform::wfp::{Familie, Form, Gefunden, Gelesen, Kennung};
    use std::cell::Cell;
    use winsys::Ace;

    const GESTOPPT: u32 = 1;
    const LAEUFT: u32 = 4;
    /// start pending, stop pending, continue pending, pause pending, paused
    const UEBERGANG: [u32; 5] = [2, 3, 5, 6, 7];

    fn dienst(zustand: u32, konto: &str) -> DienstLage {
        DienstLage {
            zustand,
            konto: konto.to_owned(),
        }
    }

    fn halter_zustand(
        d: Result<Option<DienstLage>, Nein>,
        pipe: Result<bool, Nein>,
    ) -> (Halter, bool) {
        let gefragt = Cell::new(false);
        let roh = halter_roh(d, || {
            gefragt.set(true);
            pipe
        });
        (halter_urteil(roh), gefragt.get())
    }

    /// One case per state of `halter`; the pipe is asked for a running service only.
    #[test]
    fn every_state_of_the_holder_from_the_service_query() {
        // not registered: no state of a service, no pipe asked
        assert_eq!(halter_zustand(Ok(None), Ok(true)), (Halter::Fehlt, false));
        // running under the account, with the pipe: green; without it: the start form
        assert_eq!(
            halter_zustand(Ok(Some(dienst(LAEUFT, HALTER_KONTO))), Ok(true)),
            (Halter::Ok, true)
        );
        assert_eq!(
            halter_zustand(Ok(Some(dienst(LAEUFT, HALTER_KONTO))), Ok(false)),
            (Halter::Unkonfiguriert, true)
        );
        // stopped: no pipe asked
        assert_eq!(
            halter_zustand(Ok(Some(dienst(GESTOPPT, HALTER_KONTO))), Ok(true)),
            (Halter::Gestoppt, false)
        );
        // another account, started or not: the account decides first
        assert_eq!(
            halter_zustand(Ok(Some(dienst(LAEUFT, "LocalSystem"))), Ok(true)).0,
            Halter::Konto
        );
        assert_eq!(
            halter_zustand(
                Ok(Some(dienst(GESTOPPT, "NT AUTHORITY\\LocalService"))),
                Ok(true)
            )
            .0,
            Halter::Konto
        );
        // the account without regard to case
        assert_eq!(
            halter_zustand(Ok(Some(dienst(LAEUFT, "nt service\\WB-HALTER"))), Ok(true)).0,
            Halter::Ok
        );
    }

    /// Counter-checks: a failed query of the service, of the pipe or a state in transition is `nicht_pruefbar`, never a state.
    #[test]
    fn the_holder_whose_query_fails_is_never_green() {
        assert_eq!(
            halter_zustand(Err(Nein), Ok(true)),
            (Halter::NichtPruefbar, false)
        );
        assert_eq!(
            halter_zustand(Ok(Some(dienst(LAEUFT, HALTER_KONTO))), Err(Nein)),
            (Halter::NichtPruefbar, true)
        );
        for z in UEBERGANG {
            assert_eq!(
                halter_zustand(Ok(Some(dienst(z, HALTER_KONTO))), Ok(true)),
                (Halter::NichtPruefbar, false),
                "{z}"
            );
        }
        // a stopped service whose pipe query would fail is stopped: the pipe is not asked
        assert_eq!(
            halter_zustand(Ok(Some(dienst(GESTOPPT, HALTER_KONTO))), Err(Nein)).0,
            Halter::Gestoppt
        );
    }

    fn sid(text: &str) -> Sid {
        Sid::aus_text(text).expect("form of the SID")
    }

    const CONTAINER_A: &str = "S-1-15-2-1-2-3-4-5-6-7";
    const CONTAINER_B: &str = "S-1-15-2-9-9-9-9-9-9-9";

    fn sperre(nummer: u8, sid: &Sid, familie: Familie, form: Form) -> Gefunden {
        let f = engine::sperre_in_form(sid, familie, form);
        Gefunden {
            schluessel: Kennung::aus_bytes([nummer; 16]),
            sublayer: engine::SUBLAYER,
            schicht: f.schicht(),
            aktion: f.aktion,
            provider: Some(f.provider),
            lebensdauer: f.lebensdauer,
            paket: Some(sid.clone()),
            form: engine::form_von(f.schicht(), &f.bedingungen),
        }
    }

    /// The pair of both layers of `sid`, keys from `nummer`.
    fn paar(nummer: u8, sid: &Sid) -> Vec<Gefunden> {
        vec![
            sperre(nummer, sid, Familie::V4, Form::Flagge),
            sperre(nummer + 1, sid, Familie::V6, Form::Flagge),
        ]
    }

    fn gelesen(provider: bool, sublayer: bool, filter: Vec<Gefunden>) -> Gelesen {
        Gelesen {
            provider,
            sublayer,
            filter,
        }
    }

    fn wfp_zustand(d: Result<Option<DienstLage>, Nein>, g: Result<Gelesen, Nein>) -> (Wfp, bool) {
        let gefragt = Cell::new(false);
        let roh = wfp_roh(d, || {
            gefragt.set(true);
            g
        });
        (wfp_urteil(roh), gefragt.get())
    }

    /// One case per state of `wfp`; the engine is read for a running service only.
    #[test]
    fn every_state_of_the_filters_from_the_service_and_the_engine() {
        let (a, b) = (sid(CONTAINER_A), sid(CONTAINER_B));
        let laeuft = || Ok(Some(dienst(LAEUFT, "NT SERVICE\\wb-plattform")));
        // the service is not registered or not started: its own state, the engine is not read
        assert_eq!(
            wfp_zustand(Ok(None), Ok(gelesen(true, true, vec![]))),
            (Wfp::DienstFehlt, false)
        );
        assert_eq!(
            wfp_zustand(
                Ok(Some(dienst(GESTOPPT, "NT SERVICE\\wb-plattform"))),
                Ok(gelesen(true, true, vec![]))
            ),
            (Wfp::DienstFehlt, false)
        );
        // running, the group is missing: the provider, the sublayer, or both
        for (p, s) in [(false, false), (true, false), (false, true)] {
            assert_eq!(
                wfp_zustand(laeuft(), Ok(gelesen(p, s, vec![]))),
                (Wfp::FilterFehlt, true),
                "{p} {s}"
            );
        }
        // running, the group stands, no container: no proof that nothing is missing, never green; not yet applicable
        assert_eq!(
            wfp_zustand(laeuft(), Ok(gelesen(true, true, vec![]))),
            (Wfp::NochNichtAnwendbar, true)
        );
        // two containers, each with its pair
        let mut liste = paar(0x10, &a);
        liste.extend(paar(0x20, &b));
        assert_eq!(
            wfp_zustand(laeuft(), Ok(gelesen(true, true, liste.clone()))),
            (Wfp::Ok, true)
        );
        // one container without its block at the layer V6
        liste.pop();
        assert_eq!(
            wfp_zustand(laeuft(), Ok(gelesen(true, true, liste.clone()))),
            (Wfp::SperreFehlt, true)
        );
        // one container with a block of the old form only: it does not hold (flag form since 10.12.2026)
        let alt = vec![
            sperre(0x30, &a, Familie::V4, Form::Adresse),
            sperre(0x31, &a, Familie::V6, Form::Adresse),
        ];
        assert_eq!(
            wfp_zustand(laeuft(), Ok(gelesen(true, true, alt))),
            (Wfp::SperreFehlt, true)
        );
    }

    /// A filter of the sublayer that belongs to no container of this service (no package condition, a permission) is no container.
    #[test]
    fn a_filter_that_names_no_container_is_not_one() {
        let a = sid(CONTAINER_A);
        let mut liste = paar(0x10, &a);
        liste.push(Gefunden {
            paket: None,
            ..sperre(0x40, &a, Familie::V4, Form::Flagge)
        });
        liste.push(Gefunden {
            aktion: engine::Aktion::Erlauben,
            paket: Some(sid(CONTAINER_B)),
            ..sperre(0x41, &a, Familie::V4, Form::Flagge)
        });
        let roh = wfp_roh(Ok(Some(dienst(LAEUFT, "x"))), || {
            Ok(gelesen(true, true, liste))
        })
        .expect("a read");
        assert_eq!(
            roh.container,
            vec![Container {
                sperre_v4: true,
                sperre_v6: true
            }]
        );
    }

    /// Counter-checks: a failed query of the service or the engine (no administrator, a failed enumeration), and a service in
    /// transition, are `nicht_pruefbar`, never a state.
    #[test]
    fn the_filters_whose_query_fails_are_never_green() {
        let laeuft = || Ok(Some(dienst(LAEUFT, "x")));
        assert_eq!(
            wfp_zustand(Err(Nein), Ok(gelesen(true, true, vec![]))),
            (Wfp::NichtPruefbar, false)
        );
        assert_eq!(wfp_zustand(laeuft(), Err(Nein)), (Wfp::NichtPruefbar, true));
        for z in UEBERGANG {
            assert_eq!(
                wfp_zustand(Ok(Some(dienst(z, "x"))), Ok(gelesen(true, true, vec![]))),
                (Wfp::NichtPruefbar, false),
                "{z}"
            );
        }
    }

    // ---- the version of the registry ----------------------------------------------------------------------------------

    const KEY_READ: u32 = 0x0002_0019;
    const KEY_ALL_ACCESS: u32 = 0x000f_003f;
    const NUR_VERERBEN: u8 = 0x08;
    const BENUTZER: &str = "S-1-5-32-545";
    const JEDER: &str = "S-1-1-0";
    const ERSTELLER_BESITZER: &str = "S-1-3-0";

    fn ace(erlaubt: bool, flags: u8, maske: u32, sid: &Sid) -> Ace {
        Ace {
            erlaubt,
            verboten: !erlaubt,
            flags,
            maske,
            sid: sid.clone(),
        }
    }

    /// The list of `HKLM\SOFTWARE\agent-workbench` as the installer makes it: `SYSTEM` and the administrators with full control,
    /// the users with read, the entry of `CREATOR OWNER` that is only handed down, and the owner.
    fn gut(besitzer: &Sid) -> Deskriptor {
        Deskriptor {
            besitzer: besitzer.clone(),
            geschuetzt: false,
            eintraege: vec![
                ace(true, 0, KEY_ALL_ACCESS, &Sid::system()),
                ace(true, 0, KEY_ALL_ACCESS, &Sid::administratoren()),
                ace(true, 0, KEY_READ, &sid(BENUTZER)),
                ace(true, 0x0a, 0x1000_0000, &sid(ERSTELLER_BESITZER)),
            ],
        }
    }

    /// One case per verdict: who may write the key.
    #[test]
    fn only_the_administrators_system_and_trustedinstaller_may_write_the_key() {
        for besitzer in [
            Sid::administratoren(),
            Sid::system(),
            sid("S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"),
        ] {
            assert!(schreiber_urteil(&gut(&besitzer)));
        }
        // TrustedInstaller may hold full control as well
        let mut d = gut(&Sid::system());
        d.eintraege.push(ace(
            true,
            0,
            KEY_ALL_ACCESS,
            &sid("S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"),
        ));
        assert!(schreiber_urteil(&d));
    }

    /// Counter-checks: another owner, and every right that changes the key or its list, held by another account, is not enough.
    #[test]
    fn another_owner_or_a_writing_entry_is_not_enough() {
        assert!(!schreiber_urteil(&gut(&sid(BENUTZER))));
        assert!(!schreiber_urteil(&gut(&sid("S-1-5-21-1-2-3-1001"))));
        // KEY_SET_VALUE, KEY_CREATE_SUB_KEY, KEY_CREATE_LINK, DELETE, WRITE_DAC, WRITE_OWNER, MAXIMUM_ALLOWED, GENERIC_ALL,
        // GENERIC_WRITE, each alone, for the users and for everyone
        for recht in [
            0x2_u32,
            0x4,
            0x20,
            0x1_0000,
            0x4_0000,
            0x8_0000,
            0x0200_0000,
            0x1000_0000,
            0x4000_0000,
        ] {
            for wer in [BENUTZER, JEDER] {
                let mut d = gut(&Sid::administratoren());
                d.eintraege.push(ace(true, 0, recht, &sid(wer)));
                assert!(!schreiber_urteil(&d), "{recht:#x} {wer}");
            }
        }
        // the same right with the mask of a larger set
        let mut d = gut(&Sid::administratoren());
        d.eintraege.push(ace(true, 0, KEY_READ | 0x2, &sid(JEDER)));
        assert!(!schreiber_urteil(&d));
    }

    /// An entry that is only handed down, a denying entry and read rights do not count.
    #[test]
    fn entries_that_do_not_apply_or_do_not_write_do_not_count() {
        let mut d = gut(&Sid::administratoren());
        d.eintraege
            .push(ace(true, NUR_VERERBEN, KEY_ALL_ACCESS, &sid(BENUTZER)));
        d.eintraege.push(ace(false, 0, KEY_ALL_ACCESS, &sid(JEDER)));
        d.eintraege.push(ace(true, 0, KEY_READ, &sid(JEDER)));
        assert!(schreiber_urteil(&d));
    }

    fn wert(typ: u32, text: &str) -> (u32, String) {
        (typ, text.to_owned())
    }

    fn version_von(
        d: Result<Deskriptor, Nein>,
        w: Result<Option<(u32, String)>, Nein>,
    ) -> (Result<String, Nein>, bool) {
        let gelesen = Cell::new(false);
        let r = produktversion_aus(d, || {
            gelesen.set(true);
            w
        });
        (r, gelesen.get())
    }

    /// The good case: a key that the administrators alone write, a text value of the form of a version.
    #[test]
    fn the_installed_version_from_a_protected_key() {
        let ok = || Ok(gut(&Sid::administratoren()));
        assert_eq!(
            version_von(ok(), Ok(Some(wert(1, "1.2.3")))),
            (Ok("1.2.3".to_owned()), true)
        );
        assert_eq!(
            version_von(ok(), Ok(Some(wert(1, "255.255.65535")))),
            (Ok("255.255.65535".to_owned()), true)
        );
    }

    /// Counter-checks: no descriptor, a key another account may write, a missing value, a value of another type and a text that is no
    /// version are `Err`; the value is not read when the key does not pass.
    #[test]
    fn the_installed_version_that_cannot_be_trusted_is_none() {
        let ok = || Ok(gut(&Sid::administratoren()));
        assert_eq!(
            version_von(Err(Nein), Ok(Some(wert(1, "1.2.3")))),
            (Err(Nein), false)
        );
        let mut offen = gut(&Sid::administratoren());
        offen
            .eintraege
            .push(ace(true, 0, KEY_ALL_ACCESS, &sid(BENUTZER)));
        assert_eq!(
            version_von(Ok(offen), Ok(Some(wert(1, "1.2.3")))),
            (Err(Nein), false)
        );
        assert_eq!(
            version_von(Ok(gut(&sid(BENUTZER))), Ok(Some(wert(1, "1.2.3")))),
            (Err(Nein), false)
        );
        assert_eq!(version_von(ok(), Ok(None)), (Err(Nein), true));
        assert_eq!(version_von(ok(), Err(Nein)), (Err(Nein), true));
        // REG_EXPAND_SZ, REG_DWORD and REG_BINARY are no REG_SZ
        for typ in [2, 4, 3, 0] {
            assert_eq!(
                version_von(ok(), Ok(Some(wert(typ, "1.2.3")))).0,
                Err(Nein),
                "{typ}"
            );
        }
        let lang = "1.".repeat(17);
        for text in [
            "",
            " 1.2.3",
            "1.2.3 ",
            "v1.2.3",
            "1.2.3-beta",
            "1,2,3",
            "１.2.3",
            lang.as_str(),
        ] {
            assert_eq!(
                version_von(ok(), Ok(Some(wert(1, text)))).0,
                Err(Nein),
                "{text:?}"
            );
        }
    }

    /// The whole chain through the stand-in of the machine: the version of the key against the manifest.
    #[test]
    fn a_version_that_cannot_be_read_makes_the_package_not_checkable() {
        let a = Attrappe {
            version: produktversion_aus(Err(Nein), || Ok(Some(wert(1, VERSION)))),
            ..Attrappe::gut()
        };
        assert_eq!(a.version, Err(Nein));
        assert_eq!(paket(&a).0, Paketstand::NichtPruefbar);
    }
}

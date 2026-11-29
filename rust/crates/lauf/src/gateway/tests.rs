//! Tests of the command of the admin: the user from `lauf.json`, the exchange of exactly two values, the check of `lauf` on
//! the result, the reading and writing through descriptors, and the cases in which nothing changes.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// The first-start profile of contract 2, read at run time (the folder of the contracts lies two levels above the crate).
fn profil() -> Vec<u8> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/einstellungen/erststart.json"
    );
    fs::read(p).expect("erststart.json")
}

fn eigen() -> u32 {
    rustix::process::geteuid().as_raw()
}

const NUTZER: &str = "beispiel";
const ALT: &str = "http://127.0.0.1:11434/v1";
const NEU: &str = "https://gw.example:8443/api/v1";

/// A world below the temporary folder (real path, no link on the way): `etc/lauf.json`, `etc/vorgabe.json`,
/// `daten/<nutzer>/einstellungen.json` and `vorlage.json`.
struct Welt {
    basis: PathBuf,
    orte: Orte,
    /// The real paths of the files and of the data folder below `basis`.
    konfig: PathBuf,
    vorgabe: PathBuf,
    vorlage: PathBuf,
    daten: PathBuf,
}

impl Welt {
    fn neu() -> Welt {
        Welt::mit_uid(eigen())
    }

    fn mit_uid(uid: u32) -> Welt {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let t = fs::canonicalize(std::env::temp_dir()).expect("temp");
        let basis = t.join(format!("wb-gateway-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&basis);
        for (o, m) in [("", 0o700), ("etc", 0o755), ("daten", 0o755)] {
            let p = basis.join(o);
            fs::create_dir_all(&p).expect("folder");
            fs::set_permissions(&p, fs::Permissions::from_mode(m)).expect("mode");
        }
        let nutzer = basis.join("daten").join(NUTZER);
        fs::create_dir(&nutzer).expect("user folder");
        fs::set_permissions(&nutzer, fs::Permissions::from_mode(0o700)).expect("mode");
        let daten = PathBuf::from("/daten");
        let konfig = format!(
            r#"{{"fassung":1,"einstellungen":"{d}/{NUTZER}/einstellungen.json","vault":"{d}/{NUTZER}/vorfuehr-vault","protokoll":"{d}/{NUTZER}/protokoll","zustand":"{d}/{NUTZER}","laufzeit":"{d}/l/{uid}","sitzungen":"{d}/s/{uid}","gespraeche":"{d}/{NUTZER}/gespraeche","heim":"/heim/beispiel","path":"/usr/bin:/bin","programme":{{"rangkern":"/usr/lib/werkbank/rangkern","modellweg":"/usr/lib/werkbank/werkbank-modellweg","kind":"/usr/lib/werkbank/werkbank-lauf-kind","such_mcp":"/usr/lib/werkbank/such-mcp","weiter":"/usr/lib/werkbank/einschluss-weiter"}},"harness":{{}},"programmordner":[],"schluessel":{{"lokal":"{d}/{NUTZER}/modellweg.schluessel"}},"ca_zulassung":"offen"}}"#,
            d = daten.display()
        );
        let w = Welt {
            orte: Orte {
                wurzel: basis.clone(),
                konfig: PathBuf::from("/etc/lauf.json"),
                vorgabe: PathBuf::from("/etc/vorgabe.json"),
                daten,
                vorlage: PathBuf::from("/vorlage.json"),
                zweiter: Some(eigen()),
                neu_eigner: (eigen(), rustix::process::getegid().as_raw()),
            },
            konfig: basis.join("etc/lauf.json"),
            vorgabe: basis.join("etc/vorgabe.json"),
            vorlage: basis.join("vorlage.json"),
            daten: basis.join("daten"),
            basis,
        };
        schreiben(&w.konfig, konfig.as_bytes(), 0o644);
        schreiben(&w.vorgabe, &profil(), 0o644);
        schreiben(&w.kopie(), &profil(), 0o600);
        schreiben(&w.vorlage, &profil(), 0o644);
        w
    }

    fn kopie(&self) -> PathBuf {
        self.daten.join(NUTZER).join("einstellungen.json")
    }

    fn setzen(&self, ziel: &str, modell: Option<&str>) -> Result<Ausgang, Code> {
        setzen(&self.orte, None, None, ziel, modell)
    }

    /// The bytes, mode and inode of both files: a refused call must leave all of it.
    fn stand(&self) -> Vec<(Vec<u8>, u32, u64)> {
        [self.vorgabe.clone(), self.kopie()]
            .iter()
            .map(|p| {
                let m = fs::symlink_metadata(p).expect("meta");
                (fs::read(p).unwrap_or_default(), m.mode() & 0o7777, m.ino())
            })
            .collect()
    }

    /// Only the two files and the folders stay: no temporary file is left behind.
    fn ohne_rest(&self) {
        let mut etc: Vec<_> = fs::read_dir(self.basis.join("etc"))
            .expect("etc")
            .map(|e| e.expect("e").file_name().into_string().expect("name"))
            .collect();
        etc.sort();
        assert_eq!(etc, ["lauf.json", "vorgabe.json"]);
        let nutzer: Vec<_> = fs::read_dir(self.daten.join(NUTZER))
            .expect("user")
            .map(|e| e.expect("e").file_name().into_string().expect("name"))
            .collect();
        assert_eq!(nutzer, ["einstellungen.json"]);
    }
}

fn schreiben(p: &Path, inhalt: &[u8], modus: u32) {
    fs::write(p, inhalt).expect("write");
    fs::set_permissions(p, fs::Permissions::from_mode(modus)).expect("mode");
}

impl Drop for Welt {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.basis);
    }
}

fn pruefung_von_lauf(w: &Welt) -> Result<(), Fehler> {
    let v = einstellungen::lesen(&fs::read(&w.vorgabe).expect("v")).expect("valid default");
    let k = einstellungen::lesen(&fs::read(w.kopie()).expect("k")).expect("valid copy");
    vorgabe::pruefen(&v, &k)
}

/// The text with the target of the route `lokal` replaced (the profile names it once).
fn mit_ziel(text: &[u8], ziel: &str) -> Vec<u8> {
    let t = String::from_utf8(text.to_vec()).expect("utf8");
    assert_eq!(t.matches(ALT).count(), 1);
    t.replacen(ALT, ziel, 1).into_bytes()
}

#[test]
fn setting_writes_both_files_alike_and_lauf_takes_them() {
    let w = Welt::neu();
    let vorher = w.stand();
    assert_eq!(
        w.setzen(NEU, Some("firma/modell:8b")),
        Ok(Ausgang::Gesetzt {
            ziel_alt: ALT.into(),
            modell_alt: "qwen3:8b".into()
        })
    );
    let nachher = w.stand();
    for ((alt, modus_alt, _), (neu, modus_neu, _)) in vorher.iter().zip(&nachher) {
        assert_eq!(modus_alt, modus_neu, "mode stays");
        // only the bytes of the two values differ
        let erwartet = String::from_utf8(alt.clone())
            .expect("utf8")
            .replacen(ALT, NEU, 1)
            .replacen("\"qwen3:8b\"", "\"firma/modell:8b\"", 1);
        assert_eq!(neu, erwartet.as_bytes());
    }
    assert_eq!(lokal_werte(&nachher[0].0), lokal_werte(&nachher[1].0));
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
    w.ohne_rest();
    assert_eq!(
        zeigen(&w.orte),
        Ok(Stand {
            vorgabe: (NEU.into(), "firma/modell:8b".into()),
            kopie: (NEU.into(), "firma/modell:8b".into()),
        })
    );
}

#[test]
fn without_a_model_only_the_target_changes() {
    let w = Welt::neu();
    assert!(matches!(w.setzen(NEU, None), Ok(Ausgang::Gesetzt { .. })));
    let s = zeigen(&w.orte).expect("stand");
    assert_eq!(s.vorgabe, (NEU.to_string(), "qwen3:8b".to_string()));
    assert_eq!(s.vorgabe, s.kopie);
}

#[test]
fn the_same_values_change_nothing() {
    let w = Welt::neu();
    let vorher = w.stand();
    assert_eq!(w.setzen(ALT, Some("qwen3:8b")), Ok(Ausgang::Unveraendert));
    assert_eq!(w.stand(), vorher, "same bytes, mode and inode");
}

#[test]
fn a_copy_that_differs_only_in_the_target_is_set_alone() {
    // the finding of the trial: the target stands only in the working copy; the command brings the default to it
    let w = Welt::neu();
    schreiben(&w.kopie(), &mit_ziel(&profil(), NEU), 0o600);
    assert_eq!(pruefung_von_lauf(&w), Err(Fehler::VorgabeRouteAbweichend));
    let kopie_vorher = w.stand()[1].clone();
    assert!(matches!(w.setzen(NEU, None), Ok(Ausgang::Gesetzt { .. })));
    assert_eq!(w.stand()[1], kopie_vorher, "the copy keeps its inode");
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
}

#[test]
fn only_the_working_copy_changed_is_refused_by_lauf() {
    // counter check (a): the address only in the working copy; lauf refuses with lauf.vorgabe_route_abweichend
    let w = Welt::neu();
    schreiben(&w.kopie(), &mit_ziel(&profil(), NEU), 0o600);
    assert_eq!(pruefung_von_lauf(&w), Err(Fehler::VorgabeRouteAbweichend));
    assert_eq!(
        Fehler::VorgabeRouteAbweichend.code(),
        "lauf.vorgabe_route_abweichend"
    );
    assert!(matches!(zeigen(&w.orte), Ok(s) if s.vorgabe != s.kopie));
}

#[test]
fn a_wrong_form_changes_nothing() {
    let w = Welt::neu();
    let vorher = w.stand();
    for ziel in [
        "http://10.0.0.5:8080/v1",
        "https://gw.example/v1",
        "https://gw.example:8443/api",
        "https://1.1.1.1:443/v1",
        "ftp://127.0.0.1:21/v1",
        "https://nutzer@gw.example:8443/v1",
        "",
    ] {
        assert_eq!(w.setzen(ziel, None), Err(Code::Form), "{ziel}");
    }
    for modell in ["", "mit leerzeichen", "auto", "gpt-auto", "x\"y"] {
        assert_eq!(w.setzen(NEU, Some(modell)), Err(Code::Form), "{modell}");
    }
    assert_eq!(w.stand(), vorher);
    w.ohne_rest();
}

#[test]
fn a_model_named_autopilot_is_no_auto() {
    let w = Welt::neu();
    assert!(matches!(
        w.setzen(NEU, Some("autopilot")),
        Ok(Ausgang::Gesetzt { .. })
    ));
}

#[test]
fn a_missing_or_broken_file_changes_nothing() {
    for (welche, was) in [
        (0, "fehlt"),
        (1, "fehlt"),
        (2, "fehlt"),
        (1, "kaputt"),
        (2, "kaputt"),
        (1, "ohne lokal"),
        (2, "ohne lokal"),
    ] {
        let w = Welt::neu();
        let p = [w.konfig.clone(), w.vorgabe.clone(), w.kopie()][welche].clone();
        match was {
            "fehlt" => fs::remove_file(&p).expect("rm"),
            "kaputt" => fs::write(&p, b"{\"fassung\": 2,").expect("w"),
            _ => {
                let t = String::from_utf8(profil()).expect("utf8");
                let ohne = t.replace("\"schluessel\": \"lokal\"", "\"schluessel\": \"lokal2\"");
                assert_ne!(t, ohne);
                fs::write(&p, ohne).expect("w");
            }
        }
        let vorher = fs::read(&p).ok();
        assert_eq!(w.setzen(NEU, None), Err(Code::Fehlt), "{welche} {was}");
        assert_eq!(fs::read(&p).ok(), vorher);
    }
}

#[test]
fn a_link_in_place_of_the_working_copy_is_refused_and_its_target_stays() {
    let w = Welt::neu();
    let ziel = w.basis.join("fremd.json");
    schreiben(&ziel, &profil(), 0o600);
    fs::remove_file(w.kopie()).expect("rm");
    symlink(&ziel, w.kopie()).expect("link");
    let vorgabe_vorher = fs::read(&w.vorgabe).expect("v");
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    assert_eq!(
        fs::read(&ziel).expect("t"),
        profil(),
        "target of the link unchanged"
    );
    assert_eq!(fs::read(&w.vorgabe).expect("v"), vorgabe_vorher);
    assert!(
        fs::symlink_metadata(w.kopie())
            .expect("m")
            .file_type()
            .is_symlink()
    );
}

#[test]
fn a_link_in_place_of_the_user_folder_or_the_default_is_refused() {
    let w = Welt::neu();
    let anders = w.basis.join("anders");
    fs::rename(w.daten.join(NUTZER), &anders).expect("mv");
    symlink(&anders, w.daten.join(NUTZER)).expect("link");
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    assert_eq!(
        fs::read(anders.join("einstellungen.json")).expect("r"),
        profil()
    );

    let w = Welt::neu();
    let ziel = w.basis.join("v.json");
    schreiben(&ziel, &profil(), 0o644);
    fs::remove_file(&w.vorgabe).expect("rm");
    symlink(&ziel, &w.vorgabe).expect("link");
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    assert_eq!(fs::read(&ziel).expect("r"), profil());
}

#[test]
fn a_foreign_owner_is_refused() {
    // lauf.json names another uid than the owner of the folder and the file of the user
    let w = Welt::mit_uid(eigen() + 1);
    let vorher = w.stand();
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn a_file_or_folder_others_may_write_is_refused() {
    for welche in 0..4 {
        let w = Welt::neu();
        let p = [
            w.kopie(),
            w.daten.join(NUTZER),
            w.vorgabe.clone(),
            w.basis.join("etc"),
        ][welche]
            .clone();
        let m = fs::metadata(&p).expect("m").mode() & 0o7777;
        fs::set_permissions(&p, fs::Permissions::from_mode(m | 0o022)).expect("mode");
        assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher), "{welche}");
        fs::set_permissions(&p, fs::Permissions::from_mode(m)).expect("mode");
        assert_eq!(fs::read(&w.vorgabe).expect("v"), profil());
        assert_eq!(fs::read(w.kopie()).expect("k"), profil());
    }
}

#[test]
fn the_user_comes_from_lauf_json_and_a_conflict_is_refused() {
    let w = Welt::neu();
    let vorher = w.stand();
    assert_eq!(
        setzen(&w.orte, None, Some("anderer"), NEU, None),
        Err(Code::Nutzer)
    );
    assert_eq!(
        setzen(&w.orte, Some("anderer"), Some(NUTZER), NEU, None),
        Err(Code::Nutzer)
    );
    assert_eq!(w.stand(), vorher);
    // SUDO_USER of another form (root, empty) is no second user; --nutzer wins over SUDO_USER
    assert!(setzen(&w.orte, None, Some("root"), NEU, None).is_ok());
    assert!(setzen(&w.orte, Some(NUTZER), Some("anderer"), ALT, None).is_ok());
    assert!(setzen(&w.orte, None, Some(NUTZER), NEU, None).is_ok());
}

#[test]
fn the_rule_of_the_user_name_and_of_lauf_json() {
    for gut in ["beispiel", "_a", "a-b_9"] {
        assert!(nutzer_form(gut), "{gut}");
    }
    for schlecht in ["", "root", "Beispiel", "9a", "-a", "a/b", "a.b", "a b"] {
        assert!(!nutzer_form(schlecht), "{schlecht}");
    }
    let w = Welt::neu();
    let k = konfig_lesen(&w.orte).expect("konfig");
    assert_eq!(nutzer_aus(&k, &w.orte.daten), Ok((NUTZER.into(), eigen())));
    for (feld, wert) in [
        (
            "einstellungen",
            format!("{}/beispiel/andere.json", w.orte.daten.display()),
        ),
        (
            "einstellungen",
            format!("{}/a/b/einstellungen.json", w.orte.daten.display()),
        ),
        (
            "einstellungen",
            "/srv/beispiel/einstellungen.json".to_string(),
        ),
        (
            "einstellungen",
            format!("{}/Root/einstellungen.json", w.orte.daten.display()),
        ),
        ("sitzungen", format!("{}/s/01", w.orte.daten.display())),
        ("sitzungen", format!("{}/s/+1", w.orte.daten.display())),
        ("sitzungen", format!("{}/s/", w.orte.daten.display())),
        (
            "sitzungen",
            format!("{}/s/99999999999", w.orte.daten.display()),
        ),
        ("sitzungen", format!("{}/s/x", w.orte.daten.display())),
        ("sitzungen", format!("{}/t/1", w.orte.daten.display())),
    ] {
        let mut k2 = k.clone();
        if feld == "einstellungen" {
            k2.einstellungen = PathBuf::from(&wert);
        } else {
            k2.sitzungen = PathBuf::from(&wert);
        }
        assert_eq!(nutzer_aus(&k2, &w.orte.daten), Err(Code::Nutzer), "{wert}");
    }
}

#[test]
fn another_deviation_of_the_copy_is_refused_without_writing() {
    let w = Welt::neu();
    let t = String::from_utf8(profil()).expect("utf8");
    let anders = t.replacen("\"klasse\": \"customer\"", "\"klasse\": \"internal\"", 1);
    assert_ne!(t, anders);
    schreiben(&w.kopie(), anders.as_bytes(), 0o600);
    let vorher = w.stand();
    assert_eq!(w.setzen(NEU, None), Err(Code::Abweichend));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn the_exchange_finds_exactly_one_place() {
    // the old target stands a second time as a text elsewhere: only the place in the route lokal changes
    let t = String::from_utf8(profil()).expect("utf8");
    let doppelt = t.replacen('{', &format!("{{\n \"_notiz\": \"{ALT}\","), 1);
    let neu = ersetzt(doppelt.as_bytes(), NEU, None).expect("one place");
    let erwartet = doppelt.replacen(
        &format!("\"ziel\": \"{ALT}\""),
        &format!("\"ziel\": \"{NEU}\""),
        1,
    );
    assert_eq!(String::from_utf8(neu).expect("utf8"), erwartet);
    // a text the reader cannot find at one place is refused (an escaped slash)
    let maskiert = t.replacen(ALT, "http:\\/\\/127.0.0.1:11434\\/v1", 1);
    assert_eq!(ersetzt(maskiert.as_bytes(), NEU, None), Err(Code::Fehlt));
    // a value with quotes is written as JSON text and the reader of contract 2 refuses it
    let mit = ersetzt(t.as_bytes(), "a\"b", None).expect("json");
    assert!(json::lesen(&mit).is_ok());
    assert!(einstellungen::lesen(&mit).is_err());
}

#[test]
fn a_failed_second_write_brings_the_old_default_back() {
    // the folder of the user may not be written: the copy fails after the default would be new
    let w = Welt::neu();
    let ordner = w.daten.join(NUTZER);
    fs::set_permissions(&ordner, fs::Permissions::from_mode(0o500)).expect("mode");
    let ergebnis = w.setzen(NEU, None);
    fs::set_permissions(&ordner, fs::Permissions::from_mode(0o700)).expect("mode");
    if eigen() != 0 {
        assert_eq!(ergebnis, Err(Code::Schreiben));
        assert_eq!(fs::read(&w.vorgabe).expect("v"), profil());
        assert_eq!(fs::read(w.kopie()).expect("k"), profil());
        w.ohne_rest();
    }
}

#[test]
fn the_pair_is_written_default_first_and_rolled_back() {
    // a rename of the copy that fails after the default is new: the name of the copy is a folder
    let w = Welt::neu();
    let v = root_datei(&w.orte.wurzel, &w.orte.vorgabe, w.orte.zweiter).expect("v");
    let k = kopie_lesen(&w.orte, NUTZER, eigen()).expect("k");
    fs::remove_file(w.kopie()).expect("rm");
    fs::create_dir(w.kopie()).expect("dir");
    fs::write(w.kopie().join("x"), b"x").expect("x");
    let (vn, kn) = neu_bilden(&v.bytes, &k.bytes, NEU, None).expect("neu");
    assert_eq!(paar_schreiben(&v, &vn, &k, &kn), Err(Code::Schreiben));
    assert_eq!(
        fs::read(&w.vorgabe).expect("v"),
        profil(),
        "old default back"
    );
    let m = fs::metadata(&w.vorgabe).expect("m");
    assert_eq!(m.mode() & 0o7777, 0o644);
    let rest: Vec<_> = fs::read_dir(w.daten.join(NUTZER))
        .expect("d")
        .map(|e| e.expect("e").file_name())
        .collect();
    assert_eq!(
        rest,
        [OsString::from("einstellungen.json")],
        "no temporary file"
    );
}

#[test]
fn renewing_keeps_the_gateway_of_the_admin() {
    let w = Welt::neu();
    w.setzen(NEU, Some("firma/modell:8b")).expect("set");
    let gesetzt = fs::read(&w.vorgabe).expect("v");
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Unveraendert));
    // a new template (another byte elsewhere) takes the values of the admin
    let mut neu_vorlage = profil();
    neu_vorlage.push(b'\n');
    schreiben(&w.vorlage, &neu_vorlage, 0o644);
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Uebernommen));
    let v = fs::read(&w.vorgabe).expect("v");
    assert_ne!(v, gesetzt);
    assert_eq!(
        lokal_werte(&v),
        Some((NEU.to_string(), "firma/modell:8b".to_string()))
    );
    assert_eq!(fs::metadata(&w.vorgabe).expect("m").mode() & 0o7777, 0o644);
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
    w.ohne_rest();
}

#[test]
fn renewing_without_a_valid_old_default_writes_the_template() {
    let w = Welt::neu();
    fs::remove_file(&w.vorgabe).expect("rm");
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Vorlage));
    assert_eq!(fs::read(&w.vorgabe).expect("v"), profil());
    assert_eq!(fs::metadata(&w.vorgabe).expect("m").mode() & 0o7777, 0o644);
    fs::write(&w.vorgabe, b"kaputt").expect("w");
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Vorlage));
    assert_eq!(fs::read(&w.vorgabe).expect("v"), profil());
    // a link in place of the default is refused (postinst then writes the copy of the template itself)
    fs::remove_file(&w.vorgabe).expect("rm");
    let ziel = w.basis.join("v.json");
    schreiben(&ziel, b"{}", 0o644);
    symlink(&ziel, &w.vorgabe).expect("link");
    assert_eq!(erneuern(&w.orte), Err(Code::Unsicher));
    assert_eq!(fs::read(&ziel).expect("r"), b"{}");
    // without a template nothing is written
    fs::remove_file(&w.vorlage).expect("rm");
    assert_eq!(erneuern(&w.orte), Err(Code::Fehlt));
}

fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(OsString::from).collect()
}

#[test]
fn the_call_checks_usage_before_root() {
    let w = Welt::neu();
    for falsch in [
        &[][..],
        &["setzen"],
        &["setzen", NEU, "m", "x"],
        &["setzen", "--nutzer"],
        &["setzen", "--nutzer", NUTZER],
        &["setzen", "--anders", NEU],
        &["setzen", NEU, "--nutzer"],
        &["zeigen", "x"],
        &["erneuern", "x"],
        &["loeschen"],
    ] {
        assert_eq!(
            befehl(&args(falsch), &w.orte, 1000, None).1,
            Err(Code::Aufruf),
            "{falsch:?}"
        );
    }
    let vorher = w.stand();
    assert_eq!(
        befehl(&args(&["setzen", NEU]), &w.orte, 1000, None),
        (String::new(), Err(Code::KeinRoot))
    );
    assert_eq!(
        befehl(&args(&["erneuern"]), &w.orte, 1000, None),
        (String::new(), Err(Code::KeinRoot))
    );
    assert_eq!(w.stand(), vorher);
    let (text, ergebnis) = befehl(&args(&["zeigen"]), &w.orte, 1000, None);
    assert_eq!(ergebnis, Ok(()));
    assert_eq!(
        text,
        format!(
            "vorgabe ziel {ALT}\nvorgabe modell qwen3:8b\narbeitskopie ziel {ALT}\narbeitskopie modell qwen3:8b\n"
        )
    );
    let (text, ergebnis) = befehl(&args(&["setzen", NEU, "firma/modell:8b"]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()), "{text}");
    assert_eq!(
        zeigen(&w.orte).expect("s").vorgabe,
        (NEU.to_string(), "firma/modell:8b".to_string())
    );
    let (_, ergebnis) = befehl(&args(&["setzen", ALT, "qwen3:8b"]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()));
    let (text, ergebnis) = befehl(
        &args(&["setzen", "--nutzer", NUTZER, NEU]),
        &w.orte,
        0,
        None,
    );
    assert_eq!(ergebnis, Ok(()));
    assert!(text.contains("gesetzt"), "{text}");
    assert!(text.contains(&format!("vorher {ALT}")), "{text}");
    schreiben(&w.kopie(), &profil(), 0o600);
    let (text, ergebnis) = befehl(&args(&["zeigen"]), &w.orte, 1000, None);
    assert_eq!(ergebnis, Err(Code::Abweichend));
    assert_eq!(
        text,
        format!(
            "vorgabe ziel {NEU}\nvorgabe modell qwen3:8b\narbeitskopie ziel {ALT}\narbeitskopie modell qwen3:8b\n"
        )
    );
    let (_, ergebnis) = befehl(&args(&["erneuern"]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()));
}

#[test]
fn the_codes_are_fixed() {
    let alle = [
        (Code::Aufruf, 64),
        (Code::Form, 65),
        (Code::Fehlt, 66),
        (Code::Nutzer, 67),
        (Code::Halb, 70),
        (Code::Unsicher, 72),
        (Code::Schreiben, 74),
        (Code::KeinRoot, 77),
        (Code::Abweichend, 78),
    ];
    for (c, w) in alle {
        assert_eq!(c.wert(), w);
        assert!(c.satz().is_ascii() && !c.satz().is_empty());
    }
    let auslieferung = Orte::auslieferung();
    assert_eq!(
        auslieferung.vorgabe,
        PathBuf::from("/etc/werkbank/vorgabe.json")
    );
    assert_eq!(
        auslieferung.konfig,
        PathBuf::from("/etc/werkbank/lauf.json")
    );
    assert_eq!(auslieferung.daten, PathBuf::from("/var/lib/werkbank"));
    assert_eq!(auslieferung.zweiter, None);
    assert_eq!(auslieferung.neu_eigner, (0, 0));
}

#[test]
fn a_sticky_folder_is_allowed_only_above_the_last_folder() {
    // the folder of the default may never be writable by others, also not with the sticky bit (as /tmp)
    let w = Welt::neu();
    let etc = w.basis.join("etc");
    fs::set_permissions(&etc, fs::Permissions::from_mode(0o1777)).expect("mode");
    assert_eq!(zeigen(&w.orte), Err(Code::Unsicher));
    fs::set_permissions(&etc, fs::Permissions::from_mode(0o755)).expect("mode");
    // a sticky folder above the last one holds (the start folder here)
    fs::set_permissions(&w.basis, fs::Permissions::from_mode(0o1777)).expect("mode");
    let ergebnis = zeigen(&w.orte);
    fs::set_permissions(&w.basis, fs::Permissions::from_mode(0o700)).expect("mode");
    assert!(ergebnis.is_ok(), "{ergebnis:?}");
    // without the sticky bit the start folder must not be writable by others
    fs::set_permissions(&w.basis, fs::Permissions::from_mode(0o777)).expect("mode");
    let ergebnis = zeigen(&w.orte);
    fs::set_permissions(&w.basis, fs::Permissions::from_mode(0o700)).expect("mode");
    assert_eq!(ergebnis, Err(Code::Unsicher));
}

#[test]
fn a_file_of_the_limit_is_read_and_one_byte_more_is_unsafe() {
    for (welche, groesse, erwartet) in [
        (0, 65_536, true),
        (0, 65_537, false),
        (1, 65_536, true),
        (1, 65_537, false),
    ] {
        let w = Welt::neu();
        let (p, modus) = [(w.vorgabe.clone(), 0o644), (w.kopie(), 0o600)][welche].clone();
        let mut inhalt = profil();
        inhalt.resize(groesse, b' ');
        schreiben(&p, &inhalt, modus);
        let ergebnis = zeigen(&w.orte);
        if erwartet {
            assert!(ergebnis.is_ok(), "{welche} {groesse}: {ergebnis:?}");
        } else {
            assert_eq!(ergebnis, Err(Code::Unsicher), "{welche} {groesse}");
        }
    }
}

#[test]
fn a_temporary_file_whose_owner_cannot_be_set_is_removed() {
    // a test is no root: fchown to another uid fails, so the temporary file must not count as written
    if eigen() == 0 {
        return;
    }
    let w = Welt::neu();
    let v = root_datei(&w.orte.wurzel, &w.orte.vorgabe, w.orte.zweiter).expect("v");
    let ergebnis = temp_schreiben(&v.ordner, &v.name, b"x", (eigen() + 1, v.gid), 0o644);
    assert_eq!(ergebnis, Err(Code::Schreiben));
    w.ohne_rest();
    // with the own owner it is written, synced and named as a hidden temporary file
    let tmp = temp_schreiben(&v.ordner, &v.name, b"x", (eigen(), v.gid), 0o640).expect("tmp");
    let p = w.basis.join("etc").join(&tmp);
    assert_eq!(fs::read(&p).expect("r"), b"x");
    assert_eq!(fs::metadata(&p).expect("m").mode() & 0o7777, 0o640);
    assert!(tmp.to_string_lossy().starts_with(".vorgabe.json.gateway-"));
    weg(&v.ordner, &tmp);
    w.ohne_rest();
}

#[test]
fn a_route_lokal_of_another_kind_is_no_local_route() {
    let cloud = br#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "routen": [{"schluessel": "lokal", "art": "cloud", "klasse": "intern", "netzziele": []}],
 "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}}"#;
    assert!(
        einstellungen::lesen(cloud).is_ok(),
        "a valid file of contract 2"
    );
    assert_eq!(mit_lokal(cloud).err(), Some(Code::Fehlt));
    assert!(mit_lokal(&profil()).is_ok());
}

#[test]
fn the_rules_for_the_folder_of_the_user_and_the_working_copy() {
    let d = FileType::Directory;
    let f = FileType::RegularFile;
    assert!(nutzerordner_gut(d, 1000, 0o700, 1000));
    assert!(nutzerordner_gut(d, 1000, 0o750, 1000));
    assert!(!nutzerordner_gut(d, 0, 0o700, 1000), "foreign owner");
    assert!(!nutzerordner_gut(d, 1001, 0o700, 1000), "foreign owner");
    assert!(!nutzerordner_gut(d, 1000, 0o720, 1000), "group may write");
    assert!(!nutzerordner_gut(d, 1000, 0o702, 1000), "others may write");
    assert!(!nutzerordner_gut(FileType::Symlink, 1000, 0o777, 1000));
    assert!(!nutzerordner_gut(f, 1000, 0o700, 1000));
    assert!(kopie_gut(f, 1000, 0o600, 1000));
    assert!(kopie_gut(f, 1000, 0o640, 1000));
    assert!(!kopie_gut(f, 0, 0o600, 1000), "a file of root");
    assert!(!kopie_gut(f, 1001, 0o600, 1000), "foreign owner");
    assert!(!kopie_gut(f, 1000, 0o620, 1000), "group may write");
    assert!(!kopie_gut(f, 1000, 0o602, 1000), "others may write");
    assert!(!kopie_gut(d, 1000, 0o700, 1000));
    assert!(!kopie_gut(FileType::Symlink, 1000, 0o777, 1000));
}

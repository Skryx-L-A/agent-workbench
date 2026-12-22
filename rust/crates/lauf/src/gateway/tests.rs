//! Tests of the command of the admin: the user from `lauf.json`, the exchange of exactly two values, the check of `lauf` on
//! the result, the reading and writing through descriptors, and the cases in which nothing changes.

use std::fs;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// How long a test waits for a lock that no call of the test holds any more. `flock` belongs to the open file description,
/// and a child that another test of this process starts gets a copy of every descriptor, close-on-exec ones too, until its
/// `exec`. Until then the lock of a call that has already ended stays held; under load that takes longer than one try.
const FREI_FRIST: Duration = Duration::from_secs(5);

/// The pause between two tries of a test for the lock.
const FREI_TAKT: Duration = Duration::from_millis(10);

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
                sperre: PathBuf::from("/etc/gateway.lock"),
                frist: FRIST,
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

    /// The path of the lock file below `basis`.
    fn sperre(&self) -> PathBuf {
        self.basis.join("etc/gateway.lock")
    }

    /// Holds the lock as another call would: an own open of the lock file (0600) with an exclusive `flock`, waiting at most
    /// [`FREI_FRIST`] for it.
    fn halten(&self) -> File {
        self.halten_binnen(FREI_FRIST).expect("flock")
    }

    /// Like [`Welt::halten`], but tries the lock every [`FREI_TAKT`] until `frist` is over; then the error of `flock`.
    fn halten_binnen(&self, frist: Duration) -> Result<File, Errno> {
        let f = fs::OpenOptions::new()
            .read(true)
            .create(true)
            .append(true)
            .mode(0o600)
            .open(self.sperre())
            .expect("lock file");
        let ende = Instant::now() + frist;
        loop {
            let offen = !ende.saturating_duration_since(Instant::now()).is_zero();
            match rustix::fs::flock(&f, FlockOperation::NonBlockingLockExclusive) {
                Ok(()) => return Ok(f),
                Err(Errno::WOULDBLOCK | Errno::INTR) if offen => std::thread::sleep(FREI_TAKT),
                Err(e) => return Err(e),
            }
        }
    }

    /// Only the two files, the lock file and the folders stay: no temporary file is left behind.
    fn ohne_rest(&self) {
        let mut etc: Vec<_> = fs::read_dir(self.basis.join("etc"))
            .expect("etc")
            .map(|e| e.expect("e").file_name().into_string().expect("name"))
            .filter(|n| n != "gateway.lock")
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
            modell_alt: Some("qwen3:8b".into())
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
            vorgabe: (NEU.into(), Some("firma/modell:8b".into())),
            kopie: (NEU.into(), Some("firma/modell:8b".into())),
        })
    );
}

#[test]
fn without_a_model_only_the_target_changes() {
    let w = Welt::neu();
    assert!(matches!(w.setzen(NEU, None), Ok(Ausgang::Gesetzt { .. })));
    let s = zeigen(&w.orte).expect("stand");
    assert_eq!(s.vorgabe, (NEU.to_string(), Some("qwen3:8b".to_string())));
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
    let lang = format!("a{}", "b".repeat(63));
    let zu_lang = format!("a{}", "b".repeat(64));
    let domaene_lang = format!("a@{}", "d".repeat(190));
    let domaene_zu_lang = format!("a@{}", "d".repeat(191));
    for gut in [
        "beispiel",
        "_a",
        "a-b_9",
        "max.muster",
        "max.muster@firma.example",
        "a..b",
        "a.",
        "max@example.org",
        lang.as_str(),
        domaene_lang.as_str(),
    ] {
        assert!(nutzer_form(gut), "{gut}");
    }
    for schlecht in [
        "",
        "root",
        "Beispiel",
        "Max.Muster",
        "9a",
        "-a",
        ".max",
        ".",
        "..",
        "a/b",
        "max/x",
        "a b",
        "a@",
        "@a",
        "a@b@c",
        "a@b_c",
        "a@B",
        "a@b/c",
        "a\n",
        zu_lang.as_str(),
        domaene_zu_lang.as_str(),
    ] {
        assert!(!nutzer_form(schlecht), "{schlecht}");
    }
    // no part of the path of the folder is `.` or `..`, whatever the name is
    for name in ["a..b", "a.", "max.muster@firma.example"] {
        let pfad = Path::new("/var/lib/werkbank").join(name);
        assert!(
            pfad.components()
                .all(|c| matches!(c, Component::RootDir | Component::Normal(_))),
            "{name}"
        );
        assert_eq!(pfad.components().count(), 5, "{name}");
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
    let sperre = sperren(&w.orte).expect("lock");
    assert_eq!(
        paar_schreiben(&sperre, &v, &vn, &k, &kn),
        Err(Code::Schreiben)
    );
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
        Some((NEU.to_string(), Some("firma/modell:8b".to_string())))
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
        &["raeumen", "x"],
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
        (NEU.to_string(), Some("firma/modell:8b".to_string()))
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
        (Code::Belegt, 75),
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
    assert_eq!(
        auslieferung.sperre,
        PathBuf::from("/etc/werkbank/gateway.lock")
    );
    assert_eq!(auslieferung.frist, Duration::from_secs(5));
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

#[test]
fn the_program_hardens_the_library_search_on_windows_first() {
    // a shipped program: under Windows `dllsuche::haerten` is the first step of the one `main` (Linux does not build it)
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/bin/gateway.rs"))
        .expect("gateway.rs");
    let main = text.find("fn main()").expect("main");
    let haerten = text
        .find("#[cfg(windows)]\n    if let Some(code) = dllsuche::haerten(\"werkbank-gateway\") {\n        return std::process::ExitCode::from(code);\n    }")
        .expect("dllsuche::haerten in main");
    let erster_schritt = text.find("#[cfg(not(unix))]").expect("body");
    assert!(main < haerten && haerten < erster_schritt);
    assert_eq!(text.matches("fn main()").count(), 1);
}

#[test]
fn the_program_starts_its_one_child_only_after_the_call() {
    // a child started under the lock would hold it until its exec: the journal line comes after `befehl` has returned
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/bin/gateway.rs"))
        .expect("gateway.rs");
    assert_eq!(text.matches("Command::new").count(), 1);
    assert_eq!(text.matches("lauf::gateway::befehl(").count(), 1);
    assert_eq!(text.matches("protokoll(text.trim_end()").count(), 1);
    let befehl = text.find("lauf::gateway::befehl(").expect("befehl");
    let protokoll = text.find("protokoll(text.trim_end()").expect("protokoll");
    let kind = text.find("Command::new").expect("child");
    let fn_protokoll = text.find("fn protokoll(").expect("fn protokoll");
    assert!(befehl < protokoll && fn_protokoll < kind);
}

/// A template with one more byte: `erneuern` would write a new default without the lock.
fn neue_vorlage(w: &Welt) {
    let mut v = profil();
    v.push(b'\n');
    schreiben(&w.vorlage, &v, 0o644);
}

#[test]
fn a_second_call_waits_for_the_lock_and_then_ends_without_writing() {
    let mut w = Welt::neu();
    w.orte.frist = Duration::from_millis(300);
    neue_vorlage(&w);
    // a copy with the old model: `raeumen` would write it without the lock
    schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o600);
    let vorher = w.stand();
    let gehalten = w.halten();
    for welcher in ["setzen", "erneuern", "raeumen"] {
        let start = Instant::now();
        let ergebnis = match welcher {
            "setzen" => w.setzen(NEU, Some("firma/modell:8b")).map(|_| ()),
            "erneuern" => erneuern(&w.orte).map(|_| ()),
            _ => raeumen(&w.orte, None).map(|_| ()),
        };
        let dauer = start.elapsed();
        assert_eq!(ergebnis, Err(Code::Belegt), "{welcher}");
        assert!(dauer >= w.orte.frist, "{welcher} waited {dauer:?}");
        assert_eq!(w.stand(), vorher, "{welcher}: nothing written");
        w.ohne_rest();
    }
    let (text, ergebnis) = befehl(&args(&["setzen", NEU]), &w.orte, 0, None);
    assert_eq!((text.as_str(), ergebnis), ("", Err(Code::Belegt)));
    assert_eq!(Code::Belegt.wert(), 75);
    // zeigen takes no lock: it answers at once while another call holds it
    let start = Instant::now();
    assert!(zeigen(&w.orte).is_ok());
    assert!(start.elapsed() < w.orte.frist);
    // the waiting of the test still sees a real holder: after its time it gives the error of flock
    let start = Instant::now();
    assert_eq!(
        w.halten_binnen(Duration::from_millis(200)).err(),
        Some(Errno::WOULDBLOCK)
    );
    assert!(start.elapsed() >= Duration::from_millis(200));
    drop(gehalten);
    assert!(matches!(w.setzen(NEU, None), Ok(Ausgang::Gesetzt { .. })));
}

/// Whether this process holds an exclusive `flock` on the file with inode `ino` (`/proc/locks`: number, `FLOCK`, kind,
/// `WRITE`, PID, `<major>:<minor>:<inode>`, ...). A lock that a child still holds through a copy of the descriptor names
/// the PID of this process as well.
#[cfg(target_os = "linux")]
fn flock_hier(ino: u64) -> bool {
    let ich = std::process::id().to_string();
    let ende = format!(":{ino}");
    fs::read_to_string("/proc/locks").is_ok_and(|t| {
        t.lines().any(|z| {
            let w: Vec<&str> = z.split_whitespace().collect();
            w.len() >= 6
                && w[1] == "FLOCK"
                && w[3] == "WRITE"
                && w[4] == ich
                && w[5].ends_with(&ende)
        })
    })
}

/// The call waits for the lock and takes it within its time once the holder lets it go. The time limit binds the wait for
/// the lock, not the write after it: the call writes two files with `fsync` under the lock, and on a busy disk one
/// `fsync` took 3.2 s (measured beside other builds; the lock was taken 100 ms after the release). Under Linux the time
/// of the wait therefore ends when `/proc/locks` shows the lock of the call; elsewhere, and when the lock was not seen,
/// the whole call counts.
#[test]
fn after_the_lock_is_free_the_waiting_call_succeeds() {
    let mut w = Welt::neu();
    w.orte.frist = Duration::from_secs(5);
    let gehalten = w.halten();
    let fertig = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    #[cfg(target_os = "linux")]
    let ino = fs::metadata(w.sperre()).expect("meta").ino();
    let frei = {
        let fertig = std::sync::Arc::clone(&fertig);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(gehalten);
            // the moment the waiting call holds the lock, while it runs
            #[cfg(target_os = "linux")]
            while !fertig.load(Ordering::SeqCst) {
                if flock_hier(ino) {
                    return Some(Instant::now());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            #[cfg(not(target_os = "linux"))]
            let _ = fertig;
            None
        })
    };
    let start = Instant::now();
    let ergebnis = w.setzen(NEU, None);
    let ende = Instant::now();
    fertig.store(true, Ordering::SeqCst);
    let genommen = frei.join().expect("thread");
    let dauer = ende - start;
    let gewartet = genommen.unwrap_or(ende) - start;
    assert!(
        matches!(ergebnis, Ok(Ausgang::Gesetzt { .. })),
        "{ergebnis:?}"
    );
    assert!(dauer >= Duration::from_millis(300), "waited {dauer:?}");
    assert!(
        gewartet < w.orte.frist,
        "the lock was taken after {gewartet:?} (the call took {dauer:?})"
    );
    assert_eq!(
        fs::read(&w.vorgabe).expect("v"),
        fs::read(w.kopie()).expect("k")
    );
    assert_eq!(
        lokal_werte(&fs::read(&w.vorgabe).expect("v")).expect("w").0,
        NEU
    );
    w.ohne_rest();
    // the same for erneuern
    neue_vorlage(&w);
    let gehalten = w.halten();
    let frei = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(gehalten);
    });
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Uebernommen));
    frei.join().expect("thread");
}

#[test]
fn the_lock_file_is_made_with_mode_0600_and_stays() {
    let w = Welt::neu();
    assert!(fs::symlink_metadata(w.sperre()).is_err());
    w.setzen(NEU, None).expect("set");
    let m = fs::symlink_metadata(w.sperre()).expect("lock file");
    assert!(m.file_type().is_file());
    assert_eq!((m.mode() & 0o7777, m.uid(), m.len()), (0o600, eigen(), 0));
    // a second call takes the same file; the lock is free again after each call
    let ino = m.ino();
    assert_eq!(w.setzen(NEU, None), Ok(Ausgang::Unveraendert));
    assert_eq!(fs::symlink_metadata(w.sperre()).expect("m").ino(), ino);
    // after its end a call keeps no descriptor of the lock file in this process
    #[cfg(target_os = "linux")]
    assert_eq!(eigene_deskriptoren(ino), 0);
    drop(w.halten());
    w.ohne_rest();
}

/// The number of descriptors of this process on the file with inode `ino`.
#[cfg(target_os = "linux")]
fn eigene_deskriptoren(ino: u64) -> usize {
    fs::read_dir("/proc/self/fd")
        .expect("/proc/self/fd")
        .filter_map(|e| fs::metadata(e.expect("e").path()).ok())
        .filter(|m| m.ino() == ino)
        .count()
}

/// Waits until the child `pid` is past its `exec` of `programm`, at most [`FREI_FRIST`].
///
/// `spawn` returns once the child has left the memory of this process, inside its `exec`. From there until the kernel
/// sets the new program dumpable, the kernel denies every look into the child (`/proc/<pid>/fdinfo` with `EACCES`,
/// Linux 7.2: `exec_mmap` installs a state that is not dumpable, `begin_new_exec` makes it dumpable later). The link
/// `/proc/<pid>/exe` waits for the lock of the `exec` and is readable only when the child is dumpable; when it names
/// `programm`, the `exec` has closed the close-on-exec descriptors and the child may be looked into.
#[cfg(target_os = "linux")]
fn nach_dem_exec(pid: u32, programm: &str) {
    let ziel = fs::canonicalize(programm).expect("program");
    let start = Instant::now();
    loop {
        let exe = fs::read_link(format!("/proc/{pid}/exe"));
        if exe.as_ref().is_ok_and(|p| *p == ziel) {
            return;
        }
        assert!(
            start.elapsed() < FREI_FRIST,
            "child {pid} is not past the exec of {programm} within {FREI_FRIST:?}: exe {exe:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_copy_of_the_lock_descriptor_in_a_child_holds_the_lock_until_it_closes() {
    // the cause of a rare red test: a child that another test of this process starts holds a copy of every descriptor
    // until its exec, and flock belongs to the open file description. Here the copy is the standard input of a child.
    let w = Welt::neu();
    let sperre = sperren(&w.orte).expect("lock");
    // the test needs the descriptor of the held lock itself (the program never reads it); the copy is close-on-exec, so no
    // child of another test keeps it past its exec
    #[expect(
        clippy::used_underscore_binding,
        reason = "the open file description of the lock"
    )]
    let kopie = rustix::io::fcntl_dupfd_cloexec(&sperre._fd, 0).expect("dup");
    let mut kind = std::process::Command::new("/bin/sleep")
        .arg("30")
        .stdin(std::process::Stdio::from(kopie))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("child");
    drop(sperre);
    #[cfg(target_os = "linux")]
    {
        let ino = fs::metadata(w.sperre()).expect("m").ino();
        assert_eq!(
            eigene_deskriptoren(ino),
            0,
            "the call let its descriptor go"
        );
        nach_dem_exec(kind.id(), "/bin/sleep");
        let im_kind = fs::read_to_string(format!("/proc/{}/fdinfo/0", kind.id())).expect("fdinfo");
        assert!(
            im_kind.contains("FLOCK") && im_kind.contains("WRITE"),
            "{im_kind}"
        );
    }
    // one try fails although no call holds the lock any more
    assert_eq!(
        w.halten_binnen(Duration::ZERO).err(),
        Some(Errno::WOULDBLOCK)
    );
    let pid = kind.id();
    let ende = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let _ = kind.kill();
        kind.wait().expect("wait")
    });
    // the waiting of the test takes the lock once the copy is closed
    let start = Instant::now();
    let gehalten = w.halten();
    assert!(start.elapsed() < FREI_FRIST);
    assert!(
        !ende.join().expect("thread").success(),
        "child {pid} ended by the kill"
    );
    // a real holder is still seen by the program
    let mut orte = w.orte.clone();
    orte.frist = Duration::from_millis(200);
    assert_eq!(setzen(&orte, None, None, NEU, None), Err(Code::Belegt));
    drop(gehalten);
    assert!(matches!(w.setzen(NEU, None), Ok(Ausgang::Gesetzt { .. })));
}

#[test]
fn a_link_in_place_of_the_lock_file_is_refused_and_its_target_stays() {
    let w = Welt::neu();
    let vorher = w.stand();
    let ziel = w.basis.join("fremd.lock");
    schreiben(&ziel, b"x", 0o600);
    let ziel_vorher = fs::metadata(&ziel).expect("m");
    symlink(&ziel, w.sperre()).expect("link");
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    neue_vorlage(&w);
    assert_eq!(erneuern(&w.orte), Err(Code::Unsicher));
    let ziel_nachher = fs::metadata(&ziel).expect("m");
    assert_eq!(fs::read(&ziel).expect("r"), b"x");
    assert_eq!(
        (ziel_nachher.ino(), ziel_nachher.mode(), ziel_nachher.uid()),
        (ziel_vorher.ino(), ziel_vorher.mode(), ziel_vorher.uid())
    );
    assert!(
        fs::symlink_metadata(w.sperre())
            .expect("m")
            .file_type()
            .is_symlink()
    );
    assert_eq!(w.stand(), vorher);
    // a link to a name that does not exist: the target is never made
    fs::remove_file(w.sperre()).expect("rm");
    let leer = w.basis.join("leer.lock");
    symlink(&leer, w.sperre()).expect("link");
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    assert!(fs::symlink_metadata(&leer).is_err(), "no target made");
    assert_eq!(w.stand(), vorher);
}

#[test]
fn a_lock_file_of_another_kind_or_mode_is_refused() {
    for (modus, erwartet) in [
        (0o600, true),
        (0o400, true),
        (0o640, false),
        (0o604, false),
        (0o610, false),
    ] {
        let w = Welt::neu();
        schreiben(&w.sperre(), b"", modus);
        let vorher = w.stand();
        let ergebnis = w.setzen(NEU, None);
        if erwartet {
            assert!(ergebnis.is_ok(), "{modus:o}: {ergebnis:?}");
        } else {
            assert_eq!(ergebnis, Err(Code::Unsicher), "{modus:o}");
            assert_eq!(w.stand(), vorher, "{modus:o}");
        }
    }
    let w = Welt::neu();
    fs::create_dir(w.sperre()).expect("dir");
    let vorher = w.stand();
    assert_eq!(w.setzen(NEU, None), Err(Code::Unsicher));
    assert_eq!(w.stand(), vorher);
    // the folder of the lock file follows the rule of the default: writable by others is unsafe
    let w = Welt::mit_uid(eigen());
    let mut orte = w.orte.clone();
    let offen = w.basis.join("offen");
    fs::create_dir(&offen).expect("dir");
    fs::set_permissions(&offen, fs::Permissions::from_mode(0o777)).expect("mode");
    orte.sperre = PathBuf::from("/offen/gateway.lock");
    let vorher = w.stand();
    assert_eq!(setzen(&orte, None, None, NEU, None), Err(Code::Unsicher));
    assert!(fs::symlink_metadata(offen.join("gateway.lock")).is_err());
    assert_eq!(w.stand(), vorher);
    // without the folder: missing, nothing made
    orte.sperre = PathBuf::from("/fehlt/gateway.lock");
    assert_eq!(setzen(&orte, None, None, NEU, None), Err(Code::Fehlt));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn the_rule_of_the_lock_file() {
    let f = FileType::RegularFile;
    assert!(sperre_gut(f, 0, 0o600, None));
    assert!(sperre_gut(f, 0, 0o400, None));
    assert!(
        sperre_gut(f, 1000, 0o600, Some(1000)),
        "second owner of a test"
    );
    assert!(!sperre_gut(f, 1000, 0o600, None), "foreign owner");
    assert!(!sperre_gut(f, 1001, 0o600, Some(1000)), "foreign owner");
    assert!(!sperre_gut(f, 0, 0o640, None), "group may read");
    assert!(!sperre_gut(f, 0, 0o620, None), "group may write");
    assert!(!sperre_gut(f, 0, 0o604, None), "others may read");
    assert!(!sperre_gut(f, 0, 0o601, None), "others may run");
    assert!(!sperre_gut(FileType::Directory, 0, 0o600, None));
    assert!(!sperre_gut(FileType::Symlink, 0, 0o600, None));
}

/// The end of the route `copilot` in the first-start profile, followed by the route `lokal`.
const COPILOT_ENDE: &str = "   ]\n  },\n  {\n   \"schluessel\": \"lokal\"";

/// The profile with the route `copilot` carrying `modell` `modell` as the last field, in the form of the old package.
fn mit_modell(text: &[u8], modell: &str) -> Vec<u8> {
    let t = String::from_utf8(text.to_vec()).expect("utf8");
    assert_eq!(t.matches(COPILOT_ENDE).count(), 1);
    let neu =
        format!("   ],\n   \"modell\": \"{modell}\"\n  }},\n  {{\n   \"schluessel\": \"lokal\"");
    t.replacen(COPILOT_ENDE, &neu, 1).into_bytes()
}

/// The profile of the old package: the route `copilot` carries `gpt-6-luna`.
fn mit_altmodell(text: &[u8]) -> Vec<u8> {
    mit_modell(text, ALTMODELL)
}

#[test]
fn the_old_model_of_the_package_leaves_the_working_copy_and_lauf_takes_it() {
    let w = Welt::neu();
    let alt = mit_altmodell(&profil());
    schreiben(&w.kopie(), &alt, 0o600);
    assert_eq!(
        einstellungen::lesen(&alt)
            .expect("old copy")
            .route("copilot")
            .and_then(|r| r.modell()),
        Some("gpt-6-luna")
    );
    let vorgabe_vorher = w.stand()[0].clone();
    let ino_vorher = fs::metadata(w.kopie()).expect("m").ino();
    assert_eq!(raeumen(&w.orte, None), Ok(Geraeumt::Entfernt));
    // only the field with the comma before it: the old profile becomes the new one byte for byte
    let neu = fs::read(w.kopie()).expect("k");
    assert_eq!(neu, profil());
    let m = fs::metadata(w.kopie()).expect("m");
    assert_eq!(m.mode() & 0o7777, 0o600, "mode stays");
    assert_eq!(m.uid(), eigen(), "owner stays");
    assert_ne!(m.ino(), ino_vorher, "a new file by rename");
    assert_eq!(w.stand()[0], vorgabe_vorher, "the default stays");
    let k = einstellungen::lesen(&neu).expect("new copy");
    assert_eq!(k.route("copilot").and_then(|r| r.modell()), None);
    // the effort limit for gpt-6-luna stays: it holds only when the choice is gpt-6-luna
    assert!(
        String::from_utf8(neu)
            .expect("utf8")
            .contains("\"modell\": \"gpt-6-luna\"")
    );
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
    w.ohne_rest();
    // a second call finds nothing to do
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, None), Ok(Geraeumt::Belassen));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn another_model_of_the_copy_stays() {
    for modell in ["claude-sonnet-5.5", "gpt-6-luna-2", "gpt-6", "GPT-6-LUNA"] {
        let w = Welt::neu();
        schreiben(&w.kopie(), &mit_modell(&profil(), modell), 0o600);
        let vorher = w.stand();
        assert_eq!(raeumen(&w.orte, None), Ok(Geraeumt::Belassen), "{modell}");
        assert_eq!(w.stand(), vorher, "{modell}");
        w.ohne_rest();
    }
    // without a model on the route copilot nothing is to do
    let w = Welt::neu();
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, None), Ok(Geraeumt::Belassen));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn a_default_with_a_model_keeps_the_copy() {
    for modell in [ALTMODELL, "claude-sonnet-5.5"] {
        let w = Welt::neu();
        schreiben(&w.vorgabe, &mit_modell(&profil(), modell), 0o644);
        schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o600);
        let vorher = w.stand();
        assert_eq!(raeumen(&w.orte, None), Ok(Geraeumt::Belassen), "{modell}");
        assert_eq!(w.stand(), vorher, "{modell}");
    }
    // a default without the route copilot is no default without a model on it
    let w = Welt::neu();
    let ohne = String::from_utf8(profil()).expect("utf8").replacen(
        "\"schluessel\": \"copilot\"",
        "\"schluessel\": \"copilot-alt\"",
        1,
    );
    schreiben(&w.vorgabe, ohne.as_bytes(), 0o644);
    schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o600);
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, None), Ok(Geraeumt::Belassen));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn a_situation_that_cannot_be_checked_changes_nothing() {
    // the copy is missing, broken, a link, writable by others, or the default is missing or broken
    let w = Welt::neu();
    schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o600);
    fs::remove_file(w.kopie()).expect("rm");
    assert_eq!(raeumen(&w.orte, None), Err(Code::Fehlt));
    schreiben(&w.kopie(), b"{", 0o600);
    assert_eq!(raeumen(&w.orte, None), Err(Code::Fehlt));
    assert_eq!(fs::read(w.kopie()).expect("k"), b"{");
    fs::remove_file(w.kopie()).expect("rm");
    let ziel = w.basis.join("ziel.json");
    schreiben(&ziel, &mit_altmodell(&profil()), 0o600);
    symlink(&ziel, w.kopie()).expect("link");
    assert_eq!(raeumen(&w.orte, None), Err(Code::Unsicher));
    assert_eq!(fs::read(&ziel).expect("r"), mit_altmodell(&profil()));
    fs::remove_file(w.kopie()).expect("rm");
    schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o620);
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, None), Err(Code::Unsicher));
    assert_eq!(w.stand(), vorher);
    schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o600);
    let vorher = w.stand();
    schreiben(&w.vorgabe, b"kaputt", 0o644);
    assert_eq!(raeumen(&w.orte, None), Err(Code::Fehlt));
    assert_eq!(w.stand()[1], vorher[1]);
    fs::remove_file(&w.vorgabe).expect("rm");
    assert_eq!(raeumen(&w.orte, None), Err(Code::Fehlt));
    assert_eq!(fs::read(w.kopie()).expect("k"), mit_altmodell(&profil()));
    // SUDO_USER names another user: unclear, nothing written
    schreiben(&w.vorgabe, &profil(), 0o644);
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, Some("anders")), Err(Code::Nutzer));
    assert_eq!(w.stand(), vorher);
    assert_eq!(raeumen(&w.orte, Some(NUTZER)), Ok(Geraeumt::Entfernt));
}

#[test]
fn another_deviation_or_a_field_at_another_place_changes_nothing() {
    // another deviation from the default stays a deviation without the model: nothing written
    let w = Welt::neu();
    let anders = String::from_utf8(mit_altmodell(&profil()))
        .expect("utf8")
        .replacen("\"klasse\": \"internal\"", "\"klasse\": \"public\"", 1);
    schreiben(&w.kopie(), anders.as_bytes(), 0o600);
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, None), Err(Code::Abweichend));
    assert_eq!(w.stand(), vorher);
    // the model as the first field of its route (no comma before it) is not found: nothing written
    let erst = String::from_utf8(profil()).expect("utf8").replacen(
        "{\n   \"schluessel\": \"copilot\"",
        "{\n   \"modell\": \"gpt-6-luna\",\n   \"schluessel\": \"copilot\"",
        1,
    );
    schreiben(&w.kopie(), erst.as_bytes(), 0o600);
    let vorher = w.stand();
    assert_eq!(raeumen(&w.orte, None), Err(Code::Fehlt));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn the_removal_takes_only_the_bytes_of_the_field() {
    let p = profil();
    // the comma and the whitespace up to the key go; the whitespace before the comma stays as written
    let kompakt = String::from_utf8(p.clone()).expect("utf8").replacen(
        COPILOT_ENDE,
        "   ]\t ,\"modell\"  :\n\"gpt-6-luna\"\n  },\n  {\n   \"schluessel\": \"lokal\"",
        1,
    );
    let neu = ohne_altmodell(&p, kompakt.as_bytes())
        .expect("ok")
        .expect("cleared");
    let erwartet = String::from_utf8(p.clone()).expect("utf8").replacen(
        COPILOT_ENDE,
        "   ]\t \n  },\n  {\n   \"schluessel\": \"lokal\"",
        1,
    );
    assert_eq!(neu, erwartet.as_bytes());
    // the same text in the effort limit is no candidate: it would not give the tree without the field of the route
    assert_eq!(
        feld_entfernt(&mit_altmodell(&p), ALT_ROUTE, "modell", ALTMODELL),
        Ok(p.clone())
    );
    // a value that is not the old one is not removed
    assert_eq!(
        feld_entfernt(
            &mit_modell(&p, "claude-sonnet-5.5"),
            ALT_ROUTE,
            "modell",
            ALTMODELL
        ),
        Err(Code::Fehlt)
    );
    // only the field with this name and this value: another field with the same value before it stays
    assert_eq!(
        feld_entfernt(
            br#"{"routen":[{"schluessel":"copilot","x":"gpt-6-luna","modell":"gpt-6-luna"}]}"#,
            ALT_ROUTE,
            "modell",
            ALTMODELL
        ),
        Ok(br#"{"routen":[{"schluessel":"copilot","x":"gpt-6-luna"}]}"#.to_vec())
    );
    assert_eq!(ohne_altmodell(b"{", &p), Err(Code::Fehlt));
    assert_eq!(ohne_altmodell(&p, b"[]"), Err(Code::Fehlt));
    assert_eq!(ALT_ROUTE, "copilot");
    assert_eq!(ALTMODELL, "gpt-6-luna");
}

#[test]
fn the_call_of_raeumen_needs_root_and_names_no_path() {
    let w = Welt::neu();
    schreiben(&w.kopie(), &mit_altmodell(&profil()), 0o600);
    let vorher = w.stand();
    assert_eq!(
        befehl(&args(&["raeumen"]), &w.orte, 1000, None),
        (String::new(), Err(Code::KeinRoot))
    );
    assert_eq!(w.stand(), vorher);
    // the sentence of a wrong call names the new command
    assert_eq!(
        Code::Aufruf.satz(),
        "Aufruf: werkbank-gateway setzen [--nutzer <name>] <adresse> [<modell>] | zeigen | erneuern | raeumen"
    );
    let (text, ergebnis) = befehl(&args(&["raeumen"]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()));
    assert_eq!(
        text,
        "werkbank-gateway: altes Modell gpt-6-luna der Route copilot aus der Arbeitskopie entfernt\n"
    );
    assert!(!text.contains('/'), "no path");
    let (text, ergebnis) = befehl(&args(&["raeumen"]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()));
    assert_eq!(text, "werkbank-gateway: Arbeitskopie belassen\n");
    // the program writes a journal line only for a change: the words it looks for are not in this text
    for wort in ["gesetzt", "erneuert", "entfernt"] {
        assert!(!text.contains(wort), "{wort}");
    }
    let bin = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/bin/gateway.rs"))
        .expect("gateway.rs");
    assert!(bin.contains("text.contains(\"entfernt\")"));
}

/// The route `lokal` of the profile without its `modell` (contract 2, stage 18: `ziel` without `modell` is valid).
const LOKAL_MIT_MODELL: &str =
    "\"ziel\": \"http://127.0.0.1:11434/v1\",\n   \"modell\": \"qwen3:8b\",\n";
const LOKAL_OHNE_MODELL: &str = "\"ziel\": \"http://127.0.0.1:11434/v1\",\n";

fn ohne_lokal_modell(text: &[u8]) -> Vec<u8> {
    let t = String::from_utf8(text.to_vec()).expect("utf8");
    assert_eq!(t.matches(LOKAL_MIT_MODELL).count(), 1);
    t.replacen(LOKAL_MIT_MODELL, LOKAL_OHNE_MODELL, 1)
        .into_bytes()
}

/// A world whose default, working copy and template carry a route `lokal` with `ziel` and without `modell`.
fn welt_ohne_modell() -> Welt {
    let w = Welt::neu();
    let ohne = ohne_lokal_modell(&profil());
    schreiben(&w.vorgabe, &ohne, 0o644);
    schreiben(&w.kopie(), &ohne, 0o600);
    schreiben(&w.vorlage, &ohne, 0o644);
    w
}

#[test]
fn setting_the_target_on_a_route_without_a_model_keeps_it_without_one() {
    let w = welt_ohne_modell();
    let vorher = w.stand();
    assert_eq!(
        lokal_werte(&vorher[0].0),
        Some((ALT.to_string(), None)),
        "the route carries no model"
    );
    assert_eq!(
        w.setzen(NEU, None),
        Ok(Ausgang::Gesetzt {
            ziel_alt: ALT.into(),
            modell_alt: None
        })
    );
    let nachher = w.stand();
    for ((alt, modus_alt, _), (neu, modus_neu, _)) in vorher.iter().zip(&nachher) {
        assert_eq!(modus_alt, modus_neu, "mode stays");
        // only the bytes of the target differ: no `modell` appears
        let erwartet = String::from_utf8(alt.clone())
            .expect("utf8")
            .replacen(ALT, NEU, 1);
        assert_eq!(neu, erwartet.as_bytes());
        assert_eq!(lokal_werte(neu), Some((NEU.to_string(), None)));
    }
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
    w.ohne_rest();
    // the same target again changes nothing
    let jetzt = w.stand();
    assert_eq!(w.setzen(NEU, None), Ok(Ausgang::Unveraendert));
    assert_eq!(w.stand(), jetzt, "same bytes, mode and inode");
}

#[test]
fn a_model_is_not_added_to_a_route_without_one() {
    // contract paket, "werkbank-gateway", "Nur zwei Werte": only the bytes of an old value change, so a model that the route
    // does not carry is not written; the call ends with 66 and changes nothing
    let w = welt_ohne_modell();
    let vorher = w.stand();
    assert_eq!(w.setzen(NEU, Some("firma/modell:8b")), Err(Code::Fehlt));
    assert_eq!(w.stand(), vorher);
    let (text, ergebnis) = befehl(&args(&["setzen", NEU, "firma/modell:8b"]), &w.orte, 0, None);
    assert_eq!((text.as_str(), ergebnis), ("", Err(Code::Fehlt)));
    assert_eq!(Code::Fehlt.wert(), 66);
    assert_eq!(w.stand(), vorher);
    // the default carries a model and the copy none: the copy cannot take the model either, so nothing is written
    let w = welt_ohne_modell();
    schreiben(&w.vorgabe, &profil(), 0o644);
    let vorher = w.stand();
    assert_eq!(w.setzen(NEU, Some("firma/modell:8b")), Err(Code::Fehlt));
    assert_eq!(w.stand(), vorher);
}

#[test]
fn showing_a_route_without_a_model_prints_the_fixed_word() {
    let w = welt_ohne_modell();
    assert_eq!(KEIN_MODELL, "(kein)");
    // the brackets are no character of a model name (contract 2, stage 23), so the word cannot be a model
    assert!(einstellungen::lesen(&mit_modell_lokal(&profil(), KEIN_MODELL)).is_err());
    let (text, ergebnis) = befehl(&args(&["zeigen"]), &w.orte, 1000, None);
    assert_eq!(ergebnis, Ok(()));
    assert_eq!(
        text,
        format!(
            "vorgabe ziel {ALT}\nvorgabe modell (kein)\narbeitskopie ziel {ALT}\narbeitskopie modell (kein)\n"
        )
    );
    // the default without a model and the copy with one differ, and the lines say which
    schreiben(&w.kopie(), &profil(), 0o600);
    let (text, ergebnis) = befehl(&args(&["zeigen"]), &w.orte, 1000, None);
    assert_eq!(ergebnis, Err(Code::Abweichend));
    assert_eq!(
        text,
        format!(
            "vorgabe ziel {ALT}\nvorgabe modell (kein)\narbeitskopie ziel {ALT}\narbeitskopie modell qwen3:8b\n"
        )
    );
}

/// The profile with the model of the route `lokal` replaced.
fn mit_modell_lokal(text: &[u8], modell: &str) -> Vec<u8> {
    String::from_utf8(text.to_vec())
        .expect("utf8")
        .replacen("\"qwen3:8b\"", &format!("\"{modell}\""), 1)
        .into_bytes()
}

#[test]
fn the_line_of_setzen_shows_a_missing_model_in_the_fixed_form() {
    let w = welt_ohne_modell();
    let (text, ergebnis) = befehl(&args(&["setzen", NEU]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()), "{text}");
    assert_eq!(
        text,
        format!(
            "werkbank-gateway: Route lokal gesetzt: ziel {NEU} (vorher {ALT}), modell (kein) (vorher (kein)); vorgabe.json und Arbeitskopie gleich\n"
        )
    );
    let (text, ergebnis) = befehl(&args(&["zeigen"]), &w.orte, 1000, None);
    assert_eq!(ergebnis, Ok(()));
    assert!(text.contains("vorgabe modell (kein)\n"), "{text}");
    // the same call again
    let (text, ergebnis) = befehl(&args(&["setzen", NEU]), &w.orte, 0, None);
    assert_eq!(ergebnis, Ok(()));
    assert_eq!(
        text,
        "werkbank-gateway: die Werte stehen schon so; nichts geaendert\n"
    );
}

#[test]
fn renewing_a_default_without_a_model_takes_over_no_model_even_from_a_template_with_one() {
    // the old default of the admin carries ziel without modell, and so does the copy; the template carries a model
    let w = welt_ohne_modell();
    assert!(matches!(w.setzen(NEU, None), Ok(Ausgang::Gesetzt { .. })));
    let gesetzt = fs::read(&w.vorgabe).expect("v");
    schreiben(&w.vorlage, &profil(), 0o644);
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Unveraendert));
    // a new template (one more byte) with a model: the new default takes the target and carries no model
    let mut neu_vorlage = profil();
    neu_vorlage.push(b'\n');
    schreiben(&w.vorlage, &neu_vorlage, 0o644);
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Uebernommen));
    let v = fs::read(&w.vorgabe).expect("v");
    assert_eq!(lokal_werte(&v), Some((NEU.to_string(), None)));
    let mut erwartet = gesetzt.clone();
    erwartet.push(b'\n');
    assert_eq!(
        v, erwartet,
        "the template without the model of its route lokal, with the target of the admin"
    );
    assert_eq!(fs::metadata(&w.vorgabe).expect("m").mode() & 0o7777, 0o644);
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
    w.ohne_rest();
    // a template without a model takes the target as well
    schreiben(&w.vorlage, &ohne_lokal_modell(&profil()), 0o644);
    assert_eq!(erneuern(&w.orte), Ok(Erneuert::Uebernommen));
    assert_eq!(
        lokal_werte(&fs::read(&w.vorgabe).expect("v")),
        Some((NEU.to_string(), None))
    );
    assert_eq!(pruefung_von_lauf(&w), Ok(()));
}

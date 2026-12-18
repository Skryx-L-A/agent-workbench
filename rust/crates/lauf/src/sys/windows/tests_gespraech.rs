//! The tests of steps 5d and 8 under Windows on the function level against [`Echt`] (`crate::gespraech_win`), with real folders
//! of their own below the folder of temporary files. Each case has its counter probe and removes its folders at the end. The
//! names begin with `vm_gespraech_`, so one filter runs them all (`cargo test -p lauf --lib vm_gespraech_`).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use start::Startdatei;

use super::Echt;
use crate::fehler::Fehler;
use crate::gespraech_form::Fortsetzung;
use crate::gespraech_win::{
    Anlegen, Eingabe, GespraechSystem, Umbenennen, bereitstellen, pruefen, zurueck,
};

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A key of a harness session.
const KENNUNG: &str = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";

/// An own folder of one test below the folder of temporary files (by its long final path), removed with everything in it at
/// the end; `remove_dir_all` follows no junction.
struct Wegwerf(PathBuf);

impl Wegwerf {
    fn neu() -> Wegwerf {
        let tmp = std::env::temp_dir();
        let griff = winsys::ordner_oeffnen(Path::new(
            tmp.to_str().expect("UTF-8").trim_end_matches('\\'),
        ))
        .expect("temp folder");
        let lang = winsys::kanonisch(&griff).expect("final path");
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let pfad = PathBuf::from(lang.strip_prefix(r"\\?\").expect("prefix"))
            .join(format!("lauf-vm-gespraech-{}-{n}", std::process::id()));
        drop(winsys::eigen_anlegen(&pfad, winsys::Art::Ordner).expect("own folder of the test"));
        Wegwerf(pfad)
    }

    /// `gespraeche` inside the folder of the test (not made yet).
    fn gespraeche(&self) -> PathBuf {
        self.0.join("gespraeche")
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn junction(link: &Path, ziel: &Path) {
    let st = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(ziel)
        .status()
        .expect("mklink");
    assert!(st.success(), "mklink /J");
}

fn start(fortsetzung_von: &str) -> Startdatei {
    let text = format!(
        r#"{{"fassung":2,"sitzung":"s-4","fortsetzung_von":{fortsetzung_von},"harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"C:\\heim\\beispiel\\arbeit","effort":null,"name":null}}"#
    );
    start::lesen_datei_nach(text.as_bytes(), start::Pfadform::Windows).expect("start file")
}

fn pruefen_mit(g: &Path, s: &Startdatei) -> Result<Option<Fortsetzung>, Fehler> {
    pruefen(
        &Echt,
        &Eingabe {
            gespraeche: g,
            start: s,
            fortsetzbar: true,
        },
    )
}

/// The whole way on real folders: a new start makes `gespraeche`, the folder of the session, `gespraech.json` and `zustand` as own
/// entries; a conversation of the predecessor with a key passes 5d; continuing renames it to the new session; going back renames
/// it back; a second continuation of the same old key finds nothing (66).
#[test]
#[allow(clippy::print_stderr)]
fn vm_gespraech_neu_fortsetzen_und_zurueck() {
    let w = Wegwerf::neu();
    let g = w.gespraeche();
    assert_eq!(
        bereitstellen(&Echt, &g, &start("null"), None, None),
        Ok(None)
    );
    for (p, art) in [
        (g.clone(), winsys::Art::Ordner),
        (g.join("s-4"), winsys::Art::Ordner),
        (g.join(r"s-4\zustand"), winsys::Art::Ordner),
        (g.join(r"s-4\gespraech.json"), winsys::Art::Datei),
    ] {
        assert!(winsys::eigen_oeffnen(&p, art, false).is_ok(), "{p:?}");
    }
    // a second start of the same session: 5d.6 and step 8 both refuse
    assert_eq!(pruefen_mit(&g, &start("null")), Err(Fehler::SitzungBelegt));
    assert_eq!(
        bereitstellen(&Echt, &g, &start("null"), None, None),
        Err(Fehler::SitzungBelegt)
    );
    // the conversation of a predecessor with a key (as a later harness form writes it)
    std::fs::rename(g.join("s-4"), g.join("s-3")).expect("move as predecessor");
    let datei = g.join(r"s-3\gespraech.json");
    let text = std::fs::read_to_string(&datei).expect("file");
    std::fs::write(
        &datei,
        text.replace(r#""kennung":null"#, &format!("\"kennung\":\"{KENNUNG}\"")),
    )
    .expect("write");
    let f = pruefen_mit(&g, &start(r#""s-3""#))
        .expect("5d")
        .expect("continuation");
    assert_eq!(f.kennung, KENNUNG);
    assert_eq!(
        bereitstellen(&Echt, &g, &start(r#""s-3""#), Some(&f), None),
        Ok(Some("s-3".to_owned()))
    );
    assert!(g.join(r"s-4\gespraech.json").is_file() && !g.join("s-3").exists());
    let zweit = bereitstellen(&Echt, &g, &start(r#""s-3""#), Some(&f), None);
    eprintln!("lauf: GEMESSEN zweites Fortsetzen {zweit:?}");
    assert_eq!(zweit, Err(Fehler::FortsetzungFehlt));
    zurueck(&Echt, &g, "s-4", "s-3");
    assert!(g.join(r"s-3\gespraech.json").is_file() && !g.join("s-4").exists());
}

/// B1 and B3 at `gespraeche` and at the old folder: a folder with an inherited list (open to others in the sense of the rule)
/// and a junction are 65; a missing old folder is 66. Counter probe: the own folder passes.
#[test]
#[allow(clippy::print_stderr)]
fn vm_gespraech_fremd_offen_und_junction_sind_kaputt() {
    let w = Wegwerf::neu();
    let g = w.gespraeche();
    // inherited entries from the folder of the test
    std::fs::create_dir(&g).expect("folder with an inherited list");
    let r = pruefen_mit(&g, &start(r#""s-3""#));
    eprintln!("lauf: GEMESSEN gespraeche geerbt {r:?}");
    assert_eq!(r, Err(Fehler::FortsetzungKaputt));
    std::fs::remove_dir(&g).expect("remove");
    // a junction as `gespraeche`, to an own folder
    let ziel = w.0.join("ziel");
    drop(winsys::eigen_anlegen(&ziel, winsys::Art::Ordner).expect("own target"));
    junction(&g, &ziel);
    let r = pruefen_mit(&g, &start(r#""s-3""#));
    eprintln!("lauf: GEMESSEN gespraeche junction {r:?}");
    assert_eq!(r, Err(Fehler::FortsetzungKaputt));
    std::fs::remove_dir(&g).expect("remove the junction");
    // the counter probe and the old folder
    drop(winsys::eigen_anlegen(&g, winsys::Art::Ordner).expect("own gespraeche"));
    assert_eq!(
        pruefen_mit(&g, &start(r#""s-3""#)),
        Err(Fehler::FortsetzungFehlt)
    );
    junction(&g.join("s-3"), &ziel);
    let r = pruefen_mit(&g, &start(r#""s-3""#));
    eprintln!("lauf: GEMESSEN vorgaenger junction {r:?}");
    assert_eq!(r, Err(Fehler::FortsetzungKaputt));
    std::fs::remove_dir(g.join("s-3")).expect("remove the junction");
    std::fs::create_dir(g.join("s-3")).expect("old folder with an inherited list");
    assert_eq!(
        pruefen_mit(&g, &start(r#""s-3""#)),
        Err(Fehler::FortsetzungKaputt)
    );
    // the target of the junction is unchanged
    assert!(ziel.is_dir());
}

/// B3 and B4 at the new name: a junction there counts as taken (5d.6 and step 8 refuse), and making the folder or renaming onto it
/// never follows it; the target of the junction stays empty.
#[test]
fn vm_gespraech_junction_am_neuen_namen() {
    let w = Wegwerf::neu();
    let g = w.gespraeche();
    drop(winsys::eigen_anlegen(&g, winsys::Art::Ordner).expect("own gespraeche"));
    let ziel = w.0.join("ziel");
    drop(winsys::eigen_anlegen(&ziel, winsys::Art::Ordner).expect("own target"));
    junction(&g.join("s-4"), &ziel);
    assert!(!Echt.gespraech_frei(&g.join("s-4")));
    assert!(Echt.gespraech_frei(&g.join("s-5")));
    assert_eq!(
        Echt.gespraech_ordner_neu(&g.join("s-4")),
        Err(Anlegen::Besteht)
    );
    drop(winsys::eigen_anlegen(&g.join("s-3"), winsys::Art::Ordner).expect("old folder"));
    let basis = Echt.gespraech_ordner(&g).expect("held gespraeche");
    assert_eq!(
        Echt.gespraech_umbenennen(&basis, &g.join("s-3"), "s-4"),
        Err(Umbenennen::Besteht)
    );
    assert_eq!(std::fs::read_dir(&ziel).expect("target").count(), 0);
    std::fs::remove_dir(g.join("s-4")).expect("remove the junction");
}

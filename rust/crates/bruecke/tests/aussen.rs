//! The visible outside cases of the contract `bruecke` (`tests/aussen/aussentests/`, Datensatz A) against the program
//! `wb-bruecke`, run by the outside runner of the contract (`tests/aussen/test_aussen.py`, unchanged copy) with the check
//! client `pruefclient.py`. The other side is the Python reference of the service (`referenz/dienst_ref.py`) and, in a second
//! run, the real `wb-dienst` (test build with the feature `pruefbau`, built by this test in a target folder of its own).
//!
//! `every_visible_case_is_green` holds the reference run to the expectations. `every_case_agrees_with_the_real_service`
//! compares the two runs case by case: a case whose verdict differs (green against red, or another first red line) is red and
//! named. The expectations are the contract's; this test does not change them.
//!
//! Every case runs in its own runner (`python3 -I -B test_aussen.py <case>`), at most four at once. The runner ends the process
//! group of the case after each case. A lock file in the target folder makes every run of outside cases of this crate wait
//! for the one before it, also across test programs. Needs `python3` and `lsof`.
//!
//! Counter-checks (`BRUECKE_GEGENPROBE`, only with the filter `every_case_agrees_with_the_real_service`):
//! - `referenz_veraltet`: the reference sends `Startwahl` before `Schutzstand` (its mutant `startwahl_vor_schutzstand`).
//! - `dienst_abweichend`: the expectations have `Startwahl` before `Schutzstand` and `Fristen`, and the reference is the one
//!   of `referenz_veraltet`, so the expectations fit the reference only.
#![cfg(unix)] // the crate is Unix only (see `src/lib.rs`)

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use serde_json::Value;

const PROGRAMM: &str = env!("CARGO_BIN_EXE_wb-bruecke");
/// At most this many cases at once; the time cases need a machine that is not overloaded.
const GLEICHZEITIG: usize = 4;
/// The mutant of the reference for both counter-checks: the connect set before the addendum of 27.11.2026.
const ALTE_REFERENZ: &str = "startwahl_vor_schutzstand";

fn ordner() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/aussen")
}

/// The target folder of this build (`<target>/debug/wb-bruecke`, two levels up).
fn ziel() -> PathBuf {
    Path::new(PROGRAMM)
        .parent()
        .and_then(Path::parent)
        .expect("the program lies in a target folder")
        .to_path_buf()
}

fn gegenprobe() -> Option<String> {
    std::env::var("BRUECKE_GEGENPROBE")
        .ok()
        .filter(|g| !g.is_empty())
}

fn namen(faelle: &Path) -> Vec<String> {
    let mut namen: Vec<String> = fs::read_dir(faelle.join("faelle"))
        .expect("the case folder is readable")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            p.file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    namen.sort();
    namen
}

/// One run of every case: the other side (`None`: the reference), the folder of the cases and the mutant of the reference.
struct Lauf<'a> {
    name: &'a str,
    dienst: Option<&'a Path>,
    faelle: &'a Path,
    mutant: Option<&'a str>,
}

/// The verdict of each case: `None` green, else the output of the runner.
type Urteile = BTreeMap<String, Option<String>>;

/// Runs every case of `lauf`, holding the lock of the crate; at most `GLEICHZEITIG` cases at once.
fn fahren(lauf: &Lauf) -> Urteile {
    let sperre = fs::File::create(ziel().join("bruecke-aussen.lock")).expect("the lock file");
    sperre.lock().expect("the lock of the outside runs");
    let namen = namen(lauf.faelle);
    assert!(namen.len() >= 60, "only {} cases found", namen.len());
    let basis =
        PathBuf::from("/tmp").join(format!("wbbr-aussen-{}-{}", std::process::id(), lauf.name));
    fs::create_dir_all(&basis).expect("a base folder for the runs");
    // The check client keeps REF_GEGENPROBE from the service (`pruefclient.py`), so a mutant of the reference needs a program of
    // its own as the other side: it sets the mutant and becomes the reference. It starts the reference through its interpreter with
    // the flag of its `#!` line, because a copy of the tree may drop the execute bit of the reference (cargo-mutants on btrfs).
    let dienst = lauf.mutant.map_or_else(
        || lauf.dienst.map(Path::to_path_buf),
        |m| {
            let referenz = ordner().join("referenz/dienst_ref.py");
            let p = basis.join("alte_referenz");
            fs::write(
                &p,
                format!(
                    "#!/usr/bin/python3 -I\nimport os, sys\nos.environ[\"REF_GEGENPROBE\"] = {m:?}\nos.execv(sys.executable, [sys.executable, \"-I\", {r:?}] + sys.argv[1:])\n",
                    r = referenz.display().to_string()
                ),
            )
            .expect("the program of the mutant");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).expect("executable");
            Some(p)
        },
    );
    let naechster = AtomicUsize::new(0);
    let urteile: Mutex<Urteile> = Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..GLEICHZEITIG {
            s.spawn(|| {
                loop {
                    let i = naechster.fetch_add(1, Ordering::SeqCst);
                    let Some(name) = namen.get(i) else { return };
                    let mut befehl = Command::new("python3");
                    befehl
                        .args(["-I", "-B", "test_aussen.py", name])
                        .current_dir(ordner())
                        .env("BR_BIN", PROGRAMM)
                        .env("BR_FAELLE", lauf.faelle)
                        .env("BR_TMP", &basis)
                        .env("BR_ZEIT", "120")
                        .env_remove("BR_DIENST")
                        .env_remove("REF_GEGENPROBE");
                    if let Some(d) = &dienst {
                        befehl.env("BR_DIENST", d);
                    }
                    let aus = befehl.output().expect("python3 starts");
                    let urteil = (!aus.status.success()).then(|| {
                        format!(
                            "exit {:?}\n{}{}",
                            aus.status.code(),
                            String::from_utf8_lossy(&aus.stdout),
                            String::from_utf8_lossy(&aus.stderr)
                        )
                    });
                    urteile.lock().expect("lock").insert(name.clone(), urteil);
                }
            });
        }
    });
    let _ = fs::remove_dir_all(&basis);
    urteile.into_inner().expect("lock")
}

/// The first red line of a verdict (`ROT  <case>: ...`), or the whole verdict when it has none.
fn rote_zeile(urteil: &str) -> &str {
    urteil
        .lines()
        .find(|z| z.starts_with("ROT  "))
        .unwrap_or(urteil)
}

/// The run against the reference, once per test program (both tests use it).
fn referenz() -> &'static Urteile {
    static LAUF: OnceLock<Urteile> = OnceLock::new();
    LAUF.get_or_init(|| {
        let faelle = ordner().join("aussentests");
        fahren(&Lauf {
            name: "referenz",
            dienst: None,
            faelle: &faelle,
            mutant: None,
        })
    })
}

/// Builds `wb-dienst` with the feature `pruefbau` in `<target>/bruecke-vergleich` (a folder of its own, so the build never
/// replaces a `wb-dienst` that another test program of the workspace runs) and returns the program.
fn dienst_programm() -> PathBuf {
    let ordner = ziel().join("bruecke-vergleich");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let aus = Command::new(cargo)
        .args([
            "build",
            "--locked",
            "--offline",
            "-p",
            "dienst",
            "--features",
            "pruefbau",
        ])
        .args(["--bin", "wb-dienst", "--manifest-path"])
        .arg(&manifest)
        .arg("--target-dir")
        .arg(&ordner)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .expect("cargo starts");
    assert!(
        aus.status.success(),
        "cargo build -p dienst --features pruefbau failed:\n{}",
        String::from_utf8_lossy(&aus.stderr)
    );
    let p = ordner.join("debug/wb-dienst");
    assert!(p.is_file(), "no program at {}", p.display());
    p
}

/// Copies the cases into `basis` and moves `Startwahl` before `Schutzstand` and `Fristen` in every list `nachrichten` of the
/// expectations, the order of the mutant `startwahl_vor_schutzstand` (counter-check `dienst_abweichend`).
fn alte_erwartungen(basis: &Path) -> PathBuf {
    fn ohne(v: &mut Value) {
        match v {
            Value::Object(o) => {
                for (k, x) in o.iter_mut() {
                    if k == "nachrichten"
                        && let Value::Array(a) = x
                    {
                        for i in 0..a.len().saturating_sub(2) {
                            if a[i] == "Schutzstand"
                                && a[i + 1] == "Fristen"
                                && a[i + 2] == "Startwahl"
                            {
                                a[i..i + 3].rotate_right(1);
                            }
                        }
                    } else {
                        ohne(x);
                    }
                }
            }
            Value::Array(a) => a.iter_mut().for_each(ohne),
            _ => {}
        }
    }
    let quelle = ordner().join("aussentests");
    let neu = basis.join("aussentests");
    for teil in ["faelle", "erwartet"] {
        fs::create_dir_all(neu.join(teil)).expect("a folder of the copy");
        for e in fs::read_dir(quelle.join(teil)).expect("readable") {
            let p = e.expect("an entry").path();
            let mut text = fs::read_to_string(&p).expect("a case file");
            if teil == "erwartet" {
                let mut v: Value = serde_json::from_str(&text).expect("an expectation");
                ohne(&mut v);
                text = v.to_string();
            }
            fs::write(neu.join(teil).join(p.file_name().expect("a name")), text).expect("written");
        }
    }
    neu
}

#[test]
fn every_visible_case_is_green() {
    let urteile = referenz();
    let rot: Vec<String> = urteile
        .iter()
        .filter_map(|(n, u)| u.as_ref().map(|u| format!("{n}: {u}")))
        .collect();
    assert!(
        rot.is_empty(),
        "{} of {} cases are red:\n{}",
        rot.len(),
        urteile.len(),
        rot.join("\n")
    );
}

#[test]
fn every_case_agrees_with_the_real_service() {
    let dienst = dienst_programm();
    let gegenprobe = gegenprobe();
    let kopie = ziel().join(format!("bruecke-gegenprobe-{}", std::process::id()));
    let (referenz, faelle) = match gegenprobe.as_deref() {
        None => (referenz().clone(), ordner().join("aussentests")),
        Some(g @ ("referenz_veraltet" | "dienst_abweichend")) => {
            let faelle = if g == "dienst_abweichend" {
                alte_erwartungen(&kopie)
            } else {
                ordner().join("aussentests")
            };
            let r = fahren(&Lauf {
                name: "referenz-alt",
                dienst: None,
                faelle: &faelle,
                mutant: Some(ALTE_REFERENZ),
            });
            (r, faelle)
        }
        Some(g) => panic!("unknown counter-check {g}"),
    };
    let echt = fahren(&Lauf {
        name: "dienst",
        dienst: Some(&dienst),
        faelle: &faelle,
        mutant: None,
    });
    let _ = fs::remove_dir_all(&kopie);
    assert_eq!(
        referenz.keys().collect::<Vec<_>>(),
        echt.keys().collect::<Vec<_>>(),
        "both runs know the same cases"
    );
    let abweichend: Vec<String> = referenz
        .iter()
        .filter_map(|(n, r)| {
            let e = &echt[n];
            let gleich = match (r, e) {
                (None, None) => true,
                (Some(a), Some(b)) => rote_zeile(a) == rote_zeile(b),
                _ => false,
            };
            (!gleich).then(|| {
                let zeigen =
                    |u: &Option<String>| u.as_deref().map_or("gruen", rote_zeile).to_owned();
                format!("{n}: Referenz {}, echter Dienst {}", zeigen(r), zeigen(e))
            })
        })
        .collect();
    assert!(
        abweichend.is_empty(),
        "{} of {} cases differ between the reference and the real service:\n{}",
        abweichend.len(),
        referenz.len(),
        abweichend.join("\n")
    );
}

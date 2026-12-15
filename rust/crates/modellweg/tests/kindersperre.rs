//! Duty 5 of section 3a with the lock "no children" (`kernsperre::kinder_sperren`): a start in which code of the process
//! tries to start a child. No path of the program starts a child (`no_product_code_starts_a_process` in `src/start.rs`), so
//! the attempt comes from the seam of `starten_mit`: just before the ready line it starts `sleep`, as a faulty step would,
//! and then reads the files `/proc/self/task/<tid>/children` of every thread, as the program does.
//!
//! The lock cannot be taken back. So the start runs in a process of its own: the test starts this test program again,
//! with only the test `innen` and the variable [`INNEN`], and reads its lines. Without the variable `innen` does nothing.
//! In the process with the lock it is installed by `modellweg::start::kinder_sperren`, the same function `haupt` calls
//! after the emptying of duty 3. That the program itself carries the lock is read from outside in `sicherer_modus.rs`
//! (MW-L5, `Seccomp` and `NoNewPrivs` in `/proc/<pid>/status`).
#![cfg(target_os = "linux")]

mod gemeinsam;

use std::fs;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::process::{Command, Stdio};

use gemeinsam::{SCHLUESSEL, Wegwerf, argv};
use modellweg::start::Startfehler;
use modellweg::ziel::FRISTEN;

/// The variable that makes `innen` run: `mit` with the lock, `ohne` without it.
const INNEN: &str = "MODELLWEG_KINDERSPERRE_INNEN";

/// The prefix of every line of `innen`; the other lines of the test program are not read.
const MARKE: &str = "innen: ";

/// Whether a thread of this process has a child: the `children` files of `/proc/self/task`, read as the program reads
/// them (`os::hat_kinder`). A file that cannot be read counts as a child (fail closed).
fn hat_kind() -> bool {
    let Ok(ordner) = fs::read_dir("/proc/self/task") else {
        return true;
    };
    ordner.into_iter().any(|e| {
        e.map_or(true, |e| {
            fs::read_to_string(e.path().join("children")).map_or(true, |t| !t.trim().is_empty())
        })
    })
}

/// The number of seccomp filters of this process (`Seccomp_filters:`, Linux 5.10 and later), `None` without the line.
fn filterzahl() -> Option<usize> {
    fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|z| z.strip_prefix("Seccomp_filters:"))
        .and_then(|w| w.trim().parse().ok())
}

/// The inner half of the two tests below. Without [`INNEN`] it does nothing.
#[test]
fn innen() {
    let Some(modus) = std::env::var_os(INNEN) else {
        return;
    };
    // the line starts with a line feed: with `--nocapture` the test program writes `test innen ... ` before the output of
    // the test, without a line feed
    let melden = |text: &str| {
        let mut aus = io::stdout();
        let _ = writeln!(aus, "\n{MARKE}{text}");
        let _ = aus.flush();
    };
    if modus == "mit" {
        let vorher = filterzahl();
        let mut err = Vec::new();
        let gesetzt = modellweg::start::kinder_sperren(kernsperre::kinder_sperren(), &mut err);
        melden(&format!(
            "sperre {:?}",
            gesetzt.map_err(|_| String::from_utf8_lossy(&err).into_owned())
        ));
        // the lock adds its own filters to the ones this process got from its setup
        melden(&match (vorher, filterzahl()) {
            (Some(a), Some(b)) => format!("filter +{}", b.saturating_sub(a)),
            _ => "filter ohne Zeile".to_owned(),
        });
    }
    let w = Wegwerf::neu("kindersperre");
    let schluessel = w.schluessel(format!("{SCHLUESSEL}\n").as_bytes());
    let a = argv(
        &w.pfad("m.sock"),
        "http://127.0.0.1:9/v1",
        &schluessel,
        &w.protokoll(),
    );
    let aufloeser = |_: &str, p: u16| -> io::Result<Vec<SocketAddr>> {
        Ok(vec![SocketAddr::from(([127, 0, 0, 1], p))])
    };
    let mut kinder = Vec::new();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ergebnis = modellweg::start::starten_mit(
        &a,
        rustix::process::getuid().as_raw(),
        &modellweg::ziel::geteilt(aufloeser),
        FRISTEN,
        Box::new(|| gemeinsam::ZEIT),
        &mut out,
        &mut err,
        || {
            // the faulty step: a child just before the ready line
            match Command::new("sleep").arg("30").stdin(Stdio::null()).spawn() {
                Ok(kind) => {
                    melden("versuch rc=0");
                    kinder.push(kind);
                }
                Err(f) => melden(&format!(
                    "versuch rc=-1 fehler={}",
                    f.raw_os_error().unwrap_or(-1)
                )),
            }
            if hat_kind() {
                Err(Startfehler::KindVerboten)
            } else {
                Ok(())
            }
        },
    );
    melden(&format!("exit {}", ergebnis.err().unwrap_or(0)));
    melden(&format!(
        "stdout {}",
        String::from_utf8_lossy(&out).trim_end()
    ));
    melden(&format!(
        "stderr {}",
        String::from_utf8_lossy(&err).trim_end()
    ));
    for mut k in kinder {
        let _ = k.kill();
        let _ = k.wait();
    }
}

/// Runs `innen` in a process of its own with this mode and gives its lines without the prefix.
fn innen_laufen(modus: &str) -> Vec<String> {
    let aus = Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", "innen", "--nocapture", "--test-threads=1"])
        .env(INNEN, modus)
        .stdin(Stdio::null())
        .output()
        .expect("the test program starts");
    assert!(aus.status.success(), "{aus:?}");
    String::from_utf8_lossy(&aus.stdout)
        .lines()
        .filter_map(|z| z.strip_prefix(MARKE).map(str::to_owned))
        .collect()
}

/// Without the lock (the state before it was built): the child starts, the check sees it, and the start ends with exit 70
/// and the line `mw.kind_verboten`.
#[test]
fn without_the_lock_a_child_starts_and_the_start_ends() {
    assert_eq!(
        innen_laufen("ohne"),
        [
            "versuch rc=0",
            "exit 70",
            "stdout ",
            "stderr mw.kind_verboten: Kindprozess verboten"
        ]
    );
}

/// With the lock: the attempt fails with `EPERM`, there is no child, and the start writes its ready line. The lock adds
/// exactly its own filters (`Seccomp_filters:`); on a kernel without that line (before Linux 5.10) the test says so and
/// compares the rest.
#[test]
fn with_the_lock_no_child_starts_and_the_start_is_ready() {
    let mut zeilen = innen_laufen("mit");
    let filter = zeilen.remove(1);
    if filter == "filter ohne Zeile" {
        let _ = writeln!(
            io::stderr(),
            "no line Seccomp_filters in /proc/self/status (kernel before 5.10): the number of filters is not compared"
        );
    } else {
        let eigene = kernsperre::kinder_programme()
            .expect("the programs are built")
            .len();
        assert_eq!(filter, format!("filter +{eigene}"));
    }
    assert_eq!(
        zeilen,
        [
            "sperre Ok(())",
            "versuch rc=-1 fehler=1",
            "exit 0",
            "stdout {\"bereit\":true}",
            "stderr "
        ]
    );
}

/// A lock the kernel refuses ends the start fail closed: exit 70 with the line of `mw.intern`.
#[test]
fn a_refused_lock_ends_the_start_with_intern() {
    for grund in [
        kernsperre::KinderAbbruch::Bauen,
        kernsperre::KinderAbbruch::NeueRechteSperren,
        kernsperre::KinderAbbruch::SperreSetzen,
    ] {
        let mut err = Vec::new();
        let exit = modellweg::start::kinder_sperren(Err(grund), &mut err);
        assert_eq!(exit, Err(70), "{grund:?}");
        assert_eq!(err, b"mw.intern: interner Fehler\n", "{grund:?}");
    }
    let mut err = Vec::new();
    assert_eq!(modellweg::start::kinder_sperren(Ok(()), &mut err), Ok(()));
    assert_eq!(err, b"");
}

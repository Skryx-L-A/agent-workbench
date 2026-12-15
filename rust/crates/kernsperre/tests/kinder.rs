//! The tests of the lock "no children" under Linux. The test program of the crate (`kernsperre-probe`) installs the lock in
//! its own process (step `kinder`) and tries to start children; the tests read its lines. Nothing is installed in the test
//! process itself: a filter cannot be taken back.
//!
//! Where the lock comes from in each case: the probe installs it itself, after the last `execve` of its own start, as the
//! model path does after the emptying of duty 3. A test that wants a child under the lock starts the probe as a child with
//! the step `kinder` first, so the child installs it before it does anything else. Every refusal has its counter-test
//! without the lock: a refusal is only evidence when the same call succeeds without the filter.
#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

use std::io::Write;
use std::process::Command;

const PROBE: &str = env!("CARGO_BIN_EXE_kernsperre-probe");

/// Runs the test program with these steps and gives its lines and its exit code. The program never waits, so there is no
/// watchdog here.
fn probe(schritte: &[&str]) -> (Vec<String>, i32) {
    let aus = Command::new(PROBE)
        .args(schritte)
        .output()
        .expect("the probe starts");
    let zeilen = String::from_utf8_lossy(&aus.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    (zeilen, aus.status.code().unwrap_or(-1))
}

#[test]
fn ohne_die_sperre_startet_jedes_kind_und_jeder_faden() {
    let (zeilen, code) = probe(&["spawn", "gabel", "faden", "ersetzen", "fehlfeld"]);
    assert_eq!(
        zeilen,
        ["spawn rc=0", "gabel rc=0", "faden rc=0", "fehlfeld wert=-1"],
        "the counter-test: posix_spawn, fork and execve work without the lock"
    );
    assert_eq!(code, 0);
}

#[test]
fn mit_der_sperre_scheitern_posix_spawn_fork_und_execve_mit_eperm() {
    let (zeilen, code) = probe(&["kinder", "spawn", "gabel", "faden", "ersetzen", "fehlfeld"]);
    assert_eq!(
        zeilen,
        [
            "kinder rc=0",
            "spawn rc=-1 fehler=1",
            "gabel rc=-1 fehler=1",
            "faden rc=0",
            "ersetzen rc=-1 fehler=1"
        ],
        "a thread still starts, no child and no other image"
    );
    assert_eq!(code, 1, "`ersetzen` ends the probe after its refusal");
}

#[test]
fn ein_kind_mit_der_sperre_startet_keinen_enkel_und_sein_faden_laeuft() {
    // the child installs the lock itself, before it does anything else
    let (zeilen, code) = probe(&["kind", "kinder", "faden", "kind", "fehlfeld"]);
    assert_eq!(
        zeilen,
        [
            "kinder rc=0",
            "faden rc=0",
            "kind rc=-1 fehler=1",
            "kind rc=1"
        ],
        "{zeilen:?}"
    );
    assert_eq!(code, 1);
}

#[test]
fn ohne_die_sperre_startet_das_kind_einen_enkel() {
    let (zeilen, code) = probe(&["kind", "faden", "kind", "fehlfeld"]);
    assert_eq!(
        zeilen,
        ["faden rc=0", "fehlfeld wert=-1", "kind rc=0", "kind rc=0"],
        "{zeilen:?}"
    );
    assert_eq!(code, 0);
}

#[test]
fn ein_faden_der_vor_der_sperre_lief_ist_auch_gesperrt() {
    // TSYNC: the lock binds every thread of the process, not only the one that installs it
    let (mit, _) = probe(&["vorfaden", "kinder", "vorfaden_los"]);
    assert_eq!(mit, ["kinder rc=0", "vorfaden rc=-1 fehler=1"], "{mit:?}");
    let (ohne, _) = probe(&["vorfaden", "vorfaden_los"]);
    assert_eq!(ohne, ["vorfaden rc=0"], "{ohne:?}");
}

#[test]
fn die_lage_nennt_filter_und_no_new_privs() {
    let (zeilen, _) = probe(&["kinder", "lage"]);
    assert_eq!(
        zeilen,
        ["kinder rc=0", "lage seccomp=2 nnp=1"],
        "{zeilen:?}"
    );
}

/// The number of filters of a probe after these steps, from its line `filterzahl wert=<n>`.
fn filterzahl(schritte: &[&str]) -> i64 {
    let (zeilen, _) = probe(schritte);
    zeilen
        .iter()
        .find_map(|z| z.strip_prefix("filterzahl wert="))
        .and_then(|w| w.parse().ok())
        .unwrap_or_else(|| panic!("{zeilen:?}"))
}

/// `Seccomp: 2` names any filter, also one the process got from elsewhere, for example from a runner of the tests. The
/// number of filters (`Seccomp_filters:`) tells them apart: the control is the probe without a lock in the same setup.
/// On a kernel without the line (before Linux 5.10) only `Seccomp` and `NoNewPrivs` are compared (the test above), and
/// this test says so.
#[test]
fn die_filterzahl_zeigt_die_sperre_und_nicht_nur_irgendeinen_filter() {
    let kontrolle = filterzahl(&["filterzahl"]);
    if kontrolle < 0 {
        let _ = writeln!(
            std::io::stderr(),
            "no line Seccomp_filters in /proc/self/status (kernel before 5.10): only Seccomp and NoNewPrivs are compared"
        );
        return;
    }
    let eigene =
        i64::try_from(kernsperre::kinder_programme().expect("built").len()).expect("small");
    assert_eq!(filterzahl(&["kinder", "filterzahl"]), kontrolle + eigene);
    // a filter from elsewhere: the child of a probe under the lock on RLIMIT_CORE (one filter) shows `Seccomp: 2` and
    // `NoNewPrivs: 1` without the lock "no children"; only the number differs
    let (geerbt, code) = probe(&["sperre", "kind", "lage", "filterzahl"]);
    assert_eq!(
        geerbt,
        [
            "sperre rc=0".to_owned(),
            "lage seccomp=2 nnp=1".to_owned(),
            format!("filterzahl wert={}", kontrolle + 1),
            "kind rc=0".to_owned()
        ],
        "{geerbt:?}"
    );
    assert_eq!(code, 0);
}

#[test]
fn beide_sperren_wirken_nebeneinander() {
    let (zeilen, code) = probe(&[
        "eins", "sperre", "kinder", "senken", "fremd", "faden", "spawn",
    ]);
    assert_eq!(
        zeilen,
        [
            "eins rc=0",
            "sperre rc=0",
            "kinder rc=0",
            "senken rc=-1 fehler=1",
            "fremd rc=0",
            "faden rc=0",
            "spawn rc=-1 fehler=1"
        ],
        "{zeilen:?}"
    );
    assert_eq!(code, 0);
}

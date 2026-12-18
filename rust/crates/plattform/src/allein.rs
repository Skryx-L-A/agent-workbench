//! A test of this test program alone in a child process: the program itself again, with `--exact`, one test thread and no
//! capture. A test whose measure belongs to the whole process (the panic hook, the count of handles) runs so without the other
//! tests of the program beside it.

use std::process::{Command, Output};

/// The variable that marks the child; its value is the name of the test the child runs.
const MARKE: &str = "PLATTFORM_TEST_ALLEIN";

/// Whether this process is the child that runs the test `name` alone.
pub(crate) fn im_kind(name: &str) -> bool {
    std::env::var_os(MARKE).is_some_and(|w| w == name)
}

/// Runs the test `name` (its full path in the program) alone in a child and returns the end of the child with its output. The
/// child ran exactly this one test: a name that matches no test ends here, never as a passed child.
pub(crate) fn kind(name: &str) -> Output {
    let aus = Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", name, "--test-threads=1", "--nocapture"])
        .env(MARKE, name)
        .output()
        .expect("the child");
    let stdout = String::from_utf8_lossy(&aus.stdout);
    assert!(
        stdout.contains("running 1 test"),
        "the child ran not exactly {name}: {stdout}"
    );
    aus
}

/// Runs the test `name` alone in a child and fails with the output of the child when it fails there.
#[cfg(windows)]
pub(crate) fn bestehen(name: &str) {
    let aus = kind(name);
    assert!(
        aus.status.success(),
        "{name} alone: {:?}\n{}\n{}",
        aus.status,
        String::from_utf8_lossy(&aus.stdout),
        String::from_utf8_lossy(&aus.stderr)
    );
}

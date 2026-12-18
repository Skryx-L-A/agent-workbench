//! The built program under the name git starts it with under Windows (contract 13.3): `pre-push.exe` and `pre-commit.exe` are
//! the hooks without a subcommand. Only the name of the call is set (`arg0`), so the test needs no copy of the program.
#![cfg(unix)]

use std::os::unix::process::CommandExt as _;
use std::process::{Command, Stdio};

/// Exit code of the program started as `name` with `args` in a folder without a repository. `GIT_DIR`, which git sets for a
/// hook, names a folder that does not exist: the hook keeps that variable for its git, but not `GIT_CEILING_DIRECTORIES`
/// (contract 13.3, fixed environment). So git never takes a repository above the folder for temporary files.
fn lauf(name: &str, args: &[&str]) -> Option<i32> {
    let ordner = std::env::temp_dir().join(format!("wb-exporttor-hookname-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).expect("test folder");
    Command::new(env!("CARGO_BIN_EXE_wb-export-tor"))
        .arg0(name)
        .args(args)
        .current_dir(&ordner)
        .env("GIT_DIR", ordner.join("kein-repo"))
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("program starts")
        .code()
}

/// Without a repository a hook ends with `et.intern` (70); a call that is no hook ends with `et.aufruf` (64).
#[test]
fn der_name_des_programms_nennt_den_hook() {
    let url = "https://git.example.invalid/team/produkt.git";
    let ergebnisse = [
        lauf("/hooks/pre-push.exe", &["origin", url]),
        lauf("/hooks/pre-commit.exe", &[]),
        lauf("/hooks/wb-export-tor.exe", &["origin", url]),
        lauf("/hooks/wb-export-tor.exe", &[]),
        lauf("/hooks/wb-export-tor.exe", &["hook", "pre-commit"]),
    ];
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("wb-exporttor-hookname-{}", std::process::id())),
    );
    assert_eq!(
        ergebnisse,
        [Some(70), Some(70), Some(64), Some(64), Some(70)]
    );
}

//! The three programs as built, called with a wrong call: each ends with 64 (`anker.aufruf`) before it reads the root
//! file or changes anything. Only the check of the call runs; everything else is tested in the library.

#![cfg(unix)]

use std::process::Command;

fn exit(programm: &str, argumente: &[&str]) -> Option<i32> {
    Command::new(programm)
        .args(argumente)
        .env_clear()
        .output()
        .expect("program")
        .status
        .code()
}

#[test]
fn a_wrong_call_ends_with_64() {
    // the service takes no argument except `pruefen`
    assert_eq!(exit(env!("CARGO_BIN_EXE_werkbank-anker"), &["x"]), Some(64));
    // the rollout takes no argument (A1)
    assert_eq!(
        exit(env!("CARGO_BIN_EXE_werkbank-ausrollen"), &["x"]),
        Some(64)
    );
    // the client needs exactly one request line
    assert_eq!(exit(env!("CARGO_BIN_EXE_werkbank-freigabe"), &[]), Some(64));
}

//! `wb-runner`: the runner at the work computer (contract `runner`, section 3.1).

use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    ExitCode::from(runner::programm(&args))
}

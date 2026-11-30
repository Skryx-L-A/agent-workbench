//! `wb-plattform`: the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`). It runs as the
//! Windows service `wb-plattform` under the account `NT SERVICE\wb-plattform` and serves the control pipe
//! `\\.\pipe\wb-plattform`. Outside Windows it ends with exit code 69.

use std::process::ExitCode;

fn main() -> ExitCode {
    plattform::programm(std::env::args_os().skip(1))
}

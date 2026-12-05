//! The program `wb-helfer`: the admin helper of the platform service under Windows, a service under `LocalSystem` (contract
//! `rust/spec/windows-einschluss/README.md`, section "Admin-Helfer"). The whole course stands in the library, so that it is
//! tested without the program.

use std::process::ExitCode;

fn main() -> ExitCode {
    plattform_helfer::programm(std::env::args_os())
}

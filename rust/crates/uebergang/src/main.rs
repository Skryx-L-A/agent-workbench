//! The program `uebergang`: one call, one JSON line on stdout (contract `uebergang`, section 2).

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    let code = uebergang::cli::run(&args, &mut out, &mut err);
    let _ = out.flush();
    ExitCode::from(code)
}

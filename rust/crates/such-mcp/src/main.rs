//! The program `such-mcp`: `such-mcp` or `such-mcp --socket <path>` (under macOS only the second form); and the recall of a
//! harness, `such-mcp hook recall --format wb [--socket <path>]` (contract brain-hooks, `such_mcp::hook`).
//!
//! MCP over stdio, one JSON-RPC line per message. Exit 0 at the end of stdin; 64 (`EX_USAGE` of `sysexits.h`) a wrong call, with
//! nothing written; 74 (`EX_IOERR`) a read error of stdin or a write error of stdout.

use std::ffi::OsString;
use std::io;
use std::process::ExitCode;
use such_mcp::{aufruf, mac::Plattform, suche::UnixSocket, zeilen};

/// A wrong call (`EX_USAGE`).
const EXIT_USAGE: u8 = 64;
/// A read error of stdin or a write error of stdout (`EX_IOERR`).
const EXIT_IOERR: u8 = 74;

fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("such-mcp") {
        return ExitCode::from(code);
    }
    let start = std::time::Instant::now();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // `hook recall` (contract brain-hooks, section 3): one event on stdin, one line on stdout, never more than 2000 ms.
    if args.first().and_then(|a| a.to_str()) == Some(such_mcp::hook::AUFRUF) {
        return ExitCode::from(such_mcp::hook::ausfuehren(&args, start));
    }
    let Some(pfad) = aufruf::socket_pfad_fuer(Plattform::AKTUELL, &args) else {
        return ExitCode::from(EXIT_USAGE);
    };
    let socket = UnixSocket::neu(pfad);
    let mut eingabe = io::stdin().lock();
    let mut ausgabe = io::stdout().lock();
    match zeilen::lauf(&mut eingabe, &mut ausgabe, &socket, zeilen::MAX_ZEILE) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_IOERR),
    }
}

//! The program `schreibtor`: the case runner of the contract (section 7). The gate itself is the library; this program only
//! reads one case as JSON from stdin and writes the answers.
//!
//! Exit 0: stdout holds exactly one JSON object `{"antworten": [...]}`. Exit 2: the case is invalid; stdout stays empty and
//! stderr holds exactly one line. Exit 1: stdout could not be written.

use std::io::{Read, Write};
use std::process::ExitCode;

use schreibtor::json::{MAX_BYTES, lauf};

/// The text as one line: a control character becomes a space.
fn einzeilig(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The whole run; the error is the exit code and the text of the stderr line.
fn ablauf() -> Result<(), (u8, String)> {
    if std::env::args_os().len() > 1 {
        return Err((2, "call: schreibtor < case.json".to_owned()));
    }
    let mut eingabe = Vec::new();
    std::io::stdin()
        .lock()
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut eingabe)
        .map_err(|e| (2, format!("cannot read the input: {e}")))?;
    let antwort = lauf(&eingabe).map_err(|text| (2, text))?;
    let mut aus = std::io::stdout().lock();
    writeln!(aus, "{antwort}")
        .and_then(|()| aus.flush())
        .map_err(|e| (1, format!("cannot write the output: {e}")))
}

fn main() -> ExitCode {
    match ablauf() {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, text)) => {
            // A failing stderr leaves nothing more to report; the exit code still tells.
            let _ = writeln!(std::io::stderr(), "schreibtor: {}", einzeilig(&text));
            ExitCode::from(code)
        }
    }
}

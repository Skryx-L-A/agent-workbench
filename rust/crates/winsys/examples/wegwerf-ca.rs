//! The probe call of the throw-away CA for the measurement in the VM (decision of the orchestrator, 11.12.2026, condition 3):
//! makes the CA of CNG for the hosts of the arguments and writes `ca.key` and `ca.crt` as new own files into an existing folder,
//! then ends. The exit (`modellweg`, `x86_64-pc-windows-gnu`) reads both with its own check.
//!
//! `wegwerf-ca <folder> <session> <host>...`
//!
//! Exit 0: both files written. Exit 64: wrong call. Exit 70: the CA could not be made or a file could not be written; one line
//! `wegwerf-ca: <step> <kind of error>` on standard error. Nothing names a byte of the key or of the certificate. Not part of the
//! delivery.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn melden(text: &str) {
    let _ = writeln!(std::io::stderr(), "wegwerf-ca: {text}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [ordner, sitzung, hosts @ ..] = args.as_slice() else {
        melden("aufruf: wegwerf-ca <ordner> <sitzung> <host>...");
        return ExitCode::from(64);
    };
    if hosts.is_empty() {
        melden("aufruf: wegwerf-ca <ordner> <sitzung> <host>...");
        return ExitCode::from(64);
    }
    let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    let Some(jetzt) = jetzt else {
        melden("uhr");
        return ExitCode::from(70);
    };
    let ca = match winsys::wegwerf_ca(&hosts, sitzung, jetzt) {
        Ok(ca) => ca,
        Err(e) => {
            melden(&format!("ca {e:?}"));
            return ExitCode::from(70);
        }
    };
    for (name, inhalt) in [("ca.key", &ca.schluessel), ("ca.crt", &ca.zertifikat)] {
        let pfad = Path::new(ordner).join(name);
        let geschrieben = winsys::eigen_anlegen(&pfad, winsys::Art::Datei)
            .map_err(|e| format!("{e:?}"))
            .and_then(|mut f| {
                f.write_all(inhalt)
                    .and_then(|()| f.flush())
                    .map_err(|_| "schreiben".to_owned())
            });
        if let Err(art) = geschrieben {
            melden(&format!("{name} {art}"));
            return ExitCode::from(70);
        }
    }
    ExitCode::SUCCESS
}

//! `werkbank-gateway setzen [--nutzer <name>] <adresse> [<modell>] | zeigen | erneuern | raeumen`: the admin sets the
//! gateway of the route `lokal` in the default of the firm and in the working copy alike (contract paket,
//! "werkbank-gateway"). See `lauf::gateway`.

/// One `main` with a `cfg` on its body, as `werkbank-ordnermarke`. Outside Unix the program is not available.
fn main() -> std::process::ExitCode {
    use std::io::Write;
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-gateway") {
        return std::process::ExitCode::from(code);
    }
    #[cfg(not(unix))]
    let code = {
        let _ = std::io::stderr()
            .write_all(b"werkbank-gateway: nicht verfuegbar: only on Unix systems\n");
        std::process::ExitCode::from(2)
    };
    #[cfg(unix)]
    let code = {
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        let sudo = std::env::var("SUDO_USER").ok();
        let euid = rustix::process::geteuid().as_raw();
        let orte = lauf::gateway::Orte::auslieferung();
        let (text, ergebnis) = lauf::gateway::befehl(&args, &orte, euid, sudo.as_deref());
        let _ = std::io::stdout().write_all(text.as_bytes());
        match ergebnis {
            Ok(()) => {
                if text.contains("gesetzt")
                    || text.contains("erneuert")
                    || text.contains("entfernt")
                {
                    protokoll(text.trim_end(), euid);
                }
                std::process::ExitCode::SUCCESS
            }
            Err(code) => {
                let zeile = format!("werkbank-gateway: {}\n", code.satz());
                let _ = std::io::stderr().write_all(zeile.as_bytes());
                std::process::ExitCode::from(code.wert())
            }
        }
    };
    code
}

/// One line in the journal (`logger -t werkbank-installation`), as `werkbank-ca-zulassung`: the change, the uid and the
/// uid of sudo. No secret: target and model are no secret (contract 2). A failure of the journal changes no exit code.
#[cfg(unix)]
fn protokoll(text: &str, euid: u32) {
    let sudo_uid = std::env::var("SUDO_UID")
        .ok()
        .filter(|s| !s.is_empty() && s.bytes().all(|z| z.is_ascii_digit()))
        .map(|s| format!(", sudo_uid {s}"))
        .unwrap_or_default();
    let zeile = format!("{text}, uid {euid}{sudo_uid}");
    let _ = std::process::Command::new("/usr/bin/logger")
        .args(["-t", "werkbank-installation", &zeile])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

//! `werkbank-mcp-shim` (contract `dienst`, addendum "MCP-Hub je Sitzung", point 6): the MCP entry `werkbank` of the harness inside
//! the enclosure. It joins stdin and stdout with the socket of the hub of the session, byte for byte in both directions, and knows
//! nothing of MCP: what the harness says goes to the hub, and the hub decides.
//!
//! `werkbank-mcp-shim` connects to the fixed path [`SOCKET`]; `werkbank-mcp-shim --socket <pfad>` names another absolute path (tests).
//! Exit codes: 0 once stdin or the socket has ended, 69 when the socket cannot be reached, 2 for any other call.

use std::process::ExitCode;

/// The fixed path of the socket of the hub inside the enclosure.
#[cfg(unix)]
const SOCKET: &str = "/run/werkbank/mcp.sock";

#[cfg(unix)]
fn zeile(text: &str) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(text.as_bytes());
    let _ = e.write_all(b"\n");
}

/// The socket path of the call: none, or exactly `--socket <absolute path>` (also as `--socket=<pfad>`).
#[cfg(unix)]
fn pfad(args: &[String]) -> Option<std::path::PathBuf> {
    let p = match args {
        [] => return Some(SOCKET.into()),
        [a, p] if a == "--socket" => p.as_str(),
        [a] => a.strip_prefix("--socket=")?,
        _ => return None,
    };
    (p.starts_with('/') && !p.contains('\0')).then(|| p.into())
}

#[cfg(unix)]
fn main() -> ExitCode {
    use std::io::{Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(pfad) = pfad(&args) else {
        zeile("shim.aufruf: werkbank-mcp-shim [--socket <pfad>]");
        return ExitCode::from(2);
    };
    let Ok(strom) = UnixStream::connect(&pfad) else {
        zeile("shim.hub_fehlt: Socket des Hubs nicht erreichbar");
        return ExitCode::from(69);
    };
    let Ok(mut hinaus) = strom.try_clone() else {
        zeile("shim.hub_fehlt: Socket des Hubs nicht erreichbar");
        return ExitCode::from(69);
    };
    // harness -> hub in a thread of its own; at the end of stdin the write side of the socket closes, so the hub sees the end
    std::thread::spawn(move || {
        let mut ein = std::io::stdin().lock();
        let mut buf = vec![0u8; 65_536];
        loop {
            match ein.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if hinaus.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            }
        }
        let _ = hinaus.shutdown(Shutdown::Write);
    });
    // hub -> harness until the hub closes; then the shim ends, also while stdin is still open
    let mut herein = strom;
    let mut aus = std::io::stdout().lock();
    let mut buf = vec![0u8; 65_536];
    loop {
        match herein.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if aus.write_all(&buf[..n]).and_then(|()| aus.flush()).is_err() {
                    break;
                }
            }
        }
    }
    ExitCode::SUCCESS
}

/// No hub outside Unix (contract `mcp-hub`, section 9): the shim has nothing to reach.
#[cfg(not(unix))]
fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-mcp-shim") {
        return ExitCode::from(code);
    }
    let _ = std::io::Write::write_all(
        &mut std::io::stderr(),
        b"shim.plattform: unter diesem System nicht gebaut\n",
    );
    ExitCode::from(78)
}

#[cfg(all(test, unix))]
mod tests {
    use super::{SOCKET, pfad};

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn der_pfad_ist_fest_oder_genau_ein_absoluter_socket() {
        assert_eq!(pfad(&[]), Some(SOCKET.into()));
        assert_eq!(
            pfad(&v(&["--socket", "/t/m.sock"])),
            Some("/t/m.sock".into())
        );
        assert_eq!(pfad(&v(&["--socket=/t/m.sock"])), Some("/t/m.sock".into()));
        for falsch in [
            v(&["--socket", "m.sock"]),
            v(&["--socket"]),
            v(&["/t/m.sock"]),
            v(&["--socket", "/a", "--socket", "/b"]),
            v(&["--socket=relativ"]),
        ] {
            assert_eq!(pfad(&falsch), None, "{falsch:?}");
        }
    }
}

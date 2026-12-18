//! The pre-step of the start (contract 8, section 4; contract peerkanal, point 8): the program never inherits a socket. The test
//! starts the built program with one end of a socket pair whose close-on-exec mark it removed, so the child holds that end
//! from descriptor 3 on. Under macOS the start ends with exit 78, the line of `mw.geerbter_socket` and the code
//! `pk.geerbter_socket`. Under Linux the program does not call the check yet (decision of the orchestrator, 16.12.2026; the
//! descriptors that `werkbank-lauf` and `bwrap` hand over are measured first), so the same start ends with the code of the
//! call. The counter-check keeps the mark: the end is not inherited, and the start ends with the code of the call, exit 64
//! `mw.aufruf`, on both systems.
//!
//! This file holds exactly one test on purpose: while the end is inheritable, no other test of this program may start a
//! child, or that child would inherit the end as well.

#![cfg(unix)] // the crate is Unix only (see `src/lib.rs`)

use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};

use rustix::io::{FdFlags, fcntl_setfd};

/// The stderr line of the incomplete call, which every start without an inherited socket reaches here.
const AUFRUF: &[u8] = b"mw.aufruf: Aufruf ungueltig\n";

/// Starts the program with the incomplete call `--socket` and an empty environment; returns exit code, stdout and stderr.
fn lauf() -> (i32, Vec<u8>, Vec<u8>) {
    let aus = Command::new(env!("CARGO_BIN_EXE_modellweg"))
        .arg("--socket")
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .expect("start the program");
    (
        aus.status.code().expect("exit code"),
        aus.stdout,
        aus.stderr,
    )
}

#[test]
fn an_inherited_unix_socket_ends_the_start_under_macos() {
    // counter-check first: both ends keep close-on-exec, the child inherits nothing and fails at the call
    let (geerbt, _andere) = UnixStream::pair().expect("pair");
    let ohne = lauf();
    assert_eq!(
        (ohne.0, ohne.1.as_slice(), ohne.2.as_slice()),
        (64, &b""[..], AUFRUF),
        "without an inherited socket the start reaches the call"
    );

    // now one end without the mark: the child holds it under the same number (from 3 on)
    fcntl_setfd(&geerbt, FdFlags::empty()).expect("inheritable");
    let mit = lauf();
    fcntl_setfd(&geerbt, FdFlags::CLOEXEC).expect("close-on-exec");
    let erwartet: &[u8] = if cfg!(target_os = "macos") {
        b"mw.geerbter_socket: Socket geerbt oder nicht pruefbar\nmw.geerbter_socket_grund: pk.geerbter_socket\n"
    } else {
        AUFRUF
    };
    let exit = if cfg!(target_os = "macos") { 78 } else { 64 };
    assert_eq!(
        (mit.0, mit.1.as_slice(), mit.2.as_slice()),
        (exit, &b""[..], erwartet),
        "stderr: {}",
        String::from_utf8_lossy(&mit.2)
    );
}

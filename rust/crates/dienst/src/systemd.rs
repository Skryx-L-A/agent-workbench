//! The readiness message to systemd (contract `dienst`, addendum "Bereitschaft an systemd", Projektentscheid 28.11.2026).
//!
//! A unit of `Type=notify` counts the service as started only when it receives `READY=1` on the socket named in `NOTIFY_SOCKET`.
//! The service sends it right after `dienst.sock` is bound and before the first `accept`, so a program that connects the moment
//! systemd reports the unit as started always finds the socket. Linux only, and only when the caller hands over a value of
//! `NOTIFY_SOCKET`; this module reads no environment (the caller does), so its tests need no `set_var`. The message is one datagram
//! over `std` (no `unsafe`, no new dependency); it is sent once, a failure is not retried.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::path::Path;

/// The message systemd waits for.
pub(crate) const BEREIT: &[u8] = b"READY=1";

/// The fixed line of the operating log when the message could not be sent (no path, no error text of the system).
pub(crate) const ZEILE_GESCHEITERT: &str = "wb-dienst: bereitschaft: senden gescheitert";

/// What [`bereit_melden`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sendung {
    /// No value of `NOTIFY_SOCKET`: nothing was sent.
    KeinZiel,
    /// The whole message went out.
    Gesendet,
    /// The form of the value is invalid, the target is missing or unreachable, or the send failed. The service starts anyway.
    Gescheitert,
}

/// Sends `READY=1` to `ziel` (the value of `NOTIFY_SOCKET`: an absolute path, or a name with a leading `@` for the abstract
/// namespace). `None` sends nothing.
pub(crate) fn bereit_melden(ziel: Option<OsString>) -> Sendung {
    let Some(ziel) = ziel else {
        return Sendung::KeinZiel;
    };
    match senden(&ziel) {
        Ok(()) => Sendung::Gesendet,
        Err(_) => Sendung::Gescheitert,
    }
}

/// The address of `ziel`: the first byte decides (`/` path, `@` abstract name without the `@`), anything else is invalid.
fn adresse(ziel: &OsStr) -> io::Result<SocketAddr> {
    match ziel.as_bytes().split_first() {
        Some((b'/', _)) => SocketAddr::from_pathname(Path::new(ziel)),
        Some((b'@', name)) => SocketAddr::from_abstract_name(name),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

/// One non-blocking datagram: a full queue of the receiver fails at once and never holds up the start.
fn senden(ziel: &OsStr) -> io::Result<()> {
    let adresse = adresse(ziel)?;
    let socket = UnixDatagram::unbound()?;
    socket.set_nonblocking(true)?;
    if socket.send_to_addr(BEREIT, &adresse)? == BEREIT.len() {
        Ok(())
    } else {
        Err(io::ErrorKind::WriteZero.into())
    }
}

#[cfg(test)]
mod tests {
    use super::{BEREIT, Sendung, bereit_melden};
    use std::ffi::OsString;
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::net::{SocketAddr, UnixDatagram};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

    /// A throw-away folder below the temporary folder of the process, removed at the end.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu() -> Self {
            let pfad = std::env::temp_dir().join(format!(
                "sd-{}-{}",
                std::process::id(),
                ZAEHLER.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&pfad);
            std::fs::create_dir_all(&pfad).expect("folder");
            Self(pfad)
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// What the receiver got: exactly one datagram.
    fn empfangen(empfaenger: &UnixDatagram) -> Vec<u8> {
        empfaenger
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let mut puffer = [0_u8; 64];
        let n = std::io::Read::read(
            &mut frist::Strom::mit_frist(frist::Datagramm(empfaenger), Duration::from_secs(5)),
            &mut puffer,
        )
        .expect("one datagram");
        puffer[..n].to_vec()
    }

    #[test]
    fn pfad_kommt_als_ready_an() {
        let o = Ordner::neu();
        let pfad = o.0.join("notify.sock");
        let empfaenger = UnixDatagram::bind(&pfad).expect("bind");
        assert_eq!(
            bereit_melden(Some(pfad.clone().into_os_string())),
            Sendung::Gesendet
        );
        assert_eq!(empfangen(&empfaenger), b"READY=1");
        assert_eq!(BEREIT, b"READY=1");
    }

    #[test]
    fn abstrakter_name_kommt_als_ready_an() {
        let name = format!("sd-abstrakt-{}-{}", std::process::id(), line!());
        let adresse = SocketAddr::from_abstract_name(name.as_bytes()).expect("address");
        let empfaenger = UnixDatagram::bind_addr(&adresse).expect("bind");
        assert_eq!(
            bereit_melden(Some(OsString::from(format!("@{name}")))),
            Sendung::Gesendet
        );
        assert_eq!(empfangen(&empfaenger), b"READY=1");
    }

    #[test]
    fn kein_wert_sendet_nichts() {
        let o = Ordner::neu();
        let pfad = o.0.join("notify.sock");
        let empfaenger = UnixDatagram::bind(&pfad).expect("bind");
        empfaenger.set_nonblocking(true).expect("nonblocking");
        assert_eq!(bereit_melden(None), Sendung::KeinZiel);
        let mut puffer = [0_u8; 8];
        let e = empfaenger.recv(&mut puffer).expect_err("nothing came");
        assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn unerreichbares_ziel_scheitert_ohne_abbruch() {
        let o = Ordner::neu();
        // the path exists as a name but nobody is bound
        let fehlt = o.0.join("fehlt.sock");
        assert_eq!(
            bereit_melden(Some(fehlt.into_os_string())),
            Sendung::Gescheitert
        );
        // a plain file instead of a socket
        let datei = o.0.join("datei");
        std::fs::write(&datei, b"x").expect("file");
        assert_eq!(
            bereit_melden(Some(datei.into_os_string())),
            Sendung::Gescheitert
        );
        // an abstract name nobody listens on
        let name = format!("@sd-niemand-{}-{}", std::process::id(), line!());
        assert_eq!(
            bereit_melden(Some(OsString::from(name))),
            Sendung::Gescheitert
        );
        // a path longer than the address of a socket holds
        let lang = format!("/{}", "a".repeat(300));
        assert_eq!(
            bereit_melden(Some(OsString::from(lang))),
            Sendung::Gescheitert
        );
    }

    #[test]
    fn ungueltige_form_scheitert_ohne_abbruch() {
        for wert in [
            OsString::new(),
            OsString::from("relativ/notify.sock"),
            OsString::from("vsock:2:1234"),
            OsString::from("unix:/run/x"),
            OsString::from_vec(b"/tmp/mit\0nul".to_vec()),
        ] {
            assert_eq!(
                bereit_melden(Some(wert.clone())),
                Sendung::Gescheitert,
                "{wert:?}"
            );
        }
    }
}

//! Where the stand-in of the point lives in the tests, in one form per system: a Unix socket in an own folder under Unix, a named
//! pipe under Windows. The tests of the channel use only the names below, so each runs on both systems.

#[cfg(unix)]
pub(super) use unix::{Ordner, fremd, ich, ort, server_anlegen};
// Windows: the stand-in is a named pipe; it stands in `sys/windows.rs` with the other Windows code of the crate
#[cfg(windows)]
pub(crate) use crate::sys::{StelleOrdner as Ordner, stelle_fremd as fremd, stelle_ich as ich};
#[cfg(windows)]
pub(crate) use crate::sys::{stelle_ort as ort, stelle_server as server_anlegen};

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use peerkanal::{Erlaubnis, Erwartet, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};

    use crate::stelle::Ort;

    /// The identity the client expects of the server: the uid.
    pub(in crate::stelle) type Kenn = u32;

    /// A folder 0700 for the sockets of the stand-in of the point; removed at the end.
    pub(in crate::stelle) struct Ordner(pub(in crate::stelle) PathBuf);

    impl Ordner {
        pub(in crate::stelle) fn neu(name: &str) -> Self {
            let basis = std::env::temp_dir().canonicalize().expect("tmp");
            let p = basis.join(format!("ds{}{name}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir(&p).expect("dir");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).expect("chmod");
            Self(p)
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub(in crate::stelle) fn ich() -> Kenn {
        rustix::process::geteuid().as_raw()
    }

    /// An identity that is not the own one.
    pub(in crate::stelle) fn fremd() -> Kenn {
        ich() + 1
    }

    pub(in crate::stelle) fn ort(o: &Ordner, kenn: Kenn) -> Ort {
        Ort {
            ordner: Some(o.0.clone()),
            erwartet: Erwartet::Unix { uid: kenn },
            nachweis: None,
        }
    }

    /// A server of the channel `kanal` that lets the own account through.
    pub(in crate::stelle) fn server_anlegen(o: &Ordner, kanal: &str) -> Server {
        // a handler for `SIGPIPE` keeps an answer to a client that has stopped reading from ending the test process in case
        // the signal is not ignored in it
        static SIGPIPE: std::sync::Once = std::sync::Once::new();
        SIGPIPE.call_once(|| {
            let _ = signal_hook::flag::register(
                signal_hook::consts::SIGPIPE,
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            );
        });
        let mut v = ServerVorgabe::neu(
            Kennung::neu(kanal).expect("name"),
            vec![Erlaubnis::Unix {
                uid: ich(),
                gid: None,
            }],
            4,
        );
        v.unix = Some(UnixOrt {
            ordner: o.0.clone(),
            modus: SocketModus::M0600,
        });
        Server::anlegen(v).expect("server")
    }
}

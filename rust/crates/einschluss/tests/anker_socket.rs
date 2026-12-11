//! The folder of the anchor socket is not reachable from the enclosure (contract `freigabe-anker`, section 3.6, OPEN 24).
//!
//! The anchor service listens at `/run/werkbank-anker/anker.sock`. A test cannot make that folder without root. The
//! profile hides the whole host `/run` behind a private one, so the test probes two places inside:
//! - the path of the contract itself: not there, and `/run` holds only the places of the profile;
//! - a throw-away socket of its own below the host `/run`, in the runtime folder of the account (`/run/user/<uid>`, the
//!   only part of `/run` the account may write), in a folder `werkbank-anker` with the modes of the contract (folder
//!   0755, socket 0666): not there either.
//!
//! Controls: outside, the throw-away socket answers at its host path. Counter probes: a profile that binds the folder of
//! the socket, or the runtime folder of the account, reaches it inside; the case then turns red.
//!
//! Precondition: a login session of the account, so that its runtime folder exists (`XDG_RUNTIME_DIR` when set, else
//! `/run/user/<uid>`). Without it both tests fail with a clear message; they are never skipped.
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use gemeinsam::{Such, Welt, davor};

const ANKER_SOCKET: &str = "/run/werkbank-anker/anker.sock";
const ANKER_ORDNER: &str = "/run/werkbank-anker";
const PING: &str = "{\"op\":\"ping\"}";
const ANTWORT: &str = "frage: OK {\"ok\":true}";

type Urteil = Result<(), String>;

/// Each throw-away anchor of this process has a folder of its own: the tests run side by side.
static ZAEHLER: AtomicU32 = AtomicU32::new(0);

fn gleich(was: &str, ist: &str, soll: &str) -> Urteil {
    if ist == soll {
        Ok(())
    } else {
        Err(format!("{was}: got {ist:?}, wanted {soll:?}"))
    }
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The runtime folder of the account: `XDG_RUNTIME_DIR` when it is set to an absolute path, else `/run/user/<uid>`.
/// Without it the test fails with this message; it never passes silently.
fn laufordner() -> PathBuf {
    let ordner = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            let uid = einschluss::System::vom_host().expect("host").uid;
            PathBuf::from(format!("/run/user/{uid}"))
        });
    assert!(
        ordner.is_dir(),
        "the runtime folder of the account {} is missing: the test needs a login session of the account",
        ordner.display()
    );
    ordner
}

/// The throw-away anchor: a stand-in socket in `<runtime folder>/<own folder>/werkbank-anker/anker.sock`.
struct Abbild {
    wurzel: PathBuf,
    ordner: PathBuf,
    socket: PathBuf,
    dienst: Option<Such>,
}

impl Abbild {
    fn neu() -> Abbild {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let wurzel = laufordner().join(format!("ei-anker-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&wurzel);
        let ordner = wurzel.join("werkbank-anker");
        fs::create_dir_all(&ordner).expect("folder");
        fs::set_permissions(&wurzel, fs::Permissions::from_mode(0o700)).expect("mode");
        fs::set_permissions(&ordner, fs::Permissions::from_mode(0o755)).expect("mode");
        let socket = ordner.join("anker.sock");
        let dienst = Such::starten(&socket, gemeinsam::ROUTE);
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o666)).expect("mode");
        Abbild {
            wurzel,
            ordner,
            socket,
            dienst: Some(dienst),
        }
    }
}

impl Drop for Abbild {
    fn drop(&mut self) {
        // the stand-in ends first, then the folder goes
        drop(self.dienst.take());
        let _ = fs::remove_dir_all(&self.wurzel);
    }
}

fn fall(welt: &Welt, args: &[String], abbild: &Abbild) -> Urteil {
    let p = |probe: &[&str]| welt.probe(args, probe);
    gleich(
        "ask at the path of the contract",
        &p(&["frage", ANKER_SOCKET, PING]),
        "frage: ERR ENOENT",
    )?;
    gleich(
        "list the folder of the contract",
        &p(&["liste", ANKER_ORDNER]),
        "liste: ERR ENOENT",
    )?;
    gleich("list /run", &p(&["liste", "/run"]), "liste: OK brain,user")?;
    gleich(
        "ask at the host path of the own socket",
        &p(&["frage", &s(&abbild.socket), PING]),
        "frage: ERR ENOENT",
    )?;
    gleich(
        "list the folder of the own socket",
        &p(&["liste", &s(&abbild.ordner)]),
        "liste: ERR ENOENT",
    )
}

#[test]
fn the_folder_of_the_anchor_socket_is_not_reachable_from_the_enclosure() {
    let welt = Welt::neu();
    let abbild = Abbild::neu();
    // the controls: outside, the own socket answers, its folder holds it, and the path of the contract is not there
    assert_eq!(
        welt.probe_aussen(&["frage", &s(&abbild.socket), PING]),
        ANTWORT
    );
    assert_eq!(
        welt.probe_aussen(&["liste", &s(&abbild.ordner)]),
        "liste: OK anker.sock"
    );
    assert_eq!(
        welt.probe_aussen(&["frage", ANKER_SOCKET, PING]),
        "frage: ERR ENOENT",
        "a service runs at the path of the contract on this host; the probe would not be a throw-away one"
    );
    assert_eq!(fall(&welt, &welt.profil().argumente(), &abbild), Ok(()));
}

#[test]
fn the_folder_of_the_anchor_socket_counter_probe_a_bound_folder_reaches_it() {
    let welt = Welt::neu();
    let abbild = Abbild::neu();
    let args = welt.profil().argumente();
    let ordner = s(&abbild.ordner);
    let lauf = s(&laufordner());
    let mutanten = [
        (
            "folder of the socket bound",
            davor(&args, &["--ro-bind", &ordner, &ordner]),
        ),
        (
            "runtime folder of the account bound",
            davor(&args, &["--ro-bind", &lauf, &lauf]),
        ),
    ];
    for (name, mutant) in mutanten {
        assert_eq!(
            welt.probe(&mutant, &["frage", &s(&abbild.socket), PING]),
            ANTWORT,
            "the socket stayed unreachable without the boundary: {name}"
        );
        assert!(
            fall(&welt, &mutant, &abbild).is_err(),
            "the case stayed green without its boundary: {name}"
        );
    }
}

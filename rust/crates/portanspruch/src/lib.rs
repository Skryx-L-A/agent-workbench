//! The claim on a port number of the loopback, for the tests of every crate of the workspace (see `README.md`).
//!
//! The test programs of the workspace run side by side. A port that a test gives back while it still uses the number
//! may go to the stand-in of another test program, which then gets the connections of this test. A test that expects a
//! refused connect takes a [`ClosedPort`] ([`closed_port`]): a socket that does not listen holds the port, so no program
//! can listen there. A test whose program binds the port itself takes [`free_port`] and holds the [`Claim`] while the
//! program runs; a stand-in takes its port with [`bind_free`]. A claim protects only against programs that claim too.

use std::fs;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Once, OnceLock, PoisonError};
use std::thread::{self, sleep};
use std::time::Duration;

/// A claim on a port number: a folder in [`claims_root`], made with one atomic call, so that of all the test programs
/// that run at once (other crates, other worktrees, other workers, `cargo-mutants`) only one has the port. It is held from
/// after the `bind` until the port number is no longer used: for a stand-in until after the check that its port is
/// closed, for a closed port as long as a test asks it, for a port a program binds as long as that program runs. The
/// system picks the port ([`bind_free`] binds port 0); the claim keeps the number of a port that is given back from the
/// next `bind` of another program. A program that holds claims marks them alive every five seconds; a folder that nobody
/// has marked for 90 seconds was left by a program that was killed; it is taken over. An empty claim (no folder) stands
/// for a machine where the folder of the claims cannot be made.
#[derive(Debug)]
pub struct Claim(Option<PathBuf>);

/// The folders of the claims this program holds; `keep_alive` marks them alive, [`release_all`] removes them before the
/// program ends at once.
static HELD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn held() -> MutexGuard<'static, Vec<PathBuf>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let mut held = held();
            held.retain(|other| *other != path);
            let _ = fs::remove_dir(path);
        }
    }
}

/// How long a claim may go unmarked to be taken over.
const CLAIM_STALE: Duration = Duration::from_secs(90);

/// How often `keep_alive` marks the claims of this program.
const MARK_EVERY: Duration = Duration::from_secs(5);

/// The folder that holds the claims: `rangkern-embed-ports` in the temporary folder of the run (`std::env::temp_dir()`:
/// `TMPDIR` where it is set, otherwise `/tmp`), made with the mode 0700. The name is the one the claims had in
/// `rangkern/tests/embed.rs` before they were shared, so that a test program built from an older state and one built from
/// this state see each other's claims. A folder that exists already is used only if it is a real folder (no link) of the
/// user who runs this program and has no right for group or others (a folder of this user with more rights gets the
/// mode 0700); in `/tmp`, which anyone may write, another user could have made it first. Otherwise there is no claim and
/// the ports are used without one. `None` also if the temporary folder cannot be written.
#[must_use]
pub fn claims_root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join("rangkern-embed-ports");
        private_folder(&root).then_some(root)
    })
    .as_deref()
}

#[cfg(unix)]
fn private_folder(root: &Path) -> bool {
    use std::fs::DirBuilder;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    match DirBuilder::new().mode(0o700).create(root) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        Err(_) => return false,
    }
    // The user of this program is the owner of a folder it makes itself.
    let probe = root.with_file_name(format!("rangkern-embed-user-{}", std::process::id()));
    let own = match fs::create_dir(&probe) {
        Ok(()) => {
            let uid = fs::metadata(&probe).map(|meta| meta.uid());
            let _ = fs::remove_dir(&probe);
            uid.ok()
        }
        Err(_) => None,
    };
    let Ok(meta) = fs::symlink_metadata(root) else {
        return false;
    };
    if !meta.is_dir() || own != Some(meta.uid()) {
        return false;
    }
    // No right for group or others: the six lowest bits of the mode are 0. A folder of this user that an earlier version
    // made with the mode 0755 gets the mode 0700: only this user could have changed it, so nothing that someone else made
    // is trusted.
    if meta.mode().trailing_zeros() < 6 {
        let _ = fs::set_permissions(root, fs::Permissions::from_mode(0o700));
    }
    fs::symlink_metadata(root).is_ok_and(|meta| meta.mode().trailing_zeros() >= 6)
}

#[cfg(not(unix))]
fn private_folder(root: &Path) -> bool {
    fs::create_dir_all(root).is_ok()
}

/// The claim on this port; `None` if another test program holds it, or this one. Where there is no folder for the claims
/// (see [`claims_root`]) the claim is empty and the port is used without one.
#[must_use]
pub fn claim(port: u16) -> Option<Claim> {
    let Some(root) = claims_root() else {
        return Some(Claim(None));
    };
    let path = root.join(port.to_string());
    for _ in 0..2 {
        let mut held = held();
        match fs::create_dir(&path) {
            Ok(()) => {
                held.push(path.clone());
                drop(held);
                start_keep_alive();
                return Some(Claim(Some(path)));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let stale = fs::metadata(&path)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .and_then(|made| made.elapsed().ok())
                    .is_some_and(|age| age > CLAIM_STALE);
                if !stale || fs::remove_dir(&path).is_err() {
                    return None;
                }
            }
            Err(_) => return Some(Claim(None)),
        }
    }
    None
}

/// A listener on a free port of this address that the system picks (port 0), with the claim on its port number. A
/// number that another test program has claimed (it gave the port back and checks that it is closed, uses it as a closed
/// port, or a program of it binds it) is not used: the listener is kept until a number is found, so that the system does
/// not offer the same one again, and then closed with the others. `None` if the address cannot be bound at all (no IPv6
/// loopback). A test program that starts other programs and must not let them copy the listener holds its own lock
/// around this call (`rangkern/tests/embed.rs`: `no_program_starts`).
#[must_use]
pub fn bind_free(ip: IpAddr) -> Option<(TcpListener, Claim)> {
    let mut refused = Vec::new();
    for _ in 0..200 {
        let listener = TcpListener::bind((ip, 0)).ok()?;
        let port = listener.local_addr().ok()?.port();
        if let Some(claim) = claim(port) {
            return Some((listener, claim));
        }
        refused.push(listener);
    }
    None
}

/// A port of 127.0.0.1 on which nothing listens, with the claim on its number: bound with [`bind_free`] and given back at
/// once. A connect to it is refused, and no stand-in of a test program that claims its ports gets it while the claim
/// lives; a program the test starts may bind it.
///
/// # Panics
///
/// When no port of 127.0.0.1 can be bound and claimed.
#[must_use]
pub fn free_port() -> (u16, Claim) {
    let (listener, claim) =
        bind_free(IpAddr::V4(Ipv4Addr::LOCALHOST)).expect("a free port of 127.0.0.1");
    let port = listener
        .local_addr()
        .expect("the address of the listener")
        .port();
    drop(listener);
    (port, claim)
}

/// A port of 127.0.0.1 on which nothing listens, held for as long as the value lives; it prints as the port number.
///
/// Under Unix the port is held by a bound TCP socket that does not listen. A connect to it is refused (the system
/// answers with a reset; where the stealth mode of the firewall of macOS hides closed ports, it gets no answer, as for any
/// closed port). No program at all can listen there meanwhile: the system picks no port for a `bind` of port 0 that a
/// socket holds, and a `bind` of that port fails, also with `SO_REUSEADDR`, because this socket does not set it. A claim
/// is not needed for that; it would protect only against programs that claim as well. Measured on the Linux build host
/// (05.12.2026): a closed port that only its claim protected was taken by the stand-in of a test program that binds port
/// 0 without a claim, and the session of `rangkern/tests/rueckfall.rs` got an answer instead of a refused connect.
///
/// Elsewhere (Windows) the port is given back and only its claim is held, as with [`free_port`].
#[derive(Debug)]
pub struct ClosedPort {
    /// The number of the port.
    pub port: u16,
    #[cfg(unix)]
    _held: std::os::fd::OwnedFd,
    #[cfg(not(unix))]
    _claim: Claim,
}

impl std::fmt::Display for ClosedPort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.port.fmt(f)
    }
}

/// A [`ClosedPort`] on 127.0.0.1 at a port the system picks. The socket is close-on-exec, so a program the test starts
/// does not keep it.
///
/// # Panics
///
/// When no such socket can be made (Unix), or no port of 127.0.0.1 can be bound and claimed (elsewhere).
#[must_use]
pub fn closed_port() -> ClosedPort {
    #[cfg(unix)]
    {
        use rustix::io::{FdFlags, fcntl_setfd};
        use rustix::net::{AddressFamily, SocketType, bind, getsockname, socket};
        let fd = socket(AddressFamily::INET, SocketType::STREAM, None).expect("a TCP socket");
        fcntl_setfd(&fd, FdFlags::CLOEXEC).expect("close-on-exec");
        bind(&fd, &std::net::SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .expect("a port of 127.0.0.1");
        let port =
            std::net::SocketAddrV4::try_from(getsockname(&fd).expect("the address of the socket"))
                .expect("an address of IPv4")
                .port();
        ClosedPort { port, _held: fd }
    }
    #[cfg(not(unix))]
    {
        let (port, claim) = free_port();
        ClosedPort {
            port,
            _claim: claim,
        }
    }
}

/// Removes the folders of all claims of this program; for a program that ends at once (`std::process::exit`), where no
/// `Drop` runs.
pub fn release_all() {
    for path in held().drain(..) {
        let _ = fs::remove_dir(path);
    }
}

/// Starts `keep_alive` once, with the first claim of this program.
fn start_keep_alive() {
    static START: Once = Once::new();
    START.call_once(|| {
        thread::spawn(keep_alive);
    });
}

/// Marks the claims of this program alive every `MARK_EVERY`: a file made and removed in the folder of a claim sets its
/// time of change. Runs as long as the program.
fn keep_alive() {
    loop {
        sleep(MARK_EVERY);
        for path in held().iter() {
            let mark = path.join("alive");
            let _ = fs::write(&mark, b"");
            let _ = fs::remove_file(&mark);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{bind_free, claim, claims_root, closed_port, free_port};
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn a_claimed_number_cannot_be_claimed_again_until_the_claim_ends() {
        assert!(
            claims_root().is_some(),
            "the folder of the claims can be made"
        );
        let (listener, held) = bind_free(IpAddr::V4(Ipv4Addr::LOCALHOST)).expect("a free port");
        let port = listener.local_addr().expect("addr").port();
        assert!(claim(port).is_none(), "port {port} is claimed");
        let folder = claims_root().expect("root").join(port.to_string());
        assert!(folder.is_dir());
        drop(held);
        assert!(!folder.exists(), "the folder goes with the claim");
    }

    /// Under Unix a socket that does not listen holds the port ([`closed_port`]): nobody can bind it.
    #[cfg(unix)]
    #[test]
    fn a_closed_port_cannot_be_bound_and_refuses_a_connect() {
        let zu = closed_port();
        assert!(
            std::net::TcpListener::bind(("127.0.0.1", zu.port)).is_err(),
            "nobody can listen on port {zu}"
        );
        #[cfg(target_os = "linux")]
        assert_eq!(
            std::net::TcpStream::connect(("127.0.0.1", zu.port))
                .map_err(|e| e.kind())
                .err(),
            Some(std::io::ErrorKind::ConnectionRefused),
            "a connect to port {zu} is refused"
        );
    }

    /// Elsewhere (Windows) [`closed_port`] promises what its documentation says there: the port is given back, so a
    /// program can bind it, and the claim on the number is held for as long as the value lives.
    #[cfg(not(unix))]
    #[test]
    fn a_closed_port_is_given_back_and_its_number_stays_claimed() {
        let zu = closed_port();
        assert!(claim(zu.port).is_none(), "port {zu} is claimed");
        let gebunden = std::net::TcpListener::bind(("127.0.0.1", zu.port));
        assert!(gebunden.is_ok(), "port {zu} is given back: {gebunden:?}");
        drop(gebunden);
        let port = zu.port;
        drop(zu);
        assert!(
            claim(port).is_some(),
            "the claim on port {port} ends with the value"
        );
    }

    #[test]
    fn a_free_port_is_claimed() {
        let (port, _held) = free_port();
        assert!(claim(port).is_none(), "port {port} is claimed");
    }
}
